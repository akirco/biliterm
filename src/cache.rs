//! On-disk page cache.
//!
//! Pages are cached as one JSON file per page key under
//! `$XDG_CACHE_HOME/biliterm/pages` (falling back to `~/.cache`). Only the page
//! that is on screen is kept in memory: switching the sidebar loads the entry
//! back from disk, so a long session does not grow the heap page by page.

use crate::model::page::Page;
use crate::model::{Card, Loaded, MessageLine, VideoDetail};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// How long a page stays cached before it is fetched again. The settings tab
/// chooses it; a first run starts with an hour.
static TTL_SECONDS: AtomicU64 = AtomicU64::new(60 * 60);

/// The cache lifetime in use.
pub fn ttl() -> std::time::Duration {
    std::time::Duration::from_secs(TTL_SECONDS.load(Ordering::Relaxed))
}

/// Choose the cache lifetime. The settings tab calls this, and the choice is
/// written to the settings file, so the next launch starts with it.
pub fn set_ttl(seconds: u64) {
    TTL_SECONDS.store(seconds.max(1), Ordering::Relaxed);
}

/// A page as it is stored on disk: the data plus when it was fetched.
#[derive(Serialize, Deserialize)]
pub struct CachedPage {
    pub loaded: Loaded,
    /// Unix seconds at which the page was fetched.
    pub at: u64,
    pub page_no: u32,
    pub keyword: String,
    pub tab: usize,
}

impl CachedPage {
    pub fn new(loaded: Loaded, page_no: u32, keyword: &str, tab: usize) -> Self {
        Self {
            loaded,
            at: now(),
            page_no,
            keyword: keyword.to_string(),
            tab,
        }
    }

    /// Whether the entry is still inside the TTL.
    pub fn fresh(&self) -> bool {
        now().saturating_sub(self.at) < ttl().as_secs()
    }
}

/// The message log of one conversation.
#[derive(Serialize, Deserialize)]
struct ThreadEntry {
    at: u64,
    lines: Vec<MessageLine>,
}

/// Seconds since the Unix epoch, used instead of `Instant` because the
/// timestamp has to survive a restart.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The directory entries live in: `$XDG_CACHE_HOME/biliterm/pages`, shared
/// with the rest of the app's paths.
///
/// Every function below is written twice: a thin public one that asks for this
/// directory, and an `_in` one that takes the directory as an argument. The
/// split is what lets the test run on a temporary directory instead of moving
/// the process's `$XDG_CACHE_HOME`, which every other test reading the
/// environment would race with.
/// Bumped when the stored shape changes. An older entry deserializes with the
/// new fields empty and would be served as if it were complete, so a mismatch
/// drops the whole cache: it is disposable.
const SCHEMA: u32 = 2;

fn root() -> Option<PathBuf> {
    let dir = crate::paths::cache_dir()?;
    ensure_schema(&dir);
    Some(dir)
}

fn ensure_schema(dir: &Path) {
    let marker = dir.join(".schema");
    let current = std::fs::read_to_string(&marker)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok());
    if current == Some(SCHEMA) {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&marker, SCHEMA.to_string());
}

fn path_in(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{key}.json"))
}

/// A user homepage (the profile plus the first page of uploads), opened by
/// clicking an author name. The paginated uploads pane uses [`user_key`].
pub fn homepage_key(mid: i64) -> String {
    format!("home-{mid}")
}

/// The file name a page is cached under. Every key is plain ASCII, so it is
/// safe to use directly as a file name.
pub fn key_for(page: Page, page_no: u32, keyword: &str, tab: usize) -> String {
    match page {
        Page::Recommend => "recommend".to_string(),
        Page::Popular => format!("popular-{page_no}"),
        Page::Search => format!("search-{page_no}-{:016x}", hash(keyword)),
        Page::History => format!("history-{tab}"),
        Page::Following => format!("following-{page_no}"),
        Page::Favorites => format!("favorites-{page_no}"),
        Page::Messages => "messages".to_string(),
        Page::Mine => "mine".to_string(),
    }
}

/// Videos are keyed by bvid, so going back to one video reuses its detail.
/// The bvid is filtered to ASCII alphanumerics first, so it can never steer the
/// path outside the cache directory.
pub fn video_key(bvid: &str) -> String {
    format!("video-{}", safe_component(bvid))
}

