//! The invented table that the data table's tests browse.

use avandar_tui_charts::{DataTable, TableColumn, TableRow};
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::text::Line;

pub const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

/// A row whose empty cells are missing values.
pub fn create_row(label: &str, cells: &[&str]) -> TableRow {
    let cells = cells
        .iter()
        .map(|cell| (!cell.is_empty()).then(|| (*cell).to_owned()));
    TableRow::new(label, cells.collect())
}

pub fn create_garden_columns() -> Vec<TableColumn> {
    let planted = || TableColumn::new("Planted", 3).with_group("Trees");
    vec![
        TableColumn::new("Rain", 5).with_group("Weather"),
        TableColumn::new("Sun", 5).with_group("Weather"),
        planted().with_subgroup("Oak"),
        TableColumn::new("Lost", 4)
            .with_group("Trees")
            .with_subgroup("Oak"),
        planted().with_subgroup("Elm"),
        TableColumn::new("Hours", 5),
    ]
}

/// Three days in a garden, with two levels of groups and one note.
pub fn create_garden() -> DataTable {
    let rows = vec![
        create_row("Mon", &["2.5", "7.1", "12", "1", "3", "6.5"]),
        create_row("Tue", &["", "8.4", "9", "0", "", "5"]),
        create_row("Wed*", &["11.25", "0.3", "4"])
            .with_paint(Role::Muted)
            .with_selected_paint(Role::Info),
    ];
    let note = "* still counting, and the rain gauge was moved on Tuesday";
    DataTable::new(create_garden_columns(), rows)
        .with_label_column("Day", 5)
        .with_notes(vec![Line::raw(note)])
}
