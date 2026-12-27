//! Loading the video detail page: cache first, then seed the header from the
//! card and let the background extras fetch the rest.

use super::video_extras;
use crate::App;
use crate::model::Loaded;
use crate::model::VideoDetail;
use crate::model::view::DetailLoad;
use crate::ui::render_video_detail;
use opentui::prelude::*;
use std::rc::Rc;

pub(super) fn load(ctx: &App, force: bool) {
    ctx.ui.lists.active_grid.borrow_mut().take();
    ctx.ui.lists.secondary.borrow_mut().take();
    let seed = ctx.detail.borrow().seed.clone();
    if let Some(seed) = seed {
        // Opening the page stops its cache clock: the entry is touched
        // before it is read, so the time spent watching does not age it and
        // a reload in the middle of the video (the player opening, a tab
        // switch) still finds it. An entry that has already expired is
        // left alone, so a page opened much later fetches again.
        if !force {
            ctx.cache.touch_video(&seed.id);
        }
        // A cached detail for this video renders without a request.
        if !force && let Some(detail) = ctx.cache.load_video(&seed.id) {
            let loaded = Rc::new(Loaded::Video(Box::new(detail)));
            {
                let mut page_state = ctx.page.borrow_mut();
                page_state.last_loaded = Some(loaded.clone());
                page_state.last_loaded_page = None;
            }
            let detail = match loaded.as_ref() {
                Loaded::Video(detail) => detail.as_ref(),
                _ => unreachable!(),
            };
            // A cached entry without a cid is one whose info call failed
            // the last time: treat it as a seed and try again.
            let load = if detail.cid == 0 {
                DetailLoad::Seed
            } else {
                DetailLoad::Full
            };
            render_video_detail(&ctx.view_context(), detail, load);
            if load == DetailLoad::Seed {
                video_extras::spawn_current(ctx);
            }
            return;
        }
        let detail = VideoDetail::from_card(&seed);
        // A forced refresh drops the cached detail.
        if force {
            ctx.cache.remove_video(&seed.id);
        }
        let loaded = Rc::new(Loaded::Video(Box::new(detail)));
        {
            let mut page_state = ctx.page.borrow_mut();
            page_state.last_loaded = Some(loaded.clone());
            page_state.last_loaded_page = None;
        }
        let detail = match loaded.as_ref() {
            Loaded::Video(detail) => detail.as_ref(),
            _ => unreachable!(),
        };
        render_video_detail(&ctx.view_context(), detail, DetailLoad::Seed);
        video_extras::spawn_current(ctx);
        return;
    }
    ctx.ui
        .layout
        .content
        .add(&Text::new(&ctx.tui, "缺少视频数据").fg(ctx.tui.theme().muted));
}
