//! Revealing a file is not supported on Windows yet. Nothing is started here.
#![cfg(windows)]

use std::path::PathBuf;

use avandar_tui_document::{DocumentError, Opener, PathTarget, RevealOpener, Target};

#[test]
fn a_path_is_not_revealed() {
    let target = Target::Path(PathTarget {
        path: PathBuf::from(r"C:\work\a.md"),
        line: None,
    });
    let error = RevealOpener.open(&target).unwrap_err();
    let expected = "revealing a file on Windows";
    assert!(matches!(error, DocumentError::Unsupported { what } if what == expected));
}
