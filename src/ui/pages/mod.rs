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
pub(crate) use search::{move_hot, turn_hot_page};

use crate::App;
use crate::app::WeakApp;
use crate::app::detail::DetailLoad;
use crate::app::load::pane::Pane;
use crate::model::page::{Page, Screen};
use crate::model::{Card, Loaded};
use crate::ui::components::add_notice;
use crate::ui::layouts::Grid;
use crate::ui::render_video_detail;
use crate::ui::state::{Action, Ui};
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// How long a side list's selection has to stay still before the page
/// reloads. Wheel scrolling moves the selection many times a second.
const LIST_DEBOUNCE: Duration = Duration::from_millis(150);

/// Queue one page reload after the side list's selection settles. `screen` is
/// the page that owns the list: a timer that fires after the user left it is
/// dropped instead of reloading whatever is on screen now.
pub(crate) fn debounce_reload(
    cx: &mut Cx<'_>,
    slot: &Rc<RefCell<Option<TimerId>>>,
    screen: Screen,
    weak: &WeakApp,
    actions: &AppProxy,
) {
    if let Some(timer) = slot.borrow_mut().take() {
        cx.app().cancel_timer(timer);
    }
    let actions = actions.clone();
    let weak = weak.clone();
    let callback_slot = slot.clone();
    let timer = cx.app().set_timeout(LIST_DEBOUNCE, move |_cx| {
        callback_slot.borrow_mut().take();
        if let Some(base) = weak.upgrade()
            && base.page.borrow().screen == screen
        {
            let _ = actions.send(Action::LoadPage);
        }
    });
    *slot.borrow_mut() = Some(timer);
}

/// The shared tail of the two side panes: a header line, an optional subtitle,
/// then the cards. An empty list is a muted message, an error a red one. The
/// grid becomes the active one, so Enter opens from this pane.
pub(crate) fn fill_side_cards(
    pane: &Pane,
    header: String,
    subtitle: Option<&str>,
    empty: &str,
    result: Result<Vec<Card>, String>,
) {
    let theme = pane.tui.theme();
    let target = &pane.target;
    target.clear();
    if !header.is_empty() {
        target.add(&Text::new(&pane.tui, header).bold().fg(theme.accent));
    }
    if let Some(subtitle) = subtitle {
        target.add(&Text::new(&pane.tui, subtitle.to_string()).fg(theme.muted));
    }
    fill_side_results(pane, empty, result);
}

/// Draw the cards (or the empty/error line) after a side pane's header has
/// already been placed.
pub(crate) fn fill_side_results(pane: &Pane, empty: &str, result: Result<Vec<Card>, String>) {
    let theme = pane.tui.theme();
    let target = &pane.target;
    match result {
        Ok(cards) => {
            if cards.is_empty() {
                target.add(&Text::new(&pane.tui, empty.to_string()).fg(theme.muted));
            } else {
                let grid = grid_in_pane(pane, &cards, 2, None);
                if let Some(grid) = &grid {
                    grid.lock_columns();
                }
                *pane.ui.lists.active_grid.borrow_mut() = grid;
            }
        }
        Err(error) => {
            target.add(&Text::new(&pane.tui, format!("加载失败：{error}")).fg(theme.error));
        }
    }
}

/// Build a card grid inside `pane` and make its double click open the video.
/// Every page did this by hand: the same five arguments, the same handler.
pub(crate) fn grid_in_pane(
    pane: &Pane,
    cards: &[Card],
    columns: usize,
    viewport_width: Option<u32>,
) -> Option<Grid> {
    let grid = Grid::new(
        &pane.tui,
        &pane.backend,
        &pane.target,
        pane.tui.theme(),
        cards,
        columns,
        viewport_width,
        &pane.ui.hover,
    );
    if let Some(grid) = &grid {
        let actions = pane.ui.actions.clone();
        grid.on_open(move |_app, card| {
            let _ = actions.send(Action::OpenVideo(card));
        });
    }
    grid
}

pub(crate) fn main_columns(ui: &Ui) -> usize {
    if ui.prefs.nav_position.get().horizontal() {
        4
    } else {
        3
    }
}

