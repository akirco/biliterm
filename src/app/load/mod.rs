//! Loading the current screen: cache first, fetch otherwise, then draw.
//!
//! It reads the screen and page number from the app state, serves the cached
//! page when it is fresh, and otherwise asks the provider and draws the answer.
//! The page generation drops an answer for a screen the user already left.

pub(crate) mod pane;
pub(crate) mod video_extras;

use crate::App;
use crate::app::page::Generation;
use crate::model::page::{Page, PageRequest, Screen};
use crate::model::view::DetailLoad;
use crate::model::{Loaded, VideoDetail};
use crate::ui::pages::render;
use crate::ui::render_video_detail;
use opentui::prelude::*;
use std::future::Future;
use std::rc::Rc;

/// Spawn an answer on the UI thread and hand it to \`done\` only when it still
/// belongs to the screen generation that asked for it.
pub(super) fn spawn_answer<T, E, Fut, F>(ctx: &App, generation: Generation, future: Fut, done: F)
where
    T: Send + 'static,
    E: Send + 'static,
    Fut: Future<Output = Result<T, E>> + Send + 'static,
    F: FnOnce(&App, Result<T, E>) + 'static,
{
    let done_app = ctx.weak();
    let _ = ctx.tui.spawn(future, move |_cx, result| {
        let Some(app) = done_app.upgrade() else {
            return;
        };
        if !app.page.borrow().generation.is_current(generation) {
            return;
        }
        done(&app, result);
    });
}

/// Record the selection a freshly loaded list page implies, so the snapshot
/// handed to the view already names a selected user, folder, or conversation.
fn normalize_selection(ctx: &App, loaded: &Loaded) {
    match loaded {
        Loaded::Following(users, _) if !users.is_empty() => {
            let mut page = ctx.page.borrow_mut();
            let missing = page
                .following_mid
                .as_ref()
                .is_none_or(|mid| !users.iter().any(|user| &user.mid == mid.as_ref()));
            if missing {
                page.following_mid = Some(Rc::new(users[0].mid.clone()));
            }
        }
        Loaded::Favorites(folders) if !folders.is_empty() => {
            let mut page = ctx.page.borrow_mut();
            let missing = page
                .favorite_media_id
                .is_none_or(|id| !folders.iter().any(|folder| folder.media_id == id));
            if missing {
                page.favorite_media_id = Some(folders[0].media_id);
            }
        }
        Loaded::Messages(threads) if !threads.is_empty() => {
            let mut page = ctx.page.borrow_mut();
            if page.message.is_none() {
                page.message = Some(Rc::new(crate::model::Thread::of(&threads[0])));
            }
        }
        _ => {}
    }
}

/// Debounce a side-list selection: a fast wheel scroll crosses many rows, so
/// only the row it stops on triggers a page load.
pub(crate) fn debounce_reload(app: &App, screen: Screen) {
    let timer_slot = app.ui.lists.list_timer.clone();
    if let Some(timer) = timer_slot.borrow_mut().take() {
        app.tui.cancel_timer(timer);
    }
    let weak = app.weak();
    let slot = timer_slot.clone();
    let timer = app
        .tui
        .set_timeout(std::time::Duration::from_millis(150), move |_cx| {
            slot.borrow_mut().take();
            if let Some(base) = weak.upgrade() {
                let same_screen = base.page.borrow().screen == screen;
                if same_screen {
                    load(&base);
                }
            }
        });
    *timer_slot.borrow_mut() = Some(timer);
}

/// Record the selection a freshly loaded list page implies, normalize the selection,
/// and draw it with a fresh read-only view context.
pub(crate) fn present(ctx: &App, loaded: &Rc<Loaded>) {
    normalize_selection(ctx, loaded);
    let screen = ctx.page.borrow().screen;
    {
        let mut page = ctx.page.borrow_mut();
        page.last_loaded = Some(loaded.clone());
        page.last_loaded_page = screen.list();
    }
    let seed_video = matches!(loaded.as_ref(), Loaded::Video(detail) if detail.cid == 0);
    let view = ctx.view_context();
    render(&view, loaded);
    load_side_pane(ctx);
    if seed_video {
        video_extras::spawn_current(ctx);
    }
}

