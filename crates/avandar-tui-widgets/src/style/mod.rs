//! How text looks and how much room it takes: a theme of semantic roles, one
//! measure of width, wrapping, fitting, and the glyphs every terminal draws in
//! one cell.
//!
//! Nothing here needs another module of the crate, and none of it reads or
//! writes the terminal.

#[cfg(test)]
pub(crate) mod corpus;
pub mod elide;
pub mod fit;
pub mod glyph;
pub mod oklab;
mod palette;
mod portable;
mod precompose;
#[cfg(test)]
mod testing;
pub mod theme;
pub mod width;
pub mod wrap;

pub use elide::{elide_directory, elide_file_name};
pub use fit::{allocate_column_widths, join_to_width, truncate_line, truncate_to_width};
pub use glyph::find_unmeasured_glyph;
pub use oklab::{Oklab, shift_lightness};
pub use theme::{Paint, Palette, Role, Theme};
pub use width::{WidthLimit, cell_width, line_to_portable, text_to_portable};
pub use wrap::{
    WrappedRow, wrap_line, wrap_line_to_rows, wrap_line_with_indent, wrap_ranges, wrapped_height,
};
