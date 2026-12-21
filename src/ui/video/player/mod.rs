//! The player section of the detail page: the progress bar, the play button,
//! the quality picker, and the events that keep the glyph in step.
//!
//! The drawing is [`update_player`] and [`bar_width`]; opening a download in
//! the player is [`open_stream`] and the toggle that starts it.

mod bar;
mod history;
mod playback;

use super::DetailCtx;
use crate::theme::ThemeExt;
use crate::ui::format::clock;
use crate::ui::state::DetailHook;
use bar::{Bar, bar_width, update_player};
use history::HistoryReporter;
use opentui::prelude::*;
use playback::{open_stream, toggle};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// The parts of the player section the page places in its layout.
pub(super) struct Player {
    pub row: View,
    /// The part picker (分P), only for a video with more than one part.
    pub actions: View,
    pub status: Text,
    /// The length the bar draws with; the background fetch updates it.
    pub known_length: Rc<Cell<u64>>,
}

/// Builds the progress bar, the play button, the quality picker and the
/// player events, and returns the pieces the page places.
pub(super) fn build(ctx: &DetailCtx) -> Player {
    let app = &ctx.tui;
    let theme = app.theme();
    let detail_state = ctx.detail.clone();
    let ui = ctx.ui.clone();
    let detail = &ctx.info;
    let video_view = ctx.video.clone();
    let quality = ctx.quality.clone();

    let cached_bar = ui.detail.player.bar.borrow().clone();
    let (bar_fill, bar_rest) = match cached_bar {
        Some((bvid, fill, rest)) if bvid == detail.bvid => {
            fill.fg(theme.accent);
            rest.fg(theme.border);
            (fill, rest)
        }
        _ => {
            // Another video starts with an empty bar, so the old one does not
            // show through until the first tick.
            let fill = Text::new(app, "").fg(theme.accent);
            let rest = Text::new(app, "").fg(theme.border);
            *ui.detail.player.bar.borrow_mut() =
                Some((detail.bvid.clone(), fill.clone(), rest.clone()));
            (fill, rest)
        }
    };
    // The clock reads the player's position right away, so a re-render does
    // not show `00:00` next to a bar that already moved.
    let start = video_view
        .state()
        .map(|state| state.current_time)
        .unwrap_or_default();
    let start_length = video_view
        .info()
        .map(|info| info.duration)
        .filter(|duration| *duration > Duration::ZERO)
        .unwrap_or(Duration::from_secs(detail.duration));
    let time_text =
        Text::new(app, format!("{} / {}", clock(start), clock(start_length))).fg(theme.muted);
    // A ghost button around the play glyph: the background covers the icon
    // with a cell of padding on each side.
    let play_button = View::new(app)
        .width(3)
        .height(1)
        .justify(Justify::Center)
        .align_items(Align::Center);
    // A re-render builds a new label while the player may already be playing,
    // and no event fires for that: the glyph starts from the player's state.
    let play_glyph = if video_view.is_playing() {
        "\u{f04c}"
    } else {
        "\u{f04b}"
    };
    let play_label = Text::new(app, play_glyph).fg(theme.foreground).width(1);
    play_button.add(&play_label);
    let hover_color = if !theme.filled() {
        theme.border
    } else {
        theme.highlight_bg
    };
    let play_button = super::actions::hover_button(play_button, hover_color, &ui.hover);
    // How long the video is, known before the player opens: the card carries
    // `MM:SS` and the video info call replaces it with the exact figure. The
    // bar needs a total, otherwise the row reads `00:00 / 00:00` until the
    // first play.
    let known_length = Rc::new(Cell::new(detail.duration));
    // Full width, so the bar has cells to draw in: a row sized to its content
    // would only be as wide as the glyph and the clock, and the bar would
    // collapse to nothing. One row tall: the bar is measured from the previous
    // frame, so a cell too many would otherwise wrap the clock onto a second
    // line and leave a blank row between the video and the bar.
    let player_row = View::new(app).row().gap(1).height(1);
    player_row.add(&play_button);
    player_row.add(&bar_fill);
    player_row.add(&bar_rest);
    player_row.add(&time_text);

    // One timer drives the bar: the download progress first, then the
    // playback position.
    {
        let bar_filled = bar_fill;
        let bar_empty = bar_rest;
        let time_text = time_text;
        let video_watch = video_view.clone();
        let detail_state_watch = detail_state.clone();
        let row_watch = player_row.clone();
        let play_watch = play_button.clone();
        let length_watch = known_length.clone();
        let stream_watch = ui.detail.player.stream.clone();
        let cid_cell = ctx.cid.clone();
        let mut reporter = HistoryReporter {
            backend: ctx.backend.clone(),
            weak: ctx.weak(),
            aid: detail.aid,
            last_report: None,
            was_playing: false,
        };
        // Counts the steps of the buffering sweep, so it keeps moving between
        // ticks instead of starting over every time the timer fires.
        let mut tick = 0u64;
        let timer = app.set_interval(Duration::from_millis(200), move |cx| {
            let width = bar_width(&row_watch, &play_watch, &time_text);
            let known = Duration::from_secs(length_watch.get());
            let info = video_watch.info();
            // The bar is the playback position. Before the player opens it
            // sits at the start with the real length, so the row is a bar from
            // the first frame instead of a bare glyph next to `00:00 / 00:00`.
            let (at, length) = match &info {
                Some(info) => {
                    // The player reports the length it demuxed; the known
                    // figure covers the moment before it has one.
                    let length = if info.duration > Duration::ZERO {
                        info.duration
                    } else {
                        known
                    };
                    let at = video_watch
                        .state()
                        .map(|state| state.current_time)
                        .unwrap_or_default();
                    detail_state_watch.borrow_mut().position = at;
                    (at, length)
                }
                None => (Duration::ZERO, known),
            };
            // A download that is running but not playable yet: the bar sweeps
            // from the left instead of sitting empty, so the row shows the
            // video is on its way.
            let buffering = info.is_none()
                && stream_watch
                    .borrow()
                    .as_ref()
                    .is_some_and(|stream| stream.failed().is_none());
            let bar = if buffering {
                Bar::Sweep(tick)
            } else {
                Bar::Position
            };
            update_player(&bar_filled, &bar_empty, &time_text, at, length, width, bar);
            tick = if buffering { tick.wrapping_add(1) } else { 0 };

            let playing = info.is_some() && video_watch.is_playing();
            let seconds = i64::try_from(at.as_secs()).unwrap_or(i64::MAX);
            reporter.tick(cx, cid_cell.get(), playing, seconds);
        });
        *ui.detail.player.timer.borrow_mut() = Some(timer);
    }

    // The quality picker and the action icons share one row under the progress
    // bar. A plain text button: no border, just the quality.
    let restart_hook: DetailHook = Rc::new(RefCell::new(None));
    let quality_label = Text::new(app, quality.get().label()).fg(theme.foreground);
    // A padded box around the label, so the hover background has some room:
    // a text alone gives too small a target.
    let quality_box = View::new(app).padding_x(1);
    quality_box.add(&quality_label);
    let (hover_color, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(
        quality_box.clone(),
        hover_color,
        Color::TRANSPARENT,
        &ui.hover,
    );
    *ui.detail.player.quality_label.borrow_mut() = Some(quality_label.clone());
    {
        let restart_hook = restart_hook.clone();
        let weak = ctx.weak();
        let weak_label = Rc::downgrade(&ui.detail.player.quality_label);
        quality_label.on_click(move |_cx, _event| {
            let Some(base) = weak.upgrade() else {
                return;
            };
            let next = quality.get().next();
            quality.set(next);
            // Remember the choice, so a re-render keeps it instead of
            // dropping back to the default.
            detail_state.borrow_mut().quality = next;
            // The label is owned by the shared slot, not by this handler: a
            // handler that captured the text it is registered on would keep
            // the whole page alive.
            if let Some(label) = weak_label.upgrade().and_then(|slot| slot.borrow().clone()) {
                label.set_text(next.label());
            }
            // Another quality is another file: the bytes on disk belong to the
            // old rendition, so the stream is dropped and started over.
            let mut stream = base.ui.detail.player.stream.borrow_mut();
            let had_stream = stream.is_some();
            crate::playback::stop(&mut stream);
            drop(stream);
            detail_state.borrow_mut().media = None;
            let had_file = video_view.info().is_some();
            if had_file {
                video_view.close();
            }
            // A video that is open, or one that is still downloading, is
            // refetched with the new quality.
            if (had_file || had_stream)
                && let Some(restart) = restart_hook.borrow().clone()
            {
                restart();
            }
        });
    }
    let actions = View::new(app).row().gap(3);
    actions.add(&quality_box);
    let status = Text::new(app, "").fg(theme.muted);
    status.visible(false);
    // The single event handler on the player reads these slots, so a re-render
    // swaps the widgets instead of adding another handler to the player.
    *ui.detail.player.play_label.borrow_mut() = Some(play_label);
    *ui.detail.player.status.borrow_mut() = Some(status.clone());

    let play_action = toggle(ctx);
    *ui.detail.player.play.borrow_mut() = Some(play_action.clone());
    *restart_hook.borrow_mut() = Some(play_action.clone());
    let play_once = play_action.clone();
    play_button.on_click(move |_cx, _event| {
        play_once();
    });

    Player {
        row: player_row,
        actions,
        status,
        known_length,
    }
}

/// Keep the play glyph and the status line in step with the player.
///
/// Registered once, when the player is created. It reads the current widgets
/// from the shared slots and keeps a `Weak` to the player, so re-rendering the
/// page neither adds handlers nor keeps the old page alive.
pub(super) fn watch(ctx: &DetailCtx) {
    let detail_state = ctx.detail.clone();
    let handles = ctx.ui.playback();
    let video_slot = Rc::downgrade(&ctx.ui.detail.player.video);
    let play_label = Rc::downgrade(&ctx.ui.detail.player.play_label);
    let status = Rc::downgrade(&ctx.ui.detail.player.status);
    ctx.video.clone().on_event(move |cx, event| match event {
        // `Time` fires at the player's frame rate. Only the events below need
        // the widgets, so a tick does not upgrade and clone them.
        VideoEvent::Play => {
            if let Some(label) = play_label.upgrade().and_then(|slot| slot.borrow().clone()) {
                label.set_text("\u{f04c}");
            }
        }
        VideoEvent::Pause => {
            if let Some(label) = play_label.upgrade().and_then(|slot| slot.borrow().clone()) {
                label.set_text("\u{f04b}");
            }
        }
        VideoEvent::Ended => {
            let Some(view) = video_slot.upgrade().and_then(|slot| slot.borrow().clone()) else {
                return;
            };
            let play_label = play_label.upgrade().and_then(|slot| slot.borrow().clone());
            let status = status.upgrade().and_then(|slot| slot.borrow().clone());
            // The player stops at the end of the file it opened. While the
            // download is still running that is not the end of the video,
            // only the end of what is on disk: reopen at the same position
            // once the next chunk has landed.
            let stream = handles.stream.borrow().clone();
            let partial = stream.as_ref().is_some_and(|it| !it.is_complete());
            if let (true, Some(stream)) = (partial, stream) {
                let at = view
                    .state()
                    .map(|state| state.current_time)
                    .unwrap_or_default();
                if let Some(label) = &play_label {
                    label.set_text("\u{f04c}");
                }
                if let Some(status) = &status {
                    status.set_text("缓冲中…");
                    status.visible(true);
                }
                let detail_state = detail_state.clone();
                let handles = handles.clone();
                // The callback outlives this call, so it keeps its own
                // handles.
                let next = stream.clone();
                crate::playback::when_more(cx.app(), &stream, move |cx, _met| {
                    if let Some(status) = &status {
                        status.visible(false);
                    }
                    open_stream(cx.app(), &view, &detail_state, &handles, &next, at);
                });
            } else {
                if let Some(label) = &play_label {
                    label.set_text("\u{f04b}");
                }
                // Nothing to say: the glyph goes back to play and that is the
                // whole sign that the video ended. A buffering line from the
                // last chunk is cleared with it.
                if let Some(status) = &status {
                    status.visible(false);
                }
                detail_state.borrow_mut().playing = false;
            }
        }
        VideoEvent::Error(error) => {
            if let Some(label) = play_label.upgrade().and_then(|slot| slot.borrow().clone()) {
                label.set_text("\u{f04b}");
            }
            if let Some(status) = status.upgrade().and_then(|slot| slot.borrow().clone()) {
                status.set_text(format!("播放失败：{error}"));
                status.visible(true);
            }
        }
        _ => {}
    });
}
