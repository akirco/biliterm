use crate::App;
use crate::app::load::pane::{self, Cards, Pane};
use crate::model::page::{Page, Screen};
use crate::model::{Card, FollowUser};
use crate::theme::ThemeExt;
use crate::ui::components::add_notice;
use crate::ui::components::text_button;
use crate::ui::components::toast::notify_toast;
use crate::ui::state::Action;
use opentui::prelude::*;

pub(crate) fn render_following(ctx: &App, users: &[FollowUser], total: i64) {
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

    // The list is one page of 50 users; the title names the page so it is
    // clear there are more (n/p turn the page).
    let pages = if total > 0 {
        (total as usize).div_ceil(50).max(1)
    } else {
        1
    };
    let page_no = ctx.page.borrow().page_no.max(1) as usize;
    let title = format!(" 关注 {}/{} ", page_no.min(pages), pages);
    let (left, right) = crate::ui::layouts::split_page(ctx, &title, " 投稿 ");
    // A borderless panel has no frame to carry its title, so the page number
    // goes in a header line above the list instead.
    if theme.filled() {
        left.add(&Text::new(&ctx.tui, title.trim()).bold().fg(theme.accent));
    }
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

/// The right pane's header: the nickname line with the 取关 button at its
/// right edge, then the signature.
fn user_header(
    app: &opentui::prelude::App,
    right: &View,
    name: &str,
    sign: &str,
    button: Option<&View>,
) {
    let theme = app.theme();
    let row = View::new(app)
        .row()
        .justify(Justify::SpaceBetween)
        .align_items(Align::Center);
    row.add(
        &Text::new(app, format!("@{name} 的投稿"))
            .bold()
            .fg(theme.accent),
    );
    if let Some(button) = button {
        row.add(button);
    }
    right.add(&row);
    right.add(&Text::new(app, sign.to_string()).fg(theme.muted));
}

/// The 取关 button in the header row: unfollows the selected user and reloads
/// the following page so they leave the list.
fn unfollow_button(pane: &Pane, mid: i64) -> View {
    let app = &pane.tui;
    let theme = app.theme();
    let (button, _) = text_button(app, theme, "取关", 8.0, 6.0, &pane.ui.hover);
    let client = pane.client.clone();
    let login = pane.login.clone();
    let weak = pane.weak();
    let toast = pane.ui.toast.clone();
    button.on_click(move |cx, _event| {
        let Some(base) = weak.upgrade() else {
            return;
        };
        if !crate::ui::dialogs::login::ensure(
            cx.app(),
            &base.cache,
            &client,
            &login,
            &base.ui,
            None,
        ) {
            return;
        }
        let future_client = client.clone();
        let future = async move {
            future_client
                .user()
                .unfollow(mid)
                .await
                .map_err(|error| error.to_string())
        };
        let weak = weak.clone();
        let toast = toast.clone();
        let _ = cx.app().spawn(future, move |cx, result| {
            let Some(base) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(response) if response.code == 0 => {
                    // Drop the cached following pages so the list drops the
                    // user; the next page may have shifted too.
                    let page_no = base.page.borrow().page_no.max(1);
                    for page_no in [page_no, page_no + 1] {
                        base.cache.remove_page(&crate::model::page::PageRequest {
                            page: Page::Following,
                            page_no,
                            keyword: String::new(),
                            tab: 0,
                        });
                    }
                    notify_toast(cx.app(), &toast, "已取消关注");
                    let _ = base.ui.actions.send(Action::RefreshPage);
                }
                Ok(response) => {
                    notify_toast(cx.app(), &toast, &format!("取关失败：{}", response.message));
                }
                Err(error) => {
                    notify_toast(cx.app(), &toast, &format!("取关失败：{error}"));
                }
            }
        });
    });
    button
}

fn load_user_videos(pane: &Pane, mid: i64, name: String, sign: String, page: u32) {
    let backend = pane.backend.clone();
    let fill_name = name.clone();
    let fill_sign = sign.clone();
    pane::cards(
        pane,
        &Cards::User { mid, page },
        move |app, right| {
            user_header(app, right, &name, &sign, None);
            right.add(&Text::new(app, "加载中…").fg(app.theme().muted));
        },
        async move { backend.user_videos(mid, page).await },
        move |pane, result| fill_user_videos(pane, mid, &fill_name, &fill_sign, result),
    );
}

fn fill_user_videos(
    pane: &Pane,
    mid: i64,
    name: &str,
    sign: &str,
    result: Result<Vec<Card>, String>,
) {
    let target = &pane.target;
    target.clear();
    let button = unfollow_button(pane, mid);
    user_header(&pane.tui, target, name, sign, Some(&button));
    super::fill_side_results(pane, "该用户没有可见投稿", result);
}
