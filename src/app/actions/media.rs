//! Playback actions that go outside the built-in player.

use crate::App;
use crate::model::provider::ContentId;
use crate::quality::Quality;
use crate::ui::components::toast::notify_toast;

/// Resolve the stream and hand it to mpv. The background toggle decides
/// whether mpv stays idle between videos.
pub(crate) fn play_external(base: &App, video: ContentId, cid: i64, quality: Quality, title: &str) {
    let provider = base.provider();
    let background = base.ui.prefs.mpv_background.get();
    let toast = base.ui.toast.clone();
    let title = title.to_string();
    let future = async move {
        let (url, _size) = provider
            .play_stream(video, cid, quality.qn())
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
    let provider = base.provider();
    let entries: Vec<(String, String)> = cards
        .iter()
        .filter_map(|card| {
            provider
                .page_url(&card.id)
                .map(|url| (card.title.clone(), url))
        })
        .collect();
    if entries.is_empty() {
        return;
    }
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
    let Some(url) = base.provider().page_url(&card.id) else {
        return;
    };
    let title = card.title;
    let background = base.ui.prefs.mpv_background.get();
    let toast = base.ui.toast.clone();
    let future = async move { crate::external::play(&url, &title, background).await };
    let _ = base.tui.spawn(future, move |cx, result| match result {
        Ok(()) => notify_toast(cx.app(), &toast, "已交给 mpv"),
        Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
    });
}
