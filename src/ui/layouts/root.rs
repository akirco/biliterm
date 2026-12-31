//! The root layout: the sidebar, the content panel, and the toast that every
//! page is drawn into.
//!
//! Built once at startup and reused by the tests, which need the same layout as
//! the app to render a page headlessly.

use crate::action::Action;
use crate::model::preferences::SidebarPosition;
use crate::model::preferences::StyleMode;
use crate::theme::Palette;
use crate::ui::SIDEBAR;
use crate::ui::appearance::Appearance;
use crate::ui::components::MiniPlayer;
use crate::ui::components::Sidebar;
use crate::ui::components::Tooltip;
use crate::ui::components::toast::Toast;
use crate::ui::context::ViewContext;
use crate::ui::dialogs::Dialogs;
use crate::ui::dialogs::{help, login};
use crate::ui::pages::{ScreenSlots, TrendingList};
use crate::ui::state::Ui;
use crate::ui::style::{hover_colors, outer_panel, style_outer_panel, style_panel, style_toast};
use crate::ui::video::DetailSlots;
use opentui::prelude::App as Tui;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Width of the sidebar rail.
const SIDEBAR_WIDTH: f32 = 14.0;

/// The sidebar, the content panel it frames, and the measurements they share.
#[derive(Clone)]
pub(crate) struct Layout {
    pub sidebar: Sidebar,
    pub side_panel: View,
    /// The column that holds the content; swapping it with the sidebar is how
    /// the sidebar moves to the right.
    pub main_panel: View,
    pub content: View,
    pub viewport_width: Rc<Cell<u32>>,
}

pub(crate) fn build(app: &Tui, theme: Theme, border: BorderStyle) -> Ui {
    app.root().row();

    let sidebar = Sidebar::new(app, &SIDEBAR, theme, border);
    let action_sender = app.proxy();
    sidebar.on_click(move |page| {
        let _ = action_sender.send(Action::GoTo(page));
    });
    let side_panel = outer_panel(app, theme)
        .width(SIDEBAR_WIDTH)
        .title(" bili ")
        .padding(1)
        .column();
    side_panel.add(sidebar.view());

    let main_panel = View::new(app).grow(1.0).column();
    let content = outer_panel(app, theme).grow(1.0).padding(1).column();
    main_panel.add(&content);
    app.root().add(&side_panel).add(&main_panel);
    // The toast floats over the page in the top right corner. Its padding is
    // part of the style, since borderless mode has to pad where the border
    // would be.
    let toast_text = Text::new(app, "").fg(theme.foreground);
    let toast = View::new(app)
        .row()
        .z_index(100)
        .absolute()
        .position(Edge::Right, 1)
        // Below the three row top bar, so it never covers the buttons there.
        .position(Edge::Top, 4);
    style_toast(&toast, &toast_text, theme, border);
    toast.add(&toast_text);
    toast.visible(false);
    app.root().add(&toast);
    let tooltip = Tooltip::new(app, theme, border);
    let mini = MiniPlayer::new(app, theme);

    Ui {
        layout: Layout {
            sidebar,
            side_panel,
            main_panel,
            content,
            viewport_width: Rc::new(Cell::new(0)),
        },
        slots: ScreenSlots::default(),
        detail: DetailSlots::default(),
        dialogs: Dialogs {
            login: login::dialog(app, theme, border),
            help: help::dialog(app, theme, border),
        },
        toast: Toast {
            view: toast,
            text: toast_text,
            timer: Rc::new(RefCell::new(None)),
        },
        tooltip,
        mini,
        appearance: Appearance::new(border),
        hover: Rc::new(RefCell::new(Vec::new())),
        trending: Rc::new(RefCell::new(TrendingList::default())),
        action_sender: app.proxy(),
    }
}

