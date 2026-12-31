//! Loading the video detail page: cache first, then seed the header from the
//! card and let the background extras fetch the rest.

use super::video_extras;
use crate::App;
use crate::domain::model::Loaded;
use crate::domain::model::VideoDetail;
use crate::ui::detail::render_video_detail;
use std::rc::Rc;

pub(super) fn load(app: &App, force: bool) {
    app.ui.begin_screen(&app.tui);
    let seed = app.detail.borrow().seed();
    if let Some(seed) = seed {
        // Opening the page stops its cache clock: the entry is touched
        // before it is read, so the time spent watching does not age it and
        // a reload in the middle of the video (the player opening, a tab
        // switch) still finds it. An entry that has already expired is
        // left alone, so a page opened much later fetches again.
        if !force {
            app.cache.touch_video(&seed.id);
        }
        // A cached detail for this video renders without a request.
        if !force && let Some(detail) = app.cache.load_video(&seed.id) {
            let loaded = Rc::new(Loaded::Video(Box::new(detail)));
            app.page.borrow_mut().remember_loaded(loaded.clone());
            let detail = match loaded.as_ref() {
                Loaded::Video(detail) => detail.as_ref(),
                _ => unreachable!(),
            };
            // A cached entry without a cid is one whose info call failed
            // the last time: treat it as a seed and try again.
            render_video_detail(&app.view_context(), detail);
            if detail.cid == 0 {
                video_extras::spawn_current(app);
            }
            return;
        }
        let detail = VideoDetail::from_card(&seed);
        // A forced refresh drops the cached detail.
        if force {
            app.cache.remove_video(&seed.id);
        }
        let loaded = Rc::new(Loaded::Video(Box::new(detail)));
        app.page.borrow_mut().remember_loaded(loaded.clone());
        let detail = match loaded.as_ref() {
            Loaded::Video(detail) => detail.as_ref(),
            _ => unreachable!(),
        };
        render_video_detail(&app.view_context(), detail);
        video_extras::spawn_current(app);
        return;
    }
    crate::ui::page::show_content_notice(&app.tui, &app.ui, "缺少视频数据");
}
