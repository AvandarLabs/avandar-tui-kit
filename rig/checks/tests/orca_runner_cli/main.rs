//! Integration tests for the Layer 5 unfocused Orca runner (`rig/orca/run.sh`).

#[cfg(unix)]
mod arguments;
#[cfg(unix)]
mod fixture;
#[cfg(unix)]
mod mock_runs;
#[cfg(unix)]
mod node_suite;

use std::fs;
use std::path::PathBuf;

use rig_checks::repository_root;

fn runner_script_path() -> PathBuf {
    repository_root().join("rig/orca/run.sh")
}

#[test]
fn runner_script_exists_and_never_requests_focus_or_sleep() {
    let script_contents = fs::read_to_string(runner_script_path())
        .expect("rig/orca/run.sh must be readable from repository root");
    assert!(script_contents.starts_with("#!/usr/bin/env bash"));
    assert!(!script_contents.contains("--focus"));
    assert!(!script_contents.contains("sleep"));
    assert!(!script_contents.contains('\u{2014}'));
}
