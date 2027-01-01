//! The cursor is a place in the text.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState,
};
use common::{
    FAMILY, cell, create_view, create_view_without_cursor, dark_theme, lines_to_text, position,
};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

fn apply(state: &mut DocumentState, motion: DocumentMotion) {
    assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
}

#[test]
fn it_starts_at_the_first_character() {
    let state = create_view(Document::from_text("one\ntwo"), 10, 5);
    assert_eq!(state.cursor(), Some(position(0, 0)));
    assert_eq!(state.cursor_cell(), Some(cell(0, 0)));
}

#[test]
fn it_stays_on_its_character_at_every_width() {
    let text = "one two three four five six seven eight nine ten eleven";
    let mut state = create_view(Document::from_text(text), 20, 3);
    apply(&mut state, DocumentMotion::WordForward(8));
    let place = position(0, text.find("nine").unwrap());
    for width in [3, 4, 5, 7, 10, 13, 17, 25, 40, 80, 20] {
        state.lay_out(Size::new(width, 3), &dark_theme());
        assert_eq!(state.cursor(), Some(place));
        let cell = state.cursor_cell().unwrap();
        let row = &state.rows()[cell.row];
        let source = row.source_at(cell.column).unwrap();
        assert_eq!((source.start, source.len()), (place.offset, 1));
    }
    assert_eq!(state.cursor_cell(), Some(cell(2, 0)));
}

#[test]
fn it_never_stands_inside_a_wide_character() {
    let flags = "\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x";
    let mut regrouped = create_view(Document::from_text(flags), 4, 2);
    for motion in [
        DocumentMotion::Right(1),
        DocumentMotion::Right(1),
        DocumentMotion::Left(1),
    ] {
        apply(&mut regrouped, motion);
        assert_ne!(regrouped.cursor(), Some(position(0, 11)));
    }
    let mut state = create_view(Document::from_text(format!("a界{FAMILY}b\nabcdef")), 10, 5);
    let mut columns = Vec::new();
    for _ in 0..5 {
        columns.push(state.cursor_cell().unwrap().column);
        apply(&mut state, DocumentMotion::Right(1));
    }
    assert_eq!(columns, [0, 1, 3, 5, 6]);
    apply(&mut state, DocumentMotion::Down(1));
    apply(&mut state, DocumentMotion::Left(4));
    assert_eq!(state.cursor_cell(), Some(cell(1, 1)));
    apply(&mut state, DocumentMotion::Right(1));
    apply(&mut state, DocumentMotion::Up(1));
    assert_eq!(state.cursor(), Some(position(0, 1)));
    assert_eq!(state.cursor_cell(), Some(cell(0, 1)));
}

#[test]
fn a_place_the_wrap_dropped_is_shown_on_the_next_row() {
    let mut state = create_view(Document::from_text("one two  three"), 20, 5);
    apply(&mut state, DocumentMotion::Right(8));
    assert_eq!(state.cursor_cell(), Some(cell(0, 8)));
    state.lay_out(Size::new(8, 5), &dark_theme());
    assert_eq!(state.cursor(), Some(position(0, 8)));
    assert_eq!(state.cursor_cell(), Some(cell(1, 0)));
    state.lay_out(Size::new(20, 5), &dark_theme());
    assert_eq!(state.cursor_cell(), Some(cell(0, 8)));
}

#[test]
fn it_can_stand_after_the_last_character_when_there_is_a_cell() {
    let mut state = create_view(Document::from_text("abc\nabcde"), 5, 5);
    apply(&mut state, DocumentMotion::Right(9));
    assert_eq!(state.cursor(), Some(position(0, 3)));
    apply(&mut state, DocumentMotion::Left(1));
    assert_eq!(state.cursor(), Some(position(0, 2)));
    apply(&mut state, DocumentMotion::Down(1));
    apply(&mut state, DocumentMotion::Right(9));
    assert_eq!(state.cursor(), Some(position(1, 4)));
}

#[test]
fn it_passes_over_the_blanks_of_an_aligned_line() {
    let line = Line::from("ab").right_aligned();
    let mut state = create_view(Document::from_lines([line, Line::default()]), 6, 3);
    assert_eq!(state.cursor_cell(), Some(cell(0, 4)));
    apply(&mut state, DocumentMotion::Down(1));
    assert_eq!(state.cursor_cell(), Some(cell(1, 0)));
    apply(&mut state, DocumentMotion::Up(1));
    assert_eq!(state.cursor_cell(), Some(cell(0, 4)));
}

