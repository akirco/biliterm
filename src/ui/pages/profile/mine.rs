//! The 我的 page: the signed-in profile with its 设置 tab.

use super::profile_body;
use crate::action::Action;
use crate::domain::model::Profile;
use crate::domain::model::page::MineTab;
use crate::ui::components::Tab;
use crate::ui::context::ViewContext;
use opentui::prelude::*;

pub(crate) fn render_mine(ctx: &ViewContext, profile: &Profile) {
    let theme = ctx.tui.theme();
    let current = ctx.page.mine_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(3);
    for (tab, name, cells) in [
        (MineTab::Profile, "我的", 4usize),
        (MineTab::Settings, "设置", 4),
    ] {
        let view = Tab::new(&ctx.tui, theme, name, tab == current, cells);
        view.hover(theme);
        let actions = ctx.actions.clone();
        view.view.on_click(move |_cx, _event| {
            let _ = actions.send(Action::SetMineTab(tab));
        });
        tab_bar.add(&view.view);
    }
    ctx.ui.layout.content.add(&tab_bar);

    if current == MineTab::Settings {
        super::settings::render_settings(ctx);
        return;
    }

    profile_body(ctx, profile, theme, " 我的 ");
}
