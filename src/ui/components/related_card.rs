//! The compact card used by the video page's 相关 tab: a thumbnail on the
//! left, the title and author stacked on the right. It keeps the same
//! selection and hover styling as the main card, without the stats line.

use crate::model::Card;
use crate::theme::ThemeExt;
use crate::ui::components::{Cover, Tooltip, attach_tooltip};
use crate::ui::context::CoverService;
use crate::ui::format::{count, duration};
use crate::ui::sizes::RELATED_CARD_HEIGHT;
use opentui::prelude::*;
use std::sync::Arc;

/// A card in the related list. The grid keeps these to restyle them without
/// rebuilding the views.
#[derive(Clone)]
pub(crate) struct RelatedCard {
    pub(crate) view: View,
    pub(crate) card: Arc<Card>,
    cover: Cover,
    title_label: Text,
    author_label: Text,
    play_label: Text,
    duration_label: Text,
}

impl RelatedCard {
    pub(crate) fn new(
        app: &App,
        covers: &CoverService,
        theme: Theme,
        border: BorderStyle,
        card: Arc<Card>,
        tooltip: &Tooltip,
    ) -> Self {
        let view = View::new(app)
            .width(Length::percent(100.0))
            .height(RELATED_CARD_HEIGHT)
            .padding_x(1)
            .row()
            .gap(1)
            .align_items(Align::Start);
        if !theme.is_filled() {
            view.border(border).border_color(theme.border);
        } else {
            // The related cards sit inside the side panel, which is already
            // the surface tone. Use the nested field tone so the card stands
            // out from the panel instead of merging into it.
            view.bg(theme.input_bg).padding_y(1);
        }
        let cover = Cover::new(app, covers, card.cover.clone());
        let image = cover.view().size(12, 3);
        view.add(&image);

        let text = View::new(app).column().grow(1.0);
        let title_label = Text::new(app, card.title.clone())
            .bold()
            .fg(theme.foreground)
            .wrap(WrapMode::None)
            .truncate(true);
        text.add(&title_label);
        attach_tooltip(&title_label, card.title.clone(), &card.title, tooltip);
        let author_label = Text::new(app, card.author.clone())
            .fg(theme.muted)
            .wrap(WrapMode::None)
            .truncate(true);
        text.add(&author_label);
        let stats = View::new(app).row().gap(2);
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
        let duration_label = Text::new(app, duration(card.duration as i64))
            .fg(theme.accent)
            .bold()
            .wrap(WrapMode::None)
            .truncate(true);
        stats.add(&play_label).add(&duration_label);
        text.add(&stats);
        view.add(&text);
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
                .bg(theme.input_bg)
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
                theme.input_bg
            });
        }
        self.title_label.fg(if selected {
            theme.accent
        } else {
            theme.foreground
        });
    }
}
