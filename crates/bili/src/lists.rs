//! List endpoints: the fetchers and the pure mappings from response payloads
//! to [`Card`].

use crate::BiliResultExt;
use crate::require_data;
use bili::BiliClient;
use bili::history::{HistoryItem, ToviewItem};
use bili::search::SearchVideo;
use bili::user::UserVideoItem;
use bili::video::{VideoHotItem, VideoRcmdItem, VideoRecommendItem};
use biliterm_core::model::Card;
use biliterm_core::model::page::HistoryTab;
use biliterm_core::model::source::{AuthorId, ContentId};
use biliterm_core::provider::ApiError;
use biliterm_core::text::{clean, normalize_pic, parse_clock};
use serde::Deserialize;

pub fn card_from_popular(item: &VideoHotItem) -> Card {
    Card {
        id: ContentId::bilibili(item.bvid.clone(), item.aid),
        author_id: AuthorId::bilibili(item.owner.mid.0),
        title: clean(&item.title),
        author: clean(&item.owner.name),
        cover: normalize_pic(&item.pic),
        play: Some(item.stat.view),
        duration: item.duration.max(0) as u64,
    }
}

pub fn card_from_recommend(item: &VideoRcmdItem) -> Option<Card> {
    // The recommendation feed mixes videos with promoted/ad entries and live
    // rooms. Ads have no real owner or statistics and would render as
    // "未知 UP / -- / 00:00"; live rooms have no bvid and cannot be opened.
    // Either one in the first slot would be selected by default and make
    // Enter, Space, and double click appear dead.
    if item.goto == "ad" || item.bvid.is_empty() || (item.owner.is_none() && item.stat.is_none()) {
        return None;
    }
    let author = item
        .owner
        .as_ref()
        .map_or_else(|| "未知 UP".to_string(), |owner| clean(&owner.name));
    let play = item.stat.as_ref().map(|stat| stat.view);
    Some(Card {
        id: ContentId::bilibili(item.bvid.clone(), item.id),
        author_id: AuthorId::bilibili(item.owner.as_ref().map_or(0, |owner| owner.mid.0)),
        title: clean(&item.title),
        author,
        cover: normalize_pic(&item.pic),
        play,
        duration: item.duration.max(0) as u64,
    })
}

/// A related video under the detail page's 相关 tab. Entries without a bvid
/// cannot be opened, so they are dropped like the ad and live entries of the
/// recommendation feed.
pub fn card_from_related(item: &VideoRecommendItem) -> Option<Card> {
    if item.bvid.is_empty() {
        return None;
    }
    let author = item
        .owner
        .as_ref()
        .map(|owner| clean(&owner.name))
        .or_else(|| item.author.as_deref().map(clean))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "未知 UP".to_string());
    let author_id = item
        .owner
        .as_ref()
        .map(|owner| owner.mid.0)
        .or_else(|| item.mid.as_ref().map(|mid| mid.0))
        .unwrap_or(0);
    let play = item
        .stat
        .as_ref()
        .map(|stat| stat.view)
        .or(item.play)
        .filter(|play| *play >= 0);
    Some(Card {
        id: ContentId::bilibili(item.bvid.clone(), item.aid),
        author_id: AuthorId::bilibili(author_id),
        title: clean(&item.title),
        author,
        cover: normalize_pic(&item.pic),
        play,
        duration: item.duration.max(0) as u64,
    })
}

pub(super) fn card_from_search(item: &SearchVideo) -> Card {
    Card {
        id: ContentId::bilibili(item.bvid.clone(), item.aid),
        author_id: AuthorId::bilibili(item.mid.0),
        title: clean(&item.title),
        author: clean(&item.author),
        cover: normalize_pic(&item.pic),
        play: Some(item.play),
        duration: parse_clock(&item.duration),
    }
}

pub(super) fn card_from_history(item: &HistoryItem) -> Card {
    Card {
        id: ContentId::bilibili(item.history.bvid.clone(), item.history.oid),
        author_id: AuthorId::bilibili(item.author_mid.0),
        title: clean(&item.title),
        author: clean(&item.author_name),
        cover: normalize_pic(&item.cover),
        play: None,
        duration: item.duration.max(0) as u64,
    }
}

pub(super) fn card_from_watch_later(item: &ToviewItem) -> Card {
    Card {
        id: ContentId::bilibili(item.bvid.clone(), item.aid),
        author_id: AuthorId::bilibili(item.owner.mid.0),
        title: clean(&item.title),
        author: clean(&item.owner.name),
        cover: normalize_pic(&item.pic),
        play: Some(item.stat.view),
        duration: item.duration.max(0) as u64,
    }
}

