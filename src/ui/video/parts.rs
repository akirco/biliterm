//! The 分P picker of a multi-part video.

use super::VideoPageCtx;
use crate::action::Action;
use opentui::prelude::*;
use std::rc::Rc;

/// The parts of a multi-part video (分P), one clickable line each. The part
/// being played carries a highlight background; the text stays the normal
/// colour. Nothing for a single-part video.
pub(super) fn parts_list(ctx: &VideoPageCtx<'_>) -> Option<View> {
    let detail = &ctx.info;
    if detail.parts.len() < 2 {
        return None;
    }
    let app = &ctx.tui;
    let theme = app.theme();
    let list = View::new(app).column();
    list.add(&Text::new(app, "分P").bold().fg(theme.muted));

    let current = ctx.cid.get();
    let (highlight, _) = crate::ui::style::hover_colors(theme);
    let mut rows: Vec<(i64, View)> = Vec::with_capacity(detail.parts.len());
    for part in &detail.parts {
        let name = crate::ui::format::clip(&format!("P{} {}", part.index, part.title), 24);
        let label = Text::new(app, name).fg(theme.foreground);
        let row = View::new(app).row().padding_x(1);
        row.add(&label);
        if part.cid == current {
            row.bg(highlight);
        }
        hover_part(ctx, &row, part.cid, highlight);
        rows.push((part.cid, row.clone()));
        list.add(&row);
    }
    let rows = Rc::new(rows);
    switch_parts(ctx, &rows, highlight);
    Some(list)
}

/// Hover with a background that goes back to the highlight when the row is the
/// one playing, not to nothing.
fn hover_part(ctx: &VideoPageCtx<'_>, row: &View, cid: i64, highlight: Color) {
    let cid_cell = ctx.cid.clone();
    let hover = crate::ui::style::hover_colors(ctx.tui.theme()).0;
    crate::ui::style::on_hover(row.clone(), &ctx.ui.hover, move |view, entered| {
        let background = if entered {
            hover
        } else if cid_cell.get() == cid {
            highlight
        } else {
            Color::TRANSPARENT
        };
        view.bg(background);
    });
}

/// Switch the player to another part: the old stream and player belong to the
/// previous part's file, so they are dropped and the new part starts at zero.
fn switch_parts(ctx: &VideoPageCtx<'_>, rows: &Rc<Vec<(i64, View)>>, highlight: Color) {
    let cid_cell = ctx.cid.clone();
    let video = ctx.video.clone();
    let action_sender = ctx.action_sender.clone();
    let playback = ctx.playback.clone();
    let stream_slot = ctx.ui.detail.player.stream.clone();
    let play = ctx.ui.detail.player.play.clone();
    // One handler for the whole list: a click on any row switches to that
    // part, and the highlight moves with it before the player reopens.
    for (cid, row) in rows.iter() {
        let cid = *cid;
        let cid_cell = cid_cell.clone();
        let video = video.clone();
        let action_sender = action_sender.clone();
        let playback = playback.clone();
        let stream_slot = stream_slot.clone();
        let play = play.clone();
        let rows = rows.clone();
        row.on_click(move |_cx, _event| {
            if cid_cell.get() == cid {
                return;
            }
            cid_cell.set(cid);
            for (part, row) in rows.iter() {
                row.bg(if *part == cid {
                    highlight
                } else {
                    Color::TRANSPARENT
                });
            }
            let _ = action_sender.send(Action::SelectPart(cid));
            playback.stop(&mut stream_slot.borrow_mut());
            if video.info().is_some() {
                video.close();
            }
            if let Some(play) = play.borrow().clone() {
                play();
            }
        });
    }
}
