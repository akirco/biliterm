//! Border styles: the named cycle, labels, and saved-kind mapping.

use crate::domain::model::preferences::BorderKind;
use opentui::prelude::*;

/// The four built-in styles, in the order the settings row cycles them.
pub(crate) const BORDER_STYLES: [BorderStyle; 4] = [
    BorderStyle::Single,
    BorderStyle::Double,
    BorderStyle::Rounded,
    BorderStyle::Heavy,
];

/// The style after `style` in [`BORDER_STYLES`], wrapping around.
pub(crate) fn next_border_style(style: BorderStyle) -> BorderStyle {
    let index = BORDER_STYLES.iter().position(|s| *s == style).unwrap_or(0);
    BORDER_STYLES[(index + 1) % BORDER_STYLES.len()]
}

/// The settings page's name for a style.
pub(crate) fn border_style_name(style: BorderStyle) -> &'static str {
    match style {
        BorderStyle::Single => "单线",
        BorderStyle::Double => "双线",
        BorderStyle::Rounded => "圆角",
        BorderStyle::Heavy => "粗线",
    }
}

/// The style a saved [`BorderKind`] asks for.
pub(crate) fn border_style_of(kind: BorderKind) -> BorderStyle {
    match kind {
        BorderKind::Single => BorderStyle::Single,
        BorderKind::Double => BorderStyle::Double,
        BorderKind::Rounded => BorderStyle::Rounded,
        BorderKind::Heavy => BorderStyle::Heavy,
    }
}

/// The saved name of the style in use.
pub(crate) fn border_kind(style: BorderStyle) -> BorderKind {
    match style {
        BorderStyle::Single => BorderKind::Single,
        BorderStyle::Double => BorderKind::Double,
        BorderStyle::Rounded => BorderKind::Rounded,
        BorderStyle::Heavy => BorderKind::Heavy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opentui::prelude::BorderStyle;

    #[test]
    fn the_border_styles_cycle_through_all_four_and_wrap() {
        let mut style = BorderStyle::Single;
        let mut seen = vec![style];
        for _ in 0..3 {
            style = next_border_style(style);
            seen.push(style);
        }
        assert_eq!(
            seen,
            vec![
                BorderStyle::Single,
                BorderStyle::Double,
                BorderStyle::Rounded,
                BorderStyle::Heavy
            ]
        );
        assert_eq!(next_border_style(BorderStyle::Heavy), BorderStyle::Single);
    }

    #[test]
    fn every_border_style_has_a_name() {
        for style in BORDER_STYLES {
            assert!(!border_style_name(style).is_empty());
        }
    }
}
