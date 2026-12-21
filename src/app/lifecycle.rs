//! Leaving a screen drops the widgets and media that belong to it.

use super::App;
use crate::app::load;
use crate::model::page::Screen;
use std::time::Duration;

impl App {
    /// Drop the widgets that belong to a user homepage. The follow label is
    /// the only one kept in a slot.
    pub(crate) fn leave_user(&self) {
        self.ui.detail.clear_user();
    }

    /// Drop the player and the widgets that belong to the video page, without
    /// loading another page. A partial download stays on disk for the next
    /// visit.
    pub(crate) fn leave_video(&self) {
        // Time spent reading the video should not age its cache entry: the
        // five minutes start when the page is left, not when it was fetched.
        let video = if self.page.borrow().screen == Screen::Video {
            self.detail.borrow().video.clone()
        } else {
            None
        };
        if let Some(video) = video {
            self.cache.restart_video(&video);
        }
        self.ui.detail.clear_video(&self.tui, &self.ui.hover);
        crate::playback::stop(&mut self.ui.detail.player.stream.borrow_mut());
        {
            let mut detail = self.detail.borrow_mut();
            detail.media = None;
            detail.playing = false;
            detail.position = Duration::ZERO;
        }
    }

    pub(crate) fn close_video(&self) {
        let back = self.detail.borrow().back;
        // Still on the video screen while leaving: that is what restarts its
        // cache TTL.
        self.leave_video();
        self.page.borrow_mut().screen = back;
        load::load(self);
    }
}
