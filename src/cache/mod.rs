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

mod keys;
mod store;

use crate::model::page::{PageRequest, PageTab};
use crate::model::source::{AuthorId, ContentId};
use crate::model::{Card, Loaded, MessageLine, VideoDetail};
use crate::paths;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};
use store::{ensure_schema, now, read_in, remove_in, restart_in, touch_in, write_in};

/// The default lifetime, used until the settings tab picks another one.
const DEFAULT_TTL_SECONDS: u64 = 60 * 60;

/// A page as it is stored on disk: the data plus when it was fetched.
#[derive(Serialize, Deserialize)]
pub(crate) struct CachedPage {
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
struct CachedPageRef<'a, L: Serialize> {
    loaded: L,
    at: u64,
    page_no: u32,
    keyword: &'a str,
    tab: PageTab,
}

/// The borrowed form of [`Loaded::Video`] for [`Cache::store_video`].
#[derive(Serialize)]
enum VideoLoadedRef<'a> {
    Video(&'a VideoDetail),
}

/// The borrowed form of [`Loaded::Cards`] for [`Cache::store_cards`].
#[derive(Serialize)]
enum CardsLoadedRef<'a> {
    Cards(&'a [Arc<Card>]),
}

/// The message log of one conversation.
#[derive(Serialize, Deserialize)]
struct ThreadEntry {
    at: u64,
    lines: Vec<MessageLine>,
}

/// The borrowed form of [`ThreadEntry`] for [`Cache::store_thread`].
#[derive(Serialize)]
struct ThreadEntryRef<'a> {
    at: u64,
    lines: &'a [MessageLine],
}

/// The borrowed form of [`TrendingEntry`] for [`Cache::store_trending`].
#[derive(Serialize)]
struct TrendingEntryRef<'a> {
    at: u64,
    keywords: &'a [String],
}

