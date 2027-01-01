//! Layouts: the frames a page draws its content into, and their geometry.
//!
//! A layout owns the regions of a screen and hands the page the slots to fill;
//! it never knows which page is showing. The root layout is built once at
//! startup, the others are built per page. `grid` arranges the video cards and
//! keeps the selection; the card itself is a component it places.

pub mod detail;
pub mod grid;
pub mod root;
pub mod split;

pub use grid::{Grid, GridPosition};
pub use root::{build, place_sidebar, restyle};
pub use split::{SplitPanels, results_view, split_page};
