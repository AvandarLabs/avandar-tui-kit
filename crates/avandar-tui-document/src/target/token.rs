//! The word under a place in a line.

use avandar_tui_widgets::style::{cell_width, text_to_portable};
use unicode_segmentation::UnicodeSegmentation;

/// Punctuation that opens something around a token.
const LEADING: [char; 7] = ['`', '(', '[', '<', '"', '\'', '*'];
/// Punctuation that closes something around a token or ends a sentence.
const TRAILING: [char; 11] = ['`', ')', ']', '>', '"', '\'', ',', ';', '.', '*', ':'];

/// The token in `line` that covers `column`, in cells, without the
/// punctuation around it. `None` on whitespace or past the end.
///
/// Cells are counted as `text_to_portable` draws them, so a tab is one cell.
/// In a [`DocumentState`](crate::DocumentState), where a tab is wider and a
/// line wraps, use
/// [`token_under_cursor`](crate::DocumentState::token_under_cursor).
///
/// ```
/// use avandar_tui_document::token_at;
///
/// let line = "see (src/main.rs:12), then go on";
/// assert_eq!(token_at(line, 6), Some("src/main.rs:12"));
/// assert_eq!(token_at(line, 3), None);
/// ```
#[must_use]
pub fn token_at(line: &str, column: u32) -> Option<&str> {
    let column = usize::try_from(column).ok()?;
    let mut end = 0;
    let (offset, _) = line.grapheme_indices(true).find(|(_, cluster)| {
        end += cell_width(&text_to_portable(cluster));
        end > column
    })?;
    token_around(line, offset)
}

/// The token of `text` that holds `offset`, without the punctuation around it.
pub fn token_around(text: &str, offset: usize) -> Option<&str> {
    let is_on_text = !text.get(offset..)?.chars().next()?.is_whitespace();
    if !is_on_text {
        return None;
    }
    let start = text[..offset]
        .char_indices()
        .rev()
        .find(|(_, character)| character.is_whitespace())
        .map_or(0, |(start, character)| start + character.len_utf8());
    let end = text[offset..]
        .find(char::is_whitespace)
        .map_or(text.len(), |end| offset + end);
    let token = trim_token(&text[start..end]);
    (!token.is_empty()).then_some(token)
}

/// A token without the punctuation around it. A colon goes when nothing
/// follows it.
pub fn trim_token(token: &str) -> &str {
    token.trim_start_matches(LEADING).trim_end_matches(TRAILING)
}
