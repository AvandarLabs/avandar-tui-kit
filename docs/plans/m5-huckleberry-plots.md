# `m5-huckleberry-plots` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** The daily columns under huckleberry-cli's summary table and its
comparison graph are drawn by the toolkit, and the smooth line through the
average comes from it too.

**Architecture:** `src/render/summary/chart.rs` hands a metric's daily values
to `ColumnChart`, and a new `comparison/graph.rs` hands the curves, their
markers and the hours of the period to `LinePlot`. Both files keep every word
around the graph and choose their message from the part's `fit`. The domain
keeps the quarter-hour means, and drawing them smoothly is no longer its
business.

**Tech Stack:** Rust edition 2024, ratatui 0.30, and `avandar-tui-kit` with
features `charts`, `term` and `widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M5](../specs/roadmap.md#m5-avandar-tui-charts),
[columns](../specs/avandar-tui-charts.md#columns),
[line plot](../specs/avandar-tui-charts.md#line-plot),
[smoothing](../specs/avandar-tui-charts.md#smoothing) and
[the adoption](../specs/avandar-tui-charts.md#m5-huckleberry-plots).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m5-huckleberry-text-charts`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:Cargo.toml \| grep '^avandar-tui-kit'` | One line with `features = ["charts", "term", "widgets"]` |
| The app passes at its base | `git switch -c feat/toolkit-plots origin/feat/toolkit && cargo test --locked` | 1,475 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

Keep the toolkit commit pinned by `m5-huckleberry-text-charts`. Before
starting, verify that this **exact** revision contains the ATK-42 fix from
`m5-charts-tables`. From the app checkout run

```sh
export TOOLKIT="$(mktemp -d)/avandar-tui-kit"
pin="$(sed -n 's/^avandar-tui-kit = .*rev = "\([0-9a-f]\{40\}\)".*/\1/p' Cargo.toml)"
test -n "$pin" &&
  git clone --quiet --no-checkout https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" &&
  git -C "$TOOLKIT" checkout --detach "$pin" &&
  git -C "$TOOLKIT" grep -n 'fn average_dots_follow_exact_boundaries' -- crates/avandar-tui-charts/tests &&
  (cd "$TOOLKIT" && unset RUSTUP_TOOLCHAIN CARGO_TARGET_DIR &&
    cargo test --locked -p avandar-tui-charts --test parts average_dots_follow_exact_boundaries &&
    cargo test --locked -p avandar-tui-charts --test parts a_marker_above_the_line_raises_the_axis &&
    cargo test --locked -p avandar-tui-charts --test parts a_dashed_point_that_stands_alone_is_drawn_at_every_size)
```

Require one pass per filter. A missing test, zero matches or a failure
blocks this slice until the earlier slices deliver and pin the fix.
Keep the existing 5,000 axis case separate. ATK-56 and ATK-63 follow
this adoption. They do not authorize any additional output differences
here or a pin change in `m5-huckleberry-data-table`.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `charts` has the items under [Consumes](#consumes) at its root | `cargo doc -p avandar-tui-charts --no-deps`, then its index page | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `Theme` has `shared()` and `paint_line()`, and turns a `Tone` into a style with `style()` | `grep -n "pub.* fn " src/theme.rs` | Use the names that are there. |
| Nothing but the daily columns draws in `Tone::AverageOverBar` | `grep -rn AverageOverBar src tests` | Keep the role, and leave the theme out of Task 1. |
| `tests/support/piped_output.py` exists | `ls tests/support` | It belongs to `m4-huckleberry-width`: finish that first. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::charts
#[non_exhaustive]
pub enum ChartFit { Fits, NoData, TooSmall }
pub fn quantity_to_text(value: f64) -> String;

pub struct ColumnLabel { pub full: String, pub short: String }
#[non_exhaustive]
pub struct ColumnChartSettings { pub num_scale_decimals: usize, pub minimum_scale_width: u16, pub bar_paint: Paint, pub average_paint: Paint, pub scale_paint: Paint }
impl ColumnChart {
    pub fn new(values: impl IntoIterator<Item = Option<f64>>) -> Self;
    pub fn with_labels(self, labels: impl IntoIterator<Item = ColumnLabel>) -> Self;
    pub fn with_average(self, average: Option<f64>) -> Self;
    pub fn with_settings(self, settings: ColumnChartSettings) -> Self;
    pub fn fit(&self, size: Size) -> ChartFit;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

pub struct PlotPoint { pub x: f64, pub y: f64 }
pub enum PlotPattern { Solid, Dashed, Dotted }
pub struct PlotMarker { pub point: PlotPoint, pub symbol: char }
pub struct PlotTick { pub x: f64, pub label: String }
impl PlotSeries {
    pub fn new(points: Vec<PlotPoint>, pattern: PlotPattern, paint: impl Into<Paint>) -> Self;
    pub const fn with_cutoff(self, x: f64) -> Self;
    pub fn with_markers(self, markers: Vec<PlotMarker>) -> Self;
}
impl LinePlot {
    pub fn new(series: Vec<PlotSeries>, x_end: f64) -> Self;
    pub fn with_ticks(self, ticks: Vec<PlotTick>) -> Self;
    pub fn with_end_label(self, series: usize, text: impl Into<String>) -> Self;
    pub fn plot_width(&self, width: u16) -> u16;
    pub fn fit(&self, size: Size) -> ChartFit;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}
pub fn smooth_curve(samples: &[PlotPoint], steps: u16) -> Vec<PlotPoint>;
```

