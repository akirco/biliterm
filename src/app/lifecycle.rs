//! Leaving a screen drops the widgets and media that belong to it.

use super::App;
use crate::app::load;
use crate::model::page::Screen;

impl App {
    /// Drop the widgets that belong to a user homepage. The follow label is
    /// the only one kept in a slot.
    pub(crate) fn leave_user(&self) {
        self.ui.leave_user();
    }

    /// Stop the player and drop the widgets that belong to the video page or
    /// the mini window, without loading another page. A partial download stays
    /// on disk for the next visit.
    pub(crate) fn leave_video(&self) {
        // Time spent reading the video should not age its cache entry: the
        // five minutes start when the page is left, not when it was fetched.
        let video = if self.page.borrow().screen() == Screen::Video || self.ui.mini_active() {
            self.detail.borrow().video()
        } else {
            None
        };
        if let Some(video) = video {
            self.cache.reset_video_expiry(&video);
        }
        self.ui.leave_video(&self.tui);
        let mut stream = self.ui.take_playback_stream();
        self.playback.stop(&mut stream);
        self.detail.borrow_mut().leave_video();
    }

    /// Leave the video page for another screen: a video that is open keeps
    /// playing in the mini window, anything else stops with the page.
    pub(crate) fn leave_video_page(&self) {
        if self.detail.borrow().has_media() && self.ui.minimize_video() {
            return;
        }
        self.leave_video();
    }

    pub(crate) fn close_video(&self) {
        let back = self.detail.borrow().back();
        // Still on the video screen while leaving: that is what restarts its
        // cache TTL when the player is stopped instead of minimized.
        self.leave_video_page();
        self.page.borrow_mut().enter(back);
        load::load_screen(self);
    }

    /// Clicking the mini window returns to the detail page with the same
    /// player, remembering the screen it was opened from as the new back.
    pub(crate) fn restore_video(&self) {
        if !self.ui.mini_active() {
            return;
        }
        let current = self.page.borrow().screen();
        if current == Screen::Video {
            return;
        }
        self.ui.save_grid_position(current);
        if current == Screen::User {
            self.leave_user();
        }
        self.detail.borrow_mut().set_back(current);
        self.page.borrow_mut().enter(Screen::Video);
        load::load_screen(self);
    }

    /// Close the mini window and stop its playback.
    pub(crate) fn close_mini(&self) {
        if self.ui.mini_active() {
            self.leave_video();
        }
    }
}
