//! A table to browse, a table to print, and the space a table shares with a
//! chart.

mod data;
mod header;
mod record;
mod sheet;
mod window;

pub use data::{DataTable, TableColumn, TableRow};
pub use record::{RecordTable, StackedLabels};
