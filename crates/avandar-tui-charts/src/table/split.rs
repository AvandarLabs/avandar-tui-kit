//! Sharing a panel between a table and the chart below it.

/// From this height on, a blank row between the two costs nothing that matters.
const GAP_FROM_HEIGHT: u16 = 10;

/// How a table and the chart below it share a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableChartSplit {
    /// Rows for the table's body.
    pub num_body_rows: u16,
    /// Blank rows between the two.
    pub num_gap_rows: u16,
    /// Rows for the chart.
    pub num_chart_rows: u16,
}

/// Shares the rows of a panel.
///
/// A panel of 10 or more rows first gives one row to a gap, if it has one
/// free, and the rest is shared. The chart keeps a
/// third of the panel's height, at least 4 and at most 9 rows, or all but one
/// of the shared rows when there are fewer. The table takes what it needs of
/// the rest, and the chart gets what is left over.
///
/// `num_fixed_rows` is everything else in the panel: titles, table headers
/// and hints. `num_body_lines` is what the table would show if it could: its
/// rows, and `wrapped_height` of its notes.
#[must_use]
pub fn split_table_and_chart(
    panel_height: u16,
    num_fixed_rows: u16,
    num_body_lines: usize,
) -> TableChartSplit {
    let num_free = panel_height.saturating_sub(num_fixed_rows);
    let num_gap_rows = u16::from(panel_height >= GAP_FROM_HEIGHT).min(num_free);
    let num_shared = num_free - num_gap_rows;
    let num_kept = (panel_height / 3)
        .clamp(4, 9)
        .min(num_shared.saturating_sub(1));
    let num_body_rows = u16::try_from(num_body_lines)
        .unwrap_or(u16::MAX)
        .min(num_shared - num_kept);
    TableChartSplit {
        num_body_rows,
        num_gap_rows,
        num_chart_rows: num_shared - num_body_rows,
    }
}
