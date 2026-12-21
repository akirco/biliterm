//! The sidebar pages and the screens the content pane can show.

use crate::model::provider::Source;

#[derive(Clone, Debug, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Recommend,
    Popular,
    Following,
    Messages,
    Search,
    History,
    Favorites,
    Mine,
}

impl Page {
    /// 推荐 and 热门 are the only public pages. The video detail page is
    /// reachable from both, so it opens without an account too; only the
    /// actions that write to the account are gated.
    pub fn needs_login(self) -> bool {
        !matches!(self, Self::Recommend | Self::Popular)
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
    pub source: Source,
    pub page: Page,
    pub page_no: u32,
    pub keyword: String,
    pub tab: usize,
}
