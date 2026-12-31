//! Opening a download in the player and toggling play/pause.

use super::super::VideoPageCtx;
use crate::action::Action;
use crate::model::stream::Stream;
use crate::ui::components::toast::notify_toast;
use crate::ui::video::slots::{PlaybackAction, PlaybackHandles};
use opentui::prelude::*;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Open stream in the player as soon as enough of it is on disk, and keep
/// feeding it.
///
/// The player only opens finished files, so the download runs ahead in the
/// same file: the player opens it once the head start has landed, and if the
/// playback catches up with the download it is reopened at the same position
/// as soon as the next chunk is there.
pub(super) fn open_stream(
    app: &App,
    view: &VideoView,
    handles: &PlaybackHandles,
    stream: &Arc<Stream>,
    start_position: Duration,
) {
    // A stream that was replaced (another video, another quality, a page the
    // user left) must not open anything.
    let current_stream = handles.stream.borrow().clone();
    let same_stream = current_stream.is_some_and(|it| Arc::ptr_eq(&it, stream));
    if !same_stream {
        return;
    }
    if stream.is_ready() {
        // Whether the player is already in the layout tree. The page only puts
        // it there once it has a file, so the first open has to ask for a
        // render: a detached player still plays its audio.
        let shown = view.info().is_some();
        match view.open(&stream.path) {
            Ok(info) => {
                let start = start_position.min(info.duration);
                if start > Duration::ZERO {
                    view.seek(start);
                }
                view.play();
                let _ = handles
                    .action_sender
                    .send(Action::PlaybackOpened(stream.path.clone()));
                if !shown {
                    let _ = handles.action_sender.send(Action::LoadPage);
                }
                return;
            }
            Err(error) => {
                // A file that is still being written may not demux yet; the
                // next chunk usually fixes that. A whole file that fails to
                // open is a real failure.
                if stream.is_complete() {
                    notify_toast(app, &handles.toast, &format!("播放失败：{error}"));
                    return;
                }
            }
        }
    } else if let Some(error) = stream.failed() {
        notify_toast(app, &handles.toast, &format!("下载失败：{error}"));
        return;
    }

    // Not enough on disk yet, or a file the demuxer cannot read yet: wait for
    // the next chunk and try again.
    let view = view.clone();
    let handles = handles.clone();
    let next = stream.clone();
    let playback = handles.playback.clone();
    playback.when_more(
        app,
        stream,
        Box::new(move |app, met| {
            // The stream may have been replaced.
            let current_stream = handles.stream.borrow().clone();
            if !current_stream
                .as_ref()
                .is_some_and(|it| Arc::ptr_eq(it, &next))
            {
                return;
            }
            // No chunk arrived and nothing failed either: the download stalled.
            if !met && next.failed().is_none() {
                notify_toast(app, &handles.toast, "下载停滞，稍后再试");
                return;
            }
            open_stream(app, &view, &handles, &next, start_position);
        }),
    );
}

/// Open a file already on disk (a download or a streaming cache hit) without
/// asking the network for it.
fn open_local(
    app: &App,
    view: &VideoView,
    handles: &PlaybackHandles,
    path: &std::path::Path,
    start_position: Duration,
) -> bool {
    match view.open(path) {
        Ok(info) => {
            let start = start_position.min(info.duration);
            if start > Duration::ZERO {
                view.seek(start);
            }
            view.play();
            let _ = handles
                .action_sender
                .send(Action::PlaybackOpened(path.to_path_buf()));
            let _ = handles.action_sender.send(Action::LoadPage);
            true
        }
        Err(error) => {
            notify_toast(app, &handles.toast, &format!("播放失败：{error}"));
            false
        }
    }
}

/// The play/pause toggle. It also reopens the player at the current position
/// when a quality change swapped the file under it.
pub(super) fn toggle(ctx: &VideoPageCtx<'_>) -> PlaybackAction {
    let id = ctx.info.id.clone();
    let video = ctx.video.clone();
    let quality = ctx.quality.clone();
    let cid = ctx.cid.clone();
    let position = ctx.position.clone();
    let handles = ctx.ui.playback(&ctx.playback);
    let playback = ctx.playback.clone();
    let tui = ctx.tui.clone();
    Rc::new(move || {
        // Toggle an open player first. The order matters: close keeps a play
        // request alive, so a closed player still answers is_playing().
        if video.info().is_some() {
            if video.is_playing() {
                video.pause();
            } else {
                video.play();
            }
            let _ = handles
                .action_sender
                .send(Action::SetPlaying(video.is_playing()));
            return;
        }
        if video.is_playing() {
            // A request left over from a close: the stream decides now.
            video.pause();
        }
        // Play from where the last player stopped: after a quality change the
        // new file continues at the same point.
        let start_position = position.get();
        // The download this page already started is reused, unless the quality
        // changed under it or it already failed: a failed one is started again,
        // and it resumes from the bytes on disk.
        let wanted = quality.get();
        let reuse = handles.stream.borrow().clone().filter(|stream| {
            stream.id == id
                && stream.cid == cid.get()
                && stream.quality == wanted.qn()
                && stream.failed().is_none()
        });
        let stream = match reuse {
            Some(stream) => stream,
            None => {
                playback.stop(&mut handles.stream.borrow_mut());
                // A downloaded or cached copy plays straight from disk; only
                // a video with no local file goes through the network stream.
                if let Some(path) = playback.local(&id, cid.get(), wanted.qn())
                    && open_local(&tui, &video, &handles, &path, start_position)
                {
                    return;
                }
                let stream = playback.start(id.clone(), cid.get(), wanted.qn());
                *handles.stream.borrow_mut() = Some(stream.clone());
                stream
            }
        };
        // A fresh play keeps the player closed until the head start is on
        // disk. Without a word that looks like the key did nothing.
        if !stream.is_ready() && stream.failed().is_none() {
            let progress = stream.progress();
            let share = progress.ratio();
            let message = if share > 0.0 {
                format!("视频正在缓冲 {:.0}%", share * 100.0)
            } else {
                "视频正在缓冲".to_string()
            };
            notify_toast(&tui, &handles.toast, &message);
        }
        // The player opens as soon as the head start has landed and keeps
        // reading the same file as it grows.
        open_stream(&tui, &video, &handles, &stream, start_position);
    })
}
