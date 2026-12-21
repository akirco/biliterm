//! The background fetch behind a video page.
//!
//! A card carries the title, the author, and a cover, but not the cid, the
//! description, the counters, or the comments. The page draws the seed first
//! and asks for the rest here. An action that changes the counters or adds a
//! comment asks again, so the info pane and the comment list stay current
//! without rebuilding the page.

use super::DetailCtx;
use super::tabs::{fill_video_comments, fill_video_info};
use crate::App;
use crate::api::fetch_video_extras;
use crate::model::Loaded;
use crate::model::VideoDetail;
use crate::model::page::Screen;

use opentui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// The player's clock and the cid cell, which only a seeded page needs.
type Seed = (Rc<Cell<u64>>, Rc<Cell<i64>>);

/// Fetch what the card did not carry and write it into the page.
///
/// `length` is the player's clock, which the progress bar reads: the real
/// duration replaces the seed's as soon as it arrives.
pub(super) fn spawn(ctx: &DetailCtx, info_col: &View, comments_box: &View, length: &Rc<Cell<u64>>) {
    fetch_into(
        &ctx.base,
        &ctx.info,
        info_col.clone(),
        comments_box.clone(),
        Some((length.clone(), ctx.cid.clone())),
        true,
    );
}

/// Fetch the extras of the video on screen again and patch the info pane and
/// the comment list in place. Called after an action changed the counters or
/// added a comment; it does nothing once another page is showing.
pub(super) fn refresh(ctx: &App) {
    let info_col = ctx.ui.detail.info_col.borrow().clone();
    let comments_box = ctx.ui.detail.comments_box.borrow().clone();
    let (Some(info_col), Some(comments_box)) = (info_col, comments_box) else {
        return;
    };
    let Some(Loaded::Video(detail)) = ctx.page.borrow().last_loaded.clone() else {
        return;
    };
    fetch_into(ctx, &detail, info_col, comments_box, None, false);
}

/// The fetch behind both callers.
///
/// `seed` carries the player's clock and the cid cell, which only a seeded
/// page needs; `rebuild_parts` lets that page draw itself again when the video
/// turns out to have several parts. A refresh keeps both as they are.
fn fetch_into(
    ctx: &App,
    info: &VideoDetail,
    info_col: View,
    comments_box: View,
    seed: Option<Seed>,
    rebuild_parts: bool,
) {
    let client = ctx.client.clone();
    let base = info.clone();
    let bvid = info.bvid.clone();
    // A separate copy for the callback's "is this still the open video?" check.
    let expected = bvid.clone();
    let aid = info.aid;
    let latest = ctx.detail.borrow().comment_sort.is_latest();
    let page = ctx.page.clone();
    let detail_state = ctx.detail.clone();
    let app_ctx = ctx.clone();
    let hover = ctx.ui.hover.clone();
    let future = async move { fetch_video_extras(&client, &bvid, aid, latest).await };
    let _ = ctx.tui.spawn(future, move |cx, result| {
        let app = cx.app();
        // The user may have left this video before the answer arrived. In that
        // case the widgets belong to a page that is gone, and remembering the
        // detail would put a video payload behind a list screen.
        {
            let page = page.borrow();
            if page.screen != Screen::Video
                || detail_state.borrow().bvid.as_deref() != Some(expected.as_str())
            {
                return;
            }
        }
        let (extras, comments) = result;
        let mut updated = base.clone();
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
                // The server's answer fills the state the page does not know
                // yet; a click the user already made wins over it.
                let unknown = {
                    let mut state = detail_state.borrow_mut();
                    let entry = state.actions.entry(expected.clone()).or_default();
                    let unknown = entry.following.is_none();
                    if unknown {
                        entry.following = Some(following);
                    }
                    unknown
                };
                updated.following = following;
                // The top bar was drawn before the relation arrived, so repaint
                // its button in place: a full render would also reset the
                // scroll positions of the info and comment panes.
                if unknown {
                    super::actions::paint_flag(
                        &app_ctx,
                        super::actions::Flag::Following,
                        following,
                    );
                }
            }
            if let Some((length, _)) = &seed
                && extras.duration > 0
            {
                updated.duration = extras.duration as u64;
                // The bar is drawn by the timer, which reads this.
                length.set(updated.duration);
            }
        }
        // Keep the comments with the detail, so a cached re-visit still shows
        // them instead of an empty list.
        if let Ok(list) = &comments {
            updated.comments = list.clone();
        }
        if let Some((_, cid)) = &seed
            && updated.cid > 0
        {
            cid.set(updated.cid);
        }
        fill_video_info(&info_col, app, &updated, &hover);
        fill_video_comments(&comments_box, app, comments, &hover);
        // The page's remembered answer is the complete one now, so a
        // re-render (a theme change) draws it instead of the card seed.
        page.borrow_mut().last_loaded = Some(Loaded::Video(Box::new(updated.clone())));
        // The fresh detail is written to disk, so coming back to this video
        // does not fetch it again before the TTL runs out.
        app_ctx.cache.store_video(&updated);
        // The part picker is built with the page, so a video that turned out
        // to have several parts is drawn again; the state and the open player
        // are kept, so nothing restarts.
        if rebuild_parts && updated.parts.len() > 1 {
            crate::ui::pages::render(&app_ctx, Loaded::Video(Box::new(updated)));
        }
    });
}
