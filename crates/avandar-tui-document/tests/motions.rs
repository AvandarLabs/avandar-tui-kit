//! Every motion of a cursor.

mod common;

#[cfg(feature = "markdown")]
use avandar_tui_document::MarkdownSettings;
use avandar_tui_document::{Document, DocumentMotion, DocumentOutcome, DocumentState};
#[cfg(feature = "markdown")]
use common::cell;
use common::{create_view, dark_theme, position};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

/// `one two` wraps at width 7: rows `one two`, `three`, ``, `four`.
const TEXT: &str = "one two three\n\nfour";

fn cursor_after(state: &mut DocumentState, motions: &[DocumentMotion]) -> (usize, u32) {
    for motion in motions {
        assert_eq!(state.apply(*motion), DocumentOutcome::Consumed);
    }
    let cell = state.cursor_cell().unwrap();
    (cell.row, cell.column)
}

fn land(motions: &[DocumentMotion]) -> (usize, u32) {
    cursor_after(&mut create_view(Document::from_text(TEXT), 7, 2), motions)
}

#[test]
fn rows_and_characters() {
    use DocumentMotion::{Down, Left, Right, Up};
    assert_eq!(land(&[Down(1)]), (1, 0));
    assert_eq!(land(&[Down(3)]), (3, 0));
    assert_eq!(land(&[Down(99), Up(2)]), (1, 0));
    assert_eq!(land(&[Down(99), Up(99)]), (0, 0));
    assert_eq!(land(&[Right(4)]), (0, 4));
    assert_eq!(land(&[Right(99)]), (0, 6));
    assert_eq!(land(&[Right(4), Left(3)]), (0, 1));
    assert_eq!(land(&[Right(4), Left(99)]), (0, 0));
    assert_eq!(land(&[Down(1), Left(1)]), (1, 0));
}

#[test]
fn a_count_of_zero_moves_nothing() {
    use DocumentMotion::{Down, Left, Right, Up, WordBack, WordForward};
    for motion in [
        Down(0),
        Up(0),
        Left(0),
        Right(0),
        WordForward(0),
        WordBack(0),
    ] {
        assert_eq!(land(&[Down(1), Right(2), motion]), (1, 2));
    }
}

#[test]
fn a_column_is_kept_past_shorter_rows() {
    use DocumentMotion::{Down, Left, Right, RowEnd, Up};
    let text = "abcdefgh\nab\n\nabcdefgh";
    let mut state = create_view(Document::from_text(text), 20, 9);
    assert_eq!(cursor_after(&mut state, &[Right(6), Down(1)]), (1, 1));
    assert_eq!(cursor_after(&mut state, &[Down(1)]), (2, 0));
    assert_eq!(cursor_after(&mut state, &[Down(1)]), (3, 6));
    assert_eq!(cursor_after(&mut state, &[Up(2), Left(1), Up(1)]), (0, 0));
    assert_eq!(cursor_after(&mut state, &[RowEnd, Down(3)]), (3, 7));
}

#[test]
fn words_cross_rows_and_lines() {
    use DocumentMotion::{WordBack, WordForward};
    assert_eq!(land(&[WordForward(1)]), (0, 4));
    assert_eq!(land(&[WordForward(2)]), (1, 0));
    assert_eq!(land(&[WordForward(3)]), (3, 0));
    assert_eq!(land(&[WordForward(4)]), (3, 3));
    assert_eq!(land(&[WordForward(4), WordBack(1)]), (3, 0));
    assert_eq!(land(&[WordForward(4), WordBack(2)]), (1, 0));
    assert_eq!(land(&[WordForward(4), WordBack(99)]), (0, 0));
}

#[test]
fn a_word_starts_after_whitespace_only() {
    use DocumentMotion::WordForward;
    let text = "  a-b, c\t\u{200B}d";
    let mut state = create_view(Document::from_text(text), 40, 2);
    let mut offsets = Vec::new();
    for _ in 0..3 {
        cursor_after(&mut state, &[WordForward(1)]);
        offsets.push(state.cursor().unwrap().offset);
    }
    let last = text.find('d').unwrap();
    assert_eq!(offsets, [2, 7, last]);
}