/// Draw `cards` as the page's main grid: the column count and viewport come
/// from the layout, and the result becomes the grid Enter opens from.
pub(crate) fn main_grid(ctx: &App, target: &View, cards: &[Card]) {
    let pane = Pane::new(ctx, target);
    *ctx.ui.lists.active_grid.borrow_mut() = grid_in_pane(
        &pane,
        cards,
        main_columns(&ctx.ui),
        Some(ctx.ui.layout.viewport_width.get()),
    );
}

pub(crate) fn render(ctx: &App, loaded: Loaded) {
    let screen = ctx.page.borrow().screen;
    // The player's bar timer belongs to the detail page. Leaving the page
    // cancels it here, so it does not keep ticking for a bar that is gone.
    if screen != Screen::Video
        && let Some(timer) = ctx.ui.detail.timer.borrow_mut().take()
    {
        ctx.tui.cancel_timer(timer);
    }
    {
        let mut page = ctx.page.borrow_mut();
        page.last_loaded = Some(loaded.clone());
        page.last_loaded_page = screen.list();
    }
    ctx.ui.layout.content.clear();
    // The clickable views of the page that is going away: their hover
    // handlers hold a `Weak` to this slot, so dropping the entries is what
    // lets the old page's views be freed.
    ctx.ui.hover.borrow_mut().clear();
    ctx.ui.hot.borrow_mut().clear();
    ctx.ui.search_input.borrow_mut().take();
    ctx.ui.lists.active_grid.borrow_mut().take();
    ctx.ui.lists.secondary.borrow_mut().take();
    ctx.ui.lists.split_panels.borrow_mut().take();
    ctx.ui.lists.profile_panel.borrow_mut().take();

    // Every payload lands on one page. A payload the page does not draw is a
    // the load path made a mistake, not a state the UI can recover from, so it says
    // so instead of drawing an empty screen.
    match screen {
        Screen::Video => match loaded {
            // A detail without a cid is still the card seed: the background
            // fetch has not landed yet, so a re-render must request it again
            // instead of drawing a page with empty info and comments.
            Loaded::Video(detail) => {
                let load = if detail.cid == 0 {
                    DetailLoad::Seed
                } else {
                    DetailLoad::Full
                };
                render_video_detail(ctx, &detail, load);
            }
            other => mismatch(Screen::Video, &other),
        },
        Screen::List(page) => render_list(ctx, page, loaded),
        Screen::User => match loaded {
            Loaded::Profile(profile) => render_user(ctx, &profile),
            Loaded::Notice(note) => {
                add_notice(&ctx.tui, &ctx.ui.layout.content, ctx.tui.theme(), &note)
            }
            other => mismatch(Screen::User, &other),
        },
    }
}

/// Draw a sidebar page with the payload the load path brought back for it.
fn render_list(ctx: &App, page: Page, loaded: Loaded) {
    let theme = ctx.tui.theme();
    let notice = |text: &str| add_notice(&ctx.tui, &ctx.ui.layout.content, theme, text);
    match (page, loaded) {
        (Page::Messages, Loaded::Messages(threads)) => render_messages(ctx, &threads),
        (Page::Messages, Loaded::Notices(items)) => render_notices(ctx, &items),
        (Page::Favorites, Loaded::Favorites(folders)) => render_favorites(ctx, &folders),
        (Page::Following, Loaded::Following(users, total)) => render_following(ctx, &users, total),
        (Page::Mine, Loaded::Profile(profile)) => render_profile(ctx, &profile),
        (Page::Search, Loaded::Cards(cards)) => render_search(ctx, &cards, None),
        (Page::History, Loaded::Cards(cards)) => render_history(ctx, &cards, None),
        // A notice stands in for whatever the page would have drawn, so an
        // empty list is enough for the two pages that take one.
        (Page::Search, Loaded::Notice(note)) => render_search(ctx, &[], Some(&note)),
        (Page::History, Loaded::Notice(note)) => render_history(ctx, &[], Some(&note)),
        (_, Loaded::Notice(note)) => notice(&note),
        (_, Loaded::Cards(cards)) => main_grid(ctx, &ctx.ui.layout.content, &cards),
        (page, other) => mismatch(Screen::List(page), &other),
    }
}

/// Report a payload that does not belong to the page being drawn.
fn mismatch(screen: Screen, loaded: &Loaded) {
    debug_assert!(false, "the load path handed {loaded:?} to {screen:?}");
}

#[cfg(test)]
mod tests;
