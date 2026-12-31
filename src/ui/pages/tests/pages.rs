use super::*;

#[test]
fn history_draws_both_tabs_and_the_cards() {
    let f = fixture();
    render_history(
        &f.ctx.view_context(),
        &[card("BV1", "看过的视频").into()],
        None,
    );
    let screen = f.app.render().text();
    assert!(screen.contains("历史"), "{screen}");
    assert!(screen.contains("稍后再看"), "{screen}");
    assert!(screen.contains("看过的视频"), "{screen}");
}

/// The dispatch is a table, not a guess: the same payload draws the same page
/// whichever way it arrives.
#[test]
fn a_payload_draws_the_page_it_belongs_to() {
    let f = fixture();
    {
        f.ctx.page.borrow_mut().enter(Screen::List(Page::Popular));
    }
    render(
        &f.ctx.view_context(),
        &Loaded::Cards(vec![card("BV1", "热门里的视频").into()]),
    );
    let screen = f.app.render().text();
    assert!(screen.contains("热门里的视频"), "{screen}");
}

/// The download page lists the queue with the compact related-video card, in
/// one column, and its first card is selected.
#[test]
fn deleting_a_card_removes_only_that_card_from_the_grid() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::History));
    render(
        &f.ctx.view_context(),
        &Loaded::Cards(vec![
            card("BV1", "要删除的").into(),
            card("BV2", "留下的").into(),
        ]),
    );
    let id = crate::domain::model::source::ContentId::bilibili("BV1", 1);
    assert!(f.ctx.ui.remove_card(&f.app, &id, "暂无内容"));
    let screen = f.app.render().text();
    assert!(!screen.contains("要删除的"), "{screen}");
    assert!(screen.contains("留下的"), "{screen}");
}

#[test]
fn deleting_a_card_keeps_the_grid_scrolled_where_it_was() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::History));
    let cards: Vec<_> = (0..30)
        .map(|index| card(&format!("BV{index}"), &format!("视频 {index}")).into())
        .collect();
    render(&f.ctx.view_context(), &Loaded::Cards(cards));
    let grid = f
        .ctx
        .ui
        .slots
        .active_grid
        .borrow()
        .clone()
        .expect("history grid");
    grid.scroll_to_for_test(0.0, 4.0);
    f.app.render();
    let before = grid.scroll_position();
    assert!(before.1 > 0.0, "the grid should have scrolled: {before:?}");
    let id = crate::domain::model::source::ContentId::bilibili("BV0", 1);
    assert!(f.ctx.ui.remove_card(&f.app, &id, "暂无内容"));
    f.app.render();
    assert_eq!(
        grid.scroll_position().1,
        before.1,
        "removing a card must not jump the scrollbar back"
    );
}

#[test]
fn returning_from_a_video_restores_the_grid_scroll_and_selection() {
    let f = fixture();
    let backend: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_provider(backend);
    let cards: Vec<_> = (0..30)
        .map(|index| Arc::new(card(&format!("BV{index}"), &format!("视频 {index}"))))
        .collect();
    let request = crate::domain::model::page::PageRequest {
        page: Page::History,
        page_no: 1,
        keyword: String::new(),
        tab: PageTab::History(HistoryTab::History),
    };
    ctx.cache.store_page(&request, &Loaded::Cards(cards));
    ctx.page.borrow_mut().enter(Screen::List(Page::History));
    crate::app::load::load(&ctx);
    f.app.render();
    let grid = ctx
        .ui
        .slots
        .active_grid
        .borrow()
        .clone()
        .expect("history grid");
    grid.select(8);
    grid.scroll_to_for_test(0.0, 4.0);
    f.app.render();
    let before = grid.scroll_position();
    assert!(before.1 > 0.0, "the grid should have scrolled: {before:?}");
    let selected = ctx.ui.selected_card().expect("selected card");
    assert_eq!(selected.title, "视频 8");

    ctx.open_video(selected);
    f.app.render();
    ctx.close_video();
    f.app.render();

    let restored = ctx
        .ui
        .slots
        .active_grid
        .borrow()
        .clone()
        .expect("history grid after returning");
    assert_eq!(
        restored.scroll_position().1,
        before.1,
        "returning from a video must keep the scrollbar where it was"
    );
    assert_eq!(
        ctx.ui
            .selected_card()
            .expect("selected card after returning")
            .id,
        crate::domain::model::source::ContentId::bilibili("BV8", 1)
    );
    ctx.cache.remove_page(&request);
}

