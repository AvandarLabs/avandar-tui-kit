use std::error::Error;
use std::ffi::OsString;

use super::*;
use crate::environment::{HostSystem, TerminalEnvironment};

mod stub_tools;
#[cfg(unix)]
mod unix_tools;

/// Longer than any tool here needs, on any machine.
const PATIENT: Duration = Duration::from_secs(60);

const PLAIN: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::Plain);
const PASSTHROUGH: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::TmuxPassthrough);
const BOTH: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::PlainAndPassthrough);

/// Far more than a pipe holds, so that a tool has to read it.
fn create_long_text() -> String {
    "é 界 🦀\n".repeat(50_000)
}

/// An environment on `host` with these variables set.
fn create_environment(host: HostSystem, variables: &[&str]) -> TerminalEnvironment {
    let mut environment = TerminalEnvironment::from_lookup(|name| {
        let value = if name == "TERM" {
            "xterm-256color"
        } else {
            "set"
        };
        let is_set = name == "TERM" || variables.contains(&name);
        is_set.then(|| OsString::from(value))
    });
    environment.host = host;
    environment
}

fn choose(
    host: HostSystem,
    variables: &[&str],
    tmux: Option<TmuxClipboard>,
    preference: ClipboardPreference,
) -> Vec<ClipboardRoute> {
    choose_clipboard_routes(&create_environment(host, variables), tmux, preference).unwrap()
}

const HOSTS: [HostSystem; 5] = [
    HostSystem::MacOs,
    HostSystem::Linux,
    HostSystem::Wsl,
    HostSystem::Windows,
    HostSystem::OtherUnix,
];
const PREFERENCES: [ClipboardPreference; 2] = [
    ClipboardPreference::LocalTool,
    ClipboardPreference::TmuxRoute,
];

/// The tools of each host with both display servers.
fn list_tools(host: HostSystem) -> Vec<ClipboardRoute> {
    let linux_tools = [
        ClipboardRoute::WlCopy,
        ClipboardRoute::Xclip,
        ClipboardRoute::Xsel,
    ];
    match host {
        HostSystem::MacOs => vec![ClipboardRoute::Pbcopy],
        HostSystem::Windows => vec![ClipboardRoute::ClipExe],
        HostSystem::Wsl => [&[ClipboardRoute::ClipExe], linux_tools.as_slice()].concat(),
        HostSystem::Linux | HostSystem::OtherUnix => linux_tools.to_vec(),
    }
}

#[test]
fn a_local_session_tries_its_own_tools_and_then_the_terminal() {
    let displays = ["WAYLAND_DISPLAY", "DISPLAY"];
    for host in HOSTS {
        for preference in PREFERENCES {
            let mut expected_routes = list_tools(host);
            expected_routes.push(PLAIN);
            let routes = choose(host, &displays, None, preference);
            assert_eq!(routes, expected_routes, "{host:?} {preference:?}");
        }
    }
}

#[test]
fn a_linux_tool_needs_its_display_server() {
    let cases: [(&[&str], &[ClipboardRoute]); 3] = [
        (&[], &[PLAIN]),
        (&["WAYLAND_DISPLAY"], &[ClipboardRoute::WlCopy, PLAIN]),
        (
            &["DISPLAY"],
            &[ClipboardRoute::Xclip, ClipboardRoute::Xsel, PLAIN],
        ),
    ];
    for (variables, expected_routes) in cases {
        let preference = ClipboardPreference::LocalTool;
        let routes = choose(HostSystem::Linux, variables, None, preference);
        assert_eq!(routes, expected_routes, "{variables:?}");
    }
}

#[test]
fn inside_tmux_the_preference_decides_about_the_tools() {
    let variables = ["TMUX", "WAYLAND_DISPLAY", "DISPLAY"];
    for host in HOSTS {
        let mut expected_routes = list_tools(host);
        expected_routes.push(BOTH);
        let routes = choose(host, &variables, None, ClipboardPreference::LocalTool);
        assert_eq!(routes, expected_routes, "{host:?}");
        let routes = choose(host, &variables, None, ClipboardPreference::TmuxRoute);
        assert_eq!(routes, [BOTH], "{host:?}");
    }
}

#[test]
fn over_ssh_only_the_terminal_is_asked() {
    for host in HOSTS {
        for preference in PREFERENCES {
            let variables = ["SSH_TTY", "WAYLAND_DISPLAY", "DISPLAY"];
            assert_eq!(choose(host, &variables, None, preference), [PLAIN]);
            let variables = ["SSH_TTY", "TMUX", "DISPLAY"];
            assert_eq!(choose(host, &variables, None, preference), [BOTH]);
        }
    }
}

#[test]
fn the_form_follows_what_tmux_lets_through() {
    let tmux = TmuxClipboard::new();
    let cases = [
        (None, BOTH),
        (Some(tmux.with_set_clipboard_on(true)), PLAIN),
        (Some(tmux.with_passthrough_allowed(true)), PASSTHROUGH),
        (
            Some(
                tmux.with_passthrough_allowed(true)
                    .with_set_clipboard_on(true),
            ),
            BOTH,
        ),
        (Some(tmux.with_control_client(true)), PLAIN),
        (
            Some(
                tmux.with_control_client(true)
                    .with_passthrough_allowed(true),
            ),
            PASSTHROUGH,
        ),
    ];
    for (tmux, route) in cases {
        let variables = ["TMUX", "SSH_TTY"];
        let routes = choose(
            HostSystem::Linux,
            &variables,
            tmux,
            ClipboardPreference::default(),
        );
        assert_eq!(routes, [route], "{tmux:?}");
    }
}

