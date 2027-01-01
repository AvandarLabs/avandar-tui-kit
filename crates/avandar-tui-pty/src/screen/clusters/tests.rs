use ratatui::layout::Size;

use super::*;
use crate::{PaneScreen, screen::emulator::Emulator};

/// The row and column of each cell.
type Places = Vec<(usize, u16)>;

const FAMILY: &str = "👨\u{200d}👩\u{200d}👧";

/// The clusters on a screen of `columns` by 6 after `output`, each with its
/// text and the row and column of its cells.
fn clusters_after(columns: u16, output: &str) -> Vec<(String, Places)> {
    find_after(columns, output)
        .into_iter()
        .map(|cluster| {
            let places = cluster
                .places
                .iter()
                .map(|place| (place.row, place.column))
                .collect();
            (cluster.text, places)
        })
        .collect()
}

/// The same clusters, as they are found.
fn find_after(columns: u16, output: &str) -> Vec<Cluster> {
    let mut emulator = Emulator::new(Size::new(columns, 6), 0);
    emulator.feed(output.as_bytes());
    let view = emulator.view();
    let rows: Vec<CellRow<'_>> = (0..6)
        .map(|row| create_cell_row(&view, row, columns))
        .collect();
    find_clusters(&rows)
}

/// One row of `view`, as the cluster search reads it.
fn create_cell_row(view: &impl PaneScreen, row: u16, columns: u16) -> CellRow<'_> {
    CellRow {
        cells: (0..columns)
            .filter_map(|column| view.cell(column, row))
            .collect(),
        is_wrapped: view.is_row_wrapped(row),
    }
}

#[test]
fn each_kind_of_long_character_is_found_with_its_cells() {
    let expected = [
        (FAMILY, vec![(0, 1), (0, 3), (0, 5)]),
        ("👍🏽", vec![(0, 1), (0, 3)]),
        ("🏳\u{fe0f}\u{200d}🌈", vec![(0, 1), (0, 2)]),
        ("🇺🇸", vec![(0, 1), (0, 2)]),
        ("क\u{94d}\u{200d}ष", vec![(0, 1), (0, 2)]),
        ("ｶ\u{ff9e}", vec![(0, 1), (0, 2)]),
    ];

    for (character, places) in expected {
        assert_eq!(
            clusters_after(12, &format!("a{character}b")),
            [(character.to_owned(), places)]
        );
    }
}

#[test]
fn a_character_on_a_later_row_has_its_row_and_each_cell_its_columns() {
    assert_eq!(
        clusters_after(12, "x\r\na🇺🇸b"),
        [("🇺🇸".to_owned(), vec![(1, 1), (1, 2)])]
    );

    let family = find_after(12, FAMILY);
    let columns: Vec<u16> = family[0].places.iter().map(|place| place.columns).collect();
    assert_eq!(columns, [2, 2, 2]);
}

#[test]
fn ordinary_text_has_none() {
    assert_eq!(clusters_after(12, "plain é e\u{301} 中文 👨 👩"), []);
}

#[test]
fn a_family_is_one_wherever_its_row_breaks() {
    for num_before in 0..=6 {
        let before = "x".repeat(num_before);
        let clusters = clusters_after(6, &format!("{before}{FAMILY}z"));

        assert_eq!(clusters.len(), 1, "after {num_before}");
        assert_eq!(clusters[0].0, FAMILY, "after {num_before}");
        assert_eq!(clusters[0].1.len(), 3, "after {num_before}");
    }
}

#[test]
fn neighbors_and_colors_do_not_change_what_belongs_together() {
    let two = clusters_after(14, &format!("{FAMILY}{FAMILY}"));
    assert_eq!(two.len(), 2);
    assert_eq!(two[1].1, [(0, 6), (0, 8), (0, 10)]);

    let colored = clusters_after(12, "\x1b[31m👨\u{200d}\x1b[32m👩\u{200d}\x1b[33m👧");
    assert_eq!(colored.len(), 1);
    assert_eq!(colored[0].0, FAMILY);
}

#[test]
fn a_row_that_ends_in_a_joiner_goes_on_without_a_mark() {
    let after_a_full_row = clusters_after(4, "ab👨\u{200d}\r\n👩\u{200d}👧");
    assert_eq!(after_a_full_row.len(), 1);
    assert_eq!(after_a_full_row[0].0, FAMILY);
    assert_eq!(after_a_full_row[0].1, [(0, 2), (1, 0), (1, 2)]);
    let after_a_gap = clusters_after(5, "ab👨\u{200d}\r\n👩\u{200d}👧z");
    assert_eq!(after_a_gap, after_a_full_row);

    // The row has room, the next row has no emoji, and nothing is joined.
    assert_eq!(clusters_after(6, "ab👨\u{200d}\r\n👩"), []);
    assert_eq!(clusters_after(4, "ab👨\u{200d}\r\nz"), []);
    assert_eq!(clusters_after(4, "ab👨\r\n👩"), []);
}

#[test]
fn a_gap_before_the_wrap_is_not_part_of_the_character() {
    let clusters = clusters_after(5, &format!("ab{FAMILY}"));

    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].0, FAMILY);
    assert_eq!(clusters[0].1, [(0, 2), (1, 0), (1, 2)]);
}

#[test]
fn a_printed_space_in_the_last_column_ends_the_row() {
    let mut emulator = Emulator::new(Size::new(4, 6), 0);
    emulator.feed("a👨\u{200d} \r\n👩".as_bytes());
    let view = emulator.view();
    let [first_row, second_row] = [0, 1].map(|row| create_cell_row(&view, row, 4));

    assert_eq!(first_row.cells[3].text, " ");
    assert!(!first_row.is_wrapped);
    assert!(!does_row_continue(&first_row, &second_row));
}
