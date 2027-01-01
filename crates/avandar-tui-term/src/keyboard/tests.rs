//! Exact bytes, and nothing written where a platform has no such mode.

#[cfg(unix)]
use std::io::BufWriter;

use super::*;

type WriteMode = fn(&mut Vec<u8>) -> Result<(), TermError>;

fn collect_bytes(write_mode: WriteMode) -> (Result<(), TermError>, String) {
    let mut bytes = Vec::new();
    let result = write_mode(&mut bytes);
    (result, String::from_utf8(bytes).unwrap())
}

#[cfg(unix)]
#[test]
fn each_mode_writes_its_own_sequence() {
    let cases: [(WriteMode, &str); 7] = [
        (
            |writer| push_keyboard_flags(writer, DEFAULT_KEYBOARD_FLAGS),
            "\x1b[>1u",
        ),
        (
            |writer| {
                let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                    | KeyboardEnhancementFlags::REPORT_EVENT_TYPES;
                push_keyboard_flags(writer, flags)
            },
            "\x1b[>3u",
        ),
        (pop_keyboard_flags, "\x1b[<1u"),
        (enable_paste_reporting, "\x1b[?2004h"),
        (disable_paste_reporting, "\x1b[?2004l"),
        (enable_focus_reporting, "\x1b[?1004h"),
        (disable_focus_reporting, "\x1b[?1004l"),
    ];
    for (write_mode, expected_bytes) in cases {
        let (result, bytes) = collect_bytes(write_mode);
        result.unwrap();
        assert_eq!(bytes, expected_bytes);
    }
}

#[cfg(unix)]
#[test]
fn each_mode_flushes_what_it_writes() {
    type WriteBuffered = fn(&mut BufWriter<Vec<u8>>) -> Result<(), TermError>;
    let cases: [WriteBuffered; 6] = [
        |writer| push_keyboard_flags(writer, DEFAULT_KEYBOARD_FLAGS),
        pop_keyboard_flags,
        enable_paste_reporting,
        disable_paste_reporting,
        enable_focus_reporting,
        disable_focus_reporting,
    ];
    for write_mode in cases {
        let mut writer = BufWriter::new(Vec::new());
        write_mode(&mut writer).unwrap();
        assert_ne!(writer.get_ref().as_slice(), b"");
    }
}

#[cfg(unix)]
#[test]
fn a_failed_write_is_reported() {
    let mut full_buffer: &mut [u8] = &mut [];
    assert!(matches!(
        enable_paste_reporting(&mut full_buffer),
        Err(TermError::Write { .. })
    ));
}

#[cfg(windows)]
#[test]
fn a_mode_the_console_lacks_is_unsupported_and_writes_nothing() {
    let cases: [(WriteMode, bool); 6] = [
        (
            |writer| push_keyboard_flags(writer, DEFAULT_KEYBOARD_FLAGS),
            false,
        ),
        (pop_keyboard_flags, false),
        (enable_paste_reporting, false),
        (disable_paste_reporting, false),
        (enable_focus_reporting, true),
        (disable_focus_reporting, true),
    ];
    for (write_mode, is_supported) in cases {
        let (result, bytes) = collect_bytes(write_mode);
        assert_eq!(bytes, "");
        match result {
            Ok(()) => assert!(is_supported),
            Err(error) => {
                assert!(!is_supported && matches!(error, TermError::Unsupported { .. }));
            }
        }
    }
}
