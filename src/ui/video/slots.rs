//! The video page's live widget handles, kept across re-renders so a theme
//! change keeps the player, the bar, and the scroll state.

use crate::model::source::ContentId;
use crate::model::stream::Stream;
use crate::ui::components::toast::Toast;
use crate::ui::context::PlaybackService;
use crate::ui::layouts::Grid;
use crate::ui::slots::{Slot, cancel_timer};
use crate::ui::state::Ui;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

/// A shared action the detail page exposes to the key handler.
pub(crate) type PlaybackAction = Rc<dyn Fn()>;
/// A hook a widget can call later, once the action exists.
pub(crate) type PlaybackHook = Rc<RefCell<Option<PlaybackAction>>>;

/// The progress bar's two halves, with the video they were drawn for.
#[derive(Clone)]
pub(crate) struct PlaybackBar {
    pub video: ContentId,
    pub fill: Text,
    pub rest: Text,
}

/// The player's live widgets, kept across re-renders so a theme change does
/// not restart the player or empty the progress bar.
#[derive(Clone, Default)]
pub(crate) struct PlayerSlots {
    pub video: Slot<VideoView>,
    pub bar: Slot<PlaybackBar>,
    pub timer: Slot<TimerId>,
    /// The play action and the album of the current render: the single event
    /// handler on the player reads these slots.
    pub play: Slot<PlaybackAction>,
    /// The download feeding the player, kept across re-renders so a theme
    /// change does not restart it.
    pub stream: Slot<Arc<Stream>>,
    /// The play glyph and status line of the current render.
    pub play_label: Slot<Text>,
    pub status: Slot<Text>,
    /// The quality label of the current render; its click handler reads it
    /// through a `Weak` so it does not capture the text it is registered on.
    pub quality_label: Slot<Text>,
    /// The current part's cid, shared with the controller's background extras.
    pub cid: Rc<Cell<i64>>,
    /// The known length in seconds, shared with the background extras.
    pub known_length: Rc<Cell<u64>>,
}

impl PlayerSlots {
    /// Drop the widgets rebuilt on every detail render, keeping the player and
    /// its download.
    fn clear_page(&self) {
        self.bar.clear();
        self.play_label.clear();
        self.status.clear();
        self.quality_label.clear();
    }

    /// Stop the player and cancel its timer.
    fn close(&self, tui: &opentui::prelude::App) {
        if let Some(player) = self.video.take() {
            player.close();
        }
        self.play.clear();
        cancel_timer(tui, &self.timer);
        self.clear_page();
    }

    /// Drop the play action and page widgets while keeping the player alive for
    /// the mini window.
    fn park(&self) {
        self.play.clear();
        self.clear_page();
    }
}

/// The player's clock and cid cells for a seeded detail page.
pub(crate) struct VideoSeed {
    pub known_length: Rc<Cell<u64>>,
    pub part_cid: Rc<Cell<i64>>,
}

/// The action buttons' labels. A toggle repaints its own button through these
/// instead of rebuilding the page.
#[derive(Clone, Default)]
pub(crate) struct ActionButtons {
    pub like_label: Slot<Text>,
    pub coin_label: Slot<Text>,
    pub favorite_label: Slot<Text>,
    /// The follow button's label, so the relation answer can repaint it
    /// without rebuilding the page.
    pub follow_label: Slot<Text>,
    /// The autoplay toggle's label, repainted when it is clicked.
    pub autoplay_related_label: Slot<Text>,
}

impl ActionButtons {
    fn clear(&self) {
        self.like_label.clear();
        self.coin_label.clear();
        self.favorite_label.clear();
        self.follow_label.clear();
        self.autoplay_related_label.clear();
    }
}

/// The scrollable content panes of the current render, so an action can patch
/// them in place.
#[derive(Clone, Default)]
pub(crate) struct ContentSlots {
    pub scroll: Slot<ScrollBox>,
    /// The info column and the comment list of the current render.
    pub info_col: Slot<View>,
    pub comments_box: Slot<View>,
    /// The related pane and its grid: the background extras refill both, and
    /// the grid is the active one while the 相关 tab is showing.
    pub related_panel: Slot<View>,
    pub related_grid: Slot<Grid>,
    /// The comment field of the current render. Escape checks whether it has
    /// the focus before it closes the page.
    pub comment_input: Slot<Input>,
}

impl ContentSlots {
    fn clear(&self) {
        self.scroll.clear();
        self.info_col.clear();
        self.comments_box.clear();
        self.related_panel.clear();
        self.related_grid.clear();
        self.comment_input.clear();
    }
}

