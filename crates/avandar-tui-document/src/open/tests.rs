//! The layer over the `open` crate, and what the openers hand over. Nothing is
//! started here.

use std::error::Error;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::{env, fs, io, process};

use super::platform::Platform;
use super::reveal::directory_to_target;
use super::{target_to_system_argument, without_text};
use crate::{CommandLine, DocumentError, EditorCommand, PathTarget, Target, TmuxWindowOpener};

const MARKER: &str = "s3cr3t";

fn create_path_target(path: impl Into<PathBuf>, line: Option<u32>) -> Target {
    Target::Path(PathTarget {
        path: path.into(),
        line,
    })
}

#[test]
fn an_error_of_the_system_handler_loses_its_text() {
    let not_found = io::Error::from_raw_os_error(2);
    for (error, kind, code) in [
        (io::Error::other(MARKER), io::ErrorKind::Other, None),
        (
            io::Error::new(io::ErrorKind::NotFound, MARKER),
            io::ErrorKind::NotFound,
            None,
        ),
        (
            io::Error::from_raw_os_error(2),
            not_found.kind(),
            not_found.raw_os_error(),
        ),
    ] {
        let source = without_text(&error);
        assert_eq!((source.kind(), source.raw_os_error()), (kind, code));
        let error = DocumentError::Open {
            program: None,
            source,
        };
        let cause = error.source().unwrap();
        for shown in [
            error.to_string(),
            format!("{error:?}"),
            cause.to_string(),
            format!("{cause:?}"),
        ] {
            assert!(!shown.contains(MARKER), "{shown}");
        }
    }
}

/// The first launcher gets the target as one argument or in the environment,
/// and never as a part of a script or a quoted command.
#[test]
fn the_system_handler_gets_the_target_as_data() {
    for target in [
        "/work/my file's name; echo $(date) & \"x\".md",
        "https://example.com/?a=1&b=%20;c|d",
    ] {
        let commands = ::open::commands(target);
        let command = &commands[0];
        let target = OsStr::new(target);
        let num_arguments = command
            .get_args()
            .filter(|argument| *argument == target)
            .count();
        let num_variables = command
            .get_envs()
            .filter(|(_, value)| *value == Some(target))
            .count();
        let expected = match Platform::current() {
            Platform::Windows => (0, 1),
            Platform::MacOs | Platform::Linux => (1, 0),
        };
        assert_eq!((num_arguments, num_variables), expected);
        let is_inside_another = command.get_args().any(|argument| {
            argument != target
                && argument
                    .to_string_lossy()
                    .contains(target.to_str().unwrap())
        });
        assert!(!is_inside_another);
    }
}

/// `mailto:a@b.com` can be the name of a file. Only `http` and `https` make a
/// target an address.
#[test]
fn a_relative_path_is_no_address_to_the_system_handler() {
    let create_path = |path: &str| create_path_target(path, None);
    let address = "https://example.com/a";
    for (target, expected) in [
        (create_path("mailto:a@b.com"), "./mailto:a@b.com"),
        (create_path("mailto:x"), "./mailto:x"),
        (create_path("-a.md"), "./-a.md"),
        (create_path("/work/mailto:a.md"), "/work/mailto:a.md"),
        (Target::Url(address.to_owned()), address),
    ] {
        let argument = target_to_system_argument(&target);
        assert_eq!(argument.to_str().unwrap().replace('\\', "/"), expected);
    }
}

#[test]
fn an_option_is_a_path_to_the_system_handler() {
    let commands = ::open::commands("-a.md");
    let mut arguments = commands[0].get_args().map(OsStr::to_string_lossy);
    match Platform::current() {
        Platform::MacOs => assert!(arguments.any(|argument| argument == "--")),
        Platform::Linux | Platform::Windows => {
            assert!(arguments.all(|argument| argument != "-a.md"));
        }
    }
}

#[test]
fn a_tmux_window_gets_the_path_and_the_line_of_its_target() {
    let opener = TmuxWindowOpener::new(EditorCommand::new("vim"));
    let command = opener.to_command_line(&create_path_target("/work/a.rs", Some(12)));
    let expected = ["new-window", "--", "vim", "+12", "/work/a.rs"];
    assert_eq!(command.unwrap(), CommandLine::new("tmux", expected));
}

/// The start of a path in a text can name a file, as in `page.html/x`.
#[test]
fn only_a_directory_is_opened_to_reveal_a_file() {
    let directory = env::temp_dir().join(format!("reveal-{MARKER}-{}", process::id()));
    fs::create_dir_all(&directory).unwrap();
    let file = directory.join("page.html");
    fs::write(&file, "text").unwrap();
    assert_eq!(
        directory_to_target(directory.clone()).unwrap(),
        create_path_target(directory.clone(), None)
    );
    for (path, expected) in [
        (file, io::ErrorKind::NotADirectory),
        (directory.join("missing"), io::ErrorKind::NotFound),
    ] {
        let error = directory_to_target(path).unwrap_err();
        assert!(!format!("{error:?}").contains(MARKER), "{error:?}");
        let DocumentError::Open {
            program: None,
            source,
        } = error
        else {
            panic!("{error:?}")
        };
        assert_eq!(source.kind(), expected);
    }
    fs::remove_dir_all(directory).unwrap();
}
