# `m5-huckleberry-text-charts` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** The bars and sparkline of `h trends`, the strips of `h stripes` and of
the dashboard, and the receipt table of huckleberry-cli are drawn by the
toolkit, and what they print into a pipe does not change by a byte.

**Architecture:** The app keeps its metrics, figures and wording, and hands
them to `BarChart`, `StripeChart` and `RecordTable`. A part gives back styled
lines. `Theme::paint_line` turns such a line into what this tool prints, and a
panel draws it as it is.

**Tech Stack:** Rust edition 2024, ratatui 0.30, and `avandar-tui-kit` with
features `charts`, `term` and `widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M5](../specs/roadmap.md#m5-avandar-tui-charts),
[format](../specs/avandar-tui-charts.md#format),
[bars](../specs/avandar-tui-charts.md#bars),
[sparkline](../specs/avandar-tui-charts.md#sparkline),
[stripes](../specs/avandar-tui-charts.md#stripes),
[record table](../specs/avandar-tui-charts.md#record-table) and
[the adoption](../specs/avandar-tui-charts.md#m5-huckleberry-text-charts).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m5-charts-tables`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && grep -n '^charts' "$TOOLKIT/crates/avandar-tui-kit/Cargo.toml"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | One line that starts with `charts = [` |
| `m4-huckleberry-theme`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/theme.rs \| grep -c "pub fn from_background"` | `1` |
| The app passes at its base | `git switch -c feat/toolkit-text-charts origin/feat/toolkit && cargo test --locked` | 1,479 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

Verify the checkout **before** pinning it. Require one passing ATK-42
boundary test and the umbrella drawing test with only `charts` enabled.
The next two adoptions keep this revision. Check the two markers measured
at the end of `m3-term-labs` against the [glyph rules](../widgets.md#glyphs)
at this exact pin. Require the widget list, both code points and one cell
in all thirteen configurations. Missing proof blocks adoption. On a
different width, stop for a decision. Keep the printed markers, legend
and piped bytes intact.

```sh
(cd "$TOOLKIT" && python3 - <<'PY'
import json
from pathlib import Path

samples = json.loads(Path("rig/width-samples.json").read_text())
files = sorted(Path("rig/expected").glob("*.json"))
assert len(files) == 13
glyphs = Path("crates/avandar-tui-widgets/src/style/glyph.rs").read_text()
for point in ("25BC", "25E6"):
    sample, = [s for s in samples if s["code_points"] == [point]]
    assert sample["category"] == "toolkit_glyph"
    assert chr(int(point, 16)) in glyphs
    for path in files:
        widths = json.loads(path.read_text())["widths"]["samples"]
        assert widths[sample["name"]] == 1, (point, path)
PY
) || exit 1
```

```sh
git -C "$TOOLKIT" grep -n 'fn average_dots_follow_exact_boundaries' -- crates/avandar-tui-charts/tests &&
  (cd "$TOOLKIT" && unset RUSTUP_TOOLCHAIN CARGO_TARGET_DIR &&
    cargo test --locked -p avandar-tui-charts --test parts average_dots_follow_exact_boundaries &&
    cargo test --locked -p avandar-tui-kit --no-default-features --features charts --test charts &&
    cargo test --locked -p avandar-tui-widgets --test measured_glyphs)
```

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `charts` has the items under [Consumes](#consumes) at its root | `$TOOLKIT/crates/avandar-tui-charts/src/lib.rs` | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `WidthLimit` is `Copy`, and `widgets::style` re-exports it | `$TOOLKIT/crates/avandar-tui-widgets/src/style/mod.rs` | Import it from `style::width`. |
| The app's `Theme` holds the toolkit's in a field named `shared`, and `paint_styled` writes one run of escape codes | `grep -n "shared: style::Theme\|pub fn paint_styled" src/theme.rs` | Use the names that are there. |
| `tests/support/piped_output.py` exists | `ls tests/support` | It belongs to `m4-huckleberry-width`: finish that first. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::charts
pub const MISSING: &str;
pub fn pad_to_width(text: &str, width: usize, alignment: HorizontalAlignment) -> String;
pub fn build_sparkline(values: &[Option<f64>], width: WidthLimit) -> String;

pub struct BarChartSettings { pub bar_width: u16, pub minimum_label_width: u16, pub minimum_figure_width: u16 }
impl BarRow {
    pub fn new(label: impl Into<String>, value: Option<f64>, figure: impl Into<String>) -> Self;
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
    pub fn with_note(self, note: impl Into<String>) -> Self;
}
impl BarChart {
    pub fn new(rows: impl IntoIterator<Item = BarRow>) -> Self;
    pub fn with_settings(self, settings: BarChartSettings) -> Self;
    pub fn peak(&self) -> Option<f64>;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

pub enum StripeSpan { Band { from: f64, to: f64 }, Block { from: f64, to: f64 }, Tick { at: f64 } }
pub struct StripeMark<Kind> { pub span: StripeSpan, pub kind: Kind }
pub enum StripeCell<Kind> { Empty, Marked(Kind), Pending }
pub fn rasterize_stripe<Kind: Copy>(marks: &[StripeMark<Kind>], elapsed: Option<f64>, num_cells: u16) -> Vec<StripeCell<Kind>>;
pub struct StripeGlyph { pub symbol: char, pub paint: Paint }
pub struct StripeTick { pub position: f64, pub label: String }
pub struct StripeSettings { pub num_cells: u16, pub cell_multiple: u16, pub minimum_label_width: u16, pub minimum_figure_width: u16, pub border: char }
impl StripeRow {
    pub fn new(label: impl Into<String>, marks: Vec<StripeMark<StripeGlyph>>) -> Self;
    pub fn with_elapsed(self, elapsed: f64) -> Self;
    pub fn with_figure(self, figure: impl Into<String>) -> Self;
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
}
impl StripeChart {
    pub fn new(rows: impl IntoIterator<Item = StripeRow>) -> Self;
    pub fn with_ruler(self, ticks: impl IntoIterator<Item = StripeTick>) -> Self;
    pub fn with_settings(self, settings: StripeSettings) -> Self;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

pub enum StackedLabels { Headers, FirstColumn }
impl RecordTable {
    pub fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self;
    pub fn with_title(self, title: impl Into<String>) -> Self;
    pub fn with_empty_text(self, text: impl Into<String>) -> Self;
    pub fn with_stacked_labels(self, labels: StackedLabels) -> Self;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}
```

