//! The page keys: what each one does, in one table.
//!
//! `event` owns the wiring (which handler runs when, and what the dialogs
//! swallow); this module owns the actions themselves so the table can be read
//! on its own.

use crate::App;
use crate::action::Action;
use crate::model::Step;
use crate::model::page::{DownloadTab, Page, Screen};
use opentui::prelude::*;

/// What a page key does.
type Handler = fn(&mut Cx<'_>, &Keys);

/// The page keys, in the order they are tried.
pub(super) const BINDINGS: &[(&str, Handler)] = &[
    ("q", quit),
    ("escape", back_or_focus_sidebar),
    ("?", toggle_help),
    ("shift+p", previous_following_videos_page),
    ("shift+n", next_following_videos_page),
    ("p", previous_page),
    ("h", previous_page),
    ("n", next_page),
    ("l", next_page),
    ("enter", open_selected),
    ("d", download_selected),
    ("shift+d", download_all),
    ("ctrl+space", queue_playlist),
    ("space", toggle_play_or_play_selected),
    ("z", cycle_sidebar_position),
    ("r", refresh_page_or_delete_downloaded),
    ("shift+r", delete_selected),
    ("/", open_search),
    ("t", next_theme),
    ("b", toggle_style),
    ("left", move_grid_left),
    ("right", move_grid_right),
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

fn back_or_focus_sidebar(_cx: &mut Cx<'_>, keys: &Keys) {
    // A focused text field gives the focus up first: Escape should not close
    // the page out from under a comment that is being typed.
    if keys.app.comment_focused() {
        keys.app.focus_sidebar();
        return;
    }
    let screen = keys.app.screen();
    // On the search page the first Escape leaves a focused field; once the
    // field is not focused, Escape clears the results and shows the trending list.
    if screen == Screen::List(Page::Search) {
        if keys.app.search_focused() {
            keys.app.focus_sidebar();
            return;
        }
        if !keys.app.trending_search_open() {
            keys.app.send_action(Action::ClearSearch);
            return;
        }
    }
    match screen {
        Screen::Video => keys.app.close_video(),
        Screen::User => keys.app.close_user(),
        Screen::List(_) => keys.app.focus_sidebar(),
    }
}

fn toggle_help(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.toggle_help();
}

fn previous_following_videos_page(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.change_following_videos(Step::Back);
}

fn next_following_videos_page(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.change_following_videos(Step::Forward);
}

fn previous_page(_cx: &mut Cx<'_>, keys: &Keys) {
    if keys.app.trending_search_open() && keys.app.turn_trending_page(Step::Back) {
        return;
    }
    // On the download page n/p scroll the list by a viewport instead of
    // turning an API page.
    if keys.app.screen() == Screen::List(Page::Download) && keys.app.page_grid(Step::Back) {
        return;
    }
    keys.app.change_page(Step::Back);
}

fn next_page(_cx: &mut Cx<'_>, keys: &Keys) {
    if keys.app.trending_search_open() && keys.app.turn_trending_page(Step::Forward) {
        return;
    }
    if keys.app.screen() == Screen::List(Page::Download) && keys.app.page_grid(Step::Forward) {
        return;
    }
    keys.app.change_page(Step::Forward);
}

fn open_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    // Before a query is typed, the search page shows the trending list: Enter
    // runs the highlighted one instead of opening a card.
    if keys.app.trending_search_open()
        && let Some(word) = keys.app.trending_picked()
    {
        keys.app.send_action(Action::SubmitSearch(word));
        return;
    }
    if let Some(card) = keys.app.selected_card() {
        keys.app.open_video(card);
    }
}

fn download_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    if let Some(card) = keys.app.selected_card() {
        keys.app.send_action(Action::AddDownload(Box::new(card)));
    }
}

fn download_all(_cx: &mut Cx<'_>, keys: &Keys) {
    let cards = keys.app.active_cards();
    keys.app.send_action(Action::AddDownloads(cards));
}

fn queue_playlist(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.send_action(Action::QueuePlaylist);
}

fn toggle_play_or_play_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    if keys.app.screen() == Screen::Video {
        keys.app.toggle_play();
        return;
    }
    keys.app.send_action(Action::PlaySelected);
}

/// `z`: the next sidebar position, for this run only. The settings row is
/// what saves a position, so a quick look at another layout does not change
/// the next launch. The settings tab names the place, so it is redrawn.
fn cycle_sidebar_position(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.cycle_sidebar_position();
}

fn refresh_page_or_delete_downloaded(_cx: &mut Cx<'_>, keys: &Keys) {
    // The 已下载 tab has no server page to refresh; `r` deletes the selected
    // downloaded file and its record, like `Shift+R`.
    let downloaded = keys.app.screen() == Screen::List(Page::Download)
        && keys.app.download_tab() == DownloadTab::Downloaded;
    if downloaded {
        keys.app.send_action(Action::DeleteSelected);
        return;
    }
    keys.app.refetch();
}

fn delete_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.send_action(Action::DeleteSelected);
}

fn open_search(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.go_to(Page::Search);
}

fn next_theme(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.next_theme();
}

fn toggle_style(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.app.toggle_style();
}

fn move_grid_left(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.move_grid_horizontal(Step::Back);
}

fn move_grid_right(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.move_grid_horizontal(Step::Forward);
}

fn scroll_top(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.scroll_top();
}

fn scroll_bottom(_cx: &mut Cx<'_>, keys: &Keys) {
    let _ = keys.app.scroll_bottom();
}
