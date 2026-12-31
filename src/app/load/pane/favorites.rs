//! The 收藏 page's right pane: the selected folder's contents.

use super::fetch::{self, CardSource};
use crate::App;
use crate::domain::model::Loaded;
use crate::domain::model::page::{Page, Screen};
use opentui::prelude::View;

pub(super) fn load(app: &App, right: &View) {
    let (media_id, page) = {
        let page_state = app.page.borrow();
        if page_state.screen() != Screen::List(Page::Favorites) {
            return;
        }
        let Some(loaded) = page_state.loaded() else {
            return;
        };
        let Loaded::Favorites(folders) = loaded.as_ref() else {
            return;
        };
        let Some(media_id) = page_state.favorite_media_id() else {
            return;
        };
        if !folders.iter().any(|folder| folder.media_id == media_id) {
            return;
        }
        (media_id, page_state.favorite_page())
    };
    let backend = app.provider();
    let source = CardSource::Folder { media_id, page };
    fetch::cards(
        app,
        right,
        &source,
        async move { backend.folder_items(media_id, page).await },
        move |ctx, target, result| {
            crate::ui::page::fill_folder_items(ctx, target, result);
        },
    );
}
