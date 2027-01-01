//! The settings tab: the startup choices, the border style, and the theme
//! cards.

use crate::context::ViewContext;
use crate::style::titled_panel;
use biliterm_core::action::Action;
use biliterm_core::model::preferences::SidebarPosition;
use biliterm_core::model::preferences::StyleMode;
use biliterm_theme::ThemeExt;
use opentui::prelude::*;

/// The settings tab body.
pub fn render_settings(ctx: &ViewContext) {
    let app = &ctx.tui;
    let theme = app.theme();
    let panel = titled_panel(app, theme, " 设置 ", ctx.ui.appearance.border())
        .padding(1)
        .gap(1);
    panel.add(&Text::new(app, "启动模式").bold().fg(theme.accent));
    panel.add(&mode_row(ctx, theme));
    panel.add(&Text::new(app, "导航位置").bold().fg(theme.accent));
    panel.add(&sidebar_row(ctx, theme));
    panel.add(&Text::new(app, "缓存时长").bold().fg(theme.accent));
    panel.add(&ttl_row(ctx, theme));
    if ctx.capabilities.external_play {
        panel.add(&Text::new(app, "mpv 后台").bold().fg(theme.accent));
        panel.add(&mpv_row(ctx, theme));
    }
    if ctx.capabilities.download {
        panel.add(&Text::new(app, "并行下载").bold().fg(theme.accent));
        panel.add(&parallel_row(ctx, theme));
    }
    panel.add(&Text::new(app, "边框样式").bold().fg(theme.accent));
    panel.add(&border_row(ctx, theme));
    panel.add(&Text::new(app, "主题").bold().fg(theme.accent));
    panel.add(&theme_grid(ctx, theme));
    *ctx.ui.slots.profile_panel.borrow_mut() = Some(panel.clone());
    // The cards need more rows than some terminals have, so the panel scrolls.
    let scroll = ScrollBox::new(app).grow(1.0).scrollbars(true);
    scroll.add(&panel);
    *ctx.ui.slots.notice_scroll.borrow_mut() = Some(scroll.clone());
    ctx.ui.layout.content.add(&scroll);
}

/// One clickable settings row: its current label, the hover highlight, and
/// the action clicking it sends.
fn setting_row(ctx: &ViewContext, theme: Theme, label: String, action: Action) -> View {
    let app = &ctx.tui;
    let row = View::new(app).row().padding_x(1);
    row.add(&Text::new(app, label).fg(theme.foreground));
    let (hover, _) = crate::style::hover_colors(theme);
    crate::style::hover(row.clone(), hover, Color::TRANSPARENT, &ctx.ui.hover);
    let action_sender = ctx.action_sender.clone();
    row.on_click(move |_cx, _event| {
        let _ = action_sender.send(action.clone());
    });
    row
}

/// The startup layout row: border mode or borderless.
fn mode_row(ctx: &ViewContext, theme: Theme) -> View {
    let current = ctx.settings.style_mode;
    let label = match current {
        StyleMode::Border => "边框模式",
        StyleMode::Filled => "无边框模式",
    };
    let next = match current {
        StyleMode::Border => StyleMode::Filled,
        StyleMode::Filled => StyleMode::Border,
    };
    setting_row(ctx, theme, label.to_string(), Action::SetStyleMode(next))
}

/// The sidebar position row: left, top, right, bottom.
fn sidebar_row(ctx: &ViewContext, theme: Theme) -> View {
    let current = ctx.settings.sidebar_position;
    let label = match current {
        SidebarPosition::Left => "左侧",
        SidebarPosition::Top => "顶部",
        SidebarPosition::Right => "右侧",
        SidebarPosition::Bottom => "底部",
    };
    setting_row(
        ctx,
        theme,
        label.to_string(),
        Action::SetSidebarPosition(current.next()),
    )
}

/// The cache lifetime row.
fn ttl_row(ctx: &ViewContext, theme: Theme) -> View {
    let current = ctx.settings.ttl_minutes;
    setting_row(
        ctx,
        theme,
        ttl_label(current),
        Action::SetTtl(biliterm_core::model::preferences::next_ttl(current)),
    )
}

/// The external player row.
fn mpv_row(ctx: &ViewContext, theme: Theme) -> View {
    let current = ctx.settings.mpv_background;
    let label = if current {
        "开启（后台常驻）"
    } else {
        "关闭（单次启动）"
    };
    setting_row(
        ctx,
        theme,
        label.to_string(),
        Action::SetMpvBackground(!current),
    )
}

/// The download concurrency row: 1, 3, 5, or 7 at a time.
fn parallel_row(ctx: &ViewContext, theme: Theme) -> View {
    let current = ctx.settings.download_parallel;
    setting_row(
        ctx,
        theme,
        format!("{current} 个"),
        Action::SetDownloadParallel(biliterm_core::model::preferences::next_download_parallel(
            current,
        )),
    )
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
    let style = ctx.ui.appearance.border();
    let corners: String = style.chars()[..4]
        .iter()
        .map(|corner| format!("{corner} "))
        .collect();
    let label = format!(
        "{}    {}",
        crate::style::border_style_name(style),
        corners.trim_end()
    );
    let next = crate::style::border_kind(crate::style::next_border_style(style));
    setting_row(ctx, theme, label, Action::SetBorderStyle(next))
}

/// The theme cards, three to a row.
fn theme_grid(ctx: &ViewContext, theme: Theme) -> View {
    let app = &ctx.tui;
    let palettes = biliterm_theme::palettes();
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
    palette: &biliterm_theme::Palette,
) -> View {
    let app = &ctx.tui;
    let selected = ctx.settings.theme_index == index;
    let card = View::new(app)
        .width(Length::percent(31.0))
        .height(4)
        .padding_x(1)
        .column();
    if theme.is_filled() {
        card.border_sides(Sides::NONE).padding_y(1).bg(if selected {
            theme.highlight_bg
        } else {
            palette.surface
        });
    } else {
        card.border(ctx.ui.appearance.border())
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

    let action_sender = ctx.action_sender.clone();
    card.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::SetTheme(index));
    });
    card
}
