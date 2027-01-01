//! Text charts for ratatui apps, laid out as rows of ratatui `Line`s.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod cells;
pub mod format;
mod glyph;
pub mod sparkline;

pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
pub use sparkline::build_sparkline;
