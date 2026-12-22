//! The list screen state: which sidebar page is showing, its page number, and
//! the selection each page keeps.

use crate::model::page::{Page, Screen};
use crate::model::provider::AuthorId;
use crate::model::view::PageView;
use crate::model::{Loaded, Thread};
use std::rc::Rc;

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
    pub keyword: Rc<str>,
    pub history_tab: usize,
    /// The 消息 page's tab: 0 私信, 1 回复与@, 2 收到喜欢, 3 新增粉丝.
    pub message_tab: usize,
    /// The 我的 page's tab: 0 for the profile, 1 for the settings.
    pub mine_tab: usize,
    /// Bumped for every list load, so an old answer cannot overwrite a page
    /// the user already left.
    pub generation: Generation,
    pub last_loaded: Option<Rc<Loaded>>,
    pub last_loaded_page: Option<Page>,
    pub following_mid: Option<Rc<AuthorId>>,
    pub following_page: u32,
    pub favorite_media_id: Option<i64>,
    pub favorite_page: u32,
    /// The user whose homepage is open, and the screen it returns to.
    pub user_mid: Option<AuthorId>,
    pub user_back: Screen,
    /// The follow state a homepage toggled this session, with the mid it
    /// belongs to. The cached profile may still carry the older relation.
    pub user_following: Option<(Rc<AuthorId>, bool)>,
    /// The conversation the 消息 page has open. The id and the name are always
    /// set together, so they are one value rather than two options.
    pub message: Option<Rc<Thread>>,
}

impl Default for PageState {
    fn default() -> Self {
        Self {
            screen: Screen::List(Page::Recommend),
            page_no: 1,
            keyword: Rc::from(""),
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

impl PageState {
    /// Read-only snapshot handed to the view.
    pub(crate) fn view(&self) -> PageView {
        PageView {
            screen: self.screen,
            page_no: self.page_no,
            keyword: self.keyword.clone(),
            history_tab: self.history_tab,
            message_tab: self.message_tab,
            mine_tab: self.mine_tab,
            following_mid: self.following_mid.clone(),
            favorite_media_id: self.favorite_media_id,
            user_following: self.user_following.clone(),
            message: self.message.clone(),
        }
    }
}
