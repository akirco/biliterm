//! YouTube Data API v3 provider.
//!
//! It covers the public browsing surface: popular videos, search, channel
//! pages, video details, comments, covers, and the web page URL handed to an
//! external player. Account mutations and direct stream extraction need OAuth
//! or signature deciphering and are advertised as unsupported through
//! [`Capabilities`], so the controller and the view leave those controls out.
//!
//! The API is keyed: the key comes from `YOUTUBE_API_KEY` or the settings file.

use crate::api::ApiError;
use crate::api::provider::{Answer, Provider};
use crate::api::video::{VideoExtras, VideoPayload};
use crate::format::clean;
use crate::model::page::Page;
use crate::model::provider::{AuthorId, Capabilities, ContentId, Source};
use crate::model::{Card, Loaded, MessageLine, Profile, VideoComment};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const VIDEOS_URL: &str = "https://www.googleapis.com/youtube/v3/videos";
const SEARCH_URL: &str = "https://www.googleapis.com/youtube/v3/search";
const COMMENTS_URL: &str = "https://www.googleapis.com/youtube/v3/commentThreads";
const CHANNELS_URL: &str = "https://www.googleapis.com/youtube/v3/channels";
const PLAYLIST_ITEMS_URL: &str = "https://www.googleapis.com/youtube/v3/playlistItems";

/// The page token of one page, learned from the previous page's response.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TokenKey {
    page: Page,
    page_no: u32,
    query: String,
}

/// The real YouTube provider: public reads over the Data API v3.
#[derive(Clone)]
pub(crate) struct YoutubeProvider {
    http: reqwest::Client,
    api_key: String,
    /// Shared across clones so paging state survives a request future.
    tokens: Arc<Mutex<HashMap<TokenKey, String>>>,
}

impl YoutubeProvider {
    pub(crate) fn new(api_key: String) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("biliterm")
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            api_key,
            tokens: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn require_key(&self) -> Result<(), ApiError> {
        if self.api_key.trim().is_empty() {
            Err(ApiError::Message(
                "未配置 YouTube API Key（设置 YOUTUBE_API_KEY 或 settings.json 的 youtube_api_key）"
                    .into(),
            ))
        } else {
            Ok(())
        }
    }

