use super::*;

#[test]
fn an_empty_message_list_says_so() {
    let f = fixture();
    render_messages(&f.ctx.view_context(), &[]);
    let screen = f.app.render().text();
    assert!(screen.contains("暂无消息会话"), "{screen}");
}

/// The 私信 button opens the 消息 page on a user who has no session yet: the
/// user is added to the list so the shared thread pane can open the chat.
#[test]
fn a_message_to_a_user_without_a_session_opens_the_thread() {
    let f = fixture();
    let mid = 9_000_000_008;
    f.ctx.cache.remove_thread(mid);
    f.ctx
        .page
        .borrow_mut()
        .select_thread(crate::domain::model::Thread {
            talker: mid,
            name: "丙".to_string(),
        });
    let backend: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_provider(backend);
    render_messages(&ctx.view_context(), &[]);
    let screen = f.app.render().text();
    assert!(screen.contains("丙"), "{screen}");
    assert!(
        screen.contains("@丙"),
        "the thread pane should open: {screen}"
    );
    assert!(!screen.contains("暂无消息会话"), "{screen}");
}

/// The 消息 page has four tabs; the notification tabs draw one line per
/// notice.
#[test]
fn the_message_page_shows_the_four_tabs_and_notices() {
    let f = fixture();
    {
        let mut page = f.ctx.page.borrow_mut();
        page.enter(Screen::List(Page::Messages));
        page.set_message_tab(MessageTab::Replies);
    }
    let items = [crate::domain::model::NoticeItem {
        who: "甲".to_string(),
        action: "回复了你".to_string(),
        detail: "你好".to_string(),
        title: "视频标题".to_string(),
        time: 0,
    }];
    render_notices(&f.ctx.view_context(), &items);
    let screen = f.app.render().text();
    for tab in ["私信", "回复与@", "收到喜欢", "新增粉丝"] {
        assert!(screen.contains(tab), "missing tab {tab}: {screen}");
    }
    assert!(screen.contains("回复了你"), "{screen}");
    assert!(screen.contains("你好"), "{screen}");
    assert!(screen.contains("视频标题"), "{screen}");
}

/// A reply longer than the card wraps onto the next lines instead of being
/// clipped at the right edge.
#[test]
fn a_long_reply_wraps_instead_of_being_cut_off() {
    let f = fixture();
    {
        let mut page = f.ctx.page.borrow_mut();
        page.enter(Screen::List(Page::Messages));
        page.set_message_tab(MessageTab::Replies);
    }
    let detail = format!("{}结尾标记", "这是一条很长的回复内容。".repeat(12));
    let items = [crate::domain::model::NoticeItem {
        who: "甲".to_string(),
        action: "回复了你".to_string(),
        detail,
        title: "视频标题".to_string(),
        time: 0,
    }];
    render_notices(&f.ctx.view_context(), &items);
    let screen = f.app.render().text();
    assert!(screen.contains("结尾标记"), "{screen}");
}

/// A session row is one line: the name, with the unread count when there is
/// one. The last message belongs to the conversation pane, not the list.
#[test]
fn the_message_list_shows_only_the_names() {
    let f = fixture();
    // Talkers nobody uses, so the cache cannot answer for the right pane.
    let threads = [
        MessageThread {
            talker_id: 9_000_000_006,
            name: "甲".to_string(),
            last: "最后一条甲".to_string(),
            unread: 2,
        },
        MessageThread {
            talker_id: 9_000_000_007,
            name: "乙".to_string(),
            last: "最后一条乙".to_string(),
            unread: 0,
        },
    ];
    for thread in &threads {
        f.ctx.cache.remove_thread(thread.talker_id);
    }
    let backend: Arc<dyn Provider> = Arc::new(Fake { videos: Vec::new() });
    let ctx = f.ctx.with_provider(backend);
    render_messages(&ctx.view_context(), &threads);
    let screen = f.app.render().text();
    assert!(screen.contains("甲 (2)"), "{screen}");
    assert!(screen.contains("乙"), "{screen}");
    assert!(
        !screen.contains("最后一条"),
        "the list should not repeat the last message: {screen}"
    );
}
