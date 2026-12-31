//! Message-page actions.

use crate::App;
use crate::action::Action;
use crate::domain::model::page::{MessageTab, Page, PageRequest, PageTab};

/// Send a private message and reload the thread and session list afterwards.
/// The sent message is not in the cached log, so both entries are dropped.
pub(crate) fn send(app: &App, talker: i64, text: &str) {
    let backend = app.provider();
    let cache = app.cache.clone();
    let actions = app.ui.actions();
    let text = text.to_string();
    let future = async move { backend.send_message(talker, text).await };
    let _ = app.tui.spawn(future, move |_cx, result| {
        if result.is_ok() {
            cache.remove_thread(talker);
            cache.remove_page(&PageRequest {
                page: Page::Messages,
                page_no: 1,
                keyword: String::new(),
                tab: PageTab::Messages(MessageTab::Sessions),
            });
            let _ = actions.send(Action::LoadPage);
        }
    });
}
