//! The video rendition the player asks for.
//!
//! Bilibili's API speaks `qn`: 16 / 32 / 64 / 80. The UI only ever needs the
//! four labels and the cycle order, so both live here instead of as magic
//! numbers in the player and the quality picker.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Quality {
    P360,
    P480,
    P720,
    P1080,
}

/// The quality the detail page is fetching, shared between the picker and the
/// player. It only ever lives on the UI thread.
#[derive(Debug)]
pub(crate) struct QualityCell(std::cell::Cell<Quality>);

impl QualityCell {
    pub(crate) fn new(quality: Quality) -> Self {
        Self(std::cell::Cell::new(quality))
    }

    pub(crate) fn get(&self) -> Quality {
        self.0.get()
    }

    pub(crate) fn set(&self, quality: Quality) {
        self.0.set(quality);
    }
}

impl Quality {
    pub(crate) const DEFAULT: Self = Self::P1080;

    /// The `qn` value the API expects.
    pub(crate) fn qn(self) -> u8 {
        match self {
            Self::P360 => 16,
            Self::P480 => 32,
            Self::P720 => 64,
            Self::P1080 => 80,
        }
    }

    /// The label the picker shows.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::P360 => "360P",
            Self::P480 => "480P",
            Self::P720 => "720P",
            Self::P1080 => "1080P",
        }
    }

    /// The next quality in the picker's cycle.
    pub(crate) fn next(self) -> Self {
        match self {
            Self::P360 => Self::P480,
            Self::P480 => Self::P720,
            Self::P720 => Self::P1080,
            Self::P1080 => Self::P360,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qn_values_match_the_api() {
        assert_eq!(Quality::P360.qn(), 16);
        assert_eq!(Quality::P480.qn(), 32);
        assert_eq!(Quality::P720.qn(), 64);
        assert_eq!(Quality::P1080.qn(), 80);
    }

    #[test]
    fn the_cycle_wraps_back_to_360() {
        assert_eq!(Quality::P360.next(), Quality::P480);
        assert_eq!(Quality::P480.next(), Quality::P720);
        assert_eq!(Quality::P720.next(), Quality::P1080);
        assert_eq!(Quality::P1080.next(), Quality::P360);
    }
}
