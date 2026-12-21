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
            border: crate::ui::style::border_kind(self.ui.prefs.border.get()),
            cache_ttl_minutes: self.ui.prefs.ttl_minutes.get(),
            mpv_background: self.ui.prefs.mpv_background.get(),
        });
    }

    /// Cycle the palette and repaint in it; the shortcut persists the choice.
    pub(crate) fn next_theme(&self) {
        let palettes = crate::theme::palettes();
        let next = (self.ui.prefs.theme_index.get() + 1) % palettes.len();
        self.ui.prefs.theme_index.set(next);
        crate::ui::layouts::restyle(self, palettes[next], self.ui.prefs.style_mode.get());
        self.save_settings();
    }

    /// Flip between framed and borderless mode, repaint, and persist it.
    pub(crate) fn toggle_style(&self) {
        let mode = match self.ui.prefs.style_mode.get() {
            crate::settings::StyleMode::Border => crate::settings::StyleMode::Filled,
            crate::settings::StyleMode::Filled => crate::settings::StyleMode::Border,
        };
        self.ui.prefs.style_mode.set(mode);
        let palettes = crate::theme::palettes();
        crate::ui::layouts::restyle(self, palettes[self.ui.prefs.theme_index.get()], mode);
        self.save_settings();
    }

    /// z: the next sidebar position for this run, repainting the settings
    /// page when it is open because it names the current place.
    pub(crate) fn toggle_sidebar(&self) {
        self.cycle_nav_position();
        let page = self.page.borrow();
        let settings_open =
            page.screen == crate::model::page::Screen::List(Page::Mine) && page.mine_tab == 1;
        drop(page);
        if settings_open {
            let palettes = crate::theme::palettes();
            crate::ui::layouts::restyle(
                self,
                palettes[self.ui.prefs.theme_index.get()],
                self.ui.prefs.style_mode.get(),
            );
        }
    }

    /// Toggle the detail page's play action when one is mounted.
    pub(crate) fn toggle_playback(&self) {
        let action = self.ui.detail.player.play.borrow().clone();
        if let Some(action) = action {
            action();
        }
    }

    /// Redraw the current card page after the terminal width changed, without
    /// fetching again.
    pub(crate) fn layout_changed(&self, width: u32) {
        self.ui.layout.viewport_width.set(width);
        let loaded = {
            let page_state = self.page.borrow();
            if page_state.screen == crate::model::page::Screen::User {
                let Some(loaded) = page_state.last_loaded.clone() else {
                    return;
                };
                loaded
            } else {
                let Some(page) = page_state.screen.list() else {
                    return;
                };
                // Every card page reflows on a width change. 消息 is left out
                // on purpose: rebuilding it would discard a half-typed message.
                if !matches!(
                    page,
                    Page::Recommend
                        | Page::Popular
                        | Page::Search
                        | Page::History
                        | Page::Following
                        | Page::Favorites
                        | Page::Mine
                ) || page_state.last_loaded_page != Some(page)
                {
                    return;
                }
                let Some(loaded) = page_state.last_loaded.clone() else {
                    return;
                };
                loaded
            }
        };
        crate::ui::pages::render(self, loaded);
    }

    /// Change the mpv background choice and start the idle player when it is
    /// switched on.
    pub(crate) fn set_mpv_background(&self, enabled: bool) {
        self.ui.prefs.mpv_background.set(enabled);
        if enabled {
            crate::external::start();
        }
    }
}
