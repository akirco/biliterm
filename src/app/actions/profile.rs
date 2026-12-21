//! User-page actions.

use crate::App;
use crate::ui::components::toast::notify_toast;

/// Toggle following a user and run `done` so the view can repaint its label
/// in place.
pub(crate) fn set_following(
    base: &App,
    mid: i64,
    following: bool,
    done: impl FnOnce(&App, bool) + 'static,
) {
    if !base.ensure_login() {
        return;
    }
    let backend = base.backend.clone();
    let toast = base.ui.toast.clone();
    let weak = base.weak();
    let future = async move { backend.follow(mid, following).await };
    let _ = base.tui.spawn(future, move |cx, result| {
        if result.is_err() {
            return;
        }
        let Some(base) = weak.upgrade() else {
            return;
        };
        base.page.borrow_mut().user_following = Some((mid, following));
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
