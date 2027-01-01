use avandar_tui_charts::{
    DataTable, DataTableMotion, DataTableOutcome, DataTableState, TableColumn,
};
use avandar_tui_widgets::style::theme::Role;
use ratatui::{
    layout::Size,
    style::{Color, Style},
    text::Line,
};

use crate::{
    garden::{
        WidgetWithState, browse, create_garden, create_garden_columns, create_grid, create_row,
        theme,
    },
    support::{TRICKY_TEXTS, check_part, to_texts},
};

/// A state that was drawn once at `width` by 9 and then moved.
fn create_state(table: &DataTable, width: u16, motions: &[DataTableMotion]) -> DataTableState {
    let mut state = DataTableState::new();
    state.record_size(table, Size::new(width, 9));
    for motion in motions {
        assert_eq!(state.apply(*motion), DataTableOutcome::Consumed);
    }
    state
}

#[test]
fn the_selected_cell_is_in_brackets() {
    let garden = create_garden();
    let mut state = create_state(&garden, 40, &[DataTableMotion::NextRow]);
    assert_eq!(
        browse(&garden, &mut state, 40, 8),
        [
            "      \u{2502}     Weather      \u{2502}   Trees  ",
            "      \u{2502}                  \u{2502}    Oak   ",
            "Day   \u{2502}  [Rain]      Sun \u{2502}   Planted",
            "Mon   \u{2502}     2.5      7.1 \u{2502}        12",
            "Tue   \u{2502}     [\u{2014}]      8.4 \u{2502}         9",
            "Wed*  \u{2502}   11.25      0.3 \u{2502}         4",
            "* still counting, and the rain gauge was",
            "moved on Tuesday",
        ]
    );
}

#[test]
fn headings_are_cut_where_the_window_is() {
    let garden = create_garden();
    let mut state = create_state(&garden, 40, &[DataTableMotion::LastColumn]);
    assert_eq!(
        browse(&garden, &mut state, 40, 5),
        [
            "             Trees       \u{2502}        ",
            "        Oak   \u{2502}   Elm    \u{2502}        ",
            "Day      Lost \u{2502}  Planted \u{2502} [Hours]",
            "Mon         1          3 \u{2502}   [6.5]",
            "Tue         0          \u{2014} \u{2502}       5",
        ]
    );
    // One column less, and the window starts at the edge of a subgroup.
    assert_eq!(
        browse(&garden, &mut state, 32, 4),
        [
            "         Trees   \u{2502}        ",
            "      \u{2502}   Elm    \u{2502}        ",
            "Day   \u{2502}  Planted \u{2502} [Hours]",
            "Mon            3 \u{2502}   [6.5]",
        ]
    );
}

#[test]
fn headings_give_way_to_a_row_of_data() {
    let garden = create_garden();
    let mut state = DataTableState::new();
    let leaf = "Day   \u{2502}  [Rain]      Sun \u{2502}   Planted";
    let row = "Mon   \u{2502}   [2.5]      7.1 \u{2502}        12";
    let group = "      \u{2502}     Weather      \u{2502}   Trees  ";
    assert_eq!(browse(&garden, &mut state, 40, 3), [group, leaf, row]);
    assert_eq!(browse(&garden, &mut state, 40, 2), [leaf, row]);
    assert_eq!(browse(&garden, &mut state, 40, 1), [row]);
    assert_eq!(browse(&garden, &mut state, 40, 0), [""; 0]);
}

#[test]
fn a_column_too_wide_for_the_screen_keeps_its_bracket_while_there_is_room() {
    let garden = create_garden();
    let mut state = DataTableState::new();
    assert_eq!(
        browse(&garden, &mut state, 12, 6),
        [
            "      \u{2502} Wea\u{2026}",
            "      \u{2502}     ",
            "Day   \u{2502} [R\u{2026}]",
            "Mon   \u{2502} [2\u{2026}]",
            "Tue   \u{2502}    \u{2014}",
            "Wed*  \u{2502} 11.\u{2026}",
        ]
    );
    assert_eq!(
        browse(&garden, &mut state, 9, 6)[3],
        "Mon   \u{2502} \u{2026}"
    );
    assert_eq!(browse(&garden, &mut state, 5, 6)[3], "Mon \u{2026}");
}

#[test]
fn every_column_can_be_reached() {
    let grid = create_grid(3, 23);
    for width in [16, 32, 80, 120] {
        let mut state = create_state(&grid, width, &[]);
        for column in 0..23 {
            let drawn = browse(&grid, &mut state, width, 9);
            assert_eq!(state.selected_column(&grid), Some(column));
            assert!(state.visible_columns().contains(&column));
            assert!(
                drawn[3].contains(&format!("[0.{column}]")),
                "{width}: {drawn:?}"
            );
            let _ = state.apply(DataTableMotion::NextColumn);
        }
        assert_eq!(state.visible_columns().end, 23);
    }
}

#[test]
fn the_window_stays_while_the_selection_moves_inside_it() {
    let grid = create_grid(3, 23);
    let mut state = create_state(&grid, 60, &[DataTableMotion::NextColumn; 12]);
    let _ = browse(&grid, &mut state, 60, 9);
    let window = state.visible_columns();
    assert_eq!((window.end, state.selected_column(&grid)), (13, Some(12)));
    for column in window.clone().rev().skip(1) {
        let _ = state.apply(DataTableMotion::PreviousColumn);
        let _ = browse(&grid, &mut state, 60, 9);
        assert_eq!(
            (state.visible_columns(), state.selected_column(&grid)),
            (window.clone(), Some(column))
        );
    }
    for (motion, column) in [
        (DataTableMotion::LastVisibleColumn, window.end - 1),
        (DataTableMotion::FirstVisibleColumn, window.start),
    ] {
        let _ = state.apply(motion);
        let _ = browse(&grid, &mut state, 60, 9);
        assert_eq!(
            (state.visible_columns(), state.selected_column(&grid)),
            (window.clone(), Some(column))
        );
    }
    let _ = state.apply(DataTableMotion::PreviousColumn);
    let _ = browse(&grid, &mut state, 60, 9);
    assert_eq!(state.visible_columns().start, window.start - 1);
}

