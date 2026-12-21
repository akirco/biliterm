//! Screen navigation: switching pages and opening or closing detail screens.

use super::App;
use crate::app::load;
use crate::app::login;
use crate::model::Card;
use crate::model::page::{Page, Screen};
use crate::model::provider::AuthorId;

impl App {
    pub(crate) fn go_to(&self, index: usize) {
        let target = Page::from_index(index);
        if !self.capabilities().supports_page(target) {
            crate::ui::components::toast::notify(&self.tui, &self.ui, "当前数据源不支持该页面");
            return;
        }
        // Everything but 推荐 / 热门 needs an account: ask for one instead of
        // loading a page that would only come back empty or rejected.
        if target.needs_login() && !self.provider().is_logged_in() {
            login::prompt(self, Some(index));
            return;
        }
        // A video page is left the way the back button leaves it: the player
        // and the download stop with the page. A user homepage has a widget
        // slot of its own to drop.
        if self.page.borrow().screen == Screen::Video {
            self.leave_video();
        } else if self.page.borrow().screen == Screen::User {
            self.leave_user();
        }
        self.ui.layout.nav.select(index);
        {
            let mut page = self.page.borrow_mut();
            page.screen = Screen::List(target);
            page.page_no = 1;
        }
        load::load(self);
    }

    /// Open the 消息 page on a conversation with a user. The 消息 page adds the
    /// user to its session list when there is no session yet.
    pub(crate) fn open_message(&self, uid: i64, name: String) {
        {
            let mut page = self.page.borrow_mut();
            page.message = Some(crate::model::Thread { talker: uid, name });
            page.message_tab = 0;
        }
        self.go_to(Page::Messages.index());
    }

    pub(crate) fn open_video(&self, card: Card) {
        // Another video is another file: the old player and download go away,
        // and what was already fetched stays on disk for the next visit.
        if self.page.borrow().screen == Screen::User {
            self.leave_user();
        }
        self.leave_video();
        {
            // The screen the page was opened from: a list, or a user homepage.
            let back = match self.page.borrow().screen {
                Screen::Video => self.detail.borrow().back,
                screen => screen,
            };
            let mut detail = self.detail.borrow_mut();
            detail.back = back;
            detail.video = Some(card.id.clone());
            detail.part_cid = None;
            detail.seed = Some(card);
        }
        self.page.borrow_mut().screen = Screen::Video;
        load::load(self);
    }

    /// Open a user's homepage over the current screen, remembering where to
    /// return. The video page, if that is where the click came from, is left
    /// the way the back button leaves it.
    pub(crate) fn open_user(&self, author: AuthorId) {
        let current = self.page.borrow().screen;
        let back = match current {
            Screen::Video => self.detail.borrow().back,
            Screen::User => self.page.borrow().user_back,
            list => list,
        };
        if current == Screen::Video {
            self.leave_video();
        }
        {
            let mut page = self.page.borrow_mut();
            // A different user starts from the relation its profile carries.
            if page.user_mid.as_ref() != Some(&author) {
                page.user_following = None;
            }
            page.user_mid = Some(author);
            page.user_back = back;
            page.screen = Screen::User;
        }
        load::load(self);
    }

    pub(crate) fn close_user(&self) {
        let back = self.page.borrow().user_back;
        self.leave_user();
        self.page.borrow_mut().screen = back;
        load::load(self);
    }

    pub(crate) fn change_following_videos(&self, delta: i32) {
        if self.page.borrow().screen != Screen::List(Page::Following) {
            return;
        }
        {
            let mut page = self.page.borrow_mut();
            if delta < 0 {
                page.following_page = page.following_page.saturating_sub(1).max(1);
            } else {
                page.following_page = page.following_page.saturating_add(1);
            }
        }
        load::load(self);
    }

    pub(crate) fn change_page(&self, delta: i32) {
        let Some(page) = self.page.borrow().screen.list() else {
            return;
        };
        if !matches!(
            page,
            Page::Popular | Page::Search | Page::Following | Page::Favorites
        ) {
            return;
        }
        {
            let mut state = self.page.borrow_mut();
            match page {
                Page::Following => {
                    if delta < 0 {
                        state.page_no = state.page_no.saturating_sub(1).max(1);
                    } else {
                        state.page_no = state.page_no.saturating_add(1);
                    }
                    state.following_page = 1;
                }
                Page::Favorites => {
                    if delta < 0 {
                        state.favorite_page = state.favorite_page.saturating_sub(1).max(1);
                    } else {
                        state.favorite_page = state.favorite_page.saturating_add(1);
                    }
                }
                _ => {
                    if delta < 0 {
                        state.page_no = state.page_no.saturating_sub(1).max(1);
                    } else {
                        state.page_no = state.page_no.saturating_add(1);
                    }
                }
            }
        }
        load::load(self);
    }
}