#[test]
fn the_download_page_lists_only_active_downloads_in_the_progress_tab() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        queue.add(card("BV1", "第一个下载"));
        queue.add(card("BV2", "第二个下载"));
        queue.set_active_for_test(
            0,
            Arc::new(crate::domain::model::stream::Stream::test_stream(1, 4)),
        );
    }
    render(&f.ctx.view_context(), &Loaded::Download);
    let screen = f.app.render().text();
    assert!(screen.contains("下载中"), "{screen}");
    assert!(screen.contains("已下载"), "{screen}");
    assert!(screen.contains("第一个下载"), "{screen}");
    assert!(
        !screen.contains("第二个下载"),
        "only active downloads show in 下载中: {screen}"
    );
    assert!(screen.contains("25%"), "{screen}");
    assert!(screen.contains("取消"), "{screen}");
    assert!(
        !screen.contains("▶ 1"),
        "the new download card has no related stats: {screen}"
    );
    assert!(!screen.contains("01:00"), "{screen}");
    assert_eq!(
        f.ctx
            .ui
            .selected_card()
            .expect("the active card is selectable")
            .title,
        "第一个下载"
    );
}

#[test]
fn the_active_download_draws_a_progress_bar() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        queue.add(card("BV1", "正在下载"));
        queue.set_active_for_test(
            0,
            Arc::new(crate::domain::model::stream::Stream::test_stream(1, 4)),
        );
    }
    render(&f.ctx.view_context(), &Loaded::Download);
    let screen = f.app.render().text();
    assert!(screen.contains("正在下载"), "{screen}");
    assert!(screen.contains("25%"), "{screen}");
    assert!(screen.contains("取消"), "{screen}");
}

#[test]
fn parallel_downloads_each_get_a_progress_bar() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        queue.add(card("BV1", "第一个"));
        queue.add(card("BV2", "第二个"));
        queue.set_active_for_test(
            0,
            Arc::new(crate::domain::model::stream::Stream::test_stream(1, 4)),
        );
        queue.set_active_for_test(
            1,
            Arc::new(crate::domain::model::stream::Stream::test_stream(3, 4)),
        );
    }
    render(&f.ctx.view_context(), &Loaded::Download);
    let screen = f.app.render().text();
    assert!(screen.contains("第一个"), "{screen}");
    assert!(screen.contains("第二个"), "{screen}");
    assert!(screen.contains("25%"), "{screen}");
    assert!(screen.contains("75%"), "{screen}");
    assert!(
        screen.matches("取消").count() >= 2,
        "each active download gets its own cancel button: {screen}"
    );
}

#[test]
fn the_downloaded_tab_lists_finished_downloads() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    f.ctx
        .page
        .borrow_mut()
        .set_download_tab(DownloadTab::Downloaded);
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        queue.add(card("BV1", "已经下好"));
        queue.mark_completed(&crate::domain::model::source::ContentId::bilibili("BV1", 1));
        queue.add(card("BV2", "正在下载"));
        queue.set_active_for_test(
            1,
            Arc::new(crate::domain::model::stream::Stream::test_stream(1, 4)),
        );
    }
    render(&f.ctx.view_context(), &Loaded::Download);
    let screen = f.app.render().text();
    assert!(screen.contains("已经下好"), "{screen}");
    assert!(
        screen.contains("已下载 1"),
        "the 已下载 tab shows the total count: {screen}"
    );
    assert!(
        !screen.contains("正在下载"),
        "the 已下载 tab hides running downloads: {screen}"
    );
    assert!(
        !screen.contains("取消"),
        "a finished download has no cancel button: {screen}"
    );
    assert_eq!(
        screen.matches("已下载").count(),
        1,
        "only the tab says 已下载, not every finished card: {screen}"
    );
}

