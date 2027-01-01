//! Text charts and tables for ratatui apps, laid out as rows of ratatui
//! `Line`s.
//!
//! Each part takes numbers and finished text. A chart returns its rows, which
//! its widget draws exactly, so it looks the same in a panel, in an inline
//! prompt and in a pipe. Six more things that need no part are in [`recipes`].
//!
//! | Part | Draws |
//! | --- | --- |
//! | [`BarChart`], [`build_bar`] | One horizontal bar per row, on one scale |
//! | [`build_sparkline`] | A series in one row of text |
//! | [`StripeChart`], [`rasterize_stripe`] | One strip of cells per period, with marks where things happened |
//! | [`ColumnChart`] | One vertical bar per period, with an average across them |
//! | [`LinePlot`], [`smooth_curve`] | Several lines over one pair of axes, in ASCII, with markers |
//! | [`DataTable`], [`DataTableState`] | A table wider than the screen, with grouped headings and one selected cell |
//! | [`RecordTable`] | A box-drawn table that becomes stacked records when it does not fit |
//! | [`split_table_and_chart`] | How a table and the chart below it share a panel |
//!
//! Every scale starts at zero, and a value that is missing or not finite is
//! never drawn or written as a zero: see [`MISSING`]. A chart of a fixed size
//! says why it cannot draw through [`ChartFit`]. The crate knows no units,
//! dates or wording, and never touches the terminal.
//!
//! An app that only fills panels and never prints a chart is often served by
//! ratatui's own `Sparkline`, `BarChart`, `Chart` and `Table`.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod bar;
mod cells;
pub mod columns;
pub mod fit;
pub mod format;
mod glyph;
pub mod plot;
pub mod recipes;
mod row;
pub mod sparkline;
pub mod stripes;
pub mod table;
pub mod widget;

pub use avandar_tui_widgets::style::theme::Paint;
pub use bar::{BarChart, BarChartSettings, BarRow, build_bar};
pub use columns::{ColumnChart, ColumnChartSettings, ColumnLabel};
pub use fit::ChartFit;
pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
pub use plot::{
    LinePlot, PlotMarker, PlotPattern, PlotPoint, PlotSeries, PlotTick, axis_maximum_for,
    smooth_curve,
};
pub use sparkline::build_sparkline;
pub use stripes::{
    StripeCell, StripeChart, StripeGlyph, StripeMark, StripeRow, StripeSettings, StripeSpan,
    StripeTick, rasterize_stripe,
};
pub use table::{
    BrowsedTable, DataTable, DataTableMotion, DataTableOutcome, DataTableState, RecordTable,
    StackedLabels, TableChartSplit, TableColumn, TableRow, split_table_and_chart,
};
pub use widget::ChartWidget;

/// Compiles the README's example.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