#[derive(Serialize, Deserialize)]
struct TrendingEntry {
    at: u64,
    keywords: Vec<String>,
}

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

    /// A cache rooted at `dir`, for tests.
    #[cfg(test)]
    fn in_dir(dir: PathBuf) -> Self {
        ensure_schema(&dir);
        Self {
            dir: Some(dir),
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

    fn fresh(&self, at: u64) -> bool {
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
        let page = CachedPageRef {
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
        let page = CachedPageRef {
            loaded,
            at: now(),
            page_no: 1,
            keyword: "",
            tab: PageTab::None,
        };
        self.write_entry(&keys::homepage_key(author), &page);
    }

    pub(crate) fn store_video(&self, detail: &VideoDetail) {
        let page = CachedPageRef {
            loaded: VideoLoadedRef::Video(detail),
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

    pub(crate) fn restart_video(&self, id: &ContentId) {
        if let Some(dir) = self.dir() {
            restart_in(dir, &keys::video_key(id));
        }
    }

    pub(crate) fn touch_video(&self, id: &ContentId) {
        if let Some(dir) = self.dir() {
            touch_in(dir, &keys::video_key(id), self.ttl().as_secs());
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
        let page = CachedPageRef {
            loaded: CardsLoadedRef::Cards(cards),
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
        if !self.fresh(entry.at) {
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
                &ThreadEntryRef { at: now(), lines },
            );
        }
    }

    pub(crate) fn remove_thread(&self, talker: i64) {
        self.remove_key(&keys::thread_key(talker));
    }

    pub(crate) fn load_trending(&self) -> Option<Vec<String>> {
        let dir = self.dir()?;
        let entry: TrendingEntry = read_in(dir, keys::TRENDING_KEY)?;
        if !self.fresh(entry.at) {
            remove_in(dir, keys::TRENDING_KEY);
            return None;
        }
        Some(entry.keywords)
    }

    #[cfg(test)]
    pub(crate) fn remove_trending(&self) {
        self.remove_key(keys::TRENDING_KEY);
    }

    pub(crate) fn store_trending(&self, keywords: &[String]) {
        if let Some(dir) = self.dir() {
            write_in(
                dir,
                keys::TRENDING_KEY,
                &TrendingEntryRef {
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
        if !self.fresh(page.at) {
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

#[cfg(test)]
mod tests {
    use super::store::path_in;
    use super::*;
    use crate::cache::keys;
    use crate::model::page::Page;

    fn request(page: Page, page_no: u32, keyword: &str, tab: PageTab) -> PageRequest {
        PageRequest {
            page,
            page_no,
            keyword: keyword.to_string(),
            tab,
        }
    }

    fn test_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("biliterm-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn stores_reloads_and_expires_a_page() {
        let dir = test_dir("basic");
        let cache = Cache::in_dir(dir.clone());

        let req = request(Page::Popular, 2, "", PageTab::None);
        assert!(cache.load_page(&req).is_none());

        let card = Card {
            id: ContentId::bilibili("BV1xx411c7mD", 1),
            author_id: AuthorId::bilibili(2),
            title: "标题".to_string(),
            author: "up".to_string(),
            cover: "https://example.com/c.jpg".to_string(),
            play: Some(10_000),
            duration: 10,
        };
        cache.store_page(&req, &Loaded::Cards(vec![card.into()]));

        let back = cache
            .load_page(&req)
            .expect("a stored page should load back");
        match back {
            Loaded::Cards(cards) => assert_eq!(cards[0].title, "标题"),
            _ => panic!("wrong variant"),
        }
        assert!(cache.load_entry("popular-2").is_some());

        let page = cache.load_entry("popular-2").unwrap();
        let stale = CachedPage { at: 0, ..page };
        cache.write_entry("popular-2", &stale);
        assert!(cache.load_page(&req).is_none());
        assert!(!path_in(&dir, "popular-2").exists());

        let cards_key = Cache::user_key(&AuthorId::bilibili(42), 1);
        assert_eq!(cards_key, "user-bilibili-42-1");
        cache.store_cards(&cards_key, 1, &[]);
        assert_eq!(
            cache.load_cards(&cards_key).map(|cards| cards.len()),
            Some(0)
        );
        assert_eq!(Cache::folder_key(7, 3), "folder-7-3");

        cache.store_thread(
            9,
            &[MessageLine {
                outgoing: true,
                text: "在吗".to_string(),
            }],
        );
        let lines = cache.load_thread(9).expect("the log should load back");
        assert_eq!(lines.len(), 1);
        assert!(lines[0].outgoing);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_cache_lifetime_starts_at_an_hour() {
        let cache = Cache::in_dir(test_dir("ttl"));
        assert_eq!(cache.ttl(), Duration::from_secs(60 * 60));
    }

    #[test]
    fn a_bvid_cannot_escape_the_cache_directory() {
        assert_eq!(
            keys::video_key(&ContentId::bilibili("BV1xx411c7mD", 1)),
            "video-bilibili-BV1xx411c7mD"
        );
        assert_eq!(
            keys::video_key(&ContentId::bilibili("../../etc/passwd", 1)),
            "video-bilibili-etcpasswd"
        );
        assert!(!keys::video_key(&ContentId::bilibili("../x", 1)).contains('/'));
    }

    #[test]
    fn closing_a_video_restarts_its_ttl() {
        let dir = test_dir("video");
        let cache = Cache::in_dir(dir.clone());

        let key = keys::video_key(&ContentId::bilibili("BV1xx411c7mD", 1));
        let page = CachedPage {
            loaded: Loaded::Cards(Vec::new()),
            at: now().saturating_sub(cache.ttl().as_secs() + 30),
            page_no: 0,
            keyword: String::new(),
            tab: PageTab::None,
        };
        write_in(&dir, &key, &page);
        cache.restart_video(&ContentId::bilibili("BV1xx411c7mD", 1));
        let back = cache.load_entry(&key).expect("restart should keep it");
        assert!(
            cache.fresh(back.at),
            "the TTL should start again at the restart"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn opening_a_video_stops_the_clock_only_while_it_is_fresh() {
        let dir = test_dir("touch");
        let cache = Cache::in_dir(dir.clone());

        let key = keys::video_key(&ContentId::bilibili("BV1xx411c7mD", 1));
        let page = CachedPage {
            loaded: Loaded::Cards(Vec::new()),
            at: now().saturating_sub(240),
            page_no: 0,
            keyword: String::new(),
            tab: PageTab::None,
        };
        write_in(&dir, &key, &page);
        cache.touch_video(&ContentId::bilibili("BV1xx411c7mD", 1));
        let back: CachedPage = read_in(&dir, &key).expect("the entry is kept");
        assert!(
            back.at > page.at,
            "a fresh entry should get a new start time"
        );

        write_in(&dir, &key, &CachedPage { at: 0, ..page });
        cache.touch_video(&ContentId::bilibili("BV1xx411c7mD", 1));
        let back: CachedPage = read_in(&dir, &key).expect("the file is still there");
        assert_eq!(back.at, 0, "an expired entry should not be revived");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn trending_searches_are_cached_with_the_same_lifetime() {
        let dir = test_dir("trending");
        let cache = Cache::in_dir(dir.clone());
        cache.store_trending(&["甲".to_string(), "乙".to_string()]);
        assert_eq!(
            cache.load_trending(),
            Some(vec!["甲".to_string(), "乙".to_string()])
        );
        cache.remove_trending();
        assert!(cache.load_trending().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
