//! One video card: the cover, the title, the author, and the stats line.

use crate::action::Action;
use crate::model::Card;
use crate::theme::ThemeExt;
use crate::ui::components::{Cover, Tooltip, attach_tooltip};
use crate::ui::context::CoverService;
use crate::ui::format::{clip_cells, count, duration};
use crate::ui::sizes::CARD_HEIGHT;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// A card in the grid. The grid keeps these to restyle and re-measure them
/// without rebuilding the views.
#[derive(Clone)]
pub(crate) struct VideoCard {
    pub(crate) view: View,
    pub(crate) card: Arc<Card>,
    cover: Cover,
    title_label: Text,
    author_label: Text,
    play_label: Text,
    duration_label: Text,
}

impl VideoCard {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        app: &App,
        covers: &CoverService,
        theme: Theme,
        border: BorderStyle,
        card: Arc<Card>,
        percent: f32,
        title_cells: usize,
        hover: &Rc<RefCell<Vec<View>>>,
        tooltip: &Tooltip,
    ) -> Self {
        let view = View::new(app)
            .width(Length::percent(percent))
            .height(CARD_HEIGHT)
            .padding_x(1)
            .column();
        if !theme.is_filled() {
            view.border(border).border_color(theme.border);
        } else {
            view.bg(theme.surface).padding_y(1);
        }
        let cover = Cover::new(app, covers, card.cover.clone());
        let image = cover.view().height(7);
        view.add(&image);

        let title = clip_cells(&card.title, title_cells);
        let title_label = Text::new(app, title.clone())
            .bold()
            .fg(theme.foreground)
            .wrap(WrapMode::None)
            .truncate(true);
        view.add(&title_label);
        attach_tooltip(&title_label, card.title.clone(), &title, tooltip);
        let author_label = Text::new(app, format!("@{}", card.author))
            .fg(theme.muted)
            .wrap(WrapMode::None)
            .truncate(true);
        // The name is a link to the author's homepage. A row around it gives
        // the click and the hover band a view to attach to, since a bare text
        // has no background of its own.
        let author_row = View::new(app).row().width(Length::Auto);
        author_row.add(&author_label);
        {
            let action_sender = app.proxy();
            let author = card.author_id.clone();
            author_row.on_click(move |cx, _event| {
                cx.stop_propagation();
                let _ = action_sender.send(Action::OpenUser(author.clone()));
            });
        }
        // A background under the pointer, like the action buttons have. The
        // colour is read on each hover event, not captured here: the card
        // outlives a theme switch, and captured colours would stay those of
        // the old palette. The accent band stands apart from the card's own
        // highlight_bg fill and follows every theme; the text switches to a
        // contrasting tone so it stays readable on the accent.
        let author_hover = author_label.clone();
        crate::ui::style::hover_live(author_row.clone(), hover, move |view, entered, theme| {
            if entered {
                view.bg(theme.accent);
                author_hover.fg(if theme.is_filled() {
                    theme.background
                } else {
                    theme.input_bg
                });
            } else {
                view.bg(Color::TRANSPARENT);
                author_hover.fg(theme.muted);
            }
        });
        view.add(&author_row);

        let stats = View::new(app)
            .height(1)
            .row()
            .justify(Justify::SpaceBetween);
        let play_label = Text::new(
            app,
            format!(
                "▶ {}",
                card.play.map(count).unwrap_or_else(|| "--".to_string())
            ),
        )
        .fg(theme.muted)
        .bold()
        .wrap(WrapMode::None)
        .truncate(true);
        stats.add(&play_label);
        let duration_label = Text::new(app, duration(card.duration as i64))
            .fg(theme.accent)
            .bold()
            .wrap(WrapMode::None)
            .truncate(true);
        stats.add(&duration_label);
        view.add(&stats);
        Self {
            view,
            card,
            cover,
            title_label,
            author_label,
            play_label,
            duration_label,
        }
    }

    pub(crate) fn set_width(&self, percent: f32) {
        self.view.width(Length::percent(percent));
    }

    pub(crate) fn set_cover_visible(&self, visible: bool) {
        self.cover.set_visible(visible);
    }

    pub(crate) fn set_theme(&self, theme: Theme, border: BorderStyle) {
        if !theme.is_filled() {
            self.view
                .border(border)
                .border_color(theme.border)
                .bg(Color::TRANSPARENT)
                .padding_y(0);
        } else {
            self.view
                .border_sides(Sides::NONE)
                .bg(theme.surface)
                .padding_y(1);
        }
        self.author_label.fg(theme.muted);
        self.play_label.fg(theme.muted);
        self.duration_label.fg(theme.accent);
    }

    pub(crate) fn set_state(&self, selected: bool, hovered: bool, theme: Theme) {
        let highlighted = selected || hovered;
        if !theme.is_filled() {
            self.view.border_color(if highlighted {
                theme.focus
            } else {
                theme.border
            });
        } else {
            self.view.border_sides(Sides::NONE).bg(if highlighted {
                theme.highlight_bg
            } else {
                theme.surface
            });
        }
        self.title_label.fg(if selected {
            theme.accent
        } else {
            theme.foreground
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::preferences::StyleMode;
    use crate::theme;
    use opentui::testing::TestApp;

    /// The author name answers the pointer with a background, like the action
    /// buttons on the video page.
    #[test]
    fn the_author_name_lights_up_under_the_pointer() {
        let app = TestApp::new(60, 20);
        let theme = theme::palettes()[1].theme(StyleMode::Filled);
        app.app().set_theme(theme);
        let covers = CoverService::new(|_, _| {});
        let slot = Rc::new(RefCell::new(Vec::new()));
        let card = Card {
            id: crate::model::source::ContentId::bilibili("BV1", 1),
            author_id: crate::model::source::AuthorId::bilibili(2),
            title: "标题".to_string(),
            author: "作者".to_string(),
            cover: String::new(),
            play: Some(1),
            duration: 60,
        };
        let tooltip = Tooltip::new(&app, theme, BorderStyle::Single);
        let view = VideoCard::new(
            &app,
            &covers,
            theme,
            BorderStyle::Single,
            Arc::new(card),
            100.0,
            20,
            &slot,
            &tooltip,
        );
        app.root().add(&view.view);
        // Hovering the card repaints it through the grid's state handler; the
        // author row still has to stand out from that background.
        view.set_state(false, true, theme);
        app.render();

        // The only hover slot the card registers is the author row.
        let row = slot.borrow()[0].clone();
        let rect = row.rect();
        let x = rect.screen_x as u16 + 1;
        let y = rect.screen_y as u16;
        let idle = app
            .render()
            .cell(u32::from(x), u32::from(y))
            .expect("cell")
            .bg;
        assert_eq!(
            idle, theme.highlight_bg,
            "a hovered card paints its highlight fill"
        );

        app.hover(x, y);
        let accent_bg = app
            .render()
            .cell(u32::from(x), u32::from(y))
            .expect("cell")
            .bg;
        assert_eq!(
            accent_bg, theme.accent,
            "the name should get its own accent band"
        );
        assert_ne!(
            accent_bg, idle,
            "the name must stand out from the hovered card"
        );
    }
}
