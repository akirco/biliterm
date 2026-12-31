//! The data-source identity and the capabilities a provider supports.

use crate::model::page::Page;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Which content source a provider talks to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Source {
    #[default]
    Bilibili,
    YouTube,
}

impl Source {
    /// The stable key used in file names and cache entries.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Bilibili => "bilibili",
            Self::YouTube => "youtube",
        }
    }
}

/// Source-aware identity of a video / piece of content.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum ContentId {
    /// Bilibili video: public bvid and numeric aid.
    Bilibili { bvid: String, aid: i64 },
    /// YouTube video id.
    YouTube { id: String },
}

impl ContentId {
    pub(crate) fn bilibili(bvid: impl Into<String>, aid: i64) -> Self {
        Self::Bilibili {
            bvid: bvid.into(),
            aid,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn youtube(id: impl Into<String>) -> Self {
        Self::YouTube { id: id.into() }
    }

    pub(crate) fn source(&self) -> Source {
        match self {
            Self::Bilibili { .. } => Source::Bilibili,
            Self::YouTube { .. } => Source::YouTube,
        }
    }

    /// The text shown in the UI and used as the provider's public id.
    pub(crate) fn display(&self) -> &str {
        match self {
            Self::Bilibili { bvid, .. } => bvid,
            Self::YouTube { id } => id,
        }
    }
}

/// Source-aware identity of an author / channel.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum AuthorId {
    /// Bilibili user mid.
    Bilibili(i64),
    /// YouTube channel id.
    YouTube(String),
}

impl std::fmt::Display for ContentId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.display())
    }
}

impl AuthorId {
    pub(crate) fn bilibili_mid(&self) -> Option<i64> {
        match self {
            Self::Bilibili(mid) => Some(*mid),
            Self::YouTube(_) => None,
        }
    }

    pub(crate) fn bilibili(mid: i64) -> Self {
        Self::Bilibili(mid)
    }

    #[allow(dead_code)]
    pub(crate) fn youtube(id: impl Into<String>) -> Self {
        Self::YouTube(id.into())
    }

    pub(crate) fn source(&self) -> Source {
        match self {
            Self::Bilibili(_) => Source::Bilibili,
            Self::YouTube(_) => Source::YouTube,
        }
    }

    pub(crate) fn display(&self) -> Cow<'_, str> {
        match self {
            Self::Bilibili(mid) => Cow::Owned(mid.to_string()),
            Self::YouTube(id) => Cow::Borrowed(id),
        }
    }
}

impl std::fmt::Display for AuthorId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bilibili(mid) => write!(formatter, "{mid}"),
            Self::YouTube(id) => formatter.write_str(id),
        }
    }
}

/// What the active provider can do. The controller checks these before issuing
/// a command and the view uses them to leave unsupported controls out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Capabilities {
    pub recommend: bool,
    pub popular: bool,
    pub following: bool,
    pub messages: bool,
    pub search: bool,
    pub history: bool,
    pub favorites: bool,
    pub download: bool,
    pub mine: bool,
    pub like: bool,
    pub coin: bool,
    pub favorite: bool,
    pub follow: bool,
    pub watch_later: bool,
    pub comments: bool,
    pub related: bool,
    pub trending_search: bool,
    pub external_play: bool,
    pub history_report: bool,
    pub login_qr: bool,
}

impl Capabilities {
    /// Every capability Bilibili implements.
    pub(crate) const fn bilibili() -> Self {
        Self {
            recommend: true,
            popular: true,
            following: true,
            messages: true,
            search: true,
            history: true,
            favorites: true,
            download: true,
            mine: true,
            like: true,
            coin: true,
            favorite: true,
            follow: true,
            watch_later: true,
            comments: true,
            related: true,
            trending_search: true,
            external_play: true,
            history_report: true,
            login_qr: true,
        }
    }

    /// A provider with no optional features (useful for fallbacks and tests).
    #[cfg(test)]
    pub(crate) const fn none() -> Self {
        Self {
            recommend: false,
            popular: false,
            following: false,
            messages: false,
            search: false,
            history: false,
            favorites: false,
            download: false,
            mine: false,
            like: false,
            coin: false,
            favorite: false,
            follow: false,
            watch_later: false,
            comments: false,
            related: false,
            trending_search: false,
            external_play: false,
            history_report: false,
            login_qr: false,
        }
    }

    pub(crate) fn supports_page(self, page: Page) -> bool {
        match page {
            Page::Recommend => self.recommend,
            Page::Popular => self.popular,
            Page::Following => self.following,
            Page::Messages => self.messages,
            Page::Search => self.search,
            Page::History => self.history,
            Page::Favorites => self.favorites,
            Page::Download => self.download,
            Page::Mine => self.mine,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bilibili_supports_every_page() {
        let capabilities = Capabilities::bilibili();
        for page in [
            Page::Recommend,
            Page::Popular,
            Page::Following,
            Page::Messages,
            Page::Search,
            Page::History,
            Page::Favorites,
            Page::Download,
            Page::Mine,
        ] {
            assert!(capabilities.supports_page(page));
        }
    }

    #[test]
    fn empty_capabilities_support_no_page() {
        let capabilities = Capabilities::none();
        assert!(!capabilities.supports_page(Page::Recommend));
        assert!(!capabilities.supports_page(Page::Messages));
    }
}
