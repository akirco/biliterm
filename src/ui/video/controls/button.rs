//! The icon buttons under the player, and their shared sizing and hover.

use super::super::VideoPageCtx;
use crate::action::Action;
use crate::ui::components::{attach_tip, attach_tip_with};
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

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
pub(super) fn autoplay_related_icon(enabled: bool) -> &'static str {
    if enabled { "\u{f205}" } else { "\u{f204}" }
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
pub(crate) fn hover_button(
    button: View,
    hover_color: Color,
    slot: &Rc<RefCell<Vec<View>>>,
) -> View {
    crate::ui::style::hover(button, hover_color, Color::TRANSPARENT, slot)
}

pub(super) fn coin_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let (coin, coin_label) = action_button(app, theme, "\u{ede8}", true, &ctx.ui.hover);
    // The default is the text colour: the icon only lights up once the data
    // says this video was actually coined.
    coin_label.fg(if ctx.known.coined {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.action_buttons.coin_label.borrow_mut() = Some(coin_label);
    attach_tip(&coin, "投币", &ctx.ui.tooltip);
    let action_sender = ctx.action_sender.clone();
    let video = ctx.video_id.clone();
    coin.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::Coin {
            video: video.clone(),
        });
    });
    coin
}

pub(super) fn like_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let liked = ctx.known.liked;
    let (like, like_label) = action_button(app, theme, like_icon(liked), true, &ctx.ui.hover);
    like_label.fg(if liked {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.action_buttons.like_label.borrow_mut() = Some(like_label);
    attach_tip(&like, "点赞", &ctx.ui.tooltip);
    let action_sender = ctx.action_sender.clone();
    let video = ctx.video_id.clone();
    like.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::ToggleLike {
            video: video.clone(),
        });
    });
    like
}

pub(super) fn favorite_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let favorited = ctx.known.favorited;
    let (favorite, favorite_label) =
        action_button(app, theme, star_icon(favorited), true, &ctx.ui.hover);
    favorite_label.fg(if favorited {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.action_buttons.favorite_label.borrow_mut() = Some(favorite_label);
    attach_tip(&favorite, "收藏", &ctx.ui.tooltip);
    let action_sender = ctx.action_sender.clone();
    let video = ctx.video_id.clone();
    favorite.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::ToggleFavorite {
            video: video.clone(),
        });
    });
    favorite
}

/// Add the video to 稍后再看. A clock, and a one-way add.
pub(super) fn later_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let (later, _) = action_button(app, theme, "\u{f017}", true, &ctx.ui.hover);
    attach_tip(&later, "稍后再看", &ctx.ui.tooltip);
    let action_sender = ctx.action_sender.clone();
    let video = ctx.video_id.clone();
    later.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::AddToWatchLater {
            video: video.clone(),
        });
    });
    later
}

pub(super) fn external_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let quality = ctx.quality.clone();
    let cid_cell = ctx.cid.clone();
    let action_sender = ctx.action_sender.clone();
    let video = ctx.video_id.clone();
    let title = ctx.info.title.clone();
    // A circled play, so the mpv button reads as a player and not as another
    // play/pause toggle next to the in-app triangle.
    let (external, _) = action_button(app, theme, "\u{f144}", true, &ctx.ui.hover);
    attach_tip(&external, "外部播放器", &ctx.ui.tooltip);
    external.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::PlayExternal {
            video: video.clone(),
            cid: cid_cell.get(),
            quality: quality.get(),
            title: title.clone(),
        });
    });
    external
}

/// Toggle whether finishing this video opens the next related video.
pub(super) fn autoplay_related_button(ctx: &VideoPageCtx<'_>, theme: Theme) -> View {
    let app = &ctx.tui;
    let enabled = Rc::new(Cell::new(ctx.detail.autoplay_related));
    let (button, label) = action_button(
        app,
        theme,
        autoplay_related_icon(enabled.get()),
        true,
        &ctx.ui.hover,
    );
    label.fg(if enabled.get() {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui
        .detail
        .action_buttons
        .autoplay_related_label
        .borrow_mut() = Some(label.clone());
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
    let action_sender = ctx.action_sender.clone();
    button.on_click(move |cx, _event| {
        let next = !enabled.get();
        enabled.set(next);
        let theme = cx.app().theme();
        label.set_text(autoplay_related_icon(next));
        label.fg(if next { theme.accent } else { theme.foreground });
        let _ = action_sender.send(Action::SetAutoplayRelated(next));
    });
    button
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::preferences::StyleMode;
    use crate::theme;
    use crate::ui::components::text_button;
    use opentui::prelude::BorderStyle;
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
