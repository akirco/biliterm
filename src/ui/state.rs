//! The shared UI root state: the layout, mounted lists, video widgets,
//! dialogs, toast, and preferences.
//!
//! Each group lives with the module that owns its widgets; this file keeps the
//! aggregate the pages borrow. The view never calls the controller.

use crate::model::Card;
use crate::model::Step;
use crate::model::page::{Page, Screen};
use crate::ui::SidebarEntry;
use crate::ui::appearance::Appearance;
use crate::ui::components::MiniPlayer;
use crate::ui::components::Tooltip;
use crate::ui::components::toast::Toast;
use crate::ui::dialogs::Dialogs;
use crate::ui::layouts::root::Layout;
use crate::ui::pages::{SavedGrid, ScreenSlots, TrendingList};
use crate::ui::video::DetailSlots;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub(crate) struct Ui {
    pub(super) layout: Layout,
    pub(super) slots: ScreenSlots,
    pub(super) detail: DetailSlots,
    pub(super) dialogs: Dialogs,
    pub(super) toast: Toast,
    pub(super) tooltip: Tooltip,
    pub(super) mini: MiniPlayer,
    pub(super) appearance: Appearance,
    /// The clickable views of the current page. Their hover handlers hold a
    /// `Weak` to this list instead of capturing the view they are registered
    /// on, which would keep a replaced page alive. Cleared on every render.
    pub(super) hover: Rc<RefCell<Vec<View>>>,
    /// The search page's trending list, kept here so Up/Down can move its
    /// highlight from the key handler.
    pub(super) trending: Rc<RefCell<TrendingList>>,
    /// The channel back to the controller.
    pub(super) action_sender: AppProxy,
}

/// The semantic surface the controller and input adapters use to drive the
/// view. Internal view modules still reach the widget groups directly.
impl Ui {
    pub(crate) fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    /// Start drawing a new screen: drop the old screen's widgets, timers, and
    /// click targets, and clear the content pane.
    pub(crate) fn begin_screen(&self, tui: &opentui::prelude::App) {
        self.layout.content.clear();
        self.hover.borrow_mut().clear();
        self.tooltip.hide_all();
        self.trending.borrow_mut().clear();
        self.slots.reset(tui);
    }

    pub(crate) fn toast(&self) -> Toast {
        self.toast.clone()
    }

    pub(crate) fn tooltip(&self) -> Tooltip {
        self.tooltip.clone()
    }

    pub(crate) fn action_sender(&self) -> AppProxy {
        self.action_sender.clone()
    }

    pub(crate) fn hover(&self) -> Rc<RefCell<Vec<View>>> {
        self.hover.clone()
    }

    pub(crate) fn set_sidebar_entries(&self, entries: &[SidebarEntry]) {
        self.layout.sidebar.set_entries(entries);
    }

    pub(crate) fn select_page(&self, page: Page) {
        self.layout.sidebar.select_page(page);
    }

    pub(crate) fn focus_sidebar(&self) {
        self.layout.sidebar.focus();
    }

    /// The sidebar page one step from the selected one, wrapping around.
    pub(crate) fn cycle_sidebar(&self, step: Step) -> Option<Page> {
        let pages = self.layout.sidebar.pages();
        if pages.is_empty() {
            return None;
        }
        let current = self
            .layout
            .sidebar
            .selected()
            .min(pages.len().saturating_sub(1));
        let next = match step {
            Step::Forward => (current + 1) % pages.len(),
            Step::Back if current == 0 => pages.len() - 1,
            Step::Back => current - 1,
        };
        pages.get(next).copied()
    }

    pub(crate) fn set_viewport_width(&self, width: u32) {
        self.layout.viewport_width.set(width);
    }

    pub(crate) fn selected_card(&self) -> Option<Card> {
        self.slots
            .active_grid
            .borrow()
            .as_ref()
            .and_then(|grid| grid.selected_card())
    }

    pub(crate) fn active_cards(&self) -> Vec<Card> {
        self.slots
            .active_grid
            .borrow()
            .as_ref()
            .map(|grid| grid.cards())
            .unwrap_or_default()
    }

    /// Remember where the active grid is scrolled and selected for `screen`,
    /// so closing a video can put the list back the way it was left.
    pub(crate) fn save_grid_position(&self, screen: Screen) {
        let position = self
            .slots
            .active_grid
            .borrow()
            .as_ref()
            .map(crate::ui::layouts::Grid::position);
        if let Some(position) = position {
            *self.slots.saved_grid.borrow_mut() = Some(SavedGrid { screen, position });
        }
    }