pub(super) fn card_from_user_video(item: &UserVideoItem) -> Card {
    Card {
        id: ContentId::bilibili(item.bvid.clone(), item.aid),
        author_id: AuthorId::bilibili(item.mid.0),
        title: clean(&item.title),
        author: clean(&item.author),
        cover: normalize_pic(&item.pic),
        play: Some(item.play),
        duration: parse_clock(&item.length),
    }
}

pub(super) fn card_from_favorite(item: &bili::fav::FavResource) -> Card {
    Card {
        id: ContentId::bilibili(item.bvid.clone(), item.id),
        author_id: AuthorId::bilibili(item.upper.mid.0),
        title: clean(&item.title),
        author: clean(&item.upper.name),
        cover: normalize_pic(&item.cover),
        play: Some(item.cnt_info.play),
        duration: item.duration.max(0) as u64,
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// The endpoint types are `non_exhaustive`, so they are built the way the
    /// app receives them: from JSON.
    fn from_json<T: serde::de::DeserializeOwned>(json: serde_json::Value) -> T {
        serde_json::from_value(json).expect("test payload")
    }

    #[test]
    fn a_popular_card_takes_the_endpoint_fields() {
        let item: VideoHotItem = from_json(serde_json::json!({
            "aid": 7,
            "bvid": "BV1xx411c7mD",
            "title": "标题",
            "pic": "//i0.hdslb.com/cover.jpg",
            "duration": 754,
            "owner": {"mid": 42, "name": "一个很长很长很长很长很长的作者名"},
            "stat": {"view": 12345},
        }));
        let card = card_from_popular(&item);
        assert_eq!(card.id, ContentId::bilibili("BV1xx411c7mD", 7));
        assert_eq!(card.author_id, AuthorId::bilibili(42));
        assert_eq!(card.play, Some(12345));
        assert_eq!(card.duration, 754);
        assert!(
            card.cover.starts_with("https://i0.hdslb.com/cover.jpg"),
            "the scheme is added: {}",
            card.cover
        );
        assert!(card.cover.contains("@480w"), "the cover is downsized");
        assert_eq!(card.author, "一个很长很长很长很长很长的作者名");
    }

    #[test]
    fn a_related_video_becomes_a_card() {
        let item: VideoRecommendItem = from_json(serde_json::json!({
            "aid": 7,
            "bvid": "BV1xx411c7mD",
            "title": "<b>相关</b>",
            "pic": "//i0.hdslb.com/cover.jpg",
            "duration": 754,
            "owner": {"mid": 42, "name": "作者"},
            "stat": {"view": 12345},
        }));
        let card = card_from_related(&item).expect("a video with a bvid is kept");
        assert_eq!(card.id, ContentId::bilibili("BV1xx411c7mD", 7));
        assert_eq!(card.author_id, AuthorId::bilibili(42));
        assert_eq!(card.title, "相关");
        assert_eq!(card.author, "作者");
        assert_eq!(card.play, Some(12345));
        assert_eq!(card.duration, 754);

        let no_bvid: VideoRecommendItem = from_json(serde_json::json!({"aid": 7, "title": "t"}));
        assert!(card_from_related(&no_bvid).is_none());
    }

    #[test]
    fn recommendations_drop_ads_and_empty_entries() {
        let ad: VideoRcmdItem = from_json(serde_json::json!({
            "bvid": "BV1xx411c7mD",
            "goto": "ad",
            "owner": {"mid": 42, "name": "广告主"},
        }));
        assert!(
            card_from_recommend(&ad).is_none(),
            "an ad has no real video behind it"
        );

        // No owner and no statistics: the same as an ad, it would render as
        // "未知 UP / -- / 00:00".
        assert!(card_from_recommend(&from_json(serde_json::json!({}))).is_none());

        // A live room has no bvid, so there is no video page to open.
        let live: VideoRcmdItem = from_json(serde_json::json!({
            "bvid": "",
            "id": 1851408561,
            "goto": "live",
            "title": "进来听三秒你就懂了",
            "owner": {"mid": 42, "name": "主播"},
        }));
        assert!(
            card_from_recommend(&live).is_none(),
            "a live room has no video to open"
        );

        // Only the statistics are missing: the card still opens, with `--`
        // plays instead of a number.
        let no_stat: VideoRcmdItem = from_json(serde_json::json!({
            "bvid": "BV1xx411c7mD",
            "title": "标题",
            "owner": {"mid": 42, "name": "作者"},
        }));
        let card = card_from_recommend(&no_stat).expect("a video with an owner is kept");
        assert_eq!(card.play, None);
        assert_eq!(card.author, "作者");
    }
}
