//! The QR login gate's state.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// A login attempt: bumped to abandon old events and remembers what to open
/// once the user is signed in.
#[derive(Default)]
pub struct LoginState {
    pub attempt: u64,
    pub target: Option<usize>,
    /// Set to `true` when the running attempt should stop polling. Replaced on
    /// every new attempt, so the old task keeps its own flag.
    pub cancel: Option<Arc<AtomicBool>>,
}
