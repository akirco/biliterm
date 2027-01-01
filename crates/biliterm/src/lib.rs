//! biliterm: a terminal client for content sources built on OpenTUI.
//!
//! The binary is a thin wrapper; the application, its controller, and the
//! input wiring live here, while the view, the data layer, and the provider
//! implementations are workspace crates under `crates/`.

mod api;
mod app;
pub(crate) use app::App;
pub use app::run;

mod registry;

// Input wiring.
mod event;

// Plain data and the outside world, re-exported under the paths the
// controller and the view already use.
pub(crate) use biliterm_cache as cache;
pub(crate) use biliterm_config::{paths, settings};
pub(crate) use biliterm_core::{action, model, quality};
pub(crate) use biliterm_mpv as external;
pub(crate) use biliterm_playback as playback;
pub(crate) use biliterm_theme as theme;
pub(crate) use biliterm_ui as ui;

// Headless tests that drive the controller and the view together.
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod ui_pages_tests;
#[cfg(test)]
mod ui_root_tests;
#[cfg(test)]
mod ui_video_tests;
