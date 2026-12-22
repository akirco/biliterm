//! Loading the video detail's background data and its comment list.
//!
//! A card carries the title, the author, and a cover, but not the cid, the
//! description, the counters, or the comments. The page draws the seed first;
//! this module fetches the rest, updates the controller state, caches the
//! complete detail, and asks the view to paint the patched panes in place.

use crate::App;
use crate::api::VideoPayload;
use crate::model::Loaded;
use crate::model::VideoDetail;
use crate::model::page::Screen;
use crate::model::provider::ContentId;
use crate::model::view::Flag;
use crate::ui::video::{fill_video_comments, fill_video_info, paint_flag};
use opentui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// The player's clock and the cid cell, which only a seeded page needs.
type Seed = (Rc<Cell<u64>>, Rc<Cell<i64>>);

/// Start the background fetch for the video page that was just rendered from a
/// card seed.
pub(crate) fn spawn_current(app: &App) {
    let loaded = app.page.borrow().last_loaded.clone();
    let Some(Loaded::Video(detail)) = loaded.as_deref() else {
        return;
    };
    let info_col = app.ui.detail.content.info_col.borrow().clone();
    let comments_box = app.ui.detail.content.comments_box.borrow().clone();
    let (Some(info_col), Some(comments_box)) = (info_col, comments_box) else {
        return;
    };
    let seed = Some((
        app.ui.detail.player.known_length.clone(),
        app.ui.detail.player.cid.clone(),
    ));
    fetch_into(app, detail, info_col, comments_box, seed, true);
}

/// Fetch the extras of the video on screen again and patch the info pane and
/// the comment list in place. Called after an action changed the counters or
/// added a comment; it does nothing once another page is showing.
pub(crate) fn refresh(ctx: &App) {
    let info_col = ctx.ui.detail.content.info_col.borrow().clone();
    let comments_box = ctx.ui.detail.content.comments_box.borrow().clone();
    let (Some(info_col), Some(comments_box)) = (info_col, comments_box) else {
        return;
    };
    let loaded = ctx.page.borrow().last_loaded.clone();
    let Some(Loaded::Video(detail)) = loaded.as_deref() else {
        return;
    };
    fetch_into(ctx, detail, info_col, comments_box, None, false);
}

/// Fetch the comments of the current detail again in the chosen order.
pub(crate) fn refresh_comments_current(base: &App, video: &ContentId, latest: bool) {
    let Some(comments_box) = base.ui.detail.content.comments_box.borrow().clone() else {
        return;
    };
    let backend = base.provider();
    let hover = base.ui.hover.clone();
    let video_for_request = video.clone();
    let future = async move { backend.comments(video_for_request, latest).await };
    let _ = base.tui.spawn(future, move |cx, result| {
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
    ctx: &App,
    info: &VideoDetail,
    info_col: View,
    comments_box: View,
    seed: Option<Seed>,
    rebuild_parts: bool,
) {
    let backend = ctx.provider();
    let base = info.clone();
    let video = info.id.clone();
    let expected = video.clone();
    let latest = ctx.detail.borrow().comment_sort.is_latest();
    let page = ctx.page.clone();
    let detail_state = ctx.detail.clone();
    let app_ctx = ctx.clone();
    let hover = ctx.ui.hover.clone();
    let future = async move { backend.video_extras(video, latest).await };
    let _ = ctx.tui.spawn(future, move |cx, result| {
        let app = cx.app();
        // The user may have left this video before the answer arrived.
        {
            let page = page.borrow();
            if page.screen != Screen::Video
                || detail_state.borrow().video.as_ref() != Some(&expected)
            {
                return;
            }
        }
        let Ok(VideoPayload { extras, comments }) = result else {
            return;
        };
        let mut updated = base;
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
            if let Some(following) = extras.following {
                let unknown = {
                    let mut state = detail_state.borrow_mut();
                    let actions = Rc::make_mut(&mut state.actions);
                    let entry = actions.entry(expected.clone()).or_default();
                    let unknown = entry.following.is_none();
                    if unknown {
                        entry.following = Some(following);
                    }
                    unknown
                };
                updated.following = following;
                if unknown {
                    paint_flag(&app_ctx.ui, app_ctx.tui.theme(), Flag::Following, following);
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
        fill_video_info(&info_col, app, &updated, &hover);
        fill_video_comments(
            &comments_box,
            app,
            match comments {
                Ok(()) => Ok(updated.comments.as_slice()),
                Err(error) => Err(error),
            },
            &hover,
        );
        let loaded = Rc::new(Loaded::Video(Box::new(updated)));
        page.borrow_mut().last_loaded = Some(loaded.clone());
        let detail = match loaded.as_ref() {
            Loaded::Video(detail) => detail.as_ref(),
            _ => unreachable!(),
        };
        app_ctx.store_video_detail(detail);
        if rebuild_parts && detail.parts.len() > 1 {
            crate::ui::pages::render(&app_ctx.view_context(), &loaded);
        }
    });
}
