//! The player section of the detail page: the progress bar, the play button,
//! the quality picker, and the events that keep the glyph in step.

mod bar;
mod playback;

use super::VideoPageCtx;
use crate::action::Action;
use crate::theme::ThemeExt;
use crate::ui::video::slots::{PlaybackBar, PlaybackHook};
use bar::{Bar, BarCache, bar_width, clock_label, update_player};
use opentui::prelude::*;
use playback::{open_stream, toggle};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// The parts of the player section the page places in its layout.
pub(super) struct Player {
    pub row: View,
    /// The part picker (分P), only for a video with more than one part.
    pub part_picker: View,
    pub status: Text,
}

/// Builds the progress bar, the play button, the quality picker and the
/// player events, and returns the pieces the page places.
pub(super) fn build(ctx: &VideoPageCtx<'_>) -> Player {
    let app = &ctx.tui;
    let theme = app.theme();
    let ui = ctx.ui.clone();
    let detail = &ctx.info;
    let video_view = ctx.video.clone();
    let quality = ctx.quality.clone();

    let cached_bar = ui.detail.player.bar.borrow().clone();
    let video_key = detail.id.clone();
    let (bar_fill, bar_rest) = match cached_bar {
        Some(bar) if bar.video == video_key => {
            bar.fill.fg(theme.accent);
            bar.rest.fg(theme.border);
            (bar.fill, bar.rest)
        }
        _ => {
            let fill = Text::new(app, "").fg(theme.accent);
            let rest = Text::new(app, "").fg(theme.border);
            *ui.detail.player.bar.borrow_mut() = Some(PlaybackBar {
                video: video_key,
                fill: fill.clone(),
                rest: rest.clone(),
            });
            (fill, rest)
        }
    };
    let start = video_view
        .state()
        .map(|state| state.current_time)
        .unwrap_or_default();
    let start_length = video_view
        .info()
        .map(|info| info.duration)
        .filter(|duration| *duration > Duration::ZERO)
        .unwrap_or(Duration::from_secs(detail.duration));
    let time_text = Text::new(app, clock_label(start, start_length)).fg(theme.muted);
    let play_button = View::new(app)
        .width(3)
        .height(1)
        .justify(Justify::Center)
        .align_items(Align::Center);
    let play_glyph = if video_view.is_playing() {
        "\u{f04c}"
    } else {
        "\u{f04b}"
    };
    let play_label = Text::new(app, play_glyph).fg(theme.foreground).width(1);
    play_button.add(&play_label);
    let hover_color = if !theme.is_filled() {
        theme.border
    } else {
        theme.highlight_bg
    };
    let play_button = super::controls::hover_button(play_button, hover_color, &ui.hover);
    crate::ui::components::attach_tip(&play_button, "播放/暂停", &ui.tooltip);
    let known_length = ui.detail.player.known_length.clone();
    known_length.set(detail.duration);
    let player_row = View::new(app).row().gap(1).height(1);
    player_row.add(&play_button);
    player_row.add(&bar_fill);
    player_row.add(&bar_rest);
    player_row.add(&time_text);

    // One timer drives the bar and reports the playback position to the
    // controller, which owns the watch-history heartbeat.
    {
        let bar_filled = bar_fill;
        let bar_empty = bar_rest;
        let time_text = time_text;
        let video_watch = video_view.clone();
        let row_watch = player_row.clone();
        let play_watch = play_button.clone();
        let length_watch = known_length;
        let stream_watch = ui.detail.player.stream.clone();
        let cid_cell = ctx.cid.clone();
        let position_watch = ctx.position.clone();
        let action_sender = ctx.action_sender.clone();
        let mut tick = 0u64;
        let mut bar_cache = BarCache::default();
        let timer = app.set_interval(Duration::from_millis(200), move |_cx| {
            let width = bar_width(&row_watch, &play_watch, &time_text);
            let known_length = Duration::from_secs(length_watch.get());
            let info = video_watch.info();
            let (position, length) = match &info {
                Some(info) => {
                    let length = if info.duration > Duration::ZERO {
                        info.duration
                    } else {
                        known_length
                    };
                    let position = video_watch
                        .state()
                        .map(|state| state.current_time)
                        .unwrap_or_default();
                    (position, length)
                }
                None => (Duration::ZERO, known_length),
            };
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
            update_player(
                &bar_filled,
                &bar_empty,
                &time_text,
                position,
                length,
                width,
                bar,
                &mut bar_cache,
            );
            tick = if buffering { tick.wrapping_add(1) } else { 0 };

            position_watch.set(position);
            let playing = info.is_some() && video_watch.is_playing();
            let _ = action_sender.send(Action::PlaybackTick {
                cid: cid_cell.get(),
                playing,
                position,
            });
        });
        *ui.detail.player.timer.borrow_mut() = Some(timer);
    }

    // The quality picker and the action icons share one row under the progress
    // bar. A plain text button: no border, just the quality.
    let restart_hook: PlaybackHook = Rc::new(RefCell::new(None));
    let quality_label = Text::new(app, quality.get().label()).fg(theme.foreground);
    let quality_box = View::new(app).padding_x(1);
    quality_box.add(&quality_label);
    let (hover_color, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(
        quality_box.clone(),
        hover_color,
        Color::TRANSPARENT,
        &ui.hover,
    );
    crate::ui::components::attach_tip(&quality_box, "切换清晰度", &ui.tooltip);
    *ui.detail.player.quality_label.borrow_mut() = Some(quality_label.clone());
    {
        let restart_hook = restart_hook.clone();
        let weak_label = ui.detail.player.quality_label.downgrade();
        let action_sender = ctx.action_sender.clone();
        let playback = ctx.playback.clone();
        let stream_slot = ui.detail.player.stream.clone();
        let video_for_click = video_view;
        quality_label.on_click(move |_cx, _event| {
            let next = quality.get().next();
            quality.set(next);
            let _ = action_sender.send(Action::SetQuality(next));
            if let Some(label) = weak_label.upgrade().and_then(|slot| slot.borrow().clone()) {
                label.set_text(next.label());
            }
            // Another quality is another file: the bytes on disk belong to the
            // old rendition, so the stream is dropped and started over.
            let mut stream = stream_slot.borrow_mut();
            let had_stream = stream.is_some();
            playback.stop(&mut stream);
            drop(stream);
            let had_file = video_for_click.info().is_some();
            if had_file {
                video_for_click.close();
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
    let part_picker = View::new(app).row().gap(3);
    part_picker.add(&quality_box);
    let status = Text::new(app, "").fg(theme.muted);
    status.visible(false);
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
        part_picker,
        status,
    }
}

/// Keep the play glyph and the status line in step with the player.
pub(super) fn watch(ctx: &VideoPageCtx<'_>) {
    let handles = ctx.ui.playback(&ctx.playback);
    let playback = ctx.playback.clone();
    let video_slot = ctx.ui.detail.player.video.downgrade();
    let play_label = ctx.ui.detail.player.play_label.downgrade();
    let status = ctx.ui.detail.player.status.downgrade();
    ctx.video.clone().on_event(move |cx, event| match event {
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
            let stream = handles.stream.borrow().clone();
            let partial = stream.as_ref().is_some_and(|it| !it.is_complete());
            if let (true, Some(stream)) = (partial, stream) {
                let start_position = view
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
                let handles = handles.clone();
                let next = stream.clone();
                let playback = playback.clone();
                playback.when_more(
                    cx.app(),
                    &stream,
                    Box::new(move |app, _met| {
                        if let Some(status) = &status {
                            status.visible(false);
                        }
                        open_stream(app, &view, &handles, &next, start_position);
                    }),
                );
            } else {
                if let Some(label) = &play_label {
                    label.set_text("\u{f04b}");
                }
                if let Some(status) = &status {
                    status.visible(false);
                }
                let _ = handles.action_sender.send(Action::PlaybackEnded);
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
