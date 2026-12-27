//! The card grid: how many cards fit, and the view that arranges them.
//!
//! The geometry at the top is pure, so the fitting rules can be tested without
//! an `App`. The grid below builds the rows from that geometry and owns the
//! selection; the card itself is a component the grid places.

use crate::model::Card;
use crate::theme::ThemeExt;
use crate::ui::components::{VideoCard, add_notice};
use crate::ui::context::Images;
use crate::ui::sizes::CARD_HEIGHT;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Sidebar, content border, and padding around the card area.
const CHROME_WIDTH: f32 = 18.0;
/// Width to assume before the first layout pass has measured anything.
const GUESSED_WIDTH: f32 = 72.0;

/// The space the grid has to work with.
///
/// `viewport_width` is the terminal width when the page knows it; otherwise the
/// root and parent widths decide, clamped to the parent when it is measured.
fn grid_width(parent_width: f32, root_width: f32, viewport_width: Option<u32>) -> f32 {
    if let Some(width) = viewport_width.filter(|width| *width > 0) {
        return (width as f32 - CHROME_WIDTH).max(0.0);
    }
    if root_width > 0.0 {
        let clamped = if parent_width > 0.0 {
            parent_width.min(root_width - CHROME_WIDTH)
        } else {
            root_width - CHROME_WIDTH
        };
        return clamped.max(0.0);
    }
    if parent_width > 0.0 {
        parent_width
    } else {
        GUESSED_WIDTH
    }
}

/// How wide one card is, as a percentage of its row.
fn card_percent(columns: usize) -> f32 {
    match columns {
        1 => 96.0,
        2 => 47.0,
        3 => 31.0,
        _ => 23.0,
    }
}

/// Fit the requested column count to the available width.
///
/// A side pane asks for 2 and never grows to 3; the main grid asks for 4 and
/// never shrinks below 4.
fn columns(wanted: usize, width: f32) -> usize {
    if wanted >= 4 {
        4
    } else if wanted >= 3 {
        if width >= 72.0 {
            3
        } else if width >= 44.0 {
            2
        } else {
            1
        }
    } else if width >= 44.0 {
        2
    } else {
        1
    }
}

/// How many cells a card title may use before the stats crowd it out.
fn title_cells(width: f32, columns: usize) -> usize {
    let card_cells = (width * card_percent(columns) / 100.0).floor().max(8.0) as usize;
    card_cells.saturating_sub(5)
}

/// How soon a second click on the same card counts as a double click. Matches
/// the window OpenTUI uses for its own click-repeat detection.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// What a double click on a card runs: open the video it belongs to.
type CardOpen = RefCell<Option<Box<dyn Fn(&App, Card)>>>;

/// The state a grid shares with the click handlers on its cards.
///
/// It lives behind an `Rc` and the handlers keep a `Weak`: a handler that
/// owned the grid would own the cards, and the cards own the handler, so the
/// whole grid would never be freed when the page is replaced.
struct GridInner {
    scroll: ScrollBox,
    grid: View,
    cards: Vec<VideoCard>,
    selected: Cell<usize>,
    hovered: Cell<Option<usize>>,
    columns: Cell<usize>,
    theme: Cell<Theme>,
    /// A side pane keeps its own column count when the sidebar moves to the
    /// top: four columns do not fit next to the list it sits beside.
    locked: Cell<bool>,
    /// Runs when a card is double clicked.
    open: CardOpen,
    /// The last clicked card and when, for double-click detection.
    last_click: Cell<Option<(usize, Instant)>>,
}

#[derive(Clone)]
pub struct Grid {
    inner: Rc<GridInner>,
}

