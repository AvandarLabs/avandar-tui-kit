//! Moving in a document: the motions, the default keys, and where a motion
//! puts the cursor.

mod cursor;
mod keys;

pub use cursor::{Cursor, CursorSpace, cursor_cell};
pub use keys::{DocumentMotion, DocumentOutcome, half_page, motion_from_key};
