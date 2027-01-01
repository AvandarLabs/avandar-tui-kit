//! How text looks and how much room it takes: a theme of semantic roles, one
//! measure of width, wrapping, fitting, and the glyphs every terminal draws in
//! one cell.
//!
//! Nothing here needs another module of the crate, and none of it reads or
//! writes the terminal.

#[cfg(test)]
mod corpus;
pub mod oklab;
mod palette;
mod portable;
mod precompose;
pub mod theme;
pub mod width;
pub mod wrap;

pub use oklab::{Oklab, shift_lightness};
pub use theme::{Paint, Palette, Role, Theme};
pub use width::{WidthLimit, cell_width, line_to_portable, text_to_portable};
pub use wrap::{
    WrappedRow, wrap_line, wrap_line_to_rows, wrap_line_with_indent, wrap_ranges, wrapped_height,
};
