//! The right column of the video page: the info/comments tabs and the comment
//! box. The panes themselves live in info, comments, and parts.

use super::VideoPageCtx;
use super::comments::SortTabs;
use super::info::fill_video_info;
use super::parts::parts_list;
use super::related::fill_video_related;
use crate::action::Action;
use crate::domain::model::view::{CommentSort, DetailTab};
use crate::ui::components::Tab;
use crate::ui::layouts::Grid;
use crate::ui::layouts::detail::DetailSide;
use crate::ui::style::style_sort_tab;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// The panes a page tab switches between.
#[derive(Clone)]
struct PagePanes {
    info_box: View,
    comments_panel: View,
    related_panel: View,
    comment_box: View,
    info_scroll: ScrollBox,
    comments_scroll: ScrollBox,
    info_label: Text,
    info_underline: Text,
    comments_label: Text,
    comments_underline: Text,
    related_label: Text,
    related_underline: Text,
    scroll: Rc<RefCell<Option<ScrollBox>>>,
    related_grid: Rc<RefCell<Option<Grid>>>,
    active_grid: Rc<RefCell<Option<Grid>>>,
}

impl PagePanes {
    /// Show one pane: the others are hidden, all tabs are restyled, and the
    /// arrow keys follow the pane that is showing.
    fn show(&self, tab: DetailTab, theme: Theme) {
        let info = tab == DetailTab::Info;
        let comments = tab == DetailTab::Comments;
        let related = tab == DetailTab::Related;
        self.info_box.visible(info);
        self.comments_panel.visible(comments);
        self.comment_box.visible(comments);
        self.related_panel.visible(related);
        style_sort_tab(&self.info_label, &self.info_underline, info, theme);
        style_sort_tab(
            &self.comments_label,
            &self.comments_underline,
            comments,
            theme,
        );
        style_sort_tab(&self.related_label, &self.related_underline, related, theme);
        match tab {
            DetailTab::Info => *self.scroll.borrow_mut() = Some(self.info_scroll.clone()),
            DetailTab::Comments => *self.scroll.borrow_mut() = Some(self.comments_scroll.clone()),
            // The related grid owns its scroll box; Up/Down move its selection.
            DetailTab::Related => {}
        }
        *self.active_grid.borrow_mut() = if related {
            self.related_grid.borrow().clone()
        } else {
            None
        };
    }
}

pub(super) fn build(ctx: &VideoPageCtx<'_>, comments_box: &View, side: &DetailSide) {
    let app = &ctx.tui;
    let theme = app.theme();

    fill_video_info(
        &side.info_col,
        app,
        ctx.info,
        &ctx.ui.hover,
        &ctx.ui.tooltip,
    );
    // The parts go under the info text: a video can have a hundred of them,
    // and the info pane is already a scroll box.
    if let Some(parts) = parts_list(ctx) {
        side.info_col.add(&parts);
    }

    let comments_enabled = ctx.capabilities.comments;
    let related_enabled = ctx.capabilities.related;
    if comments_enabled {
        // Comments pane: the sort tabs sit in its top left corner.
        let sort = SortTabs::new(app, theme, ctx.detail.comment_sort);
        let sort_bar = View::new(app).row().gap(3);
        sort_bar.add(&sort.latest.view).add(&sort.default.view);
        // Clicking a sort tab switches the order, restyles both tabs, and asks
        // the controller to fetch the comments again in that order.
        let sort_click = |tab: &Tab, order: CommentSort| {
            tab.hover(theme);
            let actions = ctx.actions.clone();
            let video = ctx.video_id.clone();
            let style = sort.style.clone();
            tab.view.on_click(move |cx, _event| {
                let theme = cx.app().theme();
                style.style(order, theme);
                let _ = actions.send(Action::SetCommentSort {
                    video: video.clone(),
                    order,
                });
            });
        };
        sort_click(&sort.latest, CommentSort::Latest);
        sort_click(&sort.default, CommentSort::Default);
        side.comments_panel.add(&sort_bar);
    }
    side.comments_scroll.add(comments_box);
    side.comments_panel.add(&side.comments_scroll);

    fill_video_related(
        ctx,
        &side.related_panel,
        &ctx.info.related,
        ctx.info.cid == 0,
    );

    let tab = match ctx.detail.tab {
        DetailTab::Comments if !comments_enabled => DetailTab::Info,
        DetailTab::Related if !related_enabled => DetailTab::Info,
        tab => tab,
    };
    let info_shown = tab == DetailTab::Info;
    if comments_enabled {
        let input = Input::new(app).placeholder("评论框").grow(1.0);
        crate::ui::style::style_input(&input, theme);
        *ctx.ui.detail.content.comment_input.borrow_mut() = Some(input.clone());
        let actions = ctx.actions.clone();
        let video = ctx.video_id.clone();
        input.on_submit(move |_cx, text| {
            let text = text.trim().to_string();
            if text.is_empty() {
                return;
            }
            let _ = actions.send(Action::AddComment {
                video: video.clone(),
                text,
            });
        });
        side.comment_slot.add(&input);
    }

    let info = Tab::new(app, theme, "信息", info_shown, 2);
    let comments = Tab::new(app, theme, "评论", tab == DetailTab::Comments, 2);
    let related = Tab::new(app, theme, "相关", tab == DetailTab::Related, 2);
    let panes = PagePanes {
        info_box: side.info_box.clone(),
        comments_panel: side.comments_panel.clone(),
        related_panel: side.related_panel.clone(),
        comment_box: side.comment_box.clone(),
        info_scroll: side.info_scroll.clone(),
        comments_scroll: side.comments_scroll.clone(),
        info_label: info.label.clone(),
        info_underline: info.underline.clone(),
        comments_label: comments.label.clone(),
        comments_underline: comments.underline.clone(),
        related_label: related.label.clone(),
        related_underline: related.underline.clone(),
        scroll: ctx.ui.detail.content.scroll.clone(),
        related_grid: ctx.ui.detail.content.related_grid.clone(),
        active_grid: ctx.ui.slots.active_grid.clone(),
    };
    panes.show(tab, theme);
    // Clicking a page tab switches the pane and tells the controller.
    let page_click = |tab: &Tab, which: DetailTab| {
        tab.hover(theme);
        let panes = panes.clone();
        let actions = ctx.actions.clone();
        tab.view.on_click(move |cx, _event| {
            let _ = actions.send(Action::SetDetailTab(which));
            panes.show(which, cx.app().theme());
        });
    };
    page_click(&info, DetailTab::Info);
    side.tab_bar.add(&info.view);
    if comments_enabled {
        page_click(&comments, DetailTab::Comments);
        side.tab_bar.add(&comments.view);
    }
    if related_enabled {
        page_click(&related, DetailTab::Related);
        side.tab_bar.add(&related.view);
    }
}
