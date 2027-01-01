use avandar_tui_charts::{RecordTable, StackedLabels};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::{WidthLimit, text_to_portable},
};

use crate::support::{TRICKY_TEXTS, check_part, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

fn to_owned_texts(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|&text| text.to_owned()).collect()
}

fn create_table(headers: &[&str], rows: &[&[&str]]) -> RecordTable {
    RecordTable::new(
        to_owned_texts(headers),
        rows.iter().map(|row| to_owned_texts(row)).collect(),
    )
}

fn create_trees() -> RecordTable {
    create_table(
        &["Tree", "Height"],
        &[
            &["Oak", "3.5 m"],
            &["\u{6F22}\u{5B57}"],
            &["Elm", "2 m", "extra"],
        ],
    )
    .with_title("Trees planted")
}

fn draw(table: &RecordTable, width: u16) -> Vec<String> {
    to_texts(&table.to_lines(WidthLimit::Cells(width), &theme()))
}

#[test]
fn a_box_is_as_wide_as_its_texts() {
    let boxed = [
        "Trees planted",
        "",
        "\u{250C}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{252C}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}",
        "\u{2502} Tree \u{2502} Height \u{2502}",
        "\u{251C}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{253C}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2524}",
        "\u{2502} Oak  \u{2502} 3.5 m  \u{2502}",
        "\u{2502} \u{6F22}\u{5B57} \u{2502}        \u{2502}",
        "\u{2502} Elm  \u{2502} 2 m    \u{2502}",
        "\u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2534}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}",
    ];
    assert_eq!(draw(&create_trees(), 17), boxed);
    assert_eq!(draw(&create_trees(), 90), boxed);
    assert_eq!(
        to_texts(&create_trees().to_lines(WidthLimit::Natural, &theme())),
        boxed
    );
}

#[test]
fn a_table_that_does_not_fit_becomes_records() {
    let records = [
        "Trees planted",
        "",
        "Tree: Oak",
        "Height: 3.5 m",
        "",
        "Tree: \u{6F22}\u{5B57}",
        "",
        "Tree: Elm",
        "Height: 2 m",
    ];
    assert_eq!(draw(&create_trees(), 16), records);
    // The title alone is too wide.
    let titled = create_trees().with_title("Trees planted this spring");
    assert_eq!(
        draw(&titled, 18)[..4],
        ["Trees planted this", "spring", "", "Tree: Oak"]
    );
    assert_eq!(draw(&titled, 0), [""; 0]);
}

#[test]
fn a_table_of_names_and_values_labels_with_its_names() {
    let rows: [&[&str]; 3] = [
        &["Rain", "2.5 mm on Tuesday"],
        &["Sun"],
        &["Wind", "calm", "north"],
    ];
    let table =
        create_table(&["What", "Value"], &rows).with_stacked_labels(StackedLabels::FirstColumn);
    assert_eq!(
        draw(&table, 16),
        [
            "",
            "Rain: 2.5 mm on",
            "Tuesday",
            "",
            "What: Sun",
            "",
            "What: Wind",
            "Value: calm"
        ]
    );
}

#[test]
fn a_long_word_wraps_and_is_never_cut() {
    let table = create_table(&["Path"], &[&["garden/north/old-oak"]]);
    let lines = draw(&table, 9);
    assert!(lines.iter().all(|line| line.len() <= 9), "{lines:?}");
    assert_eq!(lines.concat().replace(' ', ""), "Path:garden/north/old-oak");
}

#[test]
fn a_table_without_rows_can_say_so() {
    let table = create_table(&["Tree"], &[]);
    assert_eq!(draw(&table, 40).len(), 4);
    let table = table.with_empty_text("Nothing planted yet.");
    let lines = table.to_lines(WidthLimit::Cells(40), &theme());
    assert_eq!(to_texts(&lines)[4], "Nothing planted yet.");
    assert_eq!(lines[4].spans[0].style, theme().style(Role::Muted));
    assert_eq!(draw(&table, 7), ["Nothing", "planted", "yet."]);
    let full = create_trees().with_empty_text("Nothing planted yet.");
    assert_eq!(draw(&full, 40), draw(&create_trees(), 40));
}

