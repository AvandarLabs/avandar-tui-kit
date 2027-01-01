//! A bound on the work of leaving clusters out, without a clock, and that a
//! long cluster is joined as the whole of it would be.

use unicode_segmentation::UnicodeSegmentation;

use super::{Kept, Settler};
use crate::style::portable::count_bytes_read::NUM_BYTES_READ;
use crate::style::portable::portable_clusters;
use crate::style::portable::rewrite::Draft;
use crate::style::portable::stand_in::stand_in;
use crate::style::testing::{Choices, reference_drawn, tag_text};
use crate::style::width::{cell_width, cluster_width, text_to_portable};

const NUM_REPEATS: usize = 2000;

/// Khmer takes no cell for a consonant under a coeng, which joins it to the
/// cluster before, so a kept cluster grows without getting wider.
fn growing_texts() -> [(String, usize); 5] {
    let stacked = "\u{1780}\u{17D2}";
    let half_marks = "\u{301}".repeat(NUM_REPEATS * 4);
    let stacks = stacked.repeat(NUM_REPEATS);
    let wide_marks = "\u{FF9E}".repeat(80);
    [
        (format!("{stacked}\u{6F22}").repeat(NUM_REPEATS), 1),
        (format!("{stacked}\u{6F22}\u{FF9E}").repeat(NUM_REPEATS), 2),
        (
            format!(
                "\u{1780}{half_marks}\u{17D2}{}",
                format!("\u{6F22}{stacked}").repeat(NUM_REPEATS)
            ),
            1,
        ),
        (
            format!(
                "{stacks}{}",
                format!("x{wide_marks}{stacked}").repeat(NUM_REPEATS / 40)
            ),
            80,
        ),
        // Its many different marks make the stand-in long.
        (
            format!("{}{}", many_marks_head(), "\u{6F22}".repeat(NUM_REPEATS)),
            1,
        ),
    ]
}

/// A cluster of one cell that holds many different marks of no width.
fn many_marks_head() -> String {
    let marks = ('\u{300}'..='\u{1FFFF}')
        .filter(|&mark| {
            let pair = format!("\u{1780}{mark}");
            !matches!(mark, '\u{FE0E}' | '\u{FE0F}')
                && pair.graphemes(true).nth(1).is_none()
                && cell_width(mark.encode_utf8(&mut [0; 4])) == 0
        })
        .take(2200);
    std::iter::once('\u{1780}').chain(marks).collect()
}

#[test]
fn joining_costs_no_more_as_the_kept_cluster_grows() {
    for (index, (text, width)) in growing_texts().iter().enumerate() {
        NUM_BYTES_READ.with(|count| count.set(0));
        drop(portable_clusters(text, *width));
        let num_read = NUM_BYTES_READ.with(std::cell::Cell::get);
        assert!(
            num_read <= 64 * text.len(),
            "family {index}: {num_read} bytes read for {}",
            text.len()
        );
    }
}

/// What has boundary or width rules that look back.
const PIECES: &[&str] = &[
    "a",
    "x",
    " ",
    "\u{301}",
    "\u{302}",
    "\u{200B}",
    "\u{200C}",
    "\u{200D}",
    "\u{FE0F}",
    "\u{FF9E}",
    "\u{6F22}",
    "\u{600}",
    "\u{93F}",
    "\u{915}",
    "\u{94D}",
    "\u{93C}",
    "\u{1780}",
    "\u{17D2}",
    "\u{17B6}",
    "\u{1100}",
    "\u{1161}",
    "\u{644}",
    "\u{627}",
    "\u{1A15}",
    "\u{1A17}",
    "\u{1A10}",
    "\u{2D4F}",
    "\u{2D7F}",
    "\u{A4F8}",
    "\u{A4FC}",
    "\u{16D63}",
    "\u{16D67}",
    "\u{16D68}",
    "\u{10C32}",
    "\u{10C03}",
    "\u{1F1FA}",
    "\u{1F600}",
    "\u{2122}",
    "\u{1F3FD}",
    "\u{E33}",
    "\u{D4E}",
    "\u{1B44}",
    "\u{1B13}",
    "\u{1F3F4}",
    "\u{E0061}",
    "\u{E0031}",
    "\u{E007F}",
    "\u{2028}",
    "\u{FFF9}",
    "\u{13430}",
];

