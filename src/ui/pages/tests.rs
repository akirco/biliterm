//! Headless page tests: every page is drawn from data it was handed, so a
//! `TestApp` can render it without a network or a disk cache.

use super::*;
use crate::api::Answer;
use crate::api::Backend;
use crate::model::{FollowUser, MessageLine, MessageThread, Profile};
use crate::theme::{self, StyleMode};
use crate::ui::layouts::{build, restyle};
use opentui::testing::TestApp;
use std::sync::Arc;
use std::time::Duration;

/// A page plus the things it needs to talk to the world.
struct Fixture {
    app: TestApp,
    ctx: App,
}

fn fixture() -> Fixture {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[0].theme(StyleMode::Border);
    let ui = build(&app, theme, StyleMode::Border);
    let client = bili::BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Backend> = Arc::new(crate::api::BiliBackend::new(&client));
    let ctx = App::new(&app, &client, backend, &ui);
    Fixture { app, ctx }
}

fn card(bvid: &str, title: &str) -> Card {
    Card {
        bvid: bvid.to_string(),
        aid: 1,
        author_mid: 2,
        title: title.to_string(),
        author: "作者".to_string(),
        cover: String::new(),
        play: "1".to_string(),
        duration: "01:00".to_string(),
    }
}

/// A backend that answers from memory. Only the calls a page makes are
/// meaningful; the rest return empty answers.
struct Fake {
    videos: Vec<Card>,
}

impl Backend for Fake {
    fn page(&self, _page: Page, _page_no: u32, _keyword: String, _tab: usize) -> Answer<Loaded> {
        Box::pin(std::future::ready(Ok(Loaded::Notice(String::new()))))
    }

    fn user(&self, _mid: i64) -> Answer<Loaded> {
        Box::pin(std::future::ready(Ok(Loaded::Notice(String::new()))))
    }

    fn user_videos(&self, _mid: i64, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(std::future::ready(Ok(self.videos.clone())))
    }

    fn folder_items(&self, _media_id: i64, _page: u32) -> Answer<Vec<Card>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }

    fn messages(&self, _talker: i64) -> Answer<Vec<MessageLine>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }
}

#[test]
fn search_draws_the_cards_it_was_handed() {
    let f = fixture();
    f.ctx.page.borrow_mut().keyword = "测试".to_string();
    render_search(
        &f.ctx,
        &[card("BV1", "第一个结果"), card("BV2", "第二个结果")],
        None,
    );
    let screen = f.app.render().text();
    assert!(screen.contains("第一个结果"), "{screen}");
    assert!(screen.contains("第二个结果"), "{screen}");
    assert!(screen.contains("搜索"), "the search bar stays: {screen}");
}

#[test]
fn search_lists_the_trending_queries_before_anything_is_typed() {
    let f = fixture();
    render_search(&f.ctx, &[], None);
    let screen = f.app.render().text();
    assert!(screen.contains("热搜"), "{screen}");
    assert!(
        !screen.contains("输入关键词后按 Enter"),
        "the old prompt should be gone: {screen}"
    );
}

#[test]
fn history_draws_both_tabs_and_the_cards() {
    let f = fixture();
    render_history(&f.ctx, &[card("BV1", "看过的视频")], None);
    let screen = f.app.render().text();
    assert!(screen.contains("历史"), "{screen}");
    assert!(screen.contains("稍后再看"), "{screen}");
    assert!(screen.contains("看过的视频"), "{screen}");
}

#[test]
fn profile_shows_the_fields_it_was_handed() {
    let f = fixture();
    render_profile(
        &f.ctx,
        &Profile {
            name: "测试用户".to_string(),
            uid: 42,
            level: 6,
            coins: 12.5,
            sign: "这是签名".to_string(),
            videos: Vec::new(),
            following: None,
        },
    );
    let screen = f.app.render().text();
    assert!(screen.contains("测试用户"), "{screen}");
    assert!(screen.contains("42"), "{screen}");
    assert!(screen.contains("Lv6"), "{screen}");
    assert!(screen.contains("这是签名"), "{screen}");
    assert!(screen.contains("暂无投稿"), "{screen}");
}

