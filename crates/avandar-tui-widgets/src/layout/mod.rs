//! Where things go on the screen: rectangles, splits, tabs, modals, a frame
//! and its status line.
//!
//! Nothing here reads a key. The app decides which key focuses a pane or
//! closes a tab, and calls the method.

pub mod rect;
pub mod scroll;
pub mod split;

pub use rect::{centered_rect, inset_rect};
pub use scroll::{first_row_to_show, scroll_offset_by};
pub use split::{SplitAreas, SplitPane, SplitSettings, SplitSide, SplitState};
