//! The application's settings: the runtime state, its conversions to the view
//! and the file, and the controller operations that apply and save them.

use super::App;
use crate::model::page::Page;
use crate::model::preferences::{
    BorderKind, DEFAULT_DOWNLOAD_PARALLEL, DEFAULT_MPV_BACKGROUND, DEFAULT_TTL_MINUTES,
    DOWNLOAD_PARALLEL_CHOICES, SidebarPosition, StyleMode,
};
use crate::settings::Settings;
use crate::theme::{self, Palette};
use crate::ui::view::SettingsView;

/// The current settings, kept by the controller rather than the view.
#[derive(Clone, Debug)]
pub(crate) struct SettingsState {
    pub theme_index: usize,
    pub style_mode: StyleMode,
    /// Where the sidebar is right now. `z` moves it for this run only.
    pub sidebar_position: SidebarPosition,
    /// The position the file keeps.
    pub sidebar_saved: SidebarPosition,
    pub border: BorderKind,
    pub ttl_minutes: u32,
    pub mpv_background: bool,
    pub download_parallel: u8,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            theme_index: 0,
            style_mode: StyleMode::default(),
            sidebar_position: SidebarPosition::default(),
            sidebar_saved: SidebarPosition::default(),
            border: BorderKind::default(),
            ttl_minutes: DEFAULT_TTL_MINUTES,
            mpv_background: DEFAULT_MPV_BACKGROUND,
            download_parallel: DEFAULT_DOWNLOAD_PARALLEL,
        }
    }
}

impl SettingsState {
    /// Turn the persisted file into runtime state, filling in the palette
    /// index and normalizing hand-edited values.
    pub(crate) fn from_settings(settings: &Settings, palettes: &[Palette]) -> Self {
        let theme_index = palettes
            .iter()
            .position(|palette| palette.name == settings.theme)
            .unwrap_or(0);
        let download_parallel = if DOWNLOAD_PARALLEL_CHOICES.contains(&settings.download_parallel) {
            settings.download_parallel
        } else {
            DEFAULT_DOWNLOAD_PARALLEL
        };
        Self {
            theme_index,
            style_mode: settings.style_mode,
            sidebar_position: settings.sidebar_position,
            sidebar_saved: settings.sidebar_position,
            border: settings.border,
            ttl_minutes: settings.cache_ttl_minutes.max(1),
            mpv_background: settings.mpv_background,
            download_parallel,
        }
    }

    /// The read-only snapshot handed to the view.
    pub(crate) fn view(&self) -> SettingsView {
        SettingsView {
            theme_index: self.theme_index,
            style_mode: self.style_mode,
            sidebar_position: self.sidebar_position,
            ttl_minutes: self.ttl_minutes,
            mpv_background: self.mpv_background,
            download_parallel: self.download_parallel,
        }
    }

    /// The representation written back to the settings file.
    pub(crate) fn to_settings(&self, palettes: &[Palette]) -> Settings {
        let theme = palettes
            .get(self.theme_index)
            .map(|palette| palette.name.to_string())
            .unwrap_or_default();
        Settings {
            style_mode: self.style_mode,
            sidebar_position: self.sidebar_saved,
            theme,
            border: self.border,
            cache_ttl_minutes: self.ttl_minutes,
            mpv_background: self.mpv_background,
            download_parallel: self.download_parallel,
        }
    }
}

impl App {
    /// Load the settings file into the controller state and apply them to the
    /// view and services. Used once at startup.
    pub(crate) fn load_settings(&self, loaded: &Settings) {
        let state = SettingsState::from_settings(loaded, theme::palettes());
        let sidebar = state.sidebar_position;
        let ttl = state.ttl_minutes;
        let background = state.mpv_background;
        *self.settings.borrow_mut() = state;
        self.sync_appearance();
        crate::ui::layout::place_sidebar(&self.tui, &self.ui, sidebar);
        self.set_cache_ttl(ttl);
        if background {
            crate::external::start();
        }
    }

    /// Copy the controller-owned visual settings into the view's projection.
    fn sync_appearance(&self) {
        let state = self.settings.borrow();
        self.ui
            .appearance()
            .set_border(crate::ui::layout::border_style_of(state.border));
    }

    /// Move the sidebar to the chosen place for this run only.
    pub(crate) fn set_sidebar_position(&self, position: SidebarPosition) {
        self.settings.borrow_mut().sidebar_position = position;
        crate::ui::layout::place_sidebar(&self.tui, &self.ui, position);
    }

    /// Move the sidebar and remember the place.
    pub(crate) fn remember_sidebar_position(&self, position: SidebarPosition) {
        {
            let mut state = self.settings.borrow_mut();
            state.sidebar_saved = position;
            state.sidebar_position = position;
        }
        crate::ui::layout::place_sidebar(&self.tui, &self.ui, position);
    }

    /// Move one step around the cycle, for this run only.
    pub(crate) fn advance_sidebar_position(&self) {
        let next = self.settings.borrow().sidebar_position.next();
        self.set_sidebar_position(next);
    }

    /// Write the settings tab's choices, so the next launch opens the way this
    /// one looks.
    pub(crate) fn save_settings(&self) {
        let state = self.settings.borrow();
        crate::settings::save(&state.to_settings(theme::palettes()));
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
    pub(crate) fn apply_sidebar_position(&self, position: SidebarPosition) {
        self.remember_sidebar_position(position);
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
            crate::external::start();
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
    pub(crate) fn cycle_sidebar_position(&self) {
        self.advance_sidebar_position();
        let page = self.page.borrow();
        let settings_open = page.screen() == crate::model::page::Screen::List(Page::Mine)
            && page.mine_tab() == crate::model::page::MineTab::Settings;
        drop(page);
        if settings_open {
            self.repaint_current();
        }
    }
}
