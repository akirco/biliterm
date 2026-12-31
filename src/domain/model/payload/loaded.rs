//! The payload a page fetch returns: cached as-is and dispatched to a page.

use crate::domain::model::payload::{
    Card, Folder, FollowUser, MessageThread, NoticeItem, Profile, VideoDetail,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Loaded {
    Cards(Vec<Arc<Card>>),
    Following(Vec<FollowUser>, i64),
    Favorites(Vec<Folder>),
    Profile(Box<Profile>),
    Video(Box<VideoDetail>),
    Messages(Vec<MessageThread>),
    Notices(Vec<NoticeItem>),
    Notice(String),
    /// The local download page; the view reads the live queue from its context.
    Download,
}

// The payload is moved into and out of Rc on every load, so keep the enum
// small and only box the large variants.
const _: () = {
    assert!(std::mem::size_of::<Loaded>() <= 40);
    assert!(std::mem::size_of::<Card>() <= 176);
};
