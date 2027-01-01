use std::io::Cursor;

use super::*;

#[test]
fn the_extension_list_keeps_dotted_endings_or_falls_back_to_the_usual_four() {
    assert_eq!(
        split_path_extensions(None),
        [".COM", ".EXE", ".BAT", ".CMD"]
    );
    assert_eq!(
        split_path_extensions(Some(".EXE; .PY ;;PS1;.")),
        [".EXE", ".PY"]
    );
    for nothing_usable in ["", ";", "EXE"] {
        assert_eq!(
            split_path_extensions(Some(nothing_usable)),
            split_path_extensions(None),
            "{nothing_usable:?}"
        );
    }
}

#[test]
fn command_scripts_are_told_by_their_ending() {
    assert!(is_command_script(Path::new("a/tool.cmd")));
    assert!(is_command_script(Path::new("a/tool.BAT")));
    assert!(!is_command_script(Path::new("a/cmd.exe")));
    assert!(!is_command_script(Path::new("a/cmd")));
}

/// The parts of a program's header that are read, with `subsystem` in place.
fn program_header(subsystem: u16) -> Vec<u8> {
    let mut header = vec![0; 0x80];
    header[..2].copy_from_slice(b"MZ");
    header[0x3c..0x40].copy_from_slice(&0x80_u32.to_le_bytes());
    header.extend_from_slice(b"PE\0\0");
    header.extend_from_slice(&[0; 20 + 68]);
    header.extend_from_slice(&subsystem.to_le_bytes());
    header
}

fn read_header(header: &[u8]) -> Option<bool> {
    is_console_program(&mut Cursor::new(header)).ok()
}

#[test]
fn a_programs_header_says_whether_it_is_for_a_console() {
    assert_eq!(read_header(&program_header(3)), Some(true));
    assert_eq!(read_header(&program_header(2)), Some(false));
}

#[test]
fn a_header_that_cannot_be_read_is_an_error() {
    let whole = program_header(3);

    assert_eq!(read_header(b"#!/bin/sh and more text"), None);
    assert_eq!(read_header(b""), None);
    assert_eq!(read_header(&whole[..whole.len() - 1]), None);
    let mut without_signature = whole;
    without_signature[0x80] = b'N';
    assert_eq!(read_header(&without_signature), None);
}
