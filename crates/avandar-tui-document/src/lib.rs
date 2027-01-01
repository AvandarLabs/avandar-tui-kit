//! Reading documents in a [ratatui](https://ratatui.rs) app: plain text, lines
//! the app styled and markdown in one view that scrolls, with or without a
//! cursor.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod document;
#[cfg(feature = "markdown")]
mod markdown;
mod row_window;
#[cfg(feature = "mouse")]
mod surface;

pub use document::{
    Document, DocumentCell, DocumentMotion, DocumentOutcome, DocumentPosition, DocumentRow,
    DocumentSettings, DocumentState, DocumentView, LineOverflow,
};
#[cfg(feature = "markdown")]
pub use markdown::{MarkdownSettings, markdown_to_lines};
#[cfg(feature = "mouse")]
pub use surface::DocumentSurface;
