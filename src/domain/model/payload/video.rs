//! Video detail data: the counters, parts, comments, and the relation seed.

use crate::domain::model::payload::Card;
use crate::domain::model::source::{AuthorId, ContentId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoComment {
    pub author: String,
    pub text: String,
    /// Unix seconds; zero when the API does not carry one.
    pub time: i64,
    pub likes: i64,
    /// The author this comment replies to, shown as "回复 @name". `None` for
    /// a root comment.
    #[serde(default)]
    pub reply_to: Option<String>,
    pub reply_count: usize,
    pub replies: Vec<VideoComment>,
}

/// One part of a multi-part video (分P).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoPart {
    /// The 1-based part number Bilibili shows as "P1".
    pub index: i64,
    pub title: String,
    pub cid: i64,
    /// Length in seconds, so the bar gets the right total per part.
    #[serde(default)]
    pub duration: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoDetail {
    pub id: ContentId,
    pub cid: i64,
    pub title: String,
    pub author: String,
    pub author_id: AuthorId,
    pub danmaku: i64,
    pub cover: String,
    pub desc: String,
    pub play: i64,
    pub like: i64,
    pub coin: i64,
    pub favorite: i64,
    pub share: i64,
    /// Length in seconds, so the bar has a total before the player opens.
    #[serde(default)]
    pub duration: u64,
    /// When the video was published, as a Unix timestamp; the info pane shows
    /// the date. Zero until the info call has answered.
    #[serde(default)]
    pub pubdate: i64,
    /// Every part of a multi-part video; one or none for a single-part video.
    #[serde(default)]
    pub parts: Vec<VideoPart>,
    /// Bilibili's AI-generated content notice from `argue_info.argue_msg`, such
    /// as "含AI生成内容"; empty for videos without one.
    #[serde(default)]
    pub ai_notice: String,
    /// Whether the signed-in user already follows the author. Cached with the
    /// detail, so coming back to a video does not show 关注 again.
    #[serde(default)]
    pub following: bool,
    pub comments: Arc<Vec<VideoComment>>,
    /// Videos related to this one, shown on the 相关 tab.
    #[serde(default)]
    pub related: Vec<Arc<Card>>,
}

impl VideoDetail {
    /// A detail drawn from a card before the info call returns: enough to show
    /// the page, but with the cid, the description and the comments missing.
    pub fn from_card(card: &Card) -> Self {
        Self {
            id: card.id.clone(),
            cid: 0,
            title: card.title.clone(),
            author: card.author.clone(),
            author_id: card.author_id.clone(),
            danmaku: 0,
            cover: card.cover.clone(),
            desc: String::new(),
            play: card.play.unwrap_or(0),
            like: 0,
            coin: 0,
            favorite: 0,
            share: 0,
            duration: card.duration,
            pubdate: 0,
            parts: Vec::new(),
            ai_notice: String::new(),
            following: false,
            comments: Arc::new(Vec::new()),
            related: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Card, VideoDetail};
    use crate::domain::model::source::{AuthorId, ContentId};

    #[test]
    fn a_detail_seeded_from_a_card_keeps_the_length() {
        let card = Card {
            id: ContentId::bilibili("BV1xx411c7mD", 1),
            author_id: AuthorId::bilibili(2),
            title: "t".to_string(),
            author: "a".to_string(),
            cover: String::new(),
            play: Some(1),
            duration: 754,
        };
        let detail = VideoDetail::from_card(&card);
        assert_eq!(detail.duration, 754, "the bar needs a total from the start");
    }
}
