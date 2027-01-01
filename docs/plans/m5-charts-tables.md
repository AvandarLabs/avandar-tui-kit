# `m5-charts-tables` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete `avandar-tui-charts` with the line plot, the table to browse,
the table to print and the recipes, and open it to apps as the umbrella's
`charts` feature.

**Architecture:** The plot and both tables are pure functions to
`Vec<Line<'static>>`, like the parts before them. Only the data table has a
state, and the app owns it: a motion changes the selection, and recording a
size keeps the view around it fitting. The two never touch each other's fields,
so a redraw cannot lose the reader's place.

**Tech Stack:** Rust 1.88, ratatui 0.30 without default features, the `style`
module of `avandar-tui-widgets` with no features.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M5](../specs/roadmap.md#m5-avandar-tui-charts), and of the
charts spec: [columns](../specs/avandar-tui-charts.md#columns),
[rules for every part](../specs/avandar-tui-charts.md#rules-for-every-part),
[line plot](../specs/avandar-tui-charts.md#line-plot),
[data table](../specs/avandar-tui-charts.md#data-table),
[record table](../specs/avandar-tui-charts.md#record-table),
[glyphs](../specs/avandar-tui-charts.md#glyphs),
[recipes](../specs/avandar-tui-charts.md#recipes) and the
[test plan](../specs/avandar-tui-charts.md#test-plan).

---

## Before you start

Run the [toolkit checks](README.md#toolkit-checks). This slice needs
`m5-charts-series`, including its shared row, cell and glyph modules,
and `publish = false`. It owns ATK-42 before `m5-huckleberry-plots`.
Record the actual baseline before adding any tests.

```sh
grep -n "publish = false" crates/avandar-tui-charts/Cargo.toml
cargo test -p avandar-tui-charts
cargo test --locked -p avandar-tui-charts --test parts -- --list
```

Expected: one manifest line and every suite passes. Call the number of
`parts` tests **B** (60 when the series landed). Compare the later minimum counts with
this run. Keep the existing tests, including the average overlays,
the cell drawing checks and both dependency checks.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The private items under [Consumes](#consumes) are where `m5-charts-series` put them | `grep -nE "pub(\(crate\))? (const )?fn\|pub struct" crates/avandar-tui-charts/src/{cells,row,widget}.rs` | Change the `use` lines. Nothing else depends on where they are. |
| `find_unmeasured_glyph` covers U+252C, U+2510, U+253C, U+2524, U+2534 and U+2518 | Task 3 runs the test in `glyph.rs` | Draw U+2500 or U+2502 in its place, in `glyph.rs` and in the test's box, and change the [spec's table](../specs/avandar-tui-charts.md#glyphs) first. |
| The root `README.md` has a crate table with a `ratatui-mouse` row | `grep -n "crates/ratatui-mouse/README.md) . .mouse" README.md` | Put the new row wherever the crates are listed. |
| Every publishable crate is packaged together, with no list of names | `grep -n "publish --workspace" .github/workflows/ci.yml` and no `avandar-tui-widgets` in `release-plz.toml` | Add the crate to each list that names the others. |

## Interfaces

### Consumes

From `avandar_tui_widgets::style`: `theme::{Paint, Palette, Role, Theme}`,
`width::{WidthLimit, cell_width, text_to_portable}`, and

```rust
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;           // fit
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static>;         // fit
pub fn wrap_line(line: &Line<'_>, width: u16) -> Vec<Line<'static>>;          // wrap
```

From this crate, private: `cells::{find_peak, to_u16, to_whole_cells}`,
`row::{RowBuilder, measure_column, to_drawn_symbol, to_drawn_text}`,
`widget::draw_lines` and `ChartWidget::new`. Public: `ChartFit`,
`pad_to_width`, `quantity_to_text`, `text_or_missing`.

### Produces

Every item is public in its module and at the crate root. A function whose body
can run at compile time is written `pub const fn`, which clippy asks for and a
caller cannot tell apart.

```rust
// plot
pub struct PlotPoint { pub x: f64, pub y: f64 }
pub enum PlotPattern { Solid, Dashed, Dotted }
pub struct PlotMarker { pub point: PlotPoint, pub symbol: char }
pub struct PlotTick { pub x: f64, pub label: String }
impl PlotSeries {
    pub fn new(points: Vec<PlotPoint>, pattern: PlotPattern, paint: impl Into<Paint>) -> Self;
    pub fn with_cutoff(self, x: f64) -> Self;
    pub fn with_markers(self, markers: Vec<PlotMarker>) -> Self;
}
impl LinePlot {
    pub fn new(series: Vec<PlotSeries>, x_end: f64) -> Self;
    pub fn with_ticks(self, ticks: Vec<PlotTick>) -> Self;
    pub fn with_end_label(self, series_index: usize, text: impl Into<String>) -> Self;
    pub fn plot_width(&self, width: u16) -> u16;
    pub fn fit(&self, size: Size) -> ChartFit;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}
pub fn axis_maximum_for(largest: f64) -> f64;
pub fn smooth_curve(samples: &[PlotPoint], num_steps: u16) -> Vec<PlotPoint>;

// table: the data table
impl TableColumn {
    pub fn new(heading: impl Into<String>, minimum_width: u16) -> Self;
    pub fn with_group(self, group: impl Into<String>) -> Self;
    pub fn with_subgroup(self, subgroup: impl Into<String>) -> Self;
    pub fn heading(&self) -> &str;
}
impl TableRow {
    pub fn new(label: impl Into<String>, cells: Vec<Option<String>>) -> Self;
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
    pub fn with_selected_paint(self, paint: impl Into<Paint>) -> Self;
    pub fn label(&self) -> &str;
    pub fn cell(&self, column: usize) -> Option<&str>;
}
impl DataTable {
    pub fn new(columns: Vec<TableColumn>, rows: Vec<TableRow>) -> Self;
    pub fn with_label_column(self, heading: impl Into<String>, minimum_width: u16) -> Self;
    pub fn with_notes(self, notes: Vec<Line<'static>>) -> Self;
    pub fn columns(&self) -> &[TableColumn];
    pub fn rows(&self) -> &[TableRow];
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn browse<'a>(&'a self, state: &'a DataTableState) -> BrowsedTable<'a>;
    /// Implements `StatefulWidget<State = DataTableState>`.
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}
impl BrowsedTable<'_> {
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

// table: its state
#[non_exhaustive]
pub enum DataTableMotion {
    PreviousRow, NextRow, FirstRow, LastRow, PageUp, PageDown,
    PreviousColumn, NextColumn, FirstColumn, LastColumn,
    FirstVisibleColumn, LastVisibleColumn,
    Activate,
}
#[non_exhaustive]
#[must_use]
pub enum DataTableOutcome { Ignored, Consumed, Activated { row: usize, column: usize } }
impl DataTableState {                           // Default
    pub fn new() -> Self;
    pub fn apply(&mut self, motion: DataTableMotion) -> DataTableOutcome;
    pub fn record_size(&mut self, table: &DataTable, size: Size);
    pub fn selected_row(&self, table: &DataTable) -> Option<usize>;
    pub fn selected_column(&self, table: &DataTable) -> Option<usize>;
    pub fn visible_columns(&self) -> Range<usize>;
    pub fn scroll_position(&self) -> (usize, usize);
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
}

// table: the split and the record table
pub struct TableChartSplit { pub num_body_rows: u16, pub num_gap_rows: u16, pub num_chart_rows: u16 }
pub fn split_table_and_chart(panel_height: u16, num_fixed_rows: u16, num_body_lines: usize) -> TableChartSplit;
pub enum StackedLabels { Headers, FirstColumn }  // Default: Headers
impl RecordTable {
    pub fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self;
    pub fn with_title(self, title: impl Into<String>) -> Self;
    pub fn with_empty_text(self, text: impl Into<String>) -> Self;
    pub fn with_stacked_labels(self, labels: StackedLabels) -> Self;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}

// recipes: a module of documentation only

// avandar-tui-kit, behind the new feature `charts`
pub use avandar_tui_charts as charts;
```

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `crates/avandar-tui-charts/src/columns/grid.rs` | Change | Average row and integer comparisons |
| `crates/avandar-tui-charts/src/plot/mod.rs` | Create | `LinePlot`, its series, markers, ticks and layout |
| `.../src/plot/scale.rs`, `axis.rs`, `grid.rs`, `smooth.rs` | Create | Values to cells and the numbers beside the axis; the labels under it; strokes; `smooth_curve` |
| `.../src/table/mod.rs` | Create | Re-exports |
| `.../src/table/data.rs`, `header.rs`, `window.rs`, `sheet.rs` | Create | `DataTable` and `BrowsedTable`; heading rows; column widths and the window; one drawn row |
| `.../src/table/state.rs`, `split.rs`, `record.rs` | Create | `DataTableState`; the shared height; `RecordTable` |
| `.../src/recipes.rs`, `.../docs/recipes.md` | Create | The recipes, compiled as doc tests |
| `.../src/glyph.rs`, `.../src/lib.rs`, `.../README.md`, `.../Cargo.toml` | Change | Box glyphs; exports and docs; publishing on |
| `.../tests/parts/*.rs` | Create | One file per part, and `garden.rs` with the table they share |
| `Cargo.toml`, `Cargo.lock` | Change | The crate's workspace row |
| `crates/avandar-tui-kit/Cargo.toml`, `src/lib.rs` | Change | The feature `charts` |
| `crates/avandar-tui-kit/tests/charts.rs` | Create | The feature works from outside |
| `README.md`, `docs/charts.md`, `docs/architecture.md` | Change | The crate table; plots and tables; the umbrella |

## Rules for this slice

- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply. A float becomes a number of cells only through `to_whole_cells`, and
  products get a name of their own before they are added or subtracted:
  clippy would fuse them, and a fused product rounds another way.
- Glyphs are written as escapes and only in `glyph.rs`. The plot is ASCII.
- App text goes into a `Span`, never through `Line::raw` or `Line::from`: those
  drop line breaks.
- `DataTableState::apply` is the only code that writes the selection, and
  `record_size` never does.
- The crate stays unpublished until Task 7, when everything is in it.
- Other slices also change `README.md`, `Cargo.toml`, the umbrella's files
  and `docs/architecture.md`. When bringing in the latest `main`, keep
  each crate's rows. For a lockfile conflict, start from `main`'s
  `Cargo.lock` and run `cargo check -p avandar-tui-kit --features charts`.
  Check the diff for the new chart dependency and unrelated upgrades.

## Tasks

### Task 0: Align the average with an equal bar (ATK-42)

**Files:** Under `crates/avandar-tui-charts/` change `src/columns/grid.rs`,
`tests/parts/main.rs` and create `tests/parts/average.rs`.

- [ ] **Step 1. Verify the boundary rule in the [chart spec](../specs/avandar-tui-charts.md#columns).**
  Keep the floor formula and clamping. The dots and their number share
  the top filled row of an equal bar at an exact boundary. The spec's
  [six visible changes](../specs/avandar-tui-charts.md#what-a-reader-will-notice)
  include the daily summary correction. Preserve the dot contrast and the
  separate event and ruler rules. No piped bytes change for this fix.
- [ ] **Step 2. Register `mod average;` in `tests/parts/main.rs`.**
  Put these tests in `tests/parts/average.rs`. Divisors 1, 10, 100 and
  7 exercise whole values, decimals and sums divided by seven.

```rust
use avandar_tui_charts::ColumnChart;
use avandar_tui_widgets::style::theme::{Palette, Theme};
use ratatui::layout::Size;

fn draw(values: &[f64], average: f64, height: u16) -> Vec<String> {
    let theme = Theme::from_palette(Palette::NoColor);
    ColumnChart::new(values.iter().copied().map(Some))
        .with_average(Some(average))
        .to_lines(Size::new(24, height), &theme)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn average_dots_follow_exact_boundaries() {
    let rows = draw(&[10.0, 8.0, 6.0, 8.0], 8.0, 5);
    assert!(rows[0].trim_start().starts_with("10.0\u{2502}"));
    assert!(!rows[0].contains('\u{b7}'));
    assert_eq!(rows[1].trim_start(), format!("8.0\u{2502}{}", "\u{b7}".repeat(16)));
    let chart = ColumnChart::new([10.0, 8.0, 6.0, 8.0].map(Some)).with_average(Some(8.0));
    crate::support::check_part(
        |size, theme| chart.to_lines(size, theme),
        |theme| chart.to_widget(theme),
    );
    for (peak, mean, height) in [(25, 7, 25), (10, 8, 5), (30, 21, 10), (49, 14, 7)] {
        for divisor in [1, 10, 100, 7] {
            for delta in [-1, 0, 1] {
                check_row(peak, mean * 1000 + delta, height, divisor);
            }
        }
    }
}

fn check_row(peak: i32, scaled: i32, height: u16, divisor: i32) {
    let denominator = peak * 1000;
    let expected = (denominator - scaled) * i32::from(height) / denominator;
    let average = (f64::from(scaled) / 1000.0) / f64::from(divisor);
    let maximum = f64::from(peak) / f64::from(divisor);
    let rows = draw(&[maximum, average], average, height);
    let actual = rows.iter().position(|row| row.contains('\u{b7}'));
    assert_eq!(actual, usize::try_from(expected).ok(), "{peak} {scaled} {height} {divisor}");
}
```

  Put this module beside `find_average_row` in `src/columns/grid.rs`.
  Check both scaled pairs and actual seven-day sums against an unscaled
  maximum. Use whole numbers for the expected row throughout.

```rust
#[cfg(test)]
mod tests {
    use super::find_average_row;

    #[test]
    fn average_rows_match_integer_arithmetic() {
        for height in 1_u16..=30 {
            for peak in 10_u32..=120 {
                for divisor in [1_u32, 10, 100, 7] {
                    for value in 0..=peak {
                        let scale = f64::from(divisor);
                        let expected = (peak - value) * u32::from(height) / peak;
                        let row = find_average_row(f64::from(value) / scale, f64::from(peak) / scale, height);
                        assert_eq!(u32::from(row), expected.min(u32::from(height - 1)));
                    }
                }
                for sum in 0..=7 * peak {
                    let expected = (7 * peak - sum) * u32::from(height) / (7 * peak);
                    let row = find_average_row(f64::from(sum) / 7.0, f64::from(peak), height);
                    assert_eq!(u32::from(row), expected.min(u32::from(height - 1)));
                }
            }
        }
        assert_eq!(find_average_row(-1.0, 10.0, 5), 4);
        assert_eq!(find_average_row(12.0, 10.0, 5), 0);
    }
}
```

- [ ] **Step 3. Run `cargo test -p avandar-tui-charts --test parts average_dots_follow_exact_boundaries`.**
  Confirm the misplaced dots obscure the maximum. Run
  `cargo test -p avandar-tui-charts --lib average_rows_match_integer_arithmetic`
  and require a row mismatch before changing the calculation.
- [ ] **Step 4. Compute the distance from the bottom in `find_average_row`.**
  Bound the correction to floating-point error at the nearest integer.
  Preserve the floor rule everywhere else and use the existing clamp.

```rust
let rows = f64::from(height);
let filled = (average / maximum).clamp(0.0, 1.0) * rows;
let nearest = filled.round();
let tolerance = 4.0 * f64::EPSILON * filled;
let top = if (filled - nearest).abs() <= tolerance {
    nearest
} else {
    filled.ceil()
};
to_whole_cells(rows - top, height.saturating_sub(1))
```

  Check neighboring values outside the rounding error on both sides.
  Do not round all averages or adjust the amount a bar fills.
- [ ] **Step 5. Run `cargo test --locked -p avandar-tui-charts`.**
  Require all tests, including at least B + 1 parts cases, to pass.

```sh
git add crates/avandar-tui-charts
git commit -m "fix(charts): align the average with an equal bar at row boundaries"
```

### Task 1: A curve through samples

**Files:**

- Create: `crates/avandar-tui-charts/src/plot/mod.rs`, `src/plot/smooth.rs`,
  `tests/parts/smooth_curve.rs`
- Change: `src/lib.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-charts/tests/parts/smooth_curve.rs`:

```rust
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
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod format;
```

with:

```rust
mod format;
mod smooth_curve;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts smooth_curve`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::PlotPoint` `` and `smooth_curve`.

- [ ] **Step 3: Write the curve**

The tangents are those of a monotone cubic: zero where the samples turn, and
otherwise small enough that the curve stays between the two samples it runs
between. The final `clamp` only removes the last bit of rounding.

Create `crates/avandar-tui-charts/src/plot/mod.rs`:

```rust
//! Several series on one pair of axes, drawn with ASCII.

mod smooth;

pub use smooth::smooth_curve;

/// A place in a plot, in the app's units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotPoint {
    /// Along the horizontal axis, from 0.
    pub x: f64,
    /// Along the vertical axis, from 0.
    pub y: f64,
}

impl PlotPoint {
    const fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}
```

Create `crates/avandar-tui-charts/src/plot/smooth.rs`:

```rust
//! A smooth curve through samples.

use super::PlotPoint;

/// A curve through every sample that never passes above or below the two
/// samples it runs between, with `num_steps` points per interval.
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
    let mut kept: Vec<PlotPoint> = Vec::new();
    for sample in samples.iter().filter(|sample| sample.is_finite()) {
        if kept.last().is_none_or(|last| sample.x > last.x) {
            kept.push(*sample);
        }
    }
    kept
}

/// The slope at a sample: the weighted harmonic mean of the slopes beside it,
/// which is zero on a plateau and cannot pass a sample.
fn find_tangent(samples: &[PlotPoint], slopes: &[f64], index: usize) -> f64 {
    let after = slopes.get(index).copied();
    let before = index
        .checked_sub(1)
        .and_then(|index| slopes.get(index))
        .copied();
    let (Some(before), Some(after)) = (before, after) else {
        return before.or(after).unwrap_or_default();
    };
    let is_turning = before == 0.0 || after == 0.0 || (before > 0.0) != (after > 0.0);
    if is_turning {
        return 0.0;
    }
    let width_before = samples[index].x - samples[index - 1].x;
    let width_after = samples[index + 1].x - samples[index].x;
    let (twice_before, twice_after) = (2.0 * width_before, 2.0 * width_after);
    let weight_before = twice_after + width_before;
    let weight_after = width_after + twice_before;
    (weight_before + weight_after) / (weight_before / before + weight_after / after)
}

/// The cubic Hermite curve between two samples, kept between them. Products
/// have names of their own because fused ones round another way.
fn interpolate(start: PlotPoint, end: PlotPoint, tangents: [f64; 2], fraction: f64) -> PlotPoint {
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
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
mod glyph;
```

with:

```rust
mod glyph;
pub mod plot;
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
```

with:

```rust
pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
pub use plot::{PlotPoint, smooth_curve};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts --test parts`

Expected: PASS, at least B + 4 tests in `parts`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): smooth a curve without overshooting"
```

### Task 2: The line plot

**Files:**

- Create: `crates/avandar-tui-charts/src/plot/axis.rs`, `src/plot/grid.rs`,
  `src/plot/scale.rs`, `tests/parts/plot.rs`, `tests/parts/plot_width.rs`
- Change: `src/plot/mod.rs`, `src/lib.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

`plot_width.rs` holds the rule that lets an app ask for the width before it
makes labels: the width follows from the largest value and the end label alone.

Create `crates/avandar-tui-charts/tests/parts/plot.rs`:

```rust
use avandar_tui_charts::{
    ChartFit, LinePlot, PlotMarker, PlotPattern, PlotPoint, PlotSeries, PlotTick,
};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::text_to_portable,
};
use ratatui::{
    layout::Size,
    style::{Color, Style},
};

use crate::support::{TRICKY_TEXTS, check_part, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

fn points(points: &[(f64, f64)]) -> Vec<PlotPoint> {
    points.iter().map(|&(x, y)| PlotPoint { x, y }).collect()
}

fn line(at: &[(f64, f64)], pattern: PlotPattern) -> PlotSeries {
    PlotSeries::new(points(at), pattern, Role::Accent)
}

const fn marker(x: f64, y: f64, symbol: char) -> PlotMarker {
    PlotMarker {
        point: PlotPoint { x, y },
        symbol,
    }
}

fn ticks(labels: &[(f64, &str)]) -> Vec<PlotTick> {
    labels
        .iter()
        .map(|&(x, label)| PlotTick {
            x,
            label: label.into(),
        })
        .collect()
}

fn draw(plot: &LinePlot, width: u16, height: u16) -> Vec<String> {
    to_texts(&plot.to_lines(Size::new(width, height), &theme()))
}

/// Pages read over a day: usually, on another day, and today until 14:00.
fn pages_read() -> LinePlot {
    let usual = [
        (0.0, 0.0),
        (6.0, 1.5),
        (12.0, 5.0),
        (18.0, 7.0),
        (24.0, 7.5),
    ];
    let other = [
        (0.0, 0.0),
        (5.0, 0.0),
        (5.0, 4.0),
        (15.0, 4.0),
        (20.0, 9.0),
        (24.0, 9.0),
    ];
    let today = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 2.0),
        (8.0, 2.0),
        (10.0, 6.0),
        (14.0, 6.0),
    ];
    let marks = vec![
        marker(3.0, 2.0, 'o'),
        marker(8.0, 2.0, 'o'),
        marker(10.0, 6.0, 'x'),
    ];
    let series = vec![
        line(&usual, PlotPattern::Dotted),
        line(&other, PlotPattern::Dashed).with_markers(vec![marker(5.0, 4.0, 'o')]),
        line(&today, PlotPattern::Solid)
            .with_cutoff(14.0)
            .with_markers(marks),
    ];
    LinePlot::new(series, 24.0).with_end_label(0, "7.5")
}

#[test]
fn every_series_keeps_its_own_pattern() {
    let plot = pages_read().with_ticks(ticks(&[(0.0, "06:00"), (12.0, "18:00"), (24.0, "06:00")]));
    assert_eq!(
        draw(&plot, 40, 9),
        [
            "   10|                                  ",
            "     |                        -- ---    ",
            "     |            x----- ...//...... 7.5",
            "    5|           /  .....  /            ",
            "     |      o ---/--- --/               ",
            "     |    o-----o                       ",
            "    0|----| |                           ",
            "     +------------------------------",
            "      06:00        18:00       06:00",
        ]
    );
}

#[test]
fn a_line_stops_exactly_at_its_cutoff() {
    let rising = [(0.0, 0.0), (20.0, 20.0)];
    let marks = vec![marker(10.0, 10.0, 'o'), marker(11.0, 11.0, 'x')];
    let cut = line(&rising, PlotPattern::Solid)
        .with_cutoff(10.0)
        .with_markers(marks);
    let plot = LinePlot::new(vec![cut], 20.0);
    // The maximum is 10, where the line was cut, and not 20.
    assert_eq!(
        draw(&plot, 17, 6),
        [
            "   10|     o     ",
            "     |    /      ",
            "    5|  //       ",
            "     | /         ",
            "    0|/          ",
            "     +-----------"
        ]
    );
    let starts_later = line(&rising, PlotPattern::Solid).with_cutoff(-1.0);
    assert_eq!(
        LinePlot::new(vec![starts_later], 20.0).fit(Size::new(80, 24)),
        ChartFit::NoData
    );
    let missing = line(&rising, PlotPattern::Solid).with_cutoff(f64::NAN);
    assert_eq!(missing, line(&rising, PlotPattern::Solid));
}

#[test]
fn strokes_follow_the_direction_of_the_line() {
    let steps = [(0.0, 0.0), (2.0, 0.0), (2.0, 4.0), (6.0, 4.0), (10.0, 0.0)];
    let plot = LinePlot::new(vec![line(&steps, PlotPattern::Solid)], 10.0);
    assert_eq!(
        draw(&plot, 17, 6),
        [
            "    5|           ",
            "     |  ----\\    ",
            "  2.5|  |    \\   ",
            "     |  |     \\\\ ",
            "    0|--|       \\",
            "     +-----------"
        ]
    );
}

#[test]
fn a_missing_point_breaks_the_line_and_a_single_one_shows() {
    let broken = [
        (0.0, 1.0),
        (3.0, 1.0),
        (f64::NAN, 1.0),
        (6.0, 1.0),
        (8.0, f64::INFINITY),
        (10.0, 1.0),
    ];
    let plot = LinePlot::new(vec![line(&broken, PlotPattern::Solid)], 10.0);
    assert_eq!(draw(&plot, 17, 4)[0], "    1|----  -   -");
}

#[test]
fn a_marker_is_never_under_a_line() {
    let flat = [(0.0, 1.0), (10.0, 1.0)];
    let marked = line(&flat, PlotPattern::Dotted)
        .with_markers(vec![marker(5.0, 1.0, 'o'), marker(7.0, 1.0, '\u{6F22}')]);
    let plot = LinePlot::new(vec![marked, line(&flat, PlotPattern::Solid)], 10.0);
    assert_eq!(draw(&plot, 17, 4)[0], "    1|-----o-?---");
}

#[test]
fn the_end_label_stays_readable_where_lines_meet() {
    let flat = [(0.0, 2.0), (10.0, 2.0)];
    let green = Style::new().fg(Color::Green);
    let series = vec![
        PlotSeries::new(points(&flat), PlotPattern::Dotted, green),
        line(&flat, PlotPattern::Solid),
    ];
    let lines = LinePlot::new(series, 10.0)
        .with_end_label(0, "2 usual")
        .to_lines(Size::new(25, 4), &theme());
    assert_eq!(
        to_texts(&lines)[..2],
        ["    2|----------- 2 usual", "    1|                   "]
    );
    assert_eq!(lines[0].spans.last().map(|span| span.style), Some(green));
    let nowhere =
        LinePlot::new(vec![line(&flat, PlotPattern::Solid)], 10.0).with_end_label(9, "2 usual");
    assert_eq!(draw(&nowhere, 25, 4)[0], "    2|-----------        ");
}

fn create_hourly_ticks() -> Vec<PlotTick> {
    (0..=12)
        .map(|hour| PlotTick {
            x: f64::from(hour),
            label: format!("{hour:02}"),
        })
        .collect()
}

#[test]
fn labels_stagger_and_both_ends_stay_on_the_first_row() {
    let plot = LinePlot::new(
        vec![line(&[(0.0, 1.0), (12.0, 1.0)], PlotPattern::Solid)],
        12.0,
    )
    .with_ticks(create_hourly_ticks());
    assert_eq!(
        draw(&plot, 31, 7)[4..],
        [
            "     +-------------------------",
            "      00 02  04  06  08  10  12",
            "       01  03  05  07  09  11  ",
        ]
    );
    assert_eq!(
        draw(&plot, 20, 9)[4..],
        [
            "     +--------------",
            "      00 04 06 09 12",
            "      01  05 07 10  ",
            "       02     08 11 ",
            "        03          ",
        ]
    );
    // Four rows of labels leave two for the lines, which is too few.
    assert_eq!(plot.fit(Size::new(20, 7)), ChartFit::TooSmall);
    assert_eq!(draw(&plot, 20, 7), [""; 7]);
}

#[test]
fn a_label_wider_than_the_plot_is_left_out() {
    let flat = vec![line(&[(0.0, 1.0), (10.0, 1.0)], PlotPattern::Solid)];
    let labels = [
        (0.0, ""),
        (5.0, "in the afternoon"),
        (f64::NAN, "never"),
        (90.0, "end"),
    ];
    let plot = LinePlot::new(flat, 10.0).with_ticks(ticks(&labels));
    assert_eq!(
        draw(&plot, 17, 5)[3..],
        ["     +-----------", "              end"]
    );
}

#[test]
fn a_plot_says_why_it_cannot_draw() {
    let plot = pages_read();
    assert_eq!(plot.fit(Size::new(18, 4)), ChartFit::Fits);
    assert_eq!(plot.fit(Size::new(17, 4)), ChartFit::TooSmall);
    assert_eq!(plot.fit(Size::new(18, 3)), ChartFit::TooSmall);
    assert_eq!(plot.plot_width(18), 8);
    assert_eq!(plot.plot_width(3), 0);
    let empty = [(f64::NAN, 1.0), (1.0, f64::INFINITY)];
    for series in [
        vec![],
        vec![line(&[], PlotPattern::Solid)],
        vec![line(&empty, PlotPattern::Solid)],
    ] {
        assert_eq!(
            LinePlot::new(series, 24.0).fit(Size::new(0, 0)),
            ChartFit::NoData
        );
    }
    let point = LinePlot::new(vec![line(&[(0.5, 0.0)], PlotPattern::Solid)], f64::NAN);
    assert_eq!(
        draw(&point, 14, 4)[..3],
        ["  0.1|        ", "  0.1|        ", "    0|    -   "]
    );
}

#[test]
fn the_plot_keeps_every_promise() {
    let hourly = pages_read().with_ticks(create_hourly_ticks());
    check_part(
        |size, theme| hourly.to_lines(size, theme),
        |theme| hourly.to_widget(theme),
    );
    for text in TRICKY_TEXTS {
        let plot = pages_read()
            .with_end_label(2, text)
            .with_ticks(ticks(&[(12.0, text)]));
        check_part(
            |size, theme| plot.to_lines(size, theme),
            |theme| plot.to_widget(theme),
        );
        let lines = draw(&plot, 40, 9);
        let shown = text_to_portable(text);
        assert!(
            lines[..7].iter().any(|line| line.ends_with(&*shown)),
            "{lines:?}"
        );
        assert!(lines[8].contains(&*shown), "{lines:?}");
    }
}
```

Create `crates/avandar-tui-charts/tests/parts/plot_width.rs`:

```rust
use avandar_tui_charts::{
    ChartFit, LinePlot, PlotPattern, PlotPoint, PlotSeries, PlotTick, axis_maximum_for,
    quantity_to_text,
};
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::layout::Size;

use crate::support::to_texts;

#[test]
fn an_axis_ends_at_a_round_number() {
    let maxima = [
        (0.0, 0.1),
        (-3.0, 0.1),
        (0.1, 0.1),
        (0.11, 0.2),
        (1.0, 1.0),
        (1.01, 2.0),
        (2.0, 2.0),
        (2.01, 5.0),
        (5.0, 5.0),
        (5.01, 10.0),
        (10.0, 10.0),
        (10.1, 20.0),
        (4_999.0, 5_000.0),
        (1e300, 1e300),
        (f64::MAX, 1e300),
        (f64::NAN, 0.1),
        (f64::INFINITY, 0.1),
    ];
    for (largest, maximum) in maxima {
        let drawn = axis_maximum_for(largest);
        assert!((drawn / maximum - 1.0).abs() < 1e-9, "{largest}: {drawn}");
    }
}

/// Largest values just under and at every maximum the width rule names.
fn list_largest_values() -> Vec<f64> {
    let maxima = [
        1.0, 2.0, 5.0, 10.0, 200.0, 500.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0, 50_000.0,
    ];
    let near = maxima
        .into_iter()
        .flat_map(|maximum| [maximum * 0.99, maximum]);
    near.chain([0.0, 0.1, 1e300]).collect()
}

fn create_plot(largest: f64, num_ticks: u8) -> LinePlot {
    let ticks = (0..num_ticks).map(|tick| PlotTick {
        x: f64::from(tick),
        label: format!("{tick:02}"),
    });
    let points = vec![
        PlotPoint { x: 0.0, y: 0.0 },
        PlotPoint {
            x: 24.0,
            y: largest,
        },
    ];
    let series = PlotSeries::new(points, PlotPattern::Solid, Role::Accent);
    LinePlot::new(vec![series], 24.0).with_ticks(ticks.collect())
}

/// Sizes up to 120 by 60.
fn list_sizes(width_step: usize, height_step: usize) -> impl Iterator<Item = Size> {
    let widths = (0..=120).step_by(width_step);
    widths.flat_map(move |width| {
        (0..=60)
            .step_by(height_step)
            .map(move |height| Size::new(width, height))
    })
}

#[test]
fn the_plot_is_as_wide_as_it_says() {
    for largest in list_largest_values() {
        for num_ticks in [0, 2, 5, 25] {
            let plot = create_plot(largest, num_ticks);
            let labelled = plot.clone().with_end_label(0, "7.5 h");
            for size in list_sizes(13, 9) {
                check_plot_width(&plot, 0, size);
                check_plot_width(&labelled, 6, size);
            }
        }
    }
    // Every size at 5,000, whose middle numbers are the widest for their column.
    let widest = create_plot(5_000.0, 5).with_end_label(0, "7.5 h");
    for size in list_sizes(1, 1) {
        check_plot_width(&widest, 6, size);
    }
}

fn check_plot_width(plot: &LinePlot, end_column: usize, size: Size) {
    if plot.fit(size) != ChartFit::Fits {
        return;
    }
    let columns = usize::from(plot.plot_width(size.width));
    let lines = to_texts(&plot.to_lines(size, &Theme::from_palette(Palette::Dark)));
    assert_eq!(lines.len(), usize::from(size.height));
    for line in lines.iter().take_while(|line| !line.contains('+')) {
        assert_eq!(line.len(), usize::from(size.width));
        let axis = line.len() - end_column - columns - 1;
        assert_eq!(&line[axis..=axis], "|", "{size:?}: {line:?}");
    }
}

#[test]
fn a_number_in_the_middle_never_widens_its_column() {
    for largest in list_largest_values() {
        let plot = create_plot(largest, 0);
        let value_column = 99 - usize::from(plot.plot_width(100));
        let maximum = axis_maximum_for(largest);
        for num_rows in 3..=20_000_u16 {
            let last = num_rows - 1;
            let middle = maximum * f64::from(last - num_rows / 2) / f64::from(last);
            assert!(
                quantity_to_text(middle).len() <= value_column,
                "{maximum} over {num_rows}"
            );
        }
    }
}
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod format;
```

with:

```rust
mod format;
mod plot;
mod plot_width;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts plot`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::LinePlot` `` and five more names.

- [ ] **Step 3: Write the plot**

`lay_out` goes in one direction: maximum, width, label rows, grid rows. Nothing
later changes something earlier.

Create `crates/avandar-tui-charts/src/plot/scale.rs`:

```rust
//! From values to the rows and columns of a plot.

use avandar_tui_widgets::style::width::cell_width;

use super::PlotPoint;
use crate::{cells::to_whole_cells, format::quantity_to_text};

/// The smallest and the largest end of an axis.
const SMALLEST_MAXIMUM: f64 = 0.1;
const LARGEST_MAXIMUM: f64 = 1e300;

/// From this maximum on, a number in the middle of the axis can be two
/// characters longer than the maximum's own.
const WIDE_MIDDLE_FROM: f64 = 5_000.0;

/// The next 1, 2, 5 or 10 times a power of ten at or above `largest`, which
/// counts as at least 0.1 and at most 1e300.
#[must_use]
pub fn axis_maximum_for(largest: f64) -> f64 {
    let is_missing = !largest.is_finite();
    let largest = if is_missing {
        SMALLEST_MAXIMUM
    } else {
        largest
    };
    let largest = largest.clamp(SMALLEST_MAXIMUM, LARGEST_MAXIMUM);
    let magnitude = 10.0_f64.powf(largest.log10().floor());
    let factor = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .find(|factor| largest <= magnitude * factor)
        .unwrap_or(10.0);
    magnitude * factor
}

/// The cells of the column that holds the axis' numbers. It follows from the
/// maximum alone, so the plot's width does not depend on its height.
pub fn measure_value_column(maximum: f64) -> usize {
    let minimum = if maximum < WIDE_MIDDLE_FROM { 5 } else { 6 };
    (cell_width(&quantity_to_text(maximum)) + 1).max(minimum)
}

/// The number beside grid row `row`, when it has one: the first, the middle
/// and the last row do.
pub fn find_row_value(maximum: f64, num_rows: u16, row: u16) -> Option<f64> {
    let last = num_rows - 1;
    (row == 0 || row == num_rows / 2 || row == last)
        .then(|| maximum * f64::from(last - row) / f64::from(last))
}

/// What a plot's grid spans.
#[derive(Debug, Clone, Copy)]
pub struct Scale {
    pub x_end: f64,
    pub maximum: f64,
    pub num_columns: u16,
    pub num_rows: u16,
}

impl Scale {
    /// The column that holds `x`.
    pub fn find_column(&self, x: f64) -> u16 {
        let last = self.num_columns.saturating_sub(1);
        let column = (x / self.x_end).clamp(0.0, 1.0) * f64::from(last);
        to_whole_cells(column.round(), last)
    }

    /// The column and the row that hold `point`.
    pub fn find_cell(&self, point: PlotPoint) -> (u16, u16) {
        let last = self.num_rows.saturating_sub(1);
        let row = (1.0 - point.y / self.maximum).clamp(0.0, 1.0) * f64::from(last);
        (self.find_column(point.x), to_whole_cells(row.round(), last))
    }
}
```

Create `crates/avandar-tui-charts/src/plot/axis.rs`:

```rust
//! The labels under a plot, on as many rows as they need.

use avandar_tui_widgets::style::width::{cell_width, text_to_portable};

use super::{PlotTick, scale::Scale};

/// A label and the cells it takes.
struct PlacedLabel {
    start: usize,
    end: usize,
    text: String,
}

/// The tick rows, each as wide as the plot. The first and the last label come
/// first, so both ends of the axis are on the first row.
pub fn build_tick_rows(ticks: &[PlotTick], scale: &Scale) -> Vec<String> {
    let mut order: Vec<_> = ticks.iter().filter(|tick| tick.x.is_finite()).collect();
    if let Some(after_first) = order.get_mut(1..) {
        after_first.rotate_right(usize::from(!after_first.is_empty()));
    }
    let mut rows: Vec<Vec<PlacedLabel>> = Vec::new();
    for tick in order {
        let Some(label) = place_label(tick, scale) else {
            continue;
        };
        match rows.iter_mut().find(|row| has_room(row, &label)) {
            Some(row) => row.push(label),
            None => rows.push(vec![label]),
        }
    }
    rows.into_iter()
        .map(|row| write_row(row, usize::from(scale.num_columns)))
        .collect()
}

/// The label centered on its position and moved inside the plot. `None` when
/// it is empty or wider than the plot.
fn place_label(tick: &PlotTick, scale: &Scale) -> Option<PlacedLabel> {
    let text = text_to_portable(&tick.label).into_owned();
    let width = cell_width(&text);
    let last_start = usize::from(scale.num_columns).checked_sub(width)?;
    let center = usize::from(scale.find_column(tick.x));
    let start = center.saturating_sub(width / 2).min(last_start);
    (width > 0).then_some(PlacedLabel {
        start,
        end: start + width,
        text,
    })
}

/// Whether the label's cells and one on each side are blank.
fn has_room(row: &[PlacedLabel], label: &PlacedLabel) -> bool {
    row.iter()
        .all(|other| other.end < label.start || other.start > label.end)
}

fn write_row(mut row: Vec<PlacedLabel>, width: usize) -> String {
    row.sort_by_key(|label| label.start);
    let mut text = String::new();
    let mut column = 0;
    for label in row {
        text.push_str(&" ".repeat(label.start - column));
        text.push_str(&label.text);
        column = label.end;
    }
    text.push_str(&" ".repeat(width - column));
    text
}
```

Create `crates/avandar-tui-charts/src/plot/grid.rs`:

```rust
//! Drawing lines and markers into the cells of a plot.

use super::{PlotPattern, PlotPoint, PlotSeries, scale::Scale};
use crate::cells::to_whole_cells;

/// What a cell of the plot shows, and which series it belongs to.
#[derive(Debug, Clone, Copy)]
pub struct Stroke {
    pub symbol: char,
    pub series_index: usize,
}

/// The cells of a plot, row by row.
#[derive(Debug)]
pub struct Grid {
    scale: Scale,
    cells: Vec<Option<Stroke>>,
}

impl Grid {
    /// Every line, series by series, and then every marker, so a marker is
    /// never under a line.
    pub fn draw(series: &[PlotSeries], scale: Scale) -> Self {
        let num_cells = usize::from(scale.num_columns) * usize::from(scale.num_rows);
        let mut grid = Self {
            scale,
            cells: vec![None; num_cells],
        };
        for (series_index, one) in series.iter().enumerate() {
            for run in one.find_runs() {
                grid.draw_run(&run, one.pattern, series_index);
            }
        }
        for (series_index, one) in series.iter().enumerate() {
            for marker in one.find_markers() {
                let cell = scale.find_cell(marker.point);
                grid.put(cell, marker.symbol, series_index);
            }
        }
        grid
    }

    /// The cells of one row, from left to right.
    pub fn rows(&self) -> impl Iterator<Item = &[Option<Stroke>]> {
        self.cells
            .chunks(usize::from(self.scale.num_columns).max(1))
    }

    fn draw_run(&mut self, run: &[PlotPoint], pattern: PlotPattern, series_index: usize) {
        if let Some(first) = run.first() {
            self.stroke(self.scale.find_cell(*first), '-', pattern, series_index);
        }
        for pair in run.windows(2) {
            let (start, end) = (self.scale.find_cell(pair[0]), self.scale.find_cell(pair[1]));
            let symbol = choose_stroke(start, end);
            for cell in list_cells(start, end) {
                self.stroke(cell, symbol, pattern, series_index);
            }
        }
    }

    fn stroke(
        &mut self,
        cell: (u16, u16),
        symbol: char,
        pattern: PlotPattern,
        series_index: usize,
    ) {
        let is_left_out = (u32::from(cell.0) + u32::from(cell.1)) % 4 == 3;
        match pattern {
            PlotPattern::Dashed if is_left_out => {}
            PlotPattern::Solid | PlotPattern::Dashed => self.put(cell, symbol, series_index),
            PlotPattern::Dotted => self.put(cell, '.', series_index),
        }
    }

    fn put(&mut self, (column, row): (u16, u16), symbol: char, series_index: usize) {
        let index = usize::from(row) * usize::from(self.scale.num_columns) + usize::from(column);
        if let Some(cell) = self.cells.get_mut(index) {
            *cell = Some(Stroke {
                symbol,
                series_index,
            });
        }
    }
}

/// The stroke that shows the direction from `start` to `end`.
const fn choose_stroke(start: (u16, u16), end: (u16, u16)) -> char {
    if start.1 == end.1 {
        '-'
    } else if start.0 == end.0 {
        '|'
    } else if (start.1 > end.1) == (start.0 < end.0) {
        '/'
    } else {
        '\\'
    }
}

/// The cells from `start` to `end`, both included.
fn list_cells(start: (u16, u16), end: (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    let num_steps = start.0.abs_diff(end.0).max(start.1.abs_diff(end.1)).max(1);
    (0..=num_steps).map(move |step| {
        let fraction = f64::from(step) / f64::from(num_steps);
        let move_along = |from: u16, to: u16| {
            let moved = (f64::from(to) - f64::from(from)) * fraction;
            to_whole_cells((f64::from(from) + moved).round(), from.max(to))
        };
        (move_along(start.0, end.0), move_along(start.1, end.1))
    })
}
```

In `crates/avandar-tui-charts/src/plot/mod.rs`, replace:

```rust
mod smooth;

pub use smooth::smooth_curve;
```

with:

```rust
mod axis;
mod grid;
mod scale;
mod smooth;

use avandar_tui_widgets::style::{
    theme::{Paint, Role, Theme},
    width::{WidthLimit, cell_width, text_to_portable},
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect, Size},
    style::Style,
    text::Line,
    widgets::Widget,
};

pub use scale::axis_maximum_for;
pub use smooth::smooth_curve;

use crate::{
    cells::{find_peak, to_u16},
    fit::ChartFit,
    format::{pad_to_width, quantity_to_text},
    row::{RowBuilder, to_drawn_symbol},
    widget::{ChartWidget, draw_lines},
};
use grid::Grid;
use scale::Scale;

/// Fewer columns or rows than these do not show a curve.
const MINIMUM_COLUMNS: u16 = 8;
const MINIMUM_ROWS: u16 = 3;
```

In `crates/avandar-tui-charts/src/plot/mod.rs`, replace:

```rust

impl PlotPoint {
```

with:

```rust

/// What tells a series apart without color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlotPattern {
    /// `-`, `|`, `/` and `\` by direction.
    Solid,
    /// The solid strokes with every fourth cell left out.
    Dashed,
    /// `.` in every cell.
    Dotted,
}

/// A symbol at an exact point, drawn over every line. ASCII is the
/// convention: `o` where something began, `x` where it ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotMarker {
    /// Where it is.
    pub point: PlotPoint,
    /// One character, one cell wide.
    pub symbol: char,
}

/// One line of a [`LinePlot`].
#[derive(Debug, Clone, PartialEq)]
pub struct PlotSeries {
    points: Vec<PlotPoint>,
    pattern: PlotPattern,
    paint: Paint,
    cutoff: f64,
    markers: Vec<PlotMarker>,
}

/// A label under the plot, centered on `x`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotTick {
    /// Where it is on the horizontal axis.
    pub x: f64,
    /// The text.
    pub label: String,
}

/// Lines over one horizontal and one vertical axis, both from zero.
#[derive(Debug, Clone, PartialEq)]
pub struct LinePlot {
    series: Vec<PlotSeries>,
    x_end: f64,
    ticks: Vec<PlotTick>,
    end_label: Option<EndLabel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EndLabel {
    series_index: usize,
    text: String,
}

/// Where everything of a plot goes, once its size is known.
struct Layout {
    value_column: usize,
    scale: Scale,
    tick_rows: Vec<String>,
}

impl PlotPoint {
```

In `crates/avandar-tui-charts/src/plot/mod.rs`, replace:

```rust
    }
}
```

with:

```rust
    }
}

impl PlotSeries {
    /// Points in order of `x`.
    pub fn new(points: Vec<PlotPoint>, pattern: PlotPattern, paint: impl Into<Paint>) -> Self {
        Self {
            points,
            pattern,
            paint: paint.into(),
            cutoff: f64::INFINITY,
            markers: Vec::new(),
        }
    }

    /// Nothing is drawn past this `x`: the line stops exactly there, between
    /// points if it has to, and later markers are left out.
    #[must_use]
    pub const fn with_cutoff(mut self, x: f64) -> Self {
        self.cutoff = if x.is_finite() { x } else { f64::INFINITY };
        self
    }

    /// Symbols over the lines.
    #[must_use]
    pub fn with_markers(mut self, markers: Vec<PlotMarker>) -> Self {
        self.markers = markers;
        self
    }

    /// The points that are drawn, in runs that a missing point breaks. The last
    /// run ends at the cutoff.
    fn find_runs(&self) -> Vec<Vec<PlotPoint>> {
        let mut runs = Vec::new();
        let mut run: Vec<PlotPoint> = Vec::new();
        for point in &self.points {
            if !point.is_finite() {
                runs.push(std::mem::take(&mut run));
            } else if point.x <= self.cutoff {
                run.push(*point);
            } else {
                let end = run
                    .last()
                    .map(|last| cut_segment(*last, *point, self.cutoff));
                run.extend(end);
                break;
            }
        }
        runs.push(run);
        runs.retain(|run| !run.is_empty());
        runs
    }

    fn find_markers(&self) -> impl Iterator<Item = PlotMarker> {
        self.markers
            .iter()
            .copied()
            .filter(|marker| marker.point.is_finite() && marker.point.x <= self.cutoff)
    }
}

/// The point at `x` on the way from `start` to `end`.
fn cut_segment(start: PlotPoint, end: PlotPoint, x: f64) -> PlotPoint {
    let fraction = (x - start.x) / (end.x - start.x);
    let risen = (end.y - start.y) * fraction;
    PlotPoint {
        x,
        y: start.y + risen,
    }
}

impl LinePlot {
    /// Later series are drawn over earlier ones. The horizontal axis runs
    /// from 0 to `x_end`.
    #[must_use]
    pub const fn new(series: Vec<PlotSeries>, x_end: f64) -> Self {
        Self {
            series,
            x_end: if x_end.is_finite() {
                x_end.max(1.0)
            } else {
                1.0
            },
            ticks: Vec::new(),
            end_label: None,
        }
    }

    /// Labels under the axis, in order of `x`.
    #[must_use]
    pub fn with_ticks(mut self, ticks: Vec<PlotTick>) -> Self {
        self.ticks = ticks;
        self
    }

    /// Text in a column of its own at the right, on the row where the last
    /// drawn point of `series_index` falls, in that series' paint.
    #[must_use]
    pub fn with_end_label(mut self, series_index: usize, text: impl Into<String>) -> Self {
        let text = text_to_portable(&text.into()).into_owned();
        self.end_label = Some(EndLabel { series_index, text });
        self
    }

    /// The columns the lines get out of `width`, whatever the height. Ticks
    /// do not change it, so an app asks before it picks how many to make.
    #[must_use]
    pub fn plot_width(&self, width: u16) -> u16 {
        let value_column = scale::measure_value_column(self.find_maximum());
        to_u16(usize::from(width).saturating_sub(value_column + 1 + self.measure_end_column()))
    }

    /// Whether the plot draws at `size`, and why not.
    #[must_use]
    pub fn fit(&self, size: Size) -> ChartFit {
        self.lay_out(size).err().unwrap_or(ChartFit::Fits)
    }

    /// The grid, the axis and the tick rows. Blank lines when [`Self::fit`] is
    /// not [`ChartFit::Fits`].
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let Ok(layout) = self.lay_out(size) else {
            return vec![Line::default(); usize::from(size.height)];
        };
        let muted = theme.style(Role::Muted);
        let mut lines = self.draw_grid(&layout, theme);
        let margin = " ".repeat(layout.value_column);
        let axis = "-".repeat(usize::from(layout.scale.num_columns));
        let mut push_muted = |text: &str| {
            let mut line = RowBuilder::default();
            line.push(text, muted);
            lines.push(line.into_line());
        };
        push_muted(&format!("{margin}+{axis}"));
        for labels in &layout.tick_rows {
            push_muted(&format!("{margin} {labels}"));
        }
        lines
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    fn find_maximum(&self) -> f64 {
        let runs = self.series.iter().flat_map(PlotSeries::find_runs);
        let largest = find_peak(runs.flatten().map(|point| Some(point.y)));
        axis_maximum_for(largest.unwrap_or_default())
    }

    /// The end label and the space before it.
    fn measure_end_column(&self) -> usize {
        let label = self.end_label.as_ref();
        label.map_or(0, |label| cell_width(&label.text) + 1)
    }

    /// Settles the layout in one direction: the maximum gives the width, the
    /// width and the ticks give the tick rows, and those give the grid's rows.
    fn lay_out(&self, size: Size) -> Result<Layout, ChartFit> {
        if self
            .series
            .iter()
            .all(|series| series.find_runs().is_empty())
        {
            return Err(ChartFit::NoData);
        }
        let maximum = self.find_maximum();
        let mut scale = Scale {
            x_end: self.x_end,
            maximum,
            num_columns: self.plot_width(size.width),
            num_rows: 0,
        };
        if scale.num_columns < MINIMUM_COLUMNS {
            return Err(ChartFit::TooSmall);
        }
        let tick_rows = axis::build_tick_rows(&self.ticks, &scale);
        scale.num_rows = size.height.saturating_sub(to_u16(tick_rows.len() + 1));
        if scale.num_rows < MINIMUM_ROWS {
            return Err(ChartFit::TooSmall);
        }
        Ok(Layout {
            value_column: scale::measure_value_column(maximum),
            scale,
            tick_rows,
        })
    }

    fn draw_grid(&self, layout: &Layout, theme: &Theme) -> Vec<Line<'static>> {
        let grid = Grid::draw(&self.series, layout.scale);
        let muted = theme.style(Role::Muted);
        let screen = WidthLimit::Cells(u16::MAX);
        let label_row = self.find_label_row(&layout.scale);
        (0..layout.scale.num_rows)
            .zip(grid.rows())
            .map(|(row, cells)| {
                let mut line = RowBuilder::default();
                line.push(&layout.write_value(row), muted);
                for cell in cells {
                    let (symbol, style) = cell.map_or((' ', Style::new()), |stroke| {
                        let paint = self.series[stroke.series_index].paint;
                        (
                            to_drawn_symbol(stroke.symbol, screen),
                            paint.to_style(theme),
                        )
                    });
                    line.push(&symbol.to_string(), style);
                }
                self.draw_end_label(&mut line, label_row == Some(row), theme);
                line.into_line()
            })
            .collect()
    }

    /// The row where the last drawn point of the labelled series falls.
    fn find_label_row(&self, scale: &Scale) -> Option<u16> {
        let series = self.series.get(self.end_label.as_ref()?.series_index)?;
        let last = series.find_runs().into_iter().flatten().last()?;
        Some(scale.find_cell(last).1)
    }

    /// The end label on its row, and blanks as wide on every other one.
    fn draw_end_label(&self, line: &mut RowBuilder, is_label_row: bool, theme: &Theme) {
        let Some(label) = &self.end_label else {
            return;
        };
        let series = self.series.get(label.series_index).filter(|_| is_label_row);
        if let Some(series) = series {
            line.push(" ", Style::new());
            line.push(&label.text, series.paint.to_style(theme));
        } else {
            line.push(&" ".repeat(self.measure_end_column()), Style::new());
        }
    }
}

impl Layout {
    /// The value beside a row, aligned right, and the axis.
    fn write_value(&self, row: u16) -> String {
        let value = scale::find_row_value(self.scale.maximum, self.scale.num_rows, row);
        // A number that does not fit is left out, never pushed into the plot.
        let text = value
            .map(quantity_to_text)
            .filter(|text| cell_width(text) <= self.value_column)
            .unwrap_or_default();
        let column = pad_to_width(&text, self.value_column, HorizontalAlignment::Right);
        format!("{column}|")
    }
}

impl Widget for ChartWidget<'_, LinePlot> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self.part.to_lines(area.as_size(), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub use plot::{PlotPoint, smooth_curve};
```

with:

```rust
pub use plot::{
    LinePlot, PlotMarker, PlotPattern, PlotPoint, PlotSeries, PlotTick, axis_maximum_for,
    smooth_curve,
};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts`

Expected: all suites pass, including at least B + 17 in `parts`.
`the_plot_is_as_wide_as_it_says` draws about 20,000 plots and takes a few
seconds.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): plot several series on one pair of axes"
```

### Task 3: The record table

**Files:**

- Create: `crates/avandar-tui-charts/src/table/mod.rs`, `src/table/record.rs`,
  `tests/parts/record_table.rs`
- Change: `src/glyph.rs`, `src/lib.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-charts/tests/parts/record_table.rs`:

```rust
use avandar_tui_charts::{RecordTable, StackedLabels};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::{WidthLimit, text_to_portable},
};

use crate::support::{TRICKY_TEXTS, check_part, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

fn to_owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|&text| text.to_owned()).collect()
}

fn create_table(headers: &[&str], rows: &[&[&str]]) -> RecordTable {
    RecordTable::new(
        to_owned(headers),
        rows.iter().map(|row| to_owned(row)).collect(),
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
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod plot_width;
```

with:

```rust
mod plot_width;
mod record_table;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts record_table`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::RecordTable` `` and `StackedLabels`.

- [ ] **Step 3: Write the table**

In `crates/avandar-tui-charts/src/glyph.rs`, replace:

```rust
pub const VERTICAL_LINE: char = '\u{2502}';
```

with:

```rust
pub const VERTICAL_LINE: char = '\u{2502}';

/// A horizontal line: the top, the bottom and the header rule of a box.
pub const HORIZONTAL_LINE: char = '\u{2500}';

/// The left end, the crossings and the right end of a box's three rules.
pub const BOX_TOP: [char; 3] = ['\u{250C}', '\u{252C}', '\u{2510}'];
pub const BOX_MIDDLE: [char; 3] = ['\u{251C}', '\u{253C}', '\u{2524}'];
pub const BOX_BOTTOM: [char; 3] = ['\u{2514}', '\u{2534}', '\u{2518}'];
```

Create `crates/avandar-tui-charts/src/table/record.rs`:

```rust
//! A box-drawn table for a receipt or a status.

use avandar_tui_widgets::style::{
    theme::{Role, Theme},
    width::{WidthLimit, cell_width},
    wrap::wrap_line,
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect},
    text::Line,
    widgets::Widget,
};

use crate::{
    format::pad_to_width,
    glyph::{BOX_BOTTOM, BOX_MIDDLE, BOX_TOP, HORIZONTAL_LINE, VERTICAL_LINE},
    row::{RowBuilder, measure_column, to_drawn_text},
    widget::{ChartWidget, draw_lines},
};

/// What labels a value in the stacked form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StackedLabels {
    /// `Header: value`, one line per column.
    #[default]
    Headers,
    /// `first cell: second cell`, for a table of names and values.
    FirstColumn,
}

/// A table drawn as a box, or as stacked records when the box does not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordTable {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    title: Option<String>,
    empty_text: Option<String>,
    stacked_labels: StackedLabels,
}

impl RecordTable {
    /// One header per column. Missing cells are blank and extra ones ignored.
    #[must_use]
    pub const fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self {
        Self {
            headers,
            rows,
            title: None,
            empty_text: None,
            stacked_labels: StackedLabels::Headers,
        }
    }

    /// A line above the table, with a blank one below it.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The line shown under a table with no rows. Default: none.
    #[must_use]
    pub fn with_empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    /// What labels a value when the records are stacked.
    #[must_use]
    pub const fn with_stacked_labels(mut self, labels: StackedLabels) -> Self {
        self.stacked_labels = labels;
        self
    }

    /// The box, or the stacked records when any line of it is wider than
    /// `width`. No text is lost in either form.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let drawn = self.to_drawn(width);
        let boxed = drawn.draw_box();
        let rows = match width {
            WidthLimit::Cells(0) => return Vec::new(),
            WidthLimit::Cells(width)
                if boxed
                    .iter()
                    .any(|(text, _)| cell_width(text) > usize::from(width)) =>
            {
                return drawn.draw_stack(width, theme);
            }
            WidthLimit::Cells(_) | WidthLimit::Natural => boxed,
        };
        rows.iter()
            .map(|(text, role)| create_line(text, *role, theme))
            .collect()
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    /// The same table with every text as it is drawn. A control character is a
    /// space, in print too: a line break inside a cell would break the box.
    fn to_drawn(&self, limit: WidthLimit) -> Self {
        let clean = |text: &String| {
            let text = text.replace(char::is_control, " ");
            to_drawn_text(&text, limit).into_owned()
        };
        Self {
            headers: self.headers.iter().map(clean).collect(),
            rows: self
                .rows
                .iter()
                .map(|row| row.iter().map(clean).collect())
                .collect(),
            title: self.title.as_ref().map(clean),
            empty_text: self.empty_text.as_ref().map(clean),
            stacked_labels: self.stacked_labels,
        }
    }

    fn draw_box(&self) -> Vec<(String, Role)> {
        let widths: Vec<usize> = (0..self.headers.len())
            .map(|column| {
                let cells = self.rows.iter().filter_map(|row| row.get(column));
                measure_column(cells.chain([&self.headers[column]]).map(String::as_str), 0)
            })
            .collect();
        let mut lines = Vec::new();
        if let Some(title) = &self.title {
            lines.extend([
                (title.clone(), Role::Heading),
                (String::new(), Role::Heading),
            ]);
        }
        lines.push((build_border(&widths, BOX_TOP), Role::Muted));
        lines.push((build_row(&self.headers, &widths), Role::Accent));
        lines.push((build_border(&widths, BOX_MIDDLE), Role::Muted));
        lines.extend(
            self.rows
                .iter()
                .map(|row| (build_row(row, &widths), Role::Value)),
        );
        lines.push((build_border(&widths, BOX_BOTTOM), Role::Muted));
        lines.extend(
            self.find_empty_text()
                .map(|text| (text.to_owned(), Role::Muted)),
        );
        lines
    }

    fn draw_stack(&self, width: u16, theme: &Theme) -> Vec<Line<'static>> {
        let wrap = |text: &str, role| wrap_line(&create_line(text, role, theme), width);
        let mut lines: Vec<_> = self
            .title
            .iter()
            .flat_map(|title| wrap(title, Role::Heading))
            .collect();
        for row in &self.rows {
            lines.push(Line::default());
            lines.extend(
                self.label_values(row)
                    .iter()
                    .flat_map(|text| wrap(text, Role::Value)),
            );
        }
        lines.extend(
            self.find_empty_text()
                .into_iter()
                .flat_map(|text| wrap(text, Role::Muted)),
        );
        lines
    }

    fn label_values(&self, row: &[String]) -> Vec<String> {
        match (self.stacked_labels, row) {
            (StackedLabels::FirstColumn, [name, value]) => vec![format!("{name}: {value}")],
            (StackedLabels::FirstColumn | StackedLabels::Headers, _) => {
                let labelled = self.headers.iter().zip(row);
                labelled
                    .map(|(header, cell)| format!("{header}: {cell}"))
                    .collect()
            }
        }
    }

    fn find_empty_text(&self) -> Option<&str> {
        self.empty_text.as_deref().filter(|_| self.rows.is_empty())
    }
}

fn create_line(text: &str, role: Role, theme: &Theme) -> Line<'static> {
    let mut row = RowBuilder::default();
    row.push(text, theme.style(role));
    row.into_line()
}

/// `corners` are the left end, the crossing and the right end.
fn build_border(widths: &[usize], corners: [char; 3]) -> String {
    let [left, crossing, right] = corners;
    let line = HORIZONTAL_LINE.to_string();
    let parts: Vec<_> = widths.iter().map(|width| line.repeat(width + 2)).collect();
    format!("{left}{}{right}", parts.join(&crossing.to_string()))
}

fn build_row(cells: &[String], widths: &[usize]) -> String {
    let mut row = VERTICAL_LINE.to_string();
    for (column, width) in widths.iter().enumerate() {
        let cell = cells.get(column).map_or("", String::as_str);
        row.push(' ');
        row.push_str(&pad_to_width(cell, *width, HorizontalAlignment::Left));
        row.push(' ');
        row.push(VERTICAL_LINE);
    }
    row
}

impl Widget for ChartWidget<'_, RecordTable> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self
            .part
            .to_lines(WidthLimit::Cells(area.width), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
```

Create `crates/avandar-tui-charts/src/table/mod.rs`:

```rust
//! A table to browse, a table to print, and the space a table shares with a
//! chart.

mod record;

pub use record::{RecordTable, StackedLabels};
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub mod stripes;
```

with:

```rust
pub mod stripes;
pub mod table;
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
};
pub use widget::ChartWidget;
```

with:

```rust
};
pub use table::{RecordTable, StackedLabels};
pub use widget::ChartWidget;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts`

Expected: all suites pass, including at least B + 25 in `parts`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): print records in a box or stacked"
```

### Task 4: A data table to print

**Files:**

- Create: `crates/avandar-tui-charts/src/table/data.rs`, `src/table/header.rs`,
  `src/table/window.rs`, `src/table/sheet.rs`, `tests/parts/garden.rs`,
  `tests/parts/table.rs`
- Change: `src/glyph.rs`, `src/table/mod.rs`, `src/lib.rs`,
  `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

`garden.rs` holds the invented table that this task and the next one draw.

Create `crates/avandar-tui-charts/tests/parts/garden.rs`:

```rust
//! The invented table that the data table's tests browse.

use avandar_tui_charts::{DataTable, TableColumn, TableRow};
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::text::Line;

pub const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

/// A row whose empty cells are missing values.
pub fn create_row(label: &str, cells: &[&str]) -> TableRow {
    let cells = cells
        .iter()
        .map(|cell| (!cell.is_empty()).then(|| (*cell).to_owned()));
    TableRow::new(label, cells.collect())
}

pub fn create_garden_columns() -> Vec<TableColumn> {
    let planted = || TableColumn::new("Planted", 3).with_group("Trees");
    vec![
        TableColumn::new("Rain", 5).with_group("Weather"),
        TableColumn::new("Sun", 5).with_group("Weather"),
        planted().with_subgroup("Oak"),
        TableColumn::new("Lost", 4)
            .with_group("Trees")
            .with_subgroup("Oak"),
        planted().with_subgroup("Elm"),
        TableColumn::new("Hours", 5),
    ]
}

/// Three days in a garden, with two levels of groups and one note.
pub fn create_garden() -> DataTable {
    let rows = vec![
        create_row("Mon", &["2.5", "7.1", "12", "1", "3", "6.5"]),
        create_row("Tue", &["", "8.4", "9", "0", "", "5"]),
        create_row("Wed*", &["11.25", "0.3", "4"])
            .with_paint(Role::Muted)
            .with_selected_paint(Role::Info),
    ];
    let note = "* still counting, and the rain gauge was moved on Tuesday";
    DataTable::new(create_garden_columns(), rows)
        .with_label_column("Day", 5)
        .with_notes(vec![Line::raw(note)])
}
```

Create `crates/avandar-tui-charts/tests/parts/table.rs`:

```rust
use avandar_tui_charts::{DataTable, TableColumn, TableRow};
use avandar_tui_widgets::style::width::{WidthLimit, cell_width, text_to_portable};

use crate::{
    garden::{create_garden, create_row, theme},
    support::{TRICKY_TEXTS, to_texts},
};

fn print(table: &DataTable, width: WidthLimit) -> Vec<String> {
    to_texts(&table.to_lines(width, &theme()))
}

#[test]
fn a_printed_table_shows_every_column() {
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
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod format;
```

with:

```rust
mod format;
mod garden;
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod support;
```

with:

```rust
mod support;
mod table;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts table`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::DataTable` `` and two more names.

- [ ] **Step 3: Write the table**

`Sheet` draws one row for settled widths, a window and a selection. It knows
nothing of the state, so printing is the same code with no selection.

In `crates/avandar-tui-charts/src/glyph.rs`, replace:

```rust
pub const BOX_BOTTOM: [char; 3] = ['\u{2514}', '\u{2534}', '\u{2518}'];
```

with:

```rust
pub const BOX_BOTTOM: [char; 3] = ['\u{2514}', '\u{2534}', '\u{2518}'];

/// The gap between two groups of a table, three cells wide.
pub const GROUP_EDGE: &str = " \u{2502} ";

/// The gap between two subgroups in a table's headings, two cells wide.
pub const SUBGROUP_EDGE: &str = " \u{2502}";
```

Create `crates/avandar-tui-charts/src/table/header.rs`:

```rust
//! The heading rows of a data table.

use std::ops::Range;

use super::{DataTable, TableColumn};

/// One row of headings, from the widest to the leaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Group,
    Subgroup,
    Leaf,
}

impl Level {
    /// What `column` is called at this level. Empty when it has no name there.
    pub fn text(self, column: &TableColumn) -> &str {
        match self {
            Self::Group => &column.group,
            Self::Subgroup => &column.subgroup,
            Self::Leaf => &column.heading,
        }
    }
}

/// The heading rows `table` draws in `height` rows. A level nobody uses has
/// none. When there is no room for a data row below them, the subgroups give
/// way first, then the groups, then the leaf headings.
pub fn list_levels(table: &DataTable, height: usize) -> Vec<Level> {
    let is_used = |level: &Level| {
        let is_named = |column| !level.text(column).is_empty();
        table.columns.iter().any(is_named)
            || (*level == Level::Leaf && !table.label_heading.is_empty())
    };
    let mut levels = vec![Level::Group, Level::Subgroup, Level::Leaf];
    levels.retain(is_used);
    for level in [Level::Subgroup, Level::Group, Level::Leaf] {
        if levels.len() >= height {
            levels.retain(|kept| *kept != level);
        }
    }
    levels
}

/// The neighbors in `range` that share one heading at `level`. A heading never
/// crosses the edge of a group.
pub fn find_runs(columns: &[TableColumn], range: Range<usize>, level: Level) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for index in range {
        let (column, end) = (&columns[index], index + 1);
        let is_shared = |run: &&mut Range<usize>| {
            let first = &columns[run.start];
            first.group == column.group && level.text(first) == level.text(column)
        };
        match runs.last_mut().filter(is_shared) {
            Some(run) => run.end = end,
            None => runs.push(index..end),
        }
    }
    runs
}
```

Create `crates/avandar-tui-charts/src/table/window.rs`:

```rust
//! How wide each column is, and which of them are on screen.

use std::ops::Range;

use avandar_tui_widgets::style::width::{WidthLimit, cell_width};

use super::{DataTable, TableColumn, header};
use crate::{
    format::text_or_missing,
    row::{measure_column, to_drawn_text},
};

/// Room for the brackets around a selected cell.
const BRACKETS_WIDTH: usize = 2;

/// What lies between a column and the one before it in the table. The column
/// before counts even when it is off screen, so a column looks the same at
/// every place of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    Group,
    Subgroup,
    Plain,
}

impl Boundary {
    /// The boundary before column `index`.
    pub fn find(columns: &[TableColumn], index: usize) -> Self {
        let before = index.checked_sub(1).and_then(|before| columns.get(before));
        match (before, columns.get(index)) {
            (Some(before), Some(column)) if before.group == column.group => {
                if before.subgroup == column.subgroup {
                    Self::Plain
                } else {
                    Self::Subgroup
                }
            }
            _ => Self::Group,
        }
    }

    /// The cells of the gap.
    pub const fn width(self) -> usize {
        match self {
            Self::Group => 3,
            Self::Subgroup | Self::Plain => 2,
        }
    }
}

/// The widths of a table's columns as they are drawn.
#[derive(Debug, Clone)]
pub struct ColumnWidths {
    pub label: usize,
    gaps: Vec<usize>,
    columns: Vec<usize>,
}

impl ColumnWidths {
    /// On a screen a column is as wide as its heading asks. In print it grows
    /// with its texts, since none of them is cut.
    pub fn measure(table: &DataTable, limit: WidthLimit) -> Self {
        let labels = table.rows.iter().map(|row| &row.label);
        let labels: Vec<_> = labels
            .chain([&table.label_heading])
            .map(|label| to_drawn_text(label, limit))
            .collect();
        let columns = table.columns.iter().map(|column| {
            let heading = to_drawn_text(&column.heading, limit);
            measure_column([&*heading], column.minimum_width) + BRACKETS_WIDTH
        });
        let gaps = 0..table.columns.len();
        let mut widths = Self {
            label: measure_column(labels.iter().map(AsRef::as_ref), table.minimum_label_width),
            gaps: gaps
                .map(|index| Boundary::find(&table.columns, index).width())
                .collect(),
            columns: columns.collect(),
        };
        if limit == WidthLimit::Natural {
            widths.grow(table);
        }
        widths
    }

    /// Widens columns for the longest cell, and the last column under a shared
    /// heading for a heading longer than its columns.
    fn grow(&mut self, table: &DataTable) {
        for row in &table.rows {
            for (index, width) in self.columns.iter_mut().enumerate() {
                *width = cell_width(text_or_missing(row.cell(index))).max(*width);
            }
        }
        for level in [header::Level::Subgroup, header::Level::Group] {
            for run in header::find_runs(&table.columns, 0..table.columns.len(), level) {
                let heading = level.text(&table.columns[run.start]);
                let missing = cell_width(heading).saturating_sub(self.span(&run));
                self.columns[run.end - 1] += missing;
            }
        }
    }

    /// The cells of `range` without the gap before its first column.
    pub fn span(&self, range: &Range<usize>) -> usize {
        let columns: usize = self.columns[range.clone()].iter().sum();
        let gaps: usize = self.gaps[range.clone()].iter().skip(1).sum();
        columns + gaps
    }

    /// Whether a row `width` cells wide has room for the columns from `first`
    /// to `last`.
    fn is_fitting(&self, first: usize, last: usize, width: usize) -> bool {
        let end = last + 1;
        self.label + self.gaps[first] + self.span(&(first..end)) <= width
    }

    /// The columns on screen in a window `width` cells wide. It starts where
    /// it did, unless the selected column would be outside.
    pub fn find_window(&self, first: usize, selected: usize, width: usize) -> Range<usize> {
        let num_columns = self.columns.len();
        let Some(selected) = num_columns.checked_sub(1).map(|last| last.min(selected)) else {
            return 0..0;
        };
        let mut start = first.min(selected);
        while start < selected && !self.is_fitting(start, selected, width) {
            start += 1;
        }
        let mut end = selected + 1;
        while end < num_columns && self.is_fitting(start, end, width) {
            end += 1;
        }
        start..end
    }

    /// Narrows the only column of a window that has no room for all of it.
    pub fn narrow(&mut self, window: &Range<usize>, width: usize) {
        if window.len() == 1 {
            let before = self.label + self.gaps[window.start];
            let column = &mut self.columns[window.start];
            *column = width.saturating_sub(before).min(*column);
        }
    }

    pub fn column(&self, index: usize) -> usize {
        self.columns[index]
    }
}
```

Create `crates/avandar-tui-charts/src/table/sheet.rs`:

```rust
//! Drawing the rows of a data table for one width.

use std::ops::Range;

use avandar_tui_widgets::style::{
    fit::{truncate_line, truncate_to_width},
    theme::{Role, Theme},
    width::{WidthLimit, cell_width},
};
use ratatui::{layout::HorizontalAlignment, style::Style, text::Line};

use super::{
    DataTable,
    header::{Level, find_runs},
    window::{Boundary, ColumnWidths},
};
use crate::{
    format::{pad_to_width, text_or_missing},
    glyph::{GROUP_EDGE, SUBGROUP_EDGE},
    row::{RowBuilder, to_drawn_text},
};

/// A table with its widths and window settled. Positions are those of the
/// whole table.
pub struct Sheet<'a> {
    pub table: &'a DataTable,
    pub limit: WidthLimit,
    pub widths: ColumnWidths,
    pub window: Range<usize>,
    pub selected_row: Option<usize>,
    pub selected_column: Option<usize>,
}

impl Sheet<'_> {
    pub fn draw_header(&self, level: Level, theme: &Theme) -> Line<'static> {
        let heading = theme.style(Role::Heading);
        let mut line = RowBuilder::default();
        if level == Level::Leaf {
            line.push(&self.pad_label(&self.table.label_heading), heading);
            for index in self.window.clone() {
                let is_selected = self.selected_column == Some(index);
                let style = if is_selected {
                    theme.style(Role::Prompt)
                } else {
                    heading
                };
                line.push(self.separator(index, true), heading);
                line.push(
                    &self.fit_cell(&self.table.columns[index].heading, index, is_selected),
                    style,
                );
            }
        } else {
            line.push(&" ".repeat(self.widths.label), heading);
            for run in find_runs(&self.table.columns, self.window.clone(), level) {
                line.push(self.separator(run.start, level == Level::Subgroup), heading);
                line.push(&self.center_over(&run, level), heading);
            }
        }
        self.cut(line)
    }

    pub fn draw_row(&self, row_index: usize, theme: &Theme) -> Line<'static> {
        let row = &self.table.rows[row_index];
        let style = row.paint.to_style(theme);
        let mut line = RowBuilder::default();
        line.push(&self.pad_label(&row.label), style);
        for index in self.window.clone() {
            let is_selected_column = self.selected_column == Some(index);
            let is_selected = is_selected_column && self.selected_row == Some(row_index);
            let cell_style: Style = if is_selected_column {
                row.selected_paint.to_style(theme)
            } else {
                style
            };
            line.push(self.separator(index, false), style);
            let text = text_or_missing(row.cell(index));
            line.push(&self.fit_cell(text, index, is_selected), cell_style);
        }
        self.cut(line)
    }

    fn pad_label(&self, label: &str) -> String {
        let label = to_drawn_text(label, self.limit);
        pad_to_width(&label, self.widths.label, HorizontalAlignment::Left)
    }

    /// The gap before a column. Only headings show the edge of a subgroup.
    fn separator(&self, index: usize, is_subgroup_shown: bool) -> &'static str {
        match Boundary::find(&self.table.columns, index) {
            Boundary::Group => GROUP_EDGE,
            Boundary::Subgroup if is_subgroup_shown => SUBGROUP_EDGE,
            Boundary::Subgroup | Boundary::Plain => "  ",
        }
    }

    /// A shared heading over its columns and the gaps between them.
    fn center_over(&self, run: &Range<usize>, level: Level) -> String {
        let width = self.widths.span(run);
        let text = level.text(&self.table.columns[run.start]);
        let text = match self.limit {
            WidthLimit::Natural => text.into(),
            WidthLimit::Cells(_) => truncate_to_width(text, width),
        };
        pad_to_width(&text, width, HorizontalAlignment::Center)
    }

    /// A cell aligned right in its column. One that is too long is cut, and
    /// keeps its closing bracket.
    fn fit_cell(&self, text: &str, index: usize, is_selected: bool) -> String {
        let width = self.widths.column(index);
        let text = to_drawn_text(text, self.limit);
        let text = if is_selected {
            format!("[{text}]").into()
        } else {
            text
        };
        let fitted = match self.limit {
            WidthLimit::Cells(_) if cell_width(&text) > width => {
                let bracket = if is_selected && width > 1 { "]" } else { "" };
                format!(
                    "{}{bracket}",
                    truncate_to_width(&text, width - bracket.len())
                )
                .into()
            }
            WidthLimit::Natural | WidthLimit::Cells(_) => text,
        };
        pad_to_width(&fitted, width, HorizontalAlignment::Right)
    }

    fn cut(&self, line: RowBuilder) -> Line<'static> {
        match self.limit {
            WidthLimit::Natural => line.into_line(),
            WidthLimit::Cells(width) => truncate_line(&line.into_line(), usize::from(width)),
        }
    }
}
```

Create `crates/avandar-tui-charts/src/table/data.rs`:

```rust
//! A table with a fixed first column and a window of columns beside it.

