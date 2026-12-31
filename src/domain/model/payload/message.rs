//! Message threads, message lines, and notification rows.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MessageThread {
    pub talker_id: i64,
    pub name: String,
    pub last: String,
    pub unread: i64,
}

/// The conversation a message page has open: the id the API needs, and the
/// name the header and the message prefixes show.
#[derive(Clone, Debug)]
pub struct Thread {
    pub talker: i64,
    pub name: String,
}

impl From<&MessageThread> for Thread {
    /// The conversation behind `thread`, once it is the one being read.
    fn from(thread: &MessageThread) -> Self {
        Self {
            talker: thread.talker_id,
            name: thread.name.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MessageLine {
    pub outgoing: bool,
    pub text: String,
}

/// One row of the notification tabs (回复与@ / 收到喜欢 / 新增粉丝).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NoticeItem {
    /// Who caused the notification; several names joined for a like.
    pub who: String,
    /// What they did: 回复了你 / 提到了你 / 赞了你的作品 / 关注了你.
    pub action: String,
    /// The reply text, the liked work, or the follower's signature.
    pub detail: String,
    /// The video or dynamic title the notification belongs to, if any.
    pub title: String,
    /// Unix seconds.
    pub time: i64,
}