### Produces

```rust
// src/theme.rs
impl Theme {
    pub const fn shared(self) -> style::Theme;            // what a part draws with
    pub fn paint_line(self, line: &Line<'_>) -> String;   // what this tool prints
}
// src/render/stripes.rs, beside `cells`, `lines`, `Cell` and `CELLS`
pub const LEGEND: &str;
pub fn create_row(day: &StripeRow, to_paint: impl Fn(Cell) -> Paint) -> charts::StripeRow;
pub fn create_chart(days: &[StripeRow], settings: StripeSettings, to_row: impl Fn(&StripeRow) -> charts::StripeRow) -> StripeChart;
pub fn total_asleep(row: &StripeRow) -> f64;
```

`render::format::{pad, pad_left, MISSING}`, `render::trends::lines`,
`render::stripes::{cells, lines}` and `render::output::table_with_width` keep
their signatures. Gone: `render::format::{bar, sparkline}`,
`render::stripes::ruler` and `render::output::table`.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | change | The feature `charts`, and the toolkit's current commit |
| `src/theme.rs` | change | The way from a drawn line to a printed one |
| `src/render/format.rs` | change | Without bars and sparklines, and padding is one call |
| `src/render/trends.rs` | change | The metrics, and the chart as `BarChart` |
| `src/render/stripes.rs` | change | What a day has on it, in which order, and the chart as `StripeChart` |
| `src/dashboard/draw/panels.rs`, `src/dashboard/draw/mod.rs` | change | The same strips in a panel, and their tests |
| `src/render/output.rs`, `tests/friendly_output.rs` | change | Receipts as `RecordTable` |
| `docs/architecture.md`, `docs/dashboards.md`, `docs/decisions.md` | change | What the toolkit draws and what stays here |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Format helpers: eighth-block bars, sparkline from zero | `build_bar`, `build_sparkline`. Their eight tests have their cases in the crate and go away here. Durations, volumes, clocks and ages stay. |
| Timeline stripes, one row per period | `rasterize_stripe` and `StripeChart`. `Cell` stays as what a mark means. |
| Horizontal bars over time | `BarChart` |
| Receipt table with a stacked fallback | `RecordTable` |
| Dashboard panel recipes | They stay: the crate documents them and has no part for them |

## Rules for this slice

- **Output that is not a terminal keeps its bytes.** Task 1 records them in two
  tests before anything changes, and Finish compares both builds.
- A receipt in a pipe is the command's own `key=value` payload. It never goes
  through the table.
- The metric catalog in `src/render/trends.rs` stays, and so does every word.
- `src/render/summary/` is not touched: the next two slices replace its parts.

---

### Task 1: What the charts print is recorded

**Files:**

- Change: `src/render/trends.rs`, `src/render/stripes.rs`

- [ ] **Step 1: Write down what both print today**

In `src/render/trends.rs`, replace:

```rust
    }

    #[test]
    fn an_empty_window_says_so_rather_than_drawing_a_flat_chart() {
```

with:

```rust
    }

    /// Scripts read this, so its bytes do not change.
    #[test]
    fn a_chart_in_a_pipe_is_byte_for_byte_what_it_always_was() {
        let mut data = dataset();
        data.feeds = vec![
            bottle(AFTERNOON - 3_600.0, 100.0),
            bottle(AFTERNOON - 2.0 * 86_400.0, 300.0),
        ];
        let expected = [
            "Milk by bottle",
            "",
            "Sat 20 Sep    300 ml ██████████████████████████████████",
            "Sun 21 Sep      0 ml ",
            "Mon 22 Sep    100 ml ███████████▍  (today, still going)",
            "",
            "average 300 ml · peak 300 ml",
            "            █▁▃",
        ];
        assert_eq!(chart(&data, TrendMetric::Milk), expected.join("\n"));
    }

    #[test]
    fn an_empty_window_says_so_rather_than_drawing_a_flat_chart() {
```

In `src/render/stripes.rs`, replace:

```rust
    }

    #[test]
    fn a_strip_is_always_the_full_width() {
```

with:

```rust
    }

    /// Scripts read this, so its bytes do not change.
    #[test]
    fn a_chart_in_a_pipe_is_byte_for_byte_what_it_always_was() {
        let mut data = dataset();
        data.sleep = vec![
            sleep(AFTERNOON - 90_000.0, 34_000.0),
            sleep(AFTERNOON - 7_200.0, 3_600.0),
        ];
        data.feeds = vec![
            bottle(AFTERNOON - 80_000.0, 90.0),
            bottle(AFTERNOON - 3_600.0, 90.0),
        ];
        data.diapers = vec![diaper(AFTERNOON - 70_000.0, true, false)];
        let drawn = lines(&rows(&data, 3), Theme::dark(false)).join("\n");
        let expected = [
            "Where sleep lands",
            "",
            "                    00          06          12          18  ",
            "Sat 20 Sep │······················                          │       \u{2014}",
            "Sun 21 Sep │······················            █████▼█████◦██│  6h 59m",
            "Mon 22 Sep │█████·················          ██▼             │  3h 26m",
            "",
            "            █ asleep   ▼ feed   ◦ diaper   · night",
        ];
        assert_eq!(drawn, expected.join("\n"));
    }

    #[test]
    fn a_strip_is_always_the_full_width() {
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib byte_for_byte`

Expected: PASS, 3 tests: these two, and the one for the columns of a list.
Nothing has changed yet: the two hold the output still while everything under it
moves.

- [ ] **Step 3: Commit**

```sh
git add src/render/trends.rs src/render/stripes.rs
git commit -m "test: record what trends and stripes print"
```

### Task 2: Bars and the sparkline

**Files:**

- Change: `Cargo.toml`, `Cargo.lock`, `src/theme.rs`, `src/render/format.rs`,
  `src/render/trends.rs`

