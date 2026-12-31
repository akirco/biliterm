//! The list screen state: which sidebar page is showing, its page number, and
//! the selection each page keeps.

use crate::model::page::{DownloadTab, HistoryTab, MessageTab, MineTab, Page, Screen};
use crate::model::source::AuthorId;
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
/// The controller mutates it through the methods below, so the screen and its
/// selection change together; other layers read snapshots or getters.
pub struct PageState {
    screen: Screen,
    page_no: u32,
    keyword: Rc<str>,
    history_tab: HistoryTab,
    download_tab: DownloadTab,
    message_tab: MessageTab,
    mine_tab: MineTab,
    /// Bumped for every list load, so an old answer cannot overwrite a page
    /// the user already left.
    generation: Generation,
    last_loaded: Option<Rc<Loaded>>,
    last_loaded_page: Option<Page>,
    following_mid: Option<Rc<AuthorId>>,
    following_page: u32,
    favorite_media_id: Option<i64>,
    favorite_page: u32,
    /// The user whose homepage is open, and the screen it returns to.
    user_mid: Option<AuthorId>,
    user_back: Screen,
    /// The follow state a homepage toggled this session, with the mid it
    /// belongs to. The cached profile may still carry the older relation.
    user_following: Option<(Rc<AuthorId>, bool)>,
    /// The conversation the 消息 page has open. The id and the name are always
    /// set together, so they are one value rather than two options.
    message: Option<Rc<Thread>>,
}

impl Default for PageState {
    fn default() -> Self {
        Self {
            screen: Screen::List(Page::Recommend),
            page_no: 1,
            keyword: Rc::from(""),
            history_tab: HistoryTab::default(),
            download_tab: DownloadTab::default(),
            message_tab: MessageTab::default(),
            mine_tab: MineTab::default(),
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
            download_tab: self.download_tab,
            message_tab: self.message_tab,
            mine_tab: self.mine_tab,
            following_mid: self.following_mid.clone(),
            favorite_media_id: self.favorite_media_id,
            user_following: self.user_following.clone(),
            message: self.message.clone(),
        }
    }

    pub(crate) fn screen(&self) -> Screen {
        self.screen
    }

    /// Whether the Search page is showing its trending list instead of results.
    pub(crate) fn trending_search_open(&self) -> bool {
        self.screen == Screen::List(Page::Search) && self.keyword.is_empty()
    }

    pub(crate) fn page_no(&self) -> u32 {
        self.page_no
    }

    pub(crate) fn keyword(&self) -> &str {
        &self.keyword
    }

    pub(crate) fn history_tab(&self) -> HistoryTab {
        self.history_tab
    }

    pub(crate) fn download_tab(&self) -> DownloadTab {
        self.download_tab
    }

    pub(crate) fn message_tab(&self) -> MessageTab {
        self.message_tab
    }

    pub(crate) fn mine_tab(&self) -> MineTab {
        self.mine_tab
    }

    /// The page payload currently drawn, if any.
    pub(crate) fn loaded(&self) -> Option<Rc<Loaded>> {
        self.last_loaded.clone()
    }

    /// The list page `last_loaded` was fetched for, if it was a list.
    pub(crate) fn loaded_page(&self) -> Option<Page> {
        self.last_loaded_page
    }

    pub(crate) fn following_mid(&self) -> Option<AuthorId> {
        self.following_mid.as_deref().cloned()
    }

    pub(crate) fn following_page(&self) -> u32 {
        self.following_page.max(1)
    }

    pub(crate) fn favorite_page(&self) -> u32 {
        self.favorite_page.max(1)
    }

    pub(crate) fn favorite_media_id(&self) -> Option<i64> {
        self.favorite_media_id
    }

    pub(crate) fn user_mid(&self) -> Option<AuthorId> {
        self.user_mid.clone()
    }

    pub(crate) fn user_back(&self) -> Screen {
        self.user_back
    }

    pub(crate) fn message(&self) -> Option<Rc<Thread>> {
        self.message.clone()
    }

    /// Point the state at `screen` without loading it.
    pub(crate) fn enter(&mut self, screen: Screen) {
        self.screen = screen;
    }

    /// Switch to a sidebar page, starting from its first page.
    pub(crate) fn enter_page(&mut self, page: Page) {
        self.screen = Screen::List(page);
        self.page_no = 1;
        if page == Page::Download {
            self.download_tab = DownloadTab::Active;
        }
    }

    pub(crate) fn set_page_no(&mut self, page_no: u32) {
        self.page_no = page_no;
    }

    /// Start a search on its first page.
    pub(crate) fn submit_search(&mut self, text: &str) {
        self.keyword = Rc::from(text);
        self.page_no = 1;
    }

