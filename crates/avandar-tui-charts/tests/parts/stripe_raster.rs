use avandar_tui_charts::{StripeCell, StripeMark, StripeSpan, rasterize_stripe};

/// The strip as text: `.` for an empty cell and `?` for a pending one.
fn draw(marks: &[(StripeSpan, char)], elapsed: Option<f64>, num_cells: u16) -> String {
    let marks: Vec<_> = marks
        .iter()
        .map(|&(span, kind)| StripeMark { span, kind })
        .collect();
    rasterize_stripe(&marks, elapsed, num_cells)
        .into_iter()
        .map(|cell| match cell {
            StripeCell::Empty => '.',
            StripeCell::Marked(kind) => kind,
            StripeCell::Pending => '?',
        })
        .collect()
}

const fn band(from: f64, to: f64) -> StripeSpan {
    StripeSpan::Band { from, to }
}

const fn block(from: f64, to: f64) -> StripeSpan {
    StripeSpan::Block { from, to }
}

const fn tick(at: f64) -> StripeSpan {
    StripeSpan::Tick { at }
}

#[test]
fn a_band_fills_the_cells_whose_middle_it_covers() {
    for (from, to, expected) in [
        (0.0, 1.0, "bbbbbbbbbb"),
        (0.0, 0.25, "bb........"),
        (0.05, 0.25, "bb........"),
        (0.06, 0.26, ".bb......."),
        (0.96, 1.0, ".........."),
        (-3.0, 0.1, "b........."),
        (0.9, 7.0, ".........b"),
    ] {
        assert_eq!(
            draw(&[(band(from, to), 'b')], None, 10),
            expected,
            "{from}..{to}"
        );
    }
}

#[test]
fn a_block_fills_every_cell_it_touches() {
    for (from, to, expected) in [
        (0.0, 1.0, "bbbbbbbbbb"),
        (0.19, 0.21, ".bb......."),
        (0.2, 0.3, "..b......."),
        (0.99, 1.0, ".........b"),
        (0.45, 0.45, "....b....."),
        (1.2, 1.5, ".........."),
    ] {
        assert_eq!(
            draw(&[(block(from, to), 'b')], None, 10),
            expected,
            "{from}..{to}"
        );
    }
}

#[test]
fn a_tick_takes_the_one_cell_that_holds_it() {
    for (at, expected) in [
        (0.0, "t........."),
        (0.199, ".t........"),
        (0.2, "..t......."),
        (1.0, ".........t"),
        (8.0, ".........t"),
        (-8.0, "t........."),
    ] {
        assert_eq!(draw(&[(tick(at), 't')], None, 10), expected, "{at}");
    }
}

#[test]
fn the_last_mark_wins_and_nothing_else_does() {
    let night = (band(0.0, 0.5), 'n');
    let nap = (block(0.2, 0.8), 's');
    let meal = (tick(0.4), 'm');
    assert_eq!(draw(&[night, nap, meal], None, 10), "nnssmsss..");
    assert_eq!(draw(&[meal, nap, night], None, 10), "nnnnnsss..");
}

#[test]
fn what_has_not_happened_covers_every_mark() {
    let all = [(band(0.0, 1.0), 'b')];
    assert_eq!(draw(&all, Some(0.0), 10), "??????????");
    assert_eq!(draw(&all, Some(0.31), 10), "bbbb??????");
    assert_eq!(draw(&all, Some(0.4), 10), "bbbb??????");
    assert_eq!(draw(&all, Some(1.0), 10), "bbbbbbbbbb");
    assert_eq!(draw(&all, Some(f64::NAN), 10), "bbbbbbbbbb");
}

#[test]
fn a_span_with_a_missing_or_crossed_end_is_skipped() {
    for span in [
        band(f64::NAN, 1.0),
        band(0.8, 0.2),
        block(0.0, f64::INFINITY),
        block(0.8, 0.2),
        tick(f64::NAN),
    ] {
        assert_eq!(draw(&[(span, 'x')], None, 4), "....", "{span:?}");
    }
    assert_eq!(
        draw(&[(tick(0.5), 'x'), (block(0.0, 1.0), 'x')], Some(0.5), 0),
        ""
    );
}

#[test]
fn a_day_of_bands_blocks_and_ticks_draws_each_in_its_cells() {
    let marks = [
        (band(0.0, 0.45), 'n'),
        (block(0.05, 0.43), 's'),
        (block(0.62, 0.66), 's'),
        (tick(0.21), 'd'),
        (tick(0.5), 'd'),
        (tick(0.21), 'm'),
        (tick(0.58), 'm'),
    ];
    assert_eq!(
        draw(&marks, Some(0.81), 48),
        "nnssssssssmssssssssssn..d..m.sss.......?????????"
    );
}
