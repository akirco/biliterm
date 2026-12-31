use crate::action::Action;
use crate::model::Card;
use crate::model::FollowUser;
use crate::model::source::AuthorId;
use crate::theme::ThemeExt;
use crate::ui::components::add_notice;
use crate::ui::components::text_button;
use crate::ui::context::ViewContext;
use opentui::prelude::*;
use std::sync::Arc;

pub(crate) fn render_following(ctx: &ViewContext, users: &[FollowUser], total: i64) {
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
    let page_no = ctx.page.page_no.max(1) as usize;
    let title = format!(" 关注 {}/{} ", page_no.min(pages), pages);
    let (left, right) = crate::ui::layouts::split_page(ctx, &title, " 投稿 ");
    // A borderless panel has no frame to carry its title, so the page number
    // goes in a header line above the list instead.
    if theme.is_filled() {
        left.add(&Text::new(&ctx.tui, title.trim()).bold().fg(theme.accent));
    }
    let wanted_author = ctx.page.following_author.clone();
    let selected_index = wanted_author
        .as_ref()
        .and_then(|author| {
            users
                .iter()
                .position(|user| &user.author_id == author.as_ref())
        })
        .unwrap_or(0);
    let options: Vec<String> = users
        .iter()
        .map(|user| crate::ui::format::clip(&user.name, 18))
        .collect();
    // The built-in select: it draws the list, handles clicks and scrolling,
    // and reports a move through on_change.
    let list = Select::new(&ctx.tui)
        .options(options)
        .show_description(false)
        .show_indicator(false)
        .colors(theme.foreground, Color::TRANSPARENT)
        .selected_colors(theme.foreground, crate::ui::style::hover_colors(theme).0)
        .grow(1.0)
        .select(selected_index);
    left.add(&list);
    *ctx.ui.slots.secondary.borrow_mut() = Some(list.clone());

    // The change handler asks the controller to select the user; the
    // controller records the choice and debounces the reload.
    let action_sender = ctx.action_sender.clone();
    list.on_change(move |_cx, index, _option| {
        let _ = action_sender.send(Action::SelectFollowing(index));
    });

    right.add(&Text::new(&ctx.tui, "加载中…").fg(theme.muted));
}

/// The right pane's header: the nickname line with the button at its right
/// edge, then the signature.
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
        &Text::new(
            app,
            format!("@{} 的投稿", crate::ui::format::clip(name, 16)),
        )
        .bold()
        .fg(theme.accent),
    );
    if let Some(button) = button {
        row.add(button);
    }
    right.add(&row);
    right.add(&Text::new(app, crate::ui::format::clip(sign, 30)).fg(theme.muted));
}

/// The unfollow button in the header row: asks the controller to unfollow the
/// selected user and refresh the page.
fn unfollow_button(ctx: &ViewContext, author: &AuthorId) -> View {
    let theme = ctx.tui.theme();
    let (button, _) = text_button(
        &ctx.tui,
        theme,
        "取关",
        8.0,
        6.0,
        &ctx.ui.hover,
        ctx.ui.appearance.border(),
    );
    let action_sender = ctx.action_sender.clone();
    let author = author.clone();
    button.on_click(move |_cx, _event| {
        let _ = action_sender.send(Action::Unfollow(author.clone()));
    });
    button
}

/// Fill the right pane once the controller has fetched the selected user's
/// uploads.
pub(crate) fn fill_user_videos(
    ctx: &ViewContext,
    target: &View,
    author: &AuthorId,
    name: &str,
    sign: &str,
    result: Result<Vec<Arc<Card>>, String>,
) {
    target.clear();
    let button = unfollow_button(ctx, author);
    user_header(&ctx.tui, target, name, sign, Some(&button));
    super::fill_side_results(ctx, target, "该用户没有可见投稿", result);
}
