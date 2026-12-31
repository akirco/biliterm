//! On-disk page cache.
//!
//! Pages are cached as one JSON file per page key under
//! `$XDG_CACHE_HOME/biliterm/pages` (falling back to `~/.cache`). Only the page
//! that is on screen is kept in memory: switching the sidebar loads the entry
//! back from disk, so a long session does not grow the heap page by page.
//!
//! The cache owns its directory, its TTL, and the key naming; callers ask for a
//! page, a video, or a conversation, not for a JSON file name. Key naming lives
//! in `keys` and file persistence in `store`.

mod entry;
mod keys;
mod store;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

use crate::model::page::{PageRequest, PageTab};
use crate::model::source::{AuthorId, ContentId};
use crate::model::{Card, Loaded, MessageLine, VideoDetail};
use crate::paths;
pub(super) use entry::CachedPage;
use entry::{
    CachedPageRecord, CardsLoadedRecord, ThreadEntry, ThreadEntryRecord, TrendingEntry,
    TrendingEntryRecord, VideoLoadedRecord,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};
use store::{ensure_schema, extend_if_fresh, now, read_in, remove_in, reset_expiry, write_in};

/// The default lifetime, used until the settings tab picks another one.
const DEFAULT_TTL_SECONDS: u64 = 60 * 60;

/// The on-disk cache. The directory is resolved once when the cache is opened,
/// so a single app session talks to one directory even when the environment
/// changes underneath it.
pub(crate) struct Cache {
    dir: Option<PathBuf>,
    ttl_seconds: AtomicU64,
}

impl Cache {
    /// Open the cache under the user's XDG cache directory.
    pub(crate) fn open() -> Self {
        let dir = paths::cache_dir();
        if let Some(dir) = &dir {
            ensure_schema(dir);
        }
        Self {
            dir,
            ttl_seconds: AtomicU64::new(DEFAULT_TTL_SECONDS),
        }
    }

    /// The cache lifetime in use.
    pub(crate) fn ttl(&self) -> Duration {
        Duration::from_secs(self.ttl_seconds.load(Ordering::Relaxed))
    }

    /// Choose the cache lifetime. The settings tab calls this, and the choice is
    /// written to the settings file, so the next launch starts with it.
    pub(crate) fn set_ttl(&self, seconds: u64) {
        self.ttl_seconds.store(seconds.max(1), Ordering::Relaxed);
    }

    fn is_fresh(&self, at: u64) -> bool {
        now().saturating_sub(at) < self.ttl_seconds.load(Ordering::Relaxed)
    }

    pub(crate) fn user_key(author: &AuthorId, page_no: u32) -> String {
        keys::user_key(author, page_no)
    }

    pub(crate) fn folder_key(media_id: i64, page_no: u32) -> String {
        keys::folder_key(media_id, page_no)
    }

    /// Read a sidebar page back, dropping it when it is expired, unreadable,
    /// or belongs to another request.
    pub(crate) fn load_page(&self, request: &PageRequest) -> Option<Loaded> {
        let key = keys::page_key(request);
        let page = self.load_entry(&key)?;
        if page.page_no != request.page_no
            || page.keyword != request.keyword
            || page.tab != request.tab
        {
            return None;
        }
        Some(page.loaded)
    }

    pub(crate) fn store_page(&self, request: &PageRequest, loaded: &Loaded) {
        let key = keys::page_key(request);
        let page = CachedPageRecord {
            loaded,
            at: now(),
            page_no: request.page_no,
            keyword: &request.keyword,
            tab: request.tab,
        };
        self.write_entry(&key, &page);
    }

    pub(crate) fn remove_page(&self, request: &PageRequest) {
        let key = keys::page_key(request);
        self.remove_key(&key);
    }

    pub(crate) fn load_homepage(&self, author: &AuthorId) -> Option<Loaded> {
        let page = self.load_entry(&keys::homepage_key(author))?;
        match page.loaded {
            Loaded::Profile(ref profile) if profile.uid == *author => Some(page.loaded),
            _ => None,
        }
    }

    pub(crate) fn store_homepage(&self, author: &AuthorId, loaded: &Loaded) {
        let page = CachedPageRecord {
            loaded,
            at: now(),
            page_no: 1,
            keyword: "",
            tab: PageTab::None,
        };
        self.write_entry(&keys::homepage_key(author), &page);
    }

