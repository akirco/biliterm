//! Headless detail-page tests: the page is drawn from the detail it was
//! handed, so a `TestApp` can render it with no network and no disk cache.

use super::*;
use crate::api::{Backend, BiliBackend};
use crate::model::VideoComment;
use crate::model::VideoPart;
use crate::model::page::Screen;
use crate::theme::{self, StyleMode};
use crate::ui::layouts::build;
use bili::BiliClient;
use opentui::testing::TestApp;
use std::sync::Arc;

fn detail() -> VideoDetail {
    VideoDetail {
        aid: 1,
        // A cid and a comment keep the page from asking for the extras,
        // which would need the network.
        cid: 2,
        bvid: "BV1xx411c7mD".to_string(),
        title: "一段测试视频".to_string(),
        author: "测试".to_string(),
        author_mid: 3,
        danmaku: "1".to_string(),
        cover: String::new(),
        desc: String::new(),
        play: "1".to_string(),
        like: "1".to_string(),
        coin: "1".to_string(),
        favorite: "1".to_string(),
        share: "1".to_string(),
        duration: 12 * 60 + 34,
        // A fixed publish time; the pane shows its date.
        pubdate: 1_700_000_000,
        parts: Vec::new(),
        following: false,
        comments: vec![VideoComment {
            author: "某人".to_string(),
            text: "顶".to_string(),
            time: "刚刚".to_string(),
            likes: "0".to_string(),
            reply_to: None,
            reply_count: 1,
            replies: vec![VideoComment {
                author: "路人".to_string(),
                text: "同感".to_string(),
                time: "刚刚".to_string(),
                likes: "0".to_string(),
                reply_to: Some("某人".to_string()),
                reply_count: 0,
                replies: Vec::new(),
            }],
        }],
    }
}

/// A video page on a headless app, with the state it needs to draw.
fn fixture() -> (TestApp, App) {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[0].theme(StyleMode::Border);
    let ui = build(&app, theme, StyleMode::Border);
    let client = BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Backend> = Arc::new(BiliBackend::new(&client));
    let ctx = App::new(&app, &client, backend, &ui);
    ctx.page.borrow_mut().screen = Screen::Video;
    (app, ctx)
}

/// The player row used to read `▶ 00:00 / 00:00` with no track until the
/// first play, because the length only arrived with the stream. The length
/// is in the detail now, so the row is a bar from the first frame.
#[test]
fn the_player_row_shows_a_track_and_the_length_before_playing() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    // A frame first, so the row has a width, then the tick that draws the
    // bar: the timer reads the width from the previous layout.
    app.render();
    app.advance(Duration::from_millis(300));
    let screen = app.render().text();
    println!("{screen}");

    assert!(
        screen.contains("00:00 / 12:34"),
        "the row should show the real length, not 00:00 / 00:00"
    );
    let row = screen
        .lines()
        .find(|line| line.contains("00:00 / 12:34"))
        .expect("player row");
    assert!(
        row.contains('─'),
        "the bar track should be drawn on entry: {row}"
    );
    assert!(
        !row.contains('━'),
        "nothing is played yet, so no part is filled: {row}"
    );

    // The bar is one row tall and the quality row sits one line under it, so
    // there is a single blank row between them: no second one from a clock
    // that wrapped onto a line of its own.
    let lines: Vec<&str> = screen.lines().collect();
    let bar = lines
        .iter()
        .position(|line| line.contains("00:00 / 12:34"))
        .expect("bar row");
    let buttons = lines
        .iter()
        .position(|line| line.contains("480P"))
        .expect("quality row");
    assert_eq!(buttons, bar + 2, "one blank row between bar and buttons");
}

/// The comment scroll box has to hang under the comments panel: left out of
/// the tree it draws nothing, which made every video look comment-less.
/// A reply names the author it answers, so the tree reads as a conversation.
#[test]
fn the_comments_tab_draws_the_comments() {
    let (app, ctx) = fixture();
    ctx.detail.borrow_mut().tab = crate::app::detail::DetailTab::Comments;
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    let screen = app.render().text();
    assert!(
        screen.contains("顶"),
        "the comment should be drawn: {screen}"
    );
    assert!(
        screen.contains("回复 @某人"),
        "the reply should name its parent: {screen}"
    );
}

/// The panes the live refresh patches are stored with the render, so an
/// action can find them after the page is drawn.
#[test]
fn a_render_stores_the_panes_the_live_refresh_patches() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    app.render();
    assert!(
        ctx.ui.detail.content.info_col.borrow().is_some(),
        "the info column should be stored"
    );
    assert!(
        ctx.ui.detail.content.comments_box.borrow().is_some(),
        "the comment list should be stored"
    );
}

