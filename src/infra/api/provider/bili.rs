//! The real Bilibili implementation of [`Provider`]: every call becomes a
//! request through the shared client.

use super::{Answer, Provider};
use crate::domain::model::page::{Page, PageTab};
use crate::domain::model::source::{AuthorId, Capabilities, ContentId, Source};
use crate::domain::model::{Card, Loaded, MessageLine, VideoComment};
use crate::infra::api::ApiError;
use crate::infra::api::auth::{LoginPoll, LoginQr};
use crate::infra::api::video::VideoPayload;
use bili::BiliClient;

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

    fn page(&self, page: Page, page_no: u32, keyword: String, tab: PageTab) -> Answer<Loaded> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::infra::api::fetch_page(&client, page, page_no, &keyword, tab).await
        })
    }

    fn user(&self, author: AuthorId) -> Answer<Loaded> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::pages::user(&client, mid).await
        })
    }

    fn user_videos(&self, author: AuthorId, page: u32) -> Answer<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::cards::fetch_user_videos(&client, mid, page).await
        })
    }

    fn folder_items(&self, media_id: i64, page: u32) -> Answer<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::cards::fetch_folder_items(&client, media_id, page).await
        })
    }

    fn messages(&self, talker: i64) -> Answer<Vec<MessageLine>> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::messages::fetch_messages(&client, talker).await
        })
    }

    fn trending_searches(&self) -> Answer<Vec<String>> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::pages::fetch_trending_searches(&client, 50).await
        })
    }

    fn video_extras(&self, id: ContentId, latest: bool) -> Answer<VideoPayload> {
        let client = self.client.clone();
        Box::pin(async move {
            let (bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            Ok(crate::infra::api::video::fetch_video_extras(&client, &bvid, aid, latest).await)
        })
    }

    fn video_card(&self, id: ContentId) -> Answer<Card> {
        let client = self.client.clone();
        Box::pin(async move {
            let (bvid, _aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::video::fetch_video_card(&client, &bvid).await
        })
    }

    fn comments(&self, id: ContentId, latest: bool) -> Answer<Vec<VideoComment>> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::video::fetch_comments(&client, aid, latest).await
        })
    }

    fn play_stream(&self, id: ContentId, cid: i64, quality: u8) -> Answer<(String, i64)> {
        let client = self.client.clone();
        Box::pin(async move {
            let (bvid, _aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::video::fetch_play_stream(&client, &bvid, cid, quality).await
        })
    }

    fn cover(&self, url: String) -> Answer<Vec<u8>> {
        let client = self.client.clone();
        Box::pin(async move { client.get_bytes(&url).await.map_err(ApiError::from) })
    }

    fn is_logged_in(&self) -> bool {
        crate::infra::api::auth::is_logged_in(&self.client)
    }

    fn current_uid(&self) -> Option<AuthorId> {
        crate::infra::api::auth::current_uid(&self.client).map(AuthorId::bilibili)
    }

    fn like(&self, id: ContentId, liked: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::like(&client, aid, liked).await
        })
    }

    fn coin(&self, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::coin(&client, aid).await
        })
    }

    fn favorite(&self, id: ContentId, favorited: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::favorite(&client, aid, favorited).await
        })
    }

    fn follow(&self, author: AuthorId, following: bool) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let mid = bili_author(&author)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::follow(&client, mid, following).await
        })
    }

    fn toview_add(&self, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (bvid, _aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::toview_add(&client, &bvid).await
        })
    }

    fn delete_history(&self, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::delete_history(&client, aid).await
        })
    }

    fn delete_toview(&self, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::delete_toview(&client, aid).await
        })
    }

    fn delete_favorite(&self, media_id: i64, id: ContentId) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::delete_favorite(&client, media_id, aid).await
        })
    }

    fn report_history(&self, id: ContentId, cid: i64, seconds: i64) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::report_history(&client, aid, cid, seconds).await
        })
    }

    fn send_message(&self, talker: i64, text: String) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::send_message(&client, talker, &text).await
        })
    }

    fn add_comment(&self, id: ContentId, text: String) -> Answer<()> {
        let client = self.client.clone();
        Box::pin(async move {
            let (_bvid, aid) = bili_video(&id)?;
            crate::infra::api::ensure_device(&client).await;
            crate::infra::api::actions::add_comment(&client, aid, &text).await
        })
    }

    fn login_qr(&self) -> Answer<LoginQr> {
        let client = self.client.clone();
        Box::pin(async move { crate::infra::api::auth::request_qr(&client).await })
    }

    fn login_poll(&self, key: String) -> Answer<LoginPoll> {
        let client = self.client.clone();
        Box::pin(async move { crate::infra::api::auth::poll_login(&client, &key).await })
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
