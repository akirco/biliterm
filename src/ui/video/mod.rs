mod comments;
mod controls;
mod info;
mod parts;
mod player;
mod related;
mod slots;
mod tabs;

pub(crate) use comments::fill_video_comments;
pub(crate) use controls::paint_flag;
pub(crate) use info::fill_video_info;
pub(crate) use related::fill_video_related;
pub(crate) use slots::{DetailSlots, VideoSeed};

use crate::action::Action;
use crate::model::VideoDetail;
use crate::model::interaction::VideoActions;
use crate::model::source::{AuthorId, ContentId};
use crate::quality::QualityCell;
use crate::ui::context::ViewContext;
use crate::ui::layouts::detail;
use opentui::native::ImageFit;
use opentui::prelude::*;
use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Everything the video page's regions share: the view context, plus the
/// widgets and the state of the video on screen.
pub(crate) struct VideoPageCtx<'a> {
    pub base: ViewContext,
    pub info: &'a VideoDetail,
    /// The video and author ids shared by every action closure, so building
    /// the controls does not clone the id for each button.
    pub video_id: Arc<ContentId>,
    pub author_id: Arc<AuthorId>,
    pub known: VideoActions,
    pub video: VideoView,
    pub quality: Rc<QualityCell>,
    pub cid: Rc<Cell<i64>>,
    /// The playback position shared with the toggle closure.
    pub position: Rc<Cell<Duration>>,
}

impl Deref for VideoPageCtx<'_> {
    type Target = ViewContext;

    fn deref(&self) -> &ViewContext {
        &self.base
    }
}

pub(crate) fn render_video_detail(ctx: &ViewContext, detail: &VideoDetail) {
    let app = &ctx.tui;
    let ui = &ctx.ui;
    // Returning from the mini window: the page takes the player back.
    ui.mini.hide();

    // Drop the previous page's bar timer before starting a new one.
    if let Some(timer) = ui.detail.player.timer.borrow_mut().take() {
        app.cancel_timer(timer);
    }

    let theme = app.theme();
    // What the user already did on this video: every action button toggles,
    // so it needs to know the state it starts from. The follow state also
    // comes from the detail, so a cached page shows 已关注 without a request.
    let known_actions = ctx
        .detail
        .video_actions
        .get(&detail.id)
        .copied()
        .unwrap_or(VideoActions {
            following: Some(detail.following),
            ..Default::default()
        });
    // The cid arrives with the background data; the play button reads it here.
    // A part the user picked is kept in the state, so a re-render plays the
    // same part instead of dropping back to the first.
    let selected_cid = ctx.detail.part_cid.unwrap_or(detail.cid);
    let cid_cell = ui.detail.player.cid.clone();
    cid_cell.set(selected_cid);

    let comments_box = View::new(app).column().gap(1);
    // The page was rendered from a complete detail, so its comments are
    // already in hand.
    fill_video_comments(
        &comments_box,
        app,
        Ok(detail.comments.as_slice()),
        &ui.hover,
    );

    // One player for the whole page: a re-render re-uses it, so the playback
    // is not restarted and no second player starts playing the same file.
    let existing_player = ui.detail.player.video.borrow().clone();
    let created = existing_player.is_none();
    let video_view = match existing_player {
        Some(player) => player,
        None => {
            let player = VideoView::new(app)
                .grow(1.0)
                .fit(ImageFit::Contain)
                .audio(true)
                .muted(ctx.detail.muted)
                .volume(ctx.detail.volume);
            *ui.detail.player.video.borrow_mut() = Some(player.clone());
            player
        }
    };
    let player_has_file = video_view.info().is_some();
    let image = ImageView::new(app).grow(1.0).fit(ImageFit::Cover);
    // A clone kept for the restore-failure path: the async fetch below moves
    // the original into its callback.
    let cover_image = image.clone();
    // A re-render (a theme change) builds a new player, so it picks the file
    // the old one had open and keeps playing it.
    let restore = ctx.detail.media.clone();
    let was_playing = ctx.detail.playing;
    let restore_position = ctx.detail.position;
    let position_cell = Rc::new(Cell::new(restore_position));
    // The quality the stream is fetched with. Reused from the state, so a
    // re-render (theme change, action button, first play) keeps the user's
    // choice instead of dropping back to the default.
    let quality = Rc::new(QualityCell::new(ctx.detail.quality));

    // The page's shared context: every region takes this instead of the five
    // handles it used to clone one by one.
    let page_ctx = VideoPageCtx {
        base: ctx.clone(),
        info: detail,
        video_id: Arc::new(detail.id.clone()),
        author_id: Arc::new(detail.author_id.clone()),
        known: known_actions,
        video: video_view.clone(),
        quality,
        cid: cid_cell,
        position: position_cell,
    };
    let top = controls::top_bar(&page_ctx);
    let frame = detail::build(app, theme, &top, ctx.ui.appearance.border());
    let cover_box = &frame.cover_box;

    if !player_has_file {
        cover_box.add(&image);
    }
    if !detail.cover.is_empty() && !player_has_file {
        ctx.covers.load(detail.cover.clone(), move |result| {
            if let Ok(bytes) = result {
                let _ = image.load(&bytes);
            }
        });
    }

    let player = player::build(&page_ctx);
    if created {
        // One handler per player, not one per render: the page re-renders on
        // theme changes and loads, and the handler must not pile up.
        player::watch(&page_ctx);
    }
    player.part_picker.add(&controls::buttons(&page_ctx));
    cover_box.add(&player.row);

    tabs::build(&page_ctx, &comments_box, &frame.side);
    // The panes that the live refresh patches in place after an action. They
    // are re-stored on every render, so they always point at the widgets on
    // screen.
    *ui.detail.content.info_col.borrow_mut() = Some(frame.side.info_col.clone());
    *ui.detail.content.comments_box.borrow_mut() = Some(comments_box);
    *ui.detail.content.related_panel.borrow_mut() = Some(frame.side.related_panel.clone());
    cover_box.add(&player.part_picker);
    cover_box.add(&player.status);

    // The player keeps the file it had open. When it has none yet, the file
    // that a download left behind is opened and the playback continues where
    // it stopped.
    if !player_has_file {
        if let Some(path) = restore {
            cover_box.clear();
            cover_box.add(&video_view);
            cover_box.add(&player.row);
            cover_box.add(&player.part_picker);
            cover_box.add(&player.status);
            if video_view.open(&path).is_ok() {
                if restore_position > Duration::ZERO {
                    video_view.seek(restore_position);
                }
                if was_playing {
                    video_view.play();
                }
            } else {
                // A file that will not open must not leave a blank cover: put
                // the image back and forget the unusable media, so the next
                // play starts a fresh download.
                cover_box.clear();
                cover_box.add(&cover_image);
                cover_box.add(&player.row);
                cover_box.add(&player.part_picker);
                cover_box.add(&player.status);
                ctx.send(Action::ClearPlayback);
            }
        }
    } else {
        // The player is already playing: it takes the place of the cover.
        cover_box.clear();
        cover_box.add(&video_view);
        cover_box.add(&player.row);
        cover_box.add(&player.part_picker);
        cover_box.add(&player.status);
    }
    // The tabs have already pointed the arrow keys at the pane they show.
    ui.layout.content.add(&frame.outer);

    // A detail seeded from a card still needs the background fetch; the
    // controller starts it after this render returns.
}

#[cfg(test)]
mod tests;
