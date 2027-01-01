//! Whether a chart of a fixed size can draw.

/// Whether a fixed-size chart can draw in the size it was offered.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartFit {
    /// It draws.
    Fits,
    /// Every value is missing.
    NoData,
    /// The size is below the chart's minimum.
    TooSmall,
}
