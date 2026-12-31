//! Loading a user homepage: cache first, otherwise request it and present the
//! profile when the answer arrives.

use super::{present, spawn_request};
use crate::App;
use crate::app::page::Generation;
use crate::model::Loaded;
use crate::ui::page::{show_error, show_loading};
use std::rc::Rc;

pub(super) fn load(app: &App, force: bool, generation: Generation) {
    let Some(author) = app.page.borrow().user_author() else {
        return;
    };
    // A cached homepage for this user renders without a request.
    if !force && let Some(loaded) = app.cache.load_homepage(&author) {
        present(app, &Rc::new(loaded));
        return;
    }

    show_loading(&app.tui, &app.ui);

    let backend = app.provider();
    let cache = app.cache.clone();
    let author_for_request = author.clone();
    let author_for_cache = author;
    let future = async move {
        let result = backend.user(author_for_request).await;
        // The write happens on the async thread, not on the UI thread.
        if let Ok(loaded @ Loaded::Profile(_)) = &result {
            cache.store_homepage(&author_for_cache, loaded);
        }
        result
    };
    spawn_request(app, generation, future, |app, result| match result {
        Ok(loaded) => present(app, &Rc::new(loaded)),
        Err(error) => show_error(&app.tui, &app.ui, &error.to_string()),
    });
}
