//! The real Bilibili implementation of [`Provider`]: every call becomes a
//! request through the shared client.

use crate::BiliResultExt;
use bili::BiliClient;
use biliterm_core::model::page::{Page, PageTab};
use biliterm_core::model::source::{AuthorId, Capabilities, ContentId, Source};
use biliterm_core::model::{Card, Loaded, MessageLine, VideoComment};
use biliterm_core::provider::{
    ApiError, ApiFuture, LoginPoll, LoginQr, Provider, StreamSource, VideoPayload,
};

struct BiliVideo {
    bvid: String,
    aid: i64,
}

fn bili_video(id: &ContentId) -> Result<BiliVideo, ApiError> {
    match id {
        ContentId::Bilibili { bvid, aid } => Ok(BiliVideo {
            bvid: bvid.clone(),
            aid: *aid,
        }),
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
pub struct BiliProvider {
    client: BiliClient,
}

impl BiliProvider {
    pub fn new(client: &BiliClient) -> Self {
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

    fn page(&self, page: Page, page_no: u32, keyword: String, tab: PageTab) -> ApiFuture<Loaded> {
        let client = self.client.clone();
        Box::pin(async move { crate::fetch_page(&client, page, page_no, &keyword, tab).await })
    }

    fn user(&self, author: AuthorId) -> ApiFuture<Loaded> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            crate::ensure_device(&client).await;
            crate::pages::user(&client, mid).await
        })
    }

    fn user_videos(&self, author: AuthorId, page: u32) -> ApiFuture<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            crate::ensure_device(&client).await;
            crate::cards::fetch_user_videos(&client, mid, page).await
        })
    }

    fn folder_items(&self, media_id: i64, page: u32) -> ApiFuture<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::ensure_device(&client).await;
            crate::cards::fetch_folder_items(&client, media_id, page).await
        })
    }

    fn messages(&self, talker: i64) -> ApiFuture<Vec<MessageLine>> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::ensure_device(&client).await;
            crate::messages::fetch_messages(&client, talker).await
        })
    }

    fn trending_searches(&self) -> ApiFuture<Vec<String>> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::ensure_device(&client).await;
            crate::pages::fetch_trending_searches(&client, 50).await
        })
    }

    fn video_extras(&self, id: ContentId, latest: bool) -> ApiFuture<VideoPayload> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { bvid, aid } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            Ok(crate::video::fetch_video_extras(&client, &bvid, aid, latest).await)
        })
    }

    fn video_card(&self, id: ContentId) -> ApiFuture<Card> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { bvid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::video::fetch_video_card(&client, &bvid).await
        })
    }

    fn comments(&self, id: ContentId, latest: bool) -> ApiFuture<Vec<VideoComment>> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::video::fetch_comments(&client, aid, latest).await
        })
    }

    fn play_stream(&self, id: ContentId, cid: i64, quality: u8) -> ApiFuture<StreamSource> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { bvid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::video::fetch_play_stream(&client, &bvid, cid, quality).await
        })
    }

    fn cover(&self, url: String) -> ApiFuture<Vec<u8>> {
        let client = self.client.clone();
        Box::pin(async move { client.get_bytes(&url).await.bili() })
    }

    fn is_logged_in(&self) -> bool {
        crate::auth::is_logged_in(&self.client)
    }

    fn current_uid(&self) -> Option<AuthorId> {
        crate::auth::current_uid(&self.client).map(AuthorId::bilibili)
    }

    fn like(&self, id: ContentId, liked: bool) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::like(&client, aid, liked).await
        })
    }

    fn coin(&self, id: ContentId) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::coin(&client, aid).await
        })
    }

    fn favorite(&self, id: ContentId, favorited: bool) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::favorite(&client, aid, favorited).await
        })
    }

    fn follow(&self, author: AuthorId, following: bool) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            crate::ensure_device(&client).await;
            crate::actions::follow(&client, mid, following).await
        })
    }

    fn add_to_watch_later(&self, id: ContentId) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { bvid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::toview_add(&client, &bvid).await
        })
    }

    fn delete_history(&self, id: ContentId) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::delete_history(&client, aid).await
        })
    }

    fn remove_from_watch_later(&self, id: ContentId) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::delete_toview(&client, aid).await
        })
    }

    fn delete_favorite(&self, media_id: i64, id: ContentId) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::delete_favorite(&client, media_id, aid).await
        })
    }

    fn report_history(&self, id: ContentId, cid: i64, seconds: i64) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::report_history(&client, aid, cid, seconds).await
        })
    }

    fn send_message(&self, talker: i64, text: String) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::ensure_device(&client).await;
            crate::actions::send_message(&client, talker, &text).await
        })
    }

    fn add_comment(&self, id: ContentId, text: String) -> ApiFuture<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let BiliVideo { aid, .. } = bili_video(&id)?;
            crate::ensure_device(&client).await;
            crate::actions::add_comment(&client, aid, &text).await
        })
    }

    fn login_qr(&self) -> ApiFuture<LoginQr> {
        let client = self.client.clone();
        Box::pin(async move { crate::auth::request_qr(&client).await })
    }

    fn login_poll(&self, key: String) -> ApiFuture<LoginPoll> {
        let client = self.client.clone();
        Box::pin(async move { crate::auth::poll_login(&client, &key).await })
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
