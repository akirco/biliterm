//! Read-only snapshots the controller hands to the view for one render pass.
//!
//! Nothing here holds handles or performs I/O; they are copies of the state the
//! pages render.

use crate::domain::model::Thread;
use crate::domain::model::page::{DownloadTab, HistoryTab, MessageTab, MineTab, Page, Screen};
use crate::domain::model::preferences::{NavPosition, StyleMode};
use crate::domain::model::source::{AuthorId, ContentId};
use crate::domain::model::view::{CommentSort, DetailTab, VideoActions};
use crate::domain::quality::Quality;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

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

/// Who is signed in, for the few places a view hides account-only controls.
#[derive(Clone, Default)]
pub(crate) struct Viewer {
    pub current_uid: Option<AuthorId>,
}