#[test]
fn pages_and_ends() {
    use DocumentMotion::{
        Down, End, HalfPageDown, HalfPageUp, PageDown, PageUp, Right, RowEnd, RowStart, Start,
    };
    assert_eq!(land(&[PageDown]), (2, 0));
    assert_eq!(land(&[PageDown, PageDown]), (3, 0));
    assert_eq!(land(&[End, PageUp]), (1, 0));
    assert_eq!(land(&[HalfPageDown]), (1, 0));
    assert_eq!(land(&[End, HalfPageUp]), (2, 0));
    assert_eq!(land(&[Right(3), End]), (3, 0));
    assert_eq!(land(&[End, Start]), (0, 0));
    assert_eq!(land(&[Down(1), RowEnd]), (1, 4));
    assert_eq!(land(&[Down(1), RowEnd, RowStart]), (1, 0));
    assert_eq!(land(&[Down(2), RowEnd]), (2, 0));
}

#[test]
fn half_a_page_is_at_least_one_row() {
    let mut state = create_view(Document::from_text("a\nb\nc"), 5, 1);
    assert_eq!(
        cursor_after(&mut state, &[DocumentMotion::HalfPageDown]),
        (1, 0)
    );
}

#[test]
fn a_page_is_the_hosts_own_height_without_drawing() {
    let text = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";
    let mut state = create_view(Document::from_text(text), 5, 4);
    assert_eq!(state.page_rows(), 4);
    assert_eq!(
        cursor_after(&mut state, &[DocumentMotion::PageDown]),
        (4, 0)
    );
    state.lay_out(Size::new(5, 3), &dark_theme());
    assert_eq!(state.page_rows(), 3);
    assert_eq!(
        cursor_after(&mut state, &[DocumentMotion::PageDown]),
        (7, 0)
    );
}

fn press(state: &mut DocumentState, code: KeyCode, modifiers: KeyModifiers) -> DocumentOutcome {
    state.handle_key(&KeyEvent::new(code, modifiers))
}

#[test]
fn the_default_keys_move_a_cursor() {
    let text = "one two\nthree\nfour\nfive";
    let keys = [
        (KeyCode::Down, KeyModifiers::NONE, position(1, 0)),
        (KeyCode::Right, KeyModifiers::NONE, position(1, 1)),
        (KeyCode::Left, KeyModifiers::NONE, position(1, 0)),
        (KeyCode::End, KeyModifiers::NONE, position(1, 4)),
        (KeyCode::Home, KeyModifiers::NONE, position(1, 0)),
        (KeyCode::PageDown, KeyModifiers::NONE, position(3, 0)),
        (KeyCode::PageUp, KeyModifiers::NONE, position(1, 0)),
        (KeyCode::Up, KeyModifiers::NONE, position(0, 0)),
        (KeyCode::End, KeyModifiers::CONTROL, position(3, 0)),
        (KeyCode::Home, KeyModifiers::CONTROL, position(0, 0)),
    ];
    let mut state = create_view(Document::from_text(text), 10, 2);
    for (code, modifiers, place) in keys {
        assert_eq!(
            press(&mut state, code, modifiers),
            DocumentOutcome::Consumed
        );
        assert_eq!(state.cursor(), Some(place), "after {code} {modifiers}");
    }
}

#[test]
fn every_other_key_is_left_to_the_app() {
    let mut state = create_view(Document::from_text(TEXT), 10, 2);
    let keys = [
        (KeyCode::Char('j'), KeyModifiers::NONE),
        (KeyCode::Char(' '), KeyModifiers::NONE),
        (KeyCode::Enter, KeyModifiers::NONE),
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Down, KeyModifiers::ALT),
        (KeyCode::Right, KeyModifiers::CONTROL),
        (KeyCode::Down, KeyModifiers::SHIFT),
        (KeyCode::PageDown, KeyModifiers::CONTROL),
    ];
    for (code, modifiers) in keys {
        assert_eq!(press(&mut state, code, modifiers), DocumentOutcome::Ignored);
    }
    let release = KeyEvent::new_with_kind(KeyCode::Down, KeyModifiers::NONE, KeyEventKind::Release);
    assert_eq!(state.handle_key(&release), DocumentOutcome::Ignored);
    assert_eq!(state.cursor(), Some(position(0, 0)));
    let repeat = KeyEvent::new_with_kind(KeyCode::Down, KeyModifiers::NONE, KeyEventKind::Repeat);
    assert_eq!(state.handle_key(&repeat), DocumentOutcome::Consumed);
}