/// The video page's live widgets, grouped by what owns them; kept across
/// re-renders so a theme change keeps the player, the bar, and the scroll
/// state. The user homepage's follow label lives outside the video groups.
#[derive(Clone, Default)]
pub(crate) struct DetailSlots {
    pub player: PlayerSlots,
    pub action_buttons: ActionButtons,
    pub content: ContentSlots,
    /// The follow button's label on a user homepage, kept apart from the video
    /// page's so the two screens never repaint each other's button.
    pub user_follow_label: Slot<Text>,
}

impl DetailSlots {
    /// Drop the widgets, timer, and player of the video page. The controller
    /// stops the download and resets its own media state.
    fn clear_video(&self, tui: &opentui::prelude::App, hover: &Rc<RefCell<Vec<View>>>) {
        self.player.close(tui);
        self.clear_page(hover);
    }

    /// Drop the detail page's widgets while keeping the player, its timer, and
    /// its download alive for the mini window.
    fn park_video(&self, hover: &Rc<RefCell<Vec<View>>>) {
        self.player.park();
        self.clear_page(hover);
    }

    /// Drop the action and content widgets of the detail page, leaving the
    /// player's player-lifetime slots alone.
    fn clear_page(&self, hover: &Rc<RefCell<Vec<View>>>) {
        self.action_buttons.clear();
        self.content.clear();
        hover.borrow_mut().clear();
    }

    /// Drop the follow label of a user homepage.
    fn clear_user(&self) {
        self.user_follow_label.clear();
    }
}

/// The player's shared handles, without the `Ui` that owns the view tree.
///
/// The single event handler registered on the player keeps this: a `Ui` would
/// own the player, the player owns the handler, and the handler would own the
/// tree again.
#[derive(Clone)]
pub(crate) struct PlaybackHandles {
    pub stream: Slot<Arc<Stream>>,
    pub playback: PlaybackService,
    pub action_sender: AppProxy,
    pub toast: Toast,
}

impl Ui {
    /// The handles the player needs, taken separately so a player handler does
    /// not hold the whole `Ui`.
    pub(crate) fn playback(&self, playback: &PlaybackService) -> PlaybackHandles {
        PlaybackHandles {
            stream: self.detail.player.stream.clone(),
            playback: playback.clone(),
            action_sender: self.action_sender.clone(),
            toast: self.toast.clone(),
        }
    }

    /// Drop the player and its widgets when the video page is left. A partial
    /// download stays on disk for the next visit.
    pub(crate) fn leave_video(&self, tui: &opentui::prelude::App) {
        self.mini.hide();
        self.detail.clear_video(tui, &self.hover);
    }

    /// Take the active stream out of the player slot so the controller can
    /// stop it.
    pub(crate) fn take_playback_stream(&self) -> Option<Arc<Stream>> {
        self.detail.player.stream.borrow_mut().take()
    }

    /// Move the live player into the mini window, keeping its timer and
    /// download running. Returns false when there is no player to keep.
    pub(crate) fn minimize_video(&self) -> bool {
        let video = self.detail.player.video.borrow().clone();
        let Some(video) = video else {
            return false;
        };
        self.mini.show(&video);
        self.detail.park_video(&self.hover);
        true
    }

    /// Whether the mini player is currently showing.
    pub(crate) fn mini_active(&self) -> bool {
        self.mini.is_active()
    }

    /// Drop the widgets that belong to a user homepage.
    pub(crate) fn leave_user(&self) {
        self.detail.clear_user();
    }

    /// Clear the comment field after a comment was sent.
    pub(crate) fn clear_comment_input(&self) {
        if let Some(input) = self.detail.content.comment_input.borrow().clone() {
            input.set_value("");
        }
    }

    /// Run the player's play/pause action when the video page has one.
    pub(crate) fn toggle_play(&self) {
        let action = self.detail.player.play.borrow().clone();
        if let Some(action) = action {
            action();
        }
    }

    /// The rendered video panes the background extras patch in place.
    pub(crate) fn video_panes(&self) -> Option<(View, View)> {
        let info = self.detail.content.info_col.borrow().clone()?;
        let comments = self.detail.content.comments_box.borrow().clone()?;
        Some((info, comments))
    }

    /// The comment list pane of the current render, for an order change.
    pub(crate) fn comments_box(&self) -> Option<View> {
        self.detail.content.comments_box.borrow().clone()
    }

    /// The related pane of the current render, for the background extras.
    pub(crate) fn related_panel(&self) -> Option<View> {
        self.detail.content.related_panel.borrow().clone()
    }

    /// The player's clock and cid cells for a seeded detail page.
    pub(crate) fn video_seed(&self) -> VideoSeed {
        VideoSeed {
            known_length: self.detail.player.known_length.clone(),
            part_cid: self.detail.player.cid.clone(),
        }
    }
}
