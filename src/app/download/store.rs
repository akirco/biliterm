//! Persistence for the download queue.

use super::queue::DownloadQueue;
use crate::domain::model::Card;
use crate::infra::paths;
use std::path::Path;
use std::sync::Arc;

/// Read the queue saved by an earlier session.
pub(crate) fn load(path: &Path) -> DownloadQueue {
    let Ok(bytes) = std::fs::read(path) else {
        return DownloadQueue::default();
    };
    let Ok(cards) = serde_json::from_slice::<Vec<Card>>(&bytes) else {
        return DownloadQueue::default();
    };
    let mut queue = DownloadQueue::default();
    for card in cards {
        queue.add(card);
    }
    queue
}

/// Write the queue to `path`, so a restart can show it again.
pub(crate) fn save(queue: &DownloadQueue, path: &Path) {
    let cards: Vec<Arc<Card>> = queue.cards();
    let cards: Vec<&Card> = cards.iter().map(Arc::as_ref).collect();
    let Ok(data) = serde_json::to_vec(&cards) else {
        return;
    };
    let _ = paths::write_private(path, &data);
}

/// Persist the queue in the config directory. Tests keep their queues in
/// memory so a run never writes over the real one.
pub(crate) fn persist(queue: &DownloadQueue) {
    #[cfg(not(test))]
    if let Some(path) = paths::downloads_path() {
        save(queue, &path);
    }
    #[cfg(test)]
    let _ = queue;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::source::{AuthorId, ContentId};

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
    fn the_queue_survives_a_reload() {
        let dir = std::env::temp_dir().join(format!("biliterm-queue-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("downloads.json");
        let mut queue = DownloadQueue::default();
        assert!(queue.add(card("BV1")));
        save(&queue, &path);

        let restored = load(&path);
        assert_eq!(restored.cards().len(), 1);
        assert_eq!(restored.cards()[0].title, "标题");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
