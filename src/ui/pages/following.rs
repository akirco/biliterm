use crate::App;
use crate::api::{Card, FollowUser};
use crate::app::page::{Page, Screen};
use crate::ui::components::add_notice;
use crate::ui::pane::{self, Cards, Pane};
use opentui::prelude::*;

pub(crate) fn render_following(ctx: &App, users: &[FollowUser]) {
    let theme = ctx.tui.theme();
    if users.is_empty() {
        add_notice(
            &ctx.tui,
            &ctx.ui.layout.content,
            theme,
            "还没有关注任何用户",
        );
        return;
    }

    let (left, right) = crate::ui::layouts::split_page(ctx, " 关注 ", " 投稿 ");
    let (wanted_mid, page) = {
        let page_state = ctx.page.borrow();
        (page_state.following_mid, page_state.following_page.max(1))
    };
    let selected_index = wanted_mid
        .and_then(|mid| users.iter().position(|user| user.mid == mid))
        .unwrap_or(0);
    let options: Vec<String> = users.iter().map(|user| user.name.clone()).collect();
    // The built-in select: it draws the list, handles clicks and scrolling,
    // and reports a move through `on_change`.
    let list = Select::new(&ctx.tui)
        .options(options)
        .show_description(false)
        .show_indicator(false)
        .colors(theme.foreground, Color::TRANSPARENT)
        .selected_colors(theme.foreground, crate::ui::style::hover_colors(theme).0)
        .grow(1.0)
        .select(selected_index);
    left.add(&list);
    *ctx.ui.lists.secondary.borrow_mut() = Some(list.clone());

    // The change handler records the selection and debounces the reload: a
    // fast wheel scroll crosses many users, and only the one it stops on
    // should fetch its uploads. The handler does not own the view tree.
    let page_state = ctx.page.clone();
    let actions = ctx.ui.actions.clone();
    let timer_slot = ctx.ui.lists.list_timer.clone();
    let weak = ctx.weak();
    let users_for_list = users.to_vec();
    list.on_change(move |cx, index, _option| {
        if let Some(user) = users_for_list.get(index) {
            {
                let mut page = page_state.borrow_mut();
                page.following_mid = Some(user.mid);
                page.following_page = 1;
            }
            super::debounce_reload(
                cx,
                &timer_slot,
                Screen::List(Page::Following),
                &weak,
                &actions,
            );
        }
    });

    let first = users[selected_index].clone();
    if wanted_mid != Some(first.mid) {
        ctx.page.borrow_mut().following_mid = Some(first.mid);
    }
    let pane = Pane::new(ctx, &right);
    load_user_videos(&pane, first.mid, first.name, first.sign, page);
}

fn load_user_videos(pane: &Pane, mid: i64, name: String, sign: String, page: u32) {
    let backend = pane.backend.clone();
    let fill_name = name.clone();
    let fill_sign = sign.clone();
    pane::cards(
        pane,
        &Cards::User { mid, page },
        move |app, right| {
            right.add(
                &Text::new(app, format!("@{name} 的投稿"))
                    .bold()
                    .fg(app.theme().accent),
            );
            right.add(&Text::new(app, sign).fg(app.theme().muted));
            right.add(&Text::new(app, "加载中…").fg(app.theme().muted));
        },
        async move { backend.user_videos(mid, page).await },
        move |pane, result| fill_user_videos(pane, &fill_name, &fill_sign, result),
    );
}

fn fill_user_videos(pane: &Pane, name: &str, sign: &str, result: Result<Vec<Card>, String>) {
    super::fill_side_cards(
        pane,
        format!("@{name} 的投稿"),
        Some(sign),
        "该用户没有可见投稿",
        result,
    );
}
