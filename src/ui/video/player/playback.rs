//! Opening a download in the player and toggling play/pause.

use super::super::DetailCtx;
use crate::app::detail::DetailState;
use crate::ui::components::toast::notify_toast;
use crate::ui::state::{Action, DetailAction, PlaybackHandles};
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Open `stream` in the player as soon as enough of it is on disk, and keep
/// feeding it.
///
/// The player only opens finished files, so the download runs ahead in the
/// same file: the player opens it once the head start has landed, and if the
/// playback catches up with the download it is reopened at the same position
/// as soon as the next chunk is there. That is as close to streaming as a
/// file-based player gets.
pub(super) fn open_stream(
    app: &App,
    view: &VideoView,
    state: &Rc<RefCell<DetailState>>,
    handles: &PlaybackHandles,
    stream: &Arc<crate::playback::Stream>,
    from: Duration,
) {
    // A stream that was replaced — another video, another quality, a page the
    // user left — must not open anything.
    let current = handles.stream.borrow().clone();
    let current = current.is_some_and(|it| Arc::ptr_eq(&it, stream));
    if !current {
        return;
    }
    if stream.is_ready() {
        // Whether the player is already in the layout tree. The page only puts
        // it there once it has a file, so the first open has to ask for a
        // render: a detached player still plays its audio, which looks like a
        // video that never starts.
        let shown = view.info().is_some();
        match view.open(&stream.path) {
            Ok(info) => {
                let at = from.min(info.duration);
                if at > Duration::ZERO {
                    view.seek(at);
                }
                view.play();
                {
                    let mut state = state.borrow_mut();
                    state.playing = true;
                    state.media = Some(stream.path.clone());
                }
                if !shown {
                    let _ = handles.actions.send(Action::LoadPage);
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
    // The callback outlives this call, so it takes its own handles.
    let state = state.clone();
    crate::playback::when_more(app, stream, move |cx, met| {
        // The stream may have been replaced (another video, another quality,
        // or a page the user left). Nothing should be said or opened for a
        // stream that is no longer the current one.
        let current = handles.stream.borrow().clone();
        if !current.as_ref().is_some_and(|it| Arc::ptr_eq(it, &next)) {
            return;
        }
        // No chunk arrived and nothing failed either: the download stalled.
        // Retrying would wait another two minutes for the same nothing.
        if !met && next.failed().is_none() {
            notify_toast(cx.app(), &handles.toast, "下载停滞，稍后再试");
            return;
        }
        open_stream(cx.app(), &view, &state, &handles, &next, from);
    });
}

/// The play/pause toggle. It also reopens the player at the current position
/// when a quality change swapped the file under it.
pub(super) fn toggle(ctx: &DetailCtx) -> DetailAction {
    // The action is stored in the page and called from a widget handler, so
    // it must not own the context: a `WeakApp` keeps the tree free to drop.
    let weak = ctx.weak();
    let bvid = ctx.info.bvid.clone();
    let video = ctx.video.clone();
    let quality = ctx.quality.clone();
    let cid = ctx.cid.clone();
    Rc::new(move || {
        let Some(base) = weak.upgrade() else {
            return;
        };
        let state = &base.detail;
        let handles = base.ui.playback();
        // Toggle an open player first. The order matters: `close()` keeps a
        // play request alive, so a closed player still answers
        // `is_playing()`, and the quality change below would toggle straight
        // back into a pause instead of opening the new file.
        if video.info().is_some() {
            if video.is_playing() {
                video.pause();
                state.borrow_mut().playing = false;
            } else {
                video.play();
                state.borrow_mut().playing = true;
            }
            return;
        }
        if video.is_playing() {
            // A request left over from a close: the stream decides now.
            video.pause();
        }
        // Play from where the last player stopped: after a quality change the
        // new file continues at the same point.
        let from = state.borrow().position;
        // The download this page already started is reused, unless the quality
        // changed under it or it already failed: a failed one is started again,
        // and it resumes from the bytes on disk.
        let wanted = quality.get();
        let reuse = handles.stream.borrow().clone().filter(|stream| {
            stream.bvid == bvid
                && stream.cid == cid.get()
                && stream.quality == wanted.qn()
                && stream.failed().is_none()
        });
        let stream = match reuse {
            Some(stream) => stream,
            None => {
                crate::playback::stop(&mut handles.stream.borrow_mut());
                let stream = base.start_stream(bvid.clone(), cid.get(), wanted.qn());
                *handles.stream.borrow_mut() = Some(stream.clone());
                stream
            }
        };
        // A fresh play keeps the player closed until the head start is on
        // disk. Without a word that looks like the key did nothing, so say
        // what is happening. Only the first play: a later buffer shows the
        // status line under the bar instead.
        if !stream.is_ready() && stream.failed().is_none() {
            let progress = stream.progress();
            let share = progress.ratio();
            let message = if share > 0.0 {
                format!("视频正在缓冲 {:.0}%", share * 100.0)
            } else {
                "视频正在缓冲".to_string()
            };
            notify_toast(&base.tui, &handles.toast, &message);
        }
        // The player opens as soon as the head start has landed and keeps
        // reading the same file as it grows.
        open_stream(&base.tui, &video, state, &handles, &stream, from);
    })
}