use avandar_tui_widgets::style::{
    theme::{Paint, Role, Theme},
    width::WidthLimit,
};
use ratatui::text::Line;

use super::{header::list_levels, sheet::Sheet, window::ColumnWidths};

/// A column of a [`DataTable`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableColumn {
    pub(super) heading: String,
    pub(super) minimum_width: u16,
    pub(super) group: String,
    pub(super) subgroup: String,
}

impl TableColumn {
    /// The column is as wide as its heading or `minimum_width`, plus two
    /// cells for the brackets of a selection.
    pub fn new(heading: impl Into<String>, minimum_width: u16) -> Self {
        Self {
            heading: heading.into(),
            minimum_width,
            group: String::new(),
            subgroup: String::new(),
        }
    }

    /// Neighbors with the same group share a heading above them.
    #[must_use]
    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }

    /// A second level inside a group.
    #[must_use]
    pub fn with_subgroup(mut self, subgroup: impl Into<String>) -> Self {
        self.subgroup = subgroup.into();
        self
    }

    /// The heading as the app gave it.
    #[must_use]
    pub fn heading(&self) -> &str {
        &self.heading
    }
}

/// A row of a [`DataTable`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub(super) label: String,
    cells: Vec<Option<String>>,
    pub(super) paint: Paint,
    pub(super) selected_paint: Paint,
}

