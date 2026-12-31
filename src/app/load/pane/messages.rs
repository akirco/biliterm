//! The 消息 page's right pane: one conversation's messages.

use super::fetch;
use crate::App;
use crate::domain::model::page::{MessageTab, Page, Screen};
use opentui::prelude::View;

pub(super) fn load(app: &App, right: &View) {
    let thread = {
        let page_state = app.page.borrow();
        if page_state.screen() != Screen::List(Page::Messages)
            || page_state.message_tab() != MessageTab::Sessions
        {
            return;
        }
        let Some(thread) = page_state.message() else {
            return;
        };
        thread
    };
    let backend = app.provider();
    let thread_for_fill = thread.clone();
    let talker = thread.talker;
    fetch::thread(
        app,
        right,
        talker,
        false,
        async move { backend.messages(talker).await },
        move |ctx, target, result| {
            crate::ui::page::fill_thread(ctx, target, &thread_for_fill, result);
        },
    );
}
