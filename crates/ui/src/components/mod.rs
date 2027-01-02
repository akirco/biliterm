//! Reusable components: the sidebar, cards and covers, the tabs, buttons,
//! notices, the toast, tooltips, the mini player, and the comment tree.

pub mod toast;

pub mod button;
pub mod comments;
pub mod cover;
pub mod download_card;
pub mod mini_player;
pub mod notice;
pub mod related_card;
pub mod sidebar;
pub mod tabs;
pub mod tooltip;
pub mod video_card;

pub use button::text_button;
pub use comments::comment_tree;
pub use cover::Cover;
pub use download_card::{DownloadCard, DownloadItem};
pub use mini_player::MiniPlayer;
pub use notice::add_notice;
pub use related_card::RelatedCard;
pub use sidebar::Sidebar;
pub use tabs::Tab;
pub use tooltip::{Tooltip, attach as attach_tooltip, attach_tip, attach_tip_with};
pub use video_card::VideoCard;
