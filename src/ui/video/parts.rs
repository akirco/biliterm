//! The 分P picker of a multi-part video.

use super::DetailCtx;
use opentui::prelude::*;
use std::time::Duration;

/// The parts of a multi-part video (分P), one clickable line each. The part
/// being played carries a highlight background; the text stays the normal
/// colour. Nothing for a single-part video.
pub(super) fn parts_list(ctx: &DetailCtx) -> Option<View> {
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
    let mut rows: Vec<(i64, View)> = Vec::new();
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
    switch_parts(ctx, &rows, highlight);
    Some(list)
}

/// Hover with a background that goes back to the highlight when the row is the
/// one playing, not to nothing.
fn hover_part(ctx: &DetailCtx, row: &View, cid: i64, highlight: Color) {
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
fn switch_parts(ctx: &DetailCtx, rows: &[(i64, View)], highlight: Color) {
    let weak = ctx.weak();
    let cid_cell = ctx.cid.clone();
    let detail_state = ctx.detail.clone();
    let video = ctx.video.clone();
    let rows = rows.to_vec();
    // One handler for the whole list: a click on any row switches to that
    // part, and the highlight moves with it before the player reopens.
    for (cid, row) in &rows {
        let cid = *cid;
        let weak = weak.clone();
        let cid_cell = cid_cell.clone();
        let detail_state = detail_state.clone();
        let video = video.clone();
        let rows = rows.clone();
        row.on_click(move |_cx, _event| {
            if cid_cell.get() == cid {
                return;
            }
            let Some(base) = weak.upgrade() else {
                return;
            };
            cid_cell.set(cid);
            {
                let mut state = detail_state.borrow_mut();
                state.part_cid = Some(cid);
                state.position = Duration::ZERO;
                state.media = None;
            }
            for (part, row) in &rows {
                row.bg(if *part == cid {
                    highlight
                } else {
                    Color::TRANSPARENT
                });
            }
            crate::playback::stop(&mut base.ui.detail.player.stream.borrow_mut());
            if video.info().is_some() {
                video.close();
            }
            let play = base.ui.detail.player.play.borrow().clone();
            if let Some(play) = play {
                play();
            }
        });
    }
}
