//! The card grid: how many cards fit, and the view that arranges them.
//!
//! Geometry and card behaviour live in submodules; this file owns the grid's
//! public operations, selection movement, and construction.

pub mod build;
pub mod card;
pub mod geometry;
pub mod state;
pub mod test_support;

use crate::components::add_notice;
use biliterm_core::model::Card;
use biliterm_core::model::Step;
use biliterm_core::model::source::ContentId;
use biliterm_theme::ThemeExt;
use geometry::card_percent;
use opentui::prelude::*;
use state::{GridState, LastClick, ScrollOffset};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub use state::GridPosition;

#[derive(Clone)]
pub struct Grid {
    inner: Rc<GridState>,
}

impl Grid {
    pub fn set_theme(&self, theme: Theme, border: BorderStyle) {
        let inner = &self.inner;
        inner.theme.set(theme);
        inner.grid.gap(if !theme.is_filled() { 0 } else { 1 });
        for card in inner.cards.borrow().iter() {
            card.set_theme(theme, border);
        }
        inner.repaint_cards();
    }

    /// Open a card on double click. The page passes the handler, because only
    /// it knows what "opening" a card means.
    pub fn on_open(&self, handler: impl Fn(&App, Card) + 'static) {
        *self.inner.open.borrow_mut() = Some(Box::new(handler));
    }

    /// Keep this grid's column count fixed when the sidebar layout changes.
    pub fn lock_columns(&self) {
        self.inner.locked.set(true);
    }

    pub fn set_columns(&self, app: &App, columns: usize) {
        let inner = &self.inner;
        if inner.columns.get() == columns || inner.locked.get() {
            return;
        }
        inner.columns.set(columns);
        let percent = card_percent(columns);
        inner.percent.set(percent);
        inner.grid.clear();
        let theme = inner.theme.get();
        inner.grid.gap(if !theme.is_filled() { 0 } else { 1 });
        for chunk in inner.cards.borrow().chunks(columns) {
            let row = row(app, inner.row_height);
            for card in chunk {
                card.set_width(percent);
                row.add(card.view());
            }
            inner.grid.add(&row);
        }
        inner.repaint_cards();
        inner.sync_visible();
        let view = inner
            .cards
            .borrow()
            .get(inner.selected.get())
            .map(|card| card.view().clone());
        if let Some(view) = view {
            inner.scroll.scroll_into_view(&view);
        }
    }

    /// Every card in the grid, in order: the external player queues them.
    pub fn cards(&self) -> Vec<Card> {
        self.inner
            .cards
            .borrow()
            .iter()
            .map(|card| card.card().clone())
            .collect()
    }

    pub fn selected_card(&self) -> Option<Card> {
        self.inner.selected_card()
    }

    /// Repaint any live progress bars in this grid.
    pub fn refresh_progress(&self) {
        for card in self.inner.cards.borrow().iter() {
            card.refresh_progress();
        }
    }

    /// Where this grid is scrolled and which card is selected.
    pub fn position(&self) -> GridPosition {
        let (x, y) = self.inner.scroll.scroll_position();
        GridPosition {
            scroll: ScrollOffset { x, y },
            selected: self.inner.selected.get(),
        }
    }

    /// Put the selection and the viewport back where `position` left them.
    pub fn restore_position(&self, position: GridPosition) {
        let len = self.inner.cards.borrow().len();
        if len == 0 {
            return;
        }
        self.inner.selected.set(position.selected.min(len - 1));
        self.inner.repaint_cards();
        self.inner
            .scroll
            .scroll_to(position.scroll.x, position.scroll.y);
        self.inner.sync_visible();
    }

    /// Remove one card from the grid in place, keeping the selection on a
    /// remaining card. When the last card goes, `empty` is shown instead.
    pub fn remove_card(&self, app: &App, id: &ContentId, empty: &str) -> bool {
        let inner = &self.inner;
        let Some(pos) = inner
            .cards
            .borrow()
            .iter()
            .position(|card| card.card().id == *id)
        else {
            return false;
        };
        let selected = inner.selected.get();
        let scroll = inner.scroll.scroll_position();
        inner.cards.borrow_mut().remove(pos);
        inner.hovered.set(None);
        inner.last_click.set(None);
        let theme = inner.theme.get();
        inner.grid.clear();
        inner.grid.gap(if !theme.is_filled() { 0 } else { 1 });
        let columns = inner.columns.get();
        let percent = inner.percent.get();
        for chunk in inner.cards.borrow().chunks(columns) {
            let row = row(app, inner.row_height);
            for card in chunk {
                card.set_width(percent);
                row.add(card.view());
            }
            inner.grid.add(&row);
        }
        let len = inner.cards.borrow().len();
        if len == 0 {
            add_notice(app, &inner.grid, theme, empty);
            inner.selected.set(0);
            inner.repaint_cards();
            return true;
        }
        let selected = if pos < selected && selected > 0 {
            selected - 1
        } else {
            selected
        };
        let selected = selected.min(len - 1);
        inner.selected.set(selected);
        inner.repaint_cards();
        // Keep the viewport where it was instead of jumping back to the top.
        inner.scroll.scroll_to(scroll.0, scroll.1);
        inner.sync_visible();
        true
    }

    pub fn select(&self, index: usize) {
        self.inner.select(index);
    }

    pub fn move_up(&self) {
        let index = self
            .inner
            .selected
            .get()
            .saturating_sub(self.inner.columns.get());
        self.select(index);
    }

    pub fn move_down(&self) {
        let index = (self.inner.selected.get() + self.inner.columns.get())
            .min(self.inner.cards.borrow().len().saturating_sub(1));
        self.select(index);
    }

