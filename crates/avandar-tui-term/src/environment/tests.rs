//! Every variable present, empty and absent.

use super::*;

fn create_environment(variables: &[(&str, &str)]) -> TerminalEnvironment {
    TerminalEnvironment::from_lookup(|name| {
        variables
            .iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    })
}

#[test]
fn nothing_set_says_nothing_and_no_stream_is_a_terminal() {
    let environment = create_environment(&[]);
    assert_eq!(environment.host, HostSystem::from_build());
    assert_eq!(environment.term, None);
    assert_eq!(environment.term_program, None);
    assert_eq!(environment.term_program_version, None);
    assert!(!environment.is_tmux && !environment.is_ssh && !environment.is_color_disabled);
    assert_eq!(environment.displays, DisplayServers::default());
    assert_eq!(environment.streams, TerminalStreams::default());
    assert!(!environment.is_dumb());
}

#[test]
fn texts_are_kept_and_an_empty_one_counts_as_absent() {
    let environment = create_environment(&[
        ("TERM", "xterm-256color"),
        ("TERM_PROGRAM", "sample"),
        ("TERM_PROGRAM_VERSION", "1.2"),
    ]);
    assert_eq!(environment.term.as_deref(), Some("xterm-256color"));
    assert_eq!(environment.term_program.as_deref(), Some("sample"));
    assert_eq!(environment.term_program_version.as_deref(), Some("1.2"));

    let environment = create_environment(&[
        ("TERM", ""),
        ("TERM_PROGRAM", ""),
        ("TERM_PROGRAM_VERSION", ""),
    ]);
    assert_eq!(environment, create_environment(&[]));
}

#[test]
fn each_flag_follows_its_variables_when_they_are_not_empty() {
    type ReadFlag = fn(&TerminalEnvironment) -> bool;
    let cases: [(&str, ReadFlag); 7] = [
        ("TMUX", |environment| environment.is_tmux),
        ("SSH_CONNECTION", |environment| environment.is_ssh),
        ("SSH_CLIENT", |environment| environment.is_ssh),
        ("SSH_TTY", |environment| environment.is_ssh),
        ("NO_COLOR", |environment| environment.is_color_disabled),
        ("WAYLAND_DISPLAY", |environment| {
            environment.displays.has_wayland
        }),
        ("DISPLAY", |environment| environment.displays.has_x11),
    ];
    for (variable, read_flag) in cases {
        assert!(
            read_flag(&create_environment(&[(variable, "0")])),
            "{variable}"
        );
        assert!(
            !read_flag(&create_environment(&[(variable, "")])),
            "{variable}"
        );
    }
}

#[test]
fn only_a_dumb_terminal_is_dumb() {
    assert!(create_environment(&[("TERM", "dumb")]).is_dumb());
    assert!(!create_environment(&[("TERM", "dumber")]).is_dumb());
}

#[test]
fn wsl_is_seen_on_linux_only() {
    let environment = create_environment(&[("WSL_DISTRO_NAME", "Ubuntu")]);
    let expected_host = if cfg!(target_os = "linux") {
        HostSystem::Wsl
    } else {
        HostSystem::from_build()
    };
    assert_eq!(environment.host, expected_host);
}

#[test]
fn no_color_needs_a_value() {
    assert!(!is_color_disabled(None));
    assert!(!is_color_disabled(Some(OsStr::new(""))));
    assert!(is_color_disabled(Some(OsStr::new("0"))));
}

#[test]
fn debug_shows_no_value_of_a_variable() {
    let marker = "marker-7f3a";
    let environment = create_environment(&[
        ("TERM", marker),
        ("TERM_PROGRAM", marker),
        ("TERM_PROGRAM_VERSION", marker),
        ("TMUX", marker),
        ("SSH_TTY", marker),
        ("DISPLAY", marker),
    ]);
    let shown = format!("{environment:?}");
    assert!(!shown.contains(marker), "{shown}");
    assert!(shown.contains("has_term: true") && shown.contains("is_tmux: true"));
}
