//! One function per sidebar page: the request, the login gate, and the
//! mapping into `Loaded`. `fetch_page` only routes.

use crate::BiliResultExt;

use super::cards::{
    card_from_popular, card_from_recommend, fetch_history, fetch_search, fetch_user_videos,
};
use super::messages::{fetch_fans, fetch_likes, fetch_replies, fetch_sessions};
use crate::require_data;
use bili::BiliClient;
use biliterm_core::model::page::{HistoryTab, MessageTab};
use biliterm_core::model::source::AuthorId;
use biliterm_core::model::{Folder, FollowUser, Loaded, Profile};
use biliterm_core::provider::ApiError;
use std::sync::Arc;

/// The note a page shows when it needs an account. `page_name` names the page,
/// so the message stays the one the page always had.
fn needs_login(page_name: &str) -> Loaded {
    Loaded::Notice(format!("{page_name}需要登录：重新进入本页会弹出扫码登录。"))
}

pub(super) async fn recommend(client: &BiliClient) -> Result<Loaded, ApiError> {
    let response = client.video().rcmd(None).await.bili()?;
    let data = require_data(response, "推荐")?;
    Ok(Loaded::Cards(
        data.item
            .into_iter()
            .filter_map(|item| card_from_recommend(&item))
            .map(Arc::new)
            .collect(),
    ))
}

pub(super) async fn popular(client: &BiliClient, page_no: u32) -> Result<Loaded, ApiError> {
    let response = client
        .video()
        .popular(Some(i64::from(page_no)), None)
        .await
        .bili()?;
    let data = require_data(response, "热门")?;
    Ok(Loaded::Cards(
        data.list
            .into_iter()
            .map(|item| Arc::new(card_from_popular(&item)))
            .collect(),
    ))
}

pub(super) async fn search(
    client: &BiliClient,
    keyword: &str,
    page_no: u32,
) -> Result<Loaded, ApiError> {
    if keyword.trim().is_empty() {
        // The page draws the trending list itself; there is no result yet.
        return Ok(Loaded::Cards(Vec::new()));
    }
    Ok(Loaded::Cards(
        fetch_search(client, keyword, page_no)
            .await?
            .into_iter()
            .map(Arc::new)
            .collect(),
    ))
}

pub(super) async fn history(client: &BiliClient, tab: HistoryTab) -> Result<Loaded, ApiError> {
    if !client.is_logged_in() {
        return Ok(needs_login("观看历史"));
    }
    Ok(Loaded::Cards(
        fetch_history(client, tab)
            .await?
            .into_iter()
            .map(Arc::new)
            .collect(),
    ))
}

pub(super) async fn following(client: &BiliClient, page_no: u32) -> Result<Loaded, ApiError> {
    if !client.is_logged_in() {
        return Ok(needs_login("关注列表"));
    }
    let uid = client.current_uid().bili()?;
    let response = client
        .user()
        .followings(uid, Some(i64::from(page_no)), Some(50))
        .await
        .bili()?;
    let data = require_data(response, "关注")?;
    let total = data.total;
    let users = data
        .list
        .into_iter()
        .map(|user| FollowUser {
            author_id: AuthorId::bilibili(user.mid.0),
            name: user.uname,
            sign: user.sign,
        })
        .collect();
    Ok(Loaded::Following(users, total))
}

pub(super) async fn favorites(client: &BiliClient) -> Result<Loaded, ApiError> {
    if !client.is_logged_in() {
        return Ok(needs_login("收藏夹"));
    }
    let uid = client.current_uid().bili()?;
    let response = client.fav().folder_list_all(uid, None, None).await.bili()?;
    let data = require_data(response, "收藏夹")?;
    let folders = data
        .list
        .into_iter()
        .map(|folder| Folder {
            media_id: folder.id,
            title: folder.title,
            count: folder.media_count,
        })
        .collect();
    Ok(Loaded::Favorites(folders))
}

pub(super) async fn mine(client: &BiliClient) -> Result<Loaded, ApiError> {
    if !client.is_logged_in() {
        return Ok(needs_login(""));
    }
    let uid = client.current_uid().bili()?;
    // Following yourself is meaningless, so the profile carries no relation.
    profile(client, uid, None).await
}

/// A user's homepage: the same payload the 我的 page draws, for any mid.
pub(super) async fn user(client: &BiliClient, mid: i64) -> Result<Loaded, ApiError> {
    // The relation decides whether the follow button reads 关注 or 已关注.
    // Without an account there is no relation to ask for.
    let following = if client.is_logged_in() {
        client
            .user()
            .relation(mid)
            .await
            .ok()
            .and_then(|response| response.data)
            .map(|relation| relation.is_following())
    } else {
        None
    };
    profile(client, mid, following).await
}

async fn profile(
    client: &BiliClient,
    mid: i64,
    following: Option<bool>,
) -> Result<Loaded, ApiError> {
    let response = client.user().info(mid).await.bili()?;
    let user = require_data(response, "用户信息")?;
    // The profile page still renders without the video list, so a failed
    // second call is not worth failing the page for.
    let videos = fetch_user_videos(client, mid, 1)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(Arc::new)
        .collect();
    Ok(Loaded::Profile(Box::new(Profile {
        name: user.name,
        uid: AuthorId::bilibili(user.mid.0),
        level: user.level,
        coins: user.coins,
        sign: user.sign,
        videos,
        following,
    })))
}

pub(super) async fn messages(client: &BiliClient, tab: MessageTab) -> Result<Loaded, ApiError> {
    if !client.is_logged_in() {
        return Ok(needs_login("消息"));
    }
    match tab {
        MessageTab::Replies => Ok(Loaded::Notices(fetch_replies(client).await?)),
        MessageTab::Likes => Ok(Loaded::Notices(fetch_likes(client).await?)),
        MessageTab::Followers => Ok(Loaded::Notices(fetch_fans(client).await?)),
        MessageTab::Sessions => Ok(Loaded::Messages(fetch_sessions(client).await?)),
    }
}

/// The trending searches shown before a query is typed. The API limits the
/// list to 50; twenty fill the page without scrolling far.
pub async fn fetch_trending_searches(
    client: &BiliClient,
    limit: i64,
) -> Result<Vec<String>, ApiError> {
    let response = client.search().hot(limit).await.bili()?;
    let data = require_data(response, "热搜")?;
    Ok(data
        .trending
        .list
        .into_iter()
        .map(|item| {
            if item.show_name.is_empty() {
                item.keyword
            } else {
                item.show_name
            }
        })
        .collect())
}
