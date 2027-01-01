//! The invented table that the data table's tests browse.

use avandar_tui_charts::{DataTable, DataTableState, TableColumn, TableRow};
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::{
    buffer::Buffer,
    layout::{Rect, Size},
    text::Line,
    widgets::{StatefulWidget, Widget},
};

use crate::support::to_texts;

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

/// `num_rows` rows and `num_columns` columns, each cell with its position.
pub fn create_grid(num_rows: usize, num_columns: usize) -> DataTable {
    let columns = (0..num_columns).map(|column| {
        TableColumn::new(format!("c{column}"), 6)
            .with_group(format!("g{}", column / 5))
            .with_subgroup(format!("s{}", column / 2))
    });
    let rows = (0..num_rows).map(|row| {
        let cells = (0..num_columns).map(|column| Some(format!("{row}.{column}")));
        TableRow::new(format!("row {row}"), cells.collect())
    });
    DataTable::new(columns.collect(), rows.collect())
}

/// Records the size and draws, as a host that uses the lines alone does.
pub fn browse(
    table: &DataTable,
    state: &mut DataTableState,
    width: u16,
    height: u16,
) -> Vec<String> {
    let size = Size::new(width, height);
    state.record_size(table, size);
    to_texts(&table.browse(state).to_lines(size, &theme()))
}

/// A data table's widget with the state it is drawn with, so the checks for
/// every part take it too.
pub struct WidgetWithState<'a> {
    pub table: &'a DataTable,
    pub state: DataTableState,
    pub theme: Theme,
}

impl Widget for WidgetWithState<'_> {
    fn render(mut self, area: Rect, buffer: &mut Buffer) {
        let widget = self.table.to_widget(&self.theme);
        StatefulWidget::render(widget, area, buffer, &mut self.state);
    }
}
