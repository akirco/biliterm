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
        f.ctx.page.borrow_mut().screen = Screen::List(Page::Popular);
    }
    render(
        &f.ctx.view_context(),
        &Loaded::Cards(vec![card("BV1", "热门里的视频").into()]),
    );
    let screen = f.app.render().text();
    assert!(screen.contains("热门里的视频"), "{screen}");
}

/// A card without an id (a live room, say) must not occupy the first slot:
/// it would be selected by default and make Enter, Space, and double click
/// appear dead until another card is picked.
#[test]
fn a_card_without_an_id_does_not_take_the_selection() {
    let f = fixture();
    f.ctx.page.borrow_mut().screen = Screen::List(Page::Recommend);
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
        .lists
        .active_grid
        .borrow()
        .as_ref()
        .and_then(|grid| grid.selected_card().cloned())
        .expect("the first playable card is selected");
    assert_eq!(selected.id.display(), "BV1");
}
