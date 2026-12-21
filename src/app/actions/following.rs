//! Following-page actions.

use crate::App;
use crate::model::page::{Page, PageRequest};
use crate::model::provider::AuthorId;
use crate::ui::components::toast::notify_toast;
use crate::ui::state::Action;

/// Unfollow `mid` and refresh the list, dropping the cached pages so the user
/// leaves the list instead of being served from disk.
pub(crate) fn unfollow(base: &App, author: AuthorId) {
    if !base.ensure_login() {
        return;
    }
    let backend = base.provider();
    let cache = base.cache.clone();
    let toast = base.ui.toast.clone();
    let actions = base.ui.actions.clone();
    let weak = base.weak();
    let future = async move { backend.follow(author, false).await };
    let _ = base.tui.spawn(future, move |cx, result| match result {
        Ok(()) => {
            let Some(base) = weak.upgrade() else {
                return;
            };
            let page_no = base.page.borrow().page_no.max(1);
            let source = base.providers.source();
            for page_no in [page_no, page_no + 1] {
                cache.remove_page(&PageRequest {
                    source,
                    page: Page::Following,
                    page_no,
                    keyword: String::new(),
                    tab: 0,
                });
            }
            notify_toast(cx.app(), &toast, "已取消关注");
            let _ = actions.send(Action::RefreshPage);
        }
        Err(error) => notify_toast(cx.app(), &toast, &format!("取关失败：{error}")),
    });
}
