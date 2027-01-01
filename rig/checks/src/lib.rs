//! Checks of the test rig itself, which no crate of the toolkit depends on.
//!
//! The tests run the runner scripts against stand-ins for Docker, Orca, Tart
//! and GitHub, and check the recorded answers and the docs. [`cmd_shim`] is the
//! measurement of how arguments cross a Windows `.cmd` file.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub mod cmd_shim;

/// Returns the root of the repository, two levels above this package.
///
/// # Panics
///
/// Panics when the package was moved to a place with fewer parents.
#[must_use]
pub fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("rig/checks must sit two levels below the workspace root")
        .to_path_buf()
}

/// Directories that hold what tools leave behind. A check that scans the rig's
/// sources does not enter them.
pub const TOOL_OUTPUT_DIRECTORIES: &[&str] = &[
    "node_modules",
    "__pycache__",
    "target",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
];

/// Compiled files, images and editor swap files.
const SKIPPED_FILE_EXTENSIONS: &[&str] = &["pyc", "pyo", "png", "swp"];

/// Checks whether a scan of the rig's sources passes `path` over: a compiled
/// file, an image, an editor swap file or the macOS folder file.
#[must_use]
pub fn is_skipped_file(path: &Path) -> bool {
    let Some(file_name) = path.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    file_name == ".DS_Store"
        || Path::new(file_name).extension().is_some_and(|extension| {
            SKIPPED_FILE_EXTENSIONS
                .iter()
                .any(|skipped_extension| extension.eq_ignore_ascii_case(skipped_extension))
        })
}
