use crate::App;
use crate::model::Profile;
use crate::settings::NavPosition;
use crate::theme::{StyleMode, ThemeExt};
use crate::ui::components::toast::notify_toast;
use crate::ui::components::{Tab, add_notice, text_button};
use crate::ui::layouts::results_view;
use crate::ui::pages::main_grid;
use crate::ui::state::Action;
use crate::ui::style::titled_panel;
use opentui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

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
        render_settings(ctx);
        return;
    }

    profile_body(ctx, profile, theme, " 我的 ");
}

/// A user's homepage: the 我的 page's panel and uploads, without the tabs (the
/// settings belong to the signed-in account), with the video page's two top
/// buttons: back and follow.
pub(crate) fn render_user(ctx: &App, profile: &Profile) {
    let app = &ctx.tui;
    let theme = app.theme();
    let top = View::new(app).row().justify(Justify::SpaceBetween);

    let (back, _) = text_button(app, theme, "←", 8.0, 3.0, &ctx.ui.hover);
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
    if ctx.client.current_uid().ok() == Some(profile.uid) {
        return None;
    }
    let (button, _) = text_button(&ctx.tui, theme, "私信", 10.0, 6.0, &ctx.ui.hover);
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
    if ctx.client.current_uid().ok() == Some(profile.uid) {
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
    );
    label.fg(if following {
        theme.accent
    } else {
        theme.foreground
    });
    *ctx.ui.detail.user_follow_label.borrow_mut() = Some(label);

    let client = ctx.client.clone();
    let login = ctx.login.clone();
    let toast = ctx.ui.toast.clone();
    let weak = ctx.weak();
    let mid = profile.uid;
    // The handler keeps the state it toggles: the page is not rebuilt, so a
    // captured `following` would go stale after the first click.
    let state = Rc::new(Cell::new(following));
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
        let current = state.get();
        let next = !current;
        let future_client = client.clone();
        let future = async move {
            if current {
                future_client.user().unfollow(mid).await
            } else {
                future_client.user().follow(mid).await
            }
            .map_err(|error| error.to_string())?;
            Ok::<(), String>(())
        };
        let weak = weak.clone();
        let state = state.clone();
        let toast = toast.clone();
        let _ = cx.app().spawn(future, move |cx, result| {
            if result.is_err() {
                return;
            }
            let Some(base) = weak.upgrade() else {
                return;
            };
            state.set(next);
            base.page.borrow_mut().user_following = Some((mid, next));
            notify_toast(cx.app(), &toast, if next { "已关注" } else { "已取消关注" });
            // Repaint the label in place, so the grid selection and the scroll
            // position survive the toggle.
            if let Some(label) = base.ui.detail.user_follow_label.borrow().clone() {
                label.set_text(if next { "已关注" } else { "关注" });
                label.fg(if next { theme.accent } else { theme.foreground });
            }
        });
    });
    Some(button)
}

