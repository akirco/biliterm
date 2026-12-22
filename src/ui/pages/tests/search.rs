use super::*;

#[test]
fn search_draws_the_cards_it_was_handed() {
    let f = fixture();
    f.ctx.page.borrow_mut().keyword = std::rc::Rc::from("测试");
    render_search(
        &f.ctx.view_context(),
        &[
            card("BV1", "第一个结果").into(),
            card("BV2", "第二个结果").into(),
        ],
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
    render_search(&f.ctx.view_context(), &[], None);
    let screen = f.app.render().text();
    assert!(screen.contains("热搜"), "{screen}");
    assert!(
        !screen.contains("输入关键词后按 Enter"),
        "the old prompt should be gone: {screen}"
    );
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
        page.keyword = std::rc::Rc::from("测试");
    }
    render(
        &f.ctx.view_context(),
        &Loaded::Notice("需要登录".to_string()),
    );
    let screen = f.app.render().text();
    assert!(screen.contains("需要登录"), "{screen}");
    assert!(screen.contains("搜索"), "the bar stays: {screen}");
}

/// The search field looks like the comment field: no fill behind the text
/// where the page has borders, one filled strip on the page where it does not.
#[test]
fn the_search_field_matches_the_comment_field() {
    // Border mode: the frame is the field, so the text sits on the page.
    let f = fixture();
    let theme = theme::palettes()[1].theme(StyleMode::Border);
    f.app.app().set_theme(theme);
    render_search(&f.ctx.view_context(), &[], None);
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
    render_search(&f.ctx.view_context(), &[], None);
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

/// A page that already has results does not leave the field focused: the
/// arrows and Enter belong to the grid then.
#[test]
fn a_search_with_results_gives_the_arrows_to_the_grid() {
    let f = fixture();
    crate::event::install(&f.ctx, &f.ctx.ui.layout.nav);
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Search);
        page.keyword = std::rc::Rc::from("rust");
    }
    render(
        &f.ctx.view_context(),
        &Loaded::Cards(vec![
            card("BV1", "一").into(),
            card("BV2", "二").into(),
            card("BV3", "三").into(),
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
        .and_then(|grid| grid.selected_card().cloned())
        .expect("a selected card");
    assert_eq!(
        selected.id.display(),
        "BV2",
        "right should move the grid selection"
    );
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
        page.keyword = std::rc::Rc::from("rust");
    }
    render(
        &f.ctx.view_context(),
        &Loaded::Cards(vec![card("BV1", "一").into()]),
    );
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
        f.ctx.page.borrow().keyword.as_ref(),
        "rust",
        "the results stay after the blur"
    );
    f.app.press("escape");
    assert!(
        f.ctx.page.borrow().keyword.is_empty(),
        "the second Escape clears the query"
    );
}

#[test]
fn the_hot_list_highlights_and_enters_the_picked_query() {
    let _guard = HOT_CACHE.lock().unwrap();
    let f = fixture();
    crate::event::install(&f.ctx, &f.ctx.ui.layout.nav);
    let theme = theme::palettes()[1].theme(StyleMode::Filled);
    f.app.app().set_theme(theme);
    f.ctx
        .cache
        .store_hot(&["甲热搜".to_string(), "乙热搜".to_string()]);
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Search);
        page.keyword = std::rc::Rc::from("");
    }
    render(&f.ctx.view_context(), &Loaded::Cards(Vec::new()));
    let screen = f.app.render().text();
    assert!(screen.contains("1. 甲热搜"), "{screen}");
    assert!(screen.contains("2. 乙热搜"), "{screen}");

    // Down moves the highlight to the second row...
    f.app.press("down");
    assert_eq!(
        f.ctx.ui.hot.borrow().picked.as_deref(),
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
    f.ctx.cache.remove_hot();
    assert_eq!(
        keyword.as_ref(),
        "乙热搜",
        "Enter should run the highlighted query"
    );
}

/// The list pages locally: the API has no offset, so 50 fetched queries become
/// two pages of 25, turned with n and p.
#[test]
fn the_hot_list_pages_with_n_and_p() {
    let _guard = HOT_CACHE.lock().unwrap();
    let f = fixture();
    crate::event::install(&f.ctx, &f.ctx.ui.layout.nav);
    let words: Vec<String> = (1..=50).map(|number| format!("词{number}")).collect();
    f.ctx.cache.store_hot(&words);
    {
        let mut page = f.ctx.page.borrow_mut();
        page.screen = Screen::List(Page::Search);
        page.keyword = std::rc::Rc::from("");
    }
    render(&f.ctx.view_context(), &Loaded::Cards(Vec::new()));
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
        f.ctx.ui.hot.borrow().picked.as_deref(),
        Some("词26"),
        "the first row of the new page is picked"
    );

    f.app.press("p");
    let screen = f.app.render().text();
    assert!(screen.contains("1. 词1"), "{screen}");
    f.ctx.cache.remove_hot();
}
