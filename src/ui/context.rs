//! The narrow context a view receives: widget handles, read-only snapshots,
//! and the message channel back to the controller.
//!
//! A view never owns the controller or the outside world. Mutations travel as
//! [`Action`]s; the controller updates state and asks the view to draw again.

use crate::action::Action;
use crate::model::Card;
use crate::model::source::{Capabilities, ContentId};
use crate::model::stream::Stream;
use crate::ui::state::Ui;
use crate::ui::views::{DetailView, PageView, SettingsView, Viewer};
use opentui::prelude::{App as Tui, AppProxy};
use std::rc::Rc;
use std::sync::Arc;

/// Loads a cover image off the UI thread and hands the bytes back on the UI
/// thread. The view does not know which network client backs it.
type CoverDone = Box<dyn FnOnce(Result<Vec<u8>, String>)>;
type CoverLoader = Rc<dyn Fn(String, CoverDone)>;

#[derive(Clone)]
pub(crate) struct CoverService {
    load: CoverLoader,
}

impl CoverService {
    pub(crate) fn new(
        loader: impl Fn(String, Box<dyn FnOnce(Result<Vec<u8>, String>)>) + 'static,
    ) -> Self {
        Self {
            load: Rc::new(loader),
        }
    }

    pub(crate) fn load(&self, url: String, done: impl FnOnce(Result<Vec<u8>, String>) + 'static) {
        (self.load)(url, Box::new(done));
    }
}

/// Starts and stops the stream download for a video. The view decides which
/// file to open; the controller/service owns the transfer.
type StreamStart = Rc<dyn Fn(ContentId, i64, u8) -> Arc<Stream>>;
type StreamStop = Rc<dyn Fn(&mut Option<Arc<Stream>>)>;
type LocalLookup = Rc<dyn Fn(&ContentId, i64, u8) -> Option<std::path::PathBuf>>;
type WaitMoreDone = Box<dyn FnOnce(&Tui, bool)>;
type WaitMore = Rc<dyn Fn(&Tui, &Arc<Stream>, WaitMoreDone)>;

#[derive(Clone)]
pub(crate) struct PlaybackService {
    start: StreamStart,
    stop: StreamStop,
    local: LocalLookup,
    when_more: WaitMore,
}

impl PlaybackService {
    pub(crate) fn new(
        start: impl Fn(ContentId, i64, u8) -> Arc<Stream> + 'static,
        stop: impl Fn(&mut Option<Arc<Stream>>) + 'static,
        local: impl Fn(&ContentId, i64, u8) -> Option<std::path::PathBuf> + 'static,
        when_more: impl Fn(&Tui, &Arc<Stream>, WaitMoreDone) + 'static,
    ) -> Self {
        Self {
            start: Rc::new(start),
            stop: Rc::new(stop),
            local: Rc::new(local),
            when_more: Rc::new(when_more),
        }
    }

    pub(crate) fn start(&self, id: ContentId, cid: i64, quality: u8) -> Arc<Stream> {
        (self.start)(id, cid, quality)
    }

    pub(crate) fn stop(&self, slot: &mut Option<Arc<Stream>>) {
        (self.stop)(slot);
    }

    pub(crate) fn local(
        &self,
        id: &ContentId,
        cid: i64,
        quality: u8,
    ) -> Option<std::path::PathBuf> {
        (self.local)(id, cid, quality)
    }

    pub(crate) fn when_more(&self, app: &Tui, stream: &Arc<Stream>, done: WaitMoreDone) {
        (self.when_more)(app, stream, done);
    }
}

/// One download currently being saved, for the 下载 page's progress bar.
#[derive(Clone)]
pub(crate) struct ActiveDownload {
    pub card: Arc<Card>,
    pub stream: Arc<Stream>,
}

/// The download queue state the view can read.
#[derive(Clone, Default)]
pub(crate) struct DownloadView {
    pub active: Vec<ActiveDownload>,
    pub downloaded: Vec<Arc<Card>>,
}

/// What every render pass and widget handler receives.
#[derive(Clone)]
pub(crate) struct ViewContext {
    pub tui: Tui,
    pub ui: Ui,
    pub page: PageView,
    pub detail: DetailView,
    pub downloads: DownloadView,
    pub settings: SettingsView,
    pub viewer: Viewer,
    pub capabilities: Capabilities,
    pub action_sender: AppProxy,
    pub covers: CoverService,
    pub playback: PlaybackService,
}

impl ViewContext {
    pub(crate) fn send(&self, action: Action) {
        let _ = self.action_sender.send(action);
    }
}
