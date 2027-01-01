//! Which files an editor should open.

use std::{env, fs, process};

use avandar_tui_document::{is_probably_text, is_text_file};

#[test]
fn text_has_a_byte_order_mark_or_no_zero_byte() {
    for (bytes, is_text) in [
        (b"" as &[u8], true),
        (b"plain text\n", true),
        (b"latin \xE9", true),
        (b"\xEF\xBB\xBFtext", true),
        (b"\xFF\xFEt\0", true),
        (b"\xFE\xFF\0t", true),
        (b"\x7FELF\x02\0", false),
        (b"text\0", false),
    ] {
        assert_eq!(is_probably_text(bytes), is_text, "{bytes:?}");
    }
}

#[test]
fn a_file_is_judged_by_its_start() {
    let directory = env::temp_dir().join(format!("document-text-{}", process::id()));
    fs::create_dir_all(&directory).unwrap();
    let mut long_text = vec![b'a'; 8 * 1024];
    long_text.push(0);
    for (name, bytes, is_text) in [
        ("empty", b"" as &[u8], true),
        ("notes.md", b"# Notes\n", true),
        ("a.png", b"\x89PNG\r\n\x1A\n\0\0", false),
        ("long.txt", &long_text, true),
    ] {
        let path = directory.join(name);
        fs::write(&path, bytes).unwrap();
        assert_eq!(is_text_file(&path), is_text, "{name}");
    }
    assert!(is_text_file(&directory.join("missing")));
    assert!(!is_text_file(&directory));
    fs::remove_dir_all(&directory).unwrap();
}