### Produces

```rust
// src/render/summary/comparison/graph.rs
pub(super) fn create_plot(comparison: &Comparison, scale: f64, start_hour: f64, width: u16, theme: Theme) -> LinePlot;
```

`render::summary::chart::{lines, values, average}`,
`render::summary::comparison::lines` and `domain::cumulative::build` keep their
signatures. `Comparison::average` holds the means every quarter of an hour, 97
of them in a day, and no longer the points between them. Gone:
`Tone::AverageOverBar`, `comparison/plot.rs` and `comparison/axis.rs`.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/render/summary/chart.rs` | change | Which values, which days, the title, the legend and the messages |
| `src/theme.rs` | change | One role less |
| `src/render/summary/comparison/graph.rs` | create | How each curve looks, its markers, and the hours of the period |
| `src/render/summary/comparison.rs`, `src/render/summary/comparison/tests.rs` | change | The modal around the graph |
| `src/render/summary/comparison/plot.rs`, `src/render/summary/comparison/axis.rs` | delete | |
| `src/domain/cumulative.rs`, `src/domain/cumulative/interpolation.rs`, `src/domain/cumulative/tests.rs` | change | The means, without the curve |
| `docs/architecture.md`, `docs/dashboards.md`, `docs/decisions.md` | change | What the toolkit draws and what stays here |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Daily vertical bars with an average line | `ColumnChart`. Four tests about the geometry of a bar and of the dots have their cases in the crate and go away here. |
| Line plot with a staggered time axis | `LinePlot`, `smooth_curve` and `quantity_to_text`. Which events a metric has, and when a period starts, stay in `src/domain/cumulative.rs`. |

## Rules for this slice

- **The metric catalog in `src/render/summary/columns.rs` stays**, and so does
  every word in and around both graphs.
- On the daily summary screen the average dots and their scale number move
  down one row only where rounding put them above an equal bar (ATK-42).
  This leaves piped output unchanged.
- On a comparison graph that goes up to 5,000 the axis stays in one column.
  That alignment is the only change in what `h summary --curve` prints
  into a pipe.
- Only the average is smoothed. A day's own curve has a step or a corner where
  something happened, and keeps it.
- The table above the columns is not touched: that is the next slice.

---

### Task 1: The daily columns

The part lays the average over a bar by itself, so the role that existed for a
dot on a bar goes away.

**Files:**

- Change: `src/render/summary/chart.rs`, `src/theme.rs`

- [ ] **Step 0. Show the daily boundary error before adoption.**

In `src/render/summary/chart.rs`, put this helper in `mod tests` and call
`assert_daily_boundary();` just before `let calendar = Calendar::utc();` in
`unavailable_days_never_pull_older_values_into_the_seven_day_average`.
Keep both the call and the window checks after the change. Today's count
comes first in storage and last in the drawing. It is outside the mean.

```rust
    /// Four newest-first days with a mean on a row boundary.
    fn assert_daily_boundary() {
        use crate::domain::{
            Calendar,
            fixtures::{AFTERNOON, dataset},
            summaries,
            today::DayRule,
        };
        let calendar = Calendar::utc();
        let mut days = summaries::build(&dataset(), &calendar, DayRule::default(), AFTERNOON, 4);
        for (day, count) in days.iter_mut().zip([8, 6, 8, 10]) {
            day.has_data = true;
            day.partial = false;
            day.feed_count = count;
        }
        let column = &super::super::columns::COLUMNS[0];
        assert_eq!(
            values(&days, column, Units::Ml),
            [Some(10.0), Some(8.0), Some(6.0), Some(8.0)]
        );
        assert_eq!(average(&days, column, Units::Ml), Some((8.0, 3)));
        let theme = Theme::from_background(None, true);
        let screen = lines(&days, column, Units::Ml, (24, 8), theme);
        assert!(screen[1].trim_start().starts_with("10.0│"));
        assert!(!screen[1].contains('·'));
        assert_eq!(screen[2].trim_start(), format!("8.0│{}", "·".repeat(16)));
    }
```

Run `cargo test --lib unavailable_days_never_pull_older_values_into_the_seven_day_average`.
Expect the first plot row below the title to show 8.0 in place of 10.0.
After adoption require the same test to pass with 8.0 and all sixteen dots
on the second plot row. Keep the pipe comparison in the final checks.

- [ ] **Step 1: Write the failing tests**

They ask for the chart a theme and some values make, in every palette. The last
one is new: without any color the bars and the average still show.

In `src/render/summary/chart.rs`, replace:

```rust
    use super::*;

    fn styled_cells(line: &str) -> Vec<(char, ratatui::style::Style)> {
        crate::tui::draw::painted(line)
            .spans
            .iter()
            .flat_map(|span| span.content.chars().map(|symbol| (symbol, span.style)))
```

with:

```rust
    use ratatui::style::{Color, Style};

    use super::*;

    /// Every cell of the plot beside its scale, which is eight cells wide.
    fn cells(
        values: &[Option<f64>],
        average: Option<f64>,
        size: (u16, u16),
        theme: Theme,
    ) -> Vec<Vec<(char, Style)>> {
        let size = Size::new(size.0 + 8, size.1);
        create_chart(values, average, theme)
            .to_lines(size, &theme.shared())
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .flat_map(|span| span.content.chars().map(|symbol| (symbol, span.style)))
                    .collect()
            })
