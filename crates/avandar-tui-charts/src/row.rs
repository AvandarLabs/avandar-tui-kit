//! Building one row out of styled pieces.

use std::borrow::Cow;

use avandar_tui_widgets::style::{
    fit::truncate_line,
    width::{WidthLimit, cell_width, text_to_portable},
};
use ratatui::{
    style::Style,
    text::{Line, Span},
};

use crate::glyph;

/// Pieces of a row. Neighbors with equal styles become one span, so an app
/// that turns lines into escape codes writes one code per run.
#[derive(Debug, Default)]
pub struct RowBuilder {
    spans: Vec<Span<'static>>,
}

impl RowBuilder {
    /// Adds `text` at the end of the row.
    pub fn push(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        match self.spans.last_mut() {
            Some(last_span) if last_span.style == style => {
                last_span.content.to_mut().push_str(text);
            }
            _ => self.spans.push(Span::styled(text.to_owned(), style)),
        }
    }

    /// The row. Its text keeps every character, line breaks included.
    pub fn into_line(self) -> Line<'static> {
        Line::default().spans(self.spans)
    }
}

/// `text` as `limit` wants it: portable on a screen, untouched otherwise.
pub fn to_drawn_text(text: &str, limit: WidthLimit) -> Cow<'_, str> {
    match limit {
        WidthLimit::Natural => Cow::Borrowed(text),
        WidthLimit::Cells(_) => text_to_portable(text),
    }
}

/// `line` as `limit` wants it: cut to a screen's width, whole otherwise.
pub fn fit_line(line: Line<'static>, limit: WidthLimit) -> Line<'static> {
    match limit {
        WidthLimit::Natural => line,
        WidthLimit::Cells(width) => truncate_line(&line, usize::from(width)),
    }
}

/// `symbol` as `limit` wants it: on a screen it takes one cell or is replaced.
pub fn to_drawn_symbol(symbol: char, limit: WidthLimit) -> char {
    let is_kept = limit == WidthLimit::Natural || cell_width(symbol.encode_utf8(&mut [0; 4])) == 1;
    if is_kept { symbol } else { glyph::UNFIT_SYMBOL }
}

/// The width of a column: its widest text, and at least `minimum`.
pub fn measure_column<'a>(texts: impl IntoIterator<Item = &'a str>, minimum: u16) -> usize {
    texts
        .into_iter()
        .map(cell_width)
        .fold(usize::from(minimum), usize::max)
}

/// The width of a column of `texts` as `limit` draws them, and at least
/// `minimum`.
pub fn measure_drawn_column<'a>(
    texts: impl IntoIterator<Item = &'a str>,
    limit: WidthLimit,
    minimum: u16,
) -> usize {
    texts
        .into_iter()
        .map(|text| cell_width(&to_drawn_text(text, limit)))
        .fold(usize::from(minimum), usize::max)
}

#[cfg(test)]
mod tests {
    use ratatui::style::{Color, Style};

    use super::RowBuilder;

    #[test]
    fn neighbors_with_equal_styles_share_a_span() {
        let red = Style::new().fg(Color::Red);
        let mut row = RowBuilder::default();
        row.push("a", red);
        row.push("", Style::new());
        row.push("b\n", red);
        row.push("c", Style::new());
        let line = row.into_line();
        let pieces: Vec<_> = line.spans.iter().map(|span| &*span.content).collect();
        assert_eq!(pieces, ["ab\n", "c"]);
    }
}
