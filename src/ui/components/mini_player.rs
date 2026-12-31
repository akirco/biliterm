//! The floating mini player: a video that keeps playing after the detail page
//! is left. Clicking it returns to the detail page; its close button stops the
//! playback and hides the window.

use crate::action::Action;
use opentui::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A left-button drag on the window: where it started on screen and where the
/// pointer was, so each move places the window relative to the start.
#[derive(Clone, Copy, Default)]
struct DragState {
    start_x: f64,
    start_y: f64,
    origin_x: f64,
    origin_y: f64,
    width: f64,
    height: f64,
    moved: bool,
}

/// The mini player overlay, built once on the root and hidden until a video
/// page is left while a video is open.
#[derive(Clone)]
pub(crate) struct MiniPlayer {
    panel: View,
    /// The visible box: sized to the video's aspect ratio so it holds only the
    /// picture, with the close button overlaid on its top-right corner.
    frame: View,
    close_button: View,
    close: Text,
    video: Rc<RefCell<Option<VideoView>>>,
    /// The panel's last laid-out size, so a re-show with another video can
    /// size the frame before the next resize fires.
    size: Rc<Cell<(f32, f32)>>,
    cell_aspect: Rc<Cell<f64>>,
    drag: Rc<RefCell<Option<DragState>>>,
    active: Rc<Cell<bool>>,
}

/// The size of a picture frame in terminal cells.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CellSize {
    width: f32,
    height: f32,
}

/// The size in cells of a `video_width` x `video_height` picture fitted with
/// `Contain` into a `width` x `height` box whose cells are `cell_aspect`
/// times as tall as wide. The height is floored and the width rounded so the
/// result fills its own box exactly when fitted again.
fn fitted_cells(
    width: f32,
    height: f32,
    video_width: u32,
    video_height: u32,
    cell_aspect: f64,
) -> CellSize {
    if width <= 0.0 || height <= 0.0 || video_width == 0 || video_height == 0 {
        return CellSize {
            width: width.max(0.0),
            height: height.max(0.0),
        };
    }
    let (width, height) = (f64::from(width), f64::from(height));
    let aspect = f64::from(video_width) / f64::from(video_height) * cell_aspect;
    let scale = (width / aspect).min(height);
    if scale <= 0.0 {
        return CellSize {
            width: width as f32,
            height: height as f32,
        };
    }
    let rows = scale.floor().max(1.0);
    let cols = (aspect * rows).round().max(1.0).min(width);
    CellSize {
        width: cols as f32,
        height: rows as f32,
    }
}

