use super::*;
use crate::domain::model::page::Page;
use crate::domain::model::view::Flag;
use crate::domain::model::{Card, Loaded, MessageLine};
use crate::infra::api::Answer;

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

/// Record every action button as already used for the test video.
fn remember_all_actions(ctx: &App) {
    let video = ContentId::bilibili("BV1xx411c7mD", 1);
    for flag in [Flag::Liked, Flag::Coined, Flag::Favorited, Flag::Following] {
        ctx.record_video_action(&video, flag, true);
    }
}

/// The player row used to read `▶ 00:00 / 00:00` with no track until the
/// first play, because the length only arrived with the stream. The length
/// is in the detail now, so the row is a bar from the first frame.
#[test]
fn the_player_row_shows_a_track_and_the_length_before_playing() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail());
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
        .position(|line| line.contains("1080P"))
        .expect("quality row");
    assert_eq!(buttons, bar + 2, "one blank row between bar and buttons");
}

/// The action row carries a watch-later button beside the counters.
#[test]
fn the_action_row_has_a_watch_later_button() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail());
    let capture = app.render();
    assert!(
        capture.cells.iter().any(|cell| cell.symbol == "\u{f017}"),
        "the watch-later clock should be in the action row"
    );
}

/// The autoplay toggle starts off and flips its switch glyph and state when
/// clicked.
#[test]
fn the_autoplay_toggle_starts_off_and_switches_on_when_clicked() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail());
    let capture = app.render();
    let off = "\u{f204}";
    let on = "\u{f205}";
    let (x, y) = find_cell(&capture, off).expect("the autoplay toggle should be off by default");
    assert!(find_cell(&capture, on).is_none(), "{:?}", capture.text());
    assert!(!ctx.detail.borrow().autoplay_related());

    app.click(x as u16, y as u16);
    app.advance(Duration::ZERO);
    assert!(ctx.detail.borrow().autoplay_related());
    let capture = app.render();
    assert!(find_cell(&capture, on).is_some());
    assert!(find_cell(&capture, off).is_none());

    let (x, y) = find_cell(&capture, on).expect("the autoplay toggle should be on");
    app.click(x as u16, y as u16);
    app.advance(Duration::ZERO);
    assert!(!ctx.detail.borrow().autoplay_related());
}

/// The volume button toggles mute on click, and the wheel over it changes
/// the gain in 10% steps while the tooltip follows along.
#[test]
fn the_volume_button_mutes_on_click_and_turns_with_the_wheel() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail());
    let capture = app.render();
    let (x, y) = find_cell(&capture, "\u{f028}").expect("full volume icon");
    assert_eq!(ctx.detail.borrow().view().volume, 1.0);
    assert!(!ctx.detail.borrow().view().muted);

    app.click(x as u16, y as u16);
    app.advance(Duration::ZERO);
    assert!(ctx.detail.borrow().view().muted);
    let capture = app.render();
    assert!(find_cell(&capture, "\u{f026}").is_some(), "muted icon");
    assert!(find_cell(&capture, "\u{f028}").is_none());

    let (x, y) = find_cell(&capture, "\u{f026}").expect("muted icon");
    app.click(x as u16, y as u16);
    app.advance(Duration::ZERO);
    assert!(!ctx.detail.borrow().view().muted);

    // The pointer is over the button: the wheel steps the gain, and the tip
    // shows the new value.
    app.hover(x as u16, y as u16);
    app.scroll(x as u16, y as u16, false);
    app.advance(Duration::ZERO);
    assert_eq!(
        ctx.detail.borrow().view().volume,
        1.0,
        "the gain caps at 100%"
    );
    app.scroll(x as u16, y as u16, true);
    app.advance(Duration::ZERO);
    assert!((ctx.detail.borrow().view().volume - 0.9).abs() < 1e-4);
    let screen = app.render().text();
    assert!(
        screen.contains("音量：90%"),
        "the tooltip should follow the wheel: {screen}"
    );
    for _ in 0..5 {
        app.scroll(x as u16, y as u16, true);
        app.advance(Duration::ZERO);
    }
    assert!((ctx.detail.borrow().view().volume - 0.4).abs() < 1e-4);
    let capture = app.render();
    assert!(find_cell(&capture, "\u{f027}").is_some(), "low volume icon");
}

/// A finished video opens the next related video when autoplay is on, and
/// stays put when it is off.
#[test]
fn autoplay_opens_the_next_related_video_only_when_enabled() {
    let (app, ctx, _) = restricted_fixture();
    let current = Card {
        id: ContentId::bilibili("BVcurrent", 1),
        author_id: AuthorId::bilibili(3),
        title: "当前视频".to_string(),
        author: "作者".to_string(),
        cover: String::new(),
        play: Some(1),
        duration: 60,
    };
    let next = Card {
        id: ContentId::bilibili("BVnext", 1),
        author_id: AuthorId::bilibili(3),
        title: "下一相关".to_string(),
        author: "作者".to_string(),
        cover: String::new(),
        play: Some(1),
        duration: 60,
    };
    let mut detail = detail();
    detail.id = current.id.clone();
    detail.related = vec![Arc::new(next.clone())];
    ctx.detail
        .borrow_mut()
        .open_video(current.clone(), Screen::List(Page::Recommend));
    ctx.page
        .borrow_mut()
        .remember_loaded(std::rc::Rc::new(Loaded::Video(Box::new(detail))));

    assert!(!ctx.detail.borrow().autoplay_related());
    crate::app::actions::video::playback_ended(&ctx);
    assert_eq!(
        ctx.detail.borrow().video(),
        Some(current.id),
        "autoplay is off by default"
    );

    ctx.detail.borrow_mut().set_autoplay_related(true);
    crate::app::actions::video::playback_ended(&ctx);
    assert_eq!(ctx.detail.borrow().video(), Some(next.id));
    let screen = app.render().text();
    // The id stays visible even when the failed stream toast covers the title.
    assert!(screen.contains("BVnext"), "{screen}");
}

