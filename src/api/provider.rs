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
use crate::model::page::Page;
use crate::model::provider::{AuthorId, Capabilities, ContentId, Source};
use crate::model::{Card, Loaded, MessageLine, VideoComment};
use bili::BiliClient;
use std::future::Future;
use std::pin::Pin;

/// A boxed answer: static so it can be spawned, Send so it can run off the UI
/// thread.
pub(crate) type Answer<T> = Pin<Box<dyn Future<Output = Result<T, ApiError>> + Send + 'static>>;

fn unsupported<T>(name: &str) -> Answer<T> {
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
    fn page(&self, page: Page, page_no: u32, keyword: String, tab: usize) -> Answer<Loaded>;
    /// A user's homepage, which the 我的 page's layout draws.
    fn user(&self, author: AuthorId) -> Answer<Loaded>;
    fn user_videos(&self, author: AuthorId, page: u32) -> Answer<Vec<Card>>;
    fn folder_items(&self, media_id: i64, page: u32) -> Answer<Vec<Card>>;
    fn messages(&self, talker: i64) -> Answer<Vec<MessageLine>>;
    fn trending_searches(&self) -> Answer<Vec<String>> {
        unsupported("热搜")
    }
    fn video_extras(&self, _id: ContentId, _latest: bool) -> Answer<VideoPayload> {
        unsupported("视频详情")
    }
    fn video_card(&self, _id: ContentId) -> Answer<Card> {
        unsupported("视频信息")
    }
    fn comments(&self, _id: ContentId, _latest: bool) -> Answer<Vec<VideoComment>> {
        unsupported("评论")
    }
    fn play_stream(&self, _id: ContentId, _cid: i64, _quality: u8) -> Answer<(String, i64)> {
        unsupported("播放流")
    }
    fn cover(&self, _url: String) -> Answer<Vec<u8>> {
        unsupported("封面")
    }

    // Account state and mutations.
    fn is_logged_in(&self) -> bool {
        false
    }
    fn current_uid(&self) -> Option<AuthorId> {
        None
    }
    fn like(&self, _id: ContentId, _liked: bool) -> Answer<()> {
        unsupported("点赞")
    }
    fn coin(&self, _id: ContentId) -> Answer<()> {
        unsupported("投币")
    }
    fn favorite(&self, _id: ContentId, _favorited: bool) -> Answer<()> {
        unsupported("收藏")
    }
    fn follow(&self, _author: AuthorId, _following: bool) -> Answer<()> {
        unsupported("关注")
    }
    fn toview_add(&self, _id: ContentId) -> Answer<()> {
        unsupported("稍后再看")
    }
    fn delete_history(&self, _id: ContentId) -> Answer<()> {
        unsupported("删除历史")
    }
    fn delete_toview(&self, _id: ContentId) -> Answer<()> {
        unsupported("删除稍后再看")
    }
    fn delete_favorite(&self, _media_id: i64, _id: ContentId) -> Answer<()> {
        unsupported("删除收藏")
    }
    fn report_history(&self, _id: ContentId, _cid: i64, _seconds: i64) -> Answer<()> {
        unsupported("历史记录")
    }
    fn send_message(&self, _talker: i64, _text: String) -> Answer<()> {
        unsupported("发送消息")
    }
    fn add_comment(&self, _id: ContentId, _text: String) -> Answer<()> {
        unsupported("评论")
    }
    fn login_qr(&self) -> Answer<LoginQr> {
        unsupported("二维码登录")
    }
    fn login_poll(&self, _key: String) -> Answer<LoginPoll> {
        unsupported("登录状态")
    }
    /// The provider's public web page for a video, if it has one.
    fn page_url(&self, _id: &ContentId) -> Option<String> {
        None
    }
}

fn bili_video(id: &ContentId) -> Result<(String, i64), ApiError> {
    match id {
        ContentId::Bilibili { bvid, aid } => Ok((bvid.clone(), *aid)),
        ContentId::YouTube { .. } => {
            Err(ApiError::Message("哔哩哔哩后端不支持 YouTube 视频".into()))
        }
    }
}

fn bili_author(author: &AuthorId) -> Result<i64, ApiError> {
    match author {
        AuthorId::Bilibili(mid) => Ok(*mid),
        AuthorId::YouTube(_) => Err(ApiError::Message("哔哩哔哩后端不支持 YouTube 用户".into())),
    }
}

/// The real provider: every call becomes a request.
pub(crate) struct BiliProvider {
    client: BiliClient,
}

