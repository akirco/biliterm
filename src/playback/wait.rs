//! Waiting for a download to reach a point, without blocking the UI thread.

use super::stream::Stream;
use opentui::prelude::*;
use std::sync::Arc;
use std::time::Duration;

/// How often the waiters look at the counters.
const POLL: Duration = Duration::from_millis(120);
/// How long a waiter waits before giving up.
const WAIT_LIMIT: Duration = Duration::from_secs(120);
/// How much more data has to arrive before playback retries after catching up.
const RETRY_STEP: u64 = 1024 * 1024;

/// Run `callback` on the UI thread once `ready` holds, the stream fails, or the
/// wait times out. The flag says which of the two it was: `true` when the
/// condition held, `false` on a failure or a timeout.
pub(crate) fn when(
    app: &App,
    stream: &Arc<Stream>,
    ready: impl Fn(&Stream) -> bool + Send + 'static,
    callback: impl FnOnce(&mut Cx<'_>, bool) + 'static,
) {
    // The spawned task outlives this call, so it keeps the stream alive.
    let watched = stream.clone();
    let future = async move {
        let deadline = tokio::time::Instant::now() + WAIT_LIMIT;
        while !ready(&watched) && watched.failed().is_none() {
            if tokio::time::Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(POLL).await;
        }
        ready(&watched)
    };
    let _ = app.spawn(future, move |cx, met| callback(cx, met));
}

/// Wait for the next megabyte, so a player that caught up with the download
/// does not reopen the same file a hundred times.
pub(crate) fn when_more(
    app: &App,
    stream: &Arc<Stream>,
    callback: impl FnOnce(&mut Cx<'_>, bool) + 'static,
) {
    let seen = stream.progress().done;
    when(
        app,
        stream,
        move |stream| stream.is_complete() || stream.progress().done >= seen + RETRY_STEP,
        callback,
    );
}

/// Run `callback` on the UI thread once the stream finishes or fails. The
/// flag is `true` when the whole file is on disk.
pub(crate) fn when_complete(
    app: &App,
    stream: &Arc<Stream>,
    callback: impl FnOnce(&mut Cx<'_>, bool) + 'static,
) {
    let watched = stream.clone();
    let future = async move {
        while !watched.is_complete() && watched.failed().is_none() {
            tokio::time::sleep(POLL).await;
        }
        watched.is_complete()
    };
    let _ = app.spawn(future, move |cx, complete| callback(cx, complete));
}
