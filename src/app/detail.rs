//! The video detail page's state, kept while the user scrolls and plays.

use crate::model::Card;
use crate::model::page::{Page, Screen};
use crate::quality::Quality;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// What the user did on a video. Kept per bvid, so a button still toggles
/// the right way after the page was left and opened again.
#[derive(Clone, Copy, Default)]
pub struct VideoActions {
    pub liked: bool,
    pub coin: bool,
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
            Self::Coined => actions.coin,
            Self::Favorited => actions.favorited,
            Self::Following => actions.following.unwrap_or(cached_following),
        }
    }

    pub(crate) fn set(self, actions: &mut VideoActions, value: bool) {
        match self {
            Self::Liked => actions.liked = value,
            Self::Coined => actions.coin = value,
            Self::Favorited => actions.favorited = value,
            Self::Following => actions.following = Some(value),
        }
    }
}

/// Which pane the video page shows on the right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailTab {
    Info,
    Comments,
}

/// How the comments are ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentSort {
    /// Newest first, the 最新 tab.
    Latest,
    /// The order the API returns, the 默认 tab.
    Default,
}

impl CommentSort {
    /// Whether this is the 最新 order.
    pub fn is_latest(self) -> bool {
        self == Self::Latest
    }
}

/// Whether a detail page already carries everything, or is a card seed that
/// still needs the video info and the comments. The caller knows where the
/// detail came from, so it says so instead of the page guessing from a `cid`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DetailLoad {
    /// Built from a card: the cid, the description and the comments are missing.
    Seed,
    /// Came back from the cache: it is complete.
    Full,
}

/// It carries no generation of its own: a detail is a screen of the page it was
/// opened from, so `PageState::generation` decides what is stale.
pub struct DetailState {
    pub tab: DetailTab,
    pub comment_sort: CommentSort,
    pub bvid: Option<String>,
    /// The rendition the player should fetch. Kept across re-renders, so a
    /// theme change or an action button does not drop the user back to 480P.
    pub quality: Quality,
    /// The part (分P) the user picked, as its cid. Kept across re-renders so a
    /// theme change draws the same part; None is the first one.
    pub part_cid: Option<i64>,
    /// The card that opened the page, used until the video info call returns.
    pub seed: Option<Card>,
    /// The screen the back button returns to: the list page, or a user
    /// homepage the video was opened from.
    pub back: Screen,
    /// The file the player has open, so a re-render can pick it up again.
    pub media: Option<PathBuf>,
    /// Whether the player was playing when the page was re-rendered.
    pub playing: bool,
    /// Where the playback was, so a re-render can continue from there.
    pub position: Duration,
    /// Which of the action buttons were already used, by bvid.
    pub actions: HashMap<String, VideoActions>,
}

impl Default for DetailState {
    fn default() -> Self {
        Self {
            tab: DetailTab::Info,
            comment_sort: CommentSort::Default,
            bvid: None,
            quality: Quality::DEFAULT,
            part_cid: None,
            seed: None,
            back: Screen::List(Page::Recommend),
            media: None,
            playing: false,
            position: Duration::ZERO,
            actions: HashMap::new(),
        }
    }
}
