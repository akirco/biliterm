use crate::App;
use crate::model::Card;
use crate::ui::components::{Tab, add_notice};
use crate::ui::layouts::results_view;
use crate::ui::pages::main_grid;
use crate::ui::state::Action;
use opentui::prelude::*;

pub(crate) fn render_history(ctx: &App, cards: &[Card], notice: Option<&str>) {
    let theme = ctx.tui.theme();
    let current = ctx.page.borrow().history_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(2);
    for (index, (name, width)) in [("历史", 4usize), ("稍后再看", 8)].into_iter().enumerate()
    {
        let tab = Tab::new(&ctx.tui, theme, name, index == current, width);
        tab.hover(theme);

        let page_state = ctx.page.clone();
        let actions = ctx.ui.actions.clone();
        tab.view.on_click(move |_cx, _event| {
            page_state.borrow_mut().history_tab = index;
            let _ = actions.send(Action::LoadPage);
        });
        tab_bar.add(&tab.view);
    }
    ctx.ui.layout.content.add(&tab_bar);

    let results = results_view(ctx);
    if let Some(note) = notice {
        add_notice(&ctx.tui, &results, theme, note);
    } else {
        main_grid(ctx, &results, cards);
    }
}
