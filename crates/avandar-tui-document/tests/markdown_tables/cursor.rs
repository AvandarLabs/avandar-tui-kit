//! A cursor and a scroll position in a table.

use super::*;

#[test]
fn the_cursor_passes_over_borders_and_tabs() {
    use DocumentMotion::{Down, Left, Right, RowEnd, Up, WordForward};
    let mut state = create_table(&format!("{FILES}\n\nend"), 30);
    let steps = [
        (Down(0), cell(1, 2)),
        (Down(1), cell(3, 2)),
        (Right(3), cell(3, 5)),
        (Right(1), cell(3, 9)),
        (Left(1), cell(3, 5)),
        (WordForward(1), cell(3, 9)),
        (RowEnd, cell(3, 12)),
        (Right(1), cell(3, 12)),
        (Down(1), cell(4, 5)),
        (Down(1), cell(6, 0)),
        (Up(1), cell(4, 5)),
    ];
    for (motion, expected) in steps {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(state.cursor_cell(), Some(expected), "after {motion:?}");
    }
}

#[test]
fn borders_come_into_view_with_the_row_next_to_them() {
    let theme = dark_theme();
    let mut state = create_table(&format!("above\n\n{FILES}\n\nend"), 30);
    state.lay_out(Size::new(30, 3), &theme);
    let _ = state.apply(DocumentMotion::Down(4));
    state.lay_out(Size::new(30, 3), &theme);
    assert_eq!(state.cursor_cell(), Some(cell(6, 2)));
    assert_eq!(state.scroll_offset(), cell(5, 0));
    let _ = state.apply(DocumentMotion::Up(2));
    state.lay_out(Size::new(30, 3), &theme);
    assert_eq!(state.scroll_offset(), cell(2, 0));
    state.lay_out(Size::new(30, 1), &theme);
    assert_eq!(state.scroll_offset(), cell(3, 0));
}

#[test]
fn a_cursor_on_the_header_survives_the_form_without_it() {
    let mut state = create_table(FILES, 30);
    let _ = state.apply(DocumentMotion::Right(2));
    state.lay_out(Size::new(8, 20), &dark_theme());
    assert_eq!(state.cursor(), Some(position(0, 2)));
    assert!(state.cursor_cell().is_some());
    state.lay_out(Size::new(30, 20), &dark_theme());
    assert_eq!(state.cursor_cell(), Some(cell(1, 4)));
}

/// Scrolls one row at a time until the view is at `last_row`, and checks
/// that no call on the way stays where it is.
fn assert_scrolls_to(state: &mut DocumentState, step: i32, last_row: usize) {
    while state.scroll_offset().row != last_row {
        let before = state.scroll_offset().row;
        let moved = state.scroll_by(step);
        let after = state.scroll_offset().row;
        assert_eq!(
            moved.signum(),
            step,
            "stuck at row {before} of {:?}, view {} high, cursor {:?}: {:#?}",
            state.cursor_cell(),
            state.page_rows(),
            state.cursor(),
            drawn_rows(state)
        );
        let distance = usize::try_from(moved.unsigned_abs()).unwrap();
        assert_eq!(after.abs_diff(before), distance, "from row {before}");
    }
}

#[test]
fn one_row_scrolls_never_stick_at_a_border() {
    let documents = [
        FILES.to_owned(),
        format!("above\n\n{FILES}\n\nbelow"),
        format!("{FILES}\n\n{FILES}"),
    ];
    for markdown in &documents {
        for (width, height) in (1..=5).flat_map(|height| [(30, height), (8, height)]) {
            for has_cursor in [true, false] {
                let mut settings = DocumentSettings::default();
                settings.has_cursor = has_cursor;
                let document = Document::from_markdown(markdown, MarkdownSettings::default());
                let mut state = DocumentState::new(document, settings);
                state.lay_out(Size::new(width, height), &dark_theme());
                // A cursor cannot stand on a border, so a view of one row
                // stops at the first and the last row that says something.
                let (first_row, last_row) = if has_cursor && height == 1 {
                    let says_something = |row: &DocumentRow| {
                        (0..u32::from(width)).any(|column| row.source_at(column).is_some())
                    };
                    (
                        state.rows().iter().position(says_something).unwrap(),
                        state.rows().iter().rposition(says_something).unwrap(),
                    )
                } else {
                    (0, state.rows().len().saturating_sub(usize::from(height)))
                };
                assert_scrolls_to(&mut state, 1, last_row);
                assert_eq!(state.scroll_by(1), 0, "{markdown:?} at {width}x{height}");
                assert_scrolls_to(&mut state, -1, first_row);
                assert_eq!(state.scroll_by(-1), 0, "{markdown:?} at {width}x{height}");
            }
        }
    }
}

#[test]
fn a_resize_brings_the_bottom_border_back() {
    let theme = dark_theme();
    for markdown in [FILES.to_owned(), format!("{FILES}\n\nend")] {
        for (from_height, to_height) in [(1, 2), (1, 5), (10, 2), (10, 3)] {
            let mut state = create_table(&markdown, 30);
            state.lay_out(Size::new(30, from_height), &theme);
            let _ = state.apply(DocumentMotion::Down(2));
            state.lay_out(Size::new(30, from_height), &theme);
            assert_eq!(state.cursor_cell(), Some(cell(4, 2)));
            let shown = state.to_lines(Size::new(30, to_height), &theme);
            state.lay_out(Size::new(30, to_height), &theme);
            let lines = state.to_lines(Size::new(30, to_height), &theme);
            assert_eq!(shown, lines);
            assert!(
                lines_to_text(&lines).contains(&"└──────┴────────┘".to_owned()),
                "{from_height} to {to_height}: {lines:?}"
            );
        }
    }
}

#[test]
fn a_document_that_begins_with_a_table_opens_at_its_top_border() {
    let theme = dark_theme();
    for height in 1..=5 {
        let mut state = create_table(FILES, 30);
        state = DocumentState::new(state.document().clone(), state.settings().clone());
        state.lay_out(Size::new(30, height), &theme);
        // One row has room for the cursor's row alone.
        let expected_row = usize::from(height == 1);
        assert_eq!(state.scroll_offset(), cell(expected_row, 0), "{height}");
        if height > 1 {
            let lines = lines_to_text(&state.to_lines(Size::new(30, height), &theme));
            assert_eq!(lines[0], "┌──────┬────────┐");
        }
    }
}

#[test]
fn a_cursor_passes_over_a_row_that_draws_no_character() {
    for (markdown, width) in [
        ("| a |\n|-|\n| &#8203; |\n| b |", 20),
        ("| a | b |\n|-|-|\n| &#8203; | c |", 6),
    ] {
        let mut state = create_table(markdown, width);
        for _ in 0..state.rows().len() {
            let _ = state.apply(DocumentMotion::Down(1));
            let place = state.cursor_cell().unwrap();
            let row = &state.rows()[place.row];
            assert!(
                row.source_at(place.column).is_some(),
                "{markdown:?} {place:?}"
            );
        }
        let has_text =
            |row: &DocumentRow| (0..width).any(|column| row.source_at(u32::from(column)).is_some());
        let last_row = state.rows().iter().rposition(has_text);
        assert_eq!(
            state.cursor_cell().map(|place| place.row),
            last_row,
            "{markdown:?}"
        );
    }
}
