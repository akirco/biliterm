//! The view-to-controller protocol.
//!
//! Views only hold a proxy to the event loop, so `ui` never depends on `app`.
//! The controller owns the handler that turns each [`Action`] into work.
//! Living here keeps both sides depending on the protocol instead of the
//! controller importing it from the view's state.

use crate::domain::model::Card;
use crate::domain::model::page::{DownloadTab, HistoryTab, MessageTab, MineTab};
use crate::domain::model::preferences::{BorderKind, NavPosition, StyleMode};
use crate::domain::model::source::{AuthorId, Capabilities, ContentId};
use crate::domain::model::view::{CommentSort, DetailTab};
use crate::domain::quality::Quality;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub(crate) enum Action {
    // Navigation.
    OpenVideo(Box<Card>),
    CloseVideo,
    RestoreVideo,
    CloseMini,
    OpenUser(AuthorId),
    CloseUser,
    OpenMessage {
        uid: i64,
        name: String,
    },
    LoadPage,
    RefreshPage,
    GoTo(crate::domain::model::page::Page),

    // List pages.
    SubmitSearch(String),
    ClearSearch,
    SetHistoryTab(HistoryTab),
    SetDownloadTab(DownloadTab),
    SetMessageTab(MessageTab),
    SetMineTab(MineTab),
    SelectFollowing(usize),
    SelectFolder(i64),
    SelectThread(i64),
    LoadTrending,
    Unfollow(AuthorId),
    SendMessage {
        talker: i64,
        text: String,
    },
    PlaySelected,
    QueuePlaylist,
    AddDownload(Box<Card>),
    AddDownloads(Vec<Card>),
    CancelDownload(ContentId),
    DeleteDownload(ContentId),
    DeleteSelected,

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
    PlaybackEnded,
    SetAutoplay(bool),
    SetVolume(f32),
    SetMuted(bool),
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
    AddToView {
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
    SetDownloadParallel(u8),
    SetBorderStyle(BorderKind),
}

// Keep the message small: every proxy send and queued action copies it.
const _: () = assert!(std::mem::size_of::<Action>() <= 96);

impl Action {
    /// Whether the active provider can carry out this action. Every variant is
    /// listed so adding a command forces a capability decision here.
    pub(crate) fn is_allowed(&self, capabilities: &Capabilities) -> bool {
        match self {
            Action::SubmitSearch(_) | Action::ClearSearch => capabilities.search,
            Action::SetHistoryTab(_) => capabilities.history,
            Action::SetDownloadTab(_) => capabilities.download,
            Action::SetMessageTab(_) | Action::SelectThread(_) | Action::SendMessage { .. } => {
                capabilities.messages
            }
            Action::SetMineTab(_) => capabilities.mine,
            Action::SelectFollowing(_) | Action::Unfollow(_) => {
                capabilities.following || capabilities.follow
            }
            Action::SelectFolder(_) => capabilities.favorites,
            Action::LoadTrending => capabilities.trending_search,
            Action::SetCommentSort { .. } | Action::AddComment { .. } => capabilities.comments,
            Action::ToggleLike { .. } => capabilities.like,
            Action::Coin { .. } => capabilities.coin,
            Action::ToggleFavorite { .. } => capabilities.favorite,
            Action::ToggleFollow { .. } | Action::SetUserFollowing { .. } => capabilities.follow,
            Action::AddToView { .. } => capabilities.watch_later,
            Action::AddDownload(_)
            | Action::AddDownloads(_)
            | Action::CancelDownload(_)
            | Action::DeleteDownload(_) => capabilities.download,
            Action::DeleteSelected => {
                capabilities.history || capabilities.favorites || capabilities.download
            }
            Action::PlayExternal { .. } | Action::PlaySelected | Action::QueuePlaylist => {
                capabilities.external_play
            }
            Action::OpenVideo(_)
            | Action::CloseVideo
            | Action::RestoreVideo
            | Action::CloseMini
            | Action::OpenUser(_)
            | Action::CloseUser
            | Action::OpenMessage { .. }
            | Action::LoadPage
            | Action::RefreshPage
            | Action::GoTo(_)
            | Action::SetDetailTab(_)
            | Action::SelectPart(_)
            | Action::SetQuality(_)
            | Action::PlaybackTick { .. }
            | Action::PlaybackOpened(_)
            | Action::SetPlaying(_)
            | Action::PlaybackEnded
            | Action::SetAutoplay(_)
            | Action::SetVolume(_)
            | Action::SetMuted(_)
            | Action::ClearPlayback
            | Action::SetStyleMode(_)
            | Action::SetTheme(_)
            | Action::SetNavPosition(_)
            | Action::SetTtl(_)
            | Action::SetMpvBackground(_)
            | Action::SetDownloadParallel(_)
            | Action::SetBorderStyle(_) => true,
        }
    }
}
