use crate::App;
use crate::app::load::pane::{self, Pane};
use crate::model::page::{Page, Screen};
use crate::model::{MessageLine, MessageThread, NoticeItem, Thread};
use crate::ui::components::{Tab, add_notice};
use crate::ui::state::Action;
use opentui::prelude::*;

/// The 消息 page's four tabs, like the 历史 page's tab bar.
fn message_tabs(ctx: &App) {
    let theme = ctx.tui.theme();
    let current = ctx.page.borrow().message_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(2);
    for (index, (name, cells)) in [
        ("私信", 4usize),
        ("回复与@", 7),
        ("收到喜欢", 8),
        ("新增粉丝", 8),
    ]
    .into_iter()
    .enumerate()
    {
        let tab = Tab::new(&ctx.tui, theme, name, index == current, cells);
        tab.hover(theme);
        let page_state = ctx.page.clone();
        let actions = ctx.ui.actions.clone();
        tab.view.on_click(move |_cx, _event| {
            page_state.borrow_mut().message_tab = index;
            let _ = actions.send(Action::LoadPage);
        });
        tab_bar.add(&tab.view);
    }
    ctx.ui.layout.content.add(&tab_bar);
}

pub(crate) fn render_messages(ctx: &App, threads: &[MessageThread]) {
    let theme = ctx.tui.theme();
    message_tabs(ctx);
    let wanted = ctx.page.borrow().message.clone();
    // A conversation opened from a user's homepage may not have a session yet:
    // put the user in the list so the shared thread pane can open it.
    let mut threads = threads.to_vec();
    if let Some(thread) = &wanted
        && !threads.iter().any(|item| item.talker_id == thread.talker)
    {
        threads.insert(
            0,
            MessageThread {
                talker_id: thread.talker,
                name: thread.name.clone(),
                last: String::new(),
                unread: 0,
            },
        );
    }
    if threads.is_empty() {
        add_notice(&ctx.tui, &ctx.ui.layout.content, theme, "暂无消息会话");
        return;
    }

    let selected_index = wanted
        .as_ref()
        .and_then(|thread| {
            threads
                .iter()
                .position(|item| item.talker_id == thread.talker)
        })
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

    // The change handler records the thread and debounces the reload, so a
    // fast wheel scroll only opens the conversation it stops on.
    let page_state = ctx.page.clone();
    let actions = ctx.ui.actions.clone();
    let timer_slot = ctx.ui.lists.list_timer.clone();
    let weak = ctx.weak();
    let threads_for_list = threads;
    list.on_change(move |cx, index, _| {
        if let Some(thread) = threads_for_list.get(index) {
            page_state.borrow_mut().message = Some(Thread::of(thread));
            super::debounce_reload(
                cx,
                &timer_slot,
                Screen::List(Page::Messages),
                &weak,
                &actions,
            );
        }
    });

    load_messages_into(ctx, &right, first, false);
}

/// Draw one of the notification tabs (回复与@ / 收到喜欢 / 新增粉丝) as a
/// selectable list inside a card: a framed panel in border mode, a filled
/// surface block in borderless mode.
pub(crate) fn render_notices(ctx: &App, items: &[NoticeItem]) {
    let theme = ctx.tui.theme();
    message_tabs(ctx);
    if items.is_empty() {
        add_notice(&ctx.tui, &ctx.ui.layout.content, theme, "暂无消息");
        return;
    }
    let options: Vec<(String, String)> = items
        .iter()
        .map(|item| {
            let mut name = format!("@{} {}", item.who, item.action);
            if item.time > 0 {
                name.push_str(&format!("  {}", crate::format::format_datetime(item.time)));
            }
            let mut description = item.detail.clone();
            if !item.title.is_empty() {
                if !description.is_empty() {
                    description.push_str("  ");
                }
                description.push_str(&format!("（{}）", item.title));
            }
            (name, description)
        })
        .collect();
    let card = crate::ui::style::panel(&ctx.tui, theme)
        .grow(1.0)
        .padding(1)
        .column();
    let list = Select::new(&ctx.tui)
        .options(options)
        .show_description(true)
        .show_indicator(false)
        .show_scroll_indicator(true)
        .item_spacing(1)
        .colors(theme.foreground, Color::TRANSPARENT)
        .selected_colors(theme.highlight_fg, crate::ui::style::hover_colors(theme).0)
        .description_colors(theme.muted, theme.foreground)
        .grow(1.0);
    card.add(&list);
    ctx.ui.layout.content.add(&card);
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
        let cache = pane.cache.clone();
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
            let cache = cache.clone();
            let _ = cx.app().spawn(future, move |_cx, result| {
                if result.is_ok() {
                    // The sent message is not in the cached log: drop it so
                    // the reload fetches the conversation again. The session
                    // list's "last message" is stale too, so drop it as well.
                    cache.remove_thread(talker);
                    cache.remove_page(&crate::model::page::PageRequest {
                        page: Page::Messages,
                        page_no: 1,
                        keyword: String::new(),
                        tab: 0,
                    });
                    let _ = actions.send(Action::LoadPage);
                }
            });
        });
    }
    right.add(&input);
}
