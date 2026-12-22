//! The page keys: what each one does, in one table.
//!
//! `mod` owns the wiring (which handler runs when, and what the dialogs
//! swallow); this module owns the actions themselves so the table can be read
//! on its own.

use crate::App;
use crate::app::load::refetch;
use crate::model::page::{Page, Screen};
use crate::ui::dialogs::help;
use crate::ui::state::Action;
use opentui::prelude::*;

/// What a page key does.
type Handler = fn(&mut Cx<'_>, &Keys);

/// The page keys, in the order they are tried.
pub(super) const BINDINGS: &[(&str, Handler)] = &[
    ("q", quit),
    ("escape", escape),
    ("?", help_dialog),
    ("shift+p", previous_upload_page),
    ("shift+n", next_upload_page),
    ("p", previous_page),
    ("h", previous_page),
    ("n", next_page),
    ("l", next_page),
    ("enter", open_selected),
    ("ctrl+space", queue_playlist),
    ("space", space),
    ("z", toggle_sidebar),
    ("r", refresh),
    ("/", search),
    ("t", next_theme),
    ("b", toggle_style),
    ("left", grid_left),
    ("right", grid_right),
];

/// The app a key acts on, cloned once per press so the actions do not each
/// borrow the event context.
pub(super) struct Keys {
    ctx: App,
}

impl Keys {
    pub(super) fn new(ctx: &App) -> Self {
        Self { ctx: ctx.clone() }
    }
}

fn quit(cx: &mut Cx<'_>, _keys: &Keys) {
    cx.quit();
}

fn escape(_cx: &mut Cx<'_>, keys: &Keys) {
    // A focused text field gives the focus up first: Escape should not close
    // the page out from under a comment that is being typed.
    let typing = keys
        .ctx
        .ui
        .detail
        .content
        .comment_input
        .borrow()
        .as_ref()
        .is_some_and(|input| input.is_focused());
    if typing {
        keys.ctx.ui.layout.nav.focus();
        return;
    }
    let screen = keys.ctx.page.borrow().screen;
    // On the search page the first Escape leaves a focused field; once the
    // field is not focused, Escape clears the results and shows the hot list.
    if screen == Screen::List(Page::Search) {
        let typing_search = keys
            .ctx
            .ui
            .search_input
            .borrow()
            .as_ref()
            .is_some_and(|input| input.is_focused());
        if typing_search {
            keys.ctx.ui.layout.nav.focus();
            return;
        }
        if !keys.ctx.page.borrow().keyword.is_empty() {
            let _ = keys.ctx.ui.actions.send(Action::ClearSearch);
            return;
        }
    }
    match screen {
        Screen::Video => keys.ctx.close_video(),
        Screen::User => keys.ctx.close_user(),
        Screen::List(_) => keys.ctx.ui.layout.nav.focus(),
    }
}

fn help_dialog(_cx: &mut Cx<'_>, keys: &Keys) {
    help::toggle(&keys.ctx.ui);
}

fn previous_upload_page(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.change_following_videos(-1);
}

fn next_upload_page(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.change_following_videos(1);
}

fn hot_search_open(keys: &Keys) -> bool {
    let page = keys.ctx.page.borrow();
    page.screen == Screen::List(Page::Search) && page.keyword.is_empty()
}

fn previous_page(_cx: &mut Cx<'_>, keys: &Keys) {
    if hot_search_open(keys) && crate::ui::pages::turn_hot_page(&keys.ctx.view_context(), -1) {
        return;
    }
    keys.ctx.change_page(-1);
}

fn next_page(_cx: &mut Cx<'_>, keys: &Keys) {
    if hot_search_open(keys) && crate::ui::pages::turn_hot_page(&keys.ctx.view_context(), 1) {
        return;
    }
    keys.ctx.change_page(1);
}

fn open_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    // Before a query is typed, the search page shows the trending list: Enter
    // runs the highlighted one instead of opening a card.
    {
        let page = keys.ctx.page.borrow();
        if page.screen == Screen::List(Page::Search) && page.keyword.is_empty() {
            let word = keys.ctx.ui.hot.borrow().picked.clone();
            drop(page);
            if let Some(word) = word {
                let _ = keys.ctx.ui.actions.send(Action::SubmitSearch(word));
                return;
            }
        }
    }
    let card = keys
        .ctx
        .ui
        .lists
        .active_grid
        .borrow()
        .as_ref()
        .and_then(|grid| grid.selected_card().cloned());
    if let Some(card) = card {
        keys.ctx.open_video(card);
    }
}

fn queue_playlist(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.ctx.ui.actions.send(Action::QueuePlaylist);
}

fn space(_cx: &mut Cx<'_>, keys: &Keys) {
    if keys.ctx.page.borrow().screen == Screen::Video {
        keys.ctx.toggle_playback();
        return;
    }
    let _ = keys.ctx.ui.actions.send(Action::PlaySelected);
}

/// `z`: the next sidebar position, for this run only. The settings row is
/// what saves a position, so a quick look at another layout does not change
/// the next launch. The settings tab names the place, so it is redrawn.
fn toggle_sidebar(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.toggle_sidebar();
}

fn refresh(_cx: &mut Cx<'_>, keys: &Keys) {
    refetch(&keys.ctx);
}

fn search(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.go_to(Page::Search);
}

fn next_theme(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.next_theme();
}

fn toggle_style(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.toggle_style();
}

fn grid_left(_cx: &mut Cx<'_>, keys: &Keys) {
    if let Some(grid) = keys.ctx.ui.lists.active_grid.borrow().as_ref() {
        grid.move_left();
    }
}

fn grid_right(_cx: &mut Cx<'_>, keys: &Keys) {
    if let Some(grid) = keys.ctx.ui.lists.active_grid.borrow().as_ref() {
        grid.move_right();
    }
}
