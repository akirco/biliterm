//! Low-level cache file storage: schema checks, atomic writes, and entry reads.

use super::CachedPage;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Bumped when the stored shape changes. An older entry deserializes with the
/// new fields empty and would be served as if it were complete, so a mismatch
/// drops the whole cache: it is disposable.
const SCHEMA: u32 = 5;

/// Seconds since the Unix epoch, used instead of `Instant` because the
/// timestamp has to survive a restart.
pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

pub(super) fn ensure_schema(dir: &Path) {
    let marker = dir.join(".schema");
    let current = std::fs::read_to_string(&marker)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok());
    if current == Some(SCHEMA) {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&marker, SCHEMA.to_string());
}

pub(super) fn path_in(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{key}.json"))
}

pub(super) fn read_in<T: DeserializeOwned>(dir: &Path, key: &str) -> Option<T> {
    let path = path_in(dir, key);
    let text = std::fs::read_to_string(&path).ok()?;
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(_) => {
            let _ = std::fs::remove_file(&path);
            None
        }
    }
}

pub(super) fn write_in<T: Serialize>(dir: &Path, key: &str, value: &T) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let Ok(text) = serde_json::to_string(value) else {
        return;
    };
    static TMP: AtomicU64 = AtomicU64::new(0);
    let tmp = dir.join(format!(
        "{key}.json.tmp.{}",
        TMP.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path_in(dir, key));
    }
}

pub(super) fn reset_expiry(dir: &Path, key: &str) {
    let Some(mut page) = read_in::<CachedPage>(dir, key) else {
        return;
    };
    page.at = now();
    write_in(dir, key, &page);
}

pub(super) fn extend_if_fresh(dir: &Path, key: &str, ttl_seconds: u64) {
    let Some(mut page) = read_in::<CachedPage>(dir, key) else {
        return;
    };
    if now().saturating_sub(page.at) >= ttl_seconds {
        return;
    }
    page.at = now();
    write_in(dir, key, &page);
}

pub(super) fn remove_in(dir: &Path, key: &str) {
    let _ = std::fs::remove_file(path_in(dir, key));
}
