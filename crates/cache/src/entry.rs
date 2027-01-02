//! The cache entry shapes stored as JSON, including the borrowed forms used
//! when writing a payload without cloning it.

use biliterm_core::model::page::PageTab;
use biliterm_core::model::{Card, Loaded, MessageLine, VideoDetail};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A page as it is stored on disk: the data plus when it was fetched.
#[derive(Serialize, Deserialize)]
pub struct CachedPage {
    pub loaded: Loaded,
    /// Unix seconds at which the page was fetched.
    pub at: u64,
    pub page_no: u32,
    pub keyword: String,
    pub tab: PageTab,
}

/// A page as it is written to disk: the same shape as [`CachedPage`], but
/// borrowing the payload so a cache write does not deep-clone it.
#[derive(Serialize)]
pub(super) struct CachedPageRecord<'a, L: Serialize> {
    pub(super) loaded: L,
    pub(super) at: u64,
    pub(super) page_no: u32,
    pub(super) keyword: &'a str,
    pub(super) tab: PageTab,
}

/// The borrowed form of [`Loaded::Video`] for [`crate::Cache::store_video`].
#[derive(Serialize)]
pub(super) enum VideoLoadedRecord<'a> {
    Video(&'a VideoDetail),
}

/// The borrowed form of [`Loaded::Cards`] for [`crate::Cache::store_cards`].
#[derive(Serialize)]
pub(super) enum CardsLoadedRecord<'a> {
    Cards(&'a [Arc<Card>]),
}

/// The message log of one conversation.
#[derive(Serialize, Deserialize)]
pub(super) struct ThreadEntry {
    pub(super) at: u64,
    pub(super) lines: Vec<MessageLine>,
}

/// The borrowed form of [`ThreadEntry`] for [`crate::Cache::store_thread`].
#[derive(Serialize)]
pub(super) struct ThreadEntryRecord<'a> {
    pub(super) at: u64,
    pub(super) lines: &'a [MessageLine],
}

/// The borrowed form of [`TrendingEntry`] for [`crate::Cache::store_trending`].
#[derive(Serialize)]
pub(super) struct TrendingEntryRecord<'a> {
    pub(super) at: u64,
    pub(super) keywords: &'a [String],
}

#[derive(Serialize, Deserialize)]
pub(super) struct TrendingEntry {
    pub(super) at: u64,
    pub(super) keywords: Vec<String>,
}
