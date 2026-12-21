//! The login gate: a QR dialog, and the attempt behind it.
//!
//! 推荐 and 热门 are public; every other page, and every action that writes to
//! the account (点赞 / 投币 / 收藏 / 评论), needs a logged-in user. When one of
//! those is used without a session the app shows the QR dialog: scanning it in
//! the Bilibili app signs in, the cookies are written to the shared `bili`
//! cookie file, and the page the user asked for opens by itself.

use super::{Frame, frame};
use crate::app::login::LoginState;
use crate::cache::Cache;
use crate::r#const::LOGIN_WIDTH;
use crate::ui::components::toast::notify;
use crate::ui::state::{Action, LoginUi, Ui};
use crate::ui::style::{overlay_fill, style_dialog_panel};
use bili::BiliClient;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long one QR code stays usable.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(180);
/// How often the login status is polled.
const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Build the dialog once at startup; it stays hidden until it is needed.
pub(crate) fn dialog(app: &App, theme: Theme) -> LoginUi {
    let Frame {
        overlay,
        panel,
        inner,
    } = frame(app, theme, LOGIN_WIDTH, 200);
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
    LoginUi {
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
    style_dialog_panel(&ui.dialogs.login.panel, theme);
    ui.dialogs.login.inner.bg(overlay_fill(theme));
    ui.dialogs.login.qr.fg(theme.foreground);
    ui.dialogs.login.status.fg(theme.muted);
    ui.dialogs.login.hint.fg(theme.muted);
}

/// Whether the dialog is on screen.
pub(crate) fn is_open(ui: &Ui) -> bool {
    ui.dialogs.login.overlay.is_visible()
}

/// Draw the login URL as dense unicode blocks: two QR rows per text row, so
/// the code fits a terminal cell grid.
///
/// The panel is sized from the art: a QR that is wider than the panel would be
/// clipped, and a clipped QR cannot be scanned.
fn show_qr(login: &LoginUi, url: &str) -> bool {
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

/// Progress reported by the background QR task.
#[derive(Clone, Debug)]
enum LoginEvent {
    /// The QR payload is ready to be drawn.
    Qr {
        id: u64,
        url: String,
    },
    /// The code was scanned and waits for confirmation in the app.
    Scanned {
        id: u64,
    },
    /// The code expired before it was confirmed.
    Expired {
        id: u64,
    },
    Failed {
        id: u64,
        message: String,
    },
    /// Signed in: the cookies are already on disk.
    Done {
        id: u64,
    },
}

impl LoginEvent {
    fn id(&self) -> u64 {
        match self {
            Self::Qr { id, .. }
            | Self::Scanned { id }
            | Self::Expired { id }
            | Self::Failed { id, .. }
            | Self::Done { id } => *id,
        }
    }
}

/// Gate an action: returns `true` when the user is signed in, otherwise opens
/// the dialog and returns `false`.
pub(crate) fn ensure(
    app: &App,
    cache: &Arc<Cache>,
    client: &BiliClient,
    login: &Rc<RefCell<LoginState>>,
    ui: &Ui,
    target: Option<usize>,
) -> bool {
    if client.is_logged_in() {
        return true;
    }
    prompt(app, cache, client, login, ui, target);
    false
}

/// Open the dialog and start a login attempt.
///
/// `target` is the sidebar index to open once the login succeeds; `None` means
/// "just reload whatever is on screen".
pub(crate) fn prompt(
    app: &App,
    cache: &Arc<Cache>,
    client: &BiliClient,
    login: &Rc<RefCell<LoginState>>,
    ui: &Ui,
    target: Option<usize>,
) {
    let (id, cancel) = {
        let mut login = login.borrow_mut();
        // Stop the attempt a previous prompt left running.
        if let Some(previous) = login.cancel.take() {
            previous.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        login.cancel = Some(cancel.clone());
        login.attempt = login.attempt.wrapping_add(1);
        login.target = target;
        (login.attempt, cancel)
    };
    ui.dialogs.login.qr.set_text("");
    ui.dialogs.login.qr.height(0);
    ui.dialogs
        .login
        .status
        .set_text("正在获取二维码…")
        .fg(app.theme().muted);
    ui.dialogs.login.overlay.visible(true);
    start(app, cache, client, id, cancel);
}

/// Close the dialog without signing in. The running attempt is abandoned.
pub(crate) fn close(app: &App, login: &Rc<RefCell<LoginState>>, ui: &Ui) {
    let mut login = login.borrow_mut();
    if let Some(cancel) = login.cancel.take() {
        cancel.store(true, Ordering::Relaxed);
    }
    login.attempt = login.attempt.wrapping_add(1);
    login.target = None;
    drop(login);
    ui.dialogs.login.overlay.visible(false);
    ui.dialogs.login.qr.set_text("");
    ui.dialogs.login.qr.height(0);
    ui.dialogs.login.status.set_text("").fg(app.theme().muted);
}

/// Retry the QR code of the open dialog (`r`).
pub(crate) fn retry(
    app: &App,
    cache: &Arc<Cache>,
    client: &BiliClient,
    login: &Rc<RefCell<LoginState>>,
    ui: &Ui,
) {
    let target = login.borrow().target;
    prompt(app, cache, client, login, ui, target);
}

fn start(app: &App, cache: &Arc<Cache>, client: &BiliClient, id: u64, cancel: Arc<AtomicBool>) {
    let proxy = app.proxy();
    let client = client.clone();
    let cache = cache.clone();
    let future = async move { run(&client, &proxy, id, &cancel, &cache).await };
    let _ = app.spawn(future, |_cx, ()| {});
}

/// Ask for a QR code, then poll until it is confirmed, rejected, or expired.
async fn run(client: &BiliClient, proxy: &AppProxy, id: u64, cancel: &AtomicBool, cache: &Cache) {
    let response = match client.login().qrcode().await {
        Ok(response) => response,
        Err(error) => {
            let _ = proxy.send(LoginEvent::Failed {
                id,
                message: error.to_string(),
            });
            return;
        }
    };
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    if response.code != 0 {
        let _ = proxy.send(LoginEvent::Failed {
            id,
            message: response.message,
        });
        return;
    }
    let Some(data) = response.data else {
        let _ = proxy.send(LoginEvent::Failed {
            id,
            message: "二维码接口没有返回数据".to_string(),
        });
        return;
    };
    let _ = proxy.send(LoginEvent::Qr {
        id,
        url: data.url.clone(),
    });

    let deadline = tokio::time::Instant::now() + LOGIN_TIMEOUT;
    let mut announced_scan = false;
    while tokio::time::Instant::now() < deadline {
        tokio::time::sleep(POLL_INTERVAL).await;
        // The dialog was closed or replaced: stop polling instead of spending
        // another few minutes of requests on an attempt nobody is watching.
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        // A failed poll is usually a flaky connection, not a dead attempt.
        let Ok(status) = client.login().qrcode_status(&data.qrcode_key).await else {
            continue;
        };
        if status.code != 0 {
            let _ = proxy.send(LoginEvent::Failed {
                id,
                message: status.message,
            });
            return;
        }
        let Some(state) = status.data else {
            continue;
        };
        match state.code {
            0 => {
                let Some(url) = state.url else {
                    let _ = proxy.send(LoginEvent::Failed {
                        id,
                        message: "登录回调没有携带 cookie".to_string(),
                    });
                    return;
                };
                if let Err(error) = client.parse_cookies(&url) {
                    let _ = proxy.send(LoginEvent::Failed {
                        id,
                        message: error.to_string(),
                    });
                    return;
                }
                if !client.is_logged_in() {
                    let _ = proxy.send(LoginEvent::Failed {
                        id,
                        message: "登录回调里没有会话 cookie".to_string(),
                    });
                    return;
                }
                // Write the jar out now, so a crash right after signing in
                // does not lose the session.
                client.flush_cookies();
                // The page cache keys are not account-scoped, so drop what was
                // fetched before the sign-in: the new session must not read
                // another account's pages back from disk.
                cache.clear();
                let _ = proxy.send(LoginEvent::Done { id });
                return;
            }
            86090 => {
                if !announced_scan {
                    announced_scan = true;
                    let _ = proxy.send(LoginEvent::Scanned { id });
                }
            }
            86038 => {
                let _ = proxy.send(LoginEvent::Expired { id });
                return;
            }
            // 86101: not scanned yet; keep polling.
            _ => {}
        }
    }
    let _ = proxy.send(LoginEvent::Expired { id });
}

/// Handle the progress events of the background task on the UI thread.
pub(crate) fn install(app: &App, login: &Rc<RefCell<LoginState>>, ui: &Ui) {
    let login = login.clone();
    let ui = ui.clone();
    app.on_message(move |cx, event: &LoginEvent| {
        if !is_open(&ui) || event.id() != login.borrow().attempt {
            return;
        }
        let app = cx.app();
        let theme = app.theme();
        match event {
            LoginEvent::Qr { url, .. } => {
                if show_qr(&ui.dialogs.login, url) {
                    ui.dialogs
                        .login
                        .status
                        .set_text("等待扫码…")
                        .fg(theme.muted);
                } else {
                    ui.dialogs
                        .login
                        .status
                        .set_text("二维码生成失败，按 r 重试")
                        .fg(theme.error);
                }
            }
            LoginEvent::Scanned { .. } => {
                ui.dialogs
                    .login
                    .status
                    .set_text("已扫码，请在手机上确认")
                    .fg(theme.accent);
            }
            LoginEvent::Expired { .. } => {
                ui.dialogs.login.qr.set_text("");
                ui.dialogs.login.qr.height(0);
                ui.dialogs
                    .login
                    .status
                    .set_text("二维码已过期，按 r 重新获取")
                    .fg(theme.muted);
            }
            LoginEvent::Failed { message, .. } => {
                ui.dialogs.login.qr.set_text("");
                ui.dialogs.login.qr.height(0);
                ui.dialogs
                    .login
                    .status
                    .set_text(format!("登录失败：{message}"))
                    .fg(theme.error);
            }
            LoginEvent::Done { .. } => {
                ui.dialogs.login.overlay.visible(false);
                ui.dialogs.login.qr.set_text("");
                ui.dialogs.login.qr.height(0);
                let target = login.borrow_mut().target.take();
                notify(app, &ui, "登录成功");
                match target {
                    Some(index) => {
                        let _ = ui.actions.send(Action::GoTo(index));
                    }
                    None => {
                        let _ = ui.actions.send(Action::RefreshPage);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{self, StyleMode};
    use opentui::testing::TestApp;

    /// The dialog is a hand-built overlay, so this checks it really lands in
    /// the middle of the screen, shows the QR art, and clips neither.
    #[test]
    fn dialog_renders_centered_over_the_page() {
        let app = TestApp::new(90, 32);
        let palette = theme::palettes()[0];
        let theme = palette.theme(StyleMode::Border);
        let ui = dialog(&app, theme);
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
        let frame = crate::ui::style::border_style().chars();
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
