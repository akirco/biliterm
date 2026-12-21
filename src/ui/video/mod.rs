mod actions;
mod extras;
mod player;
mod tabs;

use tabs::fill_video_comments;

use crate::App;
use crate::app::detail::{DetailLoad, VideoActions};
use crate::model::VideoDetail;
use crate::quality::QualityCell;
use crate::ui::layouts::detail;
use opentui::native::ImageFit;
use opentui::prelude::*;
use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Everything the video page's regions share: the app handles, plus the
/// widgets and the state of the video on screen.
///
/// It derefs to [`App`], so a region reads `ctx.tui` and `ctx.detail` like any
/// other caller and only the page-local fields are new.
#[derive(Clone)]
pub(super) struct DetailCtx {
    base: App,
    pub info: VideoDetail,
    pub known: VideoActions,
    pub video: VideoView,
    pub quality: Arc<QualityCell>,
    pub cid: Rc<Cell<i64>>,
}

impl Deref for DetailCtx {
    type Target = App;

    fn deref(&self) -> &App {
        &self.base
    }
}

pub(crate) fn render_video_detail(ctx: &App, detail: &VideoDetail, load: DetailLoad) {
    let app = &ctx.tui;
    let client = &ctx.client;
    let ui = &ctx.ui;

    // Drop the previous page's bar timer before starting a new one.
    if let Some(timer) = ui.detail.timer.borrow_mut().take() {
        app.cancel_timer(timer);
    }

    let theme = app.theme();
    // What the user already did on this video: every action button toggles,
    // so it needs to know the state it starts from. The follow state also
    // comes from the detail, so a cached page shows 已关注 without a request.
    let known_actions = ctx
        .detail
        .borrow()
        .actions
        .get(&detail.bvid)
        .copied()
        .unwrap_or(VideoActions {
            following: Some(detail.following),
            ..Default::default()
        });
    // The cid arrives with the background data; the play button reads it here.
    // A part the user picked is kept in the state, so a re-render plays the
    // same part instead of dropping back to the first.
    let selected_cid = ctx.detail.borrow().part_cid.unwrap_or(detail.cid);
    let cid_cell = Rc::new(Cell::new(selected_cid));

    let comments_box = View::new(app).column().gap(1);
    // The page was rendered from a complete detail, so its comments are
    // already in hand.
    fill_video_comments(&comments_box, app, Ok(detail.comments.clone()), &ui.hover);

    // One player for the whole page: a re-render re-uses it, so the playback
    // is not restarted and no second player starts playing the same file.
    let existing_player = ui.detail.video.borrow().clone();
    let created = existing_player.is_none();
    let video_view = match existing_player {
        Some(player) => player,
        None => {
            let player = VideoView::new(app)
                .grow(1.0)
                .fit(ImageFit::Contain)
                .audio(true)
                .muted(false);
            *ui.detail.video.borrow_mut() = Some(player.clone());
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
    let restore = ctx.detail.borrow().media.clone();
    let was_playing = ctx.detail.borrow().playing;
    let restore_position = ctx.detail.borrow().position;
    // The quality the stream is fetched with. Reused from the state, so a
    // re-render (theme change, action button, first play) keeps the user's
    // choice instead of dropping back to the default.
    let quality = Arc::new(QualityCell::new(ctx.detail.borrow().quality));

    // The page's shared context: every region takes this instead of the five
    // handles it used to clone one by one.
    let page_ctx = DetailCtx {
        base: ctx.clone(),
        info: detail.clone(),
        known: known_actions,
        video: video_view.clone(),
        quality,
        cid: cid_cell,
    };
    let top = actions::top_bar(&page_ctx);
    let frame = detail::build(app, theme, &top);
    let cover_box = &frame.cover_box;

    if !player_has_file {
        cover_box.add(&image);
    }
    if !detail.cover.is_empty() && !player_has_file {
        let url = detail.cover.clone();
        let client = client.clone();
        let future = async move {
            client
                .get_bytes(&url)
                .await
                .map_err(|error| error.to_string())
        };
        let _ = app.spawn(future, move |_cx, result| {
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
    player.actions.add(&actions::buttons(&page_ctx));
    cover_box.add(&player.row);

    tabs::build(&page_ctx, &comments_box, &frame.side);
    // The panes that the live refresh patches in place after an action. They
    // are re-stored on every render, so they always point at the widgets on
    // screen.
    *ui.detail.info_col.borrow_mut() = Some(frame.side.info_col.clone());
    *ui.detail.comments_box.borrow_mut() = Some(comments_box.clone());
    cover_box.add(&player.actions);
    cover_box.add(&player.status);

    // The player keeps the file it had open. When it has none yet, the file
    // that a download left behind is opened and the playback continues where
    // it stopped.
    if !player_has_file {
        if let Some(path) = restore {
            cover_box.clear();
            cover_box.add(&video_view);
            cover_box.add(&player.row);
            cover_box.add(&player.actions);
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
                cover_box.add(&player.actions);
                cover_box.add(&player.status);
                let mut detail_state = ctx.detail.borrow_mut();
                detail_state.media = None;
                detail_state.playing = false;
            }
        }
    } else {
        // The player is already playing: it takes the place of the cover.
        cover_box.clear();
        cover_box.add(&video_view);
        cover_box.add(&player.row);
        cover_box.add(&player.actions);
        cover_box.add(&player.status);
    }
    // The tabs have already pointed the arrow keys at the pane they show.
    ui.layout.content.add(&frame.outer);

    // A detail that came back from the disk cache already carries the cid and
    // the comments; only a detail seeded from a card still needs the
    // background fetch. The caller says which one it handed over.
    if load == DetailLoad::Seed {
        extras::spawn(
            &page_ctx,
            &frame.side.info_col,
            &comments_box,
            &player.known_length,
        );
    }
}

#[cfg(test)]
mod tests;