/// Repaint the whole layout in a new theme and re-render the page in it, so a
/// palette or border switch does not need a fresh layout tree.
/// Put the sidebar where the preference asks for and shape it for that place:
/// a column beside the content, or a bar above or below it. The controller
/// only flips the preference; the frame changes here.
pub(crate) fn place_sidebar(tui: &Tui, ui: &Ui, position: SidebarPosition) {
    let bar = position.is_horizontal();
    let root = tui.root();
    if bar {
        root.column();
        ui.layout
            .side_panel
            .width(Length::percent(100.0))
            .padding_y(0);
    } else {
        root.row();
        ui.layout.side_panel.width(SIDEBAR_WIDTH).padding_y(1);
    }
    // The root lays its children out in order, so putting a panel first is
    // how the two swap places.
    let first = match position {
        SidebarPosition::Right | SidebarPosition::Bottom => &ui.layout.main_panel,
        SidebarPosition::Left | SidebarPosition::Top => &ui.layout.side_panel,
    };
    root.insert(0, first);
    ui.layout.sidebar.set_horizontal(bar);
    // The toast floats over the content, not the sidebar: with the sidebar on the
    // right it moves left by the sidebar's width. A bar leaves the top right
    // corner to the content.
    let offset = if position == SidebarPosition::Right {
        SIDEBAR_WIDTH + 1.0
    } else {
        1.0
    };
    ui.toast.view.position(Edge::Right, offset);
    // The mini player floats over the content as well: keep it clear of the
    // sidebar when the sidebar sits on the right or at the bottom.
    let bottom = if position == SidebarPosition::Bottom {
        6.0
    } else {
        1.0
    };
    ui.mini.place(offset, bottom);
    // A bar leaves room for a fourth column.
    if let Some(grid) = ui.slots.active_grid.borrow().as_ref() {
        grid.set_columns(tui, if bar { 4 } else { 3 });
    }
}

/// Repaint the whole layout in a new theme. Returns true when an active grid
/// already absorbed the change; otherwise the controller re-renders the page
/// from its remembered payload.
pub(crate) fn restyle(ctx: &ViewContext, palette: Palette, mode: StyleMode) -> bool {
    let theme = palette.theme(mode);
    let border = ctx.ui.appearance.border();
    ctx.tui.set_theme(theme);

    style_outer_panel(&ctx.ui.layout.side_panel, theme);
    style_outer_panel(&ctx.ui.layout.content, theme);
    style_toast(&ctx.ui.toast.view, &ctx.ui.toast.text, theme, border);
    ctx.ui.tooltip.style(theme, border);
    ctx.ui.mini.style(theme);
    ctx.ui.layout.sidebar.set_theme(theme, border);
    login::style(&ctx.ui, theme);
    help::style(&ctx.tui, &ctx.ui, theme);
    if let Some(panel) = ctx.ui.slots.profile_panel.borrow().as_ref() {
        style_panel(panel, theme, border);
    }
    // A split page's frames and its side list are built once and reused, so a
    // style switch has to reframe them here: the page is not redrawn.
    if let Some(panels) = ctx.ui.slots.split_panels.borrow().as_ref() {
        style_panel(&panels.left, theme, border);
        style_panel(&panels.right, theme, border);
    }
    if let Some(list) = ctx.ui.slots.secondary.borrow().as_ref() {
        list.colors(theme.foreground, Color::TRANSPARENT)
            .selected_colors(theme.foreground, hover_colors(theme).0);
    }

    if let Some(grid) = ctx.ui.slots.active_grid.borrow().as_ref() {
        grid.set_theme(theme, border);
        // On the video page the active grid is only the 相关 pane: the player,
        // its buttons, and the side panel are built around it, so the page
        // itself has to be drawn again to pick up the new theme. The download
        // page's outer panel is rebuilt the same way.
        let redraw_page = ctx.ui.detail.content.related_panel.borrow().is_some()
            || ctx.page.screen
                == crate::model::page::Screen::List(crate::model::page::Page::Download);
        if redraw_page {
            return false;
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{BiliProvider, Provider};
    use opentui::testing::TestApp;
    use std::sync::Arc;

    /// A built layout on a headless app, with the state the root needs.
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
}
