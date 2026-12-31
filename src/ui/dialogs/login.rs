//! The login dialog: a centered QR panel that the controller shows and hides.
//!
//! The attempt itself, polling, and cookie handling live in `app::login`; this
//! module only draws the dialog and updates its status line.

use super::{Frame, frame};
use crate::ui::sizes::LOGIN_WIDTH;
use crate::ui::state::Ui;
use crate::ui::style::{overlay_fill, style_dialog_panel};
use opentui::prelude::*;

/// The QR login dialog: a centered panel over the page, hidden by default.
#[derive(Clone)]
pub(crate) struct LoginDialog {
    pub overlay: View,
    pub panel: View,
    /// The fill of the panel; the border ring around it stays transparent.
    pub inner: View,
    pub qr: Text,
    pub status: Text,
    pub hint: Text,
}

/// Build the dialog once at startup; it stays hidden until it is needed.
pub(crate) fn dialog(app: &App, theme: Theme, border: BorderStyle) -> LoginDialog {
    let Frame {
        overlay,
        panel,
        inner,
    } = frame(app, theme, LOGIN_WIDTH, 200, border);
    // The panel is a fixed share of the screen and the code sits centered in
    // it; the body fills the panel so the fill covers the whole box.
    panel
        .width(Length::percent(60.0))
        .height(Length::percent(95.0));
    let inner = inner
        .width(Length::percent(100.0))
        .height(Length::percent(100.0))
        .padding_x(2)
        .padding_y(0)
        .gap(0)
        .align_items(Align::Center)
        .justify(Justify::Center);
    let qr = Text::new(app, "").fg(theme.foreground).wrap(WrapMode::None);
    let status = Text::new(app, "正在获取二维码…").fg(theme.muted);
    let hint = Text::new(app, "Esc 取消 · r 重新获取二维码").fg(theme.muted);
    inner.add(&qr).add(&status).add(&hint);
    LoginDialog {
        overlay,
        panel,
        inner,
        qr,
        status,
        hint,
    }
}

/// Re-apply the palette after a theme switch.
pub(crate) fn style(ui: &Ui, theme: Theme) {
    style_dialog_panel(&ui.dialogs.login.panel, theme, ui.appearance.border());
    ui.dialogs.login.inner.bg(overlay_fill(theme));
    ui.dialogs.login.qr.fg(theme.foreground);
    ui.dialogs.login.status.fg(theme.muted);
    ui.dialogs.login.hint.fg(theme.muted);
}

/// Whether the dialog is on screen.
pub(crate) fn is_open(ui: &Ui) -> bool {
    ui.dialogs.login.overlay.is_visible()
}

/// The colour of a status line.
#[derive(Clone, Copy)]
pub(crate) enum Tone {
    Muted,
    Accent,
    Error,
}

fn clear_code(ui: &Ui) {
    ui.dialogs.login.qr.set_text("");
    ui.dialogs.login.qr.height(0);
}

fn paint_status(ui: &Ui, theme: Theme, text: &str, tone: Tone) {
    let color = match tone {
        Tone::Muted => theme.muted,
        Tone::Accent => theme.accent,
        Tone::Error => theme.error,
    };
    ui.dialogs.login.status.set_text(text).fg(color);
}

/// Show the dialog with an empty code and the waiting-for-QR status.
pub(crate) fn begin(ui: &Ui, theme: Theme) {
    clear_code(ui);
    paint_status(ui, theme, "正在获取二维码…", Tone::Muted);
    ui.dialogs.login.overlay.visible(true);
}

/// Hide the dialog and clear its code.
pub(crate) fn hide(ui: &Ui, theme: Theme) {
    ui.dialogs.login.overlay.visible(false);
    clear_code(ui);
    paint_status(ui, theme, "", Tone::Muted);
}

/// Replace the status line and clear the code.
pub(crate) fn status(ui: &Ui, theme: Theme, text: &str, tone: Tone) {
    clear_code(ui);
    paint_status(ui, theme, text, tone);
}

/// Draw the login URL as dense unicode blocks: two QR rows per text row, so
/// the code fits a terminal cell grid.
///
/// The panel is sized from the art: a QR that is wider than the panel would be
/// clipped, and a clipped QR cannot be scanned.
pub(crate) fn show_qr(login: &LoginDialog, url: &str) -> bool {
    let Ok(code) =
        qrcode::QrCode::with_error_correction_level(url.as_bytes(), qrcode::types::EcLevel::L)
    else {
        return false;
    };
    let art = code
        .render::<qrcode::render::unicode::Dense1x2>()
        .quiet_zone(false)
        .build();
    let rows = art.lines().count() as u32;
    login.qr.set_text(art);
    login.qr.height(rows);
    true
}

/// Draw the QR code and update the status line to match.
pub(crate) fn show_code(ui: &Ui, theme: Theme, url: &str) {
    if show_qr(&ui.dialogs.login, url) {
        paint_status(ui, theme, "等待扫码…", Tone::Muted);
    } else {
        status(ui, theme, "二维码生成失败，按 r 重试", Tone::Error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::preferences::StyleMode;
    use crate::theme;
    use opentui::testing::TestApp;

    /// The dialog is a hand-built overlay, so this checks it really lands in
    /// the middle of the screen, shows the QR art, and clips neither.
    #[test]
    fn dialog_renders_centered_over_the_page() {
        let app = TestApp::new(90, 32);
        let palette = theme::palettes()[0];
        let theme = palette.theme(StyleMode::Border);
        let ui = dialog(&app, theme, opentui::prelude::BorderStyle::Single);
        ui.overlay.visible(true);
        // Before the QR arrives the dialog shows a status line and no art.
        let early = app.render();
        assert!(early.text().contains("正在获取二维码…"));
        let url =
            "https://passport.bilibili.com/h5-app/passport/login/scan?qrcode_key=0123456789abcdef";
        assert!(show_qr(&ui, url), "the QR should encode");
        ui.status.set_text("等待扫码…");

        let frame = app.render();
        let screen = frame.text();
        println!("{screen}");

        assert!(screen.contains("等待扫码…"), "status is missing");
        assert!(screen.contains("Esc 取消"), "hint is missing");

        // Every QR row is drawn in full: a clipped code cannot be scanned.
        let art = ui.qr.text();
        for line in art.lines().filter(|line| !line.trim().is_empty()) {
            assert!(screen.contains(line), "a QR row was clipped: {line}");
        }

        // Centered: the panel is inset from the left edge and from the top.
        let frame = opentui::prelude::BorderStyle::Single.chars();
        let top_row = screen
            .lines()
            .position(|line| line.contains(frame[0]))
            .expect("panel frame");
        assert!(top_row > 0 && top_row < 8, "top row {top_row}");
        let top_line = screen.lines().nth(top_row).unwrap();
        assert!(
            !top_line.starts_with(frame[0]),
            "the panel starts at column 0"
        );

        // The whole panel fits the viewport, bottom border included.
        assert!(screen.contains(frame[2]), "the bottom border was cut off");
    }
}
