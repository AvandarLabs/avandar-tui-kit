//! Checks of the test rig itself, which no crate of the toolkit depends on.
//!
//! The tests run the runner scripts against stand-ins for Docker, Orca, Tart
//! and GitHub, and check the recorded answers and the docs. [`cmd_shim`] is the
//! measurement of how arguments cross a Windows `.cmd` file.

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
