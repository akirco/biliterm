//! Video-page comment actions.

use crate::App;

/// Post a comment, refresh the info and comment panes, and run `done` so the
/// view can clear its input field.
pub(crate) fn add_comment(base: &App, aid: i64, text: String, done: impl FnOnce(&App) + 'static) {
    if !base.ensure_login() {
        return;
    }
    let backend = base.backend.clone();
    let weak = base.weak();
    let future = async move { backend.add_comment(aid, text).await };
    let _ = base.tui.spawn(future, move |_cx, result| {
        if result.is_ok()
            && let Some(base) = weak.upgrade()
        {
            crate::app::load::video_extras::refresh(&base);
            done(&base);
        }
    });
}
