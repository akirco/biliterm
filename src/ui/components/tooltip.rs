//! A one-line floating label for text that did not fit: the full title shows
//! under the pointer when the shortened label is hovered.

use opentui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// The tooltip overlay, built once on the root and hidden until a truncated
/// label is hovered.
#[derive(Clone)]
pub(crate) struct Tooltip {
    view: View,
    text: Text,
    /// The token of the showing tooltip, so a leaving label cannot hide a
    /// tooltip another label just claimed.
    token: Rc<Cell<u64>>,
}

impl Tooltip {
    pub(crate) fn new(app: &App, theme: Theme, border: BorderStyle) -> Self {
        let text = Text::new(app, "")
            .fg(theme.foreground)
            .wrap(WrapMode::None)
            .truncate(true);
        let view = View::new(app).row().z_index(90).absolute();
        crate::ui::style::style_tooltip(&view, &text, theme, border);
        view.add(&text);
        view.visible(false);
        app.root().add(&view);
        Self {
            view,
            text,
            token: Rc::new(Cell::new(0)),
        }
    }

    pub(crate) fn style(&self, theme: Theme, border: BorderStyle) {
        crate::ui::style::style_tooltip(&self.view, &self.text, theme, border);
    }

    /// Show `message` at `(x, y)` and return the token to hide it with.
    /// `(x, y)` is clamped so the box stays on screen.
    pub(crate) fn show(&self, app: &App, message: &str, x: f32, y: f32) -> u64 {
        let next = self.token.get().wrapping_add(1);
        self.token.set(next);
        self.text.set_text(message);
        let root = app.root().rect();
        // Text cells plus the side padding and border the style adds.
        let estimated = cells(message) as f32 + 4.0;
        let x = if root.width > estimated {
            x.min(root.width - estimated)
        } else {
            0.0
        };
        let y = if root.height > 1.0 {
            y.min(root.height - 1.0)
        } else {
            y
        };
        self.view
            .position(Edge::Left, x.max(0.0))
            .position(Edge::Top, y.max(0.0));
        self.view.visible(true);
        next
    }

    pub(crate) fn hide(&self, token: u64) {
        if self.token.get() == token {
            self.view.visible(false);
        }
    }

    /// Hide whatever is showing, for a page that is being replaced.
    pub(crate) fn hide_all(&self) {
        self.token.set(self.token.get().wrapping_add(1));
        self.view.visible(false);
    }
}

/// Show `full_text` in the tooltip while the pointer is over `view`, but only
/// when the label was cut to fit: `shown` is the text set in the widget, which
/// may already be clipped, or the layout cuts it at the widget's width.
///
/// The handler holds a weak handle to the widget, so it does not keep the
/// widget it is registered on alive after the page is replaced.
pub(crate) fn attach<W: Widget>(view: &W, full_text: String, shown: &str, tooltip: &Tooltip) {
    let weak = view.downgrade();
    let shown_cells = cells(shown);
    let tooltip = tooltip.clone();
    let token = Rc::new(Cell::new(0u64));
    view.on_hover(move |cx, entered| {
        if entered {
            let Some(view) = weak.upgrade() else {
                return;
            };
            let rect = view.rect();
            let full_cells = cells(&full_text);
            if full_cells <= shown_cells && full_cells <= rect.width as usize {
                return;
            }
            let shown = tooltip.show(
                cx.app(),
                &full_text,
                rect.screen_x as f32,
                (rect.screen_y + f64::from(rect.height)) as f32,
            );
            token.set(shown);
        } else if token.get() != 0 {
            tooltip.hide(token.get());
            token.set(0);
        }
    });
}

/// Show `text` in the tooltip above `view` while the pointer is over it, with
/// no truncation check: for icon buttons whose glyph says nothing on hover.
pub(crate) fn attach_tip<W: Widget>(view: &W, text: &str, tooltip: &Tooltip) {
    let text = text.to_string();
    attach_tip_with(view, move || text.clone(), tooltip);
}

/// The height of the tooltip box in both border and borderless modes.
const TIP_HEIGHT: f64 = 3.0;

/// Where the tip's top-left corner goes for `rect`.
fn tip_origin(rect: &Rect, above: bool) -> (f32, f32) {
    let x = rect.screen_x as f32;
    let y = if above {
        (rect.screen_y - TIP_HEIGHT).max(0.0) as f32
    } else {
        (rect.screen_y + f64::from(rect.height)) as f32
    };
    (x, y)
}

/// A handle to a tooltip attached with [`attach_tip_with`], so a value that
/// changes while the pointer stays over the widget can repaint the tip.
#[derive(Clone)]
pub(crate) struct TipHandle {
    view: opentui::widget::WeakWidget,
    tooltip: Tooltip,
    token: Rc<Cell<u64>>,
    text: Rc<dyn Fn() -> String>,
    above: bool,
}

impl TipHandle {
    /// Repaint the tip with the current text, if it is showing.
    pub(crate) fn refresh(&self, app: &App) {
        if self.token.get() == 0 {
            return;
        }
        let Some(view) = self.view.upgrade() else {
            return;
        };
        let (x, y) = tip_origin(&view.rect(), self.above);
        let shown = self.tooltip.show(app, &(self.text)(), x, y);
        self.token.set(shown);
    }
}

