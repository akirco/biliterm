//! The 我的 page: the signed-in profile with its 设置 tab.

use super::profile_body;
use crate::App;
use crate::model::Profile;
use crate::ui::components::Tab;
use crate::ui::state::Action;
use opentui::prelude::*;

pub(crate) fn render_profile(ctx: &App, profile: &Profile) {
    let theme = ctx.tui.theme();
    let current = ctx.page.borrow().mine_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(3);
    for (index, (name, cells)) in [("我的", 4usize), ("设置", 4)].into_iter().enumerate() {
        let tab = Tab::new(&ctx.tui, theme, name, index == current, cells);
        tab.hover(theme);
        let base = ctx.clone();
        let actions = ctx.ui.actions.clone();
        tab.view.on_click(move |_cx, _event| {
            base.page.borrow_mut().mine_tab = index;
            // Redraw from the profile already in hand: switching tabs must not
            // go back to the network.
            let loaded = base.page.borrow().last_loaded.clone();
            if let Some(loaded @ crate::model::Loaded::Profile(_)) = loaded {
                crate::ui::pages::render(&base, loaded);
            } else {
                let _ = actions.send(Action::LoadPage);
            }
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
