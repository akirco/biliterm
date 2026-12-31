//! A user's homepage profile.

use crate::domain::model::payload::Card;
use crate::domain::model::source::AuthorId;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub uid: AuthorId,
    pub level: i64,
    pub coins: f64,
    pub sign: String,
    pub videos: Vec<Arc<Card>>,
    /// Whether the signed-in user follows this one. `None` for the 我的 page,
    /// where following yourself is meaningless, and when not signed in.
    #[serde(default)]
    pub following: Option<bool>,
}
