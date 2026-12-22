//! The video detail page's state, kept while the user scrolls and plays.

use crate::model::Card;
use crate::model::page::{Page, Screen};
use crate::model::provider::ContentId;
use crate::model::view::{CommentSort, DetailTab, DetailView, VideoActions};
use crate::quality::Quality;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// It carries no generation of its own: a detail is a screen of the page it was
/// opened from, so `PageState::generation` decides what is stale.
pub struct DetailState {
    pub tab: DetailTab,
    pub comment_sort: CommentSort,
    pub video: Option<ContentId>,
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
    /// Which of the action buttons were already used, by content id.
    pub actions: Rc<HashMap<ContentId, VideoActions>>,
    /// The last watch-history heartbeat and whether playback was active then.
    pub(crate) last_report: Option<Instant>,
    pub(crate) reported_playing: bool,
}

impl Default for DetailState {
    fn default() -> Self {
        Self {
            tab: DetailTab::Info,
            comment_sort: CommentSort::Default,
            video: None,
            quality: Quality::DEFAULT,
            part_cid: None,
            seed: None,
            back: Screen::List(Page::Recommend),
            media: None,
            playing: false,
            position: Duration::ZERO,
            actions: Rc::new(HashMap::new()),
            last_report: None,
            reported_playing: false,
        }
    }
}

impl DetailState {
    /// Read-only snapshot handed to the view.
    pub(crate) fn view(&self) -> DetailView {
        DetailView {
            tab: self.tab,
            comment_sort: self.comment_sort,
            quality: self.quality,
            part_cid: self.part_cid,
            media: self.media.clone(),
            playing: self.playing,
            position: self.position,
            actions: self.actions.clone(),
        }
    }
}
