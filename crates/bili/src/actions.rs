//! Account mutations: the write endpoints the pages trigger, with errors kept
//! typed until the controller turns them into text.

use crate::BiliResultExt;
use crate::require_data;
use bili::BiliClient;
use bili::BiliResponse;
use biliterm_core::provider::ApiError;

fn check_response<T>(response: &BiliResponse<T>, endpoint: &str) -> Result<(), ApiError> {
    if response.code == 0 {
        Ok(())
    } else {
        Err(ApiError::Code {
            code: response.code,
            message: format!("{endpoint}接口返回：{}", response.message),
        })
    }
}

pub async fn like(client: &BiliClient, aid: i64, liked: bool) -> Result<(), ApiError> {
    let response = client.action().like_video(aid, liked).await.bili()?;
    check_response(&response, "点赞")
}

pub async fn coin(client: &BiliClient, aid: i64) -> Result<(), ApiError> {
    let response = client
        .action()
        .coin_video(aid, Some(1), None)
        .await
        .bili()?;
    check_response(&response, "投币")
}

pub async fn favorite(client: &BiliClient, aid: i64, favorited: bool) -> Result<(), ApiError> {
    let uid = client.current_uid().bili()?;
    let folders = client.fav().folder_list_all(uid, None, None).await.bili()?;
    let data = require_data(folders, "收藏夹列表")?;
    let response = if favorited {
        // Clearing the star takes the video out of every folder, like the web
        // player.
        let ids: Vec<String> = data
            .list
            .iter()
            .map(|folder| folder.id.to_string())
            .collect();
        if ids.is_empty() {
            return Err(ApiError::Message("没有可用的收藏夹".to_string()));
        }
        client
            .fav()
            .resource_deal(aid, 2, None, Some(&ids.join(",")))
            .await
            .bili()?
    } else {
        let folder = data
            .list
            .iter()
            .find(|folder| folder.title.contains("默认"))
            .or_else(|| data.list.first())
            .ok_or_else(|| ApiError::Message("没有可用的收藏夹".to_string()))?;
        client.fav().add(aid, folder.id).await.bili()?
    };
    check_response(&response, "收藏")
}

pub async fn follow(client: &BiliClient, mid: i64, following: bool) -> Result<(), ApiError> {
    let response = if following {
        client.user().follow(mid).await.bili()?
    } else {
        client.user().unfollow(mid).await.bili()?
    };
    check_response(&response, "关注")
}

/// Bilibili's endpoint calls watch later "toview"; this adapter keeps that name.
pub async fn toview_add(client: &BiliClient, bvid: &str) -> Result<(), ApiError> {
    let response = client.history().toview_add(None, Some(bvid)).await.bili()?;
    check_response(&response, "稍后再看")
}

pub async fn delete_history(client: &BiliClient, aid: i64) -> Result<(), ApiError> {
    let response = client.history().delete(aid).await.bili()?;
    check_response(&response, "删除历史")
}

/// Bilibili's endpoint calls watch later "toview"; this adapter keeps that name.
pub async fn delete_toview(client: &BiliClient, aid: i64) -> Result<(), ApiError> {
    let response = client.history().toview_del(Some(aid), None).await.bili()?;
    check_response(&response, "删除稍后再看")
}

pub async fn delete_favorite(client: &BiliClient, media_id: i64, aid: i64) -> Result<(), ApiError> {
    let response = client
        .fav()
        .resource_deal(aid, 2, None, Some(&media_id.to_string()))
        .await
        .bili()?;
    check_response(&response, "删除收藏")
}

pub async fn report_history(
    client: &BiliClient,
    aid: i64,
    cid: i64,
    seconds: i64,
) -> Result<(), ApiError> {
    let response = client.history().report(aid, cid, seconds).await.bili()?;
    check_response(&response, "历史记录")
}

pub async fn send_message(client: &BiliClient, talker: i64, text: &str) -> Result<(), ApiError> {
    let response = client.message().send(talker, text).await.bili()?;
    check_response(&response, "发送消息")
}

pub async fn add_comment(client: &BiliClient, aid: i64, text: &str) -> Result<(), ApiError> {
    let response = client
        .comment()
        .add(1, aid, text, None, None, None)
        .await
        .bili()?;
    check_response(&response, "发表评论")
}
