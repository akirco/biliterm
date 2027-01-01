//! Headless root-layout tests, moved out of the UI crate so they can drive the
//! controller.
use opentui::prelude::*;

use opentui::testing::TestApp;
use std::sync::Arc;

use crate::api::{BiliProvider, Provider};
use crate::model::preferences::{SidebarPosition, StyleMode};
use crate::ui::layouts::build;
use opentui::prelude::BorderStyle;

fn fixture() -> (TestApp, crate::App) {
    let app = TestApp::new(120, 34);
    let theme = crate::theme::palettes()[0].theme(StyleMode::Border);
    let ui = build(&app, theme, BorderStyle::Single);
    let client = bili::BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Provider> = Arc::new(BiliProvider::new(&client));
    let ctx = crate::App::new(&app, &client, crate::test_support::providers(backend), &ui);
    (app, ctx)
}
/// The sidebar walks all four places around the root: a column on either
/// side, a bar above or below the content.
#[test]
fn the_sidebar_walks_the_four_positions() {
    let (app, ctx) = fixture();

    app.render();
    let side = ctx.ui.layout.side_panel.rect();
    let main = ctx.ui.layout.main_panel.rect();
    assert!(
        side.screen_x < main.screen_x && side.screen_y == main.screen_y,
        "the sidebar starts as a column on the left"
    );

    ctx.set_sidebar_position(SidebarPosition::Top);
    app.render();
    let side = ctx.ui.layout.side_panel.rect();
    let main = ctx.ui.layout.main_panel.rect();
    assert!(
        side.screen_y < main.screen_y && side.screen_x == main.screen_x,
        "on top the sidebar is a bar above the content"
    );

    ctx.set_sidebar_position(SidebarPosition::Right);
    app.render();
    let side = ctx.ui.layout.side_panel.rect();
    let main = ctx.ui.layout.main_panel.rect();
    assert!(
        side.screen_x > main.screen_x && side.screen_y == main.screen_y,
        "on the right the sidebar is a column after the content"
    );

    ctx.set_sidebar_position(SidebarPosition::Bottom);
    app.render();
    let side = ctx.ui.layout.side_panel.rect();
    let main = ctx.ui.layout.main_panel.rect();
    assert!(
        side.screen_y > main.screen_y && side.screen_x == main.screen_x,
        "at the bottom the sidebar is a bar under the content"
    );

    ctx.set_sidebar_position(SidebarPosition::Left);
    app.render();
    let side = ctx.ui.layout.side_panel.rect();
    let main = ctx.ui.layout.main_panel.rect();
    assert!(
        side.screen_x < main.screen_x,
        "the sidebar should be back on the left"
    );
}

/// `z` walks the same cycle but leaves the saved place alone, so the next
/// launch still opens where the settings row left it.
#[test]
fn the_shortcut_cycles_the_sidebar_without_saving_it() {
    let (app, ctx) = fixture();
    ctx.remember_sidebar_position(SidebarPosition::Right);

    ctx.cycle_sidebar_position();
    app.render();
    assert_eq!(
        ctx.settings.borrow().sidebar_position,
        SidebarPosition::Bottom
    );
    assert_eq!(
        ctx.settings.borrow().sidebar_saved,
        SidebarPosition::Right,
        "z must not change the saved place"
    );
    let side = ctx.ui.layout.side_panel.rect();
    let main = ctx.ui.layout.main_panel.rect();
    assert!(
        side.screen_y > main.screen_y,
        "the shortcut should move the sidebar as well as record it"
    );
}
