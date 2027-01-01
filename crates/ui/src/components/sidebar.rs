//! The sidebar: one bordered item per page.

use crate::SidebarEntry;
use biliterm_core::model::page::Page;
use biliterm_theme::ThemeExt;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type SidebarClick = Rc<RefCell<Option<Box<dyn Fn(Page)>>>>;

/// The sidebar. Every item is a bordered box; the selected item is
/// marked by a highlighted border instead of a filled background.
#[derive(Clone)]
pub struct Sidebar {
    view: View,
    tui: App,
    entries: Rc<RefCell<Vec<SidebarEntry>>>,
    items: Rc<RefCell<Vec<SidebarItem>>>,
    selected: Rc<Cell<usize>>,
    hovered: Rc<Cell<Option<usize>>>,
    theme: Rc<Cell<Theme>>,
    border: Rc<Cell<BorderStyle>>,
    horizontal: Rc<Cell<bool>>,
    click: SidebarClick,
}

struct SidebarItem {
    border: View,
    label: Text,
}

impl Sidebar {
    pub fn new(app: &App, entries: &[SidebarEntry], theme: Theme, border: BorderStyle) -> Self {
        let view = View::new(app)
            .column()
            .gap(0)
            .grow(1.0)
            .justify(Justify::Center)
            .focusable(true);
        let sidebar = Self {
            view,
            tui: app.clone(),
            entries: Rc::new(RefCell::new(Vec::new())),
            items: Rc::new(RefCell::new(Vec::new())),
            selected: Rc::new(Cell::new(0)),
            hovered: Rc::new(Cell::new(None)),
            theme: Rc::new(Cell::new(theme)),
            border: Rc::new(Cell::new(border)),
            horizontal: Rc::new(Cell::new(false)),
            click: Rc::new(RefCell::new(None)),
        };
        sidebar.set_entries(entries);
        sidebar
    }

    /// Rebuild the rail for a new set of pages, e.g. after switching source.
    pub fn set_entries(&self, entries: &[SidebarEntry]) {
        let theme = self.theme.get();
        let border = self.border.get();
        *self.entries.borrow_mut() = entries.to_vec();
        self.view.clear();
        let mut items = Vec::with_capacity(entries.len());
        for entry in entries {
            let item = View::new(&self.tui)
                .height(3)
                .shrink(0.0)
                .border(border)
                .border_color(theme.border)
                .justify(Justify::Center)
                .align_items(Align::Center);
            let text = Text::new(&self.tui, format!("{} {}", entry.icon, entry.label))
                .fg(theme.foreground);
            item.add(&text);
            self.view.add(&item);
            items.push(SidebarItem {
                border: item,
                label: text,
            });
        }
        *self.items.borrow_mut() = items;
        self.hovered.set(None);
        // One click and one hover handler per item. Hover repaints the whole
        // rail, so the item it left and the one it entered both update.
        for (index, entry) in entries.iter().enumerate() {
            let item = self.items.borrow()[index].border.clone();
            let click = self.click.clone();
            let page = entry.page;
            item.on_click(move |_cx, _event| {
                if let Some(handler) = click.borrow().as_ref() {
                    handler(page);
                }
            });
            let hovered = self.hovered.clone();
            let sidebar = self.clone();
            item.on_hover(move |_cx, entered| {
                if entered {
                    hovered.set(Some(index));
                } else if hovered.get() == Some(index) {
                    hovered.set(None);
                }
                sidebar.repaint();
            });
        }
        self.apply_layout();
        let count = entries.len();
        let selected = self.selected.get().min(count.saturating_sub(1));
        self.selected.set(selected);
        self.repaint();
    }

    pub fn on_click(&self, handler: impl Fn(Page) + 'static) {
        *self.click.borrow_mut() = Some(Box::new(handler));
    }

    /// The pages currently on the rail, in display order.
    pub fn pages(&self) -> Vec<Page> {
        self.entries
            .borrow()
            .iter()
            .map(|entry| entry.page)
            .collect()
    }

    /// Highlight the item for `page`, if the rail shows it.
    pub fn select_page(&self, page: Page) {
        let Some(index) = self
            .entries
            .borrow()
            .iter()
            .position(|entry| entry.page == page)
        else {
            return;
        };
        self.select(index);
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn selected(&self) -> usize {
        self.selected.get()
    }

    pub fn select(&self, index: usize) {
        let len = self.items.borrow().len();
        if len == 0 {
            return;
        }
        self.selected.set(index.min(len - 1));
        self.repaint();
    }

    pub fn set_theme(&self, theme: Theme, border: BorderStyle) {
        self.theme.set(theme);
        self.border.set(border);
        self.apply_layout();
        self.select(self.selected.get());
    }

    fn repaint(&self) {
        let theme = self.theme.get();
        let selected = self.selected.get();
        let hovered = self.hovered.get();
        let filled = theme.is_filled();
        for (position, item) in self.items.borrow().iter().enumerate() {
            let active = position == selected;
            let highlighted = active || hovered == Some(position);
            if filled {
                item.border.border_sides(Sides::NONE);
            } else {
                item.border.border(self.border.get());
            }
            item.border
                .bg(if filled {
                    if highlighted {
                        theme.highlight_bg
                    } else {
                        theme.surface
                    }
                } else {
                    Color::TRANSPARENT
                })
                .border_color(if highlighted {
                    theme.focus
                } else {
                    theme.border
                });
            item.label.fg(if active {
                theme.accent
            } else {
                theme.foreground
            });
        }
    }

    pub fn set_horizontal(&self, horizontal: bool) {
        self.horizontal.set(horizontal);
        self.apply_layout();
        self.select(self.selected.get());
    }

    fn apply_layout(&self) {
        let horizontal = self.horizontal.get();
        let filled = self.theme.get().is_filled();
        if horizontal {
            self.view.row().gap(0).grow(0.0).justify(Justify::Center);
        } else {
            self.view.column().gap(0).grow(1.0).justify(Justify::Center);
        }
        let padding = if horizontal && filled { 2 } else { 0 };
        for item in self.items.borrow().iter() {
            item.border.padding_x(padding);
        }
    }

    pub fn focus(&self) {
        self.view.focus();
    }
}
