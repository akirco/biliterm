//! The card grid: how many cards fit, and the view that arranges them.
//!
//! The geometry at the top is pure, so the fitting rules can be tested without
//! an `App`. The grid below builds the rows from that geometry and owns the
//! selection; the card itself is a component the grid places.

use crate::model::Card;
use crate::model::provider::ContentId;
use crate::model::stream::Stream;
use crate::theme::ThemeExt;
use crate::ui::components::{
    DownloadCard, DownloadItem, RelatedCard, Tooltip, VideoCard, add_notice,
};
use crate::ui::context::Images;
use crate::ui::sizes::{CARD_HEIGHT, DOWNLOAD_CARD_HEIGHT, RELATED_CARD_HEIGHT};
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What a grid cell shows: the main video card, the compact related card, or
/// the download card.
#[derive(Clone, Copy)]
enum CardStyle {
    Video,
    Related,
    Download,
}

/// One entry a grid can build a card from.
struct GridItem {
    card: Arc<Card>,
    stream: Option<Arc<Stream>>,
}

/// What the grid needs from a card: its view, the data behind it, and the
/// state hooks for selection, hover, and restyling.
trait GridCard {
    fn view(&self) -> &View;
    fn card(&self) -> &Card;
    fn set_width(&self, percent: f32);
    fn set_theme(&self, theme: Theme, border: BorderStyle);
    fn set_state(&self, selected: bool, hovered: bool, theme: Theme);
    /// Tell the card whether its cover is on screen, so off-screen covers do
    /// not keep decoded images in memory.
    fn set_cover_visible(&self, visible: bool);
    /// Repaint live progress, for cards that have a running download.
    fn refresh_progress(&self) {}
}

impl GridCard for VideoCard {
    fn view(&self) -> &View {
        &self.view
    }

    fn card(&self) -> &Card {
        self.card.as_ref()
    }

    fn set_width(&self, percent: f32) {
        VideoCard::set_width(self, percent);
    }

    fn set_theme(&self, theme: Theme, border: BorderStyle) {
        VideoCard::set_theme(self, theme, border);
    }

    fn set_state(&self, selected: bool, hovered: bool, theme: Theme) {
        VideoCard::set_state(self, selected, hovered, theme);
    }

    fn set_cover_visible(&self, visible: bool) {
        VideoCard::set_cover_visible(self, visible);
    }
}

impl GridCard for RelatedCard {
    fn view(&self) -> &View {
        &self.view
    }

    fn card(&self) -> &Card {
        self.card.as_ref()
    }

    fn set_width(&self, percent: f32) {
        RelatedCard::set_width(self, percent);
    }

    fn set_theme(&self, theme: Theme, border: BorderStyle) {
        RelatedCard::set_theme(self, theme, border);
    }

    fn set_state(&self, selected: bool, hovered: bool, theme: Theme) {
        RelatedCard::set_state(self, selected, hovered, theme);
    }

    fn set_cover_visible(&self, visible: bool) {
        RelatedCard::set_cover_visible(self, visible);
    }
}

impl GridCard for DownloadCard {
    fn view(&self) -> &View {
        &self.view
    }

    fn card(&self) -> &Card {
        self.card.as_ref()
    }

    fn set_width(&self, percent: f32) {
        DownloadCard::set_width(self, percent);
    }

    fn set_theme(&self, theme: Theme, border: BorderStyle) {
        DownloadCard::set_theme(self, theme, border);
    }

    fn set_state(&self, selected: bool, hovered: bool, theme: Theme) {
        DownloadCard::set_state(self, selected, hovered, theme);
    }

    fn set_cover_visible(&self, visible: bool) {
        DownloadCard::set_cover_visible(self, visible);
    }

    fn refresh_progress(&self) {
        DownloadCard::refresh(self);
    }
}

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
    cards: RefCell<Vec<Box<dyn GridCard>>>,
    selected: Cell<usize>,
    hovered: Cell<Option<usize>>,
    columns: Cell<usize>,
    /// The width percentage each card is given, matching the column count.
    percent: Cell<f32>,
    /// The height of one row of cards in this grid.
    row_height: f32,
    theme: Cell<Theme>,
    /// A side pane keeps its own column count when the sidebar moves to the
    /// top: four columns do not fit next to the list it sits beside.
    locked: Cell<bool>,
    /// Runs when a card is double clicked.
    open: CardOpen,
    /// The last clicked card and when, for double-click detection.
    last_click: Cell<Option<(usize, Instant)>>,
}

/// Where a grid was left: the scroll offset and the selected card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GridPosition {
    scroll: (f64, f64),
    selected: usize,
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

impl GridInner {
    fn apply(&self) {
        let theme = self.theme.get();
        let selected = self.selected.get();
        let hovered = self.hovered.get();
        for (position, card) in self.cards.borrow().iter().enumerate() {
            card.set_state(position == selected, hovered == Some(position), theme);
        }
    }

    fn selected_card(&self) -> Option<Card> {
        self.cards
            .borrow()
            .get(self.selected.get())
            .map(|card| card.card().clone())
    }

    fn select(&self, index: usize) {
        let len = self.cards.borrow().len();
        if len == 0 {
            return;
        }
        let index = index.min(len - 1);
        self.selected.set(index);
        self.apply();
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
    fn sync_visible(&self) {
        let height = f64::from(self.scroll.rect().height);
        if height <= 0.0 {
            return;
        }
        let gap = if self.theme.get().filled() { 1.0 } else { 0.0 };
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
