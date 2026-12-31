use crate::action::Action;
use crate::model::page::MessageTab;
use crate::model::{MessageLine, MessageThread, NoticeItem, Thread};
use crate::ui::components::{Tab, add_notice};
use crate::ui::context::ViewContext;
use opentui::prelude::*;
use std::fmt::Write as _;

/// The 消息 page's four tabs, like the 历史 page's tab bar.
fn message_tabs(ctx: &ViewContext) {
    let theme = ctx.tui.theme();
    let current = ctx.page.message_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(2);
    for (tab, name, cells) in [
        (MessageTab::Sessions, "私信", 4usize),
        (MessageTab::Replies, "回复与@", 7),
        (MessageTab::Likes, "收到喜欢", 8),
        (MessageTab::Followers, "新增粉丝", 8),
    ] {
        let view = Tab::new(&ctx.tui, theme, name, tab == current, cells);
        view.hover(theme);
        let action_sender = ctx.action_sender.clone();
        view.view.on_click(move |_cx, _event| {
            let _ = action_sender.send(Action::SetMessageTab(tab));
        });
        tab_bar.add(&view.view);
    }
    ctx.ui.layout.content.add(&tab_bar);
}

pub(crate) fn render_messages(ctx: &ViewContext, threads: &[MessageThread]) {
    let theme = ctx.tui.theme();
    message_tabs(ctx);
    let wanted = ctx.page.message.clone();
    // A conversation opened from a user's homepage may not have a session yet:
    // put the user in the list so the shared thread pane can open it.
    let extra = wanted
        .as_ref()
        .filter(|thread| !threads.iter().any(|item| item.talker_id == thread.talker))
        .map(|thread| MessageThread {
            talker_id: thread.talker,
            name: crate::ui::format::clip(&thread.name, 14),
            last: String::new(),
            unread: 0,
        });
    if extra.is_none() && threads.is_empty() {
        add_notice(&ctx.tui, &ctx.ui.layout.content, theme, "暂无消息会话");
        return;
    }

    let selected_index = wanted
        .as_ref()
        .and_then(|thread| {
            extra
                .iter()
                .chain(threads)
                .position(|item| item.talker_id == thread.talker)
        })
        .unwrap_or(0);

    let (left, right) = crate::ui::layouts::split_page(ctx, " 消息 ", " 消息页面 ");
    // One line a session: the name, with the unread count when there is one.
    // The last message is what the right pane is for.
    let list = Select::new(&ctx.tui)
        .options(extra.iter().chain(threads).map(|thread| {
            if thread.unread > 0 {
                format!(
                    "{} ({})",
                    crate::ui::format::clip(&thread.name, 14),
                    thread.unread
                )
            } else {
                crate::ui::format::clip(&thread.name, 14)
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
    *ctx.ui.slots.secondary.borrow_mut() = Some(list.clone());

    let entries: Vec<i64> = extra
        .iter()
        .chain(threads)
        .map(|thread| thread.talker_id)
        .collect();
    let name = crate::ui::format::clip(
        extra
            .iter()
            .chain(threads)
            .nth(selected_index)
            .map_or("", |thread| thread.name.as_str()),
        14,
    );

    // The change handler asks the controller to select the thread; the
    // controller records the new selection and debounces the reload.
    let action_sender = ctx.action_sender.clone();
    list.on_change(move |_cx, index, _| {
        if let Some(&talker) = entries.get(index) {
            let _ = action_sender.send(Action::SelectThread(talker));
        }
    });

    right.add(
        &Text::new(&ctx.tui, format!("@{name}"))
            .bold()
            .fg(theme.accent),
    );
    right.add(&Text::new(&ctx.tui, "加载中…").fg(theme.muted));
}

/// Draw one of the notification tabs (回复与@ / 收到喜欢 / 新增粉丝) as a
/// scrollable list inside a card: a framed panel in border mode, a filled
/// surface block in borderless mode. Reply text wraps instead of being cut at
/// the panel edge.
pub(crate) fn render_notices(ctx: &ViewContext, items: &[NoticeItem]) {
    let theme = ctx.tui.theme();
    message_tabs(ctx);
    if items.is_empty() {
        add_notice(&ctx.tui, &ctx.ui.layout.content, theme, "暂无消息");
        return;
    }
    let card = crate::ui::style::panel(&ctx.tui, theme, ctx.ui.appearance.border())
        .grow(1.0)
        .padding(1)
        .column();
    let scroll = ScrollBox::new(&ctx.tui).grow(1.0).scrollbars(true);
    let list = View::new(&ctx.tui).column().gap(1);
    for item in items {
        let entry = View::new(&ctx.tui).column();
        let mut header = format!(
            "@{} {}",
            crate::ui::format::clip(&item.who, 16),
            item.action
        );
        if item.time > 0 {
            let _ = write!(header, "  {}", crate::ui::format::date_time(item.time));
        }
        entry.add(&Text::new(&ctx.tui, header).fg(theme.foreground));
        let mut description = item.detail.clone();
        if !item.title.is_empty() {
            if !description.is_empty() {
                description.push_str("  ");
            }
            let _ = write!(description, "（{}）", item.title);
        }
        if !description.is_empty() {
            entry.add(
                &Text::new(&ctx.tui, description)
                    .fg(theme.muted)
                    .wrap(WrapMode::Word),
            );
        }
        list.add(&entry);
    }
    scroll.add(&list);
    card.add(&scroll);
    ctx.ui.layout.content.add(&card);
    *ctx.ui.slots.notice_scroll.borrow_mut() = Some(scroll);
}

/// Fill the thread pane once the controller has fetched one conversation.
pub(crate) fn fill_thread(
    ctx: &ViewContext,
    target: &View,
    thread: &Thread,
    result: Result<Vec<MessageLine>, String>,
) {
    let app = &ctx.tui;
    let theme = app.theme();
    let name = &thread.name;
    target.clear();
    target.add(&Text::new(app, format!("@{name}")).bold().fg(theme.accent));
    let lines = match result {
        Ok(lines) => lines,
        Err(error) => {
            target.add(&Text::new(app, format!("加载失败：{error}")).fg(theme.error));
            return;
        }
    };

    let empty = lines.is_empty();
    let scroll = ScrollBox::new(app).grow(1.0).scrollbars(true);
    let log = View::new(app).column();
    for line in lines {
        let prefix = if line.outgoing { "我" } else { name.as_str() };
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
    target.add(&scroll);
    scroll.scroll_to_bottom();

    let input = Input::new(app).placeholder("输入消息，回车发送").grow(1.0);
    {
        let action_sender = ctx.action_sender.clone();
        let talker = thread.talker;
        input.on_submit(move |_cx, text| {
            let text = text.trim().to_string();
            if text.is_empty() {
                return;
            }
            let _ = action_sender.send(Action::SendMessage { talker, text });
        });
    }
    target.add(&input);
}
