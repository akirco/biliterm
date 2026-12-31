//! The video page's controls: the top bar, the action-button row, and the
//! in-place flag repaint.

mod button;
mod volume;

pub(super) use button::hover_button;

use super::VideoPageCtx;
use crate::action::Action;
use crate::model::interaction::Flag;
use crate::ui::components::text_button;
use crate::ui::state::Ui;
use opentui::prelude::*;

/// Repaint one action button in place, so a toggle shows at once without a
/// full render (which would reset the info and comment scroll positions).
pub(crate) fn paint_flag(ui: &Ui, theme: Theme, flag: Flag, value: bool) {
    let slot = match flag {
        Flag::Liked => &ui.detail.action_buttons.like_label,
        Flag::Coined => &ui.detail.action_buttons.coin_label,
        Flag::Favorited => &ui.detail.action_buttons.favorite_label,
        Flag::Following => &ui.detail.action_buttons.follow_label,
    };
    let Some(label) = slot.borrow().clone() else {
        return;
    };
    match flag {
        Flag::Liked => {
            label.set_text(button::like_icon(value));
        }
        // The coin glyph never changes; only its colour does.
        Flag::Coined => {}
        Flag::Favorited => {
            label.set_text(button::star_icon(value));
        }
        Flag::Following => {
            label.set_text(if value { "已关注" } else { "关注" });
        }
    }
    label.fg(if value {
        theme.accent
    } else {
        theme.foreground
    });
}

/// The bar above the player: back to the list, and follow or unfollow the
/// author.
pub(super) fn top_bar(ctx: &VideoPageCtx<'_>) -> View {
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
            let _ = action_sender.send(Action::CloseVideo);
        });
    }
    top.add(&back);

    let top_right = View::new(app).row().gap(1);
    if ctx.capabilities.follow {
        let following = ctx.known.following.unwrap_or(ctx.info.following);
        let (follow, follow_label) = text_button(
            app,
            theme,
            if following { "已关注" } else { "关注" },
            10.0,
            6.0,
            &ctx.ui.hover,
            ctx.ui.appearance.border(),
        );
        follow_label.fg(if following {
            theme.accent
        } else {
            theme.foreground
        });
        *ctx.ui.detail.action_buttons.follow_label.borrow_mut() = Some(follow_label);
        let action_sender = ctx.action_sender.clone();
        let video = ctx.video_id.clone();
        let author = ctx.author_id.clone();
        follow.on_click(move |_cx, _event| {
            let _ = action_sender.send(Action::ToggleFollow {
                video: video.clone(),
                author: author.clone(),
            });
        });
        top_right.add(&follow);
    }

    top.add(&top_right);
    top
}

/// The action icons under the progress bar: coin, like, favorite, watch
/// later, and the external player. Each one toggles what it can toggle.
pub(super) fn buttons(ctx: &VideoPageCtx<'_>) -> View {
    let app = &ctx.tui;
    let theme = app.theme();
    let row = View::new(app).row().gap(3);
    if ctx.capabilities.coin {
        row.add(&button::coin_button(ctx, theme));
    }
    if ctx.capabilities.like {
        row.add(&button::like_button(ctx, theme));
    }
    if ctx.capabilities.favorite {
        row.add(&button::favorite_button(ctx, theme));
    }
    if ctx.capabilities.watch_later {
        row.add(&button::later_button(ctx, theme));
    }
    if ctx.capabilities.external_play {
        row.add(&button::external_button(ctx, theme));
    }
    if ctx.capabilities.related {
        row.add(&button::autoplay_related_button(ctx, theme));
    }
    row.add(&volume::volume_button(ctx, theme));
    row
}
