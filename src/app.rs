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
pub(crate) mod detail;
pub(crate) mod load;
pub(crate) mod login;
pub(crate) mod page;

use crate::api::{Backend, BiliBackend};
use crate::app::detail::{DetailState, Flag};
use crate::app::login::LoginState;
use crate::app::page::PageState;
use crate::cache::Cache;
use crate::r#const::SIDEBAR_WIDTH;
use crate::event;
use crate::model::page::{Page, PageRequest, Screen};
use crate::model::{Card, VideoDetail};
use crate::paths;
use crate::settings::{self, NavPosition};
use crate::theme;
use crate::ui::state::{Action, Ui};

use bili::BiliClient;
use opentui::prelude::App as Tui;
use opentui::prelude::*;
use std::cell::RefCell;
use std::ops::Deref;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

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

    /// Apply a new cache lifetime in minutes immediately.
    pub(crate) fn set_cache_ttl(&self, minutes: u32) {
        self.cache.set_ttl(u64::from(minutes) * 60);
    }

    /// Remember the trending searches fetched for the search page.
    pub(crate) fn remember_hot_searches(&self, words: &[String]) {
        self.cache.store_hot(words);
    }

    /// Cache a complete video detail.
    pub(crate) fn store_video_detail(&self, detail: &VideoDetail) {
        self.cache.store_video(detail);
    }

    /// Start (or resume) the stream for a video part and quality.
    pub(crate) fn start_stream(
        &self,
        bvid: String,
        cid: i64,
        quality: u8,
    ) -> Arc<crate::playback::Stream> {
        crate::playback::start(&self.tui, &self.client, bvid, cid, quality)
    }

    /// Read the cached trending searches, if any.
    pub(crate) fn load_hot_searches(&self) -> Option<Vec<String>> {
        self.cache.load_hot()
    }

    /// Drop the cached history lists after a watch-progress report.
    pub(crate) fn clear_history_cache(&self) {
        for tab in [0, 1] {
            self.cache.remove_page(&PageRequest {
                page: Page::History,
                page_no: 1,
                keyword: String::new(),
                tab,
            });
        }
    }

    pub(crate) fn go_to(&self, index: usize) {
        let target = Page::from_index(index);
        // Everything but 推荐 / 热门 needs an account: ask for one instead of
        // loading a page that would only come back empty or rejected.
        if target.needs_login() && !self.backend.is_logged_in() {
            login::prompt(self, Some(index));
            return;
        }
        // A video page is left the way the back button leaves it: the player
        // and the download stop with the page. A user homepage has a widget
        // slot of its own to drop.
        if self.page.borrow().screen == Screen::Video {
            self.leave_video();
        } else if self.page.borrow().screen == Screen::User {
            self.leave_user();
        }
        self.ui.layout.nav.select(index);
        {
            let mut page = self.page.borrow_mut();
            page.screen = Screen::List(target);
            page.page_no = 1;
        }
        load::load(self);
    }

    /// Open the 消息 page on a conversation with a user. The 消息 page adds the
    /// user to its session list when there is no session yet.
    pub(crate) fn open_message(&self, uid: i64, name: String) {
        {
            let mut page = self.page.borrow_mut();
            page.message = Some(crate::model::Thread { talker: uid, name });
            page.message_tab = 0;
        }
        self.go_to(Page::Messages.index());
    }

    pub(crate) fn open_video(&self, card: Card) {
        // Another video is another file: the old player and download go away,
        // and what was already fetched stays on disk for the next visit.
        if self.page.borrow().screen == Screen::User {
            self.leave_user();
        }
        self.leave_video();
        {
            // The screen the page was opened from: a list, or a user homepage.
            let back = match self.page.borrow().screen {
                Screen::Video => self.detail.borrow().back,
                screen => screen,
            };
            let mut detail = self.detail.borrow_mut();
            detail.back = back;
            detail.bvid = Some(card.bvid.clone());
            detail.part_cid = None;
            detail.seed = Some(card);
        }
        self.page.borrow_mut().screen = Screen::Video;
        load::load(self);
    }

    /// Open a user's homepage over the current screen, remembering where to
    /// return. The video page, if that is where the click came from, is left
    /// the way the back button leaves it.
    pub(crate) fn open_user(&self, mid: i64) {
        let current = self.page.borrow().screen;
        let back = match current {
            Screen::Video => self.detail.borrow().back,
            Screen::User => self.page.borrow().user_back,
            list => list,
        };
        if current == Screen::Video {
            self.leave_video();
        }
        {
            let mut page = self.page.borrow_mut();
            // A different user starts from the relation its profile carries.
            if page.user_mid != Some(mid) {
                page.user_following = None;
            }
            page.user_mid = Some(mid);
            page.user_back = back;
            page.screen = Screen::User;
        }
        load::load(self);
    }

    pub(crate) fn close_user(&self) {
        let back = self.page.borrow().user_back;
        self.leave_user();
        self.page.borrow_mut().screen = back;
        load::load(self);
    }

    /// Drop the widgets that belong to a user homepage. The follow label is
    /// the only one kept in a slot.
    fn leave_user(&self) {
        self.ui.detail.user_follow_label.borrow_mut().take();
    }

    /// Drop the player and the widgets that belong to the video page, without
    /// loading another page. A partial download stays on disk for the next
    /// visit.
    fn leave_video(&self) {
        // Time spent reading the video should not age its cache entry: the
        // five minutes start when the page is left, not when it was fetched.
        if self.page.borrow().screen == Screen::Video
            && let Some(bvid) = self.detail.borrow().bvid.clone()
        {
            self.cache.restart_video(&bvid);
        }
        // The player goes away with the page: nothing keeps playing in the
        // background. Take it out first, so the borrow is released before the
        // close runs.
        let player = self.ui.detail.video.borrow_mut().take();
        if let Some(player) = player {
            player.close();
        }
        // The play hook belongs to the page that is going away, so Space on the
        // next page goes to the external player instead of toggling a closed
        // one.
        self.ui.detail.play.borrow_mut().take();
        crate::playback::stop(&mut self.ui.detail.stream.borrow_mut());
        // The bar timer reads the player and the bar texts: cancel it before
        // the widgets it captured are dropped. The borrow ends before the
        // callback (and what it owns) drops.
        let timer = self.ui.detail.timer.borrow_mut().take();
        if let Some(timer) = timer {
            self.tui.cancel_timer(timer);
        }
        // The slots point at widgets of the page that is going away.
        self.ui.detail.bar.borrow_mut().take();
        self.ui.detail.scroll.borrow_mut().take();
        self.ui.detail.play_label.borrow_mut().take();
        self.ui.detail.status.borrow_mut().take();
        self.ui.detail.quality_label.borrow_mut().take();
        self.ui.detail.comment_input.borrow_mut().take();
        self.ui.hover.borrow_mut().clear();
        {
            let mut detail = self.detail.borrow_mut();
            detail.media = None;
            detail.playing = false;
            detail.position = Duration::ZERO;
        }
    }

    pub(crate) fn close_video(&self) {
        let back = self.detail.borrow().back;
        // Still on the video screen while leaving: that is what restarts its
        // cache TTL.
        self.leave_video();
        self.page.borrow_mut().screen = back;
        load::load(self);
    }

    /// Move the sidebar to the chosen place. The settings row and `z` both
    /// come through here; only the settings row records the choice.
    pub(crate) fn set_nav_position(&self, position: NavPosition) {
        self.ui.prefs.nav_position.set(position);
        self.place_sidebar();
    }

    /// Move the sidebar and remember the place, so the next launch opens with
    /// it. Used at startup and by the settings row.
    pub(crate) fn remember_nav_position(&self, position: NavPosition) {
        self.ui.prefs.nav_saved.set(position);
        self.set_nav_position(position);
    }

    /// `z`: the next place around the cycle, for this run only. The file is
    /// left alone, so the next launch opens where the settings row left it.
    pub(crate) fn cycle_nav_position(&self) {
        self.set_nav_position(self.ui.prefs.nav_position.get().next());
    }

    /// Put the sidebar where the preference asks for and shape it for that
    /// place: a column beside the content, or a bar above or below it.
    fn place_sidebar(&self) {
        let position = self.ui.prefs.nav_position.get();
        let bar = position.horizontal();
        let root = self.tui.root();
        if bar {
            root.column();
            self.ui
                .layout
                .side_panel
                .width(Length::percent(100.0))
                .padding_y(0);
        } else {
            root.row();
            self.ui.layout.side_panel.width(SIDEBAR_WIDTH).padding_y(1);
        }
        // The root lays its children out in order, so putting a panel first
        // is how the two swap places.
        let first = match position {
            NavPosition::Right | NavPosition::Bottom => &self.ui.layout.main_panel,
            NavPosition::Left | NavPosition::Top => &self.ui.layout.side_panel,
        };
        root.insert(0, first);
        self.ui.layout.nav.set_horizontal(bar);
        // The toast floats over the content, not the sidebar: with the nav on
        // the right it moves left by the sidebar's width. A bar leaves the
        // top right corner to the content.
        let offset = if position == NavPosition::Right {
            SIDEBAR_WIDTH + 1.0
        } else {
            1.0
        };
        self.ui.toast.view.position(Edge::Right, offset);
        // A bar leaves room for a fourth column.
        if let Some(grid) = self.ui.lists.active_grid.borrow().as_ref() {
            grid.set_columns(&self.tui, if bar { 4 } else { 3 });
        }
    }

    /// Write the settings tab's choices, so the next launch opens the way
    /// this one looks. Called on every change, so the file and the page agree.
    pub(crate) fn save_settings(&self) {
        let palettes = theme::palettes();
        let theme = palettes
            .get(self.ui.prefs.theme_index.get())
            .map(|palette| palette.name.to_string())
            .unwrap_or_default();
        settings::save(&settings::Settings {
            style_mode: self.ui.prefs.style_mode.get(),
            nav_position: self.ui.prefs.nav_saved.get(),
            theme,
            border: crate::ui::style::border_kind(crate::ui::style::border_style()),
            cache_ttl_minutes: self.ui.prefs.ttl_minutes.get(),
            mpv_background: self.ui.prefs.mpv_background.get(),
        });
    }

    pub(crate) fn change_following_videos(&self, delta: i32) {
        if self.page.borrow().screen != Screen::List(Page::Following) {
            return;
        }
        {
            let mut page = self.page.borrow_mut();
            if delta < 0 {
                page.following_page = page.following_page.saturating_sub(1).max(1);
            } else {
                page.following_page = page.following_page.saturating_add(1);
            }
        }
        load::load(self);
    }

    pub(crate) fn change_page(&self, delta: i32) {
        let Some(page) = self.page.borrow().screen.list() else {
            return;
        };
        if !matches!(
            page,
            Page::Popular | Page::Search | Page::Following | Page::Favorites
        ) {
            return;
        }
        {
            let mut state = self.page.borrow_mut();
            match page {
                Page::Following => {
                    if delta < 0 {
                        state.page_no = state.page_no.saturating_sub(1).max(1);
                    } else {
                        state.page_no = state.page_no.saturating_add(1);
                    }
                    state.following_page = 1;
                }
                Page::Favorites => {
                    if delta < 0 {
                        state.favorite_page = state.favorite_page.saturating_sub(1).max(1);
                    } else {
                        state.favorite_page = state.favorite_page.saturating_add(1);
                    }
                }
                _ => {
                    if delta < 0 {
                        state.page_no = state.page_no.saturating_sub(1).max(1);
                    } else {
                        state.page_no = state.page_no.saturating_add(1);
                    }
                }
            }
        }
        load::load(self);
    }
}