impl TableRow {
    /// `None` is a missing value.
    pub fn new(label: impl Into<String>, cells: Vec<Option<String>>) -> Self {
        Self {
            label: label.into(),
            cells,
            paint: Paint::Role(Role::Value),
            selected_paint: Paint::Role(Role::Accent),
        }
    }

    /// Default `Role::Value`.
    #[must_use]
    pub fn with_paint(mut self, paint: impl Into<Paint>) -> Self {
        self.paint = paint.into();
        self
    }

    /// This row's cell in the selected column. Default `Role::Accent`.
    #[must_use]
    pub fn with_selected_paint(mut self, paint: impl Into<Paint>) -> Self {
        self.selected_paint = paint.into();
        self
    }

    /// The label as the app gave it, whatever was drawn.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// A cell's text as the app gave it. `None` for a missing value and for a
    /// column the row does not have.
    #[must_use]
    pub fn cell(&self, column: usize) -> Option<&str> {
        self.cells.get(column)?.as_deref()
    }
}

/// Rows and columns to browse, or to print whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataTable {
    pub(super) columns: Vec<TableColumn>,
    pub(super) rows: Vec<TableRow>,
    pub(super) label_heading: String,
    pub(super) minimum_label_width: u16,
    pub(super) notes: Vec<Line<'static>>,
}

