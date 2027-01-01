//! The iTerm2 driver's Python unit tests, run as part of the cargo suite.

use crate::repository_root;
use std::process::Command;

#[test]
fn python_driver_unit_test_suite_passes() {
    let output = Command::new("python3")
        .args([
            "-B",
            "-m",
            "unittest",
            "discover",
            "-s",
            "rig/iterm2/tests",
            "-p",
            "test_*.py",
        ])
        .current_dir(repository_root())
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("python3 must execute Layer 6 unit test suite");
    assert!(
        output.status.success(),
        "Layer 6 Python unit tests failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
