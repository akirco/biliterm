//! Replaceable widget handles shared by a screen or a render pass.

use opentui::prelude::{App, TimerId};
use std::cell::RefCell;
use std::ops::Deref;
use std::rc::{Rc, Weak};

/// A shared slot that holds at most one widget handle or other UI resource.
///
/// Clones refer to the same slot. `Deref` keeps the usual `borrow`/`borrow_mut`
/// access available, while `set` / `take` / `clear` make ownership explicit and
/// give cleanup paths one operation to call.
pub(crate) struct Slot<T>(Rc<RefCell<Option<T>>>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(None)))
    }
}

impl<T> Deref for Slot<T> {
    type Target = RefCell<Option<T>>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> Slot<T> {
    pub(crate) fn take(&self) -> Option<T> {
        self.0.borrow_mut().take()
    }

    pub(crate) fn clear(&self) {
        self.0.borrow_mut().take();
    }

    pub(crate) fn downgrade(&self) -> Weak<RefCell<Option<T>>> {
        Rc::downgrade(&self.0)
    }
}

/// Clear a timer slot and cancel the timer it held.
pub(crate) fn cancel_timer(tui: &App, slot: &Slot<TimerId>) {
    if let Some(timer) = slot.take() {
        tui.cancel_timer(timer);
    }
}