/// Another user's homepage reuses the 我的 layout: the same fields and the
/// same card grid, with a way back instead of the account tabs.
#[test]
fn a_user_homepage_reuses_the_profile_layout() {
    let f = fixture();
    render_user(
        &f.ctx,
        &Profile {
            name: "别人".to_string(),
            uid: 7,
            level: 3,
            coins: 0.0,
            sign: "签名".to_string(),
            videos: vec![card("BV1", "他的投稿")],
            following: Some(false),
        },
    );
    let screen = f.app.render().text();
    assert!(screen.contains('←'), "{screen}");
    assert!(
        screen.contains("关注"),
        "the follow button should be there: {screen}"
    );
    assert!(screen.contains("昵称  别人"), "{screen}");
    assert!(screen.contains("他的投稿"), "{screen}");
    assert!(
        !screen.contains("设置"),
        "another user's page has no settings tab: {screen}"
    );
}

/// A page drawn in the borderless style: panels and cards are filled blocks
/// with no frames of their own.
fn filled_fixture() -> Fixture {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[1].theme(StyleMode::Filled);
    let ui = build(&app, theme, StyleMode::Filled);
    let client = bili::BiliClient::builder().build().expect("client");
    let backend: Arc<dyn Backend> = Arc::new(crate::api::BiliBackend::new(&client));
    let ctx = App::new(&app, &client, backend, &ui);
    Fixture { app, ctx }
}

/// Borderless panels and cards have no frame, so the uploads need a blank row
/// between them and the profile above: on the 我的 page and on a homepage
/// alike, since both share the layout.
#[test]
fn a_borderless_profile_keeps_a_blank_row_before_the_uploads() {
    for homepage in [false, true] {
        let f = filled_fixture();
        let profile = Profile {
            name: "测试用户".to_string(),
            uid: 42,
            level: 6,
            coins: 12.5,
            sign: "签名".to_string(),
            videos: vec![card("BV1", "投稿视频")],
            following: Some(false),
        };
        if homepage {
            render_user(&f.ctx, &profile);
        } else {
            render_profile(&f.ctx, &profile);
        }
        let capture = f.app.render();
        let (x, title_y) = find_cell(&capture, "投").expect("card title");

        let panel = f
            .ctx
            .ui
            .lists
            .profile_panel
            .borrow()
            .clone()
            .expect("the profile panel");
        let rect = panel.rect();
        let panel_bottom = (rect.screen_y + f64::from(rect.height)).round() as u32;

        // Walk up from the title while the card's fill continues; the card
        // must start one row below the panel, not right under it. The first
        // card is selected, so its fill is the highlight, not the surface.
        let card_bg = capture.cell(x, title_y).expect("title").bg;
        let mut top = title_y;
        while top > panel_bottom && capture.cell(x, top - 1).expect("cell").bg == card_bg {
            top -= 1;
        }
        assert_eq!(
            top,
            panel_bottom + 1,
            "one blank row between the panel and the cards (homepage: {homepage})"
        );
        assert_ne!(
            capture.cell(x, panel_bottom).expect("gap").bg,
            card_bg,
            "the gap row should show the page, not a block (homepage: {homepage})"
        );
    }
}

/// The title names the page of the followed-users list, so the other pages
/// are discoverable with n/p.
#[test]
fn the_following_title_shows_the_page_number() {
    let f = fixture();
    f.app
        .app()
        .set_theme(theme::palettes()[0].theme(StyleMode::Border));
    let mid = 9_000_000_021;
    crate::cache::remove(&crate::cache::user_key(mid, 1));
    let backend: Arc<dyn Backend> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_backend(backend);
    {
        let mut page = ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Following);
        page.page_no = 2;
    }
    render_following(
        &ctx,
        &[FollowUser {
            mid,
            name: "甲".to_string(),
            sign: String::new(),
        }],
        103,
    );
    let screen = f.app.render().text();
    assert!(screen.contains("关注 2/3"), "{screen}");

    // Borderless panels have no title bar, so the header line carries it.
    let f = fixture();
    f.app
        .app()
        .set_theme(theme::palettes()[1].theme(StyleMode::Filled));
    crate::cache::remove(&crate::cache::user_key(mid, 1));
    let backend: Arc<dyn Backend> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_backend(backend);
    {
        let mut page = ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Following);
        page.page_no = 2;
    }
    render_following(
        &ctx,
        &[FollowUser {
            mid,
            name: "甲".to_string(),
            sign: String::new(),
        }],
        103,
    );
    let screen = f.app.render().text();
    assert!(screen.contains("关注 2/3"), "{screen}");
}

