//! The profile pages: 我的, a viewed user's homepage, and the settings tab.
//!
//! The panel and the uploads are shared; each screen adds its own top bar and
//! tab handling around the shared body.

mod mine;
mod settings;
mod user;

pub(crate) use mine::render_mine;
pub(crate) use user::{paint_follow_label, render_user};

use crate::domain::model::Profile;
use crate::theme::ThemeExt;
use crate::ui::components::add_notice;
use crate::ui::context::ViewContext;
use crate::ui::format::clip;
use crate::ui::layouts::results_view;
use crate::ui::pages::main_grid;
use crate::ui::style::titled_panel;
use opentui::prelude::*;

/// The panel and the uploads both profile pages share.
fn profile_body(ctx: &ViewContext, profile: &Profile, theme: Theme, title: &str) {
    let profile_panel = titled_panel(&ctx.tui, theme, title, ctx.ui.prefs.border()).gap(1);
    profile_panel.add(
        &Text::new(&ctx.tui, format!("昵称  {}", clip(&profile.name, 24)))
            .bold()
            .fg(theme.accent),
    );
    profile_panel.add(&Text::new(&ctx.tui, format!("UID   {}", profile.uid)).fg(theme.foreground));
    profile_panel
        .add(&Text::new(&ctx.tui, format!("等级  Lv{}", profile.level)).fg(theme.foreground));
    profile_panel
        .add(&Text::new(&ctx.tui, format!("硬币  {:.1}", profile.coins)).fg(theme.foreground));
    profile_panel
        .add(&Text::new(&ctx.tui, format!("签名  {}", clip(&profile.sign, 42))).fg(theme.muted));
    *ctx.ui.slots.profile_panel.borrow_mut() = Some(profile_panel.clone());
    ctx.ui.layout.content.add(&profile_panel);

    // Borderless panels and cards have no frame of their own, so the uploads
    // would sit right against the profile above them; one blank row keeps the
    // same distance the frames give.
    if theme.filled() {
        ctx.ui.layout.content.add(&View::new(&ctx.tui).height(1));
    }

    let results = results_view(ctx);
    if profile.videos.is_empty() {
        add_notice(&ctx.tui, &results, theme, "暂无投稿");
    } else {
        main_grid(ctx, &results, &profile.videos);
    }
}
