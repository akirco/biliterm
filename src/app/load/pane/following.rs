//! The 关注 page's right pane: the selected user's uploads.

use super::fetch::{self, CardSource};
use crate::App;
use crate::model::Loaded;
use crate::model::page::{Page, Screen};
use opentui::prelude::View;

pub(super) fn load(app: &App, right: &View) {
    let (author, name, sign, page) = {
        let page_state = app.page.borrow();
        if page_state.screen() != Screen::List(Page::Following) {
            return;
        }
        let Some(loaded) = page_state.loaded() else {
            return;
        };
        let Loaded::Following(users, _) = loaded.as_ref() else {
            return;
        };
        let Some(author) = page_state.following_author() else {
            return;
        };
        let Some(user) = users.iter().find(|user| user.author_id == author) else {
            return;
        };
        (
            author,
            user.name.clone(),
            user.sign.clone(),
            page_state.following_page(),
        )
    };
    let backend = app.provider();
    let source = CardSource::User {
        author_id: author.clone(),
        page,
    };
    let author_for_request = author.clone();
    fetch::cards(
        app,
        right,
        &source,
        async move { backend.user_videos(author_for_request, page).await },
        move |ctx, target, result| {
            crate::ui::page::fill_user_videos(ctx, target, &author, &name, &sign, result);
        },
    );
}
