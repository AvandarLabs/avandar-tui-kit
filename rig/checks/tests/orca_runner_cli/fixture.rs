//! A temporary directory and a mock `orca` CLI that records every call.

use crate::{repository_root, runner_script_path};
use std::env;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

// Cargo releases its lock before the runner checks and spawns the example.
// Own that shared binary through the entire subprocess, including spawn.
static RUNNER_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

const MOCK_ORCA_SCRIPT: &str = r#"#!/usr/bin/env bash
set -euo pipefail
if [ -n "${MOCK_ORCA_CALLS_FILE:-}" ]; then
  { printf 'CALL'; for item in "$@"; do printf '\t%s' "$item"; done; printf '\n'; } >> "$MOCK_ORCA_CALLS_FILE"
fi
stub_probe() {
  local log_out=""
  while [ "$#" -gt 0 ]; do
    case "$1" in --log) log_out="$2"; shift 2 ;; --batch) return 99 ;; *) shift ;; esac
  done
  printf '{"kind":"summary","mode":"interactive"}\n{"kind":"ready"}\n' > "$log_out" && : > "${log_out}.ready"
}
case "${1:-}:${2:-}" in
  terminal:create)
    shift 2; command_text=""
    while [ "$#" -gt 0 ]; do case "$1" in --command) command_text="${2:-}"; shift 2 ;; *) shift ;; esac; done
    if [ "${MOCK_ORCA_STUB_INTERACTIVE:-0}" = "1" ] && [ -n "$command_text" ]; then
      # Assign the run directory first: the program words name its files through it.
      eval "${command_text%%;echo \$\$ *}"
      program_text="${command_text#*/started*; }"
      ( eval "stub_probe ${program_text#*\'*\'}" </dev/null >/dev/null 2>&1 ) || true
    elif [ "${MOCK_ORCA_SKIP_EXEC:-0}" != "1" ] && [ -n "$command_text" ]; then
      ( /bin/sh -c "$command_text" </dev/null >/dev/null 2>&1 ) || true
    fi
    printf '{"id":"req-create","ok":true,"result":{"terminal":{"handle":"term_mock_123","surface":"tab"}}}\n' ;;
  terminal:wait)
    printf '{"id":"req-wait","ok":true,"result":{"wait":{"handle":"term_mock_123","condition":"exit","satisfied":true,"status":"exited","exitCode":0}}}\n' ;;
  terminal:close)
    printf '{"id":"req-close","ok":true,"result":{"closed":true}}\n' ;;
  *) exit 1 ;;
esac
"#;

/// A uniquely named temporary directory, removed when dropped.
pub struct TempTestDir {
    /// The directory's absolute path.
    pub path: PathBuf,
}

impl TempTestDir {
    /// Creates a fresh directory whose name includes `label` and the process id.
    pub fn create(label: &str) -> Self {
        let unique_id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir_name = format!(
            "tuikit-orca-test-{label}-{}-{unique_id}",
            std::process::id()
        );
        let path = env::temp_dir().join(dir_name);
        fs::create_dir_all(&path).expect("temp test dir must be creatable");
        Self { path }
    }
}

impl Drop for TempTestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A temporary directory whose `PATH` puts a mock `orca` CLI first and whose
/// `TMPDIR` is a scratch directory the runner must leave empty.
pub struct MockOrcaFixture {
    /// The directory holding the mock binary, the call log and the scratch root.
    pub temp_dir: TempTestDir,
    combined_path: String,
    calls_file: PathBuf,
    scratch_root: PathBuf,
}

impl MockOrcaFixture {
    /// Creates the fixture, its executable mock `orca`, and an empty scratch root.
    pub fn create(label: &str) -> Self {
        let temp_dir = TempTestDir::create(label);
        let bin_directory = temp_dir.path.join("bin");
        fs::create_dir_all(&bin_directory).expect("mock bin dir must be creatable");
        let binary_path = bin_directory.join("orca");
        fs::write(&binary_path, MOCK_ORCA_SCRIPT).expect("mock script should be writable");
        let mut permissions = fs::metadata(&binary_path).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&binary_path, permissions).expect("mock script must be executable");
        let inherited_path = env::var("PATH").unwrap_or_default();
        let combined_path = format!("{}:{inherited_path}", bin_directory.display());
        let calls_file = temp_dir.path.join("orca_calls.tsv");
        let scratch_root = temp_dir.path.join("scratch");
        fs::create_dir_all(&scratch_root).expect("scratch dir must be creatable");
        Self {
            temp_dir,
            combined_path,
            calls_file,
            scratch_root,
        }
    }

    /// Runs the Orca runner with `arguments` against the mock, plus `extra_env`.
    pub fn run(&self, arguments: &[&str], extra_env: &[(&str, &str)]) -> Output {
        let mut env_pairs = vec![
            ("PATH", self.combined_path.as_str()),
            ("TMPDIR", self.scratch_root.to_str().expect("UTF-8")),
            (
                "MOCK_ORCA_CALLS_FILE",
                self.calls_file.to_str().expect("UTF-8"),
            ),
        ];
        env_pairs.extend_from_slice(extra_env);
        run_orca_script(arguments, &self.temp_dir.path, &env_pairs)
    }

    /// Every call the mock `orca` received, one tab-separated line each.
    pub fn read_calls(&self) -> String {
        fs::read_to_string(&self.calls_file).expect("orca calls file must exist")
    }

    /// How many entries the runner left in the scratch root.
    pub fn scratch_entry_count(&self) -> usize {
        fs::read_dir(&self.scratch_root)
            .expect("scratch dir readable")
            .count()
    }
}

