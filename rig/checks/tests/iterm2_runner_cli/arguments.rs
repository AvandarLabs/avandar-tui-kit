//! Help output and the invocations the runner rejects before any work.

use crate::fixture::{TempTestDir, create_hermetic_bin, run_iterm2_script, write_executable};
use std::fs;

#[test]
fn help_flags_print_usage_to_stdout_without_side_effects_outside_repo() {
    let temp_dir = TempTestDir::create("help");
    let hermetic = temp_dir.path.join("bin");
    create_hermetic_bin(&hermetic, &["env", "bash", "uname", "python3"]);
    let empty_cwd = temp_dir.path.join("cwd");
    fs::create_dir_all(&empty_cwd).expect("cwd");
    let path_str = hermetic.to_str().expect("utf8");
    for flag in ["--help", "-h"] {
        let output = run_iterm2_script(
            &[flag],
            &empty_cwd,
            &[("PATH", path_str), ("HOME", "/nonexistent")],
        );
        assert!(output.status.success() && output.stderr.is_empty());
        let stdout_text = String::from_utf8(output.stdout).expect("utf8");
        for required in [
            "Usage:",
            "<program>",
            "Scenarios:",
            "matrix",
            "capability_probe",
            "mouse_lab",
            "x14",
        ] {
            assert!(stdout_text.contains(required), "missing {required}");
        }
        assert!(!stdout_text.contains("\x1b["));
    }
    assert!(fs::read_dir(&empty_cwd).expect("read cwd").next().is_none());
}

#[test]
fn invalid_invocations_exit_two_with_recovery_hint_on_stderr() {
    let temp_dir = TempTestDir::create("invalid");
    let cases: &[&[&str]] = &[
        &[],
        &["--unknown-flag"],
        &["bad/name"],
        &["capability_probe", "unknown_scenario"],
        &["capability_probe", "--tmux", "invalid_mode"],
        &["capability_probe", "--osc52"],
        &["capability_probe", "--osc52", "--", "--extra"],
        &["capability_probe", "--log", "/tmp/manual.jsonl"],
    ];
    for case_arguments in cases {
        let output = run_iterm2_script(
            case_arguments,
            &temp_dir.path,
            &[("NO_COLOR", "1"), ("TERM", "dumb")],
        );
        assert_eq!(output.status.code(), Some(2), "args: {case_arguments:?}");
        assert!(output.stdout.is_empty(), "args: {case_arguments:?}");
        let stderr_text = String::from_utf8(output.stderr).expect("utf8");
        assert!(stderr_text.contains("\u{274c}") && stderr_text.contains("\n  \u{26a0}\u{fe0f} "));
        assert!(!stderr_text.contains("\x1b["));
    }
}

#[test]
fn missing_tart_or_vncdo_fails_with_exit_one_and_recovery_hint() {
    let temp_dir = TempTestDir::create("missing-tools");
    let bin_no_tart = temp_dir.path.join("bin-no-tart");
    create_hermetic_bin(&bin_no_tart, &["env", "bash", "uname", "python3"]);
    let out_no_tart = run_iterm2_script(
        &["capability_probe", "batch"],
        &temp_dir.path,
        &[
            ("PATH", bin_no_tart.to_str().expect("utf8")),
            ("HOME", "/nonexistent"),
            ("RIG_ITERM2_STRICT_PATH", "1"),
            ("NO_COLOR", "1"),
        ],
    );
    assert_eq!(out_no_tart.status.code(), Some(1));
    assert_eq!(out_no_tart.stdout, b"");
    let err_tart = String::from_utf8(out_no_tart.stderr).expect("utf8");
    assert!(err_tart.contains("tart") && err_tart.contains("\n  \u{26a0}\u{fe0f} "));

    write_executable(&bin_no_tart.join("tart"), "#!/bin/sh\nexit 0\n");
    let out_no_vncdo = run_iterm2_script(
        &["capability_probe", "batch"],
        &temp_dir.path,
        &[
            ("PATH", bin_no_tart.to_str().expect("utf8")),
            ("HOME", "/nonexistent"),
            ("RIG_ITERM2_STRICT_PATH", "1"),
            ("NO_COLOR", "1"),
        ],
    );
    assert_eq!(out_no_vncdo.status.code(), Some(1));
    let err_vncdo = String::from_utf8(out_no_vncdo.stderr).expect("utf8");
    assert!(err_vncdo.contains("vncdo") && err_vncdo.contains("\n  \u{26a0}\u{fe0f} "));
}
