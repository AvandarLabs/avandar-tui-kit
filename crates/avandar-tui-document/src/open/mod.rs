//! Opening what a target names, without taking over the terminal.

use std::ffi::OsString;
use std::io;

pub mod command_line;
pub mod editor;
pub mod platform;
pub mod reveal;
pub mod text_file;

use crate::error::DocumentError;
use crate::target::Target;
use command_line::{CommandLine, path_to_system_argument};

/// Opens what a target names. An app adds its own way, such as a new tab in
/// its terminal, by implementing this.
///
/// A path in the target is opened as it is, so an app joins a relative one to
/// its base directory first, with [`Target::resolved_against`].
pub trait Opener {
    /// Opens `target` without taking over this terminal.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Unsupported`] when this opener cannot open that kind
    /// of target, and [`DocumentError::Open`] or
    /// [`DocumentError::CommandFailed`] when trying failed.
    fn open(&self, target: &Target) -> Result<(), DocumentError>;
}

/// The program the system uses for the file or address. A line is ignored.
///
/// A layer over the [`open`](https://docs.rs/open) crate, which chooses the
/// launcher and protects a path that looks like an option. A relative path
/// gets `./` in front, because the system would read a name such as
/// `mailto:a@b.com` as an address.
///
/// On macOS a call waits for the launcher. On Linux and Windows it watches for
/// a failure for up to a quarter of a second for each launcher it tries, and a
/// thread of that crate collects the launcher later. An app that cannot spare
/// the pause calls this from a task.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemOpener;

impl Opener for SystemOpener {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        let argument = target_to_system_argument(target);
        ::open::that_detached(argument).map_err(|error| DocumentError::Open {
            program: None,
            source: without_text(&error),
        })
    }
}

/// What the system handler gets for `target`. An address stays as it is.
fn target_to_system_argument(target: &Target) -> OsString {
    match target {
        Target::Url(url) => url.into(),
        Target::Path(target) => path_to_system_argument(&target.path),
    }
}

/// The same error without its text, which holds the whole command that failed.
fn without_text(error: &io::Error) -> io::Error {
    error.raw_os_error().map_or_else(
        || io::Error::from(error.kind()),
        io::Error::from_raw_os_error,
    )
}

/// Runs a command line the app builds from the target.
///
/// The path comes as it is and may look like an option, so most programs need
/// `--` before it. The program has no input and no output, so choose one with a
/// window of its own:
///
/// ```no_run
/// use std::ffi::OsStr;
///
/// use avandar_tui_document::{CommandLine, CommandOpener, Opener, Target};
///
/// let opener = CommandOpener::new(|target: &Target| match target {
///     Target::Path(target) => {
///         CommandLine::new("gvim", [OsStr::new("--"), target.path.as_os_str()])
///     }
///     _ => CommandLine::new("true", [""; 0]),
/// });
/// # let target = Target::Url(String::new());
/// opener.open(&target)?;
/// # Ok::<(), avandar_tui_document::DocumentError>(())
/// ```
pub struct CommandOpener<F> {
    to_command_line: F,
}

impl<F: Fn(&Target) -> CommandLine> CommandOpener<F> {
    /// `to_command_line` is called once for each target opened.
    pub const fn new(to_command_line: F) -> Self {
        Self { to_command_line }
    }
}

impl<F: Fn(&Target) -> CommandLine> Opener for CommandOpener<F> {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        (self.to_command_line)(target).run()
    }
}

#[cfg(test)]
mod tests;
