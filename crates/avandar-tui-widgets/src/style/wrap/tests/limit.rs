//! Clusters at and past the most cells ratatui can count.

use super::differential::layouts;
use super::*;

const JAMO: &str = "\u{1112}";
const MARK: &str = "\u{FF9E}";
const WIDE: &str = "\u{6F22}";
const ACCENT: &str = "\u{301}";
/// The one `x` that ends every case.
const ONE_X: (&str, usize) = ("x", 1);

/// A line, the width it is wrapped to, and what its one row must be: for each
/// drawn cluster, its cells and the source they own.
struct Case {
    text: String,
    width: u16,
    clusters: Vec<(u16, Range<usize>)>,
}

fn case(pieces: &[(&str, usize)], width: u16, clusters: &[(u16, Range<usize>)]) -> Case {
    Case {
        text: pieces
            .iter()
            .map(|(piece, num_repeats)| piece.repeat(*num_repeats))
            .collect(),
        width,
        clusters: clusters.to_vec(),
    }
}

/// Two flag halves with more than can be counted between them.
fn flag_pieces() -> [(&'static str, usize); 7] {
    [
        ("\u{1F1FA}", 1),
        (JAMO, 2),
        (WIDE, 1),
        (MARK, 4),
        (JAMO, 32766),
        ("\u{1F1F8}", 1),
        ONE_X,
    ]
}

fn cases() -> Vec<Case> {
    vec![
        case(
            &[(JAMO, 32769), (WIDE, 1), (MARK, 1), (JAMO, 32756), ONE_X],
            2,
            &[(1, 0..196_582)],
        ),
        case(&flag_pieces(), 4, &[(2, 0..98_327), (1, 98_327..98_328)]),
        case(&[(JAMO, 32769), ONE_X], 2, &[(1, 0..98_308)]),
        case(
            &[(JAMO, 32), (WIDE, 1), (MARK, 64), (JAMO, 32737), ONE_X],
            64,
            &[(1, 0..98_503)],
        ),
        case(&[(JAMO, 32768), ONE_X], 2, &[(1, 0..98_305)]),
        case(
            &[(JAMO, 32767), ONE_X],
            65535,
            &[(65534, 0..98_301), (1, 98_301..98_302)],
        ),
        case(
            &[("a", 1), (ACCENT, 40_000), ONE_X],
            2,
            &[(1, 0..80_001), (1, 80_001..80_002)],
        ),
        case(&[(ACCENT, 40_000), ONE_X], 2, &[(1, 0..80_001)]),
        case(
            &[(JAMO, 1), (WIDE, 1), (MARK, 1), (JAMO, 1), ONE_X],
            2,
            &[(1, 0..13)],
        ),
        case(
            &[(JAMO, 8), (WIDE, 1), (MARK, 64), (JAMO, 8), ONE_X],
            64,
            &[(32, 0..243), (1, 243..244)],
        ),
    ]
}

/// Whether `rows` is the one row of `case`, ending in its `x`.
fn is_expected(rows: &[WrappedRow], case: &Case) -> bool {
    let [row] = rows else {
        return false;
    };
    let sources = case
        .clusters
        .iter()
        .flat_map(|(num_cells, source)| (0..*num_cells).map(move |_| source.clone()));
    row.line().to_string().ends_with('x')
        && usize::from(row.width) == sources.clone().count()
        && (0..row.width)
            .zip(sources)
            .all(|(column, source)| row.source_at(column) == source)
        && row.source_range() == (0..case.text.len())
}

#[test]
fn rows_at_and_past_the_count_limit_draw_only_what_fits() {
    let mut failures = Vec::new();
    for (number, case) in cases().iter().enumerate() {
        for (layout, line) in layouts(&case.text).iter().enumerate() {
            let rows = wrap_line_to_rows(line, case.width);
            if !is_expected(&rows, case) {
                let widths: Vec<u16> = rows.iter().map(|row| row.width).collect();
                failures.push(format!(
                    "input {} layout {layout}: rows of {widths:?} cells",
                    number + 1
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Leaving out the zero width space brings together a cluster of exactly
/// 65,536 cells, which ratatui's count gives no cells.
#[test]
fn a_cluster_ratatui_counts_as_empty_is_kept() {
    let consonant = "\u{915}\u{94D}";
    for num_repeats in [1, 4] {
        let left = format!("{}{consonant}", JAMO.repeat(32_767)).repeat(num_repeats);
        let right = format!("{}\u{915}{JAMO}", consonant.repeat(65_534)).repeat(num_repeats);
        let text = format!("{left}\u{200B}{right}");
        // Not `assert_eq!`, which would print every character of both.
        assert!(
            text_to_portable(&text) == format!("{left}{right}"),
            "{num_repeats} repeats"
        );
        assert_eq!(truncate_to_width(&text, 80), "\u{2026}");
        let line = truncate_line(&Line::from(text.as_str()), 80);
        assert_eq!(line.to_string(), "\u{2026}");
    }
}

#[test]
fn what_takes_no_cells_is_left_out_however_long() {
    let accents = format!("{}x", ACCENT.repeat(40_000));
    assert_eq!(text_to_portable(&accents), "x");
}

#[test]
fn a_modifier_between_the_halves_of_a_flag_is_left_out() {
    assert_eq!(
        text_to_portable("\u{1F1FA}\u{200B}\u{1F3FD}\u{1F1F8}"),
        "\u{1F1FA}\u{1F1F8}"
    );
}
