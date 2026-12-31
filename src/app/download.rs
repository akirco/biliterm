//! The download queue: videos the user asked to download, in the order they
//! were added. They are saved under `~/Downloads/biliterm`; the page lists the
//! queue with the download page's cards.

use crate::App;
use crate::model::Card;
use crate::model::page::{Page, Screen};
use crate::model::stream::Stream;
use crate::paths;
use crate::quality::Quality;
use crate::ui::{ActiveDownload, DownloadView};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct DownloadQueue {
    items: Vec<Arc<Card>>,
    /// The next item to start once the active download finishes.
    next: usize,
    /// The downloads currently writing to disk, keyed by their video.
    active: Vec<(crate::model::provider::ContentId, Arc<Stream>)>,
    /// Videos whose file has a finished marker, for the 已下载 tab.
    completed: Vec<crate::model::provider::ContentId>,
}

impl DownloadQueue {
    /// Add a card unless it is already queued. Returns whether it was added.
    pub(crate) fn add(&mut self, card: Card) -> bool {
        if card.id.display().is_empty() || self.items.iter().any(|item| item.id == card.id) {
            return false;
        }
        self.items.push(Arc::new(card));
        true
    }

    /// The queued cards, in order.
    pub(crate) fn cards(&self) -> Vec<Arc<Card>> {
        self.items.clone()
    }

    /// Whether `id` has a finished file on disk.
    fn is_completed(&self, id: &crate::model::provider::ContentId) -> bool {
        self.completed
            .iter()
            .any(|done| done.display() == id.display())
    }

    /// Remember that a video's download finished.
    pub(crate) fn mark_completed(&mut self, id: &crate::model::provider::ContentId) {
        if !self.is_completed(id) {
            self.completed.push(id.clone());
        }
    }

    /// The finished downloads, in queue order.
    pub(crate) fn downloaded(&self) -> Vec<Arc<Card>> {
        self.items
            .iter()
            .filter(|card| self.is_completed(&card.id))
            .cloned()
            .collect()
    }

    /// Read the queue saved by an earlier session.
    pub(crate) fn load_from(path: &std::path::Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        let Ok(cards) = serde_json::from_slice::<Vec<Card>>(&bytes) else {
            return Self::default();
        };
        let mut queue = Self::default();
        for card in cards {
            queue.add(card);
        }
        queue
    }

    /// Write the queue to `path`, so a restart can show it again.
    pub(crate) fn save_to(&self, path: &std::path::Path) {
        let cards: Vec<&Card> = self.items.iter().map(Arc::as_ref).collect();
        let Ok(data) = serde_json::to_vec(&cards) else {
            return;
        };
        let _ = paths::write_private(path, &data);
    }

    /// Persist the queue in the config directory. Tests keep their queues in
    /// memory so a run never writes over the real one.
    pub(crate) fn persist(&self) {
        #[cfg(not(test))]
        if let Some(path) = paths::downloads_path() {
            self.save_to(&path);
        }
        #[cfg(test)]
        let _ = self;
    }

    /// Remove a video from the queue, stopping it if it is downloading.
    pub(crate) fn remove(&mut self, id: &crate::model::provider::ContentId) -> bool {
        let Some(pos) = self.items.iter().position(|card| card.id == *id) else {
            return false;
        };
        self.items.remove(pos);
        if pos < self.next {
            self.next -= 1;
        }
        self.completed.retain(|done| done.display() != id.display());
        if let Some(active_pos) = self.active.iter().position(|(slot, _)| slot == id) {
            let (_, stream) = self.active.remove(active_pos);
            stream.discard();
            stream.fail("已删除");
        }
        true
    }

    /// The live state the view reads to draw the tabs and the progress bars.
    pub(crate) fn view(&self) -> DownloadView {
        let active = self
            .active
            .iter()
            .filter_map(|(id, stream)| {
                self.items
                    .iter()
                    .find(|card| card.id == *id)
                    .map(|card| ActiveDownload {
                        card: card.clone(),
                        stream: stream.clone(),
                    })
            })
            .collect();
        DownloadView {
            active,
            downloaded: self.downloaded(),
        }
    }

    #[cfg(test)]
    pub(crate) fn set_active_for_test(&mut self, index: usize, stream: Arc<Stream>) {
        let id = self.items[index].id.clone();
        self.active.push((id, stream));
    }
}

impl App {
    /// Add a card to the queue and start the worker when it is idle.
    pub(crate) fn enqueue_download(&self, card: Card) -> bool {
        let added = self.downloads.borrow_mut().add(card);
        if added {
            self.downloads.borrow().persist();
            self.pump_downloads();
        }
        added
    }