/// A user's submissions, opened from the right-hand pane of the 关注 page.
pub fn user_key(mid: i64, page_no: u32) -> String {
    format!("user-{mid}-{page_no}")
}

/// The contents of one favorites folder, opened from the 收藏 page.
pub fn folder_key(media_id: i64, page_no: u32) -> String {
    format!("folder-{media_id}-{page_no}")
}

/// One conversation's message log, opened from the 消息 page.
pub fn thread_key(talker_id: i64) -> String {
    format!("thread-{talker_id}")
}

/// Keep only ASCII alphanumerics, so a value used in a file name can never
/// introduce a path separator or `..`.
fn safe_component(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
}

/// A stable hash for a search keyword. `DefaultHasher` is not guaranteed to
/// stay the same across Rust releases, which would orphan old cache entries;
/// FNV-1a is stable and good enough for a cache key.
fn hash(text: &str) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut value = OFFSET;
    for byte in text.as_bytes() {
        value ^= u64::from(*byte);
        value = value.wrapping_mul(PRIME);
    }
    value
}

fn read_in<T: DeserializeOwned>(dir: &Path, key: &str) -> Option<T> {
    let path = path_in(dir, key);
    let text = std::fs::read_to_string(&path).ok()?;
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(_) => {
            // A truncated or outdated file is not worth keeping.
            let _ = std::fs::remove_file(&path);
            None
        }
    }
}

/// Failures are ignored: the cache is an optimisation, and a read-only cache
/// directory must not break browsing.
fn write_in<T: Serialize>(dir: &Path, key: &str, value: &T) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let Ok(text) = serde_json::to_string(value) else {
        return;
    };
    // Write next to the target and rename, so an interrupted write never
    // leaves a half-written entry behind. A unique suffix keeps two writers of
    // the same key from clobbering each other's temp file.
    static TMP: AtomicU64 = AtomicU64::new(0);
    let tmp = dir.join(format!(
        "{key}.json.tmp.{}",
        TMP.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path_in(dir, key));
    }
}

fn load_in(dir: &Path, key: &str) -> Option<CachedPage> {
    let page: CachedPage = read_in(dir, key)?;
    if !page.fresh() {
        remove_in(dir, key);
        return None;
    }
    Some(page)
}

fn load_cards_in(dir: &Path, key: &str) -> Option<Vec<Card>> {
    match load_in(dir, key)?.loaded {
        Loaded::Cards(cards) => Some(cards),
        _ => None,
    }
}

fn load_thread_in(dir: &Path, key: &str) -> Option<Vec<MessageLine>> {
    let entry: ThreadEntry = read_in(dir, key)?;
    if now().saturating_sub(entry.at) >= ttl().as_secs() {
        remove_in(dir, key);
        return None;
    }
    Some(entry.lines)
}

fn store_thread_in(dir: &Path, key: &str, lines: &[MessageLine]) {
    write_in(
        dir,
        key,
        &ThreadEntry {
            at: now(),
            lines: lines.to_vec(),
        },
    );
}

/// The trending search list, cached like a page: going back to the search
/// page within the TTL does not fetch it again.
#[derive(Serialize, Deserialize)]
struct HotEntry {
    at: u64,
    keywords: Vec<String>,
}

/// The key carries the limit: an entry fetched when the page asked for fewer
/// queries must not hide the longer list.
const HOT_KEY: &str = "search-hot-50";

pub fn load_hot() -> Option<Vec<String>> {
    let dir = root()?;
    let entry: HotEntry = read_in(&dir, HOT_KEY)?;
    if now().saturating_sub(entry.at) >= ttl().as_secs() {
        remove_in(&dir, HOT_KEY);
        return None;
    }
    Some(entry.keywords)
}

/// Drop the cached trending list. Only the tests need it today.
#[cfg(test)]
pub fn remove_hot() {
    if let Some(dir) = root() {
        remove_in(&dir, HOT_KEY);
    }
}

pub fn store_hot(keywords: &[String]) {
    if let Some(dir) = root() {
        write_in(
            &dir,
            HOT_KEY,
            &HotEntry {
                at: now(),
                keywords: keywords.to_vec(),
            },
        );
    }
}

