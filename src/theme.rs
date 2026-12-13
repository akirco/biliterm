use opentui::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StyleMode {
    #[default]
    Border,
    Filled,
}

/// Which of the two layouts a theme paints.
pub trait ThemeExt {
    /// Filled mode: panels are blocks with a background instead of frames.
    fn filled(&self) -> bool;
}

impl ThemeExt for Theme {
    fn filled(&self) -> bool {
        self.surface.a > 0
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    /// The name the settings page shows on the palette's card.
    pub name: &'static str,
    pub bg: Color,
    pub surface: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub border: Color,
    pub error: Color,
}

impl Palette {
    pub fn theme(self, mode: StyleMode) -> Theme {
        let mut theme = Theme::dark();
        theme.foreground = self.text;
        theme.muted = self.muted;
        theme.accent = self.accent;
        theme.border = self.border;
        theme.focus = self.accent;
        theme.error = self.error;
        theme.warning = self.accent;
        theme.success = self.accent;
        theme.cursor = self.text;
        theme.highlight_fg = self.text;
        theme.selection_fg = self.text;

        match mode {
            StyleMode::Border => {
                theme.background = Color::TRANSPARENT;
                theme.surface = Color::TRANSPARENT;
                // Nothing on the page fills itself in this mode, but a dialog
                // has to hide what is behind it: the input colors stay opaque
                // for it to fill with.
                theme.input_bg = self.elevated();
                theme.input_focused_bg = self.elevated();
                theme.highlight_bg = Color::TRANSPARENT;
            }
            StyleMode::Filled => {
                theme.background = self.bg;
                theme.surface = self.surface;
                // Inputs sit on the page background so they read as inset
                // fields inside the raised panels.
                theme.input_bg = self.elevated();
                theme.input_focused_bg = self.elevated();
                theme.highlight_bg = self.selection();
                theme.selection_bg = self.selection();
            }
        }
        theme
    }

    /// One step above the page background, so input fields read as a distinct
    /// surface without looking like a selected item.
    pub fn elevated(self) -> Color {
        let mix =
            |base: u8, top: u8| (base as f32 + (top as f32 - base as f32) * 0.35).round() as u8;
        Color::rgb(
            mix(self.bg.r, self.surface.r),
            mix(self.bg.g, self.surface.g),
            mix(self.bg.b, self.surface.b),
        )
    }