/// An [`App`] that does not keep the app and its view tree alive.
#[derive(Clone)]
pub(crate) struct WeakApp(Weak<AppInner>);

impl WeakApp {
    /// The app, or `None` once it is gone.
    pub(crate) fn upgrade(&self) -> Option<App> {
        self.0.upgrade().map(App)
    }
}

pub fn run() -> opentui::Result<()> {
    // biliterm keeps its own cookie jar under ~/.config/biliterm: a session
    // signed in here does not disturb the `bili` CLI, and the CLI's login is
    // not picked up either.
    let mut builder = BiliClient::builder();
    if let Some(path) = paths::cookie_path() {
        builder = builder.cookie_path(path);
    }
    let client = builder.build().map_err(opentui::Error::other)?;

    let palettes = theme::palettes();
    // The startup look the settings tab saved last time; the defaults on a
    // first run.
    let settings = settings::load();
    let style_mode = settings.style_mode;
    let theme_index = palettes
        .iter()
        .position(|palette| palette.name == settings.theme)
        .unwrap_or(0);
    // Set before the layout is built, so every frame starts in the saved style.
    crate::ui::style::set_border_style(crate::ui::style::border_style_of(settings.border));
    let tui = Tui::new(AppOptions::default().with_theme(palettes[theme_index].theme(style_mode)))?;
    let theme = tui.theme();
    let ui = crate::ui::layouts::build(&tui, theme, style_mode);
    // The one place the real backend is built. Pages only see the trait, so a
    // test can hand them a fake instead.
    let backend: Arc<dyn Backend> = Arc::new(BiliBackend::new(&client));

    let app = App::new(&tui, &client, backend, &ui);
    // Drop entries that are past their TTL before the first page is loaded.
    app.cache.prune();
    app.ui.prefs.theme_index.set(theme_index);
    app.remember_nav_position(settings.nav_position);
    // The cache lifetime applies before the first page is loaded.
    let ttl_minutes = settings.cache_ttl_minutes.max(1);
    app.ui.prefs.ttl_minutes.set(ttl_minutes);
    app.cache.set_ttl(u64::from(ttl_minutes) * 60);
    app.ui.prefs.mpv_background.set(settings.mpv_background);
    app.install_actions();
    event::install(&app, &ui.layout.nav);
    login::install(&app);

    // When configured for it, the external player waits in the background so
    // the first click only has to send it a stream.
    if app.ui.prefs.mpv_background.get() {
        crate::external::start();
    }

    load::load(&app);
    ui.layout.nav.focus();
    tui.run()
}
