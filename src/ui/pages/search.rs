use crate::App;
use crate::model::Card;
use crate::ui::components::add_notice;
use crate::ui::layouts::results_view;
use crate::ui::pages::main_grid;
use crate::ui::state::Action;
use crate::ui::style::{input_box, style_input};
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub(crate) fn render_search(ctx: &App, cards: &[Card], notice: Option<&str>) {
    let theme = ctx.tui.theme();
    // The same field the comment box uses: a framed row in border mode, a
    // filled strip on the page in borderless mode.
    let (holder, bar) = input_box(&ctx.tui, theme, Some(" 搜索 "), ctx.ui.prefs.border.get());
    let input = Input::new(&ctx.tui)
        .placeholder("输入关键词，回车搜索")
        .grow(1.0);
    style_input(&input, theme);
    let keyword = ctx.page.borrow().keyword.clone();
    if !keyword.is_empty() {
        input.set_value(&keyword);
    }
    *ctx.ui.search_input.borrow_mut() = Some(input.clone());
    bar.add(&input);
    ctx.ui.layout.content.add(&holder);

    if keyword.is_empty() {
        // Nothing typed yet: the trending list stands in for the results.
        render_hot(ctx);
    } else {
        let results = results_view(ctx);
        if let Some(note) = notice {
            add_notice(&ctx.tui, &results, theme, note);
        } else {
            main_grid(ctx, &results, cards);
        }
    }

    // The handler only records the query and asks for the page again: the
    // the load path already knows how to fetch and draw a search.
    let page_state = ctx.page.clone();
    let actions = ctx.ui.actions.clone();
    input.on_submit(move |_cx, text| {
        let text = text.trim().to_string();
        let mut page = page_state.borrow_mut();
        // Enter on an empty field runs the trending query under the pointer.
        let text = if text.is_empty() {
            page.hot_pick.clone().unwrap_or_default()
        } else {
            text
        };
        if text.is_empty() {
            return;
        }
        page.keyword = text;
        page.page_no = 1;
        page.hot_pick = None;
        drop(page);
        let _ = actions.send(Action::LoadPage);
    });
    // The field does not take the focus on entry: a click does, and Escape
    // gives it back to the sidebar. Until then the keys belong to the page.
    ctx.ui.layout.nav.focus();
}

/// How many trending queries one page shows. The API caps the list at 50, so
/// paging is local over what was fetched.
const HOT_PAGE_SIZE: usize = 25;

/// The trending searches, shown until something is typed. Moving the
/// highlight records the pick; Enter on the empty field, or activating the
/// highlighted row, runs it.
fn render_hot(ctx: &App) {
    let app = &ctx.tui;
    let theme = app.theme();
    // The heading is there before the words arrive, so the page never looks
    // blank while the request is out.
    let head = Text::new(app, "热搜").bold().fg(theme.muted);
    let head_row = View::new(app).row().padding_x(2);
    head_row.add(&head);
    // The built-in select draws the queries, scrolls them, and answers the
    // pointer; Up/Down reach it through `move_hot`. The scroll hint matters
    // here: a page holds more rows than a short terminal shows.
    let list = Select::new(app)
        .show_description(false)
        .show_indicator(false)
        .show_scroll_indicator(true)
        .colors(theme.foreground, Color::TRANSPARENT)
        .selected_colors(theme.foreground, crate::ui::style::hover_colors(theme).0)
        .padding_x(1)
        .grow(1.0);
    let column = View::new(app).column().grow(1.0);
    column.add(&head_row).add(&list);
    ctx.ui.layout.content.add(&column);
    {
        let mut hot = ctx.ui.hot.borrow_mut();
        hot.list = Some(list.clone());
        hot.head = Some(head);
    }

    // Moving the highlight only records the pick, so Enter on the empty field
    // runs the row under it. Activating the select (Enter on it, or a click on
    // the highlighted row) runs the query right away.
    let page_state = ctx.page.clone();
    let hot_slot = ctx.ui.hot.clone();
    list.on_change(move |_cx, index, _option| {
        if let Some(word) = pick_at(&hot_slot, index) {
            page_state.borrow_mut().hot_pick = Some(word);
        }
    });

    let page_state = ctx.page.clone();
    let hot_slot = ctx.ui.hot.clone();
    let actions = ctx.ui.actions.clone();
    list.on_select(move |_cx, index, _option| {
        let Some(word) = pick_at(&hot_slot, index) else {
            return;
        };
        {
            let mut page = page_state.borrow_mut();
            page.keyword = word;
            page.page_no = 1;
            page.hot_pick = None;
        }
        let _ = actions.send(Action::LoadPage);
    });

    if let Some(words) = ctx.load_hot_searches() {
        fill_hot(ctx, words);
        return;
    }
    let backend = ctx.backend.clone();
    let base = ctx.clone();
    let future = async move { backend.hot_searches().await };
    let _ = ctx.tui.spawn(future, move |_cx, result| {
        if let Ok(words) = result {
            base.remember_hot_searches(&words);
            fill_hot(&base, words);
        }
    });
}

