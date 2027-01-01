//! Temporary directories and mock `tart` and `vncdo` tools that record every call.

use crate::runner_script_path;
use std::env;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const MOCK_TART_PY: &str = r#"#!/usr/bin/env python3
import json, os, pathlib, re, shlex, socket, sys

calls_path = os.environ.get("MOCK_TART_CALLS_FILE", "")
if calls_path:
    open(calls_path, "a", encoding="utf-8").write("TART\t" + "\t".join(sys.argv[1:]) + "\n")
subcommand = sys.argv[1] if len(sys.argv) > 1 else ""
if subcommand == "list":
    print('[{"Source":"local","Name":"tuikit-macos","State":"stopped"}]')
elif subcommand == "stop":
    if os.environ.get("MOCK_TART_STOP_FLAG"):
        pathlib.Path(os.environ["MOCK_TART_STOP_FLAG"]).write_text("stopped", encoding="utf-8")
elif subcommand == "run":
    shared_dir = next((arg_item.split(":", 1)[1] for arg_item in sys.argv[2:] if arg_item.startswith("--dir=tuikit:")), "")
    pathlib.Path(os.environ["MOCK_TART_SHARED_PTR"]).write_text(shared_dir, encoding="utf-8")
    server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    server.bind(("127.0.0.1", 0))
    server.listen(8)
    print(f"VNC server is running at vnc://:mockpw@127.0.0.1:{server.getsockname()[1]}", flush=True)
    server.settimeout(0.1)
    while not os.path.exists(os.environ["MOCK_TART_STOP_FLAG"]):
        try:
            conn, _ = server.accept()
            conn.sendall(b"RFB 003.008\n")
            conn.close()
        except OSError:
            pass
    server.close()
elif subcommand == "exec":
    shared_dir = pathlib.Path(os.environ["MOCK_TART_SHARED_PTR"]).read_text(encoding="utf-8")
    guest_cmd = sys.argv[-1]
    if "defaults read -g com.apple.swipescrolldirection" in guest_cmd:
        print("1")
    elif "defaults read com.apple.WindowManager EnableStandardClickToShowDesktop" in guest_cmd:
        print("0")
    elif "_iterm_prefs_updater.py" in guest_cmd:
        updater_line = next(line for line in guest_cmd.splitlines() if "_iterm_prefs_updater.py" in line)
        config_path = pathlib.PurePosixPath(shlex.split(updater_line)[2])
        assert (pathlib.Path(shared_dir) / config_path.relative_to("/Volumes/My Shared Files/tuikit")).is_file()
    elif "open -a /Applications/iTerm.app" in guest_cmd and os.environ.get("MOCK_TART_SKIP_PROBE") != "1":
        session_match = re.search(r"/tmp/tuikit_([A-Za-z0-9_]+)\.command", guest_cmd)
        if session_match:
            session_id = session_match.group(1)
            spec_data = json.loads((pathlib.Path(shared_dir) / f"{session_id}.spec.json").read_text(encoding="utf-8"))
            assert "--log" in spec_data["program_args"]
            log_file = pathlib.Path(shared_dir) / f"{session_id}.jsonl"
            log_file.write_text('{"kind":"section","section":"identity","xtversion":"iTerm2 3.7.7"}\n{"kind":"ready"}\n{"kind":"summary","mode":"batch"}\n', encoding="utf-8")
            pathlib.Path(f"{log_file}.ready").write_text("", encoding="utf-8")
            (pathlib.Path(shared_dir) / f"{session_id}.exit.json").write_text('{"exitCode":0,"signal":0,"decrqm":"\\u001b[?1000;2$y\\u001b[?1002;2$y\\u001b[?1003;2$y\\u001b[?1006;2$y\\u001b[?2004;2$y\\u001b[?1004;2$y"}', encoding="utf-8")
    elif "CGWindowListCopyWindowInfo" in guest_cmd:
        print('[{"kCGWindowOwnerName":"iTerm2","kCGWindowLayer":0,"kCGWindowBounds":{"X":93,"Y":168,"Width":725,"Height":543}}]')
    elif "CGEventSourceFlagsState" in guest_cmd:
        print("0x80120")
