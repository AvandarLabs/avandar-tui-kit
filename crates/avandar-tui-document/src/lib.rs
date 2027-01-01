//! Reading documents in a [ratatui](https://ratatui.rs) app: plain text, lines
//! the app styled and markdown in one view that scrolls, with or without a
//! cursor.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod document;

pub use document::{
    Document, DocumentCell, DocumentPosition, DocumentRow, DocumentSettings, LineOverflow,
};
