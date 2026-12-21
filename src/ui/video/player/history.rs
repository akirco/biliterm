//! The watch-progress heartbeat reported to Bilibili.

use crate::api::Backend;
use opentui::prelude::*;
use std::time::{Duration, Instant};

/// How often the watch progress is reported while playing. Bilibili's web
/// player sends a heartbeat every 15 seconds.
const REPORT_INTERVAL: Duration = Duration::from_secs(15);

/// State of the playback history reporter: the last time progress was sent
/// and whether the player was playing on the previous tick.
pub(super) struct HistoryReporter {
    pub(super) backend: std::sync::Arc<dyn Backend>,
    pub(super) weak: crate::app::WeakApp,
    pub(super) aid: i64,
    pub(super) last_report: Option<Instant>,
    pub(super) was_playing: bool,
}

impl HistoryReporter {
    /// Record the video in Bilibili's watch history while it plays: once when
    /// playback starts, every REPORT_INTERVAL, and once more when it stops so
    /// the saved position is the last one seen.
    pub(super) fn tick(&mut self, cx: &mut Cx<'_>, cid: i64, playing: bool, seconds: i64) {
        let due = playing
            && self
                .last_report
                .is_none_or(|at| at.elapsed() >= REPORT_INTERVAL);
        let stopped = !playing && self.was_playing;
        if (due || stopped) && self.backend.is_logged_in() {
            self.last_report = Some(Instant::now());
            let backend = self.backend.clone();
            let weak = self.weak.clone();
            let aid = self.aid;
            let future = async move { backend.report_history(aid, cid, seconds).await };
            let _ = cx.app().spawn(future, move |_cx, result| {
                if result.is_ok()
                    && let Some(base) = weak.upgrade()
                {
                    // The 历史 page caches its list: drop it so the next visit
                    // shows the video that was just watched.
                    base.clear_history_cache();
                }
            });
        }
        self.was_playing = playing;
    }
}
