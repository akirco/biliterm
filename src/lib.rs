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
//! - `infra`: the outside world: `api`, `cache`, `playback`, `external`,
//!   `paths`, and the persisted `settings`.
//! - `domain`: plain data and its formatting (`model`, `quality`, `text`),
//!   with no widget or request code.
//!
//! `App` is the one value that carries the handles across those layers.

mod action;
mod app;
pub(crate) use app::App;
pub use app::run;

// Plain data, free of widgets and requests.
mod domain;

// The outside world: requests, disk, and subprocesses.
mod infra;

// The controller and the view.
mod event;
mod theme;
mod ui;

#[cfg(test)]
mod test_support;
