//! Panel and overlay styling shared by the pages, the toast, and the dialogs.
//!
//! Border naming, panel/surface styling, and pointer hover behaviour live in
//! separate submodules; callers keep reaching them through this module.

pub mod border;
pub mod hover;
pub mod surface;

pub use border::{border_kind, border_style_name, border_style_of, next_border_style};
pub use hover::{action_hover, hover, hover_border, hover_colors, hover_live, on_hover};
pub use surface::{
    DIALOG_MASK_OPACITY, input_box, outer_panel, overlay_fill, panel, stack_gap,
    style_dialog_panel, style_input, style_outer_panel, style_panel, style_sort_tab, style_toast,
    style_tooltip, titled_panel,
};
