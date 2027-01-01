use avandar_tui_charts::{PlotPoint, smooth_curve};

fn points(points: &[(f64, f64)]) -> Vec<PlotPoint> {
    points.iter().map(|&(x, y)| PlotPoint { x, y }).collect()
}

fn to_pairs(points: &[PlotPoint]) -> Vec<(f64, f64)> {
    points.iter().map(|point| (point.x, point.y)).collect()
}

#[test]
fn a_curve_passes_through_its_samples() {
    let samples = [(0.0, 0.0), (2.0, 4.0), (3.0, 4.0), (6.0, 10.0)];
    let curve = to_pairs(&smooth_curve(&points(&samples), 3));
    let expected = [
        (0.0, 0.0),
        (0.666_666_666_666_666_6, 1.629_629_629_629_629_5),
        (1.333_333_333_333_333_3, 3.259_259_259_259_259),
        (2.0, 4.0),
        (2.333_333_333_333_333_5, 4.0),
        (2.666_666_666_666_666_5, 4.0),
        (3.0, 4.0),
        (4.0, 5.111_111_111_111_111),
        (5.0, 7.555_555_555_555_554),
        (6.0, 10.0),
    ];
    assert_eq!(curve.len(), expected.len());
    for ((x, y), (expected_x, expected_y)) in curve.into_iter().zip(expected) {
        assert!(
            (x - expected_x).abs() < 1e-12 && (y - expected_y).abs() < 1e-12,
            "{x}, {y}"
        );
    }
}

#[test]
fn a_curve_stays_between_neighbors() {
    let samples = [
        (0.0, 3.0),
        (1.0, 9.0),
        (1.5, 8.5),
        (7.0, 0.0),
        (8.0, 0.0),
        (8.1, 20.0),
        (30.0, 21.0),
    ];
    let samples = points(&samples);
    let curve = smooth_curve(&samples, 40);
    assert_eq!(curve.len(), 6 * 40 + 1);
    for (index, point) in curve.iter().enumerate() {
        let (start, end) = (samples[index / 40], samples[(index / 40 + 1).min(6)]);
        assert!(
            (start.y.min(end.y)..=start.y.max(end.y)).contains(&point.y),
            "{point:?}"
        );
        assert!(index % 40 != 0 || *point == start, "{point:?}");
    }
}

#[test]
fn samples_that_do_not_move_on_are_skipped() {
    let samples = [
        (0.0, 1.0),
        (0.0, 5.0),
        (f64::NAN, 2.0),
        (2.0, f64::INFINITY),
        (2.0, 3.0),
        (1.0, 9.0),
    ];
    assert_eq!(
        to_pairs(&smooth_curve(&points(&samples), 0)),
        [(0.0, 1.0), (2.0, 3.0)]
    );
    assert_eq!(
        to_pairs(&smooth_curve(&points(&[(4.0, 1.0)]), 9)),
        [(4.0, 1.0)]
    );
    assert_eq!(smooth_curve(&[], 9), []);
}

#[test]
fn a_tangent_weighs_the_slopes_by_their_widths() {
    let curve = smooth_curve(&points(&[(0.0, 0.0), (1.0, 1.0), (3.0, 2.0)]), 2);
    // The tangent at x = 1 is 9 / 13, between the slopes 1 and 1 / 2.
    let tangent = 9.0 / 13.0;
    assert!(
        (curve[1].y - (0.5 + (1.0 - tangent) / 8.0)).abs() < 1e-12,
        "{curve:?}"
    );
    assert!(
        (curve[3].y - (1.5 + 2.0 * (tangent - 0.5) / 8.0)).abs() < 1e-12,
        "{curve:?}"
    );
}

#[test]
fn a_curve_is_level_where_it_turns() {
    let curve = smooth_curve(&points(&[(0.0, 0.0), (1.0, 4.0), (2.0, 1.0)]), 2);
    assert!(
        (curve[1].y - 2.5).abs() < 1e-12 && (curve[3].y - 2.875).abs() < 1e-12,
        "{curve:?}"
    );
}
