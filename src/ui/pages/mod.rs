//! The pages, one module each, and the small bits they share.
//!
//! Entry point: `render` dispatches the loaded payload to the page module that
//! owns the screen. Shared pane and grid helpers live in [`shared`].

pub(crate) mod download;
pub(crate) mod favorites;
pub(crate) mod following;
pub(crate) mod history;
pub(crate) mod messages;
pub(crate) mod profile;
pub(crate) mod search;
mod shared;

use download::render_downloads;
use favorites::render_favorites;
use following::render_following;
use history::render_history;
use messages::{render_messages, render_notices};
use profile::{render_mine, render_user};
use search::render_search;
pub(crate) use search::{TrendingList, move_trending, turn_trending_page};

pub(crate) use shared::{List, fill_side_cards, fill_side_results, main_grid};

use crate::model::Loaded;
use crate::model::page::{Page, Screen};
use crate::ui::components::add_notice;
use crate::ui::context::ViewContext;
use crate::ui::render_video_detail;
use crate::ui::state::Ui;
use opentui::prelude::*;

/// Clear the content pane before drawing a page or a placeholder.
pub(crate) fn clear_content(ui: &Ui) {
    ui.layout.content.clear();
}

/// Drop the card grids and side selects mounted by the page being replaced.
pub(crate) fn clear_list_slots(ui: &Ui) {
    ui.lists.active_grid.borrow_mut().take();
    ui.lists.secondary.borrow_mut().take();
    ui.lists.notice_scroll.borrow_mut().take();
}

/// Show the loading placeholder in the content pane.
pub(crate) fn show_loading(tui: &App, ui: &Ui) {
    ui.layout
        .content
        .add(&Text::new(tui, "加载中…").fg(tui.theme().muted));
}

/// Show a load failure in the content pane.
pub(crate) fn show_error(tui: &App, ui: &Ui, error: &str) {
    ui.layout.content.clear();
    ui.layout
        .content
        .add(&Text::new(tui, format!("加载失败：{error}")).fg(tui.theme().error));
}

/// Show a muted one-line notice in the content pane.
pub(crate) fn show_content_notice(tui: &App, ui: &Ui, text: &str) {
    ui.layout.content.clear();
    ui.layout
        .content
        .add(&Text::new(tui, text.to_string()).fg(tui.theme().muted));
}

pub(crate) fn render(ctx: &ViewContext, loaded: &Loaded) {
    let screen = ctx.page.screen;
    ctx.ui.layout.content.clear();
    // The clickable views of the page that is going away: their hover
    // handlers hold a \`Weak\` to this slot, so dropping the entries is what
    // lets the old page's views be freed.
    ctx.ui.hover.borrow_mut().clear();
    ctx.ui.tooltip.hide_all();
    ctx.ui.trending.borrow_mut().clear();
    ctx.ui.search_input.borrow_mut().take();
    ctx.ui.lists.active_grid.borrow_mut().take();
    ctx.ui.lists.secondary.borrow_mut().take();
    ctx.ui.lists.notice_scroll.borrow_mut().take();
    ctx.ui.lists.split_panels.borrow_mut().take();
    ctx.ui.lists.profile_panel.borrow_mut().take();
    if let Some(timer) = ctx.ui.lists.download_timer.borrow_mut().take() {
        ctx.tui.cancel_timer(timer);
    }

    match screen {
        Screen::Video => match loaded {
            Loaded::Video(detail) => render_video_detail(ctx, detail),
            other => mismatch(Screen::Video, other),
        },
        Screen::List(page) => render_list(ctx, page, loaded),
        Screen::User => match loaded {
            Loaded::Profile(profile) => render_user(ctx, profile),
            Loaded::Notice(note) => {
                add_notice(&ctx.tui, &ctx.ui.layout.content, ctx.tui.theme(), note)
            }
            other => mismatch(Screen::User, other),
        },
    }
}

/// Draw a sidebar page with the payload the load path brought back for it.
fn render_list(ctx: &ViewContext, page: Page, loaded: &Loaded) {
    let theme = ctx.tui.theme();
    let notice = |text: &str| add_notice(&ctx.tui, &ctx.ui.layout.content, theme, text);
    match (page, loaded) {
        (Page::Messages, Loaded::Messages(threads)) => render_messages(ctx, threads),
        (Page::Messages, Loaded::Notices(items)) => render_notices(ctx, items),
        (Page::Favorites, Loaded::Favorites(folders)) => render_favorites(ctx, folders),
        (Page::Following, Loaded::Following(users, total)) => render_following(ctx, users, *total),
        (Page::Mine, Loaded::Profile(profile)) => render_mine(ctx, profile),
        (Page::Search, Loaded::Cards(cards)) => render_search(ctx, cards, None),
        (Page::History, Loaded::Cards(cards)) => render_history(ctx, cards, None),
        (Page::Download, Loaded::Cards(cards)) => render_downloads(ctx, cards),
        // A notice stands in for whatever the page would have drawn, so an
        // empty list is enough for the two pages that take one.
        (Page::Search, Loaded::Notice(note)) => render_search(ctx, &[], Some(note)),
        (Page::History, Loaded::Notice(note)) => render_history(ctx, &[], Some(note)),
        (_, Loaded::Notice(note)) => notice(note),
        (_, Loaded::Cards(cards)) => main_grid(ctx, &ctx.ui.layout.content, cards),
        (page, other) => mismatch(Screen::List(page), other),
    }
}

/// Report a payload that does not belong to the page being drawn.
fn mismatch(screen: Screen, loaded: &Loaded) {
    debug_assert!(false, "the load path handed {loaded:?} to {screen:?}");
}

#[cfg(test)]
mod tests;
