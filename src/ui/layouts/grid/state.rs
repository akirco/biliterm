//! The grid's shared selection, hover, and visibility state.

use super::card::GridCard;
use crate::model::Card;
use crate::theme::ThemeExt;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::time::Instant;

/// What a double click on a card runs: open the video it belongs to.
pub(super) type CardOpen = RefCell<Option<Box<dyn Fn(&App, Card)>>>;

/// The state a grid shares with the click handlers on its cards.
///
/// It lives behind an `Rc` and the handlers keep a `Weak`: a handler that
/// owned the grid would own the cards, and the cards own the handler, so the
/// whole grid would never be freed when the page is replaced.
pub(super) struct GridState {
    pub(super) scroll: ScrollBox,
    pub(super) grid: View,
    pub(super) cards: RefCell<Vec<Box<dyn GridCard>>>,
    pub(super) selected: Cell<usize>,
    pub(super) hovered: Cell<Option<usize>>,
    pub(super) columns: Cell<usize>,
    /// The width percentage each card is given, matching the column count.
    pub(super) percent: Cell<f32>,
    /// The height of one row of cards in this grid.
    pub(super) row_height: f32,
    pub(super) theme: Cell<Theme>,
    /// A side pane keeps its own column count when the sidebar moves to the
    /// top: four columns do not fit next to the list it sits beside.
    pub(super) locked: Cell<bool>,
    /// Runs when a card is double clicked.
    pub(super) open: CardOpen,
    /// The last clicked card and when, for double-click detection.
    pub(super) last_click: Cell<Option<LastClick>>,
}

/// A grid's scroll offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScrollOffset {
    pub(super) x: f64,
    pub(super) y: f64,
}

/// A card click remembered for double-click detection.
#[derive(Clone, Copy)]
pub(super) struct LastClick {
    pub(super) index: usize,
    pub(super) at: Instant,
}

/// Where a grid was left: the scroll offset and the selected card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GridPosition {
    pub(super) scroll: ScrollOffset,
    pub(super) selected: usize,
}

impl GridState {
    pub(super) fn repaint_cards(&self) {
        let theme = self.theme.get();
        let selected = self.selected.get();
        let hovered = self.hovered.get();
        for (position, card) in self.cards.borrow().iter().enumerate() {
            card.set_state(position == selected, hovered == Some(position), theme);
        }
    }

    pub(super) fn selected_card(&self) -> Option<Card> {
        self.cards
            .borrow()
            .get(self.selected.get())
            .map(|card| card.card().clone())
    }

    pub(super) fn select(&self, index: usize) {
        let len = self.cards.borrow().len();
        if len == 0 {
            return;
        }
        let index = index.min(len - 1);
        self.selected.set(index);
        self.repaint_cards();
        let view = self
            .cards
            .borrow()
            .get(index)
            .map(|card| card.view().clone());
        if let Some(view) = view {
            self.scroll.scroll_into_view(&view);
        }
        self.sync_visible();
    }

    /// Tell the cards whose row is near the viewport to show their cover, and
    /// let the rest release theirs.
    pub(super) fn sync_visible(&self) {
        let height = f64::from(self.scroll.rect().height);
        if height <= 0.0 {
            return;
        }
        let gap = if self.theme.get().is_filled() {
            1.0
        } else {
            0.0
        };
        let pitch = f64::from(self.row_height) + gap;
        if pitch <= 0.0 {
            return;
        }
        let y = self.scroll.scroll_position().1;
        // Keep a couple of rows above and below decoded so a small scroll does
        // not have to fetch and decode the same covers again.
        let margin = 2.0 * pitch;
        let first_row = ((y - margin) / pitch).floor().max(0.0) as usize;
        let last_row = ((y + height + margin) / pitch).floor().max(0.0) as usize;
        let columns = self.columns.get().max(1);
        let cards = self.cards.borrow();
        let len = cards.len();
        if len == 0 {
            return;
        }
        let first = (first_row * columns).min(len - 1);
        let last = (((last_row + 1) * columns).saturating_sub(1)).min(len - 1);
        for (index, card) in cards.iter().enumerate() {
            card.set_cover_visible(index >= first && index <= last);
        }
    }
}
