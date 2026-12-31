//! The video page's live widget handles, kept across re-renders so a theme
//! change keeps the player, the bar, and the scroll state.

use crate::domain::model::source::ContentId;
use crate::domain::model::stream::Stream;
use crate::ui::components::toast::Toast;
use crate::ui::context::PlaybackService;
use crate::ui::layouts::Grid;
use crate::ui::state::Ui;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

/// A shared action the detail page exposes to the key handler.
pub(crate) type PlaybackAction = Rc<dyn Fn()>;
/// A hook a widget can call later, once the action exists.
pub(crate) type PlaybackHook = Rc<RefCell<Option<PlaybackAction>>>;

/// The player's live widgets, kept across re-renders so a theme change does
/// not restart the player or empty the progress bar.
#[derive(Clone, Default)]
pub(crate) struct PlayerSlots {
    pub video: Rc<RefCell<Option<VideoView>>>,
    /// The progress bar's two halves, with the video they were drawn for.
    pub bar: Rc<RefCell<Option<(ContentId, Text, Text)>>>,
    pub timer: Rc<RefCell<Option<TimerId>>>,
    /// The play action and the album of the current render: the single event
    /// handler on the player reads these slots.
    pub play: Rc<RefCell<Option<PlaybackAction>>>,
    /// The download feeding the player, kept across re-renders so a theme
    /// change does not restart it.
    pub stream: Rc<RefCell<Option<Arc<Stream>>>>,
    /// The play glyph and status line of the current render.
    pub play_label: Rc<RefCell<Option<Text>>>,
    pub status: Rc<RefCell<Option<Text>>>,
    /// The quality label of the current render; its click handler reads it
    /// through a `Weak` so it does not capture the text it is registered on.
    pub quality_label: Rc<RefCell<Option<Text>>>,
    /// The current part's cid, shared with the controller's background extras.
    pub cid: Rc<Cell<i64>>,
    /// The known length in seconds, shared with the background extras.
    pub known_length: Rc<Cell<u64>>,
}

/// The action buttons' labels. A toggle repaints its own button through these
/// instead of rebuilding the page.
#[derive(Clone, Default)]
pub(crate) struct ActionSlots {
    pub like_label: Rc<RefCell<Option<Text>>>,
    pub coin_label: Rc<RefCell<Option<Text>>>,
    pub favorite_label: Rc<RefCell<Option<Text>>>,
    /// The follow button's label, so the relation answer can repaint it
    /// without rebuilding the page.
    pub follow_label: Rc<RefCell<Option<Text>>>,
    /// The autoplay toggle's label, repainted when it is clicked.
    pub autoplay_label: Rc<RefCell<Option<Text>>>,
}

/// The scrollable content panes of the current render, so an action can patch
/// them in place.
#[derive(Clone, Default)]
pub(crate) struct ContentSlots {
    pub scroll: Rc<RefCell<Option<ScrollBox>>>,
    /// The info column and the comment list of the current render.
    pub info_col: Rc<RefCell<Option<View>>>,
    pub comments_box: Rc<RefCell<Option<View>>>,
    /// The related pane and its grid: the background extras refill both, and
    /// the grid is the active one while the 相关 tab is showing.
    pub related_panel: Rc<RefCell<Option<View>>>,
    pub related_grid: Rc<RefCell<Option<Grid>>>,
    /// The comment field of the current render. Escape checks whether it has
    /// the focus before it closes the page.
    pub comment_input: Rc<RefCell<Option<Input>>>,
}

/// The video page's live widgets, grouped by what owns them; kept across
/// re-renders so a theme change keeps the player, the bar, and the scroll
/// state. The user homepage's follow label lives outside the video groups.
#[derive(Clone, Default)]
pub(crate) struct DetailSlots {
    pub player: PlayerSlots,
    pub actions: ActionSlots,
    pub content: ContentSlots,
    /// The follow button's label on a user homepage, kept apart from the video
    /// page's so the two screens never repaint each other's button.
    pub user_follow_label: Rc<RefCell<Option<Text>>>,
}

impl DetailSlots {
    /// Drop the widgets, timer, and player of the video page. The controller
    /// stops the download and resets its own media state.
    fn clear_video(&self, tui: &opentui::prelude::App, hover: &Rc<RefCell<Vec<View>>>) {
        let player = self.player.video.borrow_mut().take();
        if let Some(player) = player {
            player.close();
        }
        self.player.play.borrow_mut().take();
        let timer = self.player.timer.borrow_mut().take();
        if let Some(timer) = timer {
            tui.cancel_timer(timer);
        }
        self.clear_page(hover);
    }

    /// Drop the detail page's widgets while keeping the player, its timer, and
    /// its download alive for the mini window.
    fn park_video(&self, hover: &Rc<RefCell<Vec<View>>>) {
        self.player.play.borrow_mut().take();
        self.clear_page(hover);
    }

    /// Drop the widgets that belong to the detail page itself, leaving the
    /// player, timer, and stream slots alone.
    fn clear_page(&self, hover: &Rc<RefCell<Vec<View>>>) {
        self.player.bar.borrow_mut().take();
        self.player.play_label.borrow_mut().take();
        self.player.status.borrow_mut().take();
        self.player.quality_label.borrow_mut().take();
        self.actions.like_label.borrow_mut().take();
        self.actions.coin_label.borrow_mut().take();
        self.actions.favorite_label.borrow_mut().take();
        self.actions.follow_label.borrow_mut().take();
        self.actions.autoplay_label.borrow_mut().take();
        self.content.scroll.borrow_mut().take();
        self.content.info_col.borrow_mut().take();
        self.content.comments_box.borrow_mut().take();
        self.content.related_panel.borrow_mut().take();
        self.content.related_grid.borrow_mut().take();
        self.content.comment_input.borrow_mut().take();
        hover.borrow_mut().clear();
    }

    /// Drop the follow label of a user homepage.
    fn clear_user(&self) {
        self.user_follow_label.borrow_mut().take();
    }
}

/// The player's shared handles, without the `Ui` that owns the view tree.
///
/// The single event handler registered on the player keeps this: a `Ui` would
/// own the player, the player owns the handler, and the handler would own the
/// tree again.
#[derive(Clone)]
pub(crate) struct PlaybackHandles {
    pub stream: Rc<RefCell<Option<Arc<Stream>>>>,
    pub playback: PlaybackService,
    pub actions: AppProxy,
    pub toast: Toast,
}

impl Ui {
    /// The handles the player needs, taken separately so a player handler does
    /// not hold the whole `Ui`.
    pub(crate) fn playback(&self, playback: &PlaybackService) -> PlaybackHandles {
        PlaybackHandles {
            stream: self.detail.player.stream.clone(),
            playback: playback.clone(),
            actions: self.actions.clone(),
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
    pub(crate) fn video_seed(&self) -> (Rc<Cell<u64>>, Rc<Cell<i64>>) {
        (
            self.detail.player.known_length.clone(),
            self.detail.player.cid.clone(),
        )
    }
}
