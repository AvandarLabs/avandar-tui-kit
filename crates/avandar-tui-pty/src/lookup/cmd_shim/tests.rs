use super::*;

const SCRIPT: &str = "C:\\Program Files\\Tools\\tool.cmd";

/// What `cmd.exe` leaves of a line: carets outside quotes escape the next
/// character, and an operator there would cut the line.
fn pass_through_cmd(line: &str) -> String {
    let mut output = String::new();
    let mut is_quoted = false;
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                is_quoted = !is_quoted;
                output.push('"');
            }
            '^' if !is_quoted => output.extend(characters.next()),
            '&' | '|' | '<' | '>' | '(' | ')' if !is_quoted => {
                panic!("the operator {character} is outside quotes in {line}")
            }
            _ => output.push(character),
        }
    }
    assert!(!is_quoted, "a quote is left open in {line}");
    output
}

/// The arguments a Windows program reads from a command line.
fn parse_arguments(line: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current_argument: Option<String> = None;
    let mut is_quoted = false;
    let mut num_backslashes = 0;
    let mut characters = line.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\\' {
            num_backslashes += 1;
            continue;
        }
        let kept = if character == '"' {
            num_backslashes / 2
        } else {
            num_backslashes
        };
        let is_escaped = num_backslashes % 2 == 1;
        num_backslashes = 0;
        if kept > 0 {
            current_argument
                .get_or_insert_default()
                .extend(std::iter::repeat_n('\\', kept));
        }
        match character {
            '"' if is_escaped => current_argument.get_or_insert_default().push('"'),
            '"' if is_quoted && characters.next_if_eq(&'"').is_some() => {
                current_argument.get_or_insert_default().push('"');
            }
            '"' => {
                current_argument.get_or_insert_default();
                is_quoted = !is_quoted;
            }
            ' ' if !is_quoted => arguments.extend(current_argument.take()),
            _ => current_argument.get_or_insert_default().push(character),
        }
    }
    arguments.extend(current_argument);
    arguments
}

fn round_trip(arguments: &[&str]) -> Vec<String> {
    let given: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    let line = build_command_line(Path::new(SCRIPT), &given).expect("cmd.exe can carry these");
    parse_arguments(&pass_through_cmd(&pass_through_cmd(&line)))
}

#[test]
fn every_argument_survives_both_passes_and_the_parser() {
    let arguments = [
        "",
        "two words",
        "say \"hello & world\"",
        "a\\\"b",
        "\"quoted\"",
        "\"\"",
        "C:\\with space\\",
        "%PATH% 100% %1 %*",
        "!PATH!",
        "^ & | < > ( )",
        "中文 👩\u{200d}💻",
        "say \"hello & world\" a\\\"b %PATH% 100% %1 !PATH! ^ & | < > ( ) 中文 👩\u{200d}💻 \\",
    ];

    let parsed = round_trip(&arguments);

    assert_eq!(parsed.first().map(String::as_str), Some(SCRIPT));
    assert_eq!(&parsed[1..], arguments);
}

#[test]
fn a_line_without_arguments_is_the_quoted_script() {
    let line = build_command_line(Path::new(SCRIPT), &[]).expect("a script");

    assert_eq!(line, format!("\"{SCRIPT}\""));
}

fn refusal(argument: &str) -> Option<&'static str> {
    match build_command_line(Path::new(SCRIPT), &[argument.into()]) {
        Err(PtyError::Unsupported { what }) => Some(what),
        _ => None,
    }
}

#[test]
fn what_cmd_cannot_carry_is_refused_and_not_changed() {
    for argument in ["a\nb", "a\rb", "a\0b"] {
        assert!(refusal(argument).is_some_and(|what| what.contains("line break")));
    }
}

#[test]
fn the_length_is_counted_in_utf_16() {
    // Quotes around both, and the space between them.
    let room = MAX_LINE_UNITS - SCRIPT.len() - 5;

    assert_eq!(refusal(&"a".repeat(room)), None);
    assert!(refusal(&"a".repeat(room + 1)).is_some_and(|what| what.contains("long")));
    assert_eq!(refusal(&"👨".repeat(room / 2)), None);
    assert!(refusal(&"👨".repeat(room / 2 + 1)).is_some());
}

#[cfg(windows)]
#[test]
fn text_that_is_not_unicode_is_refused() {
    use std::os::windows::ffi::OsStringExt as _;

    let argument = OsString::from_wide(&[0xd800]);

    assert!(matches!(
        build_command_line(Path::new(SCRIPT), &[argument]),
        Err(PtyError::Unsupported { .. })
    ));
}

#[cfg(unix)]
#[test]
fn text_that_is_not_unicode_is_refused() {
    use std::os::unix::ffi::OsStringExt as _;

    let argument = OsString::from_vec(vec![0xff]);

    assert!(matches!(
        build_command_line(Path::new(SCRIPT), &[argument]),
        Err(PtyError::Unsupported { .. })
    ));
}
