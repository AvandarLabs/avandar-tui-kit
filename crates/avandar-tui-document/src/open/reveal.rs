//! Showing a file in the system's file manager.

use std::fmt;
use std::path::{Path, PathBuf};

use super::command_line::{CommandLine, path_to_argument};
use super::platform::Platform;

/// How a file is revealed. `Debug` shows the kind and no path.
#[derive(Clone, PartialEq, Eq)]
pub enum RevealAction {
    /// Run this. Its exit status says nothing on Windows.
    Run(CommandLine),
    /// Open this directory with the system handler.
    OpenDirectory(PathBuf),
}

impl RevealAction {
    /// How `platform` reveals `path`.
    ///
    /// Linux has no common way to select a file, so its directory is opened. A
    /// directory without a parent is opened itself.
    #[must_use]
    pub fn from_path(platform: Platform, path: &Path) -> Self {
        let Some(parent) = path.parent() else {
            return Self::OpenDirectory(path.to_owned());
        };
        match platform {
            Platform::MacOs => {
                let arguments = ["-R".into(), path_to_argument(path, b"-")];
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

/// The path with the only separator Explorer reads after `/select,`.
fn path_to_backslashes(path: &Path) -> PathBuf {
    path.to_str()
        .map_or_else(|| path.to_owned(), |path| path.replace('/', "\\").into())
}
