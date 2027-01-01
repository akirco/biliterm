//! Pure data shared by the API, the cache, the controller, and the view.
//!
//! Nothing here talks to the network, touches the disk, or draws a widget.

pub mod interaction;
pub mod page;
pub mod payload;
pub mod preferences;
pub mod source;
pub mod step;
pub mod stream;

pub use step::Step;

pub use payload::{
    Card, Folder, FollowUser, Loaded, MessageLine, MessageThread, NoticeItem, Profile, Thread,
    VideoComment, VideoDetail, VideoPart,
};
