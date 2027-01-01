//! What a terminal sends for a paste.

use crate::PaneModes;

const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

/// The bytes a terminal sends for a paste.
///
/// Line breaks become `CR`: `CRLF`, `LF` and a lone `CR` each count as one.
/// Tabs stay. Every other control character is removed, C1 included. When
/// `modes` has bracketed paste, the text goes between `CSI 200 ~` and
/// `CSI 201 ~`, and nothing in it can end the paste early.
///
/// Empty when nothing is left to paste.
#[must_use]
pub fn paste_to_bytes(text: &str, modes: PaneModes) -> Vec<u8> {
    let typed = text_to_typed(text);
    if typed.is_empty() || !modes.is_bracketed_paste {
        return typed.into_bytes();
    }
    [PASTE_START, typed.as_bytes(), PASTE_END].concat()
}

/// `text` as typed characters: each line break is one `CR`, tabs stay and every
/// other control character is removed. Without the escape character no marker
/// inside the text can work, so what is left of one arrives as harmless
/// characters.
fn text_to_typed(text: &str) -> String {
    let mut typed = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                characters.next_if_eq(&'\n');
                typed.push('\r');
            }
            '\n' => typed.push('\r'),
            '\t' => typed.push('\t'),
            other if other.is_control() => {}
            other => typed.push(other),
        }
    }
    typed
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: PaneModes = PaneModes {
        is_application_cursor: false,
        is_bracketed_paste: false,
    };
    const BRACKETED: PaneModes = PaneModes {
        is_application_cursor: false,
        is_bracketed_paste: true,
    };

    fn paste(text: &str, modes: PaneModes) -> String {
        String::from_utf8(paste_to_bytes(text, modes)).expect("a paste of text is text")
    }

    #[test]
    fn every_kind_of_line_break_is_one_enter() {
        assert_eq!(paste("a\r\nb\nc\rd\n\ne", PLAIN), "a\rb\rc\rd\r\re");
    }

    #[test]
    fn tabs_stay_and_other_control_characters_go() {
        assert_eq!(
            paste("a\tb\u{0}\u{7}\u{1b}\u{7f}\u{85}\u{9b}c", PLAIN),
            "a\tbc"
        );
    }

    #[test]
    fn text_outside_ascii_is_whole() {
        assert_eq!(paste("é中👨\u{200d}👩", PLAIN), "é中👨\u{200d}👩");
    }

    #[test]
    fn a_program_that_asked_gets_markers_around_the_text() {
        assert_eq!(
            paste("one\ntwo", BRACKETED),
            "\u{1b}[200~one\rtwo\u{1b}[201~"
        );
    }

    #[test]
    fn a_marker_inside_the_text_cannot_end_the_paste() {
        let pasted = paste("a\u{1b}[201~b\u{9b}201~c", BRACKETED);

        assert_eq!(pasted, "\u{1b}[200~a[201~b201~c\u{1b}[201~");
        assert_eq!(pasted.matches("\u{1b}[201~").count(), 1);
    }

    #[test]
    fn nothing_to_paste_is_nothing_even_with_markers() {
        assert_eq!(paste_to_bytes("", BRACKETED), b"");
        assert_eq!(paste_to_bytes("\u{1b}\u{7}", BRACKETED), b"");
    }
}
