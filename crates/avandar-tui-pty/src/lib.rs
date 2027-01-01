//! Terminal panes for ratatui apps: a child program in a pane, with its keys,
//! its screen and its end.
//!
//! The parts here need no child. They are the bytes a child gets, the variables
//! it starts with, its screen, and what follows when it ends.
//!
//! Built on `vt100`, which turns output into a screen. The crate cannot start a
//! child yet.
//!
//! | To | Use |
//! | --- | --- |
//! | Send a key to a child | [`key_to_bytes`] |
//! | Send a paste to a child | [`paste_to_bytes`] |
//! | Decide which variables a child gets | [`PaneEnvironment`] |
//! | Read a screen, or stand in for one in a test | [`PaneScreen`] |
//! | Decide what follows when a child ends | [`PaneSupervisor`] |
//!
//! # Private text
//!
//! `Debug`, `Display` and errors never show a program, an argument, a
//! variable, typed text or what is on a screen. [`PaneSupervisor`] and
//! [`PaneEnding::RelaunchFresh`] show the app's own `Id` in `Debug`.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod env;
mod error;
mod keys;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
mod lookup;
mod paste;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
mod queries;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
mod screen;
mod status;
mod supervise;

pub use env::{DEFAULT_ENVIRONMENT_NAMES, DEFAULT_ENVIRONMENT_PREFIXES, PaneEnvironment};
pub use error::PtyError;
pub use keys::key_to_bytes;
pub use paste::paste_to_bytes;
pub use queries::PaneColors;
pub use screen::{PaneCell, PaneModes, PaneScreen};
pub use status::{PaneExit, PaneStatus};
pub use supervise::{PaneEnding, PaneSupervisor, SupervisorSettings};

/// Compiles the README's example.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
