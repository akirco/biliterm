//! Message sessions and their text content.

use crate::BiliResultExt;
use crate::require_data;
use bili::message::Session;
use bili::{BiliClient, Params};
use biliterm_core::model::{MessageLine, MessageThread, NoticeItem};
use biliterm_core::provider::ApiError;
use biliterm_core::text::{clean, strip_control};
use std::collections::HashMap;
use std::fmt::Write as _;

pub(super) async fn fetch_sessions(client: &BiliClient) -> Result<Vec<MessageThread>, ApiError> {
    let response = client.message().sessions(Some(30)).await.bili()?;
    let data = require_data(response, "消息会话")?;
    let session_list = data.session_list;
    // The session list only names the system accounts (创作助手, 社区中心). A
    // conversation with a person comes back with the id alone, so the
    // nicknames are looked up in one batch call instead of showing the ids.
    let unnamed: Vec<i64> = session_list
        .iter()
        .filter(|session| account_name(session).is_none())
        .map(|session| session.talker_id)
        .collect();
    let nicknames = nicknames(client, &unnamed).await;
    Ok(session_list
        .into_iter()
        .map(|session| {
            let name = account_name(&session)
                .or_else(|| nicknames.get(&session.talker_id).cloned())
                .unwrap_or_else(|| format!("用户 {}", session.talker_id));
            let last = session
                .last_msg
                .as_ref()
                .map(|message| strip_control(&message_text(&message.content, message.msg_type)))
                .unwrap_or_default();
            MessageThread {
                talker_id: session.talker_id,
                name,
                last,
                unread: session.unread_count,
            }
        })
        .collect())
}

/// The name the session list carries itself, for the accounts it names.
fn account_name(session: &Session) -> Option<String> {
    session
        .account_info
        .as_ref()
        .map(|account| clean(&account.name))
        .filter(|name| !name.is_empty())
}

/// One card is all a nickname needs: the id and the name.
#[derive(serde::Deserialize, Default)]
struct UserCard {
    #[serde(default)]
    mid: i64,
    #[serde(default)]
    name: String,
}

/// Look up the nicknames the session list leaves out. The card endpoint takes
/// the whole list at once, and a failure is not worth failing the page for:
/// the sessions still draw, with the ids as their names.
async fn nicknames(client: &BiliClient, uids: &[i64]) -> HashMap<i64, String> {
    if uids.is_empty() {
        return HashMap::new();
    }
    let uids = uids
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let params = Params::new().push("uids", uids);
    let response = client
        .get::<Vec<Option<UserCard>>>("https://api.vc.bilibili.com/account/v1/user/cards", params)
        .await;
    let Ok(response) = response else {
        return HashMap::new();
    };
    response
        .data
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .filter_map(|card| {
            // The list is 24 cells wide and an unread count shares the row:
            // 14 characters leave room for a " (99)" suffix.
            let name = clean(&card.name);
            (!name.is_empty()).then_some((card.mid, name))
        })
        .collect()
}

pub async fn fetch_messages(
    client: &BiliClient,
    talker_id: i64,
) -> Result<Vec<MessageLine>, ApiError> {
    let response = client
        .message()
        .messages(talker_id, Some(50))
        .await
        .bili()?;
    let data = require_data(response, "消息记录")?;
    let uid = client.current_uid().bili()?;
    Ok(data
        .messages
        .into_iter()
        .map(|message| MessageLine {
            outgoing: message.sender_uid == uid,
            text: strip_control(&message_text(&message.content, message.msg_type)),
        })
        .collect())
}

/// Replies and @-mentions, merged newest first.
pub(super) async fn fetch_replies(client: &BiliClient) -> Result<Vec<NoticeItem>, ApiError> {
    let replies = require_data(client.message().replies(Some(20)).await.bili()?, "回复与@")?;
    let ats = require_data(client.message().ats(Some(20)).await.bili()?, "回复与@")?;
    let mut items = Vec::with_capacity(replies.items.len() + ats.items.len());
    for item in replies.items {
        items.push(NoticeItem {
            who: clean(&item.user.nickname),
            action: "回复了你".to_string(),
            detail: clean(&item.item.source_content),
            title: clean(&item.item.title),
            time: item.reply_time,
        });
    }
    for item in ats.items {
        items.push(NoticeItem {
            who: clean(&item.user.nickname),
            action: "提到了你".to_string(),
            detail: clean(&item.item.source_content),
            title: clean(&item.item.title),
            time: item.at_time,
        });
    }
    items.sort_by_key(|item| std::cmp::Reverse(item.time));
    Ok(items)
}

/// Likes the current user received. The feed keeps the recent page under
/// `total` (and a short `latest` copy); fall back to `latest` when it is empty.
pub(super) async fn fetch_likes(client: &BiliClient) -> Result<Vec<NoticeItem>, ApiError> {
    let data = require_data(client.message().likes(Some(20)).await.bili()?, "收到喜欢")?;
    let items = if data.total.items.is_empty() {
        data.latest.items
    } else {
        data.total.items
    };
    Ok(items
        .into_iter()
        .map(|item| {
            let mut who = String::new();
            for user in item.users.iter().take(3) {
                if !who.is_empty() {
                    who.push('、');
                }
                who.push_str(&clean(&user.nickname));
            }
            if item.users.len() > 3 {
                let _ = write!(who, " 等 {} 人", item.users.len());
            }
            let detail = if item.item.title.is_empty() {
                clean(&item.item.desc)
            } else {
                clean(&item.item.title)
            };
            NoticeItem {
                who,
                action: "赞了你的作品".to_string(),
                detail,
                title: clean(&item.item.detail_name),
                time: item.like_time,
            }
        })
        .collect())
}

/// Recent followers of the current account, newest first.
pub(super) async fn fetch_fans(client: &BiliClient) -> Result<Vec<NoticeItem>, ApiError> {
    let uid = client.current_uid().bili()?;
    let data = require_data(
        client
            .user()
            .followers(uid, Some(1), Some(50))
            .await
            .bili()?,
        "新增粉丝",
    )?;
    Ok(data
        .list
        .into_iter()
        .map(|user| NoticeItem {
            who: clean(&user.uname),
            action: "关注了你".to_string(),
            detail: clean(&user.sign),
            title: String::new(),
            time: user.mtime,
        })
        .collect())
}

fn message_text(content: &str, msg_type: i64) -> String {
    if msg_type == 2 {
        return "[图片]".to_string();
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(content) {
        if let Some(text) = value["content"].as_str().filter(|text| !text.is_empty()) {
            return text.to_string();
        }
        let title = value["title"].as_str().unwrap_or("");
        let text = value["text"]
            .as_str()
            .or_else(|| value["desc"].as_str())
            .or_else(|| value["summary"].as_str())
            .unwrap_or("");
        let merged = match (title.is_empty(), text.is_empty()) {
            (false, false) => format!("{title}：{text}"),
            (false, true) => title.to_string(),
            (true, false) => text.to_string(),
            (true, true) => String::new(),
        };
        if !merged.is_empty() {
            return merged;
        }
    }
    if msg_type == 1 {
        content.to_string()
    } else {
        format!("[消息类型 {msg_type}]")
    }
}
