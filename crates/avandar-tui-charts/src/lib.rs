//! Text charts for ratatui apps, laid out as rows of ratatui `Line`s.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod bar;
mod cells;
pub mod columns;
pub mod fit;
pub mod format;
mod glyph;
mod row;
pub mod sparkline;
pub mod stripes;
pub mod widget;

pub use avandar_tui_widgets::style::theme::Paint;
pub use bar::{BarChart, BarChartSettings, BarRow, build_bar};
pub use columns::{ColumnChart, ColumnChartSettings, ColumnLabel};
pub use fit::ChartFit;
pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
pub use sparkline::build_sparkline;
pub use stripes::{
    StripeCell, StripeChart, StripeGlyph, StripeMark, StripeRow, StripeSettings, StripeSpan,
    StripeTick, rasterize_stripe,
};
pub use widget::ChartWidget;