#[test]
fn an_empty_following_list_says_so() {
    let f = fixture();
    render_following(&f.ctx, &[], 0);
    let screen = f.app.render().text();
    assert!(screen.contains("还没有关注任何用户"), "{screen}");
}

/// A fast wheel scroll across the 关注 list moves the selection many times;
/// the right pane only reloads once the selection settles.
#[test]
fn scrolling_the_following_list_debounces_the_reload() {
    let f = fixture();
    let backend: Arc<dyn Backend> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_backend(backend);
    let users = [
        FollowUser {
            mid: 9_000_000_011,
            name: "甲".to_string(),
            sign: String::new(),
        },
        FollowUser {
            mid: 9_000_000_012,
            name: "乙".to_string(),
            sign: String::new(),
        },
    ];
    for user in &users {
        crate::cache::remove(&crate::cache::user_key(user.mid, 1));
    }
    ctx.page.borrow_mut().screen = Screen::List(Page::Following);
    render_following(&ctx, &users, users.len() as i64);
    let list = ctx.ui.lists.secondary.borrow().clone().expect("list");
    list.perform(opentui::prelude::SelectAction::MoveDown);
    assert_eq!(
        ctx.page.borrow().following_mid,
        Some(9_000_000_012),
        "the selection moves at once"
    );
    assert!(
        ctx.ui.lists.list_timer.borrow().is_some(),
        "the reload is queued behind the debounce"
    );
    f.app.advance(Duration::from_millis(100));
    assert!(
        ctx.ui.lists.list_timer.borrow().is_some(),
        "still inside the debounce window"
    );
    f.app.advance(Duration::from_millis(100));
    assert!(
        ctx.ui.lists.list_timer.borrow().is_none(),
        "the timer fires once the selection settles"
    );
}

#[test]
fn an_empty_favorites_list_says_so() {
    let f = fixture();
    render_favorites(&f.ctx, &[]);
    let screen = f.app.render().text();
    assert!(screen.contains("还没有创建收藏夹"), "{screen}");
}

#[test]
fn an_empty_message_list_says_so() {
    let f = fixture();
    render_messages(&f.ctx, &[]);
    let screen = f.app.render().text();
    assert!(screen.contains("暂无消息会话"), "{screen}");
}

/// The 私信 button opens the 消息 page on a user who has no session yet: the
/// user is added to the list so the shared thread pane can open the chat.
#[test]
fn a_message_to_a_user_without_a_session_opens_the_thread() {
    let f = fixture();
    let mid = 9_000_000_008;
    crate::cache::remove(&crate::cache::thread_key(mid));
    f.ctx.page.borrow_mut().message = Some(crate::model::Thread {
        talker: mid,
        name: "丙".to_string(),
    });
    let backend: Arc<dyn Backend> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_backend(backend);
    render_messages(&ctx, &[]);
    let screen = f.app.render().text();
    assert!(screen.contains("丙"), "{screen}");
    assert!(
        screen.contains("@丙"),
        "the thread pane should open: {screen}"
    );
    assert!(!screen.contains("暂无消息会话"), "{screen}");
}

/// The 消息 page has four tabs; the notification tabs draw one line per
/// notice.
#[test]
fn the_message_page_shows_the_four_tabs_and_notices() {
    let f = fixture();
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Messages);
        page.message_tab = 1;
    }
    let items = [crate::model::NoticeItem {
        who: "甲".to_string(),
        action: "回复了你".to_string(),
        detail: "你好".to_string(),
        title: "视频标题".to_string(),
        time: 0,
    }];
    render_notices(&f.ctx, &items);
    let screen = f.app.render().text();
    for tab in ["私信", "回复与@", "收到喜欢", "新增粉丝"] {
        assert!(screen.contains(tab), "missing tab {tab}: {screen}");
    }
    assert!(screen.contains("回复了你"), "{screen}");
    assert!(screen.contains("你好"), "{screen}");
    assert!(screen.contains("视频标题"), "{screen}");
}

