//! The shared UI root state: the layout, mounted lists, video widgets,
//! dialogs, toast, and preferences.
//!
//! Each group lives with the module that owns its widgets; this file keeps the
//! aggregate the pages borrow. The view never calls the controller.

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
    pub layout: Layout,
    pub lists: List,
    pub detail: Detail,
    pub dialogs: Dialogs,
    pub toast: Toast,
    pub prefs: Prefs,
    /// The clickable views of the current page. Their hover handlers hold a
    /// `Weak` to this list instead of capturing the view they are registered
    /// on, which would keep a replaced page alive. Cleared on every render.
    pub hover: Rc<RefCell<Vec<View>>>,
    /// The search page's trending list, kept here so Up/Down can move its
    /// highlight from the key handler.
    pub hot: Rc<RefCell<HotList>>,
    /// The search field of the current render, so Escape can tell whether it
    /// still has the focus.
    pub search_input: Rc<RefCell<Option<Input>>>,
    /// The channel back to the controller.
    pub actions: AppProxy,
}