- [ ] **Step 1: Turn on `charts` and move the pin**

Run:

```sh
perl -pi -e 's/features = \["term", "widgets"\]/features = ["charts", "term", "widgets"]/ if /^avandar-tui-kit = /' Cargo.toml
TOOLKIT_REV="$(git -C "$TOOLKIT" rev-parse HEAD)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo check
git diff --stat
```

Expected: `Cargo.toml` and `Cargo.lock` changed, and `git diff Cargo.lock` adds
`avandar-tui-charts` and moves no package that is not the toolkit's.

- [ ] **Step 2: Write the failing test**

In `src/theme.rs`, replace:

```rust
    #[test]
    fn an_error_line_labels_the_message() {
```

with:

```rust
    #[test]
    fn a_line_a_part_drew_is_painted_span_by_span() {
        use ratatui::text::Span;
        let line = Line::from(vec![
            Span::styled("10 ml", Theme::dark(true).style(Tone::Value)),
            Span::raw(" "),
        ]);
        assert_eq!(Theme::dark(true).paint_line(&line), "\x1b[97m10 ml\x1b[0m ");
        assert_eq!(Theme::dark(false).paint_line(&line), "10 ml ");
    }

    #[test]
    fn an_error_line_labels_the_message() {
```

- [ ] **Step 3: Run it**

Run: `cargo test --lib theme::`

Expected: FAIL. It does not compile: `no method named 'paint_line' found for
struct 'theme::Theme'`.

- [ ] **Step 4: Print a line that a part drew**

In `src/theme.rs`, replace:

```rust
use ratatui::style::{Color, Modifier, Style};
```

with:

```rust
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
```

In `src/theme.rs`, replace:

```rust

    /// How a role looks.
```

with:

```rust

    /// The same theme, for a part of the toolkit that draws with it.
    #[must_use]
    pub const fn shared(self) -> style::Theme {
        self.shared
    }

    /// How a role looks.
```

In `src/theme.rs`, replace:

```rust
            text.to_owned()
        }
    }
```

with:

```rust
            text.to_owned()
        }
    }

    /// A line that a part of the toolkit drew, with each span in its own
    /// escape sequence, or as plain text when color is off.
    #[must_use]
    pub fn paint_line(self, line: &Line<'_>) -> String {
        if !self.has_escapes {
            return line.to_string();
        }
        let spans = line.spans.iter();
        spans
            .map(|span| paint_styled(span.style, &span.content))
            .collect()
    }
```

- [ ] **Step 5: Draw the bars with the toolkit**

`pad` and `pad_left` stay as one call each, because twenty places read better
with them. The dash for a missing value is the crate's now. Run:

```sh
perl -pi -e 's/^pub const MISSING: &str = .*$/pub use avandar_tui_kit::charts::MISSING;/' src/render/format.rs
grep -n "MISSING;" src/render/format.rs
```

Expected: one line, `pub use avandar_tui_kit::charts::MISSING;`. Then:

In `src/render/format.rs`, replace:

```rust
//! Two conventions run through it. A quantity nobody recorded prints as a
```

with:

```rust
//! One convention runs through it. A quantity nobody recorded prints as a
```

In `src/render/format.rs`, replace:

```rust
//! about the record. And every bar is drawn out of Unicode blocks at eighth
//! resolution, so a difference of a few percent is visible in a character cell
//! instead of rounding away.
```

with:

```rust
//! about the record. Bars, sparklines and the dash itself are the
//! `avandar-tui-kit` crate's.
```

In `src/render/format.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width, wrap_line_with_indent};
```

with:

```rust

use avandar_tui_kit::charts::pad_to_width;
use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width, wrap_line_with_indent};
```

In `src/render/format.rs`, replace:

```rust
use jiff::civil::Date;
```

with:

```rust
use jiff::civil::Date;
use ratatui::layout::HorizontalAlignment;
```

In `src/render/format.rs`, delete:

```rust
/// The eighth-resolution blocks a bar is drawn from.
const EIGHTHS: [char; 8] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];

/// A horizontal bar `width` cells wide, filled in proportion to `value/max`.
///
/// Partial cells are drawn at eighth resolution so two days that differ by a
/// few percent look different, which a whole-cell bar at this width would not
/// manage. A value of zero draws nothing at all rather than a stub, because a
/// stub reads as a small amount.
#[must_use]
pub fn bar(value: f64, max: f64, width: usize) -> String {
    let positive = |number: f64| number.partial_cmp(&0.0) == Some(core::cmp::Ordering::Greater);
    if !positive(value) || !positive(max) || width == 0 {
        return String::new();
    }
    let filled = (value / max).clamp(0.0, 1.0) * width as f64;
    let whole = filled.floor() as usize;
    let remainder = filled - whole as f64;
    let mut drawn: String = EIGHTHS[7].to_string().repeat(whole.min(width));
    if whole < width && remainder > 0.0 {
        let eighth = ((remainder * 8.0).ceil() as usize).clamp(1, 8);
        drawn.push(EIGHTHS[eighth - 1]);
    }
    drawn
}

/// The blocks a sparkline is drawn from, lowest to highest.
const SPARKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// A one-line chart of a series.
///
/// Scaled from zero rather than from the minimum, because a series of daily
/// totals is a quantity and not a deviation: scaling from the minimum would
/// make 11, 12 and 13 wet diapers look like a crisis and a recovery.
#[must_use]
pub fn sparkline(values: &[f64]) -> String {
    let max = values.iter().copied().fold(0.0_f64, f64::max);
    if max <= 0.0 {
        return SPARKS[0].to_string().repeat(values.len());
    }
    values
        .iter()
        .map(|value| {
            let step = ((value / max) * 7.0).round().clamp(0.0, 7.0) as usize;
            SPARKS[step]
        })
        .collect()
}

```

In `src/render/format.rs`, replace:

```rust
    format!("{text}{}", missing_cells(text, width))
```

with:

```rust
    pad_to_width(text, width, HorizontalAlignment::Left)
```

In `src/render/format.rs`, replace:

