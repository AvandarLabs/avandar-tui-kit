//! Programs in the place of the system's tools, so that no test touches the
//! clipboard of the machine it runs on. The program is this one, told to run
//! nothing but [`act_as_a_tool`].

use std::io::Read;
use std::process::Command;
use std::{env, thread};

use super::*;
use tools::{Tool, encode_utf8};

const BEHAVIOR_VARIABLE: &str = "AVANDAR_TUI_TERM_STUB_TOOL";

/// What a stub does with the text.
#[derive(Clone, Copy)]
enum Behavior {
    /// Reads all of it, and succeeds if it has this many bytes.
    ReadsAll(usize),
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
    let read_length = || {
        let mut bytes = Vec::new();
        io::stdin()
            .read_to_end(&mut bytes)
            .map_or(0, |_| bytes.len())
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
        length => i32::from(length != read_length().to_string()),
    };
    std::process::exit(exit_code);
}

fn create_stub(behavior: Behavior) -> Tool {
    let mut command = Command::new(env::current_exe().unwrap());
    let behavior = match behavior {
        Behavior::ReadsAll(length) => length.to_string(),
        Behavior::ReadsAllAndFails => "fail".to_owned(),
        Behavior::ReadsNothing => "nothing".to_owned(),
        Behavior::NeverEnds => "stay".to_owned(),
    };
    command
        .args(["--exact", "clipboard::tests::stub_tools::act_as_a_tool"])
        .env(BEHAVIOR_VARIABLE, behavior);
    Tool::new(command, encode_utf8)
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
        Some(Tool::new(command, encode_utf8))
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
