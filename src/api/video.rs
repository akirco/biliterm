//! The detail page's answers: comment trees, the playable stream, and the
//! counters shown beside the player.

use crate::api::{ApiError, StreamSource, require_data};
use crate::model::VideoPart;
use crate::model::source::{AuthorId, ContentId};
use crate::model::{Card, VideoComment};
use crate::text::{clean, normalize_pic};
use bili::comment::CommentReply;
use bili::video::PlayurlRequest;
use bili::{BiliClient, VideoRef};
use std::sync::Arc;

pub(crate) struct VideoExtras {
    pub cid: i64,
    pub desc: String,
    pub danmaku: i64,
    pub like: i64,
    pub coin: i64,
    pub favorite: i64,
    pub share: i64,
    /// Exact length in seconds from the video info call.
    pub duration: i64,
    /// When the video was published, from the video info call.
    pub pubdate: i64,
    /// Every part, for the part picker; one entry for a single-part video.
    pub parts: Vec<VideoPart>,
    /// Bilibili's AI-generated content notice, empty when the video has none.
    pub ai_notice: String,
    /// Whether the user follows the author; `None` when the relation call
    /// failed, so an unknown state is not mistaken for "not following".
    pub following: Option<bool>,
    /// Videos related to this one, for the 相关 tab.
    pub related: Vec<Arc<Card>>,
}

/// The result of the two independent detail calls: counters and comments.
pub(crate) struct VideoPayload {
    pub extras: Option<VideoExtras>,
    pub comments: Result<Vec<VideoComment>, ApiError>,
}

/// The first page of a video's comments.
///
/// The WBI endpoint's `mode` is 3 for the hot list (the 默认 tab) and 2 for
/// newest first (the 最新 tab).
pub(crate) async fn fetch_comments(
    client: &BiliClient,
    aid: i64,
    latest: bool,
) -> Result<Vec<VideoComment>, ApiError> {
    let mode = if latest { 2 } else { 3 };
    let response = client.comment().list_wbi(1, aid, Some(mode), None).await?;
    let replies = require_data(response, "评论列表")?
        .replies
        .unwrap_or_default();
    let authors = authors_of(&replies);
    let mut comments = Vec::with_capacity(replies.len().min(20));
    for reply in replies.iter().take(20) {
        comments.push(map_comment(reply, 0, &authors));
    }
    Ok(comments)
}

/// Every comment's rpid mapped to its author. A reply names its parent by
/// rpid, and the parent may sit outside the handful of children kept, so the
/// whole tree is indexed first.
type Authors = std::collections::HashMap<i64, String>;

fn authors_of(replies: &[CommentReply]) -> Authors {
    fn walk(reply: &CommentReply, into: &mut Authors) {
        into.insert(reply.rpid, clean(&reply.member.uname));
        for child in &reply.replies {
            walk(child, into);
        }
    }
    let mut authors = Authors::new();
    for reply in replies {
        walk(reply, &mut authors);
    }
    authors
}

fn map_comment(reply: &CommentReply, depth: usize, authors: &Authors) -> VideoComment {
    let replies = if depth >= 2 {
        Vec::new()
    } else {
        let mut replies = Vec::with_capacity(reply.replies.len().min(5));
        for child in reply.replies.iter().take(5) {
            replies.push(map_comment(child, depth + 1, authors));
        }
        replies
    };
    VideoComment {
        author: clean(&reply.member.uname),
        text: clean(&reply.content.message),
        time: reply.ctime,
        likes: reply.like,
        reply_to: parent_author(reply, authors),
        reply_count: reply.rcount.max(0) as usize,
        replies,
    }
}

/// The author a comment answers. A root comment answers nobody; a reply names
/// its parent by rpid, and when that parent was not fetched the first @-mention
/// in the text is the fallback.
fn parent_author(reply: &CommentReply, authors: &Authors) -> Option<String> {
    if reply.parent <= 0 || reply.parent == reply.rpid {
        return None;
    }
    if let Some(name) = authors.get(&reply.parent) {
        return Some(name.clone());
    }
    reply
        .content
        .members
        .first()
        .map(|member| clean(&member.uname))
}

/// A video's card, fetched from its bvid, for a download saved before its
/// queue entry was kept.
pub(crate) async fn fetch_video_card(client: &BiliClient, bvid: &str) -> Result<Card, ApiError> {
    let response = client.video().info(VideoRef::Bvid(bvid)).await?;
    let info = require_data(response, "视频信息")?;
    Ok(Card {
        id: ContentId::bilibili(info.bvid, info.aid),
        author_id: AuthorId::bilibili(info.owner.mid.0),
        title: clean(&info.title),
        author: clean(&info.owner.name),
        cover: normalize_pic(&info.pic),
        play: Some(info.stat.view),
        duration: info.duration.max(0) as u64,
    })
}