#[test]
fn the_downloaded_tab_deletes_with_r_and_the_card_button() {
    let f = fixture();
    crate::event::install(&f.ctx);
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    f.ctx
        .page
        .borrow_mut()
        .set_download_tab(DownloadTab::Downloaded);
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        queue.add(card("BVdel1", "第一个下载"));
        queue.mark_completed(&crate::domain::model::source::ContentId::bilibili(
            "BVdel1", 1,
        ));
        queue.add(card("BVdel2", "第二个下载"));
        queue.mark_completed(&crate::domain::model::source::ContentId::bilibili(
            "BVdel2", 1,
        ));
    }
    render(&f.ctx.view_context(), &Loaded::Download);
    f.app.render();
    let screen = f.app.render().text();
    assert!(
        screen.contains("删除"),
        "downloaded cards show a delete button: {screen}"
    );
    assert!(screen.contains("第一个下载"), "{screen}");
    assert!(screen.contains("第二个下载"), "{screen}");

    // `r` deletes the selected downloaded file and its record.
    f.app.press("r");
    f.app.advance(Duration::ZERO);
    assert!(
        f.ctx
            .downloads
            .borrow()
            .cards()
            .iter()
            .all(|card| card.id.display() != "BVdel1"),
        "r should drop the selected download record"
    );
    let screen = f.app.render().text();
    assert!(!screen.contains("第一个下载"), "{screen}");

    // The card's delete button removes the remaining one. Pick the bottom-most
    // 删 so the 已删除下载 toast at the top is not mistaken for the button.
    let capture = f.app.render();
    let mut button = None;
    for y in 0..capture.height {
        for x in 0..capture.width {
            if capture.cell(x, y).is_some_and(|cell| cell.symbol == "删")
                && button.is_none_or(|(_, by)| y > by)
            {
                button = Some((x, y));
            }
        }
    }
    let (x, y) = button.expect("the delete button");
    f.app.click(x as u16, y as u16);
    f.app.advance(Duration::ZERO);
    assert!(
        f.ctx.downloads.borrow().cards().is_empty(),
        "the delete button should drop the download record"
    );
    let screen = f.app.render().text();
    assert!(!screen.contains("第二个下载"), "{screen}");
    assert!(screen.contains("还没有已下载的视频"), "{screen}");
}

#[test]
fn the_delete_button_lights_up_in_filled_mode() {
    let f = filled_fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    f.ctx
        .page
        .borrow_mut()
        .set_download_tab(DownloadTab::Downloaded);
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        queue.add(card("BVfill", "填充模式下载"));
        queue.mark_completed(&crate::domain::model::source::ContentId::bilibili(
            "BVfill", 1,
        ));
    }
    render(&f.ctx.view_context(), &Loaded::Download);
    let capture = f.app.render();
    let (x, y) = find_cell(&capture, "删").expect("delete button");
    let idle = capture.cell(x, y).expect("cell").bg;
    f.app.hover(x as u16, y as u16);
    let hovered = f.app.render().cell(x, y).expect("cell").bg;
    assert_ne!(
        idle, hovered,
        "hover should paint the button in filled mode"
    );
    assert_eq!(hovered, f.ctx.tui.theme().accent);
}

#[test]
fn g_and_shift_g_jump_to_the_top_and_bottom_of_a_grid() {
    let f = fixture();
    crate::event::install(&f.ctx);
    f.ctx.page.borrow_mut().enter(Screen::List(Page::History));
    let cards: Vec<_> = (0..30)
        .map(|index| card(&format!("BVg{index}"), &format!("视频 {index}")).into())
        .collect();
    render(&f.ctx.view_context(), &Loaded::Cards(cards));
    f.app.render();
    let grid = f
        .ctx
        .ui
        .slots
        .active_grid
        .borrow()
        .clone()
        .expect("history grid");

    f.app.press("shift+g");
    f.app.render();
    assert_eq!(
        f.ctx.ui.selected_card().expect("selected after G").title,
        "视频 29"
    );
    assert!(grid.scroll_position().1 > 0.0, "G scrolls to the bottom");

    f.app.press("g");
    f.app.render();
    assert_eq!(
        f.ctx.ui.selected_card().expect("selected after g").title,
        "视频 0"
    );
    assert_eq!(grid.scroll_position().1, 0.0, "g scrolls back to the top");
}

