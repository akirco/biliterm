//! The player section of the detail page: the progress bar, the play button,
//! the quality picker, and the events that keep the glyph in step.
//!
//! The drawing is [`update_player`] and [`bar_width`]; opening a download in
//! the player is [`open_stream`] and the toggle that starts it.

use super::DetailCtx;
use crate::app::detail::DetailState;
use crate::cache::Cache;
use crate::format::clock;
use crate::model::page::{Page, PageRequest};
use crate::theme::ThemeExt;
use crate::ui::components::toast::notify_toast;
use crate::ui::state::{Action, DetailAction, DetailHook, PlaybackHandles};
use bili::BiliClient;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often the watch progress is reported while playing. Bilibili's web
/// player sends a heartbeat every 15 seconds.
const REPORT_INTERVAL: Duration = Duration::from_secs(15);

/// State of the playback history reporter: the last time progress was sent
/// and whether the player was playing on the previous tick.
struct HistoryReporter {
    client: BiliClient,
    cache: std::sync::Arc<Cache>,
    aid: i64,
    last_report: Option<Instant>,
    was_playing: bool,
}

impl HistoryReporter {
    /// Record the video in Bilibili's watch history while it plays: once when
    /// playback starts, every REPORT_INTERVAL, and once more when it stops so
    /// the saved position is the last one seen.
    fn tick(&mut self, cx: &mut Cx<'_>, cid: i64, playing: bool, seconds: i64) {
        let due = playing
            && self
                .last_report
                .is_none_or(|at| at.elapsed() >= REPORT_INTERVAL);
        let stopped = !playing && self.was_playing;
        if (due || stopped) && self.client.is_logged_in() {
            self.last_report = Some(Instant::now());
            let client = self.client.clone();
            let cache = self.cache.clone();
            let aid = self.aid;
            let future = async move {
                client
                    .history()
                    .report(aid, cid, seconds)
                    .await
                    .map_err(|error| error.to_string())
            };
            let _ = cx.app().spawn(future, move |_cx, result| {
                if let Ok(response) = result
                    && response.code == 0
                {
                    // The 历史 page caches its list: drop it so the next visit
                    // shows the video that was just watched.
                    for tab in [0, 1] {
                        cache.remove_page(&PageRequest {
                            page: Page::History,
                            page_no: 1,
                            keyword: String::new(),
                            tab,
                        });
                    }
                }
            });
        }
        self.was_playing = playing;
    }
}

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

    let cached_bar = ui.detail.bar.borrow().clone();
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
            *ui.detail.bar.borrow_mut() = Some((detail.bvid.clone(), fill.clone(), rest.clone()));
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
        let stream_watch = ui.detail.stream.clone();
        let cid_cell = ctx.cid.clone();
        let mut reporter = HistoryReporter {
            client: ctx.client.clone(),
            cache: ctx.cache.clone(),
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
        *ui.detail.timer.borrow_mut() = Some(timer);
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
    *ui.detail.quality_label.borrow_mut() = Some(quality_label.clone());
    {
        let restart_hook = restart_hook.clone();
        let weak = ctx.weak();
        let weak_label = Rc::downgrade(&ui.detail.quality_label);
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
            let mut stream = base.ui.detail.stream.borrow_mut();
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
    *ui.detail.play_label.borrow_mut() = Some(play_label);
    *ui.detail.status.borrow_mut() = Some(status.clone());

    let play_action = toggle(ctx);
    *ui.detail.play.borrow_mut() = Some(play_action.clone());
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
    let client = ctx.client.clone();
    let detail_state = ctx.detail.clone();
    let handles = ctx.ui.playback();
    let video_slot = Rc::downgrade(&ctx.ui.detail.video);
    let play_label = Rc::downgrade(&ctx.ui.detail.play_label);
    let status = Rc::downgrade(&ctx.ui.detail.status);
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
                let client = client.clone();
                let detail_state = detail_state.clone();
                let handles = handles.clone();
                // The callback outlives this call, so it keeps its own
                // handles.
                let next = stream.clone();
                crate::playback::when_more(cx.app(), &stream, move |cx, _met| {
                    if let Some(status) = &status {
                        status.visible(false);
                    }
                    open_stream(cx.app(), &client, &view, &detail_state, &handles, &next, at);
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

/// What the bar shows: the playback position, or the sweep that runs while
/// the video is still downloading.
#[derive(Clone, Copy)]
enum Bar {
    Position,
    Sweep(u64),
}

/// Draw the bar and the clock for one moment of playback.
///
/// Everything here takes the widgets and the numbers and leaves them changed,
/// so the layout can be exercised without a `VideoView` or a download.
fn update_player(
    filled: &Text,
    rest: &Text,
    label: &Text,
    position: Duration,
    duration: Duration,
    width: usize,
    bar: Bar,
) {
    let total = duration.as_secs_f64();
    let ratio = if total > 0.0 {
        (position.as_secs_f64() / total).clamp(0.0, 1.0)
    } else {
        0.0
    };
    match bar {
        Bar::Position => set_bar(filled, rest, ratio, width),
        Bar::Sweep(tick) => sweep_bar(filled, rest, width, tick),
    }
    label.set_text(format!("{} / {}", clock(position), clock(duration)));
}

/// The bar while the video is still downloading: the fill grows from the left
/// edge to the full width, then starts over. It shows that the video is on its
/// way without pretending to know how far along the download is.
fn sweep_bar(filled: &Text, rest: &Text, width: usize, tick: u64) {
    let width = width.min(400);
    if width == 0 {
        return;
    }
    // About six steps per pass, so one sweep takes a little over a second
    // whatever the bar's width is.
    let step = (width / 6).max(1) as u64;
    let steps = width as u64 / step + 1;
    let done = (tick % steps) * step;
    set_bar(filled, rest, done as f64 / width as f64, width);
}

/// The space the bar gets in the player row: the row minus the play button,
/// the time and the gaps. The time is measured by its widest form, so the
/// bar never pushes it onto a second line.
fn bar_width(row: &View, play: &View, time: &Text) -> usize {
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
fn set_bar(filled: &Text, rest: &Text, ratio: f64, width: usize) {
    let ratio = ratio.clamp(0.0, 1.0);
    let width = width.min(400);
    let done = (ratio * width as f64).round() as usize;
    filled.set_text("━".repeat(done));
    rest.set_text("─".repeat(width.saturating_sub(done)));
}

/// Open `stream` in the player as soon as enough of it is on disk, and keep
/// feeding it.
///
/// The player only opens finished files, so the download runs ahead in the
/// same file: the player opens it once the head start has landed, and if the
/// playback catches up with the download it is reopened at the same position
/// as soon as the next chunk is there. That is as close to streaming as a
/// file-based player gets.
fn open_stream(
    app: &App,
    client: &BiliClient,
    view: &VideoView,
    state: &Rc<RefCell<DetailState>>,
    handles: &PlaybackHandles,
    stream: &Arc<crate::playback::Stream>,
    from: Duration,
) {
    // A stream that was replaced — another video, another quality, a page the
    // user left — must not open anything.
    let current = handles.stream.borrow().clone();
    let current = current.is_some_and(|it| Arc::ptr_eq(&it, stream));
    if !current {
        return;
    }
    if stream.is_ready() {
        // Whether the player is already in the layout tree. The page only puts
        // it there once it has a file, so the first open has to ask for a
        // render: a detached player still plays its audio, which looks like a
        // video that never starts.
        let shown = view.info().is_some();
        match view.open(&stream.path) {
            Ok(info) => {
                let at = from.min(info.duration);
                if at > Duration::ZERO {
                    view.seek(at);
                }
                view.play();
                {
                    let mut state = state.borrow_mut();
                    state.playing = true;
                    state.media = Some(stream.path.clone());
                }
                if !shown {
                    let _ = handles.actions.send(Action::LoadPage);
                }
                return;
            }
            Err(error) => {
                // A file that is still being written may not demux yet; the
                // next chunk usually fixes that. A whole file that fails to
                // open is a real failure.
                if stream.is_complete() {
                    notify_toast(app, &handles.toast, &format!("播放失败：{error}"));
                    return;
                }
            }
        }
    } else if let Some(error) = stream.failed() {
        notify_toast(app, &handles.toast, &format!("下载失败：{error}"));
        return;
    }

    // Not enough on disk yet, or a file the demuxer cannot read yet: wait for
    // the next chunk and try again.
    let client = client.clone();
    let view = view.clone();
    let handles = handles.clone();
    let next = stream.clone();
    // The callback outlives this call, so it takes its own handles.
    let state = state.clone();
    crate::playback::when_more(app, stream, move |cx, met| {
        // The stream may have been replaced (another video, another quality,
        // or a page the user left). Nothing should be said or opened for a
        // stream that is no longer the current one.
        let current = handles.stream.borrow().clone();
        if !current.as_ref().is_some_and(|it| Arc::ptr_eq(it, &next)) {
            return;
        }
        // No chunk arrived and nothing failed either: the download stalled.
        // Retrying would wait another two minutes for the same nothing.
        if !met && next.failed().is_none() {
            notify_toast(cx.app(), &handles.toast, "下载停滞，稍后再试");
            return;
        }
        open_stream(cx.app(), &client, &view, &state, &handles, &next, from);
    });
}

/// The play/pause toggle. It also reopens the player at the current position
/// when a quality change swapped the file under it.
fn toggle(ctx: &DetailCtx) -> DetailAction {
    // The action is stored in the page and called from a widget handler, so
    // it must not own the context: a `WeakApp` keeps the tree free to drop.
    let weak = ctx.weak();
    let bvid = ctx.info.bvid.clone();
    let video = ctx.video.clone();
    let quality = ctx.quality.clone();
    let cid = ctx.cid.clone();
    Rc::new(move || {
        let Some(base) = weak.upgrade() else {
            return;
        };
        let state = &base.detail;
        let handles = base.ui.playback();
        // Toggle an open player first. The order matters: `close()` keeps a
        // play request alive, so a closed player still answers
        // `is_playing()`, and the quality change below would toggle straight
        // back into a pause instead of opening the new file.
        if video.info().is_some() {
            if video.is_playing() {
                video.pause();
                state.borrow_mut().playing = false;
            } else {
                video.play();
                state.borrow_mut().playing = true;
            }
            return;
        }
        if video.is_playing() {
            // A request left over from a close: the stream decides now.
            video.pause();
        }
        // Play from where the last player stopped: after a quality change the
        // new file continues at the same point.
        let from = state.borrow().position;
        // The download this page already started is reused, unless the quality
        // changed under it or it already failed: a failed one is started again,
        // and it resumes from the bytes on disk.
        let wanted = quality.get();
        let reuse = handles.stream.borrow().clone().filter(|stream| {
            stream.bvid == bvid
                && stream.cid == cid.get()
                && stream.quality == wanted.qn()
                && stream.failed().is_none()
        });
        let stream = match reuse {
            Some(stream) => stream,
            None => {
                crate::playback::stop(&mut handles.stream.borrow_mut());
                let stream = crate::playback::start(
                    &base.tui,
                    &base.client,
                    bvid.clone(),
                    cid.get(),
                    wanted.qn(),
                );
                *handles.stream.borrow_mut() = Some(stream.clone());
                stream
            }
        };
        // A fresh play keeps the player closed until the head start is on
        // disk. Without a word that looks like the key did nothing, so say
        // what is happening. Only the first play: a later buffer shows the
        // status line under the bar instead.
        if !stream.is_ready() && stream.failed().is_none() {
            let progress = stream.progress();
            let share = progress.ratio();
            let message = if share > 0.0 {
                format!("视频正在缓冲 {:.0}%", share * 100.0)
            } else {
                "视频正在缓冲".to_string()
            };
            notify_toast(&base.tui, &handles.toast, &message);
        }
        // The player opens as soon as the head start has landed and keeps
        // reading the same file as it grows.
        open_stream(
            &base.tui,
            &base.client,
            &video,
            state,
            &handles,
            &stream,
            from,
        );
    })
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
