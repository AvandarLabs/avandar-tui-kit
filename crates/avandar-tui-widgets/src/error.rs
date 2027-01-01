//! What can go wrong in this crate.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

#[cfg(test)]
mod tests;

/// What can go wrong in this crate. Most of it cannot fail.
#[non_exhaustive]
#[derive(Debug)]
pub enum WidgetsError {
    /// Every tab id has been given out.
    TabIdsExhausted,
    /// The command definition has no subcommand at this path. The words are
    /// not repeated here, because someone may have typed them.
    CommandPathNotFound {
        /// How many words led to a command before one did not.
        num_words_found: usize,
    },
    /// A file or directory could not be read while walking.
    WalkFailed {
        /// What could not be read.
        path: PathBuf,
        /// Why it could not be read.
        source: io::Error,
    },
}

impl fmt::Display for WidgetsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TabIdsExhausted => formatter.write_str("every tab id has been given out"),
            Self::CommandPathNotFound { num_words_found } => write!(
                formatter,
                "no command at this path: {num_words_found} of its words were found"
            ),
            Self::WalkFailed { path, .. } => {
                write!(formatter, "could not read {}", path.display())
            }
        }
    }
}

impl Error for WidgetsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::WalkFailed { source, .. } => Some(source),
            Self::TabIdsExhausted | Self::CommandPathNotFound { .. } => None,
        }
    }
}