/// Returns where the host has `tool_name`.
pub fn find_host_tool(tool_name: &str) -> PathBuf {
    let mut search_dirs: Vec<PathBuf> =
        env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
    search_dirs.extend([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    search_dirs
        .iter()
        .map(|directory| directory.join(tool_name))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| panic!("required host tool {tool_name} not found"))
}

/// Fills `bin_directory` with symlinks to only the named `tools`, for a `PATH`
/// that hides `orca` and everything else.
pub fn create_hermetic_bin(bin_directory: &Path, tools: &[&str]) {
    fs::create_dir_all(bin_directory).expect("hermetic bin dir must be creatable");
    for tool_name in tools {
        symlink(find_host_tool(tool_name), bin_directory.join(tool_name))
            .expect("symlink must succeed");
    }
}

/// Runs `rig/orca/run.sh` with `arguments` in `working_directory`, holding the
/// runner lock and clearing inherited Orca variables, and returns its output.
pub fn run_orca_script(
    arguments: &[&str],
    working_directory: &Path,
    environment_overrides: &[(&str, &str)],
) -> Output {
    let _runner_guard = RUNNER_LOCK
        .lock()
        .expect("runner lock must not be poisoned");
    let mut command = Command::new(runner_script_path());
    command
        .args(arguments)
        .current_dir(working_directory)
        .env_remove("ORCA_CLI_COMMAND")
        .env_remove("ORCA_DEV_REPO_ROOT")
        .env_remove("ORCA_SESSION_ID");
    for &(variable_name, variable_value) in environment_overrides {
        command.env(variable_name, variable_value);
    }
    command
        .output()
        .expect("rig/orca/run.sh must be executable")
}

/// Asserts the runner exited successfully, printing its stderr if not.
pub fn assert_run_succeeded(output: &Output) {
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Asserts the mock saw exactly create, wait and close, with the expected
/// worktree, program and `expected_timeout_ms`.
pub fn assert_orca_call_sequence(calls_text: &str, expected_timeout_ms: &str) {
    let call_lines: Vec<&str> = calls_text.lines().collect();
    assert_eq!(
        call_lines.len(),
        3,
        "expected create, wait, close: {calls_text}"
    );
    let expected_worktree = format!("path:{}", repository_root().display());
    let create_fields: Vec<&str> = call_lines[0].split('\t').collect();
    assert!(!create_fields.contains(&"--focus") && create_fields.contains(&"--json"));
    assert!(create_fields.contains(&expected_worktree.as_str()));
    assert!(create_fields.contains(&"probe:capability_probe"));
    let expected_wait = format!(
        "CALL\tterminal\twait\t--terminal\tterm_mock_123\t--for\texit\t--timeout-ms\t{expected_timeout_ms}\t--json"
    );
    assert_eq!(call_lines[1], expected_wait);
    assert_eq!(
        call_lines[2],
        "CALL\tterminal\tclose\t--terminal\tterm_mock_123\t--tab\t--json"
    );
}

/// Asserts stdout holds only probe section and summary records, including the
/// identity section and a summary.
pub fn assert_jsonl_stdout_records(stdout_bytes: &[u8]) {
    let stdout_text = String::from_utf8(stdout_bytes.to_vec()).expect("stdout must be UTF-8");
    let stdout_lines: Vec<&str> = stdout_text.lines().collect();
    assert_ne!(stdout_lines, Vec::<&str>::new());
    for line in &stdout_lines {
        let is_valid =
            line.starts_with("{\"kind\":\"section\"") || line.starts_with("{\"kind\":\"summary\"");
        assert!(
            is_valid && line.ends_with('}'),
            "unexpected stdout line: {line}"
        );
    }
    assert!(
        stdout_lines
            .iter()
            .any(|line| line.contains("\"section\":\"identity\""))
    );
    assert!(
        stdout_lines
            .iter()
            .any(|line| line.starts_with("{\"kind\":\"summary\""))
    );
}
