//! Video-page controller actions: account mutations, comments, and the
//! watch-history heartbeat.

use crate::App;
use crate::model::Loaded;
use crate::model::provider::{AuthorId, ContentId};
use crate::model::view::{Flag, VideoActions};
use crate::ui::components::toast::notify_toast;
use std::time::{Duration, Instant};

/// How often the watch progress is reported while playing.
const REPORT_INTERVAL: Duration = Duration::from_secs(15);

fn known_actions(base: &App, video: &ContentId) -> VideoActions {
    base.detail
        .borrow()
        .actions
        .get(video)
        .copied()
        .unwrap_or_else(|| {
            let following = match base.page.borrow().last_loaded.as_deref() {
                Some(Loaded::Video(detail)) if detail.id == *video => detail.following,
                _ => false,
            };
            VideoActions {
                following: Some(following),
                ..Default::default()
            }
        })
}

fn finish_toggle(base: &App, video: &ContentId, flag: Flag, value: bool, message: &str) {
    base.record_video_action(video, flag, value);
    crate::ui::video::paint_flag(&base.ui, base.tui.theme(), flag, value);
    notify_toast(&base.tui, &base.ui.toast, message);
    crate::app::load::video_extras::refresh(base);
}

pub(crate) fn toggle_like(base: &App, video: &ContentId) {
    if !base.ensure_login() {
        return;
    }
    let current = known_actions(base, video).liked;
    let next = !current;
    let provider = base.provider();
    let weak = base.weak();
    let video_for_request = video.clone();
    let video_for_done = video.clone();
    let future = async move { provider.like(video_for_request, next).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(base) = weak.upgrade() {
            finish_toggle(
                &base,
                &video_for_done,
                Flag::Liked,
                next,
                if next { "已点赞" } else { "已取消点赞" },
            );
        }
    });
}

pub(crate) fn coin(base: &App, video: &ContentId) {
    if !base.ensure_login() {
        return;
    }
    let provider = base.provider();
    let weak = base.weak();
    let video_for_request = video.clone();
    let video_for_done = video.clone();
    let future = async move { provider.coin(video_for_request).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(base) = weak.upgrade() {
            finish_toggle(&base, &video_for_done, Flag::Coined, true, "已投币");
        }
    });
}

pub(crate) fn toggle_favorite(base: &App, video: &ContentId) {
    if !base.ensure_login() {
        return;
    }
    let current = known_actions(base, video).favorited;
    let next = !current;
    let provider = base.provider();
    let weak = base.weak();
    let video_for_request = video.clone();
    let video_for_done = video.clone();
    let future = async move { provider.favorite(video_for_request, next).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(base) = weak.upgrade() {
            finish_toggle(
                &base,
                &video_for_done,
                Flag::Favorited,
                next,
                if next { "已收藏" } else { "已取消收藏" },
            );
        }
    });
}

pub(crate) fn toggle_follow(base: &App, video: &ContentId, author: &AuthorId) {
    if !base.ensure_login() {
        return;
    }
    let actions = known_actions(base, video);
    let cached_following = actions.following.unwrap_or(false);
    let current = Flag::Following.get(actions, cached_following);
    let next = !current;
    let provider = base.provider();
    let weak = base.weak();
    let author_for_request = author.clone();
    let video_for_done = video.clone();
    let future = async move { provider.follow(author_for_request, next).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(base) = weak.upgrade() {
            finish_toggle(
                &base,
                &video_for_done,
                Flag::Following,
                next,
                if next { "已关注" } else { "已取消关注" },
            );
        }
    });
}

pub(crate) fn add_toview(base: &App, video: &ContentId) {
    if !base.ensure_login() {
        return;
    }
    let provider = base.provider();
    let toast = base.ui.toast.clone();
    let tui = base.tui.clone();
    let video_for_request = video.clone();
    let future = async move { provider.toview_add(video_for_request).await };
    let _ = base.tui.spawn(future, move |_cx, result| match result {
        Ok(()) => notify_toast(&tui, &toast, "已添加到稍后再看"),
        Err(error) => notify_toast(&tui, &toast, &format!("添加失败：{error}")),
    });
}

pub(crate) fn add_comment(base: &App, video: &ContentId, text: String) {
    if !base.ensure_login() {
        return;
    }
    let provider = base.provider();
    let weak = base.weak();
    let video_for_request = video.clone();
    let future = async move { provider.add_comment(video_for_request, text).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_ok()
            && let Some(base) = weak.upgrade()
        {
            if let Some(input) = base.ui.detail.content.comment_input.borrow().clone() {
                input.set_value("");
            }
            crate::app::load::video_extras::refresh(&base);
        }
    });
}

/// Handle one UI playback tick: record the position and rate-limit the
/// watch-history heartbeat.
pub(crate) fn playback_tick(
    base: &App,
    video: &ContentId,
    cid: i64,
    playing: bool,
    position: Duration,
) {
    let seconds = i64::try_from(position.as_secs()).unwrap_or(i64::MAX);
    let (due, stopped) = {
        let mut detail = base.detail.borrow_mut();
        detail.position = position;
        detail.playing = playing;
        let due = playing
            && detail
                .last_report
                .is_none_or(|at: Instant| at.elapsed() >= REPORT_INTERVAL);
        let stopped = !playing && detail.reported_playing;
        if due || stopped {
            detail.last_report = Some(Instant::now());
        }
        detail.reported_playing = playing;
        (due, stopped)
    };
    if (due || stopped) && base.capabilities().history_report && base.provider().is_logged_in() {
        let provider = base.provider();
        let weak = base.weak();
        let video_for_request = video.clone();
        let future = async move {
            provider
                .report_history(video_for_request, cid, seconds)
                .await
        };
        let _ = base.tui.spawn(future, move |_cx, result| {
            if result.is_ok()
                && let Some(base) = weak.upgrade()
            {
                base.clear_history_cache();
            }
        });
    }
}
