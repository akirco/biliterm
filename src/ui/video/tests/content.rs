use super::*;

/// The comment scroll box has to hang under the comments panel: left out of
/// the tree it draws nothing, which made every video look comment-less.
/// A reply names the author it answers, so the tree reads as a conversation.
#[test]
fn the_comments_tab_draws_the_comments() {
    let (app, ctx) = fixture();
    ctx.detail
        .borrow_mut()
        .set_tab(crate::model::view::DetailTab::Comments);
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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
    render_video_detail(&ctx.view_context(), &detail(), DetailLoad::Full);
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
    render_video_detail(&ctx.view_context(), &detail, DetailLoad::Full);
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
    render_video_detail(&ctx.view_context(), &detail, DetailLoad::Full);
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
    render_video_detail(&ctx.view_context(), &detail, DetailLoad::Full);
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
    render_video_detail(&ctx.view_context(), &detail, DetailLoad::Full);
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
