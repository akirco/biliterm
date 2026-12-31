//! Per-page selection: the followed user, the favorites folder, the open
//! conversation, and the user homepage, together with their own page cursors.

use crate::domain::model::page::{Page, Screen};
use crate::domain::model::source::AuthorId;
use crate::domain::model::{Loaded, Thread};
use std::rc::Rc;

pub(super) struct PageSelection {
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

impl Default for PageSelection {
    fn default() -> Self {
        Self {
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

impl PageSelection {
    pub(super) fn following_mid(&self) -> Option<Rc<AuthorId>> {
        self.following_mid.clone()
    }

    pub(super) fn following_page(&self) -> u32 {
        self.following_page.max(1)
    }

    pub(super) fn favorite_page(&self) -> u32 {
        self.favorite_page.max(1)
    }

    pub(super) fn favorite_media_id(&self) -> Option<i64> {
        self.favorite_media_id
    }

    pub(super) fn user_mid(&self) -> Option<AuthorId> {
        self.user_mid.clone()
    }

    pub(super) fn user_back(&self) -> Screen {
        self.user_back
    }

    pub(super) fn user_following(&self) -> Option<(Rc<AuthorId>, bool)> {
        self.user_following.clone()
    }

    pub(super) fn message(&self) -> Option<Rc<Thread>> {
        self.message.clone()
    }

    /// Record the selection a freshly loaded list page implies, so the snapshot
    /// handed to the view already names a selected user, folder, or conversation.
    pub(super) fn normalize(&mut self, loaded: &Loaded) {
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
    pub(super) fn select_following(&mut self, mid: AuthorId) {
        self.following_mid = Some(Rc::new(mid));
        self.following_page = 1;
    }

    /// Pick a favorites folder and reset its contents to the first page.
    pub(super) fn select_folder(&mut self, media_id: i64) {
        self.favorite_media_id = Some(media_id);
        self.favorite_page = 1;
    }

    /// Open a conversation without changing the tab.
    pub(super) fn select_thread(&mut self, thread: Thread) {
        self.message = Some(Rc::new(thread));
    }

    /// Turn one page of the selected followed user's uploads.
    pub(super) fn change_following_page(&mut self, delta: i32) {
        self.following_page = turn(self.following_page, delta);
    }

    pub(super) fn reset_following_page(&mut self) {
        self.following_page = 1;
    }

    pub(super) fn change_favorite_page(&mut self, delta: i32) {
        self.favorite_page = turn(self.favorite_page, delta);
    }

    /// Open a user's homepage over the current screen, remembering where to
    /// return.
    pub(super) fn open_user(&mut self, author: AuthorId, back: Screen) {
        // A different user starts from the relation its profile carries.
        if self.user_mid.as_ref() != Some(&author) {
            self.user_following = None;
        }
        self.user_mid = Some(author);
        self.user_back = back;
    }

    /// Remember the follow state a homepage toggled, with the user it belongs to.
    pub(super) fn remember_user_following(&mut self, author: AuthorId, following: bool) {
        self.user_following = Some((Rc::new(author), following));
    }
}

/// Advance a page cursor, never going below page one.
pub(super) fn turn(page: u32, delta: i32) -> u32 {
    if delta < 0 {
        page.saturating_sub(1).max(1)
    } else {
        page.saturating_add(1)
    }
}
