//! The 我的 page: the signed-in profile with its 设置 tab.

use super::profile_body;
use crate::model::Profile;
use crate::ui::components::Tab;
use crate::ui::context::ViewContext;
use crate::ui::state::Action;
use opentui::prelude::*;

pub(crate) fn render_profile(ctx: &ViewContext, profile: &Profile) {
    let theme = ctx.tui.theme();
    let current = ctx.page.mine_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(3);
    for (index, (name, cells)) in [("我的", 4usize), ("设置", 4)].into_iter().enumerate() {
        let tab = Tab::new(&ctx.tui, theme, name, index == current, cells);
        tab.hover(theme);
        let actions = ctx.actions.clone();
        tab.view.on_click(move |_cx, _event| {
            let _ = actions.send(Action::SetMineTab(index));
        });
        tab_bar.add(&tab.view);
    }
    ctx.ui.layout.content.add(&tab_bar);

    if current == 1 {
        super::settings::render_settings(ctx);
        return;
    }

    profile_body(ctx, profile, theme, " 我的 ");
}
