//! Pure card-grid geometry: widths, column counts, and title budgets.
//!
//! Nothing here needs an `App`, so the fitting rules can be tested directly.

/// Width to assume before the first layout pass has measured anything.
pub(super) const GUESSED_WIDTH: f32 = 72.0;

/// The space the grid has to work with.
///
/// The parent's measured width is authoritative, so it already reflects the
/// sidebar, borders, and padding. The terminal width is only a pre-layout
/// fallback while the content pane has not been laid out yet.
pub(super) fn grid_width(parent_width: f32, viewport_width: Option<u32>) -> f32 {
    if parent_width > 0.0 {
        return parent_width;
    }
    if let Some(width) = viewport_width.filter(|width| *width > 0) {
        return width as f32;
    }
    GUESSED_WIDTH
}

/// How wide one card is, as a percentage of its row.
pub(super) fn card_percent(columns: usize) -> f32 {
    match columns {
        1 => 96.0,
        2 => 47.0,
        3 => 31.0,
        _ => 23.0,
    }
}

/// Fit the requested column count to the available width.
///
/// A side pane asks for 2 and never grows to 3; the main grid asks for 4 and
/// never shrinks below 4.
pub(super) fn fit_columns(wanted: usize, width: f32) -> usize {
    if wanted >= 4 {
        4
    } else if wanted >= 3 {
        if width >= 72.0 {
            3
        } else if width >= 44.0 {
            2
        } else {
            1
        }
    } else if width >= 44.0 {
        2
    } else {
        1
    }
}

/// How many cells a card title may use before the stats crowd it out.
pub(super) fn title_cells(width: f32, columns: usize) -> usize {
    let card_cells = (width * card_percent(columns) / 100.0).floor().max(8.0) as usize;
    card_cells.saturating_sub(5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_columns_always_stay_four() {
        assert_eq!(fit_columns(4, 20.0), 4);
        assert_eq!(fit_columns(5, 10.0), 4);
    }

    #[test]
    fn a_wide_grid_uses_three_columns_only_when_it_fits() {
        assert_eq!(fit_columns(3, 80.0), 3);
        assert_eq!(fit_columns(3, 60.0), 2);
        assert_eq!(fit_columns(3, 30.0), 1);
    }

    #[test]
    fn a_side_pane_caps_at_two() {
        assert_eq!(fit_columns(2, 90.0), 2);
        assert_eq!(fit_columns(2, 30.0), 1);
        assert_eq!(fit_columns(1, 90.0), 2);
    }

    #[test]
    fn a_measured_parent_sets_the_width() {
        assert_eq!(grid_width(90.0, Some(120)), 90.0);
        assert_eq!(grid_width(40.0, Some(120)), 40.0);
    }

    #[test]
    fn the_viewport_is_only_a_pre_layout_fallback() {
        assert_eq!(grid_width(0.0, Some(120)), 120.0);
        assert_eq!(grid_width(0.0, Some(0)), GUESSED_WIDTH);
    }

    #[test]
    fn an_unmeasured_layout_falls_back_to_a_guess() {
        assert_eq!(grid_width(0.0, None), GUESSED_WIDTH);
    }

    #[test]
    fn wider_column_counts_get_narrower_cards() {
        assert!(card_percent(1) > card_percent(4));
        assert_eq!(title_cells(100.0, 1), (96 - 5) as usize);
    }
}