    pub fn move_left(&self) {
        let index = self.inner.selected.get().saturating_sub(1);
        self.select(index);
    }

    pub fn move_right(&self) {
        let index =
            (self.inner.selected.get() + 1).min(self.inner.cards.borrow().len().saturating_sub(1));
        self.select(index);
    }

    /// Jump to the first card at the top of the viewport.
    pub fn scroll_top(&self) {
        self.select(0);
    }

    /// Jump to the last card at the bottom of the viewport.
    pub fn scroll_bottom(&self) {
        let len = self.inner.cards.borrow().len();
        if len == 0 {
            return;
        }
        self.select(len - 1);
    }

    /// Move the selection and the viewport by one page: as many rows as fit
    /// on screen, for PageUp/PageDown style scrolling.
    pub fn page(&self, step: Step) {
        let inner = &self.inner;
        let len = inner.cards.borrow().len();
        if len == 0 {
            return;
        }
        let height = f64::from(inner.scroll.rect().height);
        let gap = if inner.theme.get().is_filled() {
            1.0
        } else {
            0.0
        };
        let pitch = f64::from(inner.row_height) + gap;
        if height <= 0.0 || pitch <= 0.0 {
            return;
        }
        let columns = inner.columns.get().max(1);
        let rows = (height / pitch).floor().max(1.0) as usize;
        let selected = inner.selected.get();
        let row = selected / columns;
        let next_row = match step {
            Step::Forward => row.saturating_add(rows).min((len - 1) / columns),
            Step::Back => row.saturating_sub(rows),
        };
        let index = (next_row * columns).min(len - 1);
        inner.selected.set(index);
        inner.repaint_cards();
        // Put the selected row where the first row sat on entry, so the page
        // starts on a card boundary instead of a half-visible row.
        inner.scroll.scroll_to(0.0, next_row as f64 * pitch);
        inner.sync_visible();
    }
}

/// How soon a second click on the same card counts as a double click. Matches
/// the window OpenTUI uses for its own click-repeat detection.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// One row of the grid. It is not allowed to shrink: the scroll box should
/// scroll the full cards instead of compressing them to the viewport height.
fn row(app: &App, height: f32) -> View {
    View::new(app)
        .row()
        .gap(1)
        .height(height)
        .shrink(0.0)
        .justify(Justify::Center)
}

/// Whether a click on `index` at `now` completes a double click: the same card
/// clicked twice inside [`DOUBLE_CLICK`]. Clicking a different card in between
/// starts over, so selecting around the grid never opens anything.
fn is_double_click(last: Option<LastClick>, index: usize, now: Instant) -> bool {
    last.is_some_and(|last| last.index == index && now.duration_since(last.at) < DOUBLE_CLICK)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::components::Tooltip;
    use crate::context::CoverService;
    use std::cell::RefCell;
    use std::sync::Arc;

    #[test]
    fn only_cards_near_the_viewport_load_their_covers() {
        let app = opentui::testing::TestApp::new(80, 24);
        let theme = biliterm_theme::palettes()[1]
            .theme(biliterm_core::model::preferences::StyleMode::Filled);
        app.app().set_theme(theme);
        let requested = Rc::new(RefCell::new(Vec::new()));
        let seen = requested.clone();
        let covers = CoverService::new(move |url, _done| seen.borrow_mut().push(url));
        let hover = Rc::new(RefCell::new(Vec::new()));
        let tooltip = Tooltip::new(&app, theme, BorderStyle::Single);
        let cards: Vec<Arc<Card>> = (0..100)
            .map(|index| {
                Arc::new(Card {
                    id: ContentId::bilibili(format!("BV{index}"), 1),
                    author_id: biliterm_core::model::source::AuthorId::bilibili(2),
                    title: format!("视频 {index}"),
                    author: "作者".to_string(),
                    cover: format!("cover-{index}"),
                    play: Some(1),
                    duration: 60,
                })
            })
            .collect();
        let parent = View::new(&app).size(40, 20);
        app.root().add(&parent);
        let grid = Grid::new(
            &app,
            &covers,
            &parent,
            theme,
            BorderStyle::Single,
            &cards,
            1,
            Some(40),
            &hover,
            &tooltip,
        )
        .expect("grid");
        assert!(
            requested.borrow().is_empty(),
            "covers must not load before the grid is laid out"
        );
        app.render();
        let loaded = requested.borrow().len();
        assert!(
            loaded > 0 && loaded < cards.len(),
            "only the cards near the viewport should load covers, got {loaded}"
        );
        grid.scroll_to_for_test(0.0, 500.0);
        app.render();
        assert!(
            requested.borrow().len() > loaded,
            "scrolling should load the covers that came into view"
        );
        assert!(
            requested.borrow().len() < cards.len(),
            "the whole list must not be loaded while scrolling"
        );
    }

    #[test]
    fn double_click_needs_the_same_card_twice_in_a_row() {
        let now = Instant::now();
        let soon = now + Duration::from_millis(200);

        assert!(
            !is_double_click(None, 0, now),
            "a first click is not a double"
        );
        assert!(is_double_click(
            Some(LastClick { index: 0, at: now }),
            0,
            soon
        ));
        assert!(
            !is_double_click(Some(LastClick { index: 0, at: now }), 1, soon),
            "clicking another card starts over"
        );
        assert!(
            !is_double_click(Some(LastClick { index: 0, at: now }), 0, now + DOUBLE_CLICK),
            "too slow to be a double click"
        );
    }
}
