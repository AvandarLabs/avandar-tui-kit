//! What a token on screen names: an address, or a file with a line.

use std::fmt;
use std::path::{Path, PathBuf};

mod line_reference;
pub mod token;
pub mod urls;

use crate::open::platform::Platform;
use line_reference::split_line_reference;
use token::trim_token;
use urls::find_urls;

/// What a token in a text names. `Debug` shows its kind, length and line.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// An `http` or `https` address.
    Url(String),
    /// A file or directory. Nothing has checked that it exists.
    Path(PathTarget),
}

/// A path, with the line a reference names. `Debug` shows its length and line.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathTarget {
    /// The path as written, without its line reference.
    pub path: PathBuf,
    /// The line, from 1.
    pub line: Option<u32>,
}

/// Which system's paths a text holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathStyle {
    /// `/` separates.
    Posix,
    /// `\` and `/` separate, and a path may start with a drive.
    Windows,
}

impl PathStyle {
    /// The style of the system this was built for.
    #[must_use]
    pub const fn native() -> Self {
        match Platform::current() {
            Platform::Windows => Self::Windows,
            Platform::MacOs | Platform::Linux => Self::Posix,
        }
    }
}

impl Target {
    /// Reads a token. `None` for a word that is neither a URL nor like a
    /// path.
    ///
    /// An address is one that [`find_urls`] finds in the token. A path holds a
    /// `.` or a `/`, or a `\` in the Windows style. A path with spaces or other
    /// whitespace is not recognized, because a token has none.
    ///
    /// ```
    /// use avandar_tui_document::{PathStyle, Target};
    ///
    /// let Some(Target::Path(target)) = Target::from_token("src/main.rs:12:5", PathStyle::Posix)
    /// else {
    ///     panic!("a path")
    /// };
    /// assert_eq!(target.path.to_str(), Some("src/main.rs"));
    /// assert_eq!(target.line, Some(12));
    /// assert_eq!(Target::from_token("word", PathStyle::Posix), None);
    /// ```
    #[must_use]
    pub fn from_token(token: &str, path_style: PathStyle) -> Option<Self> {
        let token = trim_token(token);
        if let Some(url) = find_urls(token).first() {
            return Some(Self::Url((*url).to_owned()));
        }
        if token.contains("://") {
            return None;
        }
        let (path, line) = split_line_reference(token, path_style);
        // The caller may pass a phrase, which is no one path.
        if path.contains(char::is_whitespace) {
            return None;
        }
        let is_like_a_path =
            path.contains(['.', '/']) || (path_style == PathStyle::Windows && path.contains('\\'));
        is_like_a_path.then(|| {
            Self::Path(PathTarget {
                path: PathBuf::from(path),
                line,
            })
        })
    }

    /// The same target with a relative path joined to `base_directory`.
    #[must_use]
    pub fn resolved_against(self, base_directory: &Path) -> Self {
        match self {
            Self::Url(_) => self,
            Self::Path(target) => Self::Path(PathTarget {
                path: base_directory.join(target.path),
                line: target.line,
            }),
        }
    }
}

impl fmt::Debug for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Url(url) => formatter
                .debug_struct("Url")
                .field("num_bytes", &url.len())
                .finish_non_exhaustive(),
            Self::Path(target) => target.fmt(formatter),
        }
    }
}

impl fmt::Debug for PathTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PathTarget")
            .field("num_bytes", &self.path.as_os_str().len())
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}
