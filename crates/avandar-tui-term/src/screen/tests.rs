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

/// An output over a new file, and the file's path. Each test names its own, so
/// that tests running at once do not share one.
#[cfg(unix)]
fn create_file_output(name: &str) -> (std::path::PathBuf, TerminalOutput) {
    let file_name = format!("tui-term-{name}-{}", std::process::id());
    let path = std::env::temp_dir().join(file_name);
    let output = TerminalOutput {
        choice: ScreenChoice::Stdout,
        target: platform::Target::from_file(std::fs::File::create(&path).unwrap()),
    };
    (path, output)
}

#[cfg(unix)]
#[test]
fn a_file_is_not_a_terminal() {
    let (path, output) = create_file_output("not-a-terminal");
    let clone = output.try_clone().unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(!output.is_terminal() && !clone.is_terminal());
}

#[cfg(unix)]
#[test]
fn a_clone_writes_to_the_same_place_at_once() {
    let (path, mut output) = create_file_output("clone");
    let mut clone = output.try_clone().unwrap();
    output.write_all("no line end: 界".as_bytes()).unwrap();
    clone.write_all(b"!").unwrap();
    // Neither was flushed or closed.
    let contents = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(contents, "no line end: 界!");
}
