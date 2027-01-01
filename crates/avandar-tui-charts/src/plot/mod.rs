//! Several series on one pair of axes, drawn with ASCII.

mod smooth;

pub use smooth::smooth_curve;

/// A place in a plot, in the app's units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotPoint {
    /// Along the horizontal axis, from 0.
    pub x: f64,
    /// Along the vertical axis, from 0.
    pub y: f64,
}

impl PlotPoint {
    const fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}
