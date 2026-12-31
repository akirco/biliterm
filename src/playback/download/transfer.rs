//! The asynchronous transfer: fetch the stream URL, write bytes, resume.

use crate::api::{Provider, StreamSource};
use crate::model::stream::Stream;
use crate::paths;
use bili::BiliClient;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Stop a download task if it was told to stop, removing its file when the
/// stop was a deletion.
pub(super) fn stopped(stream: &Stream) -> bool {
    if !stream.cancel.load(Ordering::Relaxed) {
        return false;
    }
    if stream.discard.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&stream.path);
        let _ = std::fs::remove_file(&stream.marker);
    }
    true
}

pub(super) async fn download(
    client: &BiliClient,
    provider: Arc<dyn Provider>,
    stream: &Stream,
    cid: i64,
    quality: u8,
) {
    let StreamSource { url, size } =
        match provider.play_stream(stream.id.clone(), cid, quality).await {
            Ok(source) => source,
            Err(error) => return stream.fail(error),
        };
    if stopped(stream) {
        return;
    }
    if let Some(dir) = stream.path.parent()
        && let Err(error) = paths::ensure_private_dir(dir)
    {
        return stream.fail(format!("无法创建下载目录：{error}"));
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
        if stopped(stream) {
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
