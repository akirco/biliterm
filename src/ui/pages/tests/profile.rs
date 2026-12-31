use super::*;

#[test]
fn g_and_shift_g_jump_the_settings_scroll() {
    let f = fixture();
    crate::event::install(&f.ctx);
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Mine));
    f.ctx.page.borrow_mut().set_mine_tab(MineTab::Settings);
    render_mine(
        &f.ctx.view_context(),
        &Profile {
            name: "测试用户".to_string(),
            uid: AuthorId::bilibili(42),
            level: 6,
            coins: 12.5,
            sign: "签名".to_string(),
            videos: Vec::new(),
            following: None,
        },
    );
    f.app.render();
    let scroll = f
        .ctx
        .ui
        .slots
        .notice_scroll
        .borrow()
        .clone()
        .expect("settings scroll");
    scroll.scroll_to(0.0, 20.0);
    f.app.render();
    f.app.press("g");
    f.app.render();
    assert_eq!(scroll.scroll_position().1, 0.0);
    f.app.press("shift+g");
    f.app.render();
    assert!(
        scroll.scroll_position().1 > 0.0,
        "G scrolls the settings to the bottom"
    );
}

#[test]
fn profile_shows_the_fields_it_was_handed() {
    let f = fixture();
    render_mine(
        &f.ctx.view_context(),
        &Profile {
            name: "测试用户".to_string(),
            uid: AuthorId::bilibili(42),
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
        &f.ctx.view_context(),
        &Profile {
            name: "别人".to_string(),
            uid: AuthorId::bilibili(7),
            level: 3,
            coins: 0.0,
            sign: "签名".to_string(),
            videos: vec![card("BV1", "他的投稿").into()],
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

/// Borderless panels and cards have no frame, so the uploads need a blank row
/// between them and the profile above: on the 我的 page and on a homepage
/// alike, since both share the layout.
#[test]
fn a_borderless_profile_keeps_a_blank_row_before_the_uploads() {
    for homepage in [false, true] {
        let f = filled_fixture();
        let profile = Profile {
            name: "测试用户".to_string(),
            uid: AuthorId::bilibili(42),
            level: 6,
            coins: 12.5,
            sign: "签名".to_string(),
            videos: vec![card("BV1", "投稿视频").into()],
            following: Some(false),
        };
        if homepage {
            render_user(&f.ctx.view_context(), &profile);
        } else {
            render_mine(&f.ctx.view_context(), &profile);
        }
        let capture = f.app.render();
        let (x, title_y) = find_cell(&capture, "投").expect("card title");

        let panel = f
            .ctx
            .ui
            .slots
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

/// The indexed palette is drawn in ANSI colours, where the plain magenta is
/// too dark on black: the selected frame has to use the bright variant.
#[test]
fn the_indexed_palette_marks_the_selection_brightly() {
    let app = TestApp::new(120, 34);
    let theme = theme::palettes()[0].theme(StyleMode::Border);
    let _ui = build(&app, theme, BorderStyle::Single);
    let cap = app.render();

    // The frames of the sidebar items, top to bottom; the first is selected.
    let corner = BorderStyle::Single.chars()[0].to_string();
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

/// The 我的 page has two tabs: the profile and the settings.
#[test]
fn the_profile_page_switches_to_the_settings_tab() {
    let f = fixture();
    let profile = Profile {
        name: "测试用户".to_string(),
        uid: AuthorId::bilibili(42),
        level: 6,
        coins: 12.5,
        sign: "签名".to_string(),
        videos: Vec::new(),
        following: None,
    };
    render_mine(&f.ctx.view_context(), &profile);
    let screen = f.app.render().text();
    assert!(
        screen.contains("设置"),
        "the tab bar should be there: {screen}"
    );
    assert!(screen.contains("昵称"), "{screen}");

    f.ctx.page.borrow_mut().set_mine_tab(MineTab::Settings);
    f.ctx.ui.layout.content.clear();
    render_mine(&f.ctx.view_context(), &profile);
    let screen = f.app.render().text();
    assert!(screen.contains("启动模式"), "{screen}");
    assert!(screen.contains("边框模式"), "{screen}");
    assert!(screen.contains("导航位置"), "{screen}");
    assert!(screen.contains("左侧"), "{screen}");
    assert!(screen.contains("缓存时长"), "{screen}");
    assert!(screen.contains("1 小时"), "{screen}");
    assert!(screen.contains("并行下载"), "{screen}");
    assert!(screen.contains("3 个"), "{screen}");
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

/// The sidebar row names the place the sidebar is in right now, so a `z` move
/// shows up on the settings tab too.
#[test]
fn the_settings_row_names_the_sidebar_place() {
    let f = fixture();
    f.ctx.page.borrow_mut().set_mine_tab(MineTab::Settings);
    f.ctx
        .set_sidebar_position(crate::model::preferences::SidebarPosition::Bottom);
    render_mine(
        &f.ctx.view_context(),
        &Profile {
            name: "测试用户".to_string(),
            uid: AuthorId::bilibili(42),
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
        uid: AuthorId::bilibili(42),
        level: 6,
        coins: 12.5,
        sign: "签名".to_string(),
        videos: Vec::new(),
        following: None,
    };
    f.ctx.page.borrow_mut().set_mine_tab(MineTab::Settings);
    f.ctx.apply_theme(1);
    render_mine(&f.ctx.view_context(), &profile);
    let screen = f.app.render().text();
    assert!(screen.contains("● Dracula"), "{screen}");
    assert!(!screen.contains("● 默认"), "{screen}");
}

/// Switching to the settings tab goes through the action queue and re-renders
/// the remembered profile; the page borrow must be released before present
/// takes it again.
#[test]
fn switching_to_the_settings_tab_does_not_hold_the_page_borrow() {
    let f = fixture();
    let profile = Profile {
        name: "测试用户".to_string(),
        uid: AuthorId::bilibili(42),
        level: 6,
        coins: 12.5,
        sign: "签名".to_string(),
        videos: Vec::new(),
        following: None,
    };
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Mine));
    crate::app::load::present(
        &f.ctx,
        &std::rc::Rc::new(Loaded::Profile(Box::new(profile))),
    );
    let _ = f
        .ctx
        .ui
        .action_sender
        .send(crate::action::Action::SetMineTab(MineTab::Settings));
    f.app.advance(Duration::ZERO);
    let screen = f.app.render().text();
    assert!(screen.contains("启动模式"), "{screen}");

    // A settings change repaints without an active grid; repaint must also
    // release the page borrow before re-presenting the profile.
    let _ = f
        .ctx
        .ui
        .action_sender
        .send(crate::action::Action::SetTheme(1));
    f.app.advance(Duration::ZERO);
    let screen = f.app.render().text();
    assert!(screen.contains("● Dracula"), "{screen}");
}
