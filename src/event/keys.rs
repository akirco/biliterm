//! The page keys: what each one does, in one table.
//!
//! `mod` owns the wiring (which handler runs when, and what the dialogs
//! swallow); this module owns the actions themselves so the table can be read
//! on its own.

use crate::App;
use crate::action::Action;
use crate::app::load::refetch;
use crate::model::page::{Page, Screen};
use crate::ui::help;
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
    ("d", download_selected),
    ("shift+d", download_all),
    ("ctrl+space", queue_playlist),
    ("space", space),
    ("z", toggle_sidebar),
    ("r", refresh),
    ("shift+r", delete_selected),
    ("/", search),
    ("t", next_theme),
    ("b", toggle_style),
    ("left", grid_left),
    ("right", grid_right),
    ("g", scroll_top),
    ("shift+g", scroll_bottom),
];

/// The app a key acts on, cloned once per press so the actions do not each
/// borrow the event context.
pub(super) struct Keys {
    app: App,
}

impl Keys {
    pub(super) fn new(app: &App) -> Self {
        Self { app: app.clone() }
    }
}

fn quit(cx: &mut Cx<'_>, _keys: &Keys) {
    cx.quit();
}

fn escape(_cx: &mut Cx<'_>, keys: &Keys) {
    // A focused text field gives the focus up first: Escape should not close
    // the page out from under a comment that is being typed.
    if keys.app.ui.comment_focused() {
        keys.app.ui.focus_nav();
        return;
    }
    let screen = keys.app.screen();
    // On the search page the first Escape leaves a focused field; once the
    // field is not focused, Escape clears the results and shows the trending list.
    if screen == Screen::List(Page::Search) {
        if keys.app.ui.search_focused() {
            keys.app.ui.focus_nav();
            return;
        }
        if !keys.app.trending_search_open() {
            let _ = keys.app.ui.actions().send(Action::ClearSearch);
            return;
        }
    }
    match screen {
        Screen::Video => keys.app.close_video(),
        Screen::User => keys.app.close_user(),
        Screen::List(_) => keys.app.ui.focus_nav(),
    }
}

fn help_dialog(_cx: &mut Cx<'_>, keys: &Keys) {
    help::toggle(&keys.app.ui);
}

fn previous_upload_page(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.change_following_videos(-1);
}

fn next_upload_page(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.change_following_videos(1);
}

fn previous_page(_cx: &mut Cx<'_>, keys: &Keys) {
    if keys.app.trending_search_open()
        && crate::ui::turn_trending_page(&keys.app.view_context(), -1)
    {
        return;
    }
    // On the download page n/p scroll the list by a viewport instead of
    // turning an API page.
    if keys.app.screen() == Screen::List(Page::Download) && keys.app.ui.page_grid(false) {
        return;
    }
    keys.app.change_page(-1);
}

fn next_page(_cx: &mut Cx<'_>, keys: &Keys) {
    if keys.app.trending_search_open() && crate::ui::turn_trending_page(&keys.app.view_context(), 1)
    {
        return;
    }
    if keys.app.screen() == Screen::List(Page::Download) && keys.app.ui.page_grid(true) {
        return;
    }
    keys.app.change_page(1);
}

fn open_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    // Before a query is typed, the search page shows the trending list: Enter
    // runs the highlighted one instead of opening a card.
    if keys.app.trending_search_open()
        && let Some(word) = keys.app.ui.trending_picked()
    {
        let _ = keys.app.ui.actions().send(Action::SubmitSearch(word));
        return;
    }
    if let Some(card) = keys.app.ui.selected_card() {
        keys.app.open_video(card);
    }
}

fn download_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    if let Some(card) = keys.app.ui.selected_card() {
        let _ = keys
            .app
            .ui
            .actions()
            .send(Action::AddDownload(Box::new(card)));
    }
}

fn download_all(_cx: &mut Cx<'_>, keys: &Keys) {
    let cards = keys.app.ui.active_cards();
    let _ = keys.app.ui.actions().send(Action::AddDownloads(cards));
}

fn queue_playlist(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.ui.actions().send(Action::QueuePlaylist);
}

fn space(_cx: &mut Cx<'_>, keys: &Keys) {
    if keys.app.screen() == Screen::Video {
        keys.app.ui.toggle_play();
        return;
    }
    let _ = keys.app.ui.actions().send(Action::PlaySelected);
}

/// `z`: the next sidebar position, for this run only. The settings row is
/// what saves a position, so a quick look at another layout does not change
/// the next launch. The settings tab names the place, so it is redrawn.
fn toggle_sidebar(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.toggle_sidebar();
}

fn refresh(_cx: &mut Cx<'_>, keys: &Keys) {
    // The 已下载 tab has no server page to refresh; `r` deletes the selected
    // downloaded file and its record, like `Shift+R`.
    let downloaded = keys.app.screen() == Screen::List(Page::Download)
        && keys.app.page.borrow().download_tab() == 1;
    if downloaded {
        let _ = keys.app.ui.actions().send(Action::DeleteSelected);
        return;
    }
    refetch(&keys.app);
}

fn delete_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.ui.actions().send(Action::DeleteSelected);
}

fn search(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.go_to(Page::Search);
}

fn next_theme(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.next_theme();
}

fn toggle_style(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.toggle_style();
}

fn grid_left(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.ui.move_grid_horizontal(false);
}

fn grid_right(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.ui.move_grid_horizontal(true);
}

fn scroll_top(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.ui.scroll_top();
}

fn scroll_bottom(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.ui.scroll_bottom();
}
