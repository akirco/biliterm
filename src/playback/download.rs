//! Starting a download, resuming one, and stopping it.

use super::stream::Stream;
use crate::api::Provider;
use crate::model::provider::ContentId;
use crate::paths;
use bili::BiliClient;
use opentui::prelude::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The file and the marker for one part of a video at one quality. The part
/// and the quality are part of the name: switching either starts a different
/// file instead of resuming bytes that belong to another part or rendition.
/// The content id is filtered to ASCII alphanumerics first, so it can never escape
/// the download directory.
fn paths(id: &ContentId, cid: i64, quality: u8) -> (PathBuf, PathBuf) {
    let dir = paths::video_dir();
    let safe: String = id
        .display()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let name = format!("{}-{safe}-p{cid}-q{quality}.mp4", id.source().key());
    let path = dir.join(&name);
    let marker = dir.join(format!("{name}.done"));
    (path, marker)
}

/// Stop the download behind `slot` and forget it. Whatever landed on disk is
/// kept, so the next visit resumes instead of starting over.
pub(crate) fn stop(slot: &mut Option<Arc<Stream>>) {
    if let Some(stream) = slot.take() {
        stream.cancel();
    }
}

/// At most this many videos stay in the download directory.
const KEEP_VIDEOS: usize = 8;

/// Keep the download directory from filling up: only the few most recently
/// played videos are kept. The one a resume would need is the newest by
/// definition, so it is never the one dropped.
fn prune(keep: &PathBuf) {
    let Ok(entries) = std::fs::read_dir(paths::video_dir()) else {
        return;
    };
    let mut videos: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // The `.done` marker goes away with its video.
        if !name.ends_with(".mp4") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let Ok(at) = meta.modified() else {
            continue;
        };
        if meta.is_file() {
            videos.push((at, entry.path()));
        }
    }
    if videos.len() <= KEEP_VIDEOS {
        return;
    }
    // Newest first: the tail is the videos nobody came back to.
    videos.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    for (_, path) in videos.into_iter().skip(KEEP_VIDEOS) {
        if &path == keep {
            continue;
        }
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("mp4.done"));
    }
}

/// Start a download, or pick up the one an earlier visit left behind.
pub(crate) fn start(
    app: &App,
    client: &BiliClient,
    provider: Arc<dyn Provider>,
    id: ContentId,
    cid: i64,
    quality: u8,
) -> Arc<Stream> {
    let (path, marker) = paths(&id, cid, quality);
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
        error: Mutex::new(None),
    });
    // Without the directory there is nowhere to write: fail here instead of
    // spawning a download that can only fail at its first write.
    if let Err(error) = paths::ensure_private_dir(&paths::video_dir()) {
        stream.fail(format!("无法创建下载目录：{error}"));
        return stream;
    }
    prune(&path);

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

    let client = client.clone();
    let handle = stream.clone();
    let future = async move { download(&client, provider, &handle, cid, quality).await };
    let _ = app.spawn(future, |_cx, ()| {});
    stream
}

async fn download(
    client: &BiliClient,
    provider: Arc<dyn Provider>,
    stream: &Stream,
    cid: i64,
    quality: u8,
) {
    let (url, size) = match provider.play_stream(stream.id.clone(), cid, quality).await {
        Ok(value) => value,
        Err(error) => return stream.fail(error),
    };
    if stream.cancel.load(Ordering::Relaxed) {
        return;
    }

    let offset = stream.done.load(Ordering::Relaxed);
    let mut request = client.download_http().get(&url);
    if offset > 0 {
        request = request.header("Range", format!("bytes={offset}-"));
    }
    let mut response = match request.send().await {
        Ok(response) => response,
        Err(error) => return stream.fail(error.to_string()),
    };
    // 416 means the range starts past the end, so the file is already whole:
    // this is a download that finished but was interrupted before the marker
    // was written. Trust the file instead of fetching it again.
    if offset > 0 && response.status().as_u16() == 416 {
        stream.total.store(offset, Ordering::Relaxed);
        stream.done.store(offset, Ordering::Relaxed);
        if std::fs::write(&stream.marker, b"").is_err() {
            return stream.fail("无法写入下载标记");
        }
        stream.complete.store(true, Ordering::Relaxed);
        return;
    }
    // 206 means the range was honoured; anything else restarts the file.
    let resume = offset > 0 && response.status().as_u16() == 206;
    let start = if resume { offset } else { 0 };
    let mut file = match if resume {
        tokio::fs::OpenOptions::new()
            .append(true)
            .open(&stream.path)
            .await
    } else {
        tokio::fs::File::create(&stream.path).await
    } {
        Ok(file) => file,
        Err(error) => return stream.fail(error.to_string()),
    };
    let total = response
        .content_length()
        .map_or(size.max(0) as u64, |length| start + length);
    stream.total.store(total.max(start), Ordering::Relaxed);
    stream.done.store(start, Ordering::Relaxed);

    let mut done = start;
    loop {
        if stream.cancel.load(Ordering::Relaxed) {
            return;
        }
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if let Err(error) = tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await {
                    return stream.fail(error.to_string());
                }
                done += chunk.len() as u64;
                stream.done.store(done, Ordering::Relaxed);
            }
            Ok(None) => break,
            Err(error) => return stream.fail(error.to_string()),
        }
    }
    if let Err(error) = tokio::io::AsyncWriteExt::flush(&mut file).await {
        return stream.fail(error.to_string());
    }
    drop(file);

    // The body was read to the end: mark the file whole. The marker is written
    // last, so a crash in between leaves a file that is simply resumed.
    if std::fs::write(&stream.marker, b"").is_err() {
        return stream.fail("无法写入下载标记");
    }
    stream.total.store(done, Ordering::Relaxed);
    stream.done.store(done, Ordering::Relaxed);
    stream.complete.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths;

    #[test]
    fn each_quality_gets_its_own_file() {
        let (low, low_marker) = paths(&ContentId::bilibili("BV1xx411c7mD", 1), 1, 32);
        let (high, high_marker) = paths(&ContentId::bilibili("BV1xx411c7mD", 1), 1, 80);
        assert_ne!(low, high, "a quality change must not resume the old bytes");
        assert_ne!(low_marker, high_marker);
        assert!(low.to_string_lossy().contains("BV1xx411c7mD"));
        assert!(low.to_string_lossy().contains("q32"));
        assert_eq!(
            low.parent(),
            Some(paths::video_dir().as_path()),
            "in the private download dir"
        );
    }

    #[test]
    fn a_bvid_cannot_escape_the_download_dir() {
        let (path, _) = paths(&ContentId::bilibili("../../evil", 1), 1, 32);
        assert_eq!(
            path.parent(),
            Some(paths::video_dir().as_path()),
            "the file must stay in the private download dir"
        );
        assert!(!path.to_string_lossy().contains(".."));
    }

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
            error: Mutex::new(None),
        }));
        let handle = slot.clone().unwrap();
        stop(&mut slot);
        assert!(slot.is_none());
        assert!(handle.cancel.load(Ordering::Relaxed));
    }
}
