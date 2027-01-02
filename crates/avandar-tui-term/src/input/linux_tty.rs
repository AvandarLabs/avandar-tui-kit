//! The terminal crossterm reads on Linux, and when it may be touched.

use std::fs::File;
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::time::Duration;

use crossterm::event;
use rustix::io::Errno;
use rustix::process::getpgrp;
use rustix::termios::{
    LocalModes, OptionalActions, Termios, isatty, tcgetattr, tcgetpgrp, tcsetattr,
};

use super::wake::{QueuedTerminal, wake_queued};
use crate::guard::hold_raw_mode_changes;

/// Standard input when it is a terminal, and otherwise the controlling
/// terminal: the choice crossterm makes.
enum ReaderTerminal {
    Stdin,
    Controlling(File),
}

impl ReaderTerminal {
    fn open() -> io::Result<Self> {
        if isatty(rustix::stdio::stdin()) {
            return Ok(Self::Stdin);
        }
        let file = File::options().read(true).write(true).open("/dev/tty")?;
        Ok(Self::Controlling(file))
    }

    fn descriptor(&self) -> BorrowedFd<'_> {
        match self {
            Self::Stdin => rustix::stdio::stdin(),
            Self::Controlling(file) => file.as_fd(),
        }
    }

    /// Whether setting its attributes cannot stop this process. A terminal
    /// that is not the controlling one of this process never does.
    fn is_in_foreground(&self) -> io::Result<bool> {
        match tcgetpgrp(self.descriptor()) {
            Ok(group) => Ok(group == getpgrp()),
            Err(Errno::NOTTY) => Ok(true),
            // The terminal has no foreground group.
            Err(Errno::OPNOTSUPP) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }
}

/// Whether input is read key by key and unseen, as raw mode has it.
fn is_raw(settings: &Termios) -> bool {
    !settings
        .local_modes
        .intersects(LocalModes::ICANON | LocalModes::ECHO)
}

impl QueuedTerminal for ReaderTerminal {
    fn count_queued(&mut self) -> io::Result<u64> {
        Ok(rustix::io::ioctl_fionread(self.descriptor())?)
    }

    fn rewrite_settings(&mut self) -> io::Result<bool> {
        // A guard cannot restore between the read and the write.
        let _hold = hold_raw_mode_changes();
        if !self.is_in_foreground()? {
            return Ok(false);
        }
        let settings = tcgetattr(self.descriptor())?;
        if !is_raw(&settings) {
            return Ok(false);
        }
        tcsetattr(self.descriptor(), OptionalActions::Now, &settings)?;
        Ok(true)
    }
}

/// Called after crossterm found no event without waiting.
pub(super) fn recover_queued_input() -> io::Result<bool> {
    let mut terminal = ReaderTerminal::open()?;
    wake_queued(&mut terminal, || event::poll(Duration::ZERO))
}

#[cfg(test)]
mod tests {
    use rustix::pty::{OpenptFlags, openpt};

    use super::*;

    #[test]
    fn only_a_terminal_without_line_input_and_echo_counts_as_raw() {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).expect("open a pty");
        let mut settings = tcgetattr(&master).expect("read the settings");
        settings
            .local_modes
            .insert(LocalModes::ICANON | LocalModes::ECHO);
        assert!(!is_raw(&settings));
        settings.make_raw();
        assert!(is_raw(&settings));
        settings.local_modes.insert(LocalModes::ECHO);
        assert!(!is_raw(&settings));
    }
}
