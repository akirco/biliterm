//! Test-only stream construction.

use super::Stream;
use crate::domain::model::source::ContentId;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64};

impl Stream {
    pub(crate) fn test_stream(done: u64, total: u64) -> Stream {
        Stream {
            id: ContentId::bilibili("BV1xx411c7mD", 1),
            cid: 1,
            quality: 64,
            path: PathBuf::from("test.mp4"),
            marker: PathBuf::from("test.mp4.done"),
            done: AtomicU64::new(done),
            total: AtomicU64::new(total),
            complete: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            discard: AtomicBool::new(false),
            error: Mutex::new(None),
        }
    }
}
