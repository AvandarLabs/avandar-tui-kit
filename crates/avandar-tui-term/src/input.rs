//! Keys and pastes, read once and in order.
//!
//! [`InputReader`] sits where an app called crossterm's `poll` and `read`. It
//! gives keys and pastes in the order they came, and it can throw away what was
//! typed ahead.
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

use crossterm::event::{KeyCode, KeyEvent};

mod reader;
mod source;
#[cfg(test)]
mod tests;

pub use reader::InputReader;
pub use source::{CrosstermEvents, EventSource};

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
