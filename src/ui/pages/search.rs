use crate::action::Action;
use crate::domain::model::Card;
use crate::ui::components::add_notice;
use crate::ui::context::ViewContext;
use crate::ui::layouts::results_view;
use crate::ui::pages::main_grid;
use crate::ui::state::Ui;
use crate::ui::style::{input_box, style_input};
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// The trending queries of the search page: every word fetched, the page of
/// them on screen, and the select drawing it. Up/Down and the pointer move the
/// highlight; n/p turn the page.
#[derive(Clone, Default)]
pub(crate) struct TrendingList {
    /// The select the page of queries is drawn in, so a page turn can replace
    /// its options without rebuilding the page.
    list: Option<Select>,
    /// The `热搜 x/y` heading, renamed when the page turns.
    head: Option<Text>,
    /// Every keyword fetched; the API has no offset, so paging is local.
    words: Vec<String>,
    /// 1-based page of `words` on screen.
    page: usize,
    /// The highlighted keyword, for Enter on an empty search field.
    picked: Option<String>,
    /// Whether the view has already asked the controller to fetch the list.
    requested: bool,
}

impl TrendingList {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    fn picked(&self) -> Option<String> {
        self.picked.clone()
    }

    fn pages(&self, size: usize) -> usize {
        if self.words.is_empty() {
            0
        } else {
            self.words.len().div_ceil(size)
        }
    }
}

impl Ui {
    /// The keyword the trending list has highlighted, for Enter on an empty
    /// search field.
    pub(crate) fn trending_picked(&self) -> Option<String> {
        self.trending.borrow().picked()
    }
}

pub(crate) fn render_search(ctx: &ViewContext, cards: &[Arc<Card>], notice: Option<&str>) {
    let theme = ctx.tui.theme();
    // The same field the comment box uses: a framed row in border mode, a
    // filled strip on the page in borderless mode.
    let (holder, bar) = input_box(&ctx.tui, theme, Some(" 搜索 "), ctx.ui.prefs.border());
    let input = Input::new(&ctx.tui)
        .placeholder("输入关键词，回车搜索")
        .grow(1.0);
    style_input(&input, theme);
    let keyword = ctx.page.keyword.clone();
    if !keyword.is_empty() {
        input.set_value(&keyword);
    }
    *ctx.ui.search_input.borrow_mut() = Some(input.clone());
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
    let actions = ctx.actions.clone();
    input.on_submit(move |_cx, text| {
        let text = text.trim().to_string();
        let text = if text.is_empty() {
            trending.borrow().picked.clone().unwrap_or_default()
        } else {
            text
        };
        if text.is_empty() {
            return;
        }
        let _ = actions.send(Action::SubmitSearch(text));
    });
    // The field does not take the focus on entry: a click does, and Escape
    // gives it back to the sidebar. Until then the keys belong to the page.
    ctx.ui.layout.nav.focus();
}

/// How many trending queries one page shows. The API caps the list at 50, so
/// paging is local over what was fetched.
const TRENDING_PAGE_SIZE: usize = 25;

/// The trending searches, shown until something is typed. Moving the
/// highlight records the pick; Enter on the empty field, or activating the
/// highlighted row, runs it.
fn render_trending(ctx: &ViewContext) {
    let app = &ctx.tui;
    let theme = app.theme();
    // The heading is there before the words arrive, so the page never looks
    // blank while the request is out.
    let head = Text::new(app, "热搜").bold().fg(theme.muted);
    let head_row = View::new(app).row().padding_x(2);
    head_row.add(&head);
    // The built-in select draws the queries, scrolls them, and answers the
    // pointer; Up/Down reach it through move_trending. The scroll hint matters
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
        let mut trending = ctx.ui.trending.borrow_mut();
        trending.list = Some(list.clone());
        trending.head = Some(head);
    }

    // Moving the highlight only records the pick, so Enter on the empty field
    // runs the row under it. Activating the select (Enter on it, or a click on
    // the highlighted row) runs the query right away.
    let trending_slot = ctx.ui.trending.clone();
    list.on_change(move |_cx, index, _option| {
        if let Some(word) = pick_trending_word(&trending_slot, index) {
            trending_slot.borrow_mut().picked = Some(word);
        }
    });

    let trending_slot = ctx.ui.trending.clone();
    let actions = ctx.actions.clone();
    list.on_select(move |_cx, index, _option| {
        let Some(word) = pick_trending_word(&trending_slot, index) else {
            return;
        };
        let _ = actions.send(Action::SubmitSearch(word));
    });

    let trending = ctx.ui.trending.borrow();
    if !trending.words.is_empty() {
        return;
    }
    if trending.requested {
        return;
    }
    drop(trending);
    ctx.ui.trending.borrow_mut().requested = true;
    ctx.send(Action::LoadTrending);
}

