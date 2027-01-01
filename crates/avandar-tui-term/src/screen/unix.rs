//! macOS and Linux: a file on a duplicate of the stream, or on `/dev/tty`.
//!
//! The standard library's own handle for standard output holds back a line
//! that has not ended. A file does not.

use std::fs::{File, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::os::fd::AsFd;

use super::ScreenChoice;

/// Where [`TerminalOutput`](super::TerminalOutput) writes.
#[derive(Debug)]
pub(super) struct Target(File);

impl Target {
    pub(super) fn open(choice: ScreenChoice) -> io::Result<Self> {
        match choice {
            ScreenChoice::Stdout => io::stdout().as_fd().try_clone_to_owned().map(File::from),
            ScreenChoice::Stderr => io::stderr().as_fd().try_clone_to_owned().map(File::from),
            ScreenChoice::ControllingTerminal => {
                OpenOptions::new().read(true).write(true).open("/dev/tty")
            }
        }
        .map(Self)
    }

    pub(super) fn try_clone(&self) -> io::Result<Self> {
        self.0.try_clone().map(Self)
    }

    pub(super) fn is_terminal(&self) -> bool {
        self.0.is_terminal()
    }

    #[cfg(test)]
    pub(super) const fn from_file(file: File) -> Self {
        Self(file)
    }
}

impl Write for Target {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
