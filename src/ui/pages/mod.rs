//! The pages, one module each, and the small bits they share.

pub(crate) mod favorites;
pub(crate) mod following;
pub(crate) mod history;
pub(crate) mod messages;
pub(crate) mod profile;
pub(crate) mod search;

use favorites::render_favorites;
use following::render_following;
use history::render_history;
use messages::{render_messages, render_notices};
use profile::{render_profile, render_user};
use search::render_search;
pub(crate) use search::{HotList, move_hot, turn_hot_page};

use crate::action::Action;
use crate::model::page::{Page, Screen};
use crate::model::view::DetailLoad;
use crate::model::{Card, Loaded};
use crate::ui::components::add_notice;
use crate::ui::context::ViewContext;
use crate::ui::layouts::Grid;
use crate::ui::render_video_detail;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// The lists mounted in the panes; whichever is active answers Enter.
#[derive(Clone, Default)]
pub(crate) struct List {
    pub active_grid: Rc<RefCell<Option<Grid>>>,
    /// The side list of a two-pane page (followed users, favorite folders).
    pub secondary: Rc<RefCell<Option<Select>>>,
    /// The two panels of a split page: the side list and the content pane.
    /// A style switch reframes them in place; redrawing the page instead would
    /// refetch the pane and drop its selection.
    pub split_panels: Rc<RefCell<Option<(View, View)>>>,
    pub profile_panel: Rc<RefCell<Option<View>>>,
    /// The side lists' shared debounce timer (关注 / 收藏夹 / 消息): wheel
    /// scrolling moves the selection faster than the right pane should reload.
    pub list_timer: Rc<RefCell<Option<TimerId>>>,
}

/// The shared tail of the two side panes: a header line, an optional subtitle,
/// then the cards. An empty list is a muted message, an error a red one. The
/// grid becomes the active one, so Enter opens from this pane.
pub(crate) fn fill_side_cards(
    ctx: &ViewContext,
    target: &View,
    header: String,
    subtitle: Option<&str>,
    empty: &str,
    result: Result<Vec<Arc<Card>>, String>,
) {
    let theme = ctx.tui.theme();
    target.clear();
    if !header.is_empty() {
        target.add(&Text::new(&ctx.tui, header).bold().fg(theme.accent));
    }
    if let Some(subtitle) = subtitle {
        target.add(&Text::new(&ctx.tui, subtitle.to_string()).fg(theme.muted));
    }
    fill_side_results(ctx, target, empty, result);
}

/// Draw the cards (or the empty/error line) after a side pane's header has
/// already been placed.
pub(crate) fn fill_side_results(
    ctx: &ViewContext,
    target: &View,
    empty: &str,
    result: Result<Vec<Arc<Card>>, String>,
) {
    let theme = ctx.tui.theme();
    match result {
        Ok(cards) => {
            if cards.is_empty() {
                target.add(&Text::new(&ctx.tui, empty.to_string()).fg(theme.muted));
            } else {
                let grid = grid_in_pane(ctx, target, &cards, 2, None);
                if let Some(grid) = &grid {
                    grid.lock_columns();
                }
                *ctx.ui.lists.active_grid.borrow_mut() = grid;
            }
        }
        Err(error) => {
            target.add(&Text::new(&ctx.tui, format!("加载失败：{error}")).fg(theme.error));
        }
    }
}

/// Build a card grid inside \`target\` and make its double click open the video.
pub(crate) fn grid_in_pane(
    ctx: &ViewContext,
    target: &View,
    cards: &[Arc<Card>],
    columns: usize,
    viewport_width: Option<u32>,
) -> Option<Grid> {
    let grid = Grid::new(
        &ctx.tui,
        &ctx.images,
        target,
        ctx.tui.theme(),
        ctx.ui.prefs.border.get(),
        cards,
        columns,
        viewport_width,
        &ctx.ui.hover,
    );
    if let Some(grid) = &grid {
        let actions = ctx.actions.clone();
        grid.on_open(move |_app, card| {
            let _ = actions.send(Action::OpenVideo(Box::new(card)));
        });
    }
    grid
}

pub(crate) fn main_columns(ctx: &ViewContext) -> usize {
    if ctx.ui.prefs.nav_position.get().horizontal() {
        4
    } else {
        3
    }
}

/// Draw \`cards\` as the page's main grid: the column count and viewport come
/// from the layout, and the result becomes the grid Enter opens from.
pub(crate) fn main_grid(ctx: &ViewContext, target: &View, cards: &[Arc<Card>]) {
    *ctx.ui.lists.active_grid.borrow_mut() = grid_in_pane(
        ctx,
        target,
        cards,
        main_columns(ctx),
        Some(ctx.ui.layout.viewport_width.get()),
    );
}

pub(crate) fn render(ctx: &ViewContext, loaded: &Loaded) {
    let screen = ctx.page.screen;
    ctx.ui.layout.content.clear();
    // The clickable views of the page that is going away: their hover
    // handlers hold a \`Weak\` to this slot, so dropping the entries is what
    // lets the old page's views be freed.
    ctx.ui.hover.borrow_mut().clear();
    ctx.ui.hot.borrow_mut().clear();
    ctx.ui.search_input.borrow_mut().take();
    ctx.ui.lists.active_grid.borrow_mut().take();
    ctx.ui.lists.secondary.borrow_mut().take();
    ctx.ui.lists.split_panels.borrow_mut().take();
    ctx.ui.lists.profile_panel.borrow_mut().take();

    match screen {
        Screen::Video => match loaded {
            Loaded::Video(detail) => {
                let load = if detail.cid == 0 {
                    DetailLoad::Seed
                } else {
                    DetailLoad::Full
                };
                render_video_detail(ctx, detail, load);
            }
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
        (Page::Mine, Loaded::Profile(profile)) => render_profile(ctx, profile),
        (Page::Search, Loaded::Cards(cards)) => render_search(ctx, cards, None),
        (Page::History, Loaded::Cards(cards)) => render_history(ctx, cards, None),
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
