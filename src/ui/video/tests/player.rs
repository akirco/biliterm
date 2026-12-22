use super::*;
use crate::api::Answer;
use crate::model::{Card, Loaded, MessageLine};

/// The player row used to read `▶ 00:00 / 00:00` with no track until the
/// first play, because the length only arrived with the stream. The length
/// is in the detail now, so the row is a bar from the first frame.
#[test]
fn the_player_row_shows_a_track_and_the_length_before_playing() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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

/// The action row carries a watch-later button beside the counters.
#[test]
fn the_action_row_has_a_watch_later_button() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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
    render_video_detail(&ctx.view_context(), &detail, DetailLoad::Full);
    let screen = app.render().text();
    assert!(screen.contains("已关注"), "{screen}");

    ctx.ui.layout.content.clear();
    detail.following = false;
    render_video_detail(&ctx.view_context(), &detail, DetailLoad::Full);
    let screen = app.render().text();
    assert!(screen.contains("关注"), "{screen}");
    assert!(!screen.contains("已关注"), "{screen}");
}

/// The buttons are toggles, so the page has to start them from the state
/// it kept for this video.
#[test]
fn the_action_buttons_start_from_the_known_state() {
    let (app, ctx) = fixture();
    std::rc::Rc::make_mut(&mut ctx.detail.borrow_mut().actions).insert(
        ContentId::bilibili("BV1xx411c7mD", 1),
        VideoActions {
            liked: true,
            coin: true,
            favorited: true,
            following: Some(true),
        },
    );

    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
    app.render();
    app.advance(Duration::from_millis(300));
    app.render();

    // `render_loaded` clears the content before it re-renders, so the
    // page is replaced rather than stacked.
    ctx.ui.layout.content.clear();
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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

/// The quality picker is clickable, so it has to answer the pointer.
#[test]
fn the_quality_picker_answers_the_pointer() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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

    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
    let capture = app.render();
    let icon = capture
        .cells
        .iter()
        .find(|cell| cell.symbol == coin)
        .expect("coin icon");
    assert_eq!(icon.fg, theme.foreground, "no coin recorded yet");

    std::rc::Rc::make_mut(&mut ctx.detail.borrow_mut().actions).insert(
        ContentId::bilibili("BV1xx411c7mD", 1),
        VideoActions {
            liked: true,
            coin: true,
            favorited: true,
            following: Some(true),
        },
    );
    ctx.ui.layout.content.clear();
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
    let capture = app.render();
    let icon = capture
        .cells
        .iter()
        .find(|cell| cell.symbol == coin)
        .expect("coin icon");
    assert_eq!(icon.fg, theme.accent, "the coin was recorded");
}

/// The counters sit two to a line, so the narrow info pane never wraps the
/// last one onto a line of its own.
#[test]
fn the_counters_sit_two_to_a_line() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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
    render_video_detail(&ctx.view_context(), &detail, DetailLoad::Full);
    let screen = app.render().text();
    let time = crate::ui::format::format_datetime(detail.pubdate);
    assert!(
        screen.contains(&format!("{} · {time}", detail.id.display())),
        "the bvid line should carry the publish time: {screen}"
    );
}

