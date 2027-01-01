//! The 我的 page: the signed-in profile with its 设置 tab.

use super::profile_body;
use crate::components::Tab;
use crate::context::ViewContext;
use biliterm_core::action::Action;
use biliterm_core::model::Profile;
use biliterm_core::model::page::MineTab;
use opentui::prelude::*;

pub fn render_mine(ctx: &ViewContext, profile: &Profile) {
    let theme = ctx.tui.theme();
    let current = ctx.page.mine_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(3);
    for (tab, name, cells) in [
        (MineTab::Profile, "我的", 4usize),
        (MineTab::Settings, "设置", 4),
    ] {
        let view = Tab::new(&ctx.tui, theme, name, tab == current, cells);
        view.hover(theme);
        let action_sender = ctx.action_sender.clone();
        view.view.on_click(move |_cx, _event| {
            let _ = action_sender.send(Action::SetMineTab(tab));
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
