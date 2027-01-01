//! A command as a value, and running one.

use std::ffi::OsString;
use std::fmt;
use std::path::Path;
use std::process::{Command, Stdio};

use super::editor::EditorCommand;
use crate::error::DocumentError;

/// A program and its arguments. Building one runs nothing. `Debug` shows the
/// program and the number of arguments.
#[derive(Clone, PartialEq, Eq)]
pub struct CommandLine {
    /// The program, found through `PATH` unless it is a path.
    pub program: OsString,
    /// Each argument, unquoted.
    pub arguments: Vec<OsString>,
}

impl CommandLine {
    /// A command line of a program and its arguments.
    pub fn new<A: Into<OsString>>(
        program: impl Into<OsString>,
        arguments: impl IntoIterator<Item = A>,
    ) -> Self {
        Self {
            program: program.into(),
            arguments: arguments.into_iter().map(Into::into).collect(),
        }
    }

    /// An editor in a new tmux window, started in the app's own directory.
    ///
    /// The editor looks for a relative `path` in that directory too. tmux
    /// starts the editor itself, so no shell reads the path.
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use avandar_tui_document::{CommandLine, EditorCommand};
    ///
    /// let editor = EditorCommand::new("nvim");
    /// let command = CommandLine::from_tmux_window(&editor, Path::new("/work/a.rs"), Some(12));
    /// let expected = ["new-window", "--", "nvim", "+12", "/work/a.rs"];
    /// assert_eq!(command, CommandLine::new("tmux", expected));
    /// ```
    #[must_use]
    pub fn from_tmux_window(editor: &EditorCommand, path: &Path, line: Option<u32>) -> Self {
        let editor = editor.to_command_line(path, line);
        let mut arguments = vec!["new-window".into(), "--".into(), editor.program];
        arguments.extend(editor.arguments);
        Self::new("tmux", arguments.into_iter().map(escape_final_semicolon))
    }

    /// Runs it with no input or output, and waits for it to end.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Open`] when it did not start, and
    /// [`DocumentError::CommandFailed`] when it reported a failure.
    pub fn run(&self) -> Result<(), DocumentError> {
        let status = Command::new(&self.program)
            .args(&self.arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|source| DocumentError::Open {
                program: Some(self.program.clone()),
                source,
            })?;
        if status.success() {
            Ok(())
        } else {
            Err(DocumentError::CommandFailed {
                program: self.program.clone(),
                status,
            })
        }
    }
}

impl fmt::Debug for CommandLine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CommandLine")
            .field("program", &self.program)
            .field("num_arguments", &self.arguments.len())
            .finish_non_exhaustive()
    }
}

/// `path` as an argument that no program reads as an option: one that starts
/// with a character of `option_starts` gets `./` in front.
pub fn path_to_argument(path: &Path, option_starts: &[u8]) -> OsString {
    let first_byte = path.as_os_str().as_encoded_bytes().first();
    if first_byte.is_some_and(|byte| option_starts.contains(byte)) {
        Path::new(".").join(path).into_os_string()
    } else {
        path.as_os_str().to_owned()
    }
}

/// `path` as an argument that the system handler reads as a path: a relative
/// one gets `./` in front, because a name such as `mailto:a@b.com` also is an
/// address. Joining leaves an absolute path as it is.
/// `RevealAction::from_path` and `target_to_system_argument` call this.
pub fn path_to_system_argument(path: &Path) -> OsString {
    Path::new(".").join(path).into_os_string()
}

/// An argument as tmux reads it: a `;` at its end would start another tmux
/// command. One that is not UTF-8 stays as it is.
fn escape_final_semicolon(argument: OsString) -> OsString {
    let escaped = argument
        .to_str()
        .and_then(|text| text.strip_suffix(';'))
        .map(|start| format!("{start}\\;"));
    escaped.map_or(argument, OsString::from)
}