/// The relation travels with the detail, so a page that was opened from the
/// cache still shows 已关注 instead of asking again.
#[test]
fn the_follow_button_reads_the_relation_from_the_detail() {
    let (app, ctx) = fixture();
    let mut detail = detail();
    detail.following = true;
    render_video_detail(&ctx.view_context(), &detail);
    let screen = app.render().text();
    assert!(screen.contains("已关注"), "{screen}");

    ctx.ui.layout.content.clear();
    detail.following = false;
    render_video_detail(&ctx.view_context(), &detail);
    let screen = app.render().text();
    assert!(screen.contains("关注"), "{screen}");
    assert!(!screen.contains("已关注"), "{screen}");
}

/// The buttons are toggles, so the page has to start them from the state
/// it kept for this video.
#[test]
fn the_action_buttons_start_from_the_known_state() {
    let (app, ctx) = fixture();
    remember_all_actions(&ctx);

    render_video_detail(&ctx.view_context(), &detail());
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
    render_video_detail(&ctx.view_context(), &detail());
    app.render();
    app.advance(Duration::from_millis(300));
    app.render();

    // `render_loaded` clears the content before it re-renders, so the
    // page is replaced rather than stacked.
    ctx.ui.layout.content.clear();
    render_video_detail(&ctx.view_context(), &detail());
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
    render_video_detail(&ctx.view_context(), &detail());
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
            if let Some(at) = line.find("1080P") {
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

    render_video_detail(&ctx.view_context(), &detail());
    let capture = app.render();
    let icon = capture
        .cells
        .iter()
        .find(|cell| cell.symbol == coin)
        .expect("coin icon");
    assert_eq!(icon.fg, theme.foreground, "no coin recorded yet");

    remember_all_actions(&ctx);
    ctx.ui.layout.content.clear();
    render_video_detail(&ctx.view_context(), &detail());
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
    render_video_detail(&ctx.view_context(), &detail());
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
    render_video_detail(&ctx.view_context(), &detail);
    let screen = app.render().text();
    let time = crate::ui::format::date_time(detail.pubdate);
    assert!(
        screen.contains(&format!("{} · {time}", detail.id.display())),
        "the bvid line should carry the publish time: {screen}"
    );
}

/// Escape in the comment field gives up the focus, not the page.
#[test]
fn escape_blurs_the_comment_field_before_leaving_the_video() {
    let (app, ctx) = fixture();
    crate::event::install(&ctx);
    ctx.detail
        .borrow_mut()
        .set_tab(crate::domain::model::view::DetailTab::Comments);
    render_video_detail(&ctx.view_context(), &detail());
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
        ctx.page.borrow().screen(),
        Screen::Video,
        "the first Escape should only blur the field"
    );

    app.press("escape");
    assert_ne!(
        ctx.page.borrow().screen(),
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
    fn source(&self) -> crate::domain::model::source::Source {
        crate::domain::model::source::Source::YouTube
    }

    fn capabilities(&self) -> crate::domain::model::source::Capabilities {
        crate::domain::model::source::Capabilities {
            like: false,
            coin: false,
            favorite: false,
            follow: false,
            watch_later: false,
            comments: false,
            trending_search: false,
            external_play: false,
            history_report: false,
            messages: false,
            ..crate::domain::model::source::Capabilities::bilibili()
        }
    }

    fn page(
        &self,
        _page: crate::domain::model::page::Page,
        _page_no: u32,
        _keyword: String,
        _tab: crate::domain::model::page::PageTab,
    ) -> Answer<Loaded> {
        Box::pin(async { Err(crate::infra::api::ApiError::Message("unsupported".into())) })
    }

    fn user(&self, _author: AuthorId) -> Answer<Loaded> {
        Box::pin(async { Err(crate::infra::api::ApiError::Message("unsupported".into())) })
    }

    fn user_videos(&self, _author: AuthorId, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(async { Err(crate::infra::api::ApiError::Message("unsupported".into())) })
    }

    fn folder_items(&self, _media_id: i64, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(async { Err(crate::infra::api::ApiError::Message("unsupported".into())) })
    }

    fn messages(&self, _talker: i64) -> Answer<Vec<MessageLine>> {
        Box::pin(async { Err(crate::infra::api::ApiError::Message("unsupported".into())) })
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
    let ui = build(&app, theme, BorderStyle::Single);
    let client = BiliClient::builder().build().expect("client");
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let provider: Arc<dyn Provider> = Arc::new(Restricted {
        coin_calls: calls.clone(),
    });
    let ctx = App::new(&app, &client, crate::test_support::providers(provider), &ui);
    ctx.page.borrow_mut().enter(Screen::Video);
    (app, ctx, calls)
}

#[test]
fn unsupported_controls_are_left_out_of_the_video_page() {
    let (app, ctx, _) = restricted_fixture();
    let mut detail = detail();
    detail.following = true;
    render_video_detail(&ctx.view_context(), &detail);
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
    let _ = ctx.ui.actions.send(crate::action::Action::Coin {
        video: std::sync::Arc::new(ContentId::bilibili("BV1xx411c7mD", 1)),
    });
    let _ = ctx
        .ui
        .actions
        .send(crate::action::Action::SubmitSearch("x".into()));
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
    ctx.go_to(crate::domain::model::page::Page::Messages);
    assert_eq!(
        ctx.page.borrow().screen(),
        Screen::Video,
        "an unsupported page is not entered"
    );
}
