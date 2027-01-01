use super::*;

/// Moving from a page with a search field and card grid to another page drops
/// the old screen's slots; the new page mounts its own widgets in their place.
#[test]
fn switching_pages_clears_the_previous_screen_slots() {
    let f = fixture();
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Search));
    f.ctx.page.borrow_mut().submit_search("rust");
    render(
        &f.ctx.view_context(),
        &Loaded::Cards(vec![card("BV1", "一").into()]),
    );
    assert!(f.ctx.ui.slots.search_input.borrow().is_some());
    assert!(f.ctx.ui.slots.active_grid.borrow().is_some());

    f.ctx.page.borrow_mut().enter(Screen::List(Page::Mine));
    f.ctx.page.borrow_mut().set_mine_tab(MineTab::Settings);
    render(
        &f.ctx.view_context(),
        &Loaded::Profile(Box::new(Profile {
            name: "测试用户".to_string(),
            uid: AuthorId::bilibili(42),
            level: 6,
            coins: 12.5,
            sign: "签名".to_string(),
            videos: Vec::new(),
            following: None,
        })),
    );
    assert!(
        f.ctx.ui.slots.search_input.borrow().is_none(),
        "the search field must not survive a page switch"
    );
    assert!(
        f.ctx.ui.slots.active_grid.borrow().is_none(),
        "the previous page's grid must not survive a page switch"
    );
    assert!(
        f.ctx.ui.slots.profile_panel.borrow().is_some(),
        "the new page mounts its own panel"
    );
}

/// A split page mounts a side list, both panels, and a debounce timer. Leaving
/// it must clear all of them and cancel the timer.
#[test]
fn switching_from_a_split_page_clears_its_slots_and_timer() {
    let f = fixture();
    let users = vec![FollowUser {
        author_id: AuthorId::bilibili(9_000_000_201),
        name: "测试UP".to_string(),
        sign: String::new(),
    }];
    f.ctx.page.borrow_mut().enter(Screen::List(Page::Following));
    render_following(&f.ctx.view_context(), &users, 1);
    assert!(f.ctx.ui.slots.secondary.borrow().is_some());
    assert!(f.ctx.ui.slots.split_panels.borrow().is_some());

    let timer = f.ctx.tui.set_timeout(Duration::from_secs(30), |_cx| {});
    f.ctx.ui.replace_list_timer(Some(timer));
    assert!(f.ctx.ui.slots.list_timer.borrow().is_some());

    f.ctx.page.borrow_mut().enter(Screen::List(Page::History));
    render(&f.ctx.view_context(), &Loaded::Cards(Vec::new()));
    assert!(f.ctx.ui.slots.secondary.borrow().is_none());
    assert!(f.ctx.ui.slots.split_panels.borrow().is_none());
    assert!(f.ctx.ui.slots.list_timer.borrow().is_none());
    assert!(f.ctx.ui.slots.notice_scroll.borrow().is_none());
    assert!(f.ctx.ui.slots.profile_panel.borrow().is_none());
    assert!(f.ctx.ui.slots.active_grid.borrow().is_none());
}
