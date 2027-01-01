//! Parts for terminal apps built with [ratatui](https://ratatui.rs).
//!
//! Each part is something an app calls. None of them owns the event loop, the
//! terminal or the app's state, and none of them starts a thread.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod error;

pub use error::WidgetsError;