```rust
    format!("{}{text}", missing_cells(text, width))
}

fn missing_cells(text: &str, width: usize) -> String {
    " ".repeat(width.saturating_sub(cell_width(text)))
```

with:

```rust
    pad_to_width(text, width, HorizontalAlignment::Right)
```

In `src/render/format.rs`, delete:

```rust
mod charts {
    use super::*;

    #[test]
    fn a_full_bar_fills_the_width() {
        assert_eq!(bar(10.0, 10.0, 5).chars().count(), 5);
        assert!(bar(10.0, 10.0, 5).chars().all(|cell| cell == '█'));
    }

    #[test]
    fn a_half_bar_fills_half_the_width() {
        assert_eq!(
            bar(5.0, 10.0, 10)
                .chars()
                .filter(|cell| *cell == '█')
                .count(),
            5
        );
    }

    #[test]
    fn nothing_draws_nothing_rather_than_a_stub_that_reads_as_a_little() {
        assert_eq!(bar(0.0, 10.0, 10), "");
        assert_eq!(bar(5.0, 0.0, 10), "");
        assert_eq!(bar(5.0, 10.0, 0), "");
    }

    #[test]
    fn a_small_value_still_shows_as_a_partial_cell() {
        let sliver = bar(1.0, 100.0, 10);
        assert_eq!(sliver.chars().count(), 1, "one partial cell: {sliver}");
        assert_ne!(sliver, "█");
    }

    #[test]
    fn a_bar_never_runs_past_its_width() {
        assert_eq!(bar(1000.0, 10.0, 8).chars().count(), 8);
    }

    #[test]
    fn a_sparkline_has_one_cell_per_value() {
        assert_eq!(sparkline(&[1.0, 2.0, 3.0]).chars().count(), 3);
    }

    #[test]
    fn a_sparkline_is_scaled_from_zero_not_from_its_own_minimum() {
        // Three values a few percent apart should look alike, not like a
        // cliff, because a daily total is a quantity and not a deviation.
        let drawn = sparkline(&[11.0, 12.0, 13.0]);
        let steps: Vec<char> = drawn.chars().collect();
        assert_eq!(steps[2], '█');
        assert!(steps[0] >= '▅', "the lowest should still be high: {drawn}");
    }

    #[test]
    fn a_flat_zero_series_draws_a_floor_rather_than_nothing() {
        assert_eq!(sparkline(&[0.0, 0.0, 0.0]), "▁▁▁");
    }
}

#[cfg(test)]
```

In `src/render/trends.rs`, replace:

```rust
use crate::cli::{TrendMetric, Units};
use crate::domain::summaries::{self, DaySummary};
use crate::theme::Theme;
```

with:

```rust
use avandar_tui_kit::charts::{BarChart, BarChartSettings, BarRow, build_sparkline};
use avandar_tui_kit::widgets::style::WidthLimit;

use crate::cli::{TrendMetric, Units};
use crate::domain::summaries::{self, DaySummary};
use crate::theme::{Theme, Tone};
```

In `src/render/trends.rs`, replace:

```rust
const BAR_WIDTH: usize = 34;
```

with:

```rust
const BAR_WIDTH: u16 = 34;

/// How wide the days are, for the chart and for the sparkline under it.
const LABEL_WIDTH: u16 = 11;
```

In `src/render/trends.rs`, replace:

```rust
    let values: Vec<f64> = rows.iter().map(|row| metric.of(row)).collect();
    let peak = values.iter().copied().fold(0.0_f64, f64::max);

    let mut lines = vec![theme.heading(metric.title()), String::new()];
    if peak <= 0.0 {
        lines.push(theme.muted("nothing logged in this window"));
        return lines;
    }

    // Oldest at the top, which is the opposite of the order the summary
    // produces.
    for row in rows.iter().rev() {
        let value = metric.of(row);
        let drawn = format::bar(value, peak, BAR_WIDTH);
        let label = format::pad(&format::day_short(row.day), 11);
        let figure = format::pad_left(&metric.render(value, units), 8);
        let line = format!("{label} {figure} {drawn}");
        // Today is brightest, and still says it is unfinished so its short
        // bar is not read as a drop.
        lines.push(if row.partial {
            format!(
                "{}{}",
                theme.today(&line),
                theme.muted("  (today, still going)")
            )
        } else {
            theme.value(&line)
        });
    }
```

with:

```rust
    let mut lines = vec![theme.heading(metric.title()), String::new()];
    let chart = create_chart(rows, metric, theme, units);
    let Some(peak) = chart.peak() else {
        lines.push(theme.muted("nothing logged in this window"));
        return lines;
    };
    let drawn = chart.to_lines(WidthLimit::Natural, &theme.shared());
    lines.extend(drawn.iter().map(|line| theme.paint_line(line)));
```

In `src/render/trends.rs`, replace:

```rust
    lines.push(theme.muted(&format!(
        "{} {}",
        format::pad("", 11),
        format::sparkline(&values.iter().rev().copied().collect::<Vec<_>>())
    )));
    lines
```

with:

```rust
    let values: Vec<_> = rows.iter().rev().map(|row| Some(metric.of(row))).collect();
    lines.push(theme.muted(&format!(
        "{} {}",
        format::pad("", usize::from(LABEL_WIDTH)),
        build_sparkline(&values, WidthLimit::Natural)
    )));
    lines
}

/// The bars. The rows arrive newest first and are drawn the other way round.
///
/// Today is brightest, and still says it is unfinished so its short bar is not
/// read as a drop.
fn create_chart(rows: &[DaySummary], metric: TrendMetric, theme: Theme, units: Units) -> BarChart {
    let mut settings = BarChartSettings::default();
    settings.bar_width = BAR_WIDTH;
    settings.minimum_label_width = LABEL_WIDTH;
    settings.minimum_figure_width = 8;
    let bars = rows.iter().rev().map(|row| {
        let value = metric.of(row);
        let figure = metric.render(value, units);
        let bar = BarRow::new(format::day_short(row.day), Some(value), figure);
        if row.partial {
            bar.with_paint(theme.style(Tone::Today))
                .with_note("  (today, still going)")
        } else {
            bar.with_paint(theme.style(Tone::Value))
        }
    });
    BarChart::new(bars).with_settings(settings)
```

