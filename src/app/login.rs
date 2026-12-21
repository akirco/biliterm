//! The QR login gate: state, polling, and the events that drive the dialog.
//!
//! 推荐 and 热门 are public; every other page, and every action that writes to
//! the account (点赞 / 投币 / 收藏 / 评论), needs a logged-in user. When one of
//! those is used without a session the app shows the QR dialog: scanning it in
//! the Bilibili app signs in, the cookies are written to the shared cookie jar,
//! and the page the user asked for opens by itself.

use crate::App;
use crate::api::{LoginPoll, Provider};
use crate::cache::Cache;
use crate::model::page::Page;
use crate::ui::components::toast::notify;
use crate::ui::dialogs::login as dialog;
use crate::ui::state::Action;
use opentui::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long one QR code stays usable.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(180);
/// How often the login status is polled.
const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// A login attempt: bumped to abandon old events and remembers what to open
/// once the user is signed in.
#[derive(Default)]
pub struct LoginState {
    pub attempt: u64,
    pub target: Option<Page>,
    /// Set to `true` when the running attempt should stop polling. Replaced on
    /// every new attempt, so the old task keeps its own flag.
    pub cancel: Option<Arc<AtomicBool>>,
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
pub(crate) fn ensure(app: &App, target: Option<Page>) -> bool {
    if app.provider().is_logged_in() {
        return true;
    }
    if !app.capabilities().login_qr {
        crate::ui::components::toast::notify(&app.tui, &app.ui, "当前数据源不支持扫码登录");
        return false;
    }
    prompt(app, target);
    false
}

/// Open the dialog and start a login attempt.
///
/// `target` is the sidebar index to open once the login succeeds; `None` means
/// "just reload whatever is on screen".
pub(crate) fn prompt(app: &App, target: Option<Page>) {
    let (id, cancel) = {
        let mut login = app.login.borrow_mut();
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
    dialog::begin(&app.ui, app.tui.theme());
    start(app, id, cancel);
}

/// Close the dialog without signing in. The running attempt is abandoned.
pub(crate) fn close(app: &App) {
    let mut login = app.login.borrow_mut();
    if let Some(cancel) = login.cancel.take() {
        cancel.store(true, Ordering::Relaxed);
    }
    login.attempt = login.attempt.wrapping_add(1);
    login.target = None;
    drop(login);
    dialog::hide(&app.ui, app.tui.theme());
}

/// Retry the QR code of the open dialog (`r`).
pub(crate) fn retry(app: &App) {
    let target = app.login.borrow().target;
    prompt(app, target);
}

fn start(app: &App, id: u64, cancel: Arc<AtomicBool>) {
    let proxy = app.tui.proxy();
    let backend = app.provider();
    let cache = app.cache.clone();
    let future = async move { run(&backend, &proxy, id, &cancel, &cache).await };
    let _ = app.tui.spawn(future, |_cx, ()| {});
}

/// Ask for a QR code, then poll until it is confirmed, rejected, or expired.
async fn run(
    backend: &Arc<dyn Provider>,
    proxy: &AppProxy,
    id: u64,
    cancel: &AtomicBool,
    cache: &Cache,
) {
    let code = match backend.login_qr().await {
        Ok(code) => code,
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
    let _ = proxy.send(LoginEvent::Qr {
        id,
        url: code.url.clone(),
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
        let Ok(poll) = backend.login_poll(code.key.clone()).await else {
            continue;
        };
        match poll {
            LoginPoll::Done => {
                // The page cache keys are not account-scoped, so drop what was
                // fetched before the sign-in: the new session must not read
                // another account's pages back from disk.
                cache.clear();
                let _ = proxy.send(LoginEvent::Done { id });
                return;
            }
            LoginPoll::Scanned => {
                if !announced_scan {
                    announced_scan = true;
                    let _ = proxy.send(LoginEvent::Scanned { id });
                }
            }
            LoginPoll::Expired => {
                let _ = proxy.send(LoginEvent::Expired { id });
                return;
            }
            LoginPoll::Waiting => {}
        }
    }
    let _ = proxy.send(LoginEvent::Expired { id });
}

/// Handle the progress events of the background task on the UI thread.
pub(crate) fn install(app: &App) {
    let login = app.login.clone();
    let ui = app.ui.clone();
    app.tui.on_message(move |cx, event: &LoginEvent| {
        if !dialog::is_open(&ui) || event.id() != login.borrow().attempt {
            return;
        }
        let app = cx.app();
        let theme = app.theme();
        match event {
            LoginEvent::Qr { url, .. } => dialog::show_code(&ui, theme, url),
            LoginEvent::Scanned { .. } => {
                dialog::status(&ui, theme, "已扫码，请在手机上确认", dialog::Tone::Accent);
            }
            LoginEvent::Expired { .. } => {
                dialog::status(
                    &ui,
                    theme,
                    "二维码已过期，按 r 重新获取",
                    dialog::Tone::Muted,
                );
            }
            LoginEvent::Failed { message, .. } => {
                dialog::status(
                    &ui,
                    theme,
                    &format!("登录失败：{message}"),
                    dialog::Tone::Error,
                );
            }
            LoginEvent::Done { .. } => {
                dialog::hide(&ui, theme);
                let target = login.borrow_mut().target.take();
                notify(app, &ui, "登录成功");
                match target {
                    Some(page) => {
                        let _ = ui.actions.send(Action::GoTo(page));
                    }
                    None => {
                        let _ = ui.actions.send(Action::RefreshPage);
                    }
                }
            }
        }
    });
}
