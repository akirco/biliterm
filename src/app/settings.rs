//! The application's settings: the single owner of the choices the settings
//! page edits and the file stores.

use crate::domain::model::preferences::{
    BorderKind, DEFAULT_DOWNLOAD_PARALLEL, DEFAULT_MPV_BACKGROUND, DEFAULT_TTL_MINUTES,
    DOWNLOAD_PARALLEL_CHOICES, NavPosition, StyleMode,
};
use crate::infra::settings::Settings;
use crate::theme;
use crate::ui::view::SettingsView;

/// The current settings, kept by the controller rather than the view.
#[derive(Clone, Debug)]
pub(crate) struct SettingsState {
    pub theme_index: usize,
    pub style_mode: StyleMode,
    /// Where the sidebar is right now. `z` moves it for this run only.
    pub nav_position: NavPosition,
    /// The position the file keeps.
    pub nav_saved: NavPosition,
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
            nav_position: NavPosition::default(),
            nav_saved: NavPosition::default(),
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
    pub(crate) fn from_settings(settings: &Settings, palettes: &[theme::Palette]) -> Self {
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
            nav_position: settings.nav_position,
            nav_saved: settings.nav_position,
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
            nav_position: self.nav_position,
            ttl_minutes: self.ttl_minutes,
            mpv_background: self.mpv_background,
            download_parallel: self.download_parallel,
        }
    }

    /// The representation written back to the settings file.
    pub(crate) fn to_settings(&self, palettes: &[theme::Palette]) -> Settings {
        let theme = palettes
            .get(self.theme_index)
            .map(|palette| palette.name.to_string())
            .unwrap_or_default();
        Settings {
            style_mode: self.style_mode,
            nav_position: self.nav_saved,
            theme,
            border: self.border,
            cache_ttl_minutes: self.ttl_minutes,
            mpv_background: self.mpv_background,
            download_parallel: self.download_parallel,
        }
    }
}
