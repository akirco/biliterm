//! The shared UI handles: the root layout, the mounted lists, the detail views,
//! the dialogs, and the toast.
//!
//! These live above the components and below the pages. Keeping them out of the
//! domain types means `api` and the controller never know about views.

use crate::model::Card;
use crate::model::Thread;
use crate::model::provider::{AuthorId, ContentId};
use crate::playback::Stream;
use crate::settings::NavPosition;
use crate::settings::StyleMode;
use crate::ui::components::Nav;
use crate::ui::layouts::Grid;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

/// A view asking the controller to do something. Views only have a proxy, so
/// `ui` never depends on `app`; the handler in `app` owns the work.
#[derive(Clone)]
pub(crate) enum Action {
    // Navigation.
    OpenVideo(Box<Card>),
    CloseVideo,
    OpenUser(AuthorId),
    CloseUser,
    OpenMessage {
        uid: i64,
        name: String,
    },
    LoadPage,
    RefreshPage,
    GoTo(crate::model::page::Page),

    // List pages.
    SubmitSearch(String),
    ClearSearch,
    SetHistoryTab(usize),
    SetMessageTab(usize),
    SetMineTab(usize),
    SelectFollowing(AuthorId),
    SelectFolder(i64),
    SelectThread(Thread),
    LoadHot,
    Unfollow(AuthorId),
    SendMessage {
        talker: i64,
        text: String,
    },
    PlaySelected,
    QueuePlaylist,

    // Video detail.
    SetDetailTab(crate::model::view::DetailTab),
    SetCommentSort {
        video: Arc<ContentId>,
        order: crate::model::view::CommentSort,
    },
    SelectPart(i64),
    SetQuality(crate::quality::Quality),
    PlaybackTick {
        cid: i64,
        playing: bool,
        position: std::time::Duration,
    },
    PlaybackOpened(std::path::PathBuf),
    SetPlaying(bool),
    ClearPlayback,
    ToggleLike {
        video: Arc<ContentId>,
    },
    Coin {
        video: Arc<ContentId>,
    },
    ToggleFavorite {
        video: Arc<ContentId>,
    },
    ToggleFollow {
        video: Arc<ContentId>,
        author: Arc<AuthorId>,
    },
    SetUserFollowing {
        author: AuthorId,
        following: bool,
    },
    AddToview {
        video: Arc<ContentId>,
    },
    AddComment {
        video: Arc<ContentId>,
        text: String,
    },
    PlayExternal {
        video: Arc<ContentId>,
        cid: i64,
        quality: crate::quality::Quality,
        title: String,
    },

    // Preferences.
    SetStyleMode(crate::settings::StyleMode),
    SetTheme(usize),
    SetNavPosition(crate::settings::NavPosition),
    SetTtl(u32),
    SetMpvBackground(bool),
    SetBorderStyle(crate::settings::BorderKind),
}

// Keep the message small: every proxy send and queued action copies it.
const _: () = assert!(std::mem::size_of::<Action>() <= 96);

/// A shared action the detail page exposes to the key handler.
pub(crate) type DetailAction = Rc<dyn Fn()>;
/// A hook a widget can call later, once the action exists.
pub(crate) type DetailHook = Rc<RefCell<Option<DetailAction>>>;

/// The shortcut dialog: a centered panel over the page, hidden by default.
#[derive(Clone)]
pub(crate) struct HelpUi {
    pub overlay: View,
    pub panel: View,
    /// The fill of the panel; the border ring around it stays transparent.
    pub inner: View,
    /// The key rows, rebuilt when the theme changes.
    pub body: View,
}

/// The QR login dialog: a centered panel over the page, hidden by default.
#[derive(Clone)]
pub(crate) struct LoginUi {
    pub overlay: View,
    pub panel: View,
    /// The fill of the panel; the border ring around it stays transparent.
    pub inner: View,
    pub qr: Text,
    pub status: Text,
    pub hint: Text,
}

