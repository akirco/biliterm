//! Headless page tests: every page is drawn from data it was handed, so a
//! `TestApp` can render it without a network or a disk cache.

use super::*;
use crate::App;
use crate::api::Answer;
use crate::api::Provider;
use crate::model::provider::{AuthorId, Capabilities, ContentId, Source};
use crate::model::{FollowUser, MessageLine, MessageThread, Profile};
use crate::settings::StyleMode;
use crate::theme;
use crate::ui::layouts::{build, restyle};
use opentui::testing::TestApp;
use std::sync::Arc;
use std::time::Duration;

/// A page plus the things it needs to talk to the world.
struct Fixture {
    app: TestApp,
    ctx: App,
}

fn fixture() -> Fixture {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[0].theme(StyleMode::Border);
    let ui = build(&app, theme, StyleMode::Border, BorderStyle::Single);
    let client = bili::BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Provider> = Arc::new(crate::api::BiliProvider::new(&client));
    let ctx = App::new(
        &app,
        &client,
        std::rc::Rc::new(crate::api::Providers::single(backend)),
        &ui,
    );
    Fixture { app, ctx }
}

fn card(bvid: &str, title: &str) -> Card {
    Card {
        id: ContentId::bilibili(bvid, 1),
        author_id: AuthorId::bilibili(2),
        title: title.to_string(),
        author: "作者".to_string(),
        cover: String::new(),
        play: Some(1),
        duration: 60,
    }
}

/// A provider that answers from memory. Only the calls a page makes are
/// meaningful; the rest return empty answers.
struct Fake {
    videos: Vec<Card>,
}

impl Provider for Fake {
    fn page(&self, _page: Page, _page_no: u32, _keyword: String, _tab: usize) -> Answer<Loaded> {
        Box::pin(std::future::ready(Ok(Loaded::Notice(String::new()))))
    }

    fn user(&self, _author: AuthorId) -> Answer<Loaded> {
        Box::pin(std::future::ready(Ok(Loaded::Notice(String::new()))))
    }

    fn user_videos(&self, _author: AuthorId, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(std::future::ready(Ok(self.videos.clone())))
    }

    fn folder_items(&self, _media_id: i64, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }

    fn messages(&self, _talker: i64) -> Answer<Vec<MessageLine>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }
}

/// A YouTube-shaped provider with only two sidebar pages.
struct YouTube;

impl Provider for YouTube {
    fn source(&self) -> Source {
        Source::YouTube
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            recommend: true,
            search: true,
            ..Capabilities::none()
        }
    }

    fn page(&self, _page: Page, _page_no: u32, _keyword: String, _tab: usize) -> Answer<Loaded> {
        Box::pin(std::future::ready(Ok(Loaded::Cards(Vec::new()))))
    }

    fn user(&self, _author: AuthorId) -> Answer<Loaded> {
        Box::pin(std::future::ready(Ok(Loaded::Notice(String::new()))))
    }

    fn user_videos(&self, _author: AuthorId, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }

    fn folder_items(&self, _media_id: i64, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }

    fn messages(&self, _talker: i64) -> Answer<Vec<MessageLine>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }
}

fn switchable_fixture() -> Fixture {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[0].theme(StyleMode::Border);
    let ui = build(&app, theme, StyleMode::Border, BorderStyle::Single);
    let client = bili::BiliClient::builder().build().expect("client");
    let bilibili: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let youtube: Arc<dyn Provider> = Arc::new(YouTube);
    let providers = crate::api::Providers::new(vec![bilibili, youtube], Source::Bilibili);
    let ctx = App::new(&app, &client, std::rc::Rc::new(providers), &ui);
    Fixture { app, ctx }
}

/// A page drawn in the borderless style: panels and cards are filled blocks
/// with no frames of their own.
fn filled_fixture() -> Fixture {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[1].theme(StyleMode::Filled);
    let ui = build(&app, theme, StyleMode::Filled, BorderStyle::Single);
    let client = bili::BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Provider> = Arc::new(crate::api::BiliProvider::new(&client));
    let ctx = App::new(
        &app,
        &client,
        std::rc::Rc::new(crate::api::Providers::single(backend)),
        &ui,
    );
    Fixture { app, ctx }
}

/// The first cell of `symbol` in the frame.
fn find_cell(capture: &opentui::native::Capture, symbol: &str) -> Option<(u32, u32)> {
    for y in 0..capture.height {
        for x in 0..capture.width {
            if capture.cell(x, y).is_some_and(|cell| cell.symbol == symbol) {
                return Some((x, y));
            }
        }
    }
    None
}

/// The trending list starts with its first row highlighted, and Enter runs
/// that query instead of opening a card.
/// The hot list lives in one cache file; these tests take turns with it.
static HOT_CACHE: std::sync::Mutex<()> = std::sync::Mutex::new(());

mod following;
mod messages;
mod pages;
mod profile;
mod search;
