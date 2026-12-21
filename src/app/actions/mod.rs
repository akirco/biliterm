//! Controller-side account and media actions.
//!
//! The view builds the buttons and starts the request through these
//! functions; the request, state update, and cache invalidation stay here.

pub(crate) mod following;
pub(crate) mod media;
pub(crate) mod messages;
pub(crate) mod profile;
pub(crate) mod video;
