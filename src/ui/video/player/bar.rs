//! Drawing the progress bar and its buffering sweep.

use opentui::prelude::*;
use std::time::Duration;

/// What the bar shows: the playback position, or the sweep that runs while
/// the video is still downloading.
#[derive(Clone, Copy)]
pub(super) enum Bar {
    Position,
    Sweep(u64),
}

/// What the player last painted, so a tick that changes nothing skips
/// rebuilding the strings and the widget content.
#[derive(Default)]
pub(super) struct BarCache {
    bar: Option<(usize, usize)>,
    label: Option<(u64, u64)>,
}

/// Draw the bar and the clock for one moment of playback.
///
/// Everything here takes the widgets and the numbers and leaves them changed,
/// so the layout can be exercised without a `VideoView` or a download.
#[allow(clippy::too_many_arguments)]
pub(super) fn update_player(
    filled: &Text,
    rest: &Text,
    label: &Text,
    position: Duration,
    duration: Duration,
    width: usize,
    bar: Bar,
    cache: &mut BarCache,
) {
    let parts = match bar {
        Bar::Position => {
            let total = duration.as_secs_f64();
            let ratio = if total > 0.0 {
                (position.as_secs_f64() / total).clamp(0.0, 1.0)
            } else {
                0.0
            };
            Some(position_parts(ratio, width))
        }
        Bar::Sweep(tick) => sweep_parts(width, tick),
    };
    if let Some(parts) = parts
        && cache.bar != Some(parts)
    {
        paint_bar(filled, rest, parts.0, parts.1);
        cache.bar = Some(parts);
    }
    let seconds = (position.as_secs(), duration.as_secs());
    if cache.label != Some(seconds) {
        label.set_text(clock_label(position, duration));
        cache.label = Some(seconds);
    }
}

/// The clock label beside the bar.
pub(super) fn clock_label(position: Duration, duration: Duration) -> String {
    let position = position.as_secs();
    let duration = duration.as_secs();
    format!(
        "{:02}:{:02} / {:02}:{:02}",
        position / 60,
        position % 60,
        duration / 60,
        duration % 60
    )
}

/// The bar while the video is still downloading: the fill grows from the left
/// edge to the full width, then starts over. It shows that the video is on its
/// way without pretending to know how far along the download is.
#[cfg(test)]
pub(super) fn sweep_bar(filled: &Text, rest: &Text, width: usize, tick: u64) {
    if let Some((width, done)) = sweep_parts(width, tick) {
        paint_bar(filled, rest, width, done);
    }
}

/// The space the bar gets in the player row: the row minus the play button,
/// the time and the gaps. The time is measured by its widest form, so the
/// bar never pushes it onto a second line.
pub(super) fn bar_width(row: &View, play: &View, time: &Text) -> usize {
    let time_width = time.rect().width as usize;
    (row.rect().width as usize)
        .saturating_sub(play.rect().width as usize)
        // The time keeps its widest form, plus a cell of slack: the row is
        // measured from the previous frame, so the bar can be a cell too long
        // for a moment and would wrap onto a second line.
        .saturating_sub(time_width.max(13) + 1)
        .saturating_sub(3)
}

/// Split the bar between the filled and the remaining part.
fn position_parts(ratio: f64, width: usize) -> (usize, usize) {
    let ratio = ratio.clamp(0.0, 1.0);
    let width = width.min(400);
    let done = (ratio * width as f64).round() as usize;
    (width, done)
}

fn sweep_parts(width: usize, tick: u64) -> Option<(usize, usize)> {
    let width = width.min(400);
    if width == 0 {
        return None;
    }
    // About six steps per pass, so one sweep takes a little over a second
    // whatever the bar's width is.
    let step = (width / 6).max(1) as u64;
    let steps = width as u64 / step + 1;
    let done = (tick % steps) * step;
    Some((width, usize::try_from(done).unwrap_or(width)))
}

fn paint_bar(filled: &Text, rest: &Text, width: usize, done: usize) {
    filled.set_text("━".repeat(done));
    rest.set_text("─".repeat(width.saturating_sub(done)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use opentui::testing::TestApp;

    /// While the video downloads, the bar fills from the left and starts over
    /// once it is full, so a waiting row never looks like a stalled download.
    #[test]
    fn the_buffering_bar_sweeps_from_the_left_and_restarts() {
        let app = TestApp::new(80, 2);
        let filled = Text::new(&app, "");
        let rest = Text::new(&app, "");

        sweep_bar(&filled, &rest, 12, 0);
        assert_eq!(filled.text(), "", "a sweep starts empty");
        assert_eq!(rest.text(), "─".repeat(12));

        sweep_bar(&filled, &rest, 12, 1);
        assert_eq!(filled.text(), "━━", "one step fills from the left");

        // Twelve cells, two cells a step: the seventh tick is the full bar,
        // and the next one starts the sweep again.
        sweep_bar(&filled, &rest, 12, 6);
        assert_eq!(filled.text(), "━".repeat(12));
        sweep_bar(&filled, &rest, 12, 7);
        assert_eq!(filled.text(), "", "a full bar starts the sweep over");
        assert_eq!(rest.text(), "─".repeat(12));
    }
}
