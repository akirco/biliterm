//! The search page: the query field and its results, with the trending list
//! standing in while the field is empty.

pub mod trending;

use trending::render_trending;
pub use trending::{TrendingList, fill_trending, move_trending, turn_trending_page};

use crate::components::add_notice;
use crate::context::ViewContext;
use crate::layouts::results_view;
use crate::pages::main_grid;
use crate::style::{input_box, style_input};
use biliterm_core::action::Action;
use biliterm_core::model::Card;
use opentui::prelude::*;
use std::sync::Arc;

pub fn render_search(ctx: &ViewContext, cards: &[Arc<Card>], notice: Option<&str>) {
    let theme = ctx.tui.theme();
    // The same field the comment box uses: a framed row in border mode, a
    // filled strip on the page in borderless mode.
    let (holder, bar) = input_box(&ctx.tui, theme, Some(" 搜索 "), ctx.ui.appearance.border());
    let input = Input::new(&ctx.tui)
        .placeholder("输入关键词，回车搜索")
        .grow(1.0);
    style_input(&input, theme);
    let keyword = ctx.page.keyword.clone();
    if !keyword.is_empty() {
        input.set_value(&keyword);
    }
    *ctx.ui.slots.search_input.borrow_mut() = Some(input.clone());
    bar.add(&input);
    ctx.ui.layout.content.add(&holder);

    if keyword.is_empty() {
        // Nothing typed yet: the trending list stands in for the results.
        if ctx.capabilities.trending_search {
            render_trending(ctx);
        } else {
            add_notice(
                &ctx.tui,
                &ctx.ui.layout.content,
                theme,
                "当前数据源不支持热搜",
            );
        }
    } else {
        let results = results_view(ctx);
        if let Some(note) = notice {
            add_notice(&ctx.tui, &results, theme, note);
        } else {
            main_grid(ctx, &results, cards);
        }
    }

    // The handler turns Enter into a search command; the controller records
    // the query and loads the page.
    let trending = ctx.ui.trending.clone();
    let action_sender = ctx.action_sender.clone();
    input.on_submit(move |_cx, text| {
        let text = text.trim().to_string();
        let text = if text.is_empty() {
            trending.borrow().picked().unwrap_or_default()
        } else {
            text
        };
        if text.is_empty() {
            return;
        }
        let _ = action_sender.send(Action::SubmitSearch(text));
    });
    // The field does not take the focus on entry: a click does, and Escape
    // gives it back to the sidebar. Until then the keys belong to the page.
    ctx.ui.layout.sidebar.focus();
}
