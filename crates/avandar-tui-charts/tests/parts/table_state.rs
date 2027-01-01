use avandar_tui_charts::{
    DataTable, DataTableMotion, DataTableOutcome, DataTableState, TableColumn, TableRow,
};
use ratatui::{layout::Size, text::Line};

use crate::garden::{browse, create_grid, theme};

const EVERY_MOTION: [DataTableMotion; 13] = [
    DataTableMotion::PreviousRow,
    DataTableMotion::NextRow,
    DataTableMotion::FirstRow,
    DataTableMotion::LastRow,
    DataTableMotion::PageUp,
    DataTableMotion::PageDown,
    DataTableMotion::PreviousColumn,
    DataTableMotion::NextColumn,
    DataTableMotion::FirstColumn,
    DataTableMotion::LastColumn,
    DataTableMotion::FirstVisibleColumn,
    DataTableMotion::LastVisibleColumn,
    DataTableMotion::Activate,
];

/// `num_rows` rows with four lines of notes, and three rows of headings.
fn create_noted_grid(num_rows: usize) -> DataTable {
    create_grid(num_rows, 8).with_notes(vec![Line::raw("a note"); 4])
}

/// The selected cell and the first body line.
fn find_place(state: &DataTableState, table: &DataTable) -> (Option<usize>, Option<usize>, usize) {
    (
        state.selected_row(table),
        state.selected_column(table),
        state.scroll_position().0,
    )
}

fn go(state: &mut DataTableState, motion: DataTableMotion, times: usize) {
    for _ in 0..times {
        assert_eq!(state.apply(motion), DataTableOutcome::Consumed);
    }
}

/// A state recorded for `table` with a page of five rows.
fn create_state(table: &DataTable) -> DataTableState {
    let mut state = DataTableState::new();
    state.record_size(table, Size::new(60, 8));
    assert_eq!(state.page_rows(), 5);
    state
}

#[test]
fn motions_wait_for_the_first_record() {
    let mut state = DataTableState::new();
    for motion in EVERY_MOTION {
        assert_eq!(state.apply(motion), DataTableOutcome::Ignored);
    }
    assert_eq!(state, DataTableState::new());
    for table in [create_grid(0, 3), create_grid(3, 0)] {
        state.record_size(&table, Size::new(60, 8));
        assert_eq!(
            state.apply(DataTableMotion::Activate),
            DataTableOutcome::Ignored
        );
    }
}

#[test]
fn a_motion_stops_at_the_ends() {
    let table = create_grid(3, 4);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::PreviousRow, 2);
    go(&mut state, DataTableMotion::PreviousColumn, 2);
    assert_eq!(
        state.apply(DataTableMotion::Activate),
        DataTableOutcome::Activated { row: 0, column: 0 }
    );
    go(&mut state, DataTableMotion::NextRow, 9);
    go(&mut state, DataTableMotion::NextColumn, 9);
    assert_eq!(
        state.apply(DataTableMotion::Activate),
        DataTableOutcome::Activated { row: 2, column: 3 }
    );
    go(&mut state, DataTableMotion::FirstRow, 1);
    go(&mut state, DataTableMotion::FirstColumn, 1);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 0));
    go(&mut state, DataTableMotion::LastRow, 1);
    go(&mut state, DataTableMotion::LastColumn, 1);
    assert_eq!(find_place(&state, &table), (Some(2), Some(3), 0));
}

#[test]
fn rows_scroll_just_enough_and_notes_can_be_read() {
    let table = create_noted_grid(10);
    let mut state = create_state(&table);
    assert_eq!(state.scroll_position(), (0, 9));
    go(&mut state, DataTableMotion::NextRow, 4);
    assert_eq!(find_place(&state, &table), (Some(4), Some(0), 0));
    go(&mut state, DataTableMotion::NextRow, 1);
    assert_eq!(find_place(&state, &table), (Some(5), Some(0), 1));
    go(&mut state, DataTableMotion::NextRow, 4);
    assert_eq!(find_place(&state, &table), (Some(9), Some(0), 5));
    // On from the last row, one line of the notes at a time.
    go(&mut state, DataTableMotion::NextRow, 3);
    assert_eq!(find_place(&state, &table), (Some(9), Some(0), 8));
    go(&mut state, DataTableMotion::NextRow, 9);
    assert_eq!(find_place(&state, &table), (Some(9), Some(0), 9));
    go(&mut state, DataTableMotion::PreviousRow, 1);
    assert_eq!(find_place(&state, &table), (Some(8), Some(0), 8));
    go(&mut state, DataTableMotion::FirstRow, 1);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 0));
    go(&mut state, DataTableMotion::LastRow, 1);
    assert_eq!(find_place(&state, &table), (Some(9), Some(0), 9));
}