In `src/render/trends.rs`, replace:

```rust
        assert_eq!(widest, BAR_WIDTH);
```

with:

```rust
        assert_eq!(widest, usize::from(BAR_WIDTH));
```

- [ ] **Step 6: Run the tests**

Run:

```sh
cargo test --lib theme::
cargo test --lib render::
```

Expected: PASS, 19 and 194 tests, the recorded chart among them.

- [ ] **Step 7: Commit**

```sh
git add Cargo.toml Cargo.lock src/theme.rs src/render/format.rs src/render/trends.rs
git commit -m "refactor: draw the bars of trends with the toolkit"
```

### Task 3: The stripes

The marks of a day go in one list, and a later one covers an earlier one: night,
sleep, diapers, feeds. The dashboard draws the same chart with a paint per mark
and no lines around the strip. Its hours now end in one column. A panel narrower
than a strip still cuts it at the panel's edge, as before.

**Files:**

- Change: `src/render/stripes.rs`, `src/dashboard/draw/panels.rs`,
  `src/dashboard/draw/mod.rs`

- [ ] **Step 1: Write the failing test**

In `src/dashboard/draw/mod.rs`, replace:

```rust
    }

    #[test]
    fn the_feeding_tab_shows_a_column_per_figure() {
```

with:

```rust
    }

    /// Days without sleep, with a few hours and with more than ten, so their
    /// figures are two, four and five characters long.
    fn uneven_nights() -> Dataset {
        let mut data = populated();
        data.sleep = vec![
            sleep(AFTERNOON - 90_000.0, 10_800.0),
            sleep(AFTERNOON - 64_800.0, 43_200.0),
        ];
        data
    }

    /// Where the `h` of every day's hours is drawn.
    fn ends_of_hours(drawn: &str) -> Vec<usize> {
        let days = drawn.lines().filter(|line| line.contains(" Sep "));
        days.map(|line| {
            let row: Vec<char> = line.chars().collect();
            row.iter().rposition(|cell| *cell == 'h').unwrap_or(0)
        })
        .collect()
    }

    #[test]
    fn the_hours_beside_the_stripes_end_in_one_column() {
        let drawn = screen(Tab::Sleep, uneven_nights());
        for figure in ["   \u{2014}h", " 3.0h", "12.0h"] {
            assert!(drawn.contains(figure), "{figure:?} is not in\n{drawn}");
        }
        assert_eq!(ends_of_hours(&drawn), [66; 7], "{drawn}");
    }

    #[test]
    fn the_feeding_tab_shows_a_column_per_figure() {
```

- [ ] **Step 2: Run it**

Run: `cargo test --lib dashboard::draw`

Expected: FAIL, 1 of 14: `the_hours_beside_the_stripes_end_in_one_column`.

- [ ] **Step 3: Turn a day into marks, and the marks into a chart**

In `src/render/stripes.rs`, replace:

```rust
use crate::domain::stripes::StripeRow;
use crate::theme::Theme;
```

with:

```rust
use avandar_tui_kit::charts::{
    self, Paint, StripeCell, StripeChart, StripeGlyph, StripeMark, StripeSettings, StripeSpan,
    StripeTick, rasterize_stripe,
};
use avandar_tui_kit::widgets::style::WidthLimit;

use crate::domain::stripes::StripeRow;
use crate::theme::{Theme, Tone};
```

In `src/render/stripes.rs`, replace:

```rust
/// How many cells wide a day is drawn. Divides 24 evenly, so every cell is a
/// round number of minutes and the hour ruler lines up.
pub const CELLS: usize = 48;
```

with:

```rust
/// Half an hour each. Divides 24 evenly, so every cell is a round number of
/// minutes and the hour ruler lines up.
const NUM_CELLS: u16 = 48;

/// How many cells wide a day is drawn.
pub const CELLS: usize = NUM_CELLS as usize;

/// What the marks look like, in words, for the line under a chart.
pub const LEGEND: &str = "            █ asleep   ▼ feed   ◦ diaper   · night";
```

In `src/render/stripes.rs`, replace:

```rust
/// One day's cells.
///
/// The precedence is deliberate: a feed drawn over sleep is the one that
/// matters, because a feed during a sleep block is the thing a parent is
/// looking for when they open this.
#[must_use]
pub fn cells(row: &StripeRow) -> Vec<Cell> {
    let mut strip = vec![Cell::DayAwake; CELLS];

    for (index, cell) in strip.iter_mut().enumerate() {
        let position = (index as f64 + 0.5) / CELLS as f64;
        if position < row.night_until || position >= row.night_from {
            *cell = Cell::NightAwake;
        }
    }

    for block in &row.sleep_blocks {
        let from = (block.from * CELLS as f64).floor() as usize;
        let to = (block.to * CELLS as f64).ceil() as usize;
        for cell in strip.iter_mut().take(to.min(CELLS)).skip(from.min(CELLS)) {
            *cell = Cell::Asleep;
        }
    }

    for tick in &row.diaper_ticks {
        if let Some(cell) = strip.get_mut(index_of(*tick)) {
            *cell = Cell::Diaper;
        }
    }

    for tick in &row.feed_ticks {
        if let Some(cell) = strip.get_mut(index_of(tick.at)) {
            *cell = Cell::Feed;
        }
    }

    if row.partial {
        let lived = (row.elapsed * CELLS as f64).ceil() as usize;
        for cell in strip.iter_mut().skip(lived.min(CELLS)) {
            *cell = Cell::Unlived;
        }
    }

    strip
}

fn index_of(position: f64) -> usize {
    ((position * CELLS as f64).floor() as usize).min(CELLS - 1)
}

/// The chart, oldest at the top.
#[must_use]
pub fn lines(rows: &[StripeRow], theme: Theme) -> Vec<String> {
    let opens_at = rows.first().map_or(0.0, |row| row.starts_at_hour);
    let mut lines = vec![
        theme.heading("Where sleep lands"),
        String::new(),
        theme.muted(&ruler(opens_at)),
    ];
    for row in rows.iter().rev() {
        let strip: String = cells(row).into_iter().map(Cell::glyph).collect();
        let label = format::pad(&format::day_short(row.day), 11);
        let duration = format::pad_left(&format::duration(total_asleep(row)), 8);
        let line = format!("{label}│{strip}│{duration}");
        lines.push(if row.partial {
            theme.today(&line)
        } else {
            theme.value(&line)
        });
    }
    lines.push(String::new());
    lines.push(theme.muted(&format!(
        "{}█ asleep   ▼ feed   ◦ diaper   · night",
        format::pad("", 12)
    )));
    lines
}

/// The hour ruler above the chart, for a strip opening at `opens_at`.
```

