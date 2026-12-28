//! The user's visual preferences, shared between cloned view handles.

use crate::settings::{NavPosition, StyleMode};
use opentui::prelude::BorderStyle;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone)]
pub(crate) struct Prefs {
    theme_index: Rc<Cell<usize>>,
    style_mode: Rc<Cell<StyleMode>>,
    /// Where the sidebar is right now. `z` moves it for this run only.
    nav_position: Rc<Cell<NavPosition>>,
    /// The position the file keeps. Only the settings row writes it, so a
    /// layout picked with `z` is not saved by an unrelated theme switch.
    nav_saved: Rc<Cell<NavPosition>>,
    /// The border style frames are drawn with.
    border: Rc<Cell<BorderStyle>>,
    /// How long a cached page stays fresh, in minutes.
    ttl_minutes: Rc<Cell<u32>>,
    /// Start mpv in the background (IPC) instead of one-shot commands.
    mpv_background: Rc<Cell<bool>>,
    /// How many downloads run at the same time.
    download_parallel: Rc<Cell<u8>>,
}

impl Prefs {
    pub(crate) fn new(style_mode: StyleMode, border: BorderStyle) -> Self {
        Self {
            theme_index: Rc::new(Cell::new(0)),
            style_mode: Rc::new(Cell::new(style_mode)),
            nav_position: Rc::new(Cell::new(NavPosition::Left)),
            nav_saved: Rc::new(Cell::new(NavPosition::Left)),
            border: Rc::new(Cell::new(border)),
            ttl_minutes: Rc::new(Cell::new(crate::settings::DEFAULT_TTL_MINUTES)),
            mpv_background: Rc::new(Cell::new(crate::settings::DEFAULT_MPV_BACKGROUND)),
            download_parallel: Rc::new(Cell::new(crate::settings::DEFAULT_DOWNLOAD_PARALLEL)),
        }
    }

    pub(crate) fn theme_index(&self) -> usize {
        self.theme_index.get()
    }

    pub(crate) fn set_theme_index(&self, index: usize) {
        self.theme_index.set(index);
    }

    pub(crate) fn style_mode(&self) -> StyleMode {
        self.style_mode.get()
    }

    pub(crate) fn set_style_mode(&self, mode: StyleMode) {
        self.style_mode.set(mode);
    }

    pub(crate) fn nav_position(&self) -> NavPosition {
        self.nav_position.get()
    }

    pub(crate) fn set_nav_position(&self, position: NavPosition) {
        self.nav_position.set(position);
    }

    pub(crate) fn nav_saved(&self) -> NavPosition {
        self.nav_saved.get()
    }

    pub(crate) fn set_nav_saved(&self, position: NavPosition) {
        self.nav_saved.set(position);
    }

    pub(crate) fn border(&self) -> BorderStyle {
        self.border.get()
    }

    pub(crate) fn set_border(&self, border: BorderStyle) {
        self.border.set(border);
    }

    pub(crate) fn ttl_minutes(&self) -> u32 {
        self.ttl_minutes.get()
    }

    pub(crate) fn set_ttl_minutes(&self, minutes: u32) {
        self.ttl_minutes.set(minutes);
    }

    pub(crate) fn mpv_background(&self) -> bool {
        self.mpv_background.get()
    }

    pub(crate) fn set_mpv_background(&self, enabled: bool) {
        self.mpv_background.set(enabled);
    }

    pub(crate) fn download_parallel(&self) -> u8 {
        self.download_parallel.get()
    }

    pub(crate) fn set_download_parallel(&self, count: u8) {
        self.download_parallel.set(count);
    }
}
