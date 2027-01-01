//! One strip of cells per period, with marks where things happened.
//!
//! Positions are fractions of the row's own period, so a day of 23 or 25
//! hours fills its strip.

mod raster;

pub use raster::{StripeCell, StripeMark, StripeSpan, rasterize_stripe};
