//! A smooth curve through samples.

use super::PlotPoint;

/// A curve through every sample that never passes above or below the two
/// samples it runs between, with `num_steps` points per interval.
///
/// Samples that are not finite, or whose `x` is not above the one before, are
/// skipped. A `num_steps` of 0 counts as 1.
#[must_use]
pub fn smooth_curve(samples: &[PlotPoint], num_steps: u16) -> Vec<PlotPoint> {
    let samples = keep_rising(samples);
    let slopes: Vec<_> = samples
        .windows(2)
        .map(|pair| (pair[1].y - pair[0].y) / (pair[1].x - pair[0].x))
        .collect();
    let num_steps = num_steps.max(1);
    let mut curve = Vec::new();
    for (index, pair) in samples.windows(2).enumerate() {
        let tangents = [index, index + 1].map(|sample| find_tangent(&samples, &slopes, sample));
        curve.extend((0..num_steps).map(|step| {
            let fraction = f64::from(step) / f64::from(num_steps);
            interpolate(pair[0], pair[1], tangents, fraction)
        }));
    }
    curve.extend(samples.last());
    curve
}

/// The finite samples whose `x` is above the one before.
fn keep_rising(samples: &[PlotPoint]) -> Vec<PlotPoint> {
    let mut kept_samples: Vec<PlotPoint> = Vec::new();
    for sample in samples.iter().filter(|sample| sample.is_finite()) {
        if kept_samples.last().is_none_or(|last| sample.x > last.x) {
            kept_samples.push(*sample);
        }
    }
    kept_samples
}

/// The slope at a sample: the weighted harmonic mean of the slopes beside it,
/// which is zero on a plateau and cannot pass a sample.
fn find_tangent(samples: &[PlotPoint], slopes: &[f64], index: usize) -> f64 {
    let slope_after = slopes.get(index).copied();
    let slope_before = index
        .checked_sub(1)
        .and_then(|index| slopes.get(index))
        .copied();
    let (Some(slope_before), Some(slope_after)) = (slope_before, slope_after) else {
        return slope_before.or(slope_after).unwrap_or_default();
    };
    let is_turning =
        slope_before == 0.0 || slope_after == 0.0 || (slope_before > 0.0) != (slope_after > 0.0);
    if is_turning {
        return 0.0;
    }
    let width_before = samples[index].x - samples[index - 1].x;
    let width_after = samples[index + 1].x - samples[index].x;
    let (twice_before, twice_after) = (2.0 * width_before, 2.0 * width_after);
    let weight_before = twice_after + width_before;
    let weight_after = width_after + twice_before;
    (weight_before + weight_after) / (weight_before / slope_before + weight_after / slope_after)
}

/// The cubic Hermite curve between two samples, kept between them.
fn interpolate(start: PlotPoint, end: PlotPoint, tangents: [f64; 2], fraction: f64) -> PlotPoint {
    // Products have names of their own because fused ones round another way.
    let squared = fraction * fraction;
    let cubed = squared * fraction;
    let width = end.x - start.x;
    let (twice_squared, triple_squared, twice_cubed) = (2.0 * squared, 3.0 * squared, 2.0 * cubed);
    let from_start = (twice_cubed - triple_squared + 1.0) * start.y;
    let from_first_tangent = (cubed - twice_squared + fraction) * width * tangents[0];
    let from_end = (triple_squared - twice_cubed) * end.y;
    let from_last_tangent = (cubed - squared) * width * tangents[1];
    let y = from_start + from_first_tangent + from_end + from_last_tangent;
    let passed = fraction * width;
    PlotPoint {
        x: start.x + passed,
        y: y.clamp(start.y.min(end.y), start.y.max(end.y)),
    }
}
