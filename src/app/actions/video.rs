//! Video-page controller actions: account mutations, comments, and the
//! watch-history heartbeat.

use crate::App;
use crate::model::Loaded;
use crate::model::view::{Flag, VideoActions};
use crate::ui::components::toast::notify_toast;
use std::time::{Duration, Instant};

/// How often the watch progress is reported while playing.
const REPORT_INTERVAL: Duration = Duration::from_secs(15);

fn known_actions(base: &App, bvid: &str) -> VideoActions {
    base.detail
        .borrow()
        .actions
        .get(bvid)
        .copied()
        .unwrap_or_else(|| {
            let following = match base.page.borrow().last_loaded.as_ref() {
                Some(Loaded::Video(detail)) if detail.bvid == bvid => detail.following,
                _ => false,
            };
            VideoActions {
                following: Some(following),
                ..Default::default()
            }
        })
}

fn finish_toggle(base: &App, bvid: &str, flag: Flag, value: bool, message: &str) {
    base.record_video_action(bvid, flag, value);
    crate::ui::video::paint_flag(&base.ui, base.tui.theme(), flag, value);
    notify_toast(&base.tui, &base.ui.toast, message);
    crate::app::load::video_extras::refresh(base);
}

pub(crate) fn toggle_like(base: &App, bvid: &str, aid: i64) {
    if !base.ensure_login() {
        return;
    }
    let current = known_actions(base, bvid).liked;
    let next = !current;
    let backend = base.provider();
    let weak = base.weak();
    let bvid = bvid.to_string();
    let future = async move { backend.like(aid, next).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(base) = weak.upgrade() {
            finish_toggle(
                &base,
                &bvid,
                Flag::Liked,
                next,
                if next { "已点赞" } else { "已取消点赞" },
            );
        }
    });
}

pub(crate) fn coin(base: &App, bvid: &str, aid: i64) {
    if !base.ensure_login() {
        return;
    }
    let backend = base.provider();
    let weak = base.weak();
    let bvid = bvid.to_string();
    let future = async move { backend.coin(aid).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(base) = weak.upgrade() {
            finish_toggle(&base, &bvid, Flag::Coined, true, "已投币");
        }
    });
}

pub(crate) fn toggle_favorite(base: &App, bvid: &str, aid: i64) {
    if !base.ensure_login() {
        return;
    }
    let current = known_actions(base, bvid).favorited;
    let next = !current;
    let backend = base.provider();
    let weak = base.weak();
    let bvid = bvid.to_string();
    let future = async move { backend.favorite(aid, next).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(base) = weak.upgrade() {
            finish_toggle(
                &base,
                &bvid,
                Flag::Favorited,
                next,
                if next { "已收藏" } else { "已取消收藏" },
            );
        }
    });
}

pub(crate) fn toggle_follow(base: &App, bvid: &str, mid: i64) {
    if !base.ensure_login() {
        return;
    }
    let actions = known_actions(base, bvid);
    let cached_following = actions.following.unwrap_or(false);
    let current = Flag::Following.get(actions, cached_following);
    let next = !current;
    let backend = base.provider();
    let weak = base.weak();
    let bvid = bvid.to_string();
    let future = async move { backend.follow(mid, next).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_err() {
            return;
        }
        if let Some(base) = weak.upgrade() {
            finish_toggle(
                &base,
                &bvid,
                Flag::Following,
                next,
                if next { "已关注" } else { "已取消关注" },
            );
        }
    });
}

pub(crate) fn add_toview(base: &App, bvid: &str) {
    if !base.ensure_login() {
        return;
    }
    let backend = base.provider();
    let toast = base.ui.toast.clone();
    let tui = base.tui.clone();
    let bvid = bvid.to_string();
    let future = async move { backend.toview_add(bvid).await };
    let _ = base.tui.spawn(future, move |_cx, result| match result {
        Ok(()) => notify_toast(&tui, &toast, "已添加到稍后再看"),
        Err(error) => notify_toast(&tui, &toast, &format!("添加失败：{error}")),
    });
}

pub(crate) fn add_comment(base: &App, aid: i64, text: String) {
    if !base.ensure_login() {
        return;
    }
    let backend = base.provider();
    let weak = base.weak();
    let future = async move { backend.add_comment(aid, text).await };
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
pub(crate) fn playback_tick(base: &App, aid: i64, cid: i64, playing: bool, position: Duration) {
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
        let backend = base.provider();
        let weak = base.weak();
        let future = async move { backend.report_history(aid, cid, seconds).await };
        let _ = base.tui.spawn(future, move |_cx, result| {
            if result.is_ok()
                && let Some(base) = weak.upgrade()
            {
                base.clear_history_cache();
            }
        });
    }
}