/// Load the right pane of a split page after the page itself has been drawn.
fn load_side_pane(app: &App) {
    let Some(right) = app
        .ui
        .lists
        .split_panels
        .borrow()
        .as_ref()
        .map(|(_, right)| right.clone())
    else {
        return;
    };
    let screen = app.page.borrow().screen;
    match screen {
        Screen::List(Page::Following) => {
            let (mid, name, sign, page) = {
                let page_state = app.page.borrow();
                let Some(Loaded::Following(users, _)) = page_state.last_loaded.as_deref() else {
                    return;
                };
                let Some(mid) = page_state.following_mid.clone() else {
                    return;
                };
                let Some(user) = users.iter().find(|user| user.mid == *mid) else {
                    return;
                };
                (
                    user.mid.clone(),
                    user.name.clone(),
                    user.sign.clone(),
                    page_state.following_page.max(1),
                )
            };
            let backend = app.provider();
            let source = pane::Cards::User {
                mid: mid.clone(),
                page,
            };
            let mid_for_request = mid.clone();
            pane::cards(
                app,
                &right,
                &source,
                async move { backend.user_videos(mid_for_request, page).await },
                move |ctx, target, result| {
                    crate::ui::pages::following::fill_user_videos(
                        ctx, target, &mid, &name, &sign, result,
                    );
                },
            );
        }
        Screen::List(Page::Favorites) => {
            let (media_id, page) = {
                let page_state = app.page.borrow();
                let Some(Loaded::Favorites(folders)) = page_state.last_loaded.as_deref() else {
                    return;
                };
                let Some(media_id) = page_state.favorite_media_id else {
                    return;
                };
                if !folders.iter().any(|folder| folder.media_id == media_id) {
                    return;
                }
                (media_id, page_state.favorite_page.max(1))
            };
            let backend = app.provider();
            let source = pane::Cards::Folder { media_id, page };
            pane::cards(
                app,
                &right,
                &source,
                async move { backend.folder_items(media_id, page).await },
                move |ctx, target, result| {
                    crate::ui::pages::favorites::fill_folder_items(ctx, target, result);
                },
            );
        }
        Screen::List(Page::Messages) => {
            let thread = {
                let page_state = app.page.borrow();
                if page_state.message_tab != 0 {
                    return;
                }
                let Some(thread) = page_state.message.clone() else {
                    return;
                };
                thread
            };
            let backend = app.provider();
            let fill_thread = thread.clone();
            let talker = thread.talker;
            pane::thread(
                app,
                &right,
                talker,
                false,
                async move { backend.messages(talker).await },
                move |ctx, target, result| {
                    crate::ui::pages::messages::fill_thread(ctx, target, &fill_thread, result);
                },
            );
        }
        _ => {}
    }
}

/// Show the loading placeholder in the content pane.
fn show_loading(ctx: &App) {
    ctx.ui
        .layout
        .content
        .add(&Text::new(&ctx.tui, "加载中…").fg(ctx.tui.theme().muted));
}

/// Show a load failure in the content pane.
fn show_error(ctx: &App, error: &str) {
    ctx.ui.layout.content.clear();
    ctx.ui
        .layout
        .content
        .add(&Text::new(&ctx.tui, format!("加载失败：{error}")).fg(ctx.tui.theme().error));
}

/// Render a page: serve it from the cache when it is there, otherwise fetch it
/// and draw it when the answer arrives.
pub(crate) fn load(ctx: &App) {
    load_inner(ctx, false);
}

/// Fetch the page again, ignoring the cache.
pub(crate) fn refetch(ctx: &App) {
    load_inner(ctx, true);
}

fn load_inner(ctx: &App, force: bool) {
    let (screen, page_no, keyword, tab) = {
        let page_state = ctx.page.borrow();
        let tab = match page_state.screen {
            Screen::List(Page::Messages) => page_state.message_tab,
            _ => page_state.history_tab,
        };
        (
            page_state.screen,
            page_state.page_no,
            page_state.keyword.to_string(),
            tab,
        )
    };
    let generation = ctx.page.borrow_mut().generation.next();

    ctx.ui.layout.content.clear();
    if screen == Screen::Video {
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
        return;
    }

    if screen == Screen::User {
        let Some(mid) = ctx.page.borrow().user_mid.clone() else {
            return;
        };
        // A cached homepage for this user renders without a request.
        if !force && let Some(loaded) = ctx.cache.load_homepage(&mid) {
            present(ctx, &Rc::new(loaded));
            return;
        }

        show_loading(ctx);

        let backend = ctx.provider();
        let cache = ctx.cache.clone();
        let author_for_request = mid.clone();
        let author_for_cache = mid;
        let future = async move {
            let result = backend.user(author_for_request).await;
            // The write happens on the async thread, not on the UI thread.
            if let Ok(loaded @ Loaded::Profile(_)) = &result {
                cache.store_homepage(&author_for_cache, loaded);
            }
            result
        };
        spawn_answer(ctx, generation, future, |done, result| match result {
            Ok(loaded) => present(done, &Rc::new(loaded)),
            Err(error) => show_error(done, &error.to_string()),
        });
        return;
    }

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
            done.page.borrow_mut().page_no = page_no - 1;
            load_inner(done, false);
            return;
        }
        match result {
            Ok(loaded) => present(done, &Rc::new(loaded)),
            Err(error) => show_error(done, &error.to_string()),
        }
    });
}
