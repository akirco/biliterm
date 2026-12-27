//! Loading a list page: cache first, otherwise request it and present the
//! answer. An empty page past the first steps back one page.

use super::{load_inner, present, show_error, show_loading, spawn_answer};
use crate::App;
use crate::app::page::Generation;
use crate::model::Loaded;
use crate::model::page::{Page, PageRequest, Screen};
use opentui::prelude::*;
use std::rc::Rc;

pub(super) fn load(
    ctx: &App,
    force: bool,
    generation: Generation,
    screen: Screen,
    page_no: u32,
    keyword: String,
    tab: usize,
) {
    let Some(page) = screen.list() else {
        return;
    };
    if !ctx.capabilities().supports_page(page) {
        ctx.ui.layout.content.clear();
        ctx.ui
            .layout
            .content
            .add(&Text::new(&ctx.tui, "当前数据源不支持该页面").fg(ctx.tui.theme().muted));
        return;
    }
    let request = PageRequest {
        page,
        page_no,
        keyword,
        tab,
    };

    // A cached page is read back from disk, so switching the sidebar does not
    // fetch again and does not keep every visited page in memory.
    if !force && let Some(loaded) = ctx.cache.load_page(&request) {
        present(ctx, &Rc::new(loaded));
        return;
    }

    show_loading(ctx);

    let store_request = request;
    let fetch_backend = ctx.provider();
    let cache = ctx.cache.clone();
    let future = async move {
        let result = fetch_backend
            .page(page, page_no, store_request.keyword.clone(), tab)
            .await;
        // The write happens on the async thread, not on the UI thread.
        if let Ok(loaded) = &result {
            cache.store_page(&store_request, loaded);
        }
        result
    };
    spawn_answer(ctx, generation, future, move |done, result| {
        // A page-numbered list that comes back empty past the first page means
        // the user walked off the end. Step back one page instead of stranding
        // them on a blank screen. The recursion stops at page 1.
        if page_no > 1
            && matches!(page, Page::Popular | Page::Search | Page::Following)
            && matches!(&result, Ok(Loaded::Cards(cards)) if cards.is_empty())
        {
            done.page.borrow_mut().set_page_no(page_no - 1);
            load_inner(done, false);
            return;
        }
        match result {
            Ok(loaded) => present(done, &Rc::new(loaded)),
            Err(error) => show_error(done, &error.to_string()),
        }
    });
}
