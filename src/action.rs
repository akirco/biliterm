//! The view-to-controller protocol.
//!
//! Views only hold a proxy to the event loop, so `ui` never depends on `app`.
//! The controller owns the handler that turns each [`Action`] into work.
//! Living here keeps both sides depending on the protocol instead of the
//! controller importing it from the view's state.

use crate::model::Card;
use crate::model::provider::{AuthorId, ContentId};
use crate::model::view::{CommentSort, DetailTab};
use crate::quality::Quality;
use crate::settings::{BorderKind, NavPosition, StyleMode};
use std::sync::Arc;
use std::time::Duration;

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
    SelectFollowing(usize),
    SelectFolder(i64),
    SelectThread(i64),
    LoadHot,
    Unfollow(AuthorId),
    SendMessage {
        talker: i64,
        text: String,
    },
    PlaySelected,
    QueuePlaylist,

    // Video detail.
    SetDetailTab(DetailTab),
    SetCommentSort {
        video: Arc<ContentId>,
        order: CommentSort,
    },
    SelectPart(i64),
    SetQuality(Quality),
    PlaybackTick {
        cid: i64,
        playing: bool,
        position: Duration,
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
        quality: Quality,
        title: String,
    },

    // Preferences.
    SetStyleMode(StyleMode),
    SetTheme(usize),
    SetNavPosition(NavPosition),
    SetTtl(u32),
    SetMpvBackground(bool),
    SetBorderStyle(BorderKind),
}

// Keep the message small: every proxy send and queued action copies it.
const _: () = assert!(std::mem::size_of::<Action>() <= 96);
