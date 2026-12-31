//! biliterm: a Bilibili terminal UI built on OpenTUI.
//!
//! The binary is a thin wrapper; everything lives here so the pages can be
//! exercised from integration tests without a terminal.
//!
//! The crate is shaped like a ratatui app: `App` owns the screen state and
//! the handles every layer needs, the update logic lives in `impl App`, and
//! `ui` only draws what the state holds.
//!
//! - `app`: the controller. It owns the screen state, maps keys, and turns a
//!   view's `Action` back into work.
//! - `ui`: the view. Layouts, pages, and components; it never calls the
//!   controller.
//! - `api`, `cache`, `playback`, `external`, `paths`: the outside world.
//! - `model`, `quality`, `text`, `settings`: plain data and its formatting,
//!   with no widget or request code.
//!
//! `App` is the one value that carries the handles across those layers.

mod action;
mod app;
pub(crate) use app::App;
pub use app::run;

// The outside world: requests, disk, and subprocesses.
mod api;
mod cache;
mod external;
mod paths;
mod playback;

// Plain data, free of widgets and requests.
mod model;
mod quality;
mod settings;
mod text;

// The controller and the view.
mod event;
mod theme;
mod ui;

#[cfg(test)]
mod test_support;
