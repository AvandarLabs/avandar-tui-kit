//! A child that belongs to the app: its output is read as it comes, it is
//! ended when it runs too long, and whatever it started is ended with it.

mod board;
mod capture;
mod decision;
mod error;
#[cfg(test)]
mod fake;
mod group;
mod keeper;
mod output;
mod settings;

#[cfg(test)]
#[path = "../../tests/common/mod.rs"]
mod common;

pub use error::{ProcessError, ProcessesLeft};
pub use output::{ProcessLine, ProcessOutput, ProcessReport, ProcessStatus, ProcessStream};
pub use settings::{OutputOverflow, ProcessInput, ProcessSettings, StreamMode};