#[test]
fn it_moves_back_only_as_far_as_new_content_requires() {
    let mut state = create_view(Document::from_text("one\ntwo\nthree four"), 20, 2);
    apply(&mut state, DocumentMotion::Down(2));
    apply(&mut state, DocumentMotion::Right(7));
    state.replace_document(Document::from_text("one\ntwo\nthree four five"));
    assert_eq!(state.cursor(), Some(position(2, 7)));
    assert_eq!(state.scroll_offset(), cell(1, 0));
    state.replace_document(Document::from_text(format!("one\ntwo\nthree {FAMILY}")));
    assert_eq!(state.cursor(), Some(position(2, 6)));
    state.replace_document(Document::from_text("one\nab"));
    assert_eq!(state.cursor(), Some(position(1, 2)));
    assert_eq!(state.scroll_offset(), cell(0, 0));
    state.replace_document(Document::from_text(""));
    assert_eq!(state.cursor(), Some(position(0, 0)));
    assert_eq!(state.cursor_cell(), None);
}

#[test]
fn its_place_on_screen_follows_the_scroll_position() {
    let area = Rect::new(3, 2, 10, 2);
    let mut state = create_view(Document::from_text("one\ntwo\nthree"), 10, 2);
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(3, 2))
    );
    apply(&mut state, DocumentMotion::Down(2));
    apply(&mut state, DocumentMotion::Right(1));
    assert_eq!(state.cursor_screen_position(area), None);
    state.lay_out(area.as_size(), &dark_theme());
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(4, 3))
    );
}

#[test]
fn a_view_without_one_has_none() {
    let state = create_view_without_cursor(Document::from_text("one"), 10, 2);
    assert_eq!(state.cursor(), None);
    assert_eq!(state.cursor_cell(), None);
    assert_eq!(state.cursor_screen_position(Rect::new(0, 0, 10, 2)), None);
}

#[test]
fn an_empty_document_and_a_state_before_its_layout_have_no_cursor_cell() {
    let mut state = DocumentState::new(Document::from_text("one two"), DocumentSettings::default());
    apply(&mut state, DocumentMotion::WordForward(1));
    apply(&mut state, DocumentMotion::End);
    assert_eq!(state.cursor(), Some(position(0, 0)));
    assert_eq!(state.cursor_cell(), None);
    let mut empty = create_view(Document::from_text(""), 10, 2);
    apply(&mut empty, DocumentMotion::Down(1));
    assert_eq!(empty.cursor_cell(), None);
    for motion in [DocumentMotion::End, DocumentMotion::RowEnd] {
        apply(&mut empty, motion);
    }
    assert_eq!(empty.scroll_by(1), 0);
    empty.scroll_to_end();
    assert_eq!(empty.cursor(), Some(position(0, 0)));
}

#[test]
fn in_a_row_that_fills_the_view_the_end_is_shown_on_the_last_character() {
    let size = Size::new(5, 1);
    let mut state = create_view(Document::from_text("ab cd "), 5, 1);
    apply(&mut state, DocumentMotion::WordForward(9));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.cursor(), Some(position(0, 5)));
    assert_eq!(state.cursor_cell(), Some(cell(0, 4)));
    assert_eq!(state.scroll_offset(), cell(0, 0));
    assert_eq!(
        lines_to_text(&state.to_lines(size, &dark_theme())),
        ["ab cd"]
    );

    let mut narrowed = create_view(Document::from_text("abc"), 10, 1);
    apply(&mut narrowed, DocumentMotion::Right(9));
    let size = Size::new(3, 1);
    narrowed.lay_out(size, &dark_theme());
    assert_eq!(narrowed.cursor_cell(), Some(cell(0, 2)));
    assert_eq!(narrowed.scroll_offset(), cell(0, 0));
    apply(&mut narrowed, DocumentMotion::Right(1));
    assert_eq!(narrowed.cursor(), Some(position(0, 3)));
    narrowed.lay_out(Size::new(10, 1), &dark_theme());
    assert_eq!(narrowed.cursor_cell(), Some(cell(0, 3)));
}

#[test]
fn rows_that_start_inside_a_cluster_do_not_hold_it_back() {
    // A zero width space makes the drawn flags pair up otherwise than the
    // text's own, so the second row starts inside a cluster.
    for (tail, expected) in [("x", [0, 1, 2, 2, 1, 0, 0]), ("", [0, 1, 2, 2, 0, 0, 0])] {
        let text = format!("\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}{tail}\ny");
        let mut state = create_view(Document::from_text(text), 2, 9);
        let mut rows = vec![0];
        for motion in [DocumentMotion::Down(1); 3]
            .into_iter()
            .chain([DocumentMotion::Up(1); 3])
        {
            apply(&mut state, motion);
            rows.push(state.cursor_cell().unwrap().row);
        }
        assert_eq!(rows, expected, "tail {tail:?}");
    }
}
