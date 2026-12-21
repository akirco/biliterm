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

/// Queue the selected card's whole grid in the external player.
pub(crate) fn queue_selected(base: &App) {
    let cards = base
        .ui
        .lists
        .active_grid
        .borrow()
        .as_ref()
        .map(|grid| grid.cards())
        .unwrap_or_default();
    if cards.is_empty() {
        return;
    }
    let entries: Vec<(String, String)> = cards
        .iter()
        .map(|card| (card.title.clone(), crate::external::page_url(&card.bvid)))
        .collect();
    let count = entries.len();
    let background = base.ui.prefs.mpv_background.get();
    let toast = base.ui.toast.clone();
    let _ = base.tui.spawn(
        crate::external::play_list(entries, background),
        move |cx, result| match result {
            Ok(()) => notify_toast(
                cx.app(),
                &toast,
                &format!("已加入 mpv 播放列表：{count} 个视频"),
            ),
            Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
        },
    );
}

/// Hand the selected card to mpv without opening the detail page.
pub(crate) fn play_selected(base: &App) {
    let card = base
        .ui
        .lists
        .active_grid
        .borrow()
        .as_ref()
        .and_then(|grid| grid.selected_card());
    let Some(card) = card else {
        return;
    };
    let url = crate::external::page_url(&card.bvid);
    let title = card.title;
    let background = base.ui.prefs.mpv_background.get();
    let toast = base.ui.toast.clone();
    let future = async move { crate::external::play(&url, &title, background).await };
    let _ = base.tui.spawn(future, move |cx, result| match result {
        Ok(()) => notify_toast(cx.app(), &toast, "已交给 mpv"),
        Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
    });
}
