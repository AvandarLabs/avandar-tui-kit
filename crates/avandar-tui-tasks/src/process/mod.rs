//! A child that belongs to the app: its output is read as it comes, it is
//! ended when it runs too long, and whatever it started is ended with it.

mod capture;
mod decision;
mod error;
#[cfg(test)]
#[allow(
    dead_code,
    reason = "only tests use it so far, and Windows never loses a child"
)]
mod group;
mod output;
mod settings;

#[cfg(test)]
#[path = "../../tests/common/mod.rs"]
mod common;

pub use error::{ProcessError, ProcessesLeft};
pub use output::{ProcessLine, ProcessOutput, ProcessReport, ProcessStatus, ProcessStream};
pub use settings::{OutputOverflow, ProcessInput, ProcessSettings, StreamMode};
