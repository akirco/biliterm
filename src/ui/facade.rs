//! The semantic surface the controller and input adapters use to drive the
//! view.
//!
//! Internal view modules stay private to `ui`; the rest of the crate reaches
//! them through these grouped entry points instead of patching widgets
//! directly.

pub(crate) mod detail {
    pub(crate) use super::super::video::{
        fill_video_comments, fill_video_info, fill_video_related, paint_flag, render_video_detail,
    };
}

pub(crate) mod dialog {
    pub(crate) use super::super::dialogs::{help, login as login_dialog};
}

pub(crate) mod layout {
    pub(crate) use super::super::layouts::{build, place_sidebar, restyle};
    pub(crate) use super::super::style::border_style_of;
}

pub(crate) mod page {
    pub(crate) use super::super::pages::favorites::fill_folder_items;
    pub(crate) use super::super::pages::following::fill_user_videos;
    pub(crate) use super::super::pages::messages::fill_thread;
    pub(crate) use super::super::pages::profile::paint_follow_label;
    pub(crate) use super::super::pages::search::fill_trending;
    pub(crate) use super::super::pages::{
        clear_content, move_trending, render, show_content_notice, show_error, show_loading,
        turn_trending_page,
    };
}

pub(crate) mod toast {
    pub(crate) use super::super::components::toast::{notify, notify_toast};
}

pub(crate) mod view {
    pub(crate) use super::super::context::{
        ActiveDownload, CoverService, DownloadView, PlaybackService, ViewContext,
    };
    pub(crate) use super::super::state::Ui;
    pub(crate) use super::super::video::VideoSeed;
    pub(crate) use super::super::views::{DetailView, PageView, SettingsView, Viewer};
}