/// Resolve a playable progressive stream (durl) for a video.
pub(crate) async fn fetch_play_stream(
    client: &BiliClient,
    bvid: &str,
    cid: i64,
    quality: u8,
) -> Result<StreamSource, ApiError> {
    let cid = if cid > 0 {
        cid
    } else {
        let response = client.video().info(VideoRef::Bvid(bvid)).await?;
        let info = require_data(response, "视频信息")?;
        info.cid
    };
    let request = PlayurlRequest {
        video: VideoRef::Bvid(bvid),
        cid,
        qn: Some(i64::from(quality)),
        fnval: Some(1),
        fourk: None,
    };
    let response = client.video().playurl(request).await?;
    let data = require_data(response, "playurl")?;
    let item = data.durl.first().ok_or_else(|| {
        ApiError::Message(
            "该视频只有 DASH 流，内置播放器无法直接播放；可用 mpv 按钮观看".to_string(),
        )
    })?;
    Ok(StreamSource {
        url: item.url.clone(),
        size: item.size,
    })
}

/// The counters beside the player, and the comments under it.
///
/// The two calls are independent, so one failing does not throw away the
/// other's answer: a page still gets its counters when the comment list is
/// rate limited, and its comments when the info call is. Neither failure is
/// fatal to the page, so the two halves are returned separately.
pub(crate) async fn fetch_video_extras(
    client: &BiliClient,
    bvid: &str,
    aid: i64,
    latest: bool,
) -> VideoPayload {
    let comments = fetch_comments(client, aid, latest).await;
    let extras = match client.video().info(VideoRef::Bvid(bvid)).await {
        Ok(response) => require_data(response, "视频详情").ok(),
        Err(_) => None,
    };
    let extras = match extras {
        Some(info) => {
            // The info call names the author, so the relation query can only
            // run after it. A failure leaves the state unknown.
            let following = client
                .user()
                .relation(info.owner.mid.0)
                .await
                .ok()
                .and_then(|response| response.data)
                .map(|relation| relation.is_following());
            Some(VideoExtras {
                cid: info.cid,
                desc: clean(&info.desc),
                danmaku: info.stat.danmaku,
                like: info.stat.like,
                coin: info.stat.coin,
                favorite: info.stat.favorite,
                share: info.stat.share,
                duration: info.duration,
                pubdate: info.pubdate,
                ai_notice: ai_notice(&info.argue_info.argue_msg),
                parts: info
                    .pages
                    .iter()
                    .map(|part| VideoPart {
                        index: part.page,
                        title: clean(&part.part),
                        cid: part.cid,
                        duration: part.duration,
                    })
                    .collect(),
                following,
                related: fetch_related(client, bvid).await,
            })
        }
        None => None,
    };
    VideoPayload { extras, comments }
}

/// The AI-generated content notice from `argue_info.argue_msg`. The field also
/// carries unrelated notices (个人观点, 虚构演绎), so only the AI one is kept.
fn ai_notice(message: &str) -> String {
    let message = clean(message);
    if message.to_ascii_uppercase().contains("AI") {
        message
    } else {
        String::new()
    }
}

/// The related videos of a video, or none when the call fails: the tab shows
/// its empty notice instead of failing the page.
async fn fetch_related(client: &BiliClient, bvid: &str) -> Vec<Arc<Card>> {
    let Ok(response) = client.video().related(VideoRef::Bvid(bvid)).await else {
        return Vec::new();
    };
    let Ok(items) = require_data(response, "相关视频") else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(super::cards::card_from_related)
        .map(Arc::new)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::ai_notice;

    #[test]
    fn ai_notices_are_kept_and_other_notices_are_dropped() {
        assert_eq!(ai_notice("含AI生成内容"), "含AI生成内容");
        assert_eq!(ai_notice("可能含AI生成内容"), "可能含AI生成内容");
        assert_eq!(
            ai_notice("该内容疑似使用AI技术合成，请谨慎甄别"),
            "该内容疑似使用AI技术合成，请谨慎甄别"
        );
        assert_eq!(ai_notice("个人观点，仅供参考"), "");
        assert_eq!(ai_notice("含虚构演绎内容"), "");
        assert_eq!(ai_notice(""), "");
    }
}
