//! Keyboard and mouse wiring: which handler a key reaches, and what the modal
//! dialogs swallow first. The actions themselves are in [`keys`].

mod keys;

use crate::App;
use crate::action::Action;
use crate::app::login;
use crate::model::page::{Page, Screen};
use crate::ui::{help, login_dialog};
use keys::{BINDINGS, Keys};
use std::cell::Cell;

/// Install keyboard and mouse handlers for the root layout.
pub(crate) fn install(ctx: &App) {
    let app = ctx.tui.clone();

    // A click on the sidebar sends the same action a key does, so the
    // controller has one entry point for "switch page".
    {
        let actions = ctx.ui.actions();
        ctx.ui.on_nav_click(move |page| {
            let _ = actions.send(Action::GoTo(page));
        });
    }

    // Tab changes the selected sidebar page; Up/Down move the focused item in
    // the right-hand content area.
    {
        let ctx = ctx.clone();
        app.on_key_capture(move |cx, key| {
            // While the login dialog is up the page behind it is inert, but the
            // keys still have to reach the handler below (Esc closes it).
            if login_dialog::is_open(&ctx.ui) {
                cx.prevent_default();
                return;
            }
            let hot_search = {
                let page = ctx.page.borrow();
                page.screen() == Screen::List(Page::Search) && page.keyword().is_empty()
            };
            let handled = if key.matches("shift+tab") {
                if let Some(page) = ctx.ui.cycle_nav(false) {
                    ctx.go_to(page);
                }
                true
            } else if key.matches("tab") {
                if let Some(page) = ctx.ui.cycle_nav(true) {
                    ctx.go_to(page);
                }
                true
            } else if (key.matches("down")
                && hot_search
                && crate::ui::move_hot(&ctx.view_context(), 1))
                || (key.matches("up") && hot_search && crate::ui::move_hot(&ctx.view_context(), -1))
                || (key.matches("down") && ctx.ui.move_grid_vertical(true))
                || (key.matches("up") && ctx.ui.move_grid_vertical(false))
            {
                true
            } else if key.matches("down") || key.matches("j") {
                if ctx.page.borrow().screen() == Screen::Video {
                    ctx.ui.scroll_detail(true)
                } else {
                    ctx.ui.move_secondary(true)
                }
            } else if key.matches("up") || key.matches("k") {
                if ctx.page.borrow().screen() == Screen::Video {
                    ctx.ui.scroll_detail(false)
                } else {
                    ctx.ui.move_secondary(false)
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
        let ctx = ctx.clone();
        app.on_key(move |cx, key| {
            // The login dialog swallows everything: it is modal.
            if login_dialog::is_open(&ctx.ui) {
                if key.matches("escape") {
                    login::close(&ctx);
                } else if key.matches("r") {
                    login::retry(&ctx);
                }
                cx.prevent_default();
                cx.stop_propagation();
                return;
            }
            // The help dialog is modal too: Esc or `?` closes it and every
            // other key is swallowed, so nothing fires behind it.
            if help::is_open(&ctx.ui) {
                if key.matches("escape") || key.matches("?") {
                    help::close(&ctx.ui);
                }
                cx.prevent_default();
                cx.stop_propagation();
                return;
            }
            let keys = Keys::new(&ctx);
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
        let ctx = ctx.clone();
        let last_width = Cell::new(0u32);
        app.on_layout_changed(move |_cx, width, _height| {
            let previous = last_width.replace(width);
            if previous == width {
                return;
            }
            ctx.layout_changed(width);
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
        let ctx = App::new(
            &tui,
            &client,
            std::rc::Rc::new(crate::api::Providers::single(backend)),
            &ui,
        );
        install(&ctx);

        tui.feed(b"?");
        assert!(help::is_open(&ui), "`?` should open the shortcuts");
        tui.feed(&[0x1b]);
        assert!(!help::is_open(&ui), "Esc should close it");
    }
}
