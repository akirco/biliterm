//! Headless page tests: every page is drawn from data it was handed, so a
//! `TestApp` can render it without a network or a disk cache.
use opentui::prelude::*;

use crate::api::Provider;
use crate::model::Loaded;
use crate::model::page::{DownloadTab, HistoryTab, MessageTab, MineTab, Page, PageTab, Screen};
use crate::model::preferences::StyleMode;
use crate::model::source::AuthorId;
use crate::model::{FollowUser, MessageThread, Profile};
use crate::test_support::{Fake, card, filled_fixture, fixture};
use crate::theme;
use crate::ui::layouts::{build, restyle};
use crate::ui::pages::*;
use opentui::testing::TestApp;
use std::sync::Arc;
use std::time::Duration;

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
/// The trending list lives in one cache file; these tests take turns with it.
static TRENDING_CACHE: std::sync::Mutex<()> = std::sync::Mutex::new(());

mod following;
mod list;
mod messages;
mod profile;
mod search;
mod slots;
