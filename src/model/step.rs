//! A one-step move through an ordered set: back or forward.

/// Which way a one-step move goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Back,
    Forward,
}

impl Step {
    /// The signed amount a page cursor moves by.
    pub(crate) fn delta(self) -> i32 {
        match self {
            Self::Back => -1,
            Self::Forward => 1,
        }
    }
}
