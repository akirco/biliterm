//! The narrow surface the controller and input adapters use to drive the view.
//!
//! Internal view modules stay private to `ui`; the rest of the crate reaches
//! them through these semantic entry points instead of patching widgets
//! directly.

pub(crate) use super::components::toast::{notify, notify_toast};
pub(crate) use super::context::{
    ActiveDownload, DownloadView, Images, PlaybackService, ViewContext,
};
pub(crate) use super::dialogs::{help, login as login_dialog};
pub(crate) use super::layouts::{build, place_sidebar, restyle};
pub(crate) use super::pages::favorites::fill_folder_items;
pub(crate) use super::pages::following::fill_user_videos;
pub(crate) use super::pages::messages::fill_thread;
pub(crate) use super::pages::profile::paint_follow_label;
pub(crate) use super::pages::search::fill_trending;
pub(crate) use super::pages::{
    clear_content, clear_list_slots, move_trending, render, show_content_notice, show_error,
    show_loading, turn_trending_page,
};
pub(crate) use super::state::Ui;
pub(crate) use super::style::{border_kind, border_style_of};
pub(crate) use super::video::{
    fill_video_comments, fill_video_info, fill_video_related, paint_flag, render_video_detail,
};
