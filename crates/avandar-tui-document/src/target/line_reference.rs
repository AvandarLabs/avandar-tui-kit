//! The line that follows a path: `:12`, `:L12`, `:L1-L6`, `:12:5`, `:12-20`,
//! `:12:5-9`, `:12:5-13:1`.

use super::PathStyle;

/// A token without its line reference, and the first line it names. Line 0
/// becomes 1. A column is dropped.
pub fn split_line_reference(token: &str, path_style: PathStyle) -> (&str, Option<u32>) {
    let search_start = if path_style == PathStyle::Windows && starts_with_drive(token) {
        2
    } else {
        0
    };
    token[search_start..]
        .match_indices(':')
        .find_map(|(colon, _)| {
            let colon = search_start + colon;
            read_line(&token[colon + 1..]).map(|line| (&token[..colon], Some(line)))
        })
        .unwrap_or((token, None))
}

/// Whether a token starts with `C:\` or `C:/`.
const fn starts_with_drive(token: &str) -> bool {
    matches!(token.as_bytes(), [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic())
}

/// The first line of a reference, or `None` when `reference` is something else.
fn read_line(reference: &str) -> Option<u32> {
    let (lines, column) = reference
        .split_once(':')
        .map_or((reference, None), |(lines, column)| (lines, Some(column)));
    if let Some(column) = column {
        // A range of columns: `5-9`, or `5-13:1` into a later line.
        let mut numbers = column.split(['-', ':']);
        if !numbers.all(|number| read_number(number).is_some()) {
            return None;
        }
    }
    let (first, last) = lines
        .split_once('-')
        .map_or((lines, None), |(first, last)| (first, Some(last)));
    if let Some(last) = last {
        read_number(last.strip_prefix('L').unwrap_or(last))?;
    }
    read_number(first.strip_prefix('L').unwrap_or(first)).map(|line| line.max(1))
}

/// A number of ASCII digits. One that is too large is the largest there is.
fn read_number(digits: &str) -> Option<u32> {
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| digits.parse().unwrap_or(u32::MAX))
}
