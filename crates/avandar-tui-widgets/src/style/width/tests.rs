//! Tests for measuring text and for each rewriting rule.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::Span;

use super::*;
use crate::style::corpus::{CLUSTERS, LINES};
use crate::style::testing::{Choices, PIECES};

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

/// The column ratatui stops at after placing `text`.
fn placed_width(text: &str) -> usize {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 200, 1));
    let (end, _) = buffer.set_stringn(0, 0, text, 200, Style::new());
    usize::from(end)
}

#[test]
fn the_width_is_the_cells_of_a_buffer() {
    for first in CLUSTERS {
        for second in CLUSTERS {
            let text = format!("{first}{second}");
            assert_eq!(cell_width(&text), placed_width(&text), "{text:?}");
        }
    }
    for line in LINES {
        assert_eq!(cell_width(line), placed_width(line), "{line:?}");
    }
}

#[test]
fn each_kind_of_cluster_becomes_its_portable_form() {
    for (source, expected) in [
        ("\t", " "),
        ("\r\n", " "),
        ("\u{1B}[31m", " [31m"),
        (FAMILY, "\u{1F468}"),
        ("\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}", "\u{1F3F3}"),
        ("\u{2764}\u{FE0F}", "\u{2764}"),
        ("\u{2764}\u{FE0E}", "\u{2764}"),
        ("\u{1F44D}\u{1F3FD}", "\u{1F44D}"),
        ("a\u{200B}b", "ab"),
        ("\u{301}", ""),
        ("e\u{301}", "\u{E9}"),
        ("e\u{302}\u{301}", "\u{1EBF}"),
        ("\u{3B1}\u{314}\u{342}\u{345}", "\u{1F87}"),
        ("\u{438}\u{306}", "\u{439}"),
        ("\u{304B}\u{3099}", "\u{304C}"),
        ("1\u{FE0F}\u{20E3}", "1\u{20E3}"),
        ("\u{1F1FA}\u{1F1F8}\u{200D}", "\u{1F1FA}\u{1F1F8}"),
        ("\u{1F1FA}\u{1F1F8}\u{200D}\u{FE0F}", "\u{1F1FA}\u{1F1F8}"),
        (
            "\u{1F1FA}\u{1F1F8}\u{200D}\u{1F308}",
            "\u{1F1FA}\u{1F1F8}\u{1F308}",
        ),
        ("\u{1F468}\u{200D}", "\u{1F468}"),
        ("\u{1F468}\u{200D}\u{1F469}\u{200D}", "\u{1F468}"),
        ("\u{1F468}\u{200D}\u{2122}", "\u{1F468}"),
    ] {
        assert_eq!(text_to_portable(source), expected, "{source:?}");
    }
}

#[test]
fn what_no_measurement_covers_stays_as_it_is() {
    for text in [
        "\u{915}\u{94D}\u{200D}\u{937}",
        "\u{1F1FA}\u{1F1F8}",
        "q\u{301}",
        "\u{1112}\u{1161}\u{11AB}",
        "\u{FF76}\u{FF9E}",
        "\u{1F3FD}",
    ] {
        assert_eq!(text_to_portable(text), text, "{text:?}");
    }
}

#[test]
fn text_without_anything_to_rewrite_is_borrowed() {
    for text in ["", "plain ~ text", "caf\u{E9} \u{6F22}\u{5B57} \u{1F600}"] {
        assert!(matches!(text_to_portable(text), Cow::Borrowed(same) if same == text));
    }
}

#[test]
fn portable_text_is_portable_already() {
    for first in CLUSTERS {
        for second in CLUSTERS {
            for third in CLUSTERS {
                let text = format!("{first}{second}{third}");
                let once = text_to_portable(&text);
                assert_eq!(text_to_portable(&once), once, "{text:?}");
                assert!(!once.contains(char::is_control));
            }
        }
    }
}

#[test]
fn a_line_is_rewritten_like_its_text() {
    for text in LINES {
        for middle in (0..=text.len()).filter(|&offset| text.is_char_boundary(offset)) {
            let (left, right) = text.split_at(middle);
            let line = Line::from(vec![Span::raw(left), Span::raw(right).red()]);
            let portable = line_to_portable(&line);
            let drawn: String = portable.iter().map(|span| &*span.content).collect();
            assert_eq!(drawn, text_to_portable(text), "{text:?} at {middle}");
            assert!(portable.iter().all(|span| !span.content.is_empty()));
        }
    }
}

#[test]
fn a_split_cluster_takes_the_style_of_its_first_character() {
    let first = Style::new().fg(Color::Red);
    let line = Line::from(vec![
        Span::styled("x\u{1F468}", first),
        Span::raw("\u{200D}\u{1F469}").blue(),
        Span::raw("\u{200D}\u{1F467}!").green(),
    ]);
    assert_eq!(
        line_to_portable(&line).spans,
        [Span::styled("x\u{1F468}", first), Span::raw("!").green()]
    );

    let flag = Line::from(vec![
        Span::styled("\u{1F1FA}", first),
        Span::raw("\u{1F1F8}").blue(),
    ]);
    assert_eq!(
        line_to_portable(&flag).spans,
        [Span::styled("\u{1F1FA}\u{1F1F8}", first)]
    );

    let accent = Line::from(vec![Span::styled("e", first), Span::raw("\u{301}").blue()]);
    assert_eq!(
        line_to_portable(&accent).spans,
        [Span::styled("\u{E9}", first)]
    );
}

#[test]
fn what_draws_nothing_at_the_start_gives_no_style_away() {
    for leading in ["\u{200B}", "\u{FE0F}", "\u{301}"] {
        let line = Line::from(vec![Span::raw(leading).red(), Span::raw("abc").blue()]);
        assert_eq!(
            line_to_portable(&line).spans,
            [Span::raw("abc").blue()],
            "{leading:?}"
        );
    }
}

#[test]
fn a_cluster_takes_no_style_from_a_selector_it_starts_with() {
    let line = Line::from(vec![
        Span::raw("\u{FE0F}").red(),
        Span::raw("\u{FF9E}").blue(),
    ]);
    assert_eq!(
        line_to_portable(&line).spans,
        [Span::raw("\u{FF9E}").blue()]
    );
}

#[test]
fn a_line_keeps_its_own_style_and_alignment() {
    let line = Line::from("a\tb").centered().yellow();
    let portable = line_to_portable(&line);
    assert_eq!(portable, Line::from("a b").centered().yellow());
}

/// Wrapping tells that a cluster is too wide to be counted by the cells of its
/// characters, and looks no further when it has too few bytes to be. The bound
/// holds for the clusters made here, not for every cluster: a quotation mark
/// and a variation selector, U+2018 U+FE01, take one cell more than their
/// characters.
#[test]
fn the_pieces_take_no_more_cells_than_their_characters_and_bytes() {
    for character in '\0'..=char::MAX {
        let cells = cluster_width(character.encode_utf8(&mut [0; 4]));
        assert!(cells <= character.len_utf8(), "{character:?}");
    }
    let mut choices = Choices(0x37);
    for _ in 0..20_000 {
        let joined = choices.join_some(PIECES, 8);
        let text = text_to_portable(&joined);
        for cluster in text.graphemes(true) {
            let num_apart: usize = cluster
                .chars()
                .map(|character| cluster_width(character.encode_utf8(&mut [0; 4])))
                .sum();
            assert!(cluster_width(cluster) <= num_apart, "{cluster:?}");
        }
    }
}
