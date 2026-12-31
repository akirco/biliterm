//! Pointer-hover registration and the colours it paints.

use crate::theme::ThemeExt;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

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
    use crate::domain::model::preferences::StyleMode;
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
}
