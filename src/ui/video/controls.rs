use super::VideoPageCtx;
use crate::action::Action;
use crate::model::view::Flag;
use crate::ui::components::{attach_tip, attach_tip_with, text_button};
use crate::ui::state::Ui;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Repaint one action button in place, so a toggle shows at once without a
/// full render (which would reset the info and comment scroll positions).
pub(crate) fn paint_flag(ui: &Ui, theme: Theme, flag: Flag, value: bool) {
    let slot = match flag {
        Flag::Liked => &ui.detail.actions.like_label,
        Flag::Coined => &ui.detail.actions.coin_label,
        Flag::Favorited => &ui.detail.actions.favorite_label,
        Flag::Following => &ui.detail.actions.follow_label,
    };
    let Some(label) = slot.borrow().clone() else {
        return;
    };
    match flag {
        Flag::Liked => {
            label.set_text(like_icon(value));
        }
        // The coin glyph never changes; only its colour does.
        Flag::Coined => {}
        Flag::Favorited => {
            label.set_text(star_icon(value));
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

/// A hollow heart, filled once the user liked the video. The Nerd Font
/// solid/outline pair draws heavier than the plain heart glyphs.
pub(super) fn like_icon(liked: bool) -> &'static str {
    if liked { "\u{f004}" } else { "\u{f08a}" }
}

/// A hollow star, filled once the video is in a favourite folder.
pub(super) fn star_icon(saved: bool) -> &'static str {
    if saved { "\u{f005}" } else { "\u{f006}" }
}

/// The autoplay toggle: a switch icon that reads on once the next related
/// video should play automatically.
pub(super) fn autoplay_icon(enabled: bool) -> &'static str {
    if enabled { "\u{f205}" } else { "\u{f204}" }
}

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

/// Action button inside the cover box: a Nerd Font glyph on a background,
/// no border.
pub(super) fn action_button(
    app: &App,
    theme: Theme,
    icon: &str,
    wide: bool,
    hover_slot: &Rc<RefCell<Vec<View>>>,
) -> (View, Text) {
    // Icon only: no border, no background.
    let button = View::new(app)
        .height(3)
        .justify(Justify::Center)
        .align_items(Align::Center);
    if wide {
        // One row tall, so the glyph sits on the same line as the quality.
        button.width(5);
        button.height(1);
    } else {
        button.width(3);
    }
    // The glyph is one cell wide, so it cannot inflate the button.
    let label = Text::new(app, icon).fg(theme.foreground).width(1);
    button.add(&label);
    // Hovering gives the glyph a background, like the play button.
    let hover_color = crate::ui::style::action_hover(theme).0;
    let button = hover_button(button, hover_color, hover_slot);
    (button, label)
}

