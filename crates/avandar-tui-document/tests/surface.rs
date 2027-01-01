//! A document follows the rules of every surface text is selected in.
#![cfg(feature = "mouse")]

mod common;
#[path = "../../ratatui-mouse/tests/common/surface_contract.rs"]
mod surface_contract;

#[cfg(feature = "markdown")]
use avandar_tui_document::MarkdownSettings;
use avandar_tui_document::{Document, DocumentRow, LogSettings, LogState};
use common::{FAMILY, create_view, create_view_without_cursor, dark_theme};
use ratatui::layout::Size;
use ratatui_mouse::{ContentRange, SelectableSurface, WordCharacters};
use surface_contract::{
    ROWS, VISIBLE_ROWS, WIDTH, WRAPPED_ROWS, assert_surface_contract, create_point,
};

/// The rows of the shared fixture as the text they come from.
fn fixture_text() -> String {
    let [first, second, third, start, end] = ROWS;
    format!("{first}\n{second}\n{third}\n{start}{end}")
}

#[test]
fn a_document_follows_the_shared_contract() {
    let document = Document::from_text(fixture_text());
    let mut state = create_view_without_cursor(document.clone(), WIDTH, VISIBLE_ROWS);
    let is_wrapped: Vec<_> = state.rows().iter().map(DocumentRow::is_wrapped).collect();
    assert_eq!(is_wrapped, WRAPPED_ROWS);
    state.scroll_by(1);
    assert_surface_contract(&mut state.to_surface_mut());
    let mut state = create_view(document, WIDTH, VISIBLE_ROWS);
    state.scroll_by(1);
    assert_surface_contract(&mut state.to_surface_mut());
}

#[test]
fn a_character_is_all_of_its_cells() {
    let mut state = create_view(Document::from_text(format!("a\t{FAMILY}b")), 20, 2);
    let mut surface = state.to_surface_mut();
    let range = |first, last| ContentRange::new(create_point(0, first), create_point(0, last));
    for (columns, expected) in [
        (0..1, range(0, 0)),
        (1..4, range(1, 3)),
        (4..6, range(4, 5)),
        (6..7, range(6, 6)),
        (9..10, range(9, 9)),
    ] {
        for column in columns {
            assert_eq!(surface.character_at(create_point(0, column)), expected);
        }
    }
}

#[test]
fn a_word_and_a_line_cross_a_soft_wrap() {
    let text = "see https://example.com/a/b now";
    let mut state = create_view(Document::from_text(text), 12, 9);
    let mut surface = state.to_surface_mut();
    let words = WordCharacters::default();
    let word = surface.word_at(create_point(2, 3), &words).unwrap();
    assert_eq!(surface.text(word), "https://example.com/a/b");
    let line = surface.line_at(1);
    assert_eq!(surface.text(line), text);
    assert_eq!(surface.word_at(create_point(0, 9), &words), None);
}

#[test]
fn a_document_without_rows_has_nothing_to_select() {
    let mut state = create_view(Document::from_text("text"), 0, 5);
    let mut surface = state.to_surface_mut();
    let origin = create_point(0, 0);
    let all = ContentRange::new(origin, create_point(3, 3));
    assert!(surface.line_bounds().is_empty());
    assert_eq!(surface.text(all), "");
    assert_eq!(
        surface.character_at(origin),
        ContentRange::new(origin, origin)
    );
    assert_eq!(surface.word_at(origin, &WordCharacters::default()), None);
    assert_eq!(surface.line_at(0), ContentRange::new(origin, origin));
    assert_eq!(surface.scroll_by(1), 0);
}

fn create_log(max_lines: usize, lines: &str) -> LogState {
    let mut settings = LogSettings::default();
    settings.max_lines = max_lines;
    let mut log = LogState::new(settings);
    for line in lines.lines() {
        log.push_line(line.to_owned());
    }
    log
}

#[test]
fn log_copies_use_the_last_layout_and_snap_once() {
    let source = "\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x";
    let mut log = create_log(2, &format!("a\n{source}"));
    let size = Size::new(2, 4);
    log.lay_out(size, &dark_theme());
    let range = ContentRange::new(create_point(1, 1), create_point(2, 0));
    assert_eq!(log.to_surface_mut().text(range), &source[..15]);
    log.push_line("b");
    assert_eq!(log.to_surface_mut().text(range), &source[..15]);
    log.lay_out(size, &dark_theme());
    assert_eq!(log.to_surface_mut().text(range), &source[..15]);
}

#[test]
fn a_log_follows_the_shared_contract() {
    let mut log = create_log(100, &fixture_text());
    log.scroll_to_start();
    log.lay_out(Size::new(WIDTH, VISIBLE_ROWS), &dark_theme());
    log.scroll_by(1);
    assert_surface_contract(&mut log.to_surface_mut());
}