/// Some characters break like a control but take a cell. A prepended character
/// before one of them stays on its own.
#[test]
fn a_prepended_character_does_not_join_what_breaks_like_a_control() {
    let wide_marks = "\u{FF9E}".repeat(80);
    let prepends = "\u{600}".repeat(81);
    let cases = [
        ("\u{600}\u{2028}\u{6F22}".to_owned(), 1),
        ("\u{600}\u{FFF9}\u{6F22}".to_owned(), 1),
        ("\u{110BD}\u{13430}\u{6F22}".to_owned(), 1),
        (format!("\u{600}\u{2028}x{wide_marks}"), 80),
        (format!("log line \u{600}\u{2029} {prepends}"), 80),
    ];
    for (text, width) in &cases {
        let clusters = portable_clusters(text, *width);
        let drawn: String = clusters.iter().map(|cluster| &*cluster.text).collect();
        assert_eq!(drawn, reference_drawn(text, *width), "{text:?}");
        let num_graphemes = drawn.graphemes(true).count();
        assert_eq!(clusters.len(), num_graphemes, "{text:?}");
    }
}

/// A join that adds nothing keeps the two apart, so that placing always goes
/// on to what is left.
#[test]
fn a_join_that_adds_nothing_keeps_both_clusters() {
    let mut settler = Settler {
        max_width: 1,
        kept: vec![Kept {
            draft: Draft::from_text("a"),
            width: 1,
            num_character_cells: 1,
            stand_in: None,
            overwide_start: None,
        }],
    };
    let mut pending = Vec::new();
    settler.join("a".to_owned(), Draft::from_text("b"), &mut pending);
    assert!(pending.is_empty());
    let kept: Vec<&str> = settler.kept.iter().map(|kept| &*kept.draft.text).collect();
    assert_eq!(kept, ["a", "b"]);
}

/// Long clusters, made by repeating a few pieces, with something left out in
/// front of what is added to them.
#[test]
fn a_long_cluster_is_joined_as_all_of_it_would_be() {
    let mut choices = Choices(0x37);
    for _ in 0..1500 {
        let (grown, added) = (choices.join_some(PIECES, 4), choices.join_some(PIECES, 4));
        let width = [1, 2, 3, 7, 80][choices.pick(5)];
        // Too wide even for a wide row, so that joins happen there too.
        let apart = if width == 80 {
            format!("x{}", "\u{FF9E}".repeat(80))
        } else {
            "\u{6F22}".to_owned()
        };
        let text = format!(
            "{}{}",
            grown.repeat(40),
            format!("{apart}{added}").repeat(6)
        );
        let clusters = portable_clusters(&text, width);
        let drawn: String = clusters.iter().map(|cluster| &*cluster.text).collect();
        assert_eq!(drawn, reference_drawn(&text, width), "{text:?} {width}");
        for cluster in &clusters {
            assert!(cluster.width <= width, "{text:?} {width}");
        }
        let num_graphemes = drawn.graphemes(true).count();
        assert_eq!(clusters.len(), num_graphemes, "{text:?} {width}");
    }
}

/// Long clusters whose deciding characters stand behind marks: joiners that
/// repeat, and marks that take cells.
#[test]
fn what_decides_a_join_is_in_the_stand_in() {
    let accents = "\u{301}".repeat(30);
    let some = "\u{FF9E}".repeat(25);
    let apart = format!("x{}", "\u{FF9E}".repeat(80));
    let cases = [
        (
            format!("\u{2122}{accents}\u{200D}\u{200D}\u{6F22}\u{2122}"),
            1,
        ),
        (
            format!("\u{2139}{accents}\u{200D}\u{302}\u{200D}\u{6F22}\u{2139}"),
            1,
        ),
        (
            format!("\u{2122}{accents}\u{200D}\u{200D}{apart}\u{2122}"),
            80,
        ),
        (
            format!("\u{1780}\u{FF9E}\u{17D2}{some}{apart}\u{1780}b"),
            80,
        ),
        (
            format!("\u{600}\u{600}\u{2122}{some}\u{200D}{apart}\u{2122}b"),
            80,
        ),
        (
            format!("\u{600}\u{600}\u{915}{some}\u{94D}{apart}\u{915}b"),
            80,
        ),
        (
            format!("\u{600}\u{600}\u{2122}\u{200D}\u{2122}{some}\u{200D}{apart}\u{2122}b"),
            80,
        ),
    ];
    for (number, (text, width)) in cases.iter().enumerate() {
        let clusters = portable_clusters(text, *width);
        let drawn: String = clusters.iter().map(|cluster| &*cluster.text).collect();
        assert_eq!(drawn, reference_drawn(text, *width), "input {}", number + 1);
    }
}

