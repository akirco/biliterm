//! Loading the video detail's background data and its comment list.
//!
//! A card carries the title, the author, and a cover, but not the cid, the
//! description, the counters, or the comments. The page draws the seed first;
//! this module fetches the rest, updates the controller state, caches the
//! complete detail, and asks the view to paint the patched panes in place.

use crate::App;
use crate::domain::model::Loaded;
use crate::domain::model::VideoDetail;
use crate::domain::model::page::Screen;
use crate::domain::model::source::ContentId;
use crate::domain::model::view::Flag;
use crate::infra::api::VideoPayload;
use crate::ui::detail::{fill_video_comments, fill_video_info, fill_video_related, paint_flag};
use opentui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// The player's clock and the cid cell, which only a seeded page needs.
type Seed = (Rc<Cell<u64>>, Rc<Cell<i64>>);

/// Start the background fetch for the video page that was just rendered from a
/// card seed.
pub(crate) fn spawn_current(app: &App) {
    let loaded = app.page.borrow().loaded();
    let Some(Loaded::Video(detail)) = loaded.as_deref() else {
        return;
    };
    let Some((info_col, comments_box)) = app.ui.video_panes() else {
        return;
    };
    let seed = Some(app.ui.video_seed());
    fetch_into(app, detail, info_col, comments_box, seed, true);
}

/// Fetch the extras of the video on screen again and patch the info pane and
/// the comment list in place. Called after an action changed the counters or
/// added a comment; it does nothing once another page is showing.
pub(crate) fn refresh(app: &App) {
    let Some((info_col, comments_box)) = app.ui.video_panes() else {
        return;
    };
    let loaded = app.page.borrow().loaded();
    let Some(Loaded::Video(detail)) = loaded.as_deref() else {
        return;
    };
    fetch_into(app, detail, info_col, comments_box, None, false);
}

/// Fetch the comments of the current detail again in the chosen order.
pub(crate) fn refresh_comments_current(app: &App, video: &ContentId, latest: bool) {
    let Some(comments_box) = app.ui.comments_box() else {
        return;
    };
    let backend = app.provider();
    let hover = app.ui.hover();
    let video_for_request = video.clone();
    let future = async move { backend.comments(video_for_request, latest).await };
    let _ = app.tui.spawn(future, move |cx, result| {
        fill_video_comments(
            &comments_box,
            cx.app(),
            result.as_deref().map_err(|error| error.to_string()),
            &hover,
        );
    });
}

/// The fetch behind both callers.
fn fetch_into(
    app: &App,
    info: &VideoDetail,
    info_col: View,
    comments_box: View,
    seed: Option<Seed>,
    rebuild_parts: bool,
) {
    let backend = app.provider();
    let base_detail = info.clone();
    let video = info.id.clone();
    let expected = video.clone();
    let latest = app.detail.borrow().comment_sort().is_latest();
    let page = app.page.clone();
    let detail_state = app.detail.clone();
    let app_for_done = app.clone();
    let hover = app.ui.hover();
    let future = async move { backend.video_extras(video, latest).await };
    let _ = app.tui.spawn(future, move |cx, result| {
        let app = cx.app();
        // The user may have left this video before the answer arrived.
        {
            let page = page.borrow();
            if page.screen() != Screen::Video || !detail_state.borrow().video_is(&expected) {
                return;
            }
        }
        let Ok(VideoPayload { extras, comments }) = result else {
            return;
        };
        let mut updated = base_detail;
        if let Some(extras) = extras {
            updated.cid = extras.cid;
            updated.desc = extras.desc;
            updated.danmaku = extras.danmaku;
            updated.like = extras.like;
            updated.coin = extras.coin;
            updated.favorite = extras.favorite;
            updated.share = extras.share;
            updated.parts = extras.parts;
            updated.pubdate = extras.pubdate;
            updated.ai_notice = extras.ai_notice;
            updated.related = extras.related;
            if let Some(following) = extras.following {
                let unknown = detail_state
                    .borrow_mut()
                    .observe_following(&expected, following);
                updated.following = following;
                if unknown {
                    paint_flag(
                        &app_for_done.ui,
                        app_for_done.tui.theme(),
                        Flag::Following,
                        following,
                    );
                }
            }
            if let Some((length, _)) = &seed
                && extras.duration > 0
            {
                updated.duration = extras.duration as u64;
                length.set(updated.duration);
            }
        }
        let comments = match comments {
            Ok(list) => {
                updated.comments = Arc::new(list);
                Ok(())
            }
            Err(error) => Err(error.to_string()),
        };
        if let Some((_, cid)) = &seed
            && updated.cid > 0
        {
            cid.set(updated.cid);
        }
        fill_video_info(&info_col, app, &updated, &hover, &app_for_done.ui.tooltip());
        fill_video_comments(
            &comments_box,
            app,
            match comments {
                Ok(()) => Ok(updated.comments.as_slice()),
                Err(error) => Err(error),
            },
            &hover,
        );
        if let Some(panel) = app_for_done.ui.related_panel() {
            let view = app_for_done.view_context();
            fill_video_related(&view, &panel, &updated.related, false);
        }
        let loaded = Rc::new(Loaded::Video(Box::new(updated)));
        page.borrow_mut().remember_loaded(loaded.clone());
        let detail = match loaded.as_ref() {
            Loaded::Video(detail) => detail.as_ref(),
            _ => unreachable!(),
        };
        app_for_done.store_video_detail(detail);
        if rebuild_parts && detail.parts.len() > 1 {
            crate::ui::page::render(&app_for_done.view_context(), &loaded);
        }
    });
}