with:

```rust
/// What a day has on it, in the order it is drawn.
///
/// A later mark covers an earlier one, and that is deliberate: a feed drawn
/// over sleep is the one that matters, because a feed during a sleep block is
/// the thing a parent is looking for when they open this.
fn marks(row: &StripeRow) -> Vec<StripeMark<Cell>> {
    let band = |from, to| (StripeSpan::Band { from, to }, Cell::NightAwake);
    let sleeps = row.sleep_blocks.iter().map(|block| {
        let (from, to) = (block.from, block.to);
        (StripeSpan::Block { from, to }, Cell::Asleep)
    });
    let diapers = row.diaper_ticks.iter().map(|at| (*at, Cell::Diaper));
    let feeds = row.feed_ticks.iter().map(|tick| (tick.at, Cell::Feed));
    let ticks = diapers.chain(feeds);
    [band(0.0, row.night_until), band(row.night_from, 1.0)]
        .into_iter()
        .chain(sleeps)
        .chain(ticks.map(|(at, cell)| (StripeSpan::Tick { at }, cell)))
        .map(|(span, kind)| StripeMark { span, kind })
        .collect()
}

/// One day's cells.
#[must_use]
pub fn cells(row: &StripeRow) -> Vec<Cell> {
    let elapsed = row.partial.then_some(row.elapsed);
    rasterize_stripe(&marks(row), elapsed, NUM_CELLS)
        .into_iter()
        .map(|cell| match cell {
            StripeCell::Empty => Cell::DayAwake,
            StripeCell::Marked(cell) => cell,
            StripeCell::Pending => Cell::Unlived,
        })
        .collect()
}

/// A day as a row of a chart, with each mark in its own paint.
pub fn create_row(day: &StripeRow, to_paint: impl Fn(Cell) -> Paint) -> charts::StripeRow {
    let marks = marks(day).into_iter().map(|mark| StripeMark {
        span: mark.span,
        kind: StripeGlyph {
            symbol: mark.kind.glyph(),
            paint: to_paint(mark.kind),
        },
    });
    let row = charts::StripeRow::new(format::day_short(day.day), marks.collect());
    row.with_elapsed(if day.partial { day.elapsed } else { 1.0 })
}

/// One strip per day under the hours, oldest at the top. The days arrive
/// newest first. The settings say what differs between a panel and a pipe.
pub fn create_chart(
    days: &[StripeRow],
    mut settings: StripeSettings,
    to_row: impl Fn(&StripeRow) -> charts::StripeRow,
) -> StripeChart {
    settings.num_cells = NUM_CELLS;
    settings.minimum_label_width = 11;
    let opens_at = days.first().map_or(0.0, |day| day.starts_at_hour);
    StripeChart::new(days.iter().rev().map(to_row))
        .with_ruler(create_ruler(opens_at))
        .with_settings(settings)
}

/// The hours above the chart, for a strip opening at `opens_at`.
```

In `src/render/stripes.rs`, replace:

```rust
#[must_use]
pub fn ruler(opens_at: f64) -> String {
    let mut ruler = [' '; CELLS];
    for hour in (0..24).step_by(6) {
        let along = (f64::from(hour) - opens_at).rem_euclid(24.0) / 24.0;
        let at = (along * CELLS as f64).round() as usize;
        for (offset, character) in format!("{hour:02}").chars().enumerate() {
            if let Some(cell) = ruler.get_mut(at + offset) {
                *cell = character;
            }
        }
    }
    format!(
        "{} {}",
        format::pad("", 11),
        ruler.iter().collect::<String>()
    )
```

with:

```rust
fn create_ruler(opens_at: f64) -> impl Iterator<Item = StripeTick> {
    (0..24).step_by(6).map(move |hour| StripeTick {
        position: (f64::from(hour) - opens_at).rem_euclid(24.0) / 24.0,
        label: format!("{hour:02}"),
    })
}

/// The chart as this tool prints it, oldest at the top.
#[must_use]
pub fn lines(rows: &[StripeRow], theme: Theme) -> Vec<String> {
    let mut settings = StripeSettings::default();
    settings.minimum_figure_width = 8;
    let chart = create_chart(rows, settings, |day| {
        let tone = if day.partial {
            Tone::Today
        } else {
            Tone::Value
        };
        let paint = Paint::from(theme.style(tone));
        create_row(day, |_| paint)
            .with_paint(paint)
            .with_figure(format::duration(total_asleep(day)))
    });
    let drawn = chart.to_lines(WidthLimit::Natural, &theme.shared());
    let mut lines = vec![theme.heading("Where sleep lands"), String::new()];
    lines.extend(drawn.iter().map(|line| theme.paint_line(line)));
    lines.push(String::new());
    lines.push(theme.muted(LEGEND));
    lines
```

In `src/render/stripes.rs`, replace:

```rust
fn total_asleep(row: &StripeRow) -> f64 {
```

with:

```rust
#[must_use]
pub fn total_asleep(row: &StripeRow) -> f64 {
```

In `src/render/stripes.rs`, replace:

```rust
        let evening = ruler(20.0);
```

with:

```rust
        let days = rows(&dataset(), 1);
        assert!((days[0].starts_at_hour - 20.0).abs() < f64::EPSILON);
        let evening = lines(&days, Theme::dark(false)).remove(2);
```

In `src/render/stripes.rs`, replace:

```rust
        let ruler = ruler(0.0);
        for hour in ["00", "06", "12", "18"] {
            assert!(ruler.contains(hour), "`{hour}` missing from `{ruler}`");
        }
```