/// Like [`attach_tip`], but asks `text` for the label each time the pointer
/// enters, so a toggle can describe its current state.
pub(crate) fn attach_tip_with<W: Widget>(
    view: &W,
    text: impl Fn() -> String + 'static,
    tooltip: &Tooltip,
) -> TipHandle {
    attach_tip_with_side(view, text, tooltip, true)
}

fn attach_tip_with_side<W: Widget>(
    view: &W,
    text: impl Fn() -> String + 'static,
    tooltip: &Tooltip,
    above: bool,
) -> TipHandle {
    let weak = view.downgrade();
    let tooltip = tooltip.clone();
    let token = Rc::new(Cell::new(0u64));
    let text: Rc<dyn Fn() -> String> = Rc::new(text);
    {
        let weak = weak.clone();
        let tooltip = tooltip.clone();
        let token = token.clone();
        let text = text.clone();
        view.on_hover(move |cx, entered| {
            if entered {
                let Some(view) = weak.upgrade() else {
                    return;
                };
                let (x, y) = tip_origin(&view.rect(), above);
                let shown = tooltip.show(cx.app(), &text(), x, y);
                token.set(shown);
            } else if token.get() != 0 {
                tooltip.hide(token.get());
                token.set(0);
            }
        });
    }
    TipHandle {
        view: weak,
        tooltip,
        token,
        text,
        above,
    }
}

/// Display width of `text` in terminal cells, counting non-ASCII as two like
/// the label clipper does.
fn cells(text: &str) -> usize {
    text.chars()
        .map(|ch| if ch.is_ascii() { 1 } else { 2 })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::preferences::StyleMode;
    use crate::theme;
    use opentui::testing::TestApp;

    /// Hovering a cut label shows the full text; leaving hides it, and a label
    /// that fits stays quiet.
    #[test]
    fn hovering_a_cut_label_shows_the_full_text() {
        let app = TestApp::new(40, 8);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let tooltip = Tooltip::new(&app, theme, BorderStyle::Single);
        let row = View::new(&app).width(12).height(1).row();
        let label = Text::new(&app, "一个很长的标题")
            .wrap(WrapMode::None)
            .truncate(true);
        row.add(&label);
        attach(
            &label,
            "一个很长的标题".to_string(),
            "一个很长的标题",
            &tooltip,
        );
        app.root().add(&row);
        app.render();

        let rect = row.rect();
        let (x, y) = (rect.screen_x as u16, rect.screen_y as u16);
        app.hover(x, y);
        let screen = app.render().text();
        assert!(screen.contains("一个很长的标题"), "{screen}");

        app.hover(x + 30, y + 6);
        let screen = app.render().text();
        assert!(
            !screen.contains("一个很长的标题"),
            "leaving should hide the tooltip: {screen}"
        );
    }

    /// A tip placed above a button sits on the rows over it.
    #[test]
    fn a_tip_above_sits_above_the_button() {
        let app = TestApp::new(40, 12);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let tooltip = Tooltip::new(&app, theme, BorderStyle::Single);
        let button = View::new(&app).width(3).height(1).row();
        let glyph = Text::new(&app, "\u{f028}").width(1);
        button.add(&glyph);
        attach_tip(&button, "音量：50%", &tooltip);
        let spacer = View::new(&app).height(6);
        app.root().add(&spacer);
        app.root().add(&button);
        app.render();
        let rect = button.rect();
        let (x, y) = (rect.screen_x as u16, rect.screen_y as u16);
        app.hover(x, y);
        let screen = app.render().text();
        assert!(screen.contains("音量：50%"), "{screen}");
        let rows: Vec<&str> = screen.lines().collect();
        let tip_row = rows
            .iter()
            .position(|line| line.contains("音量：50%"))
            .expect("tip row");
        assert!(
            tip_row < y as usize,
            "the tip should sit above the button: {screen}"
        );
    }

    /// An icon button shows its tip on hover even though the glyph fits, and
    /// a stateful tip reads the state when the pointer enters.
    #[test]
    fn hovering_an_icon_button_shows_its_tip() {
        let app = TestApp::new(40, 8);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let tooltip = Tooltip::new(&app, theme, BorderStyle::Single);
        let button = View::new(&app).width(3).height(1).row();
        let glyph = Text::new(&app, "\u{f08a}").width(1);
        button.add(&glyph);
        let enabled = Rc::new(Cell::new(false));
        let tip_enabled = enabled.clone();
        attach_tip_with(
            &button,
            move || {
                if tip_enabled.get() {
                    "自动连播：开".to_string()
                } else {
                    "自动连播：关".to_string()
                }
            },
            &tooltip,
        );
        let spacer = View::new(&app).height(4);
        app.root().add(&spacer);
        app.root().add(&button);
        app.render();

        let rect = button.rect();
        let (x, y) = (rect.screen_x as u16, rect.screen_y as u16);
        app.hover(x, y);
        let screen = app.render().text();
        assert!(screen.contains("自动连播：关"), "{screen}");

        app.hover(39, 7);
        enabled.set(true);
        app.hover(x, y);
        let screen = app.render().text();
        assert!(screen.contains("自动连播：开"), "{screen}");

        app.hover(39, 7);
        let screen = app.render().text();
        assert!(!screen.contains("自动连播"), "{screen}");
    }
}
