//! Loading the current screen: cache first, fetch otherwise, then draw.
//!
//! It reads the screen and page number from the app state, serves the cached
//! page when it is fresh, and otherwise asks the backend and draws the answer.
//! The page generation drops an answer for a screen the user already left.

use crate::App;
use crate::app::detail::DetailLoad;
use crate::cache::{self, CachedPage};
use crate::model::page::{Page, Screen};
use crate::model::{Loaded, VideoDetail};
use crate::ui::pages::render;
use crate::ui::render_video_detail;
use opentui::prelude::*;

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
            page_state.keyword.clone(),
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
            let key = cache::video_key(&seed.bvid);
            // Opening the page stops its cache clock: the entry is touched
            // before it is read, so the time spent watching does not age it and
            // a reload in the middle of the video (the player opening, a tab
            // switch) still finds it. An entry that has already expired is
            // left alone, so a page opened much later fetches again.
            if !force {
                cache::touch_video(&seed.bvid);
            }
            // A cached detail for this video renders without a request.
            if !force
                && let Some(entry) = cache::load(&key)
                && let Loaded::Video(detail) = &entry.loaded
                && detail.bvid == seed.bvid
            {
                let detail = (**detail).clone();
                {
                    let mut page_state = ctx.page.borrow_mut();
                    page_state.last_loaded = Some(Loaded::Video(Box::new(detail.clone())));
                    page_state.last_loaded_page = None;
                }
                // A cached entry without a cid is one whose info call failed
                // the last time: treat it as a seed and try again.
                let load = if detail.cid == 0 {
                    DetailLoad::Seed
                } else {
                    DetailLoad::Full
                };
                render_video_detail(ctx, &detail, load);
                return;
            }
            let detail = VideoDetail::from_card(&seed);
            {
                let mut page_state = ctx.page.borrow_mut();
                // A forced refresh drops the cached detail.
                if force {
                    cache::remove(&key);
                }
                page_state.last_loaded = Some(Loaded::Video(Box::new(detail.clone())));
                page_state.last_loaded_page = None;
            }
            render_video_detail(ctx, &detail, DetailLoad::Seed);
            return;
        }
        ctx.ui
            .layout
            .content
            .add(&Text::new(&ctx.tui, "缺少视频数据").fg(ctx.tui.theme().muted));
        return;
    }

    if screen == Screen::User {
        let Some(mid) = ctx.page.borrow().user_mid else {
            return;
        };
        let key = cache::homepage_key(mid);
        // A cached homepage for this user renders without a request.
        if !force
            && let Some(entry) = cache::load(&key)
            && let Loaded::Profile(profile) = &entry.loaded
            && profile.uid == mid
        {
            {
                let mut page_state = ctx.page.borrow_mut();
                page_state.last_loaded = Some(entry.loaded.clone());
                page_state.last_loaded_page = None;
            }
            render(ctx, entry.loaded);
            return;
        }

        ctx.ui
            .layout
            .content
            .add(&Text::new(&ctx.tui, "加载中…").fg(ctx.tui.theme().muted));

        let backend = ctx.backend.clone();
        let store_key = key;
        let future = async move {
            let result = backend.user(mid).await;
            // The write happens on the async thread, not on the UI thread.
            if let Ok(loaded @ Loaded::Profile(_)) = &result {
                cache::store(
                    &store_key,
                    &CachedPage {
                        loaded: loaded.clone(),
                        at: cache::now(),
                        page_no: 1,
                        keyword: String::new(),
                        tab: 0,
                    },
                );
            }
            result
        };
        let done = ctx.weak();
        let _ = ctx.tui.spawn(future, move |_cx, result| {
            let Some(done) = done.upgrade() else {
                return;
            };
            if !done.page.borrow().generation.is_current(generation) {
                return;
            }
            match result {
                Ok(loaded) => render(&done, loaded),
                Err(error) => {
                    done.ui.layout.content.clear();
                    done.ui.layout.content.add(
                        &Text::new(&done.tui, format!("加载失败：{error}"))
                            .fg(done.tui.theme().error),
                    );
                }
            }
        });
        return;
    }

    let Some(page) = screen.list() else {
        return;
    };
    let key = cache::key_for(page, page_no, &keyword, tab);

    // A cached page is read back from disk, so switching the sidebar does not
    // fetch again and does not keep every visited page in memory.
    if !force
        && let Some(entry) = cache::load(&key)
        && entry.page_no == page_no
        && entry.keyword == keyword
        && entry.tab == tab
    {
        {
            let mut page_state = ctx.page.borrow_mut();
            page_state.last_loaded = Some(entry.loaded.clone());
            page_state.last_loaded_page = Some(page);
        }
        render(ctx, entry.loaded);
        return;
    }

    ctx.ui
        .layout
        .content
        .add(&Text::new(&ctx.tui, "加载中…").fg(ctx.tui.theme().muted));

    let keyword_for_fetch = keyword;
    let store_key = key;
    let fetch_backend = ctx.backend.clone();
    let future = async move {
        let result = fetch_backend
            .page(page, page_no, keyword_for_fetch.clone(), tab)
            .await;
        // The write happens on the async thread, not on the UI thread.
        if let Ok(loaded) = &result {
            cache::store(
                &store_key,
                &CachedPage {
                    loaded: loaded.clone(),
                    at: cache::now(),
                    page_no,
                    keyword: keyword_for_fetch,
                    tab,
                },
            );
        }
        result
    };
    let done = ctx.weak();
    let _ = ctx.tui.spawn(future, move |_cx, result| {
        let Some(done) = done.upgrade() else {
            return;
        };
        if !done.page.borrow().generation.is_current(generation) {
            return;
        }
        // A page-numbered list that comes back empty past the first page means
        // the user walked off the end. Step back one page instead of stranding
        // them on a blank screen. The recursion stops at page 1.
        if page_no > 1
            && matches!(page, Page::Popular | Page::Search | Page::Following)
            && matches!(&result, Ok(Loaded::Cards(cards)) if cards.is_empty())
        {
            done.page.borrow_mut().page_no = page_no - 1;
            load_inner(&done, false);
            return;
        }
        match result {
            Ok(loaded) => render(&done, loaded),
            Err(error) => {
                done.ui.layout.content.clear();
                done.ui.layout.content.add(
                    &Text::new(&done.tui, format!("加载失败：{error}")).fg(done.tui.theme().error),
                );
            }
        }
    });
}