/// The query the option at `index` of the page on screen stands for.
fn pick_at(hot: &Rc<RefCell<crate::ui::state::HotList>>, index: usize) -> Option<String> {
    let hot = hot.borrow();
    hot.words
        .get((hot.page.max(1) - 1) * HOT_PAGE_SIZE + index)
        .cloned()
}

/// Keep the whole fetched list and draw its first page.
fn fill_hot(ctx: &App, words: Vec<String>) {
    {
        let mut hot = ctx.ui.hot.borrow_mut();
        hot.words = words;
        hot.page = 1;
    }
    build_hot_page(ctx);
}

/// Draw the page held in the hot list, highlighting the first row or the one
/// already picked.
fn build_hot_page(ctx: &App) {
    let (list, head, words, page, picked) = {
        let hot = ctx.ui.hot.borrow();
        let (Some(list), Some(head)) = (hot.list.clone(), hot.head.clone()) else {
            return;
        };
        (
            list,
            head,
            hot.words.clone(),
            hot.page.max(1),
            ctx.page.borrow().hot_pick.clone(),
        )
    };
    let pages = if words.is_empty() {
        1
    } else {
        words.len().div_ceil(HOT_PAGE_SIZE)
    };
    let page = page.min(pages);
    let start = (page - 1) * HOT_PAGE_SIZE;
    let end = (start + HOT_PAGE_SIZE).min(words.len());
    let slice = &words[start..end];

    head.set_text(format!("热搜 {page}/{pages}"));
    // The rank continues across pages, so a query keeps its number wherever it
    // lands.
    list.options(
        slice
            .iter()
            .enumerate()
            .map(|(offset, word)| format!("{}. {word}", start + offset + 1)),
    );
    {
        let mut hot = ctx.ui.hot.borrow_mut();
        hot.page = page;
    }
    if slice.is_empty() {
        return;
    }
    let selected = slice
        .iter()
        .position(|word| picked.as_deref() == Some(word.as_str()))
        .unwrap_or(0);
    list.select(selected);
    ctx.page.borrow_mut().hot_pick = Some(slice[selected].clone());
}

/// Move the trending highlight by delta rows. Returns false when the search
/// page has nothing to move, so the caller can try the next handler.
pub(crate) fn move_hot(ctx: &App, delta: i32) -> bool {
    {
        let page = ctx.page.borrow();
        if page.screen != crate::model::page::Screen::List(crate::model::page::Page::Search)
            || !page.keyword.is_empty()
        {
            return false;
        }
    }
    let Some(list) = ctx.ui.hot.borrow().list.clone() else {
        return false;
    };
    if list.option_count() == 0 {
        return false;
    }
    let action = if delta < 0 {
        SelectAction::MoveUp
    } else {
        SelectAction::MoveDown
    };
    list.perform(action);
    true
}

/// Turn the trending list's page. Returns false when the search page is not
/// showing it, so the caller can turn the results page instead.
pub(crate) fn turn_hot_page(ctx: &App, delta: i32) -> bool {
    {
        let page = ctx.page.borrow();
        if page.screen != crate::model::page::Screen::List(crate::model::page::Page::Search)
            || !page.keyword.is_empty()
        {
            return false;
        }
    }
    let (pages, page) = {
        let hot = ctx.ui.hot.borrow();
        if hot.words.is_empty() {
            return false;
        }
        (hot.pages(HOT_PAGE_SIZE), hot.page)
    };
    let next = (page as i32 + delta).clamp(1, pages as i32) as usize;
    if next == page {
        return true;
    }
    ctx.ui.hot.borrow_mut().page = next;
    build_hot_page(ctx);
    true
}
