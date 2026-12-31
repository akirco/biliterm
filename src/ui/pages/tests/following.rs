use super::*;

/// The title names the page of the followed-users list, so the other pages
/// are discoverable with n/p.
#[test]
fn the_following_title_shows_the_page_number() {
    let f = fixture();
    f.app
        .app()
        .set_theme(theme::palettes()[0].theme(StyleMode::Border));
    let mid = 9_000_000_021;
    f.ctx
        .cache
        .remove_cards(&crate::infra::cache::Cache::user_key(
            &AuthorId::bilibili(mid),
            1,
        ));
    let backend: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_provider(backend);
    {
        let mut page = ctx.page.borrow_mut();
        page.enter(Screen::List(Page::Following));
        page.set_page_no(2);
    }
    render_following(
        &ctx.view_context(),
        &[FollowUser {
            mid: AuthorId::bilibili(mid),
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
    f.ctx
        .cache
        .remove_cards(&crate::infra::cache::Cache::user_key(
            &AuthorId::bilibili(mid),
            1,
        ));
    let backend: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_provider(backend);
    {
        let mut page = ctx.page.borrow_mut();
        page.enter(Screen::List(Page::Following));
        page.set_page_no(2);
    }
    render_following(
        &ctx.view_context(),
        &[FollowUser {
            mid: AuthorId::bilibili(mid),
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
    render_following(&f.ctx.view_context(), &[], 0);
    let screen = f.app.render().text();
    assert!(screen.contains("还没有关注任何用户"), "{screen}");
}

/// A fast wheel scroll across the 关注 list moves the selection many times;
/// the right pane only reloads once the selection settles.
#[test]
fn scrolling_the_following_list_debounces_the_reload() {
    let f = fixture();
    let backend: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_provider(backend);
    let users = [
        FollowUser {
            mid: AuthorId::bilibili(9_000_000_011),
            name: "甲".to_string(),
            sign: String::new(),
        },
        FollowUser {
            mid: AuthorId::bilibili(9_000_000_012),
            name: "乙".to_string(),
            sign: String::new(),
        },
    ];
    for user in &users {
        f.ctx
            .cache
            .remove_cards(&crate::infra::cache::Cache::user_key(&user.mid, 1));
    }
    {
        let mut page = ctx.page.borrow_mut();
        page.enter(Screen::List(Page::Following));
        page.remember_loaded(std::rc::Rc::new(Loaded::Following(
            users.to_vec(),
            users.len() as i64,
        )));
    }
    render_following(&ctx.view_context(), &users, users.len() as i64);
    let list = ctx.ui.slots.secondary.borrow().clone().expect("list");
    list.perform(opentui::prelude::SelectAction::MoveDown);
    f.app.advance(Duration::ZERO);
    assert_eq!(
        ctx.page.borrow().following_mid(),
        Some(AuthorId::bilibili(9_000_000_012)),
        "the selection moves at once"
    );
    assert!(
        ctx.ui.slots.list_timer.borrow().is_some(),
        "the reload is queued behind the debounce"
    );
    f.app.advance(Duration::from_millis(100));
    assert!(
        ctx.ui.slots.list_timer.borrow().is_some(),
        "still inside the debounce window"
    );
    f.app.advance(Duration::from_millis(100));
    assert!(
        ctx.ui.slots.list_timer.borrow().is_none(),
        "the timer fires once the selection settles"
    );
}

#[test]
fn an_empty_favorites_list_says_so() {
    let f = fixture();
    render_favorites(&f.ctx.view_context(), &[]);
    let screen = f.app.render().text();
    assert!(screen.contains("还没有创建收藏夹"), "{screen}");
}

/// The point of the provider seam: a page's load path runs to completion
/// with no network, from the placeholder to the filled grid.
#[test]
fn a_side_pane_fills_from_the_backend_without_a_network() {
    let f = fixture();
    // A mid nobody uses, so the cache cannot answer first.
    let mid = 9_000_000_001;
    let key = crate::infra::cache::Cache::user_key(&AuthorId::bilibili(mid), 1);
    f.ctx.cache.remove_cards(&key);
    let backend: Arc<dyn Provider> = Arc::new(Fake {
        videos: vec![card("BV1", "假后端给的视频")],
    });
    let ctx = f.ctx.with_provider(backend);
    ctx.page.borrow_mut().enter(Screen::List(Page::Following));
    crate::app::load::present(
        &ctx,
        &std::rc::Rc::new(Loaded::Following(
            vec![FollowUser {
                mid: AuthorId::bilibili(mid),
                name: "测试UP".to_string(),
                sign: String::new(),
            }],
            1,
        )),
    );
    let filled = f.app.wait_until(Duration::from_secs(2), || {
        f.app.render().text().contains("假后端给的视频")
    });
    f.ctx.cache.remove_cards(&key);
    assert!(filled, "the provider's card should replace the placeholder");
}

/// The right pane's header carries a 取关 button on the nickname row.
#[test]
fn the_following_pane_has_an_unfollow_button() {
    let f = fixture();
    let mid = 9_000_000_031;
    let key = crate::infra::cache::Cache::user_key(&AuthorId::bilibili(mid), 1);
    f.ctx.cache.store_cards(&key, 1, &[]);
    let backend: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_provider(backend);
    ctx.page.borrow_mut().enter(Screen::List(Page::Following));
    crate::app::load::present(
        &ctx,
        &std::rc::Rc::new(Loaded::Following(
            vec![FollowUser {
                mid: AuthorId::bilibili(mid),
                name: "甲".to_string(),
                sign: String::new(),
            }],
            1,
        )),
    );
    let screen = f.app.render().text();
    f.ctx.cache.remove_cards(&key);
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
    let key = crate::infra::cache::Cache::user_key(&AuthorId::bilibili(mid), 1);
    f.ctx.cache.remove_cards(&key);
    let backend: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_provider(backend);
    let users = [
        FollowUser {
            mid: AuthorId::bilibili(1),
            name: "甲".to_string(),
            sign: String::new(),
        },
        FollowUser {
            mid: AuthorId::bilibili(mid),
            name: "乙".to_string(),
            sign: String::new(),
        },
    ];
    {
        let mut page = ctx.page.borrow_mut();
        page.enter(Screen::List(Page::Following));
        page.remember_loaded(std::rc::Rc::new(Loaded::Following(users.to_vec(), 2)));
    }
    render_following(&ctx.view_context(), &users, 2);
    let capture = f.app.render();
    let (x, y) = find_cell(&capture, "乙").expect("the second user");
    f.app.click(x as u16, y as u16);
    f.app.advance(Duration::ZERO);
    f.ctx.cache.remove_cards(&key);
    assert_eq!(
        ctx.page.borrow().following_mid(),
        Some(AuthorId::bilibili(mid)),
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
    let key = crate::infra::cache::Cache::user_key(&AuthorId::bilibili(mid), 1);
    f.ctx
        .cache
        .store_cards(&key, 1, &[card("BV7", "标题一").into()]);
    let backend: Arc<dyn Provider> = Arc::new(Fake {
        videos: vec![card("BV7", "标题一")],
    });
    // The page draws in the app's theme, so the test has to set the one the
    // layout was built with: the headless app starts on the default.
    f.app
        .app()
        .set_theme(theme::palettes()[0].theme(StyleMode::Border));
    let ctx = f.ctx.with_provider(backend);
    ctx.page.borrow_mut().enter(Screen::List(Page::Following));
    crate::app::load::present(
        &ctx,
        &std::rc::Rc::new(Loaded::Following(
            vec![FollowUser {
                mid: AuthorId::bilibili(mid),
                name: "甲".to_string(),
                sign: String::new(),
            }],
            1,
        )),
    );

    let capture = f.app.render();
    let panes = ctx
        .ui
        .slots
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

    restyle(&ctx.view_context(), theme::palettes()[0], StyleMode::Filled);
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
    f.ctx.cache.remove_cards(&key);
}
