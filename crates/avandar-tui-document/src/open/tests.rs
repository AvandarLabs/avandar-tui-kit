//! The layer over the `open` crate. Nothing is started here.

use std::error::Error;
use std::ffi::OsStr;
use std::io;

use super::platform::Platform;
use super::{target_to_system_argument, without_text};
use crate::{DocumentError, PathTarget, Target};

const MARKER: &str = "s3cr3t";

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
    let create_path = |path: &str| {
        Target::Path(PathTarget {
            path: path.into(),
            line: None,
        })
    };
    let address = "https://example.com/a";
    for (target, expected) in [
        (create_path("mailto:a@b.com"), "./mailto:a@b.com"),
        (create_path("mailto:x"), "./mailto:x"),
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
        Platform::Linux => assert!(arguments.all(|argument| argument != "-a.md")),
        Platform::Windows => {}
    }
}
