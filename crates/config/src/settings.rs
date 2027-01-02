//! The choices that survive a restart: the layout, the palette, the border
//! style, the cache lifetime, the external-player mode, and the download
//! concurrency.
//!
//! They are read once at startup, before the layout is built, and written
//! whenever the settings tab changes one, so the page and the file always
//! agree.
//!
//! The file lives at `$XDG_CONFIG_HOME/biliterm/settings.json`. A missing or
//! unreadable file is not an error: the defaults are the app's first-run look,
//! and a file written by an older version fills the new fields in.

use crate::paths;
use biliterm_core::model::preferences::{
    BorderKind, DEFAULT_DOWNLOAD_PARALLEL, DEFAULT_MPV_BACKGROUND, DEFAULT_TTL_MINUTES,
    SidebarPosition, StyleMode,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub style_mode: StyleMode,
    #[serde(default, alias = "nav_position")]
    pub sidebar_position: SidebarPosition,
    /// The palette's display name. Empty (or unknown) means the first palette.
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub border: BorderKind,
    /// How long a cached page stays fresh, in minutes.
    #[serde(default = "default_ttl")]
    pub cache_ttl_minutes: u32,
    /// Start mpv once in the background (IPC) instead of one-shot commands.
    #[serde(default = "default_mpv_background")]
    pub mpv_background: bool,
    /// How many downloads run at the same time.
    #[serde(default = "default_download_parallel")]
    pub download_parallel: u8,
}

/// The field's serde default, kept next to [`DEFAULT_TTL_MINUTES`].
fn default_ttl() -> u32 {
    DEFAULT_TTL_MINUTES
}

fn default_mpv_background() -> bool {
    DEFAULT_MPV_BACKGROUND
}

fn default_download_parallel() -> u8 {
    DEFAULT_DOWNLOAD_PARALLEL
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style_mode: StyleMode::default(),
            sidebar_position: SidebarPosition::default(),
            theme: String::new(),
            border: BorderKind::default(),
            cache_ttl_minutes: DEFAULT_TTL_MINUTES,
            mpv_background: DEFAULT_MPV_BACKGROUND,
            download_parallel: DEFAULT_DOWNLOAD_PARALLEL,
        }
    }
}

/// The saved settings, or the defaults when there is no file to read.
pub fn load() -> Settings {
    let Some(path) = paths::settings_path() else {
        return Settings::default();
    };
    load_from(&path)
}

fn load_from(path: &std::path::Path) -> Settings {
    let Ok(bytes) = std::fs::read(path) else {
        return Settings::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Write the settings, replacing the file. A failure is silent: the choice
/// still applies to this session, and the next launch falls back to the
/// previous file. Tests keep their choices in memory so a run never writes
/// over the real file.
pub fn save(settings: &Settings) {
    #[cfg(not(test))]
    if let Some(path) = paths::settings_path() {
        save_to(&path, settings);
    }
    #[cfg(test)]
    let _ = settings;
}

fn save_to(path: &std::path::Path, settings: &Settings) {
    let Ok(data) = serde_json::to_vec_pretty(settings) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = paths::ensure_private_dir(parent);
    }
    let _ = paths::write_private(path, &data);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_falls_back_to_the_defaults() {
        let settings: Settings = serde_json::from_str("{}").expect("the defaults fill in");
        assert_eq!(settings.style_mode, StyleMode::Border);
        assert_eq!(settings.sidebar_position, SidebarPosition::Left);
        assert_eq!(settings.theme, "");
        assert_eq!(settings.border, BorderKind::Single);
        assert_eq!(settings.cache_ttl_minutes, 60);
        assert!(settings.mpv_background);
        assert_eq!(settings.download_parallel, 3);
    }

    /// Files written before the sidebar rename still load their position.
    #[test]
    fn the_old_nav_position_key_still_loads() {
        let json = r#"{"nav_position":"right"}"#;
        let settings: Settings = serde_json::from_str(json).expect("the old key is an alias");
        assert_eq!(settings.sidebar_position, SidebarPosition::Right);
    }

    #[test]
    fn an_older_file_keeps_the_fields_it_had() {
        let json = r#"{"style_mode":"filled","sidebar_position":"right"}"#;
        let settings: Settings = serde_json::from_str(json).expect("the new fields default");
        assert_eq!(settings.style_mode, StyleMode::Filled);
        assert_eq!(settings.sidebar_position, SidebarPosition::Right);
        assert_eq!(settings.theme, "");
        assert_eq!(settings.border, BorderKind::Single);
        assert_eq!(settings.cache_ttl_minutes, 60, "the old file has no TTL");
        assert!(settings.mpv_background, "the old file has no mpv setting");
        assert_eq!(
            settings.download_parallel, 3,
            "the old file has no parallel setting"
        );
    }

    /// The file written by save_to is read back by load_from with the same
    /// choices; save() itself is a no-op in tests so the real file is safe.
    #[test]
    fn saved_settings_load_back_from_disk() {
        let path =
            std::env::temp_dir().join(format!("biliterm-settings-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let settings = Settings {
            style_mode: StyleMode::Filled,
            sidebar_position: SidebarPosition::Top,
            theme: "Nord".to_string(),
            border: BorderKind::Heavy,
            cache_ttl_minutes: 15,
            mpv_background: false,
            download_parallel: 7,
        };
        save_to(&path, &settings);
        let back = load_from(&path);
        assert_eq!(back.style_mode, StyleMode::Filled);
        assert_eq!(back.sidebar_position, SidebarPosition::Top);
        assert_eq!(back.theme, "Nord");
        assert_eq!(back.border, BorderKind::Heavy);
        assert_eq!(back.cache_ttl_minutes, 15);
        assert!(!back.mpv_background);
        assert_eq!(back.download_parallel, 7);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn every_choice_round_trips() {
        let settings = Settings {
            style_mode: StyleMode::Filled,
            sidebar_position: SidebarPosition::Bottom,
            theme: "Dracula".to_string(),
            border: BorderKind::Rounded,
            cache_ttl_minutes: 120,
            mpv_background: false,
            download_parallel: 5,
        };
        let json = serde_json::to_string(&settings).expect("serialize");
        let back: Settings = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.style_mode, StyleMode::Filled);
        assert_eq!(back.sidebar_position, SidebarPosition::Bottom);
        assert_eq!(back.theme, "Dracula");
        assert_eq!(back.border, BorderKind::Rounded);
        assert_eq!(back.cache_ttl_minutes, 120);
        assert!(!back.mpv_background);
        assert_eq!(back.download_parallel, 5);
    }
}