impl DataTable {
    /// A table whose first column has no heading yet.
    #[must_use]
    pub const fn new(columns: Vec<TableColumn>, rows: Vec<TableRow>) -> Self {
        Self {
            columns,
            rows,
            label_heading: String::new(),
            minimum_label_width: 0,
            notes: Vec::new(),
        }
    }

    /// The heading of the first column, and the least width it takes.
    #[must_use]
    pub fn with_label_column(mut self, heading: impl Into<String>, minimum_width: u16) -> Self {
        self.label_heading = heading.into();
        self.minimum_label_width = minimum_width;
        self
    }

    /// Lines below the rows, wrapped to the width, that scroll with them.
    #[must_use]
    pub fn with_notes(mut self, notes: Vec<Line<'static>>) -> Self {
        self.notes = notes;
        self
    }

    /// The columns beside the first one.
    #[must_use]
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    /// The rows, in the order given.
    #[must_use]
    pub fn rows(&self) -> &[TableRow] {
        &self.rows
    }

    /// The whole table with nothing selected. `Cells` shows the columns that
    /// fit, from the first. Notes are left out.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let mut widths = ColumnWidths::measure(self, width);
        let window = match width {
            WidthLimit::Cells(0) => return Vec::new(),
            WidthLimit::Natural => 0..self.columns.len(),
            WidthLimit::Cells(cells) => widths.find_window(0, 0, usize::from(cells)),
        };
        if let WidthLimit::Cells(cells) = width {
            widths.narrow(&window, usize::from(cells));
        }
        let sheet = Sheet {
            table: self,
            limit: width,
            widths,
            window,
            selected_row: None,
            selected_column: None,
        };
        let header = list_levels(self, usize::MAX).into_iter();
        header
            .map(|level| sheet.draw_header(level, theme))
            .chain((0..self.rows.len()).map(|row| sheet.draw_row(row, theme)))
            .collect()
    }
}
```

In `crates/avandar-tui-charts/src/table/mod.rs`, replace:

```rust
mod record;

