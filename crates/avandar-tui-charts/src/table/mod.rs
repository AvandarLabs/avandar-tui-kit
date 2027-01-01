//! A table to browse, a table to print, and the space a table shares with a
//! chart.

mod data;
mod header;
mod record;
mod sheet;
mod split;
mod state;
#[cfg(test)]
mod tests;
mod window;

pub use data::{BrowsedTable, DataTable, TableColumn, TableRow};
pub use record::{RecordTable, StackedLabels};
pub use split::{TableChartSplit, split_table_and_chart};
pub use state::{DataTableMotion, DataTableOutcome, DataTableState};