```

In `src/render/summary/chart.rs`, replace:

```rust
    #[test]
    fn average_dots_fill_every_plot_column() {
        let lines = plot(
            &[Some(8.0), Some(2.0), None],
            Some(4.0),
            15,
            4,
            Theme::dark(false),
        );
        assert_eq!(lines[2], "    4.0│···············");
```

with:

```rust
    /// Dark, light, and unknown.
    fn every_colored_theme() -> [Theme; 3] {
        [
            Theme::dark(true),
            Theme::from_background(Some(Color::Rgb(255, 255, 255)), false),
            Theme::from_background(None, false),
        ]
```

In `src/render/summary/chart.rs`, replace:

```rust
            let lines = plot(&[Some(8.0)], Some(average), 10, 4, Theme::dark(true));
            let line = lines.iter().find(|line| line.contains('·')).unwrap();
            let cells = styled_cells(line);
            let label: String = cells[..7].iter().map(|cell| cell.0).collect();
            assert_eq!(label.trim(), format!("{average:.1}"));
            for (_, style) in &cells[..7] {
                assert_eq!(style.fg, cells[8].1.fg);
```

with:

```rust
            let rows = cells(&[Some(8.0)], Some(average), (10, 4), Theme::dark(true));
            let row = rows
                .iter()
                .find(|row| row[8].0 == '·')
                .expect("a dotted row");
            let label: String = row[..7].iter().map(|cell| cell.0).collect();
            assert_eq!(label.trim(), format!("{average:.1}"));
            for (_, style) in &row[..7] {
                assert_eq!(style.fg, row[8].1.fg);
```

In `src/render/summary/chart.rs`, replace:

```rust
        // The average crosses a full bar, empty space, and a missing day.
        let lines = plot(
            &[Some(8.0), Some(2.0), None],
            Some(4.0),
            15,
            4,
            Theme::dark(true),
        );
        let cells = styled_cells(&lines[2]);
        let (dot, over_bar) = cells[8];
        let (block, bar) = styled_cells(&lines[1])[9];
        let (gap_dot, gap) = cells[12];
        let (missing_dot, missing) = cells[18];
        assert_eq!((dot, block, gap_dot, missing_dot), ('·', '█', '·', '·'));
        assert_ne!(over_bar.fg, bar.fg, "dots must contrast with the bars");
        assert_eq!(over_bar.bg, bar.fg, "dots must not punch holes in bars");
        assert_eq!(gap.fg, over_bar.fg);
        assert_eq!(missing.fg, over_bar.fg);
        assert_eq!(gap.bg, None, "gaps must retain the terminal background");
        assert_eq!(missing.bg, None);
        assert_eq!(
            bar.bg, bar.fg,
            "bar cells must fill the same background as dots"
        );
```

with:

```rust
        for theme in every_colored_theme() {
            // The average crosses a full bar, empty space, and a missing day.
            let rows = cells(&[Some(8.0), Some(2.0), None], Some(4.0), (15, 4), theme);
            let (dot, over_bar) = rows[2][8];
            let (block, bar) = rows[1][9];
            let (gap_dot, gap) = rows[2][12];
            let (missing_dot, missing) = rows[2][18];
            assert_eq!((dot, block, gap_dot, missing_dot), ('·', '█', '·', '·'));
            assert_ne!(over_bar.fg, bar.fg, "dots must contrast with the bars");
            assert_eq!(over_bar.bg, bar.fg, "dots must not punch holes in bars");
            assert_eq!(gap.fg, over_bar.fg);
            assert_eq!(missing.fg, over_bar.fg);
            assert_eq!(gap.bg, None, "gaps must retain the terminal background");
            assert_eq!(missing.bg, None);
            assert_eq!(bar.bg, bar.fg, "a bar is filled like the dots on it");
        }
```

In `src/render/summary/chart.rs`, replace:

```rust
    fn average_dots_keep_the_background_of_partial_bar_cells() {
        let lines = plot(&[Some(1.0), Some(9.0)], Some(1.0), 10, 6, Theme::dark(true));
        let cells = styled_cells(&lines[5]);
        assert_eq!(cells[8].0, '·');
        assert_eq!(cells[9].0, '·');
        assert_eq!(cells[8].1.bg, Theme::dark(true).style(Tone::SummaryBar).bg);
        assert_eq!(cells[9].1.bg, cells[8].1.bg, "the bar top must stay level");
    }

    #[test]
    fn bars_fill_their_cells_even_without_an_average_line() {
        let lines = plot(
            &[Some(1.0), Some(9.0), None],
            None,
            15,
            6,
            Theme::dark(true),
        );
        let cells = styled_cells(&lines[5]);
        for column in [8, 9, 10, 11, 13, 14, 15, 16] {
            assert_eq!(cells[column].1.bg, cells[column].1.fg);
        }
        for column in [12, 17, 18, 19, 20, 21, 22] {
            assert_eq!(cells[column].0, ' ');
            assert_eq!(cells[column].1.bg, None, "empty cells must stay empty");
        }
        assert_eq!(styled_cells(&lines[0])[8].1.bg, None);
    }

    #[test]
    fn average_dots_align_with_bars_of_the_same_height_even_near_zero() {
        let lines = plot(
            &[Some(100.0), Some(900.0)],
            Some(100.0),
            20,
            6,
            Theme::dark(false),
        );
        let dotted_row = lines.iter().position(|line| line.contains('·')).unwrap();
        assert_eq!(
            dotted_row, 5,
            "100/900 fills only the bottom row of a six-row plot"
        );
        assert_eq!(
            lines[dotted_row]
                .chars()
                .filter(|symbol| *symbol == '·')
                .count(),
            20
        );
    }
```

with:

```rust
    fn bars_and_the_average_show_without_any_color() {
        let theme = Theme::from_background(None, true);
        let rows = cells(&[Some(8.0), Some(2.0)], Some(4.0), (10, 4), theme);
        let text = |row: usize| rows[row].iter().map(|cell| cell.0).collect::<String>();
        assert_eq!(text(1), "       │████      ");
        assert_eq!(text(2), "    4.0│··········");
        assert!(rows.iter().flatten().all(|cell| cell.1.fg.is_none()));
    }

```

In `src/theme.rs`, delete:

```rust
            (Tone::AverageOverBar, "106;95"),
```

In `src/theme.rs`, replace:

```rust
    fn a_bar_is_one_filled_surface_and_the_average_shows_on_it() {
```

with:

```rust
    fn a_bar_is_one_filled_surface_and_the_average_stands_out_from_it() {
```

In `src/theme.rs`, replace:

```rust
            let dot = theme.style(Tone::AverageOverBar);
            assert_eq!(bar.fg, bar.bg);
            assert_eq!(dot.bg, bar.bg, "the dot leaves no hole in the bar");
            assert_eq!(dot.fg, theme.style(Tone::Average).fg);
            assert_ne!(dot.fg, dot.bg);
```

with:

```rust
            assert_eq!(bar.fg, bar.bg);
            assert_ne!(theme.style(Tone::Average).fg, bar.bg);
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib summary::chart`

Expected: FAIL. It does not compile: `cannot find function 'create_chart' in
this scope`.

- [ ] **Step 3: Draw the columns with the toolkit**

In `src/render/summary/chart.rs`, replace:

```rust
use std::fmt::Write as _;
```

with:

```rust
use avandar_tui_kit::charts::{ChartFit, ColumnChart, ColumnChartSettings, ColumnLabel};
use ratatui::layout::Size;
```

In `src/render/summary/chart.rs`, replace:

```rust

pub(super) fn lines(
```

with:

```rust

/// The selected metric as a title, one bar per day, and what the dots mean.
pub(super) fn lines(
```

In `src/render/summary/chart.rs`, replace:

```rust
    let values = values(rows, column, units);
    let average = average(rows, column, units);
    let height = usize::from(size.1.max(1));
    let mut lines = vec![theme.heading(&column.title(units))];
    let plot_width = usize::from(size.0).saturating_sub(8);
    if values.iter().all(Option::is_none) {
        lines.push(theme.muted("No recorded values for this column"));
    } else if height < 3 || plot_width < rows.len() * 2 {
        lines.push(theme.muted("Enlarge the panel or show fewer days for spaced bars"));
    } else {
        let plot_height = height.saturating_sub(if height >= 5 { 3 } else { 2 });
        lines.extend(plot(
            &values,
            average.map(|mean| mean.0),
            plot_width,
            plot_height,
            theme,
        ));
        lines.push(theme.muted(&day_labels(rows, plot_width)));
    }
    if height >= 5 {
        let legend = average.map_or_else(
            || "··· 7-day avg unavailable: no recorded complete days".to_owned(),
            |(mean, _)| format!("··· 7-day avg: {mean:.1}"),
```

with:

```rust
    let average = average(rows, column, units).map(|mean| mean.0);
    let height = size.1.max(1);
    let has_legend = height >= 5;
    let chart = create_chart(&values(rows, column, units), average, theme)
        .with_labels(rows.iter().rev().map(day_label));
    let room = Size::new(size.0, height - 1 - u16::from(has_legend));
    let mut lines = vec![theme.heading(&column.title(units))];
    match chart.fit(room) {
        ChartFit::Fits => {
            let drawn = chart.to_lines(room, &theme.shared());
            lines.extend(drawn.iter().map(|line| theme.paint_line(line)));
        }
        ChartFit::NoData => lines.push(theme.muted("No recorded values for this column")),
        _ => lines.push(theme.muted("Enlarge the panel or show fewer days for spaced bars")),
    }
    if has_legend {
        let legend = average.map_or_else(
            || "··· 7-day avg unavailable: no recorded complete days".to_owned(),
            |mean| format!("··· 7-day avg: {mean:.1}"),
```

In `src/render/summary/chart.rs`, replace:

```rust
    lines.resize(height, String::new());
```

with:

```rust
    lines.resize(usize::from(height), String::new());
```

In `src/render/summary/chart.rs`, replace:

```rust
fn plot(
    values: &[Option<f64>],
    average: Option<f64>,
    width: usize,
    height: usize,
    theme: Theme,
) -> Vec<String> {
    let maximum = values
        .iter()
        .flatten()
        .copied()
        .fold(0.0, f64::max)
        .max(0.1);
    let average_row = average
        .map(|mean| (((1.0 - mean / maximum) * height as f64).floor() as usize).min(height - 1));
    (0..height)
        .map(|row| {
            let cells = bar_row(values, maximum, width, height, row);
            let painted_cells = paint_cells(&cells, average_row == Some(row), theme);
            let scale_label = if row == 0 {
                format!("{maximum:.1}")
            } else if row == height - 1 {
                "0".to_owned()
            } else {
                String::new()
            };
            let label = average.filter(|_| average_row == Some(row)).map_or_else(
                || theme.accent(&format!("{scale_label:>7}")),
                |mean| theme.paint(Tone::Average, &format!("{mean:>7.1}")),
            );
            format!("{label}{}{painted_cells}", theme.accent("│"))
        })
        .collect()
}

/// Paint dots independently so their background ends at the bar's edge.
fn paint_cells(cells: &[char], is_average_row: bool, theme: Theme) -> String {
    cells
        .iter()
        .map(|symbol| {
            if is_average_row {
                let tone = if *symbol == ' ' {
                    Tone::Average
                } else {
                    Tone::AverageOverBar
                };
                theme.paint(tone, "·")
            } else if *symbol != ' ' {
                theme.paint(Tone::SummaryBar, &symbol.to_string())
            } else {
                theme.accent(&symbol.to_string())
            }
        })
        .collect()
}

fn bar_row(
    values: &[Option<f64>],
    maximum: f64,
    width: usize,
    height: usize,
    row: usize,
) -> Vec<char> {
    let mut cells = vec![' '; width];
    for (index, value) in values.iter().enumerate() {
        let Some(value) = value else { continue };
        let filled = (value / maximum * height as f64 - (height - row - 1) as f64).clamp(0.0, 1.0);
        let eighths = (filled * 8.0).round() as usize;
        let symbol = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][eighths];
        let start = index * width / values.len();
        let end = (index + 1) * width / values.len() - 1;
        cells[start..end].fill(symbol);
    }
    cells
}

fn day_labels(rows: &[DaySummary], width: usize) -> String {
    let mut labels = String::from("        ");
    for (index, row) in rows.iter().rev().enumerate() {
        let slot = (index + 1) * width / rows.len() - index * width / rows.len();
        let format = if slot >= 7 { "%b %d" } else { "%d" };
        let label = row.day.strftime(format).to_string();
        let _ = write!(labels, "{label:^slot$}");
    }
    labels
```

with:

```rust
fn create_chart(values: &[Option<f64>], average: Option<f64>, theme: Theme) -> ColumnChart {
    let mut settings = ColumnChartSettings::default();
    settings.bar_paint = theme.style(Tone::SummaryBar).into();
    settings.average_paint = theme.style(Tone::Average).into();
    ColumnChart::new(values.iter().copied())
        .with_average(average)
        .with_settings(settings)
}

fn day_label(row: &DaySummary) -> ColumnLabel {
    ColumnLabel {
        full: row.day.strftime("%b %d").to_string(),
        short: row.day.strftime("%d").to_string(),
    }
```

- [ ] **Step 4: Take out the role**

In `src/theme.rs`, delete:

```rust
    /// An average dot over a bar, preserving the bar color behind it.
    AverageOverBar,
```

In `src/theme.rs`, replace:

```rust
    pub const ALL: [Self; 22] = [
```

with:

```rust
    pub const ALL: [Self; 21] = [
```

In `src/theme.rs`, delete:

```rust
        Self::AverageOverBar,
```

In `src/theme.rs`, replace:

```rust
            Self::SummaryBar | Self::AverageOverBar => return self.bar_style(palette),
```

with:

```rust
            Self::SummaryBar => return bar_style(palette),
```

In `src/theme.rs`, replace:

```rust

    /// A bar is a filled cell, and the average's dot is drawn on top of it in
    /// its own color, without breaking it. With no color a bar is its block
    /// glyph, and the average is a dotted row with its number beside it.
    const fn bar_style(self, palette: Palette) -> Style {
        let (bar, dot) = match palette {
            Palette::NoColor => return Style::new(),
            Palette::Dark => (Color::LightCyan, Color::LightMagenta),
            Palette::Light | Palette::Unknown => (Color::Cyan, Color::Magenta),
        };
        let is_dot = matches!(self, Self::AverageOverBar);
        Style::new().bg(bar).fg(if is_dot { dot } else { bar })
    }
```

with:

```rust
}

/// A bar is a filled cell, so the average's dots on top of it do not break it.
/// With no color a bar is its block glyph, and the average is a dotted row with
/// its number beside it.
const fn bar_style(palette: Palette) -> Style {
    let bar = match palette {
        Palette::NoColor => return Style::new(),
        Palette::Dark => Color::LightCyan,
        Palette::Light | Palette::Unknown => Color::Cyan,
    };
    Style::new().bg(bar).fg(bar)
```

- [ ] **Step 5: Run them again**

Run:

```sh
cargo test --lib render::summary
cargo test --lib theme::
```

Expected: PASS, 71 and 19 tests.

- [ ] **Step 6: Commit**

```sh
git add src/render/summary/chart.rs src/theme.rs
git commit -m "refactor: draw the summary's daily columns with the toolkit"
```

### Task 2: The comparison graph

**Files:**

- Create: `src/render/summary/comparison/graph.rs`
- Change: `src/render/summary/comparison.rs`,
  `src/render/summary/comparison/tests.rs`, `src/domain/cumulative.rs`,
  `src/domain/cumulative/interpolation.rs`, `src/domain/cumulative/tests.rs`
- Delete: `src/render/summary/comparison/plot.rs`,
  `src/render/summary/comparison/axis.rs`

- [ ] **Step 1: Write the failing test**

In `src/render/summary/comparison/tests.rs`, replace:

```rust
        }
    }
```

with:

```rust
        }
    }
}

/// The number in the middle of the axis can be longer than the one at its top.
#[test]
fn a_plot_up_to_five_thousand_keeps_its_axis_in_one_column() {
    let mut data = comparison();
    data.today = day(14, 5_000.0);
    for height in 14..=30 {
        let output = lines(
            &data,
            "Milk (ml)",
            1.0,
            6.0,
            (80, height),
            Theme::dark(false),
        );
        let axis: Vec<_> = output.iter().filter_map(|line| line.find('|')).collect();
        assert!(axis.len() >= 3, "{}", output.join("\n"));
        assert_eq!(axis, vec![axis[0]; axis.len()], "{}", output.join("\n"));
    }
```

- [ ] **Step 2: Run it**

Run: `cargo test --lib summary::comparison`

Expected: FAIL, 1 of 18:
`a_plot_up_to_five_thousand_keeps_its_axis_in_one_column`. At a height of 14 the
axis stands in column 5, and in column 6 beside the number in its middle.

- [ ] **Step 3: Keep the means in the domain, and nothing between them**

In `src/domain/cumulative/interpolation.rs`, replace:

```rust
//! Quarter-hour historical means with shape-preserving cubic interpolation.
```

with:

```rust
//! Quarter-hour means of the days before today. The graph draws the smooth
//! curve through them.
```

In `src/domain/cumulative/interpolation.rs`, replace:

```rust
    smooth(&samples)
```

with:

```rust
    samples
```

In `src/domain/cumulative/interpolation.rs`, delete:

```rust

/// Harmonic-mean tangents are zero at plateaus and cannot overshoot a sample.
fn smooth(samples: &[Point]) -> Vec<Point> {
    let slopes: Vec<_> = samples
        .windows(2)
        .map(|pair| (pair[1].value - pair[0].value) / (pair[1].seconds - pair[0].seconds))
        .collect();
    let mut dense = Vec::new();
    for (index, pair) in samples.windows(2).enumerate() {
        let left = tangent(samples, &slopes, index);
        let right = tangent(samples, &slopes, index + 1);
        for step in 0..15 {
            let fraction = f64::from(step) / 15.0;
            dense.push(cubic(pair[0], pair[1], left, right, fraction));
        }
    }
    dense.extend(samples.last().copied());
    dense
}

fn tangent(samples: &[Point], slopes: &[f64], index: usize) -> f64 {
    if index == 0 {
        return slopes.first().copied().unwrap_or(0.0);
    }
    let Some(following) = slopes.get(index) else {
        return slopes.last().copied().unwrap_or(0.0);
    };
    let preceding = slopes[index - 1];
    if preceding <= 0.0 || *following <= 0.0 {
        return 0.0;
    }
    let before_width = samples[index].seconds - samples[index - 1].seconds;
    let after_width = samples[index + 1].seconds - samples[index].seconds;
    let before_weight = 2.0 * after_width + before_width;
    let after_weight = after_width + 2.0 * before_width;
    (before_weight + after_weight) / (before_weight / preceding + after_weight / following)
}

fn cubic(start: Point, end: Point, left: f64, right: f64, fraction: f64) -> Point {
    let squared = fraction * fraction;
    let cubed = squared * fraction;
    let width = end.seconds - start.seconds;
    let value = (2.0 * cubed - 3.0 * squared + 1.0) * start.value
        + (cubed - 2.0 * squared + fraction) * width * left
        + (-2.0 * cubed + 3.0 * squared) * end.value
        + (cubed - squared) * width * right;
    Point {
        seconds: start.seconds + fraction * width,
        value: value.clamp(start.value, end.value),
    }
}
```

In `src/domain/cumulative.rs`, replace:

```rust
//! is sampled and interpolated.
```

with:

```rust
//! is sampled.
```

In `src/domain/cumulative.rs`, replace:

```rust
/// Today, an optional different selected day, and a smooth historical average.
```

with:

```rust
/// Today, an optional different selected day, and a historical average.
```

In `src/domain/cumulative.rs`, replace:

```rust
    /// Shape-preserving interpolation of quarter-hour cumulative means.
```

with:

```rust
    /// Quarter-hour cumulative means, and one at the end.
```

In `src/domain/cumulative/tests.rs`, replace:

```rust
    assert!(result.average.len() > 97);
```

with:

```rust
    assert_eq!(result.average.len(), 97, "every quarter hour, and the end");
```

- [ ] **Step 4: Say what the graph draws**

Create `src/render/summary/comparison/graph.rs`:

```rust
//! What the comparison draws: its curves, how each looks, and the hours.

use avandar_tui_kit::charts::{
    LinePlot, PlotMarker, PlotPattern, PlotPoint, PlotSeries, PlotTick, quantity_to_text,
    smooth_curve,
};

use crate::{
    domain::cumulative::{Comparison, DayCurve, Point},
    theme::{Theme, Tone},
};

/// Curve points between two of the average's quarter-hour means.
const STEPS_PER_QUARTER_HOUR: u16 = 15;

/// The average under the selected day under today, so what is happening now is
/// never hidden. `scale` turns stored units into the ones on the axis.
pub(super) fn create_plot(
    comparison: &Comparison,
    scale: f64,
    start_hour: f64,
    width: u16,
    theme: Theme,
) -> LinePlot {
    let average = (!comparison.average.is_empty()).then(|| {
        let curve = create_average(&comparison.average, scale);
        PlotSeries::new(curve, PlotPattern::Dotted, theme.style(Tone::Average))
    });
    let selected = comparison.selected.as_ref();
    let days = [
        selected.map(|day| (day, PlotPattern::Dashed, Tone::Accent)),
        Some((&comparison.today, PlotPattern::Solid, Tone::Today)),
    ];
    let days = days.into_iter().flatten().filter(|(day, ..)| day.has_data);
    let series = average
        .into_iter()
        .chain(days.map(|(day, pattern, tone)| create_day(day, scale, pattern, theme, tone)))
        .collect();
    let duration = find_duration(comparison);
    let mut plot = LinePlot::new(series, duration);
    if let Some(largest) = find_largest_average(comparison) {
        plot = plot.with_end_label(0, quantity_to_text(largest * scale));
    }
    let ticks = create_ticks(comparison, duration, start_hour, plot.plot_width(width));
    plot.with_ticks(ticks)
}

/// The smooth curve through the means. A mean is not an event, so nothing on
/// it is exact but its samples.
fn create_average(means: &[Point], scale: f64) -> Vec<PlotPoint> {
    let samples: Vec<_> = means.iter().map(|point| to_plot(*point, 1.0)).collect();
    let mut curve = smooth_curve(&samples, STEPS_PER_QUARTER_HOUR);
    for point in &mut curve {
        point.y *= scale;
    }
    curve
}

/// A day's exact steps, up to what has been observed, and its events.
fn create_day(
    day: &DayCurve,
    scale: f64,
    pattern: PlotPattern,
    theme: Theme,
    tone: Tone,
) -> PlotSeries {
    let points = day.points.iter().map(|point| to_plot(*point, scale));
    let markers = day.markers.iter().map(|marker| PlotMarker {
        point: to_plot(marker.point, scale),
        symbol: marker.symbol,
    });
    PlotSeries::new(points.collect(), pattern, theme.style(tone))
        .with_cutoff(day.observed)
        .with_markers(markers.collect())
}

fn to_plot(point: Point, scale: f64) -> PlotPoint {
    PlotPoint {
        x: point.seconds,
        y: point.value * scale,
    }
}

fn find_largest_average(comparison: &Comparison) -> Option<f64> {
    let values = comparison.average.iter().map(|point| point.value);
    values.max_by(f64::total_cmp)
}

/// The longest of the periods drawn, which differ when the clocks change.
fn find_duration(comparison: &Comparison) -> f64 {
    std::iter::once(comparison.today.duration)
        .chain(comparison.selected.iter().map(|day| day.duration))
        .chain(comparison.average.last().map(|point| point.seconds))
        .fold(1.0, f64::max)
}

/// Every hour of a day or a night. A whole family day has four divisions, or
/// two where the plot is narrow.
fn create_ticks(
    comparison: &Comparison,
    duration: f64,
    start_hour: f64,
    plot_width: u16,
) -> Vec<PlotTick> {
    let times: Vec<f64> = if comparison.clock_duration < 86_400.0 {
        (0..(duration / 3600.0).ceil() as usize)
            .map(|hour| hour as f64 * 3600.0)
            .chain(std::iter::once(duration))
            .collect()
    } else {
        let num_divisions = if plot_width >= 48 { 4 } else { 2 };
        (0..=num_divisions)
            .map(|index| duration * f64::from(index) / f64::from(num_divisions))
            .collect()
    };
    let is_elapsed = super::uses_elapsed(comparison);
    let ticks = times.into_iter().map(|seconds| PlotTick {
        x: seconds,
        label: if is_elapsed {
            format!("+{}h", quantity_to_text(seconds / 3600.0))
        } else {
            super::clock_label(start_hour + seconds / 3600.0)
        },
    });
    ticks.collect()
}
```

- [ ] **Step 5: Put it in the modal, and delete the old plot**

In `src/render/summary/comparison.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::truncate_to_width;
```

with:

```rust
use avandar_tui_kit::charts::ChartFit;
use avandar_tui_kit::widgets::style::truncate_to_width;
use ratatui::layout::Size;
```

In `src/render/summary/comparison.rs`, replace:

```rust
mod axis;
mod plot;
```

with:

```rust
mod graph;
```

In `src/render/summary/comparison.rs`, replace:

```rust
            (width, height - reserved),
```

with:

```rust
            // The axis and one row of hours are the graph's own.
            (width, height - reserved + 2),
```

In `src/render/summary/comparison.rs`, replace:

```rust
    let message = if has_data(comparison) {
        if let Some(graph) = plot::Plot::create(comparison, scale, size.0, size.1, start_hour) {
            return graph.lines(theme);
        }
        "Enlarge for comparison graph"
    } else {
        "No recorded data for these curves"
    };
    vec![paint_clipped(message, Tone::Muted, size.0, theme)]
}

fn has_data(comparison: &Comparison) -> bool {
    comparison.today.has_data
        || comparison.selected.as_ref().is_some_and(|day| day.has_data)
        || !comparison.average.is_empty()
```

with:

```rust
    let to_cells = |count: usize| u16::try_from(count).unwrap_or(u16::MAX);
    let room = Size::new(to_cells(size.0), to_cells(size.1));
    let plot = graph::create_plot(comparison, scale, start_hour, room.width, theme);
    let message = match plot.fit(room) {
        ChartFit::Fits => {
            let drawn = plot.to_lines(room, &theme.shared());
            return drawn.iter().map(|line| theme.paint_line(line)).collect();
        }
        ChartFit::NoData => "No recorded data for these curves",
        _ => "Enlarge for comparison graph",
    };
    vec![paint_clipped(message, Tone::Muted, size.0, theme)]
```

Delete `src/render/summary/comparison/plot.rs`.

Delete `src/render/summary/comparison/axis.rs`.

- [ ] **Step 6: Run the tests**

Run:

```sh
cargo test --lib summary::comparison
cargo test --lib domain::cumulative
```

Expected: PASS, 18 and 23 tests.

- [ ] **Step 7: Commit**

```sh
git add src/render/summary src/domain
git commit -m "fix: keep the comparison graph's axis in one column"
```

### Task 3: Finish

**Files:**

- Change: `docs/dashboards.md`, `docs/architecture.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/dashboards.md`, replace:

```markdown
cannot overlap the number. It uses the same display units as the y-axis.
```

with:

```markdown
cannot overlap the number. It uses the same display units as the y-axis.
The axis is as wide as its longest number, so it stays in one column also when
the number in its middle is longer than the one at its top, as in a graph that
goes up to 5000.
On the daily summary screen an average exactly at a row boundary shares the
top filled row of an equal bar. This places both the dots and their number
one row lower where rounding used to put them too high.
```

In `docs/architecture.md`, replace:

```markdown
and graph values; `render::summary::chart` returns separated daily bars and a
dotted seven-complete-day average. The shell retains the shared view state across
focus changes and refreshes. Drawing takes mutable app state to update the
```

with:

```markdown
and graph values; `render::summary::chart` hands the daily values and their
seven-complete-day average to the column chart of `avandar-tui-kit`. The shell
retains the shared view state across focus changes and refreshes. Drawing takes mutable app state to update the
```

In `docs/architecture.md`, replace:

```markdown
covered family days every 15 minutes and interpolates only their mean with a
monotone cubic. The column catalog maps each table metric to an additive quantity
and display scale. `render::summary::comparison` returns bounded ASCII graph
lines with period-specific axes, legends, event markers, and a reserved margin
for the average endpoint value. Its `axis` module places hourly day/night labels
at their elapsed positions and staggers crowded labels into reserved rows.
```

with:

```markdown
covered family days every 15 minutes. The column catalog maps each table metric
to an additive quantity and display scale. `render::summary::comparison` words
the modal, and its `graph` module hands the lines, their markers and the hours
of the period to the line plot of `avandar-tui-kit`, which draws them, smooths
the mean, staggers crowded labels and keeps a margin for the mean's end value.
```

In `docs/architecture.md`, replace:

```markdown
`render/trends.rs` and `render/stripes.rs`. Those hold what to draw and in
which words: a part gives back styled lines, and `Theme::paint_line` turns them
```

with:

```markdown
`render/trends.rs` and `render/stripes.rs`, and the summary's two graphs. The
code here holds what to draw and in which words: a part gives back styled lines, and `Theme::paint_line` turns them
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes and receipt tables. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots and receipt tables. Pinned to one commit. |
```

In `docs/decisions.md`, replace:

```markdown
**Decision.** The bars of `trends`, its sparkline, the strips of `stripes` and
the box around a receipt come from the `charts` part of `avandar-tui-kit`. What
goes into them stays here: the metrics, the figures, every title and note, and
which mark is drawn over which.
```

with:

```markdown
**Decision.** The bars of `trends`, its sparkline, the strips of `stripes`, the
summary's daily columns and its comparison graph, and the box around a receipt
come from the `charts` part of `avandar-tui-kit`. What goes into them stays
here: the metrics, the figures, every title and note, which mark is drawn over
which, and which days the average is made of.
```

In `docs/decisions.md`, replace:

```markdown
dashboard's strips end in one column.
```

with:

```markdown
dashboard's strips end in one column. The axis of the comparison graph stays in
one column when it goes up to 5000, also in a pipe: that is the only printed
output that changed.
On the daily summary screen only, the dotted average and its number move
down one row where they used to sit above an equal bar.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario session
grep -rnE "AverageOverBar|fn (smooth|tangent|cubic|paint_cells|bar_row)\(" src
```

Expected: everything passes, with 1,473 tests in all. The comparison ends in
`158 outputs compared, 0 different`: its example days stay below 5,000. The
journey ends in `PTY checks passed`, and the last command prints nothing. Fix
what they report, then run all of them again. The journey needs
`CARGO_TARGET_DIR` unset, and reaches no account and no network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say who draws the summary's graphs"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
