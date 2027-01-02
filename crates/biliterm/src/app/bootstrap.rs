//! Building the app at startup and handing it to the OpenTUI event loop.

use super::App;
use crate::api::{BiliProvider, Provider, Providers};
use crate::app::load;
use crate::app::login;
use crate::event;
use crate::model::source::Source;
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
    let border = crate::ui::layout::border_style_of(settings.border);
    let ui = crate::ui::layout::build(&tui, theme, border);
    // The one place the real provider is built. Pages only see the trait, so
    // a test can hand them a fake instead.
    let provider: Arc<dyn Provider> = Arc::new(BiliProvider::new(&client));
    let providers = Rc::new(Providers::new(vec![provider], Source::Bilibili));

    let app = App::new(&tui, &client, providers, &ui);
    app.load_settings(&settings);
    app.restore_downloads();
    // Drop entries that are past their TTL before the first page is loaded.
    app.cache.prune();
    event::install(&app);
    login::install(&app);

    load::load_screen(&app);
    ui.focus_sidebar();
    let result = tui.run();
    // The idle player outlives the app on its own; close it when we leave so
    // no windowless mpv keeps sitting in the background.
    crate::external::quit();
    result
}
