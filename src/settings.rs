//! The choices that survive a restart: the layout, the palette, and the
//! border style.
//!
//! They are read once at startup, before the layout is built, and written
//! whenever the settings tab changes one, so the page and the file always
//! agree.
//!
//! The file lives at `$XDG_CONFIG_HOME/biliterm/settings.json`. A missing or
//! unreadable file is not an error: the defaults are the app's first-run look,
//! and a file written by an older version fills the new fields in.

use crate::model::provider::Source;
use crate::paths;
use serde::{Deserialize, Serialize};

/// Which of the two layouts a theme paints: frames or filled surfaces.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StyleMode {
    #[default]
    Border,
    Filled,
}

/// Where the sidebar sits: the two sides, and the two bars across the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NavPosition {
    #[default]
    Left,
    Top,
    Right,
    Bottom,
}

impl NavPosition {
    /// The next position around the cycle: left, top, right, bottom, and
    /// round again. The settings row and the `z` key both walk it.
    pub fn next(self) -> Self {
        match self {
            Self::Left => Self::Top,
            Self::Top => Self::Right,
            Self::Right => Self::Bottom,
            Self::Bottom => Self::Left,
        }
    }

    /// Whether the sidebar is a bar across the page rather than a column
    /// beside it.
    pub fn horizontal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

/// The border style, named so the file stays readable and does not depend on
/// the order the settings row cycles through.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BorderKind {
    #[default]
    Single,
    Double,
    Rounded,
    Heavy,
}

/// The cache lifetimes the settings row cycles through, in minutes.
pub const TTL_CHOICES: [u32; 5] = [5, 15, 30, 60, 120];

/// What a first run starts with: an hour.
pub const DEFAULT_TTL_MINUTES: u32 = 60;

/// Whether mpv starts once in the background and is driven over IPC. Off
/// means every play starts a one-shot mpv that exits when the video ends.
pub const DEFAULT_MPV_BACKGROUND: bool = true;

/// The choice after `minutes` around [`TTL_CHOICES`]. A value that is not one
/// of the choices (a hand-edited file) starts the cycle at the first.
pub fn next_ttl(minutes: u32) -> u32 {
    match TTL_CHOICES.iter().position(|choice| *choice == minutes) {
        Some(index) => TTL_CHOICES[(index + 1) % TTL_CHOICES.len()],
        None => TTL_CHOICES[0],
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    /// The content source the app opens with.
    #[serde(default)]
    pub source: Source,
    #[serde(default)]
    pub style_mode: StyleMode,
    #[serde(default)]
    pub nav_position: NavPosition,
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
    /// API key for the YouTube Data API v3; empty falls back to the
    /// `YOUTUBE_API_KEY` environment variable.
    #[serde(default)]
    pub youtube_api_key: String,
}

/// The field's serde default, kept next to [`DEFAULT_TTL_MINUTES`].
fn default_ttl() -> u32 {
    DEFAULT_TTL_MINUTES
}

fn default_mpv_background() -> bool {
    DEFAULT_MPV_BACKGROUND
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            source: Source::default(),
            style_mode: StyleMode::default(),
            nav_position: NavPosition::default(),
            theme: String::new(),
            border: BorderKind::default(),
            cache_ttl_minutes: DEFAULT_TTL_MINUTES,
            mpv_background: DEFAULT_MPV_BACKGROUND,
            youtube_api_key: String::new(),
        }
    }
}

/// The saved settings, or the defaults when there is no file to read.
pub fn load() -> Settings {
    let Some(path) = paths::settings_path() else {
        return Settings::default();
    };
    let Ok(bytes) = std::fs::read(path) else {
        return Settings::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Write the settings, replacing the file. A failure is silent: the choice
/// still applies to this session, and the next launch falls back to the
/// previous file.
pub fn save(settings: &Settings) {
    let Some(path) = paths::settings_path() else {
        return;
    };
    let Ok(data) = serde_json::to_vec_pretty(settings) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = paths::ensure_private_dir(parent);
    }
    let _ = paths::write_private(&path, &data);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_falls_back_to_the_defaults() {
        let settings: Settings = serde_json::from_str("{}").expect("the defaults fill in");
        assert_eq!(settings.source, Source::Bilibili);
        assert_eq!(settings.style_mode, StyleMode::Border);
        assert_eq!(settings.nav_position, NavPosition::Left);
        assert_eq!(settings.theme, "");
        assert_eq!(settings.border, BorderKind::Single);
        assert_eq!(settings.cache_ttl_minutes, 60);
        assert!(settings.mpv_background);
        assert!(settings.youtube_api_key.is_empty());
    }

    #[test]
    fn an_older_file_keeps_the_fields_it_had() {
        let json = r#"{"style_mode":"filled","nav_position":"right"}"#;
        let settings: Settings = serde_json::from_str(json).expect("the new fields default");
        assert_eq!(settings.style_mode, StyleMode::Filled);
        assert_eq!(settings.nav_position, NavPosition::Right);
        assert_eq!(settings.theme, "");
        assert_eq!(settings.border, BorderKind::Single);
        assert_eq!(settings.cache_ttl_minutes, 60, "the old file has no TTL");
        assert!(settings.mpv_background, "the old file has no mpv setting");
    }

    #[test]
    fn every_choice_round_trips() {
        let settings = Settings {
            source: Source::YouTube,
            style_mode: StyleMode::Filled,
            nav_position: NavPosition::Bottom,
            theme: "Dracula".to_string(),
            border: BorderKind::Rounded,
            cache_ttl_minutes: 120,
            mpv_background: false,
            youtube_api_key: "test-key".to_string(),
        };
        let json = serde_json::to_string(&settings).expect("serialize");
        let back: Settings = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.source, Source::YouTube);
        assert_eq!(back.style_mode, StyleMode::Filled);
        assert_eq!(back.nav_position, NavPosition::Bottom);
        assert_eq!(back.theme, "Dracula");
        assert_eq!(back.border, BorderKind::Rounded);
        assert_eq!(back.cache_ttl_minutes, 120);
        assert!(!back.mpv_background);
        assert_eq!(back.youtube_api_key, "test-key");
    }

    /// The cache lifetime row walks its choices and wraps; an unknown value
    /// (a hand-edited file) starts the cycle over.
    #[test]
    fn the_cache_ttl_cycles_through_its_choices() {
        let mut minutes = TTL_CHOICES[0];
        let mut seen = vec![minutes];
        for _ in 0..TTL_CHOICES.len() - 1 {
            minutes = next_ttl(minutes);
            seen.push(minutes);
        }
        assert_eq!(seen, TTL_CHOICES.to_vec());
        assert_eq!(next_ttl(TTL_CHOICES[TTL_CHOICES.len() - 1]), TTL_CHOICES[0]);
        assert_eq!(next_ttl(7), TTL_CHOICES[0]);
    }

    /// The settings row and the `z` key walk the same cycle.
    #[test]
    fn the_nav_position_cycles_left_top_right_bottom() {
        let mut position = NavPosition::Left;
        let mut seen = vec![position];
        for _ in 0..3 {
            position = position.next();
            seen.push(position);
        }
        assert_eq!(
            seen,
            vec![
                NavPosition::Left,
                NavPosition::Top,
                NavPosition::Right,
                NavPosition::Bottom
            ]
        );
        assert_eq!(NavPosition::Bottom.next(), NavPosition::Left);
    }
}
