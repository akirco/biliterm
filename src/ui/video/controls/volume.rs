//! The volume button: click to mute, wheel to change the gain.

use super::super::VideoPageCtx;
use super::button::action_button;
use crate::action::Action;
use crate::ui::components::attach_tip_with;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Speaker glyphs: muted, low, and full volume.
fn volume_icon(volume: f32, muted: bool) -> &'static str {
    if muted || volume <= 0.0 {
        "\u{f026}"
    } else if volume < 0.5 {
        "\u{f027}"
    } else {
        "\u{f028}"
    }
}

/// The tooltip describes the current gain, or that the player is muted.
fn volume_tip(volume: f32, muted: bool) -> String {
    if muted || volume <= 0.0 {
        "已静音".to_string()
    } else {
        format!("音量：{}%", (volume * 100.0).round() as i32)
    }
}

/// Click toggles mute; the wheel over the button changes the gain in steps of
/// 10%. The player takes the change at once, and the state keeps it for the
/// next render.
pub(super) fn volume_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let state = Rc::new(RefCell::new((
        ctx.detail.volume.clamp(0.0, 1.0),
        ctx.detail.muted,
    )));
    let (volume, muted) = *state.borrow();
    let (button, label) =
        action_button(app, theme, volume_icon(volume, muted), true, &ctx.ui.hover);
    label.fg(if muted || volume <= 0.0 {
        theme.accent
    } else {
        theme.foreground
    });
    let tip_state = state.clone();
    let tip = attach_tip_with(
        &button,
        move || {
            let (volume, muted) = *tip_state.borrow();
            volume_tip(volume, muted)
        },
        &ctx.ui.tooltip,
    );
    let click_sender = ctx.action_sender.clone();
    let wheel_sender = ctx.action_sender.clone();
    let click_video = ctx.video.clone();
    let wheel_video = ctx.video.clone();
    let click_label = label.clone();
    let click_state = state.clone();
    let click_tip = tip.clone();
    button.on_click(move |cx, _event| {
        let mut state = click_state.borrow_mut();
        // Unmuting at zero gain would stay silent, so bring the gain back.
        let (volume, muted) = if state.1 || state.0 <= 0.0 {
            let volume = if state.0 <= 0.0 { 0.5 } else { state.0 };
            state.0 = volume;
            state.1 = false;
            (volume, false)
        } else {
            state.1 = true;
            (state.0, true)
        };
        drop(state);
        click_video.volume(volume).muted(muted);
        let theme = cx.app().theme();
        click_label.set_text(volume_icon(volume, muted));
        click_label.fg(if muted || volume <= 0.0 {
            theme.accent
        } else {
            theme.foreground
        });
        click_tip.repaint(cx.app());
        let _ = click_sender.send(Action::SetVolume(volume));
        let _ = click_sender.send(Action::SetMuted(muted));
    });
    let wheel_label = label;
    let wheel_state = state;
    let wheel_tip = tip;
    button.on_mouse(move |cx, event| {
        let delta = match event.kind {
            MouseEventKind::ScrollUp => 0.1,
            MouseEventKind::ScrollDown => -0.1,
            _ => return,
        };
        // The wheel belongs to the volume button, not the page scroll.
        cx.stop_propagation();
        let mut state = wheel_state.borrow_mut();
        let next = ((state.0 + delta) * 10.0).round() / 10.0;
        state.0 = next.clamp(0.0, 1.0);
        if delta > 0.0 {
            state.1 = false;
        }
        let (volume, muted) = *state;
        drop(state);
        wheel_video.volume(volume).muted(muted);
        let theme = cx.app().theme();
        wheel_label.set_text(volume_icon(volume, muted));
        wheel_label.fg(if muted || volume <= 0.0 {
            theme.accent
        } else {
            theme.foreground
        });
        wheel_tip.repaint(cx.app());
        let _ = wheel_sender.send(Action::SetVolume(volume));
        let _ = wheel_sender.send(Action::SetMuted(muted));
    });
    button
}
