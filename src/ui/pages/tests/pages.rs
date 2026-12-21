use super::*;

#[test]
fn history_draws_both_tabs_and_the_cards() {
    let f = fixture();
    render_history(&f.ctx.view_context(), &[card("BV1", "看过的视频")], None);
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
        Loaded::Cards(vec![card("BV1", "热门里的视频")]),
    );
    let screen = f.app.render().text();
    assert!(screen.contains("热门里的视频"), "{screen}");
}