    async fn get<T: DeserializeOwned>(
        &self,
        url: &str,
        params: Vec<(&str, String)>,
    ) -> Result<T, ApiError> {
        self.require_key()?;
        let mut params = params;
        params.push(("key", self.api_key.clone()));
        let response = self
            .http
            .get(url)
            .query(&params)
            .send()
            .await
            .map_err(|error| http_error(&error))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            let body = body.chars().take(300).collect::<String>();
            return Err(ApiError::Message(format!(
                "YouTube 接口返回 {status}：{body}"
            )));
        }
        response
            .json::<T>()
            .await
            .map_err(|error| http_error(&error))
    }

    fn token(&self, key: &TokenKey) -> Option<String> {
        self.tokens.lock().ok()?.get(key).cloned()
    }

    fn store_next(&self, page: Page, page_no: u32, query: &str, next: Option<String>) {
        let key = TokenKey {
            page,
            page_no: page_no + 1,
            query: query.to_string(),
        };
        if let Ok(mut tokens) = self.tokens.lock() {
            match next {
                Some(token) => {
                    tokens.insert(key, token);
                }
                None => {
                    tokens.remove(&key);
                }
            }
        }
    }

    async fn videos_by_ids(&self, ids: &[String]) -> Result<HashMap<String, VideoItem>, ApiError> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let list: VideoList = self
            .get(
                VIDEOS_URL,
                vec![
                    ("part", "snippet,contentDetails,statistics".to_string()),
                    ("id", ids.join(",")),
                ],
            )
            .await?;
        Ok(list
            .items
            .into_iter()
            .map(|item| (item.id.clone(), item))
            .collect())
    }

    async fn popular(&self, page_no: u32) -> Result<Loaded, ApiError> {
        let key = TokenKey {
            page: Page::Popular,
            page_no,
            query: String::new(),
        };
        let token = if page_no > 1 {
            match self.token(&key) {
                Some(token) => Some(token),
                None => return Ok(Loaded::Cards(Vec::new())),
            }
        } else {
            None
        };
        let mut params = vec![
            ("part", "snippet,contentDetails,statistics".to_string()),
            ("chart", "mostPopular".to_string()),
            ("maxResults", "20".to_string()),
        ];
        if let Some(token) = token {
            params.push(("pageToken", token));
        }
        let list: VideoList = self.get(VIDEOS_URL, params).await?;
        self.store_next(Page::Popular, page_no, "", list.next_page_token);
        Ok(Loaded::Cards(
            list.items.iter().map(card_from_video).collect(),
        ))
    }

    async fn search(&self, keyword: &str, page_no: u32) -> Result<Loaded, ApiError> {
        let key = TokenKey {
            page: Page::Search,
            page_no,
            query: keyword.to_string(),
        };
        let token = if page_no > 1 {
            match self.token(&key) {
                Some(token) => Some(token),
                None => return Ok(Loaded::Cards(Vec::new())),
            }
        } else {
            None
        };
        let mut params = vec![
            ("part", "snippet".to_string()),
            ("type", "video".to_string()),
            ("maxResults", "20".to_string()),
            ("q", keyword.to_string()),
        ];
        if let Some(token) = token {
            params.push(("pageToken", token));
        }
        let list: SearchList = self.get(SEARCH_URL, params).await?;
        self.store_next(Page::Search, page_no, keyword, list.next_page_token);
        let ids: Vec<String> = list
            .items
            .iter()
            .filter_map(|item| item.id.video_id.clone())
            .collect();
        let details = self.videos_by_ids(&ids).await.unwrap_or_default();
        let cards = list
            .items
            .iter()
            .filter_map(|item| {
                let video_id = item.id.video_id.as_ref()?;
                card_from_search(item, details.get(video_id))
            })
            .collect();
        Ok(Loaded::Cards(cards))
    }

    async fn comments(&self, id: &str, latest: bool) -> Result<Vec<VideoComment>, ApiError> {
        let order = if latest { "time" } else { "relevance" };
        let list: CommentList = self
            .get(
                COMMENTS_URL,
                vec![
                    ("part", "snippet".to_string()),
                    ("videoId", id.to_string()),
                    ("maxResults", "20".to_string()),
                    ("order", order.to_string()),
                ],
            )
            .await?;
        Ok(list.items.iter().map(map_comment).collect())
    }

    async fn channel(&self, channel_id: &str) -> Result<ChannelItem, ApiError> {
        let list: ChannelList = self
            .get(
                CHANNELS_URL,
                vec![
                    ("part", "snippet,contentDetails".to_string()),
                    ("id", channel_id.to_string()),
                ],
            )
            .await?;
        list.items
            .into_iter()
            .next()
            .ok_or_else(|| ApiError::Message("找不到该 YouTube 频道".into()))
    }

    async fn uploads(
        &self,
        playlist_id: &str,
        channel_id: &str,
        page_no: u32,
    ) -> Result<Vec<Card>, ApiError> {
        let key = TokenKey {
            page: Page::Mine,
            page_no,
            query: channel_id.to_string(),
        };
        let token = if page_no > 1 {
            match self.token(&key) {
                Some(token) => Some(token),
                None => return Ok(Vec::new()),
            }
        } else {
            None
        };
        let mut params = vec![
            ("part", "snippet,contentDetails".to_string()),
            ("playlistId", playlist_id.to_string()),
            ("maxResults", "20".to_string()),
        ];
        if let Some(token) = token {
            params.push(("pageToken", token));
        }
        let list: PlaylistList = self.get(PLAYLIST_ITEMS_URL, params).await?;
        self.store_next(Page::Mine, page_no, channel_id, list.next_page_token);
        let ids: Vec<String> = list
            .items
            .iter()
            .filter_map(|item| item.video_id().map(str::to_string))
            .collect();
        let details = self.videos_by_ids(&ids).await.unwrap_or_default();
        let cards = list
            .items
            .iter()
            .filter_map(|item| {
                let video_id = item.video_id()?;
                let detail = details.get(video_id);
                let snippet = detail.map_or(&item.snippet, |detail| &detail.snippet);
                Some(Card {
                    id: ContentId::youtube(video_id),
                    author_id: AuthorId::youtube(channel_id),
                    title: clean(&snippet.title),
                    author: clean(&snippet.channel_title),
                    cover: snippet.thumbnails.url(),
                    play: detail.and_then(VideoItem::play),
                    duration: detail.map_or(0, VideoItem::duration),
                })
            })
            .collect();
        Ok(cards)
    }
}

