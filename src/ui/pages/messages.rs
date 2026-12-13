use crate::App;
use crate::api::{MessageLine, MessageThread, Thread};
use crate::ui::components::add_notice;
use crate::ui::pane::{self, Pane};
use crate::ui::state::Action;
use opentui::prelude::*;

pub(crate) fn render_messages(ctx: &App, threads: &[MessageThread]) {
    let theme = ctx.tui.theme();
    if threads.is_empty() {
        add_notice(&ctx.tui, &ctx.ui.layout.content, theme, "暂无消息会话");
        return;
    }

    let wanted = ctx.page.borrow().message.as_ref().map(|it| it.talker);
    let selected_index = wanted
        .and_then(|id| threads.iter().position(|thread| thread.talker_id == id))
        .unwrap_or(0);

    let (left, right) = crate::ui::layouts::split_page(ctx, " 消息 ", " 消息页面 ");
    // One line a session: the name, with the unread count when there is one.
    // The last message is what the right pane is for.
    let list = Select::new(&ctx.tui)
        .options(threads.iter().map(|thread| {
            if thread.unread > 0 {
                format!("{} ({})", thread.name, thread.unread)
            } else {
                thread.name.clone()
            }
        }))
        .show_description(false)
        .show_indicator(false)
        .colors(theme.foreground, Color::TRANSPARENT)
        .selected_colors(theme.foreground, crate::ui::style::hover_colors(theme).0)
        .grow(1.0)
        .select(selected_index);
    left.add(&list);
    list.focus();

    let selected = threads[selected_index].clone();
    let first = Thread::of(&selected);
    ctx.page.borrow_mut().message = Some(first.clone());

    // The change handler only records the thread and asks for the page again:
    // the page already draws the conversation in `page_state.message`.
    let page_state = ctx.page.clone();
    let actions = ctx.ui.actions.clone();
    let threads_for_list = threads.to_vec();
    list.on_change(move |_cx, index, _| {
        if let Some(thread) = threads_for_list.get(index) {
            page_state.borrow_mut().message = Some(Thread::of(thread));
            let _ = actions.send(Action::LoadPage);
        }
    });

    load_messages_into(ctx, &right, first, false);
}

fn load_messages_into(ctx: &App, right: &View, thread: Thread, force: bool) {
    let pane = Pane::new(ctx, right);
    let backend = ctx.backend.clone();
    let talker = thread.talker;
    let name = thread.name.clone();
    pane::thread(
        &pane,
        talker,
        force,
        move |app, right| {
            right.add(
                &Text::new(app, format!("@{name}"))
                    .bold()
                    .fg(app.theme().accent),
            );
            right.add(&Text::new(app, "加载中…").fg(app.theme().muted));
        },
        async move { backend.messages(talker).await },
        move |pane, result| fill_thread(pane, &thread, result),
    );
}

fn fill_thread(pane: &Pane, thread: &Thread, result: Result<Vec<MessageLine>, String>) {
    let app = &pane.tui;
    let right = &pane.target;
    let theme = app.theme();
    let name = &thread.name;
    right.clear();
    right.add(&Text::new(app, format!("@{name}")).bold().fg(theme.accent));
    let lines = match result {
        Ok(lines) => lines,
        Err(error) => {
            right.add(&Text::new(app, format!("加载失败：{error}")).fg(theme.error));
            return;
        }
    };

    let empty = lines.is_empty();
    let scroll = ScrollBox::new(app).grow(1.0).scrollbars(true);
    let log = View::new(app).column();
    for line in lines {
        let prefix = if line.outgoing {
            "我".to_string()
        } else {
            name.to_string()
        };
        log.add(
            &Text::new(app, format!("{prefix}: {}", line.text)).fg(if line.outgoing {
                theme.accent
            } else {
                theme.foreground
            }),
        );
    }
    if empty {
        log.add(&Text::new(app, "暂无消息").fg(theme.muted));
    }
    scroll.add(&log);
    right.add(&scroll);
    scroll.scroll_to_bottom();

    let input = Input::new(app).placeholder("输入消息，回车发送").grow(1.0);
    {
        let client = pane.client.clone();
        let actions = pane.ui.actions.clone();
        let talker = thread.talker;
        input.on_submit(move |cx, text| {
            let text = text.trim().to_string();
            if text.is_empty() {
                return;
            }
            let client = client.clone();
            let future = async move {
                client
                    .message()
                    .send(talker, &text)
                    .await
                    .map_err(|error| error.to_string())
            };
            let actions = actions.clone();
            let _ = cx.app().spawn(future, move |_cx, result| {
                if result.is_ok() {
                    // The sent message is not in the cached log: drop it so
                    // the reload fetches the conversation again. The session
                    // list's "last message" is stale too, so drop it as well.
                    crate::cache::remove(&crate::cache::thread_key(talker));
                    crate::cache::remove(&crate::cache::key_for(
                        crate::app::page::Page::Messages,
                        1,
                        "",
                        0,
                    ));
                    let _ = actions.send(Action::LoadPage);
                }
            });
        });
    }
    right.add(&input);
}