"#;

const MOCK_VNCDO_SH: &str = r#"#!/usr/bin/env bash
set -euo pipefail
if [ -n "${MOCK_TART_CALLS_FILE:-}" ]; then
  { printf 'VNCDO'; for arg_item in "$@"; do printf '\t%s' "$arg_item"; done; printf '\n'; } >> "$MOCK_TART_CALLS_FILE"
fi
previous_token=""
for arg_item in "$@"; do
  if [ "$previous_token" = "capture" ]; then
    printf '\x89PNG\r\n\x1a\n' > "$arg_item"
  fi
  previous_token="$arg_item"
done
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
        let path = env::temp_dir().join(format!(
            "tuikit-iterm2-test-{label}-{}-{unique_id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("temp dir must be creatable");
        Self { path }
    }
}

impl Drop for TempTestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Writes `contents` to `path` and marks the file executable.
pub fn write_executable(path: &Path, contents: &str) {
    fs::write(path, contents).expect("script should be writable");
    let mut permissions = fs::metadata(path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("chmod +x must succeed");
}

/// Fills `bin_directory` with symlinks to only the named host `tools`, for a
/// `PATH` that hides everything else.
pub fn create_hermetic_bin(bin_directory: &Path, tools: &[&str]) {
    fs::create_dir_all(bin_directory).expect("hermetic bin dir");
    let mut search_directories: Vec<PathBuf> =
        env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
    search_directories.extend([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    for tool_name in tools {
        let tool_path = search_directories
            .iter()
            .map(|directory| directory.join(tool_name))
            .find(|candidate| candidate.is_file())
            .unwrap_or_else(|| panic!("missing required host tool {tool_name}"));
        symlink(tool_path, bin_directory.join(tool_name)).expect("symlink tool");
    }
}

/// Runs `rig/iterm2/run.sh` with `arguments` in `working_directory`, clearing
/// the runner's own overrides first, and returns its captured output.
pub fn run_iterm2_script(
    arguments: &[&str],
    working_directory: &Path,
    environment_overrides: &[(&str, &str)],
) -> Output {
    let mut command = Command::new(runner_script_path());
    command
        .args(arguments)
        .current_dir(working_directory)
        .env_remove("RIG_ITERM2_TART_BIN")
        .env_remove("RIG_ITERM2_VNCDO_BIN")
        .env_remove("RIG_ITERM2_PROGRAM_BIN")
        .env_remove("RIG_ITERM2_LOG_DIR");
    for &(variable_name, variable_value) in environment_overrides {
        command.env(variable_name, variable_value);
    }
    command.output().expect("rig/iterm2/run.sh must execute")
}

/// Builds the mocked `tart`/`vncdo` harness. The returned home directory is
/// empty, so the driver never sees the real VM's disk lock under `HOME`.
pub fn setup_mock_harness(temp_dir: &TempTestDir) -> (PathBuf, PathBuf, PathBuf, PathBuf, PathBuf) {
    let home_directory = temp_dir.path.join("home");
    fs::create_dir_all(&home_directory).expect("isolated home dir");
    let bin_directory = temp_dir.path.join("mock-bin");
    create_hermetic_bin(&bin_directory, &["env", "bash", "uname", "python3"]);
    write_executable(&bin_directory.join("tart"), MOCK_TART_PY);
    write_executable(&bin_directory.join("vncdo"), MOCK_VNCDO_SH);
    let stub_program = temp_dir.path.join("stub_probe");
    write_executable(&stub_program, "#!/bin/sh\nexit 0\n");
    let calls_file = temp_dir.path.join("calls.tsv");
    let stop_flag = temp_dir.path.join("stopped.flag");
    (
        bin_directory,
        stub_program,
        calls_file,
        stop_flag,
        home_directory,
    )
}
