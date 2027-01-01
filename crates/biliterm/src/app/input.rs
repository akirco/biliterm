//! Controller entry points for the input adapter and modal dialogs.
//!
//! Keyboard and mouse handlers translate events into these calls; they never
//! borrow the view tree or the page state directly.

use super::App;
use crate::action::Action;
use crate::model::Card;
use crate::model::Step;
use crate::model::page::{DownloadTab, Page};

impl App {
    /// Send one view-to-controller message.
    pub(crate) fn send_action(&self, action: Action) {
        let _ = self.ui.action_sender().send(action);
    }

    pub(crate) fn login_dialog_open(&self) -> bool {
        crate::ui::dialog::login_dialog::is_open(&self.ui)
    }

    pub(crate) fn close_login(&self) {
        crate::app::login::close(self);
    }

    pub(crate) fn retry_login(&self) {
        crate::app::login::retry(self);
    }

    pub(crate) fn help_dialog_open(&self) -> bool {
        crate::ui::dialog::help::is_open(&self.ui)
    }

    pub(crate) fn toggle_help(&self) {
        crate::ui::dialog::help::toggle(&self.ui);
    }

    pub(crate) fn close_help(&self) {
        crate::ui::dialog::help::close(&self.ui);
    }

    pub(crate) fn cycle_sidebar(&self, step: Step) -> Option<Page> {
        self.ui.cycle_sidebar(step)
    }

    pub(crate) fn focus_sidebar(&self) {
        self.ui.focus_sidebar();
    }

    pub(crate) fn search_focused(&self) -> bool {
        self.ui.search_focused()
    }

    pub(crate) fn comment_focused(&self) -> bool {
        self.ui.comment_focused()
    }

    pub(crate) fn move_trending(&self, step: Step) -> bool {
        crate::ui::page::move_trending(&self.view_context(), step)
    }

    pub(crate) fn turn_trending_page(&self, step: Step) -> bool {
        crate::ui::page::turn_trending_page(&self.view_context(), step)
    }

    pub(crate) fn trending_picked(&self) -> Option<String> {
        self.ui.trending_picked()
    }

    pub(crate) fn move_grid_vertical(&self, step: Step) -> bool {
        self.ui.move_grid_vertical(step)
    }

    pub(crate) fn move_grid_horizontal(&self, step: Step) -> bool {
        self.ui.move_grid_horizontal(step)
    }

    pub(crate) fn move_secondary(&self, step: Step) -> bool {
        self.ui.move_secondary(step)
    }

    pub(crate) fn scroll_detail(&self, step: Step) -> bool {
        self.ui.scroll_detail(step)
    }

    pub(crate) fn page_grid(&self, step: Step) -> bool {
        self.ui.page_grid(step)
    }

    pub(crate) fn scroll_top(&self) -> bool {
        self.ui.scroll_top()
    }

    pub(crate) fn scroll_bottom(&self) -> bool {
        self.ui.scroll_bottom()
    }

    pub(crate) fn toggle_play(&self) {
        self.ui.toggle_play();
    }

    pub(crate) fn selected_card(&self) -> Option<Card> {
        self.ui.selected_card()
    }

    pub(crate) fn active_cards(&self) -> Vec<Card> {
        self.ui.active_cards()
    }

    pub(crate) fn download_tab(&self) -> DownloadTab {
        self.page.borrow().download_tab()
    }

    pub(crate) fn layout_changed(&self, width: u32) {
        crate::app::load::layout_changed(self, width);
    }

    pub(crate) fn refetch(&self) {
        crate::app::load::refetch_screen(self);
    }
}