/// Every span of a line, as its text and its style.
fn to_pieces(line: &Line<'_>) -> Vec<(String, Style)> {
    line.spans
        .iter()
        .map(|span| (span.content.to_string(), span.style))
        .collect()
}

#[test]
fn gaps_and_edges_take_the_paint_of_their_row() {
    let green = Style::new().fg(Color::Green);
    let mut rows = create_garden().rows().to_vec();
    rows[1] = rows[1]
        .clone()
        .with_paint(green)
        .with_selected_paint(Role::Success);
    let table = DataTable::new(create_garden_columns(), rows).with_label_column("Day", 5);
    let state = create_state(&table, 40, &[DataTableMotion::NextColumn]);
    let lines = table.browse(&state).to_lines(Size::new(40, 9), &theme());
    let pieces = [
        ["Day   \u{2502}    Rain  ", "  [Sun]", " \u{2502}   Planted"],
        ["Mon   \u{2502}     2.5  ", "  [7.1]", " \u{2502}        12"],
        [
            "Tue   \u{2502}       \u{2014}  ",
            "    8.4",
            " \u{2502}         9",
        ],
        ["Wed*  \u{2502}   11.25  ", "    0.3", " \u{2502}         4"],
    ];
    let role = |role| theme().style(role);
    let paints = [
        (role(Role::Heading), role(Role::Prompt)),
        (role(Role::Value), role(Role::Accent)),
        (green, role(Role::Success)),
        (role(Role::Muted), role(Role::Info)),
    ];
    for ((line, texts), (paint, selected)) in lines[2..].iter().zip(pieces).zip(paints) {
        let expected: Vec<_> = texts
            .map(str::to_owned)
            .into_iter()
            .zip([paint, selected, paint])
            .collect();
        assert_eq!(to_pieces(line), expected);
    }
}

#[test]
fn a_table_without_rows_or_columns_draws_what_it_has() {
    let headings = DataTable::new(create_garden_columns(), vec![]).with_label_column("Day", 5);
    let mut state = DataTableState::new();
    assert_eq!(
        browse(&headings, &mut state, 24, 5)[2..],
        ["Day   \u{2502}  [Rain]      Sun", "", ""]
    );
    assert_eq!(
        (
            state.selected_row(&headings),
            state.selected_column(&headings)
        ),
        (None, Some(0))
    );
    let labels = DataTable::new(
        vec![],
        vec![create_row("Mon", &[]), create_row("Tuesday", &["1"])],
    );
    assert_eq!(
        browse(&labels, &mut state, 24, 3),
        ["Mon    ", "Tuesday", ""]
    );
    assert_eq!(state.selected_column(&labels), None);
    assert_eq!(
        browse(&DataTable::new(vec![], vec![]), &mut state, 24, 2),
        ["", ""]
    );
}

fn check_table(table: &DataTable, state: &DataTableState) {
    check_part(
        |size, theme| table.browse(state).to_lines(size, theme),
        |theme| WidgetWithState {
            table,
            state: state.clone(),
            theme: *theme,
        },
    );
}

#[test]
fn a_table_keeps_every_promise() {
    let garden = create_garden();
    check_table(&garden, &DataTableState::new());
    let end_motions = [
        DataTableMotion::LastRow,
        DataTableMotion::LastColumn,
        DataTableMotion::NextRow,
    ];
    check_table(&garden, &create_state(&garden, 30, &end_motions));
    check_table(&DataTable::new(vec![], vec![]), &DataTableState::new());
    let columns = TRICKY_TEXTS.map(|text| TableColumn::new(text, 2).with_group(text));
    let rows = TRICKY_TEXTS.map(|text| create_row(text, &TRICKY_TEXTS));
    let tricky =
        DataTable::new(columns.into(), rows.into()).with_notes(TRICKY_TEXTS.map(Line::raw).into());
    check_table(&tricky, &create_state(&tricky, 30, &end_motions[..2]));
}

#[test]
fn a_padded_selected_cell_is_trimmed_when_its_column_is_narrowed() {
    let table = DataTable::new(
        vec![TableColumn::new("N", 10)],
        vec![
            create_row("a", &["  12  "]),
            create_row("b", &["  123456  "]),
        ],
    );
    let mut state = create_state(&table, 9, &[]);
    assert_eq!(browse(&table, &mut state, 9, 3)[1], "a \u{2502}  [12]");
    let _ = state.apply(DataTableMotion::NextRow);
    assert_eq!(
        browse(&table, &mut state, 9, 3)[2],
        "b \u{2502} [12\u{2026}]"
    );
}

#[test]
fn notes_are_drawn_at_the_left() {
    let notes = vec![
        Line::raw("mid").centered(),
        Line::raw("end").right_aligned(),
    ];
    let table = create_garden().with_notes(notes);
    let state = DataTableState::new();
    let lines = table.browse(&state).to_lines(Size::new(40, 8), &theme());
    assert_eq!([lines[6].alignment, lines[7].alignment], [None, None]);
    assert_eq!(to_texts(&lines[6..]), ["mid", "end"]);
    check_table(&table, &state);
}
