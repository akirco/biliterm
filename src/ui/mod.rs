//! The view layer: the layouts, the pages, the components, and their styling.
//!
//! `ui` never calls the controller: anything a view wants done goes out as an
//! [`action::Action`] on the layout's proxy. Everything outside `ui` goes
//! through the [`facade`] surface so the view's internal modules stay private.

use crate::domain::model::page::Page;
use crate::domain::model::source::Capabilities;

/// One sidebar entry: the page it opens, its icon, and its label.
pub(crate) type NavEntry = (Page, &'static str, &'static str);

/// Every sidebar entry in the order it is shown, before capability filtering.
pub(crate) const NAV: [NavEntry; 9] = [
    (Page::Recommend, "\u{f015}", "推荐"),
    (Page::Popular, "\u{f06d}", "热门"),
    (Page::Following, "\u{f004}", "关注"),
    (Page::Messages, "\u{f0e0}", "消息"),
    (Page::Search, "\u{f002}", "搜索"),
    (Page::History, "\u{f1da}", "历史"),
    (Page::Favorites, "\u{f005}", "收藏"),
    (Page::Download, "\u{f019}", "下载"),
    (Page::Mine, "\u{f007}", "我的"),
];

/// The sidebar entries the active provider can actually open.
pub(crate) fn nav_entries(capabilities: Capabilities) -> Vec<NavEntry> {
    NAV.iter()
        .copied()
        .filter(|(page, _, _)| capabilities.supports_page(*page))
        .collect()
}

mod components;
mod context;
mod dialogs;
mod facade;
mod format;
mod layouts;
mod pages;
mod prefs;
mod sizes;
mod state;
mod style;
mod video;
mod views;

pub(crate) use facade::{detail, dialog, layout, page, toast, view};
