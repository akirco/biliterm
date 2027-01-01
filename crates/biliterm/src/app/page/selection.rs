//! Per-page selection: the followed user, the favorites folder, the open
//! conversation, and the user homepage, together with their own page cursors.

use crate::model::page::{Page, Screen};
use crate::model::source::AuthorId;
use crate::model::{Loaded, Step, Thread};
use std::rc::Rc;

pub(super) struct PageSelection {
    following_author: Option<Rc<AuthorId>>,
    following_page: u32,
    favorite_media_id: Option<i64>,
    favorite_page: u32,
    /// The user whose homepage is open, and the screen it returns to.
    user_author: Option<AuthorId>,
    user_back: Screen,
    /// The follow state a homepage toggled this session, with the author it
    /// belongs to. The cached profile may still carry the older relation.
    user_following: Option<(Rc<AuthorId>, bool)>,
    /// The conversation the 消息 page has open. The id and the name are always
    /// set together, so they are one value rather than two options.
    message: Option<Rc<Thread>>,
}

impl Default for PageSelection {
    fn default() -> Self {
        Self {
            following_author: None,
            following_page: 1,
            favorite_media_id: None,
            favorite_page: 1,
            user_author: None,
            user_back: Screen::List(Page::Recommend),
            user_following: None,
            message: None,
        }
    }
}

impl PageSelection {
    pub(super) fn following_author(&self) -> Option<Rc<AuthorId>> {
        self.following_author.clone()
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

    pub(super) fn user_author(&self) -> Option<AuthorId> {
        self.user_author.clone()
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
                let missing = self.following_author.as_ref().is_none_or(|author| {
                    !users.iter().any(|user| &user.author_id == author.as_ref())
                });
                if missing {
                    self.following_author = Some(Rc::new(users[0].author_id.clone()));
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
    pub(super) fn select_following(&mut self, author: AuthorId) {
        self.following_author = Some(Rc::new(author));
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
    pub(super) fn change_following_page(&mut self, step: Step) {
        self.following_page = turn(self.following_page, step);
    }

    pub(super) fn reset_following_page(&mut self) {
        self.following_page = 1;
    }

    pub(super) fn change_favorite_page(&mut self, step: Step) {
        self.favorite_page = turn(self.favorite_page, step);
    }

    /// Open a user's homepage over the current screen, remembering where to
    /// return.
    pub(super) fn open_user(&mut self, author: AuthorId, back: Screen) {
        // A different user starts from the relation its profile carries.
        if self.user_author.as_ref() != Some(&author) {
            self.user_following = None;
        }
        self.user_author = Some(author);
        self.user_back = back;
    }

    /// Remember the follow state a homepage toggled, with the user it belongs to.
    pub(super) fn remember_user_following(&mut self, author: AuthorId, following: bool) {
        self.user_following = Some((Rc::new(author), following));
    }
}

/// Advance a page cursor, never going below page one.
pub(super) fn turn(page: u32, step: Step) -> u32 {
    match step {
        Step::Back => page.saturating_sub(1).max(1),
        Step::Forward => page.saturating_add(1),
    }
}
