//! Finding the program to start, by the child's own variables.

#[cfg(any(windows, test))]
pub mod cmd_shim;
#[cfg(any(windows, test))]
pub mod windows_programs;

use std::{
    ffi::{OsStr, OsString},
    path::{Component, Path, PathBuf},
};

/// What is at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// Nothing, or a directory.
    Missing,
    /// A file that may not be run.
    File,
    /// A file that may be run.
    Executable,
}

/// What decides where a program is looked for.
pub struct ProgramSearch<'a> {
    /// The directory the child starts in. Absolute.
    pub directory: &'a Path,
    /// The child's `PATH`.
    pub search_path: Option<&'a OsStr>,
    /// Endings to try, with their dot. Empty where programs have none.
    pub extensions: &'a [OsString],
}

impl ProgramSearch<'_> {
    /// The absolute path of `program`. A name without a separator is looked up
    /// in `PATH`, and any other path starts at the child's directory. A path
    /// relative to a drive, such as `C:tool`, is not found.
    pub fn find(&self, program: &OsStr, kind_of: impl Fn(&Path) -> FileKind) -> Option<PathBuf> {
        if program.is_empty() || is_drive_relative(program) {
            return None;
        }
        if has_separator(program) {
            return self
                .to_candidates(&self.directory.join(program))
                .into_iter()
                .find(|candidate| kind_of(candidate) != FileKind::Missing);
        }
        std::env::split_paths(self.search_path?)
            .filter(|directory| directory.is_absolute())
            .flat_map(|directory| self.to_candidates(&directory.join(program)))
            .find(|candidate| kind_of(candidate) == FileKind::Executable)
    }

    /// `path` as it is when it has an ending, then with each ending added.
    fn to_candidates(&self, path: &Path) -> Vec<PathBuf> {
        let has_extension = path.extension().is_some();
        let as_given = (has_extension || self.extensions.is_empty()).then(|| path.to_owned());
        let with_extension = self.extensions.iter().map(|extension| {
            let mut name = path.as_os_str().to_owned();
            name.push(extension);
            PathBuf::from(name)
        });
        as_given.into_iter().chain(with_extension).collect()
    }
}

/// Whether `program` starts at the current directory of a drive, as `C:tool`
/// does on Windows. Joined to a directory it would replace it, and the app's own
/// directory would decide what is found.
fn is_drive_relative(program: &OsStr) -> bool {
    let path = Path::new(program);
    !path.is_absolute() && matches!(path.components().next(), Some(Component::Prefix(_)))
}

fn has_separator(program: &OsStr) -> bool {
    program
        .as_encoded_bytes()
        .iter()
        .any(|byte| std::path::is_separator(char::from(*byte)))
}

#[cfg(test)]
mod tests;
