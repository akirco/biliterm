//! Shared headless fixtures for page tests: a real `TestApp` and controller
//! with no network, an in-memory provider, and common model builders.

use crate::App;
use crate::api::{ApiFuture, Provider, Providers};
use crate::model::Card;
use crate::model::page::{Page, PageTab};
use crate::model::preferences::StyleMode;
use crate::model::source::{AuthorId, ContentId};
use crate::model::{Loaded, MessageLine};
use crate::theme;
use crate::ui::layout::build;
use opentui::prelude::BorderStyle;
use opentui::testing::TestApp;
use std::sync::Arc;

/// A page plus the things it needs to talk to the world.
pub(crate) struct Fixture {
    pub(crate) app: TestApp,
    pub(crate) ctx: App,
}

/// A registry with just one provider, used by tests that swap in a fake.
pub(crate) fn providers(provider: Arc<dyn Provider>) -> std::rc::Rc<Providers> {
    let source = provider.source();
    std::rc::Rc::new(Providers::new(vec![provider], source))
}

/// A page drawn in the default bordered style.
pub(crate) fn fixture() -> Fixture {
    fixture_with(0, StyleMode::Border)
}

/// A page drawn in the borderless style: panels and cards are filled blocks
/// with no frames of their own.
pub(crate) fn filled_fixture() -> Fixture {
    fixture_with(1, StyleMode::Filled)
}

fn fixture_with(palette: usize, mode: StyleMode) -> Fixture {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[palette].theme(mode);
    let ui = build(&app, theme, BorderStyle::Single);
    let client = bili::BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Provider> = Arc::new(crate::api::BiliProvider::new(&client));
    let ctx = App::new(&app, &client, providers(backend), &ui);
    Fixture { app, ctx }
}

/// A card with the fields a page test usually needs.
pub(crate) fn card(bvid: &str, title: &str) -> Card {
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
pub(crate) struct Fake {
    pub(crate) videos: Vec<Card>,
}

impl Provider for Fake {
    fn page(
        &self,
        _page: Page,
        _page_no: u32,
        _keyword: String,
        _tab: PageTab,
    ) -> ApiFuture<Loaded> {
        Box::pin(std::future::ready(Ok(Loaded::Notice(String::new()))))
    }

    fn user(&self, _author: AuthorId) -> ApiFuture<Loaded> {
        Box::pin(std::future::ready(Ok(Loaded::Notice(String::new()))))
    }

    fn user_videos(&self, _author: AuthorId, _page: u32) -> ApiFuture<Vec<Card>> {
        Box::pin(std::future::ready(Ok(self.videos.clone())))
    }

    fn folder_items(&self, _media_id: i64, _page: u32) -> ApiFuture<Vec<Card>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }

    fn messages(&self, _talker: i64) -> ApiFuture<Vec<MessageLine>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }
}