/// The sidebar, the content panel it frames, and the measurements they share.
#[derive(Clone)]
pub(crate) struct Layout {
    pub nav: Nav,
    pub side_panel: View,
    /// The column that holds the content; swapping it with the sidebar is how
    /// the nav moves to the right.
    pub main_panel: View,
    pub content: View,
    pub viewport_width: Rc<Cell<u32>>,
}

/// The trending queries of the search page: every word fetched, the page of
/// them on screen, and the select drawing it. Up/Down and the pointer move the
/// highlight; n/p turn the page.
#[derive(Clone, Default)]
pub(crate) struct HotList {
    /// The select the page of queries is drawn in, so a page turn can replace
    /// its options without rebuilding the page.
    pub list: Option<Select>,
    /// The `热搜 x/y` heading, renamed when the page turns.
    pub head: Option<Text>,
    /// Every keyword fetched; the API has no offset, so paging is local.
    pub words: Vec<String>,
    /// 1-based page of `words` on screen.
    pub page: usize,
    /// The highlighted keyword, for Enter on an empty search field.
    pub picked: Option<String>,
    /// Whether the view has already asked the controller to fetch the list.
    pub requested: bool,
}

impl HotList {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn pages(&self, size: usize) -> usize {
        if self.words.is_empty() {
            0
        } else {
            self.words.len().div_ceil(size)
        }
    }
}

/// The lists mounted in the panes; whichever is active answers Enter.
#[derive(Clone, Default)]
pub(crate) struct List {
    pub active_grid: Rc<RefCell<Option<Grid>>>,
    /// The side list of a two-pane page (followed users, favorite folders).
    pub secondary: Rc<RefCell<Option<Select>>>,
    /// The two panels of a split page: the side list and the content pane.
    /// A style switch reframes them in place; redrawing the page instead would
    /// refetch the pane and drop its selection.
    pub split_panels: Rc<RefCell<Option<(View, View)>>>,
    pub profile_panel: Rc<RefCell<Option<View>>>,
    /// The side lists' shared debounce timer (关注 / 收藏夹 / 消息): wheel
    /// scrolling moves the selection faster than the right pane should reload.
    pub list_timer: Rc<RefCell<Option<TimerId>>>,
}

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
    pub play: Rc<RefCell<Option<DetailAction>>>,
    /// The download feeding the player, kept across re-renders so a theme
    /// change does not restart it.
    pub stream: Rc<RefCell<Option<Arc<Stream>>>>,
    /// The play glyph and status line of the current render.
    pub play_label: Rc<RefCell<Option<Text>>>,
    pub status: Rc<RefCell<Option<Text>>>,
    /// The quality label of the current render; its click handler reads it
    /// through a \`Weak\` so it does not capture the text it is registered on.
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
}

/// The scrollable content panes of the current render, so an action can patch
/// them in place.
#[derive(Clone, Default)]
pub(crate) struct ContentSlots {
    pub scroll: Rc<RefCell<Option<ScrollBox>>>,
    /// The info column and the comment list of the current render.
    pub info_col: Rc<RefCell<Option<View>>>,
    pub comments_box: Rc<RefCell<Option<View>>>,
    /// The comment field of the current render. Escape checks whether it has
    /// the focus before it closes the page.
    pub comment_input: Rc<RefCell<Option<Input>>>,
}

/// The video page's live widgets, grouped by what owns them; kept across
/// re-renders so a theme change keeps the player, the bar, and the scroll
/// state. The user homepage's follow label lives outside the video groups.
#[derive(Clone, Default)]
pub(crate) struct Detail {
    pub player: PlayerSlots,
    pub actions: ActionSlots,
    pub content: ContentSlots,
    /// The follow button's label on a user homepage, kept apart from the video
    /// page's so the two screens never repaint each other's button.
    pub user_follow_label: Rc<RefCell<Option<Text>>>,
}

