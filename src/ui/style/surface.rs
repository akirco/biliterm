//! Panels, overlays, input fields, and sort tabs.

use crate::theme::ThemeExt;
use opentui::prelude::*;

/// How dark the page goes behind a dialog.
pub(crate) const DIALOG_MASK_OPACITY: f32 = 0.45;

pub(crate) fn outer_panel(app: &App, theme: Theme) -> View {
    let view = View::new(app);
    style_outer_panel(&view, theme);
    view
}

pub(crate) fn style_outer_panel(view: &View, theme: Theme) {
    view.bg(theme.background);
}

pub(crate) fn panel(app: &App, theme: Theme, border: BorderStyle) -> View {
    let view = View::new(app);
    style_panel(&view, theme, border);
    view
}

/// A panel with a title and inner padding: the box most pages start from.
pub(crate) fn titled_panel(app: &App, theme: Theme, title: &str, border: BorderStyle) -> View {
    panel(app, theme, border).title(title).padding(1).column()
}

/// A frame where the page has borders, a raised block where it does not.
pub(crate) fn style_panel(view: &View, theme: Theme, border: BorderStyle) {
    if !theme.is_filled() {
        view.border(border)
            .border_color(theme.border)
            .bg(Color::TRANSPARENT);
    } else {
        // Borderless mode: panels and buttons sit on the page background as
        // raised blocks, so they read as separate surfaces.
        view.border_sides(Sides::NONE).bg(theme.surface);
    }
}

/// A dialog frame: a real border in border mode, a bare box in filled mode.
/// The fill belongs to the inner box, so the border ring shows the dimmed page
/// instead of a filled band.
pub(crate) fn style_dialog_panel(view: &View, theme: Theme, border: BorderStyle) {
    if !theme.is_filled() {
        view.border(border)
            .border_color(theme.border)
            .bg(Color::TRANSPARENT);
    } else {
        view.border_sides(Sides::NONE).bg(Color::TRANSPARENT);
    }
}

/// The fill of a floating panel (a dialog). The page color where there is one,
/// otherwise the elevated input color: a dialog must hide what is behind it,
/// and in border mode nothing else in the palette is opaque.
pub(crate) fn overlay_fill(theme: Theme) -> Color {
    if theme.is_filled() {
        theme.background
    } else {
        theme.input_bg
    }
}

/// The toast floats over the page, so it takes the panel style except for the
/// fill: in borderless mode it uses the page's own color, which stands out
/// against the surface-colored panels it covers.
///
/// The border is what insets the text in border mode, so borderless mode has
/// to give the text a row above and below and a little more room on the sides
/// itself. Both branches set the padding, so a theme switch swaps the two.
pub(crate) fn style_toast(view: &View, text: &Text, theme: Theme, border: BorderStyle) {
    if !theme.is_filled() {
        view.border(border)
            .border_color(theme.border)
            .bg(Color::TRANSPARENT)
            .padding_x(2)
            .padding_y(0);
    } else {
        view.border_sides(Sides::NONE)
            .bg(theme.background)
            .padding_x(3)
            .padding_y(1);
    }
    text.fg(theme.foreground);
}

/// The tooltip is a compact floating label: a frame where the page has
/// borders, a bare block where it does not, always on an opaque fill so the
/// text behind it does not bleed through. Both modes occupy the same box; only
/// the frame differs, so the border mode's padding moves into the bare block.
pub(crate) fn style_tooltip(view: &View, text: &Text, theme: Theme, border: BorderStyle) {
    if !theme.is_filled() {
        view.border(border)
            .border_color(theme.border)
            .bg(overlay_fill(theme))
            .padding_x(1)
            .padding_y(0);
    } else {
        view.border_sides(Sides::NONE)
            .bg(overlay_fill(theme))
            .padding_x(2)
            .padding_y(1);
    }
    text.fg(theme.foreground);
}

/// Vertical gap between stacked blocks: borderless mode needs it because
/// the blocks have no borders to separate them.
pub(crate) fn stack_gap(theme: Theme) -> u32 {
    if !theme.is_filled() { 0 } else { 1 }
}

/// The box a text field sits in: a framed row where the page has borders, a
/// filled field with a row of space around it where it does not. The pair is
/// (what the page adds, the box the field goes in).
pub(crate) fn input_box(
    app: &App,
    theme: Theme,
    title: Option<&str>,
    border: BorderStyle,
) -> (View, View) {
    if !theme.is_filled() {
        let view = panel(app, theme, border).height(3).padding_x(1).row();
        if let Some(title) = title {
            view.title(title);
        }
        (view.clone(), view)
    } else {
        let field = View::new(app)
            .width(Length::percent(100.0))
            .height(3)
            .bg(theme.input_bg)
            .row()
            .padding_x(1);
        let holder = View::new(app).padding(1).column();
        holder.add(&field);
        (holder, field)
    }
}

/// A field in border mode paints no background of its own: the frame is the
/// field, so the page shows through like it does in every other box.
pub(crate) fn style_input(input: &Input, theme: Theme) {
    if !theme.is_filled() {
        input
            .colors(theme.foreground, Color::TRANSPARENT)
            .focused_colors(theme.foreground, Color::TRANSPARENT);
    }
}

/// Style a sort tab: the label and the underline under it.
pub(crate) fn style_sort_tab(label: &Text, underline: &Text, active: bool, theme: Theme) {
    label.fg(if active { theme.accent } else { theme.muted });
    underline.fg(if active {
        theme.accent
    } else {
        Color::TRANSPARENT
    });
}
