//! Pure card-grid geometry: widths, column counts, and title budgets.
//!
//! Nothing here needs an `App`, so the fitting rules can be tested directly.

/// Sidebar, content border, and padding around the card area.
pub(super) const CHROME_WIDTH: f32 = 18.0;
/// Width to assume before the first layout pass has measured anything.
pub(super) const GUESSED_WIDTH: f32 = 72.0;

/// The space the grid has to work with.
///
/// `viewport_width` is the terminal width when the page knows it; otherwise the
/// root and parent widths decide, clamped to the parent when it is measured.
pub(super) fn grid_width(parent_width: f32, root_width: f32, viewport_width: Option<u32>) -> f32 {
    if let Some(width) = viewport_width.filter(|width| *width > 0) {
        return (width as f32 - CHROME_WIDTH).max(0.0);
    }
    if root_width > 0.0 {
        let clamped = if parent_width > 0.0 {
            parent_width.min(root_width - CHROME_WIDTH)
        } else {
            root_width - CHROME_WIDTH
        };
        return clamped.max(0.0);
    }
    if parent_width > 0.0 {
        parent_width
    } else {
        GUESSED_WIDTH
    }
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
pub(super) fn columns(wanted: usize, width: f32) -> usize {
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
        assert_eq!(columns(4, 20.0), 4);
        assert_eq!(columns(5, 10.0), 4);
    }

    #[test]
    fn a_wide_grid_uses_three_columns_only_when_it_fits() {
        assert_eq!(columns(3, 80.0), 3);
        assert_eq!(columns(3, 60.0), 2);
        assert_eq!(columns(3, 30.0), 1);
    }

    #[test]
    fn a_side_pane_caps_at_two() {
        assert_eq!(columns(2, 90.0), 2);
        assert_eq!(columns(2, 30.0), 1);
        assert_eq!(columns(1, 90.0), 2);
    }

    #[test]
    fn the_viewport_wins_when_it_is_known() {
        assert_eq!(grid_width(500.0, 500.0, Some(120)), 102.0);
        // A zero viewport is ignored: the root is used instead.
        assert_eq!(grid_width(0.0, 120.0, Some(0)), 102.0);
    }

    #[test]
    fn the_grid_is_clamped_to_its_parent() {
        assert_eq!(grid_width(40.0, 120.0, None), 40.0);
        assert_eq!(grid_width(400.0, 120.0, None), 102.0);
    }

    #[test]
    fn an_unmeasured_layout_falls_back_to_a_guess() {
        assert_eq!(grid_width(0.0, 0.0, None), GUESSED_WIDTH);
        assert_eq!(grid_width(50.0, 0.0, None), 50.0);
    }

    #[test]
    fn wider_column_counts_get_narrower_cards() {
        assert!(card_percent(1) > card_percent(4));
        assert_eq!(title_cells(100.0, 1), (96 - 5) as usize);
    }
}
