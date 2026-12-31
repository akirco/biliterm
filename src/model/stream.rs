//! One video's download: the counters the UI watches, and the file the player
//! reads while it is still being written.

use crate::model::provider::ContentId;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Least amount of data to buffer before the player is opened. A tenth of the
/// file is used when that is larger, so a longer video gets a longer head
/// start, but never more than the ceiling: waiting for a tenth of a gigabyte
/// would delay playback for no reason.
const HEAD_START: u64 = 4 * 1024 * 1024;
const MAX_HEAD_START: u64 = 12 * 1024 * 1024;

/// How much of the file is on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Progress {
    pub done: u64,
    /// Zero while the server has not said how large the file is.
    pub total: u64,
}

impl Progress {
    /// The downloaded share, `0.0` while the total is unknown.
    pub(crate) fn ratio(self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            (self.done as f64 / self.total as f64).clamp(0.0, 1.0)
        }
    }
}

/// One video's download: the counters the UI watches, and the file the player
/// reads while it is still being written.
///
/// The counters are private on purpose: the download owns their ordering, and
/// the UI asks for a snapshot instead of poking at atomics. They are
/// `pub(super)` only so [`super::download`], the module that writes them, can
/// reach them.
pub(crate) struct Stream {
    pub id: ContentId,
    /// The part (分P) the stream was fetched for; another part is another file.
    pub cid: i64,
    /// The quality the stream was fetched with; a change starts a new stream.
    pub quality: u8,
    /// Where the player reads from. It never changes, so an open player keeps
    /// reading the same file as it grows.
    pub path: PathBuf,
    /// Empty file written once the body was read to the end.
    pub(crate) marker: PathBuf,
    /// Bytes on disk.
    pub(crate) done: AtomicU64,
    /// Bytes expected, when the server said.
    pub(crate) total: AtomicU64,
    pub(crate) complete: AtomicBool,
    /// Set when the stream is replaced, so the old download stops early.
    pub(crate) cancel: AtomicBool,
    /// Set when the downloaded file is being deleted, so the task removes the
    /// partial file when it stops instead of leaving it behind.
    pub(crate) discard: AtomicBool,
    pub(crate) error: Mutex<Option<String>>,
}

impl Stream {
    /// How much has to be on disk before playback can start.
    fn head_start(&self) -> u64 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return HEAD_START;
        }
        (total / 10)
            .clamp(HEAD_START, MAX_HEAD_START)
            // A file shorter than the head start is simply waited for.
            .min(total)
    }

    /// Whether there is enough on disk to open the player.
    pub(crate) fn is_ready(&self) -> bool {
        self.is_complete() || self.progress().done >= self.head_start()
    }

    /// Whether the whole file has been written.
    pub(crate) fn is_complete(&self) -> bool {
        self.complete.load(Ordering::Relaxed)
    }

    /// A snapshot of the counters, for the bar and the waiters.
    pub(crate) fn progress(&self) -> Progress {
        Progress {
            done: self.done.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
        }
    }

    /// Ask the download to stop at the next chunk.
    pub(crate) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Ask the download to stop and delete what it wrote.
    pub(crate) fn discard(&self) {
        self.discard.store(true, Ordering::Relaxed);
        self.cancel.store(true, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn test_stream(done: u64, total: u64) -> Stream {
        Stream {
            id: ContentId::bilibili("BV1xx411c7mD", 1),
            cid: 1,
            quality: 64,
            path: PathBuf::from("test.mp4"),
            marker: PathBuf::from("test.mp4.done"),
            done: AtomicU64::new(done),
            total: AtomicU64::new(total),
            complete: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            discard: AtomicBool::new(false),
            error: Mutex::new(None),
        }
    }

    pub(crate) fn failed(&self) -> Option<String> {
        self.error.lock().ok().and_then(|error| error.clone())
    }

    pub(crate) fn fail(&self, message: impl Into<String>) {
        if let Ok(mut error) = self.error.lock() {
            *error = Some(message.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(done: u64, total: u64, complete: bool) -> Stream {
        Stream {
            id: ContentId::bilibili("BV1xx411c7mD", 1),
            cid: 1,
            quality: 64,
            path: PathBuf::from("test.mp4"),
            marker: PathBuf::from("test.mp4.done"),
            done: AtomicU64::new(done),
            total: AtomicU64::new(total),
            complete: AtomicBool::new(complete),
            cancel: AtomicBool::new(false),
            discard: AtomicBool::new(false),
            error: Mutex::new(None),
        }
    }

    #[test]
    fn a_long_video_opens_once_the_head_start_has_landed() {
        let one = 1024 * 1024;
        // A gigabyte: a tenth of it is far more than the ceiling, so the
        // ceiling is what has to land.
        let stream = stream(0, 1024 * one, false);
        assert!(!stream.is_ready(), "nothing on disk yet");
        stream.done.store(MAX_HEAD_START - one, Ordering::Relaxed);
        assert!(!stream.is_ready(), "still short of the head start");
        stream.done.store(MAX_HEAD_START, Ordering::Relaxed);
        assert!(stream.is_ready(), "the head start is enough to open");
    }

    #[test]
    fn a_medium_video_gets_a_tenth_as_its_head_start() {
        let one = 1024 * 1024;
        // 60 MB: a tenth is 6 MB, between the floor and the ceiling.
        let stream = stream(0, 60 * one, false);
        stream.done.store(5 * one, Ordering::Relaxed);
        assert!(!stream.is_ready(), "5 MB is short of a tenth of 60 MB");
        stream.done.store(6 * one, Ordering::Relaxed);
        assert!(stream.is_ready());
    }

    #[test]
    fn a_short_video_waits_for_all_of_it() {
        let one = 1024 * 1024;
        let stream = stream(one, 3 * one, false);
        assert!(!stream.is_ready(), "a tenth of a small file is not enough");
        stream.done.store(3 * one, Ordering::Relaxed);
        assert!(stream.is_ready(), "the whole file is there");
    }

    #[test]
    fn a_finished_download_is_ready_at_once() {
        let stream = stream(0, 0, true);
        assert!(stream.is_ready());
    }
}
