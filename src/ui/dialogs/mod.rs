//! The modal dialogs: the shortcut sheet and the QR login gate.
//!
//! OpenTUI has no dialog widget, so both are a full-screen absolute overlay
//! that dims the page and centers a bordered panel. That frame is built here;
//! each dialog only fills the body with its own pieces.

use crate::ui::style::{DIALOG_MASK_OPACITY, overlay_fill, style_dialog_panel};
use opentui::prelude::*;

pub(crate) mod help;
pub(crate) mod login;

use help::HelpDialog;
use login::LoginDialog;

/// The modal dialogs, built once and hidden until needed.
#[derive(Clone)]
pub(crate) struct Dialogs {
    pub login: LoginDialog,
    pub help: HelpDialog,
}

/// The three pieces a dialog draws on: the overlay that owns the mask and the
/// panel, the bordered panel, and the padded inner box that carries the fill.
pub(crate) struct Frame {
    pub overlay: View,
    pub panel: View,
    pub inner: View,
}

/// Build a centered modal frame and add it, hidden, to the root.
///
/// `width` is the panel's fixed width; `z_index` orders it above the other
/// overlays. The border sits on the panel and the fill on an inner box, so the
/// border ring shows the dimmed page instead of a filled band.
pub(crate) fn frame(
    app: &App,
    theme: Theme,
    width: f32,
    z_index: i32,
    border: BorderStyle,
) -> Frame {
    let overlay = View::new(app)
        .absolute()
        .z_index(z_index)
        .width(Length::percent(100.0))
        .height(Length::percent(100.0))
        .align_items(Align::Center)
        .justify(Justify::Center);
    // A dim mask first, then the dialog above it: the page stays visible but
    // recedes, and the dialog reads as a floating card.
    let mask = View::new(app)
        .absolute()
        .width(Length::percent(100.0))
        .height(Length::percent(100.0))
        .bg(Color::BLACK)
        .opacity(DIALOG_MASK_OPACITY);
    overlay.add(&mask);
    let panel = View::new(app).column().width(width);
    style_dialog_panel(&panel, theme, border);
    let inner = View::new(app).padding(1).column().bg(overlay_fill(theme));
    panel.add(&inner);
    overlay.add(&panel);
    overlay.visible(false);
    app.root().add(&overlay);
    Frame {
        overlay,
        panel,
        inner,
    }
}
