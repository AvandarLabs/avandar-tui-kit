use avandar_tui_charts::{TableChartSplit, split_table_and_chart};

const fn create_split(
    num_body_rows: u16,
    num_gap_rows: u16,
    num_chart_rows: u16,
) -> TableChartSplit {
    TableChartSplit {
        num_body_rows,
        num_gap_rows,
        num_chart_rows,
    }
}

#[test]
fn each_panel_height_splits_into_its_rows_gap_and_chart() {
    // Panel height, fixed rows, body lines.
    let cases = [
        ((9, 4, 30), create_split(1, 0, 4)),
        ((6, 4, 30), create_split(1, 0, 1)),
        ((5, 4, 30), create_split(1, 0, 0)),
        ((4, 4, 30), create_split(0, 0, 0)),
        ((10, 4, 30), create_split(1, 1, 4)),
        ((24, 4, 30), create_split(11, 1, 8)),
        ((24, 4, 3), create_split(3, 1, 16)),
        ((40, 4, 300), create_split(26, 1, 9)),
        ((40, 4, 0), create_split(0, 1, 35)),
        ((2, 9, 1), create_split(0, 0, 0)),
        ((10, 10, 5), create_split(0, 0, 0)),
        ((u16::MAX, 0, usize::MAX), create_split(u16::MAX - 10, 1, 9)),
    ];
    for ((panel, fixed, body), split) in cases {
        assert_eq!(
            split_table_and_chart(panel, fixed, body),
            split,
            "{panel}, {fixed}, {body}"
        );
    }
}

#[test]
fn every_row_of_the_panel_is_used() {
    for panel in 6..=40 {
        for fixed in 0..panel {
            for body in 0..60_u16 {
                let split = split_table_and_chart(panel, fixed, usize::from(body));
                let used = split.num_body_rows + split.num_gap_rows + split.num_chart_rows;
                assert_eq!(used + fixed, panel);
                assert!(split.num_body_rows <= body);
                assert_eq!(split.num_gap_rows, u16::from(panel >= 10));
                // The table goes without a row only when the chart keeps few.
                let is_table_cut = split.num_body_rows < body;
                assert!(
                    !is_table_cut || split.num_chart_rows <= 9,
                    "{panel}, {fixed}, {body}: {split:?}"
                );
            }
        }
    }
}
