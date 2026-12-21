//! The settings tab: the startup choices, the border style, and the theme
//! cards.

use crate::App;
use crate::settings::NavPosition;
use crate::settings::StyleMode;
use crate::theme::ThemeExt;
use crate::ui::style::titled_panel;
use opentui::prelude::*;

/// The settings tab body.
pub(super) fn render_settings(ctx: &App) {
    render_settings_inner(ctx);
}

/// The settings tab: the startup choices, the border style, and the theme
/// cards.
fn render_settings_inner(ctx: &App) {
    let app = &ctx.tui;
    let theme = app.theme();
    let panel = titled_panel(app, theme, " 设置 ", ctx.ui.prefs.border.get())
        .padding(1)
        .gap(1);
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
        base.set_cache_ttl(next);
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
    let style = ctx.ui.prefs.border.get();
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
        let next = crate::ui::style::next_border_style(base.ui.prefs.border.get());
        base.ui.prefs.border.set(next);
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
        card.border(ctx.ui.prefs.border.get())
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
