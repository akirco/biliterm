//! The semantic surface the controller and input adapters use to drive the
//! view.
//!
//! Internal view modules stay private to `ui`; the rest of the crate reaches
//! them through these grouped entry points instead of patching widgets
//! directly.

pub mod detail {
    pub use super::super::video::{
        fill_video_comments, fill_video_info, fill_video_related, paint_flag, render_video_detail,
    };
}

pub mod dialog {
    pub use super::super::dialogs::{help, login as login_dialog};
}

pub mod layout {
    pub use super::super::layouts::{build, place_sidebar, restyle};
    pub use super::super::style::border_style_of;
}

pub mod page {
    pub use super::super::pages::favorites::fill_folder_items;
    pub use super::super::pages::following::fill_user_videos;
    pub use super::super::pages::messages::fill_thread;
    pub use super::super::pages::profile::paint_follow_label;
    pub use super::super::pages::search::fill_trending;
    pub use super::super::pages::{
        clear_content, move_trending, render, show_content_notice, show_error, show_loading,
        turn_trending_page,
    };
}

pub mod toast {
    pub use super::super::components::toast::{notify, notify_toast};
}

pub mod view {
    pub use super::super::context::{
        ActiveDownload, CoverService, DownloadView, PlaybackService, ViewContext,
    };
    pub use super::super::state::Ui;
    pub use super::super::video::VideoSeed;
    pub use super::super::views::{DetailView, PageView, SettingsView, Viewer};
}
