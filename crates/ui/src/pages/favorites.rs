use crate::components::add_notice;
use crate::context::ViewContext;
use biliterm_core::action::Action;
use biliterm_core::model::{Card, Folder};
use opentui::prelude::*;
use std::sync::Arc;

pub fn render_favorites(ctx: &ViewContext, folders: &[Folder]) {
    let theme = ctx.tui.theme();
    if folders.is_empty() {
        add_notice(&ctx.tui, &ctx.ui.layout.content, theme, "还没有创建收藏夹");
        return;
    }

    let (left, right) = crate::layouts::split_page(ctx, " 收藏夹 ", " 收藏内容 ");
    let wanted_id = ctx.page.favorite_media_id;
    let selected_index = wanted_id
        .and_then(|id| folders.iter().position(|folder| folder.media_id == id))
        .unwrap_or(0);
    let options: Vec<String> = folders
        .iter()
        .map(|folder| {
            format!(
                "{} ({})",
                crate::format::clip(&folder.title, 18),
                folder.count
            )
        })
        .collect();
    // The built-in select, like the followed-users list: it draws the rows and
    // reports a move through on_change.
    let list = Select::new(&ctx.tui)
        .options(options)
        .show_description(false)
        .show_indicator(false)
        .colors(theme.foreground, Color::TRANSPARENT)
        .selected_colors(theme.foreground, crate::style::hover_colors(theme).0)
        .grow(1.0)
        .select(selected_index);
    left.add(&list);
    *ctx.ui.slots.secondary.borrow_mut() = Some(list.clone());

    // The change handler only asks the controller to select the folder; the
    // controller records the choice and debounces the reload.
    let action_sender = ctx.action_sender.clone();
    let ids: Vec<i64> = folders.iter().map(|folder| folder.media_id).collect();
    list.on_change(move |_cx, index, _option| {
        if let Some(id) = ids.get(index) {
            let _ = action_sender.send(Action::SelectFolder(*id));
        }
    });

    right.add(&Text::new(&ctx.tui, "加载中…").fg(theme.muted));
}

/// Fill the right pane once the controller has fetched the folder contents.
pub fn fill_folder_items(ctx: &ViewContext, target: &View, result: Result<Vec<Arc<Card>>, String>) {
    super::fill_side_cards(ctx, target, String::new(), None, "收藏夹为空", result);
}
