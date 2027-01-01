//! Reading documents in a [ratatui](https://ratatui.rs) app: plain text, lines
//! the app styled and markdown in one view that scrolls, with or without a
//! cursor.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod document;
mod row_window;

pub use document::{
    Document, DocumentCell, DocumentMotion, DocumentOutcome, DocumentPosition, DocumentRow,
    DocumentSettings, DocumentState, DocumentView, LineOverflow,
};
