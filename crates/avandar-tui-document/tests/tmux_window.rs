//! tmux hands an editor its arguments unchanged, and starts it in the directory
//! of the app. In a private tmux server.
#![cfg(unix)]

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use avandar_tui_document::{CommandLine, EditorCommand};

/// Writes its directory and its arguments, one per line, and then says so.
const EDITOR: &str = "#!/bin/sh\n\
    here=$(dirname \"$0\")\n\
    { pwd -P; printf '%s\\n' \"$@\"; } > \"$here/arguments\"\n\
    mv \"$here/arguments\" \"$here/arguments.done\"\n";

/// A tmux server of this test alone, stopped at its end.
struct TmuxServer {
    directory: PathBuf,
}

impl TmuxServer {
    fn start() -> Self {
        let directory = env::temp_dir().join(format!("tmux-window-{}", process::id()));
        fs::create_dir_all(&directory).unwrap();
        let directory = directory.canonicalize().unwrap();
        let server = Self { directory };
        let new_session = ["-f", "/dev/null", "new-session", "-d", "cat"].map(OsString::from);
        let output = server.run_in(&server.directory, new_session);
        assert!(output.status.success(), "{output:?}");
        server
    }

    /// Runs tmux as an app whose own directory is `directory`.
    fn run_in(&self, directory: &Path, arguments: impl IntoIterator<Item = OsString>) -> Output {
        create_tmux_command()
            .current_dir(directory)
            .arg("-S")
            .arg(self.directory.join("socket"))
            .args(arguments)
            .output()
            .unwrap()
    }
}

impl Drop for TmuxServer {
    fn drop(&mut self) {
        self.run_in(&self.directory, [OsString::from("kill-server")]);
        let _ = fs::remove_dir_all(&self.directory);
    }
}

/// tmux with only `PATH` from the environment of this test: the server keeps
/// what it is started with, and hands it to every window.
fn create_tmux_command() -> Command {
    let mut command = Command::new("tmux");
    command
        .env_clear()
        .envs(env::var_os("PATH").map(|path| ("PATH", path)));
    command
}

fn has_tmux() -> bool {
    create_tmux_command().arg("-V").output().is_ok()
}

/// Reads the file at `path` once the editor has written it.
fn wait_for_file(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(text) = fs::read_to_string(path) {
            return text;
        }
        assert!(Instant::now() < deadline, "the editor did not run");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn an_editor_in_a_tmux_window_gets_its_arguments_unchanged() {
    if !has_tmux() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let server = TmuxServer::start();
    let program = server.directory.join("editor");
    fs::write(&program, EDITOR).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let editor = EditorCommand::new(program).with_argument("a fixed;");
    // Neither the directory of the session nor that of a file.
    let app_directory = server.directory.join("app");
    fs::create_dir_all(&app_directory).unwrap();
    for name in [
        "with space/it's.md",
        "pane #{pane_id} #S/#{pane_id}.md",
        "ends;/with;",
        "$(date)/`date`\"x\".md",
        "slash\\/back\\;",
        "%H/%%.md",
    ] {
        let path = server.directory.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let command = CommandLine::from_tmux_window(&editor, &path, Some(12));
        assert_eq!(command.program, "tmux");
        let output = server.run_in(&app_directory, command.arguments);
        assert!(output.status.success(), "{output:?}");
        let done = server.directory.join("arguments.done");
        let expected = [
            app_directory.to_str().unwrap(),
            "a fixed;",
            "+12",
            path.to_str().unwrap(),
        ];
        assert_eq!(wait_for_file(&done).lines().collect::<Vec<_>>(), expected);
        fs::remove_file(done).unwrap();
    }
}