#[test]
fn a_block_by_tmux_leaves_the_tools_and_is_an_error_without_one() {
    let blocked = Some(TmuxClipboard::new());
    let local = create_environment(HostSystem::MacOs, &["TMUX"]);
    let routes = choose_clipboard_routes(&local, blocked, ClipboardPreference::LocalTool);
    assert_eq!(routes.unwrap(), [ClipboardRoute::Pbcopy]);

    let remote = create_environment(HostSystem::MacOs, &["TMUX", "SSH_TTY"]);
    for (environment, preference) in [
        (&local, ClipboardPreference::TmuxRoute),
        (&remote, ClipboardPreference::LocalTool),
    ] {
        let error = choose_clipboard_routes(environment, blocked, preference).unwrap_err();
        let reason = NoRouteReason::BlockedByTmux;
        assert!(matches!(error, ClipboardError::NoRoute { reason: found } if found == reason));
    }
}

#[test]
fn a_dumb_terminal_is_never_asked() {
    let mut environment = create_environment(HostSystem::MacOs, &["TMUX"]);
    environment.term = Some("dumb".to_owned());
    let preference = ClipboardPreference::LocalTool;
    let routes = choose_clipboard_routes(&environment, None, preference).unwrap();
    assert_eq!(routes, [ClipboardRoute::Pbcopy]);

    environment.is_ssh = true;
    let error = choose_clipboard_routes(&environment, None, preference).unwrap_err();
    let reason = NoRouteReason::DumbTerminal;
    assert!(matches!(error, ClipboardError::NoRoute { reason: found } if found == reason));
}

#[test]
fn the_limit_is_exact_and_nothing_is_written_over_it() {
    let settings = ClipboardSettings::default();
    let text = "x".repeat(74_000);
    for route in [PLAIN, PASSTHROUGH, BOTH] {
        let mut output = Vec::new();
        let report = copy_to_clipboard(&text, &[route], &mut output, &settings).unwrap();
        assert_eq!(report.route, route);
        assert_eq!(report.delivery, CopyDelivery::SentUnconfirmed);
        assert!(output.len() > text.len());

        let mut output = Vec::new();
        let longer_text = format!("{text}x");
        let error = copy_to_clipboard(&longer_text, &[route], &mut output, &settings);
        assert_eq!(
            error.unwrap_err().to_string(),
            "Could not set the clipboard: OSC 52 takes 74000 bytes and the text has 74001"
        );
        assert_eq!(output, b"");
    }
}

#[test]
fn a_terminal_that_cannot_be_written_is_a_failure_with_its_cause() {
    let mut full_output: &mut [u8] = &mut [];
    let settings = ClipboardSettings::default();
    let error = copy_to_clipboard("text", &[PLAIN], &mut full_output, &settings).unwrap_err();
    assert!(error.source().is_some());
    assert_eq!(
        error.to_string(),
        "Could not set the clipboard: OSC 52 failed"
    );
}

#[test]
fn no_route_at_all_is_an_error_without_failures() {
    let settings = ClipboardSettings::default();
    let error = copy_to_clipboard("text", &[], &mut Vec::new(), &settings).unwrap_err();
    assert!(matches!(&error, ClipboardError::AllRoutesFailed { failures } if failures.is_empty()));
    assert_eq!(error.to_string(), "There is no way to set the clipboard");
}

#[test]
fn each_reason_reads_as_a_sentence() {
    let cases = [
        (
            NoRouteReason::DumbTerminal,
            "This terminal cannot set the clipboard",
        ),
        (
            NoRouteReason::BlockedByTmux,
            "tmux does not let an app set the clipboard",
        ),
    ];
    for (reason, text) in cases {
        assert_eq!(ClipboardError::NoRoute { reason }.to_string(), text);
    }
}

#[test]
fn an_answer_of_tmux_is_read_line_by_line() {
    let tmux = TmuxClipboard::new();
    let cases = [
        ("off|external\n", Some(tmux)),
        ("off|external\n0\n0\n", Some(tmux)),
        ("off|external\n0\n1\n", Some(tmux.with_control_client(true))),
        ("on|off\n", Some(tmux.with_passthrough_allowed(true))),
        (
            "all|on\n0\n",
            Some(
                tmux.with_passthrough_allowed(true)
                    .with_set_clipboard_on(true),
            ),
        ),
        // tmux 3.3 and 3.3a print the option as a flag.
        ("1|external\n0\n", Some(tmux.with_passthrough_allowed(true))),
        (
            "1|on\n",
            Some(
                tmux.with_passthrough_allowed(true)
                    .with_set_clipboard_on(true),
            ),
        ),
        ("0|external\n", Some(tmux)),
        // A tmux that does not know the option.
        ("|on\n", None),
        ("", None),
        ("no server running", None),
    ];
    for (answer, expected) in cases {
        assert_eq!(tmux::parse_answer(answer), expected, "{answer:?}");
    }
}

#[test]
fn windows_text_is_utf_16_with_the_low_byte_first_after_its_mark() {
    assert_eq!(
        tools::encode_utf16("aé🦀"),
        [0xff, 0xfe, 0x61, 0, 0xe9, 0, 0x3e, 0xd8, 0x80, 0xdd]
    );
    assert_eq!(tools::encode_utf8("aé"), [0x61, 0xc3, 0xa9]);
}
