//! The list screen: which sidebar page is showing, its page number, and the
//! selection each page keeps.

use crate::api::types::{Loaded, Thread};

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
    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Popular,
            2 => Self::Following,
            3 => Self::Messages,
            4 => Self::Search,
            5 => Self::History,
            6 => Self::Favorites,
            7 => Self::Mine,
            _ => Self::Recommend,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Recommend => 0,
            Self::Popular => 1,
            Self::Following => 2,
            Self::Messages => 3,
            Self::Search => 4,
            Self::History => 5,
            Self::Favorites => 6,
            Self::Mine => 7,
        }
    }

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

/// A counter that marks the latest request for a screen. An answer carrying an
/// older generation belongs to a page the user already left, so it is dropped.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Generation(u64);

impl Generation {
    /// Bump the counter and return the new value.
    pub fn next(&mut self) -> Self {
        self.0 = self.0.wrapping_add(1);
        *self
    }

    /// Whether `self` is still the generation the screen is waiting for.
    pub fn is_current(self, awaited: Self) -> bool {
        self == awaited
    }
}

/// Which page is showing, which page number it is on, and the selection each
/// page keeps (the followed user, the folder, the talker).
///
/// Grouping them keeps a detail-page handler from reaching into a list field:
/// the detail state has its own struct.
pub struct PageState {
    pub screen: Screen,
    pub page_no: u32,
    pub keyword: String,
    /// The trending query under the pointer, for Enter on an empty field.
    pub hot_pick: Option<String>,
    pub history_tab: usize,
    /// The 消息 page's tab: 0 私信, 1 回复与@, 2 收到喜欢, 3 新增粉丝.
    pub message_tab: usize,
    /// The 我的 page's tab: 0 for the profile, 1 for the settings.
    pub mine_tab: usize,
    /// Bumped for every list load, so an old answer cannot overwrite a page
    /// the user already left.
    pub generation: Generation,
    pub last_loaded: Option<Loaded>,
    pub last_loaded_page: Option<Page>,
    pub following_mid: Option<i64>,
    pub following_page: u32,
    pub favorite_media_id: Option<i64>,
    pub favorite_page: u32,
    /// The user whose homepage is open, and the screen it returns to.
    pub user_mid: Option<i64>,
    pub user_back: Screen,
    /// The follow state a homepage toggled this session, with the mid it
    /// belongs to. The cached profile may still carry the older relation.
    pub user_following: Option<(i64, bool)>,
    /// The conversation the 消息 page has open. The id and the name are always
    /// set together, so they are one value rather than two options.
    pub message: Option<Thread>,
}

impl Default for PageState {
    fn default() -> Self {
        Self {
            screen: Screen::List(Page::Recommend),
            page_no: 1,
            keyword: String::new(),
            hot_pick: None,
            history_tab: 0,
            message_tab: 0,
            mine_tab: 0,
            generation: Generation::default(),
            last_loaded: None,
            last_loaded_page: None,
            following_mid: None,
            following_page: 1,
            favorite_media_id: None,
            favorite_page: 1,
            user_mid: None,
            user_back: Screen::List(Page::Recommend),
            user_following: None,
            message: None,
        }
    }
}
