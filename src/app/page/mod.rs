//! The list screen state: which sidebar page is showing, its page number, and
//! the selection each page keeps.

mod selection;

use crate::model::page::{DownloadTab, HistoryTab, MessageTab, MineTab, Page, Screen};
use crate::model::source::AuthorId;
use crate::model::{Loaded, Step, Thread};
use crate::ui::view::PageView;
use selection::{PageSelection, turn};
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
    selection: PageSelection,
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
            selection: PageSelection::default(),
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
            following_author: self.selection.following_author(),
            favorite_media_id: self.selection.favorite_media_id(),
            user_following: self.selection.user_following(),
            message: self.selection.message(),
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

    pub(crate) fn following_author(&self) -> Option<AuthorId> {
        self.selection.following_author().as_deref().cloned()
    }

    pub(crate) fn following_page(&self) -> u32 {
        self.selection.following_page()
    }

    pub(crate) fn favorite_page(&self) -> u32 {
        self.selection.favorite_page()
    }

    pub(crate) fn favorite_media_id(&self) -> Option<i64> {
        self.selection.favorite_media_id()
    }

    pub(crate) fn user_author(&self) -> Option<AuthorId> {
        self.selection.user_author()
    }

    pub(crate) fn user_back(&self) -> Screen {
        self.selection.user_back()
    }

    pub(crate) fn message(&self) -> Option<Rc<Thread>> {
        self.selection.message()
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

    /// Record the selection a freshly loaded list page implies.
    pub(crate) fn normalize_selection(&mut self, loaded: &Loaded) {
        self.selection.normalize(loaded);
    }

    /// Pick a followed user and reset their upload list to the first page.
    pub(crate) fn select_following(&mut self, author: AuthorId) {
        self.selection.select_following(author);
    }

    /// Pick a favorites folder and reset its contents to the first page.
    pub(crate) fn select_folder(&mut self, media_id: i64) {
        self.selection.select_folder(media_id);
    }

    /// Open a conversation without changing the tab.
    pub(crate) fn select_thread(&mut self, thread: Thread) {
        self.selection.select_thread(thread);
    }

    /// Open the 消息 page on a conversation, starting on the 私信 tab.
    pub(crate) fn open_message(&mut self, thread: Thread) {
        self.select_thread(thread);
        self.message_tab = MessageTab::Sessions;
    }

    /// Turn one page of the selected followed user's uploads.
    pub(crate) fn change_following_page(&mut self, step: Step) {
        self.selection.change_following_page(step);
    }

    /// Turn a list page, using the page's own cursor for split pages.
    pub(crate) fn turn_page(&mut self, page: Page, step: Step) {
        match page {
            Page::Following => {
                self.page_no = turn(self.page_no, step);
                self.selection.reset_following_page();
            }
            Page::Favorites => self.selection.change_favorite_page(step),
            _ => self.page_no = turn(self.page_no, step),
        }
    }

    /// Open a user's homepage over the current screen, returning to `back`.
    pub(crate) fn open_user(&mut self, author: AuthorId, back: Screen) {
        self.selection.open_user(author, back);
        self.screen = Screen::User;
    }

    /// Remember the follow state a homepage toggled, with the user it belongs to.
    pub(crate) fn remember_user_following(&mut self, author: AuthorId, following: bool) {
        self.selection.remember_user_following(author, following);
    }
}
