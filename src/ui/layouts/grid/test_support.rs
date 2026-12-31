//! Test-only grid inspection and scrolling.

use super::Grid;

impl Grid {
    pub(crate) fn scroll_position(&self) -> (f64, f64) {
        self.inner.scroll.scroll_position()
    }

    pub(crate) fn scroll_to_for_test(&self, x: f64, y: f64) {
        self.inner.scroll.scroll_to(x, y);
    }
}
