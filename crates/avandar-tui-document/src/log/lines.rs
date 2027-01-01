//! The lines a log keeps.

use crate::document::logical_line::LogicalLine;

/// Lines that go from the front as others come at the end, and stay next to
/// each other in memory.
#[derive(Clone, Default)]
pub struct LineBuffer {
    lines: Vec<LogicalLine>,
    /// How many of them are gone. They are removed many at a time.
    num_gone: usize,
}

impl LineBuffer {
    /// The lines kept, from the oldest.
    pub fn as_slice(&self) -> &[LogicalLine] {
        &self.lines[self.num_gone..]
    }

    /// How many lines are kept.
    pub const fn len(&self) -> usize {
        self.lines.len() - self.num_gone
    }

    /// Adds a line at the end.
    pub fn push(&mut self, line: LogicalLine) {
        self.lines.push(line);
    }

    /// Drops the oldest lines past `max_lines` and returns how many went.
    pub fn keep_last(&mut self, max_lines: usize) -> usize {
        let num_dropped = self.len().saturating_sub(max_lines);
        self.num_gone += num_dropped;
        if self.num_gone > self.len() {
            self.lines.drain(..self.num_gone);
            self.num_gone = 0;
        }
        num_dropped
    }
}

impl FromIterator<LogicalLine> for LineBuffer {
    fn from_iter<I: IntoIterator<Item = LogicalLine>>(lines: I) -> Self {
        Self {
            lines: lines.into_iter().collect(),
            num_gone: 0,
        }
    }
}
