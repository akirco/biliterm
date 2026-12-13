//! A one-line muted message, used when a pane has nothing to show.

use opentui::prelude::*;

pub(crate) fn add_notice(app: &App, parent: &View, theme: Theme, text: &str) {
    if text.is_empty() {
        return;
    }
    parent.add(&Text::new(app, text.to_string()).fg(theme.muted));
}
