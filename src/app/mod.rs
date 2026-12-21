//! The application: the screen state, the handles every layer needs, and the
//! update logic that turns an action into work.
//!
//! It is shaped like a ratatui app. One [`App`] owns the state each screen
//! reads (`page`, `detail`, `login`) together with the client, the backend
//! seam, and the view handles. The view code in `ui` only borrows it; nothing
//! here draws.
//!
//! The state lives behind `Rc<RefCell<_>>` for the same reason the view
//! handles do: a widget handler runs inside the event loop and must be able to
//! read and write it. Keeping each block in its own `Rc` also lets a handler
//! hold `page` or `detail` without keeping the whole view tree alive.

pub(crate) mod actions;
mod bootstrap;
pub(crate) mod detail;
mod lifecycle;
pub(crate) mod load;
pub(crate) mod login;
mod navigation;
pub(crate) mod page;
mod prefs;

pub use bootstrap::run;

use crate::api::Backend;
use crate::app::detail::{DetailState, Flag};
use crate::app::login::LoginState;
use crate::app::page::PageState;
use crate::cache::Cache;
use crate::ui::state::{Action, Ui};

use bili::BiliClient;
use opentui::prelude::App as Tui;
use std::cell::RefCell;
use std::ops::Deref;
use std::rc::{Rc, Weak};
use std::sync::Arc;

/// The fields behind [`App`].
pub(crate) struct AppInner {
    /// The OpenTUI application: the window and the view tree.
    pub tui: Tui,
    pub client: BiliClient,
    pub backend: Arc<dyn Backend>,
    pub cache: Arc<Cache>,
    pub page: Rc<RefCell<PageState>>,
    pub detail: Rc<RefCell<DetailState>>,
    pub login: Rc<RefCell<LoginState>>,
    pub ui: Ui,
}

/// The app state, the outside world, and the view handles, in one value.
///
/// It lives behind an `Rc` so a widget handler can keep a [`WeakApp`] instead
/// of the value. A handler that owned an `App` would own the whole view tree
/// (through `ui` and `tui`), and the widget it is registered on could never be
/// freed: the tree holds the widget, the widget holds the handler, and the
/// handler holds the tree.
#[derive(Clone)]
pub(crate) struct App(Rc<AppInner>);

impl Deref for App {
    type Target = AppInner;

    fn deref(&self) -> &AppInner {
        &self.0
    }
}

impl App {
    pub(crate) fn new(tui: &Tui, client: &BiliClient, backend: Arc<dyn Backend>, ui: &Ui) -> Self {
        Self(Rc::new(AppInner {
            tui: tui.clone(),
            client: client.clone(),
            backend,
            cache: Arc::new(Cache::open()),
            page: Rc::new(RefCell::new(PageState::default())),
            detail: Rc::new(RefCell::new(DetailState::default())),
            login: Rc::new(RefCell::new(LoginState::default())),
            ui: ui.clone(),
        }))
    }

    /// A copy of this app that shares its state and view handles but talks to
    /// a different backend. Only the page tests need it, to swap in a fake.
    #[cfg(test)]
    pub(crate) fn with_backend(&self, backend: Arc<dyn Backend>) -> Self {
        Self(Rc::new(AppInner {
            tui: self.tui.clone(),
            client: self.client.clone(),
            backend,
            cache: self.cache.clone(),
            page: self.page.clone(),
            detail: self.detail.clone(),
            login: self.login.clone(),
            ui: self.ui.clone(),
        }))
    }

    /// The handle a widget handler should keep: it does not own the app or its
    /// view tree, so it does not close a cycle through the widget.
    pub(crate) fn weak(&self) -> WeakApp {
        WeakApp(Rc::downgrade(&self.0))
    }

    /// Dispatch the messages views send: the only place a view can change the
    /// screen. Installed once, before the first page loads.
    fn install_actions(&self) {
        let tui = self.tui.clone();
        let app = self.clone();
        tui.on_message(move |_cx, action: &Action| match action {
            Action::OpenVideo(card) => app.open_video(card.clone()),
            Action::CloseVideo => app.close_video(),
            Action::OpenUser(mid) => app.open_user(*mid),
            Action::CloseUser => app.close_user(),
            Action::LoadPage => load::load(&app),
            Action::RefreshPage => load::refetch(&app),
            Action::GoTo(index) => app.go_to(*index),
            Action::OpenMessage { uid, name } => app.open_message(*uid, name.clone()),
        });
    }

    /// Gate an account action: return \`true\` when signed in, otherwise open
    /// the QR dialog and return \`false\`.
    pub(crate) fn ensure_login(&self) -> bool {
        login::ensure(self, None)
    }

    /// Remember one video action button's new state.
    pub(crate) fn record_video_action(&self, bvid: &str, flag: Flag, value: bool) {
        let mut state = self.detail.borrow_mut();
        let entry = state.actions.entry(bvid.to_string()).or_default();
        flag.set(entry, value);
    }
}

/// An [App] that does not keep the app and its view tree alive.
#[derive(Clone)]
pub(crate) struct WeakApp(Weak<AppInner>);

impl WeakApp {
    /// The app, or `None` once it is gone.
    pub(crate) fn upgrade(&self) -> Option<App> {
        self.0.upgrade().map(App)
    }
}
