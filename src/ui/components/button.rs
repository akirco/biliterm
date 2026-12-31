//! The framed/filled text button the video page's top bar and a user
//! homepage's top bar share.

use crate::theme::ThemeExt;
use crate::ui::style::panel;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// A button in a top bar. Borderless mode has no border to space the label
/// out, so the button shrinks to the text. The label comes back so the caller
/// can colour it for the state it shows.
pub(crate) fn text_button(
    app: &App,
    theme: Theme,
    label: &str,
    width: f32,
    tight: f32,
    slot: &Rc<RefCell<Vec<View>>>,
    border: BorderStyle,
) -> (View, Text) {
    let borderless = theme.is_filled();
    let button = panel(app, theme, border)
        .width(if borderless { tight } else { width })
        .height(if borderless { 1.0 } else { 3.0 })
        .justify(Justify::Center)
        .align_items(Align::Center);
    let text = Text::new(app, label).fg(theme.foreground);
    button.add(&text);
    let button = if borderless {
        let (hover, idle) = crate::ui::style::hover_colors(theme);
        crate::ui::style::hover(button, hover, idle, slot)
    } else {
        // A framed button lights up its frame instead of its background.
        crate::ui::style::hover_border(button, theme.focus, theme.border, slot)
    };
    (button, text)
}
