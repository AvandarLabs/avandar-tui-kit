# `avandar-tui-charts` spec

Text charts and tables for ratatui apps: bars, sparklines, timeline stripes,
daily columns with an average, line plots, a table to browse and a table to
print. Everything is laid out as rows of ratatui `Line`s, so the same chart
goes to a panel, to an inline prompt or to a pipe.

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for the signatures crates share.
[`../terminals.md`](../terminals.md) is the source of every claim about what a
terminal draws. Its first user is huckleberry-cli (`jpsyx/huckleberry-cli`),
and paths to that app below are relative to its repository.

## Goals

1. **Honest scales.** Every chart starts at zero. A missing value is never
   drawn or written as a zero.
2. **Rows first.** Each part returns its rows as lines, and its widget draws
   exactly those rows.
3. **Readable without color.** Series, selection and averages each have a
   glyph, a pattern, a bracket or a word besides their color.
4. **The app's data stays the app's.** The crate takes numbers, labels and
   text the app already formatted. It knows no units, dates or metrics.
5. **Never outside the box.** A chart asked for a size stays inside it, down
   to zero by zero.

## Non-goals

- Units, clocks, dates, durations, metric names and every sentence a reader
  sees, including "enlarge the panel" and "nothing logged".
- Choosing a stream, ANSI codes, cursor movement and clearing.
- Reading keys. The architecture gives this crate no crossterm, so the table
  takes motions and the app binds keys to them.
- Mouse areas. The crate has no `mouse` feature. Adding one later only adds
  items.
- Braille or sub-cell line plots, stacked or grouped bars, negative values,
  logarithmic scales, animation.
- Replacing ratatui's own `Sparkline`, `BarChart` and `Table` widgets in a
  full-screen panel that has no use for lines.
