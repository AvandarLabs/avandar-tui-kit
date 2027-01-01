//! What opens, what counts as a terminal, and that nothing is held back.

use super::*;

#[test]
fn the_standard_streams_open_and_keep_their_choice() {
    for choice in [ScreenChoice::Stdout, ScreenChoice::Stderr] {
        let output = TerminalOutput::open(choice).unwrap();
        assert_eq!(output.choice(), choice);
        assert_eq!(output.try_clone().unwrap().choice(), choice);
    }
    assert_eq!(ScreenChoice::default(), ScreenChoice::Stdout);
}

#[cfg(unix)]
#[test]
fn a_file_is_not_a_terminal_and_a_clone_writes_to_the_same_place_at_once() {
    use std::fs::{self, File};

    let path = std::env::temp_dir().join(format!("tui-term-screen-{}", std::process::id()));
    let mut output = TerminalOutput {
        choice: ScreenChoice::Stdout,
        target: platform::Target::from_file(File::create(&path).unwrap()),
    };
    let mut clone = output.try_clone().unwrap();
    output.write_all("no line end: 界".as_bytes()).unwrap();
    clone.write_all(b"!").unwrap();
    // Neither was flushed or closed.
    let contents = fs::read_to_string(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert!(!output.is_terminal() && !clone.is_terminal());
    assert_eq!(contents, "no line end: 界!");
}