/// A session row is one line: the name, with the unread count when there is
/// one. The last message belongs to the conversation pane, not the list.
#[test]
fn the_message_list_shows_only_the_names() {
    let f = fixture();
    // Talkers nobody uses, so the cache cannot answer for the right pane.
    let threads = [
        MessageThread {
            talker_id: 9_000_000_006,
            name: "甲".to_string(),
            last: "最后一条甲".to_string(),
            unread: 2,
        },
        MessageThread {
            talker_id: 9_000_000_007,
            name: "乙".to_string(),
            last: "最后一条乙".to_string(),
            unread: 0,
        },
    ];
    for thread in &threads {
        crate::cache::remove(&crate::cache::thread_key(thread.talker_id));
    }
    let backend: Arc<dyn Backend> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_backend(backend);
    render_messages(&ctx, &threads);
    let screen = f.app.render().text();
    assert!(screen.contains("甲 (2)"), "{screen}");
    assert!(screen.contains("乙"), "{screen}");
    assert!(
        !screen.contains("最后一条"),
        "the list should not repeat the last message: {screen}"
    );
}

/// The point of the backend seam: a page's load path runs to completion
/// with no network, from the placeholder to the filled grid.
#[test]
fn a_side_pane_fills_from_the_backend_without_a_network() {
    let f = fixture();
    // A mid nobody uses, so the cache cannot answer first.
    let mid = 9_000_000_001;
    let key = crate::cache::user_key(mid, 1);
    crate::cache::remove(&key);
    let backend: Arc<dyn Backend> = Arc::new(Fake {
        videos: vec![card("BV1", "假后端给的视频")],
    });
    let ctx = f.ctx.with_backend(backend);

    render_following(
        &ctx,
        &[FollowUser {
            mid,
            name: "测试UP".to_string(),
            sign: String::new(),
        }],
        1,
    );
    let filled = f.app.wait_until(Duration::from_secs(2), || {
        f.app.render().text().contains("假后端给的视频")
    });
    crate::cache::remove(&key);
    assert!(filled, "the backend's card should replace the placeholder");
}

/// The right pane's header carries a 取关 button on the nickname row.
#[test]
fn the_following_pane_has_an_unfollow_button() {
    let f = fixture();
    let mid = 9_000_000_031;
    let key = crate::cache::user_key(mid, 1);
    crate::cache::store(
        &key,
        &crate::cache::CachedPage::new(Loaded::Cards(Vec::new()), 1, "", 0),
    );
    let backend: Arc<dyn Backend> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_backend(backend);
    render_following(
        &ctx,
        &[FollowUser {
            mid,
            name: "甲".to_string(),
            sign: String::new(),
        }],
        1,
    );
    let screen = f.app.render().text();
    crate::cache::remove(&key);
    assert!(screen.contains("取关"), "{screen}");
    assert!(screen.contains("@甲 的投稿"), "{screen}");
}

/// The followed-users list is the built-in select: clicking a row picks that
/// user, and the page records the choice for the right pane.
#[test]
fn clicking_a_followed_user_selects_them() {
    let f = fixture();
    // A mid nobody uses, so the cache cannot answer for the right pane.
    let mid = 9_000_000_002;
    let key = crate::cache::user_key(mid, 1);
    crate::cache::remove(&key);
    let backend: Arc<dyn Backend> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_backend(backend);
    render_following(
        &ctx,
        &[
            FollowUser {
                mid: 1,
                name: "甲".to_string(),
                sign: String::new(),
            },
            FollowUser {
                mid,
                name: "乙".to_string(),
                sign: String::new(),
            },
        ],
        2,
    );
    let capture = f.app.render();
    let (x, y) = find_cell(&capture, "乙").expect("the second user");
    f.app.click(x as u16, y as u16);
    crate::cache::remove(&key);
    assert_eq!(
        ctx.page.borrow().following_mid,
        Some(mid),
        "the click should pick the user it landed on"
    );
}

