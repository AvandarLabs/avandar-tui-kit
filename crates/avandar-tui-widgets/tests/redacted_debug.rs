//! No type of this crate that can hold what a person typed shows it in its
//! `Debug`.
//!
//! Each type that can hold such text gets a case in [`debug_texts`].

use std::fmt::Debug;

use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
use ratatui::text::Line;

/// Typed into every type below. No `Debug` may contain it.
const MARKER: &str = "xyzzy";

/// The name of each case, with both forms of its `Debug`.
fn debug_texts() -> Vec<(&'static str, String)> {
    let line = Line::from(format!("{MARKER} {MARKER}{MARKER}"));
    let rows = wrap_line_to_rows(&line, 8);
    vec![("WrappedRow", format_both(&rows))]
}

fn format_both(value: &impl Debug) -> String {
    format!("{value:?}\n{value:#?}")
}

#[test]
fn typed_text_is_never_in_a_debug_text() {
    for (name, text) in debug_texts() {
        assert!(text.contains(name), "{text}");
        assert!(!text.contains(MARKER), "{name} shows typed text: {text}");
    }
}

#[test]
fn a_wrapped_row_shows_its_offsets_and_its_width() {
    let rows = wrap_line_to_rows(&Line::from("one two"), 4);
    assert_eq!(
        format!("{:?}", rows[0]),
        "WrappedRow { source_range: 0..3, next_start: 4, width: 3, .. }"
    );
}
