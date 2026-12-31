//! The application: the screen state, the handles every layer needs, and the
//! update logic that turns an action into work.
//!
//! It is shaped like a ratatui app. One [`App`] owns the state each screen
//! reads (`page`, `detail`, `login`) together with the client, the provider
//! seam, and the view handles. The view code in `ui` only borrows it; nothing
//! here draws.
//!
//! The state lives behind `Rc<RefCell<_>>` for the same reason the view
//! handles do: a widget handler runs inside the event loop and must be able to
//! read and write it. Keeping each block in its own `Rc` also lets a handler
//! hold `page` or `detail` without keeping the whole view tree alive.

pub(crate) mod actions;
mod bootstrap;
mod cache;
pub(crate) mod detail;
pub(crate) mod dispatch;
pub(crate) mod download;
mod input;
mod lifecycle;
pub(crate) mod load;
pub(crate) mod login;
mod navigation;
pub(crate) mod page;
mod prefs;
mod settings;

pub use bootstrap::run;

use crate::api::{Provider, Providers};
use crate::app::detail::DetailState;
use crate::app::download::DownloadQueue;
use crate::app::login::LoginState;
use crate::app::page::PageState;
use crate::app::settings::SettingsState;
use crate::cache::Cache;
use crate::model::source::{Capabilities, ContentId};
use crate::model::view::Flag;
use crate::model::view::Viewer;
use crate::ui::view::Ui;
use crate::ui::view::{Images, PlaybackService, ViewContext};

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
    /// The client the queued downloads use; the test-only provider rebuild
    /// shares it too.
    pub client: BiliClient,
    pub providers: Rc<Providers>,
    pub cache: Arc<Cache>,
    pub page: Rc<RefCell<PageState>>,
    pub detail: Rc<RefCell<DetailState>>,
    pub login: Rc<RefCell<LoginState>>,
    pub downloads: Rc<RefCell<DownloadQueue>>,
    pub settings: Rc<RefCell<SettingsState>>,
    pub ui: Ui,
    /// The view-facing services are built once and shared by every render pass
    /// and widget handler.
    images: Images,
    playback: PlaybackService,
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

fn images_service(tui: &Tui, provider: Arc<dyn Provider>) -> Images {
    let tui = tui.clone();
    Images::new(move |url, done| {
        let backend = provider.clone();
        let future = async move { backend.cover(url).await.map_err(|error| error.to_string()) };
        let _ = tui.spawn(future, move |_cx, result| done(result));
    })
}

fn playback_service(
    tui: &Tui,
    client: &BiliClient,
    provider: Arc<dyn Provider>,
) -> PlaybackService {
    let tui = tui.clone();
    let client = client.clone();
    PlaybackService::new(
        move |id, cid, quality| {
            let tui = tui.clone();
            crate::playback::start(&client, provider.clone(), id, cid, quality, move |future| {
                let _ = tui.spawn(future, |_cx, ()| {});
            })
        },
        crate::playback::stop,
        crate::playback::local,
        |tui, stream, done| {
            let future = crate::playback::wait_more(stream.clone());
            let _ = tui.spawn(future, move |cx, met| done(cx.app(), met));
        },
    )
}

impl App {
    pub(crate) fn new(tui: &Tui, client: &BiliClient, providers: Rc<Providers>, ui: &Ui) -> Self {
        let provider = providers.provider();
        let app = Self(Rc::new(AppInner {
            tui: tui.clone(),
            client: client.clone(),
            providers,
            cache: Arc::new(Cache::open()),
            page: Rc::new(RefCell::new(PageState::default())),
            detail: Rc::new(RefCell::new(DetailState::default())),
            login: Rc::new(RefCell::new(LoginState::default())),
            downloads: Rc::new(RefCell::new(DownloadQueue::default())),
            settings: Rc::new(RefCell::new(SettingsState::default())),
            ui: ui.clone(),
            images: images_service(tui, provider.clone()),
            playback: playback_service(tui, client, provider),
        }));
        app.ui
            .set_nav_entries(&crate::ui::nav_entries(app.capabilities()));
        app.install_actions();
        app
    }

    /// The provider for the active content source.
    pub(crate) fn provider(&self) -> Arc<dyn Provider> {
        self.providers.provider()
    }

    /// What the active provider supports.
    pub(crate) fn capabilities(&self) -> Capabilities {
        self.providers.capabilities()
    }

    /// A copy of this app that shares its state and view handles but talks to
    /// a different provider. Only the page tests need it, to swap in a fake.
    #[cfg(test)]
    pub(crate) fn with_provider(&self, provider: Arc<dyn Provider>) -> Self {
        Self(Rc::new(AppInner {
            tui: self.tui.clone(),
            client: self.client.clone(),
            providers: Rc::new(Providers::single(provider.clone())),
            cache: self.cache.clone(),
            page: self.page.clone(),
            detail: self.detail.clone(),
            login: self.login.clone(),
            downloads: self.downloads.clone(),
            settings: self.settings.clone(),
            ui: self.ui.clone(),
            images: images_service(&self.tui, provider.clone()),
            playback: playback_service(&self.tui, &self.client, provider),
        }))
    }

    /// The handle a widget handler should keep: it does not own the app or its
    /// view tree, so it does not close a cycle through the widget.
    pub(crate) fn weak(&self) -> WeakApp {
        WeakApp(Rc::downgrade(&self.0))
    }

    /// The narrow context a render pass or widget handler receives: read-only
    /// snapshots, widget handles, a message channel, and the two view-facing
    /// services (cover images and stream start/stop).
    pub(crate) fn view_context(&self) -> ViewContext {
        let viewer = Viewer {
            current_uid: self.provider().current_uid(),
        };
        ViewContext {
            tui: self.tui.clone(),
            ui: self.ui.clone(),
            page: self.page.borrow().view(),
            detail: self.detail.borrow().view(),
            downloads: self.downloads.borrow().view(),
            settings: self.settings.borrow().view(),
            viewer,
            capabilities: self.capabilities(),
            actions: self.ui.actions(),
            images: self.images.clone(),
            playback: self.playback.clone(),
        }
    }

    /// Dispatch the messages views send: the only place a view can change the
    /// screen. Installed once, before the first page loads.
    fn install_actions(&self) {
        dispatch::install(self);
    }

    /// Gate an account action: return \`true\` when signed in, otherwise open
    /// the QR dialog and return \`false\`.
    pub(crate) fn ensure_login(&self) -> bool {
        login::ensure(self, None)
    }

    /// Remember one video action button's new state.
    pub(crate) fn record_video_action(&self, video: &ContentId, flag: Flag, value: bool) {
        self.detail.borrow_mut().record_action(video, flag, value);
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
