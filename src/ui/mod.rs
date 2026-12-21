//! The view layer: the layouts, the pages, the components, and their styling.
//!
//! `ui` never calls the controller: anything a view wants done goes out as an
//! [`state::Action`] on the layout's proxy.

/// The sidebar entries: the icon and the label, in the order they are shown.
pub(crate) const NAV: [(&str, &str); 8] = [
    ("\u{f015}", "推荐"),
    ("\u{f06d}", "热门"),
    ("\u{f004}", "关注"),
    ("\u{f0e0}", "消息"),
    ("\u{f002}", "搜索"),
    ("\u{f1da}", "历史"),
    ("\u{f005}", "收藏"),
    ("\u{f007}", "我的"),
];

pub(crate) mod components;
pub(crate) mod context;
pub(crate) mod dialogs;
mod dims;
mod format;
pub(crate) mod layouts;
pub(crate) mod pages;
pub(crate) mod state;
pub(crate) mod style;
pub(crate) mod video;
pub(crate) use video::render_video_detail;
