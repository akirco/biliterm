//! The detail page's answers: comment trees, the playable stream, and the
//! counters shown beside the player.

use crate::api::VideoComment;
use crate::api::{ApiError, VideoPart, expect_data};
use crate::format::{clean, clip, count, format_date};
use bili::comment::CommentReply;
use bili::video::PlayurlRequest;
use bili::{BiliClient, VideoRef};

pub(crate) struct VideoExtras {
    pub cid: i64,
    pub desc: String,
    pub danmaku: String,
    pub like: String,
    pub coin: String,
    pub favorite: String,
    pub share: String,
    /// Exact length in seconds from the video info call.
    pub duration: i64,
    /// When the video was published, from the video info call.
    pub pubdate: i64,
    /// Every part, for the part picker; one entry for a single-part video.
    pub parts: Vec<VideoPart>,
    /// Whether the user follows the author; `None` when the relation call
    /// failed, so an unknown state is not mistaken for "not following".
    pub following: Option<bool>,
}

/// The first page of a video's comments.
///
/// "Latest" uses the legacy endpoint, which is the only one that sorts by
/// time; it is deprecated and may fail, so that request falls back to the hot
/// list instead of reporting the failure.
pub(crate) async fn fetch_comments(
    client: &BiliClient,
    aid: i64,
    latest: bool,
) -> Result<Vec<VideoComment>, String> {
    let latest_replies = if latest {
        client
            .comment()
            .list(1, aid, Some(0), Some(1), Some(20))
            .await
            .ok()
            .and_then(|response| response.data)
            .map(|data| data.replies.unwrap_or_default())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let replies = if latest_replies.is_empty() {
        let response = client
            .comment()
            .list_wbi(1, aid, Some(2), None)
            .await
            .map_err(|error| ApiError::from(error).to_string())?;
        expect_data(response, "评论列表")?
            .replies
            .unwrap_or_default()
    } else {
        latest_replies
    };
    let authors = authors_of(&replies);
    Ok(replies
        .iter()
        .take(20)
        .map(|reply| map_comment(reply, 0, &authors))
        .collect())
}

/// Every comment's rpid mapped to its author. A reply names its parent by
/// rpid, and the parent may sit outside the handful of children kept, so the
/// whole tree is indexed first.
type Authors = std::collections::HashMap<i64, String>;

fn authors_of(replies: &[CommentReply]) -> Authors {
    fn walk(reply: &CommentReply, into: &mut Authors) {
        into.insert(reply.rpid, clip(&reply.member.uname, 16));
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

/// The date of a comment: the API's own text when it has one, the timestamp
/// formatted otherwise.
fn comment_time(reply: &CommentReply) -> String {
    // The API's own text is relative ("5分钟前"), so the timestamp is
    // formatted into a plain date instead.
    if reply.ctime > 0 {
        return format_date(reply.ctime);
    }
    reply.reply_control.time_desc.trim().to_string()
}

fn map_comment(reply: &CommentReply, depth: usize, authors: &Authors) -> VideoComment {
    let replies = if depth >= 2 {
        Vec::new()
    } else {
        reply
            .replies
            .iter()
            .take(5)
            .map(|child| map_comment(child, depth + 1, authors))
            .collect()
    };
    VideoComment {
        author: clip(&reply.member.uname, 16),
        text: clean(&reply.content.message),
        time: comment_time(reply),
        likes: count(reply.like),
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
        .map(|member| clip(&member.uname, 16))
}

/// Resolve a playable progressive stream (durl) for a video.
pub(crate) async fn fetch_play_stream(
    client: &BiliClient,
    bvid: &str,
    cid: i64,
    quality: u8,
) -> Result<(String, i64), ApiError> {
    let cid = if cid > 0 {
        cid
    } else {
        let response = client.video().info(VideoRef::Bvid(bvid)).await?;
        let info = expect_data(response, "视频信息")?;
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
    let data = expect_data(response, "playurl")?;
    let item = data.durl.first().ok_or_else(|| {
        ApiError::Message(
            "该视频只有 DASH 流，内置播放器无法直接播放；可用 mpv 按钮观看".to_string(),
        )
    })?;
    Ok((item.url.clone(), item.size))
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
) -> (Option<VideoExtras>, Result<Vec<VideoComment>, String>) {
    let comments = fetch_comments(client, aid, latest).await;
    let extras = match client.video().info(VideoRef::Bvid(bvid)).await {
        Ok(response) => expect_data(response, "视频详情").ok(),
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
                danmaku: count(info.stat.danmaku),
                like: count(info.stat.like),
                coin: count(info.stat.coin),
                favorite: count(info.stat.favorite),
                share: count(info.stat.share),
                duration: info.duration,
                pubdate: info.pubdate,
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
            })
        }
        None => None,
    };
    (extras, comments)
}
