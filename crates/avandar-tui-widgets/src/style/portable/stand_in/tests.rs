//! That a stand-in answers as the whole cluster does.

use unicode_segmentation::UnicodeSegmentation;

use super::build_stand_in;
use crate::style::testing::{Choices, PIECES};
use crate::style::width::cell_width;

/// That `added` meets the same boundary after `cluster` and after its stand-in,
/// and changes the width by as much.
fn assert_answers_alike(cluster: &str, added: &str) {
    let short_stand_in = build_stand_in(cluster);
    let (whole, cut) = (
        format!("{cluster}{added}"),
        format!("{short_stand_in}{added}"),
    );
    let first_len = |text: &str| text.graphemes(true).next().map_or(0, str::len);
    let context = format!("{cluster:?} + {added:?} as {short_stand_in:?}");
    assert_eq!(
        first_len(&whole).saturating_sub(cluster.len()),
        first_len(&cut).saturating_sub(short_stand_in.len()),
        "{context}"
    );
    let first = |text: &str| cell_width(&text[..first_len(text)]);
    assert_eq!(
        first(&whole).wrapping_sub(cell_width(cluster)),
        first(&cut).wrapping_sub(cell_width(&short_stand_in)),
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
        let mut random_text = || choices.join_some(PIECES, 4);
        let (start, unit, end, added) =
            (random_text(), random_text(), random_text(), random_text());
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

/// Runs of the two Kirat Rai vowels whose oddness decides what one more does.
#[test]
fn a_stand_in_keeps_the_oddness_of_a_run_of_vowels() {
    let vowel_e = "\u{16D67}";
    let vowel_ai = "\u{16D68}";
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
