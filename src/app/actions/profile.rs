//! User-page actions.

use crate::App;
use crate::domain::model::source::AuthorId;
use crate::ui::toast::notify_toast;

/// Toggle following a user and run `done` so the view can repaint its label
/// in place.
pub(crate) fn set_following(
    app: &App,
    author: AuthorId,
    following: bool,
    done: impl FnOnce(&App, bool) + 'static,
) {
    if !app.ensure_login() {
        return;
    }
    let backend = app.provider();
    let toast = app.ui.toast();
    let weak = app.weak();
    let author_for_request = author.clone();
    let future = async move { backend.follow(author_for_request, following).await };
    let _ = app.tui.spawn(future, move |cx, result| {
        if result.is_err() {
            return;
        }
        let Some(app) = weak.upgrade() else {
            return;
        };
        app.page
            .borrow_mut()
            .remember_user_following(author.clone(), following);
        notify_toast(
            cx.app(),
            &toast,
            if following {
                "已关注"
            } else {
                "已取消关注"
            },
        );
        done(&app, following);
    });
}
