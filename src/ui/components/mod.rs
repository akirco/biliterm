//! Reusable components: the sidebar, the card, the tabs, buttons, notices,
//! the toast, and the comment tree.

pub(crate) mod toast;

mod button;
mod comments;
mod cover;
mod download_card;
mod mini_player;
mod notice;
mod related_card;
mod sidebar;
mod tabs;
mod tooltip;
mod video_card;

pub(crate) use button::text_button;
pub(crate) use comments::comment_tree;
pub(crate) use cover::Cover;
pub(crate) use download_card::{DownloadCard, DownloadItem};
pub(crate) use mini_player::MiniPlayer;
pub(crate) use notice::add_notice;
pub(crate) use related_card::RelatedCard;
pub(crate) use sidebar::Sidebar;
pub(crate) use tabs::Tab;
pub(crate) use tooltip::{Tooltip, attach as attach_tooltip, attach_tip, attach_tip_with};
pub(crate) use video_card::VideoCard;