    pub(crate) fn store_video(&self, detail: &VideoDetail) {
        let page = CachedPageRecord {
            loaded: VideoLoadedRecord::Video(detail),
            at: now(),
            page_no: 0,
            keyword: "",
            tab: PageTab::None,
        };
        self.write_entry(&keys::video_key(&detail.id), &page);
    }

    pub(crate) fn load_video(&self, id: &ContentId) -> Option<VideoDetail> {
        let page = self.load_entry(&keys::video_key(id))?;
        match page.loaded {
            Loaded::Video(detail) if detail.id == *id => Some(*detail),
            _ => None,
        }
    }

    pub(crate) fn reset_video_expiry(&self, id: &ContentId) {
        if let Some(dir) = self.dir() {
            reset_expiry(dir, &keys::video_key(id));
        }
    }

    pub(crate) fn extend_video_if_fresh(&self, id: &ContentId) {
        if let Some(dir) = self.dir() {
            extend_if_fresh(dir, &keys::video_key(id), self.ttl().as_secs());
        }
    }

    pub(crate) fn remove_video(&self, id: &ContentId) {
        self.remove_key(&keys::video_key(id));
    }

    pub(crate) fn load_cards(&self, key: &str) -> Option<Vec<Arc<Card>>> {
        match self.load_entry(key)?.loaded {
            Loaded::Cards(cards) => Some(cards),
            _ => None,
        }
    }

    pub(crate) fn store_cards(&self, key: &str, page_no: u32, cards: &[Arc<Card>]) {
        let page = CachedPageRecord {
            loaded: CardsLoadedRecord::Cards(cards),
            at: now(),
            page_no,
            keyword: "",
            tab: PageTab::None,
        };
        self.write_entry(key, &page);
    }

    pub(crate) fn remove_cards(&self, key: &str) {
        self.remove_key(key);
    }

    pub(crate) fn load_thread(&self, talker: i64) -> Option<Vec<MessageLine>> {
        let dir = self.dir()?;
        let key = keys::thread_key(talker);
        let entry: ThreadEntry = read_in(dir, &key)?;
        if !self.is_fresh(entry.at) {
            remove_in(dir, &key);
            return None;
        }
        Some(entry.lines)
    }

    pub(crate) fn store_thread(&self, talker: i64, lines: &[MessageLine]) {
        if let Some(dir) = self.dir() {
            write_in(
                dir,
                &keys::thread_key(talker),
                &ThreadEntryRecord { at: now(), lines },
            );
        }
    }

    pub(crate) fn remove_thread(&self, talker: i64) {
        self.remove_key(&keys::thread_key(talker));
    }

    pub(crate) fn load_trending(&self) -> Option<Vec<String>> {
        let dir = self.dir()?;
        let entry: TrendingEntry = read_in(dir, keys::TRENDING_KEY)?;
        if !self.is_fresh(entry.at) {
            remove_in(dir, keys::TRENDING_KEY);
            return None;
        }
        Some(entry.keywords)
    }

    pub(crate) fn store_trending(&self, keywords: &[String]) {
        if let Some(dir) = self.dir() {
            write_in(
                dir,
                keys::TRENDING_KEY,
                &TrendingEntryRecord {
                    at: now(),
                    keywords,
                },
            );
        }
    }

    pub(crate) fn prune(&self) {
        let Some(dir) = self.dir() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let now = now();
        let ttl_seconds = self.ttl().as_secs();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let expired = std::fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .is_none_or(|since| now.saturating_sub(since.as_secs()) >= ttl_seconds);
            if expired {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    pub(crate) fn clear(&self) {
        let Some(dir) = self.dir() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    fn load_entry(&self, key: &str) -> Option<CachedPage> {
        let dir = self.dir()?;
        let page: CachedPage = read_in(dir, key)?;
        if !self.is_fresh(page.at) {
            remove_in(dir, key);
            return None;
        }
        Some(page)
    }

    fn write_entry<T: Serialize>(&self, key: &str, page: &T) {
        if let Some(dir) = self.dir() {
            write_in(dir, key, page);
        }
    }

    fn remove_key(&self, key: &str) {
        if let Some(dir) = self.dir() {
            remove_in(dir, key);
        }
    }
}