/// Give button a background while the pointer is over it.
pub(super) fn hover_button(
    button: View,
    hover_color: Color,
    slot: &Rc<RefCell<Vec<View>>>,
) -> View {
    crate::ui::style::hover(button, hover_color, Color::TRANSPARENT, slot)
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
        ctx.ui.prefs.border(),
    );
    {
        let actions = ctx.actions.clone();
        back.on_click(move |_cx, _event| {
            let _ = actions.send(Action::CloseVideo);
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
            ctx.ui.prefs.border(),
        );
        follow_label.fg(if following {
            theme.accent
        } else {
            theme.foreground
        });
        *ctx.ui.detail.actions.follow_label.borrow_mut() = Some(follow_label);
        let actions = ctx.actions.clone();
        let video = ctx.video_id.clone();
        let author = ctx.author_id.clone();
        follow.on_click(move |_cx, _event| {
            let _ = actions.send(Action::ToggleFollow {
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
        row.add(&coin_button(ctx, theme));
    }
    if ctx.capabilities.like {
        row.add(&like_button(ctx, theme));
    }
    if ctx.capabilities.favorite {
        row.add(&favorite_button(ctx, theme));
    }
    if ctx.capabilities.watch_later {
        row.add(&later_button(ctx, theme));
    }
    if ctx.capabilities.external_play {
        row.add(&external_button(ctx, theme));
    }
    if ctx.capabilities.related {
        row.add(&autoplay_button(ctx, theme));
    }
    row.add(&volume_button(ctx, theme));
    row
}

fn coin_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let (coin, coin_label) = action_button(app, theme, "\u{ede8}", true, &ctx.ui.hover);
    // The default is the text colour: the icon only lights up once the data
    // says this video was actually coined.
    coin_label.fg(if ctx.known.coined {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.actions.coin_label.borrow_mut() = Some(coin_label);
    attach_tip(&coin, "投币", &ctx.ui.tooltip);
    let actions = ctx.actions.clone();
    let video = ctx.video_id.clone();
    coin.on_click(move |_cx, _event| {
        let _ = actions.send(Action::Coin {
            video: video.clone(),
        });
    });
    coin
}

fn like_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let liked = ctx.known.liked;
    let (like, like_label) = action_button(app, theme, like_icon(liked), true, &ctx.ui.hover);
    like_label.fg(if liked {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.actions.like_label.borrow_mut() = Some(like_label);
    attach_tip(&like, "点赞", &ctx.ui.tooltip);
    let actions = ctx.actions.clone();
    let video = ctx.video_id.clone();
    like.on_click(move |_cx, _event| {
        let _ = actions.send(Action::ToggleLike {
            video: video.clone(),
        });
    });
    like
}

fn favorite_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let favorited = ctx.known.favorited;
    let (favorite, favorite_label) =
        action_button(app, theme, star_icon(favorited), true, &ctx.ui.hover);
    favorite_label.fg(if favorited {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.actions.favorite_label.borrow_mut() = Some(favorite_label);
    attach_tip(&favorite, "收藏", &ctx.ui.tooltip);
    let actions = ctx.actions.clone();
    let video = ctx.video_id.clone();
    favorite.on_click(move |_cx, _event| {
        let _ = actions.send(Action::ToggleFavorite {
            video: video.clone(),
        });
    });
    favorite
}

/// Add the video to 稍后再看. A clock, and a one-way add.
fn later_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let (later, _) = action_button(app, theme, "\u{f017}", true, &ctx.ui.hover);
    attach_tip(&later, "稍后再看", &ctx.ui.tooltip);
    let actions = ctx.actions.clone();
    let video = ctx.video_id.clone();
    later.on_click(move |_cx, _event| {
        let _ = actions.send(Action::AddToview {
            video: video.clone(),
        });
    });
    later
}

fn external_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let quality = ctx.quality.clone();
    let cid_cell = ctx.cid.clone();
    let actions = ctx.actions.clone();
    let video = ctx.video_id.clone();
    let title = ctx.info.title.clone();
    // A circled play, so the mpv button reads as a player and not as another
    // play/pause toggle next to the in-app triangle.
    let (external, _) = action_button(app, theme, "\u{f144}", true, &ctx.ui.hover);
    attach_tip(&external, "外部播放器", &ctx.ui.tooltip);
    external.on_click(move |_cx, _event| {
        let _ = actions.send(Action::PlayExternal {
            video: video.clone(),
            cid: cid_cell.get(),
            quality: quality.get(),
            title: title.clone(),
        });
    });
    external
}

/// Toggle whether finishing this video opens the next related video.
fn autoplay_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let enabled = Rc::new(Cell::new(ctx.detail.autoplay));
    let (button, label) = action_button(
        app,
        theme,
        autoplay_icon(enabled.get()),
        true,
        &ctx.ui.hover,
    );
    label.fg(if enabled.get() {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.actions.autoplay_label.borrow_mut() = Some(label.clone());
    let tip_enabled = enabled.clone();
    attach_tip_with(
        &button,
        move || {
            if tip_enabled.get() {
                "自动连播：开".to_string()
            } else {
                "自动连播：关".to_string()
            }
        },
        &ctx.ui.tooltip,
    );
    let actions = ctx.actions.clone();
    button.on_click(move |cx, _event| {
        let next = !enabled.get();
        enabled.set(next);
        let theme = cx.app().theme();
        label.set_text(autoplay_icon(next));
        label.fg(if next { theme.accent } else { theme.foreground });
        let _ = actions.send(Action::SetAutoplay(next));
    });
    button
}

/// Click toggles mute; the wheel over the button changes the gain in steps of
/// 10%. The player takes the change at once, and the state keeps it for the
/// next render.
fn volume_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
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
    let click_actions = ctx.actions.clone();
    let wheel_actions = ctx.actions.clone();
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
        click_tip.refresh(cx.app());
        let _ = click_actions.send(Action::SetVolume(volume));
        let _ = click_actions.send(Action::SetMuted(muted));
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
        wheel_tip.refresh(cx.app());
        let _ = wheel_actions.send(Action::SetVolume(volume));
        let _ = wheel_actions.send(Action::SetMuted(muted));
    });
    button
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::StyleMode;
    use crate::theme;
    use opentui::testing::TestApp;

    /// Border mode has no fill to light up, so a framed button changes the
    /// colour of its frame while the pointer is over it.
    #[test]
    fn a_framed_button_lights_up_its_border() {
        let app = TestApp::new(40, 10);
        let theme = theme::palettes()[1].theme(StyleMode::Border);
        let slot = Rc::new(RefCell::new(Vec::new()));
        let (button, _) = text_button(&app, theme, "关注", 10.0, 6.0, &slot, BorderStyle::Single);
        app.root().add(&button);

        let idle = app.render().cell(0, 0).expect("corner").fg;
        assert_eq!(idle, theme.border);

        app.hover(1, 1);
        let focus_fg = app.render().cell(0, 0).expect("corner").fg;
        assert_eq!(focus_fg, theme.focus, "the frame should light up");

        app.hover(20, 8);
        let back = app.render().cell(0, 0).expect("corner").fg;
        assert_eq!(back, theme.border, "leaving restores the border colour");
    }
}
