//! Controller-side loading for the split panes (followed users, favorite
//! folders, and message threads).
//!
//! The view draws the placeholder and supplies a fill callback; each page
//! branch reads its state, asks the shared fetch pipeline for data, and hands
//! the answer to the view on the UI thread.

mod favorites;
mod fetch;
mod following;
mod messages;

use crate::App;
use crate::domain::model::page::{Page, Screen};

/// Load the right pane of a split page after the page itself has been drawn.
pub(super) fn load_side_pane(app: &App) {
    let Some(right) = app.ui.split_right() else {
        return;
    };
    let screen = app.page.borrow().screen();
    match screen {
        Screen::List(Page::Following) => following::load(app, &right),
        Screen::List(Page::Favorites) => favorites::load(app, &right),
        Screen::List(Page::Messages) => messages::load(app, &right),
        _ => {}
    }
}
