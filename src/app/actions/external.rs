//! Playback actions that go outside the built-in player.

use crate::App;
use crate::domain::model::source::ContentId;
use crate::domain::quality::Quality;
use crate::ui::toast::notify_toast;

/// Resolve the stream and hand it to mpv. The background toggle decides
/// whether mpv stays idle between videos.
pub(crate) fn play_external(app: &App, video: ContentId, cid: i64, quality: Quality, title: &str) {
    let provider = app.provider();
    let background = app.settings.borrow().mpv_background;
    let toast = app.ui.toast();
    let title = title.to_string();
    let future = async move {
        let (url, _size) = provider
            .play_stream(video, cid, quality.qn())
            .await
            .map_err(|error| error.to_string())?;
        crate::infra::external::play(&url, &title, background).await
    };
    let _ = app.tui.spawn(future, move |cx, result| match result {
        Ok(()) => notify_toast(cx.app(), &toast, "已交给 mpv"),
        Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
    });
}

/// Queue the selected card's whole grid in the external player.
pub(crate) fn queue_selected(app: &App) {
    let provider = app.provider();
    let entries: Vec<(String, String)> = app
        .ui
        .active_cards()
        .into_iter()
        .filter_map(|card| provider.page_url(&card.id).map(|url| (card.title, url)))
        .collect();
    if entries.is_empty() {
        return;
    }
    let count = entries.len();
    let background = app.settings.borrow().mpv_background;
    let toast = app.ui.toast();
    let _ = app.tui.spawn(
        crate::infra::external::play_list(entries, background),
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
pub(crate) fn play_selected(app: &App) {
    let provider = app.provider();
    let (url, title) = {
        let Some(card) = app.ui.selected_card() else {
            return;
        };
        let Some(url) = provider.page_url(&card.id) else {
            return;
        };
        (url, card.title)
    };
    let background = app.settings.borrow().mpv_background;
    let toast = app.ui.toast();
    let future = async move { crate::infra::external::play(&url, &title, background).await };
    let _ = app.tui.spawn(future, move |cx, result| match result {
        Ok(()) => notify_toast(cx.app(), &toast, "已交给 mpv"),
        Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
    });
}
