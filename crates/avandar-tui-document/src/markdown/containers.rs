//! The quotes and lists that are open around a line, and what they draw
//! before it.

use avandar_tui_widgets::style::cell_width;

use crate::document::logical_line::{LogicalLine, PrefixPart};

/// What is drawn before each row of a quote.
pub const QUOTE_BAR: &str = "│ ";
/// The marker of an unordered item.
pub const BULLET: &str = "• ";
/// The indent of each level of a list, and of a code line.
pub const INDENT: &str = "  ";
/// The most levels of quotes and lists that are drawn.
pub const MAX_DRAWN_LEVELS: usize = 32;

/// Something that is open around a line.
enum Container {
    /// A block quote.
    Quote,
    /// A list item.
    Item {
        /// Its marker, until a line has shown it.
        marker: Option<String>,
        /// How far the marker indents what follows it.
        num_cells: usize,
    },
}

/// The open quotes and lists, the innermost last.
///
/// Only [`MAX_DRAWN_LEVELS`] of them are drawn. Deeper ones are counted, so
/// that closing balances, and their markers are drawn at the last level. No
/// line costs more than the drawn levels and the markers it shows.
#[derive(Default)]
pub struct Containers {
    open: Vec<Container>,
    /// The next number of each open list. `None` for an unordered one.
    lists: Vec<Option<u64>>,
    /// Where the items whose marker no line has shown are, in order.
    waiting: Vec<usize>,
    /// Where the quotes are, in order.
    quotes: Vec<usize>,
}

impl Containers {
    /// Opens a quote.
    pub fn open_quote(&mut self) {
        self.quotes.push(self.open.len());
        self.open.push(Container::Quote);
    }

    /// Opens a list that starts at `first_number`, or one without numbers.
    pub fn open_list(&mut self, first_number: Option<u64>) {
        self.lists.push(first_number);
    }

    /// Closes the innermost list.
    pub fn close_list(&mut self) {
        self.lists.pop();
    }

    /// Whether a list is open.
    pub const fn is_in_list(&self) -> bool {
        !self.lists.is_empty()
    }

    /// Opens an item of the innermost list. Its marker waits for a line.
    pub fn open_item(&mut self) {
        let marker = match self.lists.last_mut() {
            Some(Some(number)) => {
                let marker = format!("{number}. ");
                *number += 1;
                marker
            }
            _ => BULLET.to_owned(),
        };
        self.waiting.push(self.open.len());
        self.open.push(Container::Item {
            num_cells: cell_width(&marker),
            marker: Some(marker),
        });
    }

    /// Adds a task box to the marker that is waiting.
    pub fn push_task_box(&mut self, is_done: bool) {
        let task_box = if is_done { "[x] " } else { "[ ] " };
        if let Some(Container::Item {
            marker: Some(marker),
            num_cells,
        }) = self.open.last_mut()
        {
            marker.push_str(task_box);
            *num_cells += cell_width(task_box);
        }
    }

    /// Closes the innermost quote or item.
    pub fn close(&mut self) {
        self.open.pop();
        let num_open = self.open.len();
        if self.quotes.last() == Some(&num_open) {
            self.quotes.pop();
        }
        if self.waiting.last() == Some(&num_open) {
            self.waiting.pop();
        }
    }

    /// Whether a marker is waiting for a line.
    pub const fn is_marker_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// What comes before the next line. A marker is shown once, and with it
    /// the indent of the lists around it is part of the text.
    pub fn take_prefix(&mut self) -> Vec<PrefixPart> {
        let is_text = self.is_marker_waiting();
        let num_drawn = self.open.len().min(MAX_DRAWN_LEVELS);
        let mut prefix: Vec<_> = (0..num_drawn)
            .map(|index| self.indent_part(index, is_text))
            .collect();
        let mut deeper = String::new();
        for index in std::mem::take(&mut self.waiting) {
            let Some(Container::Item { marker, .. }) = self.open.get_mut(index) else {
                continue;
            };
            let marker = marker.take().unwrap_or_default();
            match prefix.get_mut(index) {
                Some(part) => part.text = marker,
                None => deeper.push_str(&marker),
            }
        }
        if !deeper.is_empty() {
            push_deeper_markers(&mut prefix, deeper);
        }
        prefix
    }

    /// What comes before a blank row between two blocks: the bars of the
    /// quotes around it. A marker that is waiting stays for its item.
    pub fn blank_prefix(&self) -> Vec<PrefixPart> {
        let Some(&last_quote) = self.quotes.last() else {
            return Vec::new();
        };
        (0..MAX_DRAWN_LEVELS.min(last_quote + 1))
            .map(|index| self.indent_part(index, false))
            .collect()
    }

    /// What the level at `index` draws when it shows no marker. An item with
    /// an item right inside it indents by a level, and otherwise by as much
    /// as its marker.
    fn indent_part(&self, index: usize, is_text: bool) -> PrefixPart {
        match self.open[index] {
            Container::Quote => repeated_part(QUOTE_BAR),
            Container::Item { num_cells, .. } => {
                let is_around_item =
                    matches!(self.open.get(index + 1), Some(Container::Item { .. }));
                let num_blanks = if is_around_item {
                    INDENT.len()
                } else {
                    num_cells
                };
                PrefixPart {
                    text: " ".repeat(num_blanks),
                    is_text,
                    is_repeated: false,
                }
            }
        }
    }
}

/// Draws the markers of levels that are too deep at the last drawn level: in
/// place of its blanks, or after its bar or marker.
fn push_deeper_markers(prefix: &mut Vec<PrefixPart>, markers: String) {
    match prefix.last_mut() {
        Some(last) if !last.is_repeated && last.text.trim().is_empty() => last.text = markers,
        _ => prefix.push(PrefixPart {
            text: markers,
            is_text: true,
            is_repeated: false,
        }),
    }
}

/// A part of the prefix that every row has and that is no text.
pub fn repeated_part(text: &str) -> PrefixPart {
    PrefixPart {
        text: text.to_owned(),
        is_text: false,
        is_repeated: true,
    }
}

/// `line` with `prefix` drawn before it, and its marker put into its text.
pub fn with_prefix(mut line: LogicalLine, prefix: Vec<PrefixPart>) -> LogicalLine {
    line.prefix = prefix;
    let marker: String = line
        .prefix
        .iter()
        .filter(|part| part.is_text)
        .map(|part| part.text.as_str())
        .collect();
    for piece in &mut line.pieces {
        piece.range.start += marker.len();
        piece.range.end += marker.len();
    }
    line.text.insert_str(0, &marker);
    line
}
