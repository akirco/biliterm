//! API answers to card lists: the fetchers per endpoint and their pure
//! mapping to [`Card`].

mod convert;

use convert::{
    card_from_favorite, card_from_history, card_from_search, card_from_user_video,
    card_from_watch_later,
};
pub(super) use convert::{card_from_popular, card_from_recommend, card_from_related};

use crate::BiliResultExt;
use crate::require_data;
use bili::BiliClient;
use bili::search::SearchVideo;
use biliterm_core::model::Card;
use biliterm_core::model::page::HistoryTab;
use biliterm_core::provider::ApiError;
use serde::Deserialize;

pub async fn fetch_search(
    client: &BiliClient,
    keyword: &str,
    page: u32,
) -> Result<Vec<Card>, ApiError> {
    let response = client
        .search()
        .query(keyword, Some(i64::from(page)), Some(50), "video")
        .await
        .bili()?;
    let data = require_data(response, "搜索")?;
    let items = data
        .result
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut cards = Vec::with_capacity(items.len());
    for item in items {
        if let Ok(video) = SearchVideo::deserialize(item) {
            cards.push(card_from_search(&video));
        }
    }
    Ok(cards)
}

pub async fn fetch_history(client: &BiliClient, tab: HistoryTab) -> Result<Vec<Card>, ApiError> {
    if tab == HistoryTab::WatchLater {
        let response = client.history().toview_list().await.bili()?;
        let data = require_data(response, "稍后再看")?;
        Ok(data
            .list
            .into_iter()
            .map(|item| card_from_watch_later(&item))
            .collect())
    } else {
        let response = client.history().list(None, None, None, None).await.bili()?;
        let data = require_data(response, "历史")?;
        Ok(data
            .list
            .into_iter()
            .map(|item| card_from_history(&item))
            .collect())
    }
}

pub async fn fetch_user_videos(
    client: &BiliClient,
    mid: i64,
    page: u32,
) -> Result<Vec<Card>, ApiError> {
    let response = client
        .user()
        .videos(mid, Some(i64::from(page)), None)
        .await
        .bili()?;
    let data = require_data(response, "投稿")?;
    Ok(data
        .list
        .vlist
        .into_iter()
        .map(|item| card_from_user_video(&item))
        .collect())
}

pub async fn fetch_folder_items(
    client: &BiliClient,
    media_id: i64,
    page: u32,
) -> Result<Vec<Card>, ApiError> {
    let response = client
        .fav()
        .resource_list(
            media_id,
            None,
            None,
            None,
            Some(i64::from(page)),
            None,
            None,
        )
        .await
        .bili()?;
    let data = require_data(response, "收藏内容")?;
    Ok(data
        .medias
        .into_iter()
        .map(|item| card_from_favorite(&item))
        .collect())
}
