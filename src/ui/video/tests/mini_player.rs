use super::*;
use crate::model::page::{Page, Screen};
use crate::model::source::ContentId;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// The first cell of `symbol` in the frame.
fn find_cell(capture: &opentui::native::Capture, symbol: &str) -> Option<(u32, u32)> {
    for y in 0..capture.height {
        for x in 0..capture.width {
            if capture.cell(x, y).is_some_and(|cell| cell.symbol == symbol) {
                return Some((x, y));
            }
        }
    }
    None
}

/// A detail page with a video open and playing, backed by a cached detail so
/// returning to it needs no network.
fn playing_fixture(bvid: &str) -> (TestApp, App, ContentId) {
    playing_fixture_with(bvid, false)
}

fn playing_fixture_with(bvid: &str, filled: bool) -> (TestApp, App, ContentId) {
    let app = TestApp::new(120, 34);
    let (palette, mode) = if filled {
        (theme::palettes()[1], StyleMode::Filled)
    } else {
        (theme::palettes()[0], StyleMode::Border)
    };
    let ui = build(&app, palette.theme(mode), BorderStyle::Single);
    let client = BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Provider> = Arc::new(BiliProvider::new(&client));
    let ctx = App::new(&app, &client, crate::test_support::providers(backend), &ui);
    ctx.page.borrow_mut().enter(Screen::Video);
    let id = ContentId::bilibili(bvid, 1);
    let card = crate::model::Card {
        id: id.clone(),
        author_id: AuthorId::bilibili(3),
        title: "小窗测试视频".to_string(),
        author: "作者".to_string(),
        cover: String::new(),
        play: Some(1),
        duration: 60,
    };
    let mut detail = detail();
    detail.id = id.clone();
    detail.title = card.title.clone();
    ctx.cache.store_video(&detail);
    ctx.detail
        .borrow_mut()
        .open_video(card, Screen::List(Page::Download));
    render_video_detail(&ctx.view_context(), &detail);
    ctx.detail
        .borrow_mut()
        .playback_opened(PathBuf::from("test.mp4"));
    app.render();
    (app, ctx, id)
}

/// Leaving the detail page keeps the player, timer, and download running in
/// the mini window; clicking the window returns to the detail page with the
/// same player.
#[test]
fn leaving_a_playing_video_keeps_it_in_a_mini_window_and_click_returns() {
    let (app, ctx, id) = playing_fixture("BVminiOpen");
    let stream = Arc::new(crate::model::stream::Stream::test_stream(1, 4));
    *ctx.ui.detail.player.stream.borrow_mut() = Some(stream.clone());
    assert!(ctx.ui.detail.player.timer.borrow().is_some());

    ctx.close_video();
    app.render();
    assert_eq!(ctx.screen(), Screen::List(Page::Download));
    assert!(ctx.ui.mini_active());
    assert!(
        ctx.ui.detail.player.timer.borrow().is_some(),
        "the timer keeps ticking for the mini window"
    );
    assert!(
        ctx.ui
            .detail
            .player
            .stream
            .borrow()
            .as_ref()
            .is_some_and(|it| Arc::ptr_eq(it, &stream)),
        "the download keeps running"
    );
    app.render();
    let video = ctx.ui.detail.player.video.borrow().clone().expect("player");
    let rect = video.rect();
    app.click(
        (rect.screen_x + f64::from(rect.width) / 2.0) as u16,
        (rect.screen_y + f64::from(rect.height) / 2.0) as u16,
    );
    app.advance(Duration::ZERO);
    app.render();
    assert_eq!(ctx.screen(), Screen::Video);
    assert!(!ctx.ui.mini_active());
    assert!(ctx.ui.detail.player.video.borrow().is_some());
    let screen = app.render().text();
    assert!(screen.contains("小窗测试视频"), "{screen}");
    ctx.cache.remove_video(&id);
}

/// Leaving the detail page drops the widgets that belong to that render while
/// keeping the live player, its timer, and its download for the mini window.
#[test]
fn leaving_the_video_page_drops_the_page_widgets_but_keeps_the_player() {
    let (app, ctx, id) = playing_fixture("BVminiSlots");
    let stream = Arc::new(crate::model::stream::Stream::test_stream(1, 4));
    *ctx.ui.detail.player.stream.borrow_mut() = Some(stream);
    assert!(ctx.ui.detail.player.bar.borrow().is_some());
    assert!(ctx.ui.detail.player.play_label.borrow().is_some());
    assert!(ctx.ui.detail.player.quality_label.borrow().is_some());
    assert!(ctx.ui.detail.player.status.borrow().is_some());
    assert!(ctx.ui.detail.action_buttons.like_label.borrow().is_some());
    assert!(
        ctx.ui
            .detail
            .action_buttons
            .autoplay_related_label
            .borrow()
            .is_some()
    );
    assert!(ctx.ui.detail.content.info_col.borrow().is_some());
    assert!(ctx.ui.detail.content.comments_box.borrow().is_some());

    ctx.close_video();
    app.render();
    assert_eq!(ctx.screen(), Screen::List(Page::Download));
    assert!(ctx.ui.mini_active());
    assert!(ctx.ui.detail.player.bar.borrow().is_none());
    assert!(ctx.ui.detail.player.play_label.borrow().is_none());
    assert!(ctx.ui.detail.player.quality_label.borrow().is_none());
    assert!(ctx.ui.detail.player.status.borrow().is_none());
    assert!(ctx.ui.detail.action_buttons.like_label.borrow().is_none());
    assert!(
        ctx.ui
            .detail
            .action_buttons
            .autoplay_related_label
            .borrow()
            .is_none()
    );
    assert!(ctx.ui.detail.content.info_col.borrow().is_none());
    assert!(ctx.ui.detail.content.comments_box.borrow().is_none());
    assert!(ctx.ui.detail.content.related_panel.borrow().is_none());
    assert!(ctx.ui.detail.content.comment_input.borrow().is_none());
    assert!(ctx.ui.detail.player.video.borrow().is_some());
    assert!(ctx.ui.detail.player.timer.borrow().is_some());
    assert!(ctx.ui.detail.player.stream.borrow().is_some());
    ctx.cache.remove_video(&id);
}

