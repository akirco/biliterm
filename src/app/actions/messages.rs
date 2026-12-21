//! Message-page actions.

use crate::App;
use crate::model::page::{Page, PageRequest};
use crate::ui::state::Action;

/// Send a private message and reload the thread and session list afterwards.
/// The sent message is not in the cached log, so both entries are dropped.
pub(crate) fn send(base: &App, talker: i64, text: &str) {
    let backend = base.provider();
    let cache = base.cache.clone();
    let source = base.providers.source();
    let actions = base.ui.actions.clone();
    let text = text.to_string();
    let future = async move { backend.send_message(talker, text).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_ok() {
            cache.remove_thread(talker);
            cache.remove_page(&PageRequest {
                source,
                page: Page::Messages,
                page_no: 1,
                keyword: String::new(),
                tab: 0,
            });
            let _ = actions.send(Action::LoadPage);
        }
    });
}