/// The panel and the uploads both profile pages share.
fn profile_body(ctx: &App, profile: &Profile, theme: Theme, title: &str) {
    let profile_panel = titled_panel(&ctx.tui, theme, title).gap(1);
    profile_panel.add(
        &Text::new(&ctx.tui, format!("昵称  {}", profile.name))
            .bold()
            .fg(theme.accent),
    );
    profile_panel.add(&Text::new(&ctx.tui, format!("UID   {}", profile.uid)).fg(theme.foreground));
    profile_panel
        .add(&Text::new(&ctx.tui, format!("等级  Lv{}", profile.level)).fg(theme.foreground));
    profile_panel
        .add(&Text::new(&ctx.tui, format!("硬币  {:.1}", profile.coins)).fg(theme.foreground));
    profile_panel.add(&Text::new(&ctx.tui, format!("签名  {}", profile.sign)).fg(theme.muted));
    *ctx.ui.lists.profile_panel.borrow_mut() = Some(profile_panel.clone());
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

/// The settings tab: the startup choices, the border style, and the theme
/// cards.
fn render_settings(ctx: &App) {
    let app = &ctx.tui;
    let theme = app.theme();
    let panel = titled_panel(app, theme, " 设置 ").padding(1).gap(1);
    panel.add(&Text::new(app, "启动模式").bold().fg(theme.accent));
    panel.add(&mode_row(ctx, theme));
    panel.add(&Text::new(app, "导航位置").bold().fg(theme.accent));
    panel.add(&nav_row(ctx, theme));
    panel.add(&Text::new(app, "缓存时长").bold().fg(theme.accent));
    panel.add(&ttl_row(ctx, theme));
    panel.add(&Text::new(app, "mpv 后台").bold().fg(theme.accent));
    panel.add(&mpv_row(ctx, theme));
    panel.add(&Text::new(app, "边框样式").bold().fg(theme.accent));
    panel.add(&border_row(ctx, theme));
    panel.add(&Text::new(app, "主题").bold().fg(theme.accent));
    panel.add(&theme_grid(ctx, theme));
    *ctx.ui.lists.profile_panel.borrow_mut() = Some(panel.clone());
    // The cards need more rows than some terminals have, so the panel scrolls.
    let scroll = ScrollBox::new(app).grow(1.0).scrollbars(true);
    scroll.add(&panel);
    ctx.ui.layout.content.add(&scroll);
}

/// The startup layout row: border mode or borderless. Clicking flips it,
/// repaints the page, and saves the choice for the next launch.
fn mode_row(ctx: &App, theme: Theme) -> View {
    let app = &ctx.tui;
    let label = match ctx.ui.prefs.style_mode.get() {
        StyleMode::Border => "边框模式",
        StyleMode::Filled => "无边框模式",
    };
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, label).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let base = ctx.clone();
    row.on_click(move |_cx, _event| {
        let mode = match base.ui.prefs.style_mode.get() {
            StyleMode::Border => StyleMode::Filled,
            StyleMode::Filled => StyleMode::Border,
        };
        base.ui.prefs.style_mode.set(mode);
        let palettes = crate::theme::palettes();
        crate::ui::layouts::restyle(&base, palettes[base.ui.prefs.theme_index.get()], mode);
        base.save_settings();
    });
    row
}

/// The sidebar position row: left, top, right, bottom. Clicking it moves the
/// nav one place around the cycle and saves the choice; `z` walks the same
/// cycle without saving.
fn nav_row(ctx: &App, theme: Theme) -> View {
    let app = &ctx.tui;
    let label = match ctx.ui.prefs.nav_position.get() {
        NavPosition::Left => "左侧",
        NavPosition::Top => "顶部",
        NavPosition::Right => "右侧",
        NavPosition::Bottom => "底部",
    };
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, label).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let base = ctx.clone();
    row.on_click(move |_cx, _event| {
        let next = base.ui.prefs.nav_position.get().next();
        base.remember_nav_position(next);
        let palettes = crate::theme::palettes();
        crate::ui::layouts::restyle(
            &base,
            palettes[base.ui.prefs.theme_index.get()],
            base.ui.prefs.style_mode.get(),
        );
        base.save_settings();
    });
    row
}

/// The cache lifetime row: how long a page stays cached before it is fetched
/// again. Clicking it moves to the next choice, applies it to this session,
/// and saves it.
fn ttl_row(ctx: &App, theme: Theme) -> View {
    let app = &ctx.tui;
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, ttl_label(ctx.ui.prefs.ttl_minutes.get())).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let base = ctx.clone();
    row.on_click(move |_cx, _event| {
        let next = crate::settings::next_ttl(base.ui.prefs.ttl_minutes.get());
        base.ui.prefs.ttl_minutes.set(next);
        // The cache reads this, so the new lifetime applies right away and
        // not only after a restart.
        base.cache.set_ttl(u64::from(next) * 60);
        let palettes = crate::theme::palettes();
        crate::ui::layouts::restyle(
            &base,
            palettes[base.ui.prefs.theme_index.get()],
            base.ui.prefs.style_mode.get(),
        );
        base.save_settings();
    });
    row
}