/// Replace the trending list once the controller has the words.
pub(crate) fn fill_trending(ctx: &ViewContext, words: Vec<String>) {
    {
        let mut trending = ctx.ui.trending.borrow_mut();
        trending.words = words;
        trending.page = 1;
        trending.requested = true;
    }
    build_trending_page(ctx);
}

/// The query the option at index of the page on screen stands for.
fn pick_trending_word(trending: &Rc<RefCell<TrendingList>>, index: usize) -> Option<String> {
    let trending = trending.borrow();
    trending
        .words
        .get((trending.page.max(1) - 1) * TRENDING_PAGE_SIZE + index)
        .cloned()
}

/// Draw the page held in the trending list, highlighting the first row or the one
/// already picked.
fn build_trending_page(ctx: &ViewContext) {
    let (list, head, page, pages, options, selected, picked) = {
        let trending = ctx.ui.trending.borrow();
        let (Some(list), Some(head)) = (trending.list.clone(), trending.head.clone()) else {
            return;
        };
        let pages = if trending.words.is_empty() {
            1
        } else {
            trending.words.len().div_ceil(TRENDING_PAGE_SIZE)
        };
        let page = trending.page.max(1).min(pages);
        let start = (page - 1) * TRENDING_PAGE_SIZE;
        let end = (start + TRENDING_PAGE_SIZE).min(trending.words.len());
        let slice = &trending.words[start..end];
        // The rank continues across pages, so a query keeps its number wherever
        // it lands.
        let options: Vec<String> = slice
            .iter()
            .enumerate()
            .map(|(offset, word)| format!("{}. {word}", start + offset + 1))
            .collect();
        let selected = slice
            .iter()
            .position(|word| trending.picked.as_deref() == Some(word.as_str()))
            .unwrap_or(0);
        let picked = slice.get(selected).cloned();
        (list, head, page, pages, options, selected, picked)
    };

    head.set_text(format!("热搜 {page}/{pages}"));
    let empty = options.is_empty();
    list.options(options);
    {
        let mut trending = ctx.ui.trending.borrow_mut();
        trending.page = page;
        if !empty {
            trending.picked = picked;
        }
    }
    if empty {
        return;
    }
    list.select(selected);
}

/// Move the trending highlight by delta rows. Returns false when the search
/// page has nothing to move, so the caller can try the next handler.
pub(crate) fn move_trending(ctx: &ViewContext, delta: i32) -> bool {
    if !ctx.page.trending_search_open() {
        return false;
    }
    let Some(list) = ctx.ui.trending.borrow().list.clone() else {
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
pub(crate) fn turn_trending_page(ctx: &ViewContext, delta: i32) -> bool {
    if !ctx.page.trending_search_open() {
        return false;
    }
    let (pages, page) = {
        let trending = ctx.ui.trending.borrow();
        if trending.words.is_empty() {
            return false;
        }
        (trending.pages(TRENDING_PAGE_SIZE), trending.page)
    };
    let next = (page as i32 + delta).clamp(1, pages as i32) as usize;
    if next == page {
        return true;
    }
    ctx.ui.trending.borrow_mut().page = next;
    build_trending_page(ctx);
    true
}
