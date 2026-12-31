//! The video detail page's state, kept while the user scrolls and plays.

use crate::model::Card;
use crate::model::interaction::{CommentSort, DetailTab, Flag, VideoActions};
use crate::model::page::{Page, Screen};
use crate::model::source::ContentId;
use crate::quality::Quality;
use crate::ui::view::DetailView;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How often the watch progress is reported while playing.
const REPORT_INTERVAL: Duration = Duration::from_secs(15);

/// What one playback tick means for the watch-history heartbeat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlaybackReport {
    pub history_due: bool,
    pub playback_stopped: bool,
}

/// It carries no generation of its own: a detail is a screen of the page it was
/// opened from, so `PageState::generation` decides what is stale.
pub struct DetailState {
    tab: DetailTab,
    comment_sort: CommentSort,
    video: Option<ContentId>,
    /// The rendition the player should fetch. Kept across re-renders, so a
    /// theme change or an action button does not drop the user back to the
    /// default quality.
    quality: Quality,
    /// The part (分P) the user picked, as its cid. Kept across re-renders so a
    /// theme change draws the same part; None is the first one.
    part_cid: Option<i64>,
    /// The card that opened the page, used until the video info call returns.
    seed: Option<Card>,
    /// The screen the back button returns to: the list page, or a user
    /// homepage the video was opened from.
    back: Screen,
    /// The file the player has open, so a re-render can pick it up again.
    media: Option<PathBuf>,
    /// Whether the player was playing when the page was re-rendered.
    playing: bool,
    /// Where the playback was, so a re-render can continue from there.
    position: Duration,
    /// Which of the action buttons were already used, by content id.
    video_actions: Rc<HashMap<ContentId, VideoActions>>,
    /// Whether a finished video should continue with the first related one.
    /// Off by default and kept across videos until the user changes it.
    autoplay_related: bool,
    /// Player audio gain, 0.0 to 1.0. Kept across re-renders and videos.
    volume: f32,
    /// Whether the player audio is muted.
    muted: bool,
    /// The last watch-history heartbeat and whether playback was active then.
    last_report: Option<Instant>,
    reported_playing: bool,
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
            video_actions: Rc::new(HashMap::new()),
            autoplay_related: false,
            volume: 1.0,
            muted: false,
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
            autoplay_related: self.autoplay_related,
            volume: self.volume,
            muted: self.muted,
            video_actions: self.video_actions.clone(),
        }
    }

    pub(crate) fn set_tab(&mut self, tab: DetailTab) {
        self.tab = tab;
    }

    pub(crate) fn comment_sort(&self) -> CommentSort {
        self.comment_sort
    }

    pub(crate) fn set_comment_sort(&mut self, order: CommentSort) {
        self.comment_sort = order;
    }

    pub(crate) fn video(&self) -> Option<ContentId> {
        self.video.clone()
    }

    pub(crate) fn is_current_video(&self, video: &ContentId) -> bool {
        self.video.as_ref() == Some(video)
    }

    pub(crate) fn seed(&self) -> Option<Card> {
        self.seed.clone()
    }

    pub(crate) fn back(&self) -> Screen {
        self.back
    }

    /// Point the video page back at the screen it was reopened from.
    pub(crate) fn set_back(&mut self, back: Screen) {
        self.back = back;
    }

    /// Whether the player has a file open (so the mini window can keep it).
    pub(crate) fn has_media(&self) -> bool {
        self.media.is_some()
    }

    pub(crate) fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
    }

    pub(crate) fn autoplay_related(&self) -> bool {
        self.autoplay_related
    }

    pub(crate) fn set_autoplay_related(&mut self, enabled: bool) {
        self.autoplay_related = enabled;
    }

    pub(crate) fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
    }

    pub(crate) fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// Open a video on the detail page, returning to `back` when it closes.
    pub(crate) fn open_video(&mut self, card: Card, back: Screen) {
        self.back = back;
        self.video = Some(card.id.clone());
        self.part_cid = None;
        self.seed = Some(card);
    }

    /// Choose a part (分P) and restart the player on it.
    pub(crate) fn select_part(&mut self, cid: i64) {
        self.part_cid = Some(cid);
        self.position = Duration::ZERO;
        self.media = None;
    }

    /// Drop the player state when the video page is left.
    pub(crate) fn leave_video(&mut self) {
        self.media = None;
        self.playing = false;
        self.position = Duration::ZERO;
    }

    /// The player opened `path` for the detail.
    pub(crate) fn playback_opened(&mut self, path: PathBuf) {
        self.media = Some(path);
        self.playing = true;
    }

    pub(crate) fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
    }

    /// Drop the player's file and playing marker.
    pub(crate) fn clear_playback(&mut self) {
        self.media = None;
        self.playing = false;
    }

    /// Remember the new value of one action button for `video`.
    pub(crate) fn record_action(&mut self, video: &ContentId, flag: Flag, value: bool) {
        let video_actions = Rc::make_mut(&mut self.video_actions);
        let entry = video_actions.entry(video.clone()).or_default();
        flag.set(entry, value);
    }

    /// The action state already recorded for `video`, if any.
    pub(crate) fn video_actions(&self, video: &ContentId) -> Option<VideoActions> {
        self.video_actions.get(video).copied()
    }

    /// Record the relation from a detail payload, but only the first time: an
    /// action the user already took this session wins. Returns whether this was
    /// the unknown relation.
    pub(crate) fn observe_following(&mut self, video: &ContentId, following: bool) -> bool {
        let video_actions = Rc::make_mut(&mut self.video_actions);
        let entry = video_actions.entry(video.clone()).or_default();
        let unknown = entry.following.is_none();
        if unknown {
            entry.following = Some(following);
        }
        unknown
    }

    /// Record one playback tick and decide whether the watch history is due
    /// (started or still playing after the interval) or stopped.
    pub(crate) fn record_playback(&mut self, playing: bool, position: Duration) -> PlaybackReport {
        self.position = position;
        self.playing = playing;
        let history_due = playing
            && self
                .last_report
                .is_none_or(|at: Instant| at.elapsed() >= REPORT_INTERVAL);
        let playback_stopped = !playing && self.reported_playing;
        if history_due || playback_stopped {
            self.last_report = Some(Instant::now());
        }
        self.reported_playing = playing;
        PlaybackReport {
            history_due,
            playback_stopped,
        }
    }
}
