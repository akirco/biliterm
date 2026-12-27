//! Loading a user homepage: cache first, otherwise request it and present the
//! profile when the answer arrives.

use super::{present, spawn_answer};
use crate::App;
use crate::app::page::Generation;
use crate::model::Loaded;
use crate::ui::{show_error, show_loading};
use std::rc::Rc;

pub(super) fn load(ctx: &App, force: bool, generation: Generation) {
    let Some(mid) = ctx.page.borrow().user_mid() else {
        return;
    };
    // A cached homepage for this user renders without a request.
    if !force && let Some(loaded) = ctx.cache.load_homepage(&mid) {
        present(ctx, &Rc::new(loaded));
        return;
    }

    show_loading(&ctx.tui, &ctx.ui);

    let backend = ctx.provider();
    let cache = ctx.cache.clone();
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
    spawn_answer(ctx, generation, future, |done, result| match result {
        Ok(loaded) => present(done, &Rc::new(loaded)),
        Err(error) => show_error(&done.tui, &done.ui, &error.to_string()),
    });
}
