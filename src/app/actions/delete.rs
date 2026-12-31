//! Deleting the selected item from the pages that allow it: watch history,
//! watch later, favorites, and the local download list.
//!
//! The card is removed from the grid in place as soon as the server confirms
//! the deletion, so the page redraws locally instead of refetching the list
//! (and possibly seeing the deleted entry again while the server catches up).

use crate::App;
use crate::domain::model::page::{DownloadTab, HistoryTab, Page, PageRequest, PageTab, Screen};
use crate::domain::model::source::ContentId;
use crate::domain::model::{Card, Loaded};
use crate::ui::toast::notify_toast;
use std::rc::Rc;
use std::sync::Arc;

pub(crate) fn selected(app: &App) {
    let screen = app.page.borrow().screen();
    let Some(card) = app.ui.selected_card() else {
        return;
    };
    match screen {
        Screen::List(Page::History) => delete_history(app, card),
        Screen::List(Page::Favorites) => delete_favorite(app, card),
        Screen::List(Page::Download) => download(app, &card.id),
        _ => {}
    }
}

/// Drop `id` from the remembered card list, so a later repaint (theme switch,
/// layout change) does not bring the deleted card back.
fn remove_loaded_card(app: &App, id: &ContentId) {
    let Some(loaded) = app.page.borrow().loaded() else {
        return;
    };
    let Loaded::Cards(cards) = loaded.as_ref() else {
        return;
    };
    let kept: Vec<Arc<Card>> = cards
        .iter()
        .filter(|card| card.id != *id)
        .cloned()
        .collect();
    app.page
        .borrow_mut()
        .remember_loaded(Rc::new(Loaded::Cards(kept)));
}

fn delete_history(app: &App, card: Card) {
    if !app.ensure_login() {
        return;
    }
    let tab = app.page.borrow().history_tab();
    let provider = app.provider();
    let weak = app.weak();
    let toast = app.ui.toast();
    let id = card.id;
    let remove_id = id.clone();
    let future = async move {
        if tab == HistoryTab::WatchLater {
            provider.delete_toview(id).await
        } else {
            provider.delete_history(id).await
        }
    };
    let _ = app.tui.spawn(future, move |cx, result| match result {
        Ok(()) => {
            if let Some(app) = weak.upgrade() {
                app.clear_history_cache();
                app.ui.remove_card(&app.tui, &remove_id, "暂无内容");
                remove_loaded_card(&app, &remove_id);
                notify_toast(&app.tui, &toast, "已删除");
            }
        }
        Err(error) => notify_toast(cx.app(), &toast, &format!("删除失败：{error}")),
    });
}

fn delete_favorite(app: &App, card: Card) {
    if !app.ensure_login() {
        return;
    }
    let (media_id, folder_page, page_no) = {
        let page = app.page.borrow();
        (
            page.favorite_media_id(),
            page.favorite_page(),
            page.page_no(),
        )
    };
    let Some(media_id) = media_id else {
        return;
    };
    let provider = app.provider();
    let cache = app.cache.clone();
    let weak = app.weak();
    let toast = app.ui.toast();
    let id = card.id;
    let remove_id = id.clone();
    let future = async move { provider.delete_favorite(media_id, id).await };
    let _ = app.tui.spawn(future, move |cx, result| match result {
        Ok(()) => {
            if let Some(app) = weak.upgrade() {
                cache.remove_cards(&crate::infra::cache::Cache::folder_key(
                    media_id,
                    folder_page,
                ));
                cache.remove_page(&PageRequest {
                    page: Page::Favorites,
                    page_no,
                    keyword: String::new(),
                    tab: PageTab::None,
                });
                app.ui.remove_card(&app.tui, &remove_id, "收藏夹为空");
                notify_toast(&app.tui, &toast, "已删除");
            }
        }
        Err(error) => notify_toast(cx.app(), &toast, &format!("删除失败：{error}")),
    });
}

/// Delete one downloaded video: stop it if it is running, remove its file,
/// and drop its record from the queue.
pub(crate) fn download(app: &App, id: &ContentId) {
    let toast = app.ui.toast();
    let tab = app.page.borrow().download_tab();
    let was_active = app
        .downloads
        .borrow()
        .view()
        .active
        .iter()
        .any(|active| active.stream.id == *id);
    if !app.remove_download(id) {
        return;
    }
    notify_toast(&app.tui, &toast, "已删除下载");
    if app.page.borrow().screen() != Screen::List(Page::Download) {
        return;
    }
    // Removing an active item starts the next queued one, and an emptied tab
    // needs the centered empty notice, so both redraw the page. Other finished
    // cards leave in place, keeping the scroll position.
    let empty_tab = app.downloads.borrow().downloaded().is_empty();
    if tab == DownloadTab::Active || was_active || empty_tab {
        crate::app::load::load(app);
    } else {
        app.ui.remove_card(&app.tui, id, "还没有已下载的视频");
        remove_loaded_card(app, id);
    }
}
