//! The seam between the pages and Bilibili.
//!
//! A page asks a `Provider` for its data or an account action instead of calling
//! `api::fetch_*` or `BiliClient` itself, so a test can hand it a fake and
//! drive the whole load path (fetch → fill → grid) without a network.
//!
//! The real backend is a thin wrapper over `BiliClient`: each method clones the
//! client into the returned future, which keeps the future `'static` and lets
//! `App::spawn` take it as-is. Errors stay typed as [`ApiError`] until the
//! controller turns them into text for the page.

use crate::api::ApiError;
use crate::api::auth::{LoginPoll, LoginQr};
use crate::api::video::VideoPayload;
use crate::model::page::Page;
use crate::model::provider::{Capabilities, Source};
use crate::model::{Card, Loaded, MessageLine, VideoComment};
use bili::BiliClient;
use std::future::Future;
use std::pin::Pin;

/// A boxed answer: `'static` so it can be spawned, `Send` so it can run off the
/// UI thread.
pub(crate) type Answer<T> = Pin<Box<dyn Future<Output = Result<T, ApiError>> + Send + 'static>>;

fn unsupported<T>(name: &str) -> Answer<T> {
    let name = name.to_string();
    Box::pin(async move { Err(ApiError::Message(format!("当前数据源不支持{name}"))) })
}

/// Everything the pages ask Bilibili for, in one place. The default methods
/// keep a page-test fake small: it only overrides the calls its pages make.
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
    fn user(&self, mid: i64) -> Answer<Loaded>;
    fn user_videos(&self, mid: i64, page: u32) -> Answer<Vec<Card>>;
    fn folder_items(&self, media_id: i64, page: u32) -> Answer<Vec<Card>>;
    fn messages(&self, talker: i64) -> Answer<Vec<MessageLine>>;
    fn hot_searches(&self) -> Answer<Vec<String>> {
        unsupported("热搜")
    }
    fn video_extras(&self, _bvid: String, _aid: i64, _latest: bool) -> Answer<VideoPayload> {
        unsupported("视频详情")
    }
    fn comments(&self, _aid: i64, _latest: bool) -> Answer<Vec<VideoComment>> {
        unsupported("评论")
    }
    fn play_stream(&self, _bvid: String, _cid: i64, _quality: u8) -> Answer<(String, i64)> {
        unsupported("播放流")
    }
    fn cover(&self, _url: String) -> Answer<Vec<u8>> {
        unsupported("封面")
    }

    // Account state and mutations.
    fn is_logged_in(&self) -> bool {
        false
    }
    fn current_uid(&self) -> Option<i64> {
        None
    }
    fn like(&self, _aid: i64, _liked: bool) -> Answer<()> {
        unsupported("点赞")
    }
    fn coin(&self, _aid: i64) -> Answer<()> {
        unsupported("投币")
    }
    fn favorite(&self, _aid: i64, _favorited: bool) -> Answer<()> {
        unsupported("收藏")
    }
    fn follow(&self, _mid: i64, _following: bool) -> Answer<()> {
        unsupported("关注")
    }
    fn toview_add(&self, _bvid: String) -> Answer<()> {
        unsupported("稍后再看")
    }
    fn report_history(&self, _aid: i64, _cid: i64, _seconds: i64) -> Answer<()> {
        unsupported("历史记录")
    }
    fn send_message(&self, _talker: i64, _text: String) -> Answer<()> {
        unsupported("发送消息")
    }
    fn add_comment(&self, _aid: i64, _text: String) -> Answer<()> {
        unsupported("评论")
    }
    fn login_qr(&self) -> Answer<LoginQr> {
        unsupported("二维码登录")
    }
    fn login_poll(&self, _key: String) -> Answer<LoginPoll> {
        unsupported("登录状态")
    }
}

/// The real thing: every call becomes a request.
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

    fn user(&self, mid: i64) -> Answer<Loaded> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::pages::user(&client, mid).await
        })
    }

    fn user_videos(&self, mid: i64, page: u32) -> Answer<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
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

    fn hot_searches(&self) -> Answer<Vec<String>> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::pages::fetch_hot_searches(&client, 50).await
        })
    }

    fn video_extras(&self, bvid: String, aid: i64, latest: bool) -> Answer<VideoPayload> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            Ok(super::video::fetch_video_extras(&client, &bvid, aid, latest).await)
        })
    }

    fn comments(&self, aid: i64, latest: bool) -> Answer<Vec<VideoComment>> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::video::fetch_comments(&client, aid, latest).await
        })
    }

    fn play_stream(&self, bvid: String, cid: i64, quality: u8) -> Answer<(String, i64)> {
        let client = self.client.clone();
        Box::pin(async move {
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

    fn current_uid(&self) -> Option<i64> {
        super::auth::current_uid(&self.client)
    }

    fn like(&self, aid: i64, liked: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::actions::like(&client, aid, liked).await
        })
    }

    fn coin(&self, aid: i64) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::actions::coin(&client, aid).await
        })
    }

    fn favorite(&self, aid: i64, favorited: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::actions::favorite(&client, aid, favorited).await
        })
    }

    fn follow(&self, mid: i64, following: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::actions::follow(&client, mid, following).await
        })
    }

    fn toview_add(&self, bvid: String) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::actions::toview_add(&client, &bvid).await
        })
    }

    fn report_history(&self, aid: i64, cid: i64, seconds: i64) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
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

    fn add_comment(&self, aid: i64, text: String) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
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
}
