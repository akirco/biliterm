//! Test-only cache constructors and helpers.

use super::store::ensure_schema;
use super::{Cache, keys};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;

impl Cache {
    /// A cache rooted at `dir`, for tests.
    pub(crate) fn in_dir(dir: PathBuf) -> Self {
        ensure_schema(&dir);
        Self {
            dir: Some(dir),
            ttl_seconds: AtomicU64::new(super::DEFAULT_TTL_SECONDS),
        }
    }

    pub(crate) fn remove_trending(&self) {
        self.remove_key(keys::TRENDING_KEY);
    }
}
