//! Editors that run in a terminal, and opening one in a new tmux window.

use std::ffi::OsString;
use std::fmt;
use std::path::Path;

use super::Opener;
use super::command_line::{CommandLine, path_to_argument};
use crate::error::DocumentError;
use crate::target::Target;

/// A terminal editor and its fixed arguments. `Debug` shows the program and
/// the number of arguments.
#[derive(Clone, PartialEq, Eq)]
pub struct EditorCommand {
    program: OsString,
    arguments: Vec<OsString>,
    is_line_passed: bool,
}

impl EditorCommand {
    /// An editor that takes a line as `+12`, as vi, vim, nvim, nano, emacs
    /// and micro do.
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            arguments: Vec::new(),
            is_line_passed: true,
        }
    }

    /// The first of the two values that is not blank, split at whitespace.
    /// Pass the values of `VISUAL` and `EDITOR`.
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use avandar_tui_document::{CommandLine, EditorCommand};
    ///
    /// let editor = EditorCommand::from_environment_values(Some(" "), Some("emacs -nw")).unwrap();
    /// let command = editor.to_command_line(Path::new("/work/a.rs"), Some(3));
    /// assert_eq!(command, CommandLine::new("emacs", ["-nw", "+3", "/work/a.rs"]));
    /// ```
    #[must_use]
    pub fn from_environment_values(visual: Option<&str>, editor: Option<&str>) -> Option<Self> {
        [visual, editor].into_iter().flatten().find_map(|value| {
            let mut words = value.split_whitespace();
            let editor = Self::new(words.next()?);
            Some(words.fold(editor, Self::with_argument))
        })
    }

    /// Adds a fixed argument.
    #[must_use]
    pub fn with_argument(mut self, argument: impl Into<OsString>) -> Self {
        self.arguments.push(argument.into());
        self
    }

    /// Never passes a line, for an editor that does not take `+12`.
    #[must_use]
    pub const fn without_line_argument(mut self) -> Self {
        self.is_line_passed = false;
        self
    }

    /// The editor on `path`, at `line`.
    ///
    /// A path that starts with `-` or `+` gets `./` in front, because an
    /// editor would read it as an option or as a command to run.
    ///
    /// Some editors read a remote name in an absolute path, such as
    /// `/ssh:host:/file` in emacs. An app that shows text it did not write
    /// checks that the file exists first.
    #[must_use]
    pub fn to_command_line(&self, path: &Path, line: Option<u32>) -> CommandLine {
        let mut arguments = self.arguments.clone();
        if let Some(line) = line.filter(|_| self.is_line_passed) {
            arguments.push(format!("+{line}").into());
        }
        arguments.push(path_to_argument(path, b"-+"));
        CommandLine {
            program: self.program.clone(),
            arguments,
        }
    }
}

impl fmt::Debug for EditorCommand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EditorCommand")
            .field("program", &self.program)
            .field("num_arguments", &self.arguments.len())
            .finish_non_exhaustive()
    }
}

/// Opens a file in an editor in a new tmux window. An address is unsupported.
///
/// The window starts in the app's own directory. For use inside tmux: the app
/// checks that before it chooses this opener.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxWindowOpener {
    editor: EditorCommand,
}

impl TmuxWindowOpener {
    /// Opens files with `editor`.
    #[must_use]
    pub const fn new(editor: EditorCommand) -> Self {
        Self { editor }
    }

    /// What opens `target`, as a value.
    pub(super) fn to_command_line(&self, target: &Target) -> Result<CommandLine, DocumentError> {
        match target {
            Target::Url(_) => Err(DocumentError::Unsupported {
                what: "opening an address in an editor",
            }),
            Target::Path(target) => Ok(CommandLine::from_tmux_window(
                &self.editor,
                &target.path,
                target.line,
            )),
        }
    }
}

impl Opener for TmuxWindowOpener {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        self.to_command_line(target)?.run()
    }
}
