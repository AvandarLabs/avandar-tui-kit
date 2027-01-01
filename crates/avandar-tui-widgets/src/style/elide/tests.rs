//! Tests for shortening names and paths in the middle.

use super::*;
use crate::style::corpus::LINES;

#[test]
fn a_file_name_keeps_its_start_and_its_extension() {
    let name = "quarterly-report.pdf";
    assert_eq!(elide_file_name(name, 20), name);
    assert_eq!(elide_file_name(name, 17), "quarterly-re….pdf");
    assert_eq!(elide_file_name(name, 6), "q….pdf");
    assert_eq!(elide_file_name("archive.tar.gz", 9), "archi….gz");
}

#[test]
fn a_name_without_room_for_its_extension_is_cut_at_the_end() {
    assert_eq!(elide_file_name("quarterly-report.pdf", 5), "quar…");
    assert_eq!(elide_file_name("quarterly-report.pdf", 1), "…");
    assert_eq!(elide_file_name("quarterly-report.pdf", 0), "");
    assert_eq!(
        elide_file_name("\u{6F22}\u{5B57}.pdf", 6),
        "\u{6F22}\u{5B57}.…"
    );
}

#[test]
fn a_name_without_an_extension_is_cut_at_the_end() {
    assert_eq!(elide_file_name("Makefile.", 6), "Makef…");
    assert_eq!(elide_file_name(".gitignore", 6), ".giti…");
    assert_eq!(elide_file_name("README", 4), "REA…");
}

#[test]
fn a_path_keeps_its_first_part_and_the_most_of_its_end() {
    let path = "notes/archive/meetings/2026/june";
    assert_eq!(elide_directory(path, 40), path);
    assert_eq!(elide_directory(path, 31), "notes/…/meetings/2026/june");
    assert_eq!(elide_directory(path, 17), "notes/…/2026/june");
    assert_eq!(elide_directory(path, 16), "notes/…/june");
    assert_eq!(elide_directory(path, 11), "notes/…/ju…");
}

#[test]
fn a_path_without_room_for_both_ends_is_cut_at_the_end() {
    let path = "notes/archive/meetings/2026/june";
    assert_eq!(elide_directory(path, 9), "notes/ar…");
    assert_eq!(elide_directory(path, 0), "");
    assert_eq!(elide_directory("notes/averylongname", 9), "notes/av…");
    assert_eq!(elide_directory("averylongname", 5), "aver…");
}

#[test]
fn slashes_at_the_ends_belong_to_their_parts() {
    assert_eq!(elide_directory("/usr/local/share/doc", 12), "/usr/…/doc");
    assert_eq!(elide_directory("usr/local/share/doc/", 12), "usr/…/doc/");
    assert_eq!(
        elide_directory("\u{E9}t\u{E9}/local/share/doc", 12),
        "\u{E9}t\u{E9}/…/doc"
    );
}

#[test]
fn nothing_is_ever_wider_than_asked() {
    let paths = [
        "/",
        "//",
        "a//b//c",
        "\u{6F22}/\u{5B57}/\u{6F22}\u{5B57}/x.y",
    ];
    for text in LINES.iter().chain(&paths) {
        for width in 0..=30 {
            assert!(cell_width(&elide_file_name(text, width)) <= width);
            assert!(cell_width(&elide_directory(text, width)) <= width);
        }
    }
}

#[test]
fn the_end_of_a_path_is_kept_whatever_its_slashes_and_widths() {
    let cases = [
        ("/usr/local/share/doc", 19, "/usr/…/share/doc"),
        ("/usr/local/share/doc", 13, "/usr/…/doc"),
        ("usr/local/share/doc/", 17, "usr/…/share/doc/"),
        ("usr/local/share/doc///", 12, "usr/…/doc///"),
        ("usr//local//share//doc", 17, "usr/…//share//doc"),
        ("usr//local//share//doc", 11, "usr/…//doc"),
        ("usr//local//share//doc", 9, "usr/…/doc"),
        ("usr//local//share//doc", 8, "usr/…/d…"),
        ("a/\u{6F22}\u{5B57}/\u{6F22}/\u{5B57}", 9, "a/…/漢/字"),
        ("a/\u{6F22}\u{5B57}/\u{6F22}/\u{5B57}", 8, "a/…/字"),
        ("ab/cdefgh/\u{6F22}\u{5B57}", 8, "ab/…/漢…"),
        ("ab/cdefgh/\u{6F22}\u{5B57}", 7, "ab/cde…"),
        ("a/\u{301}b/\u{301}c/d", 6, "a/…/d"),
    ];
    for (path, width, expected) in cases {
        assert_eq!(elide_directory(path, width), expected, "{path:?} {width}");
    }
}
