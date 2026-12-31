//! The seam between the controller and a content source.
//!
//! A page asks a Provider for data or an account action instead of calling
//! the source client itself, so a test can hand it a fake and drive the whole
//! load path without a network. A provider advertises its Source and
//! Capabilities; the controller checks them before dispatching commands and
//! the view checks them before showing source-specific controls.
//!
//! The real Bilibili provider is a thin wrapper over BiliClient: each method
//! clones the client into the returned future, keeping it static. Errors stay
//! typed as ApiError until the controller turns them into text.

use crate::api::ApiError;
use crate::api::auth::{LoginPoll, LoginQr};
use crate::api::video::VideoPayload;
use crate::model::page::{Page, PageTab};
use crate::model::source::{AuthorId, Capabilities, ContentId, Source};
use crate::model::{Card, Loaded, MessageLine, VideoComment};
use std::future::Future;
use std::pin::Pin;

/// A boxed answer: static so it can be spawned, Send so it can run off the UI
/// thread.
pub(crate) type ApiFuture<T> = Pin<Box<dyn Future<Output = Result<T, ApiError>> + Send + 'static>>;

/// The URL and size of a resolved playable stream.
pub(crate) struct StreamSource {
    pub url: String,
    pub size: i64,
}

fn unsupported<T>(name: &str) -> ApiFuture<T> {
    let name = name.to_string();
    Box::pin(async move { Err(ApiError::Message(format!("当前数据源不支持{name}"))) })
}

/// Everything a page asks a source for, in one place. The default methods keep
/// a test fake small: it only overrides the calls its pages make.
pub(crate) trait Provider: Send + Sync {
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

pub(crate) use bili::BiliProvider;

mod bili;
