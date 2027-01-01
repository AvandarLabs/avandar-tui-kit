//! Addresses in a text.

use std::collections::HashSet;

const SCHEMES: [&str; 2] = ["http://", "https://"];
/// What ends an address, besides whitespace.
const TERMINATORS: [char; 11] = ['<', '>', '(', ')', '[', ']', '{', '}', '|', '\\', '^'];
/// What does not belong to an address at its end.
const TRAILING: [char; 11] = ['.', ',', ';', ':', '!', '?', '"', '\'', '»', '…', '`'];

/// The addresses in `text`, in order, each once.
///
/// An address starts with `http://` or `https://`. Any other scheme is left
/// out, so that an address in a text cannot start the handler of another
/// scheme. That says nothing about paths: one can name a program, and
/// [`SystemOpener`](crate::SystemOpener) runs it.
///
/// ```
/// use avandar_tui_document::find_urls;
///
/// let text = "See <https://example.com/a>, or https://example.com/b.";
/// assert_eq!(find_urls(text), ["https://example.com/a", "https://example.com/b"]);
/// ```
#[must_use]
pub fn find_urls(text: &str) -> Vec<&str> {
    let mut seen_urls = HashSet::new();
    let mut urls = Vec::new();
    let mut start = 0;
    while let Some(offset) = text[start..].find("http") {
        start += offset;
        // The cheap check goes first: reading scans to the end of the run.
        let url = (!ends_with_scheme_character(&text[..start]))
            .then(|| read_url(&text[start..]))
            .flatten();
        let Some(url) = url else {
            start += "http".len();
            continue;
        };
        if seen_urls.insert(url) {
            urls.push(url);
        }
        start += url.len();
    }
    urls
}

/// The address `text` starts with.
fn read_url(text: &str) -> Option<&str> {
    let scheme = SCHEMES.iter().find(|scheme| text.starts_with(**scheme))?;
    let end = text
        .find(|character: char| character.is_whitespace() || TERMINATORS.contains(&character))
        .unwrap_or(text.len());
    let url = text[..end].trim_end_matches(TRAILING);
    (url.len() > scheme.len()).then_some(url)
}

/// Whether what follows is the rest of another scheme, as in `git+https://`.
fn ends_with_scheme_character(text: &str) -> bool {
    text.ends_with(|character: char| {
        character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
    })
}
