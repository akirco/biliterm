//! The sidebar pages and the screens the content pane can show.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Recommend,
    Popular,
    Following,
    Messages,
    Search,
    History,
    Favorites,
    Download,
    Mine,
}

impl Page {
    /// 推荐 and 热门 are the only public pages. The video detail page is
    /// reachable from both, so it opens without an account too; only the
    /// actions that write to the account are gated. 下载 lists local files.
    pub fn needs_login(self) -> bool {
        !matches!(self, Self::Recommend | Self::Popular | Self::Download)
    }
}

/// What the content pane is showing: one of the sidebar pages, a video detail
/// page, or a user's homepage, opened on top of either.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Screen {
    List(Page),
    Video,
    User,
}

impl Screen {
    /// The sidebar page underneath, if this is a list screen.
    pub fn list(self) -> Option<Page> {
        match self {
            Self::List(page) => Some(page),
            Self::Video | Self::User => None,
        }
    }
}

impl From<Page> for Screen {
    fn from(page: Page) -> Self {
        Self::List(page)
    }
}

/// The sidebar page being loaded: which page, which page number, and the
/// query state that tells one cached answer from another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PageRequest {
    pub page: Page,
    pub page_no: u32,
    pub keyword: String,
    pub tab: PageTab,
}

/// The 历史 page's tabs: watch history and watch later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HistoryTab {
    #[default]
    History,
    WatchLater,
}

impl HistoryTab {
    pub(crate) fn index(self) -> usize {
        match self {
            Self::History => 0,
            Self::WatchLater => 1,
        }
    }
}

/// The 下载 page's tabs: active downloads and finished files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DownloadTab {
    #[default]
    Active,
    Downloaded,
}

/// The 消息 page's tabs: private messages and the three notification lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MessageTab {
    #[default]
    Sessions,
    Replies,
    Likes,
    Followers,
}

impl MessageTab {
    pub(crate) fn index(self) -> usize {
        match self {
            Self::Sessions => 0,
            Self::Replies => 1,
            Self::Likes => 2,
            Self::Followers => 3,
        }
    }
}

/// The 我的 page's tabs: profile and settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MineTab {
    #[default]
    Profile,
    Settings,
}

/// The server-side tab a page request carries. Pages without server tabs use
/// `None`; the other variants keep the page and tab kind together in the cache
/// key and the provider request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageTab {
    #[default]
    None,
    History(HistoryTab),
    Messages(MessageTab),
}

impl PageTab {
    pub(crate) fn index(self) -> usize {
        match self {
            Self::None => 0,
            Self::History(tab) => tab.index(),
            Self::Messages(tab) => tab.index(),
        }
    }
}
