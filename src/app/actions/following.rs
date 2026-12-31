//! Following-page actions.

use crate::App;
use crate::action::Action;
use crate::domain::model::page::{Page, PageRequest, PageTab};
use crate::domain::model::source::AuthorId;
use crate::ui::toast::notify_toast;

/// Unfollow `mid` and refresh the list, dropping the cached pages so the user
/// leaves the list instead of being served from disk.
pub(crate) fn unfollow(app: &App, author: AuthorId) {
    if !app.ensure_login() {
        return;
    }
    let backend = app.provider();
    let cache = app.cache.clone();
    let toast = app.ui.toast();
    let actions = app.ui.actions();
    let weak = app.weak();
    let future = async move { backend.follow(author, false).await };
    let _ = app.tui.spawn(future, move |cx, result| match result {
        Ok(()) => {
            let Some(app) = weak.upgrade() else {
                return;
            };
            let page_no = app.page.borrow().page_no().max(1);
            for page_no in [page_no, page_no + 1] {
                cache.remove_page(&PageRequest {
                    page: Page::Following,
                    page_no,
                    keyword: String::new(),
                    tab: PageTab::None,
                });
            }
            notify_toast(cx.app(), &toast, "已取消关注");
            let _ = actions.send(Action::RefreshPage);
        }
        Err(error) => notify_toast(cx.app(), &toast, &format!("取关失败：{error}")),
    });
}
