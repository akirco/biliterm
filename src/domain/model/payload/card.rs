//! Cards and the small list entries that share their shape.

use crate::domain::model::source::{AuthorId, ContentId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Card {
    pub id: ContentId,
    pub author_id: AuthorId,
    pub title: String,
    pub author: String,
    pub cover: String,
    /// Play count, or None when the endpoint does not carry it.
    pub play: Option<i64>,
    /// Length in seconds.
    pub duration: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FollowUser {
    pub mid: AuthorId,
    pub name: String,
    pub sign: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Folder {
    pub media_id: i64,
    pub title: String,
    pub count: i64,
}