    fn selection(self) -> Color {
        let mix =
            |base: u8, top: u8| (base as f32 + (top as f32 - base as f32) * 0.35).round() as u8;
        Color::rgb(
            mix(self.surface.r, self.accent.r),
            mix(self.surface.g, self.accent.g),
            mix(self.surface.b, self.accent.b),
        )
    }
}

/// Palettes adapted from pigma. Border mode keeps panels transparent; filled
/// mode uses bg for the page and surface/selection for cards and nav items.
///
/// Built once: the color helpers are not `const`, and every caller only reads.
pub fn palettes() -> &'static [Palette] {
    static PALETTES: std::sync::OnceLock<Vec<Palette>> = std::sync::OnceLock::new();
    PALETTES.get_or_init(|| {
        vec![
            Palette {
                name: "默认",
                bg: Color::indexed(0),
                surface: Color::indexed(0),
                text: Color::indexed(15),
                muted: Color::indexed(4),
                // The bright variant: the plain magenta is too dark on black
                // for a selected frame to read.
                accent: Color::indexed(13),
                border: Color::indexed(8),
                error: Color::indexed(9),
            },
            palette(
                "Dracula", "#282a36", "#44475a", "#f8f8f2", "#6272a4", "#bd93f9", "#6272a4",
                "#ff5555",
            ),
            palette(
                "Nord", "#2e3440", "#3b4252", "#eceff4", "#616e88", "#88c0d0", "#616e88", "#bf616a",
            ),
            palette(
                "Gruvbox Dark",
                "#282828",
                "#3c3836",
                "#ebdbb2",
                "#928374",
                "#d65d0e",
                "#928374",
                "#fb4934",
            ),
            palette(
                "Solarized Dark",
                "#002b36",
                "#073642",
                "#839496",
                "#586e75",
                "#268bd2",
                "#586e75",
                "#dc322f",
            ),
            palette(
                "Tokyo Night",
                "#1a1b26",
                "#24283b",
                "#c0caf5",
                "#565f89",
                "#7aa2f7",
                "#565f89",
                "#f7768e",
            ),
            palette(
                "Catppuccin Mocha",
                "#1e1e2e",
                "#313244",
                "#cdd6f4",
                "#6c7086",
                "#cba6f7",
                "#6c7086",
                "#f38ba8",
            ),
            palette(
                "One Dark", "#282c34", "#3e4451", "#abb2bf", "#5c6370", "#61afef", "#5c6370",
                "#e06c75",
            ),
            palette(
                "Monokai", "#272822", "#3e3d32", "#f8f8f2", "#75715e", "#f92672", "#75715e",
                "#b45c7c",
            ),
            palette(
                "Rosé Pine",
                "#191724",
                "#26233a",
                "#e0def4",
                "#6e6a86",
                "#eb6f92",
                "#6e6a86",
                "#eb6f92",
            ),
            palette(
                "Kanagawa", "#1f1f28", "#2a2a37", "#dcd7ba", "#727169", "#7e9cd8", "#727169",
                "#c34043",
            ),
            palette(
                "GitHub Light",
                "#ffffff",
                "#f6f8fa",
                "#24292f",
                "#57606a",
                "#0969da",
                "#57606a",
                "#cf222e",
            ),
            palette(
                "Gruvbox Light",
                "#fbf1c7",
                "#ebdbb2",
                "#3c3836",
                "#928374",
                "#d65d0e",
                "#928374",
                "#cc241d",
            ),
            palette(
                "One Light",
                "#fafafa",
                "#f0f0f0",
                "#383a42",
                "#a0a1a7",
                "#4078f2",
                "#a0a1a7",
                "#e45649",
            ),
            palette(
                "Catppuccin Latte",
                "#eff1f5",
                "#e6e9ef",
                "#4c4f69",
                "#9ca0b0",
                "#7287fd",
                "#9ca0b0",
                "#d20f39",
            ),
            palette(
                "Solarized Light",
                "#fdf6e3",
                "#eee8d5",
                "#5d8796",
                "#93a1a1",
                "#268bd2",
                "#93a1a1",
                "#dc322f",
            ),
            cyberpunk(
                "Cyberpunk",
                "#080c14",
                "#111827",
                "#00f0ff",
                "#ccff00",
                "#ff0066",
                "#00ff66",
            ),
            cyberpunk(
                "Cyberpunk 2077",
                "#0d0a14",
                "#2a1a3a",
                "#ffdd00",
                "#00ccff",
                "#ff00aa",
                "#ff3300",
            ),
            cyberpunk(
                "Synthwave",
                "#0a0b10",
                "#1a1a2e",
                "#ff0066",
                "#00f0ff",
                "#ffcc00",
                "#b000ff",
            ),
        ]
    })
}

fn cyberpunk(
    name: &'static str,
    bg: &str,
    surface: &str,
    text: &str,
    muted: &str,
    accent: &str,
    error: &str,
) -> Palette {
    Palette {
        name,
        bg: rgb(bg),
        surface: rgb(surface),
        text: rgb(text),
        muted: rgb(muted),
        accent: rgb(accent),
        border: Color::DEFAULT_FOREGROUND,
        error: rgb(error),
    }
}

#[allow(clippy::too_many_arguments)]
fn palette(
    name: &'static str,
    bg: &str,
    surface: &str,
    text: &str,
    muted: &str,
    accent: &str,
    border: &str,
    error: &str,
) -> Palette {
    Palette {
        name,
        bg: rgb(bg),
        surface: rgb(surface),
        text: rgb(text),
        muted: rgb(muted),
        accent: rgb(accent),
        border: rgb(border),
        error: rgb(error),
    }
}

fn rgb(hex: &str) -> Color {
    let hex = hex.trim_start_matches('#');
    let channel = |start: usize| u8::from_str_radix(&hex[start..start + 2], 16).unwrap_or(255);
    Color::rgb(channel(0), channel(2), channel(4))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn border_mode_keeps_the_page_transparent() {
        let palette = palettes()[0];
        let theme = palette.theme(StyleMode::Border);
        assert_eq!(theme.background.a, 0, "the page shows the terminal");
        assert_eq!(theme.surface.a, 0, "panels are frames, not blocks");
        assert!(!theme.filled());
        // A dialog still needs one opaque color to hide the page behind it.
        assert!(theme.input_bg.a > 0);
    }

    #[test]
    fn filled_mode_paints_the_page_and_its_panels() {
        let palette = palettes()[0];
        let theme = palette.theme(StyleMode::Filled);
        assert!(theme.filled());
        assert_eq!(theme.background, palette.bg);
        assert_eq!(theme.surface, palette.surface);
    }
}
