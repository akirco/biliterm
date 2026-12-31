//! Message sessions and their text content.

use crate::domain::model::{MessageLine, MessageThread, NoticeItem};
use crate::domain::text::{clean, strip_control};
use crate::infra::api::{ApiError, expect_data};
use bili::message::{Message, Session};
use bili::{BiliClient, Params};
use std::collections::HashMap;
use std::fmt::Write as _;

/// The session list comes back as `null` rather than `[]` when the account
/// has no sessions; `#[serde(default)]` alone only covers a missing field.
#[derive(serde::Deserialize, Default)]
struct RawSessionList {
    #[serde(default)]
    session_list: Option<Vec<Session>>,
}

/// A conversation with no messages yet also comes back as `null`.
#[derive(serde::Deserialize, Default)]
struct RawMessageList {
    #[serde(default)]
    messages: Option<Vec<Message>>,
}

pub(super) async fn fetch_sessions(client: &BiliClient) -> Result<Vec<MessageThread>, ApiError> {
    let params = Params::new()
        .push_val("session_type", 1)
        .push_val("group_1", 0)
        .push_val("page_size", 30);
    let response = client
        .get::<RawSessionList>(
            "https://api.vc.bilibili.com/session_svr/v1/session_svr/get_sessions",
            params,
        )
        .await?;
    let data = expect_data(response, "消息会话")?;
    let session_list = data.session_list.unwrap_or_default();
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

pub(crate) async fn fetch_messages(
    client: &BiliClient,
    talker_id: i64,
) -> Result<Vec<MessageLine>, ApiError> {
    let params = Params::new()
        .push_val("talker_id", talker_id)
        .push_val("session_type", 1)
        .push_val("size", 50);
    let response = client
        .get::<RawMessageList>(
            "https://api.vc.bilibili.com/svr_sync/v1/svr_sync/fetch_session_msgs",
            params,
        )
        .await?;
    let data = expect_data(response, "消息记录")?;
    let uid = client.current_uid()?;
    Ok(data
        .messages
        .unwrap_or_default()
        .into_iter()
        .map(|message| MessageLine {
            outgoing: message.sender_uid == uid,
            text: strip_control(&message_text(&message.content, message.msg_type)),
        })
        .collect())
}

/// Replies and @-mentions, merged newest first.
pub(super) async fn fetch_replies(client: &BiliClient) -> Result<Vec<NoticeItem>, ApiError> {
    let replies = expect_data(client.message().replies(Some(20)).await?, "回复与@")?;
    let ats = expect_data(client.message().ats(Some(20)).await?, "回复与@")?;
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
    let data = expect_data(client.message().likes(Some(20)).await?, "收到喜欢")?;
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
    let uid = client.current_uid()?;
    let data = expect_data(
        client.user().followers(uid, Some(1), Some(50)).await?,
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
