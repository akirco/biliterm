use crate::App;
use crate::app::load::pane::{self, Cards, Pane};
use crate::model::page::{Page, Screen};
use crate::model::{Card, Folder};
use crate::ui::components::add_notice;
use opentui::prelude::*;

pub(crate) fn render_favorites(ctx: &App, folders: &[Folder]) {
    let theme = ctx.tui.theme();
    if folders.is_empty() {
        add_notice(&ctx.tui, &ctx.ui.layout.content, theme, "还没有创建收藏夹");
        return;
    }

    let (left, right) = crate::ui::layouts::split_page(ctx, " 收藏夹 ", " 收藏内容 ");
    let (wanted_id, page) = {
        let page_state = ctx.page.borrow();
        (
            page_state.favorite_media_id,
            page_state.favorite_page.max(1),
        )
    };
    let selected_index = wanted_id
        .and_then(|id| folders.iter().position(|folder| folder.media_id == id))
        .unwrap_or(0);
    let options: Vec<String> = folders
        .iter()
        .map(|folder| {
            format!(
                "{} ({})",
                crate::ui::format::clip(&folder.title, 18),
                folder.count
            )
        })
        .collect();
    // The built-in select, like the followed-users list: it draws the rows and
    // reports a move through `on_change`.
    let list = Select::new(&ctx.tui)
        .options(options)
        .show_description(false)
        .show_indicator(false)
        .colors(theme.foreground, Color::TRANSPARENT)
        .selected_colors(theme.foreground, crate::ui::style::hover_colors(theme).0)
        .grow(1.0)
        .select(selected_index);
    left.add(&list);
    *ctx.ui.lists.secondary.borrow_mut() = Some(list.clone());

    // The change handler records the selection and debounces the reload, so a
    // fast wheel scroll only fetches the folder it stops on.
    let page_state = ctx.page.clone();
    let actions = ctx.ui.actions.clone();
    let timer_slot = ctx.ui.lists.list_timer.clone();
    let weak = ctx.weak();
    let folders_for_list = folders.to_vec();
    list.on_change(move |cx, index, _option| {
        if let Some(folder) = folders_for_list.get(index) {
            {
                let mut page = page_state.borrow_mut();
                page.favorite_media_id = Some(folder.media_id);
                page.favorite_page = 1;
            }
            super::debounce_reload(
                cx,
                &timer_slot,
                Screen::List(Page::Favorites),
                &weak,
                &actions,
            );
        }
    });

    let first = folders[selected_index].clone();
    if wanted_id != Some(first.media_id) {
        ctx.page.borrow_mut().favorite_media_id = Some(first.media_id);
    }
    let pane = Pane::new(ctx, &right);
    load_folder_items(&pane, first.media_id, page);
}

fn load_folder_items(pane: &Pane, media_id: i64, page: u32) {
    let backend = pane.backend.clone();
    pane::cards(
        pane,
        &Cards::Folder { media_id, page },
        move |app, right| {
            // The folder name is already selected in the left list, so the
            // content pane does not repeat it.
            right.add(&Text::new(app, "加载中…").fg(app.theme().muted));
        },
        async move { backend.folder_items(media_id, page).await },
        fill_folder_items,
    );
}

fn fill_folder_items(pane: &Pane, result: Result<Vec<Card>, String>) {
    super::fill_side_cards(pane, String::new(), None, "收藏夹为空", result);
}
