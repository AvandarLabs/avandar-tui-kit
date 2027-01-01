//! Running a command, with this test program as the command.

use std::env;
use std::error::Error;
use std::ffi::OsString;

use avandar_tui_document::{CommandLine, CommandOpener, DocumentError, Opener, Target};

/// This program, listing its tests or refusing an option it does not know.
fn create_command(argument: &str) -> CommandLine {
    CommandLine::new(env::current_exe().unwrap(), [argument])
}

#[test]
fn a_command_that_succeeds_is_no_error() {
    create_command("--list").run().unwrap();
}

#[test]
fn a_command_that_fails_gives_its_status() {
    let command = create_command("--no-such-option");
    let error = command.run().unwrap_err();
    let DocumentError::CommandFailed { program, status } = &error else {
        panic!("{error:?}")
    };
    assert_eq!(*program, command.program);
    assert!(!status.success());
    assert!(error.to_string().contains(" failed: "));
}

#[test]
fn a_program_that_does_not_exist_does_not_start() {
    let program = OsString::from("no-such-program-anywhere");
    let error = CommandLine::new(program.clone(), ["argument"])
        .run()
        .unwrap_err();
    assert!(error.source().is_some());
    assert!(matches!(error, DocumentError::Open { program: Some(name), .. } if name == program));
}

#[test]
fn an_app_can_open_with_a_command_of_its_own() {
    let opener = CommandOpener::new(|target: &Target| match target {
        Target::Url(_) => create_command("--list"),
        _ => create_command("--no-such-option"),
    });
    let url = Target::Url("https://example.com".to_owned());
    opener.open(&url).unwrap();
    let path = Target::from_token("a.rs", avandar_tui_document::PathStyle::Posix).unwrap();
    assert!(matches!(
        opener.open(&path),
        Err(DocumentError::CommandFailed { .. })
    ));
}
