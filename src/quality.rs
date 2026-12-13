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
/// player. The atomic lives here so neither of them orders memory by hand.
#[derive(Debug)]
pub(crate) struct QualityCell(std::sync::atomic::AtomicU8);

impl QualityCell {
    pub(crate) fn new(quality: Quality) -> Self {
        Self(std::sync::atomic::AtomicU8::new(quality.qn()))
    }

    pub(crate) fn get(&self) -> Quality {
        Quality::from_qn(self.0.load(std::sync::atomic::Ordering::Relaxed))
    }

    pub(crate) fn set(&self, quality: Quality) {
        self.0
            .store(quality.qn(), std::sync::atomic::Ordering::Relaxed);
    }
}

impl Quality {
    pub(crate) const DEFAULT: Self = Self::P480;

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

    /// Read a `qn` back; anything unknown falls back to 480P.
    pub(crate) fn from_qn(qn: u8) -> Self {
        match qn {
            16 => Self::P360,
            64 => Self::P720,
            80 => Self::P1080,
            _ => Self::P480,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qn_and_label_round_trip() {
        for quality in [Quality::P360, Quality::P480, Quality::P720, Quality::P1080] {
            assert_eq!(Quality::from_qn(quality.qn()), quality);
        }
    }

    #[test]
    fn the_cycle_wraps_back_to_360() {
        assert_eq!(Quality::P360.next(), Quality::P480);
        assert_eq!(Quality::P480.next(), Quality::P720);
        assert_eq!(Quality::P720.next(), Quality::P1080);
        assert_eq!(Quality::P1080.next(), Quality::P360);
    }

    #[test]
    fn an_unknown_qn_falls_back_to_480() {
        assert_eq!(Quality::from_qn(0), Quality::P480);
        assert_eq!(Quality::from_qn(255), Quality::P480);
    }
}
