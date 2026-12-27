//! The user's visual preferences, shared between cloned view handles.

use crate::settings::{NavPosition, StyleMode};
use opentui::prelude::BorderStyle;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone)]
pub(crate) struct Prefs {
    pub theme_index: Rc<Cell<usize>>,
    pub style_mode: Rc<Cell<StyleMode>>,
    /// Where the sidebar is right now. `z` moves it for this run only.
    pub nav_position: Rc<Cell<NavPosition>>,
    /// The position the file keeps. Only the settings row writes it, so a
    /// layout picked with `z` is not saved by an unrelated theme switch.
    pub nav_saved: Rc<Cell<NavPosition>>,
    /// The border style frames are drawn with.
    pub border: Rc<Cell<BorderStyle>>,
    /// How long a cached page stays fresh, in minutes.
    pub ttl_minutes: Rc<Cell<u32>>,
    /// Start mpv in the background (IPC) instead of one-shot commands.
    pub mpv_background: Rc<Cell<bool>>,
}
