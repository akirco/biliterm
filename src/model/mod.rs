//! Pure data shared by the API, the cache, the controller, and the view.
//!
//! Nothing here talks to the network, touches the disk, or draws a widget.

pub(crate) mod interaction;
pub(crate) mod page;
mod payload;
pub(crate) mod preferences;
pub(crate) mod source;
mod step;
pub(crate) mod stream;

pub(crate) use step::Step;

pub(crate) use payload::{
    Card, Folder, FollowUser, Loaded, MessageLine, MessageThread, NoticeItem, Profile, Thread,
    VideoComment, VideoDetail, VideoPart,
};