impl Provider for YoutubeProvider {
    fn source(&self) -> Source {
        Source::YouTube
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            popular: true,
            search: true,
            comments: true,
            external_play: true,
            ..Capabilities::none()
        }
    }

    fn needs_login(&self, _page: Page) -> bool {
        false
    }

    fn page(&self, page: Page, page_no: u32, keyword: String, _tab: usize) -> Answer<Loaded> {
        let provider = self.clone();
        Box::pin(async move {
            match page {
                Page::Popular => provider.popular(page_no).await,
                Page::Search => provider.search(&keyword, page_no).await,
                _ => Err(ApiError::Message("当前数据源不支持该页面".into())),
            }
        })
    }

    fn user(&self, author: AuthorId) -> Answer<Loaded> {
        let AuthorId::YouTube(channel_id) = &author else {
            return Box::pin(async { Err(ApiError::Message("不是 YouTube 频道".into())) });
        };
        let channel_id = channel_id.clone();
        let provider = self.clone();
        Box::pin(async move {
            let channel = provider.channel(&channel_id).await?;
            let uploads = channel.content_details.related_playlists.uploads;
            let videos = provider
                .uploads(&uploads, &channel_id, 1)
                .await
                .unwrap_or_default();
            Ok(Loaded::Profile(Profile {
                name: clean(&channel.snippet.title),
                uid: AuthorId::youtube(channel_id),
                level: 0,
                coins: 0.0,
                sign: clean(&channel.snippet.description),
                videos,
                following: None,
            }))
        })
    }

    fn user_videos(&self, author: AuthorId, page: u32) -> Answer<Vec<Card>> {
        let AuthorId::YouTube(channel_id) = &author else {
            return Box::pin(async { Err(ApiError::Message("不是 YouTube 频道".into())) });
        };
        let channel_id = channel_id.clone();
        let provider = self.clone();
        Box::pin(async move {
            let channel = provider.channel(&channel_id).await?;
            let uploads = channel.content_details.related_playlists.uploads;
            provider.uploads(&uploads, &channel_id, page).await
        })
    }

    fn folder_items(&self, _media_id: i64, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(async { Err(ApiError::Message("当前数据源不支持收藏夹".into())) })
    }

    fn messages(&self, _talker: i64) -> Answer<Vec<MessageLine>> {
        Box::pin(async { Err(ApiError::Message("当前数据源不支持消息".into())) })
    }

    fn video_extras(&self, id: ContentId, latest: bool) -> Answer<VideoPayload> {
        let ContentId::YouTube { id } = id else {
            return Box::pin(async { Err(ApiError::Message("不是 YouTube 视频".into())) });
        };
        let provider = self.clone();
        Box::pin(async move {
            let extras = provider
                .get::<VideoList>(
                    VIDEOS_URL,
                    vec![
                        ("part", "snippet,contentDetails,statistics".to_string()),
                        ("id", id.clone()),
                    ],
                )
                .await
                .ok()
                .and_then(|list| list.items.into_iter().next())
                .map(|item| VideoExtras {
                    cid: 0,
                    desc: clean(&item.snippet.description),
                    danmaku: 0,
                    like: item.like_count(),
                    coin: 0,
                    favorite: 0,
                    share: 0,
                    duration: item.duration() as i64,
                    pubdate: parse_time(&item.snippet.published_at),
                    parts: Vec::new(),
                    following: None,
                });
            let comments = provider.comments(&id, latest).await;
            Ok(VideoPayload { extras, comments })
        })
    }

    fn comments(&self, id: ContentId, latest: bool) -> Answer<Vec<VideoComment>> {
        let ContentId::YouTube { id } = id else {
            return Box::pin(async { Err(ApiError::Message("不是 YouTube 视频".into())) });
        };
        let provider = self.clone();
        Box::pin(async move { provider.comments(&id, latest).await })
    }

    fn cover(&self, url: String) -> Answer<Vec<u8>> {
        let http = self.http.clone();
        Box::pin(async move {
            let response = http
                .get(&url)
                .send()
                .await
                .map_err(|error| http_error(&error))?;
            if !response.status().is_success() {
                return Err(ApiError::Message(format!(
                    "封面请求失败：{}",
                    response.status()
                )));
            }
            let bytes = response.bytes().await.map_err(|error| http_error(&error))?;
            Ok(bytes.to_vec())
        })
    }

    fn page_url(&self, id: &ContentId) -> Option<String> {
        match id {
            ContentId::YouTube { id } => Some(format!("https://www.youtube.com/watch?v={id}")),
            ContentId::Bilibili { .. } => None,
        }
    }
}

