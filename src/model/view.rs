//! Read-only view models and the small screen-state enums shared by the
//! controller and the view. Nothing here performs I/O or holds handles.

use crate::model::Thread;
use crate::model::page::{DownloadTab, HistoryTab, MessageTab, MineTab, Page, Screen};
use crate::model::source::{AuthorId, ContentId};
use crate::quality::Quality;
use crate::settings::{NavPosition, StyleMode};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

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

/// Read-only snapshot of the list/page state a view renders.
#[derive(Clone, Debug)]
pub(crate) struct PageView {
    pub screen: Screen,
    pub page_no: u32,
    pub keyword: Rc<str>,
    pub history_tab: HistoryTab,
    pub download_tab: DownloadTab,
    pub message_tab: MessageTab,
    pub mine_tab: MineTab,
    pub following_mid: Option<Rc<AuthorId>>,
    pub favorite_media_id: Option<i64>,
    pub user_following: Option<(Rc<AuthorId>, bool)>,
    pub message: Option<Rc<Thread>>,
}

impl PageView {
    /// Whether the Search page is showing its trending list instead of results.
    pub(crate) fn trending_search_open(&self) -> bool {
        self.screen == Screen::List(Page::Search) && self.keyword.is_empty()
    }
}

impl Default for PageView {
    fn default() -> Self {
        Self {
            screen: Screen::List(Page::Recommend),
            page_no: 1,
            keyword: Rc::from(""),
            history_tab: HistoryTab::default(),
            download_tab: DownloadTab::default(),
            message_tab: MessageTab::default(),
            mine_tab: MineTab::default(),
            following_mid: None,
            favorite_media_id: None,
            user_following: None,
            message: None,
        }
    }
}

/// Read-only snapshot of the detail state a view renders.
#[derive(Clone)]
pub(crate) struct DetailView {
    pub tab: DetailTab,
    pub comment_sort: CommentSort,
    pub quality: Quality,
    pub part_cid: Option<i64>,
    pub media: Option<PathBuf>,
    pub playing: bool,
    pub position: Duration,
    pub autoplay: bool,
    pub volume: f32,
    pub muted: bool,
    pub actions: Rc<HashMap<ContentId, VideoActions>>,
}

impl Default for DetailView {
    fn default() -> Self {
        Self {
            tab: DetailTab::default(),
            comment_sort: CommentSort::default(),
            quality: Quality::DEFAULT,
            part_cid: None,
            media: None,
            playing: false,
            position: Duration::ZERO,
            autoplay: false,
            volume: 1.0,
            muted: false,
            actions: Rc::new(HashMap::new()),
        }
    }
}

/// Who is signed in, for the few places a view hides account-only controls.
#[derive(Clone, Default)]
pub(crate) struct Viewer {
    pub current_uid: Option<AuthorId>,
}

/// Read-only snapshot of the settings the settings page renders.
#[derive(Clone, Debug)]
pub(crate) struct SettingsView {
    pub theme_index: usize,
    pub style_mode: StyleMode,
    pub nav_position: NavPosition,
    pub ttl_minutes: u32,
    pub mpv_background: bool,
    pub download_parallel: u8,
}