#[test]
fn each_line_of_a_box_has_one_paint() {
    let lines = create_trees().to_lines(WidthLimit::Natural, &theme());
    let roles = [
        (0, Role::Heading),
        (2, Role::Muted),
        (3, Role::Accent),
        (4, Role::Muted),
        (5, Role::Value),
        (6, Role::Value),
        (7, Role::Value),
        (8, Role::Muted),
    ];
    for (row, role) in roles {
        assert_eq!(
            (lines[row].spans.len(), lines[row].spans[0].style),
            (1, theme().style(role)),
            "{row}"
        );
    }
}

#[test]
fn each_stacked_line_has_the_paint_of_its_text() {
    let paints = |table: &RecordTable| -> Vec<_> {
        let lines = table.to_lines(WidthLimit::Cells(9), &theme());
        lines
            .iter()
            .map(|line| {
                let styles: Vec<_> = line.spans.iter().map(|span| span.style).collect();
                (to_texts(std::slice::from_ref(line)).concat(), styles)
            })
            .collect()
    };
    let painted = |text: &str, role| (text.to_owned(), vec![theme().style(role)]);
    let blank = (String::new(), Vec::new());

    let table = create_table(&["Tree"], &[&["old oak"]]).with_title("Trees planted");
    assert_eq!(
        paints(&table),
        [
            painted("Trees", Role::Heading),
            painted("planted", Role::Heading),
            blank,
            painted("Tree: old", Role::Value),
            painted("oak", Role::Value),
        ]
    );
    let table = create_table(&["Tree", "Height"], &[]).with_empty_text("none yet");
    assert_eq!(paints(&table), [painted("none yet", Role::Muted)]);
}

#[test]
fn text_is_untouched_when_printed_except_for_control_characters() {
    for text in TRICKY_TEXTS {
        let table = create_table(&[text], &[&[text]]).with_title(text);
        let printed = to_texts(&table.to_lines(WidthLimit::Natural, &theme()));
        let kept = text.replace(['\t', '\n'], " ");
        let shown = text_to_portable(&kept);
        for (row, line) in [(0, 0), (3, 3), (5, 5)] {
            assert!(printed[row].contains(&kept), "{printed:?}");
            assert!(draw(&table, 40)[line].contains(&*shown), "{shown:?}");
        }
    }
}

#[test]
fn a_record_table_keeps_every_promise() {
    let rows: Vec<&[&str]> = vec![&TRICKY_TEXTS, &["1"], &[]];
    let tables = [
        create_trees(),
        create_table(&TRICKY_TEXTS, &rows).with_title(TRICKY_TEXTS.concat()),
        create_table(&[], &[]).with_empty_text("none"),
    ];
    for table in tables {
        check_part(
            |size, theme| table.to_lines(WidthLimit::Cells(size.width), theme),
            |theme| table.to_widget(theme),
        );
    }
}

#[test]
fn a_record_never_shows_more_cells_than_headers() {
    let rows: &[&[&str]] = &[&["A", "EXTRA"]];
    for headers in [&[][..], &["Field"], &["Field", "Value"]] {
        let table = create_table(headers, rows).with_stacked_labels(StackedLabels::FirstColumn);
        for width in [2, 8, 80] {
            let drawn = draw(&table, width).join("\n");
            assert_eq!(
                drawn.contains("EXTRA") || drawn.contains("EX"),
                headers.len() >= 2,
                "{headers:?} at {width}: {drawn}"
            );
        }
    }
}

#[test]
fn a_box_without_headers_has_both_its_ends() {
    let table = create_table(&[], &[&["A", "EXTRA"]]);
    let boxed = draw(&table, 80);
    assert_eq!(boxed, ["┌┐", "││", "├┤", "││", "└┘"]);
}
