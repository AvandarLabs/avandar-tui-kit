//! What only a Unix tool does, and tmux, which only runs there.

use std::process::Command;
use std::{env, fs, process};

use super::*;
use tools::{Encoding, Tool};

fn create_shell_command(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]);
    command
}

#[test]
fn a_tool_that_a_signal_ends_has_no_exit_code() {
    let find_tool = |_| {
        Some(Tool::new(
            create_shell_command("kill -9 $$"),
            Encoding::Utf8,
        ))
    };
    let routes = [ClipboardRoute::WlCopy];
    let settings = ClipboardSettings {
        command_timeout: PATIENT,
        ..ClipboardSettings::default()
    };
    let result = copy_with_tools("text", &routes, &mut Vec::new(), &settings, find_tool);
    assert_eq!(
        result.unwrap_err().to_string(),
        "Could not set the clipboard: wl-copy was ended by a signal"
    );
}

#[test]
fn a_process_that_a_tool_leaves_behind_holds_nobody() {
    // As xclip does: it reads the text, and a copy of it stays with the output
    // streams it was given. This one stays until the file is gone.
    let path = env::temp_dir().join(format!("avandar-tui-term-{}", process::id()));
    fs::write(&path, "").unwrap();
    let find_tool = |_| {
        let script = "cat > /dev/null; while [ -e \"$MARKER\" ]; do sleep 0.05; done < /dev/null &";
        let mut command = create_shell_command(script);
        command.env("MARKER", &path);
        Some(Tool::new(command, Encoding::Utf8))
    };
    let settings = ClipboardSettings {
        command_timeout: PATIENT,
        ..ClipboardSettings::default()
    };
    let routes = [ClipboardRoute::Xclip];
    let text = create_long_text();
    let result = copy_with_tools(&text, &routes, &mut Vec::new(), &settings, find_tool);
    fs::remove_file(&path).unwrap();
    assert_eq!(result.unwrap().delivery, CopyDelivery::Confirmed);
}

#[test]
fn a_tmux_that_fails_or_stays_silent_is_no_answer() {
    let full_answer = TmuxClipboard::new()
        .with_passthrough_allowed(true)
        .with_control_client(true);
    let cases = [
        ("printf 'on|off\\n1\\n'", PATIENT, Some(full_answer)),
        ("printf 'on|off\\n1\\n'; exit 1", PATIENT, None),
        ("exec sleep 300", Duration::from_millis(50), None),
    ];
    for (script, timeout, expected) in cases {
        let answer = tmux::probe_with(create_shell_command(script), timeout);
        assert_eq!(answer, expected, "{script}");
    }
    let missing_command = Command::new("/nonexistent/tmux");
    assert_eq!(tmux::probe_with(missing_command, PATIENT), None);
}
