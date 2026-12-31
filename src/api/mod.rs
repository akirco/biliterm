//! The Bilibili boundary: requests in, payload types out.
//!
//! One submodule per answer shape (cards, messages, video) and one for the
//! sidebar pages, plus `fetch_page`, which only routes. Shared payloads live
//! in `model`; the API-only extras are re-exported here.

use crate::model::Loaded;
use crate::model::page::{Page, PageTab};
use bili::BiliClient;
use std::sync::atomic::{AtomicBool, Ordering};

mod actions;
mod auth;
mod cards;
mod messages;
mod pages;
mod provider;
mod registry;
mod video;

pub(crate) use auth::LoginPoll;
pub(crate) use provider::ApiFuture;
pub(crate) use provider::{BiliProvider, Provider, StreamSource};
pub(crate) use registry::Providers;
pub(crate) use video::VideoPayload;

/// What can go wrong while talking to Bilibili.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ApiError {
    #[error("{0}")]
    Request(#[from] bili::BiliError),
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

/// Unwrap the `data` field, naming the endpoint when it is empty. Every fetch
/// used to repeat the same four-line `ok_or_else` block.
pub(super) fn require_data<T>(
    response: bili::BiliResponse<T>,
    endpoint: &str,
) -> Result<T, ApiError> {
    response.data.ok_or_else(|| ApiError::Code {
        code: response.code,
        message: format!("{endpoint}接口返回没有返回数据"),
    })
}

/// Whether the device id has been bootstrapped. It only has to happen once per
/// process, so later page loads do not spend a request on it.
static BOOTSTRAPPED: AtomicBool = AtomicBool::new(false);

/// Make sure the device cookies, including `buvid3`, exist before a request.
///
/// A failed bootstrap must not mark the process as ready: without `buvid3`
/// every later request keeps getting HTTP 412, and the old code swallowed the
/// error and never tried again.
pub(crate) async fn ensure_device(client: &BiliClient) {
    if BOOTSTRAPPED.load(Ordering::Relaxed) {
        return;
    }
    if client.bootstrap_buvid().await.is_ok() {
        BOOTSTRAPPED.store(true, Ordering::Relaxed);
    }
}

/// Ask the page's own module for its answer. The login gate and the mapping
/// live with the page, so this stays a table.
pub(crate) async fn fetch_page(
    client: &BiliClient,
    page: Page,
    page_no: u32,
    keyword: &str,
    tab: PageTab,
) -> Result<Loaded, ApiError> {
    ensure_device(client).await;
    match page {
        Page::Recommend => pages::recommend(client).await,
        Page::Popular => pages::popular(client, page_no).await,
        Page::Search => pages::search(client, keyword, page_no).await,
        Page::History => match tab {
            PageTab::History(tab) => pages::history(client, tab).await,
            _ => Err(ApiError::Message("历史页面请求缺少历史标签".into())),
        },
        Page::Following => pages::following(client, page_no).await,
        Page::Favorites => pages::favorites(client).await,
        // The download page is local state; the controller never asks a
        // provider for it, but the page enum still routes here exhaustively.
        Page::Download => Ok(Loaded::Download),
        Page::Mine => pages::mine(client).await,
        Page::Messages => match tab {
            PageTab::Messages(tab) => pages::messages(client, tab).await,
            _ => Err(ApiError::Message("消息页面请求缺少消息标签".into())),
        },
    }
}
