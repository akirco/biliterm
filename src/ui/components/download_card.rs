//! The 下载 page card: a thumbnail, the title and author, and either a live
//! progress bar with a cancel button or a done label. It is a card of its own,
//! not the compact related-video card.

use crate::action::Action;
use crate::model::Card;
use crate::model::stream::Stream;
use crate::theme::ThemeExt;
use crate::ui::components::{Cover, Tooltip, attach_tooltip};
use crate::ui::context::CoverService;
use crate::ui::sizes::DOWNLOAD_CARD_HEIGHT;
use opentui::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// One card on the download page: a video and, while it is downloading, its
/// live stream.
#[derive(Clone)]
pub(crate) struct DownloadItem {
    pub card: Arc<Card>,
    pub stream: Option<Arc<Stream>>,
}

/// Paint the progress bar for `ratio` in `width` cells and its percentage.
fn paint_bar(filled: &Text, rest: &Text, percent: &Text, ratio: f64, width: usize) {
    let ratio = ratio.clamp(0.0, 1.0);
    let done = (ratio * width as f64).round() as usize;
    filled.set_text("━".repeat(done.min(width)));
    rest.set_text("─".repeat(width.saturating_sub(done)));
    percent.set_text(format!("{:>3.0}%", ratio * 100.0));
}

/// How wide the bar can be on a card of `width` cells: the cover and the
/// percent/cancel controls take the rest of the row.
fn bar_width(width: f32) -> usize {
    (width as usize).saturating_sub(30).clamp(8, 40)
}

#[derive(Clone)]
enum Status {
    Active {
        stream: Arc<Stream>,
        filled: Text,
        rest: Text,
        percent: Text,
        cancel_label: Text,
        width: usize,
    },
    Done {
        delete_label: Text,
    },
}

/// A small text button inside a card: 取消 while downloading, 删除 once done.
fn card_button(
    app: &App,
    theme: Theme,
    text: &str,
    hover: &Rc<RefCell<Vec<View>>>,
    action: Action,
) -> (View, Text) {
    let label = Text::new(app, text)
        .fg(theme.foreground)
        .wrap(WrapMode::None);
    let button = View::new(app)
        .row()
        .height(1)
        .padding_x(1)
        .justify(Justify::Center)
        .align_items(Align::Center);
    button.add(&label);
    let hover_label = label.clone();
    crate::ui::style::hover_live(button.clone(), hover, move |view, entered, theme| {
        if entered {
            if theme.is_filled() {
                // The card behind is already on highlight_bg while hovered, so
                // the button needs its own contrasting band to read.
                view.bg(theme.accent);
                hover_label.fg(theme.background);
            } else {
                let (hover_color, _) = crate::ui::style::action_hover(theme);
                view.bg(hover_color);
                hover_label.fg(theme.foreground);
            }
        } else {
            view.bg(Color::TRANSPARENT);
            hover_label.fg(theme.foreground);
        }
    });
    let action_sender = app.proxy();
    button.on_click(move |cx, _event| {
        cx.stop_propagation();
        let _ = action_sender.send(action.clone());
    });
    (button, label)
}

/// A card in the download list. The grid keeps these to restyle them without
/// rebuilding the views.
#[derive(Clone)]
pub(crate) struct DownloadCard {
    pub(crate) view: View,
    pub(crate) card: Arc<Card>,
    cover: Cover,
    title_label: Text,
    author_label: Text,
    status: Status,
}

impl DownloadCard {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        app: &App,
        covers: &CoverService,
        theme: Theme,
        border: BorderStyle,
        card: Arc<Card>,
        stream: Option<Arc<Stream>>,
        width: f32,
        hover: &Rc<RefCell<Vec<View>>>,
        tooltip: &Tooltip,
    ) -> Self {
        let view = View::new(app)
            .width(Length::percent(100.0))
            .height(DOWNLOAD_CARD_HEIGHT)
            .padding_x(1)
            .row()
            .gap(1)
            .align_items(Align::Start);
        if !theme.is_filled() {
            view.border(border).border_color(theme.border);
        } else {
            // Like the related cards, sit on the nested field tone inside the
            // download panel so the card reads as its own block.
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
        let author_label = Text::new(app, format!("@{}", card.author))
            .fg(theme.muted)
            .wrap(WrapMode::None)
            .truncate(true);
        text.add(&author_label);

        let status = match stream {
            Some(stream) => {
                let status_row = View::new(app).row().gap(1).height(1);
                let bar_width = bar_width(width);
                let filled = Text::new(app, "").fg(theme.accent).wrap(WrapMode::None);
                let rest = Text::new(app, "").fg(theme.border).wrap(WrapMode::None);
                let percent = Text::new(app, "").fg(theme.muted).wrap(WrapMode::None);
                paint_bar(
                    &filled,
                    &rest,
                    &percent,
                    stream.progress().ratio(),
                    bar_width,
                );
                let bar = View::new(app).row();
                bar.add(&filled).add(&rest);

                let (cancel, cancel_label) = card_button(
                    app,
                    theme,
                    "取消",
                    hover,
                    Action::CancelDownload(card.id.clone()),
                );
                status_row.add(&bar).add(&percent).add(&cancel);
                text.add(&status_row);
                Status::Active {
                    stream,
                    filled,
                    rest,
                    percent,
                    cancel_label,
                    width: bar_width,
                }
            }
            None => {
                let status_row = View::new(app).row().height(1).justify(Justify::End);
                let (delete, delete_label) = card_button(
                    app,
                    theme,
                    "删除",
                    hover,
                    Action::DeleteDownload(card.id.clone()),
                );
                status_row.add(&delete);
                text.add(&status_row);
                Status::Done { delete_label }
            }
        };
        view.add(&text);
        Self {
            view,
            card,
            cover,
            title_label,
            author_label,
            status,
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
        match &self.status {
            Status::Active {
                filled,
                rest,
                percent,
                cancel_label,
                ..
            } => {
                filled.fg(theme.accent);
                rest.fg(theme.border);
                percent.fg(theme.muted);
                cancel_label.fg(theme.foreground);
            }
            Status::Done { delete_label } => {
                delete_label.fg(theme.foreground);
            }
        }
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

    /// Repaint the live progress bar from the stream's counters.
    pub(crate) fn repaint_progress(&self) {
        if let Status::Active {
            stream,
            filled,
            rest,
            percent,
            width,
            ..
        } = &self.status
        {
            paint_bar(filled, rest, percent, stream.progress().ratio(), *width);
        }
    }
}
