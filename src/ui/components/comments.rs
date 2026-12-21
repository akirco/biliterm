//! The foldable comment tree shown under a video.

use crate::model::VideoComment;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Reddit-style comment tree: replies nest under their parent and every node
/// can be folded with the marker on its left.
pub fn comment_tree(
    app: &App,
    theme: Theme,
    comments: &[VideoComment],
    hover: &Rc<RefCell<Vec<View>>>,
) -> View {
    let tree = View::new(app).column().gap(1);
    for comment in comments {
        tree.add(&comment_node(app, theme, comment, hover));
    }
    tree
}

fn comment_node(
    app: &App,
    theme: Theme,
    comment: &VideoComment,
    hover: &Rc<RefCell<Vec<View>>>,
) -> View {
    let node = View::new(app).column().gap(0);
    let header = View::new(app).row().gap(0);
    let collapsed = Rc::new(Cell::new(false));
    let open_mark = Text::new(app, "▾ ").fg(theme.accent);
    let closed_mark = Text::new(app, "▸ ").fg(theme.muted);
    closed_mark.visible(false);
    header.add(&open_mark);
    header.add(&closed_mark);
    let mut meta = String::new();
    if let Some(name) = &comment.reply_to {
        meta.push_str(&format!("回复 @{} · ", crate::ui::format::clip(name, 16)));
    }
    meta.push_str(&format!(
        "{} · 赞 {}",
        crate::ui::format::clip(&comment.author, 16),
        crate::ui::format::count(comment.likes)
    ));
    if comment.reply_count > 0 {
        meta.push_str(&format!(" · {} 回复", comment.reply_count));
    }
    if comment.time > 0 {
        meta.push_str(&format!(
            " · {}",
            crate::ui::format::format_date(comment.time)
        ));
    }
    let meta_text = Text::new(app, meta).fg(theme.muted);
    header.add(&meta_text);
    node.add(&header);
    node.add(&Text::new(app, comment.text.clone()).fg(theme.foreground));

    let children = View::new(app).column().gap(1).padding_edge(Edge::Left, 2);
    for reply in &comment.replies {
        children.add(&comment_node(app, theme, reply, hover));
    }
    node.add(&children);

    // One handler on the header covers the two marks and the meta text. It
    // captures the marks (its children), not the header it is registered on,
    // so the header does not own its own handler and the node can be freed.
    let (color, _) = crate::ui::style::hover_colors(theme);
    crate::ui::style::hover(header.clone(), color, Color::TRANSPARENT, hover);
    header.on_click(move |_cx, _event| {
        let next = !collapsed.get();
        collapsed.set(next);
        open_mark.visible(!next);
        closed_mark.visible(next);
        children.visible(!next);
    });
    node
}
