//! Adding a selected video to the download queue.

use crate::App;
use crate::domain::model::Card;
use crate::domain::model::page::{Page, Screen};
use crate::domain::model::source::ContentId;
use crate::ui::toast::notify_toast;

pub(crate) fn add(app: &App, card: &Card) {
    if card.id.display().is_empty() {
        return;
    }
    let added = app.enqueue_download(card.clone());
    let toast = app.ui.toast();
    if !added {
        notify_toast(&app.tui, &toast, "该视频已在下载队列中");
        return;
    }
    notify_toast(&app.tui, &toast, "已加入下载队列");
    if app.page.borrow().screen() == Screen::List(Page::Download) {
        crate::app::load::load(app);
    }
}

/// Queue every card of the list currently on screen.
pub(crate) fn add_all(app: &App, cards: &[Card]) {
    let mut added = 0usize;
    for card in cards {
        if card.id.display().is_empty() {
            continue;
        }
        if app.enqueue_download(card.clone()) {
            added += 1;
        }
    }
    let toast = app.ui.toast();
    if added == 0 {
        let message = if cards.is_empty() {
            "当前列表没有可下载的视频"
        } else {
            "列表中的视频都已在下载队列中"
        };
        notify_toast(&app.tui, &toast, message);
        return;
    }
    notify_toast(&app.tui, &toast, &format!("已加入下载队列：{added} 个视频"));
    if app.page.borrow().screen() == Screen::List(Page::Download) {
        crate::app::load::load(app);
    }
}

/// Cancel a download: remove it from the queue and delete its partial file.
pub(crate) fn cancel(app: &App, id: &ContentId) {
    if !app.remove_download(id) {
        return;
    }
    let toast = app.ui.toast();
    notify_toast(&app.tui, &toast, "已取消下载");
    if app.page.borrow().screen() == Screen::List(Page::Download) {
        crate::app::load::load(app);
    }
}
