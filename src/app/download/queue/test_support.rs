//! Test-only queue setup.

use super::DownloadQueue;
use crate::domain::model::stream::Stream;
use std::sync::Arc;

impl DownloadQueue {
    pub(crate) fn set_active_for_test(&mut self, index: usize, stream: Arc<Stream>) {
        let id = self.items[index].id.clone();
        self.active.push((id, stream));
    }
}
