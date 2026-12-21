//! The settings tab: the startup choices, the border style, and the theme
//! cards.

use crate::model::provider::Source;
use crate::settings::NavPosition;
use crate::settings::StyleMode;
use crate::theme::ThemeExt;
use crate::ui::context::ViewContext;
use crate::ui::state::Action;
use crate::ui::style::titled_panel;
use opentui::prelude::*;

/// The settings tab body.
pub(super) fn render_settings(ctx: &ViewContext) {
    let app = &ctx.tui;
    let theme = app.theme();
    let panel = titled_panel(app, theme, " 设置 ", ctx.ui.prefs.border.get())
        .padding(1)
        .gap(1);
    panel.add(&Text::new(app, "数据源").bold().fg(theme.accent));
    panel.add(&source_row(ctx, theme));
    panel.add(&Text::new(app, "启动模式").bold().fg(theme.accent));
    panel.add(&mode_row(ctx, theme));
    panel.add(&Text::new(app, "导航位置").bold().fg(theme.accent));
    panel.add(&nav_row(ctx, theme));
    panel.add(&Text::new(app, "缓存时长").bold().fg(theme.accent));
    panel.add(&ttl_row(ctx, theme));
    if ctx.capabilities.external_play {
        panel.add(&Text::new(app, "mpv 后台").bold().fg(theme.accent));
        panel.add(&mpv_row(ctx, theme));
    }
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

/// The content source row: cycles through the registered providers.
fn source_row(ctx: &ViewContext, theme: Theme) -> View {
    let app = &ctx.tui;
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, source_label(ctx.source)).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let actions = ctx.actions.clone();
    let next = match ctx.sources.iter().position(|source| *source == ctx.source) {
        Some(index) if !ctx.sources.is_empty() => ctx.sources[(index + 1) % ctx.sources.len()],
        _ => ctx.source,
    };
    row.on_click(move |_cx, _event| {
        let _ = actions.send(Action::SetSource(next));
    });
    row
}

/// The display name of a source in the settings tab.
fn source_label(source: Source) -> &'static str {
    match source {
        Source::Bilibili => "哔哩哔哩",
        Source::YouTube => "YouTube",
    }
}

/// The startup layout row: border mode or borderless.
fn mode_row(ctx: &ViewContext, theme: Theme) -> View {
    let app = &ctx.tui;
    let current = ctx.ui.prefs.style_mode.get();
    let label = match current {
        StyleMode::Border => "边框模式",
        StyleMode::Filled => "无边框模式",
    };
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, label).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let actions = ctx.actions.clone();
    let next = match current {
        StyleMode::Border => StyleMode::Filled,
        StyleMode::Filled => StyleMode::Border,
    };
    row.on_click(move |_cx, _event| {
        let _ = actions.send(Action::SetStyleMode(next));
    });
    row
}

/// The sidebar position row: left, top, right, bottom.
fn nav_row(ctx: &ViewContext, theme: Theme) -> View {
    let app = &ctx.tui;
    let current = ctx.ui.prefs.nav_position.get();
    let label = match current {
        NavPosition::Left => "左侧",
        NavPosition::Top => "顶部",
        NavPosition::Right => "右侧",
        NavPosition::Bottom => "底部",
    };
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, label).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let actions = ctx.actions.clone();
    let next = current.next();
    row.on_click(move |_cx, _event| {
        let _ = actions.send(Action::SetNavPosition(next));
    });
    row
}

/// The cache lifetime row.
fn ttl_row(ctx: &ViewContext, theme: Theme) -> View {
    let app = &ctx.tui;
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, ttl_label(ctx.ui.prefs.ttl_minutes.get())).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let actions = ctx.actions.clone();
    let next = crate::settings::next_ttl(ctx.ui.prefs.ttl_minutes.get());
    row.on_click(move |_cx, _event| {
        let _ = actions.send(Action::SetTtl(next));
    });
    row
}

/// The external player row.
fn mpv_row(ctx: &ViewContext, theme: Theme) -> View {
    let app = &ctx.tui;
    let current = ctx.ui.prefs.mpv_background.get();
    let label = if current {
        "开启（后台常驻）"
    } else {
        "关闭（单次启动）"
    };
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, label).fg(theme.foreground));
    let (hover, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);

    let actions = ctx.actions.clone();
    row.on_click(move |_cx, _event| {
        let _ = actions.send(Action::SetMpvBackground(!current));
    });
    row
}

/// 30 reads as "30 分钟", 120 as "2 小时".
fn ttl_label(minutes: u32) -> String {
    if minutes >= 60 && minutes.is_multiple_of(60) {
        format!("{} 小时", minutes / 60)
    } else {
        format!("{minutes} 分钟")
    }
}

/// The border style row: the name and a sample of the corners.
fn border_row(ctx: &ViewContext, theme: Theme) -> View {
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

    let actions = ctx.actions.clone();
    let next = crate::ui::style::border_kind(crate::ui::style::next_border_style(style));
    row.on_click(move |_cx, _event| {
        let _ = actions.send(Action::SetBorderStyle(next));
    });
    row
}

/// The theme cards, three to a row.
fn theme_grid(ctx: &ViewContext, theme: Theme) -> View {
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

/// One palette card: its name and a few of its colors.
fn theme_card(
    ctx: &ViewContext,
    theme: Theme,
    index: usize,
    palette: &crate::theme::Palette,
) -> View {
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

    let actions = ctx.actions.clone();
    card.on_click(move |_cx, _event| {
        let _ = actions.send(Action::SetTheme(index));
    });
    card
}
