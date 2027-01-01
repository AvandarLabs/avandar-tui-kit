//! Where things go on the screen: rectangles, scroll rules, splits, tabs,
//! modals, a frame and its panels, a status line and a banner.
//!
//! Nothing here reads a key. The app decides which key focuses a pane or
//! closes a tab, and calls the method.

pub mod banner;
pub mod frame;
pub mod modal;
pub mod rect;
pub mod scroll;
pub mod split;
pub mod status;
pub mod tabs;

pub use banner::Banner;
pub use frame::{DrawerAreas, FrameAreas, Panel, split_columns, split_drawer, split_frame};
pub use modal::ModalHost;
pub use rect::{centered_rect, inset_rect};
pub use scroll::{first_row_to_show, scroll_offset_by};
pub use split::{SplitAreas, SplitPane, SplitSettings, SplitSide, SplitState};
pub use status::{FlashEnd, StatusLine, StatusOutcome, StatusTier};
pub use tabs::{Tab, TabId, TabIds, TabStripSettings, TabsState};
