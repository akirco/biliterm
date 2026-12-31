//! Waiting for a download to reach a point, without blocking the UI thread.

use crate::domain::model::stream::Stream;
use std::sync::Arc;
use std::time::Duration;

/// How often the waiters look at the counters.
const POLL: Duration = Duration::from_millis(120);
/// How long a waiter waits before giving up.
const WAIT_LIMIT: Duration = Duration::from_secs(120);
/// How much more data has to arrive before playback retries after catching up.
const RETRY_STEP: u64 = 1024 * 1024;

/// Wait until `ready` holds, the stream fails, or the wait times out. The
/// result says whether the condition held: `true` when it did, `false` on a
/// failure or a timeout.
async fn wait(stream: Arc<Stream>, ready: impl Fn(&Stream) -> bool + Send + 'static) -> bool {
    let deadline = tokio::time::Instant::now() + WAIT_LIMIT;
    while !ready(&stream) && stream.failed().is_none() {
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(POLL).await;
    }
    ready(&stream)
}

/// Wait for the next megabyte, so a player that caught up with the download
/// does not reopen the same file a hundred times.
pub(crate) async fn wait_more(stream: Arc<Stream>) -> bool {
    let seen = stream.progress().done;
    wait(stream, move |stream| {
        stream.is_complete() || stream.progress().done >= seen + RETRY_STEP
    })
    .await
}

/// Wait for the stream to finish or fail. The result is `true` when the whole
/// file is on disk.
pub(crate) async fn wait_complete(stream: Arc<Stream>) -> bool {
    wait(stream, |stream| stream.is_complete()).await
}
