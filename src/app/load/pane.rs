//! Controller-side loading for the split panes (followed users, favorite
//! folders, and message threads).
//!
//! The view draws the placeholder and supplies a fill callback; this module
//! checks the cache, asks the provider when needed, writes the answer back, and
//! hands the result to the view on the UI thread.

use crate::App;
use crate::api::ApiError;
use crate::cache::Cache;
use crate::model::page::{Page, Screen};
use crate::model::provider::AuthorId;
use crate::model::{Card, Loaded, MessageLine};
use crate::ui::ViewContext;
use opentui::prelude::View;
use std::future::Future;
use std::sync::Arc;

/// Where a card list comes from. This module derives the cache key, so a page
/// never has to know how entries are named.
#[derive(Clone)]
pub(crate) enum Cards {
    /// One user's uploads, from the 关注 pane.
    User { mid: AuthorId, page: u32 },
    /// One favorites folder's contents.
    Folder { media_id: i64, page: u32 },
}

impl Cards {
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
    let target_done = target.clone();
    super::spawn_answer(app, generation, future, move |base, result| {
        fill(
            &base.view_context(),
            &target_done,
            result.map_err(String::from),
        );
    });
}

/// Fill a pane with a card list, from the cache when it is there.
pub(crate) fn cards<Fut, F>(app: &App, target: &View, source: &Cards, fetch: Fut, fill: F)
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
pub(crate) fn thread<Fut, F>(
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

/// Load the right pane of a split page after the page itself has been drawn.
pub(super) fn load_side_pane(app: &App) {
    let Some(right) = app
        .ui
        .lists
        .split_panels
        .borrow()
        .as_ref()
        .map(|(_, right)| right.clone())
    else {
        return;
    };
    let screen = app.page.borrow().screen();
    match screen {
        Screen::List(Page::Following) => {
            let (mid, name, sign, page) = {
                let page_state = app.page.borrow();
                let Some(loaded) = page_state.loaded() else {
                    return;
                };
                let Loaded::Following(users, _) = loaded.as_ref() else {
                    return;
                };
                let Some(mid) = page_state.following_mid() else {
                    return;
                };
                let Some(user) = users.iter().find(|user| user.mid == mid) else {
                    return;
                };
                (
                    mid,
                    user.name.clone(),
                    user.sign.clone(),
                    page_state.following_page(),
                )
            };
            let backend = app.provider();
            let source = Cards::User {
                mid: mid.clone(),
                page,
            };
            let mid_for_request = mid.clone();
            cards(
                app,
                &right,
                &source,
                async move { backend.user_videos(mid_for_request, page).await },
                move |ctx, target, result| {
                    crate::ui::fill_user_videos(ctx, target, &mid, &name, &sign, result);
                },
            );
        }
        Screen::List(Page::Favorites) => {
            let (media_id, page) = {
                let page_state = app.page.borrow();
                let Some(loaded) = page_state.loaded() else {
                    return;
                };
                let Loaded::Favorites(folders) = loaded.as_ref() else {
                    return;
                };
                let Some(media_id) = page_state.favorite_media_id() else {
                    return;
                };
                if !folders.iter().any(|folder| folder.media_id == media_id) {
                    return;
                }
                (media_id, page_state.favorite_page())
            };
            let backend = app.provider();
            let source = Cards::Folder { media_id, page };
            cards(
                app,
                &right,
                &source,
                async move { backend.folder_items(media_id, page).await },
                move |ctx, target, result| {
                    crate::ui::fill_folder_items(ctx, target, result);
                },
            );
        }
        Screen::List(Page::Messages) => {
            let thread = {
                let page_state = app.page.borrow();
                if page_state.message_tab() != 0 {
                    return;
                }
                let Some(thread) = page_state.message() else {
                    return;
                };
                thread
            };
            let backend = app.provider();
            let fill_thread = thread.clone();
            let talker = thread.talker;
            self::thread(
                app,
                &right,
                talker,
                false,
                async move { backend.messages(talker).await },
                move |ctx, target, result| {
                    crate::ui::fill_thread(ctx, target, &fill_thread, result);
                },
            );
        }
        _ => {}
    }
}
