//! Reusable building blocks for terminal apps built with
//! [ratatui](https://ratatui.rs).
//!
//! This is the umbrella crate. Each building block is its own crate in this
//! workspace, and this crate re-exports each one behind a cargo feature of the
//! same name, so an app pays only for the parts it turns on. Nothing is on by
//! default.
//!
//! The toolkit is a set of parts an app calls, not a framework: it never owns
//! the event loop, the state, or the terminal for longer than a call.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's example with the feature it uses.
#[cfg(all(doctest, feature = "mouse"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

/// Background work: tasks, watchers, debouncers and job lanes. Child processes
/// with the `process` feature, and async forms with `tokio`.
#[cfg(feature = "tasks")]
pub use avandar_tui_tasks as tasks;

/// Charts and tables, as rows to draw or to print.
#[cfg(feature = "charts")]
pub use avandar_tui_charts as charts;

/// Documents, logs and opening what they name. The `markdown` feature adds the
/// markdown renderer.
#[cfg(feature = "document")]
pub use avandar_tui_document as document;

/// Mouse reporting, selection, and pane routing.
#[cfg(feature = "mouse")]
pub use ratatui_mouse as mouse;

/// Theme roles, text width, wrapping and fitting.
#[cfg(feature = "widgets")]
pub use avandar_tui_widgets as widgets;
