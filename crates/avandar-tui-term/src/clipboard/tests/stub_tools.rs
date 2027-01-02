//! Programs in the place of the system's tools, so that no test touches the
//! clipboard of the machine it runs on. The program is this one, told to run
//! nothing but [`act_as_a_tool`].

use std::io::Read;
use std::process::Command;
use std::{env, thread};

use super::*;
use tools::{Encoding, Tool, find_tool};

const BEHAVIOR_VARIABLE: &str = "AVANDAR_TUI_TERM_STUB_TOOL";

/// What a stub does with the text.
#[derive(Clone, Copy)]
enum Behavior {
    /// Reads all of it, and succeeds if it has this many bytes.
    ReadsAll(usize),
    /// Reads all of it, and succeeds if these are its bytes.
    ReadsExactly(&'static str),
    ReadsAllAndFails,
    /// Reads nothing and ends without an error.
    ReadsNothing,
    /// Reads nothing and stays.
    NeverEnds,
}

/// No test in an ordinary run. In a stub it never returns.
#[test]
fn act_as_a_tool() {
    let Ok(behavior) = env::var(BEHAVIOR_VARIABLE) else {
        return;
    };
    let exit_code = match behavior.as_str() {
        "nothing" => 0,
        "stay" => loop {
            thread::park();
        },
        "fail" => {
            read_length();
            3
        }
        expected => check_input(expected),
    };
    std::process::exit(exit_code);
}

/// The number of bytes on standard input, or none if reading it fails.
fn read_length() -> usize {
    let mut bytes = Vec::new();
    io::stdin()
        .read_to_end(&mut bytes)
        .map_or(0, |_| bytes.len())
}

/// The exit code for `expected`: `=` before the exact input, else its length.
fn check_input(expected: &str) -> i32 {
    let Some(expected) = expected.strip_prefix('=') else {
        return i32::from(expected != read_length().to_string());
    };
    let mut bytes = Vec::new();
    let is_read = io::stdin().read_to_end(&mut bytes).is_ok();
    i32::from(!is_read || bytes != expected.as_bytes())
}

fn create_stub(behavior: Behavior) -> Tool {
    Tool::new(create_stub_command(behavior), Encoding::Utf8)
}

fn create_stub_command(behavior: Behavior) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    let behavior = match behavior {
        Behavior::ReadsAll(length) => length.to_string(),
        Behavior::ReadsExactly(bytes) => format!("={bytes}"),
        Behavior::ReadsAllAndFails => "fail".to_owned(),
        Behavior::ReadsNothing => "nothing".to_owned(),
        Behavior::NeverEnds => "stay".to_owned(),
    };
    command
        .args(["--exact", "clipboard::tests::stub_tools::act_as_a_tool"])
        .env(BEHAVIOR_VARIABLE, behavior);
    command
}

/// The PowerShell tool as it is, with a stub in the place of its program.
fn create_powershell_stub(behavior: Behavior) -> Tool {
    let tool = find_tool(ClipboardRoute::PowerShell).unwrap();
    tool.with_command(create_stub_command(behavior))
}

/// Copies `text` with a stub in the place of `pbcopy`, and OSC 52 after it.
fn copy_with_stub(behavior: Behavior, text: &str, timeout: Duration) -> (ClipboardReport, Vec<u8>) {
    let settings = ClipboardSettings {
        command_timeout: timeout,
        max_osc52_bytes: usize::MAX,
    };
    let mut output = Vec::new();
    let routes = [ClipboardRoute::Pbcopy, PLAIN];
    let find_tool = |_| Some(create_stub(behavior));
    let report = copy_with_tools(text, &routes, &mut output, &settings, find_tool).unwrap();
    (report, output)
}

#[test]
fn a_tool_gets_the_whole_text_and_confirms_it() {
    let text = create_long_text();
    let (report, output) = copy_with_stub(Behavior::ReadsAll(text.len()), &text, PATIENT);
    assert_eq!(report.route, ClipboardRoute::Pbcopy);
    assert_eq!(report.delivery, CopyDelivery::Confirmed);
    assert!(report.failures.is_empty());
    assert_eq!(output, b"", "nothing is written after a confirmed copy");
}

#[test]
fn a_timeout_too_long_to_add_to_the_clock_is_no_limit() {
    let (report, _) = copy_with_stub(Behavior::ReadsAll(4), "text", Duration::MAX);
    assert_eq!(report.delivery, CopyDelivery::Confirmed);
}

#[test]
fn every_failure_goes_on_to_the_next_route_and_is_listed() {
    let cases = [
        (
            Behavior::ReadsAllAndFails,
            PATIENT,
            "pbcopy ended with exit code 3",
        ),
        (Behavior::ReadsNothing, PATIENT, "pbcopy failed"),
        (
            Behavior::NeverEnds,
            Duration::from_millis(50),
            "pbcopy did not end in time",
        ),
    ];
    let text = create_long_text();
    for (behavior, timeout, message) in cases {
        let (report, output) = copy_with_stub(behavior, &text, timeout);
        assert_eq!(report.route, PLAIN, "{message}");
        assert_eq!(report.delivery, CopyDelivery::SentUnconfirmed);
        let messages: Vec<_> = report.failures.iter().map(ToString::to_string).collect();
        assert_eq!(messages, [message]);
        assert_eq!(output, build_osc52(&text, Osc52Form::Plain));
    }
}

#[test]
fn a_tool_that_is_not_there_is_not_installed() {
    let find_tool = |_| {
        let command = Command::new("/nonexistent/avandar-tui-term-tool");
        Some(Tool::new(command, Encoding::Utf8))
    };
    let routes = [ClipboardRoute::Xclip, ClipboardRoute::Xsel];
    let settings = ClipboardSettings::default();
    let result = copy_with_tools("text", &routes, &mut Vec::new(), &settings, find_tool);
    assert_eq!(
        result.unwrap_err().to_string(),
        "Could not set the clipboard: xclip is not installed, xsel is not installed"
    );
}

