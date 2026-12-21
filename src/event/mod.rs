//! Keyboard and mouse wiring: which handler a key reaches, and what the modal
//! dialogs swallow first. The actions themselves are in [`keys`].

mod keys;

use crate::App;
use crate::app::login;
use crate::model::page::{Page, Screen};
use crate::ui::NAV;
use crate::ui::components::Nav;
use crate::ui::dialogs::{help, login as login_dialog};
use crate::ui::pages::render;
use crate::ui::state::Action;
use keys::{BINDINGS, Keys};
use opentui::prelude::SelectAction;
use std::cell::Cell;

/// Install keyboard and mouse handlers for the root layout.
pub(crate) fn install(ctx: &App, nav: &Nav) {
    let app = ctx.tui.clone();

    // A click on the sidebar sends the same action a key does, so the
    // controller has one entry point for "switch page".
    {
        let actions = ctx.ui.actions.clone();
        nav.on_click(move |index| {
            let _ = actions.send(Action::GoTo(index));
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
            if key.matches("shift+tab") {
                let current = ctx.ui.layout.nav.selected();
                let previous = if current == 0 {
                    NAV.len() - 1
                } else {
                    current - 1
                };
                ctx.go_to(previous);
                cx.prevent_default();
                cx.stop_propagation();
            } else if key.matches("tab") {
                let next = (ctx.ui.layout.nav.selected() + 1) % NAV.len();
                ctx.go_to(next);
                cx.prevent_default();
                cx.stop_propagation();
            } else if (key.matches("down") && crate::ui::pages::move_hot(&ctx, 1))
                || (key.matches("up") && crate::ui::pages::move_hot(&ctx, -1))
            {
                cx.prevent_default();
                cx.stop_propagation();
            } else if key.matches("down")
                && let Some(grid) = ctx.ui.lists.active_grid.borrow().as_ref()
            {
                grid.move_down();
                cx.prevent_default();
                cx.stop_propagation();
            } else if key.matches("up")
                && let Some(grid) = ctx.ui.lists.active_grid.borrow().as_ref()
            {
                grid.move_up();
                cx.prevent_default();
                cx.stop_propagation();
            } else if key.matches("down") || key.matches("j") {
                if ctx.page.borrow().screen == Screen::Video {
                    if let Some(scroll) = ctx.ui.detail.content.scroll.borrow().clone() {
                        scroll.scroll_by(0.0, 1.0);
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                } else {
                    let list = ctx.ui.lists.secondary.borrow().clone();
                    if let Some(list) = list {
                        list.perform(SelectAction::MoveDown);
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                }
            } else if key.matches("up") || key.matches("k") {
                if ctx.page.borrow().screen == Screen::Video {
                    if let Some(scroll) = ctx.ui.detail.content.scroll.borrow().clone() {
                        scroll.scroll_by(0.0, -1.0);
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                } else {
                    let list = ctx.ui.lists.secondary.borrow().clone();
                    if let Some(list) = list {
                        list.perform(SelectAction::MoveUp);
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                }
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
            ctx.ui.layout.viewport_width.set(width);
            if previous == width {
                return;
            }
            let loaded = {
                let page_state = ctx.page.borrow();
                // A user homepage reflows like a card page, but it is not one
                // of the sidebar pages.
                if page_state.screen == Screen::User {
                    let Some(loaded) = page_state.last_loaded.clone() else {
                        return;
                    };
                    loaded
                } else {
                    let Some(page) = page_state.screen.list() else {
                        return;
                    };
                    // Every card page reflows on a width change. 消息 is left out
                    // on purpose: rebuilding it would discard a half-typed message.
                    if !matches!(
                        page,
                        Page::Recommend
                            | Page::Popular
                            | Page::Search
                            | Page::History
                            | Page::Following
                            | Page::Favorites
                            | Page::Mine
                    ) || page_state.last_loaded_page != Some(page)
                    {
                        return;
                    }
                    let Some(loaded) = page_state.last_loaded.clone() else {
                        return;
                    };
                    loaded
                }
            };
            render(&ctx, loaded);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Backend, BiliBackend};
    use crate::settings::StyleMode;
    use crate::theme;
    use crate::ui::layouts::build;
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
        let backend: Arc<dyn Backend> = Arc::new(BiliBackend::new(&client));
        let ctx = App::new(&tui, &client, backend, &ui);
        install(&ctx, &ui.layout.nav);

        tui.feed(b"?");
        assert!(help::is_open(&ui), "`?` should open the shortcuts");
        tui.feed(&[0x1b]);
        assert!(!help::is_open(&ui), "Esc should close it");
    }
}
