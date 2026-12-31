//! API answers to card lists: the fetchers per endpoint and their pure
//! mapping to [`Card`].

mod convert;

use convert::{card_fav, card_history, card_search, card_toview, card_user_video};
pub(super) use convert::{card_popular, card_recommend, card_related};

use crate::domain::model::Card;
use crate::domain::model::page::HistoryTab;
use crate::infra::api::{ApiError, expect_data};
use bili::BiliClient;
use bili::search::SearchVideo;
use serde::Deserialize;

pub(crate) async fn fetch_search(
    client: &BiliClient,
    keyword: &str,
    page: u32,
) -> Result<Vec<Card>, ApiError> {
    let response = client
        .search()
        .query(keyword, Some(i64::from(page)), Some(50), "video")
        .await?;
    let data = expect_data(response, "搜索")?;
    let items = data
        .result
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut cards = Vec::with_capacity(items.len());
    for item in items {
        if let Ok(video) = SearchVideo::deserialize(item) {
            cards.push(card_search(&video));
        }
    }
    Ok(cards)
}

pub(crate) async fn fetch_history(
    client: &BiliClient,
    tab: HistoryTab,
) -> Result<Vec<Card>, ApiError> {
    if tab == HistoryTab::WatchLater {
        let response = client.history().toview_list().await?;
        let data = expect_data(response, "稍后再看")?;
        Ok(data
            .list
            .into_iter()
            .map(|item| card_toview(&item))
            .collect())
    } else {
        let response = client.history().list(None, None, None, None).await?;
        let data = expect_data(response, "历史")?;
        Ok(data
            .list
            .into_iter()
            .map(|item| card_history(&item))
            .collect())
    }
}

pub(crate) async fn fetch_user_videos(
    client: &BiliClient,
    mid: i64,
    page: u32,
) -> Result<Vec<Card>, ApiError> {
    let response = client
        .user()
        .videos(mid, Some(i64::from(page)), None)
        .await?;
    let data = expect_data(response, "投稿")?;
    Ok(data
        .list
        .vlist
        .into_iter()
        .map(|item| card_user_video(&item))
        .collect())
}

pub(crate) async fn fetch_folder_items(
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
        .await?;
    let data = expect_data(response, "收藏内容")?;
    Ok(data
        .medias
        .into_iter()
        .map(|item| card_fav(&item))
        .collect())
}