    /// Clear the query and return the search page to its first page.
    pub(crate) fn clear_search(&mut self) {
        self.keyword = Rc::from("");
        self.page_no = 1;
    }

    pub(crate) fn set_history_tab(&mut self, tab: HistoryTab) {
        self.history_tab = tab;
    }

    pub(crate) fn set_download_tab(&mut self, tab: DownloadTab) {
        self.download_tab = tab;
    }

    pub(crate) fn set_message_tab(&mut self, tab: MessageTab) {
        self.message_tab = tab;
    }

    pub(crate) fn set_mine_tab(&mut self, tab: MineTab) {
        self.mine_tab = tab;
    }

    /// Mark a new request for the current screen.
    pub(crate) fn next_generation(&mut self) -> Generation {
        self.generation.next()
    }

    /// Whether an answer still belongs to the screen that asked for it.
    pub(crate) fn is_current(&self, generation: Generation) -> bool {
        self.generation.is_current(generation)
    }

    /// Remember the payload on screen, along with the list page it belongs to.
    pub(crate) fn remember_loaded(&mut self, loaded: Rc<Loaded>) {
        self.last_loaded = Some(loaded);
        self.last_loaded_page = self.screen.list();
    }

    /// Record the selection a freshly loaded list page implies, so the snapshot
    /// handed to the view already names a selected user, folder, or conversation.
    pub(crate) fn normalize_selection(&mut self, loaded: &Loaded) {
        match loaded {
            Loaded::Following(users, _) if !users.is_empty() => {
                let missing = self
                    .following_mid
                    .as_ref()
                    .is_none_or(|mid| !users.iter().any(|user| &user.mid == mid.as_ref()));
                if missing {
                    self.following_mid = Some(Rc::new(users[0].mid.clone()));
                }
            }
            Loaded::Favorites(folders) if !folders.is_empty() => {
                let missing = self
                    .favorite_media_id
                    .is_none_or(|id| !folders.iter().any(|folder| folder.media_id == id));
                if missing {
                    self.favorite_media_id = Some(folders[0].media_id);
                }
            }
            Loaded::Messages(threads) if !threads.is_empty() && self.message.is_none() => {
                self.message = Some(Rc::new(Thread::from(&threads[0])));
            }
            _ => {}
        }
    }

    /// Pick a followed user and reset their upload list to the first page.
    pub(crate) fn select_following(&mut self, mid: AuthorId) {
        self.following_mid = Some(Rc::new(mid));
        self.following_page = 1;
    }

    /// Pick a favorites folder and reset its contents to the first page.
    pub(crate) fn select_folder(&mut self, media_id: i64) {
        self.favorite_media_id = Some(media_id);
        self.favorite_page = 1;
    }

    /// Open a conversation without changing the tab.
    pub(crate) fn select_thread(&mut self, thread: Thread) {
        self.message = Some(Rc::new(thread));
    }

    /// Open the 消息 page on a conversation, starting on the 私信 tab.
    pub(crate) fn open_message(&mut self, thread: Thread) {
        self.select_thread(thread);
        self.message_tab = MessageTab::Sessions;
    }

    /// Turn one page of the selected followed user's uploads.
    pub(crate) fn change_following_page(&mut self, delta: i32) {
        if delta < 0 {
            self.following_page = self.following_page.saturating_sub(1).max(1);
        } else {
            self.following_page = self.following_page.saturating_add(1);
        }
    }

    /// Turn a list page, using the page's own cursor for split pages.
    pub(crate) fn turn_page(&mut self, page: Page, delta: i32) {
        match page {
            Page::Following => {
                if delta < 0 {
                    self.page_no = self.page_no.saturating_sub(1).max(1);
                } else {
                    self.page_no = self.page_no.saturating_add(1);
                }
                self.following_page = 1;
            }
            Page::Favorites => {
                if delta < 0 {
                    self.favorite_page = self.favorite_page.saturating_sub(1).max(1);
                } else {
                    self.favorite_page = self.favorite_page.saturating_add(1);
                }
            }
            _ => {
                if delta < 0 {
                    self.page_no = self.page_no.saturating_sub(1).max(1);
                } else {
                    self.page_no = self.page_no.saturating_add(1);
                }
            }
        }
    }

    /// Open a user's homepage over the current screen, returning to `back`.
    pub(crate) fn open_user(&mut self, author: AuthorId, back: Screen) {
        // A different user starts from the relation its profile carries.
        if self.user_mid.as_ref() != Some(&author) {
            self.user_following = None;
        }
        self.user_mid = Some(author);
        self.user_back = back;
        self.screen = Screen::User;
    }

    /// Remember the follow state a homepage toggled, with the user it belongs to.
    pub(crate) fn remember_user_following(&mut self, author: AuthorId, following: bool) {
        self.user_following = Some((Rc::new(author), following));
    }
}
