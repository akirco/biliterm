//! Preferences, settings persistence, and the small session cache helpers.

use super::App;
use crate::model::VideoDetail;
use crate::model::page::{Page, PageRequest};
use crate::settings::{self, NavPosition};
use crate::theme;
use std::sync::Arc;

impl App {
    /// Apply a new cache lifetime in minutes immediately.
    pub(crate) fn set_cache_ttl(&self, minutes: u32) {
        self.cache.set_ttl(u64::from(minutes) * 60);
    }

    /// Remember the trending searches fetched for the search page.
    pub(crate) fn remember_hot_searches(&self, words: &[String]) {
        self.cache.store_hot(words);
    }

    /// Cache a complete video detail.
    pub(crate) fn store_video_detail(&self, detail: &VideoDetail) {
        self.cache.store_video(detail);
    }

    /// Start (or resume) the stream for a video part and quality.
    pub(crate) fn start_stream(
        &self,
        bvid: String,
        cid: i64,
        quality: u8,
    ) -> Arc<crate::playback::Stream> {
        crate::playback::start(&self.tui, &self.client, bvid, cid, quality)
    }

    /// Read the cached trending searches, if any.
    pub(crate) fn load_hot_searches(&self) -> Option<Vec<String>> {
        self.cache.load_hot()
    }

    /// Drop the cached history lists after a watch-progress report.
    pub(crate) fn clear_history_cache(&self) {
        for tab in [0, 1] {
            self.cache.remove_page(&PageRequest {
                page: Page::History,
                page_no: 1,
                keyword: String::new(),
                tab,
            });
        }
    }

    /// Move the sidebar to the chosen place. The settings row and `z` both
    /// come through here; only the settings row records the choice.
    pub(crate) fn set_nav_position(&self, position: NavPosition) {
        self.ui.prefs.nav_position.set(position);
        crate::ui::layouts::place_sidebar(&self.tui, &self.ui, position);
    }

    /// Move the sidebar and remember the place, so the next launch opens with
    /// it. Used at startup and by the settings row.
    pub(crate) fn remember_nav_position(&self, position: NavPosition) {
        self.ui.prefs.nav_saved.set(position);
        self.set_nav_position(position);
    }

    /// `z`: the next place around the cycle, for this run only. The file is
    /// left alone, so the next launch opens where the settings row left it.
    pub(crate) fn cycle_nav_position(&self) {
        self.set_nav_position(self.ui.prefs.nav_position.get().next());
    }

    /// Write the settings tab's choices, so the next launch opens the way
    /// this one looks. Called on every change, so the file and the page agree.
    pub(crate) fn save_settings(&self) {
        let palettes = theme::palettes();
        let theme = palettes
            .get(self.ui.prefs.theme_index.get())
            .map(|palette| palette.name.to_string())
            .unwrap_or_default();
        settings::save(&settings::Settings {
            style_mode: self.ui.prefs.style_mode.get(),
            nav_position: self.ui.prefs.nav_saved.get(),
            theme,
            border: crate::ui::style::border_kind(crate::ui::style::border_style()),
            cache_ttl_minutes: self.ui.prefs.ttl_minutes.get(),
            mpv_background: self.ui.prefs.mpv_background.get(),
        });
    }
}