```

with:

```rust
mod data;
mod header;
mod record;
mod sheet;
mod window;

pub use data::{DataTable, TableColumn, TableRow};
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub use table::{RecordTable, StackedLabels};
```

with:

```rust
pub use table::{DataTable, RecordTable, StackedLabels, TableColumn, TableRow};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts`

Expected: all suites pass, including at least B + 29 in `parts`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): print a table with grouped headings"
```

### Task 5: Browsing the table

**Files:**

- Create: `crates/avandar-tui-charts/src/table/state.rs`,
  `tests/parts/table_browse.rs`, `tests/parts/table_state.rs`
- Change: `src/table/data.rs`, `src/table/mod.rs`, `src/lib.rs`,
  `tests/parts/garden.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

`table_state.rs` has one test per row of the spec's table of
[what a draw changes](../specs/avandar-tui-charts.md#what-a-draw-changes), and
3,000 random steps that draw other tables between motions.

In `crates/avandar-tui-charts/tests/parts/garden.rs`, replace:

```rust
use avandar_tui_charts::{DataTable, TableColumn, TableRow};
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::text::Line;
```

with:

```rust
use avandar_tui_charts::{DataTable, DataTableState, TableColumn, TableRow};
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::{
    buffer::Buffer,
    layout::{Rect, Size},
    text::Line,
    widgets::{StatefulWidget, Widget},
};

use crate::support::to_texts;
```

In `crates/avandar-tui-charts/tests/parts/garden.rs`, replace:

```rust
        .with_notes(vec![Line::raw(note)])
}
```

with:

```rust
        .with_notes(vec![Line::raw(note)])
}

/// `num_rows` rows and `num_columns` columns, each cell with its position.
pub fn create_grid(num_rows: usize, num_columns: usize) -> DataTable {
    let columns = (0..num_columns).map(|column| {
        TableColumn::new(format!("c{column}"), 6)
            .with_group(format!("g{}", column / 5))
            .with_subgroup(format!("s{}", column / 2))
    });
    let rows = (0..num_rows).map(|row| {
        let cells = (0..num_columns).map(|column| Some(format!("{row}.{column}")));
        TableRow::new(format!("row {row}"), cells.collect())
    });
    DataTable::new(columns.collect(), rows.collect())
}

/// Records the size and draws, as a host that uses the lines alone does.
pub fn browse(
    table: &DataTable,
    state: &mut DataTableState,
    width: u16,
    height: u16,
) -> Vec<String> {
    let size = Size::new(width, height);
    state.record_size(table, size);
    to_texts(&table.browse(state).to_lines(size, &theme()))
}

/// A data table's widget with the state it is drawn with, so the checks for
/// every part take it too.
pub struct WidgetWithState<'a> {
    pub table: &'a DataTable,
    pub state: DataTableState,
    pub theme: Theme,
}

