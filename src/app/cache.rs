//! Session cache helpers used by the controller.

use super::App;
use crate::domain::model::VideoDetail;
use crate::domain::model::page::{HistoryTab, Page, PageRequest, PageTab};

impl App {
    /// Apply a new cache lifetime in minutes immediately.
    pub(crate) fn set_cache_ttl(&self, minutes: u32) {
        self.cache.set_ttl(u64::from(minutes) * 60);
    }

    /// Remember the trending searches fetched for the search page.
    pub(crate) fn remember_trending_searches(&self, words: &[String]) {
        self.cache.store_trending(words);
    }

    /// Cache a complete video detail.
    pub(crate) fn store_video_detail(&self, detail: &VideoDetail) {
        self.cache.store_video(detail);
    }

    /// Read the cached trending searches, if any.
    pub(crate) fn load_trending_searches(&self) -> Option<Vec<String>> {
        self.cache.load_trending()
    }

    /// Drop the cached history lists after a watch-progress report.
    pub(crate) fn clear_history_cache(&self) {
        for tab in [HistoryTab::History, HistoryTab::WatchLater] {
            self.cache.remove_page(&PageRequest {
                page: Page::History,
                page_no: 1,
                keyword: String::new(),
                tab: PageTab::History(tab),
            });
        }
    }
}