impl Detail {
    /// Drop the widgets, timer, and player of the video page. The controller
    /// stops the download and resets its own media state.
    pub(crate) fn clear_video(&self, tui: &opentui::prelude::App, hover: &Rc<RefCell<Vec<View>>>) {
        let player = self.player.video.borrow_mut().take();
        if let Some(player) = player {
            player.close();
        }
        self.player.play.borrow_mut().take();
        let timer = self.player.timer.borrow_mut().take();
        if let Some(timer) = timer {
            tui.cancel_timer(timer);
        }
        self.player.bar.borrow_mut().take();
        self.player.play_label.borrow_mut().take();
        self.player.status.borrow_mut().take();
        self.player.quality_label.borrow_mut().take();
        self.actions.like_label.borrow_mut().take();
        self.actions.coin_label.borrow_mut().take();
        self.actions.favorite_label.borrow_mut().take();
        self.actions.follow_label.borrow_mut().take();
        self.content.scroll.borrow_mut().take();
        self.content.info_col.borrow_mut().take();
        self.content.comments_box.borrow_mut().take();
        self.content.comment_input.borrow_mut().take();
        hover.borrow_mut().clear();
    }

    /// Drop the follow label of a user homepage.
    pub(crate) fn clear_user(&self) {
        self.user_follow_label.borrow_mut().take();
    }
}

/// The modal dialogs, built once and hidden until needed.
#[derive(Clone)]
pub(crate) struct Dialogs {
    pub login: LoginUi,
    pub help: HelpUi,
}

/// The toast floating in the top right corner.
#[derive(Clone)]
pub(crate) struct Toast {
    pub view: View,
    pub text: Text,
    pub timer: Rc<RefCell<Option<TimerId>>>,
}

/// The player's shared handles, without the `Ui` that owns the view tree.
///
/// The single event handler registered on the player keeps this: a `Ui` would
/// own the player, the player owns the handler, and the handler would own the
/// tree again.
#[derive(Clone)]
pub(crate) struct PlaybackHandles {
    pub stream: Rc<RefCell<Option<Arc<Stream>>>>,
    pub actions: AppProxy,
    pub toast: Toast,
}

impl Ui {
    /// The handles the player needs, taken separately so a player handler does
    /// not have to hold the whole `Ui`.
    pub(crate) fn playback(&self) -> PlaybackHandles {
        PlaybackHandles {
            stream: self.detail.player.stream.clone(),
            actions: self.actions.clone(),
            toast: self.toast.clone(),
        }
    }
}

/// The user's visual choices, shared between cloned handles.
#[derive(Clone)]
pub(crate) struct Prefs {
    pub theme_index: Rc<Cell<usize>>,
    pub style_mode: Rc<Cell<StyleMode>>,
    /// Where the sidebar is right now. `z` moves it for this run only.
    pub nav_position: Rc<Cell<NavPosition>>,
    /// The position the file keeps. Only the settings row writes it, so a
    /// layout picked with `z` is not saved by an unrelated theme switch.
    pub nav_saved: Rc<Cell<NavPosition>>,
    /// The border style frames are drawn with.
    pub border: Rc<Cell<BorderStyle>>,
    /// How long a cached page stays fresh, in minutes.
    pub ttl_minutes: Rc<Cell<u32>>,
    /// Start mpv in the background (IPC) instead of one-shot commands.
    pub mpv_background: Rc<Cell<bool>>,
}

#[derive(Clone)]
pub(crate) struct Ui {
    pub layout: Layout,
    pub lists: List,
    pub detail: Detail,
    pub dialogs: Dialogs,
    pub toast: Toast,
    pub prefs: Prefs,
    /// The clickable views of the current page. Their hover handlers hold a
    /// `Weak` to this list instead of capturing the view they are registered
    /// on, which would keep a replaced page alive. Cleared on every render.
    pub hover: Rc<RefCell<Vec<View>>>,
    /// The search page's trending list, kept here so Up/Down can move its
    /// highlight from the key handler.
    pub hot: Rc<RefCell<HotList>>,
    /// The search field of the current render, so Escape can tell whether it
    /// still has the focus.
    pub search_input: Rc<RefCell<Option<Input>>>,
    /// The channel back to the controller.
    pub actions: AppProxy,
}
