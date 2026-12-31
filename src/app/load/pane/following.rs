//! The 关注 page's right pane: the selected user's uploads.

use super::fetch::{self, CardSource};
use crate::App;
use crate::domain::model::Loaded;
use crate::domain::model::page::{Page, Screen};
use opentui::prelude::View;

pub(super) fn load(app: &App, right: &View) {
    let (mid, name, sign, page) = {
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
        let Some(mid) = page_state.following_mid() else {
            return;
        };
        let Some(user) = users.iter().find(|user| user.mid == mid) else {
            return;
        };
        (
            mid,
            user.name.clone(),
            user.sign.clone(),
            page_state.following_page(),
        )
    };
    let backend = app.provider();
    let source = CardSource::User {
        mid: mid.clone(),
        page,
    };
    let mid_for_request = mid.clone();
    fetch::cards(
        app,
        right,
        &source,
        async move { backend.user_videos(mid_for_request, page).await },
        move |ctx, target, result| {
            crate::ui::page::fill_user_videos(ctx, target, &mid, &name, &sign, result);
        },
    );
}
