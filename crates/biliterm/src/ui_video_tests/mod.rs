//! Headless detail-page tests: the page is drawn from the detail it was
//! handed, so a `TestApp` can render it with no network and no disk cache.
use opentui::prelude::*;

use crate::App;
use crate::api::{BiliProvider, Provider};
use crate::model::VideoComment;
use crate::model::VideoDetail;
use crate::model::VideoPart;
use crate::model::page::Screen;
use crate::model::preferences::StyleMode;
use crate::model::source::{AuthorId, ContentId};
use crate::theme;
use crate::ui::layouts::build;
use crate::ui::video::*;
use bili::BiliClient;
use opentui::prelude::BorderStyle;
use opentui::testing::TestApp;
use std::sync::Arc;
use std::time::Duration;

fn detail() -> VideoDetail {
    VideoDetail {
        // A cid and a comment keep the page from asking for the extras,
        // which would need the network.
        cid: 2,
        id: ContentId::bilibili("BV1xx411c7mD", 1),
        title: "一段测试视频".to_string(),
        author: "测试".to_string(),
        author_id: AuthorId::bilibili(3),
        danmaku: 1,
        cover: String::new(),
        desc: String::new(),
        play: 1,
        like: 1,
        coin: 1,
        favorite: 1,
        share: 1,
        duration: 12 * 60 + 34,
        // A fixed publish time; the pane shows its date.
        pubdate: 1_700_000_000,
        parts: Vec::new(),
        ai_notice: String::new(),
        following: false,
        related: Vec::new(),
        comments: std::sync::Arc::new(vec![VideoComment {
            author: "某人".to_string(),
            text: "顶".to_string(),
            time: 0,
            likes: 0,
            reply_to: None,
            reply_count: 1,
            replies: vec![VideoComment {
                author: "路人".to_string(),
                text: "同感".to_string(),
                time: 0,
                likes: 0,
                reply_to: Some("某人".to_string()),
                reply_count: 0,
                replies: Vec::new(),
            }],
        }]),
    }
}

/// A video page on a headless app, with the state it needs to draw.
fn fixture() -> (TestApp, App) {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[0].theme(StyleMode::Border);
    let ui = build(&app, theme, BorderStyle::Single);
    let client = BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Provider> = Arc::new(BiliProvider::new(&client));
    let ctx = App::new(&app, &client, crate::test_support::providers(backend), &ui);
    ctx.page.borrow_mut().enter(Screen::Video);
    (app, ctx)
}

/// The cell where the picker writes `P<n>`.
fn find_part(capture: &opentui::native::Capture, number: &str) -> Option<(u32, u32)> {
    for y in 0..capture.height {
        for x in 0..capture.width.saturating_sub(1) {
            let p = capture.cell(x, y).is_some_and(|cell| cell.symbol == "P");
            let n = capture
                .cell(x + 1, y)
                .is_some_and(|cell| cell.symbol == number);
            if p && n {
                return Some((x, y));
            }
        }
    }
    None
}

mod mini_player;
mod panes;
mod player;
