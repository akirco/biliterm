//! The Bilibili login boundary: QR requests, polling, and cookie completion.

use crate::BiliResultExt;
use bili::BiliClient;
use biliterm_core::provider::{ApiError, LoginPoll, LoginQr};

pub fn is_logged_in(client: &BiliClient) -> bool {
    client.is_logged_in()
}

pub fn current_uid(client: &BiliClient) -> Option<i64> {
    client.current_uid().ok()
}

pub async fn request_qr(client: &BiliClient) -> Result<LoginQr, ApiError> {
    let response = client.login().qrcode().await.bili()?;
    if response.code != 0 {
        return Err(ApiError::Code {
            code: response.code,
            message: response.message,
        });
    }
    let data = response
        .data
        .ok_or_else(|| ApiError::Message("二维码接口没有返回数据".to_string()))?;
    Ok(LoginQr {
        url: data.url,
        key: data.qrcode_key,
    })
}

/// Poll one attempt. A confirmed login completes here: the callback URL's
/// cookies are parsed, the session is checked, and the jar is flushed to disk
/// before this returns `Done`, so a crash right after signing in does not lose
/// the session.
pub async fn poll_login(client: &BiliClient, key: &str) -> Result<LoginPoll, ApiError> {
    let response = client.login().qrcode_status(key).await.bili()?;
    if response.code != 0 {
        return Err(ApiError::Code {
            code: response.code,
            message: response.message,
        });
    }
    let Some(state) = response.data else {
        return Ok(LoginPoll::Waiting);
    };
    match state.code {
        0 => {
            let url = state
                .url
                .ok_or_else(|| ApiError::Message("登录回调没有携带 cookie".to_string()))?;
            client.parse_cookies(&url).bili()?;
            if !client.is_logged_in() {
                return Err(ApiError::Message("登录回调里没有会话 cookie".to_string()));
            }
            client.flush_cookies();
            Ok(LoginPoll::Done)
        }
        86090 => Ok(LoginPoll::Scanned),
        86038 => Ok(LoginPoll::Expired),
        _ => Ok(LoginPoll::Waiting),
    }
}
