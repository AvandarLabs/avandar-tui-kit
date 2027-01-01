//! What only the inside of the crate can see of a browsed table.

use avandar_tui_widgets::style::{
    theme::{Palette, Theme},
    width::WidthLimit,
};
use ratatui::{layout::Size, text::Line};

use super::{
    DataTable, DataTableState, RecordTable, TableColumn, TableRow, record::BOXED_ROWS,
    sheet::DRAWN_ROWS,
};

/// The text of each line, without outer spaces.
fn to_texts(lines: &[Line<'_>]) -> Vec<String> {
    lines
        .iter()
        .map(|line| line.to_string().trim().to_owned())
        .collect()
}

/// 1,000 rows and two notes, the second long enough to wrap at 20 cells.
fn create_long_table() -> DataTable {
    let rows = (0..1_000).map(|row| TableRow::new(format!("row {row}"), Vec::new()));
    let notes = ["first note", "the second note wraps onto two"];
    DataTable::new(vec![TableColumn::new("c", 1)], rows.collect())
        .with_notes(notes.map(Line::raw).into())
}

#[test]
fn only_the_rows_on_screen_are_drawn() {
    let table = create_long_table();
    let size = Size::new(20, 21);
    let mut state = DataTableState::new();
    state.record_size(&table, size);
    assert_eq!(state.scroll_by(900), 900);
    DRAWN_ROWS.take();
    let theme = Theme::from_palette(Palette::Dark);
    let drawn = to_texts(&table.browse(&state).to_lines(size, &theme));
    assert_eq!(DRAWN_ROWS.take(), (900..920).collect::<Vec<_>>());
    assert!(drawn[1].starts_with("row 900 "), "{drawn:?}");

    state.scroll_to_end();
    let drawn = to_texts(&table.browse(&state).to_lines(size, &theme));
    assert!(drawn[17].starts_with("row 999 "), "{drawn:?}");
    assert_eq!(
        drawn[18..],
        ["first note", "the second note", "wraps onto two"]
    );
}

#[test]
fn a_box_that_cannot_fit_builds_no_rows() {
    let rows = vec![vec!["a long value".to_owned()]; 3];
    let table = RecordTable::new(vec!["h".to_owned()], rows).with_title("t");
    let theme = Theme::from_palette(Palette::Dark);
    // The box is 16 cells wide.
    let cases = [
        (WidthLimit::Cells(0), 0),
        (WidthLimit::Cells(15), 0),
        (WidthLimit::Cells(16), 3),
        (WidthLimit::Natural, 3),
    ];
    for (width, num_boxed) in cases {
        BOXED_ROWS.set(0);
        let _ = table.to_lines(width, &theme);
        assert_eq!(BOXED_ROWS.get(), num_boxed, "{width:?}");
    }
}
