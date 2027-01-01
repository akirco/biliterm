//! The shared UI root state: the layout, mounted lists, video widgets,
//! dialogs, toast, and preferences.
//!
//! Each group lives with the module that owns its widgets; this file keeps the
//! aggregate the pages borrow. The view never calls the controller.

use crate::SidebarEntry;
use crate::appearance::Appearance;
use crate::components::MiniPlayer;
use crate::components::Tooltip;
use crate::components::toast::Toast;
use crate::dialogs::Dialogs;
use crate::layouts::root::Layout;
use crate::pages::{SavedGrid, ScreenSlots, TrendingList};
use crate::video::DetailSlots;
use biliterm_core::model::Card;
use biliterm_core::model::Step;
use biliterm_core::model::page::{Page, Screen};
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub struct Ui {
    pub layout: Layout,
    pub slots: ScreenSlots,
    pub detail: DetailSlots,
    pub dialogs: Dialogs,
    pub toast: Toast,
    pub tooltip: Tooltip,
    pub mini: MiniPlayer,
    pub appearance: Appearance,
    /// The clickable views of the current page. Their hover handlers hold a
    /// `Weak` to this list instead of capturing the view they are registered
    /// on, which would keep a replaced page alive. Cleared on every render.
    pub hover: Rc<RefCell<Vec<View>>>,
    /// The search page's trending list, kept here so Up/Down can move its
    /// highlight from the key handler.
    pub trending: Rc<RefCell<TrendingList>>,
    /// The channel back to the controller.
    pub action_sender: AppProxy,
}

/// The semantic surface the controller and input adapters use to drive the
/// view. Internal view modules still reach the widget groups directly.
impl Ui {
    pub fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    /// Start drawing a new screen: drop the old screen's widgets, timers, and
    /// click targets, and clear the content pane.
    pub fn begin_screen(&self, tui: &opentui::prelude::App) {
        self.layout.content.clear();
        self.hover.borrow_mut().clear();
        self.tooltip.hide_all();
        self.trending.borrow_mut().clear();
        self.slots.reset(tui);
    }

    pub fn toast(&self) -> Toast {
        self.toast.clone()
    }

    pub fn tooltip(&self) -> Tooltip {
        self.tooltip.clone()
    }

    pub fn action_sender(&self) -> AppProxy {
        self.action_sender.clone()
    }

    pub fn hover(&self) -> Rc<RefCell<Vec<View>>> {
        self.hover.clone()
    }

    pub fn set_sidebar_entries(&self, entries: &[SidebarEntry]) {
        self.layout.sidebar.set_entries(entries);
    }

    pub fn select_page(&self, page: Page) {
        self.layout.sidebar.select_page(page);
    }

    pub fn focus_sidebar(&self) {
        self.layout.sidebar.focus();
    }

    /// The sidebar page one step from the selected one, wrapping around.
    pub fn cycle_sidebar(&self, step: Step) -> Option<Page> {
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

    pub fn set_viewport_width(&self, width: u32) {
        self.layout.viewport_width.set(width);
    }

    pub fn selected_card(&self) -> Option<Card> {
        self.slots
            .active_grid
            .borrow()
            .as_ref()
            .and_then(|grid| grid.selected_card())
    }

    pub fn active_cards(&self) -> Vec<Card> {
        self.slots
            .active_grid
            .borrow()
            .as_ref()
            .map(|grid| grid.cards())
            .unwrap_or_default()
    }

    /// Remember where the active grid is scrolled and selected for `screen`,
    /// so closing a video can put the list back the way it was left.
    pub fn save_grid_position(&self, screen: Screen) {
        let position = self
            .slots
            .active_grid
            .borrow()
            .as_ref()
            .map(crate::layouts::Grid::position);
        if let Some(position) = position {
            *self.slots.saved_grid.borrow_mut() = Some(SavedGrid { screen, position });
        }
    }

    /// Restore a saved grid position when `screen` is drawn again. If the grid
    /// is not there yet (a side pane still loading), the position stays saved
    /// for the later fill.
    pub fn restore_grid_position(&self, screen: Screen) {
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
    pub fn clear_grid_position(&self) {
        self.slots.saved_grid.borrow_mut().take();
    }

    /// Remove a card from the active grid in place, without reloading the page.
    pub fn remove_card(
        &self,
        app: &opentui::prelude::App,
        id: &biliterm_core::model::source::ContentId,
        empty: &str,
    ) -> bool {
        self.slots
            .active_grid
            .borrow()
            .as_ref()
            .is_some_and(|grid| grid.remove_card(app, id, empty))
    }

    pub fn move_grid_horizontal(&self, step: Step) -> bool {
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

    pub fn move_grid_vertical(&self, step: Step) -> bool {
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
    pub fn page_grid(&self, step: Step) -> bool {
        let grid = self.slots.active_grid.borrow();
        let Some(grid) = grid.as_ref() else {
            return false;
        };
        grid.page(step);
        true
    }

    /// Jump the active scrollable container to its top or bottom.
    pub fn scroll_top(&self) -> bool {
        self.scroll_edge(false)
    }

    pub fn scroll_bottom(&self) -> bool {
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

    pub fn move_secondary(&self, step: Step) -> bool {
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

    pub fn scroll_detail(&self, step: Step) -> bool {
        let scroll = self.detail.content.scroll.borrow().clone();
        let Some(scroll) = scroll else {
            return false;
        };
        scroll.scroll_by(0.0, f64::from(step.delta()));
        true
    }

    pub fn search_focused(&self) -> bool {
        self.slots
            .search_input
            .borrow()
            .as_ref()
            .is_some_and(|input| input.is_focused())
    }

    pub fn comment_focused(&self) -> bool {
        self.detail
            .content
            .comment_input
            .borrow()
            .as_ref()
            .is_some_and(|input| input.is_focused())
    }

    /// Replace the side lists' debounce timer slot and return the old one.
    pub fn replace_list_timer(&self, timer: Option<TimerId>) -> Option<TimerId> {
        self.slots.list_timer.replace(timer)
    }

    /// The right-hand pane of a split page, where the side loader fills its
    /// cards or messages.
    pub fn split_right(&self) -> Option<View> {
        self.slots
            .split_panels
            .borrow()
            .as_ref()
            .map(|panels| panels.right.clone())
    }
}