impl Widget for WidgetWithState<'_> {
    fn render(mut self, area: Rect, buffer: &mut Buffer) {
        let widget = self.table.to_widget(&self.theme);
        StatefulWidget::render(widget, area, buffer, &mut self.state);
    }
}
```

Create `crates/avandar-tui-charts/tests/parts/table_browse.rs`:

```rust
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
    support::{TRICKY_TEXTS, check_part},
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
fn a_column_too_wide_for_the_screen_keeps_its_bracket() {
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
    let end = [
        DataTableMotion::LastRow,
        DataTableMotion::LastColumn,
        DataTableMotion::NextRow,
    ];
    check_table(&garden, &create_state(&garden, 30, &end));
    check_table(&DataTable::new(vec![], vec![]), &DataTableState::new());
    let columns = TRICKY_TEXTS.map(|text| TableColumn::new(text, 2).with_group(text));
    let rows = TRICKY_TEXTS.map(|text| create_row(text, &TRICKY_TEXTS));
    let tricky =
        DataTable::new(columns.into(), rows.into()).with_notes(TRICKY_TEXTS.map(Line::raw).into());
    check_table(&tricky, &create_state(&tricky, 30, &end[..2]));
}
```

Create `crates/avandar-tui-charts/tests/parts/table_state.rs`:

```rust
use avandar_tui_charts::{DataTable, DataTableMotion, DataTableOutcome, DataTableState};
use ratatui::{layout::Size, text::Line};

use crate::garden::{browse, create_grid, theme};

const EVERY_MOTION: [DataTableMotion; 13] = [
    DataTableMotion::PreviousRow,
    DataTableMotion::NextRow,
    DataTableMotion::FirstRow,
    DataTableMotion::LastRow,
    DataTableMotion::PageUp,
    DataTableMotion::PageDown,
    DataTableMotion::PreviousColumn,
    DataTableMotion::NextColumn,
    DataTableMotion::FirstColumn,
    DataTableMotion::LastColumn,
    DataTableMotion::FirstVisibleColumn,
    DataTableMotion::LastVisibleColumn,
    DataTableMotion::Activate,
];

/// `num_rows` rows with four lines of notes, and three rows of headings.
fn create_noted_grid(num_rows: usize) -> DataTable {
    create_grid(num_rows, 8).with_notes(vec![Line::raw("a note"); 4])
}

/// The selected cell and the first body line.
fn find_place(state: &DataTableState, table: &DataTable) -> (Option<usize>, Option<usize>, usize) {
    (
        state.selected_row(table),
        state.selected_column(table),
        state.scroll_position().0,
    )
}

fn go(state: &mut DataTableState, motion: DataTableMotion, times: usize) {
    for _ in 0..times {
        assert_eq!(state.apply(motion), DataTableOutcome::Consumed);
    }
}

/// A state recorded for `table` with a page of five rows.
fn create_state(table: &DataTable) -> DataTableState {
    let mut state = DataTableState::new();
    state.record_size(table, Size::new(60, 8));
    assert_eq!(state.page_rows(), 5);
    state
}

#[test]
fn motions_wait_for_the_first_record() {
    let mut state = DataTableState::new();
    for motion in EVERY_MOTION {
        assert_eq!(state.apply(motion), DataTableOutcome::Ignored);
    }
    assert_eq!(state, DataTableState::new());
    for table in [create_grid(0, 3), create_grid(3, 0)] {
        state.record_size(&table, Size::new(60, 8));
        assert_eq!(
            state.apply(DataTableMotion::Activate),
            DataTableOutcome::Ignored
        );
    }
}

#[test]
fn a_motion_stops_at_the_ends() {
    let table = create_grid(3, 4);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::PreviousRow, 2);
    go(&mut state, DataTableMotion::PreviousColumn, 2);
    assert_eq!(
        state.apply(DataTableMotion::Activate),
        DataTableOutcome::Activated { row: 0, column: 0 }
    );
    go(&mut state, DataTableMotion::NextRow, 9);
    go(&mut state, DataTableMotion::NextColumn, 9);
    assert_eq!(
        state.apply(DataTableMotion::Activate),
        DataTableOutcome::Activated { row: 2, column: 3 }
    );
    go(&mut state, DataTableMotion::FirstRow, 1);
    go(&mut state, DataTableMotion::FirstColumn, 1);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 0));
    go(&mut state, DataTableMotion::LastRow, 1);
    go(&mut state, DataTableMotion::LastColumn, 1);
    assert_eq!(find_place(&state, &table), (Some(2), Some(3), 0));
}

#[test]
fn rows_scroll_just_enough_and_notes_can_be_read() {
    let table = create_noted_grid(10);
    let mut state = create_state(&table);
    assert_eq!(state.scroll_position(), (0, 9));
    go(&mut state, DataTableMotion::NextRow, 4);
    assert_eq!(find_place(&state, &table), (Some(4), Some(0), 0));
    go(&mut state, DataTableMotion::NextRow, 1);
    assert_eq!(find_place(&state, &table), (Some(5), Some(0), 1));
    go(&mut state, DataTableMotion::NextRow, 4);
    assert_eq!(find_place(&state, &table), (Some(9), Some(0), 5));
    // On from the last row, one line of the notes at a time.
    go(&mut state, DataTableMotion::NextRow, 3);
    assert_eq!(find_place(&state, &table), (Some(9), Some(0), 8));
    go(&mut state, DataTableMotion::NextRow, 9);
    assert_eq!(find_place(&state, &table), (Some(9), Some(0), 9));
    go(&mut state, DataTableMotion::PreviousRow, 1);
    assert_eq!(find_place(&state, &table), (Some(8), Some(0), 8));
    go(&mut state, DataTableMotion::FirstRow, 1);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 0));
    go(&mut state, DataTableMotion::LastRow, 1);
    assert_eq!(find_place(&state, &table), (Some(9), Some(0), 9));
}

#[test]
fn from_the_notes_the_way_back_scrolls_first() {
    let table = create_grid(3, 2).with_notes(vec![Line::raw("a note"); 9]);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::LastRow, 1);
    assert_eq!(find_place(&state, &table), (Some(2), Some(0), 7));
    go(&mut state, DataTableMotion::PreviousRow, 5);
    assert_eq!(find_place(&state, &table), (Some(2), Some(0), 2));
    go(&mut state, DataTableMotion::PreviousRow, 1);
    assert_eq!(find_place(&state, &table), (Some(1), Some(0), 1));
}

#[test]
fn a_page_and_a_wheel_move_the_view_alone() {
    let table = create_noted_grid(20);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::PageDown, 1);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 5));
    go(&mut state, DataTableMotion::PageDown, 9);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 19));
    go(&mut state, DataTableMotion::PageUp, 1);
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 14));
    assert_eq!(
        (state.scroll_by(-3), state.scroll_position()),
        (-3, (11, 19))
    );
    assert_eq!(
        (state.scroll_by(i32::MAX), state.scroll_position()),
        (8, (19, 19))
    );
    assert_eq!(
        (state.scroll_by(i32::MIN), state.scroll_position()),
        (-19, (0, 19))
    );
    state.scroll_to_end();
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 19));
    state.scroll_to_start();
    assert_eq!(find_place(&state, &table), (Some(0), Some(0), 0));
    // The next row motion goes back to the selection.
    state.scroll_to_end();
    go(&mut state, DataTableMotion::NextRow, 1);
    assert_eq!(find_place(&state, &table), (Some(1), Some(0), 1));
}

#[test]
fn a_new_size_changes_only_what_it_must() {
    let table = create_noted_grid(20);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::NextRow, 12);
    go(&mut state, DataTableMotion::NextColumn, 7);
    assert_eq!(find_place(&state, &table), (Some(12), Some(7), 8));
    let record = |state: &mut DataTableState, width, height| {
        let _ = browse(&table, state, width, height);
        (find_place(state, &table), state.visible_columns())
    };
    assert_eq!(record(&mut state, 60, 8), ((Some(12), Some(7), 8), 3..8));
    assert_eq!(record(&mut state, 60, 8), ((Some(12), Some(7), 8), 3..8));
    // Narrower: the window moves right just enough. Wider: it stays.
    assert_eq!(record(&mut state, 40, 8), ((Some(12), Some(7), 8), 5..8));
    assert_eq!(record(&mut state, 60, 8), ((Some(12), Some(7), 8), 5..8));
    // Lower: just enough to show the row. Higher: it stays.
    assert_eq!(record(&mut state, 60, 5), ((Some(12), Some(7), 11), 5..8));
    assert_eq!(record(&mut state, 60, 12), ((Some(12), Some(7), 11), 5..8));
    // Never past the end of the notes.
    assert_eq!(record(&mut state, 60, 20), ((Some(12), Some(7), 7), 5..8));
}

#[test]
fn a_reader_of_the_notes_stays_there() {
    let table = create_noted_grid(10);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::NextRow, 3);
    state.scroll_to_end();
    for height in [8, 7, 6, 8] {
        let _ = browse(&table, &mut state, 60, height);
        assert_eq!(
            find_place(&state, &table),
            (Some(3), Some(0), 9),
            "{height}"
        );
    }
}

#[test]
fn rows_that_come_back_are_still_selected() {
    let table = create_noted_grid(20);
    let mut state = create_state(&table);
    go(&mut state, DataTableMotion::NextRow, 12);
    go(&mut state, DataTableMotion::NextColumn, 6);
    let _ = browse(&table, &mut state, 60, 8);
    let short = create_grid(3, 4);
    let drawn = browse(&short, &mut state, 60, 8);
    assert_eq!(find_place(&state, &short), (Some(2), Some(3), 0));
    assert!(drawn[5].contains("[2.3]"), "{drawn:?}");
    let _ = browse(&create_grid(0, 0), &mut state, 60, 8);
    let drawn = browse(&table, &mut state, 60, 8);
    assert_eq!(
        (state.selected_row(&table), state.selected_column(&table)),
        (Some(12), Some(6))
    );
    assert!(
        drawn.iter().any(|line| line.contains("[12.6]")),
        "{drawn:?}"
    );
    // A motion settles the selection where it was drawn.
    let _ = browse(&short, &mut state, 60, 8);
    go(&mut state, DataTableMotion::PreviousRow, 1);
    let _ = browse(&table, &mut state, 60, 8);
    assert_eq!(
        (state.selected_row(&table), state.selected_column(&table)),
        (Some(1), Some(3))
    );
}

/// The next number of a fixed sequence, below `limit`.
fn draw_number(seed: &mut u64, limit: usize) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    usize::try_from(*seed >> 33).unwrap_or_default() % limit
}

#[test]
fn a_draw_never_moves_the_selection() {
    let table = create_noted_grid(20);
    let others = [
        create_noted_grid(20),
        create_noted_grid(7),
        create_grid(2, 3),
        create_grid(0, 0),
    ];
    let seed = &mut 7;
    let mut state = create_state(&table);
    for step in 0..3_000 {
        let _ = state.apply(EVERY_MOTION[draw_number(seed, 13)]);
        let selected = (state.selected_row(&table), state.selected_column(&table));
        let other = &others[draw_number(seed, others.len())];
        let width = u16::try_from(draw_number(seed, 90)).unwrap_or_default();
        let height = u16::try_from(draw_number(seed, 16)).unwrap_or_default();
        let size = Size::new(width, height);
        let unrecorded = other.browse(&state).to_lines(size, &theme());
        state.record_size(other, size);
        assert_eq!(
            other.browse(&state).to_lines(size, &theme()),
            unrecorded,
            "step {step}"
        );
        let once = state.clone();
        state.record_size(other, size);
        assert_eq!(state, once, "step {step}");
        assert_eq!(
            (state.selected_row(&table), state.selected_column(&table)),
            selected,
            "step {step}"
        );
    }
}
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod table;
```

with:

```rust
mod table;
mod table_browse;
mod table_state;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts table`

Expected: FAIL to compile, with
``unresolved import `avandar_tui_charts::DataTableState` `` and
`` no method named `browse` found for reference `&DataTable` ``.

- [ ] **Step 3: Write the state, then the browsed table**

The state remembers the row drawn last. A new page height or another drawn row
brings the row into view, and only then: otherwise a redraw would pull a reader
back from the notes.

Create `crates/avandar-tui-charts/src/table/state.rs`:

```rust
//! Where a reader is in a data table.

use std::ops::Range;

use avandar_tui_widgets::style::width::WidthLimit;
use ratatui::layout::Size;

use super::{DataTable, window::ColumnWidths};

/// Where a reader is in a [`DataTable`]: the selected cell, which only
/// [`Self::apply`] moves, and the view around it, which
/// [`Self::record_size`] keeps fitting.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DataTableState {
    selected_row: usize,
    selected_column: usize,
    first_column: usize,
    scroll: usize,
    // What the last record found.
    num_rows: usize,
    num_columns: usize,
    visible: Range<usize>,
    page: u16,
    max_scroll: usize,
    drawn_row: Option<usize>,
}

/// A step a reader takes in a [`DataTable`]. The app binds keys to them.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataTableMotion {
    /// One row up, or one line back to the rows from the notes.
    PreviousRow,
    /// One row down, and from the last row on one line into the notes.
    NextRow,
    /// The first row, scrolled to the start.
    FirstRow,
    /// The last row, scrolled to the end.
    LastRow,
    /// One page back. The selection stays.
    PageUp,
    /// One page on. The selection stays.
    PageDown,
    /// One column to the left.
    PreviousColumn,
    /// One column to the right.
    NextColumn,
    /// The first column of the table.
    FirstColumn,
    /// The last column of the table.
    LastColumn,
    /// The first column on screen, which never moves the window.
    FirstVisibleColumn,
    /// The last column on screen, which never moves the window.
    LastVisibleColumn,
    /// Take the selected cell.
    Activate,
}

/// What a motion did.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataTableOutcome {
    /// The table has no cells, or none was recorded yet.
    Ignored,
    /// The selection or the view may have moved.
    Consumed,
    /// `Activate` on a cell: positions in the rows and columns the app gave.
    Activated {
        /// Its position in [`DataTable::rows`].
        row: usize,
        /// Its position in [`DataTable::columns`].
        column: usize,
    },
}

impl DataTableState {
    /// The first cell, before any draw.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves, starting from the cell drawn as selected, in the table and page
    /// recorded last. `Ignored` before the first record.
    pub fn apply(&mut self, motion: DataTableMotion) -> DataTableOutcome {
        let last_cell = self
            .num_rows
            .checked_sub(1)
            .zip(self.num_columns.checked_sub(1));
        let Some((last_row, last_column)) = last_cell else {
            return DataTableOutcome::Ignored;
        };
        self.selected_row = self.selected_row.min(last_row);
        self.selected_column = self.selected_column.min(last_column);
        let page = usize::from(self.page.max(1));
        match motion {
            DataTableMotion::PreviousRow => self.move_up(),
            DataTableMotion::NextRow => self.move_down(last_row),
            DataTableMotion::FirstRow => (self.selected_row, self.scroll) = (0, 0),
            DataTableMotion::LastRow => {
                (self.selected_row, self.scroll) = (last_row, self.max_scroll);
            }
            DataTableMotion::PageUp => self.scroll = self.scroll.saturating_sub(page),
            DataTableMotion::PageDown => self.scroll = self.scroll.saturating_add(page),
            DataTableMotion::PreviousColumn => {
                self.selected_column = self.selected_column.saturating_sub(1);
            }
            DataTableMotion::NextColumn => {
                self.selected_column = (self.selected_column + 1).min(last_column);
            }
            DataTableMotion::FirstColumn => self.selected_column = 0,
            DataTableMotion::LastColumn => self.selected_column = last_column,
            DataTableMotion::FirstVisibleColumn => self.selected_column = self.visible.start,
            DataTableMotion::LastVisibleColumn => {
                self.selected_column = self.visible.end.saturating_sub(1);
            }
            DataTableMotion::Activate => {
                return DataTableOutcome::Activated {
                    row: self.selected_row,
                    column: self.selected_column,
                };
            }
        }
        self.scroll = self.scroll.min(self.max_scroll);
        self.drawn_row = Some(self.selected_row);
        DataTableOutcome::Consumed
    }

    /// Records what is about to be drawn, for the next motion: the counts of
    /// rows and columns, the page, the visible columns and the scroll limit.
    /// Never changes the selection. The widget calls it. An app that uses the
    /// lines alone calls it with the size it draws them at.
    pub fn record_size(&mut self, table: &DataTable, size: Size) {
        self.num_rows = table.rows.len();
        self.num_columns = table.columns.len();
        let widths = ColumnWidths::measure(table, WidthLimit::Cells(size.width));
        self.visible = widths.find_window(
            self.first_column,
            self.selected_column,
            usize::from(size.width),
        );
        self.first_column = self.visible.start;

        let num_header_rows = table.list_header(size.height).len();
        let page = usize::from(size.height).saturating_sub(num_header_rows);
        let page = u16::try_from(page).unwrap_or(u16::MAX);
        let drawn_row = self.selected_row(table);
        // A reader past the row is reading the notes, and stays there.
        let is_past = self.drawn_row.is_some_and(|row| self.scroll > row);
        let is_changed = self.page != page || self.drawn_row != drawn_row;
        self.page = page;
        self.drawn_row = drawn_row;
        if let Some(row) = drawn_row.filter(|_| is_changed && !is_past) {
            self.reveal(row);
        }
        let num_lines = table.rows.len() + table.wrap_notes(size.width).len();
        self.max_scroll = num_lines.saturating_sub(usize::from(page));
        self.scroll = self.scroll.min(self.max_scroll);
    }

