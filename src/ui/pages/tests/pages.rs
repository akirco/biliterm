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

/// Switching the active source rebuilds the sidebar from the new provider's
/// capabilities and moves off a page it cannot open.
#[test]
fn switching_source_filters_navigation_and_keeps_a_supported_page() {
    let f = switchable_fixture();
    assert_eq!(f.ctx.ui.layout.nav.pages().len(), 8);
    f.ctx.page.borrow_mut().screen = Screen::List(Page::Popular);
    let _ = f
        .ctx
        .ui
        .actions
        .send(crate::ui::state::Action::SetSource(Source::YouTube));
    f.app.advance(Duration::ZERO);
    assert_eq!(f.ctx.providers.source(), Source::YouTube);
    assert_eq!(
        f.ctx.ui.layout.nav.pages(),
        vec![Page::Recommend, Page::Search]
    );
    assert_eq!(
        f.ctx.page.borrow().screen,
        Screen::List(Page::Recommend),
        "a page the new source cannot open falls back to its first page"
    );
    let screen = f.app.render().text();
    assert!(screen.contains("推荐"), "{screen}");
    assert!(screen.contains("搜索"), "{screen}");
    assert!(
        !screen.contains("消息"),
        "unsupported pages are left out of the sidebar: {screen}"
    );
}
