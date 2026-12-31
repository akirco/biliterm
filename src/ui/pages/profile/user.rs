//! A viewed user's homepage.

use super::profile_body;
use crate::action::Action;
use crate::model::Profile;
use crate::theme::ThemeExt;
use crate::ui::components::text_button;
use crate::ui::context::ViewContext;
use crate::ui::state::Ui;
use opentui::prelude::*;

/// A user's homepage: the 我的 page's panel and uploads, without the tabs (the
/// settings belong to the signed-in account), with the video page's two top
/// buttons: back and follow.
pub(crate) fn render_user(ctx: &ViewContext, profile: &Profile) {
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
        ctx.ui.appearance.border(),
    );
    {
        let action_sender = ctx.action_sender.clone();
        back.on_click(move |_cx, _event| {
            let _ = action_sender.send(Action::CloseUser);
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
    if theme.is_filled() {
        ctx.ui.layout.content.add(&View::new(app).height(1));
    }

    profile_body(ctx, profile, theme, " 用户主页 ");
}

/// The top bar's private-message button: opens the compose dialog for this
/// user. Sending to yourself is meaningless, so it is left out there.
fn user_message_button(ctx: &ViewContext, theme: Theme, profile: &Profile) -> Option<View> {
    if !ctx.capabilities.messages || ctx.viewer.current_uid.as_ref() == Some(&profile.uid) {
        return None;
    }
    let uid = profile.uid.as_bilibili_mid()?;
    let (button, _) = text_button(
        &ctx.tui,
        theme,
        "私信",
        10.0,
        6.0,
        &ctx.ui.hover,
        ctx.ui.appearance.border(),
    );
    let action_sender = ctx.action_sender.clone();
    let name = profile.name.clone();
    button.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::OpenMessage {
            uid,
            name: name.clone(),
        });
    });
    Some(button)
}

/// The top bar's follow button: the same button the video page uses, wired to
/// the viewed user instead of the video's author. Following yourself is
/// meaningless, so the button is left out there.
fn user_follow_button(ctx: &ViewContext, theme: Theme, profile: &Profile) -> Option<View> {
    if !ctx.capabilities.follow || ctx.viewer.current_uid.as_ref() == Some(&profile.uid) {
        return None;
    }
    let following = match ctx.page.user_following.as_ref() {
        Some((author, value)) if author.as_ref() == &profile.uid => *value,
        _ => profile.following.unwrap_or(false),
    };
    let (button, label) = text_button(
        &ctx.tui,
        theme,
        if following { "已关注" } else { "关注" },
        10.0,
        6.0,
        &ctx.ui.hover,
        ctx.ui.appearance.border(),
    );
    label.fg(if following {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.user_follow_label.borrow_mut() = Some(label);

    let action_sender = ctx.action_sender.clone();
    let author = profile.uid.clone();
    button.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::SetUserFollowing {
            author: author.clone(),
            following: !following,
        });
    });
    Some(button)
}

/// Repaint the follow label in place after the controller accepts a toggle.
pub(crate) fn paint_follow_label(ui: &Ui, theme: Theme, following: bool) {
    if let Some(label) = ui.detail.user_follow_label.borrow().clone() {
        label.set_text(if following { "已关注" } else { "关注" });
        label.fg(if following {
            theme.accent
        } else {
            theme.foreground
        });
    }
}