- The dashboard panels and the version modal as code. They are
  [recipes](#recipes).

## What makes it different

| Alternative | What it covers | What is missing for this job |
| --- | --- | --- |
| `ratatui::widgets::Sparkline` | One row or more, scaled from zero | Draws into a buffer only, so it cannot be printed |
| `ratatui::widgets::BarChart` | Vertical and horizontal bars, grouped | Widget only, no average line, no missing days |
| `ratatui::widgets::Chart` | Scatter and line plots | Tells series apart by color and marker size, no elapsed cutoff, no staggered labels, widget only |
| `ratatui::widgets::Table` | Rows, columns, a selected cell | No grouped headers, no fixed first column with a moving window |

The README says this plainly: an app that only fills panels and needs none of
these should use ratatui's widgets.

## Dependencies and features

| Dependency | When | Why |
| --- | --- | --- |
| `ratatui` | always | `Line`, `Style`, `Size`, `Buffer`, the widget traits |
| `avandar-tui-widgets` | always, no features | `style`: theme, width, wrapping, truncation, the glyph check |

No features. No crossterm. The umbrella's `charts` feature re-exports the
crate as `avandar_tui_kit::charts` in the slice that completes it. Until then
the crate has `publish = false`.

## Modules

| File | Holds | Slice |
| --- | --- | --- |
| `lib.rs` | Crate docs, re-exports | both |
| `fit.rs` | `ChartFit` | `m5-charts-series` |
| `widget.rs` | `ChartWidget` | `m5-charts-series` |
| `glyph.rs` | Every glyph constant the crate draws, private | both |
| `format.rs` | Missing values, padding, number text | `m5-charts-series` |
| `bar.rs` | `build_bar`, `BarChart` | `m5-charts-series` |
| `sparkline.rs` | `build_sparkline` | `m5-charts-series` |
| `stripes/mod.rs`, `stripes/raster.rs` | `StripeChart`; `rasterize_stripe` | `m5-charts-series` |
| `columns/mod.rs`, `columns/grid.rs` | `ColumnChart`; bar cells, slots, average row | `m5-charts-series` |
| `plot/mod.rs` | `LinePlot`, its series, markers and ticks | `m5-charts-tables` |
| `plot/{grid,axis,scale,smooth}.rs` | Rasterizing; tick rows; the value axis; `smooth_curve` | `m5-charts-tables` |
| `table/mod.rs`, `table/record.rs` | Re-exports; `RecordTable` | `m5-charts-tables` |
| `table/data.rs`, `table/header.rs`, `table/window.rs` | `DataTable` and its rows; grouped headers; the column window | `m5-charts-tables` |
| `table/state.rs`, `table/split.rs` | `DataTableState` and its motions; the shared-height split | `m5-charts-tables` |
| `recipes.rs`, `docs/recipes.md` | A documentation-only module that includes the recipes, so their code is tested | `m5-charts-tables` |

Every item below is re-exported from its module path (`charts::plot::LinePlot`)
and from the crate root.

## Rules for every part

| # | Rule |
| --- | --- |
| C1 | A value that is not finite is a missing value, everywhere. |
| C2 | A negative value is drawn as zero. Its text, which the app wrote, is untouched. |
| C3 | Text from the app goes through `text_to_portable`, which also turns each control character into a space, before it is measured or drawn. Widths are `cell_width`. |
| C4 | `to_lines(size, theme)` returns exactly `size.height` lines, none wider than `size.width`. `to_lines(WidthLimit::Cells(width), theme)` returns lines no wider than `width`, and none at all when `width` is 0. |
| C5 | `WidthLimit::Natural` never truncates and never wraps. |
| C6 | When a fixed-size part cannot draw, it returns blank lines. `fit(size)` says why, and the app chooses the words. |
| C7 | Neighboring pieces of a line with equal styles are one `Span`, so an app that turns lines into ANSI writes one code per run. |
| C8 | Nothing panics on any input: empty data, zero sizes, unequal row lengths, out-of-range indexes. |
| C9 | No fallible function, so no error type. |

### Shared types

```rust
/// Whether a fixed-size chart can draw in the size it was offered.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartFit {
    /// It draws.
    Fits,
    /// Every value is missing.
    NoData,
    /// The size is below the chart's minimum.
    TooSmall,
}

/// Where a piece of a chart gets its style: a role of the theme, or a style
/// the app made, for apps with roles of their own.
pub use avandar_tui_widgets::style::theme::Paint;

/// A part and the theme to draw it with. Made by each part's `to_widget`.
#[derive(Debug, Clone, Copy)]
pub struct ChartWidget<'a, Part> { /* private */ }
```

Each part has `to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>`, and
`ChartWidget` implements `Widget` for it (`StatefulWidget` for `DataTable`).
The widget draws the lines `to_lines` returns for the area, from its top left,
and leaves other cells alone. `ChartFit::NoData` wins over `TooSmall`, since a
larger panel would not help.

An app role that must differ per palette is resolved by the app before it is
passed as `Paint::Style`. The crate never overrides a `Paint::Style`, so an
app honors `NO_COLOR` in its own roles.

## Format

```rust
/// What stands for a value nobody recorded: U+2014, one cell.
pub const MISSING: &str = "\u{2014}";

/// `text`, or [`MISSING`] when there is none.
pub fn text_or_missing(text: Option<&str>) -> &str;

/// A number with a fixed count of decimals, or [`MISSING`] when it is absent
/// or not finite. Never writes a negative zero.
pub fn number_to_text(value: Option<f64>, num_decimals: usize) -> String;

/// A short number for an axis: whole numbers without decimals, others with
/// one, and exponent form from 10,000 up. [`MISSING`] when not finite.
pub fn quantity_to_text(value: f64) -> String;

/// `text` padded with spaces to `width` cells. Text at least that wide is
/// returned as it is. Centering puts an odd spare cell on the right.
pub fn pad_to_width(text: &str, width: usize, alignment: HorizontalAlignment) -> String;
```

`quantity_to_text`, exactly: when `abs(value) >= 10000` use `{value:.1e}`;
when `abs(fract(value)) < 0.001` use `{value:.0}`; otherwise `{value:.1}`.

Truncation is `style::fit::truncate_to_width`. There is no second one here.

## Bars

```rust
/// A horizontal bar `width` cells wide, filled to `value / maximum` at an
/// eighth of a cell. Empty for zero, and at least one eighth for anything
/// above it.
pub fn build_bar(value: f64, maximum: f64, width: u16) -> String;

/// One row of a [`BarChart`].
#[derive(Debug, Clone, PartialEq)]
pub struct BarRow { /* private */ }

impl BarRow {
    /// `figure` is the value as the app writes it. `None` draws no bar.
    pub fn new(label: impl Into<String>, value: Option<f64>, figure: impl Into<String>) -> Self;
    /// The style of the whole row except its note. Default: `Role::Value`.
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
    /// Text after the bar, with its own leading spaces. Drawn muted.
    pub fn with_note(self, note: impl Into<String>) -> Self;
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarChartSettings {
    /// The most cells a bar takes. Default 34.
    pub bar_width: u16,
    /// The label column is at least this wide. Default 0.
    pub minimum_label_width: u16,
    /// The figure column is at least this wide. Default 0.
    pub minimum_figure_width: u16,
}

/// One labelled bar per row, all on one scale from zero to the largest value.
#[derive(Debug, Clone, PartialEq)]
pub struct BarChart { /* private */ }

impl BarChart {
    /// Rows from top to bottom, in the order given.
    pub fn new(rows: impl IntoIterator<Item = BarRow>) -> Self;
    pub fn with_settings(self, settings: BarChartSettings) -> Self;
    /// The largest value, or `None` when no row has one above zero. The app
    /// asks this before it decides to draw at all.
    pub fn peak(&self) -> Option<f64>;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}
```

`build_bar`:

1. Return an empty string when `value` or `maximum` is missing or not above
   zero, or when `width` is 0.
2. `filled = clamp(value / maximum, 0, 1) * width`, `whole = floor(filled)`,
   `remainder = filled - whole`.
3. Draw `whole` full blocks. When `remainder > 0` and there is room, add one
   partial block of `clamp(ceil(remainder * 8), 1, 8)` eighths.

It returns no padding, so `cell_width` of the result is at most `width`.

A row is `label, one space, figure, one space, bar, note`. Labels are padded
on the right to the label column and figures on the left to the figure column,
where a column is the wider of its setting and its widest text. The space
before the bar is written even when the bar is empty.

With `Cells(width)`, the bars get
`min(bar_width, width - labels - figures - 2)` cells. Below 4 cells there are
no bars. Then each line, note included, is cut with `truncate_line`.

## Sparkline

```rust
/// One cell per value, scaled from zero to the largest. A missing value is a
/// blank cell. With `Cells(width)`, only the last `width` values are drawn,
/// and the scale is that of the values drawn.
pub fn build_sparkline(values: &[Option<f64>], width: WidthLimit) -> String;
```

The step is `clamp(round(value / maximum * 7), 0, 7)` into the eight blocks
from U+2581 to U+2588. When no value is above zero, every recorded value draws
the lowest block, so an all-zero series is a floor and not nothing. Scaling
from the smallest value is not offered: it turns 11, 12 and 13 into a crisis
and a recovery.

## Stripes

One row per period, each a strip of cells. Positions are fractions of the
row's own period, so a day of 23 or 25 hours fills its strip.

```rust
/// Where a mark falls, as fractions of the row's period from 0.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StripeSpan {
    /// Every cell whose middle is in `from..to`. For backgrounds.
    Band { from: f64, to: f64 },
    /// Every cell `from..to` touches. For things that lasted.
    Block { from: f64, to: f64 },
    /// The one cell that holds `at`. For things that happened.
    Tick { at: f64 },
}

/// A span and what it is. `Kind` is the app's own type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripeMark<Kind> { pub span: StripeSpan, pub kind: Kind }

/// What one cell of a strip shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StripeCell<Kind> {
    /// No mark covers it.
    Empty,
    /// The last mark that covers it.
    Marked(Kind),
    /// Past `elapsed`: it has not happened yet.
    Pending,
}

/// Places marks into cells. A later mark covers an earlier one, and
/// everything past `elapsed` is pending.
pub fn rasterize_stripe<Kind: Copy>(
    marks: &[StripeMark<Kind>],
    elapsed: Option<f64>,
    num_cells: u16,
) -> Vec<StripeCell<Kind>>;

/// How a mark is drawn in a [`StripeChart`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripeGlyph { pub symbol: char, pub paint: Paint }

#[derive(Debug, Clone, PartialEq)]
pub struct StripeRow { /* private */ }

impl StripeRow {
    pub fn new(label: impl Into<String>, marks: Vec<StripeMark<StripeGlyph>>) -> Self;
    /// The share of the period that has passed. Default: all of it.
    pub fn with_elapsed(self, elapsed: f64) -> Self;
    /// Text after the strip, aligned right.
    pub fn with_figure(self, figure: impl Into<String>) -> Self;
    /// One style for the whole row, in place of a style per piece.
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
}

/// A label above the strips, starting at the cell that holds `position`.
#[derive(Debug, Clone, PartialEq)]
pub struct StripeTick { pub position: f64, pub label: String }

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripeSettings {
    /// Cells per strip when there is room. Default 48, half an hour each for
    /// a day.
    pub num_cells: u16,
    /// A narrower strip has a multiple of this many cells. Default 12.
    pub cell_multiple: u16,
    /// Default 0.
    pub minimum_label_width: u16,
    /// Default 0.
    pub minimum_figure_width: u16,
    /// The character on each side of a strip. Default U+2502.
    pub border: char,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripeChart { /* private */ }

impl StripeChart {
    /// Rows from top to bottom, in the order given.
    pub fn new(rows: impl IntoIterator<Item = StripeRow>) -> Self;
    /// The labels of the ruler row. Without any there is no ruler.
    pub fn with_ruler(self, ticks: impl IntoIterator<Item = StripeTick>) -> Self;
    pub fn with_settings(self, settings: StripeSettings) -> Self;
    /// The ruler, then one line per row.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}
```

`rasterize_stripe`, with `n` cells and positions clamped to 0 through 1:

| Span | Cells |
| --- | --- |
| `Band` | Every `i` where `from <= (i + 0.5) / n < to` |
| `Block` | From `floor(from * n)` up to and not including `ceil(to * n)` |
| `Tick` | `min(floor(at * n), n - 1)` |
| `elapsed` | Pending from `ceil(elapsed * n)` on |

A span with a missing end, or whose `to` is before its `from`, is skipped.

Precedence is the order of the marks and nothing else. The app lists the
background first and what matters most last, so a feed during a sleep stays
visible.

Layout:

- A row is `label, border, strip, border, figure`. The ruler is the label
  column blank, one space, then the tick labels over the strip, muted.
- A tick label starts at `round(position * n)`. Later labels write over earlier
  ones, and characters past the last cell are dropped.
- Without a row paint, the label is `Accent`, each mark its own paint, the
  borders and empty cells `Muted`, the figure `Value`.
- With `Cells(width)`: use `num_cells` when the whole row fits. Otherwise the
  strip is the largest multiple of `cell_multiple` that fits. When that is
  zero the figures go, then the lines are cut.
- A symbol that is not one cell wide is drawn as `?`, so the strip keeps its
  length and a test catches it.

The legend is the app's line, since it names the app's marks.

## Columns

Vertical bars, one per period, with an optional average across them.

```rust
/// A period's label, in a long and a short form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnLabel { pub full: String, pub short: String }

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnChartSettings {
    /// Decimals of the scale's numbers. Default 1.
    pub num_scale_decimals: usize,
    /// The scale's column is at least this wide. Default 7.
    pub minimum_scale_width: u16,
    /// Default `Role::Accent`.
    pub bar_paint: Paint,
    /// Default `Role::Info`.
    pub average_paint: Paint,
    /// The scale's numbers and line. Default `Role::Accent`.
    pub scale_paint: Paint,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnChart { /* private */ }

impl ColumnChart {
    /// Oldest first. `None` keeps an empty slot for a missing period.
    pub fn new(values: impl IntoIterator<Item = Option<f64>>) -> Self;
    /// One label per value. Without any there is no label row.
    pub fn with_labels(self, labels: impl IntoIterator<Item = ColumnLabel>) -> Self;
    /// The app decides what the average covers.
    pub fn with_average(self, average: Option<f64>) -> Self;
    pub fn with_settings(self, settings: ColumnChartSettings) -> Self;
    /// The smallest size that draws: the scale's column plus two cells per
    /// value, and one row above the labels.
    pub fn minimum_size(&self) -> Size;
    pub fn fit(&self, size: Size) -> ChartFit;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}
```

With `n` values, a plot `w` cells wide and `h` rows high:

- **Scale.** `maximum` is the largest value, and never below 0.1. The average
  does not raise it. The first plot row is labelled with `maximum` and the
  last with `0`. With one plot row, `maximum` wins.
- **Slots.** Value `i` fills cells `i * w / n` up to and not including
  `(i + 1) * w / n - 1`, in whole-number division. The last cell of each slot
  stays blank, so bars never touch.
- **Bars.** In row `r` from the top, the fill is
  `clamp(value / maximum * h - (h - r - 1), 0, 1)`, and the glyph is
  `round(fill * 8)` eighths from the bottom. A value under a sixteenth of a row
  therefore draws nothing. Its missing neighbor looks the same, which is why
  the table beside a chart has the number.
- **Average.** Its row is `clamp(floor((1 - average / maximum) * h), 0, h - 1)`.
  Every cell of that row shows U+00B7, over bars too. The scale shows the
  average's own number on that row, in the average's paint, even when the row
  is the first or the last.
- **Over a bar**, the dot has the average's text color and keeps the bar's
  color as its background: the bar style's background when it has one, and its
  text color otherwise. Its cue without color is the dot itself, which breaks
  the solid bar, plus the number on the scale.
- **Labels.** Each is centered in its slot. The full form is used when it
  leaves at least one cell free, then the short form when it fits, then
  nothing.
- **Scale column.** The wider of the setting and the widest number, then
  U+2502.

## Line plot

Several series on one pair of axes, drawn with ASCII so a plot pasted into a
message keeps its shape.

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotPoint { pub x: f64, pub y: f64 }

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
pub struct PlotMarker { pub point: PlotPoint, pub symbol: char }

#[derive(Debug, Clone, PartialEq)]
pub struct PlotSeries { /* private */ }

impl PlotSeries {
    /// Points in order of `x`.
    pub fn new(points: Vec<PlotPoint>, pattern: PlotPattern, paint: impl Into<Paint>) -> Self;
    /// Nothing is drawn past this `x`: the line stops exactly there, between
    /// points if it has to, and later markers are left out.
    pub fn with_cutoff(self, x: f64) -> Self;
    pub fn with_markers(self, markers: Vec<PlotMarker>) -> Self;
}

/// A label under the plot, centered on `x`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotTick { pub x: f64, pub label: String }

#[derive(Debug, Clone, PartialEq)]
pub struct LinePlot { /* private */ }

impl LinePlot {
    /// Later series are drawn over earlier ones. The horizontal axis runs
    /// from 0 to `x_end`.
    pub fn new(series: Vec<PlotSeries>, x_end: f64) -> Self;
    /// Labels under the axis, in order of `x`.
    pub fn with_ticks(self, ticks: Vec<PlotTick>) -> Self;
    /// Text in a column of its own at the right, on the row where the last
    /// drawn point of `series_index` falls, in that series' paint.
    pub fn with_end_label(self, series_index: usize, text: impl Into<String>) -> Self;
    /// The columns the lines get out of `width`. An app asks before it picks
    /// how many ticks to make.
    pub fn plot_width(&self, width: u16) -> u16;
    pub fn fit(&self, size: Size) -> ChartFit;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}

/// The next 1, 2, 5 or 10 times a power of ten at or above `largest`, which
/// counts as at least 0.1.
pub fn axis_maximum_for(largest: f64) -> f64;

/// A curve through every sample that never passes above or below the two
/// samples it runs between, with `num_steps` points per interval.
pub fn smooth_curve(samples: &[PlotPoint], num_steps: u16) -> Vec<PlotPoint>;
```

### Layout

Columns, left to right: the value label aligned right, `|`, the lines, then
the end label's column. Rows, top to bottom: the grid, `+` and a run of `-`,
then the tick rows. Axes and ticks are `Muted`.

- The vertical maximum is `axis_maximum_for` the largest drawn `y` in any
  series, where points past a cutoff do not count.
- The first, middle (`rows / 2`) and last grid rows have a value,
  `maximum * (rows - row - 1) / (rows - 1)`, written with `quantity_to_text`.
- The value column is the widest of those three, at least 4, plus one.
- The end label's column is its text plus one leading space, and is blank on
  other rows. It keeps the number readable where curves lie on each other.
- The grid has `size.height - 1 - tick rows` rows.
- `fit` is `TooSmall` below 3 grid rows or 8 plot columns, and `NoData` when no
  series has a finite point at or before its cutoff.

### Lines

- A point is at column `round(clamp(x / x_end, 0, 1) * (columns - 1))` and row
  `round(clamp(1 - y / maximum, 0, 1) * (rows - 1))`. An `x_end` that is
  missing or below 1 counts as 1.
- A segment takes `max(columns apart, rows apart, 1)` steps, both ends
  included, rounding each cell. Its stroke is `|` when only the row changes,
  `-` when only the column changes, `/` when it rises and `\` when it falls.
- A series' first point is drawn as `-`, so a single point shows.
- `Dashed` leaves out cells where `(column + row) % 4 == 3`.
- A point that is not finite breaks the line. The next finite one starts again.
- Lines are drawn series by series, then markers series by series, so a marker
  is never under a line.

### Tick rows

Labels are placed first, last, then the rest in order, so both ends of the
axis are always on the first row.

1. The label starts at `clamp(center - width / 2, 0, columns - width)`, with
   `center` as for a point.
2. It goes on the first tick row where its cells and one cell on each side are
   blank.
3. When no row has room, a new row is added below, which takes one from the
   grid.
4. A label wider than the plot is left out.

### Smoothing

Piecewise cubic Hermite, with tangents from the weighted harmonic mean of the
slopes on both sides. With widths `a` before and `b` after a sample, and slopes
`p` before and `q` after:

- the tangent is 0 when `p` and `q` differ in sign or either is 0;
- otherwise it is `(3a + 3b) / ((2b + a) / p + (b + 2a) / q)`;
- the first and last samples take the slope of their only interval;
- each interval gives points at fractions `0/num_steps` to
  `(num_steps - 1)/num_steps`, clamped between its two samples, and the last
  sample is added at the end.

Samples that are not finite, or whose `x` is not above the one before, are
skipped. Zero or one sample comes back as it is. `num_steps` of 0 counts as 1.

## Data table

A table wider than the screen: a fixed first column, a window of columns under
grouped headers, and one selected cell.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableColumn { /* private */ }

impl TableColumn {
    /// The column is as wide as its heading or `minimum_width`, plus two
    /// cells for the brackets of a selection.
    pub fn new(heading: impl Into<String>, minimum_width: u16) -> Self;
    /// Neighbors with the same group share a heading above them.
    pub fn with_group(self, group: impl Into<String>) -> Self;
    /// A second level inside a group.
    pub fn with_subgroup(self, subgroup: impl Into<String>) -> Self;
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableRow { /* private */ }

impl TableRow {
    /// `None` is a missing value.
    pub fn new(label: impl Into<String>, cells: Vec<Option<String>>) -> Self;
    /// Default `Role::Value`.
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
    /// This row's cell in the selected column. Default `Role::Accent`.
    pub fn with_selected_paint(self, paint: impl Into<Paint>) -> Self;
}

#[derive(Debug, Clone, PartialEq)]
pub struct DataTable { /* private */ }

impl DataTable {
    pub fn new(columns: Vec<TableColumn>, rows: Vec<TableRow>) -> Self;
    /// The heading of the first column, and the least width it takes.
    pub fn with_label_column(self, heading: impl Into<String>, minimum_width: u16) -> Self;
    /// Lines below the rows, wrapped to the width, that scroll with them.
    pub fn with_notes(self, notes: Vec<Line<'static>>) -> Self;
    /// The whole table with nothing selected. `Cells` shows the columns that
    /// fit, from the first. Notes are left out.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    /// The table as it is being browsed.
    pub fn browse<'a>(&'a self, state: &'a DataTableState) -> BrowsedTable<'a>;
    /// A stateful widget that fits its state and then draws `browse`.
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}

#[derive(Debug, Clone, Copy)]
pub struct BrowsedTable<'a> { /* private */ }

impl BrowsedTable<'_> {
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}
```

### State and motions

```rust
/// Where a reader is in a [`DataTable`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DataTableState { /* private */ }

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataTableMotion {
    PreviousRow, NextRow, FirstRow, LastRow, PageUp, PageDown,
    PreviousColumn, NextColumn, FirstColumn, LastColumn,
    /// The edges of what is on screen, which never move the window.
    FirstVisibleColumn, LastVisibleColumn,
    Activate,
}

#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataTableOutcome {
    /// The table has no cells.
    Ignored,
    Consumed,
    /// `Activate` on a cell: positions in the rows and columns the app gave.
    Activated { row: usize, column: usize },
}

impl DataTableState {
    pub fn new() -> Self;
    pub fn apply(&mut self, motion: DataTableMotion) -> DataTableOutcome;
    /// Fits the state to the table and size about to be drawn. The widget
    /// does it. An app that prints lines itself calls it before each draw.
    pub fn fit(&mut self, table: &DataTable, size: Size);
    pub fn selected_row(&self) -> usize;
    pub fn selected_column(&self) -> usize;
    /// The columns of the last fit.
    pub fn visible_columns(&self) -> Range<usize>;
    /// The first body line shown, and the largest it can be.
    pub fn scroll_position(&self) -> (usize, usize);
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
}
```

- Motions stop at the ends. None wraps.
- `NextRow` on the last row scrolls one line on, so the notes can be read.
  `PreviousRow` scrolls back until the selected row is at the top or below,
  and only then moves the selection. Any other row motion scrolls just enough
  to show the selected row.
- `PageUp`, `PageDown` and `scroll_by` move the view and not the selection.
- `FirstRow` and `LastRow` also scroll to the start and the end.
- `BrowsedTable::to_lines` fits a copy of the state, so it is a function of its
  arguments and draws the same with or without a `fit` before it. `fit` is what
  remembers the window for the next motion.

`fit`, in order: clamp the selection to the table, find the column window,
count body lines (rows plus wrapped notes), set the page, and clamp the scroll.
When the page changed since the last fit and the selected row was not scrolled
past, it is brought back into view.

### Column window

The label column's width is the wider of its minimum and its widest label.
`first` is the first visible column of the last fit.

1. Start at `min(first, selected)`.
2. While the columns from start through the selected one do not fit, move the
   start one to the right.
3. Extend the end while one more column fits.

So the window stays put while the selection moves inside it, in either
direction, and moves only when the selection passes an edge. One column is
always visible. When it alone is too wide, its cells and heading are trimmed,
then cut with an ellipsis that keeps a closing bracket.

### Cells and headers

The gap before column `i` depends on the column before it in the table, not in
the window, and has a width of 3 or 2:

| Before column `i` | Leaf headings and subgroups | Groups and data rows |
| --- | --- | --- |
| It is the first, or its group differs from its neighbor's | space, U+2502, space | the same |
| Only its subgroup differs | space, U+2502 | two spaces |
| Neither | two spaces | two spaces |

- Up to three header rows: groups, subgroups, leaf headings. A level nobody
  uses has no row. Neighbors with the same text at a level, inside one group,
  become one heading centered over their columns and gaps, cut to that width.
- Headings and cells are aligned right, labels left. A missing cell, or one the
  row does not have, is `MISSING`. Extra cells are ignored.
- Header rows are `Heading`, and the selected leaf heading is `Prompt`.
- The selected cell and the selected heading are in brackets, which is the cue
  without color. Row markers, such as one for an unfinished day, are part of
  the app's label.
- Below four rows of height, the header gives way so that a data row shows:
  the subgroup row goes first, then groups, then leaf headings.

### Sharing the height with a chart

```rust
/// How a table and the chart below it share a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableChartSplit { pub num_body_rows: u16, pub num_gap_rows: u16, pub num_chart_rows: u16 }

/// `num_fixed_rows` is everything else in the panel: titles, table headers
/// and hints. `num_body_lines` is what the table would show if it could.
pub fn split_table_and_chart(
    panel_height: u16,
    num_fixed_rows: u16,
    num_body_lines: usize,
) -> TableChartSplit;
```

The gap is 1 from a panel height of 10 up, and 0 below. Of the rows left, the
chart keeps `clamp(panel_height / 3, 4, 9)` or all but one, whichever is less.
The table takes what it needs of the rest, and the chart gets whatever the
table does not use. A nine-row panel still shows one data row and a chart.

## Record table

A box-drawn table for a receipt or a status, which becomes stacked records
when it does not fit.

```rust
/// What labels a value in the stacked form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StackedLabels {
    /// `Header: value`, one line per column.
    #[default]
    Headers,
    /// `first cell: second cell`, for a table of names and values.
    FirstColumn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordTable { /* private */ }

impl RecordTable {
    pub fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self;
    pub fn with_title(self, title: impl Into<String>) -> Self;
    /// The line shown under a table with no rows. Default: none.
    pub fn with_empty_text(self, text: impl Into<String>) -> Self;
    pub fn with_stacked_labels(self, labels: StackedLabels) -> Self;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}
```

**Boxed.** The title and a blank line, a top border, the headers, a border,
one line per row, a bottom border, the empty text. Each cell has one space on
both sides and is padded to its column's widest text. The title is `Heading`,
borders are `Muted`, the header line `Accent`, rows `Value`, each line in one
paint. Missing cells are blank and extra ones ignored.

**Stacked** when any boxed line, the title included, is wider than the limit.
`Natural` is always boxed. The title is wrapped, then each row is a blank line
followed by its labelled values, each wrapped with `wrap_line`. A row's missing
cells are left out. `FirstColumn` applies to rows of two cells, and other rows
fall back to `Headers`.

No text is lost in either form: a value wraps, and is never cut.

## Glyphs

| Glyphs | Used for | Measured |
| --- | --- | --- |
| U+2588, U+258F, U+258D, U+258C, U+258A | Bars | Yes, one cell in all 13 configurations |
| U+258E, U+258B, U+2589 | The other three horizontal eighths | **No** |
| U+2581 to U+2587 | Sparklines and columns | **No** |
| U+2500, U+2502, U+250C, U+251C, U+2514 | Borders and separators | Yes |
| U+252C, U+2510, U+253C, U+2524, U+2534, U+2518 | The rest of the box | **No** |
| U+00B7, U+2026 | The average, truncation | Yes |
| U+2014 | A missing value | **No** |
| ASCII | The plot | Yes |

Seventeen code points have no width sample yet. They get one in the capability
probe, and a value in every file of `rig/expected`, before this crate draws
them. A glyph that turns out not to be one cell everywhere is replaced here
first: vertical eighths by U+2588 at whole rows, a tee or corner by the
measured ones, the missing value by `-`.

A test runs `find_unmeasured_glyph` over every constant in `glyph.rs`. Symbols
an app passes to stripes and markers are the app's to check with the same
function.

## Recipes

`docs/recipes.md` in the crate, included as rustdoc and compiled as tests.
Documentation, not parts, because each is a few lines and all wording.

| Recipe | Shows |
| --- | --- |
| Big facts | One line per fact: a label padded to 14 in `Accent`, a value padded to 16 in `Value` and bold, a note in `Muted` |
| Table above a sparkline | A vertical split of `Min(6)` and `Length(3)`, ratatui's `Table` above ratatui's `Sparkline`, and when to use `build_sparkline` instead |
| Numbered log | Lines from the scroll offset, numbered from 1, with "n of m" in the panel title and a sentence when it is empty |
| Table with a chart | `split_table_and_chart`, `DataTable` and `ColumnChart` for the selected column in one panel |
| Trend report | `BarChart`, an average line and `build_sparkline` for printed output |
| Version modal | An area of at most 64 by 12 centered and clamped to the terminal, `Clear`, a bordered block, centered lines for installed, latest, status and reason, and a `Selected` close button. The status is a word as well as a color. |

## First adoption: huckleberry-cli

### What stays in the app

The metric catalog (`TrendMetric`, `COLUMNS`), figures and reference ranges,
volumes, durations, clocks, dates and ages, DST wording, which days an average
covers, every title, legend, note and hint, and the choice between the
terminal text and the machine payload.

### `m5-huckleberry-text-charts`

| Replaces | With |
| --- | --- |
| `bar`, `sparkline`, `pad`, `pad_left`, `MISSING` in `src/render/format.rs` | `format`, `build_bar`, `build_sparkline` |
| Bar rows in `src/render/trends.rs` | `BarChart` |
| `cells`, `ruler` and the strip drawing in `src/render/stripes.rs`, and the stripe rows of `src/dashboard/draw/panels.rs` | `rasterize_stripe` over the app's own `Cell`, `StripeChart` |
| `table` and `table_with_width` in `src/render/output.rs` | `RecordTable` |

Functions `tests/public_api.rs` names stay as thin wrappers. `Cell` keeps its
glyphs and colors and becomes the marks' kind.

Output that is not a terminal stays the same byte for byte, given plain lines
from `Natural`:

| Output | Settings that keep it |
| --- | --- |
| `h trends` | `bar_width` 34, label 11, figure 8. The app's note carries its two leading spaces. The space before an empty bar stays. |
| `h stripes` | 48 cells, label 11, figure 8, the default border. Ticks at `rem_euclid(hour - opening hour, 24) / 24`, in the order 0, 6, 12, 18. |
| Receipts | Headers as they are, `with_empty_text("Nothing to show.")`, and `FirstColumn` for Detail and Value tables |

The one exception is text with a character cluster that terminals disagree on,
which the text width policy rewrites. Marks for one stripe row, in order: the
two night bands, sleep blocks, diaper ticks, feed ticks, then `with_elapsed` for
an unfinished day.

The dashboard uses the same chart with a blank border and a paint per mark. Its
hours are now aligned to the right, and nothing else moves.

### `m5-huckleberry-plots`

| Replaces | With |
| --- | --- |
| `plot`, `paint_cells`, `bar_row`, `day_labels` in `src/render/summary/chart.rs` | `ColumnChart`. The app keeps the title row, the legend from height 5 up, and both messages, chosen by `fit`. |
| `src/render/summary/comparison/plot.rs` and `axis.rs` | `LinePlot`: average dotted, selected day dashed, today solid, each with its cutoff, `o` and `x` markers, the average as the end label |
| `smooth` in `src/domain/cumulative/interpolation.rs` | `smooth_curve(samples, 15)`, called where the plot is built. The domain keeps its quarter-hour means. |

The app asks `plot_width` and then makes its ticks: every hour for a day or
night period, otherwise 4 divisions from 48 columns up and 2 below. Its own
rule that a comparison needs 28 columns stays. `h summary --curve` prints the
plot at 100 by 28 as before. One thing changes: a middle axis number wider than
the top one used to push its row out by a cell, and no longer does.

### `m5-huckleberry-data-table`

| Replaces | With |
| --- | --- |
| Header, separator and joining code in `src/render/summary/columns.rs` | `DataTable`, built from `COLUMNS` |
| Window, clipping and body code in `src/render/summary/view.rs` | `browse`, `fit`, `split_table_and_chart` |
| Movement in `src/render/summary/view/state.rs` | `DataTableState`. The app keeps its key map, which now yields motions, and its comparison overlay, opened by `Activated`. |

`h summary` without a terminal prints `to_lines(Natural)` and stays the same
byte for byte: label column 11 with the heading `day`, minimum widths of 8 for
durations and 5 for the rest. In a narrow panel, notes now wrap at spaces, and
separators take their row's color.

Tests for helpers the crate now owns move here with their cases. Tests of
wording, catalog, tones and panel composition stay in the app.

## Test plan

Layers 1 and 2. There is no example program, since nothing reads or writes a
terminal.

| Area | Cases |
| --- | --- |
| Every part | Widget and lines draw the same cells, in all four palettes. Every size from 0 by 0 to 40 by 12 stays inside its box and does not panic. No data, one value, all missing, NaN and both infinities. CJK, combining marks and emoji in labels. Equal styles share a span. |
| Bars | Full, half, sliver, over the maximum, zero value, zero maximum, zero width, floating remainders |
| Sparkline | From zero and not from the minimum, a flat zero floor, a gap, the last values when narrow |
| Stripes | Every span kind at both edges, precedence by order, elapsed at 0, inside a cell and 1, a ruler that opens at 20:00, a cut label, narrow steps |
| Columns | Slots never touch, a missing slot, the average on every column, at both edges of the scale and over a partial cell, label forms by slot width |
| Plot | Vertical steps stay vertical, a cutoff between points, falling strokes, each pattern without color, markers over lines, coinciding series with a readable end label, maxima at 0, 0.1, 1, 2, 5, 10 and just above each, hourly ticks that stagger, both ends on the first row |
| Smoothing | Passes through samples, stays between neighbors when rising, falling and flat, uneven spacing, repeated `x` |
| Data table | Every column reachable at 32, 80 and 120 cells, the window still when the selection turns back, visible-edge motions, one oversized column, header levels at every window edge, a shrinking panel, scrolling into notes and back, the height split at 6 to 40 rows |
| Record table | Alignment with wide text, a title that forces stacking, both label forms, long words, uneven rows, control characters |
| Glyphs | Every constant passes the glyph check |
| Dependencies | `cargo tree` shows no crossterm among the crate's direct dependencies, and no emulator, async runtime or parser anywhere |

Golden text in the crate's tests uses invented data, never an app's.

## Decisions made in this spec

| Decision | Alternative rejected | Why |
| --- | --- | --- |
| Pieces take a `Paint`: a role or the app's own style | Roles only | The adopting app has roles for averages and bars that the toolkit does not, with a value per palette |
| The table takes motions | `handle_key` with a default map | It would add crossterm to a crate that has none, and the app's one-handed map is its own. M10's `MotionTable` binds keys to `DataTableMotion`. |
| A fixed-size chart that cannot draw returns blank lines and says why through `fit` | A built-in message | Wording is the app's |
| `rasterize_stripe` is generic over the mark's kind | Glyphs only | The app's tests assert what a cell means, not how it looks |
| Precedence is the order of marks | A priority number per mark | One rule that a reader sees in the call |
| The static table and the browsed one are two calls | An optional state argument | Each keeps the shared `to_lines` signature |
| Ticks and end labels are the app's text | Time axes in the crate | Days of 23 and 25 hours need the app's calendar |
| The plot is ASCII | Braille | A plot is pasted into messages, and patterns must survive without color |
| Smoothing lives here | In the app's domain code | It shapes a drawing. The means it starts from are the domain's. |
| `StackedLabels` instead of recognizing headers named Detail and Value | The app's string comparison | Wording must not steer layout |

## Open questions

1. **Should a tiny positive value always show in a column?** `build_bar`
   guarantees one eighth, and columns round to nothing below a sixteenth of a
   row. *Recommendation: keep the app's rounding for its adoption.* Changing it
   later touches one line and one test.
2. **When are the seventeen glyphs measured?** *Recommendation: with the glyph
   allowlist in `m4-style`*, so this crate never waits for a terminal run.
3. **Does the data table need mouse areas?** No app clicks in it today.
   *Recommendation: wait for one.* A `mouse` feature only adds items.
