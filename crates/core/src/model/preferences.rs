//! Display and layout preferences shared by the theme, the settings page, and
//! the persisted settings file.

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
pub enum SidebarPosition {
    #[default]
    Left,
    Top,
    Right,
    Bottom,
}

impl SidebarPosition {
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
    pub fn is_horizontal(self) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_sidebar_position_cycles_left_top_right_bottom() {
        let mut position = SidebarPosition::Left;
        let mut seen = vec![position];
        for _ in 0..3 {
            position = position.next();
            seen.push(position);
        }
        assert_eq!(
            seen,
            vec![
                SidebarPosition::Left,
                SidebarPosition::Top,
                SidebarPosition::Right,
                SidebarPosition::Bottom
            ]
        );
        assert_eq!(SidebarPosition::Bottom.next(), SidebarPosition::Left);
    }
}
