//! The card grid: how many cards fit, and the view that arranges them.
//!
//! Geometry and card behaviour live in submodules; this file owns the grid's
//! public operations, selection movement, and construction.

mod card;
mod geometry;
mod state;

use crate::model::Card;
use crate::model::provider::ContentId;
use crate::theme::ThemeExt;
use crate::ui::components::{DownloadCard, DownloadItem, RelatedCard, VideoCard};
use crate::ui::components::{Tooltip, add_notice};
use crate::ui::context::Images;
use crate::ui::sizes::{CARD_HEIGHT, DOWNLOAD_CARD_HEIGHT, RELATED_CARD_HEIGHT};
use card::{CardStyle, GridCard, GridItem};
use geometry::{card_percent, columns, grid_width, title_cells};
use opentui::prelude::*;
use state::GridInner;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) use state::GridPosition;

#[derive(Clone)]
pub struct Grid {
    inner: Rc<GridInner>,
}

impl Grid {
    pub fn set_theme(&self, theme: Theme, border: BorderStyle) {
        let inner = &self.inner;
        inner.theme.set(theme);
        inner.grid.gap(if !theme.filled() { 0 } else { 1 });
        for card in inner.cards.borrow().iter() {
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
        inner.percent.set(percent);
        inner.grid.clear();
        let theme = inner.theme.get();
        inner.grid.gap(if !theme.filled() { 0 } else { 1 });
        for chunk in inner.cards.borrow().chunks(columns) {
            let row = row(app, inner.row_height);
            for card in chunk {
                card.set_width(percent);
                row.add(card.view());
            }
            inner.grid.add(&row);
        }
        inner.apply();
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
    pub(crate) fn refresh_progress(&self) {
        for card in self.inner.cards.borrow().iter() {
            card.refresh_progress();
        }
    }

    /// Where this grid is scrolled and which card is selected.
    pub(crate) fn position(&self) -> GridPosition {
        GridPosition {
            scroll: self.inner.scroll.scroll_position(),
            selected: self.inner.selected.get(),
        }
    }

    /// Put the selection and the viewport back where `position` left them.
    pub(crate) fn restore_position(&self, position: GridPosition) {
        let len = self.inner.cards.borrow().len();
        if len == 0 {
            return;
        }
        self.inner.selected.set(position.selected.min(len - 1));
        self.inner.apply();
        self.inner
            .scroll
            .scroll_to(position.scroll.0, position.scroll.1);
        self.inner.sync_visible();
    }

    #[cfg(test)]
    pub(crate) fn scroll_position(&self) -> (f64, f64) {
        self.inner.scroll.scroll_position()
    }

    #[cfg(test)]
    pub(crate) fn scroll_to_for_test(&self, x: f64, y: f64) {
        self.inner.scroll.scroll_to(x, y);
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
        inner.grid.gap(if !theme.filled() { 0 } else { 1 });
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
            inner.apply();
            return true;
        }
        let selected = if pos < selected && selected > 0 {
            selected - 1
        } else {
            selected
        };
        let selected = selected.min(len - 1);
        inner.selected.set(selected);
        inner.apply();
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
    pub fn page(&self, forward: bool) {
        let inner = &self.inner;
        let len = inner.cards.borrow().len();
        if len == 0 {
            return;
        }
        let height = f64::from(inner.scroll.rect().height);
        let gap = if inner.theme.get().filled() { 1.0 } else { 0.0 };
        let pitch = f64::from(inner.row_height) + gap;
        if height <= 0.0 || pitch <= 0.0 {
            return;
        }
        let columns = inner.columns.get().max(1);
        let rows = (height / pitch).floor().max(1.0) as usize;
        let selected = inner.selected.get();
        let row = selected / columns;
        let next_row = if forward {
            row.saturating_add(rows).min((len - 1) / columns)
        } else {
            row.saturating_sub(rows)
        };
        let index = (next_row * columns).min(len - 1);
        inner.selected.set(index);
        inner.apply();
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
        tooltip: &Tooltip,
    ) -> Option<Self> {
        let width = grid_width(parent.rect().width, app.root().rect().width, viewport_width);
        let fitted = columns(wanted_columns, width);
        let items: Vec<GridItem> = cards
            .iter()
            .map(|card| GridItem {
                card: card.clone(),
                stream: None,
            })
            .collect();
        Self::build(
            app,
            images,
            parent,
            theme,
            border,
            &items,
            fitted,
            width,
            CardStyle::Video,
            hover,
            tooltip,
        )
    }

    /// Build a one-column list of compact cards in `parent`, for a narrow pane
    /// such as the video page's 相关 tab.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn related(
        app: &App,
        images: &Images,
        parent: &View,
        theme: Theme,
        border: BorderStyle,
        cards: &[Arc<Card>],
        viewport_width: Option<u32>,
        hover: &Rc<RefCell<Vec<View>>>,
        tooltip: &Tooltip,
    ) -> Option<Self> {
        let width = grid_width(parent.rect().width, app.root().rect().width, viewport_width);
        let items: Vec<GridItem> = cards
            .iter()
            .map(|card| GridItem {
                card: card.clone(),
                stream: None,
            })
            .collect();
        Self::build(
            app,
            images,
            parent,
            theme,
            border,
            &items,
            1,
            width,
            CardStyle::Related,
            hover,
            tooltip,
        )
    }

    /// Build a one-column list of download cards in `parent`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn downloads(
        app: &App,
        images: &Images,
        parent: &View,
        theme: Theme,
        border: BorderStyle,
        items: &[DownloadItem],
        viewport_width: Option<u32>,
        hover: &Rc<RefCell<Vec<View>>>,
        tooltip: &Tooltip,
    ) -> Option<Self> {
        let width = grid_width(parent.rect().width, app.root().rect().width, viewport_width);
        let items: Vec<GridItem> = items
            .iter()
            .map(|item| GridItem {
                card: item.card.clone(),
                stream: item.stream.clone(),
            })
            .collect();
        Self::build(
            app,
            images,
            parent,
            theme,
            border,
            &items,
            1,
            width,
            CardStyle::Download,
            hover,
            tooltip,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        app: &App,
        images: &Images,
        parent: &View,
        theme: Theme,
        border: BorderStyle,
        items: &[GridItem],
        fitted: usize,
        width: f32,
        style: CardStyle,
        hover: &Rc<RefCell<Vec<View>>>,
        tooltip: &Tooltip,
    ) -> Option<Self> {
        // A card with no id has no page to open. Drop it before laying the
        // grid out, so it can neither be selected nor occupy the first slot
        // where Enter, Space, and double click would silently ignore it.
        if !items.iter().any(|item| !item.card.id.display().is_empty()) {
            add_notice(app, parent, theme, "暂无内容");
            return None;
        }
        let (percent, row_height) = match style {
            CardStyle::Video => (card_percent(fitted), CARD_HEIGHT),
            CardStyle::Related => (100.0, RELATED_CARD_HEIGHT),
            CardStyle::Download => (100.0, DOWNLOAD_CARD_HEIGHT),
        };
        let title_budget = title_cells(width, fitted);
        let scroll = ScrollBox::new(app)
            .grow(1.0)
            .axes(false, true)
            .scrollbars(true);
        let grid = View::new(app).column();
        grid.gap(if !theme.filled() { 0 } else { 1 });
        if matches!(style, CardStyle::Related | CardStyle::Download) {
            // Keep the cards off the scrollbar on the right edge.
            grid.padding_edge(Edge::Right, 1);
        }
        let mut built: Vec<Box<dyn GridCard>> = Vec::with_capacity(items.len());
        let mut rows = Vec::new();
        for (index, item) in items
            .iter()
            .filter(|item| !item.card.id.display().is_empty())
            .enumerate()
        {
            if index % fitted == 0 {
                rows.push(row(app, row_height));
            }
            let row = rows.last().expect("a row was just created");
            let built_card: Box<dyn GridCard> = match style {
                CardStyle::Video => Box::new(VideoCard::new(
                    app,
                    images,
                    theme,
                    border,
                    item.card.clone(),
                    percent,
                    title_budget,
                    hover,
                    tooltip,
                )),
                CardStyle::Related => Box::new(RelatedCard::new(
                    app,
                    images,
                    theme,
                    border,
                    item.card.clone(),
                    tooltip,
                )),
                CardStyle::Download => Box::new(DownloadCard::new(
                    app,
                    images,
                    theme,
                    border,
                    item.card.clone(),
                    item.stream.clone(),
                    width,
                    hover,
                    tooltip,
                )),
            };
            row.add(built_card.view());
            built.push(built_card);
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
                cards: RefCell::new(built),
                selected: Cell::new(0),
                hovered: Cell::new(None),
                columns: Cell::new(fitted),
                percent: Cell::new(percent),
                row_height,
                theme: Cell::new(theme),
                locked: Cell::new(false),
                open: RefCell::new(None),
                last_click: Cell::new(None),
            }),
        };
        for card in grid.inner.cards.borrow().iter() {
            let id = card.card().id.clone();
            let view = card.view().clone();
            let weak: Weak<GridInner> = Rc::downgrade(&grid.inner);
            let click_id = id.clone();
            view.on_click(move |cx, _event| {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let Some(index) = inner
                    .cards
                    .borrow()
                    .iter()
                    .position(|card| card.card().id == click_id)
                else {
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
                    open(cx.app(), card);
                }
            });
            let weak: Weak<GridInner> = Rc::downgrade(&grid.inner);
            view.on_hover(move |_cx, entered| {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                let Some(index) = inner
                    .cards
                    .borrow()
                    .iter()
                    .position(|card| card.card().id == id)
                else {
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
        {
            let weak = Rc::downgrade(&grid.inner);
            grid.inner.scroll.on_scroll(move |_cx, _event| {
                if let Some(inner) = weak.upgrade() {
                    inner.sync_visible();
                }
            });
            let weak = Rc::downgrade(&grid.inner);
            grid.inner.scroll.on_resize(move |_cx, _rect| {
                if let Some(inner) = weak.upgrade() {
                    inner.sync_visible();
                }
            });
        }
        grid.inner.sync_visible();
        Some(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cards_near_the_viewport_load_their_covers() {
        let app = opentui::testing::TestApp::new(80, 24);
        let theme = crate::theme::palettes()[1].theme(crate::settings::StyleMode::Filled);
        app.app().set_theme(theme);
        let requested = Rc::new(RefCell::new(Vec::new()));
        let seen = requested.clone();
        let images = Images::new(move |url, _done| seen.borrow_mut().push(url));
        let hover = Rc::new(RefCell::new(Vec::new()));
        let tooltip = Tooltip::new(&app, theme, BorderStyle::Single);
        let cards: Vec<Arc<Card>> = (0..100)
            .map(|index| {
                Arc::new(Card {
                    id: ContentId::bilibili(format!("BV{index}"), 1),
                    author_id: crate::model::provider::AuthorId::bilibili(2),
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
            &images,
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
