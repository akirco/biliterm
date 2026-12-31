//! Cache key naming. Every key is plain ASCII, so it is safe to use directly
//! as a file name.

use crate::domain::model::page::{Page, PageRequest};
use crate::domain::model::source::{AuthorId, ContentId};

// Keep the old file name so existing caches survive the rename.
pub(super) const TRENDING_KEY: &str = "search-hot-50";

pub(super) fn page_key(request: &PageRequest) -> String {
    match request.page {
        Page::Recommend => "recommend".to_string(),
        Page::Popular => format!("popular-{}", request.page_no),
        Page::Search => format!("search-{}-{:016x}", request.page_no, hash(&request.keyword)),
        Page::History => format!("history-{}", request.tab.index()),
        Page::Following => format!("following-{}", request.page_no),
        Page::Favorites => format!("favorites-{}", request.page_no),
        Page::Messages => "messages".to_string(),
        Page::Download => "download".to_string(),
        Page::Mine => "mine".to_string(),
    }
}

pub(super) fn homepage_key(author: &AuthorId) -> String {
    format!(
        "home-{}-{}",
        author.source().key(),
        safe_component(&author.display())
    )
}

pub(super) fn video_key(id: &ContentId) -> String {
    format!(
        "video-{}-{}",
        id.source().key(),
        safe_component(id.display())
    )
}

pub(super) fn user_key(author: &AuthorId, page_no: u32) -> String {
    format!(
        "user-{}-{}-{page_no}",
        author.source().key(),
        safe_component(&author.display())
    )
}

pub(super) fn folder_key(media_id: i64, page_no: u32) -> String {
    format!("folder-{media_id}-{page_no}")
}

pub(super) fn thread_key(talker_id: i64) -> String {
    format!("thread-{talker_id}")
}

fn safe_component(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
}

fn hash(text: &str) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut value = OFFSET;
    for byte in text.as_bytes() {
        value ^= u64::from(*byte);
        value = value.wrapping_mul(PRIME);
    }
    value
}
