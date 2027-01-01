//! The row of tabs, and which part of it is shown when it is wider than the
//! screen.

use std::ops::Range;

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::{Tab, TabStripSettings};
use crate::draw::{count_cells, count_portable_cells, push_text};
use crate::style::theme::{Role, Theme};
use crate::style::width::{cell_width, line_to_portable};

#[cfg(test)]
mod tests;

/// Stands for what is cut off at an end.
pub(super) const CUT_MARK: &str = "…";

/// The strip in the app's own text, for output that is not a screen.
pub(super) fn create_natural_line<I>(
    tabs: &[Tab<I>],
    active_index: usize,
    settings: &TabStripSettings,
    theme: &Theme,
) -> Line<'static> {
    create_spans(tabs, active_index, settings, theme).0.into()
}

/// The whole strip in portable text.
pub(super) struct TabStrip {
    line: Line<'static>,
    num_cells: usize,
    /// The cells of the active tab, with its number.
    active_cells: Range<usize>,
}

impl TabStrip {
    /// The whole strip of these tabs, noting the cells of the active one.
    pub(super) fn new<I>(
        tabs: &[Tab<I>],
        active_index: usize,
        settings: &TabStripSettings,
        theme: &Theme,
    ) -> Self {
        let (spans, active_cells) = create_spans(tabs, active_index, settings, theme);
        let line = line_to_portable(&spans.into());
        Self {
            num_cells: count_cells(&line.spans),
            line,
            active_cells,
        }
    }

    /// The first cell to show in `width` cells so that the active tab is
    /// whole, moving as little as possible from `first_cell`. An active tab
    /// that does not fit is shown from its start.
    pub(super) fn first_cell_to_show(&self, first_cell: usize, width: usize) -> usize {
        // A cut end gives one cell to its mark.
        let earliest_first_cell = (self.active_cells.end + 1).saturating_sub(width);
        let latest_first_cell = self.active_cells.start.saturating_sub(1);
        first_cell
            .max(earliest_first_cell)
            .min(latest_first_cell)
            .min(self.num_cells.saturating_sub(width))
    }

    /// The row from `first_cell` on, no wider than `width`, with a mark at
    /// each cut end.
    pub(super) fn to_line(&self, first_cell: usize, width: usize, theme: &Theme) -> Line<'static> {
        let end_cell = (first_cell + width).min(self.num_cells);
        let is_start_cut = first_cell > 0;
        // One cell has room for one mark.
        let is_end_cut = end_cell < self.num_cells && !(is_start_cut && width == 1);
        let mark_style = theme.style(Role::Muted);
        let mut spans = Vec::new();
        if is_start_cut {
            push_text(&mut spans, CUT_MARK, mark_style);
        }
        let shown_cells =
            first_cell + usize::from(is_start_cut)..end_cell - usize::from(is_end_cut);
        push_cells(&mut spans, &self.line, &shown_cells);
        if is_end_cut {
            push_text(&mut spans, CUT_MARK, mark_style);
        }
        spans.into()
    }
}

/// The pieces of the strip, and the cells the active tab takes once they are
/// portable.
fn create_spans<I>(
    tabs: &[Tab<I>],
    active_index: usize,
    settings: &TabStripSettings,
    theme: &Theme,
) -> (Vec<Span<'static>>, Range<usize>) {
    let muted_style = theme.style(Role::Muted);
    let active_style = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    // A strip with a prefix is part of a sentence, and one without stands
    // alone, a space away from both edges.
    let edge = if settings.prefix.is_some() { "" } else { " " };
    let mut spans = Vec::new();
    let mut active_cells = 0..0;
    push_text(&mut spans, edge, muted_style);
    if let Some(prefix) = &settings.prefix {
        push_text(&mut spans, prefix, muted_style);
        push_text(&mut spans, &settings.separator, muted_style);
    }
    for (index, tab) in tabs.iter().enumerate() {
        if index > 0 {
            push_text(&mut spans, &settings.separator, muted_style);
        }
        let is_active = index == active_index;
        // Counted for the active tab alone: a count reads the whole row.
        let start_cell = if is_active {
            count_portable_cells(&spans)
        } else {
            0
        };
        if settings.is_numbered {
            push_text(&mut spans, &format!("{} ", index + 1), muted_style);
        }
        push_text(
            &mut spans,
            &tab.label,
            if is_active { active_style } else { muted_style },
        );
        if is_active {
            active_cells = start_cell..count_portable_cells(&spans);
        }
    }
    push_text(&mut spans, edge, muted_style);
    (spans, active_cells)
}

/// Adds the clusters of `line` that lie in `cells`. A wide one that lies half
/// outside leaves a space.
fn push_cells(spans: &mut Vec<Span<'static>>, line: &Line<'static>, cells: &Range<usize>) {
    let mut start_cell = 0;
    for span in &line.spans {
        for cluster in span.content.graphemes(true) {
            let end_cell = start_cell + cell_width(cluster);
            let num_shown = end_cell
                .min(cells.end)
                .saturating_sub(start_cell.max(cells.start));
            if num_shown == end_cell - start_cell {
                push_text(spans, cluster, span.style);
            } else {
                push_text(spans, &" ".repeat(num_shown), Style::new());
            }
            start_cell = end_cell;
        }
    }
}
