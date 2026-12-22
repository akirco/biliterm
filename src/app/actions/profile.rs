//! User-page actions.

use crate::App;
use crate::model::provider::AuthorId;
use crate::ui::components::toast::notify_toast;
use std::rc::Rc;

/// Toggle following a user and run `done` so the view can repaint its label
/// in place.
pub(crate) fn set_following(
    base: &App,
    author: AuthorId,
    following: bool,
    done: impl FnOnce(&App, bool) + 'static,
) {
    if !base.ensure_login() {
        return;
    }
    let backend = base.provider();
    let toast = base.ui.toast.clone();
    let weak = base.weak();
    let author_for_request = author.clone();
    let future = async move { backend.follow(author_for_request, following).await };
    let _ = base.tui.spawn(future, move |cx, result| {
        if result.is_err() {
            return;
        }
        let Some(base) = weak.upgrade() else {
            return;
        };
        base.page.borrow_mut().user_following = Some((Rc::new(author.clone()), following));
        notify_toast(
            cx.app(),
            &toast,
            if following {
                "已关注"
            } else {
                "已取消关注"
            },
        );
        done(&base, following);
    });
}