#[test]
fn nothing_a_report_or_an_error_prints_shows_the_text() {
    let marker = "a secret";
    let text = marker.repeat(20_000);
    let (report, _) = copy_with_stub(Behavior::ReadsNothing, &text, PATIENT);
    let error = ClipboardError::AllRoutesFailed {
        failures: report.failures,
    };
    let report = ClipboardReport {
        route: PLAIN,
        delivery: report.delivery,
        failures: Vec::new(),
    };
    for printed in [
        format!("{report:?}"),
        format!("{error:?}"),
        error.to_string(),
    ] {
        assert!(!printed.contains(marker), "{printed}");
    }
}

fn create_patient_settings(timeout: Duration) -> ClipboardSettings {
    ClipboardSettings {
        command_timeout: timeout,
        max_osc52_bytes: usize::MAX,
    }
}

fn list_messages(failures: &[RouteFailure]) -> Vec<String> {
    failures.iter().map(ToString::to_string).collect()
}

#[test]
fn powershell_is_started_with_a_fixed_command_and_no_module_path() {
    let tool = find_tool(ClipboardRoute::PowerShell).unwrap();
    let command = tool.command();
    assert_eq!(command.get_program(), "powershell.exe");
    let arguments: Vec<_> = command.get_args().collect();
    let script = "$ErrorActionPreference = 'Stop'; try { Set-Clipboard -Value \
        ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadToEnd()))) \
        } catch { exit 1 }";
    assert_eq!(
        arguments,
        ["-NoProfile", "-NonInteractive", "-Command", script]
    );
    // Only the child goes without it.
    let variables: Vec<_> = command.get_envs().collect();
    assert_eq!(variables, [("PSModulePath".as_ref(), None)]);
}

#[test]
fn powershell_gets_the_unchanged_text_as_base64_and_nothing_else() {
    let text = "\u{feff}say \"é 界 🦀\"\r\n'x' $(Get-Date) `n %PATH%\n\n";
    let find_tool = |_| {
        Some(create_powershell_stub(Behavior::ReadsExactly(
            "77u/c2F5ICLDqSDnlYwg8J+mgCINCid4JyAkKEdldC1EYXRlKSBgbiAlUEFUSCUKCg==",
        )))
    };
    let routes = [ClipboardRoute::PowerShell];
    let settings = create_patient_settings(PATIENT);
    let report = copy_with_tools(text, &routes, &mut Vec::new(), &settings, find_tool).unwrap();
    assert_eq!(report.delivery, CopyDelivery::Confirmed);
}

#[test]
fn a_nul_character_fails_powershell_before_anything_is_started_or_written() {
    let find_tool = |_| {
        let tool = find_tool(ClipboardRoute::PowerShell).unwrap();
        // Starting this would say that it is not installed.
        Some(tool.with_command(Command::new("/nonexistent/avandar-tui-term-tool")))
    };
    let routes = [ClipboardRoute::PowerShell, PLAIN];
    let settings = create_patient_settings(PATIENT);
    let mut output = Vec::new();
    let report = copy_with_tools("a\0b", &routes, &mut output, &settings, find_tool).unwrap();
    assert_eq!(report.route, PLAIN);
    assert_eq!(list_messages(&report.failures), ["powershell.exe failed"]);
    assert!(matches!(
        &report.failures[0].kind,
        RouteFailureKind::Failed { source } if source.kind() == io::ErrorKind::InvalidData
    ));
    assert_eq!(output, build_osc52("a\0b", Osc52Form::Plain));
}

#[test]
fn a_powershell_that_fails_falls_through_to_the_terminal() {
    let cases = [
        (
            Behavior::ReadsAllAndFails,
            PATIENT,
            "powershell.exe ended with exit code 3",
        ),
        (Behavior::ReadsNothing, PATIENT, "powershell.exe failed"),
        (
            Behavior::NeverEnds,
            Duration::from_millis(50),
            "powershell.exe did not end in time",
        ),
    ];
    let text = create_long_text();
    for (behavior, timeout, message) in cases {
        let find_tool = |_| Some(create_powershell_stub(behavior));
        let routes = choose(
            HostSystem::Windows,
            &[],
            None,
            ClipboardPreference::LocalTool,
        );
        let settings = create_patient_settings(timeout);
        let report =
            copy_with_tools(&text, &routes, &mut Vec::new(), &settings, find_tool).unwrap();
        assert_eq!(report.route, PLAIN, "{message}");
        assert_eq!(report.delivery, CopyDelivery::SentUnconfirmed);
        assert_eq!(list_messages(&report.failures), [message]);
    }
}

#[test]
fn on_wsl_the_linux_tools_follow_a_powershell_that_is_not_there() {
    let find_tool = |route| match route {
        ClipboardRoute::PowerShell => None,
        ClipboardRoute::WlCopy => Some(create_stub(Behavior::ReadsAllAndFails)),
        _ => Some(create_stub(Behavior::ReadsAll(4))),
    };
    let displays = ["WAYLAND_DISPLAY", "DISPLAY"];
    let preference = ClipboardPreference::LocalTool;
    let routes = choose(HostSystem::Wsl, &displays, None, preference);
    let settings = create_patient_settings(PATIENT);
    let report = copy_with_tools("text", &routes, &mut Vec::new(), &settings, find_tool).unwrap();
    assert_eq!(report.route, ClipboardRoute::Xclip);
    assert_eq!(
        list_messages(&report.failures),
        [
            "powershell.exe is not installed",
            "wl-copy ended with exit code 3"
        ]
    );
}
