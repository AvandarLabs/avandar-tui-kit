//! The Orca runner's own Node tests, run as part of the cargo suite.

use crate::repository_root;
use std::process::Command;

#[test]
fn node_unit_test_suite_passes() {
    let output = Command::new("node")
        .args(["--test", "rig/orca/test/*.test.mjs"])
        .current_dir(repository_root())
        .output()
        .expect("node must execute the Orca runner's tests");
    assert!(
        output.status.success(),
        "Orca runner tests failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
