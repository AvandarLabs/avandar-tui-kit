//! Tests for the rows of a banner.

use std::fmt::Write as _;

use super::*;

const THEME: Theme = Theme::from_palette(Palette::Dark);

fn rows(banner: &Banner, width: u16) -> Vec<String> {
    let lines = banner.to_lines(WidthLimit::Cells(width), &THEME);
    assert_eq!(lines.len(), usize::from(banner.num_rows(width)));
    lines.iter().map(Line::to_string).collect()
}

#[test]
fn a_banner_takes_as_many_rows_as_its_text_needs() {
    let banner = Banner::new(Role::Error, "error", "the file could not be saved");
    assert_eq!(rows(&banner, 40), ["error: the file could not be saved"]);
    assert_eq!(
        rows(&banner, 16),
        ["error: the file", "could not be", "saved"]
    );
    assert_eq!(rows(&banner, 0), [""; 0]);
}

#[test]
fn every_line_of_the_message_starts_a_row() {
    let banner = Banner::new(Role::Warning, "warning", "one two\n\nthree\n");
    assert_eq!(rows(&banner, 12), ["warning: one", "two", "", "three"]);
}

#[test]
fn only_the_label_is_in_the_role() {
    let banner = Banner::new(Role::Error, "error", "no space left");
    let spans = &banner.to_lines(WidthLimit::Cells(40), &THEME)[0].spans;
    let styles: Vec<_> = spans.iter().map(|span| span.style).collect();
    assert_eq!(styles, [THEME.style(Role::Error), THEME.style(Role::Value)]);
    assert_eq!(spans[0].content, "error: ");
}

#[test]
fn a_banner_may_have_no_label_and_no_message() {
    assert_eq!(rows(&Banner::new(Role::Info, "", "ready"), 9), ["ready"]);
    assert_eq!(rows(&Banner::new(Role::Info, "note", ""), 9), ["note: "]);
    assert_eq!(rows(&Banner::new(Role::Info, "", ""), 9), [""]);
}

#[test]
fn without_a_width_the_message_is_as_it_was_given() {
    let message = "a\u{200B}b\r\n\t\u{2764}\u{FE0F} a line that is long enough to wrap";
    let banner = Banner::new(Role::Info, "note", message);
    let lines = banner.to_lines(WidthLimit::Natural, &THEME);
    let text: Vec<String> = lines.iter().map(Line::to_string).collect();
    assert_eq!(text.join("\n"), format!("note: {message}"));
}

#[test]
fn a_line_break_after_every_natural_row_gives_the_message_back() {
    let cases = [
        ("", "\n"),
        ("\n", "\n"),
        ("\n\n", "\n\n"),
        ("abc", "abc\n"),
        ("abc\n", "abc\n"),
        ("abc\r\n", "abc\r\n"),
        ("abc\n\n", "abc\n\n"),
        ("a\nb", "a\nb\n"),
        ("a\nb\n", "a\nb\n"),
    ];
    for (label, prefix) in [("", ""), ("note", "note: ")] {
        for (message, expected) in cases {
            let banner = Banner::new(Role::Info, label, message);
            let mut written = String::new();
            for line in banner.to_lines(WidthLimit::Natural, &THEME) {
                writeln!(written, "{line}").expect("a string takes any text");
            }
            assert_eq!(written, format!("{prefix}{expected}"), "{message:?}");
        }
    }
}
