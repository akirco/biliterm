//! Settings changes and persistence.

use super::App;
use crate::domain::model::page::Page;
use crate::domain::model::preferences::{BorderKind, NavPosition, StyleMode};
use crate::infra::settings;
use crate::theme::{self, Palette};

impl App {
    /// Load the settings file into the controller state and apply them to the
    /// view and services. Used once at startup.
    pub(crate) fn load_settings(&self, loaded: &settings::Settings) {
        let state = super::settings::SettingsState::from_settings(loaded, theme::palettes());
        let nav = state.nav_position;
        let ttl = state.ttl_minutes;
        let background = state.mpv_background;
        *self.settings.borrow_mut() = state;
        self.sync_appearance();
        crate::ui::layout::place_sidebar(&self.tui, &self.ui, nav);
        self.set_cache_ttl(ttl);
        if background {
            crate::infra::external::start();
        }
    }

    /// Copy the controller-owned visual settings into the view's projection.
    fn sync_appearance(&self) {
        let state = self.settings.borrow();
        self.ui
            .prefs()
            .set_border(crate::ui::layout::border_style_of(state.border));
    }

    /// Move the sidebar to the chosen place for this run only.
    pub(crate) fn set_nav_position(&self, position: NavPosition) {
        self.settings.borrow_mut().nav_position = position;
        crate::ui::layout::place_sidebar(&self.tui, &self.ui, position);
    }

    /// Move the sidebar and remember the place.
    pub(crate) fn remember_nav_position(&self, position: NavPosition) {
        {
            let mut state = self.settings.borrow_mut();
            state.nav_saved = position;
            state.nav_position = position;
        }
        crate::ui::layout::place_sidebar(&self.tui, &self.ui, position);
    }

    /// `z`: the next place around the cycle, for this run only.
    pub(crate) fn cycle_nav_position(&self) {
        let next = self.settings.borrow().nav_position.next();
        self.set_nav_position(next);
    }

    /// Write the settings tab's choices, so the next launch opens the way this
    /// one looks.
    pub(crate) fn save_settings(&self) {
        let state = self.settings.borrow();
        settings::save(&state.to_settings(theme::palettes()));
    }

    fn current_theme(&self) -> (Palette, StyleMode) {
        let state = self.settings.borrow();
        (theme::palettes()[state.theme_index], state.style_mode)
    }

    /// Repaint the current look. An active grid repaints in place; otherwise
    /// the page is drawn again from the remembered payload.
    fn repaint(&self, palette: Palette, mode: StyleMode) {
        let view = self.view_context();
        if !crate::ui::layout::restyle(&view, palette, mode) {
            let loaded = self.page.borrow().loaded();
            if let Some(loaded) = loaded {
                crate::app::load::present(self, &loaded);
            }
        }
    }

    /// Repaint in the current palette and mode after a visual setting changed.
    fn repaint_current(&self) {
        let (palette, mode) = self.current_theme();
        self.repaint(palette, mode);
    }

    /// Cycle the palette and repaint in it.
    pub(crate) fn next_theme(&self) {
        let next = (self.settings.borrow().theme_index + 1) % theme::palettes().len();
        self.apply_theme(next);
    }

    /// Switch to a palette index, repaint, and save.
    pub(crate) fn apply_theme(&self, index: usize) {
        if index >= theme::palettes().len() {
            return;
        }
        self.settings.borrow_mut().theme_index = index;
        self.repaint_current();
        self.save_settings();
    }

    /// Flip between framed and borderless mode, repaint, and persist it.
    pub(crate) fn toggle_style(&self) {
        let mode = match self.settings.borrow().style_mode {
            StyleMode::Border => StyleMode::Filled,
            StyleMode::Filled => StyleMode::Border,
        };
        self.apply_style_mode(mode);
    }

    /// Choose the startup render mode, repaint, and save.
    pub(crate) fn apply_style_mode(&self, mode: StyleMode) {
        self.settings.borrow_mut().style_mode = mode;
        self.repaint_current();
        self.save_settings();
    }

    /// Choose and remember the sidebar position, repaint, and save.
    pub(crate) fn apply_nav_position(&self, position: NavPosition) {
        self.remember_nav_position(position);
        self.repaint_current();
        self.save_settings();
    }

    /// Apply and save a new cache lifetime.
    pub(crate) fn apply_ttl(&self, minutes: u32) {
        self.settings.borrow_mut().ttl_minutes = minutes;
        self.set_cache_ttl(minutes);
        self.repaint_current();
        self.save_settings();
    }

    /// Apply and save the external-player mode.
    pub(crate) fn apply_mpv_background(&self, enabled: bool) {
        self.settings.borrow_mut().mpv_background = enabled;
        if enabled {
            crate::infra::external::start();
        }
        self.repaint_current();
        self.save_settings();
    }

    /// Apply and save the download concurrency, starting more work right away
    /// when the limit was raised.
    pub(crate) fn apply_download_parallel(&self, count: u8) {
        self.settings.borrow_mut().download_parallel = count;
        self.pump_downloads();
        self.repaint_current();
        self.save_settings();
    }

    /// Apply and save the border style.
    pub(crate) fn apply_border(&self, kind: BorderKind) {
        self.settings.borrow_mut().border = kind;
        self.sync_appearance();
        self.repaint_current();
        self.save_settings();
    }

    /// z: the next sidebar position for this run, repainting the settings
    /// page when it is open because it names the current place.
    pub(crate) fn toggle_sidebar(&self) {
        self.cycle_nav_position();
        let page = self.page.borrow();
        let settings_open = page.screen() == crate::domain::model::page::Screen::List(Page::Mine)
            && page.mine_tab() == crate::domain::model::page::MineTab::Settings;
        drop(page);
        if settings_open {
            self.repaint_current();
        }
    }
}
