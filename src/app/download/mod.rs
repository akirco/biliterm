//! The download controller: enqueueing, restoring, and scheduling workers.
//! The queue state and file format live in `queue` and `store`.

mod queue;
mod store;

pub(crate) use queue::DownloadQueue;

use crate::App;
use crate::domain::model::Card;
use crate::domain::model::page::{Page, Screen};
use crate::domain::quality::Quality;
use crate::infra::paths;

impl App {
    /// Add a card to the queue and start the worker when it is idle.
    pub(crate) fn enqueue_download(&self, card: Card) -> bool {
        let added = self.downloads.borrow_mut().add(card);
        if added {
            store::persist(&self.downloads.borrow());
            self.pump_downloads();
        }
        added
    }

    /// Reload the queue an earlier session saved, rebuild cards for downloaded
    /// files the queue did not know about, and resume unfinished work.
    pub(crate) fn restore_downloads(&self) {
        if let Some(path) = paths::downloads_path() {
            let mut restored = store::load(&path);
            restored.set_completed(crate::infra::playback::completed(&paths::download_dir()));
            *self.downloads.borrow_mut() = restored;
        }
        self.recover_saved();
        self.pump_downloads();
    }

    /// Fetch the metadata of videos already on disk whose bvid is not in the
    /// queue, so the page shows real titles and authors instead of placeholders.
    fn recover_saved(&self) {
        let missing: Vec<_> = {
            let queue = self.downloads.borrow();
            crate::infra::playback::saved(&paths::download_dir())
                .into_iter()
                .filter(|id| !queue.contains(id))
                .collect()
        };
        for id in missing {
            let provider = self.provider();
            let future = async move { provider.video_card(id).await };
            let weak = self.weak();
            let _ = self.tui.spawn(future, move |_cx, result| {
                let Ok(card) = result else {
                    return;
                };
                let Some(app) = weak.upgrade() else {
                    return;
                };
                let added = app.downloads.borrow_mut().add(card);
                if added {
                    store::persist(&app.downloads.borrow());
                    if app.page.borrow().screen() == Screen::List(Page::Download) {
                        crate::app::load::load(&app);
                    }
                }
            });
        }
    }

    /// Delete a downloaded video from the queue and the download folder.
    pub(crate) fn remove_download(&self, id: &crate::domain::model::source::ContentId) -> bool {
        let removed = self.downloads.borrow_mut().remove(id);
        if removed {
            store::persist(&self.downloads.borrow());
            crate::infra::playback::remove_saved(id);
            self.pump_downloads();
        }
        removed
    }

    /// Start queued downloads until the configured concurrency is reached.
    pub(crate) fn pump_downloads(&self) {
        let limit = usize::from(self.settings.borrow().download_parallel).max(1);
        loop {
            let Some(card) = self.downloads.borrow_mut().next_pending(limit) else {
                return;
            };
            let tui = self.tui.clone();
            let stream = crate::infra::playback::start_save(
                &self.client,
                self.provider(),
                card.id.clone(),
                0,
                // Ask for the highest quality the app knows; playurl returns the
                // best rendition the account and the video actually allow.
                Quality::P1080.qn(),
                move |future| {
                    let _ = tui.spawn(future, |_cx, ()| {});
                },
            );
            // Already on disk from an earlier session: nothing to wait for.
            if stream.is_complete() {
                self.downloads.borrow_mut().mark_completed(&card.id);
                continue;
            }
            let id = card.id.clone();
            self.downloads
                .borrow_mut()
                .start_active(id.clone(), stream.clone());
            let weak = self.weak();
            let future = crate::infra::playback::wait_complete(stream);
            let _ = self.tui.spawn(future, move |_cx, complete| {
                if let Some(app) = weak.upgrade() {
                    app.downloads.borrow_mut().finish_active(&id, complete);
                    app.pump_downloads();
                    if app.page.borrow().screen() == Screen::List(Page::Download) {
                        crate::app::load::load(&app);
                    }
                }
            });
        }
    }
}
