//! Terminal panes for ratatui apps: a child program in a pane, with its keys,
//! its screen and its end.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod env;
mod error;
mod status;

pub use env::{DEFAULT_ENVIRONMENT_NAMES, DEFAULT_ENVIRONMENT_PREFIXES, PaneEnvironment};
pub use error::PtyError;
pub use status::{PaneExit, PaneStatus};
