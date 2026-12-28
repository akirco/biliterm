//! Panel and overlay styling shared by the pages, the toast, and the dialogs.

use crate::settings::BorderKind;
use crate::theme::ThemeExt;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// How dark the page goes behind a dialog.
pub(crate) const DIALOG_MASK_OPACITY: f32 = 0.45;

/// The four built-in styles, in the order the settings row cycles them.
pub(crate) const BORDER_STYLES: [BorderStyle; 4] = [
    BorderStyle::Single,
    BorderStyle::Double,
    BorderStyle::Rounded,
    BorderStyle::Heavy,
];

/// The style after `style` in [`BORDER_STYLES`], wrapping around.
pub(crate) fn next_border_style(style: BorderStyle) -> BorderStyle {
    let index = BORDER_STYLES.iter().position(|s| *s == style).unwrap_or(0);
    BORDER_STYLES[(index + 1) % BORDER_STYLES.len()]
}

/// The settings page's name for a style.
pub(crate) fn border_style_name(style: BorderStyle) -> &'static str {
    match style {
        BorderStyle::Single => "单线",
        BorderStyle::Double => "双线",
        BorderStyle::Rounded => "圆角",
        BorderStyle::Heavy => "粗线",
    }
}

/// The style a saved [`BorderKind`] asks for.
pub(crate) fn border_style_of(kind: BorderKind) -> BorderStyle {
    match kind {
        BorderKind::Single => BorderStyle::Single,
        BorderKind::Double => BorderStyle::Double,
        BorderKind::Rounded => BorderStyle::Rounded,
        BorderKind::Heavy => BorderStyle::Heavy,
    }
}

