//! The info column of the video page.

use crate::action::Action;
use crate::model::VideoDetail;
use crate::ui::components::{Tooltip, attach_tooltip};
use opentui::prelude::*;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

pub(crate) fn fill_video_info(
    info_box: &View,
    app: &App,
    detail: &VideoDetail,
    hover: &Rc<RefCell<Vec<View>>>,
    tooltip: &Tooltip,
) {
    let theme = app.theme();
    info_box.clear();
    let title = Text::new(app, detail.title.clone())
        .bold()
        .fg(theme.foreground)
        .wrap(WrapMode::None)
        .truncate(true);
    attach_tooltip(&title, detail.title.clone(), &detail.title, tooltip);
    info_box.add(&title);
    let author = Text::new(
        app,
        format!("@{}", crate::ui::format::clip(&detail.author, 16)),
    )
    .fg(theme.muted);
    // The name opens the author's homepage; a row around it gives the click
    // and the hover band a view to attach to.
    let author_row = View::new(app).row().width(Length::Auto);
    author_row.add(&author);
    {
        let action_sender = app.proxy();
        let author = detail.author_id.clone();
        author_row.on_click(move |cx, _event| {
            cx.stop_propagation();
            let _ = action_sender.send(Action::OpenUser(author.clone()));
        });
    }
    // A background under the pointer, like the action buttons have.
    let (hover_bg, idle) = crate::ui::style::action_hover(theme);
    crate::ui::style::hover(author_row.clone(), hover_bg, idle, hover);
    info_box.add(&author_row);
    // The id line carries the publish time, so the two identifying facts sit
    // together.
    let mut id = detail.id.display().to_string();
    if detail.pubdate > 0 {
        let _ = write!(id, " · {}", crate::ui::format::date_time(detail.pubdate));
    }
    info_box.add(&Text::new(app, id).fg(theme.muted));
    if !detail.ai_notice.is_empty() {
        info_box.add(
            &Text::new(app, detail.ai_notice.clone())
                .bold()
                .fg(theme.accent)
                .wrap(WrapMode::Word),
        );
    }
    // Two counters to a line: the pane is narrow, and one long line would
    // wrap the last counter onto a line of its own.
    info_box.add(
        &Text::new(
            app,
            format!(
                "播放 {} · 弹幕 {}",
                crate::ui::format::count(detail.play),
                crate::ui::format::count(detail.danmaku)
            ),
        )
        .fg(theme.muted),
    );
    info_box.add(
        &Text::new(
            app,
            format!(
                "点赞 {} · 投币 {}",
                crate::ui::format::count(detail.like),
                crate::ui::format::count(detail.coin)
            ),
        )
        .fg(theme.muted),
    );
    info_box.add(
        &Text::new(
            app,
            format!(
                "收藏 {} · 分享 {}",
                crate::ui::format::count(detail.favorite),
                crate::ui::format::count(detail.share)
            ),
        )
        .fg(theme.muted),
    );
    if !detail.desc.is_empty() {
        info_box.add(
            &Text::new(app, detail.desc.clone())
                .fg(theme.muted)
                .wrap(WrapMode::Word),
        );
    }
}
