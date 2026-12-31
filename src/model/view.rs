//! Interaction state and screen enums shared by the controller and the view.
//!
//! The read-only projections the controller hands to the view live in
//! `ui::views`; this module keeps only the values both sides exchange.

/// What the user did on a video. Kept per content id, so a button still toggles
/// the right way after the page was left and opened again.
#[derive(Clone, Copy, Default, Debug)]
pub struct VideoActions {
    pub liked: bool,
    pub coined: bool,
    pub favorited: bool,
    /// The follow state: `None` until the relation query or the user's click
    /// says which way the button should read.
    pub following: Option<bool>,
}

/// Which video action button a toggle affects.
#[derive(Clone, Copy)]
pub(crate) enum Flag {
    Liked,
    Coined,
    Favorited,
    Following,
}

impl Flag {
    /// The current value. The follow state falls back to the detail's cached
    /// relation when neither the server nor a click has answered yet.
    pub(crate) fn get(self, actions: VideoActions, cached_following: bool) -> bool {
        match self {
            Self::Liked => actions.liked,
            Self::Coined => actions.coined,
            Self::Favorited => actions.favorited,
            Self::Following => actions.following.unwrap_or(cached_following),
        }
    }

    pub(crate) fn set(self, actions: &mut VideoActions, value: bool) {
        match self {
            Self::Liked => actions.liked = value,
            Self::Coined => actions.coined = value,
            Self::Favorited => actions.favorited = value,
            Self::Following => actions.following = Some(value),
        }
    }
}

/// Which pane the video page shows on the right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DetailTab {
    #[default]
    Info,
    Comments,
    Related,
}

/// How the comments are ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CommentSort {
    /// Newest first, the 最新 tab.
    Latest,
    /// The order the API returns, the 默认 tab.
    #[default]
    Default,
}

impl CommentSort {
    /// Whether this is the 最新 order.
    pub fn is_latest(self) -> bool {
        self == Self::Latest
    }
}
