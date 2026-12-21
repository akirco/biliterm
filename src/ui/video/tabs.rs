//! The right column of the video page: the info/comments tabs and the comment
//! box. The panes themselves live in \`info\`, \`comments\`, and \`parts\`.

use super::DetailCtx;
use super::comments::SortTabs;
use super::info::fill_video_info;
use super::parts::parts_list;
use crate::app::detail::{CommentSort, DetailTab};
use crate::ui::components::Tab;
use crate::ui::layouts::detail::DetailSide;
use crate::ui::style::style_sort_tab;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// The panes a page tab switches between. The click handlers hold this, not
/// the `PageTabs` that owns the tab views they are registered on.
#[derive(Clone)]
struct PagePanes {
    info_box: View,
    comments_panel: View,
    comment_box: View,
    info_scroll: ScrollBox,
    comments_scroll: ScrollBox,
    info_label: Text,
    info_underline: Text,
    comments_label: Text,
    comments_underline: Text,
    scroll: Rc<RefCell<Option<ScrollBox>>>,
}

impl PagePanes {
    /// Show one pane: the other is hidden, both tabs are restyled, and the
    /// arrow keys follow the pane that is showing.
    fn show(&self, tab: DetailTab, theme: Theme) {
        let info = tab == DetailTab::Info;
        self.info_box.visible(info);
        self.comments_panel.visible(!info);
        self.comment_box.visible(!info);
        style_sort_tab(&self.info_label, &self.info_underline, info, theme);
        style_sort_tab(&self.comments_label, &self.comments_underline, !info, theme);
        *self.scroll.borrow_mut() = Some(if info {
            self.info_scroll.clone()
        } else {
            self.comments_scroll.clone()
        });
    }
}

pub(super) fn build(ctx: &DetailCtx, comments_box: &View, side: &DetailSide) {
    let app = &ctx.tui;
    let theme = app.theme();

    fill_video_info(&side.info_col, app, &ctx.info, &ctx.ui.hover);
    // The parts go under the info text: a video can have a hundred of them,
    // and the info pane is already a scroll box.
    if let Some(parts) = parts_list(ctx) {
        side.info_col.add(&parts);
    }

    // Comments pane: the sort tabs sit in its top left corner.
    let sort = SortTabs::new(app, theme, ctx.detail.borrow().comment_sort);
    let sort_bar = View::new(app).row().gap(3);
    sort_bar.add(&sort.latest.view).add(&sort.default.view);
    // Clicking a sort tab switches the order, restyles both tabs, and fetches
    // the comments again in that order.
    let sort_click = |tab: &Tab, order: CommentSort| {
        tab.hover(theme);
        let detail_state = ctx.detail.clone();
        let base = ctx.base.clone();
        let aid = ctx.info.aid;
        let comments_box = comments_box.clone();
        let style = sort.style.clone();
        tab.view.on_click(move |cx, _event| {
            let theme = cx.app().theme();
            detail_state.borrow_mut().comment_sort = order;
            style.style(order, theme);
            crate::app::load::video_extras::refresh_comments(
                &base,
                aid,
                order.is_latest(),
                &comments_box,
            );
        });
    };
    sort_click(&sort.latest, CommentSort::Latest);
    sort_click(&sort.default, CommentSort::Default);
    side.comments_panel.add(&sort_bar);
    side.comments_scroll.add(comments_box);
    side.comments_panel.add(&side.comments_scroll);

    let tab = ctx.detail.borrow().tab;
    let info_shown = tab == DetailTab::Info;
    let input = Input::new(app).placeholder("评论框").grow(1.0);
    crate::ui::style::style_input(&input, theme);
    *ctx.ui.detail.content.comment_input.borrow_mut() = Some(input.clone());
    {
        let weak = ctx.weak();
        let aid = ctx.info.aid;
        input.on_submit(move |_cx, text| {
            let text = text.trim().to_string();
            if text.is_empty() {
                return;
            }
            let Some(base) = weak.upgrade() else {
                return;
            };
            crate::app::actions::video::add_comment(&base, aid, text, |base| {
                // The page is patched in place rather than rebuilt, so the
                // posted text would stay in the field; clear it here.
                if let Some(input) = base.ui.detail.content.comment_input.borrow().clone() {
                    input.set_value("");
                }
            });
        });
    }
    side.comment_slot.add(&input);

    let info = Tab::new(app, theme, "信息", info_shown, 2);
    let comments = Tab::new(app, theme, "评论", !info_shown, 2);
    let panes = PagePanes {
        info_box: side.info_box.clone(),
        comments_panel: side.comments_panel.clone(),
        comment_box: side.comment_box.clone(),
        info_scroll: side.info_scroll.clone(),
        comments_scroll: side.comments_scroll.clone(),
        info_label: info.label.clone(),
        info_underline: info.underline.clone(),
        comments_label: comments.label.clone(),
        comments_underline: comments.underline.clone(),
        scroll: ctx.ui.detail.content.scroll.clone(),
    };
    panes.show(tab, theme);
    // Clicking a page tab switches the pane.
    let page_click = |tab: &Tab, which: DetailTab| {
        tab.hover(theme);
        let panes = panes.clone();
        let detail = ctx.detail.clone();
        tab.view.on_click(move |cx, _event| {
            detail.borrow_mut().tab = which;
            panes.show(which, cx.app().theme());
        });
    };
    page_click(&info, DetailTab::Info);
    page_click(&comments, DetailTab::Comments);

    side.tab_bar.add(&info.view).add(&comments.view);
}
