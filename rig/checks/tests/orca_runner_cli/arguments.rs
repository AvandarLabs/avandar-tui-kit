//! Help output and the invocations the runner rejects before any work.

use crate::fixture::{TempTestDir, create_hermetic_shell_bin, run_orca_script};
use std::fs;

#[test]
fn help_flags_print_usage_to_stdout_without_side_effects_outside_repo() {
    let outside_dir = TempTestDir::create("help");
    let hermetic_bin = outside_dir.path.join("hermetic-bin");
    create_hermetic_shell_bin(&hermetic_bin);
    let working_dir = outside_dir.path.join("empty-cwd");
    fs::create_dir_all(&working_dir).expect("empty cwd should be creatable");
    let hermetic_path = hermetic_bin.to_str().expect("UTF-8");
    for help_flag in ["--help", "-h"] {
        let output = run_orca_script(
            &[help_flag],
            &working_dir,
            &[("PATH", hermetic_path), ("HOME", "/nonexistent")],
        );
        assert!(output.status.success() && output.stderr.is_empty());
        let stdout_text = String::from_utf8(output.stdout).expect("help must be UTF-8");
        for token in [
            "Usage:",
            "<program>",
            "--batch",
            "--interactive",
            "capability_probe",
            "mouse_lab",
            "--query-modes",
        ] {
            assert!(stdout_text.contains(token), "missing {token}");
        }
        assert!(!stdout_text.contains("\x1b["));
    }
    assert_eq!(fs::read_dir(&working_dir).expect("readable").count(), 0);
}

#[test]
fn invalid_invocations_fail_with_recovery_hint_on_stderr_and_empty_stdout() {
    let temp_dir = TempTestDir::create("invalid");
    let invalid_cases: &[&[&str]] = &[
        &[],
        &["--unknown-flag"],
        &["bad/name"],
        &["capability_probe", "--log", "/tmp/manual.jsonl"],
        &["capability_probe", "--timeout-ms", "not-a-number"],
        &["capability_probe", "--batch", "--interactive"],
        &["mouse_lab", "--batch"],
        &["--tmux", "full", "mouse_lab"],
    ];
    for case_arguments in invalid_cases {
        let output = run_orca_script(
            case_arguments,
            &temp_dir.path,
            &[("NO_COLOR", "1"), ("TERM", "dumb")],
        );
        assert_eq!(output.status.code(), Some(2), "args: {case_arguments:?}");
        assert!(output.stdout.is_empty(), "args: {case_arguments:?}");
        let stderr_text = String::from_utf8(output.stderr).expect("stderr must be UTF-8");
        assert!(stderr_text.contains("❌") && stderr_text.contains("\n  ⚠️ "));
        assert!(!stderr_text.contains("\x1b["));
    }
}

#[test]
fn missing_orca_binary_fails_cleanly_with_recovery_hint() {
    let temp_dir = TempTestDir::create("no-orca");
    let hermetic_bin = temp_dir.path.join("hermetic-bin");
    create_hermetic_shell_bin(&hermetic_bin);
    let empty_home = temp_dir.path.join("empty-home");
    fs::create_dir_all(&empty_home).expect("empty home should be creatable");
    let output = run_orca_script(
        &["capability_probe"],
        &temp_dir.path,
        &[
            ("PATH", hermetic_bin.to_str().expect("UTF-8")),
            ("HOME", empty_home.to_str().expect("UTF-8")),
            ("NO_COLOR", "1"),
        ],
    );
    assert!(!output.status.success() && output.stdout.is_empty());
    let stderr_text = String::from_utf8(output.stderr).expect("stderr must be UTF-8");
    assert!(stderr_text.contains("Could not find the 'orca' CLI"));
    assert!(stderr_text.contains("❌") && stderr_text.contains("\n  ⚠️ "));
}
