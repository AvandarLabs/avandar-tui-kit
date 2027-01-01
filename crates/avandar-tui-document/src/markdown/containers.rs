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
#[derive(Default)]
pub struct Containers {
    open: Vec<Container>,
    /// The next number of each open list. `None` for an unordered one.
    lists: Vec<Option<u64>>,
}

impl Containers {
    /// Opens a quote.
    pub fn open_quote(&mut self) {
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
    }

    /// Whether a marker is waiting for a line.
    pub fn is_marker_waiting(&self) -> bool {
        self.open.iter().any(|container| {
            matches!(
                container,
                Container::Item {
                    marker: Some(_),
                    ..
                }
            )
        })
    }

    /// What comes before the next line. A marker is shown once, and with it
    /// the indent of the lists around it is part of the text.
    pub fn take_prefix(&mut self) -> Vec<PrefixPart> {
        let is_text = self.is_marker_waiting();
        let last_item = self
            .open
            .iter()
            .rposition(|container| matches!(container, Container::Item { .. }));
        let mut prefix = Vec::with_capacity(self.open.len());
        for (index, container) in self.open.iter_mut().enumerate() {
            prefix.push(match container {
                Container::Quote => repeated_part(QUOTE_BAR),
                Container::Item { marker, num_cells } => {
                    let num_blanks = if last_item == Some(index) {
                        *num_cells
                    } else {
                        INDENT.len()
                    };
                    PrefixPart {
                        text: marker.take().unwrap_or_else(|| " ".repeat(num_blanks)),
                        is_text,
                        is_repeated: false,
                    }
                }
            });
        }
        prefix
    }

    /// What comes before a blank row between two blocks: the bars of the
    /// quotes around it. A marker that is waiting stays for its item.
    pub fn blank_prefix(&self) -> Vec<PrefixPart> {
        let last_quote = self
            .open
            .iter()
            .rposition(|container| matches!(container, Container::Quote));
        let Some(last_quote) = last_quote else {
            return Vec::new();
        };
        self.open[..=last_quote]
            .iter()
            .map(|container| match container {
                Container::Quote => repeated_part(QUOTE_BAR),
                // A quote comes after it, so it is not the last item.
                Container::Item { .. } => PrefixPart {
                    text: INDENT.to_owned(),
                    is_text: false,
                    is_repeated: false,
                },
            })
            .collect()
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