/// Dragging the mini window moves it under the pointer without treating the
/// gesture as a click that returns to the detail page.
#[test]
fn dragging_the_mini_window_moves_it_without_returning_to_the_video() {
    let (app, ctx, id) = playing_fixture("BVminiDrag");
    let stream = Arc::new(crate::model::stream::Stream::test_stream(1, 4));
    *ctx.ui.detail.player.stream.borrow_mut() = Some(stream);
    ctx.close_video();
    app.render();
    let video = ctx.ui.detail.player.video.borrow().clone().expect("player");
    let before = video.rect();
    let from = (
        (before.screen_x + f64::from(before.width) / 2.0) as u16,
        (before.screen_y + f64::from(before.height) / 2.0) as u16,
    );
    let to = (from.0 - 15, from.1 - 4);
    app.drag(from, to);
    app.advance(Duration::ZERO);
    app.render();
    assert_eq!(
        ctx.screen(),
        Screen::List(Page::Download),
        "a drag must not open the detail page"
    );
    assert!(ctx.ui.mini_active());
    let after = video.rect();
    assert_eq!(
        after.screen_x,
        before.screen_x - 15.0,
        "the window should follow the pointer horizontally"
    );
    assert_eq!(
        after.screen_y,
        before.screen_y - 4.0,
        "the window should follow the pointer vertically"
    );

    let center = (
        (after.screen_x + f64::from(after.width) / 2.0) as u16,
        (after.screen_y + f64::from(after.height) / 2.0) as u16,
    );
    app.click(center.0, center.1);
    app.advance(Duration::ZERO);
    app.render();
    assert_eq!(ctx.screen(), Screen::Video, "a plain click still returns");
    ctx.cache.remove_video(&id);
}

/// The close button on the mini window stops the playback and hides it without
/// changing the page the user is browsing.
#[test]
fn the_mini_close_button_stops_the_player_and_stays_on_the_page() {
    let (app, ctx, id) = playing_fixture("BVminiClose");
    let stream = Arc::new(crate::model::stream::Stream::test_stream(1, 4));
    *ctx.ui.detail.player.stream.borrow_mut() = Some(stream);
    ctx.close_video();
    app.render();
    assert!(ctx.ui.mini_active());

    let capture = app.render();
    let (x, y) = find_cell(&capture, "✖").expect("close button");
    app.click(x as u16, y as u16);
    app.advance(Duration::ZERO);
    app.render();
    assert_eq!(ctx.screen(), Screen::List(Page::Download));
    assert!(!ctx.ui.mini_active());
    assert!(ctx.ui.detail.player.stream.borrow().is_none());
    assert!(ctx.ui.detail.player.timer.borrow().is_none());
    assert!(ctx.ui.detail.player.video.borrow().is_none());
    ctx.cache.remove_video(&id);
}

/// Opening another video from a page stops the old mini player and replaces
/// it instead of leaving two players running.
#[test]
fn opening_another_video_replaces_the_mini_player() {
    let (app, ctx, old) = playing_fixture("BVminiOld");
    let stream = Arc::new(crate::model::stream::Stream::test_stream(1, 4));
    *ctx.ui.detail.player.stream.borrow_mut() = Some(stream);
    ctx.close_video();
    app.render();
    assert!(ctx.ui.mini_active());

    let next = crate::model::Card {
        id: ContentId::bilibili("BVminiNext", 1),
        author_id: AuthorId::bilibili(3),
        title: "下一个视频".to_string(),
        author: "作者".to_string(),
        cover: String::new(),
        play: Some(1),
        duration: 60,
    };
    let mut next_detail = detail();
    next_detail.id = next.id.clone();
    next_detail.title = next.title.clone();
    ctx.cache.store_video(&next_detail);
    ctx.open_video(next.clone());
    app.render();
    assert!(!ctx.ui.mini_active());
    assert!(ctx.ui.detail.player.stream.borrow().is_none());
    assert_eq!(ctx.detail.borrow().video(), Some(next.id.clone()));
    ctx.cache.remove_video(&old);
    ctx.cache.remove_video(&next.id);
}

/// The mini window shows only the video: no border or padding leaves the
/// picture filling the whole frame in both styles.
#[test]
fn the_mini_fills_its_frame_with_the_video() {
    for filled in [false, true] {
        let bvid = if filled {
            "BVminiFilled"
        } else {
            "BVminiBorder"
        };
        let (app, ctx, id) = playing_fixture_with(bvid, filled);
        let video = ctx.ui.detail.player.video.borrow().clone().expect("player");
        ctx.close_video();
        app.render();
        let rect = video.rect();
        // 120x34: the 41x12 panel sits one cell from the right and bottom.
        assert_eq!(rect.screen_x, 78.0, "no left inset in filled={filled}");
        assert_eq!(rect.width, 41.0, "no right inset in filled={filled}");
        assert_eq!(rect.screen_y, 21.0, "no top inset in filled={filled}");
        assert_eq!(rect.height, 12.0, "no bottom inset in filled={filled}");
        ctx.cache.remove_video(&id);
    }
}
