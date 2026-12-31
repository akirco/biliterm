//! A tab: a label over an underline. The row that holds the tabs is the
//! page's, so a page decides the order, the gaps, and the click handlers.

use crate::ui::style::style_sort_tab;
use opentui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// One tab, stacked in a column. Selected tabs are drawn in the accent colour;
/// the rest are muted and have no underline. The label and underline are kept
/// so the tab can be restyled without rebuilding it.
#[derive(Clone)]
pub(crate) struct Tab {
    pub(crate) view: View,
    pub(crate) label: Text,
    pub(crate) underline: Text,
    /// Whether this is the selected tab. A hover shows the underline and puts
    /// it back to this state when the pointer leaves.
    selected: Rc<Cell<bool>>,
}

impl Tab {
    pub(crate) fn new(app: &App, theme: Theme, name: &str, selected: bool, cells: usize) -> Self {
        let label = Text::new(app, name).bold();
        let underline = Text::new(app, "─".repeat(cells));
        let view = View::new(app).column().align_items(Align::Center);
        view.add(&label).add(&underline);
        let tab = Self {
            view,
            label,
            underline,
            selected: Rc::new(Cell::new(selected)),
        };
        tab.style(selected, theme);
        tab
    }

    pub(crate) fn style(&self, selected: bool, theme: Theme) {
        self.selected.set(selected);
        style_sort_tab(&self.label, &self.underline, selected, theme);
    }

    /// Show the selected tab's underline while the pointer is over the tab, so
    /// it reads as clickable without changing its background.
    pub(crate) fn hover(&self, theme: Theme) {
        let underline = self.underline.clone();
        let selected = self.selected.clone();
        let accent = theme.accent;
        // The handler captures the underline (a child), never the view it is
        // registered on, so the tab does not keep itself alive.
        self.view.on_hover(move |_cx, entered| {
            underline.fg(if entered || selected.get() {
                accent
            } else {
                Color::TRANSPARENT
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::preferences::StyleMode;
    use crate::theme;
    use opentui::testing::TestApp;

    /// A tab answers the pointer by showing the underline the selected tab
    /// has, without changing its background.
    #[test]
    fn a_tab_shows_its_underline_on_hover() {
        let app = TestApp::new(40, 10);
        let theme = theme::palettes()[1].theme(StyleMode::Border);
        let tab = Tab::new(&app, theme, "历史", false, 4);
        app.root().add(&tab.view);
        tab.hover(theme);

        let before = app.render();
        assert!(
            !before.row(1).contains('─'),
            "an idle tab has no underline: {:?}",
            before.row(1)
        );

        app.hover(19, 0);
        let after = app.render();
        let x = after
            .row(1)
            .find('─')
            .expect("the underline should appear on hover") as u32;
        assert_eq!(after.cell(x, 1).expect("cell").fg, theme.accent);
    }
}
