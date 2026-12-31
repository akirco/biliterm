//! Video-page controller actions: account mutations, comments, and the
//! watch-history heartbeat.

use crate::App;
use crate::app::detail::PlaybackReport;
use crate::model::Loaded;
use crate::model::interaction::{Flag, VideoActions};
use crate::model::source::{AuthorId, ContentId};
use crate::ui::toast::notify_toast;
use std::time::Duration;

fn known_actions(app: &App, video: &ContentId) -> VideoActions {
    app.detail.borrow().video_actions(video).unwrap_or_else(|| {
        let loaded = app.page.borrow().loaded();
        let following = match loaded.as_deref() {
            Some(Loaded::Video(detail)) if detail.id == *video => detail.following,
            _ => false,
        };
        VideoActions {
            following: Some(following),
            ..Default::default()
        }
    })
}

fn finish_toggle(app: &App, video: &ContentId, flag: Flag, value: bool, message: &str) {
    app.record_video_action(video, flag, value);
    crate::ui::detail::paint_flag(&app.ui, app.tui.theme(), flag, value);
    notify_toast(&app.tui, &app.ui.toast(), message);
    crate::app::load::video_extras::refresh(app);
}

fn toggle_flag(
    app: &App,
    video: &ContentId,
    flag: Flag,
    next: bool,
    message: &'static str,
    request: impl FnOnce(
        std::sync::Arc<dyn crate::api::Provider>,
        ContentId,
    ) -> crate::api::ApiFuture<()>,
) {
    let provider = app.provider();
    let weak = app.weak();
    let video_for_done = video.clone();
    let future = request(provider, video.clone());
    let _ = app.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(app) = weak.upgrade() {
            finish_toggle(&app, &video_for_done, flag, next, message);
        }
    });
}

pub(crate) fn toggle_like(app: &App, video: &ContentId) {
    if !app.ensure_login() {
        return;
    }
    let next = !known_actions(app, video).liked;
    let message = if next { "已点赞" } else { "已取消点赞" };
    toggle_flag(
        app,
        video,
        Flag::Liked,
        next,
        message,
        move |provider, id| provider.like(id, next),
    );
}

pub(crate) fn coin(app: &App, video: &ContentId) {
    if !app.ensure_login() {
        return;
    }
    toggle_flag(
        app,
        video,
        Flag::Coined,
        true,
        "已投币",
        |provider, id| provider.coin(id),
    );
}

pub(crate) fn toggle_favorite(app: &App, video: &ContentId) {
    if !app.ensure_login() {
        return;
    }
    let next = !known_actions(app, video).favorited;
    let message = if next { "已收藏" } else { "已取消收藏" };
    toggle_flag(
        app,
        video,
        Flag::Favorited,
        next,
        message,
        move |provider, id| provider.favorite(id, next),
    );
}

pub(crate) fn toggle_follow(app: &App, video: &ContentId, author: &AuthorId) {
    if !app.ensure_login() {
        return;
    }
    let video_actions = known_actions(app, video);
    let cached_following = video_actions.following.unwrap_or(false);
    let next = !Flag::Following.is_set(video_actions, cached_following);
    let message = if next { "已关注" } else { "已取消关注" };
    let author_for_request = author.clone();
    toggle_flag(
        app,
        video,
        Flag::Following,
        next,
        message,
        move |provider, _| provider.follow(author_for_request, next),
    );
}

pub(crate) fn add_to_watch_later(app: &App, video: &ContentId) {
    if !app.ensure_login() {
        return;
    }
    let provider = app.provider();
    let toast = app.ui.toast();
    let tui = app.tui.clone();
    let video_for_request = video.clone();
    let future = async move { provider.add_to_watch_later(video_for_request).await };
    let _ = app.tui.spawn(future, move |_cx, result| match result {
        Ok(()) => notify_toast(&tui, &toast, "已添加到稍后再看"),
        Err(error) => notify_toast(&tui, &toast, &format!("添加失败：{error}")),
    });
}

pub(crate) fn add_comment(app: &App, video: &ContentId, text: String) {
    if !app.ensure_login() {
        return;
    }
    let provider = app.provider();
    let weak = app.weak();
    let video_for_request = video.clone();
    let future = async move { provider.add_comment(video_for_request, text).await };
    let _ = app.tui.spawn(future, move |_cx, result| {
        if result.is_ok()
            && let Some(app) = weak.upgrade()
        {
            app.ui.clear_comment_input();
            crate::app::load::video_extras::refresh(&app);
        }
    });
}

/// Handle one UI playback tick: record the position and rate-limit the
/// watch-history heartbeat.
pub(crate) fn playback_tick(app: &App, cid: i64, playing: bool, position: Duration) {
    let seconds = i64::try_from(position.as_secs()).unwrap_or(i64::MAX);
    let PlaybackReport {
        history_due,
        playback_stopped,
    } = app.detail.borrow_mut().record_playback(playing, position);
    if (history_due || playback_stopped)
        && app.capabilities().history_report
        && app.provider().is_logged_in()
    {
        let Some(video) = app.detail.borrow().video() else {
            return;
        };
        let provider = app.provider();
        let weak = app.weak();
        let future = async move { provider.report_history(video, cid, seconds).await };
        let _ = app.tui.spawn(future, move |_cx, result| {
            if result.is_ok()
                && let Some(app) = weak.upgrade()
            {
                app.clear_history_cache();
            }
        });
    }
}

/// The current video played to its end. When the user turned autoplay on,
/// open the next related video and start it.
pub(crate) fn playback_ended(app: &App) {
    app.detail.borrow_mut().set_playing(false);
    if !app.detail.borrow().autoplay_related()
        || app.page.borrow().screen() != crate::model::page::Screen::Video
    {
        return;
    }
    let current = app.detail.borrow().video();
    let next = {
        let page = app.page.borrow();
        let loaded = page.loaded();
        match loaded.as_deref() {
            Some(Loaded::Video(detail)) if current.as_ref() == Some(&detail.id) => detail
                .related
                .iter()
                .find(|card| card.id != detail.id)
                .cloned(),
            _ => None,
        }
    };
    let Some(card) = next else {
        return;
    };
    app.open_video(card.as_ref().clone());
    app.ui.toggle_play();
}
