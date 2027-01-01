//! Parts for terminal apps built with [ratatui](https://ratatui.rs).
//!
//! [`style`] has a theme of semantic roles, one way to measure text, and
//! wrapping and fitting that give the same rows in every terminal. [`layout`]
//! has what a screen is made of: rectangles, scroll rules, splits, tabs,
//! modals, a frame and its panels, a status line and a banner.
//!
//! Each part is something an app calls. None of them owns the event loop, the
//! terminal or the app's state, and none of them starts a thread.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's examples.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

mod draw;
mod error;
pub mod layout;
pub mod style;

pub use error::WidgetsError;
pub use style::theme::{Palette, Role, Theme};