#[test]
fn from_the_notes_the_way_back_scrolls_first() {
    let table = create_grid(3, 2).with_notes(vec![Line::raw("a note"); 9]);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::LastRow, 1);
    assert_eq!(find_place(&state, &table), (Some(2), Some(0), 7));
    go(&mut state, DataTableMotion::PreviousRow, 5);
    assert_eq!(find_place(&state, &table), (Some(2), Some(0), 2));
    go(&mut state, DataTableMotion::PreviousRow, 1);
    assert_eq!(find_place(&state, &table), (Some(1), Some(0), 1));
}

#[test]
fn a_page_and_a_wheel_move_the_view_alone() {
    let table = create_noted_grid(20);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::PageDown, 1);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 5));
    go(&mut state, DataTableMotion::PageDown, 9);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 19));
    go(&mut state, DataTableMotion::PageUp, 1);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 14));
    assert_eq!(
        (state.scroll_by(-3), state.scroll_position()),
        (-3, (11, 19))
    );
    assert_eq!(
        (state.scroll_by(i32::MAX), state.scroll_position()),
        (8, (19, 19))
    );
    assert_eq!(
        (state.scroll_by(i32::MIN), state.scroll_position()),
        (-19, (0, 19))
    );
    state.scroll_to_end();
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 19));
    state.scroll_to_start();
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 0));
    // The next row motion goes back to the selection.
    state.scroll_to_end();
    go(&mut state, DataTableMotion::NextRow, 1);
    assert_eq!(find_place(&state, &table), (Some(1), Some(0), 1));
}

#[test]
fn a_new_size_changes_only_what_it_must() {
    let table = create_noted_grid(20);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::NextRow, 12);
    go(&mut state, DataTableMotion::NextColumn, 7);
    assert_eq!(find_place(&state, &table), (Some(12), Some(7), 8));
    let record = |state: &mut DataTableState, width, height| {
        let _ = browse(&table, state, width, height);
        (find_place(state, &table), state.visible_columns())
    };
    assert_eq!(record(&mut state, 60, 8), ((Some(12), Some(7), 8), 3..8));
    assert_eq!(record(&mut state, 60, 8), ((Some(12), Some(7), 8), 3..8));
    // Narrower: the window moves right just enough. Wider: it stays.
    assert_eq!(record(&mut state, 40, 8), ((Some(12), Some(7), 8), 5..8));
    assert_eq!(record(&mut state, 60, 8), ((Some(12), Some(7), 8), 5..8));
    // Lower: just enough to show the row. Higher: it stays.
    assert_eq!(record(&mut state, 60, 5), ((Some(12), Some(7), 11), 5..8));
    assert_eq!(record(&mut state, 60, 12), ((Some(12), Some(7), 11), 5..8));
    // Never past the end of the notes.
    assert_eq!(record(&mut state, 60, 20), ((Some(12), Some(7), 7), 5..8));
}

#[test]
fn a_reader_of_the_notes_stays_there() {
    let table = create_noted_grid(10);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::NextRow, 3);
    state.scroll_to_end();
    for height in [8, 7, 6, 8] {
        let _ = browse(&table, &mut state, 60, height);
        assert_eq!(
            find_place(&state, &table),
            (Some(3), Some(0), 9),
            "{height}"
        );
    }
}

