//! One sentence for each error, and the cause where there is one.

use std::error::Error;
use std::io;
use std::path::PathBuf;

use avandar_tui_document::DocumentError;

/// Each error with its sentence and whether it keeps a cause.
fn create_cases() -> [(DocumentError, &'static str, bool); 5] {
    let source = || io::Error::from(io::ErrorKind::PermissionDenied);
    [
        (
            DocumentError::ReadLog {
                path: PathBuf::from("app.log"),
                source: source(),
            },
            "could not read the log app.log",
            true,
        ),
        (
            DocumentError::NotAFile {
                path: PathBuf::from("logs"),
            },
            "logs is not a file",
            false,
        ),
        (
            DocumentError::Open {
                program: Some("tmux".into()),
                source: source(),
            },
            "could not start tmux",
            true,
        ),
        (
            DocumentError::Open {
                program: None,
                source: source(),
            },
            "the system could not open the target",
            true,
        ),
        (
            DocumentError::Unsupported {
                what: "revealing an address",
            },
            "revealing an address is not supported here",
            false,
        ),
    ]
}

#[test]
fn each_error_says_what_failed() {
    for (error, sentence, has_source) in create_cases() {
        assert_eq!(error.to_string(), sentence);
        assert_eq!(error.source().is_some(), has_source, "{sentence}");
    }
}