/// The saved name of the style in use.
pub(crate) fn border_kind(style: BorderStyle) -> BorderKind {
    match style {
        BorderStyle::Single => BorderKind::Single,
        BorderStyle::Double => BorderKind::Double,
        BorderStyle::Rounded => BorderKind::Rounded,
        BorderStyle::Heavy => BorderKind::Heavy,
    }
}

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
    if !theme.filled() {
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
    if !theme.filled() {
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
    if theme.filled() {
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
    if !theme.filled() {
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
    if !theme.filled() {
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
    if !theme.filled() { 0 } else { 1 }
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
    if !theme.filled() {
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
    if !theme.filled() {
        input
            .colors(theme.foreground, Color::TRANSPARENT)
            .focused_colors(theme.foreground, Color::TRANSPARENT);
    }
}

/// Style a sort tab: the label and the underline under it.
pub(super) fn style_sort_tab(label: &Text, underline: &Text, active: bool, theme: Theme) {
    label.fg(if active { theme.accent } else { theme.muted });
    underline.fg(if active {
        theme.accent
    } else {
        Color::TRANSPARENT
    });
}

/// The background a clickable block takes while the pointer is over it, and
/// the one it goes back to.
pub(crate) fn hover_colors(theme: Theme) -> (Color, Color) {
    if theme.filled() {
        (theme.highlight_bg, theme.surface)
    } else {
        // Border mode paints nothing itself, so the hover uses the border
        // color as a background band: it is the one tone that reads on every
        // palette, and the icon buttons already hover with it.
        (theme.border, Color::TRANSPARENT)
    }
}

/// The background a small clickable thing (an icon button, a name) takes under
/// the pointer: the border tone in border mode, the highlight in filled mode.
/// Idle is transparent, so the card or panel behind it shows through.
pub(crate) fn action_hover(theme: Theme) -> (Color, Color) {
    if theme.filled() {
        (theme.highlight_bg, Color::TRANSPARENT)
    } else {
        (theme.border, Color::TRANSPARENT)
    }
}

/// Give a clickable view a background while the pointer is over it, so a
/// button answers the mouse before it is clicked.
///
/// The slot owns the view: the handler holds a Weak to the slot instead of
/// capturing the view it is registered on. A handler that captured its own
/// view would keep it, and its text, alive after the page was replaced.
pub(crate) fn hover(
    view: View,
    hover_color: Color,
    idle: Color,
    slot: &Rc<RefCell<Vec<View>>>,
) -> View {
    on_hover(view, slot, move |view, entered| {
        view.bg(if entered { hover_color } else { idle });
    })
}

/// Like hover(), but the paint callback runs with the app's current theme
/// on every hover event. Use it for views that survive a theme switch (the
/// cards inside a grid), where colours captured at build time would stay those
/// of the old palette.
pub(crate) fn hover_live(
    view: View,
    slot: &Rc<RefCell<Vec<View>>>,
    paint: impl Fn(&View, bool, Theme) + 'static,
) -> View {
    let index = {
        let mut views = slot.borrow_mut();
        views.push(view.clone());
        views.len() - 1
    };
    let weak = Rc::downgrade(slot);
    view.on_hover(move |cx, entered| {
        if let Some(views) = weak.upgrade() {
            let theme = cx.app().theme();
            if let Some(view) = views.borrow().get(index) {
                paint(view, entered, theme);
            }
        }
    });
    view
}

/// Light up the border instead of the background. Border mode has no fill to
/// change, so a framed button answers the pointer on its frame.
pub(crate) fn hover_border(
    view: View,
    hover_color: Color,
    idle: Color,
    slot: &Rc<RefCell<Vec<View>>>,
) -> View {
    on_hover(view, slot, move |view, entered| {
        view.border_color(if entered { hover_color } else { idle });
    })
}

/// The shared half of the two hovers: register the handler on `view` and let
/// it find the view through `slot`, so the handler never owns the view it is
/// registered on.
pub(crate) fn on_hover(
    view: View,
    slot: &Rc<RefCell<Vec<View>>>,
    paint: impl Fn(&View, bool) + 'static,
) -> View {
    on_hover_index(view, slot, move |views, index, entered| {
        if let Some(view) = views.get(index) {
            paint(view, entered);
        }
    })
}

/// Register the hover, but hand the handler the whole slot and its own index:
/// a list that moves one highlight between its rows needs to reach the other
/// rows too. The handler still holds only a `Weak` to the slot, so it never
/// owns the views.
pub(crate) fn on_hover_index(
    view: View,
    slot: &Rc<RefCell<Vec<View>>>,
    paint: impl Fn(&[View], usize, bool) + 'static,
) -> View {
    let index = {
        let mut views = slot.borrow_mut();
        views.push(view.clone());
        views.len() - 1
    };
    let weak = Rc::downgrade(slot);
    view.on_hover(move |_cx, entered| {
        if let Some(views) = weak.upgrade() {
            paint(&views.borrow(), index, entered);
        }
    });
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::StyleMode;
    use crate::theme;
    use opentui::testing::TestApp;

    /// A clickable view takes the hover color under the pointer and its own
    /// background again when the pointer leaves.
    #[test]
    fn hover_paints_and_clears_the_background() {
        let app = TestApp::new(40, 10);
        let theme = theme::palettes()[1].theme(StyleMode::Filled);
        let slot = Rc::new(RefCell::new(Vec::new()));
        let view = View::new(&app).width(10).height(1);
        app.root().add(&view);
        hover(view, theme.highlight_bg, Color::TRANSPARENT, &slot);

        let before = app.render().cell(0, 0).expect("cell").bg;
        app.hover(1, 0);
        let after = app.render().cell(0, 0).expect("cell").bg;
        assert_eq!(after, theme.highlight_bg, "hover should repaint the view");

        app.hover(20, 5);
        let back = app.render().cell(0, 0).expect("cell").bg;
        assert_eq!(back, before, "leaving restores the idle background");
    }

    /// Border mode has no fills, so the hover band uses the border colour.
    #[test]
    fn border_mode_hovers_with_the_border_color() {
        let app = TestApp::new(40, 10);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let slot = Rc::new(RefCell::new(Vec::new()));
        let view = View::new(&app).width(10).height(1);
        app.root().add(&view);
        let (hover_color, idle) = hover_colors(theme);
        assert_eq!(hover_color, theme.border);
        hover(view, hover_color, idle, &slot);

        app.render();
        app.hover(1, 0);
        assert_eq!(
            app.render().cell(0, 0).expect("cell").bg,
            theme.border,
            "the hover should paint the border colour"
        );
    }

    #[test]
    fn the_border_styles_cycle_through_all_four_and_wrap() {
        let mut style = BorderStyle::Single;
        let mut seen = vec![style];
        for _ in 0..3 {
            style = next_border_style(style);
            seen.push(style);
        }
        assert_eq!(
            seen,
            vec![
                BorderStyle::Single,
                BorderStyle::Double,
                BorderStyle::Rounded,
                BorderStyle::Heavy
            ]
        );
        assert_eq!(next_border_style(BorderStyle::Heavy), BorderStyle::Single);
    }

    #[test]
    fn every_border_style_has_a_name() {
        for style in BORDER_STYLES {
            assert!(!border_style_name(style).is_empty());
        }
    }
}
