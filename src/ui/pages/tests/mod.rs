//! Headless page tests: every page is drawn from data it was handed, so a
//! `TestApp` can render it without a network or a disk cache.

use super::*;
use crate::domain::model::page::{DownloadTab, HistoryTab, MessageTab, MineTab, PageTab};
use crate::domain::model::preferences::StyleMode;
use crate::domain::model::source::AuthorId;
use crate::domain::model::{FollowUser, MessageThread, Profile};
use crate::infra::api::Provider;
use crate::test_support::{Fake, card, filled_fixture, fixture};
use crate::theme;
use crate::ui::layouts::{build, restyle};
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
mod messages;
mod pages;
mod profile;
mod search;
