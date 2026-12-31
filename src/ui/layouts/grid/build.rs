//! Building a grid's rows and cards.

use super::card::{CardStyle, GridCard, GridItem};
use super::geometry::{card_percent, fit_columns, grid_width, title_cells};
use super::state::GridState;
use super::state::LastClick;
use super::{Grid, is_double_click, row};
use crate::model::Card;
use crate::theme::ThemeExt;
use crate::ui::components::{
    DownloadCard, DownloadItem, RelatedCard, Tooltip, VideoCard, add_notice,
};
use crate::ui::context::CoverService;
use crate::ui::sizes::{CARD_HEIGHT, DOWNLOAD_CARD_HEIGHT, RELATED_CARD_HEIGHT};
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Instant;

impl Grid {
    /// Build a grid in `parent` from `cards`, or a notice when there are none.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        app: &App,
        covers: &CoverService,
        parent: &View,
        theme: Theme,
        border: BorderStyle,
        cards: &[Arc<Card>],
        wanted_columns: usize,
        viewport_width: Option<u32>,
        hover: &Rc<RefCell<Vec<View>>>,
        tooltip: &Tooltip,
    ) -> Option<Self> {
        let width = grid_width(parent.rect().width, viewport_width);
        let fitted = fit_columns(wanted_columns, width);
        let items: Vec<GridItem> = cards
            .iter()
            .map(|card| GridItem {
                card: card.clone(),
                stream: None,
            })
            .collect();
        Self::build(
            app,
            covers,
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
        covers: &CoverService,
        parent: &View,
        theme: Theme,
        border: BorderStyle,
        cards: &[Arc<Card>],
        viewport_width: Option<u32>,
        hover: &Rc<RefCell<Vec<View>>>,
        tooltip: &Tooltip,
    ) -> Option<Self> {
        let width = grid_width(parent.rect().width, viewport_width);
        let items: Vec<GridItem> = cards
            .iter()
            .map(|card| GridItem {
                card: card.clone(),
                stream: None,
            })
            .collect();
        Self::build(
            app,
            covers,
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
        covers: &CoverService,
        parent: &View,
        theme: Theme,
        border: BorderStyle,
        items: &[DownloadItem],
        viewport_width: Option<u32>,
        hover: &Rc<RefCell<Vec<View>>>,
        tooltip: &Tooltip,
    ) -> Option<Self> {
        let width = grid_width(parent.rect().width, viewport_width);
        let items: Vec<GridItem> = items
            .iter()
            .map(|item| GridItem {
                card: item.card.clone(),
                stream: item.stream.clone(),
            })
            .collect();
        Self::build(
            app,
            covers,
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
        covers: &CoverService,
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
        grid.gap(if !theme.is_filled() { 0 } else { 1 });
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
                    covers,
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
                    covers,
                    theme,
                    border,
                    item.card.clone(),
                    tooltip,
                )),
                CardStyle::Download => Box::new(DownloadCard::new(
                    app,
                    covers,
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
            inner: Rc::new(GridState {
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
            let weak: Weak<GridState> = Rc::downgrade(&grid.inner);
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
                inner.last_click.set(Some(LastClick { index, at: now }));
                inner.select(index);
                if double
                    && let Some(card) = inner.selected_card()
                    && let Some(open) = inner.open.borrow().as_ref()
                {
                    open(cx.app(), card);
                }
            });
            let weak: Weak<GridState> = Rc::downgrade(&grid.inner);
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
                inner.repaint_cards();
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
