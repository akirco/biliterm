use super::DetailCtx;
use crate::api::fetch_play_stream;
use crate::app::detail::VideoActions;
use crate::ui::components::text_button;
use crate::ui::components::toast::notify_toast;
use crate::ui::state::Action;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Which flag an action button toggles.
#[derive(Clone, Copy)]
pub(super) enum Flag {
    Liked,
    Coined,
    Favorited,
    Following,
}

impl Flag {
    /// The current value. The follow state falls back to the detail's cached
    /// relation when neither the server nor a click has answered yet.
    fn get(self, actions: VideoActions, cached_following: bool) -> bool {
        match self {
            Self::Liked => actions.liked,
            Self::Coined => actions.coin,
            Self::Favorited => actions.favorited,
            Self::Following => actions.following.unwrap_or(cached_following),
        }
    }

    fn set(self, actions: &mut VideoActions, value: bool) {
        match self {
            Self::Liked => actions.liked = value,
            Self::Coined => actions.coin = value,
            Self::Favorited => actions.favorited = value,
            Self::Following => actions.following = Some(value),
        }
    }
}

/// Repaint one action button in place, so a toggle shows at once without a
/// full render (which would reset the info and comment scroll positions).
pub(super) fn paint_flag(app: &crate::App, flag: Flag, value: bool) {
    let theme = app.tui.theme();
    let slot = match flag {
        Flag::Liked => &app.ui.detail.like_label,
        Flag::Coined => &app.ui.detail.coin_label,
        Flag::Favorited => &app.ui.detail.favorite_label,
        Flag::Following => &app.ui.detail.follow_label,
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

/// Binds an action button: sign-in gate, request, notice, state update, and
/// the reload that repaints the buttons.
///
/// The request receives the current value of the flag, set computes the value
/// to store, and done picks the notice, so a toggle can say "已取消…" without
/// a second table.
fn bind_toggle<Fut, N, M>(
    ctx: &DetailCtx,
    button: &View,
    flag: Flag,
    request: impl Fn(bool) -> Fut + 'static,
    set: N,
    done: M,
) where
    Fut: Future<Output = Result<(), String>> + Send + 'static,
    N: Fn(bool) -> bool + Copy + 'static,
    M: Fn(bool) -> &'static str + Copy + 'static,
{
    let client = ctx.client.clone();
    let login = ctx.login.clone();
    let detail_state = ctx.detail.clone();
    let weak = ctx.weak();
    let bvid = ctx.info.bvid.clone();
    // The relation the page was drawn with: the fallback until the server or
    // a click answers.
    let cached_following = ctx.known.following.unwrap_or(ctx.info.following);
    button.on_click(move |cx, _event| {
        let Some(base) = weak.upgrade() else {
            return;
        };
        if !crate::ui::dialogs::login::ensure(
            cx.app(),
            &base.cache,
            &client,
            &login,
            &base.ui,
            None,
        ) {
            return;
        }
        let current = {
            let state = detail_state.borrow();
            let actions = state.actions.get(&bvid).copied().unwrap_or_default();
            flag.get(actions, cached_following)
        };
        let future = request(current);
        let detail_state = detail_state.clone();
        let weak = weak.clone();
        let bvid = bvid.clone();
        let _ = cx.app().spawn(future, move |cx, result| {
            if result.is_err() {
                return;
            }
            let Some(base) = weak.upgrade() else {
                return;
            };
            notify_toast(cx.app(), &base.ui.toast, done(current));
            let next = set(current);
            flag.set(
                detail_state.borrow_mut().actions.entry(bvid).or_default(),
                next,
            );
            paint_flag(&base, flag, next);
            // The counters and the comment list changed on the server; fetch
            // them again and patch the panes instead of rebuilding the page.
            super::extras::refresh(&base);
        });
    });
}

/// A hollow heart, filled once the user liked the video. The Nerd Font
/// solid/outline pair draws heavier than the plain ♥/♡ glyphs.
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

/// Give `button` a background while the pointer is over it.
///
/// The handler keeps a `Weak` to the list that owns the buttons, not the
/// button itself: a handler that captured its own button would keep it (and
/// its label) alive after the page was replaced.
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

    let (back, _) = text_button(app, theme, "←", 8.0, 3.0, &ctx.ui.hover);
    {
        let actions = ctx.ui.actions.clone();
        back.on_click(move |_cx, _event| {
            let _ = actions.send(Action::CloseVideo);
        });
    }
    top.add(&back);

    let top_right = View::new(app).row().gap(1);
    let following = ctx.known.following.unwrap_or(ctx.info.following);
    let (follow, follow_label) = text_button(
        app,
        theme,
        if following { "已关注" } else { "关注" },
        10.0,
        6.0,
        &ctx.ui.hover,
    );
    follow_label.fg(if following {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.follow_label.borrow_mut() = Some(follow_label);
    let follow_client = ctx.client.clone();
    let mid = ctx.info.author_mid;
    bind_toggle(
        ctx,
        &follow,
        Flag::Following,
        move |following| {
            let client = follow_client.clone();
            async move {
                if following {
                    client.user().unfollow(mid).await
                } else {
                    client.user().follow(mid).await
                }
                .map_err(|error| error.to_string())?;
                Ok::<(), String>(())
            }
        },
        |following| !following,
        |following| {
            if following {
                "已取消关注"
            } else {
                "已关注"
            }
        },
    );
    top_right.add(&follow);

    top.add(&top_right);
    top
}

/// The action icons under the progress bar: coin, like, favorite, watch
/// later, and the external player. Each one toggles what it can toggle.
pub(super) fn buttons(ctx: &DetailCtx) -> View {
    let app = &ctx.tui;
    let theme = app.theme();
    let row = View::new(app).row().gap(3);
    row.add(&coin_button(ctx, theme));
    row.add(&like_button(ctx, theme));
    row.add(&favorite_button(ctx, theme));
    row.add(&later_button(ctx, theme));
    row.add(&external_button(ctx, theme));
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
    *ctx.ui.detail.coin_label.borrow_mut() = Some(coin_label);
    let client = ctx.client.clone();
    let aid = ctx.info.aid;
    bind_toggle(
        ctx,
        &coin,
        Flag::Coined,
        move |_| {
            let client = client.clone();
            async move {
                client
                    .action()
                    .coin_video(aid, Some(1), None)
                    .await
                    .map_err(|error| error.to_string())?;
                Ok::<(), String>(())
            }
        },
        |_| true,
        |_| "已投币",
    );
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
    *ctx.ui.detail.like_label.borrow_mut() = Some(like_label);
    let client = ctx.client.clone();
    let aid = ctx.info.aid;
    bind_toggle(
        ctx,
        &like,
        Flag::Liked,
        move |liked| {
            let client = client.clone();
            async move {
                client
                    .action()
                    .like_video(aid, !liked)
                    .await
                    .map_err(|error| error.to_string())?;
                Ok::<(), String>(())
            }
        },
        |liked| !liked,
        |liked| {
            if liked {
                "已取消点赞"
            } else {
                "已点赞"
            }
        },
    );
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
    *ctx.ui.detail.favorite_label.borrow_mut() = Some(favorite_label);
    let client = ctx.client.clone();
    let aid = ctx.info.aid;
    bind_toggle(
        ctx,
        &favorite,
        Flag::Favorited,
        move |favorited| {
            let client = client.clone();
            async move {
                let uid = client.current_uid().map_err(|error| error.to_string())?;
                let folders = client
                    .fav()
                    .folder_list_all(uid, None, None)
                    .await
                    .map_err(|error| error.to_string())?;
                let data = folders.data.ok_or_else(|| "收藏夹列表为空".to_string())?;
                if favorited {
                    // Cleared star: out of every folder, like the web player.
                    let ids: Vec<String> = data
                        .list
                        .iter()
                        .map(|folder| folder.id.to_string())
                        .collect();
                    if ids.is_empty() {
                        return Err("没有可用的收藏夹".to_string());
                    }
                    client
                        .fav()
                        .resource_deal(aid, 2, None, Some(&ids.join(",")))
                        .await
                        .map_err(|error| error.to_string())?;
                } else {
                    let folder = data
                        .list
                        .iter()
                        .find(|folder| folder.title.contains("默认"))
                        .or_else(|| data.list.first())
                        .ok_or_else(|| "没有可用的收藏夹".to_string())?;
                    client
                        .fav()
                        .add(aid, folder.id)
                        .await
                        .map_err(|error| error.to_string())?;
                }
                Ok::<(), String>(())
            }
        },
        |favorited| !favorited,
        |favorited| {
            if favorited {
                "已取消收藏"
            } else {
                "已收藏"
            }
        },
    );
    favorite
}

/// Add the video to 稍后再看. A clock, and a one-way add: the list is a
/// queue, so there is nothing to toggle back here.
fn later_button(ctx: &DetailCtx, theme: Theme) -> View {
    let app = &ctx.tui;
    let (later, _) = action_button(app, theme, "\u{f017}", true, &ctx.ui.hover);
    let client = ctx.client.clone();
    let login = ctx.login.clone();
    let toast = ctx.ui.toast.clone();
    let weak = ctx.weak();
    let bvid = ctx.info.bvid.clone();
    later.on_click(move |cx, _event| {
        let Some(base) = weak.upgrade() else {
            return;
        };
        if !crate::ui::dialogs::login::ensure(
            cx.app(),
            &base.cache,
            &client,
            &login,
            &base.ui,
            None,
        ) {
            return;
        }
        let future_client = client.clone();
        let bvid = bvid.clone();
        let future = async move {
            future_client
                .history()
                .toview_add(None, Some(&bvid))
                .await
                .map_err(|error| error.to_string())?;
            Ok::<(), String>(())
        };
        let toast = toast.clone();
        let _ = cx.app().spawn(future, move |cx, result| match result {
            Ok(()) => notify_toast(cx.app(), &toast, "已添加到稍后再看"),
            Err(error) => notify_toast(cx.app(), &toast, &format!("添加失败：{error}")),
        });
    });
    later
}

fn external_button(ctx: &DetailCtx, theme: Theme) -> View {
    let app = &ctx.tui;
    let client = ctx.client.clone();
    let toast = ctx.ui.toast.clone();
    let quality = ctx.quality.clone();
    let cid_cell = ctx.cid.clone();
    let background = ctx.ui.prefs.mpv_background.get();
    // A circled play, so the mpv button reads as a player and not as another
    // play/pause toggle next to the in-app triangle.
    let (external, _) = action_button(app, theme, "\u{f144}", true, &ctx.ui.hover);
    {
        let client = client;
        let bvid = ctx.info.bvid.clone();
        let cid = cid_cell;
        let title = ctx.info.title.clone();
        external.on_click(move |cx, _event| {
            let quality = quality.clone();
            let client = client.clone();
            let bvid = bvid.clone();
            let cid = cid.get();
            let title = title.clone();
            let future = async move {
                let (url, _size) =
                    fetch_play_stream(&client, &bvid, cid, quality.get().qn()).await?;
                // Background mode replaces the stream the idle player has;
                // one-shot mode starts an mpv that exits when the video ends.
                crate::external::play(&url, &title, background).await
            };
            let toast = toast.clone();
            let _ = cx.app().spawn(future, move |cx, result| match result {
                Ok(()) => notify_toast(cx.app(), &toast, "已交给 mpv"),
                Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
            });
        });
    }
    external
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{self, StyleMode};
    use opentui::testing::TestApp;

    /// Border mode has no fill to light up, so a framed button changes the
    /// colour of its frame while the pointer is over it.
    #[test]
    fn a_framed_button_lights_up_its_border() {
        let app = TestApp::new(40, 10);
        let theme = theme::palettes()[1].theme(StyleMode::Border);
        let slot = Rc::new(RefCell::new(Vec::new()));
        let (button, _) = text_button(&app, theme, "关注", 10.0, 6.0, &slot);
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
