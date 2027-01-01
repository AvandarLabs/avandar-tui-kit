//! How text looks and how much room it takes: a theme of semantic roles, one
//! measure of width, wrapping, fitting, and the glyphs every terminal draws in
//! one cell.
//!
//! Nothing here needs another module of the crate, and none of it reads or
//! writes the terminal.

pub mod oklab;
mod palette;
pub mod theme;

pub use oklab::{Oklab, shift_lightness};
pub use theme::{Paint, Palette, Role, Theme};
