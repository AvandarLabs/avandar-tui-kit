//! Copying whole table records and their headers.

use avandar_tui_document::DocumentState;
use ratatui_mouse::{ContentPoint, ContentRange, SelectableSurface};

use super::{Cell, END, SHORT_ROW, assert_copies, copy, last_cell, markdown};

#[track_caller]
fn assert_drag(state: &mut DocumentState, start: Cell, end: Cell, expected: &str) {
    let end = last_cell(state, end);
    assert_copies(state, start, end, expected);
    assert_eq!(copy(state, end, start), expected);
}

#[test]
fn whole_records_keep_an_empty_first_column() {
    let table = "| File | Why |\n|-|-|\n| | one |\n| | two |\n| | end |";
    for width in [8, 14, 60] {
        let mut state = markdown(table, width);
        for (index, expected) in ["\tone", "\ttwo", "\tend"].into_iter().enumerate() {
            let row = state
                .rows()
                .iter()
                .position(|row| row.document_line() == index + 1)
                .unwrap();
            let mut surface = state.to_surface_mut();
            let range = surface.line_at(i64::try_from(row).unwrap());
            assert_eq!(surface.text(range), expected, "at {width}, record {index}");
            let backward = ContentRange::new(range.end, range.start);
            assert_eq!(surface.text(backward), expected);
            let cell_of =
                |point: ContentPoint| (usize::try_from(point.line).unwrap(), point.column);
            assert_drag(
                &mut state,
                cell_of(range.start),
                cell_of(range.end),
                expected,
            );
        }
    }
    let mut grid = markdown(table, 60);
    assert_drag(&mut grid, (4, 1), (4, 10), "tw");
    let mut stack = markdown(table, 8);
    assert_drag(&mut stack, (0, 0), END, "\tone\n\ttwo\n\tend");
}

#[test]
fn only_a_selected_source_header_is_copied() {
    let header = "| File | Status |\n|-|-|";
    let one = format!("{header}\n| a.rs | done |");
    let many = format!("{one}\n| b.rs | next |");
    for (table, records) in [(&one, "a.rs\tdone"), (&many, "a.rs\tdone\nb.rs\tnext")] {
        let mut grid = markdown(table, 30);
        assert_drag(&mut grid, (0, 0), END, &format!("File\tStatus\n{records}"));
        assert_drag(&mut grid, (2, 0), END, records);
        assert_drag(&mut grid, (0, 0), (0, 16), "");
        let mut stack = markdown(table, 8);
        assert_drag(&mut stack, (0, 0), END, records);
        assert_drag(&mut stack, (0, 0), (0, 4), "");
        assert_drag(&mut stack, (1, 0), (1, 1), "a.");
        let mut surface = stack.to_surface_mut();
        let first = surface.line_at(1);
        assert_eq!(surface.text(first), "a.rs\tdone");
        for width in [8, 30] {
            let mut crossed = markdown(&format!("intro\n\n{table}"), width);
            assert_drag(
                &mut crossed,
                (0, 0),
                END,
                &format!("intro\n\nFile\tStatus\n{records}"),
            );
        }
    }
    for width in [8, 30] {
        assert_drag(&mut markdown(header, width), (0, 0), END, "File\tStatus");
    }
    assert_drag(&mut markdown(SHORT_ROW, 8), (0, 0), END, "a.rs\nb.rs\tdone");
}

#[test]
fn a_trailing_empty_cell_adds_no_tab() {
    let mut trailing = markdown("| A | B |\n|-|-|\n| x | |", 8);
    assert_eq!(copy(&mut trailing, (0, 0), END), "x");
}

#[test]
fn borders_and_spacers_are_no_part_of_a_whole_record() {
    let table = "| File | Why |\n|-|-|\n| | one |\n| | two |\n| | end |";
    let mut grid = markdown(table, 60);
    for (row, expected) in [(3, "\tone"), (4, "\ttwo"), (5, "\tend")] {
        assert_copies(&mut grid, (row, 0), (row, u32::MAX), expected);
    }
    assert_copies(&mut grid, (3, 0), END, "\tone\n\ttwo\n\tend");
    let mut stack = markdown(table, 8);
    assert_copies(&mut stack, (3, 0), (4, u32::MAX), "\ttwo");
    assert_copies(&mut stack, (6, 0), (7, u32::MAX), "\tend");
    let mut header = markdown("| | A | B |\n|-|-|-|\n| x | y | z |", 60);
    assert_copies(&mut header, (1, 0), (1, u32::MAX), "\tA\tB");
}

#[test]
fn a_nested_record_keeps_its_first_tab_from_its_own_border() {
    let quoted = "> | File | Why |\n> |-|-|\n> | | one |\n> | | two |";
    let listed = "- | File | Why |\n  |-|-|\n  | | one |\n  | | two |";
    // The list's marker has a row of its own.
    for (table, row) in [(quoted, 3), (listed, 4)] {
        let mut grid = markdown(table, 60);
        for column in 0..=2 {
            assert_drag(&mut grid, (row, column), (row, u32::MAX), "\tone");
        }
        assert_drag(&mut grid, (row, 3), (row, u32::MAX), "one");
    }
    let mut stack = markdown(quoted, 10);
    assert_drag(&mut stack, (0, 2), (1, u32::MAX), "\tone");
    assert_drag(&mut stack, (0, 3), (1, u32::MAX), "one");
}
