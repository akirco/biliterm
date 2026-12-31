//! Loading a user homepage: cache first, otherwise request it and present the
//! profile when the answer arrives.

use super::{present, spawn_answer};
use crate::App;
use crate::app::page::Generation;
use crate::domain::model::Loaded;
use crate::ui::page::{show_error, show_loading};
use std::rc::Rc;

pub(super) fn load(app: &App, force: bool, generation: Generation) {
    let Some(mid) = app.page.borrow().user_mid() else {
        return;
    };
    // A cached homepage for this user renders without a request.
    if !force && let Some(loaded) = app.cache.load_homepage(&mid) {
        present(app, &Rc::new(loaded));
        return;
    }

    show_loading(&app.tui, &app.ui);

    let backend = app.provider();
    let cache = app.cache.clone();
    let author_for_request = mid.clone();
    let author_for_cache = mid;
    let future = async move {
        let result = backend.user(author_for_request).await;
        // The write happens on the async thread, not on the UI thread.
        if let Ok(loaded @ Loaded::Profile(_)) = &result {
            cache.store_homepage(&author_for_cache, loaded);
        }
        result
    };
    spawn_answer(app, generation, future, |app, result| match result {
        Ok(loaded) => present(app, &Rc::new(loaded)),
        Err(error) => show_error(&app.tui, &app.ui, &error.to_string()),
    });
}
