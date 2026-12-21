//! Building the app at startup and handing it to the OpenTUI event loop.

use super::App;
use crate::api::{BiliProvider, Provider, Providers, YoutubeProvider};
use crate::app::load;
use crate::app::login;
use crate::event;
use crate::paths;
use crate::settings;
use crate::theme;
use bili::BiliClient;
use opentui::prelude::App as Tui;
use opentui::prelude::AppOptions;
use std::rc::Rc;
use std::sync::Arc;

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
    let tui = Tui::new(AppOptions::default().with_theme(palettes[theme_index].theme(style_mode)))?;
    let theme = tui.theme();
    let border = crate::ui::style::border_style_of(settings.border);
    let ui = crate::ui::layouts::build(&tui, theme, style_mode, border);
    // The one place the real provider is built. Pages only see the trait, so
    // a test can hand them a fake instead.
    let bilibili: Arc<dyn Provider> = Arc::new(BiliProvider::new(&client));
    let youtube_key = std::env::var("YOUTUBE_API_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty())
        .unwrap_or_else(|| settings.youtube_api_key.clone());
    let youtube: Arc<dyn Provider> = Arc::new(YoutubeProvider::new(youtube_key));
    let providers = Rc::new(Providers::new(vec![bilibili, youtube], settings.source));

    let app = App::new(&tui, &client, providers, &ui);
    app.ui
        .prefs
        .youtube_api_key
        .replace(settings.youtube_api_key.clone());
    // Drop entries that are past their TTL before the first page is loaded.
    app.cache.prune();
    app.ui.prefs.theme_index.set(theme_index);
    app.remember_nav_position(settings.nav_position);
    // The cache lifetime applies before the first page is loaded.
    let ttl_minutes = settings.cache_ttl_minutes.max(1);
    app.ui.prefs.ttl_minutes.set(ttl_minutes);
    app.cache.set_ttl(u64::from(ttl_minutes) * 60);
    app.ui.prefs.mpv_background.set(settings.mpv_background);
    event::install(&app, &ui.layout.nav);
    login::install(&app);

    // When configured for it, the external player waits in the background so
    // the first click only has to send it a stream.
    if app.ui.prefs.mpv_background.get() {
        crate::external::start();
    }

    let screen = app.page.borrow().screen;
    let unsupported = screen
        .list()
        .is_some_and(|page| !app.capabilities().supports_page(page));
    if unsupported {
        if let Some((page, _, _)) = crate::ui::nav_entries(app.capabilities()).first() {
            app.go_to(*page);
        }
    } else {
        load::load(&app);
    }
    ui.layout.nav.focus();
    tui.run()
}