/// A style switch reframes a split page where it stands: both panes drop their
/// frames for the filled panels, and the content pane keeps its cards instead
/// of being fetched and drawn again.
#[test]
fn a_style_switch_reframes_a_split_page() {
    let f = fixture();
    let mid = 9_000_000_004;
    let key = crate::cache::user_key(mid, 1);
    crate::cache::store(
        &key,
        &crate::cache::CachedPage::new(Loaded::Cards(vec![card("BV7", "标题一")]), 1, "", 0),
    );
    let backend: Arc<dyn Backend> = Arc::new(Fake {
        videos: vec![card("BV7", "标题一")],
    });
    // The page draws in the app's theme, so the test has to set the one the
    // layout was built with: the headless app starts on the default.
    f.app
        .app()
        .set_theme(theme::palettes()[0].theme(StyleMode::Border));
    let ctx = f.ctx.with_backend(backend);
    render_following(
        &ctx,
        &[FollowUser {
            mid,
            name: "甲".to_string(),
            sign: String::new(),
        }],
        1,
    );

    let capture = f.app.render();
    let panes = ctx
        .ui
        .lists
        .split_panels
        .borrow()
        .clone()
        .expect("a split page");
    for pane in [&panes.0, &panes.1] {
        let frame = pane.rect();
        assert_eq!(
            capture
                .cell(frame.screen_x as u32, frame.screen_y as u32)
                .expect("corner")
                .symbol,
            "┌",
            "border mode frames both panes"
        );
    }

    restyle(&ctx, theme::palettes()[0], StyleMode::Filled);
    let capture = f.app.render();
    for pane in [&panes.0, &panes.1] {
        let frame = pane.rect();
        let corner = capture
            .cell(frame.screen_x as u32, frame.screen_y as u32)
            .expect("corner");
        assert_ne!(corner.symbol, "┌", "the frame should be gone");
        assert_eq!(
            corner.bg,
            theme::palettes()[0].theme(StyleMode::Filled).surface,
            "the pane should take the filled background"
        );
    }
    assert!(
        capture.text().contains("标题一"),
        "the pane keeps its cards"
    );
    crate::cache::remove(&key);
}

/// The dispatch is a table, not a guess: the same payload draws the same page
/// whichever way it arrives.
#[test]
fn a_payload_draws_the_page_it_belongs_to() {
    let f = fixture();
    {
        f.ctx.page.borrow_mut().screen = Screen::List(Page::Popular);
    }
    render(&f.ctx, Loaded::Cards(vec![card("BV1", "热门里的视频")]));
    let screen = f.app.render().text();
    assert!(screen.contains("热门里的视频"), "{screen}");
}

/// A notice stands in for the page's own content, so it lands where the page
/// would have drawn, not in a bare grid.
#[test]
fn a_notice_on_the_search_page_keeps_the_search_bar() {
    let f = fixture();
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Search);
        // A notice is shown with a query; an empty one gets the trending list.
        page.keyword = "测试".to_string();
    }
    render(&f.ctx, Loaded::Notice("需要登录".to_string()));
    let screen = f.app.render().text();
    assert!(screen.contains("需要登录"), "{screen}");
    assert!(screen.contains("搜索"), "the bar stays: {screen}");
}

/// The indexed palette is drawn in ANSI colours, where the plain magenta is
/// too dark on black: the selected frame has to use the bright variant.
#[test]
fn the_indexed_palette_marks_the_selection_brightly() {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[0].theme(StyleMode::Border);
    let _ui = build(&app, theme, StyleMode::Border);
    let cap = app.render();

    // The frames of the sidebar items, top to bottom; the first is selected.
    let corner = crate::ui::style::border_style().chars()[0].to_string();
    let mut corners = Vec::new();
    for y in 0..12 {
        for x in 0..14 {
            if let Some(cell) = cap.cell(x, y)
                && cell.symbol == corner
            {
                corners.push(cell.fg);
            }
        }
    }
    let selected = corners[0];
    assert_eq!(selected, theme.accent);
    assert_ne!(selected, theme.border, "the selection has to stand out");
    assert!(
        selected.r > 128,
        "the selected frame should be the bright accent: {selected:?}"
    );
}

/// The search field looks like the comment field: no fill behind the text
/// where the page has borders, one filled strip on the page where it does not.
#[test]
fn the_search_field_matches_the_comment_field() {
    // Border mode: the frame is the field, so the text sits on the page.
    let f = fixture();
    let theme = theme::palettes()[1].theme(StyleMode::Border);
    f.app.app().set_theme(theme);
    render_search(&f.ctx, &[], None);
    let capture = f.app.render();
    let (x, y) = find_cell(&capture, "输").expect("search placeholder");
    assert_ne!(
        capture.cell(x, y).expect("cell").bg,
        theme.input_bg,
        "the field should have no fill of its own in border mode"
    );

    // Filled mode: one filled strip, with the page around it.
    let f = fixture();
    let theme = theme::palettes()[1].theme(StyleMode::Filled);
    f.app.app().set_theme(theme);
    render_search(&f.ctx, &[], None);
    let capture = f.app.render();
    let (x, y) = find_cell(&capture, "输").expect("search placeholder");
    assert_eq!(
        capture.cell(x, y).expect("cell").bg,
        theme.input_bg,
        "the field should be the only filled part"
    );
    let above = capture.cell(x, y - 1).expect("cell above");
    assert_ne!(
        above.bg, theme.input_bg,
        "the space around the field should not be filled"
    );
}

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

