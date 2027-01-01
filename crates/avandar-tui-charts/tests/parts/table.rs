use avandar_tui_charts::{DataTable, TableColumn, TableRow};
use avandar_tui_widgets::style::{
    theme::Role,
    width::{WidthLimit, cell_width, text_to_portable},
};

use crate::{
    garden::{create_garden, create_row, theme},
    support::{TRICKY_TEXTS, to_texts},
};

fn print(table: &DataTable, width: WidthLimit) -> Vec<String> {
    to_texts(&table.to_lines(width, &theme()))
}

#[test]
fn a_printed_table_shows_every_column_that_fits() {
    let garden = create_garden();
    assert_eq!(
        print(&garden, WidthLimit::Natural),
        [
            "      \u{2502}     Weather      \u{2502}            Trees             \u{2502}        ",
            "      \u{2502}                  \u{2502}        Oak        \u{2502}   Elm    \u{2502}        ",
            "Day   \u{2502}    Rain      Sun \u{2502}   Planted    Lost \u{2502}  Planted \u{2502}   Hours",
            "Mon   \u{2502}     2.5      7.1 \u{2502}        12       1          3 \u{2502}     6.5",
            "Tue   \u{2502}       \u{2014}      8.4 \u{2502}         9       0          \u{2014} \u{2502}       5",
            "Wed*  \u{2502}   11.25      0.3 \u{2502}         4       \u{2014}          \u{2014} \u{2502}       \u{2014}",
        ]
    );
    // On a narrow screen the columns that fit, from the first.
    let narrow = print(&garden, WidthLimit::Cells(40));
    assert_eq!(
        narrow[2],
        "Day   \u{2502}    Rain      Sun \u{2502}   Planted"
    );
    assert_eq!(print(&garden, WidthLimit::Cells(0)), [""; 0]);
}

#[test]
fn only_a_printed_column_grows() {
    let north = "In the north garden";
    let columns = vec![
        TableColumn::new("Tree", 4).with_group(north),
        TableColumn::new("Age", 3).with_group(north),
    ];
    let table = DataTable::new(
        columns,
        vec![create_row("1", &["a very old oak", "9", "extra"])],
    );
    assert_eq!(
        print(&table, WidthLimit::Natural),
        [
            "  \u{2502}  In the north garden ",
            "  \u{2502}           Tree    Age",
            "1 \u{2502} a very old oak      9",
        ]
    );
    assert_eq!(
        print(&table, WidthLimit::Cells(40)),
        [
            "  \u{2502} In the north\u{2026}",
            "  \u{2502}   Tree    Age",
            "1 \u{2502} a ver\u{2026}      9"
        ]
    );
}

#[test]
fn text_is_untouched_when_printed_and_portable_on_a_screen() {
    for text in TRICKY_TEXTS {
        let column = || TableColumn::new(text, 9);
        let columns = vec![column().with_group(text).with_subgroup(text), column()];
        let row = TableRow::new(text, vec![Some(text.to_owned()), None]);
        let table = DataTable::new(columns, vec![row]).with_label_column(text, 3);
        let printed = print(&table, WidthLimit::Natural);
        let shown = text_to_portable(text);
        let drawn = print(&table, WidthLimit::Cells(60));
        for (row, num_times) in [(0, 1), (1, 1), (2, 3), (3, 2)] {
            assert_eq!(printed[row].matches(text).count(), num_times, "{printed:?}");
            assert_eq!(drawn[row].matches(&*shown).count(), num_times, "{drawn:?}");
        }
        assert_eq!(table.columns()[0].heading(), text);
        assert_eq!(table.rows()[0].label(), text);
        assert_eq!(table.rows()[0].cell(0), Some(text));
        assert_eq!(
            (table.rows()[0].cell(1), table.rows()[0].cell(2)),
            (None, None)
        );
    }
}

#[test]
fn a_printed_table_stays_inside() {
    let columns = TRICKY_TEXTS.map(|text| TableColumn::new(text, 2).with_group(text));
    let rows = TRICKY_TEXTS.map(|text| create_row(text, &TRICKY_TEXTS));
    let tricky = DataTable::new(columns.into(), rows.into());
    for table in [create_garden(), tricky, DataTable::new(vec![], vec![])] {
        for width in 0..=60 {
            for line in print(&table, WidthLimit::Cells(width)) {
                assert!(cell_width(&line) <= usize::from(width), "{width}: {line:?}");
            }
        }
    }
}

#[test]
fn each_printed_row_has_the_paint_of_its_kind() {
    use Role::{Heading, Muted, Value};

    let theme = theme();
    let roles = [Heading, Heading, Heading, Value, Value, Muted];
    let expected = roles.map(|role| vec![theme.style(role)]);
    for width in [WidthLimit::Natural, WidthLimit::Cells(40)] {
        let styles: Vec<Vec<_>> = create_garden()
            .to_lines(width, &theme)
            .iter()
            .map(|line| line.spans.iter().map(|span| span.style).collect())
            .collect();
        assert_eq!(styles, expected, "{width:?}");
    }
}

#[test]
fn a_narrowed_column_trims_before_it_cuts() {
    let table = DataTable::new(
        vec![TableColumn::new("   Padded", 3)],
        vec![
            create_row("x", &["      123456"]),
            create_row("y", &[" 7 "]),
        ],
    );
    let lines = |heading: &str, long: &str, short: &str| {
        [
            format!("  \u{2502} {heading}"),
            format!("x \u{2502} {long}"),
            format!("y \u{2502} {short}"),
        ]
    };
    // A cell that already fits keeps its spaces.
    assert_eq!(
        print(&table, WidthLimit::Cells(10)),
        lines("Padded", "123456", "    7 ")
    );
    assert_eq!(
        print(&table, WidthLimit::Cells(8)),
        lines("Pad\u{2026}", "123\u{2026}", "  7 ")
    );
    assert_eq!(
        print(&table, WidthLimit::Natural)[1],
        "x \u{2502}       123456"
    );
}

#[test]
fn an_empty_subgroup_ends_at_the_edge_of_its_group() {
    let column = |group: &str, subgroup: &str| {
        TableColumn::new("h", 1)
            .with_group(group)
            .with_subgroup(subgroup)
    };
    let columns = vec![column("A", "s"), column("B", ""), column("C", "")];
    let lines = print(&DataTable::new(columns, vec![]), WidthLimit::Natural);
    assert_eq!(lines[1], " \u{2502}  s  \u{2502}     \u{2502}    ");
}

#[test]
fn a_printed_subgroup_widens_its_last_column() {
    let column = |heading: &str| {
        TableColumn::new(heading, 1)
            .with_group("g")
            .with_subgroup("a long subgroup")
    };
    let table = DataTable::new(vec![column("a"), column("b")], vec![]);
    let lines = print(&table, WidthLimit::Natural);
    assert_eq!(lines[1], " \u{2502} a long subgroup");
    assert_eq!(lines[2], " \u{2502}   a           b");
}