#[test]
fn a_chosen_column_does_not_outlive_the_width_it_was_chosen_at() {
    use DocumentMotion::{Down, Right};
    let long = "abcdefghijklmnopqrst";
    let text = format!("{long}\nxx\nabcdefgh");
    // Narrowing, then widening.
    for (before, after) in [(30, 10), (10, 30)] {
        let short = text.replace(long, "abcdefghij");
        let mut state = create_view(Document::from_text(short), before, 9);
        assert_eq!(cursor_after(&mut state, &[Right(7), Down(1)]), (1, 1));
        state.lay_out(Size::new(after, 9), &dark_theme());
        assert_eq!(
            cursor_after(&mut state, &[Down(1)]),
            (2, 1),
            "{before} to {after}"
        );
    }
    // A height or a size without cells changes no column.
    let mut state = create_view(Document::from_text(text), 30, 9);
    assert_eq!(cursor_after(&mut state, &[Right(7), Down(1)]), (1, 1));
    state.lay_out(Size::ZERO, &dark_theme());
    state.lay_out(Size::new(30, 5), &dark_theme());
    assert_eq!(cursor_after(&mut state, &[Down(1)]), (2, 7));
}

#[test]
fn left_never_moves_forward() {
    let mut state = create_view(Document::from_text("one two  three"), 20, 5);
    cursor_after(&mut state, &[DocumentMotion::Right(8)]);
    state.lay_out(Size::new(8, 5), &dark_theme());
    assert_eq!(cursor_after(&mut state, &[DocumentMotion::Left(1)]), (1, 0));
    assert_eq!(state.cursor(), Some(position(0, 8)));
}

#[test]
fn a_motion_with_nowhere_to_go_keeps_the_place_after_the_text() {
    use DocumentMotion::{
        Down, HalfPageDown, HalfPageUp, PageDown, PageUp, Right, Up, WordForward,
    };
    for width in [3, 10] {
        for motion in [
            Down(1),
            Up(1),
            PageDown,
            PageUp,
            HalfPageDown,
            HalfPageUp,
            WordForward(1),
        ] {
            let mut state = create_view(Document::from_text("abc"), 10, 2);
            cursor_after(&mut state, &[Right(9)]);
            state.lay_out(Size::new(width, 2), &dark_theme());
            cursor_after(&mut state, &[motion]);
            assert_eq!(
                state.cursor(),
                Some(position(0, 3)),
                "{motion:?} at {width}"
            );
        }
    }
}

#[cfg(feature = "markdown")]
/// At 12 cells this table is stacked, and its header line draws no row.
const STACKED: &str = "| Name | Status flag | Owner of it | Due |\n|-|-|-|-|\n| a | b | c | d |";

#[cfg(feature = "markdown")]
#[test]
fn a_word_motion_passes_a_line_that_draws_no_row() {
    use DocumentMotion::{WordBack, WordForward};
    let mut state = create_view(
        Document::from_markdown(STACKED, MarkdownSettings::default()),
        12,
        9,
    );
    let _ = state.apply(WordForward(1));
    assert_eq!(state.cursor(), Some(position(1, 2)));
    let _ = state.apply(WordBack(1));
    assert_eq!(state.cursor(), Some(position(1, 0)));
    let first = state.cursor_cell();
    let _ = state.apply(WordBack(99));
    assert_eq!(state.cursor(), Some(position(1, 0)));
    assert_eq!(state.cursor_cell(), first);
}

#[cfg(feature = "markdown")]
#[test]
fn a_cursor_on_a_line_without_rows_is_shown_at_the_start_of_the_next() {
    let mut state = create_view(
        Document::from_markdown(STACKED, MarkdownSettings::default()),
        12,
        9,
    );
    let start = state.cursor_cell();
    state.lay_out(Size::new(60, 9), &dark_theme());
    let _ = state.apply(DocumentMotion::Right(8));
    assert_eq!(state.cursor().map(|cursor| cursor.line), Some(0));
    state.lay_out(Size::new(12, 9), &dark_theme());
    assert_eq!(state.cursor_cell(), start);
}