impl MiniPlayer {
    pub(crate) fn new(app: &App, theme: Theme) -> Self {
        let panel = View::new(app)
            .column()
            .absolute()
            .z_index(80)
            .width(Length::percent(34.0))
            .height(Length::percent(36.0))
            .position(Edge::Right, 1)
            .position(Edge::Bottom, 1)
            .justify(Justify::Center)
            .align_items(Align::Center);
        let frame = View::new(app).column();
        let close_button = View::new(app)
            .absolute()
            .z_index(1)
            .width(3)
            .height(1)
            .justify(Justify::Center)
            .align_items(Align::Center)
            .position(Edge::Right, 0)
            .position(Edge::Top, 0);
        let close = Text::new(app, "✖").bold().width(1);
        close_button.add(&close);
        frame.add(&close_button);
        panel.add(&frame);

        let video: Rc<RefCell<Option<VideoView>>> = Rc::new(RefCell::new(None));
        let size = Rc::new(Cell::new((0.0, 0.0)));
        let cell_aspect = Rc::new(Cell::new(2.0));
        {
            let video = video.clone();
            let size = size.clone();
            let cell_aspect = cell_aspect.clone();
            let frame = frame.clone();
            panel.on_resize(move |cx, rect| {
                size.set((rect.width, rect.height));
                let aspect = cx.app().session().cell_aspect();
                cell_aspect.set(aspect);
                let size = video
                    .borrow()
                    .as_ref()
                    .and_then(|player| player.info())
                    .map(|info| {
                        fitted_cells(rect.width, rect.height, info.width, info.height, aspect)
                    })
                    .unwrap_or(CellSize {
                        width: rect.width,
                        height: rect.height,
                    });
                frame.width(size.width).height(size.height);
            });
        }

        let action_sender = app.proxy();
        let drag: Rc<RefCell<Option<DragState>>> = Rc::new(RefCell::new(None));
        {
            let drag = drag.clone();
            let panel = panel.clone();
            let restore = action_sender.clone();
            frame.on_mouse(move |cx, event| match event.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    let rect = panel.rect();
                    *drag.borrow_mut() = Some(DragState {
                        start_x: f64::from(event.x),
                        start_y: f64::from(event.y),
                        origin_x: rect.screen_x,
                        origin_y: rect.screen_y,
                        width: f64::from(rect.width),
                        height: f64::from(rect.height),
                        moved: false,
                    });
                }
                MouseEventKind::Drag(MouseButton::Left) => {
                    let mut slot = drag.borrow_mut();
                    let Some(state) = slot.as_mut() else {
                        return;
                    };
                    let dx = f64::from(event.x) - state.start_x;
                    let dy = f64::from(event.y) - state.start_y;
                    if dx == 0.0 && dy == 0.0 {
                        return;
                    }
                    state.moved = true;
                    let root = cx.app().root().rect();
                    let max_x = (f64::from(root.width) - state.width).max(0.0);
                    let max_y = (f64::from(root.height) - state.height).max(0.0);
                    let x = (state.origin_x + dx).clamp(0.0, max_x);
                    let y = (state.origin_y + dy).clamp(0.0, max_y);
                    let right = (f64::from(root.width) - (x + state.width)) as f32;
                    let bottom = (f64::from(root.height) - (y + state.height)) as f32;
                    drop(slot);
                    panel
                        .position(Edge::Right, right)
                        .position(Edge::Bottom, bottom);
                    cx.stop_propagation();
                }
                MouseEventKind::Up(MouseButton::Left) => {
                    let Some(state) = drag.borrow_mut().take() else {
                        return;
                    };
                    if !state.moved {
                        let _ = restore.send(Action::RestoreVideo);
                    }
                }
                _ => {}
            });
        }
        let close_action_sender = action_sender;
        close_button.on_click(move |cx, _event| {
            cx.stop_propagation();
            let _ = close_action_sender.send(Action::CloseMini);
        });
        let close_label = close.clone();
        close_button.on_hover(move |cx, entered| {
            let theme = cx.app().theme();
            let color = if entered {
                theme.accent
            } else {
                theme.foreground
            };
            close_label.fg(color);
        });

        panel.visible(false);
        app.root().add(&panel);
        let mini = Self {
            panel,
            frame,
            close_button,
            close,
            video,
            size,
            cell_aspect,
            drag,
            active: Rc::new(Cell::new(false)),
        };
        mini.style(theme);
        mini
    }

    /// Mount `video` in the window and show it.
    pub(crate) fn show(&self, video: &VideoView) {
        self.drag.borrow_mut().take();
        self.video.replace(Some(video.clone()));
        self.frame.clear();
        self.frame.add(video).add(&self.close_button);
        let (width, height) = self.size.get();
        if width > 0.0 && height > 0.0 {
            let frame = video
                .info()
                .map(|info| {
                    fitted_cells(
                        width,
                        height,
                        info.width,
                        info.height,
                        self.cell_aspect.get(),
                    )
                })
                .unwrap_or(CellSize { width, height });
            self.frame.width(frame.width).height(frame.height);
        }
        self.active.set(true);
        self.panel.visible(true);
    }

    /// Hide the window and detach the video from it. The caller owns the
    /// player slot, so the video stays alive for the detail page to reuse.
    pub(crate) fn hide(&self) {
        self.active.set(false);
        self.drag.borrow_mut().take();
        self.video.replace(None);
        // Keep the close button alive while dropping the video.
        self.frame.clear();
        self.frame.add(&self.close_button);
        self.panel.visible(false);
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active.get()
    }

    /// Move the window away from the sidebar when it sits on the right or at
    /// the bottom.
    pub(crate) fn place(&self, right: f32, bottom: f32) {
        self.panel
            .position(Edge::Right, right)
            .position(Edge::Bottom, bottom);
    }

    pub(crate) fn style(&self, theme: Theme) {
        self.close_button.bg(Color::rgba(
            theme.background.r,
            theme.background.g,
            theme.background.b,
            160,
        ));
        self.close.fg(theme.foreground);
    }
}

#[cfg(test)]
mod tests {
    use super::{CellSize, fitted_cells};

    /// A 16:9 video in a 41x12 box with 2:1 cells becomes a 39x11 picture box
    /// that holds no letterbox of its own.
    #[test]
    fn a_video_gets_a_frame_matching_its_aspect() {
        assert_eq!(
            fitted_cells(41.0, 12.0, 1920, 1080, 2.0),
            CellSize {
                width: 39.0,
                height: 11.0,
            }
        );
    }

    /// A square video in a wide box keeps its height and narrows the frame.
    #[test]
    fn a_narrow_video_narrows_the_frame() {
        assert_eq!(
            fitted_cells(40.0, 10.0, 1000, 1000, 2.0),
            CellSize {
                width: 20.0,
                height: 10.0,
            }
        );
    }

    /// Fitting the result again is a fixed point: the picture fills the frame
    /// all the way to the corner where the close button sits.
    #[test]
    fn the_fitted_frame_is_a_fixed_point() {
        let first = fitted_cells(100.0, 40.0, 1920, 1080, 2.0);
        assert_eq!(
            fitted_cells(first.width, first.height, 1920, 1080, 2.0),
            first
        );
    }
}