/// A page that already has results does not leave the field focused: the
/// arrows and Enter belong to the grid then.
#[test]
fn a_search_with_results_gives_the_arrows_to_the_grid() {
    let f = fixture();
    crate::event::install(&f.ctx, &f.ctx.ui.layout.nav);
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Search);
        page.keyword = "rust".to_string();
    }
    render(
        &f.ctx,
        Loaded::Cards(vec![
            card("BV1", "一"),
            card("BV2", "二"),
            card("BV3", "三"),
        ]),
    );
    f.app.render();

    f.app.press("right");
    let selected = f
        .ctx
        .ui
        .lists
        .active_grid
        .borrow()
        .as_ref()
        .and_then(|grid| grid.selected_card())
        .expect("a selected card");
    assert_eq!(selected.bvid, "BV2", "right should move the grid selection");
}

/// With results on screen, the first Escape leaves a focused search field;
/// the next one clears the query and returns to the trending list.
#[test]
fn escape_blurs_the_search_field_then_clears_the_results() {
    let f = fixture();
    crate::event::install(&f.ctx, &f.ctx.ui.layout.nav);
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Search);
        page.keyword = "rust".to_string();
    }
    render(&f.ctx, Loaded::Cards(vec![card("BV1", "一")]));
    f.app.render();
    let input = f
        .ctx
        .ui
        .search_input
        .borrow()
        .clone()
        .expect("search field");
    input.focus();
    f.app.press("escape");
    assert!(!input.is_focused(), "the first Escape blurs the field");
    assert_eq!(
        f.ctx.page.borrow().keyword,
        "rust",
        "the results stay after the blur"
    );
    f.app.press("escape");
    assert!(
        f.ctx.page.borrow().keyword.is_empty(),
        "the second Escape clears the query"
    );
}

/// The trending list starts with its first row highlighted, and Enter runs
/// that query instead of opening a card.
/// The hot list lives in one cache file; these tests take turns with it.
static HOT_CACHE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn the_hot_list_highlights_and_enters_the_picked_query() {
    let _guard = HOT_CACHE.lock().unwrap();
    let f = fixture();
    crate::event::install(&f.ctx, &f.ctx.ui.layout.nav);
    let theme = theme::palettes()[1].theme(StyleMode::Filled);
    f.app.app().set_theme(theme);
    crate::cache::store_hot(&["甲热搜".to_string(), "乙热搜".to_string()]);
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Search);
        page.keyword = String::new();
        page.hot_pick = None;
    }
    render(&f.ctx, Loaded::Cards(Vec::new()));
    let screen = f.app.render().text();
    assert!(screen.contains("1. 甲热搜"), "{screen}");
    assert!(screen.contains("2. 乙热搜"), "{screen}");

    // Down moves the highlight to the second row...
    f.app.press("down");
    assert_eq!(
        f.ctx.page.borrow().hot_pick.as_deref(),
        Some("乙热搜"),
        "Down should move the highlight"
    );
    let capture = f.app.render();
    // The second row is the highlighted one now.
    let mut picked = None;
    'rows: for y in 0..capture.height {
        for x in 0..capture.width.saturating_sub(1) {
            let two = capture.cell(x, y).is_some_and(|cell| cell.symbol == "2");
            let dot = capture
                .cell(x + 1, y)
                .is_some_and(|cell| cell.symbol == ".");
            if two && dot {
                picked = capture.cell(x, y).map(|cell| cell.bg);
                break 'rows;
            }
        }
    }
    assert_eq!(
        picked,
        Some(theme.highlight_bg),
        "the second row should carry the highlight"
    );

    // ...and Enter runs that one.
    f.app.press("enter");
    let keyword = f.ctx.page.borrow().keyword.clone();
    crate::cache::remove_hot();
    assert_eq!(keyword, "乙热搜", "Enter should run the highlighted query");
}