/// Restart a page's TTL without touching its data. The detail page calls this
/// when it is left: time spent reading the video should not age its entry, and
/// the five minutes should start when the user goes back to the lists.
fn restart_in(dir: &Path, key: &str) {
    let Some(mut page) = read_in::<CachedPage>(dir, key) else {
        return;
    };
    page.at = now();
    write_in(dir, key, &page);
}

/// Restart a video's clock while its entry is still fresh, and leave an
/// expired one alone.
///
/// The video page calls this on every load, so the countdown stops as soon as
/// the page opens and a reload in the middle of a long watch still finds the
/// entry. Skipping an expired entry keeps a page that was opened much later
/// from resurrecting stale counters: [`load`] drops it and the page fetches
/// again.
fn touch_in(dir: &Path, key: &str) {
    let Some(mut page) = read_in::<CachedPage>(dir, key) else {
        return;
    };
    if !page.fresh() {
        return;
    }
    page.at = now();
    write_in(dir, key, &page);
}

fn remove_in(dir: &Path, key: &str) {
    let _ = std::fs::remove_file(path_in(dir, key));
}

fn prune_in(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let now = now();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let expired = std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .is_none_or(|since| now.saturating_sub(since.as_secs()) >= ttl().as_secs());
        if expired {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Read a page back, dropping it when it is expired or unreadable.
pub fn load(key: &str) -> Option<CachedPage> {
    load_in(&root()?, key)
}

/// Restart a video's TTL, called when its page is closed. Nothing happens
/// when the video was never written (a seed the extras never completed).
pub fn restart_video(bvid: &str) {
    if let Some(dir) = root() {
        restart_in(&dir, &video_key(bvid));
    }
}

/// Restart a video's clock if it is still fresh: the page calls this as it
/// loads, so opening the video stops the countdown for as long as it stays
/// open. See [`touch_in`].
pub fn touch_video(bvid: &str) {
    if let Some(dir) = root() {
        touch_in(&dir, &video_key(bvid));
    }
}

/// Write a page out.
pub fn store(key: &str, page: &CachedPage) {
    if let Some(dir) = root() {
        write_in(&dir, key, page);
    }
}

/// Read a card list back: the sub-lists (a user's videos, a folder's contents,
/// the results of a search typed on the 搜索 page) are cached as `Cards` too.
pub fn load_cards(key: &str) -> Option<Vec<Card>> {
    load_cards_in(&root()?, key)
}

/// Read one conversation's message log back.
pub fn load_thread(key: &str) -> Option<Vec<MessageLine>> {
    load_thread_in(&root()?, key)
}

/// Write one conversation's message log out. `lines` is generic so the pane
/// loader can hand the same `Vec<MessageLine>` it just fetched to both this and
/// the renderer, without a slice conversion.
pub fn store_thread<T: AsRef<[MessageLine]>>(key: &str, lines: &T) {
    if let Some(dir) = root() {
        store_thread_in(&dir, key, lines.as_ref());
    }
}

/// Remember a complete detail, so coming back to this video does not fetch it
/// again before the TTL runs out.
pub fn store_video(detail: &VideoDetail) {
    store(
        &video_key(&detail.bvid),
        &CachedPage {
            loaded: Loaded::Video(Box::new(detail.clone())),
            at: now(),
            page_no: 0,
            keyword: String::new(),
            tab: 0,
        },
    );
}

pub fn remove(key: &str) {
    if let Some(dir) = root() {
        remove_in(&dir, key);
    }
}

/// Drop expired entries at startup, so search keywords and watched videos do
/// not pile up in the cache directory forever.
pub fn prune() {
    if let Some(dir) = root() {
        prune_in(&dir);
    }
}

/// Drop every cached page. Called after a successful login: the keys are not
/// scoped to an account, so entries fetched as one user must not be served to
/// another within the TTL.
pub fn clear() {
    let Some(dir) = root() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Card;

    /// The test owns its directory, so it never touches `$XDG_CACHE_HOME` and
    /// cannot race with the other tests that read the environment.
    #[test]
    fn stores_reloads_and_expires_a_page() {
        let dir = std::env::temp_dir().join(format!("biliterm-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let key = key_for(Page::Popular, 2, "", 0);
        assert_eq!(key, "popular-2");
        assert!(load_in(&dir, &key).is_none());

        let page = CachedPage {
            loaded: Loaded::Cards(vec![Card {
                bvid: "BV1xx411c7mD".to_string(),
                aid: 1,
                author_mid: 2,
                title: "标题".to_string(),
                author: "up".to_string(),
                cover: "https://example.com/c.jpg".to_string(),
                play: "1.0万".to_string(),
                duration: "00:10".to_string(),
            }]),
            at: now(),
            page_no: 2,
            keyword: String::new(),
            tab: 0,
        };
        write_in(&dir, &key, &page);

        let back = load_in(&dir, &key).expect("a stored page should load back");
        assert_eq!(back.page_no, 2);
        assert!(back.fresh());
        match back.loaded {
            Loaded::Cards(cards) => assert_eq!(cards[0].title, "标题"),
            _ => panic!("wrong variant"),
        }

        // An entry past its TTL is dropped, not returned.
        write_in(&dir, &key, &CachedPage { at: 0, ..page });
        assert!(load_in(&dir, &key).is_none());
        assert!(!path_in(&dir, "popular-2").exists());

        // The sub-lists (a user's videos, a folder's contents) and message
        // logs live in the same directory, under their own keys.
        let cards_key = user_key(42, 1);
        assert_eq!(cards_key, "user-42-1");
        write_in(
            &dir,
            &cards_key,
            &CachedPage::new(Loaded::Cards(Vec::new()), 1, "", 0),
        );
        assert_eq!(
            load_cards_in(&dir, &cards_key).map(|cards| cards.len()),
            Some(0)
        );
        assert_eq!(folder_key(7, 3), "folder-7-3");

        let thread = thread_key(9);
        assert_eq!(thread, "thread-9");
        store_thread_in(
            &dir,
            &thread,
            &[crate::model::MessageLine {
                outgoing: true,
                text: "在吗".to_string(),
            }],
        );
        let lines = load_thread_in(&dir, &thread).expect("the log should load back");
        assert_eq!(lines.len(), 1);
        assert!(lines[0].outgoing);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The settings tab chooses the lifetime; a first run starts with an hour.
    #[test]
    fn the_cache_lifetime_starts_at_an_hour() {
        assert_eq!(ttl(), std::time::Duration::from_secs(60 * 60));
    }

    #[test]
    fn a_bvid_cannot_escape_the_cache_directory() {
        // Only ASCII alphanumerics survive, so a crafted bvid cannot add a
        // path separator to the file name.
        assert_eq!(video_key("BV1xx411c7mD"), "video-BV1xx411c7mD");
        assert_eq!(video_key("../../etc/passwd"), "video-etcpasswd");
        assert!(!video_key("../x").contains('/'));
    }

    /// A video watched for longer than the TTL stays fresh: closing the page
    /// is what starts the clock.
    #[test]
    fn closing_a_video_restarts_its_ttl() {
        let dir = std::env::temp_dir().join(format!("biliterm-cache-video-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let key = video_key("BV1xx411c7mD");
        let page = CachedPage {
            loaded: Loaded::Cards(Vec::new()),
            at: now().saturating_sub(ttl().as_secs() + 30),
            page_no: 0,
            keyword: String::new(),
            tab: 0,
        };
        write_in(&dir, &key, &page);
        // Expired: loading it would drop the file.
        restart_in(&dir, &key);
        let back = load_in(&dir, &key).expect("restart should keep it");
        assert!(back.fresh(), "the TTL should start again at the restart");
    }

    /// Opening a video restarts the clock while its entry is fresh, so a long
    /// watch does not age it. An entry that is already expired is not revived:
    /// the loader drops it and the page fetches again.
    #[test]
    fn opening_a_video_stops_the_clock_only_while_it_is_fresh() {
        let dir = std::env::temp_dir().join(format!("biliterm-cache-touch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let key = video_key("BV1xx411c7mD");
        let page = CachedPage {
            loaded: Loaded::Cards(Vec::new()),
            at: now().saturating_sub(240),
            page_no: 0,
            keyword: String::new(),
            tab: 0,
        };
        write_in(&dir, &key, &page);
        touch_in(&dir, &key);
        let back: CachedPage = read_in(&dir, &key).expect("the entry is kept");
        assert!(
            back.at > page.at,
            "a fresh entry should get a new start time"
        );

        write_in(&dir, &key, &CachedPage { at: 0, ..page });
        touch_in(&dir, &key);
        let back: CachedPage = read_in(&dir, &key).expect("the file is still there");
        assert_eq!(back.at, 0, "an expired entry should not be revived");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
