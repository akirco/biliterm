//! The seam between the pages and Bilibili.
//!
//! A page asks a `Backend` for its data instead of calling `api::fetch_*`
//! itself, so a test can hand it a fake and drive the whole load path
//! (fetch → fill → grid) without a network.
//!
//! The real backend is a thin wrapper over `BiliClient`: each method clones the
//! client into the returned future, which keeps the future `'static` and lets
//! `App::spawn` take it as-is.

use crate::model::page::Page;
use crate::model::{Card, Loaded, MessageLine};
use bili::BiliClient;
use std::future::Future;
use std::pin::Pin;

/// A boxed answer: `'static` so it can be spawned, `Send` so it can run off the
/// UI thread.
pub(crate) type Answer<T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'static>>;

/// Everything a page loads, in one place. Errors are already text: the pages
/// show them as-is, and the conversion happens once, here.
pub(crate) trait Backend: Send + Sync {
    /// A sidebar page, with its login gate.
    fn page(&self, page: Page, page_no: u32, keyword: String, tab: usize) -> Answer<Loaded>;
    /// A user's homepage, which the 我的 page's layout draws.
    fn user(&self, mid: i64) -> Answer<Loaded>;
    fn user_videos(&self, mid: i64, page: u32) -> Answer<Vec<Card>>;
    fn folder_items(&self, media_id: i64, page: u32) -> Answer<Vec<Card>>;
    fn messages(&self, talker: i64) -> Answer<Vec<MessageLine>>;
}

/// The real thing: every call becomes a request.
pub(crate) struct BiliBackend {
    client: BiliClient,
}

impl BiliBackend {
    pub(crate) fn new(client: &BiliClient) -> Self {
        Self {
            client: client.clone(),
        }
    }
}

impl Backend for BiliBackend {
    fn page(&self, page: Page, page_no: u32, keyword: String, tab: usize) -> Answer<Loaded> {
        let client = self.client.clone();
        Box::pin(async move {
            super::fetch_page(&client, page, page_no, &keyword, tab)
                .await
                .map_err(String::from)
        })
    }

    fn user_videos(&self, mid: i64, page: u32) -> Answer<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::cards::fetch_user_videos(&client, mid, page)
                .await
                .map_err(String::from)
        })
    }

    fn user(&self, mid: i64) -> Answer<Loaded> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::pages::user(&client, mid).await.map_err(String::from)
        })
    }

    fn folder_items(&self, media_id: i64, page: u32) -> Answer<Vec<Card>> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::cards::fetch_folder_items(&client, media_id, page)
                .await
                .map_err(String::from)
        })
    }

    fn messages(&self, talker: i64) -> Answer<Vec<MessageLine>> {
        let client = self.client.clone();
        Box::pin(async move {
            super::ensure_device(&client).await;
            super::messages::fetch_messages(&client, talker)
                .await
                .map_err(String::from)
        })
    }
}
