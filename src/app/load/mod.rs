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
use crate::model::page::{Page, Screen};
use crate::ui::render;
use opentui::prelude::*;
use std::future::Future;
use std::rc::Rc;

/// Spawn an answer on the UI thread and hand it to \`done\` only when it still
/// belongs to the screen generation that asked for it.
pub(super) fn spawn_answer<T, E, Fut, F>(ctx: &App, generation: Generation, future: Fut, done: F)
where
    T: Send + 'static,
    E: Send + 'static,
    Fut: Future<Output = Result<T, E>> + Send + 'static,
    F: FnOnce(&App, Result<T, E>) + 'static,
{
    let done_app = ctx.weak();
    let _ = ctx.tui.spawn(future, move |_cx, result| {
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
    let timer_slot = app.ui.lists.list_timer.clone();
    if let Some(timer) = timer_slot.borrow_mut().take() {
        app.tui.cancel_timer(timer);
    }
    let weak = app.weak();
    let slot = timer_slot.clone();
    let timer = app
        .tui
        .set_timeout(std::time::Duration::from_millis(150), move |_cx| {
            slot.borrow_mut().take();
            if let Some(base) = weak.upgrade() {
                let same_screen = base.page.borrow().screen() == screen;
                if same_screen {
                    load(&base);
                }
            }
        });
    *timer_slot.borrow_mut() = Some(timer);
}

/// Record the selection a freshly loaded list page implies, normalize the selection,
/// and draw it with a fresh read-only view context.
pub(crate) fn present(ctx: &App, loaded: &Rc<Loaded>) {
    {
        let mut page = ctx.page.borrow_mut();
        page.normalize_selection(loaded);
        page.remember_loaded(loaded.clone());
    }
    let seed_video = matches!(loaded.as_ref(), Loaded::Video(detail) if detail.cid == 0);
    let view = ctx.view_context();
    render(&view, loaded);
    pane::load_side_pane(ctx);
    if seed_video {
        video_extras::spawn_current(ctx);
    }
}

/// Show the loading placeholder in the content pane.
fn show_loading(ctx: &App) {
    ctx.ui
        .layout
        .content
        .add(&Text::new(&ctx.tui, "加载中…").fg(ctx.tui.theme().muted));
}

/// Show a load failure in the content pane.
fn show_error(ctx: &App, error: &str) {
    ctx.ui.layout.content.clear();
    ctx.ui
        .layout
        .content
        .add(&Text::new(&ctx.tui, format!("加载失败：{error}")).fg(ctx.tui.theme().error));
}

/// Render a page: serve it from the cache when it is there, otherwise fetch it
/// and draw it when the answer arrives.
pub(crate) fn load(ctx: &App) {
    load_inner(ctx, false);
}

/// Fetch the page again, ignoring the cache.
pub(crate) fn refetch(ctx: &App) {
    load_inner(ctx, true);
}

fn load_inner(ctx: &App, force: bool) {
    let (screen, page_no, keyword, tab) = {
        let page_state = ctx.page.borrow();
        let tab = match page_state.screen() {
            Screen::List(Page::Messages) => page_state.message_tab(),
            _ => page_state.history_tab(),
        };
        (
            page_state.screen(),
            page_state.page_no(),
            page_state.keyword().to_string(),
            tab,
        )
    };
    let generation = ctx.page.borrow_mut().next_generation();

    ctx.ui.layout.content.clear();
    match screen {
        Screen::Video => video::load(ctx, force),
        Screen::User => user::load(ctx, force, generation),
        Screen::List(_) => list::load(ctx, force, generation, screen, page_no, keyword, tab),
    }
}
