//! The shortcut cheat sheet: a modal panel listing every key.
//!
//! The frame comes from [`super::frame`]; this module only fills the body and
//! styles the rows.

use crate::ui::sizes::HELP_WIDTH;
use crate::ui::state::Ui;
use crate::ui::style::{overlay_fill, style_dialog_panel};
use opentui::prelude::*;

use super::{Frame, frame};

/// The shortcut dialog: a centered panel over the page, hidden by default.
#[derive(Clone)]
pub(crate) struct HelpUi {
    pub overlay: View,
    pub panel: View,
    /// The fill of the panel; the border ring around it stays transparent.
    pub inner: View,
    /// The key rows, rebuilt when the theme changes.
    pub body: View,
}

/// The keys the dialog lists, in the order they are shown.
const SHORTCUTS: &[(&str, &str)] = &[
    ("Tab / Shift+Tab", "切换侧边栏页面"),
    ("↑ ↓ ← →", "在卡片网格里移动"),
    ("j / k", "在子列表里移动"),
    ("n / p", "下一页 / 上一页"),
    ("g / G", "滚动到顶部 / 底部"),
    ("Shift+n / Shift+p", "关注的 UP 主投稿翻页"),
    ("Enter", "打开视频详情"),
    ("d", "下载选中视频"),
    ("Shift+D", "下载当前列表全部视频"),
    ("Space", "mpv 播放选中视频；详情页播放 / 暂停"),
    ("Ctrl+Space", "把当前列表加入 mpv 播放列表"),
    ("r", "刷新当前页；已下载页删除选中"),
    ("Shift+R", "删除选中（历史 / 收藏夹 / 下载）"),
    ("t", "切换主题"),
    ("b", "边框 / 填充模式"),
    ("z", "侧边栏换位置"),
    ("/", "搜索"),
    ("Esc", "返回 / 聚焦侧边栏"),
    ("q", "退出"),
    ("?", "显示 / 关闭本帮助"),
];

/// Build the dialog once at startup; it stays hidden until `?`.
pub fn dialog(app: &App, theme: Theme, border: BorderStyle) -> HelpUi {
    let Frame {
        overlay,
        panel,
        inner,
    } = frame(app, theme, HELP_WIDTH, 210, border);
    let body = View::new(app).column();
    fill_body(app, &body, theme);
    inner.add(&body);
    HelpUi {
        overlay,
        panel,
        inner,
        body,
    }
}

/// The rows are rebuilt rather than restyled: each is a key/action pair with
/// its own colors.
fn fill_body(app: &App, body: &View, theme: Theme) {
    for (key, action) in SHORTCUTS {
        let row = View::new(app).row().gap(1);
        row.add(&Text::new(app, *key).fg(theme.accent).width(18));
        row.add(&Text::new(app, *action).fg(theme.foreground));
        body.add(&row);
    }
    body.add(&View::new(app).height(1));
    body.add(&Text::new(app, "? 或 Esc 关闭").fg(theme.muted));
}

/// Re-apply the palette after a theme switch.
pub fn style(app: &App, ui: &Ui, theme: Theme) {
    style_dialog_panel(&ui.dialogs.help.panel, theme, ui.prefs.border());
    ui.dialogs.help.inner.bg(overlay_fill(theme));
    ui.dialogs.help.body.clear();
    fill_body(app, &ui.dialogs.help.body, theme);
}

/// Whether the dialog is on screen.
pub fn is_open(ui: &Ui) -> bool {
    ui.dialogs.help.overlay.is_visible()
}

pub fn toggle(ui: &Ui) {
    ui.dialogs.help.overlay.visible(!is_open(ui));
}

pub fn close(ui: &Ui) {
    ui.dialogs.help.overlay.visible(false);
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::StyleMode;
    use crate::theme;
    use crate::ui::layouts::build;
    use opentui::testing::TestApp;

    #[test]
    fn the_dialog_lists_the_shortcuts_when_toggled() {
        let app = TestApp::new(120, 40);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let ui = build(&app, theme, StyleMode::Border, BorderStyle::Single);

        assert!(!is_open(&ui));
        toggle(&ui);
        assert!(is_open(&ui));
        let screen = app.render().text();
        assert!(screen.contains("Tab / Shift+Tab"), "{screen}");
        assert!(screen.contains("Ctrl+Space"), "{screen}");
        assert!(screen.contains("显示 / 关闭本帮助"), "{screen}");

        close(&ui);
        assert!(!is_open(&ui));
    }

    /// The page behind the dialog is dimmed, so the dialog stands out.
    #[test]
    fn the_dialog_dims_the_page_behind_it() {
        let app = TestApp::new(120, 40);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let ui = build(&app, theme, StyleMode::Border, BorderStyle::Single);

        let before = app.render().cell(0, 0).expect("cell").bg;
        toggle(&ui);
        let after = app.render().cell(0, 0).expect("cell").bg;
        assert_ne!(before, after, "the mask should dim the page: {before:?}");
    }

    /// The fill belongs to the inner box: the border ring shows the dimmed
    /// page instead of a filled band, and the interior hides the page.
    #[test]
    fn the_border_ring_is_not_filled() {
        let app = TestApp::new(120, 40);
        let theme = theme::palettes()[0].theme(StyleMode::Border);
        let ui = build(&app, theme, StyleMode::Border, BorderStyle::Single);
        toggle(&ui);
        let capture = app.render();

        let rect = ui.dialogs.help.panel.rect();
        let (x, y) = (rect.screen_x as u32, rect.screen_y as u32);
        let ring = capture.cell(x, y).expect("ring cell");
        let inside = capture.cell(x + 2, y + 2).expect("inside cell");
        assert_ne!(
            ring.bg, theme.input_bg,
            "the border ring should not carry the fill: {:?}",
            ring.bg
        );
        assert_eq!(
            inside.bg, theme.input_bg,
            "the interior should hide the page: {:?}",
            inside.bg
        );
    }

    /// Borderless mode has no frame to draw, so the dialog is a filled block.
    #[test]
    fn the_dialog_has_no_frame_in_borderless_mode() {
        let app = TestApp::new(120, 40);
        let theme = theme::palettes()[0].theme(StyleMode::Filled);
        let ui = build(&app, theme, StyleMode::Filled, BorderStyle::Single);
        toggle(&ui);
        let screen = app.render().text();
        assert!(
            !screen.contains(BorderStyle::Single.chars()[0]),
            "the dialog should have no frame: {screen}"
        );
    }
}
