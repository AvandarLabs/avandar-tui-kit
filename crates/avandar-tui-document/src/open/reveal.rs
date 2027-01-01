//! Showing a file in the system's file manager.

use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

use super::command_line::{CommandLine, path_to_system_argument};
use super::platform::Platform;
use super::{Opener, SystemOpener};
use crate::error::DocumentError;
use crate::target::{PathTarget, Target};

/// How a file is revealed. `Debug` shows the kind and no path.
///
/// The command for Windows is not proven: see [`RevealAction::from_path`].
#[derive(Clone, PartialEq, Eq)]
pub enum RevealAction {
    /// Run this. Its exit status says nothing on Windows.
    Run(CommandLine),
    /// Open this directory with the system handler. Nothing has checked that
    /// it is one.
    OpenDirectory(PathBuf),
}

impl RevealAction {
    /// How `platform` reveals `path`.
    ///
    /// Linux has no common way to select a file, so its directory is opened. A
    /// directory without a parent is opened itself. On macOS a relative path
    /// gets `./` in front, because `open` would read a name such as
    /// `mailto:a@b.com` as an address.
    ///
    /// On Windows the command is not proven to select the file, so
    /// [`RevealOpener`] does not run it.
    #[must_use]
    pub fn from_path(platform: Platform, path: &Path) -> Self {
        let Some(parent) = path.parent() else {
            return Self::OpenDirectory(path.to_owned());
        };
        match platform {
            Platform::MacOs => {
                let arguments = ["-R".into(), path_to_system_argument(path)];
                Self::Run(CommandLine::new("open", arguments))
            }
            Platform::Windows => {
                let path = path_to_backslashes(path);
                Self::Run(CommandLine::new(
                    "explorer.exe",
                    ["/select,".into(), path.into_os_string()],
                ))
            }
            Platform::Linux if parent.as_os_str().is_empty() => {
                Self::OpenDirectory(PathBuf::from("."))
            }
            Platform::Linux => Self::OpenDirectory(parent.to_owned()),
        }
    }
}

impl fmt::Debug for RevealAction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Run(command) => formatter.debug_tuple("Run").field(command).finish(),
            Self::OpenDirectory(directory) => formatter
                .debug_struct("OpenDirectory")
                .field("num_bytes", &directory.as_os_str().len())
                .finish_non_exhaustive(),
        }
    }
}

/// The path with `\` as its only separator, as Windows writes paths.
fn path_to_backslashes(path: &Path) -> PathBuf {
    path.to_str()
        .map_or_else(|| path.to_owned(), |path| path.replace('/', "\\").into())
}

/// Shows a file in the system's file manager. An address is unsupported.
///
/// On macOS the file is selected. On Linux its directory is opened, and without
/// one the error is [`DocumentError::Open`]. On Windows nothing is revealed yet,
/// and every target is unsupported.
#[derive(Debug, Clone, Copy, Default)]
pub struct RevealOpener;

impl Opener for RevealOpener {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        match target_to_reveal_action(Platform::current(), target)? {
            RevealAction::OpenDirectory(path) => SystemOpener.open(&directory_to_target(path)?),
            RevealAction::Run(command) => command.run(),
        }
    }
}

/// What [`RevealOpener`] does with `target` on `platform`.
fn target_to_reveal_action(
    platform: Platform,
    target: &Target,
) -> Result<RevealAction, DocumentError> {
    if platform == Platform::Windows {
        return Err(DocumentError::Unsupported {
            what: "revealing a file on Windows",
        });
    }
    let Target::Path(target) = target else {
        return Err(DocumentError::Unsupported {
            what: "revealing an address",
        });
    };
    Ok(RevealAction::from_path(platform, &target.path))
}

/// The directory at `path` as what the system handler opens. [`RevealOpener`]
/// calls this for a [`RevealAction::OpenDirectory`].
///
/// The handler would open a file there as well, and a separator at the end
/// does not prevent that, because `gio` drops it.
///
/// # Errors
///
/// [`DocumentError::Open`] with no program, when `path` is not a directory or
/// its metadata cannot be read.
pub fn directory_to_target(path: PathBuf) -> Result<Target, DocumentError> {
    let source = match fs::metadata(&path) {
        Ok(metadata) if metadata.is_dir() => {
            return Ok(Target::Path(PathTarget { path, line: None }));
        }
        Ok(_) => io::ErrorKind::NotADirectory.into(),
        Err(error) => error,
    };
    Err(DocumentError::Open {
        program: None,
        source,
    })
}
