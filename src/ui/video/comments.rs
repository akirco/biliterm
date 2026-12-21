//! The comment list and its 最新 / 默认 sort tabs.

use crate::api::ApiError;
use crate::app::detail::CommentSort;
use crate::model::VideoComment;
use crate::ui::components::{Tab, comment_tree};
use crate::ui::style::style_sort_tab;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Draw the comment list, or the reason it could not be read.
pub(crate) fn fill_video_comments(
    comments_box: &View,
    app: &App,
    comments: Result<Vec<VideoComment>, ApiError>,
    hover: &Rc<RefCell<Vec<View>>>,
) {
    let theme = app.theme();
    comments_box.clear();
    let comments = match comments {
        Ok(comments) => comments,
        Err(error) => {
            comments_box.add(&Text::new(app, format!("评论加载失败：{error}")).fg(theme.error));
            return;
        }
    };
    if comments.is_empty() {
        comments_box.add(&Text::new(app, "暂无评论").fg(theme.muted));
        return;
    }
    comments_box.add(&comment_tree(app, theme, &comments, hover));
}

/// The labels and underlines of both sort tabs. A click handler holds this
/// instead of the `SortTabs` it is registered on, so the tab views are free to
/// drop with the page.
#[derive(Clone)]
pub(super) struct SortStyle {
    latest_label: Text,
    latest_underline: Text,
    default_label: Text,
    default_underline: Text,
}

impl SortStyle {
    pub(super) fn style(&self, sort: CommentSort, theme: Theme) {
        style_sort_tab(
            &self.latest_label,
            &self.latest_underline,
            sort.is_latest(),
            theme,
        );
        style_sort_tab(
            &self.default_label,
            &self.default_underline,
            !sort.is_latest(),
            theme,
        );
    }
}

/// The two sort tabs above the comments: 最新 and 默认.
#[derive(Clone)]
pub(super) struct SortTabs {
    pub(super) latest: Tab,
    pub(super) default: Tab,
    pub(super) style: SortStyle,
}

impl SortTabs {
    pub(super) fn new(app: &App, theme: Theme, sort: CommentSort) -> Self {
        let latest = Tab::new(app, theme, "最新", sort.is_latest(), 2);
        let default = Tab::new(app, theme, "默认", !sort.is_latest(), 2);
        let style = SortStyle {
            latest_label: latest.label.clone(),
            latest_underline: latest.underline.clone(),
            default_label: default.label.clone(),
            default_underline: default.underline.clone(),
        };
        Self {
            latest,
            default,
            style,
        }
    }
}
