//! The left-hand navigation: one bordered item per page.

use crate::theme::ThemeExt;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type NavClick = Rc<RefCell<Option<Box<dyn Fn(usize)>>>>;

/// Left-hand navigation. Every item is a bordered box; the selected item is
/// marked by a highlighted border instead of a filled background.
#[derive(Clone)]
pub struct Nav {
    view: View,
    items: Rc<Vec<NavItem>>,
    selected: Rc<Cell<usize>>,
    hovered: Rc<Cell<Option<usize>>>,
    theme: Rc<Cell<Theme>>,
    border: Rc<Cell<BorderStyle>>,
    horizontal: Rc<Cell<bool>>,
    click: NavClick,
}

struct NavItem {
    border: View,
    label: Text,
}

impl Nav {
    pub fn new(app: &App, labels: &[(&str, &str)], theme: Theme, border: BorderStyle) -> Self {
        let view = View::new(app)
            .column()
            .gap(0)
            .grow(1.0)
            .justify(Justify::Center)
            .focusable(true);
        let mut items = Vec::with_capacity(labels.len());
        for (icon, label) in labels {
            let item = View::new(app)
                .height(3)
                .shrink(0.0)
                .border(border)
                .border_color(theme.border)
                .justify(Justify::Center)
                .align_items(Align::Center);
            let text = Text::new(app, format!("{icon} {label}")).fg(theme.foreground);
            item.add(&text);
            view.add(&item);
            items.push(NavItem {
                border: item,
                label: text,
            });
        }
        let nav = Self {
            view,
            items: Rc::new(items),
            selected: Rc::new(Cell::new(0)),
            hovered: Rc::new(Cell::new(None)),
            theme: Rc::new(Cell::new(theme)),
            border: Rc::new(Cell::new(border)),
            horizontal: Rc::new(Cell::new(false)),
            click: Rc::new(RefCell::new(None)),
        };
        nav.select(0);
        // One click and one hover handler per item. Hover repaints the whole
        // rail, so the item it left and the one it entered both update.
        for (index, item) in nav.items.iter().enumerate() {
            let click = nav.click.clone();
            item.border.on_click(move |_cx, _event| {
                if let Some(handler) = click.borrow().as_ref() {
                    handler(index);
                }
            });
            let hovered = nav.hovered.clone();
            let nav = nav.clone();
            item.border.on_hover(move |_cx, entered| {
                if entered {
                    hovered.set(Some(index));
                } else if hovered.get() == Some(index) {
                    hovered.set(None);
                }
                nav.refresh();
            });
        }
        nav
    }

    pub fn on_click(&self, handler: impl Fn(usize) + 'static) {
        *self.click.borrow_mut() = Some(Box::new(handler));
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn selected(&self) -> usize {
        self.selected.get()
    }

    pub fn select(&self, index: usize) {
        if self.items.is_empty() {
            return;
        }
        self.selected.set(index.min(self.items.len() - 1));
        self.refresh();
    }

    pub fn set_theme(&self, theme: Theme, border: BorderStyle) {
        self.theme.set(theme);
        self.border.set(border);
        self.apply_layout();
        self.select(self.selected.get());
    }

    fn refresh(&self) {
        let theme = self.theme.get();
        let selected = self.selected.get();
        let hovered = self.hovered.get();
        let filled = theme.filled();
        for (position, item) in self.items.iter().enumerate() {
            let active = position == selected;
            let hot = active || hovered == Some(position);
            if filled {
                item.border.border_sides(Sides::NONE);
            } else {
                item.border.border(self.border.get());
            }
            item.border
                .bg(if filled {
                    if hot {
                        theme.highlight_bg
                    } else {
                        theme.surface
                    }
                } else {
                    Color::TRANSPARENT
                })
                .border_color(if hot { theme.focus } else { theme.border });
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
        let filled = self.theme.get().filled();
        if horizontal {
            self.view.row().gap(0).grow(0.0).justify(Justify::Center);
        } else {
            self.view.column().gap(0).grow(1.0).justify(Justify::Center);
        }
        let padding = if horizontal && filled { 2 } else { 0 };
        for item in self.items.iter() {
            item.border.padding_x(padding);
        }
    }

    pub fn focus(&self) {
        self.view.focus();
    }
}