/// The action row carries a watch-later button beside the counters.
#[test]
fn the_action_row_has_a_watch_later_button() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    let capture = app.render();
    assert!(
        capture.cells.iter().any(|cell| cell.symbol == "\u{f017}"),
        "the watch-later clock should be in the action row"
    );
}

/// The relation travels with the detail, so a page that was opened from the
/// cache still shows 已关注 instead of asking again.
#[test]
fn the_follow_button_reads_the_relation_from_the_detail() {
    let (app, ctx) = fixture();
    let mut detail = detail();
    detail.following = true;
    render_video_detail(&ctx, &detail, DetailLoad::Full);
    let screen = app.render().text();
    assert!(screen.contains("已关注"), "{screen}");

    ctx.ui.layout.content.clear();
    detail.following = false;
    render_video_detail(&ctx, &detail, DetailLoad::Full);
    let screen = app.render().text();
    assert!(screen.contains("关注"), "{screen}");
    assert!(!screen.contains("已关注"), "{screen}");
}

/// The buttons are toggles, so the page has to start them from the state
/// it kept for this video.
#[test]
fn the_action_buttons_start_from_the_known_state() {
    let (app, ctx) = fixture();
    ctx.detail.borrow_mut().actions.insert(
        "BV1xx411c7mD".to_string(),
        VideoActions {
            liked: true,
            coin: true,
            favorited: true,
            following: Some(true),
        },
    );

    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    let screen = app.render().text();
    assert!(screen.contains("已关注"), "{screen}");
    assert!(
        screen.contains('\u{f004}'),
        "the like icon should be filled: {screen}"
    );
    assert!(
        screen.contains('\u{f005}'),
        "the star should be filled: {screen}"
    );
}

/// A theme change re-renders the detail page. The bar used to be built
/// fresh and stayed empty until the next 200ms tick; now it is reused, so
/// the first frame after the re-render already shows the track.
#[test]
fn a_re_render_keeps_the_track_instead_of_blanking_it() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    app.render();
    app.advance(Duration::from_millis(300));
    app.render();

    // `render_loaded` clears the content before it re-renders, so the
    // page is replaced rather than stacked.
    ctx.ui.layout.content.clear();
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    let screen = app.render().text();
    let row = screen
        .lines()
        .find(|line| line.contains("00:00 / 12:34"))
        .expect("player row");
    // The box borders contribute a few `─`; the track is dozens.
    assert!(
        row.matches('─').count() > 20,
        "the track should still be there after a re-render: {row}"
    );
}
/// A video with more than one part lists them under the info text.
#[test]
fn a_multi_part_video_lists_the_parts() {
    let (app, ctx) = fixture();
    let mut detail = detail();
    detail.parts = vec![
        VideoPart {
            index: 1,
            title: "第一段".to_string(),
            cid: 2,
            duration: 60,
        },
        VideoPart {
            index: 2,
            title: "第二段".to_string(),
            cid: 3,
            duration: 90,
        },
    ];
    render_video_detail(&ctx, &detail, DetailLoad::Full);
    let screen = app.render().text();
    println!("{screen}");
    assert!(screen.contains("P1 第一段"), "{screen}");
    assert!(screen.contains("P2 第二段"), "{screen}");
}

/// A single-part video has nothing to list.
#[test]
fn a_single_part_video_lists_no_parts() {
    let (app, ctx) = fixture();
    let mut detail = detail();
    detail.parts = vec![VideoPart {
        index: 1,
        title: "唯一的段".to_string(),
        cid: 2,
        duration: 60,
    }];
    render_video_detail(&ctx, &detail, DetailLoad::Full);
    let screen = app.render().text();
    assert!(!screen.contains("唯一的段"), "{screen}");
}

/// The quality picker is clickable, so it has to answer the pointer.
#[test]
fn the_quality_picker_answers_the_pointer() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    let capture = app.render();
    let (x, y) = {
        let mut found = None;
        for y in 0..capture.height {
            let mut line = String::new();
            for x in 0..capture.width {
                line.push_str(
                    &capture
                        .cell(x, y)
                        .map(|c| c.symbol.clone())
                        .unwrap_or_default(),
                );
            }
            if let Some(at) = line.find("480P") {
                found = Some((at as u32, y));
                break;
            }
        }
        found.expect("quality label")
    };
    let before = capture.cell(x, y).expect("cell").bg;
    app.hover(x as u16 + 1, y as u16);
    let after = app.render().cell(x, y).expect("cell").bg;
    assert_ne!(before, after, "the picker should repaint under the pointer");
}

