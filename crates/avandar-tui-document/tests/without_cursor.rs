//! A view without a cursor: motions, keys and calls scroll it.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, LineOverflow,
};
use common::{cell, create_view_without_cursor, dark_theme, lines_to_text};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::widgets::Widget;

const DIGITS: &str = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";

#[test]
fn scrolling_returns_the_rows_moved_and_keeps_the_last_page_full() {
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    assert_eq!(state.scroll_by(2), 2);
    assert_eq!(state.scroll_by(-5), -2);
    assert_eq!(state.scroll_by(i32::MAX), 6);
    assert_eq!(state.scroll_by(1), 0);
    assert_eq!(state.scroll_by(i32::MIN), -6);
    assert_eq!(state.scroll_by(0), 0);
    let mut short = create_view_without_cursor(Document::from_text("a\nb"), 5, 4);
    assert_eq!(short.scroll_by(1), 0);
}

#[test]
fn the_ends_are_the_first_and_the_last_page() {
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    state.scroll_to_end();
    assert_eq!(state.scroll_offset(), cell(6, 0));
    state.scroll_to_start();
    assert_eq!(state.scroll_offset(), cell(0, 0));
}

#[test]
fn the_first_line_in_view_is_kept_across_a_resize() {
    let text = "one two three four\nfive six seven eight\nnine ten eleven twelve\nlast";
    let mut state = create_view_without_cursor(Document::from_text(text), 10, 2);
    state.scroll_by(3);
    let first = state.rows()[state.scroll_offset().row].clone();
    assert_eq!((first.document_line(), first.source_range()), (1, 9..14));
    state.lay_out(Size::new(30, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(1, 0));
    state.lay_out(Size::new(10, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(3, 0));
    state.lay_out(Size::new(10, 20), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 0));
    state.lay_out(Size::new(10, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(3, 0));
}

#[test]
fn motions_scroll() {
    use DocumentMotion::{
        Down, End, HalfPageDown, HalfPageUp, Left, PageDown, PageUp, Right, RowEnd, RowStart,
        Start, Up, WordBack, WordForward,
    };
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    let steps = [
        (Down(1), 1),
        (Down(2), 3),
        (Up(1), 2),
        (PageDown, 6),
        (PageDown, 6),
        (HalfPageUp, 4),
        (PageUp, 0),
        (HalfPageDown, 2),
        (End, 6),
        (Start, 0),
        (Left(1), 0),
        (Right(1), 0),
    ];
    for (motion, row) in steps {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(state.scroll_offset(), cell(row, 0), "after {motion:?}");
    }
    for motion in [WordForward(1), WordBack(1), RowStart, RowEnd] {
        assert_eq!(state.apply(motion), DocumentOutcome::Ignored);
    }
}

#[test]
fn sideways_scrolling_stops_at_the_widest_row() {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("0123456789\nabc"), settings);
    state.lay_out(Size::new(4, 2), &dark_theme());
    for (motion, column) in [
        (DocumentMotion::Right(2), 2),
        (DocumentMotion::Right(99), 6),
        (DocumentMotion::Left(1), 5),
        (DocumentMotion::Left(99), 0),
    ] {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(state.scroll_offset(), cell(0, column));
    }
}

fn press(state: &mut DocumentState, code: KeyCode, modifiers: KeyModifiers) -> DocumentOutcome {
    state.handle_key(&KeyEvent::new(code, modifiers))
}

#[test]
fn the_default_keys_scroll() {
    let text = "0\n1\n2\n3\n4\n5";
    let keys = [
        (KeyCode::Down, KeyModifiers::NONE, 1),
        (KeyCode::Up, KeyModifiers::NONE, 0),
        (KeyCode::PageDown, KeyModifiers::NONE, 2),
        (KeyCode::PageUp, KeyModifiers::NONE, 0),
        (KeyCode::End, KeyModifiers::NONE, 4),
        (KeyCode::Home, KeyModifiers::NONE, 0),
        (KeyCode::End, KeyModifiers::CONTROL, 4),
        (KeyCode::Home, KeyModifiers::CONTROL, 0),
    ];
    let mut state = create_view_without_cursor(Document::from_text(text), 5, 2);
    for (code, modifiers, row) in keys {
        assert_eq!(
            press(&mut state, code, modifiers),
            DocumentOutcome::Consumed
        );
        assert_eq!(
            state.scroll_offset(),
            cell(row, 0),
            "after {code} {modifiers}"
        );
    }
    for code in [KeyCode::Left, KeyCode::Right] {
        let outcome = press(&mut state, code, KeyModifiers::NONE);
        assert_eq!(outcome, DocumentOutcome::Ignored);
    }
}

/// A view that scrolls both ways, moved to row 3 and column 2.
fn create_scrolled_view() -> DocumentState {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    let text = "0123456789\n1\n2\n3\n4\n5";
    let mut state = DocumentState::new(Document::from_text(text), settings);
    state.lay_out(Size::new(4, 2), &dark_theme());
    state.scroll_by(3);
    assert_eq!(
        state.apply(DocumentMotion::Right(2)),
        DocumentOutcome::Consumed
    );
    assert_eq!(state.scroll_offset(), cell(3, 2));
    state
}

#[test]
fn a_size_without_cells_keeps_the_place() {
    let mut state = create_scrolled_view();
    for size in [Size::ZERO, Size::new(0, 2), Size::new(4, 0)] {
        state.lay_out(size, &dark_theme());
        state.lay_out(Size::new(4, 2), &dark_theme());
        assert_eq!(state.scroll_offset(), cell(3, 2), "after {size}");
    }
}

#[test]
fn nothing_moves_while_the_size_has_no_cells() {
    use DocumentMotion::{Down, End, Left, PageDown, Right, Start, Up};
    let mut state = create_scrolled_view();
    state.lay_out(Size::ZERO, &dark_theme());
    for motion in [
        Down(0),
        Down(1),
        Up(1),
        Left(1),
        Right(1),
        PageDown,
        Start,
        End,
    ] {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
    }
    assert_eq!(state.scroll_by(1), 0);
    state.scroll_to_start();
    state.scroll_to_end();
    state.lay_out(Size::new(4, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(3, 2));
}

#[test]
fn a_motion_by_no_rows_keeps_the_place_of_a_smaller_view() {
    for motion in [
        DocumentMotion::Down(0),
        DocumentMotion::Up(0),
        DocumentMotion::Left(1),
        DocumentMotion::Right(1),
    ] {
        let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
        state.scroll_by(5);
        state.lay_out(Size::new(5, 20), &dark_theme());
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(state.scroll_by(0), 0);
        state.lay_out(Size::new(5, 4), &dark_theme());
        assert_eq!(state.scroll_offset(), cell(5, 0), "after {motion:?}");
    }
}

#[test]
fn another_document_keeps_the_place_only_as_far_as_it_reaches() {
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    state.scroll_by(5);
    state.replace_document(Document::from_text(DIGITS));
    assert_eq!(state.scroll_offset(), cell(5, 0));
    for other in ["x", ""] {
        state.scroll_by(5);
        state.replace_document(Document::from_text(other));
        state.replace_document(Document::from_text(DIGITS));
        assert_eq!(state.scroll_offset(), cell(0, 0), "after {other:?}");
    }
}

#[test]
fn a_document_replaced_while_there_are_no_cells_forgets_the_old_place() {
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    state.scroll_by(5);
    state.lay_out(Size::ZERO, &dark_theme());
    state.replace_document(Document::from_text("x"));
    state.lay_out(Size::new(5, 4), &dark_theme());
    state.replace_document(Document::from_text(DIGITS));
    assert_eq!(state.scroll_offset(), cell(0, 0));
}

#[test]
fn going_to_the_start_of_an_empty_document_is_kept() {
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    state.scroll_by(5);
    state.replace_document(Document::from_text(""));
    state.scroll_to_start();
    state.replace_document(Document::from_text(DIGITS));
    assert_eq!(state.scroll_offset(), cell(0, 0));
}

/// A way of moving the view sideways or to an end.
type Pan = fn(&mut DocumentState);

#[test]
fn a_followed_column_is_drawn_as_it_is_listed_after_panning() {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    let size = Size::new(4, 1);
    let theme = dark_theme();
    let moves: [(u32, Pan); 4] = [
        (0, |state| {
            let _ = state.apply(DocumentMotion::Right(3));
        }),
        (9, |state| {
            let _ = state.apply(DocumentMotion::Left(3));
        }),
        (9, DocumentState::scroll_to_start),
        (9, DocumentState::scroll_to_end),
    ];
    for (index, (column, pan)) in moves.into_iter().enumerate() {
        let document = Document::from_text("0123456789");
        let mut state = DocumentState::new(document, settings.clone());
        state.follow_column(Some(column));
        state.lay_out(size, &theme);
        pan(&mut state);
        let listed = lines_to_text(&state.to_lines(size, &theme));
        let mut buffer = Buffer::empty(Rect::new(0, 0, 4, 1));
        state.to_widget_mut(&theme).render(buffer.area, &mut buffer);
        let drawn: String = buffer
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect();
        assert_eq!(listed, [drawn], "move {index}");
        state.follow_column(None);
        state.lay_out(size, &theme);
        state.scroll_to_start();
        let _ = state.apply(DocumentMotion::Right(3));
        state.lay_out(size, &theme);
        assert_eq!(state.scroll_offset(), cell(0, 3), "move {index}");
    }
}
