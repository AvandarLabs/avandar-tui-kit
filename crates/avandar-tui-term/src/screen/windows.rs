//! Windows: the standard streams, or the console's own output buffer.
//!
//! The standard library's handles already turn UTF-8 into what the console
//! takes. A file on `CONOUT$` would not: the console would read the bytes in
//! its code page.

use std::fmt;
use std::io::{self, IsTerminal, Stderr, Stdout, Write};

use crossterm_winapi::{Console, Handle};

use super::ScreenChoice;
use super::whole_text::{TextSink, WholeText};

/// Where [`TerminalOutput`](super::TerminalOutput) writes.
#[derive(Debug)]
pub(super) enum Target {
    Stdout(Stdout),
    Stderr(Stderr),
    Console(WholeText<ConsoleSink>),
}

impl Target {
    pub(super) fn open(choice: ScreenChoice) -> io::Result<Self> {
        Ok(match choice {
            ScreenChoice::Stdout => Self::Stdout(io::stdout()),
            ScreenChoice::Stderr => Self::Stderr(io::stderr()),
            ScreenChoice::ControllingTerminal => {
                Self::Console(WholeText::new(ConsoleSink::open()?))
            }
        })
    }

    pub(super) fn try_clone(&self) -> io::Result<Self> {
        Self::open(match self {
            Self::Stdout(_) => ScreenChoice::Stdout,
            Self::Stderr(_) => ScreenChoice::Stderr,
            Self::Console(_) => ScreenChoice::ControllingTerminal,
        })
    }

    pub(super) fn is_terminal(&self) -> bool {
        match self {
            Self::Stdout(stream) => stream.is_terminal(),
            Self::Stderr(stream) => stream.is_terminal(),
            Self::Console(_) => true,
        }
    }
}

impl Write for Target {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            // Standard output holds back a line that has not ended.
            Self::Stdout(stream) => {
                let num_written = stream.write(bytes)?;
                stream.flush()?;
                Ok(num_written)
            }
            Self::Stderr(stream) => stream.write(bytes),
            Self::Console(console) => console.write(bytes),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Stdout(stream) => stream.flush(),
            Self::Stderr(stream) => stream.flush(),
            Self::Console(console) => console.flush(),
        }
    }
}

/// The active screen buffer of the console, `CONOUT$`.
pub(super) struct ConsoleSink(Console);

impl ConsoleSink {
    fn open() -> io::Result<Self> {
        Handle::current_out_handle().map(|handle| Self(Console::from(handle)))
    }
}

impl TextSink for ConsoleSink {
    fn write_text(&mut self, text: &str) -> io::Result<()> {
        self.0.write_char_buffer(text.as_bytes()).map(|_| ())
    }
}

impl fmt::Debug for ConsoleSink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ConsoleSink")
    }
}
