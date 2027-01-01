//! One guard for every mode an app sets.

mod plan;
mod settings;
#[cfg(test)]
mod tests;

pub use settings::{AppStepFunction, TerminalSettings, TerminalStep};

/// Why a step the app asked for was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkipReason {
    /// This platform has no such mode.
    Unsupported,
    /// The platform always behaves this way.
    AlwaysOn,
    /// The keyboard flags could not be pushed. Never fatal.
    Refused {
        /// Why, in the system's words.
        message: String,
    },
}

/// A step that was asked for and skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkippedStep {
    /// The step.
    pub step: TerminalStep,
    /// Why it was not taken.
    pub reason: SkipReason,
}