impl BiliProvider {
    pub(crate) fn new(client: &BiliClient) -> Self {
        Self {
            client: client.clone(),
        }
    }
}

impl Provider for BiliProvider {
    fn source(&self) -> Source {
        Source::Bilibili
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::bilibili()
    }

    fn page(&self, page: Page, page_no: u32, keyword: String, tab: usize) -> Answer<Loaded> {
        let client = self.client.clone();
        Box::pin(async move { super::fetch_page(&client, page, page_no, &keyword, tab).await })
    }

    fn user(&self, author: AuthorId) -> Answer<Loaded> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            super::ensure_device(&client).await;
            super::pages::user(&client, mid).await
        })
    }

    fn user_videos(&self, author: AuthorId, page: u32) -> Answer<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            super::ensure_device(&client).await;
            super::cards::fetch_user_videos(&client, mid, page).await
        })
    }

    fn folder_items(&self, media_id: i64, page: u32) -> Answer<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::cards::fetch_folder_items(&client, media_id, page).await
        })
    }

    fn messages(&self, talker: i64) -> Answer<Vec<MessageLine>> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::messages::fetch_messages(&client, talker).await
        })
    }

    fn trending_searches(&self) -> Answer<Vec<String>> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::pages::fetch_trending_searches(&client, 50).await
        })
    }

    fn video_extras(&self, id: ContentId, latest: bool) -> Answer<VideoPayload> {
        let client = self.client.clone();
        Box::pin(async move {
            let (bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            Ok(super::video::fetch_video_extras(&client, &bvid, aid, latest).await)
        })
    }

    fn video_card(&self, id: ContentId) -> Answer<Card> {
        let client = self.client.clone();
        Box::pin(async move {
            let (bvid, _aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::video::fetch_video_card(&client, &bvid).await
        })
    }

    fn comments(&self, id: ContentId, latest: bool) -> Answer<Vec<VideoComment>> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::video::fetch_comments(&client, aid, latest).await
        })
    }

    fn play_stream(&self, id: ContentId, cid: i64, quality: u8) -> Answer<(String, i64)> {
        let client = self.client.clone();
        Box::pin(async move {
            let (bvid, _aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::video::fetch_play_stream(&client, &bvid, cid, quality).await
        })
    }

    fn cover(&self, url: String) -> Answer<Vec<u8>> {
        let client = self.client.clone();
        Box::pin(async move { client.get_bytes(&url).await.map_err(ApiError::from) })
    }

    fn is_logged_in(&self) -> bool {
        super::auth::is_logged_in(&self.client)
    }

    fn current_uid(&self) -> Option<AuthorId> {
        super::auth::current_uid(&self.client).map(AuthorId::bilibili)
    }

    fn like(&self, id: ContentId, liked: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::like(&client, aid, liked).await
        })
    }

    fn coin(&self, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::coin(&client, aid).await
        })
    }

    fn favorite(&self, id: ContentId, favorited: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::favorite(&client, aid, favorited).await
        })
    }

    fn follow(&self, author: AuthorId, following: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            super::ensure_device(&client).await;
            super::actions::follow(&client, mid, following).await
        })
    }

    fn toview_add(&self, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (bvid, _aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::toview_add(&client, &bvid).await
        })
    }

    fn delete_history(&self, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::delete_history(&client, aid).await
        })
    }

    fn delete_toview(&self, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::delete_toview(&client, aid).await
        })
    }

    fn delete_favorite(&self, media_id: i64, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::delete_favorite(&client, media_id, aid).await
        })
    }

    fn report_history(&self, id: ContentId, cid: i64, seconds: i64) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::report_history(&client, aid, cid, seconds).await
        })
    }

    fn send_message(&self, talker: i64, text: String) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::actions::send_message(&client, talker, &text).await
        })
    }

    fn add_comment(&self, id: ContentId, text: String) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            super::ensure_device(&client).await;
            super::actions::add_comment(&client, aid, &text).await
        })
    }

    fn login_qr(&self) -> Answer<LoginQr> {
        let client = self.client.clone();
        Box::pin(async move { super::auth::request_qr(&client).await })
    }

    fn login_poll(&self, key: String) -> Answer<LoginPoll> {
        let client = self.client.clone();
        Box::pin(async move { super::auth::poll_login(&client, &key).await })
    }

    fn page_url(&self, id: &ContentId) -> Option<String> {
        match id {
            ContentId::Bilibili { bvid, .. } => {
                Some(format!("https://www.bilibili.com/video/{bvid}"))
            }
            ContentId::YouTube { .. } => None,
        }
    }
}