/// The action icons sit in the text colour until the recorded data says the
/// action was taken; only then do they light up in the accent.
#[test]
fn action_icons_light_up_only_when_the_data_says_so() {
    let (app, ctx) = fixture();
    let theme = ctx.tui.theme();
    let coin = "\u{ede8}";

    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    let capture = app.render();
    let icon = capture
        .cells
        .iter()
        .find(|cell| cell.symbol == coin)
        .expect("coin icon");
    assert_eq!(icon.fg, theme.foreground, "no coin recorded yet");

    ctx.detail.borrow_mut().actions.insert(
        "BV1xx411c7mD".to_string(),
        VideoActions {
            liked: true,
            coin: true,
            favorited: true,
            following: Some(true),
        },
    );
    ctx.ui.layout.content.clear();
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    let capture = app.render();
    let icon = capture
        .cells
        .iter()
        .find(|cell| cell.symbol == coin)
        .expect("coin icon");
    assert_eq!(icon.fg, theme.accent, "the coin was recorded");
}

/// A video with a hundred parts lists them under the info text, where the
/// scroll box can reach them.
#[test]
fn a_hundred_parts_are_listed_under_the_info() {
    let (app, ctx) = fixture();
    let mut detail = detail();
    detail.parts = (1..=110)
        .map(|index| VideoPart {
            index,
            title: format!("{index}.1 - 第{index}段"),
            cid: 1000 + index,
            duration: 60,
        })
        .collect();
    render_video_detail(&ctx, &detail, DetailLoad::Full);
    let screen = app.render().text();
    assert!(screen.contains("分P"), "the list needs a heading: {screen}");
    assert!(screen.contains("P1 "), "the first part should be there");
}

/// The part being played is marked with a highlight background, not with
/// highlighted text.
#[test]
fn the_playing_part_has_a_highlight_background() {
    let (app, ctx) = fixture();
    // A filled palette has a distinct highlight colour.
    let theme = theme::palettes()[1].theme(StyleMode::Filled);
    app.app().set_theme(theme);
    let mut detail = detail();
    detail.parts = vec![
        VideoPart {
            index: 1,
            title: "第一段".to_string(),
            cid: 2,
            duration: 60,
        },
        VideoPart {
            index: 2,
            title: "第二段".to_string(),
            cid: 3,
            duration: 90,
        },
    ];
    render_video_detail(&ctx, &detail, DetailLoad::Full);
    let capture = app.render();

    let (x, y) = find_part(&capture, "1").expect("P1");
    assert_eq!(
        capture.cell(x, y).expect("cell").bg,
        theme.highlight_bg,
        "the playing part should be highlighted"
    );
    let (x, y) = find_part(&capture, "2").expect("P2");
    assert_ne!(
        capture.cell(x, y).expect("cell").bg,
        theme.highlight_bg,
        "the other part should not be"
    );
}

/// The cell where the picker writes `P<n>`.
fn find_part(capture: &opentui::native::Capture, number: &str) -> Option<(u32, u32)> {
    for y in 0..capture.height {
        for x in 0..capture.width.saturating_sub(1) {
            let p = capture.cell(x, y).is_some_and(|cell| cell.symbol == "P");
            let n = capture
                .cell(x + 1, y)
                .is_some_and(|cell| cell.symbol == number);
            if p && n {
                return Some((x, y));
            }
        }
    }
    None
}

/// The counters sit two to a line, so the narrow info pane never wraps the
/// last one onto a line of its own.
#[test]
fn the_counters_sit_two_to_a_line() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    let screen = app.render().text();
    assert!(screen.contains("点赞 1 · 投币 1"), "{screen}");
    assert!(screen.contains("收藏 1 · 分享 1"), "{screen}");
    assert!(
        !screen.contains("投币 1 · 收藏 1"),
        "the counters should not be crowded onto one line: {screen}"
    );
}

/// The bvid line carries the publish time, so the id and the time read as one
/// pair of identifying facts.
#[test]
fn the_bvid_line_carries_the_publish_time() {
    let (app, ctx) = fixture();
    let detail = detail();
    render_video_detail(&ctx, &detail, DetailLoad::Full);
    let screen = app.render().text();
    let time = crate::format::format_datetime(detail.pubdate);
    assert!(
        screen.contains(&format!("{} · {time}", detail.bvid)),
        "the bvid line should carry the publish time: {screen}"
    );
}

/// Escape in the comment field gives up the focus, not the page.
#[test]
fn escape_blurs_the_comment_field_before_leaving_the_video() {
    let (app, ctx) = fixture();
    crate::event::install(&ctx, &ctx.ui.layout.nav);
    ctx.detail.borrow_mut().tab = crate::app::detail::DetailTab::Comments;
    render_video_detail(&ctx, &detail(), DetailLoad::Full);
    app.render();

    let input = ctx
        .ui
        .detail
        .content
        .comment_input
        .borrow()
        .clone()
        .expect("comment input");
    input.focus();

    app.press("escape");
    assert_eq!(
        ctx.page.borrow().screen,
        Screen::Video,
        "the first Escape should only blur the field"
    );

    app.press("escape");
    assert_ne!(
        ctx.page.borrow().screen,
        Screen::Video,
        "the second Escape should leave the video"
    );
}