/// The external player row: start mpv once in the background and drive it
/// over IPC, or start a one-shot mpv for each play. Clicking flips the choice,
/// applies it to this session, and saves it.
fn mpv_row(ctx: &App, theme: Theme) -> View {
    let app = &ctx.tui;
    let label = if ctx.ui.prefs.mpv_background.get() {
        "开启（后台常驻）"
    } else {
        "关闭（单次启动）"
    };
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, label).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let base = ctx.clone();
    row.on_click(move |_cx, _event| {
        let next = !base.ui.prefs.mpv_background.get();
        base.ui.prefs.mpv_background.set(next);
        if next {
            crate::external::start();
        }
        let palettes = crate::theme::palettes();
        crate::ui::layouts::restyle(
            &base,
            palettes[base.ui.prefs.theme_index.get()],
            base.ui.prefs.style_mode.get(),
        );
        base.save_settings();
    });
    row
}

/// `30` reads as "30 分钟", `120` as "2 小时".
fn ttl_label(minutes: u32) -> String {
    if minutes >= 60 && minutes.is_multiple_of(60) {
        format!("{} 小时", minutes / 60)
    } else {
        format!("{minutes} 分钟")
    }
}

/// The border style row: the name and a sample of the corners. Clicking it
/// cycles through the built-in styles and repaints the page in the new one.
fn border_row(ctx: &App, theme: Theme) -> View {
    let app = &ctx.tui;
    let style = crate::ui::style::border_style();
    let corners: String = style.chars()[..4]
        .iter()
        .map(|corner| format!("{corner} "))
        .collect();
    let label = Text::new(
        app,
        format!(
            "{}    {}",
            crate::ui::style::border_style_name(style),
            corners.trim_end()
        ),
    )
    .fg(theme.foreground);
    let row = View::new(app).row().padding_x(1);
    row.add(&label);

    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let base = ctx.clone();
    row.on_click(move |_cx, _event| {
        let next = crate::ui::style::next_border_style(crate::ui::style::border_style());
        crate::ui::style::set_border_style(next);
        let palettes = crate::theme::palettes();
        crate::ui::layouts::restyle(
            &base,
            palettes[base.ui.prefs.theme_index.get()],
            base.ui.prefs.style_mode.get(),
        );
        base.save_settings();
    });
    row
}

/// The theme cards, three to a row. Clicking one switches to that palette.
fn theme_grid(ctx: &App, theme: Theme) -> View {
    let app = &ctx.tui;
    let palettes = crate::theme::palettes();
    let grid = View::new(app).column().gap(1);
    for (row_index, chunk) in palettes.chunks(3).enumerate() {
        let row = View::new(app).row().gap(1);
        for (offset, palette) in chunk.iter().enumerate() {
            let index = row_index * 3 + offset;
            row.add(&theme_card(ctx, theme, index, palette));
        }
        grid.add(&row);
    }
    grid
}

/// One palette card: its name and a few of its colors. Border mode draws a
/// frame in the palette's own border colour and no fill; borderless mode
/// draws a filled chip instead, like every other panel.
fn theme_card(ctx: &App, theme: Theme, index: usize, palette: &crate::theme::Palette) -> View {
    let app = &ctx.tui;
    let selected = ctx.ui.prefs.theme_index.get() == index;
    let card = View::new(app)
        .width(Length::percent(31.0))
        .height(4)
        .padding_x(1)
        .column();
    if theme.filled() {
        card.border_sides(Sides::NONE).padding_y(1).bg(if selected {
            theme.highlight_bg
        } else {
            palette.surface
        });
    } else {
        card.border(crate::ui::style::border_style())
            .border_color(if selected {
                theme.focus
            } else {
                palette.border
            })
            .bg(Color::TRANSPARENT);
    }

    let name = View::new(app).row();
    name.add(&Text::new(app, if selected { "● " } else { "  " }).fg(palette.accent));
    name.add(
        &Text::new(app, palette.name)
            .fg(palette.text)
            .wrap(WrapMode::None)
            .truncate(true),
    );
    card.add(&name);

    let swatches = View::new(app).row().gap(1);
    for color in [palette.accent, palette.muted, palette.error] {
        swatches.add(&Text::new(app, "███").fg(color));
    }
    card.add(&swatches);

    let base = ctx.clone();
    card.on_click(move |_cx, _event| {
        if base.ui.prefs.theme_index.get() == index {
            return;
        }
        base.ui.prefs.theme_index.set(index);
        let palettes = crate::theme::palettes();
        crate::ui::layouts::restyle(&base, palettes[index], base.ui.prefs.style_mode.get());
        base.save_settings();
    });
    card
}
