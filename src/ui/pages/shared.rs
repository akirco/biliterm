//! Shared page pieces: the mounted-pane handles, side-pane filling, and the
//! main card grid.

use crate::action::Action;
use crate::model::Card;
use crate::model::page::Screen;
use crate::ui::context::ViewContext;
use crate::ui::layouts::{Grid, GridPosition, SplitPanels};
use crate::ui::slots::{Slot, cancel_timer};
use opentui::prelude::*;
use std::sync::Arc;

/// Where a grid was left and the screen it belongs to.
#[derive(Clone, Copy)]
pub(crate) struct SavedGrid {
    pub screen: Screen,
    pub position: GridPosition,
}

/// The widgets mounted by the current screen; whichever grid is active
/// answers Enter. The lifecycle lives here so every screen transition drops
/// the same handles and timers.
#[derive(Clone, Default)]
pub(crate) struct ScreenSlots {
    pub active_grid: Slot<Grid>,
    /// The side list of a two-pane page (followed users, favorite folders).
    pub secondary: Slot<Select>,
    /// The notification tabs' scroll area: replies and @ mentions wrap, so
    /// Up/Down scroll it instead of moving a selection.
    pub notice_scroll: Slot<ScrollBox>,
    /// The download page's progress timer, cancelled when the page is left.
    pub download_timer: Slot<TimerId>,
    /// The two panels of a split page: the side list and the content pane.
    /// A style switch reframes them in place; redrawing the page instead would
    /// refetch the pane and drop its selection.
    pub split_panels: Slot<SplitPanels>,
    pub profile_panel: Slot<View>,
    /// The side lists' shared debounce timer (关注 / 收藏夹 / 消息): wheel
    /// scrolling moves the selection faster than the right pane should reload.
    pub list_timer: Slot<TimerId>,
    /// The search field of the current render, so Escape can tell whether it
    /// still has the focus.
    pub search_input: Slot<Input>,
    /// Where the active grid was left when a video was opened, so returning
    /// to the list puts the viewport and selection back.
    pub saved_grid: Slot<SavedGrid>,
}

impl ScreenSlots {
    /// Drop everything owned by the screen being left, including its timers.
    /// The saved grid position survives because it belongs to the screen the
    /// user is returning to.
    pub(crate) fn reset(&self, tui: &opentui::prelude::App) {
        self.active_grid.clear();
        self.secondary.clear();
        self.notice_scroll.clear();
        self.split_panels.clear();
        self.profile_panel.clear();
        self.search_input.clear();
        cancel_timer(tui, &self.download_timer);
        cancel_timer(tui, &self.list_timer);
    }
}

/// The shared tail of the two side panes: a header line, an optional subtitle,
/// then the cards. An empty list is a muted message, an error a red one. The
/// grid becomes the active one, so Enter opens from this pane.
pub(crate) fn fill_side_cards(
    ctx: &ViewContext,
    target: &View,
    header: String,
    subtitle: Option<&str>,
    empty: &str,
    result: Result<Vec<Arc<Card>>, String>,
) {
    let theme = ctx.tui.theme();
    target.clear();
    if !header.is_empty() {
        target.add(&Text::new(&ctx.tui, header).bold().fg(theme.accent));
    }
    if let Some(subtitle) = subtitle {
        target.add(&Text::new(&ctx.tui, subtitle.to_string()).fg(theme.muted));
    }
    fill_side_results(ctx, target, empty, result);
}

/// Draw the cards (or the empty/error line) after a side pane's header has
/// already been placed.
pub(crate) fn fill_side_results(
    ctx: &ViewContext,
    target: &View,
    empty: &str,
    result: Result<Vec<Arc<Card>>, String>,
) {
    let theme = ctx.tui.theme();
    match result {
        Ok(cards) => {
            if cards.is_empty() {
                target.add(&Text::new(&ctx.tui, empty.to_string()).fg(theme.muted));
            } else {
                let grid = grid_in_pane(ctx, target, &cards, 2, None);
                if let Some(grid) = &grid {
                    grid.lock_columns();
                }
                *ctx.ui.slots.active_grid.borrow_mut() = grid;
                ctx.ui.restore_grid_position(ctx.page.screen);
            }
        }
        Err(error) => {
            target.add(&Text::new(&ctx.tui, format!("加载失败：{error}")).fg(theme.error));
        }
    }
}

/// Build a card grid inside \`target\` and make its double click open the video.
pub(crate) fn grid_in_pane(
    ctx: &ViewContext,
    target: &View,
    cards: &[Arc<Card>],
    columns: usize,
    viewport_width: Option<u32>,
) -> Option<Grid> {
    let grid = Grid::new(
        &ctx.tui,
        &ctx.covers,
        target,
        ctx.tui.theme(),
        ctx.ui.appearance.border(),
        cards,
        columns,
        viewport_width,
        &ctx.ui.hover,
        &ctx.ui.tooltip,
    );
    if let Some(grid) = &grid {
        let action_sender = ctx.action_sender.clone();
        grid.on_open(move |_app, card| {
            let _ = action_sender.send(Action::OpenVideo(Box::new(card)));
        });
    }
    grid
}

pub(crate) fn main_columns(ctx: &ViewContext) -> usize {
    if ctx.settings.sidebar_position.is_horizontal() {
        4
    } else {
        3
    }
}

/// Draw \`cards\` as the page's main grid: the column count and viewport come
/// from the layout, and the result becomes the grid Enter opens from.
pub(crate) fn main_grid(ctx: &ViewContext, target: &View, cards: &[Arc<Card>]) {
    *ctx.ui.slots.active_grid.borrow_mut() = grid_in_pane(
        ctx,
        target,
        cards,
        main_columns(ctx),
        Some(ctx.ui.layout.viewport_width.get()),
    );
}