    /// The row `table` draws as selected, or `None` when it has no rows.
    #[must_use]
    pub fn selected_row(&self, table: &DataTable) -> Option<usize> {
        let last = table.rows.len().checked_sub(1)?;
        Some(self.selected_row.min(last))
    }

    /// The column `table` draws as selected, or `None` when it has none.
    #[must_use]
    pub fn selected_column(&self, table: &DataTable) -> Option<usize> {
        let last = table.columns.len().checked_sub(1)?;
        Some(self.selected_column.min(last))
    }

    /// The columns of the last record.
    #[must_use]
    pub fn visible_columns(&self) -> Range<usize> {
        self.visible.clone()
    }

    /// The first body line shown, and the largest it can be.
    #[must_use]
    pub const fn scroll_position(&self) -> (usize, usize) {
        (self.scroll, self.max_scroll)
    }

    /// Scrolls by `rows`, negative toward the start, and returns the rows it
    /// moved. The selection stays.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let before = self.scroll;
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        self.scroll = if rows < 0 {
            before.saturating_sub(distance)
        } else {
            before.saturating_add(distance).min(self.max_scroll)
        };
        let moved = i32::try_from(self.scroll.abs_diff(before)).unwrap_or(i32::MAX);
        moved * rows.signum()
    }

    /// Shows the first body line. The selection stays.
    pub const fn scroll_to_start(&mut self) {
        self.scroll = 0;
    }

    /// Shows the last body line. The selection stays.
    pub const fn scroll_to_end(&mut self) {
        self.scroll = self.max_scroll;
    }

    /// Body lines on one page, from the last record.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.page
    }

    /// Back through the notes first, and then up a row.
    fn move_up(&mut self) {
        if self.scroll > self.selected_row {
            self.scroll -= 1;
        } else {
            self.selected_row = self.selected_row.saturating_sub(1);
            self.reveal(self.selected_row);
        }
    }

    /// Down a row, and from the last one on into the notes.
    fn move_down(&mut self, last_row: usize) {
        if self.selected_row == last_row {
            self.scroll = self.scroll.saturating_add(1);
        } else {
            self.selected_row += 1;
            self.reveal(self.selected_row);
        }
    }

    /// Scrolls just enough to show `row`.
    fn reveal(&mut self, row: usize) {
        let page = usize::from(self.page.max(1));
        self.scroll = self.scroll.clamp((row + 1).saturating_sub(page), row);
    }
}
```

In `crates/avandar-tui-charts/src/table/data.rs`, replace:

```rust
};
use ratatui::text::Line;

use super::{header::list_levels, sheet::Sheet, window::ColumnWidths};
```

with:

```rust
    wrap::wrap_line,
};
use ratatui::{
    buffer::Buffer,
    layout::{Rect, Size},
    text::Line,
    widgets::StatefulWidget,
};

use super::{
    header::{Level, list_levels},
    sheet::Sheet,
    state::DataTableState,
    window::ColumnWidths,
};
use crate::widget::{ChartWidget, draw_lines};
```

In `crates/avandar-tui-charts/src/table/data.rs`, replace:

```rust
            .collect()
    }
}
```

with:

```rust
            .collect()
    }

    /// The table as it is being browsed.
    #[must_use]
    pub const fn browse<'a>(&'a self, state: &'a DataTableState) -> BrowsedTable<'a> {
        BrowsedTable { table: self, state }
    }

    /// A stateful widget that records the size in its state and then draws
    /// [`Self::browse`].
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    /// The heading rows in a panel `height` rows high.
    pub(super) fn list_header(&self, height: u16) -> Vec<Level> {
        list_levels(self, usize::from(height))
    }

    /// The notes as rows no wider than `width`.
    pub(super) fn wrap_notes(&self, width: u16) -> Vec<Line<'static>> {
        self.notes
            .iter()
            .flat_map(|note| wrap_line(note, width))
            .collect()
    }
}

/// A [`DataTable`] at the place its state says.
#[derive(Debug, Clone, Copy)]
pub struct BrowsedTable<'a> {
    table: &'a DataTable,
    state: &'a DataTableState,
}

impl BrowsedTable<'_> {
    /// The headings, and the rows and notes from the scroll offset on. The same
    /// rows whether or not [`DataTableState::record_size`] came first.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let mut state = self.state.clone();
        state.record_size(self.table, size);
        let limit = WidthLimit::Cells(size.width);
        let window = state.visible_columns();
        let mut widths = ColumnWidths::measure(self.table, limit);
        widths.narrow(&window, usize::from(size.width));
        let sheet = Sheet {
            table: self.table,
            limit,
            widths,
            window,
            selected_row: state.selected_row(self.table),
            selected_column: state.selected_column(self.table),
        };
        let header = self.table.list_header(size.height).into_iter();
        let offset = state.scroll_position().0;
        let num_rows = self.table.rows.len();
        let rows = (offset..num_rows).map(|row| sheet.draw_row(row, theme));
        let notes = self.table.wrap_notes(size.width).into_iter();
        let body = rows.chain(notes.skip(offset.saturating_sub(num_rows)));
        header
            .map(|level| sheet.draw_header(level, theme))
            .chain(body)
            .chain(std::iter::repeat_with(Line::default))
            .take(usize::from(size.height))
            .collect()
    }
}

