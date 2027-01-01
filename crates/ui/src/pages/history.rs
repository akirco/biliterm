use crate::components::{Tab, add_notice};
use crate::context::ViewContext;
use crate::layouts::results_view;
use crate::pages::main_grid;
use biliterm_core::action::Action;
use biliterm_core::model::Card;
use biliterm_core::model::page::HistoryTab;
use opentui::prelude::*;
use std::sync::Arc;

pub fn render_history(ctx: &ViewContext, cards: &[Arc<Card>], notice: Option<&str>) {
    let theme = ctx.tui.theme();
    let current = ctx.page.history_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(2);
    for (tab, name, width) in [
        (HistoryTab::History, "历史", 4usize),
        (HistoryTab::WatchLater, "稍后再看", 8),
    ] {
        let view = Tab::new(&ctx.tui, theme, name, tab == current, width);
        view.hover(theme);

        let action_sender = ctx.action_sender.clone();
        view.view.on_click(move |_cx, _event| {
            let _ = action_sender.send(Action::SetHistoryTab(tab));
        });
        tab_bar.add(&view.view);
    }
    ctx.ui.layout.content.add(&tab_bar);

    let results = results_view(ctx);
    if let Some(note) = notice {
        add_notice(&ctx.tui, &results, theme, note);
    } else {
        main_grid(ctx, &results, cards);
    }
}
