//! Streaming playback.
//!
//! `VideoView` only opens finished files, so "streaming" here means: the video
//! is downloaded in chunks into one file that keeps growing, the player is
//! opened as soon as enough of it is on disk, and if playback catches up with
//! the download the player is reopened at the same position once more data has
//! arrived. The download itself resumes with `Range` requests, so an
//! interrupted video continues where it stopped instead of starting over.
//!
//! Two pieces, one job each, plus the shared handle they work on:
//!
//! - `biliterm_core::model::stream::Stream`: one video's counters and the file
//!   the player reads.
//! - `download`: starting, resuming, and stopping the transfer.
//! - `wait`: the non-blocking "tell me when there is enough" used by the UI.

mod download;
mod wait;

use std::future::Future;
use std::pin::Pin;

/// A fire-and-forget download task, handed to the caller's runtime to run.
pub type Task = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

pub use download::{completed, local, remove_saved, saved, start, start_save, stop};
pub use wait::{wait_complete, wait_more};
