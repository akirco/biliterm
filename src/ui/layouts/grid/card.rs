//! What a grid cell can show and the shared behaviour its cards expose.

use crate::domain::model::Card;
use crate::domain::model::stream::Stream;
use crate::ui::components::{DownloadCard, RelatedCard, VideoCard};
use opentui::prelude::*;
use std::sync::Arc;

/// What a grid cell shows: the main video card, the compact related card, or
/// the download card.
#[derive(Clone, Copy)]
pub(super) enum CardStyle {
    Video,
    Related,
    Download,
}

/// One entry a grid can build a card from.
pub(super) struct GridItem {
    pub(super) card: Arc<Card>,
    pub(super) stream: Option<Arc<Stream>>,
}

/// What the grid needs from a card: its view, the data behind it, and the
/// state hooks for selection, hover, and restyling.
pub(super) trait GridCard {
    fn view(&self) -> &View;
    fn card(&self) -> &Card;
    fn set_width(&self, percent: f32);
    fn set_theme(&self, theme: Theme, border: BorderStyle);
    fn set_state(&self, selected: bool, hovered: bool, theme: Theme);
    /// Tell the card whether its cover is on screen, so off-screen covers do
    /// not keep decoded images in memory.
    fn set_cover_visible(&self, visible: bool);
    /// Repaint live progress, for cards that have a running download.
    fn refresh_progress(&self) {}
}

impl GridCard for VideoCard {
    fn view(&self) -> &View {
        &self.view
    }

    fn card(&self) -> &Card {
        self.card.as_ref()
    }

    fn set_width(&self, percent: f32) {
        VideoCard::set_width(self, percent);
    }

    fn set_theme(&self, theme: Theme, border: BorderStyle) {
        VideoCard::set_theme(self, theme, border);
    }

    fn set_state(&self, selected: bool, hovered: bool, theme: Theme) {
        VideoCard::set_state(self, selected, hovered, theme);
    }

    fn set_cover_visible(&self, visible: bool) {
        VideoCard::set_cover_visible(self, visible);
    }
}

impl GridCard for RelatedCard {
    fn view(&self) -> &View {
        &self.view
    }

    fn card(&self) -> &Card {
        self.card.as_ref()
    }

    fn set_width(&self, percent: f32) {
        RelatedCard::set_width(self, percent);
    }

    fn set_theme(&self, theme: Theme, border: BorderStyle) {
        RelatedCard::set_theme(self, theme, border);
    }

    fn set_state(&self, selected: bool, hovered: bool, theme: Theme) {
        RelatedCard::set_state(self, selected, hovered, theme);
    }

    fn set_cover_visible(&self, visible: bool) {
        RelatedCard::set_cover_visible(self, visible);
    }
}

impl GridCard for DownloadCard {
    fn view(&self) -> &View {
        &self.view
    }

    fn card(&self) -> &Card {
        self.card.as_ref()
    }

    fn set_width(&self, percent: f32) {
        DownloadCard::set_width(self, percent);
    }

    fn set_theme(&self, theme: Theme, border: BorderStyle) {
        DownloadCard::set_theme(self, theme, border);
    }

    fn set_state(&self, selected: bool, hovered: bool, theme: Theme) {
        DownloadCard::set_state(self, selected, hovered, theme);
    }

    fn set_cover_visible(&self, visible: bool) {
        DownloadCard::set_cover_visible(self, visible);
    }

    fn refresh_progress(&self) {
        DownloadCard::refresh(self);
    }
}
