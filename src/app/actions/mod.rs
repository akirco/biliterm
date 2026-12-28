//! Controller-side account and media actions.
//!
//! The view builds the buttons and sends actions; the dispatcher calls these
//! functions. The request, state update, and cache invalidation stay here.

pub(crate) mod delete;
pub(crate) mod download;
pub(crate) mod external;
pub(crate) mod following;
pub(crate) mod messages;
pub(crate) mod profile;
pub(crate) mod video;
