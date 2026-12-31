use opentui::prelude::BorderStyle;
use std::cell::Cell;
use std::rc::Rc;

/// The appearance the view draws with. The controller owns the settings;
/// this is only the border style projected into the view tree.
#[derive(Clone)]
pub(crate) struct Appearance {
    border: Rc<Cell<BorderStyle>>,
}

impl Appearance {
    pub(crate) fn new(border: BorderStyle) -> Self {
        Self {
            border: Rc::new(Cell::new(border)),
        }
    }

    pub(crate) fn border(&self) -> BorderStyle {
        self.border.get()
    }

    pub(crate) fn set_border(&self, border: BorderStyle) {
        self.border.set(border);
    }
}
