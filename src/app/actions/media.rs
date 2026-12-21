//! Playback actions that go outside the built-in player.

use crate::App;
use crate::quality::Quality;
use crate::ui::components::toast::notify_toast;

/// Resolve the stream and hand it to mpv. The background toggle decides
/// whether mpv stays idle between videos.
pub(crate) fn play_external(base: &App, bvid: &str, cid: i64, quality: Quality, title: &str) {
    let backend = base.backend.clone();
    let background = base.ui.prefs.mpv_background.get();
    let toast = base.ui.toast.clone();
    let bvid = bvid.to_string();
    let title = title.to_string();
    let future = async move {
        let (url, _size) = backend
            .play_stream(bvid, cid, quality.qn())
            .await
            .map_err(|error| error.to_string())?;
        crate::external::play(&url, &title, background).await
    };
    let _ = base.tui.spawn(future, move |cx, result| match result {
        Ok(()) => notify_toast(cx.app(), &toast, "已交给 mpv"),
        Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
    });
}
