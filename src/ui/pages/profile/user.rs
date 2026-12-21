//! A viewed user's homepage.

use super::profile_body;
use crate::App;
use crate::model::Profile;
use crate::theme::ThemeExt;
use crate::ui::components::text_button;
use crate::ui::state::Action;
use opentui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// A user's homepage: the 我的 page's panel and uploads, without the tabs (the
/// settings belong to the signed-in account), with the video page's two top
/// buttons: back and follow.
pub(crate) fn render_user(ctx: &App, profile: &Profile) {
    let app = &ctx.tui;
    let theme = app.theme();
    let top = View::new(app).row().justify(Justify::SpaceBetween);

    let (back, _) = text_button(
        app,
        theme,
        "←",
        8.0,
        3.0,
        &ctx.ui.hover,
        ctx.ui.prefs.border.get(),
    );
    {
        let actions = ctx.ui.actions.clone();
        back.on_click(move |_cx, _event| {
            let _ = actions.send(Action::CloseUser);
        });
    }
    top.add(&back);
    let buttons = View::new(app).row().gap(1);
    if let Some(message) = user_message_button(ctx, theme, profile) {
        buttons.add(&message);
    }
    if let Some(follow) = user_follow_button(ctx, theme, profile) {
        buttons.add(&follow);
    }
    top.add(&buttons);
    ctx.ui.layout.content.add(&top);
    // Without frames the buttons would sit right on the profile panel below.
    if theme.filled() {
        ctx.ui.layout.content.add(&View::new(app).height(1));
    }

    profile_body(ctx, profile, theme, " 用户主页 ");
}

/// The top bar's private-message button: opens the compose dialog for this
/// user. Sending to yourself is meaningless, so it is left out there.
fn user_message_button(ctx: &App, theme: Theme, profile: &Profile) -> Option<View> {
    if ctx.backend.current_uid() == Some(profile.uid) {
        return None;
    }
    let (button, _) = text_button(
        &ctx.tui,
        theme,
        "私信",
        10.0,
        6.0,
        &ctx.ui.hover,
        ctx.ui.prefs.border.get(),
    );
    let actions = ctx.ui.actions.clone();
    let mid = profile.uid;
    let name = profile.name.clone();
    button.on_click(move |_cx, _event| {
        let _ = actions.send(Action::OpenMessage {
            uid: mid,
            name: name.clone(),
        });
    });
    Some(button)
}

/// The top bar's follow button: the same button the video page uses, wired to
/// the viewed user instead of the video's author. Following yourself is
/// meaningless, so the button is left out there.
fn user_follow_button(ctx: &App, theme: Theme, profile: &Profile) -> Option<View> {
    if ctx.backend.current_uid() == Some(profile.uid) {
        return None;
    }
    let following = match ctx.page.borrow().user_following {
        Some((mid, value)) if mid == profile.uid => value,
        _ => profile.following.unwrap_or(false),
    };
    let (button, label) = text_button(
        &ctx.tui,
        theme,
        if following { "已关注" } else { "关注" },
        10.0,
        6.0,
        &ctx.ui.hover,
        ctx.ui.prefs.border.get(),
    );
    label.fg(if following {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.user_follow_label.borrow_mut() = Some(label);

    let weak = ctx.weak();
    let mid = profile.uid;
    // The handler keeps the state it toggles: the page is not rebuilt, so a
    // captured \`following\` would go stale after the first click.
    let state = Rc::new(Cell::new(following));
    button.on_click(move |_cx, _event| {
        let Some(base) = weak.upgrade() else {
            return;
        };
        let next = !state.get();
        let state = state.clone();
        crate::app::actions::profile::set_following(&base, mid, next, move |base, value| {
            state.set(value);
            let theme = base.tui.theme();
            // Repaint the label in place, so the grid selection and the scroll
            // position survive the toggle.
            if let Some(label) = base.ui.detail.user_follow_label.borrow().clone() {
                label.set_text(if value { "已关注" } else { "关注" });
                label.fg(if value {
                    theme.accent
                } else {
                    theme.foreground
                });
            }
        });
    });
    Some(button)
}
