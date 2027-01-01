//! Terminal panes for ratatui apps: a child program in a pane, with its keys,
//! its screen and its end.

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
