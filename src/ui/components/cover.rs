//! A card cover that only decodes its image while the card is on screen.
//!
//! A long list can hold hundreds of cards; decoding every cover at once would
//! keep hundreds of decoded frames in memory even though only a screenful is
//! visible. The grid tells each card whether it is visible; the cover fetches
//! and decodes on show, keeps the small compressed bytes for a later show, and
//! releases the decoded pixels when the card scrolls away.

use crate::ui::context::CoverService;
use opentui::native::ImageFit;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

#[derive(Clone)]
pub(crate) struct Cover {
    view: ImageView,
    covers: CoverService,
    state: Rc<CoverState>,
}

struct CoverState {
    url: String,
    bytes: RefCell<Option<Vec<u8>>>,
    requested: Cell<bool>,
    visible: Cell<bool>,
    loaded: Cell<bool>,
}

impl Cover {
    pub(crate) fn new(app: &App, covers: &CoverService, url: String) -> Self {
        let view = ImageView::new(app).fit(ImageFit::Cover);
        let state = Rc::new(CoverState {
            url,
            bytes: RefCell::new(None),
            requested: Cell::new(false),
            visible: Cell::new(false),
            loaded: Cell::new(false),
        });
        Self {
            view,
            covers: covers.clone(),
            state,
        }
    }

    pub(crate) fn view(&self) -> &ImageView {
        &self.view
    }

    /// Show the cover while `visible`, releasing the decoded image when hidden.
    pub(crate) fn set_visible(&self, visible: bool) {
        if self.state.visible.replace(visible) == visible {
            return;
        }
        if visible {
            self.show();
        } else {
            self.hide();
        }
    }

    fn show(&self) {
        if self.state.url.is_empty() || self.state.loaded.get() {
            return;
        }
        if let Some(bytes) = self.state.bytes.borrow().as_deref() {
            if self.view.load(bytes).is_ok() {
                self.state.loaded.set(true);
            }
            return;
        }
        if self.state.requested.replace(true) {
            return;
        }
        let weak: Weak<CoverState> = Rc::downgrade(&self.state);
        let image = self.view.clone();
        self.covers.load(self.state.url.clone(), move |result| {
            let Some(state) = weak.upgrade() else {
                return;
            };
            state.requested.set(false);
            let Ok(bytes) = result else {
                return;
            };
            if state.visible.get() && !state.loaded.get() && image.load(&bytes).is_ok() {
                state.loaded.set(true);
            }
            *state.bytes.borrow_mut() = Some(bytes);
        });
    }

    fn hide(&self) {
        if self.state.loaded.replace(false) {
            self.view.image(None);
        }
    }
}
