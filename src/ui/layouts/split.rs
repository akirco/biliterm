//! The layouts of the list pages: a two-column split, and the results column.

use crate::ui::context::ViewContext;
use crate::ui::sizes::SUB_LIST_WIDTH;
use crate::ui::style::titled_panel;
use opentui::prelude::*;

/// The two columns of a split page: the side list and the content pane.
#[derive(Clone)]
pub(crate) struct SplitPanels {
    pub left: View,
    pub right: View,
}

/// The two-column page skeleton: a fixed-width side list on the left and the
/// content pane on the right, both already added to the page. The pages that
/// split this way only fill the two views they get back.
pub(crate) fn split_page(ctx: &ViewContext, left_title: &str, right_title: &str) -> (View, View) {
    let theme = ctx.tui.theme();
    let body = View::new(&ctx.tui).row().gap(1).grow(1.0);
    let border = ctx.ui.appearance.border();
    let left = titled_panel(&ctx.tui, theme, left_title, border).width(SUB_LIST_WIDTH);
    let right = titled_panel(&ctx.tui, theme, right_title, border).grow(1.0);
    body.add(&left).add(&right);
    ctx.ui.layout.content.add(&body);
    // The two frames are kept so a style switch can reframe them where they
    // are; a redraw would refetch the pane and lose the selected row.
    *ctx.ui.slots.split_panels.borrow_mut() = Some(SplitPanels {
        left: left.clone(),
        right: right.clone(),
    });
    (left, right)
}

/// The growing column a page's card grid lands in, already added to the page.
pub(crate) fn results_view(ctx: &ViewContext) -> View {
    let view = View::new(&ctx.tui).grow(1.0).column();
    ctx.ui.layout.content.add(&view);
    view
}
