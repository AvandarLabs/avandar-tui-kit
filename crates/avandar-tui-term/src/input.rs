//! Keys and pastes, read once and in order.
//!
//! [`InputReader`] sits where an app called crossterm's `poll` and `read`. It
//! gives a paste as one event on every platform, also on Windows, where the
//! console types it key by key, and it can throw away what was typed ahead.
//!
//! On Linux, crossterm 0.29 can leave input unread when more than 1,024 bytes
//! are waiting. The reader works around that. Code that calls crossterm's
//! `poll` and `read` itself still has the limit, so read through the reader.
//!
//! crossterm 0.29 on a Unix terminal can also outlast the wait it is given:
//! with only part of a character or escape sequence queued, it waits for the
//! rest, and so do the reader's calls.
//!
//! ```no_run
//! use std::time::Duration;
//!
//! use avandar_tui_term::input::{InputReader, KeyOrPaste};
//! use crossterm::event::KeyCode;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut reader = InputReader::new();
//! loop {
//!     // Draw here.
//!     match reader.next_input(Duration::from_millis(250))? {
//!         Some(KeyOrPaste::Key(key)) if key.code == KeyCode::Char('q') => break,
//!         Some(KeyOrPaste::Paste(text)) => println!("{} lines", text.lines().count()),
//!         _ => {}
//!     }
//! }
//! # Ok(())
//! # }
//! ```

use std::fmt;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent};

mod burst;
#[cfg(target_os = "linux")]
mod linux_tty;
mod reader;
mod source;
#[cfg(test)]
mod tests;
#[cfg(any(target_os = "linux", test))]
mod wake;

pub use reader::InputReader;
pub use source::{CrosstermEvents, EventSource};

/// How keys that arrive faster than typing become a paste.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PasteBurstSettings {
    /// The fewest characters that count as a paste. 8.
    pub min_characters: usize,
    /// How long a long paste may pause. 10 ms.
    pub max_gap: Duration,
    /// Where one paste is cut and the next begins. 1,000,000.
    pub max_characters: usize,
}

impl Default for PasteBurstSettings {
    fn default() -> Self {
        Self {
            min_characters: 8,
            max_gap: Duration::from_millis(10),
            max_characters: 1_000_000,
        }
    }
}

/// How an [`InputReader`] reads.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InputSettings {
    /// `Some` on Windows and `None` elsewhere. Set it to `None` in an app that
    /// wants no pastes.
    pub paste_burst: Option<PasteBurstSettings>,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            paste_burst: cfg!(windows).then(PasteBurstSettings::default),
        }
    }
}

/// What a person typed or pasted. `Debug` names a key that is not a character
/// and its modifiers, says "a character" for the others, and gives a paste's
/// length.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyOrPaste {
    /// A press or a repeat, never a release.
    Key(KeyEvent),
    /// Line breaks are `\n` on every platform.
    Paste(String),
}

impl fmt::Debug for KeyOrPaste {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) if matches!(key.code, KeyCode::Char(_)) => {
                formatter.write_str("Key(a character)")
            }
            Self::Key(key) if key.modifiers.is_empty() => write!(formatter, "Key({:?})", key.code),
            Self::Key(key) => write!(formatter, "Key({:?} with {})", key.code, key.modifiers),
            Self::Paste(text) => write!(formatter, "Paste({} characters)", text.chars().count()),
        }
    }
}
