//! Full runner passes against the mock `tart` and `vncdo` tools.

use crate::fixture::{TempTestDir, run_iterm2_script, setup_mock_harness};
use std::fs;

#[test]
fn mock_tart_and_vncdo_execute_batch_and_stop_vm_cleanly() {
    let temp_dir = TempTestDir::create("mock-ok");
    let (bin_directory, stub_program, calls_file, stop_flag, home_directory) =
        setup_mock_harness(&temp_dir);
    let shared_ptr = temp_dir.path.join("shared.ptr");
    let output = run_iterm2_script(
        &["capability_probe", "batch"],
        &temp_dir.path,
        &[
            ("PATH", bin_directory.to_str().expect("utf8")),
            ("HOME", home_directory.to_str().expect("utf8")),
            ("RIG_ITERM2_STRICT_PATH", "1"),
            (
                "RIG_ITERM2_PROGRAM_BIN",
                stub_program.to_str().expect("utf8"),
            ),
            ("MOCK_TART_CALLS_FILE", calls_file.to_str().expect("utf8")),
            ("MOCK_TART_STOP_FLAG", stop_flag.to_str().expect("utf8")),
            ("MOCK_TART_SHARED_PTR", shared_ptr.to_str().expect("utf8")),
        ],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout_text = String::from_utf8(output.stdout).expect("utf8");
    assert!(
        stdout_text.contains("\"layer\": 6") && stdout_text.contains("\"scenario\": \"batch\"")
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("\u{2705}"));
    let calls = fs::read_to_string(&calls_file).expect("calls");
    assert!(calls.contains("_iterm_prefs_updater.py"));
    assert!(calls.contains("rm -f /tmp/tuikit_iterm2_plist_backup.plist"));
    assert!(calls.contains("TART\tstop\ttuikit-macos"));
}

#[test]
fn failed_step_captures_failure_screenshot_and_stops_vm() {
    let temp_dir = TempTestDir::create("mock-fail");
    let (bin_directory, stub_program, calls_file, stop_flag, home_directory) =
        setup_mock_harness(&temp_dir);
    let shared_ptr = temp_dir.path.join("shared.ptr");
    let log_dir = temp_dir.path.join("artifacts");
    let output = run_iterm2_script(
        &["capability_probe", "batch", "--timeout-ms", "400"],
        &temp_dir.path,
        &[
            ("PATH", bin_directory.to_str().expect("utf8")),
            ("HOME", home_directory.to_str().expect("utf8")),
            ("RIG_ITERM2_STRICT_PATH", "1"),
            (
                "RIG_ITERM2_PROGRAM_BIN",
                stub_program.to_str().expect("utf8"),
            ),
            ("RIG_ITERM2_LOG_DIR", log_dir.to_str().expect("utf8")),
            ("MOCK_TART_SKIP_PROBE", "1"),
            ("MOCK_TART_CALLS_FILE", calls_file.to_str().expect("utf8")),
            ("MOCK_TART_STOP_FLAG", stop_flag.to_str().expect("utf8")),
            ("MOCK_TART_SHARED_PTR", shared_ptr.to_str().expect("utf8")),
        ],
    );
    assert!(!output.status.success() && output.stdout.is_empty());
    assert!(log_dir.join("failure-screenshot.png").is_file());
    let calls = fs::read_to_string(&calls_file).expect("calls");
    assert!(calls.contains("rm -f /tmp/tuikit_iterm2_plist_backup.plist"));
    assert!(calls.contains("TART\tstop\ttuikit-macos"));
}
