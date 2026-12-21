//! Filling the right column of the video page: the info pane, the comments,
//! the sort tabs, and the comment box.

use super::DetailCtx;
use crate::api::fetch_comments;
use crate::app::detail::{CommentSort, DetailTab};
use crate::model::{VideoComment, VideoDetail};
use crate::ui::components::{Tab, comment_tree};
use crate::ui::layouts::detail::DetailSide;
use crate::ui::state::Action;
use crate::ui::style::style_sort_tab;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub(super) fn fill_video_info(
    info_box: &View,
    app: &App,
    detail: &VideoDetail,
    hover: &Rc<RefCell<Vec<View>>>,
) {
    let theme = app.theme();
    info_box.clear();
    info_box.add(
        &Text::new(app, detail.title.clone())
            .bold()
            .fg(theme.foreground),
    );
    let author = Text::new(app, format!("@{}", detail.author)).fg(theme.muted);
    // The name opens the author's homepage; a row around it gives the click
    // and the hover band a view to attach to.
    let author_row = View::new(app).row().width(Length::Auto);
    author_row.add(&author);
    {
        let actions = app.proxy();
        let mid = detail.author_mid;
        author_row.on_click(move |cx, _event| {
            cx.stop_propagation();
            let _ = actions.send(Action::OpenUser(mid));
        });
    }
    // A background under the pointer, like the action buttons have.
    let (hover_bg, idle) = crate::ui::style::action_hover(theme);
    crate::ui::style::hover(author_row.clone(), hover_bg, idle, hover);
    info_box.add(&author_row);
    // The bvid line carries the publish time, so the two identifying facts sit
    // together.
    let mut id = detail.bvid.clone();
    if detail.pubdate > 0 {
        id.push_str(&format!(
            " · {}",
            crate::format::format_datetime(detail.pubdate)
        ));
    }
    info_box.add(&Text::new(app, id).fg(theme.muted));
    // Two counters to a line: the pane is narrow, and one long line would
    // wrap the last counter onto a line of its own.
    info_box.add(
        &Text::new(
            app,
            format!("播放 {} · 弹幕 {}", detail.play, detail.danmaku),
        )
        .fg(theme.muted),
    );
    info_box.add(
        &Text::new(app, format!("点赞 {} · 投币 {}", detail.like, detail.coin)).fg(theme.muted),
    );
    info_box.add(
        &Text::new(
            app,
            format!("收藏 {} · 分享 {}", detail.favorite, detail.share),
        )
        .fg(theme.muted),
    );
    if !detail.desc.is_empty() {
        info_box.add(
            &Text::new(app, detail.desc.clone())
                .fg(theme.muted)
                .wrap(WrapMode::Word),
        );
    }
}

/// Draw the comment list, or the reason it could not be read.
pub(super) fn fill_video_comments(
    comments_box: &View,
    app: &App,
    comments: Result<Vec<VideoComment>, String>,
    hover: &Rc<RefCell<Vec<View>>>,
) {
    let theme = app.theme();
    comments_box.clear();
    let comments = match comments {
        Ok(comments) => comments,
        Err(error) => {
            comments_box.add(&Text::new(app, format!("评论加载失败：{error}")).fg(theme.error));
            return;
        }
    };
    if comments.is_empty() {
        comments_box.add(&Text::new(app, "暂无评论").fg(theme.muted));
        return;
    }
    comments_box.add(&comment_tree(app, theme, &comments, hover));
}

/// The parts of a multi-part video (分P), one clickable line each. The part
/// being played carries a highlight background; the text stays the normal
/// colour. Nothing for a single-part video.
fn parts_list(ctx: &DetailCtx) -> Option<View> {
    let detail = &ctx.info;
    if detail.parts.len() < 2 {
        return None;
    }
    let app = &ctx.tui;
    let theme = app.theme();
    let list = View::new(app).column();
    list.add(&Text::new(app, "分P").bold().fg(theme.muted));

    let current = ctx.cid.get();
    let (highlight, _) = crate::ui::style::hover_colors(theme);
    let mut rows: Vec<(i64, View)> = Vec::new();
    for part in &detail.parts {
        let name = crate::format::clip(&format!("P{} {}", part.index, part.title), 24);
        let label = Text::new(app, name).fg(theme.foreground);
        let row = View::new(app).row().padding_x(1);
        row.add(&label);
        if part.cid == current {
            row.bg(highlight);
        }
        hover_part(ctx, &row, part.cid, highlight);
        rows.push((part.cid, row.clone()));
        list.add(&row);
    }
    switch_parts(ctx, &rows, highlight);
    Some(list)
}

/// Hover with a background that goes back to the highlight when the row is the
/// one playing, not to nothing.
fn hover_part(ctx: &DetailCtx, row: &View, cid: i64, highlight: Color) {
    let cid_cell = ctx.cid.clone();
    let hover = crate::ui::style::hover_colors(ctx.tui.theme()).0;
    crate::ui::style::on_hover(row.clone(), &ctx.ui.hover, move |view, entered| {
        let background = if entered {
            hover
        } else if cid_cell.get() == cid {
            highlight
        } else {
            Color::TRANSPARENT
        };
        view.bg(background);
    });
}

