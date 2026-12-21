//! Filling a pane: cache first, fetch otherwise, then draw.
//!
//! Every side pane follows the same template: read the cache entry, and when
//! it is missing show a placeholder and fetch; the answer is written back and
//! drawn only if the page has not moved on meanwhile. The two fillers below
//! differ only in their payload, so the template is written once, in
//! [`fill_pane`].
//!
//! The cache keys live here as well: a page says "user 42, page 3", not
//! `user-42-3`, so nothing above this module knows how entries are named.

use crate::App;
use crate::cache::Cache;
use crate::model::{Card, MessageLine};
use opentui::prelude::App as Tui;
use opentui::prelude::*;
use std::future::Future;
use std::ops::Deref;

/// The page a pane lives in: the shared handles, plus the view it fills.
///
/// It derefs to [`App`], so a pane reads `pane.tui`, `pane.page`, and
/// `pane.ui` like any other caller, and `target` is the only new field.
#[derive(Clone)]
pub(crate) struct Pane {
    pub base: App,
    pub target: View,
}

impl Deref for Pane {
    type Target = App;

    fn deref(&self) -> &App {
        &self.base
    }
}

impl Pane {
    /// The pane on `ctx` that fills `target`.
    pub fn new(ctx: &App, target: &View) -> Self {
        Self {
            base: ctx.clone(),
            target: target.clone(),
        }
    }
}

/// Where a card list comes from. This module derives the cache key, so a page
/// never has to know how entries are named.
#[derive(Clone)]
pub(crate) enum Cards {
    /// One user's uploads, from the 关注 pane.
    User { mid: i64, page: u32 },
    /// One favorites folder's contents.
    Folder { media_id: i64, page: u32 },
}

impl Cards {
    /// The entry this list is stored under.
    fn key(&self) -> String {
        match self {
            Self::User { mid, page } => Cache::user_key(*mid, *page),
            Self::Folder { media_id, page } => Cache::folder_key(*media_id, *page),
        }
    }

    fn page_no(&self) -> u32 {
        match self {
            Self::User { page, .. } | Self::Folder { page, .. } => *page,
        }
    }
}

/// How one payload is cached: the key it lives under, how to read it back, and
/// how to write an answer out.
struct Slot<R, W> {
    read: R,
    write: W,
}

/// The template every pane load follows.
///
/// `fill` runs either way: with the cached entry, or with the answer. It is
/// never called for an answer the page has already moved on from.
fn fill_pane<T, R, W, P, F, Fut>(
    pane: &Pane,
    slot: Slot<R, W>,
    skip_cache: bool,
    placeholder: P,
    fetch: Fut,
    fill: F,
) where
    T: Send + 'static,
    R: Fn(&Cache) -> Option<T>,
    W: Fn(&Cache, &T) + Send + 'static,
    P: FnOnce(&Tui, &View),
    Fut: Future<Output = Result<T, String>> + Send + 'static,
    F: Fn(&Pane, Result<T, String>) + 'static,
{
    let app = pane.tui.clone();
    // The pane switched away from must not be overwritten by its own answer.
    // A pane is part of the page it is drawn in, so it shares the page's
    // generation: switching pages discards the pending answer.
    let generation = pane.page.borrow_mut().generation.next();
    if !skip_cache && let Some(cached) = (slot.read)(&pane.cache) {
        fill(pane, Ok(cached));
        return;
    }
    pane.target.clear();
    placeholder(&app, &pane.target);

    let cache = pane.cache.clone();
    let write = slot.write;
    let future = async move {
        let result = fetch.await;
        if let Ok(value) = &result {
            write(&cache, value);
        }
        result
    };
    let base_done = pane.base.weak();
    let page_done = pane.page.clone();
    let target_done = pane.target.clone();
    let _ = app.spawn(future, move |_cx, result| {
        if !page_done.borrow().generation.is_current(generation) {
            return;
        }
        let Some(base) = base_done.upgrade() else {
            return;
        };
        let pane = Pane {
            base,
            target: target_done,
        };
        fill(&pane, result);
    });
}

/// Fill a pane with a card list, from the cache when it is there.
pub(crate) fn cards<F, Fut, P>(pane: &Pane, source: &Cards, placeholder: P, fetch: Fut, fill: F)
where
    P: FnOnce(&Tui, &View),
    Fut: Future<Output = Result<Vec<Card>, String>> + Send + 'static,
    F: Fn(&Pane, Result<Vec<Card>, String>) + 'static,
{
    let page_no = source.page_no();
    let key = source.key();
    let source_key = key.clone();
    let slot = Slot {
        read: move |cache: &Cache| cache.load_cards(&key),
        write: move |cache: &Cache, cards: &Vec<Card>| {
            cache.store_cards(&source_key, page_no, cards)
        },
    };
    fill_pane(pane, slot, false, placeholder, fetch, fill);
}

/// Fill a pane with one conversation's message log.
///
/// `skip_cache` is for the reload after sending: the new message is not in the
/// cached log, so that one has to be fetched again.
pub(crate) fn thread<F, Fut, P>(
    pane: &Pane,
    talker: i64,
    skip_cache: bool,
    placeholder: P,
    fetch: Fut,
    fill: F,
) where
    P: FnOnce(&Tui, &View),
    Fut: Future<Output = Result<Vec<MessageLine>, String>> + Send + 'static,
    F: Fn(&Pane, Result<Vec<MessageLine>, String>) + 'static,
{
    let slot = Slot {
        read: move |cache: &Cache| cache.load_thread(talker),
        write: move |cache: &Cache, lines: &Vec<MessageLine>| cache.store_thread(talker, lines),
    };
    fill_pane(pane, slot, skip_cache, placeholder, fetch, fill);
}
