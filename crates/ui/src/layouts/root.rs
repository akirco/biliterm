//! The root layout: the sidebar, the content panel, and the toast that every
//! page is drawn into.
//!
//! Built once at startup and reused by the tests, which need the same layout as
//! the app to render a page headlessly.

use crate::SIDEBAR;
use crate::appearance::Appearance;
use crate::components::MiniPlayer;
use crate::components::Sidebar;
use crate::components::Tooltip;
use crate::components::toast::Toast;
use crate::context::ViewContext;
use crate::dialogs::Dialogs;
use crate::dialogs::{help, login};
use crate::pages::{ScreenSlots, TrendingList};
use crate::state::Ui;
use crate::style::{hover_colors, outer_panel, style_outer_panel, style_panel, style_toast};
use crate::video::DetailSlots;
use biliterm_core::action::Action;
use biliterm_core::model::preferences::SidebarPosition;
use biliterm_core::model::preferences::StyleMode;
use biliterm_theme::Palette;
use opentui::prelude::App as Tui;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Width of the sidebar rail.
const SIDEBAR_WIDTH: f32 = 14.0;

/// The sidebar, the content panel it frames, and the measurements they share.
#[derive(Clone)]
pub struct Layout {
    pub sidebar: Sidebar,
    pub side_panel: View,
    /// The column that holds the content; swapping it with the sidebar is how
    /// the sidebar moves to the right.
    pub main_panel: View,
    pub content: View,
    pub viewport_width: Rc<Cell<u32>>,
}

pub fn build(app: &Tui, theme: Theme, border: BorderStyle) -> Ui {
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
pub fn place_sidebar(tui: &Tui, ui: &Ui, position: SidebarPosition) {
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
pub fn restyle(ctx: &ViewContext, palette: Palette, mode: StyleMode) -> bool {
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
                == biliterm_core::model::page::Screen::List(
                    biliterm_core::model::page::Page::Download,
                );
        if redraw_page {
            return false;
        }
        return true;
    }
    false
}