    /// Reload the queue an earlier session saved, rebuild cards for downloaded
    /// files the queue did not know about, and resume unfinished work.
    pub(crate) fn restore_downloads(&self) {
        if let Some(path) = paths::downloads_path() {
            let mut restored = DownloadQueue::load_from(&path);
            restored.completed = crate::playback::completed(&paths::download_dir());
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
            let saved = crate::playback::saved(&paths::download_dir());
            saved
                .into_iter()
                .filter(|id| {
                    !queue
                        .items
                        .iter()
                        .any(|card| card.id.display() == id.display())
                })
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
                    app.downloads.borrow().persist();
                    if app.page.borrow().screen() == Screen::List(Page::Download) {
                        crate::app::load::load(&app);
                    }
                }
            });
        }
    }

    /// Delete a downloaded video from the queue and the download folder.
    pub(crate) fn remove_download(&self, id: &crate::model::provider::ContentId) -> bool {
        let removed = self.downloads.borrow_mut().remove(id);
        if removed {
            self.downloads.borrow().persist();
            crate::playback::remove_saved(id);
            self.pump_downloads();
        }
        removed
    }

    /// Start queued downloads until the configured concurrency is reached.
    pub(crate) fn pump_downloads(&self) {
        let limit = usize::from(self.settings.borrow().download_parallel).max(1);
        loop {
            let card = {
                let mut queue = self.downloads.borrow_mut();
                if queue.active.len() >= limit || queue.next >= queue.items.len() {
                    return;
                }
                let index = queue.next;
                queue.next += 1;
                queue.items[index].clone()
            };
            let stream = crate::playback::start_save(
                &self.tui,
                &self.client,
                self.provider(),
                card.id.clone(),
                0,
                // Ask for the highest quality the app knows; playurl returns the
                // best rendition the account and the video actually allow.
                Quality::P1080.qn(),
            );
            // Already on disk from an earlier session: nothing to wait for.
            if stream.is_complete() {
                self.downloads.borrow_mut().mark_completed(&card.id);
                continue;
            }
            let id = card.id.clone();
            self.downloads
                .borrow_mut()
                .active
                .push((id.clone(), stream.clone()));
            let weak = self.weak();
            crate::playback::when_complete(&self.tui, &stream, move |_app, complete| {
                if let Some(app) = weak.upgrade() {
                    {
                        let mut queue = app.downloads.borrow_mut();
                        queue.active.retain(|(slot, _)| slot != &id);
                        if complete {
                            queue.mark_completed(&id);
                        }
                    }
                    app.pump_downloads();
                    if app.page.borrow().screen() == Screen::List(Page::Download) {
                        crate::app::load::load(&app);
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::provider::{AuthorId, ContentId};

    fn card(bvid: &str) -> Card {
        Card {
            id: ContentId::bilibili(bvid, 1),
            author_id: AuthorId::bilibili(2),
            title: "标题".to_string(),
            author: "作者".to_string(),
            cover: String::new(),
            play: Some(1),
            duration: 60,
        }
    }

    #[test]
    fn a_card_is_queued_once() {
        let mut queue = DownloadQueue::default();
        assert!(queue.add(card("BV1")));
        assert!(!queue.add(card("BV1")), "the same video must not repeat");
        assert!(queue.add(card("BV2")));
        assert_eq!(queue.cards().len(), 2);
        assert_eq!(queue.cards()[0].title, "标题");
    }

    #[test]
    fn a_card_without_an_id_is_not_queued() {
        let mut queue = DownloadQueue::default();
        assert!(!queue.add(card("")));
        assert!(queue.cards().is_empty());
    }

    #[test]
    fn removing_a_card_takes_it_out_of_the_queue() {
        let mut queue = DownloadQueue::default();
        assert!(queue.add(card("BV1")));
        assert!(queue.add(card("BV2")));
        let id = crate::model::provider::ContentId::bilibili("BV1", 1);
        assert!(queue.remove(&id));
        assert_eq!(queue.cards().len(), 1);
        assert_eq!(queue.cards()[0].id.display(), "BV2");
        assert!(!queue.remove(&id), "removing twice does nothing");
    }

    #[test]
    fn finished_downloads_are_listed_separately() {
        let mut queue = DownloadQueue::default();
        assert!(queue.add(card("BV1")));
        assert!(queue.add(card("BV2")));
        let id = ContentId::bilibili("BV1", 1);
        queue.mark_completed(&id);
        let view = queue.view();
        assert_eq!(view.downloaded.len(), 1);
        assert_eq!(view.downloaded[0].id.display(), "BV1");
        assert!(view.active.is_empty());
        assert!(queue.remove(&id));
        assert!(queue.view().downloaded.is_empty());
    }

    #[test]
    fn the_queue_survives_a_reload() {
        let dir = std::env::temp_dir().join(format!("biliterm-queue-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("downloads.json");
        let mut queue = DownloadQueue::default();
        assert!(queue.add(card("BV1")));
        queue.save_to(&path);

        let restored = DownloadQueue::load_from(&path);
        assert_eq!(restored.cards().len(), 1);
        assert_eq!(restored.cards()[0].title, "标题");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