impl StatefulWidget for ChartWidget<'_, DataTable> {
    type State = DataTableState;

    fn render(self, area: Rect, buffer: &mut Buffer, state: &mut Self::State) {
        state.record_size(self.part, area.as_size());
        let lines = self
            .part
            .browse(state)
            .to_lines(area.as_size(), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
```

In `crates/avandar-tui-charts/src/table/mod.rs`, replace:

```rust
mod window;

pub use data::{DataTable, TableColumn, TableRow};
pub use record::{RecordTable, StackedLabels};
```

with:

```rust
mod state;
mod window;

pub use data::{BrowsedTable, DataTable, TableColumn, TableRow};
pub use record::{RecordTable, StackedLabels};
pub use state::{DataTableMotion, DataTableOutcome, DataTableState};
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub use table::{DataTable, RecordTable, StackedLabels, TableColumn, TableRow};
```

with:

```rust
pub use table::{
    BrowsedTable, DataTable, DataTableMotion, DataTableOutcome, DataTableState, RecordTable,
    StackedLabels, TableColumn, TableRow,
};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts`

Expected: all suites pass, including at least B + 47 in `parts`.
Verify the top visible row at a deep offset, the transition to the
first note and a second wrapped note. Count calls to `draw_row` with
a test-only counter for this table. At offset 900 with 20 visible data
rows expect 20 calls, all for indices 900 through 919.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): browse a table wider than the screen"
```

### Task 6: A table and a chart in one panel

**Files:**

- Create: `crates/avandar-tui-charts/src/table/split.rs`,
  `tests/parts/table_split.rs`
- Change: `src/table/mod.rs`, `src/lib.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-charts/tests/parts/table_split.rs`:

```rust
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
fn a_small_panel_still_shows_a_row_and_a_chart() {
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
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod table_browse;
```

with:

```rust
mod table_browse;
mod table_split;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts table_split`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::TableChartSplit` `` and
`split_table_and_chart`.

- [ ] **Step 3: Write the split**

Create `crates/avandar-tui-charts/src/table/split.rs`:

```rust
//! Sharing a panel between a table and the chart below it.

/// From this height on, a blank row between the two costs nothing that matters.
const GAP_FROM_HEIGHT: u16 = 10;

/// How a table and the chart below it share a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableChartSplit {
    /// Rows for the table's body.
    pub num_body_rows: u16,
    /// Blank rows between the two.
    pub num_gap_rows: u16,
    /// Rows for the chart.
    pub num_chart_rows: u16,
}

/// `num_fixed_rows` is everything else in the panel: titles, table headers
/// and hints. `num_body_lines` is what the table would show if it could: its
/// rows, and `wrapped_height` of its notes.
#[must_use]
pub fn split_table_and_chart(
    panel_height: u16,
    num_fixed_rows: u16,
    num_body_lines: usize,
) -> TableChartSplit {
    let num_free = panel_height.saturating_sub(num_fixed_rows);
    let num_gap_rows = u16::from(panel_height >= GAP_FROM_HEIGHT).min(num_free);
    let num_shared = num_free - num_gap_rows;
    let num_kept = (panel_height / 3)
        .clamp(4, 9)
        .min(num_shared.saturating_sub(1));
    let num_body_rows = u16::try_from(num_body_lines)
        .unwrap_or(u16::MAX)
        .min(num_shared - num_kept);
    TableChartSplit {
        num_body_rows,
        num_gap_rows,
        num_chart_rows: num_shared - num_body_rows,
    }
}
```

In `crates/avandar-tui-charts/src/table/mod.rs`, replace:

```rust
mod sheet;
```

with:

```rust
mod sheet;
mod split;
```

In `crates/avandar-tui-charts/src/table/mod.rs`, replace:

```rust
pub use record::{RecordTable, StackedLabels};
```

with:

```rust
pub use record::{RecordTable, StackedLabels};
pub use split::{TableChartSplit, split_table_and_chart};
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
    StackedLabels, TableColumn, TableRow,
```

with:

```rust
    StackedLabels, TableChartSplit, TableColumn, TableRow, split_table_and_chart,
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts --test parts`

Expected: PASS, at least B + 49 tests in `parts`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): share a panel between a table and a chart"
```

### Task 7: The umbrella's feature and the recipes

**Files:**

- Create: `crates/avandar-tui-kit/tests/charts.rs`,
  `crates/avandar-tui-charts/docs/recipes.md`,
  `crates/avandar-tui-charts/src/recipes.rs`
- Change: `Cargo.toml`, `Cargo.lock`, `crates/avandar-tui-kit/Cargo.toml`,
  `crates/avandar-tui-kit/src/lib.rs`, `crates/avandar-tui-charts/Cargo.toml`,
  `crates/avandar-tui-charts/src/lib.rs`

- [ ] **Step 1: Write the failing test**

Create `crates/avandar-tui-kit/tests/charts.rs`:

```rust
//! The umbrella charts feature exposes the standalone charts crate.
#![cfg(feature = "charts")]

use avandar_tui_kit::charts::{build_bar, plot::axis_maximum_for, table::split_table_and_chart};

#[test]
fn umbrella_charts_reexport_is_usable() {
    assert_eq!(build_bar(1.0, 2.0, 4), "\u{2588}\u{2588}");
    assert!((axis_maximum_for(3.0) - 5.0).abs() < 1e-9);
    assert_eq!(split_table_and_chart(24, 4, 3).num_chart_rows, 16);
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p avandar-tui-kit --features charts --test charts`

Expected: FAIL, with
``the package 'avandar-tui-kit' does not contain this feature: charts``.

- [ ] **Step 3: Let the crate be published and add the feature**

In `crates/avandar-tui-charts/Cargo.toml`, delete:

```toml
# Not published until its plots and tables are here too.
publish = false
```

In `Cargo.toml`, after:

```toml
avandar-tui-widgets = { path = "crates/avandar-tui-widgets", version = "0.1.0" }
```

add:

```toml
avandar-tui-charts = { path = "crates/avandar-tui-charts", version = "0.1.0" }
```

In `crates/avandar-tui-kit/Cargo.toml`, after:

```toml
default = []
```

add:

```toml
charts = ["dep:avandar-tui-charts"]
```

In `crates/avandar-tui-kit/Cargo.toml`, after:

```toml
[dependencies]
```

add:

```toml
avandar-tui-charts = { workspace = true, optional = true }
```

In `crates/avandar-tui-kit/src/lib.rs`, before:

```rust
/// Mouse reporting, selection, and pane routing.
```

add:

```rust
/// Charts and tables, as rows to draw or to print.
#[cfg(feature = "charts")]
pub use avandar_tui_charts as charts;

```

- [ ] **Step 4: Run it again**

Run: `cargo test -p avandar-tui-kit --features charts --test charts`

Expected: PASS, 1 test.

- [ ] **Step 5: Write the recipes**

Documentation, so the examples are the tests. They need every part, which is
why they come last. The file is in the crate's own directory because its
package needs it.

Create `crates/avandar-tui-charts/docs/recipes.md`:

````markdown
# Recipes

Things a terminal app often shows that need no part of their own: each is a few
lines around ratatui and this crate, and all of the wording is the app's. Every
example compiles and runs as a test.

| Recipe | Shows |
| --- | --- |
| [Big facts](#big-facts) | One line per fact: a label, a value, a note |
| [Table above a sparkline](#table-above-a-sparkline) | ratatui's own widgets in one panel |
| [Numbered log](#numbered-log) | A scrolled list of lines with numbers |
| [Table with a chart](#table-with-a-chart) | A browsed table above a chart of its selected column |
| [Trend report](#trend-report) | Bars, an average and a sparkline for a file or a pipe |
| [Version modal](#version-modal) | A small centered box over the app |

## Big facts

A few numbers at the top of a page. The label and the value are padded, so the
notes line up, and the value is bold as well as colored.

```rust
use avandar_tui_charts::pad_to_width;
use avandar_tui_widgets::style::{
    fit::truncate_line,
    theme::{Role, Theme},
};
use ratatui::{layout::HorizontalAlignment, style::Stylize, text::{Line, Span}};

fn write_fact(label: &str, value: &str, note: &str, width: u16, theme: &Theme) -> Line<'static> {
    let label = pad_to_width(label, 14, HorizontalAlignment::Left);
    let value = pad_to_width(value, 16, HorizontalAlignment::Left);
    let line = Line::default().spans([
        Span::styled(label, theme.style(Role::Accent)),
        Span::styled(value, theme.style(Role::Value)).bold(),
        Span::styled(note.to_owned(), theme.style(Role::Muted)),
    ]);
    truncate_line(&line, usize::from(width))
}

let theme = Theme::from_background(None, false);
let line = write_fact("Longest walk", "12.4 km", "on a Sunday", 40, &theme);
assert_eq!(line.to_string(), "Longest walk  12.4 km         on a Sund…");
```

## Table above a sparkline

A panel that is only ever a panel needs nothing from this crate: ratatui's
`Table` and `Sparkline` do it. Take `build_sparkline` instead when the same
series is also printed, or stands inside a line of text.

```rust
use ratatui::{
    Frame, Terminal,
    backend::TestBackend,
    layout::{Constraint, Layout, Rect},
    widgets::{Block, Row, Sparkline, Table},
};

fn draw_walks(frame: &mut Frame, area: Rect, walks: &[(&str, u64)]) {
    let areas = Layout::vertical([Constraint::Min(6), Constraint::Length(3)]).split(area);
    let rows = walks.iter().map(|(day, km)| Row::new([(*day).to_owned(), km.to_string()]));
    let widths = [Constraint::Length(12), Constraint::Length(6)];
    let table = Table::new(rows, widths).header(Row::new(["Day", "km"]));
    frame.render_widget(table.block(Block::bordered().title("Walks")), areas[0]);
    let kilometers = walks.iter().map(|(_, km)| *km);
    let sparkline = Sparkline::default().data(kilometers);
    frame.render_widget(sparkline.block(Block::bordered().title("Trend")), areas[1]);
}

let mut terminal = Terminal::new(TestBackend::new(30, 12)).unwrap();
terminal.draw(|frame| draw_walks(frame, frame.area(), &[("Mon", 3), ("Tue", 8)])).unwrap();
let screen = terminal.backend().to_string();
assert!(screen.contains("Tue") && screen.contains('█'), "{screen}");
```

## Numbered log

The lines from the scroll offset on, numbered from 1. The title says where the
reader is, and an empty log says that it is empty.

```rust
use avandar_tui_widgets::style::{
    fit::truncate_line,
    theme::{Role, Theme},
};
use ratatui::{layout::Size, text::{Line, Span}};

/// The title of the panel, and the lines inside it.
fn write_log(entries: &[String], first: usize, size: Size, theme: &Theme) -> (String, Vec<Line<'static>>) {
    if entries.is_empty() {
        let empty = Span::styled("No walks yet.", theme.style(Role::Muted));
        return ("Log".to_owned(), vec![Line::default().spans([empty])]);
    }
    let first = first.min(entries.len() - 1);
    let title = format!("Log: {} of {}", first + 1, entries.len());
    let shown = entries.iter().enumerate().skip(first).take(usize::from(size.height));
    let lines = shown.map(|(index, entry)| {
        let line = Line::default().spans([
            Span::styled(format!("{:>4} ", index + 1), theme.style(Role::Faint)),
            Span::styled(entry.clone(), theme.style(Role::Value)),
        ]);
        truncate_line(&line, usize::from(size.width))
    });
    (title, lines.collect())
}

let theme = Theme::from_background(None, false);
let entries: Vec<String> = (1..=12).map(|km| format!("walked {km} km")).collect();
let (title, lines) = write_log(&entries, 9, Size::new(30, 2), &theme);
assert_eq!(title, "Log: 10 of 12");
assert_eq!(lines[0].to_string(), "  10 walked 10 km");
assert_eq!(write_log(&[], 9, Size::new(30, 2), &theme).1[0].to_string(), "No walks yet.");
```

## Table with a chart

A table to browse, and below it a chart of the column the reader is on. The
table takes the rows it needs, and the chart the rest. The app keeps the
numbers: the table only has their text.

```rust
use avandar_tui_charts::{
    ChartFit, ColumnChart, DataTable, DataTableState, TableColumn, TableRow, number_to_text,
    split_table_and_chart,
};
use avandar_tui_widgets::style::theme::Theme;
use ratatui::{layout::Size, text::Line};

/// One heading row, no notes, and `days` with the kilometers and the hours.
fn draw_walks(
    days: &[(&str, [Option<f64>; 2])],
    state: &mut DataTableState,
    size: Size,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let columns = ["km", "hours"].map(|heading| TableColumn::new(heading, 5));
    let rows = days.iter().map(|(day, values)| {
        let cells = values.map(|value| value.map(|value| number_to_text(Some(value), 1)));
        TableRow::new(*day, cells.into())
    });
    let table = DataTable::new(columns.into(), rows.collect()).with_label_column("Day", 4);

    let split = split_table_and_chart(size.height, 1, days.len());
    let table_size = Size::new(size.width, 1 + split.num_body_rows);
    state.record_size(&table, table_size);
    let mut lines = table.browse(state).to_lines(table_size, theme);

    let column = state.selected_column(&table).unwrap_or_default();
    let chart = ColumnChart::new(days.iter().map(|(_, values)| values[column]));
    let chart_size = Size::new(size.width, split.num_chart_rows);
    lines.extend((0..split.num_gap_rows).map(|_| Line::default()));
    lines.extend(match chart.fit(chart_size) {
        ChartFit::Fits => chart.to_lines(chart_size, theme),
        _ => vec![Line::raw("No chart for this column.")],
    });
    lines
}

let theme = Theme::from_background(None, false);
let days = [("Mon", [Some(3.0), Some(1.0)]), ("Tue", [Some(12.0), None])];
let lines = draw_walks(&days, &mut DataTableState::new(), Size::new(40, 12), &theme);
assert_eq!(lines.len(), 12);
assert_eq!(lines[1].to_string(), "Mon  │   [3.0]      1.0");
```

## Trend report

What a command prints. `WidthLimit::Natural` cuts nothing and leaves the app's
text alone, so the output can be piped. Print the text of the lines, or turn
their styles into escape codes when the output is a terminal.

```rust
use avandar_tui_charts::{BarChart, BarRow, build_sparkline, number_to_text};
use avandar_tui_widgets::style::{
    theme::{Palette, Theme},
    width::WidthLimit,
};

fn write_report(days: &[(&str, Option<f64>)]) -> String {
    let values: Vec<_> = days.iter().map(|(_, km)| *km).collect();
    let bars = days.iter().map(|(day, km)| BarRow::new(*day, *km, number_to_text(*km, 1)));
    let theme = Theme::from_palette(Palette::NoColor);
    let chart = BarChart::new(bars).to_lines(WidthLimit::Natural, &theme);
    let mut rows: Vec<String> = chart
        .iter()
        .map(|line| line.spans.iter().map(|span| span.content.as_ref()).collect())
        .collect();

    let walked: Vec<f64> = values.iter().copied().flatten().collect();
    let num_days = u32::try_from(walked.len()).unwrap_or(u32::MAX);
    let average = (num_days > 0).then(|| walked.iter().sum::<f64>() / f64::from(num_days));
    rows.push(format!("Average: {} km", number_to_text(average, 1)));
    rows.push(format!("Trend:   {}", build_sparkline(&values, WidthLimit::Natural)));
    rows.join("\n")
}

let report = write_report(&[("Mon", Some(3.0)), ("Tue", None), ("Wed", Some(6.0))]);
assert!(report.ends_with("Average: 4.5 km\nTrend:   ▅ █"), "{report}");
assert!(write_report(&[("Mon\nTue", Some(3.0))]).contains("Mon\nTue"));
```

## Version modal

A box of at most 64 by 12, centered and never larger than the terminal. `Clear`
removes what is behind it. The status is a word as well as a color, and the one
button is drawn as selected.

```rust
use avandar_tui_widgets::style::theme::{Role, Theme};
use ratatui::{
    Frame, Terminal,
    backend::TestBackend,
    layout::{HorizontalAlignment, Rect},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
};

struct Versions<'a> {
    installed: &'a str,
    latest: &'a str,
    is_current: bool,
    reason: &'a str,
}

/// The middle of `screen`, at most `width` by `height`.
fn center(screen: Rect, width: u16, height: u16) -> Rect {
    let (width, height) = (width.min(screen.width), height.min(screen.height));
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + (screen.height - height) / 2;
    Rect::new(x, y, width, height)
}

fn draw_versions(frame: &mut Frame, versions: &Versions<'_>, theme: &Theme) {
    let area = center(frame.area(), 64, 12);
    let (status, role) = if versions.is_current {
        ("up to date", Role::Success)
    } else {
        ("update available", Role::Warning)
    };
    let write = |text: String, role| Line::from(Span::styled(text, theme.style(role)));
    let lines = vec![
        Line::default(),
        write(format!("Installed: {}", versions.installed), Role::Value),
        write(format!("Latest:    {}", versions.latest), Role::Value),
        write(status.to_owned(), role),
        write(versions.reason.to_owned(), Role::Muted),
        Line::default(),
        write(" Close ".to_owned(), Role::Selected),
    ];
    let block = Block::bordered().title("Version").border_style(theme.style(Role::Accent));
    frame.render_widget(Clear, area);
    let text = Paragraph::new(lines).alignment(HorizontalAlignment::Center);
    frame.render_widget(text.block(block), area);
}

let versions = Versions { installed: "1.2.0", latest: "1.3.0", is_current: false, reason: "" };
let theme = Theme::from_background(None, false);
for (width, height) in [(80, 24), (20, 5), (1, 1)] {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw_versions(frame, &versions, &theme)).unwrap();
    let screen = terminal.backend().to_string();
    assert!(width < 80 || screen.contains("update available"), "{screen}");
}
```
````

Create `crates/avandar-tui-charts/src/recipes.rs`:

```rust
#![doc = include_str!("../docs/recipes.md")]
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub mod plot;
```

with:

```rust
pub mod plot;
pub mod recipes;
```

- [ ] **Step 6: Run the examples**

Run: `cargo test -p avandar-tui-charts --doc`

Expected: PASS, 7 tests: the six recipes and the README's example.

- [ ] **Step 7: Commit**

Read the diff of `Cargo.lock` first: `avandar-tui-kit` gains the one line
`"avandar-tui-charts",` and nothing else changes.

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-charts crates/avandar-tui-kit
git commit -m "feat(charts): add the charts feature and the recipes"
```

### Task 8: Finish

**Files:**

- Change: `crates/avandar-tui-charts/src/lib.rs`,
  `crates/avandar-tui-charts/README.md`, `README.md`, `docs/charts.md`,
  `docs/architecture.md`
- Delete: `docs/plans/m5-charts-tables.md`

- [ ] **Step 1: Write the docs**

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
//! Text charts for ratatui apps, laid out as rows of ratatui `Line`s.
```

with:

```rust
//! Text charts and tables for ratatui apps, laid out as rows of ratatui `Line`s.
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
//! prompt and in a pipe.
```

with:

```rust
//! prompt and in a pipe. Six more things that need no part are in [`recipes`].
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
//! | [`ColumnChart`] | One vertical bar per period, with an average across them |
```

with:

```rust
//! | [`ColumnChart`] | One vertical bar per period, with an average across them |
//! | [`LinePlot`], [`smooth_curve`] | Several lines over one pair of axes, in ASCII, with markers |
//! | [`DataTable`], [`DataTableState`] | A table wider than the screen, with grouped headings and one selected cell |
//! | [`RecordTable`] | A box-drawn table that becomes stacked records when it does not fit |
//! | [`split_table_and_chart`] | How a table and the chart below it share a panel |
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
//! ratatui's own `Sparkline` and `BarChart`.
```

with:

```rust
//! ratatui's own `Sparkline`, `BarChart`, `Chart` and `Table`.
```

In `crates/avandar-tui-charts/README.md`, replace:

```markdown
Text charts for [ratatui](https://ratatui.rs) apps: labelled bars, sparklines,
timeline stripes, and daily columns with an average across them. Every chart is
laid out as rows of ratatui `Line`s, so the same chart goes to a panel, to an
inline prompt or to a pipe.
```

with:

```markdown
Text charts and tables for [ratatui](https://ratatui.rs) apps: labelled bars,
sparklines, timeline stripes, daily columns with an average across them, line
plots, a table to browse and a table to print. Each is laid out as rows of
ratatui `Line`s, so the same chart goes to a panel, to an inline prompt or to a
pipe.
```

In `crates/avandar-tui-charts/README.md`, replace:

```markdown
| `BarChart` | Vertical and horizontal bars, grouped | Rows to print, an average line, missing periods |
```

with:

```markdown
| `BarChart` | Vertical and horizontal bars, grouped | Rows to print, an average line, missing periods |
| `Chart` | Lines and points in braille or blocks, with a legend | Lines that differ without color, a line that stops now, exact markers, ASCII only |
| `Table` | Rows and columns with a selected row, column or cell | Columns wider than the screen under grouped headings, notes that scroll along, the same table to print |
```

In `crates/avandar-tui-charts/README.md`, replace:

```markdown

## What every part promises
```

with:

````markdown

## Browsing a table

`DataTable` shows a window of its columns, and `DataTableState` remembers where
the reader is. The app binds its own keys to motions:

```rust
use avandar_tui_charts::{
    DataTable, DataTableMotion, DataTableOutcome, DataTableState, TableColumn, TableRow,
};
use avandar_tui_widgets::style::theme::Theme;
use ratatui::layout::Size;

let columns = vec![TableColumn::new("Pages", 5), TableColumn::new("Hours", 5)];
let rows = vec![
    TableRow::new("Mon", vec![Some("6".into()), Some("1.5".into())]),
    TableRow::new("Tue", vec![Some("12".into()), Some("3".into())]),
];
let table = DataTable::new(columns, rows);
let mut state = DataTableState::new();

// In a frame: `frame.render_stateful_widget(table.to_widget(&theme), area, &mut state)`.
let size = Size::new(30, 3);
state.record_size(&table, size);
let _ = state.apply(DataTableMotion::NextRow);
let lines = table.browse(&state).to_lines(size, &Theme::from_background(None, false));
assert_eq!(lines[2].to_string(), "Tue │    [12]        3");

let outcome = state.apply(DataTableMotion::Activate);
assert_eq!(outcome, DataTableOutcome::Activated { row: 1, column: 0 });
```

A redraw never moves the selection, also when rows are gone for a moment. An app
that copies a cell reads it with `TableRow::cell`, which has the text as given.

## More to copy

[`docs/recipes.md`](docs/recipes.md) has six things that need no part of their
own, from a panel of big facts to a table with a chart below it.

## What every part promises
````

In `crates/avandar-tui-charts/README.md`, replace:

```markdown
- Averages and marks have a cue besides color: a dot, a symbol, a number.
```

with:

```markdown
- Averages, marks, lines and selections have a cue besides color: a dot, a
  symbol, a pattern, brackets.
```

In `docs/charts.md`, replace:

```markdown
of a timeline, and daily columns with an average. It is a building block with
no features, and it needs only ratatui and the `style` module of
`avandar-tui-widgets`.
```

with:

```markdown
of a timeline, daily columns with an average, line plots, a table to browse and
a table to print. It is a building block with no features, and it needs only
ratatui and the `style` module of `avandar-tui-widgets`. The umbrella has it as
`charts`.
```

In `docs/charts.md`, replace:

```markdown
  agrees on its width, and what does not fit gives way in a fixed order: first
  bars and strips get shorter, then a column goes, then the row is cut. A narrow
```

with:

```markdown
  agrees on its width. On a bar row the note is cut before the bars shorten.
  Below four available cells the bars disappear, then the row itself is cut.
  A strip shortens before losing a column. A narrow
```

Check this against `BarChart::measure` and `BarRow::to_line`. Only the
label, figure and two spaces reserve cells before the bar width is set.
The final cut includes the note. Keep `Natural` unchanged.

In `docs/charts.md`, replace:

```markdown
| `ColumnChart` | As many as the height it is given | A size |
```

with:

```markdown
| `ColumnChart` | As many as the height it is given | A size |
| `LinePlot` | As many as the height it is given | A size |
| `DataTable` | Headings and one per row; browsed, as many as the height | A width; browsed, a size and a state |
| `RecordTable` | A box, or stacked records when the box is too wide | A width |
```

In `docs/charts.md`, replace:

```markdown

## When a chart cannot draw
```

with:

```markdown

## Plots

`LinePlot` settles its layout in one direction: the largest value gives the end
of the vertical axis, that gives the width of the numbers beside it, that gives
the width of the plot, and the labels under it take their rows before the lines
get theirs. So `plot_width` is exact at every height, and an app can ask it how
many labels to make.

A series stops exactly at its cutoff, between two points if it has to: today's
line ends now. Lines are ASCII, and a pattern tells them apart without color.
`smooth_curve` draws a curve through samples that never passes above or below
the two it runs between, so a sum over time never seems to fall.

## Browsing a table

`DataTableState` keeps two things apart. The selection is what the reader
chose, and only a motion changes it. The view is the first column, the scroll
offset and the page, and `record_size` keeps it fitting, once per draw. When
data loses rows for a moment, the last one is drawn as selected, and the
reader's own row is back as soon as the data is. `selected_row` takes the table
for that reason.

The gap before a column depends on the column before it in the table and not on
screen, so a column looks the same at every place of the window.

Column widths come from headings and minimums on a screen, since a width that
follows the cells would jump while scrolling. In print they follow the cells
too, because nothing is cut there.

## When a chart cannot draw
```

In `docs/charts.md`, replace:

```markdown
terminal: test layers 1 and 2 cover all of it.
```

with:

```markdown
terminal: test layers 1 and 2 cover all of it. Its `docs/recipes.md` shows what
needs no part of its own, and its code is tested with the crate.
```

In `docs/architecture.md`, replace:

```markdown
├── avandar-tui-charts/ text charts, as rows to draw or to print
```

with:

```markdown
├── avandar-tui-charts/ text charts and tables, as rows to draw or to print
```

In `docs/architecture.md`, replace:

```markdown
├── charts.md           text charts: rows, scales, stripes, and what fits where
```

with:

```markdown
├── charts.md           charts and tables: rows, scales, plots, browsing a table
```

In `docs/architecture.md`, replace:

```markdown
The [chart building block](charts.md) lays numbers out as rows of ratatui
`Line`s, and each part's widget draws those rows. It is pure: no terminal, no
clock, no keys, and so no example program.
```

with:

```markdown
The [chart building block](charts.md) lays numbers and tables out as rows of
ratatui `Line`s, and each part's widget draws those rows. It is pure: no
terminal, no clock, no keys, and so no example program. The one state it has is
where a reader is in a table, which the app keeps and moves.

The umbrella has the crate as `charts`.
```

In `README.md`, after:

```markdown
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |
```

add:

```markdown
| [`avandar-tui-charts`](crates/avandar-tui-charts/README.md) | `charts` | Bars, sparklines, stripes, columns, line plots and tables, as rows to draw or to print |
```

- [ ] **Step 2: Run every check**

```sh
cargo fmt --all --check
cargo +1.88.0 clippy --workspace --all-targets --all-features -- -D warnings
cargo +stable clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
cargo publish --workspace --dry-run --allow-dirty
```

Expected: each command exits with 0. Clippy runs twice because CI lints with
Rust 1.88 on Linux and with stable elsewhere. Require all unit tests,
both dependency tests, at least B + 49 in `parts` and 8 doc tests. The last command
packages and builds `avandar-tui-charts` with the others, and uploads nothing.
Fix what they report, then run all of them again.

- [ ] **Step 3: Terminal layers**

None. The crate never writes to a terminal, so layers 1 and 2 cover it, and the
glyph test rests on the measurements `m4-style` recorded.

- [ ] **Step 4: Delete this plan**

```sh
git rm docs/plans/m5-charts-tables.md
```

The spec stays in `docs/specs/` until the last slice that adopts the crate is
done.

- [ ] **Step 5: Commit, push the branch and wait for CI**

```sh
git add README.md docs/charts.md docs/architecture.md crates/avandar-tui-charts
git commit -m "docs(charts): describe the plots and the tables"
git push -u origin HEAD
gh run list --commit "$(git rev-parse HEAD)" --event push --json databaseId,workflowName,headSha
```

Wait for the push run of the CI workflow on this exact head. If the list is
empty, check for the run again. Confirm the workflow name in the CI file.

```sh
run=$(gh run list --workflow ci.yml --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId // empty') || exit 1
test -n "$run" && gh run watch "$run" --exit-status
```

Expected: every job succeeds on macOS, Linux and Windows, and the packaging step
lists `avandar-tui-charts`.

Landing this slice completes the crate: apps that depend on a commit of `main`
can turn on `charts`, and the next release publishes it.