/// Switch the player to another part: the old stream and player belong to the
/// previous part's file, so they are dropped and the new part starts at zero.
fn switch_parts(ctx: &DetailCtx, rows: &[(i64, View)], highlight: Color) {
    let weak = ctx.weak();
    let cid_cell = ctx.cid.clone();
    let detail_state = ctx.detail.clone();
    let video = ctx.video.clone();
    let rows = rows.to_vec();
    // One handler for the whole list: a click on any row switches to that
    // part, and the highlight moves with it before the player reopens.
    for (cid, row) in &rows {
        let cid = *cid;
        let weak = weak.clone();
        let cid_cell = cid_cell.clone();
        let detail_state = detail_state.clone();
        let video = video.clone();
        let rows = rows.clone();
        row.on_click(move |_cx, _event| {
            if cid_cell.get() == cid {
                return;
            }
            let Some(base) = weak.upgrade() else {
                return;
            };
            cid_cell.set(cid);
            {
                let mut state = detail_state.borrow_mut();
                state.part_cid = Some(cid);
                state.position = Duration::ZERO;
                state.media = None;
            }
            for (part, row) in &rows {
                row.bg(if *part == cid {
                    highlight
                } else {
                    Color::TRANSPARENT
                });
            }
            crate::playback::stop(&mut base.ui.detail.stream.borrow_mut());
            if video.info().is_some() {
                video.close();
            }
            let play = base.ui.detail.play.borrow().clone();
            if let Some(play) = play {
                play();
            }
        });
    }
}

/// The labels and underlines of both sort tabs. A click handler holds this
/// instead of the `SortTabs` it is registered on, so the tab views are free to
/// drop with the page.
#[derive(Clone)]
struct SortStyle {
    latest_label: Text,
    latest_underline: Text,
    default_label: Text,
    default_underline: Text,
}

impl SortStyle {
    fn style(&self, sort: CommentSort, theme: Theme) {
        style_sort_tab(
            &self.latest_label,
            &self.latest_underline,
            sort.is_latest(),
            theme,
        );
        style_sort_tab(
            &self.default_label,
            &self.default_underline,
            !sort.is_latest(),
            theme,
        );
    }
}

/// The two sort tabs above the comments: 最新 and 默认.
#[derive(Clone)]
struct SortTabs {
    latest: Tab,
    default: Tab,
    style: SortStyle,
}

impl SortTabs {
    fn new(app: &App, theme: Theme, sort: CommentSort) -> Self {
        let latest = Tab::new(app, theme, "最新", sort.is_latest(), 2);
        let default = Tab::new(app, theme, "默认", !sort.is_latest(), 2);
        let style = SortStyle {
            latest_label: latest.label.clone(),
            latest_underline: latest.underline.clone(),
            default_label: default.label.clone(),
            default_underline: default.underline.clone(),
        };
        Self {
            latest,
            default,
            style,
        }
    }
}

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
        let client = ctx.client.clone();
        let detail_state = ctx.detail.clone();
        let aid = ctx.info.aid;
        let comments_box = comments_box.clone();
        let hover = ctx.ui.hover.clone();
        let style = sort.style.clone();
        tab.view.on_click(move |cx, _event| {
            let theme = cx.app().theme();
            detail_state.borrow_mut().comment_sort = order;
            style.style(order, theme);
            let client = client.clone();
            let comments_box = comments_box.clone();
            let hover = hover.clone();
            let future = async move { fetch_comments(&client, aid, order.is_latest()).await };
            let _ = cx.app().spawn(future, move |cx, comments| {
                fill_video_comments(&comments_box, cx.app(), comments, &hover);
            });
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
    *ctx.ui.detail.comment_input.borrow_mut() = Some(input.clone());
    {
        let client = ctx.client.clone();
        let login = ctx.login.clone();
        let weak = ctx.weak();
        let aid = ctx.info.aid;
        input.on_submit(move |cx, text| {
            let text = text.trim().to_string();
            if text.is_empty() {
                return;
            }
            let Some(base) = weak.upgrade() else {
                return;
            };
            if !crate::ui::dialogs::login::ensure(
                cx.app(),
                &base.cache,
                &client,
                &login,
                &base.ui,
                None,
            ) {
                return;
            }
            let future_client = client.clone();
            let future = async move {
                future_client
                    .comment()
                    .add(1, aid, &text, None, None, None)
                    .await
                    .map_err(|error| error.to_string())
            };
            let weak = weak.clone();
            let _ = cx.app().spawn(future, move |_cx, result| {
                if result.is_ok()
                    && let Some(base) = weak.upgrade()
                {
                    // The page is patched in place rather than rebuilt, so the
                    // posted text would stay in the field; clear it here.
                    if let Some(input) = base.ui.detail.comment_input.borrow().clone() {
                        input.set_value("");
                    }
                    // Patch the info column and the comment list in place
                    // instead of reloading the page, so the player and the
                    // scroll positions stay where they are.
                    super::extras::refresh(&base);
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
        scroll: ctx.ui.detail.scroll.clone(),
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
