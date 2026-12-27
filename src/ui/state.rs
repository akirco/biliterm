//! The shared UI root state: the layout, mounted lists, video widgets,
//! dialogs, toast, and preferences.
//!
//! Each group lives with the module that owns its widgets; this file keeps the
//! aggregate the pages borrow. The view never calls the controller.

use crate::model::Card;
use crate::model::page::Page;
use crate::ui::NavEntry;
use crate::ui::components::toast::Toast;
use crate::ui::dialogs::Dialogs;
use crate::ui::layouts::root::Layout;
use crate::ui::pages::{HotList, List};
use crate::ui::prefs::Prefs;
use crate::ui::video::Detail;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub(crate) struct Ui {
    pub(super) layout: Layout,
    pub(super) lists: List,
    pub(super) detail: Detail,
    pub(super) dialogs: Dialogs,
    pub(super) toast: Toast,
    pub(super) prefs: Prefs,
    /// The clickable views of the current page. Their hover handlers hold a
    /// `Weak` to this list instead of capturing the view they are registered
    /// on, which would keep a replaced page alive. Cleared on every render.
    pub(super) hover: Rc<RefCell<Vec<View>>>,
    /// The search page's trending list, kept here so Up/Down can move its
    /// highlight from the key handler.
    pub(super) hot: Rc<RefCell<HotList>>,
    /// The search field of the current render, so Escape can tell whether it
    /// still has the focus.
    pub(super) search_input: Rc<RefCell<Option<Input>>>,
    /// The channel back to the controller.
    pub(super) actions: AppProxy,
}

/// The semantic surface the controller and input adapters use to drive the
/// view. Internal view modules still reach the widget groups directly.
impl Ui {
    pub(crate) fn prefs(&self) -> &Prefs {
        &self.prefs
    }

    pub(crate) fn toast(&self) -> Toast {
        self.toast.clone()
    }

    pub(crate) fn actions(&self) -> AppProxy {
        self.actions.clone()
    }

    pub(crate) fn hover(&self) -> Rc<RefCell<Vec<View>>> {
        self.hover.clone()
    }

    pub(crate) fn set_nav_entries(&self, entries: &[NavEntry]) {
        self.layout.nav.set_entries(entries);
    }

    pub(crate) fn on_nav_click(&self, handler: impl Fn(Page) + 'static) {
        self.layout.nav.on_click(handler);
    }

    pub(crate) fn select_page(&self, page: Page) {
        self.layout.nav.select_page(page);
    }

    pub(crate) fn focus_nav(&self) {
        self.layout.nav.focus();
    }

    /// The sidebar page one step from the selected one, wrapping around.
    pub(crate) fn cycle_nav(&self, forward: bool) -> Option<Page> {
        let pages = self.layout.nav.pages();
        if pages.is_empty() {
            return None;
        }
        let current = self
            .layout
            .nav
            .selected()
            .min(pages.len().saturating_sub(1));
        let next = if forward {
            (current + 1) % pages.len()
        } else if current == 0 {
            pages.len() - 1
        } else {
            current - 1
        };
        pages.get(next).copied()
    }

    pub(crate) fn set_viewport_width(&self, width: u32) {
        self.layout.viewport_width.set(width);
    }

    pub(crate) fn selected_card(&self) -> Option<Card> {
        self.lists
            .active_grid
            .borrow()
            .as_ref()
            .and_then(|grid| grid.selected_card().cloned())
    }

    pub(crate) fn active_cards(&self) -> Vec<Card> {
        self.lists
            .active_grid
            .borrow()
            .as_ref()
            .map(|grid| grid.cards().cloned().collect())
            .unwrap_or_default()
    }

    pub(crate) fn move_grid_horizontal(&self, forward: bool) -> bool {
        let grid = self.lists.active_grid.borrow();
        let Some(grid) = grid.as_ref() else {
            return false;
        };
        if forward {
            grid.move_right();
        } else {
            grid.move_left();
        }
        true
    }

    pub(crate) fn move_grid_vertical(&self, forward: bool) -> bool {
        let grid = self.lists.active_grid.borrow();
        let Some(grid) = grid.as_ref() else {
            return false;
        };
        if forward {
            grid.move_down();
        } else {
            grid.move_up();
        }
        true
    }

    pub(crate) fn move_secondary(&self, forward: bool) -> bool {
        let list = self.lists.secondary.borrow().clone();
        let Some(list) = list else {
            return false;
        };
        let action = if forward {
            opentui::prelude::SelectAction::MoveDown
        } else {
            opentui::prelude::SelectAction::MoveUp
        };
        list.perform(action);
        true
    }

    pub(crate) fn scroll_detail(&self, forward: bool) -> bool {
        let scroll = self.detail.content.scroll.borrow().clone();
        let Some(scroll) = scroll else {
            return false;
        };
        let delta = if forward { 1.0 } else { -1.0 };
        scroll.scroll_by(0.0, delta);
        true
    }

    pub(crate) fn search_focused(&self) -> bool {
        self.search_input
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

    pub(crate) fn hot_picked(&self) -> Option<String> {
        self.hot.borrow().picked.clone()
    }

    /// Replace the side lists' debounce timer slot and return the old one.
    pub(crate) fn replace_list_timer(&self, timer: Option<TimerId>) -> Option<TimerId> {
        self.lists.list_timer.replace(timer)
    }

    /// The right-hand pane of a split page, where the side loader fills its
    /// cards or messages.
    pub(crate) fn split_right(&self) -> Option<View> {
        self.lists
            .split_panels
            .borrow()
            .as_ref()
            .map(|(_, right)| right.clone())
    }
}