#[test]
fn rows_that_come_back_are_still_selected() {
    let table = create_noted_grid(20);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::NextRow, 12);
    go(&mut state, DataTableMotion::NextColumn, 6);
    let _ = browse(&table, &mut state, 60, 8);
    let short = create_grid(3, 4);
    let drawn = browse(&short, &mut state, 60, 8);
    assert_eq!(find_place(&state, &short), (Some(2), Some(3), 0));
    assert!(drawn[5].contains("[2.3]"), "{drawn:?}");
    let _ = browse(&create_grid(0, 0), &mut state, 60, 8);
    let drawn = browse(&table, &mut state, 60, 8);
    assert_eq!(
        (state.selected_row(&table), state.selected_column(&table)),
        (Some(12), Some(6))
    );
    assert!(
        drawn.iter().any(|line| line.contains("[12.6]")),
        "{drawn:?}"
    );
    // A motion settles the selection where it was drawn.
    let _ = browse(&short, &mut state, 60, 8);
    go(&mut state, DataTableMotion::PreviousRow, 1);
    let _ = browse(&table, &mut state, 60, 8);
    assert_eq!(
        (state.selected_row(&table), state.selected_column(&table)),
        (Some(1), Some(3))
    );
}

/// The next number of a fixed sequence, below `limit`.
fn draw_number(seed: &mut u64, limit: usize) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    usize::try_from(*seed >> 33).unwrap_or_default() % limit
}

#[test]
fn a_draw_never_moves_the_selection() {
    let table = create_noted_grid(20);
    let others = [
        create_noted_grid(20),
        create_noted_grid(7),
        create_grid(2, 3),
        create_grid(0, 0),
    ];
    let seed = &mut 7;
    let mut state = create_state(&table);
    for step in 0..3_000 {
        let _ = state.apply(EVERY_MOTION[draw_number(seed, 13)]);
        let selected = (state.selected_row(&table), state.selected_column(&table));
        let other = &others[draw_number(seed, others.len())];
        let width = u16::try_from(draw_number(seed, 90)).unwrap_or_default();
        let height = u16::try_from(draw_number(seed, 16)).unwrap_or_default();
        let size = Size::new(width, height);
        let unrecorded = other.browse(&state).to_lines(size, &theme());
        state.record_size(other, size);
        assert_eq!(
            other.browse(&state).to_lines(size, &theme()),
            unrecorded,
            "step {step}"
        );
        let once = state.clone();
        state.record_size(other, size);
        assert_eq!(state, once, "step {step}");
        assert_eq!(
            (state.selected_row(&table), state.selected_column(&table)),
            selected,
            "step {step}"
        );
    }
}

/// `num_rows` rows of one column without shared headings.
fn create_plain_grid(num_rows: usize) -> DataTable {
    let rows =
        (0..num_rows).map(|row| TableRow::new(format!("row {row}"), vec![Some(row.to_string())]));
    DataTable::new(vec![TableColumn::new("c", 3)], rows.collect())
}

#[test]
fn a_row_that_comes_back_is_on_screen_at_the_same_height() {
    let table = create_plain_grid(20);
    let mut state = DataTableState::new();
    state.record_size(&table, Size::new(20, 6));
    go(&mut state, DataTableMotion::NextRow, 12);
    state.record_size(&create_plain_grid(3), Size::new(20, 6));
    let lines = browse(&table, &mut state, 20, 6);
    assert!(lines.iter().any(|line| line.contains("[12]")), "{lines:?}");
}

#[test]
fn two_motions_between_draws_both_count() {
    let (table, size) = (create_plain_grid(40), Size::new(20, 6));
    let mut state = DataTableState::new();
    state.record_size(&table, size);
    go(&mut state, DataTableMotion::NextRow, 20);
    state.record_size(&table, size);
    go(&mut state, DataTableMotion::NextRow, 1);
    go(&mut state, DataTableMotion::PageUp, 1);
    let scroll = state.scroll_position().0;
    assert_eq!((state.selected_row(&table), scroll), (Some(21), 12));
    state.record_size(&table, size);
    assert_eq!(state.scroll_position().0, scroll);
}

#[test]
fn notes_scroll_when_every_row_is_gone() {
    let notes = (0..9).map(|note| Line::raw(format!("note {note}")));
    let table = create_plain_grid(2).with_notes(notes.collect());
    let mut state = DataTableState::new();
    state.record_size(&table, Size::new(20, 4));
    assert_eq!(state.scroll_by(5), 5);
    assert_eq!(
        browse(&table, &mut state, 20, 4)[1..],
        ["note 3", "note 4", "note 5"]
    );
}