/// Escape in the comment field gives up the focus, not the page.
#[test]
fn escape_blurs_the_comment_field_before_leaving_the_video() {
    let (app, ctx) = fixture();
    crate::event::install(&ctx, &ctx.ui.layout.nav);
    ctx.detail.borrow_mut().tab = crate::model::view::DetailTab::Comments;
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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

/// A provider with no optional actions, to prove the view hides controls and
/// the controller rejects commands before reaching the provider.
struct Restricted {
    coin_calls: Arc<std::sync::atomic::AtomicUsize>,
}

impl Provider for Restricted {
    fn source(&self) -> crate::model::provider::Source {
        crate::model::provider::Source::YouTube
    }

    fn capabilities(&self) -> crate::model::provider::Capabilities {
        crate::model::provider::Capabilities {
            like: false,
            coin: false,
            favorite: false,
            follow: false,
            watch_later: false,
            comments: false,
            hot_search: false,
            external_play: false,
            history_report: false,
            messages: false,
            ..crate::model::provider::Capabilities::bilibili()
        }
    }

    fn page(
        &self,
        _page: crate::model::page::Page,
        _page_no: u32,
        _keyword: String,
        _tab: usize,
    ) -> Answer<Loaded> {
        Box::pin(async { Err(crate::api::ApiError::Message("unsupported".into())) })
    }

    fn user(&self, _author: AuthorId) -> Answer<Loaded> {
        Box::pin(async { Err(crate::api::ApiError::Message("unsupported".into())) })
    }

    fn user_videos(&self, _author: AuthorId, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(async { Err(crate::api::ApiError::Message("unsupported".into())) })
    }

    fn folder_items(&self, _media_id: i64, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(async { Err(crate::api::ApiError::Message("unsupported".into())) })
    }

    fn messages(&self, _talker: i64) -> Answer<Vec<MessageLine>> {
        Box::pin(async { Err(crate::api::ApiError::Message("unsupported".into())) })
    }

    fn coin(&self, _id: ContentId) -> Answer<()> {
        self.coin_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Box::pin(std::future::ready(Ok(())))
    }
}

fn restricted_fixture() -> (TestApp, App, Arc<std::sync::atomic::AtomicUsize>) {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[0].theme(StyleMode::Border);
    let ui = build(&app, theme, StyleMode::Border, BorderStyle::Single);
    let client = BiliClient::builder().build().expect("client");
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let provider: Arc<dyn Provider> = Arc::new(Restricted {
        coin_calls: calls.clone(),
    });
    let ctx = App::new(
        &app,
        &client,
        std::rc::Rc::new(crate::api::Providers::single(provider)),
        &ui,
    );
    ctx.page.borrow_mut().screen = Screen::Video;
    (app, ctx, calls)
}

#[test]
fn unsupported_controls_are_left_out_of_the_video_page() {
    let (app, ctx, _) = restricted_fixture();
    let mut detail = detail();
    detail.following = true;
    render_video_detail(&ctx.view_context(), &detail, DetailLoad::Full);
    let screen = app.render().text();
    assert!(screen.contains("信息"), "{screen}");
    assert!(
        !screen.contains("评论"),
        "comments are unsupported: {screen}"
    );
    assert!(
        !screen.contains("已关注"),
        "the follow control is unsupported: {screen}"
    );
    assert!(
        !screen.contains('\u{ede8}'),
        "coin is unsupported: {screen}"
    );
    assert!(
        !screen.contains('\u{f08a}'),
        "like is unsupported: {screen}"
    );
    assert!(
        !screen.contains('\u{f006}'),
        "favorite is unsupported: {screen}"
    );
    assert!(
        !screen.contains('\u{f017}'),
        "watch later is unsupported: {screen}"
    );
    assert!(!screen.contains('\u{f144}'), "mpv is unsupported: {screen}");
}

#[test]
fn controller_rejects_commands_the_provider_does_not_support() {
    let (app, ctx, coin_calls) = restricted_fixture();
    let _ = ctx.ui.actions.send(crate::ui::state::Action::Coin {
        video: std::sync::Arc::new(ContentId::bilibili("BV1xx411c7mD", 1)),
    });
    let _ = ctx
        .ui
        .actions
        .send(crate::ui::state::Action::SubmitSearch("x".into()));
    app.render();
    assert_eq!(
        coin_calls.load(std::sync::atomic::Ordering::Relaxed),
        0,
        "the controller must not call the provider for an unsupported action"
    );
    // The coin action is rejected by capability before it reaches the provider;
    // submit search has no matching page capability and is rejected too.
    let screen = app.render().text();
    assert!(
        screen.contains("当前数据源不支持该操作"),
        "the rejection reaches the view: {screen}"
    );
    // The search page itself is unsupported for this provider.
    ctx.go_to(crate::model::page::Page::Messages);
    assert_eq!(
        ctx.page.borrow().screen,
        Screen::Video,
        "an unsupported page is not entered"
    );
}