impl Grid {
    pub fn set_theme(&self, theme: Theme, border: BorderStyle) {
        let inner = &self.inner;
        inner.theme.set(theme);
        inner.grid.gap(if !theme.filled() { 0 } else { 1 });
        for card in &inner.cards {
            card.set_theme(theme, border);
        }
        inner.apply();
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
        inner.grid.clear();
        let theme = inner.theme.get();
        inner.grid.gap(if !theme.filled() { 0 } else { 1 });
        for chunk in inner.cards.chunks(columns) {
            let row = row(app);
            for card in chunk {
                card.set_width(percent);
                row.add(&card.view);
            }
            inner.grid.add(&row);
        }
        inner.apply();
        if let Some(card) = inner.cards.get(inner.selected.get()) {
            inner.scroll.scroll_into_view(&card.view);
        }
    }

    /// Every card in the grid, in order: the external player queues them.
    pub fn cards(&self) -> impl Iterator<Item = &Card> + '_ {
        self.inner.cards.iter().map(|card| card.card.as_ref())
    }

    pub fn selected_card(&self) -> Option<&Card> {
        self.inner.selected_card()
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
            .min(self.inner.cards.len().saturating_sub(1));
        self.select(index);
    }

    pub fn move_left(&self) {
        let index = self.inner.selected.get().saturating_sub(1);
        self.select(index);
    }

    pub fn move_right(&self) {
        let index = (self.inner.selected.get() + 1).min(self.inner.cards.len().saturating_sub(1));
        self.select(index);
    }
}

impl GridInner {
    fn apply(&self) {
        let theme = self.theme.get();
        let selected = self.selected.get();
        let hovered = self.hovered.get();
        for (position, card) in self.cards.iter().enumerate() {
            card.set_state(position == selected, hovered == Some(position), theme);
        }
    }

    fn selected_card(&self) -> Option<&Card> {
        self.cards
            .get(self.selected.get())
            .map(|card| card.card.as_ref())
    }

    fn select(&self, index: usize) {
        if self.cards.is_empty() {
            return;
        }
        let index = index.min(self.cards.len() - 1);
        self.selected.set(index);
        self.apply();
        if let Some(card) = self.cards.get(index) {
            self.scroll.scroll_into_view(&card.view);
        }
    }
}

/// One row of the grid. It is not allowed to shrink: the scroll box should
/// scroll the full cards instead of compressing them to the viewport height.
fn row(app: &App) -> View {
    View::new(app)
        .row()
        .gap(1)
        .height(CARD_HEIGHT)
        .shrink(0.0)
        .justify(Justify::Center)
}

/// Whether a click on `index` at `now` completes a double click: the same card
/// clicked twice inside [`DOUBLE_CLICK`]. Clicking a different card in between
/// starts over, so selecting around the grid never opens anything.
fn is_double_click(last: Option<(usize, Instant)>, index: usize, now: Instant) -> bool {
    last.is_some_and(|(previous, at)| previous == index && now.duration_since(at) < DOUBLE_CLICK)
}

