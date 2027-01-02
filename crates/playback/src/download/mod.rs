//! Starting a download, resuming one, and stopping it.
//!
//! File naming and discovery live in `files`; the asynchronous transfer lives
//! in `transfer`. This module works on the `Stream` handle and hands the task
//! to the app's runtime.

mod files;
mod transfer;

use super::Task;
use biliterm_config::paths;
use biliterm_core::model::source::ContentId;
use biliterm_core::model::stream::Stream;
use biliterm_core::provider::Provider;
use files::{file_paths, prune};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use transfer::download;

pub use files::{completed, local, remove_saved, saved};

/// Stop the download behind `slot` and forget it. Whatever landed on disk is
/// kept, so the next visit resumes instead of starting over.
pub fn stop(slot: &mut Option<Arc<Stream>>) {
    if let Some(stream) = slot.take() {
        stream.cancel();
    }
}

/// Start a download, or pick up the one an earlier visit left behind.
pub fn start(
    provider: Arc<dyn Provider>,
    http: reqwest::Client,
    id: ContentId,
    cid: i64,
    quality: u8,
    spawn: impl FnOnce(Task),
) -> Arc<Stream> {
    spawn_download(
        provider,
        http,
        &paths::video_dir(),
        id,
        cid,
        quality,
        true,
        spawn,
    )
}

/// Download a queued video into the user's download folder.
pub fn start_save(
    provider: Arc<dyn Provider>,
    http: reqwest::Client,
    id: ContentId,
    cid: i64,
    quality: u8,
    spawn: impl FnOnce(Task),
) -> Arc<Stream> {
    spawn_download(
        provider,
        http,
        &paths::download_dir(),
        id,
        cid,
        quality,
        false,
        spawn,
    )
}

#[allow(clippy::too_many_arguments)]
fn spawn_download(
    provider: Arc<dyn Provider>,
    http: reqwest::Client,
    dir: &std::path::Path,
    id: ContentId,
    cid: i64,
    quality: u8,
    prune_dir: bool,
    spawn: impl FnOnce(Task),
) -> Arc<Stream> {
    let (path, marker) = file_paths(dir, &id, cid, quality);
    let stream = Arc::new(Stream {
        id,
        cid,
        quality,
        path: path.clone(),
        marker: marker.clone(),
        done: AtomicU64::new(0),
        total: AtomicU64::new(0),
        complete: AtomicBool::new(false),
        cancel: AtomicBool::new(false),
        discard: AtomicBool::new(false),
        error: Mutex::new(None),
    });
    if prune_dir {
        prune(&path);
    }

    if marker.exists() && path.exists() {
        let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        stream.done.store(size, Ordering::Relaxed);
        stream.total.store(size, Ordering::Relaxed);
        stream.complete.store(true, Ordering::Relaxed);
        return stream;
    }
    // A leftover file is a partial download: resume it.
    let resume = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    stream.done.store(resume, Ordering::Relaxed);

    let handle = stream.clone();
    let future = async move { download(http, provider, &handle, cid, quality).await };
    spawn(Box::pin(future));
    stream
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    #[test]
    fn stopping_a_stream_clears_the_slot_and_flags_the_download() {
        let mut slot = Some(Arc::new(Stream {
            id: ContentId::bilibili("BV1xx411c7mD", 1),
            cid: 1,
            quality: 64,
            path: PathBuf::from("test.mp4"),
            marker: PathBuf::from("test.mp4.done"),
            done: AtomicU64::new(0),
            total: AtomicU64::new(0),
            complete: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            discard: AtomicBool::new(false),
            error: Mutex::new(None),
        }));
        let handle = slot.clone().unwrap();
        stop(&mut slot);
        assert!(slot.is_none());
        assert!(handle.cancel.load(Ordering::Relaxed));
    }
}