#[test]
fn a_selection_in_a_log_stays_on_its_text_while_old_lines_go() {
    let size = Size::new(12, 3);
    let mut log = create_log(4, "zero\none two three four\nfive\nsix");
    log.lay_out(size, &dark_theme());
    // From "three" on the second row of its line to the line after it.
    let range = ContentRange::new(create_point(2, 0), create_point(3, 1));
    let selected = "three four\nfi";
    assert_eq!(log.to_surface_mut().text(range), selected);
    // The first line goes. The rows are the same until the next layout.
    log.push_line("seven");
    assert_eq!(log.to_surface_mut().text(range), selected);
    log.lay_out(size, &dark_theme());
    assert_eq!(log.to_surface_mut().line_bounds(), 1..=5);
    assert_eq!(log.to_surface_mut().text(range), selected);
    assert_eq!(log.to_surface_mut().origin(), create_point(3, 0));
    // A part of the selection goes, and then all of it.
    log.push_line("eight");
    // A line that went since the last layout leaves no line break behind.
    assert_eq!(log.to_surface_mut().text(range), "fi");
    log.lay_out(size, &dark_theme());
    assert_eq!(log.to_surface_mut().text(range), "fi");
    // The same part, when the range ends on the line that went.
    let reversed = ContentRange {
        start: range.end,
        end: range.start,
    };
    assert_eq!(log.to_surface_mut().text(reversed), "fi");
    log.push_line("nine");
    log.lay_out(size, &dark_theme());
    let mut surface = log.to_surface_mut();
    assert_eq!(surface.line_bounds(), 4..=7);
    assert_eq!(surface.text(range), "");
    assert_eq!(
        surface.line_at(3),
        ContentRange::new(create_point(3, 0), create_point(3, 0))
    );
    // Lines read again are numbered from 0.
    log.replace_lines(["ten", "eleven"]);
    assert_eq!(log.to_surface_mut().line_bounds(), 0..=1);
}

#[test]
fn there_is_no_word_on_a_blank_or_before_one() {
    let mut state = create_view(Document::from_text("one two (x) end"), 20, 2);
    let mut surface = state.to_surface_mut();
    for column in [3, 7, 8, 10, 11] {
        let word = surface.word_at(create_point(0, column), &WordCharacters::default());
        assert_eq!(word, None, "column {column}");
    }
}

#[cfg(feature = "markdown")]
#[test]
fn there_is_no_word_on_the_space_after_a_list_marker() {
    let document = Document::from_markdown("- ab c", MarkdownSettings::default());
    let mut state = create_view(document, 20, 2);
    let mut surface = state.to_surface_mut();
    let word = surface.word_at(create_point(0, 1), &WordCharacters::default());
    assert_eq!(word, None);
}

#[test]
fn a_word_is_found_behind_what_draws_nothing_in_its_first_cell() {
    for text in ["\u{200B}ab", "\u{200B}\u{200B}ab"] {
        let mut state = create_view(Document::from_text(text), 20, 2);
        let mut surface = state.to_surface_mut();
        let word = surface.word_at(create_point(0, 0), &WordCharacters::default());
        let expected = ContentRange::new(create_point(0, 0), create_point(0, 1));
        assert_eq!(word, Some(expected), "{text:?}");
    }
}

#[test]
fn a_reversed_range_is_the_same_text() {
    let mut state = create_view(Document::from_text("one two\nthree"), 20, 2);
    let mut surface = state.to_surface_mut();
    let reversed = ContentRange {
        start: create_point(1, 2),
        end: create_point(0, 4),
    };
    assert_eq!(surface.text(reversed), "two\nthr");
    let from_above = ContentRange::new(create_point(-1, 3), create_point(0, 2));
    assert_eq!(surface.text(from_above), "one");
}

#[test]
fn there_is_nothing_below_the_last_row() {
    let mut state = create_view(Document::from_text("one\ntwo"), 20, 5);
    let mut surface = state.to_surface_mut();
    let below = create_point(4, 1);
    let collapsed = ContentRange::new(below, below);
    let past = ContentRange::new(below, create_point(5, 3));
    assert_eq!(surface.text(past), "");
    let into = ContentRange::new(create_point(1, 0), below);
    assert_eq!(surface.text(into), "two");
    assert_eq!(surface.character_at(below), collapsed);
    assert_eq!(surface.word_at(below, &WordCharacters::default()), None);
    let start = create_point(4, 0);
    assert_eq!(surface.line_at(4), ContentRange::new(start, start));
}

#[cfg(feature = "markdown")]
#[test]
fn an_added_cell_is_no_character() {
    let document = Document::from_markdown("> ab", MarkdownSettings::default());
    let mut state = create_view(document, 20, 2);
    let mut surface = state.to_surface_mut();
    let bar = create_point(0, 0);
    assert_eq!(surface.character_at(bar), ContentRange::new(bar, bar));
}
