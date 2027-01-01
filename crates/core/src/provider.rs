//! The seam between the application and a content source.
//!
//! A page asks a Provider for data or an account action instead of calling
//! the source client itself, so a test can hand it a fake and drive the whole
//! load path without a network. A provider advertises its Source and
//! Capabilities; the controller checks them before dispatching commands and
//! the view checks them before showing source-specific controls.

use crate::model::page::{Page, PageTab};
use crate::model::source::{AuthorId, Capabilities, ContentId, Source};
use crate::model::{Card, Loaded, MessageLine, VideoComment, VideoPart};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// A boxed answer: static so it can be spawned, Send so it can run off the UI
/// thread.
pub type ApiFuture<T> = Pin<Box<dyn Future<Output = Result<T, ApiError>> + Send + 'static>>;

/// The URL and size of a resolved playable stream.
pub struct StreamSource {
    pub url: String,
    pub size: i64,
}

/// What can go wrong while talking to a source.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("接口返回 code={code}：{message}")]
    Code { code: i64, message: String },
    #[error("{0}")]
    Message(String),
}

/// The pages show errors as text, so the boundary conversion lives here.
impl From<ApiError> for String {
    fn from(error: ApiError) -> Self {
        error.to_string()
    }
}

/// The URL the QR code shows and the key that identifies this attempt.
pub struct LoginQr {
    pub url: String,
    pub key: String,
}

/// What one status poll said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginPoll {
    /// Not scanned yet.
    Waiting,
    /// Scanned, waiting for confirmation on the phone.
    Scanned,
    /// Confirmed; the cookies are written and the session is live.
    Done,
    /// The QR code expired; the dialog asks for a new one.
    Expired,
}

/// The detail page's counters and metadata; a source fills what it has.
pub struct VideoExtras {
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
pub struct VideoPayload {
    pub extras: Option<VideoExtras>,
    pub comments: Result<Vec<VideoComment>, ApiError>,
}

fn unsupported<T>(name: &str) -> ApiFuture<T> {
    let name = name.to_string();
    Box::pin(async move { Err(ApiError::Message(format!("当前数据源不支持{name}"))) })
}

/// Everything a page asks a source for, in one place. The default methods keep
/// a test fake small: it only overrides the calls its pages make.
pub trait Provider: Send + Sync {
    /// Which source this provider speaks to.
    fn source(&self) -> Source {
        Source::Bilibili
    }

    /// What optional features this provider supports.
    fn capabilities(&self) -> Capabilities {
        Capabilities::bilibili()
    }

    /// A sidebar page, with its login gate.
    fn page(&self, page: Page, page_no: u32, keyword: String, tab: PageTab) -> ApiFuture<Loaded>;
    /// A user's homepage, which the 我的 page's layout draws.
    fn user(&self, author: AuthorId) -> ApiFuture<Loaded>;
    fn user_videos(&self, author: AuthorId, page: u32) -> ApiFuture<Vec<Card>>;
    fn folder_items(&self, media_id: i64, page: u32) -> ApiFuture<Vec<Card>>;
    fn messages(&self, talker: i64) -> ApiFuture<Vec<MessageLine>>;
    fn trending_searches(&self) -> ApiFuture<Vec<String>> {
        unsupported("热搜")
    }
    fn video_extras(&self, _id: ContentId, _latest: bool) -> ApiFuture<VideoPayload> {
        unsupported("视频详情")
    }
    fn video_card(&self, _id: ContentId) -> ApiFuture<Card> {
        unsupported("视频信息")
    }
    fn comments(&self, _id: ContentId, _latest: bool) -> ApiFuture<Vec<VideoComment>> {
        unsupported("评论")
    }
    fn play_stream(&self, _id: ContentId, _cid: i64, _quality: u8) -> ApiFuture<StreamSource> {
        unsupported("播放流")
    }
    fn cover(&self, _url: String) -> ApiFuture<Vec<u8>> {
        unsupported("封面")
    }

    // Account state and mutations.
    fn is_logged_in(&self) -> bool {
        false
    }
    fn current_uid(&self) -> Option<AuthorId> {
        None
    }
    fn like(&self, _id: ContentId, _liked: bool) -> ApiFuture<()> {
        unsupported("点赞")
    }
    fn coin(&self, _id: ContentId) -> ApiFuture<()> {
        unsupported("投币")
    }
    fn favorite(&self, _id: ContentId, _favorited: bool) -> ApiFuture<()> {
        unsupported("收藏")
    }
    fn follow(&self, _author: AuthorId, _following: bool) -> ApiFuture<()> {
        unsupported("关注")
    }
    fn add_to_watch_later(&self, _id: ContentId) -> ApiFuture<()> {
        unsupported("稍后再看")
    }
    fn delete_history(&self, _id: ContentId) -> ApiFuture<()> {
        unsupported("删除历史")
    }
    fn remove_from_watch_later(&self, _id: ContentId) -> ApiFuture<()> {
        unsupported("删除稍后再看")
    }
    fn delete_favorite(&self, _media_id: i64, _id: ContentId) -> ApiFuture<()> {
        unsupported("删除收藏")
    }
    fn report_history(&self, _id: ContentId, _cid: i64, _seconds: i64) -> ApiFuture<()> {
        unsupported("历史记录")
    }
    fn send_message(&self, _talker: i64, _text: String) -> ApiFuture<()> {
        unsupported("发送消息")
    }
    fn add_comment(&self, _id: ContentId, _text: String) -> ApiFuture<()> {
        unsupported("评论")
    }
    fn login_qr(&self) -> ApiFuture<LoginQr> {
        unsupported("二维码登录")
    }
    fn login_poll(&self, _key: String) -> ApiFuture<LoginPoll> {
        unsupported("登录状态")
    }
    /// The provider's public web page for a video, if it has one.
    fn page_url(&self, _id: &ContentId) -> Option<String> {
        None
    }
}
