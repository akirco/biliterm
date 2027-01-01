//! Loading the current screen: cache first, fetch otherwise, then draw.
//!
//! It reads the screen and page number from the app state, serves the cached
//! page when it is fresh, and otherwise asks the provider and draws the answer.
//! The page generation drops an answer for a screen the user already left.

mod list;
pub(crate) mod pane;
mod user;
mod video;
pub(crate) mod video_extras;

use crate::App;
use crate::app::page::Generation;
use crate::model::Loaded;
use crate::model::page::{Page, PageTab, Screen};
use crate::ui::page::render;
use opentui::prelude::*;
use std::future::Future;
use std::rc::Rc;

/// Spawn an answer on the UI thread and hand it to \`done\` only when it still
/// belongs to the screen generation that asked for it.
pub(super) fn spawn_request<T, E, Fut, F>(app: &App, generation: Generation, future: Fut, done: F)
where
    T: Send + 'static,
    E: Send + 'static,
    Fut: Future<Output = Result<T, E>> + Send + 'static,
    F: FnOnce(&App, Result<T, E>) + 'static,
{
    let done_app = app.weak();
    let _ = app.tui.spawn(future, move |_cx, result| {
        let Some(app) = done_app.upgrade() else {
            return;
        };
        if !app.page.borrow().is_current(generation) {
            return;
        }
        done(&app, result);
    });
}

/// Debounce a side-list selection: a fast wheel scroll crosses many rows, so
/// only the row it stops on triggers a page load.
pub(crate) fn debounce_reload(app: &App, screen: Screen) {
    if let Some(timer) = app.ui.replace_list_timer(None) {
        app.tui.cancel_timer(timer);
    }
    let weak = app.weak();
    let ui = app.ui.clone();
    let timer = app
        .tui
        .set_timeout(std::time::Duration::from_millis(150), move |_cx| {
            ui.replace_list_timer(None);
            if let Some(app) = weak.upgrade() {
                let same_screen = app.page.borrow().screen() == screen;
                if same_screen {
                    load_screen(&app);
                }
            }
        });
    app.ui.replace_list_timer(Some(timer));
}

/// Record the selection a freshly loaded list page implies, normalize the selection,
/// and draw it with a fresh read-only view context.
pub(crate) fn present(app: &App, loaded: &Rc<Loaded>) {
    {
        let mut page = app.page.borrow_mut();
        page.normalize_selection(loaded);
        page.remember_loaded(loaded.clone());
    }
    let seed_video = matches!(loaded.as_ref(), Loaded::Video(detail) if detail.cid == 0);
    let view = app.view_context();
    render(&view, loaded);
    pane::load_side_pane(app);
    let screen = app.page.borrow().screen();
    app.ui.restore_grid_position(screen);
    if seed_video {
        video_extras::spawn_current(app);
    }
}

/// Render a page: serve it from the cache when it is there, otherwise fetch it
/// and draw it when the answer arrives.
pub(crate) fn load_screen(app: &App) {
    load_screen_inner(app, false);
}

/// Fetch the page again, ignoring the cache.
pub(crate) fn refetch_screen(app: &App) {
    load_screen_inner(app, true);
}

fn load_screen_inner(app: &App, force: bool) {
    let (screen, page_no, keyword, tab) = {
        let page_state = app.page.borrow();
        let tab = match page_state.screen() {
            Screen::List(Page::Messages) => PageTab::Messages(page_state.message_tab()),
            Screen::List(Page::History) => PageTab::History(page_state.history_tab()),
            _ => PageTab::None,
        };
        (
            page_state.screen(),
            page_state.page_no(),
            page_state.keyword().to_string(),
            tab,
        )
    };
    let generation = app.page.borrow_mut().next_generation();

    crate::ui::page::clear_content(&app.ui);
    match screen {
        Screen::Video => video::load(app, force),
        Screen::User => user::load(app, force, generation),
        Screen::List(_) => list::load(app, force, generation, screen, page_no, keyword, tab),
    }
}

/// Redraw the current card page after the terminal width changed, without
/// fetching again.
pub(crate) fn layout_changed(app: &App, width: u32) {
    app.ui.set_viewport_width(width);
    let loaded = {
        let page_state = app.page.borrow();
        if page_state.screen() == Screen::User {
            let Some(loaded) = page_state.loaded() else {
                return;
            };
            loaded
        } else {
            let Some(page) = page_state.screen().list() else {
                return;
            };
            if !matches!(
                page,
                Page::Recommend
                    | Page::Popular
                    | Page::Search
                    | Page::History
                    | Page::Following
                    | Page::Favorites
                    | Page::Download
                    | Page::Mine
            ) || page_state.loaded_page() != Some(page)
            {
                return;
            }
            let Some(loaded) = page_state.loaded() else {
                return;
            };
            loaded
        }
    };
    present(app, &loaded);
}