fn http_error(error: &reqwest::Error) -> ApiError {
    ApiError::Message(format!("YouTube 请求失败：{error}"))
}

/// ISO 8601 durations from YouTube, e.g. `PT1H2M3S`.
fn parse_duration(raw: &str) -> u64 {
    let mut total = 0u64;
    let mut number = 0u64;
    let mut in_time = false;
    for ch in raw.chars() {
        match ch {
            'P' => {}
            'T' => in_time = true,
            '0'..='9' => number = number * 10 + u64::from(ch as u8 - b'0'),
            'D' => {
                total += number * 86_400;
                number = 0;
            }
            'H' if in_time => {
                total += number * 3_600;
                number = 0;
            }
            'M' if in_time => {
                total += number * 60;
                number = 0;
            }
            'S' if in_time => {
                total += number;
                number = 0;
            }
            _ => {}
        }
    }
    total
}

/// RFC 3339 timestamps from YouTube to Unix seconds.
fn parse_time(raw: &str) -> i64 {
    raw.parse::<jiff::Timestamp>()
        .map(|time| time.as_second())
        .unwrap_or(0)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VideoList {
    #[serde(default)]
    items: Vec<VideoItem>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VideoItem {
    id: String,
    snippet: Snippet,
    #[serde(default)]
    content_details: Option<ContentDetails>,
    #[serde(default)]
    statistics: Option<Statistics>,
}

impl VideoItem {
    fn duration(&self) -> u64 {
        self.content_details
            .as_ref()
            .map_or(0, |details| parse_duration(&details.duration))
    }

    fn play(&self) -> Option<i64> {
        self.statistics
            .as_ref()
            .and_then(|statistics| statistics.view_count.as_ref())
            .and_then(|count| count.parse().ok())
    }

    fn like_count(&self) -> i64 {
        self.statistics
            .as_ref()
            .and_then(|statistics| statistics.like_count.as_ref())
            .map_or(0, |count| count.parse().unwrap_or(0))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snippet {
    title: String,
    channel_id: String,
    channel_title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    thumbnails: Thumbnails,
    #[serde(default)]
    resource_id: Option<ResourceId>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResourceId {
    #[serde(default)]
    video_id: Option<String>,
}

#[derive(Deserialize, Default)]
struct Thumbnails {
    #[serde(default)]
    high: Option<Thumbnail>,
    #[serde(default)]
    medium: Option<Thumbnail>,
    #[serde(default, rename = "default")]
    default_size: Option<Thumbnail>,
}

impl Thumbnails {
    fn url(&self) -> String {
        self.high
            .as_ref()
            .or(self.medium.as_ref())
            .or(self.default_size.as_ref())
            .map_or_else(String::new, |thumbnail| thumbnail.url.clone())
    }
}

#[derive(Deserialize)]
struct Thumbnail {
    url: String,
}

#[derive(Deserialize)]
struct ContentDetails {
    #[serde(default)]
    duration: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Statistics {
    #[serde(default)]
    view_count: Option<String>,
    #[serde(default)]
    like_count: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchList {
    #[serde(default)]
    items: Vec<SearchItem>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct SearchItem {
    id: SearchId,
    snippet: Snippet,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchId {
    video_id: Option<String>,
}

#[derive(Deserialize)]
struct CommentList {
    #[serde(default)]
    items: Vec<CommentThread>,
}

#[derive(Deserialize)]
struct CommentThread {
    snippet: CommentThreadSnippet,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommentThreadSnippet {
    top_level_comment: CommentResource,
    #[serde(default)]
    total_reply_count: Option<u64>,
}

#[derive(Deserialize)]
struct CommentResource {
    snippet: CommentSnippet,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommentSnippet {
    #[serde(default)]
    author_display_name: String,
    #[serde(default)]
    text_display: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    like_count: i64,
}

#[derive(Deserialize)]
struct ChannelList {
    #[serde(default)]
    items: Vec<ChannelItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChannelItem {
    snippet: Snippet,
    content_details: ChannelContent,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChannelContent {
    related_playlists: RelatedPlaylists,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RelatedPlaylists {
    uploads: String,
}

#[derive(Deserialize)]
struct PlaylistList {
    #[serde(default)]
    items: Vec<PlaylistItem>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct PlaylistItem {
    snippet: Snippet,
}

impl PlaylistItem {
    fn video_id(&self) -> Option<&str> {
        self.snippet.resource_id.as_ref()?.video_id.as_deref()
    }
}

fn card_from_video(item: &VideoItem) -> Card {
    Card {
        id: ContentId::youtube(item.id.clone()),
        author_id: AuthorId::youtube(item.snippet.channel_id.clone()),
        title: clean(&item.snippet.title),
        author: clean(&item.snippet.channel_title),
        cover: item.snippet.thumbnails.url(),
        play: item.play(),
        duration: item.duration(),
    }
}

fn card_from_search(item: &SearchItem, detail: Option<&VideoItem>) -> Option<Card> {
    let video_id = item.id.video_id.as_ref()?;
    let (snippet, duration, play) = match detail {
        Some(detail) => (&detail.snippet, detail.duration(), detail.play()),
        None => (&item.snippet, 0, None),
    };
    Some(Card {
        id: ContentId::youtube(video_id.clone()),
        author_id: AuthorId::youtube(snippet.channel_id.clone()),
        title: clean(&snippet.title),
        author: clean(&snippet.channel_title),
        cover: snippet.thumbnails.url(),
        play,
        duration,
    })
}

fn map_comment(thread: &CommentThread) -> VideoComment {
    let comment = &thread.snippet.top_level_comment.snippet;
    VideoComment {
        author: clean(&comment.author_display_name),
        text: clean(&comment.text_display),
        time: parse_time(&comment.published_at),
        likes: comment.like_count,
        reply_to: None,
        reply_count: thread.snippet.total_reply_count.unwrap_or(0) as usize,
        replies: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_durations_become_seconds() {
        assert_eq!(parse_duration("PT1H2M3S"), 3_723);
        assert_eq!(parse_duration("PT45S"), 45);
        assert_eq!(parse_duration("PT10M"), 600);
        assert_eq!(parse_duration("P1DT1H"), 90_000);
        assert_eq!(parse_duration(""), 0);
    }

    #[test]
    fn publish_times_become_unix_seconds() {
        assert_eq!(parse_time("2024-01-02T03:04:05Z"), 1_704_164_645);
        assert_eq!(parse_time("not a time"), 0);
    }

    #[test]
    fn youtube_capabilities_cover_public_browsing_only() {
        let capabilities = YoutubeProvider::new(String::new()).capabilities();
        assert!(capabilities.popular);
        assert!(capabilities.search);
        assert!(capabilities.comments);
        assert!(capabilities.external_play);
        assert!(!capabilities.add_comment);
        assert!(!capabilities.recommend);
        assert!(!capabilities.following);
        assert!(!capabilities.messages);
        assert!(!capabilities.mine);
        assert!(!capabilities.coin);
        assert!(!capabilities.like);
        assert!(!capabilities.favorite);
        assert!(!capabilities.follow);
        assert!(!capabilities.watch_later);
        assert!(!capabilities.hot_search);
        assert!(!capabilities.history_report);
        assert!(!capabilities.login_qr);
        assert!(!Provider::needs_login(
            &YoutubeProvider::new(String::new()),
            Page::Search
        ));
    }

    #[test]
    fn page_urls_point_at_youtube_and_never_at_bilibili() {
        let provider = YoutubeProvider::new(String::new());
        assert_eq!(
            provider.page_url(&ContentId::youtube("dQw4w9WgXcQ")),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            provider.page_url(&ContentId::bilibili("BV1xx411c7mD", 1)),
            None
        );
    }

    #[test]
    fn a_video_item_maps_to_a_card() {
        let json = r#"{
            "items": [{
                "id": "dQw4w9WgXcQ",
                "snippet": {
                    "title": "A title",
                    "channelId": "UC123",
                    "channelTitle": "A channel",
                    "description": "desc",
                    "publishedAt": "2024-01-02T03:04:05Z",
                    "thumbnails": { "high": { "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq.jpg" } }
                },
                "contentDetails": { "duration": "PT3M33S" },
                "statistics": { "viewCount": "12345", "likeCount": "67" }
            }]
        }"#;
        let list: VideoList = serde_json::from_str(json).expect("parse");
        let card = card_from_video(&list.items[0]);
        assert_eq!(card.id, ContentId::youtube("dQw4w9WgXcQ"));
        assert_eq!(card.author_id, AuthorId::youtube("UC123"));
        assert_eq!(card.title, "A title");
        assert_eq!(card.author, "A channel");
        assert_eq!(card.play, Some(12_345));
        assert_eq!(card.duration, 213);
        assert_eq!(card.cover, "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq.jpg");
        assert_eq!(list.items[0].like_count(), 67);
    }
}
