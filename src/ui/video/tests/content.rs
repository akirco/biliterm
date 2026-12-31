use super::*;

#[test]
fn g_and_shift_g_jump_the_detail_scroll() {
    let (app, ctx) = fixture();
    crate::event::install(&ctx);
    let mut detail = detail();
    detail.desc = (0..40)
        .map(|index| format!("第{index}行描述"))
        .collect::<Vec<_>>()
        .join("\n");
    render_video_detail(&ctx.view_context(), &detail);
    app.render();
    let scroll = ctx
        .ui
        .detail
        .content
        .scroll
        .borrow()
        .clone()
        .expect("detail scroll");
    scroll.scroll_to(0.0, 10.0);
    app.render();
    app.press("g");
    app.render();
    assert_eq!(scroll.scroll_position().1, 0.0);
    app.press("shift+g");
    app.render();
    assert!(
        scroll.scroll_position().1 > 0.0,
        "G scrolls the detail pane to the bottom"
    );
}

/// The comment scroll box has to hang under the comments panel: left out of
/// the tree it draws nothing, which made every video look comment-less.
/// A reply names the author it answers, so the tree reads as a conversation.
#[test]
fn the_comments_tab_draws_the_comments() {
    let (app, ctx) = fixture();
    ctx.detail
        .borrow_mut()
        .set_tab(crate::domain::model::view::DetailTab::Comments);
    render_video_detail(&ctx.view_context(), &detail());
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

/// A long title in the info column is cut to the pane width, and hovering it
/// shows the full text in the tooltip.
#[test]
fn a_cut_detail_title_shows_the_full_text_on_hover() {
    let (app, ctx) = fixture();
    let full = "这是一个非常非常长的视频标题用来测试详情页的信息栏是否会显示完整标题的悬浮提示";
    let mut detail = detail();
    detail.title = full.to_string();
    render_video_detail(&ctx.view_context(), &detail);
    let capture = app.render();
    let screen = capture.text();
    assert!(
        !screen.contains(full),
        "the title should be cut to the pane: {screen}"
    );
    let (x, y) = {
        let mut found = None;
        for y in 0..capture.height {
            for x in 0..capture.width {
                if capture.cell(x, y).is_some_and(|cell| cell.symbol == "这") {
                    found = Some((x, y));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        found.expect("title cell")
    };
    app.hover(x as u16, y as u16);
    let screen = app.render().text();
    assert!(
        screen.contains(full),
        "hovering the title should show the full text: {screen}"
    );
}

/// The panes the live refresh patches are stored with the render, so an
/// action can find them after the page is drawn.
#[test]
fn a_render_stores_the_panes_the_live_refresh_patches() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail());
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

/// The 相关 tab lists the related videos as single-column cards, and its grid
/// is the active one so Enter opens the selected video.
#[test]
fn the_related_tab_lists_the_related_videos_in_one_column() {
    let (app, ctx) = fixture();
    ctx.detail
        .borrow_mut()
        .set_tab(crate::domain::model::view::DetailTab::Related);
    let card = |bvid: &str, title: &str| crate::domain::model::Card {
        id: ContentId::bilibili(bvid, 1),
        author_id: AuthorId::bilibili(3),
        title: title.to_string(),
        author: "作者".to_string(),
        cover: String::new(),
        play: Some(1),
        duration: 60,
    };
    let mut detail = detail();
    detail.related = vec![
        Arc::new(card("BV1xx411c7mA", "相关甲")),
        Arc::new(card("BV1xx411c7mB", "相关乙")),
    ];
    render_video_detail(&ctx.view_context(), &detail);
    let screen = app.render().text();
    assert!(screen.contains("相关甲"), "{screen}");
    assert!(screen.contains("相关乙"), "{screen}");
    assert!(
        screen.contains("▶ 1"),
        "the play count should be shown: {screen}"
    );
    assert!(
        screen.contains("01:00"),
        "the duration should be shown: {screen}"
    );
    let first = screen
        .lines()
        .position(|line| line.contains("相关甲"))
        .expect("first card");
    let second = screen
        .lines()
        .position(|line| line.contains("相关乙"))
        .expect("second card");
    assert!(
        second >= first + 4,
        "the cards stack in one column: {screen}"
    );
    let selected = ctx.ui.selected_card().expect("the related grid is active");
    assert_eq!(selected.title, "相关甲");

    // Leaving the tab drops the grid from the active slot, so Enter no longer
    // opens a hidden card.
    ctx.detail
        .borrow_mut()
        .set_tab(crate::domain::model::view::DetailTab::Info);
    render_video_detail(&ctx.view_context(), &detail);
    app.render();
    assert!(ctx.ui.selected_card().is_none());
}

/// An empty related list says so instead of leaving the pane blank.
#[test]
fn an_ai_generated_notice_is_shown_in_the_info_column() {
    let (app, ctx) = fixture();
    let mut detail = detail();
    detail.ai_notice = "含AI生成内容".to_string();
    render_video_detail(&ctx.view_context(), &detail);
    let screen = app.render().text();
    assert!(
        screen.contains("含AI生成内容"),
        "the AI notice should be shown: {screen}"
    );
}

#[test]
fn a_video_without_an_ai_notice_shows_none() {
    let (app, ctx) = fixture();
    render_video_detail(&ctx.view_context(), &detail());
    let screen = app.render().text();
    assert!(
        !screen.contains("含AI生成内容"),
        "no AI notice should be invented: {screen}"
    );
}

#[test]
fn the_related_tab_says_when_there_are_no_related_videos() {
    let (app, ctx) = fixture();
    ctx.detail
        .borrow_mut()
        .set_tab(crate::domain::model::view::DetailTab::Related);
    render_video_detail(&ctx.view_context(), &detail());
    let screen = app.render().text();
    assert!(screen.contains("暂无相关视频"), "{screen}");
}

/// In borderless mode the side panel and the related cards would both be the
/// surface tone, so the card gets the nested field tone to stand out.
#[test]
fn related_cards_stand_out_from_the_side_panel_in_borderless_mode() {
    let (app, ctx) = fixture();
    let theme = theme::palettes()[1].theme(StyleMode::Filled);
    app.app().set_theme(theme);
    ctx.detail
        .borrow_mut()
        .set_tab(crate::domain::model::view::DetailTab::Related);
    let mut detail = detail();
    let card = |title: &str| {
        Arc::new(crate::domain::model::Card {
            id: ContentId::bilibili("BV1xx411c7mA", 1),
            author_id: AuthorId::bilibili(3),
            title: title.to_string(),
            author: "作者".to_string(),
            cover: String::new(),
            play: Some(1),
            duration: 60,
        })
    };
    detail.related = vec![card("相关甲"), card("相关乙")];
    render_video_detail(&ctx.view_context(), &detail);
    let capture = app.render();
    let mut found = false;
    for y in 0..capture.height {
        for x in 0..capture.width {
            // The second card is not selected, so its title shows the card's
            // idle background.
            if capture.cell(x, y).is_some_and(|cell| cell.symbol == "乙") {
                assert_eq!(
                    capture.cell(x, y).expect("cell").bg,
                    theme.input_bg,
                    "the related card should not use the side panel's surface tone"
                );
                found = true;
            }
        }
    }
    assert!(found, "the related card title should be drawn");
}

/// The related grid is only one pane of the video page, so a theme switch
/// must not stop at restyling that grid: the page is redrawn for the player,
/// the top buttons, and the side panel around it.
#[test]
fn a_theme_switch_on_the_related_tab_redraws_the_whole_video_page() {
    let (app, ctx) = fixture();
    ctx.detail
        .borrow_mut()
        .set_tab(crate::domain::model::view::DetailTab::Related);
    let mut detail = detail();
    detail.related = vec![Arc::new(crate::domain::model::Card {
        id: ContentId::bilibili("BV1xx411c7mA", 1),
        author_id: AuthorId::bilibili(3),
        title: "相关甲".to_string(),
        author: "作者".to_string(),
        cover: String::new(),
        play: Some(1),
        duration: 60,
    })];
    render_video_detail(&ctx.view_context(), &detail);
    app.render();
    assert!(
        ctx.ui.selected_card().is_some(),
        "the related grid should be the active one"
    );
    let restyled =
        crate::ui::layout::restyle(&ctx.view_context(), theme::palettes()[1], StyleMode::Filled);
    assert!(
        !restyled,
        "the video page should be redrawn instead of only restyling the grid"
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
    render_video_detail(&ctx.view_context(), &detail);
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
    render_video_detail(&ctx.view_context(), &detail);
    let screen = app.render().text();
    assert!(!screen.contains("唯一的段"), "{screen}");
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
    render_video_detail(&ctx.view_context(), &detail);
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
    render_video_detail(&ctx.view_context(), &detail);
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
