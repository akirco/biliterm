//! The view layer: the layouts, the pages, the components, and their styling.
//!
//! `ui` never calls the controller: anything a view wants done goes out as an
//! [`action::Action`] on the layout's proxy. Everything outside `ui` goes
//! through the [`facade`] surface so the view's internal modules stay private.

use crate::model::page::Page;
use crate::model::source::Capabilities;

/// One sidebar entry: the page it opens, its icon, and its label.
#[derive(Clone, Copy)]
pub(crate) struct SidebarEntry {
    pub page: Page,
    pub icon: &'static str,
    pub label: &'static str,
}

/// Every sidebar entry in the order it is shown, before capability filtering.
pub(crate) const SIDEBAR: [SidebarEntry; 9] = [
    SidebarEntry {
        page: Page::Recommend,
        icon: "\u{f015}",
        label: "推荐",
    },
    SidebarEntry {
        page: Page::Popular,
        icon: "\u{f06d}",
        label: "热门",
    },
    SidebarEntry {
        page: Page::Following,
        icon: "\u{f004}",
        label: "关注",
    },
    SidebarEntry {
        page: Page::Messages,
        icon: "\u{f0e0}",
        label: "消息",
    },
    SidebarEntry {
        page: Page::Search,
        icon: "\u{f002}",
        label: "搜索",
    },
    SidebarEntry {
        page: Page::History,
        icon: "\u{f1da}",
        label: "历史",
    },
    SidebarEntry {
        page: Page::Favorites,
        icon: "\u{f005}",
        label: "收藏",
    },
    SidebarEntry {
        page: Page::Download,
        icon: "\u{f019}",
        label: "下载",
    },
    SidebarEntry {
        page: Page::Mine,
        icon: "\u{f007}",
        label: "我的",
    },
];

/// The sidebar entries the active provider can actually open.
pub(crate) fn sidebar_entries(capabilities: Capabilities) -> Vec<SidebarEntry> {
    SIDEBAR
        .iter()
        .copied()
        .filter(|entry| capabilities.supports_page(entry.page))
        .collect()
}

mod appearance;
mod components;
mod context;
mod dialogs;
mod facade;
mod format;
mod layouts;
mod pages;
mod sizes;
mod slots;
mod state;
mod style;
mod video;
mod views;

pub(crate) use facade::{detail, dialog, layout, page, toast, view};
