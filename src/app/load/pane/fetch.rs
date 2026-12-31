//! Shared cache-then-fetch pipeline for a split page's right pane.

use crate::App;
use crate::domain::model::source::AuthorId;
use crate::domain::model::{Card, MessageLine};
use crate::infra::api::ApiError;
use crate::infra::cache::Cache;
use crate::ui::view::ViewContext;
use opentui::prelude::View;
use std::future::Future;
use std::sync::Arc;

/// Where a card list comes from. This module derives the cache key, so a page
/// never has to know how entries are named.
#[derive(Clone)]
pub(super) enum CardSource {
    /// One user's uploads, from the 关注 pane.
    User { mid: AuthorId, page: u32 },
    /// One favorites folder's contents.
    Folder { media_id: i64, page: u32 },
}

impl CardSource {
    fn key(&self) -> String {
        match self {
            Self::User { mid, page } => Cache::user_key(mid, *page),
            Self::Folder { media_id, page } => Cache::folder_key(*media_id, *page),
        }
    }

    fn page_no(&self) -> u32 {
        match self {
            Self::User { page, .. } | Self::Folder { page, .. } => *page,
        }
    }
}

fn fill_async<T, R, W, F, Fut>(
    app: &App,
    target: &View,
    skip_cache: bool,
    read: R,
    write: W,
    fetch: Fut,
    fill: F,
) where
    T: Send + 'static,
    R: Fn(&Cache) -> Option<T> + 'static,
    W: Fn(&Cache, T) -> T + Send + 'static,
    Fut: Future<Output = Result<T, ApiError>> + Send + 'static,
    F: Fn(&ViewContext, &View, Result<T, String>) + 'static,
{
    // A pane is part of the page it is drawn in, so it shares the page's
    // generation: switching pages discards the pending answer.
    let generation = app.page.borrow_mut().next_generation();
    if !skip_cache && let Some(cached) = read(&app.cache) {
        fill(&app.view_context(), target, Ok(cached));
        return;
    }

    let cache = app.cache.clone();
    let future = async move {
        match fetch.await {
            Ok(value) => Ok(write(&cache, value)),
            Err(error) => Err(error),
        }
    };
    let target_for_fill = target.clone();
    super::super::spawn_answer(app, generation, future, move |app, result| {
        fill(
            &app.view_context(),
            &target_for_fill,
            result.map_err(String::from),
        );
    });
}

/// Fill a pane with a card list, from the cache when it is there.
pub(super) fn cards<Fut, F>(app: &App, target: &View, source: &CardSource, fetch: Fut, fill: F)
where
    Fut: Future<Output = Result<Vec<Card>, ApiError>> + Send + 'static,
    F: Fn(&ViewContext, &View, Result<Vec<Arc<Card>>, String>) + 'static,
{
    let page_no = source.page_no();
    let key = source.key();
    let read_key = key.clone();
    let write_key = key;
    let read = move |cache: &Cache| cache.load_cards(&read_key);
    let write = move |cache: &Cache, cards: Vec<Arc<Card>>| {
        cache.store_cards(&write_key, page_no, &cards);
        cards
    };
    let fetch = async move {
        fetch
            .await
            .map(|cards| cards.into_iter().map(Arc::new).collect::<Vec<Arc<Card>>>())
    };
    fill_async(app, target, false, read, write, fetch, fill);
}

/// Fill a pane with one conversation's message log.
pub(super) fn thread<Fut, F>(
    app: &App,
    target: &View,
    talker: i64,
    skip_cache: bool,
    fetch: Fut,
    fill: F,
) where
    Fut: Future<Output = Result<Vec<MessageLine>, ApiError>> + Send + 'static,
    F: Fn(&ViewContext, &View, Result<Vec<MessageLine>, String>) + 'static,
{
    let read = move |cache: &Cache| cache.load_thread(talker);
    let write = move |cache: &Cache, lines: Vec<MessageLine>| {
        cache.store_thread(talker, &lines);
        lines
    };
    fill_async(app, target, skip_cache, read, write, fetch, fill);
}
