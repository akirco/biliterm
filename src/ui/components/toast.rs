//! The transient notice in the top right corner.

use crate::ui::state::Ui;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// The toast floating in the top right corner.
#[derive(Clone)]
pub(crate) struct Toast {
    pub view: View,
    pub text: Text,
    pub timer: Rc<RefCell<Option<TimerId>>>,
}

/// How long a notice stays on screen.
const TOAST_LIFETIME: Duration = Duration::from_millis(3600);

/// Show a toast in the top right corner for a couple of seconds.
pub(crate) fn notify(app: &App, ui: &Ui, message: &str) {
    notify_toast(app, &ui.toast, message);
}

/// Show a toast through the handles alone, so a player handler can use it
/// without holding the whole `Ui`.
pub(crate) fn notify_toast(app: &App, toast: &Toast, message: &str) {
    toast.text.set_text(message);
    toast.view.visible(true);
    if let Some(timer) = toast.timer.borrow_mut().take() {
        app.cancel_timer(timer);
    }
    let view = toast.view.clone();
    let timer = app.set_timeout(TOAST_LIFETIME, move |_cx| {
        view.visible(false);
    });
    *toast.timer.borrow_mut() = Some(timer);
}

#[cfg(test)]
mod tests {
    use crate::settings::StyleMode;
    use crate::theme;
    use crate::ui::components::toast::notify;
    use crate::ui::layouts::build;
    use opentui::prelude::*;
    use opentui::testing::TestApp;

    /// The toast floats over the page, so it takes the panel style: a frame
    /// where the page has borders, a filled block where it does not.
    #[test]
    fn the_toast_takes_the_panel_style() {
        // Border mode: the text sits inside a frame.
        let app = TestApp::new(120, 34);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let ui = build(&app, theme, StyleMode::Border, BorderStyle::Single);
        notify(&app, &ui, "已关注");
        let capture = app.render();
        let index = capture
            .cells
            .iter()
            .position(|cell| cell.symbol == "已")
            .expect("toast text") as u32;
        let (x, y) = (index % capture.width, index / capture.width);
        let above = capture.cell(x, y - 1).expect("cell above the text");
        let frame = BorderStyle::Single.chars();
        assert!(
            above.symbol == frame[4].to_string() || above.symbol == frame[0].to_string(),
            "the toast should be framed in border mode, got {:?}",
            above.symbol
        );

        // Borderless mode: no frame, but a fill that stands out from the page.
        // Palette 1 has distinct page and surface colors; palette 0 uses the
        // same indexed color for both, so it cannot show the difference.
        let app = TestApp::new(120, 34);
        let theme = theme::palettes()[1].theme(StyleMode::Filled);
        let ui = build(&app, theme, StyleMode::Filled, BorderStyle::Single);
        notify(&app, &ui, "已关注");
        let capture = app.render();
        let index = capture
            .cells
            .iter()
            .position(|cell| cell.symbol == "已")
            .expect("toast text");
        let inside = &capture.cells[index];
        // The page's own color, not the surface the cards and panels use:
        // the toast floats over those, so it has to stand out from them.
        assert_eq!(
            inside.bg, theme.background,
            "the toast should use the page background: {:?}",
            inside.bg
        );
        assert_ne!(theme.background, theme.surface);
    }

    /// Borderless mode has no border to inset the text, so the toast pads
    /// itself: one row above and below.
    #[test]
    fn the_borderless_toast_pads_above_and_below() {
        let app = TestApp::new(120, 34);
        let theme = theme::palettes()[1].theme(StyleMode::Filled);
        let ui = build(&app, theme, StyleMode::Filled, BorderStyle::Single);
        notify(&app, &ui, "已关注");

        let capture = app.render();
        let rect = ui.toast.view.rect();
        assert_eq!(rect.height, 3.0, "one row of padding above and below");
        let index = capture
            .cells
            .iter()
            .position(|cell| cell.symbol == "已")
            .expect("toast text") as u32;
        let (x, y) = (index % capture.width, index / capture.width);
        for row in [y - 1, y + 1] {
            let cell = capture.cell(x, row).expect("padding row");
            assert_eq!(
                cell.bg, theme.background,
                "the padding row should carry the toast fill: {row}"
            );
        }
    }
}
