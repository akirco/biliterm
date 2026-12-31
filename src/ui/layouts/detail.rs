//! The video detail page: the top row with the cover and the right column,
//! inside the scroll area below the top bar.
//!
//! The layout builds every region and its containers; the page and the section
//! builders only put their components and content into the slots.

use crate::theme::ThemeExt;
use crate::ui::sizes::DETAIL_SIDE_PERCENT;
use crate::ui::style::{panel, stack_gap};
use opentui::prelude::*;

/// The regions of the detail page, already nested. The layout puts the top bar
/// at the top of `outer`; the page fills `cover_box` with the player or the
/// cover and hands the side slots to the tabs.
pub(crate) struct DetailFrame {
    pub outer: View,
    pub cover_box: View,
    pub side: DetailSide,
}

/// The inside of the right column: the tab bar, the two panes, and the box the
/// comment input sits in.
pub(crate) struct DetailSide {
    pub tab_bar: View,
    pub info_box: View,
    pub info_col: View,
    pub info_scroll: ScrollBox,
    pub comments_panel: View,
    pub comments_scroll: ScrollBox,
    pub related_panel: View,
    pub comment_box: View,
    pub comment_slot: View,
}

pub(crate) fn build(app: &App, theme: Theme, top: &View, border: BorderStyle) -> DetailFrame {
    let outer = View::new(app).column().gap(stack_gap(theme)).grow(1.0);
    outer.add(top);
    // Everything below the top row lives in one scroll area: the cover first,
    // then the info box and the comments.
    let content = View::new(app).column().gap(stack_gap(theme)).grow(1.0);
    // The top row is as tall as the visible area, so the cover or the player
    // gets the whole first screen.
    let top_row = View::new(app).row().gap(1).grow(1.0);
    let cover_box = panel(app, theme, border)
        .grow(1.0)
        .padding(1)
        .gap(1)
        .column();
    let side = View::new(app)
        .column()
        .gap(stack_gap(theme))
        .width(Length::percent(DETAIL_SIDE_PERCENT));
    // One bordered box holds the tabs and the pane they switch. No vertical
    // padding, so the tabs sit right under the top border.
    let side_panel = panel(app, theme, border).grow(1.0).padding_x(1).column();

    // A cell of space keeps the tabs off the scrollbar on the right.
    let tab_bar = View::new(app)
        .row()
        .justify(Justify::End)
        .gap(3)
        .padding_edge(Edge::Right, 1);
    if theme.is_filled() {
        // Borderless mode: no border to separate the tabs from the top, so
        // they get a row of space above them like the cover box has.
        tab_bar.padding_edge(Edge::Top, 1);
    }

    // Info pane: the text scrolls, so it never pushes the tabs away.
    let info_box = View::new(app).grow(1.0).column();
    let info_col = View::new(app).column().gap(0);
    let info_scroll = scroll(app);
    info_scroll.add(&info_col);
    info_box.add(&info_scroll);

    // Comments pane: the sort tabs sit in its top left corner.
    let comments_panel = View::new(app).grow(1.0).column();
    let comments_scroll = scroll(app);

    // Related pane: a single-column card grid, which brings its own scroll.
    let related_panel = View::new(app).grow(1.0).column();

    let (comment_box, comment_slot) = crate::ui::style::input_box(app, theme, None, border);

    side_panel.add(&tab_bar);
    side_panel.add(&info_box);
    side_panel.add(&comments_panel);
    side_panel.add(&related_panel);
    side_panel.add(&comment_box);

    top_row.add(&cover_box).add(&side);
    content.add(&top_row);
    outer.add(&content);
    side.add(&side_panel);
    DetailFrame {
        outer,
        cover_box,
        side: DetailSide {
            tab_bar,
            info_box,
            info_col,
            info_scroll,
            comments_panel,
            comments_scroll,
            related_panel,
            comment_box,
            comment_slot,
        },
    }
}

/// A pane's scroll area: it takes the space left over and never grows past it.
fn scroll(app: &App) -> ScrollBox {
    ScrollBox::new(app)
        .grow(1.0)
        .basis(Length::Percent(0.0))
        .min_height(0)
        .scrollbars(true)
}
