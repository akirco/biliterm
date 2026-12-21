//! The page keys: what each one does, in one table.
//!
//! `mod` owns the wiring (which handler runs when, and what the dialogs
//! swallow); this module owns the actions themselves so the table can be read
//! on its own.

use crate::App;
use crate::app::load::refetch;
use crate::model::page::{Page, Screen};
use crate::settings::StyleMode;
use crate::ui::components::toast::notify_toast;
use crate::ui::dialogs::help;
use crate::ui::layouts::restyle;
use crate::ui::state::Action;
use opentui::prelude::*;

/// What a page key does.
type Handler = fn(&mut Cx<'_>, &Keys);

/// The page keys, in the order they are tried.
pub(super) const BINDINGS: &[(&str, Handler)] = &[
    ("q", quit),
    ("escape", escape),
    ("?", help_dialog),
    ("shift+p", previous_upload_page),
    ("shift+n", next_upload_page),
    ("p", previous_page),
    ("h", previous_page),
    ("n", next_page),
    ("l", next_page),
    ("enter", open_selected),
    ("ctrl+space", queue_playlist),
    ("space", space),
    ("z", toggle_sidebar),
    ("r", refresh),
    ("/", search),
    ("t", next_theme),
    ("b", toggle_style),
    ("left", grid_left),
    ("right", grid_right),
];

/// The app a key acts on, cloned once per press so the actions do not each
/// borrow the event context.
pub(super) struct Keys {
    ctx: App,
}

impl Keys {
    pub(super) fn new(ctx: &App) -> Self {
        Self { ctx: ctx.clone() }
    }
}

fn quit(cx: &mut Cx<'_>, _keys: &Keys) {
    cx.quit();
}

fn escape(_cx: &mut Cx<'_>, keys: &Keys) {
    // A focused text field gives the focus up first: Escape should not close
    // the page out from under a comment that is being typed.
    let typing = keys
        .ctx
        .ui
        .detail
        .content
        .comment_input
        .borrow()
        .as_ref()
        .is_some_and(|input| input.is_focused());
    if typing {
        keys.ctx.ui.layout.nav.focus();
        return;
    }
    let screen = keys.ctx.page.borrow().screen;
    // On the search page the first Escape leaves a focused field; once the
    // field is not focused, Escape clears the results and shows the hot list.
    if screen == Screen::List(Page::Search) {
        let typing_search = keys
            .ctx
            .ui
            .search_input
            .borrow()
            .as_ref()
            .is_some_and(|input| input.is_focused());
        if typing_search {
            keys.ctx.ui.layout.nav.focus();
            return;
        }
        if !keys.ctx.page.borrow().keyword.is_empty() {
            {
                let mut page = keys.ctx.page.borrow_mut();
                page.keyword.clear();
                page.page_no = 1;
                page.hot_pick = None;
            }
            let _ = keys.ctx.ui.actions.send(Action::LoadPage);
            return;
        }
    }
    match screen {
        Screen::Video => keys.ctx.close_video(),
        Screen::User => keys.ctx.close_user(),
        Screen::List(_) => keys.ctx.ui.layout.nav.focus(),
    }
}

fn help_dialog(_cx: &mut Cx<'_>, keys: &Keys) {
    help::toggle(&keys.ctx.ui);
}

fn previous_upload_page(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.change_following_videos(-1);
}

fn next_upload_page(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.change_following_videos(1);
}

fn previous_page(_cx: &mut Cx<'_>, keys: &Keys) {
    if crate::ui::pages::turn_hot_page(&keys.ctx, -1) {
        return;
    }
    keys.ctx.change_page(-1);
}

fn next_page(_cx: &mut Cx<'_>, keys: &Keys) {
    if crate::ui::pages::turn_hot_page(&keys.ctx, 1) {
        return;
    }
    keys.ctx.change_page(1);
}

fn open_selected(_cx: &mut Cx<'_>, keys: &Keys) {
    // Before a query is typed, the search page shows the trending list: Enter
    // runs the highlighted one instead of opening a card.
    {
        let mut page = keys.ctx.page.borrow_mut();
        if page.screen == Screen::List(Page::Search)
            && page.keyword.is_empty()
            && let Some(word) = page.hot_pick.clone()
        {
            page.keyword = word;
            page.page_no = 1;
            page.hot_pick = None;
            drop(page);
            let _ = keys.ctx.ui.actions.send(Action::LoadPage);
            return;
        }
    }
    let card = keys
        .ctx
        .ui
        .lists
        .active_grid
        .borrow()
        .as_ref()
        .and_then(|grid| grid.selected_card());
    if let Some(card) = card {
        keys.ctx.open_video(card);
    }
}

fn queue_playlist(cx: &mut Cx<'_>, keys: &Keys) {
    // The list the cursor is in goes to mpv as a playlist: the page's cards,
    // or a side pane's videos (a user's uploads, a folder's contents).
    let cards = keys
        .ctx
        .ui
        .lists
        .active_grid
        .borrow()
        .as_ref()
        .map(|grid| grid.cards())
        .unwrap_or_default();
    if cards.is_empty() {
        return;
    }
    let entries: Vec<(String, String)> = cards
        .iter()
        .map(|card| (card.title.clone(), crate::external::page_url(&card.bvid)))
        .collect();
    let count = entries.len();
    let background = keys.ctx.ui.prefs.mpv_background.get();
    let toast = keys.ctx.ui.toast.clone();
    let _ = cx.app().spawn(
        crate::external::play_list(entries, background),
        move |cx, result| match result {
            Ok(()) => notify_toast(
                cx.app(),
                &toast,
                &format!("已加入 mpv 播放列表：{count} 个视频"),
            ),
            Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
        },
    );
}

fn space(cx: &mut Cx<'_>, keys: &Keys) {
    if keys.ctx.page.borrow().screen == Screen::Video {
        // Space plays or pauses the player on the detail page.
        let action = keys.ctx.ui.detail.player.play.borrow().clone();
        if let Some(action) = action {
            action();
        }
        return;
    }
    let card = keys
        .ctx
        .ui
        .lists
        .active_grid
        .borrow()
        .as_ref()
        .and_then(|grid| grid.selected_card());
    let Some(card) = card else {
        return;
    };
    // Space hands the selected card to mpv without opening the page; pressing
    // it on another card replaces the stream.
    let url = crate::external::page_url(&card.bvid);
    let title = card.title;
    let background = keys.ctx.ui.prefs.mpv_background.get();
    let toast = keys.ctx.ui.toast.clone();
    let future = async move { crate::external::play(&url, &title, background).await };
    let _ = cx.app().spawn(future, move |cx, result| match result {
        Ok(()) => notify_toast(cx.app(), &toast, "已交给 mpv"),
        Err(error) => notify_toast(cx.app(), &toast, &format!("外部播放失败：{error}")),
    });
}

/// `z`: the next sidebar position, for this run only. The settings row is
/// what saves a position, so a quick look at another layout does not change
/// the next launch. The settings tab names the place, so it is redrawn.
fn toggle_sidebar(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.cycle_nav_position();
    let page = keys.ctx.page.borrow();
    let settings_open = page.screen == Screen::List(Page::Mine) && page.mine_tab == 1;
    drop(page);
    if settings_open {
        let palettes = crate::theme::palettes();
        restyle(
            &keys.ctx,
            palettes[keys.ctx.ui.prefs.theme_index.get()],
            keys.ctx.ui.prefs.style_mode.get(),
        );
    }
}

fn refresh(_cx: &mut Cx<'_>, keys: &Keys) {
    refetch(&keys.ctx);
}

fn search(_cx: &mut Cx<'_>, keys: &Keys) {
    keys.ctx.go_to(Page::Search.index());
}

fn next_theme(_cx: &mut Cx<'_>, keys: &Keys) {
    let palettes = crate::theme::palettes();
    let next = (keys.ctx.ui.prefs.theme_index.get() + 1) % palettes.len();
    keys.ctx.ui.prefs.theme_index.set(next);
    restyle(
        &keys.ctx,
        palettes[next],
        keys.ctx.ui.prefs.style_mode.get(),
    );
    // The palette is a saved choice, so the shortcut writes it like the
    // settings card does.
    keys.ctx.save_settings();
}

fn toggle_style(_cx: &mut Cx<'_>, keys: &Keys) {
    let mode = match keys.ctx.ui.prefs.style_mode.get() {
        StyleMode::Border => StyleMode::Filled,
        StyleMode::Filled => StyleMode::Border,
    };
    keys.ctx.ui.prefs.style_mode.set(mode);
    let palettes = crate::theme::palettes();
    restyle(
        &keys.ctx,
        palettes[keys.ctx.ui.prefs.theme_index.get()],
        mode,
    );
    // The mode is a startup choice, so the shortcut keeps it for next time
    // just like the settings row does.
    keys.ctx.save_settings();
}

fn grid_left(_cx: &mut Cx<'_>, keys: &Keys) {
    if let Some(grid) = keys.ctx.ui.lists.active_grid.borrow().as_ref() {
        grid.move_left();
    }
}

fn grid_right(_cx: &mut Cx<'_>, keys: &Keys) {
    if let Some(grid) = keys.ctx.ui.lists.active_grid.borrow().as_ref() {
        grid.move_right();
    }
}
