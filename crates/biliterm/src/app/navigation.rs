//! Screen navigation: switching pages and opening or closing detail screens.

use super::App;
use crate::app::load;
use crate::app::login;
use crate::model::Card;
use crate::model::Step;
use crate::model::page::{Page, Screen};
use crate::model::source::AuthorId;

impl App {
    /// The screen currently showing.
    pub(crate) fn screen(&self) -> Screen {
        self.page.borrow().screen()
    }

    /// Whether the Search page is showing its trending list instead of results.
    pub(crate) fn trending_search_open(&self) -> bool {
        self.page.borrow().trending_search_open()
    }

    pub(crate) fn go_to(&self, target: Page) {
        if !self.capabilities().supports_page(target) {
            crate::ui::toast::notify(&self.tui, &self.ui, "当前数据源不支持该页面");
            return;
        }
        // Everything but 推荐 / 热门 needs an account: ask for one instead of
        // loading a page that would only come back empty or rejected.
        if target.needs_login() && !self.provider().is_logged_in() {
            login::prompt(self, Some(target));
            return;
        }
        // A video page is left the way the back button leaves it: a playing
        // video moves into the mini window, anything else stops with the page.
        // A user homepage has a widget slot of its own to drop.
        let current = self.page.borrow().screen();
        self.ui.clear_grid_position();
        if current == Screen::Video {
            self.leave_video_page();
        } else if current == Screen::User {
            self.leave_user();
        }
        self.ui.select_page(target);
        self.page.borrow_mut().enter_page(target);
        load::load_screen(self);
    }

    /// Open the 消息 page on a conversation with a user. The 消息 page adds the
    /// user to its session list when there is no session yet.
    pub(crate) fn open_message(&self, uid: i64, name: String) {
        self.page
            .borrow_mut()
            .open_message(crate::model::Thread { talker: uid, name });
        self.go_to(Page::Messages);
    }

    pub(crate) fn open_video(&self, card: Card) {
        let current = self.page.borrow().screen();
        // Remember where the list was scrolled so closing the video returns
        // to the same place instead of the top.
        if current != Screen::Video {
            self.ui.save_grid_position(current);
        }
        // Another video is another file: the old player and download go away,
        // and what was already fetched stays on disk for the next visit.
        if current == Screen::User {
            self.leave_user();
        }
        self.leave_video();
        // The screen the page was opened from: a list, or a user homepage.
        let back = match current {
            Screen::Video => self.detail.borrow().back(),
            screen => screen,
        };
        self.detail.borrow_mut().open_video(card, back);
        self.page.borrow_mut().enter(Screen::Video);
        load::load_screen(self);
    }

    /// Open a user's homepage over the current screen, remembering where to
    /// return. The video page, if that is where the click came from, is left
    /// the way the back button leaves it.
    pub(crate) fn open_user(&self, author: AuthorId) {
        let current = self.page.borrow().screen();
        let back = match current {
            Screen::Video => self.detail.borrow().back(),
            Screen::User => self.page.borrow().user_back(),
            list => list,
        };
        if current == Screen::Video {
            self.leave_video_page();
        }
        self.page.borrow_mut().open_user(author, back);
        load::load_screen(self);
    }

    pub(crate) fn close_user(&self) {
        let back = self.page.borrow().user_back();
        self.leave_user();
        self.page.borrow_mut().enter(back);
        load::load_screen(self);
    }

    pub(crate) fn change_following_videos(&self, step: Step) {
        if self.page.borrow().screen() != Screen::List(Page::Following) {
            return;
        }
        self.page.borrow_mut().change_following_page(step);
        load::load_screen(self);
    }

    pub(crate) fn change_page(&self, step: Step) {
        let Some(page) = self.page.borrow().screen().list() else {
            return;
        };
        if !matches!(
            page,
            Page::Popular | Page::Search | Page::Following | Page::Favorites
        ) {
            return;
        }
        self.page.borrow_mut().turn_page(page, step);
        load::load_screen(self);
    }
}