#[cfg(feature = "markdown")]
#[test]
fn a_first_word_motion_moves_past_an_empty_first_cell() {
    let table = "| Name | Status flag | Owner of it | Due |\n|-|-|-|-|\n|  | b | c |  |";
    let document = Document::from_markdown(table, MarkdownSettings::default());
    let mut state = create_view(document, 8, 12);
    let start = state.cursor_cell();
    let _ = state.apply(DocumentMotion::WordForward(1));
    assert_eq!(state.cursor(), Some(position(1, 3)));
    assert_ne!(state.cursor_cell(), start);
}

#[cfg(feature = "markdown")]
#[test]
fn a_word_motion_ends_on_the_last_text_before_a_blank_table_row() {
    for width in [30, 8] {
        let table = "| a b c | x |\n|-|-|\n| d e f | y |\n|  |  |";
        let document = Document::from_markdown(table, MarkdownSettings::default());
        let mut state = create_view(document, width, 20);
        for _ in 0..20 {
            let before = state.cursor_cell();
            let _ = state.apply(DocumentMotion::WordForward(1));
            assert!(state.cursor_cell() >= before, "at {width}");
        }
        assert_eq!(state.cursor(), Some(position(1, 6)), "at {width}");
    }
}

#[cfg(feature = "markdown")]
#[test]
fn with_no_further_word_the_cursor_stays_on_text() {
    use DocumentMotion::{Down, WordBack, WordForward};
    let table = "| first | last | \n|-|-|\n| foo | bar |\n| | |";
    let document = Document::from_markdown(table, MarkdownSettings::default());
    let mut state = create_view(document, 16, 8);
    cursor_after(&mut state, &[Down(1)]);
    for (motion, offset, drawn) in [
        (WordForward(1), 4, cell(3, 10)),
        (WordForward(1), 6, cell(3, 12)),
        (WordBack(1), 4, cell(3, 10)),
    ] {
        let _ = state.apply(motion);
        assert_eq!(state.cursor(), Some(position(1, offset)), "{motion:?}");
        assert_eq!(state.cursor_cell(), Some(drawn), "{motion:?}");
    }
}

#[cfg(feature = "markdown")]
#[test]
fn going_back_past_the_first_word_keeps_to_text() {
    use DocumentMotion::{WordBack, WordForward};
    let table = "| Name | Status flag | Owner of it | Due |\n|-|-|-|-|\n|  | b | c |  |";
    let document = Document::from_markdown(table, MarkdownSettings::default());
    let mut state = create_view(document, 8, 3);
    let mut places = Vec::new();
    for motion in [WordForward(1), WordBack(1), WordBack(1), WordForward(1)] {
        let _ = state.apply(motion);
        let drawn = state.cursor_cell().unwrap();
        let source = state.rows()[drawn.row].source_at(drawn.column);
        places.push((state.cursor().unwrap(), drawn, source));
    }
    let b = places[1].1;
    let c = places[0].1;
    assert!(b.row < c.row);
    let on_b = (position(1, 1), b, Some(1..2));
    let on_c = (position(1, 3), c, Some(3..4));
    assert_eq!(places, [on_c.clone(), on_b.clone(), on_b, on_c]);
}

#[cfg(feature = "markdown")]
#[test]
fn a_count_of_zero_keeps_a_scrolled_view() {
    use DocumentMotion::{Down, Left, Right, Up, WordBack, WordForward};
    let table = "| a | b |\n|-|-|\n|x|y|\n|c|d|";
    for motion in [
        Down(0),
        Up(0),
        Left(0),
        Right(0),
        WordForward(0),
        WordBack(0),
    ] {
        let document = Document::from_markdown(table, MarkdownSettings::default());
        let mut state = create_view(document, 10, 2);
        assert_eq!(state.scroll_by(1), 1);
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        state.lay_out(Size::new(10, 2), &dark_theme());
        assert_eq!(state.scroll_offset(), cell(1, 0), "{motion:?}");
        // A motion that stops at an edge still shows the border there.
        let _ = state.apply(Up(1));
        state.lay_out(Size::new(10, 2), &dark_theme());
        assert_eq!(state.scroll_offset(), cell(0, 0), "{motion:?}");
    }
}