#[test]
fn n_and_p_page_the_downloaded_list() {
    let f = fixture();
    crate::event::install(&f.ctx);
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    f.ctx
        .page
        .borrow_mut()
        .set_download_tab(DownloadTab::Downloaded);
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        for index in 0..30 {
            let bvid = format!("BVpage{index}");
            queue.add(card(&bvid, &format!("下载 {index}")));
            queue.mark_completed(&crate::domain::model::source::ContentId::bilibili(&bvid, 1));
        }
    }
    render(&f.ctx.view_context(), &Loaded::Download);
    f.app.render();
    let grid = f
        .ctx
        .ui
        .slots
        .active_grid
        .borrow()
        .clone()
        .expect("download grid");
    assert_eq!(grid.scroll_position().1, 0.0);
    let first = f.ctx.ui.selected_card().expect("selected card");
    assert_eq!(first.title, "下载 0");
    let top = f
        .app
        .render()
        .text()
        .lines()
        .position(|line| line.contains(&first.title))
        .expect("first card on screen");

    f.app.press("n");
    let screen = f.app.render().text();
    let scrolled = grid.scroll_position().1;
    assert!(scrolled > 0.0, "n should scroll the viewport: {scrolled}");
    let selected = f.ctx.ui.selected_card().expect("selected after n");
    assert_ne!(
        selected.title, "下载 0",
        "n moves the selection a page down"
    );
    let selected_row = screen
        .lines()
        .position(|line| line.contains(&selected.title))
        .expect("selected card on screen");
    assert_eq!(
        selected_row, top,
        "the selected card should sit where the first card sat on entry: {screen}"
    );

    f.app.press("p");
    f.app.render();
    assert_eq!(
        grid.scroll_position().1,
        0.0,
        "p should scroll back to the top"
    );
    assert_eq!(
        f.ctx.ui.selected_card().expect("selected after p").title,
        "下载 0"
    );
}

#[test]
fn switching_to_the_downloaded_tab_redraws_the_download_page() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        queue.add(card("BVdone", "已经完成"));
        queue.mark_completed(&crate::domain::model::source::ContentId::bilibili(
            "BVdone", 1,
        ));
    }
    crate::app::load::load(&f.ctx);
    let screen = f.app.render().text();
    assert!(
        !screen.contains("已经完成"),
        "the 下载中 tab hides finished downloads: {screen}"
    );
    let _ = f
        .ctx
        .ui
        .actions()
        .send(crate::action::Action::SetDownloadTab(
            DownloadTab::Downloaded,
        ));
    f.app.advance(Duration::ZERO);
    let screen = f.app.render().text();
    assert!(screen.contains("已经完成"), "{screen}");
}

#[test]
fn the_cancel_button_removes_the_active_download() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    let id = crate::domain::model::source::ContentId::bilibili("BVcancel", 1);
    {
        let mut queue = f.ctx.downloads.borrow_mut();
        queue.add(card("BVcancel", "测试下载项"));
        queue.set_active_for_test(
            0,
            Arc::new(crate::domain::model::stream::Stream::test_stream(1, 4)),
        );
    }
    render(&f.ctx.view_context(), &Loaded::Download);
    let capture = f.app.render();
    let (x, y) = find_cell(&capture, "取").expect("the cancel button");
    f.app.click(x as u16, y as u16);
    f.app.advance(Duration::ZERO);
    assert!(
        !f.ctx
            .downloads
            .borrow()
            .cards()
            .iter()
            .any(|card| card.id == id),
        "the cancelled download should be gone"
    );
    let screen = f.app.render().text();
    assert!(!screen.contains("测试下载项"), "{screen}");
    assert!(screen.contains("没有正在下载的视频"), "{screen}");
}

#[test]
fn an_empty_download_queue_says_so() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Download));
    render(&f.ctx.view_context(), &Loaded::Download);
    let screen = f.app.render().text();
    assert!(screen.contains("下载中"), "{screen}");
    assert!(screen.contains("已下载"), "{screen}");
    assert!(screen.contains("没有正在下载的视频"), "{screen}");
}

/// A card without an id (a live room, say) must not occupy the first slot:
/// it would be selected by default and make Enter, Space, and double click
/// appear dead until another card is picked.
#[test]
fn a_card_without_an_id_does_not_take_the_selection() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Recommend));
    render(
        &f.ctx.view_context(),
        &Loaded::Cards(vec![
            card("", "直播").into(),
            card("BV1", "真正的视频").into(),
        ]),
    );
    let screen = f.app.render().text();
    assert!(!screen.contains("直播"), "{screen}");
    let selected = f
        .ctx
        .ui
        .slots
        .active_grid
        .borrow()
        .as_ref()
        .and_then(|grid| grid.selected_card())
        .expect("the first playable card is selected");
    assert_eq!(selected.id.display(), "BV1");
}
