//! The end of a log file, in whole lines.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

use avandar_tui_document::{DocumentError, LogTail, TailSettings};

fn create_settings(max_bytes: u64, max_lines: usize) -> TailSettings {
    let mut settings = TailSettings::default();
    settings.max_bytes = max_bytes;
    settings.max_lines = max_lines;
    settings
}

/// The text, `is_truncated` and `is_lossy` of the end of `bytes`.
fn read_tail(
    bytes: &[u8],
    has_earlier_content: bool,
    settings: &TailSettings,
) -> (String, bool, bool) {
    let tail = LogTail::from_bytes(bytes, has_earlier_content, settings);
    (tail.text, tail.is_truncated, tail.is_lossy)
}

fn expected(text: &str, is_truncated: bool, is_lossy: bool) -> (String, bool, bool) {
    (text.to_owned(), is_truncated, is_lossy)
}

/// A directory of one test, removed at its end.
struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("document-{name}-{}", process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn what_fits_is_whole() {
    let settings = TailSettings::default();
    for text in ["", "one", "one\n", "one\r\n\ntwo\n"] {
        let tail = read_tail(text.as_bytes(), false, &settings);
        assert_eq!(tail, expected(text, false, false));
    }
}

#[test]
fn a_cut_inside_a_line_drops_the_line() {
    let settings = create_settings(6, 100);
    for (bytes, text) in [
        ("one\ntwo\n", "two\n"),
        // The cut is at the start of a line.
        ("one\ntwo\nab\n", "ab\n"),
        ("zero\nab\ncd\n", "ab\ncd\n"),
    ] {
        let tail = read_tail(bytes.as_bytes(), false, &settings);
        assert_eq!(tail, expected(text, true, false), "{bytes}");
    }
    let tail = read_tail(b"rtial\none\n", true, &TailSettings::default());
    assert_eq!(tail, expected("one\n", true, false));
    // The only line stays, although it is partial.
    let tail = read_tail(b"rtial\n", true, &TailSettings::default());
    assert_eq!(tail, expected("rtial\n", true, false));
}

#[test]
fn a_line_longer_than_the_limit_keeps_its_end() {
    let settings = create_settings(5, 100);
    let tail = read_tail(b"one\nabcdefgh\n", false, &settings);
    assert_eq!(tail, expected("efgh\n", true, false));
    // The cut is inside a character of three bytes.
    let tail = read_tail("漢字漢字".as_bytes(), false, &settings);
    assert_eq!(tail, expected("字", true, false));
}

#[test]
fn the_last_lines_are_kept() {
    let text = "one\ntwo\n\nfour\n";
    for (max_lines, kept, is_truncated) in [
        (4, text, false),
        (3, "two\n\nfour\n", true),
        (1, "four\n", true),
        (0, "", true),
    ] {
        let tail = read_tail(text.as_bytes(), false, &create_settings(100, max_lines));
        assert_eq!(tail, expected(kept, is_truncated, false));
    }
    let tail = read_tail(b"one\ntwo", false, &create_settings(100, 1));
    assert_eq!(tail, expected("two", true, false));
}

#[test]
fn bytes_that_are_not_text_are_replaced() {
    let tail = read_tail(b"on\xFFe\ntwo\n", false, &TailSettings::default());
    assert_eq!(tail, expected("on\u{FFFD}e\ntwo\n", false, true));
}

#[test]
fn a_file_is_read_from_its_end() {
    let directory = TestDirectory::new("tail");
    let lines: Vec<String> = (0..5_000)
        .map(|number| format!("line {number}\n"))
        .collect();
    let text = lines.concat();
    let path = directory.write("app.log", text.as_bytes());
    let tail = LogTail::read(&path, &TailSettings::default()).unwrap();
    assert!(tail.is_truncated && !tail.is_lossy);
    assert_eq!(tail.text.lines().count(), 2_000);
    assert!(tail.text.starts_with("line 3000\n") && tail.text.ends_with("line 4999\n"));
    // "line 4998" starts exactly at the limit, and then one byte after it.
    for (max_bytes, first) in [(20, "line 4998\n"), (19, "line 4999\n")] {
        let tail = LogTail::read(&path, &create_settings(max_bytes, 100)).unwrap();
        assert!(tail.text.starts_with(first), "{max_bytes}");
    }
    let whole = LogTail::read(&path, &create_settings(u64::MAX, usize::MAX)).unwrap();
    assert_eq!(whole.text, text);
    assert!(!whole.is_truncated);
    let empty = directory.write("empty.log", b"");
    let tail = LogTail::read(&empty, &TailSettings::default()).unwrap();
    assert!(tail.text.is_empty() && !tail.is_truncated);
}

#[test]
fn what_is_no_file_is_an_error() {
    let directory = TestDirectory::new("no-tail");
    let read = |path: &Path| LogTail::read(path, &TailSettings::default()).unwrap_err();
    let error = read(&directory.0);
    assert!(matches!(&error, DocumentError::NotAFile { path } if *path == directory.0));
    let error = read(&directory.0.join("missing.log"));
    assert!(matches!(&error, DocumentError::ReadLog { .. }));
    assert!(error.source().is_some());
}