with:

```rust
        let ticks: Vec<_> = create_ruler(0.0).collect();
        let labels: Vec<_> = ticks.iter().map(|tick| tick.label.as_str()).collect();
        assert_eq!(labels, ["00", "06", "12", "18"]);
        assert!((ticks[1].position - 0.25).abs() < f64::EPSILON);
```

- [ ] **Step 4: Draw the same chart in the dashboard**

Before using the markers on screen, insert these checks at the start of
`a_strip_is_always_the_full_width` in `src/render/stripes.rs`. Check the
symbols used by `create_row` and the legend together. Blank cells remain
blank. Run `cargo test --lib a_strip_is_always_the_full_width` and require
one pass before proceeding. Resolve an unmeasured symbol in the toolkit
as described under [Before you start](#before-you-start).

```rust
        use avandar_tui_kit::widgets::style::find_unmeasured_glyph;

        for cell in [
            Cell::NightAwake, Cell::DayAwake, Cell::Asleep,
            Cell::Diaper, Cell::Feed, Cell::Unlived,
        ] {
            let symbol = cell.glyph();
            assert_eq!(find_unmeasured_glyph(&symbol.to_string()), None);
            if symbol != ' ' {
                assert!(LEGEND.contains(symbol));
            }
        }
        assert_eq!(find_unmeasured_glyph(LEGEND), None);
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::line_to_portable;
```

with:

```rust
use avandar_tui_kit::charts::StripeSettings;
use avandar_tui_kit::widgets::style::{WidthLimit, line_to_portable};
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
use crate::render::stripes::{Cell, cells};
```

with:

```rust
use crate::render::stripes::{self as chart, Cell};
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
    let mut lines = vec![Line::from(Span::styled(
        crate::render::stripes::ruler(rows.first().map_or(0.0, |row| row.starts_at_hour)),
        theme.style(Tone::Muted),
    ))];

    for row in rows.iter().rev() {
        let mut spans = vec![Span::styled(
            format!("{} ", format::pad(&format::day_short(row.day), 11)),
            theme.style(Tone::Accent),
        )];
        for cell in cells(row) {
            spans.push(Span::styled(
                cell.glyph().to_string(),
                theme.regular_style(cell_tone(cell)),
            ));
        }
        spans.push(Span::styled(
            format!(
                " {}h",
                format::hours(
                    row.sleep_blocks
                        .iter()
                        .map(|block| (block.to - block.from) * 86_400.0)
                        .sum()
                )
            ),
            theme.style(Tone::Value),
        ));
        lines.push(Line::from(spans));
    }

    lines.push(Line::from(Span::styled(
        "            █ asleep   ▼ feed   ◦ diaper   · night",
        theme.style(Tone::Muted),
    )));
    frame.render_widget(
        Paragraph::new(lines).block(bordered("Where sleep lands", theme)),
        area,
    );
```

with:

```rust
    let panel = bordered("Where sleep lands", theme);
    let mut settings = StripeSettings::default();
    settings.border = ' ';
    let strips = chart::create_chart(&rows, settings, |day| {
        chart::create_row(day, |cell| theme.regular_style(cell_tone(cell)).into())
            .with_figure(format!("{}h", format::hours(chart::total_asleep(day))))
    });
    // A panel narrower than a strip cuts it, so half an hour is always a cell.
    let mut lines = strips.to_lines(WidthLimit::Natural, &theme.shared());
    lines.push(Line::styled(chart::LEGEND, theme.style(Tone::Muted)));
    frame.render_widget(Paragraph::new(lines).block(panel), area);
```

- [ ] **Step 5: Run them again**

Run:

```sh
cargo test --lib dashboard::draw
cargo test --lib render::stripes
```

Expected: PASS, 14 and 11 tests, the recorded chart among them.

- [ ] **Step 6: Commit**

```sh
git add src/render/stripes.rs src/dashboard/draw
git commit -m "feat: line up the hours beside the dashboard's stripes"
```

### Task 4: Receipts

The table's tests stay, and pass before and after: they say what a person sees.
Three of them now say how wide the terminal is, since there is one function
instead of two.

**Files:**

- Change: `src/render/output.rs`, `tests/friendly_output.rs`

- [ ] **Step 1: Ask for a table on a terminal with room**

In `tests/friendly_output.rs`, replace:

```rust
}

#[test]
fn unicode_names_and_notes_do_not_break_table_alignment() {
```

with:

```rust
}

/// A table on a terminal with room for it.
fn wide_table(title: &str, headers: &[&str], rows: &[Vec<String>]) -> Vec<String> {
    output::table_with_width(title, headers, rows, Theme::dark(false), 80)
}

#[test]
fn unicode_names_and_notes_do_not_break_table_alignment() {
```

In `tests/friendly_output.rs`, replace:

```rust
    let lines = output::table("Bottles", &["Child", "Amount"], &rows, Theme::dark(false));
```

with:

```rust
    let lines = wide_table("Bottles", &["Child", "Amount"], &rows);
```

In `tests/friendly_output.rs`, replace:

```rust
    let lines = output::table("Children", &["Name"], &rows, Theme::dark(false));
```

with:

```rust
    let lines = wide_table("Children", &["Name"], &rows);
```

- [ ] **Step 2: Run the tests before the change**

Run: `cargo test --test friendly_output`

Expected: PASS, 19 tests.

- [ ] **Step 3: Draw it with the toolkit**

In `src/render/output.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{cell_width, text_to_portable};
```

with:

```rust
use avandar_tui_kit::charts::{RecordTable, StackedLabels};
use avandar_tui_kit::widgets::style::WidthLimit;
```

In `src/render/output.rs`, replace:

```rust
/// A table measured in terminal cells, including emoji and wide characters.
#[must_use]
pub fn table(title: &str, headers: &[&str], rows: &[Vec<String>], theme: Theme) -> Vec<String> {
    let headings: Vec<String> = headers.iter().map(|text| portable(text)).collect();
    let rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.iter().map(|text| portable(text)).collect())
        .collect();
    let widths: Vec<usize> = headings
        .iter()
        .enumerate()
        .map(|(index, heading)| {
            rows.iter()
                .filter_map(|row| row.get(index))
                .map(|cell| cell_width(cell))
                .fold(cell_width(heading), usize::max)
        })
        .collect();
    let mut lines = vec![
        theme.heading(title),
        String::new(),
        theme.muted(&border(&widths, '┌', '┬', '┐')),
        theme.accent(&row_line(&headings, &widths)),
        theme.muted(&border(&widths, '├', '┼', '┤')),
    ];
    for row in &rows {
        lines.push(theme.value(&row_line(row, &widths)));
    }
    lines.push(theme.muted(&border(&widths, '└', '┴', '┘')));
    if rows.is_empty() {
        lines.push(theme.muted("Nothing to show."));
    }
    lines
}

/// On a narrow terminal, stacks labelled records instead of letting columns wrap.
```

with:

```rust
/// A table for a terminal, `available` cells wide. Where its columns do not
/// fit, the records are stacked with a label on every value instead.
```

In `src/render/output.rs`, replace:

```rust
    let plain = table(title, headers, rows, Theme::dark(false));
    if plain.iter().all(|line| cell_width(line) <= available) {
        return table(title, headers, rows, theme);
    }
    // A picture takes two cells, so no row can be narrower than that.
    let available = available.max(2);
    let mut lines: Vec<String> = format::wrap(title, available, 0)
        .into_iter()
        .map(|line| theme.heading(&line))
        .collect();
    for row in rows {
        lines.push(String::new());
        let labelled: Vec<String> = if headers == ["Detail", "Value"] && row.len() == 2 {
            vec![format!("{}: {}", row[0], row[1])]
        } else {
            headers
                .iter()
                .zip(row)
                .map(|(header, cell)| format!("{header}: {cell}"))
                .collect()
        };
        for text in labelled {
            lines.extend(
                format::wrap(&text, available, 0)
                    .into_iter()
                    .map(|line| theme.value(&line)),
            );
        }
    }
    if rows.is_empty() {
        lines.push(theme.muted("Nothing to show."));
    }
    lines
}

fn portable(text: &str) -> String {
    text_to_portable(text).into_owned()
}

fn border(widths: &[usize], left: char, middle: char, right: char) -> String {
    let parts: Vec<String> = widths.iter().map(|width| "─".repeat(width + 2)).collect();
    format!("{left}{}{right}", parts.join(&middle.to_string()))
}

fn row_line(cells: &[String], widths: &[usize]) -> String {
    let parts: Vec<String> = widths
        .iter()
        .enumerate()
        .map(|(index, &column_width)| {
            let cell = cells.get(index).map_or("", String::as_str);
            format!(" {} ", format::pad(cell, column_width))
        })
        .collect();
    format!("│{}│", parts.join("│"))
}
```

with:

```rust
    let headings = headers.iter().map(|text| (*text).to_owned()).collect();
    let labels = if headers == ["Detail", "Value"] {
        StackedLabels::FirstColumn
    } else {
        StackedLabels::Headers
    };
    // A picture takes two cells, so no row can be narrower than that.
    let width = u16::try_from(available.max(2)).unwrap_or(u16::MAX);
    RecordTable::new(headings, rows.to_vec())
        .with_title(title)
        .with_empty_text("Nothing to show.")
        .with_stacked_labels(labels)
        .to_lines(WidthLimit::Cells(width), &theme.shared())
        .iter()
        .map(|line| theme.paint_line(line))
        .collect()
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test --test friendly_output`

Expected: PASS, 19 tests.

- [ ] **Step 5: Commit**

```sh
git add src/render/output.rs tests/friendly_output.rs
git commit -m "refactor: draw receipts with the toolkit"
```

### Task 5: Finish

**Files:**

- Change: `docs/dashboards.md`, `docs/architecture.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/dashboards.md`, replace:

```markdown

## `trends`
```

with:

```markdown

The dashboard draws the same chart with the hours beside each day, aligned
right so they end in one column.

## `trends`
```

In `docs/architecture.md`, replace:

```markdown
`render/output.rs` formats receipts, labelled values and lists without I/O, with
a stacked layout for narrow terminals. `render/format.rs` provides local
```

with:

```markdown
`render/output.rs` formats receipts, labelled values and lists without I/O. The
table itself, with its stacked form for narrow terminals, is
`avandar-tui-kit`'s, and so are the bars, the sparkline and the stripes of
`render/trends.rs` and `render/stripes.rs`. Those hold what to draw and in
which words: a part gives back styled lines, and `Theme::paint_line` turns them
into what is printed. `render/format.rs` provides local
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes and receipt tables. Pinned to one commit. |
```

In `docs/decisions.md`, replace:

```markdown
**Decision.** Two renderers, deliberately: `render::output::table` draws a
```

with:

```markdown
**Decision.** Two renderers, deliberately: `render::output` draws a
```

In `docs/decisions.md`, replace:

```markdown
sees the light palette for the first time.
```

with:

```markdown
sees the light palette for the first time.

## Charts and receipt tables are drawn by a shared toolkit

**Decision.** The bars of `trends`, its sparkline, the strips of `stripes` and
the box around a receipt come from the `charts` part of `avandar-tui-kit`. What
goes into them stays here: the metrics, the figures, every title and note, and
which mark is drawn over which.

**Why.** They know nothing about babies, and each had a second copy or a
variant: the dashboard drew the strips again, with hours that did not line up.
A part gives back lines, so the same chart is printed, drawn in a panel and
sent into a pipe.

**Consequences.** What `trends` and `stripes` print into a pipe is the same
byte for byte, and two tests hold a recorded copy of it. The hours beside the
dashboard's strips end in one column.

**Revisit when.** A chart is wanted that the toolkit does not have.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario session
grep -rnE "fn (bar|sparkline|ruler|border|row_line|table)\(" src/render
```

Expected: everything passes, with 1,475 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journey in `PTY checks passed`, and the
last command prints nothing. Fix what they report, then run all of them again.
The journey needs `CARGO_TARGET_DIR` unset, and reaches no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say which charts the toolkit draws"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
