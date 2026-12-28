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

/// How many downloads run at once. The settings row cycles these.
pub const DOWNLOAD_PARALLEL_CHOICES: [u8; 4] = [1, 3, 5, 7];

/// What a first run starts with: three at a time.
pub const DEFAULT_DOWNLOAD_PARALLEL: u8 = 3;

/// The choice after `count` around [`DOWNLOAD_PARALLEL_CHOICES`].
pub fn next_download_parallel(count: u8) -> u8 {
    match DOWNLOAD_PARALLEL_CHOICES
        .iter()
        .position(|choice| *choice == count)
    {
        Some(index) => DOWNLOAD_PARALLEL_CHOICES[(index + 1) % DOWNLOAD_PARALLEL_CHOICES.len()],
        None => DOWNLOAD_PARALLEL_CHOICES[0],
    }
}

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
            nav_position: NavPosition::default(),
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
        assert_eq!(settings.nav_position, NavPosition::Left);
        assert_eq!(settings.theme, "");
        assert_eq!(settings.border, BorderKind::Single);
        assert_eq!(settings.cache_ttl_minutes, 60);
        assert!(settings.mpv_background);
        assert_eq!(settings.download_parallel, 3);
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
            nav_position: NavPosition::Top,
            theme: "Nord".to_string(),
            border: BorderKind::Heavy,
            cache_ttl_minutes: 15,
            mpv_background: false,
            download_parallel: 7,
        };
        save_to(&path, &settings);
        let back = load_from(&path);
        assert_eq!(back.style_mode, StyleMode::Filled);
        assert_eq!(back.nav_position, NavPosition::Top);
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
            nav_position: NavPosition::Bottom,
            theme: "Dracula".to_string(),
            border: BorderKind::Rounded,
            cache_ttl_minutes: 120,
            mpv_background: false,
            download_parallel: 5,
        };
        let json = serde_json::to_string(&settings).expect("serialize");
        let back: Settings = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.style_mode, StyleMode::Filled);
        assert_eq!(back.nav_position, NavPosition::Bottom);
        assert_eq!(back.theme, "Dracula");
        assert_eq!(back.border, BorderKind::Rounded);
        assert_eq!(back.cache_ttl_minutes, 120);
        assert!(!back.mpv_background);
        assert_eq!(back.download_parallel, 5);
    }

    #[test]
    fn the_download_parallelism_cycles_through_its_choices() {
        let mut count = DOWNLOAD_PARALLEL_CHOICES[0];
        let mut seen = vec![count];
        for _ in 0..DOWNLOAD_PARALLEL_CHOICES.len() - 1 {
            count = next_download_parallel(count);
            seen.push(count);
        }
        assert_eq!(seen, DOWNLOAD_PARALLEL_CHOICES.to_vec());
        assert_eq!(
            next_download_parallel(DOWNLOAD_PARALLEL_CHOICES[3]),
            DOWNLOAD_PARALLEL_CHOICES[0]
        );
        assert_eq!(next_download_parallel(4), DOWNLOAD_PARALLEL_CHOICES[0]);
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
