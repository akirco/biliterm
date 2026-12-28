//! Loading a list page: cache first, otherwise request it and present the
//! answer. An empty page past the first steps back one page.

use super::{load_inner, present, spawn_answer};
use crate::App;
use crate::app::page::Generation;
use crate::model::Loaded;
use crate::model::page::{Page, PageRequest, Screen};
use crate::ui::{show_content_notice, show_error, show_loading};
use std::rc::Rc;

pub(super) fn load(
    app: &App,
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
    if !app.capabilities().supports_page(page) {
        show_content_notice(&app.tui, &app.ui, "当前数据源不支持该页面");
        return;
    }
    // The download page is local state, not a provider request.
    if page == Page::Download {
        let cards = app.downloads.borrow().cards();
        present(app, &Rc::new(Loaded::Cards(cards)));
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
    if !force && let Some(loaded) = app.cache.load_page(&request) {
        present(app, &Rc::new(loaded));
        return;
    }

    show_loading(&app.tui, &app.ui);

    let fetch_backend = app.provider();
    let cache = app.cache.clone();
    let future = async move {
        let result = fetch_backend
            .page(page, page_no, request.keyword.clone(), tab)
            .await;
        // The write happens on the async thread, not on the UI thread.
        if let Ok(loaded) = &result {
            cache.store_page(&request, loaded);
        }
        result
    };
    spawn_answer(app, generation, future, move |app, result| {
        // A page-numbered list that comes back empty past the first page means
        // the user walked off the end. Step back one page instead of stranding
        // them on a blank screen. The recursion stops at page 1.
        if page_no > 1
            && matches!(page, Page::Popular | Page::Search | Page::Following)
            && matches!(&result, Ok(Loaded::Cards(cards)) if cards.is_empty())
        {
            app.page.borrow_mut().set_page_no(page_no - 1);
            load_inner(app, false);
            return;
        }
        match result {
            Ok(loaded) => present(app, &Rc::new(loaded)),
            Err(error) => show_error(&app.tui, &app.ui, &error.to_string()),
        }
    });
}
