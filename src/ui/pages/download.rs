//! The 下载 page: a top tab bar for 下载中 and 已下载, with a single-column
//! list of the new download cards. The 下载中 tab shows only the downloads
//! currently running; the 已下载 tab lists the finished files.

use crate::action::Action;
use crate::model::page::DownloadTab;
use crate::ui::components::{DownloadItem, Tab};
use crate::ui::context::ViewContext;
use crate::ui::layouts::Grid;
use crate::ui::style::titled_panel;
use opentui::prelude::*;
use std::time::Duration;

pub(crate) fn render_downloads(ctx: &ViewContext) {
    let theme = ctx.tui.theme();
    if let Some(timer) = ctx.ui.slots.download_timer.borrow_mut().take() {
        ctx.tui.cancel_timer(timer);
    }

    let current = ctx.page.download_tab;
    let tab_bar = View::new(&ctx.tui).row().justify(Justify::Center).gap(2);
    let downloaded_name = format!("已下载 {}", ctx.downloads.downloaded.len());
    let tabs = [
        (DownloadTab::Active, "下载中".to_string(), 6usize),
        (
            DownloadTab::Downloaded,
            downloaded_name.clone(),
            display_cells(&downloaded_name),
        ),
    ];
    for (tab, name, cells) in tabs {
        let view = Tab::new(&ctx.tui, theme, &name, tab == current, cells);
        view.hover(theme);
        let action_sender = ctx.action_sender.clone();
        view.view.on_click(move |_cx, _event| {
            let _ = action_sender.send(Action::SetDownloadTab(tab));
        });
        tab_bar.add(&view.view);
    }
    ctx.ui.layout.content.add(&tab_bar);

    let panel = titled_panel(&ctx.tui, theme, " 下载 ", ctx.ui.appearance().border()).grow(1.0);
    ctx.ui.layout.content.add(&panel);

    let (items, empty_text): (Vec<DownloadItem>, &str) = if current == DownloadTab::Active {
        (
            ctx.downloads
                .active
                .iter()
                .map(|active| DownloadItem {
                    card: active.card.clone(),
                    stream: Some(active.stream.clone()),
                })
                .collect(),
            "没有正在下载的视频",
        )
    } else {
        (
            ctx.downloads
                .downloaded
                .iter()
                .map(|card| DownloadItem {
                    card: card.clone(),
                    stream: None,
                })
                .collect(),
            "还没有已下载的视频",
        )
    };

    if items.is_empty() {
        let empty = View::new(&ctx.tui)
            .grow(1.0)
            .justify(Justify::Center)
            .align_items(Align::Center);
        empty.add(&Text::new(&ctx.tui, empty_text).fg(theme.muted));
        panel.add(&empty);
        return;
    }

    let grid = Grid::downloads(
        &ctx.tui,
        &ctx.covers,
        &panel,
        theme,
        ctx.ui.appearance().border(),
        &items,
        Some(ctx.ui.layout.viewport_width.get()),
        &ctx.ui.hover,
        &ctx.ui.tooltip,
    );
    if let Some(grid) = &grid {
        grid.lock_columns();
        let action_sender = ctx.action_sender.clone();
        grid.on_open(move |_app, card| {
            let _ = action_sender.send(Action::OpenVideo(Box::new(card)));
        });
        if current == DownloadTab::Active {
            let grid = grid.clone();
            let timer = ctx
                .tui
                .set_interval(Duration::from_millis(200), move |_cx| {
                    grid.refresh_progress();
                });
            *ctx.ui.slots.download_timer.borrow_mut() = Some(timer);
        }
    }
    *ctx.ui.slots.active_grid.borrow_mut() = grid;
}

/// Width of `text` in terminal cells, counting non-ASCII as two.
fn display_cells(text: &str) -> usize {
    text.chars()
        .map(|ch| if ch.is_ascii() { 1 } else { 2 })
        .sum()
}