impl Grid {
    /// Build a grid in `parent` from `cards`, or a notice when there are none.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        app: &App,
        images: &Images,
        parent: &View,
        theme: Theme,
        border: BorderStyle,
        cards: &[Arc<Card>],
        wanted_columns: usize,
        viewport_width: Option<u32>,
        hover: &Rc<RefCell<Vec<View>>>,
    ) -> Option<Self> {
        // A card with no id has no page to open. Drop it before laying the
        // grid out, so it can neither be selected nor occupy the first slot
        // where Enter, Space, and double click would silently ignore it.
        if !cards.iter().any(|card| !card.id.display().is_empty()) {
            add_notice(app, parent, theme, "暂无内容");
            return None;
        }
        let width = grid_width(parent.rect().width, app.root().rect().width, viewport_width);
        let fitted = columns(wanted_columns, width);
        let percent = card_percent(fitted);
        let title_budget = title_cells(width, fitted);
        let scroll = ScrollBox::new(app)
            .grow(1.0)
            .axes(false, true)
            .scrollbars(true);
        let grid = View::new(app).column();
        grid.gap(if !theme.filled() { 0 } else { 1 });
        let mut built = Vec::with_capacity(cards.len());
        let mut rows = Vec::new();
        for (index, card) in cards
            .iter()
            .filter(|card| !card.id.display().is_empty())
            .enumerate()
        {
            if index % fitted == 0 {
                rows.push(row(app));
            }
            let row = rows.last().expect("a row was just created");
            let card = VideoCard::new(
                app,
                images,
                theme,
                border,
                card.clone(),
                percent,
                title_budget,
                hover,
            );
            row.add(&card.view);
            built.push(card);
        }
        for row in &rows {
            grid.add(row);
        }
        scroll.add(&grid);
        parent.add(&scroll);

        let grid = Grid {
            inner: Rc::new(GridInner {
                scroll,
                grid,
                cards: built,
                selected: Cell::new(0),
                hovered: Cell::new(None),
                columns: Cell::new(fitted),
                theme: Cell::new(theme),
                locked: Cell::new(false),
                open: RefCell::new(None),
                last_click: Cell::new(None),
            }),
        };
        for (index, card) in grid.inner.cards.iter().enumerate() {
            let weak: Weak<GridInner> = Rc::downgrade(&grid.inner);
            card.view.on_click(move |cx, _event| {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let now = Instant::now();
                let double = is_double_click(inner.last_click.get(), index, now);
                inner.last_click.set(Some((index, now)));
                inner.select(index);
                if double
                    && let Some(card) = inner.selected_card()
                    && let Some(open) = inner.open.borrow().as_ref()
                {
                    open(cx.app(), card.clone());
                }
            });
            let weak: Weak<GridInner> = Rc::downgrade(&grid.inner);
            card.view.on_hover(move |_cx, entered| {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                if entered {
                    inner.hovered.set(Some(index));
                } else if inner.hovered.get() == Some(index) {
                    inner.hovered.set(None);
                }
                inner.apply();
            });
        }
        grid.inner.select(0);
        Some(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_columns_always_stay_four() {
        assert_eq!(columns(4, 20.0), 4);
        assert_eq!(columns(5, 10.0), 4);
    }

    #[test]
    fn a_wide_grid_uses_three_columns_only_when_it_fits() {
        assert_eq!(columns(3, 80.0), 3);
        assert_eq!(columns(3, 60.0), 2);
        assert_eq!(columns(3, 30.0), 1);
    }

    #[test]
    fn a_side_pane_caps_at_two() {
        assert_eq!(columns(2, 90.0), 2);
        assert_eq!(columns(2, 30.0), 1);
        assert_eq!(columns(1, 90.0), 2);
    }

    #[test]
    fn the_viewport_wins_when_it_is_known() {
        assert_eq!(grid_width(500.0, 500.0, Some(120)), 102.0);
        // A zero viewport is ignored: the root is used instead.
        assert_eq!(grid_width(0.0, 120.0, Some(0)), 102.0);
    }

    #[test]
    fn the_grid_is_clamped_to_its_parent() {
        assert_eq!(grid_width(40.0, 120.0, None), 40.0);
        assert_eq!(grid_width(400.0, 120.0, None), 102.0);
    }

    #[test]
    fn an_unmeasured_layout_falls_back_to_a_guess() {
        assert_eq!(grid_width(0.0, 0.0, None), GUESSED_WIDTH);
        assert_eq!(grid_width(50.0, 0.0, None), 50.0);
    }

    #[test]
    fn wider_column_counts_get_narrower_cards() {
        assert!(card_percent(1) > card_percent(4));
        assert_eq!(title_cells(100.0, 1), (96 - 5) as usize);
    }

    #[test]
    fn double_click_needs_the_same_card_twice_in_a_row() {
        let now = Instant::now();
        let soon = now + Duration::from_millis(200);

        assert!(
            !is_double_click(None, 0, now),
            "a first click is not a double"
        );
        assert!(is_double_click(Some((0, now)), 0, soon));
        assert!(
            !is_double_click(Some((0, now)), 1, soon),
            "clicking another card starts over"
        );
        assert!(
            !is_double_click(Some((0, now)), 0, now + DOUBLE_CLICK),
            "too slow to be a double click"
        );
    }
}
