//! The labels under a plot, on as many rows as they need.

use avandar_tui_widgets::style::width::{cell_width, text_to_portable};

use super::{PlotTick, scale::Scale};

#[cfg(test)]
thread_local! {
    /// The labels placed on this thread, for the tests.
    pub static PLACED_LABELS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A label and the cells it takes.
struct PlacedLabel {
    start: usize,
    end: usize,
    text: String,
}

/// The tick rows, each as wide as the plot. The first and the last label come
/// first, so both ends of the axis are on the first row.
/// `None` as soon as they need more than `max_rows`, before any is written.
pub fn build_tick_rows(ticks: &[PlotTick], scale: &Scale, max_rows: usize) -> Option<Vec<String>> {
    // Only labels that can be placed take a turn, so a skipped one never
    // takes the place of the last.
    let mut labels = ticks
        .iter()
        .filter(|tick| tick.x.is_finite())
        .filter_map(|tick| place_label(tick, scale));
    let first_label = labels.next();
    let last_label = labels.next_back();
    let mut rows: Vec<Vec<PlacedLabel>> = Vec::new();
    for label in first_label.into_iter().chain(last_label).chain(labels) {
        match rows.iter().position(|row| has_room(row, &label)) {
            Some(index) => rows[index].push(label),
            None if rows.len() < max_rows => rows.push(vec![label]),
            None => return None,
        }
    }
    let width = usize::from(scale.num_columns);
    Some(
        rows.into_iter()
            .map(|row| build_tick_row(row, width))
            .collect(),
    )
}

/// The label centered on its position and moved inside the plot. `None` when
/// it is empty or wider than the plot.
fn place_label(tick: &PlotTick, scale: &Scale) -> Option<PlacedLabel> {
    #[cfg(test)]
    PLACED_LABELS.set(PLACED_LABELS.get() + 1);
    let text = text_to_portable(&tick.label).into_owned();
    let width = cell_width(&text);
    let last_start = usize::from(scale.num_columns).checked_sub(width)?;
    let center = usize::from(scale.find_column(tick.x));
    let start = center.saturating_sub(width / 2).min(last_start);
    (width > 0).then_some(PlacedLabel {
        start,
        end: start + width,
        text,
    })
}

/// Whether the label's cells and one on each side are blank.
fn has_room(row: &[PlacedLabel], label: &PlacedLabel) -> bool {
    row.iter()
        .all(|other| other.end < label.start || other.start > label.end)
}

fn build_tick_row(mut row: Vec<PlacedLabel>, width: usize) -> String {
    row.sort_by_key(|label| label.start);
    let mut text = String::new();
    let mut column = 0;
    for label in row {
        text.push_str(&" ".repeat(label.start - column));
        text.push_str(&label.text);
        column = label.end;
    }
    text.push_str(&" ".repeat(width - column));
    text
}
