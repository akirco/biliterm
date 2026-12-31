//! The in-memory download queue: cards to fetch, active streams, and finished
//! ids. No filesystem, timers, or controller state live here.

use crate::model::Card;
use crate::model::source::ContentId;
use crate::model::stream::Stream;
use crate::ui::view::{ActiveDownload, DownloadView};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct DownloadQueue {
    items: Vec<Arc<Card>>,
    /// The next item to start once a download slot frees up.
    next: usize,
    /// The downloads currently writing to disk, keyed by their video.
    active: Vec<(ContentId, Arc<Stream>)>,
    /// Videos whose file has a finished marker, for the 已下载 tab.
    completed: Vec<ContentId>,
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

    /// Whether `id` is already in the queue.
    pub(crate) fn contains(&self, id: &ContentId) -> bool {
        self.items
            .iter()
            .any(|item| item.id.display() == id.display())
    }

    /// Whether `id` has a finished file on disk.
    fn is_completed(&self, id: &ContentId) -> bool {
        self.completed
            .iter()
            .any(|done| done.display() == id.display())
    }

    /// Remember that a video's download finished.
    pub(crate) fn mark_completed(&mut self, id: &ContentId) {
        if !self.is_completed(id) {
            self.completed.push(id.clone());
        }
    }

    /// Replace the known finished set, for the files found on disk at startup.
    pub(crate) fn set_completed(&mut self, completed: Vec<ContentId>) {
        self.completed = completed;
    }

    /// The finished downloads, in queue order.
    pub(crate) fn downloaded(&self) -> Vec<Arc<Card>> {
        self.items
            .iter()
            .filter(|card| self.is_completed(&card.id))
            .cloned()
            .collect()
    }

    /// Reserve the next queued card when a worker slot is free.
    pub(crate) fn next_pending(&mut self, limit: usize) -> Option<Arc<Card>> {
        if self.active.len() >= limit || self.next >= self.items.len() {
            return None;
        }
        let index = self.next;
        self.next += 1;
        Some(self.items[index].clone())
    }

    /// Attach an active stream to a card already reserved by `next_pending`.
    pub(crate) fn start_active(&mut self, id: ContentId, stream: Arc<Stream>) {
        self.active.push((id, stream));
    }

    /// Drop an active stream and optionally mark its video finished.
    pub(crate) fn finish_active(&mut self, id: &ContentId, complete: bool) {
        self.active.retain(|(slot, _)| slot != id);
        if complete {
            self.mark_completed(id);
        }
    }

    /// Remove a video from the queue, stopping it if it is downloading.
    pub(crate) fn remove(&mut self, id: &ContentId) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::source::AuthorId;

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
        let id = ContentId::bilibili("BV1", 1);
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
}