/// The list pages locally: the API has no offset, so 50 fetched queries become
/// two pages of 25, turned with n and p.
#[test]
fn the_hot_list_pages_with_n_and_p() {
    let _guard = HOT_CACHE.lock().unwrap();
    let f = fixture();
    crate::event::install(&f.ctx, &f.ctx.ui.layout.nav);
    let words: Vec<String> = (1..=50).map(|number| format!("词{number}")).collect();
    crate::cache::store_hot(&words);
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Search);
        page.keyword = String::new();
        page.hot_pick = None;
    }
    render(&f.ctx, Loaded::Cards(Vec::new()));
    let screen = f.app.render().text();
    assert!(screen.contains("热搜 1/2"), "{screen}");
    assert!(screen.contains("1. 词1"), "{screen}");
    assert!(screen.contains("25. 词25"), "{screen}");
    assert!(!screen.contains("26. 词26"), "{screen}");

    f.app.press("n");
    let screen = f.app.render().text();
    assert!(screen.contains("热搜 2/2"), "{screen}");
    assert!(screen.contains("26. 词26"), "{screen}");
    assert_eq!(
        f.ctx.page.borrow().hot_pick.as_deref(),
        Some("词26"),
        "the first row of the new page is picked"
    );

    f.app.press("p");
    let screen = f.app.render().text();
    assert!(screen.contains("1. 词1"), "{screen}");
    crate::cache::remove_hot();
}

/// The 我的 page has two tabs: the profile and the settings.
#[test]
fn the_profile_page_switches_to_the_settings_tab() {
    let f = fixture();
    let profile = Profile {
        name: "测试用户".to_string(),
        uid: 42,
        level: 6,
        coins: 12.5,
        sign: "签名".to_string(),
        videos: Vec::new(),
        following: None,
    };
    render_profile(&f.ctx, &profile);
    let screen = f.app.render().text();
    assert!(
        screen.contains("设置"),
        "the tab bar should be there: {screen}"
    );
    assert!(screen.contains("昵称"), "{screen}");

    f.ctx.page.borrow_mut().mine_tab = 1;
    f.ctx.ui.layout.content.clear();
    render_profile(&f.ctx, &profile);
    let screen = f.app.render().text();
    assert!(screen.contains("启动模式"), "{screen}");
    assert!(screen.contains("边框模式"), "{screen}");
    assert!(screen.contains("导航位置"), "{screen}");
    assert!(screen.contains("左侧"), "{screen}");
    assert!(screen.contains("缓存时长"), "{screen}");
    assert!(screen.contains("1 小时"), "{screen}");
    assert!(screen.contains("边框样式"), "{screen}");
    assert!(screen.contains("主题"), "{screen}");
    assert!(
        screen.contains("● 默认"),
        "the default palette should start selected: {screen}"
    );
    assert!(screen.contains("Dracula"), "{screen}");
    assert!(
        !screen.contains("昵称"),
        "the profile should be gone: {screen}"
    );
}

/// The nav row names the place the sidebar is in right now, so a `z` move
/// shows up on the settings tab too.
#[test]
fn the_settings_row_names_the_nav_place() {
    let f = fixture();
    f.ctx.page.borrow_mut().mine_tab = 1;
    f.ctx
        .ui
        .prefs
        .nav_position
        .set(crate::settings::NavPosition::Bottom);
    render_profile(
        &f.ctx,
        &Profile {
            name: "测试用户".to_string(),
            uid: 42,
            level: 6,
            coins: 12.5,
            sign: "签名".to_string(),
            videos: Vec::new(),
            following: None,
        },
    );
    let screen = f.app.render().text();
    assert!(screen.contains("底部"), "{screen}");
}

/// The theme cards mark the palette the app is currently using.
#[test]
fn the_theme_cards_mark_the_selected_palette() {
    let f = fixture();
    let profile = Profile {
        name: "测试用户".to_string(),
        uid: 42,
        level: 6,
        coins: 12.5,
        sign: "签名".to_string(),
        videos: Vec::new(),
        following: None,
    };
    f.ctx.page.borrow_mut().mine_tab = 1;
    f.ctx.ui.prefs.theme_index.set(1);
    render_profile(&f.ctx, &profile);
    let screen = f.app.render().text();
    assert!(screen.contains("● Dracula"), "{screen}");
    assert!(!screen.contains("● 默认"), "{screen}");
}