    /// Restore a saved grid position when `screen` is drawn again. If the grid
    /// is not there yet (a side pane still loading), the position stays saved
    /// for the later fill.
    pub(crate) fn restore_grid_position(&self, screen: Screen) {
        let mut saved = self.slots.saved_grid.borrow_mut();
        let Some(saved_grid) = *saved else {
            return;
        };
        if saved_grid.screen != screen {
            return;
        }
        let grid = self.slots.active_grid.borrow();
        let Some(grid) = grid.as_ref() else {
            return;
        };
        grid.restore_position(saved_grid.position);
        *saved = None;
    }

    /// Drop a saved grid position when the user navigates to another page.
    pub(crate) fn clear_grid_position(&self) {
        self.slots.saved_grid.borrow_mut().take();
    }

    /// Remove a card from the active grid in place, without reloading the page.
    pub(crate) fn remove_card(
        &self,
        app: &opentui::prelude::App,
        id: &crate::model::source::ContentId,
        empty: &str,
    ) -> bool {
        self.slots
            .active_grid
            .borrow()
            .as_ref()
            .is_some_and(|grid| grid.remove_card(app, id, empty))
    }

    pub(crate) fn move_grid_horizontal(&self, step: Step) -> bool {
        let grid = self.slots.active_grid.borrow();
        let Some(grid) = grid.as_ref() else {
            return false;
        };
        match step {
            Step::Forward => grid.move_right(),
            Step::Back => grid.move_left(),
        }
        true
    }

    pub(crate) fn move_grid_vertical(&self, step: Step) -> bool {
        let grid = self.slots.active_grid.borrow();
        let Some(grid) = grid.as_ref() else {
            return false;
        };
        match step {
            Step::Forward => grid.move_down(),
            Step::Back => grid.move_up(),
        }
        true
    }

    /// Scroll the active grid by one viewport, moving the selection with it.
    pub(crate) fn page_grid(&self, step: Step) -> bool {
        let grid = self.slots.active_grid.borrow();
        let Some(grid) = grid.as_ref() else {
            return false;
        };
        grid.page(step);
        true
    }

    /// Jump the active scrollable container to its top or bottom.
    pub(crate) fn scroll_top(&self) -> bool {
        self.scroll_edge(false)
    }

    pub(crate) fn scroll_bottom(&self) -> bool {
        self.scroll_edge(true)
    }

    fn scroll_edge(&self, bottom: bool) -> bool {
        if let Some(grid) = self.slots.active_grid.borrow().as_ref() {
            if bottom {
                grid.scroll_bottom();
            } else {
                grid.scroll_top();
            }
            return true;
        }
        if let Some(scroll) = self.detail.content.scroll.borrow().clone() {
            if bottom {
                scroll.scroll_to_bottom();
            } else {
                scroll.scroll_to(0.0, 0.0);
            }
            return true;
        }
        if let Some(scroll) = self.slots.notice_scroll.borrow().clone() {
            scroll.perform(if bottom {
                ScrollAction::Bottom
            } else {
                ScrollAction::Top
            });
            return true;
        }
        if let Some(list) = self.slots.secondary.borrow().clone() {
            list.perform(if bottom {
                SelectAction::Last
            } else {
                SelectAction::First
            });
            return true;
        }
        false
    }

    pub(crate) fn move_secondary(&self, step: Step) -> bool {
        let list = self.slots.secondary.borrow().clone();
        if let Some(list) = list {
            let action = match step {
                Step::Forward => opentui::prelude::SelectAction::MoveDown,
                Step::Back => opentui::prelude::SelectAction::MoveUp,
            };
            list.perform(action);
            return true;
        }
        let scroll = self.slots.notice_scroll.borrow().clone();
        if let Some(scroll) = scroll {
            let action = match step {
                Step::Forward => opentui::prelude::ScrollAction::Down,
                Step::Back => opentui::prelude::ScrollAction::Up,
            };
            scroll.perform(action);
            return true;
        }
        false
    }

    pub(crate) fn scroll_detail(&self, step: Step) -> bool {
        let scroll = self.detail.content.scroll.borrow().clone();
        let Some(scroll) = scroll else {
            return false;
        };
        scroll.scroll_by(0.0, f64::from(step.delta()));
        true
    }

    pub(crate) fn search_focused(&self) -> bool {
        self.slots
            .search_input
            .borrow()
            .as_ref()
            .is_some_and(|input| input.is_focused())
    }

    pub(crate) fn comment_focused(&self) -> bool {
        self.detail
            .content
            .comment_input
            .borrow()
            .as_ref()
            .is_some_and(|input| input.is_focused())
    }

    /// Replace the side lists' debounce timer slot and return the old one.
    pub(crate) fn replace_list_timer(&self, timer: Option<TimerId>) -> Option<TimerId> {
        self.slots.list_timer.replace(timer)
    }

    /// The right-hand pane of a split page, where the side loader fills its
    /// cards or messages.
    pub(crate) fn split_right(&self) -> Option<View> {
        self.slots
            .split_panels
            .borrow()
            .as_ref()
            .map(|panels| panels.right.clone())
    }
}
