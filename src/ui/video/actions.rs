use super::DetailCtx;
use crate::model::view::Flag;
use crate::ui::components::text_button;
use crate::ui::state::{Action, Ui};
use opentui::prelude::*;
use std::cell::RefCell;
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
pub(super) fn top_bar(ctx: &DetailCtx) -> View {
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
            ctx.ui.prefs.border.get(),
        );
        follow_label.fg(if following {
            theme.accent
        } else {
            theme.foreground
        });
        *ctx.ui.detail.actions.follow_label.borrow_mut() = Some(follow_label);
        let actions = ctx.actions.clone();
        let bvid = ctx.info.bvid.clone();
        let mid = ctx.info.author_mid;
        follow.on_click(move |_cx, _event| {
            let _ = actions.send(Action::ToggleFollow {
                bvid: bvid.clone(),
                mid,
            });
        });
        top_right.add(&follow);
    }

    top.add(&top_right);
    top
}

/// The action icons under the progress bar: coin, like, favorite, watch
/// later, and the external player. Each one toggles what it can toggle.
pub(super) fn buttons(ctx: &DetailCtx) -> View {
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
    row
}

fn coin_button(ctx: &DetailCtx, theme: Theme) -> View {
    let app = &ctx.tui;
    let (coin, coin_label) = action_button(app, theme, "\u{ede8}", true, &ctx.ui.hover);
    // The default is the text colour: the icon only lights up once the data
    // says this video was actually coined.
    coin_label.fg(if ctx.known.coin {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.actions.coin_label.borrow_mut() = Some(coin_label);
    let actions = ctx.actions.clone();
    let bvid = ctx.info.bvid.clone();
    let aid = ctx.info.aid;
    coin.on_click(move |_cx, _event| {
        let _ = actions.send(Action::Coin {
            bvid: bvid.clone(),
            aid,
        });
    });
    coin
}

fn like_button(ctx: &DetailCtx, theme: Theme) -> View {
    let app = &ctx.tui;
    let liked = ctx.known.liked;
    let (like, like_label) = action_button(app, theme, like_icon(liked), true, &ctx.ui.hover);
    like_label.fg(if liked {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.actions.like_label.borrow_mut() = Some(like_label);
    let actions = ctx.actions.clone();
    let bvid = ctx.info.bvid.clone();
    let aid = ctx.info.aid;
    like.on_click(move |_cx, _event| {
        let _ = actions.send(Action::ToggleLike {
            bvid: bvid.clone(),
            aid,
        });
    });
    like
}

fn favorite_button(ctx: &DetailCtx, theme: Theme) -> View {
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
    let actions = ctx.actions.clone();
    let bvid = ctx.info.bvid.clone();
    let aid = ctx.info.aid;
    favorite.on_click(move |_cx, _event| {
        let _ = actions.send(Action::ToggleFavorite {
            bvid: bvid.clone(),
            aid,
        });
    });
    favorite
}

/// Add the video to 稍后再看. A clock, and a one-way add.
fn later_button(ctx: &DetailCtx, theme: Theme) -> View {
    let app = &ctx.tui;
    let (later, _) = action_button(app, theme, "\u{f017}", true, &ctx.ui.hover);
    let actions = ctx.actions.clone();
    let bvid = ctx.info.bvid.clone();
    later.on_click(move |_cx, _event| {
        let _ = actions.send(Action::AddToview { bvid: bvid.clone() });
    });
    later
}

fn external_button(ctx: &DetailCtx, theme: Theme) -> View {
    let app = &ctx.tui;
    let quality = ctx.quality.clone();
    let cid_cell = ctx.cid.clone();
    let actions = ctx.actions.clone();
    let bvid = ctx.info.bvid.clone();
    let title = ctx.info.title.clone();
    // A circled play, so the mpv button reads as a player and not as another
    // play/pause toggle next to the in-app triangle.
    let (external, _) = action_button(app, theme, "\u{f144}", true, &ctx.ui.hover);
    external.on_click(move |_cx, _event| {
        let _ = actions.send(Action::PlayExternal {
            bvid: bvid.clone(),
            cid: cid_cell.get(),
            quality: quality.get(),
            title: title.clone(),
        });
    });
    external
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
        let hot = app.render().cell(0, 0).expect("corner").fg;
        assert_eq!(hot, theme.focus, "the frame should light up");

        app.hover(20, 8);
        let back = app.render().cell(0, 0).expect("corner").fg;
        assert_eq!(back, theme.border, "leaving restores the border colour");
    }
}
