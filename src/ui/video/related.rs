//! The 相关 tab of the video page: related videos as a single-column card
//! list, using the same card as the main pages.

use crate::action::Action;
use crate::model::Card;
use crate::model::interaction::DetailTab;
use crate::ui::components::add_notice;
use crate::ui::context::ViewContext;
use crate::ui::layouts::Grid;
use opentui::prelude::*;
use std::sync::Arc;

/// Fill the related pane with the cards, or a placeholder when there are none
/// yet. The grid is remembered so the 相关 tab can make it the active one, and
/// Enter or a double click opens the selected video.
pub(crate) fn fill_video_related(
    ctx: &ViewContext,
    panel: &View,
    cards: &[Arc<Card>],
    loading: bool,
) {
    let app = &ctx.tui;
    let theme = app.theme();
    panel.clear();
    let grid = if cards.is_empty() {
        add_notice(
            app,
            panel,
            theme,
            if loading {
                "加载中…"
            } else {
                "暂无相关视频"
            },
        );
        None
    } else {
        let grid = Grid::related(
            app,
            &ctx.covers,
            panel,
            theme,
            ctx.ui.appearance.border(),
            cards,
            None,
            &ctx.ui.hover,
            &ctx.ui.tooltip,
        );
        if let Some(grid) = &grid {
            // A sidebar move must not reflow this narrow pane into columns.
            grid.lock_columns();
            let action_sender = ctx.action_sender.clone();
            grid.on_open(move |_app, card| {
                let _ = action_sender.send(Action::OpenVideo(Box::new(card)));
            });
        }
        grid
    };
    let active = if ctx.detail.tab == DetailTab::Related {
        grid.clone()
    } else {
        None
    };
    *ctx.ui.detail.content.related_grid.borrow_mut() = grid;
    if ctx.detail.tab == DetailTab::Related {
        *ctx.ui.slots.active_grid.borrow_mut() = active;
    }
}
