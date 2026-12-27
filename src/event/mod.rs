//! Keyboard and mouse wiring: which handler a key reaches, and what the modal
//! dialogs swallow first. The actions themselves are in [`keys`].

mod keys;

use crate::App;
use crate::action::Action;
use crate::app::load;
use crate::app::login;
use crate::model::page::Screen;
use crate::ui::{help, login_dialog};
use keys::{BINDINGS, Keys};
use std::cell::Cell;

/// Install keyboard and mouse handlers for the root layout.
pub(crate) fn install(app: &App) {
    let tui = app.tui.clone();

    // A click on the sidebar sends the same action a key does, so the
    // controller has one entry point for "switch page".
    {
        let actions = app.ui.actions();
        app.ui.on_nav_click(move |page| {
            let _ = actions.send(Action::GoTo(page));
        });
    }

    // Tab changes the selected sidebar page; Up/Down move the focused item in
    // the right-hand content area.
    {
        let app = app.clone();
        tui.on_key_capture(move |cx, key| {
            // While the login dialog is up the page behind it is inert, but the
            // keys still have to reach the handler below (Esc closes it).
            if login_dialog::is_open(&app.ui) {
                cx.prevent_default();
                return;
            }
            let trending_search = app.trending_search_open();
            let handled = if key.matches("shift+tab") {
                if let Some(page) = app.ui.cycle_nav(false) {
                    app.go_to(page);
                }
                true
            } else if key.matches("tab") {
                if let Some(page) = app.ui.cycle_nav(true) {
                    app.go_to(page);
                }
                true
            } else if (key.matches("down")
                && trending_search
                && crate::ui::move_trending(&app.view_context(), 1))
                || (key.matches("up")
                    && trending_search
                    && crate::ui::move_trending(&app.view_context(), -1))
                || (key.matches("down") && app.ui.move_grid_vertical(true))
                || (key.matches("up") && app.ui.move_grid_vertical(false))
            {
                true
            } else if key.matches("down") || key.matches("j") {
                if app.screen() == Screen::Video {
                    app.ui.scroll_detail(true)
                } else {
                    app.ui.move_secondary(true)
                }
            } else if key.matches("up") || key.matches("k") {
                if app.screen() == Screen::Video {
                    app.ui.scroll_detail(false)
                } else {
                    app.ui.move_secondary(false)
                }
            } else {
                false
            };
            if handled {
                cx.prevent_default();
                cx.stop_propagation();
            }
        });
    }

    {
        let app = app.clone();
        tui.on_key(move |cx, key| {
            // The login dialog swallows everything: it is modal.
            if login_dialog::is_open(&app.ui) {
                if key.matches("escape") {
                    login::close(&app);
                } else if key.matches("r") {
                    login::retry(&app);
                }
                cx.prevent_default();
                cx.stop_propagation();
                return;
            }
            // The help dialog is modal too: Esc or `?` closes it and every
            // other key is swallowed, so nothing fires behind it.
            if help::is_open(&app.ui) {
                if key.matches("escape") || key.matches("?") {
                    help::close(&app.ui);
                }
                cx.prevent_default();
                cx.stop_propagation();
                return;
            }
            let keys = Keys::new(&app);
            for (name, action) in BINDINGS {
                if key.matches(*name) {
                    action(cx, &keys);
                    return;
                }
            }
        });
    }

    // Re-render card pages when the terminal width changes, so the grid can
    // switch between 3, 2, and 1 columns without re-fetching the data.
    {
        let app = app.clone();
        let last_width = Cell::new(0u32);
        tui.on_layout_changed(move |_cx, width, _height| {
            let previous = last_width.replace(width);
            if previous == width {
                return;
            }
            load::layout_changed(&app, width);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{BiliProvider, Provider};
    use crate::settings::StyleMode;
    use crate::theme;
    use crate::ui::build;
    use bili::BiliClient;
    use opentui::prelude::BorderStyle;
    use opentui::testing::TestApp;
    use std::sync::Arc;

    #[test]
    fn the_key_table_has_no_duplicate_keys() {
        let mut keys: Vec<&str> = BINDINGS.iter().map(|(key, _)| *key).collect();
        keys.sort_unstable();
        let total = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), total, "a key would never reach its action");
    }

    #[test]
    fn question_mark_opens_the_help_dialog_and_escape_closes_it() {
        let tui = TestApp::new(120, 40);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let ui = build(&tui, theme, StyleMode::Border, BorderStyle::Single);
        let client = BiliClient::builder().build().expect("client");
        let backend: Arc<dyn Provider> = Arc::new(BiliProvider::new(&client));
        let app = App::new(
            &tui,
            &client,
            std::rc::Rc::new(crate::api::Providers::single(backend)),
            &ui,
        );
        install(&app);

        tui.feed(b"?");
        assert!(help::is_open(&ui), "`?` should open the shortcuts");
        tui.feed(&[0x1b]);
        assert!(!help::is_open(&ui), "Esc should close it");
    }
}