/// Emoji tag sequences have a width that counts their tags, so a long cluster
/// keeps every one of them.
#[test]
fn a_long_cluster_keeps_the_tags_that_decide_its_width() {
    let abc = "\u{E0061}\u{E0062}\u{E0063}".repeat(3);
    let four = "\u{E0061}".repeat(4);
    // The longest chain: three digits on four letters.
    let digits = format!("{}{four}", "\u{E0031}".repeat(3));
    // The longest run of one tag.
    let six = "\u{E0061}".repeat(6);
    let cases = [
        (&abc, 10),
        (&four, 10),
        (&four, 11),
        (&six, 10),
        (&digits, 10),
    ];
    for (tags, width) in cases {
        let text = tag_text(tags);
        let clusters = portable_clusters(&text, width);
        let drawn: String = clusters.iter().map(|cluster| &*cluster.text).collect();
        assert_eq!(drawn, reference_drawn(&text, width), "{tags:?} {width}");
        for cluster in &clusters {
            assert!(cluster.width <= width, "{tags:?} {width}");
        }
    }
}

/// An odd run of Kirat Rai vowels carries its oddness to whatever follows.
#[test]
fn a_long_odd_run_of_vowels_is_read_once() {
    let run = "\u{16D68}".repeat(NUM_REPEATS);
    // Something too wide, so that what is kept is compared.
    let too_wide = "\u{600}".repeat(NUM_REPEATS + 30);
    let text = format!("\u{600}\u{600}\u{16D67}{run}x{too_wide}a");
    NUM_BYTES_READ.with(|count| count.set(0));
    drop(portable_clusters(&text, NUM_REPEATS + 20));
    let num_read = NUM_BYTES_READ.with(std::cell::Cell::get);
    assert!(num_read <= 64 * text.len(), "{num_read} for {}", text.len());
}

/// That `added` meets the same boundary after `cluster` and after its stand-in,
/// and changes the width by as much.
fn assert_answers_alike(cluster: &str, added: &str) {
    let short = stand_in(cluster);
    let (whole, cut) = (format!("{cluster}{added}"), format!("{short}{added}"));
    let first_len = |text: &str| text.graphemes(true).next().map_or(0, str::len);
    let context = format!("{cluster:?} + {added:?} as {short:?}");
    assert_eq!(
        first_len(&whole).saturating_sub(cluster.len()),
        first_len(&cut).saturating_sub(short.len()),
        "{context}"
    );
    let first = |text: &str| cell_width(&text[..first_len(text)]);
    assert_eq!(
        first(&whole).wrapping_sub(cell_width(cluster)),
        first(&cut).wrapping_sub(cell_width(&short)),
        "{context}"
    );
}

/// Whatever is added to a cluster, its stand-in gets the same boundary and the
/// same change of width.
#[test]
fn a_stand_in_answers_as_the_whole_cluster_does() {
    let mut choices = Choices(0x37);
    let mut num_compared = 0;
    while num_compared < 4000 {
        let mut some = || choices.join_some(PIECES, 4);
        let (start, unit, end, added) = (some(), some(), some(), some());
        let text = format!("{start}{}{end}", unit.repeat(40));
        let Some(cluster) = text.graphemes(true).max_by_key(|cluster| cluster.len()) else {
            continue;
        };
        if cluster.len() <= 64 {
            continue;
        }
        num_compared += 1;
        assert_answers_alike(cluster, &added);
    }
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

/// Runs of the two Kirat Rai vowels whose oddness decides what one more does.
#[test]
fn a_stand_in_keeps_the_oddness_of_a_run_of_vowels() {
    let (vowel_e, vowel_ai) = ("\u{16D67}", "\u{16D68}");
    let half = vowel_ai.repeat(20);
    let clusters = [
        vowel_e.repeat(40),
        vowel_e.repeat(41),
        vowel_ai.repeat(40),
        format!("{vowel_e}{vowel_ai}").repeat(40),
        format!("{half}{vowel_e}{half}"),
    ];
    for cluster in &clusters {
        for added in [vowel_e, vowel_ai] {
            assert_answers_alike(cluster, added);
        }
    }
}

/// Four tag digits are one more than a sequence takes, so none may be lost.
#[test]
fn a_stand_in_keeps_one_tag_digit_too_many() {
    let cluster = format!(
        "{}\u{1F3F4}{}{}\u{E007F}\u{200D}",
        "\u{2122}\u{200D}".repeat(8),
        "\u{E0031}".repeat(4),
        "\u{E0061}".repeat(4)
    );
    assert_answers_alike(&cluster, "\u{1F468}");
}
