//! The heading rows of a data table.

use std::ops::Range;

use super::{DataTable, TableColumn};

/// One row of headings, from the widest to the leaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Group,
    Subgroup,
    Leaf,
}

impl Level {
    /// What `column` is called at this level. Empty when it has no name there.
    pub fn text(self, column: &TableColumn) -> &str {
        match self {
            Self::Group => &column.group,
            Self::Subgroup => &column.subgroup,
            Self::Leaf => &column.heading,
        }
    }
}

/// The heading rows `table` draws in `height` rows. A level nobody uses has
/// none. When there is no room for a data row below them, the subgroups give
/// way first, then the groups, then the leaf headings.
pub fn list_levels(table: &DataTable, height: usize) -> Vec<Level> {
    let is_used = |level: &Level| {
        let is_named = |column| !level.text(column).is_empty();
        table.columns.iter().any(is_named)
            || (*level == Level::Leaf && !table.label_heading.is_empty())
    };
    let mut levels = vec![Level::Group, Level::Subgroup, Level::Leaf];
    levels.retain(is_used);
    for level in [Level::Subgroup, Level::Group, Level::Leaf] {
        if levels.len() >= height {
            levels.retain(|kept| *kept != level);
        }
    }
    levels
}

/// The neighbors in `range` that share one heading at `level`. A heading never
/// crosses the edge of a group.
pub fn find_runs(columns: &[TableColumn], range: Range<usize>, level: Level) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for index in range {
        let (column, end) = (&columns[index], index + 1);
        let is_shared = |run: &&mut Range<usize>| {
            let first = &columns[run.start];
            first.group == column.group && level.text(first) == level.text(column)
        };
        match runs.last_mut().filter(is_shared) {
            Some(run) => run.end = end,
            None => runs.push(index..end),
        }
    }
    runs
}
