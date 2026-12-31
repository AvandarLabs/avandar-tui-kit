//! Full runner passes against the mock `orca` CLI.

use crate::fixture::{
    MockOrcaFixture, assert_jsonl_stdout_records, assert_orca_call_sequence, assert_run_succeeded,
    find_host_tool,
};
use crate::repository_root;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

#[test]
fn default_batch_probe_emits_jsonl_stdout_with_clean_scratch_directory() {
    let fixture = MockOrcaFixture::create("mock-default");
    let output = fixture.run(&["capability_probe"], &[]);
    assert_run_succeeded(&output);
    assert_orca_call_sequence(&fixture.read_calls(), "20000");
    assert_jsonl_stdout_records(&output.stdout);
    assert!(String::from_utf8_lossy(&output.stderr).contains("✅"));
    assert_eq!(fixture.scratch_entry_count(), 0);
}

#[test]
fn mock_orca_quotes_special_osc52_tokens_without_duplicating_batch() {
    let fixture = MockOrcaFixture::create("mock-osc52");
    let output = fixture.run(
        &[
            "capability_probe",
            "--batch",
            "--osc52",
            "tok 'single' $UNEXPANDED & more",
        ],
        &[("UNEXPANDED", "WRONG_IF_EXPANDED")],
    );
    assert_run_succeeded(&output);
    let stdout_text = String::from_utf8(output.stdout).expect("stdout must be UTF-8");
    assert!(stdout_text.contains("{\"kind\":\"section\",\"section\":\"osc52\",\"emitted\":true"));
    let calls_text = fixture.read_calls();
    assert_eq!(
        calls_text
            .lines()
            .next()
            .unwrap_or_default()
            .matches("--batch")
            .count(),
        1
    );
    assert!(!calls_text.contains("WRONG_IF_EXPANDED"));
}

#[test]
fn mock_orca_supports_interactive_mode_custom_timeout_and_relative_target_dir() {
    let fixture = MockOrcaFixture::create("mock-interactive");
    symlink(
        repository_root().join("target"),
        fixture.temp_dir.path.join("rel-target"),
    )
    .expect("target symlink must work");
    let output = fixture.run(
        &[
            "capability_probe",
            "--interactive",
            "--timeout-ms",
            "45000",
            "--push-kitty",
        ],
        &[
            ("CARGO_TARGET_DIR", "rel-target"),
            ("MOCK_ORCA_STUB_INTERACTIVE", "1"),
        ],
    );
    assert_run_succeeded(&output);
    let calls_text = fixture.read_calls();
    assert_orca_call_sequence(&calls_text, "45000");
    let create_line = calls_text.lines().next().unwrap_or_default();
    assert!(!create_line.contains("--batch") && create_line.contains("--push-kitty"));
    assert!(!create_line.contains("'rel-target/"));
}

#[test]
fn mouse_lab_builds_from_its_lab_file_and_runs_its_default_scenario() {
    let fixture = MockOrcaFixture::create("mouse-lab");
    let node_path = fixture.temp_dir.path.join("bin/node");
    fs::write(
        &node_path,
        r#"#!/usr/bin/env bash
set -euo pipefail
if [ "${2-}" != "run" ]; then exec "$MOCK_REAL_NODE" "$@"; fi
{ printf 'NODE'; for item in "$@"; do printf '\t%s' "$item"; done; printf '\n'; } >> "$MOCK_ORCA_CALLS_FILE"
printf '{"kind":"report","outcome":{"kind":"Copy","text":"file.rs:12"}}\n'
"#,
    )
    .expect("node stub writable");
    let mut permissions = fs::metadata(&node_path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&node_path, permissions).expect("node executable");
    let real_node = find_host_tool("node");
    let output = fixture.run(
        &["mouse_lab", "--", "--query-modes"],
        &[("MOCK_REAL_NODE", real_node.to_str().expect("UTF-8"))],
    );
    assert_run_succeeded(&output);
    let calls = fixture.read_calls();
    assert!(
        calls.contains("run_lab.mjs\trun\tmouse_lab\t\tnone\t20000\t"),
        "{calls}"
    );
    assert!(calls.contains("debug/examples/mouse_lab\t--query-modes\n"));
    assert!(String::from_utf8_lossy(&output.stdout).contains("file.rs:12"));
}

#[test]
fn mouse_lab_interactive_preserves_native_records_without_batch() {
    let fixture = MockOrcaFixture::create("mouse-interactive");
    let output = fixture.run(
        &["mouse_lab", "--interactive", "--", "--query-modes"],
        &[("MOCK_ORCA_STUB_INTERACTIVE", "1")],
    );
    assert_run_succeeded(&output);
    assert!(!fixture.read_calls().contains("--batch"));
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"kind\":\"ready\""));
    assert_eq!(fixture.scratch_entry_count(), 0);
}

#[test]
fn failed_probe_preserves_log_directory_and_closes_terminal() {
    let fixture = MockOrcaFixture::create("failed-probe");
    let output = fixture.run(&["capability_probe"], &[("MOCK_ORCA_SKIP_EXEC", "1")]);
    assert!(!output.status.success() && output.stdout.is_empty());
    let stderr_text = String::from_utf8(output.stderr).expect("stderr must be UTF-8");
    assert!(stderr_text.contains("❌") && stderr_text.contains("\n  ⚠️ "));
    assert_eq!(fixture.scratch_entry_count(), 1);
    assert!(
        fixture
            .read_calls()
            .contains("CALL\tterminal\tclose\t--terminal\tterm_mock_123\t--tab\t--json")
    );
}
