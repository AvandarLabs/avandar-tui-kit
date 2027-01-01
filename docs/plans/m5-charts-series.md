# `m5-charts-series` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create `avandar-tui-charts` with its number text, bars, sparkline,
stripes and columns, each as rows of `Line`s with a widget that draws those
rows.

**Architecture:** Every part is a pure function from numbers and finished text
to `Vec<Line<'static>>`. One small widget type draws the rows of any part.
Three private modules hold what the parts share: from fractions to whole cells,
from styled pieces to a line, and every glyph.

**Tech Stack:** Rust 1.88, ratatui 0.30 without default features, the `style`
module of `avandar-tui-widgets` with no features.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M5](../specs/roadmap.md#m5-avandar-tui-charts), and of the
charts spec: [rules for every part](../specs/avandar-tui-charts.md#rules-for-every-part),
[format](../specs/avandar-tui-charts.md#format),
[bars](../specs/avandar-tui-charts.md#bars),
[sparkline](../specs/avandar-tui-charts.md#sparkline),
[stripes](../specs/avandar-tui-charts.md#stripes),
[columns](../specs/avandar-tui-charts.md#columns),
[glyphs](../specs/avandar-tui-charts.md#glyphs) and the
[test plan](../specs/avandar-tui-charts.md#test-plan).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks) on the prepared base.
This slice needs `m4-style`: the widgets crate with its `style` module, and the
width of every glyph this crate draws, measured in every terminal.

```sh
git grep -nE 'pub (const )?fn (to_style|cell_width|text_to_portable|truncate_line|find_unmeasured_glyph)' -- crates/avandar-tui-widgets/src/style
cargo tree --locked -p avandar-tui-widgets --depth 0
cargo test --locked -p avandar-tui-widgets
```

Expected: `avandar-tui-widgets` at the current workspace version with its path, and every test passes.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `avandar_tui_widgets::style` has the modules `theme`, `width`, `fit` and `glyph` with the items under [Consumes](#consumes) | The export check above prints five lines | Change the `use` lines when a path moved. Stop and report when a signature changed: other slices share it. |
| `find_unmeasured_glyph` covers U+258E, U+258B, U+2589, U+2581 to U+2587 and U+2014 | Task 1, Task 2 and Task 3 each run the test in `glyph.rs` | Draw the measured glyph the [spec's table](../specs/avandar-tui-charts.md#glyphs) names in its place, in `glyph.rs` and in the tests, and change the spec's table first. |
| `[workspace.dependencies]` in the root `Cargo.toml` has an `avandar-tui-widgets` row with a path and a version | `grep '^avandar-tui-widgets' Cargo.toml` | Add `avandar-tui-widgets = { path = "crates/avandar-tui-widgets", version = "0.1.0" }` under the `ratatui-mouse` row. |
| `scripts/ci/check-features.sh` checks crates with `publish = false` too | In Finish, `crates_checked` in its output is one more than on `main` | Nothing depends on it. Run `cargo check -p avandar-tui-charts` by hand. |

## Interfaces

### Consumes

From `avandar_tui_widgets::style`:

```rust
// theme
pub enum Role { Heading, Accent, Value, Selected, Muted, Faint, Success, Warning, Error, Info, Prompt }
pub enum Palette { Dark, Light, Unknown, NoColor }
pub enum Paint { Role(Role), Style(Style) }     // From<Role>, From<Style>
impl Paint { pub const fn to_style(self, theme: &Theme) -> Style; }
impl Theme {                                    // Copy
    pub const fn from_palette(palette: Palette) -> Self;
    pub const fn style(&self, role: Role) -> Style;
    pub const fn with_role(self, role: Role, style: Style) -> Self;
}
// width
pub enum WidthLimit { Natural, Cells(u16) }
pub fn cell_width(text: &str) -> usize;         // a control character is 0 cells
pub fn text_to_portable(text: &str) -> Cow<'_, str>;
// fit
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static>;
// glyph
pub fn find_unmeasured_glyph(text: &str) -> Option<char>;
```

### Produces

Every item is public in its module and at the crate root. A function whose body
can run at compile time is written `pub const fn`, which clippy asks for and a
caller cannot tell apart. Each settings type implements `Default`.

```rust
pub use avandar_tui_widgets::style::theme::Paint;

// fit
#[non_exhaustive]
pub enum ChartFit { Fits, NoData, TooSmall }

// widget: implements `Widget` for each part below
pub struct ChartWidget<'a, Part> { /* private */ }

// format
pub const MISSING: &str = "\u{2014}";
pub fn text_or_missing(text: Option<&str>) -> &str;
pub fn number_to_text(value: Option<f64>, num_decimals: usize) -> String;
pub fn quantity_to_text(value: f64) -> String;
pub fn pad_to_width(text: &str, width: usize, alignment: HorizontalAlignment) -> String;

// bar
pub fn build_bar(value: f64, maximum: f64, width: u16) -> String;
impl BarRow {
    pub fn new(label: impl Into<String>, value: Option<f64>, figure: impl Into<String>) -> Self;
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
    pub fn with_note(self, note: impl Into<String>) -> Self;
}
#[non_exhaustive]
pub struct BarChartSettings { pub bar_width: u16, pub minimum_label_width: u16, pub minimum_figure_width: u16 }
impl BarChart {
    pub fn new(rows: impl IntoIterator<Item = BarRow>) -> Self;
    pub fn with_settings(self, settings: BarChartSettings) -> Self;
    pub fn peak(&self) -> Option<f64>;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}

// sparkline
pub fn build_sparkline(values: &[Option<f64>], width: WidthLimit) -> String;

// stripes
pub enum StripeSpan { Band { from: f64, to: f64 }, Block { from: f64, to: f64 }, Tick { at: f64 } }
pub struct StripeMark<Kind> { pub span: StripeSpan, pub kind: Kind }
pub enum StripeCell<Kind> { Empty, Marked(Kind), Pending }
pub fn rasterize_stripe<Kind: Copy>(
    marks: &[StripeMark<Kind>],
    elapsed: Option<f64>,
    num_cells: u16,
) -> Vec<StripeCell<Kind>>;
pub struct StripeGlyph { pub symbol: char, pub paint: Paint }
impl StripeRow {
    pub fn new(label: impl Into<String>, marks: Vec<StripeMark<StripeGlyph>>) -> Self;
    pub fn with_elapsed(self, elapsed: f64) -> Self;
    pub fn with_figure(self, figure: impl Into<String>) -> Self;
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
}
pub struct StripeTick { pub position: f64, pub label: String }
#[non_exhaustive]
pub struct StripeSettings {
    pub num_cells: u16,
    pub cell_multiple: u16,
    pub minimum_label_width: u16,
    pub minimum_figure_width: u16,
    pub border: char,
}
impl StripeChart {
    pub fn new(rows: impl IntoIterator<Item = StripeRow>) -> Self;
    pub fn with_ruler(self, ticks: impl IntoIterator<Item = StripeTick>) -> Self;
    pub fn with_settings(self, settings: StripeSettings) -> Self;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}

// columns
pub struct ColumnLabel { pub full: String, pub short: String }
#[non_exhaustive]
pub struct ColumnChartSettings {
    pub num_scale_decimals: usize,
    pub minimum_scale_width: u16,
    pub bar_paint: Paint,
    pub average_paint: Paint,
    pub scale_paint: Paint,
}
impl ColumnChart {
    pub fn new(values: impl IntoIterator<Item = Option<f64>>) -> Self;
    pub fn with_labels(self, labels: impl IntoIterator<Item = ColumnLabel>) -> Self;
    pub fn with_average(self, average: Option<f64>) -> Self;
    pub fn with_settings(self, settings: ColumnChartSettings) -> Self;
    pub fn minimum_size(&self) -> Size;
    pub fn fit(&self, size: Size) -> ChartFit;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self>;
}
```

`m5-charts-tables` also uses these private items: `cells::{to_whole_cells,
to_u16, to_drawn_value, find_peak}`, `row::{RowBuilder, to_drawn_text,
to_drawn_symbol, measure_column}` and `widget::draw_lines`.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `crates/avandar-tui-charts/Cargo.toml` | Create | The manifest, with `publish = false` |
| `crates/avandar-tui-charts/README.md` | Create | When to use the crate and when not, one example |
| `crates/avandar-tui-charts/src/lib.rs` | Create | Crate docs and re-exports |
| `.../src/format.rs` | Create | Missing values, numbers, padding |
| `.../src/sparkline.rs` | Create | `build_sparkline` |
| `.../src/bar.rs` | Create | `build_bar`, `BarChart` |
| `.../src/stripes/mod.rs`, `raster.rs`, `ruler.rs` | Create | `StripeChart`; marks to cells; the labels above the strips |
| `.../src/columns/mod.rs`, `grid.rs` | Create | `ColumnChart`; slots, eighths and the average's row |
| `.../src/fit.rs`, `widget.rs` | Create | `ChartFit`; `ChartWidget` |
| `.../src/cells.rs`, `row.rs`, `glyph.rs` | Create | Private: fractions to cells; pieces to a line; every glyph |
| `.../tests/parts/*.rs`, `tests/dependencies.rs` | Create | Tests through the public API; what an app compiles with the crate |
| `Cargo.lock` | Change | The new package |
| `docs/charts.md` | Create | How the crate fits together and why |
| `docs/architecture.md` | Change | The layout and the crate's dependencies |

## Rules for this slice

- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply. Two lints shape the code: clippy's cast lints are errors here, so a
  float becomes a number of cells only through `to_whole_cells`, and
  `suboptimal_flops` would change results by fusing `a * b - c`, so products
  have a name of their own first.
- Glyphs are written as escapes and only in `glyph.rs`. Its test reads the file.
- App text goes into a `Span`, never through `Line::raw` or `Line::from`: those
  drop line breaks.
- The crate joins neither the umbrella nor the README's crate table yet, and
  has no row in the root `Cargo.toml`: cargo warns about a workspace dependency
  nobody uses. The workspace takes in every directory under `crates/` by
  itself. The next slice adds all three.
- `docs/architecture.md` is also changed by slices that run at the same time.
  When a rebase conflicts there, keep the rows of both sides. For `Cargo.lock`,
  take the side of `main` and run `cargo check -p avandar-tui-charts`.

## Tasks

### Task 1: The crate and its number text

**Files:**

- Create: `crates/avandar-tui-charts/Cargo.toml`, `src/lib.rs`, `src/format.rs`,
  `src/glyph.rs`, `tests/parts/main.rs`, `tests/parts/format.rs`,
  `tests/dependencies.rs`
- Change: `Cargo.lock`

- [ ] **Step 1: Create an empty crate with its first failing tests**

Create `crates/avandar-tui-charts/Cargo.toml`:

```toml
[package]
name = "avandar-tui-charts"
description = "Text charts and tables for ratatui apps, as rows to draw or to print."
readme = "README.md"
keywords = ["ratatui", "tui", "terminal", "charts"]
categories = ["command-line-interface"]
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
authors.workspace = true
# Not published until its plots and tables are here too.
publish = false

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]

[features]
default = []

[dependencies]
ratatui.workspace = true
avandar-tui-widgets.workspace = true

[lints]
workspace = true
```

Create `crates/avandar-tui-charts/src/lib.rs`:

```rust
//! Text charts for ratatui apps, laid out as rows of ratatui `Line`s.

#![cfg_attr(docsrs, feature(doc_cfg))]
```

Create `crates/avandar-tui-charts/tests/parts/main.rs`:

```rust
//! Tests of every part through the public API, as an app sees it.

mod format;
```

Create `crates/avandar-tui-charts/tests/parts/format.rs`:

```rust
use avandar_tui_charts::{
    MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing,
};
use ratatui::layout::HorizontalAlignment;

#[test]
fn a_missing_value_is_a_dash_and_never_a_zero() {
    assert_eq!(MISSING, "\u{2014}");
    assert_eq!(text_or_missing(None), MISSING);
    assert_eq!(text_or_missing(Some("")), "");
    for value in [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
    ] {
        assert_eq!(number_to_text(value, 1), MISSING, "{value:?}");
    }
    assert_eq!(quantity_to_text(f64::NAN), MISSING);
    assert_eq!(quantity_to_text(f64::INFINITY), MISSING);
}

#[test]
fn a_number_has_the_decimals_asked_for_and_no_negative_zero() {
    for (value, num_decimals, expected) in [
        (2.0, 0, "2"),
        (2.5, 2, "2.50"),
        (-2.5, 1, "-2.5"),
        (-0.0, 0, "0"),
        (-0.04, 1, "0.0"),
        (-0.06, 1, "-0.1"),
    ] {
        assert_eq!(number_to_text(Some(value), num_decimals), expected);
    }
    assert!(number_to_text(Some(1.0), usize::MAX).starts_with("1.000"));
}

#[test]
fn a_quantity_is_short_enough_for_an_axis() {
    for (value, expected) in [
        (0.0, "0"),
        (0.05, "0.1"),
        (1.0, "1"),
        (2.0004, "2"),
        (2407.4, "2407.4"),
        (5000.0, "5000"),
        (9999.0, "9999"),
        (10_000.0, "1.0e4"),
        (1e300, "1.0e300"),
    ] {
        assert_eq!(quantity_to_text(value), expected);
    }
}

#[test]
fn padding_counts_cells_and_rewrites_nothing() {
    use HorizontalAlignment::{Center, Left, Right};
    for (text, width, alignment, expected) in [
        ("ab", 5, Left, "ab   "),
        ("ab", 5, Right, "   ab"),
        ("ab", 5, Center, " ab  "),
        ("abcdef", 5, Right, "abcdef"),
        ("", 2, Center, "  "),
        ("\u{6F22}\u{5B57}", 6, Right, "  \u{6F22}\u{5B57}"),
        ("a\tb", 4, Left, "a\tb  "),
        ("e\u{301}", 3, Left, "e\u{301}  "),
    ] {
        assert_eq!(pad_to_width(text, width, alignment), expected, "{text:?}");
    }
}
```

- [ ] **Step 2: Run the tests**

Run: `cargo test -p avandar-tui-charts --test parts`

Expected: FAIL to compile, with ``unresolved imports `avandar_tui_charts::MISSING` ``
and the other four names. Cargo adds the crate to `Cargo.lock` by itself.

- [ ] **Step 3: Write the text functions**

The test in `glyph.rs` reads its own file, so no glyph can be added without
being checked.

Create `crates/avandar-tui-charts/src/glyph.rs`:

```rust
//! Every glyph the crate draws. The test below checks each of them against
//! the glyphs measured in every supported terminal.

/// What stands for a value nobody recorded.
pub const MISSING: &str = "\u{2014}";

#[cfg(test)]
mod tests {
    use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;

    /// The characters this file writes as escapes, tests left out.
    fn find_escaped_characters() -> String {
        let source = include_str!("glyph.rs");
        let constants = source.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(constants.is_ascii(), "a glyph is written as an escape");
        constants
            .split("\\u{")
            .skip(1)
            .filter_map(|rest| rest.split_once('}'))
            .filter_map(|(digits, _)| u32::from_str_radix(digits, 16).ok())
            .filter_map(char::from_u32)
            .collect()
    }

    #[test]
    fn every_glyph_is_measured_in_every_terminal() {
        let glyphs = find_escaped_characters();
        assert!(glyphs.contains('\u{2014}'));
        assert_eq!(find_unmeasured_glyph(&glyphs), None);
    }
}
```

Create `crates/avandar-tui-charts/src/format.rs`:

```rust
//! Missing values, numbers and padding.

use avandar_tui_widgets::style::width::cell_width;
use ratatui::layout::HorizontalAlignment;

/// What stands for a value nobody recorded: U+2014, one cell.
pub const MISSING: &str = crate::glyph::MISSING;

/// `text`, or [`MISSING`] when there is none.
#[must_use]
pub fn text_or_missing(text: Option<&str>) -> &str {
    text.unwrap_or(MISSING)
}

/// A number with a fixed count of decimals, or [`MISSING`] when it is absent
/// or not finite. Never writes a negative zero.
#[must_use]
pub fn number_to_text(value: Option<f64>, num_decimals: usize) -> String {
    let Some(value) = value.filter(|value| value.is_finite()) else {
        return MISSING.to_owned();
    };
    // `format!` panics on a longer precision.
    let num_decimals = num_decimals.min(usize::from(u16::MAX));
    let text = format!("{value:.num_decimals$}");
    match text.strip_prefix('-') {
        Some(digits) if digits.bytes().all(|byte| matches!(byte, b'0' | b'.')) => digits.to_owned(),
        _ => text,
    }
}

/// A short number for an axis: whole numbers without decimals, others with
/// one, and exponent form from 10,000 up. [`MISSING`] when not finite.
#[must_use]
pub fn quantity_to_text(value: f64) -> String {
    if !value.is_finite() {
        MISSING.to_owned()
    } else if value.abs() >= 10_000.0 {
        format!("{value:.1e}")
    } else if value.fract().abs() < 0.001 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// `text` padded with spaces to `width` cells. Text at least that wide is
/// returned as it is, and none is rewritten. Centering puts an odd spare cell
/// on the right.
#[must_use]
pub fn pad_to_width(text: &str, width: usize, alignment: HorizontalAlignment) -> String {
    let num_spare = width.saturating_sub(cell_width(text));
    let num_before = match alignment {
        HorizontalAlignment::Left => 0,
        HorizontalAlignment::Center => num_spare / 2,
        HorizontalAlignment::Right => num_spare,
    };
    let (before, after) = (" ".repeat(num_before), " ".repeat(num_spare - num_before));
    format!("{before}{text}{after}")
}
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
#![cfg_attr(docsrs, feature(doc_cfg))]
```

with:

```rust
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod format;
mod glyph;

pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
```

- [ ] **Step 4: Run the tests again**

Run: `cargo test -p avandar-tui-charts`

Expected: PASS, 1 unit test and 4 tests in `parts`.

- [ ] **Step 5: Add the check of what comes along**

These two tests pass at once. They keep the promise that a charts-only app
compiles nothing heavy.

Create `crates/avandar-tui-charts/tests/dependencies.rs`:

```rust
//! What an app compiles when it takes this crate.

use std::process::Command;

/// The names `cargo tree` lists under this crate, without the crate itself.
fn list_dependencies(extra_arguments: &[&str]) -> Vec<String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "tree", "--locked", "--edges", "normal", "--prefix", "none", "--format", "{lib}",
        ])
        .args(extra_arguments)
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let names = String::from_utf8(output.stdout).expect("names are text");
    names.lines().skip(1).map(str::to_owned).collect()
}

#[test]
fn only_ratatui_and_the_shared_styles_are_direct_dependencies() {
    let mut names = list_dependencies(&["--depth", "1"]);
    names.sort();
    assert_eq!(names, ["avandar_tui_widgets", "ratatui"]);
}

#[test]
fn nothing_heavy_comes_along() {
    let names = list_dependencies(&[]);
    for heavy in [
        "vt100",
        "tui_term",
        "portable_pty",
        "tokio",
        "pulldown_cmark",
        "clap",
    ] {
        assert!(
            !names.iter().any(|name| name == heavy),
            "{heavy}: {names:?}"
        );
    }
}
```

Run: `cargo test -p avandar-tui-charts --test dependencies`

Expected: PASS, 2 tests.

- [ ] **Step 6: Commit**

Read the diff of `Cargo.lock` first: it gains the one package
`avandar-tui-charts` and nothing else.

```sh
git add Cargo.lock crates/avandar-tui-charts
git commit -m "feat(charts): add the crate with its number text"
```

### Task 2: The sparkline

**Files:**

- Create: `crates/avandar-tui-charts/src/sparkline.rs`, `src/cells.rs`,
  `tests/parts/sparkline.rs`
- Change: `src/lib.rs`, `src/glyph.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-charts/tests/parts/sparkline.rs`:

```rust
use avandar_tui_charts::build_sparkline;
use avandar_tui_widgets::style::width::WidthLimit;

fn build(values: &[f64]) -> String {
    let values: Vec<_> = values.iter().copied().map(Some).collect();
    build_sparkline(&values, WidthLimit::Natural)
}

#[test]
fn the_scale_starts_at_zero_and_not_at_the_smallest_value() {
    assert_eq!(build(&[11.0, 12.0, 13.0]), "▇▇█");
    assert_eq!(build(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]), "▂▃▄▅▅▆▇█");
    assert_eq!(build(&[0.0, 0.4, 5.0, 2.5]), "▁▂█▅");
}

#[test]
fn a_series_of_zeros_is_a_floor_and_not_nothing() {
    assert_eq!(build(&[0.0, 0.0, -2.0]), "▁▁▁");
    assert_eq!(build(&[]), "");
}

#[test]
fn a_missing_value_leaves_a_blank_cell() {
    let values = [
        Some(4.0),
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(2.0),
    ];
    assert_eq!(build_sparkline(&values, WidthLimit::Natural), "█   ▅");
    assert_eq!(build_sparkline(&[None, None], WidthLimit::Natural), "  ");
}

#[test]
fn a_narrow_row_keeps_the_last_values_on_their_own_scale() {
    let values = [Some(100.0), Some(1.0), Some(2.0)];
    assert_eq!(build_sparkline(&values, WidthLimit::Cells(2)), "▅█");
    assert_eq!(build_sparkline(&values, WidthLimit::Cells(9)), "█▁▁");
    assert_eq!(build_sparkline(&values, WidthLimit::Cells(0)), "");
}
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod format;
```

with:

```rust
mod format;
mod sparkline;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts sparkline`

Expected: FAIL to compile, with
``unresolved import `avandar_tui_charts::build_sparkline` ``.

- [ ] **Step 3: Write the sparkline**

`cells.rs` is the one place where a float becomes a count of cells, and where
rules C1 and C2 of the spec live: not finite is missing, negative is zero.

Create `crates/avandar-tui-charts/src/cells.rs`:

```rust
//! From numbers to whole cells, in one place.

/// `value` rounded down to a whole number of cells from 0 to `limit`. A value
/// that is not a number is 0.
///
/// The standard library has no checked conversion from a float, so this
/// searches for the answer among the numbers it can be.
pub fn to_whole_cells(value: f64, limit: u16) -> u16 {
    let (mut low, mut high) = (0, limit);
    while low < high {
        let middle = high - (high - low) / 2;
        if f64::from(middle) <= value {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// The value to draw: `None` when it is missing, and zero when it is negative.
pub fn to_drawn_value(value: Option<f64>) -> Option<f64> {
    value
        .filter(|value| value.is_finite())
        .map(|value| value.max(0.0))
}

/// The largest value above zero, among those that are not missing.
pub fn find_peak(values: impl IntoIterator<Item = Option<f64>>) -> Option<f64> {
    values
        .into_iter()
        .filter_map(to_drawn_value)
        .filter(|value| *value > 0.0)
        .reduce(f64::max)
}

#[cfg(test)]
mod tests {
    use super::{find_peak, to_drawn_value, to_whole_cells};

    #[test]
    fn a_value_is_rounded_down_and_kept_in_range() {
        for (value, expected) in [
            (-1.0, 0),
            (0.0, 0),
            (0.99, 0),
            (1.0, 1),
            (47.999, 47),
            (48.0, 48),
            (48.5, 48),
            (f64::INFINITY, 48),
            (f64::NEG_INFINITY, 0),
            (f64::NAN, 0),
        ] {
            assert_eq!(to_whole_cells(value, 48), expected, "{value}");
        }
        assert_eq!(to_whole_cells(f64::MAX, u16::MAX), u16::MAX);
        assert_eq!(to_whole_cells(5.0, 0), 0);
    }

    #[test]
    fn a_missing_value_is_not_a_zero_and_a_negative_one_is() {
        assert_eq!(to_drawn_value(Some(f64::NAN)), None);
        assert_eq!(to_drawn_value(Some(f64::INFINITY)), None);
        assert_eq!(to_drawn_value(Some(-3.0)), Some(0.0));
        assert_eq!(find_peak([None, Some(-1.0), Some(0.0)]), None);
        assert_eq!(find_peak([Some(2.0), Some(f64::NAN), Some(7.5)]), Some(7.5));
    }
}
```

In `crates/avandar-tui-charts/src/glyph.rs`, replace:

```rust
//! the glyphs measured in every supported terminal.
```

with:

```rust
//! the glyphs measured in every supported terminal.

/// Vertical bars, from one eighth of a cell to a whole one.
pub const VERTICAL_EIGHTHS: [char; 8] = [
    '\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}', '\u{2588}',
];
```

Create `crates/avandar-tui-charts/src/sparkline.rs`:

```rust
//! A series in one row of text.

use avandar_tui_widgets::style::width::WidthLimit;

use crate::{
    cells::{find_peak, to_drawn_value, to_whole_cells},
    glyph::VERTICAL_EIGHTHS,
};

/// One cell per value, scaled from zero to the largest. A missing value is a
/// blank cell. With `Cells(width)`, only the last `width` values are drawn,
/// and the scale is that of the values drawn.
#[must_use]
pub fn build_sparkline(values: &[Option<f64>], width: WidthLimit) -> String {
    let num_skipped = match width {
        WidthLimit::Natural => 0,
        WidthLimit::Cells(width) => values.len().saturating_sub(usize::from(width)),
    };
    let drawn = &values[num_skipped..];
    // With no value above zero, every recorded one is on the floor.
    let maximum = find_peak(drawn.iter().copied()).unwrap_or(1.0);
    drawn
        .iter()
        .map(|value| to_drawn_value(*value).map_or(' ', |value| choose_block(value, maximum)))
        .collect()
}

fn choose_block(value: f64, maximum: f64) -> char {
    let step = to_whole_cells((value / maximum * 7.0).round(), 7);
    VERTICAL_EIGHTHS[usize::from(step)]
}
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub mod format;
mod glyph;

pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
```

with:

```rust
mod cells;
pub mod format;
mod glyph;
pub mod sparkline;

pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
pub use sparkline::build_sparkline;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts`

Expected: PASS, 3 unit tests, 2 in `dependencies` and 8 in `parts`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): draw a series as a sparkline"
```

### Task 3: Bars

**Files:**

- Create: `crates/avandar-tui-charts/src/bar.rs`, `src/row.rs`, `src/widget.rs`, `src/widget/tests.rs`,
  `tests/parts/bar.rs`, `tests/parts/support.rs`
- Change: `src/lib.rs`, `src/cells.rs`, `src/glyph.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

`support.rs` holds what every part is checked for: its lines stay inside the
size, neighbors with equal styles share a span, and its widget draws the same
cells as its lines. The later tasks use it too.

Use the three-cell check below as an independent regression. A whole
span containing U+0644 U+0627 can measure one cell while its graphemes
occupy two. A comparison with `Line::render` or `Text::render` alone
can hide an overwritten second cell. Run the focused test with the
original `line.render(row, buffer)` first. Expect X in column 1. Then
use `Buffer::set_line`, which advances by the cells actually written.
Keep the existing broad comparisons for ordinary rows.

Create `crates/avandar-tui-charts/src/widget/tests.rs`. The chart has no
source map of its own. Verify positions in the buffer independently of the
width calculation. The source map is checked by style and document tests.

```rust
//! Column placement across styled spans.

use super::*;

#[test]
fn chart_cells_follow_graphemes() {
    use ratatui::style::{Color, Stylize};
    for line in [
        Line::from(vec!["\u{0644}\u{0627}".red(), "X".blue()]),
        Line::from(vec!["\u{0644}".red(), "\u{0627}".red(), "X".blue()]),
    ] {
        let area = Rect::new(0, 0, 3, 1);
        let mut buffer = Buffer::empty(area);
        draw_lines(&[line], area, &mut buffer);
        for (column, symbol) in [(0, "\u{0644}"), (1, "\u{0627}"), (2, "X")] {
            assert_eq!(buffer[(column, 0)].symbol(), symbol);
            let expected = if column == 2 { Color::Blue } else { Color::Red };
            assert_eq!(buffer[(column, 0)].fg, expected);
        }
    }
}
```

When `widget.rs` is wired in Step 3 run
`cargo test -p avandar-tui-charts --lib chart_cells_follow_graphemes`
before and after the change in `draw_lines`.

Create `crates/avandar-tui-charts/tests/parts/support.rs`:

```rust
//! What the tests of every part share.

use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::{cell_width, text_to_portable},
};
use ratatui::{
    buffer::{Buffer, Cell},
    layout::{Rect, Size},
    style::{Color, Modifier, Style},
    text::{Line, Text},
    widgets::Widget,
};

/// Texts that terminals, or a careless rewrite, would change: a joined
/// family, a skin tone, a variation selector, a zero-width space, a letter
/// and its accent, wide characters, a tab and a line break.
pub const TRICKY_TEXTS: [&str; 8] = [
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "\u{1F44D}\u{1F3FD}",
    "\u{2764}\u{FE0F}",
    "a\u{200B}b",
    "cafe\u{301}",
    "\u{6F22}\u{5B57}",
    "c\td",
    "e\nf",
];

/// The text of one line.
pub fn to_text(line: &Line<'_>) -> String {
    line.spans.iter().map(|span| &*span.content).collect()
}

/// The text of every line.
pub fn to_texts(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(to_text).collect()
}

/// Every palette, plain and with an app's own look for some roles.
pub fn create_themes() -> Vec<Theme> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    [
        Palette::Dark,
        Palette::Light,
        Palette::Unknown,
        Palette::NoColor,
    ]
    .into_iter()
    .map(Theme::from_palette)
    .flat_map(|theme| {
        let changed = theme
            .with_role(Role::Value, bold.fg(Color::LightYellow))
            .with_role(Role::Muted, bold.bg(Color::Blue));
        [theme, changed]
    })
    .collect()
}

/// Checks what every part promises: its lines stay inside, neighbors with
/// equal styles share a span, and its widget draws the cells of those lines
/// and no others. Every size up to 40 by 12 with one theme, two sizes with
/// every theme.
pub fn check_part<Part: Widget>(
    to_lines: impl Fn(Size, &Theme) -> Vec<Line<'static>>,
    to_widget: impl Fn(&Theme) -> Part,
) {
    let check = |width, height, theme: &Theme| {
        let lines = to_lines(Size::new(width, height), theme);
        for line in &lines {
            check_line(line, width);
        }
        assert_same_cells(Rect::new(2, 1, width, height), lines, to_widget(theme));
    };
    let themes = create_themes();
    for width in 0..=40 {
        for height in 0..=12 {
            check(width, height, &themes[0]);
        }
    }
    for theme in &themes {
        check(40, 12, theme);
        check(23, 4, theme);
    }
    // An area that leaves the screen is clipped.
    let mut screen = Buffer::empty(Rect::new(0, 0, 10, 5));
    to_widget(&themes[0]).render(Rect::new(3, 2, 40, 12), &mut screen);
}

fn check_line(line: &Line<'_>, width: u16) {
    let text = to_text(line);
    assert!(cell_width(&text) <= usize::from(width), "{width}: {text:?}");
    assert_eq!(text, text_to_portable(&text));
    let mut neighbors = line.spans.windows(2);
    assert!(
        neighbors.all(|pair| pair[0].style != pair[1].style),
        "{line:?}"
    );
}

fn assert_same_cells(area: Rect, lines: Vec<Line<'static>>, widget: impl Widget) {
    let mut expected = Buffer::filled(Rect::new(0, 0, 45, 15), Cell::new("#"));
    let mut drawn = expected.clone();
    Text::from(lines).render(area, &mut expected);
    widget.render(area, &mut drawn);
    assert_eq!(drawn, expected, "{area:?}");
}
```

Create `crates/avandar-tui-charts/tests/parts/bar.rs`:

```rust
use avandar_tui_charts::{BarChart, BarChartSettings, BarRow, build_bar};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::{WidthLimit, text_to_portable},
};
use ratatui::style::{Color, Style};

use crate::support::{TRICKY_TEXTS, check_part, to_text, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

fn pages_read() -> BarChart {
    BarChart::new([
        BarRow::new("Mon", Some(6.0), "6 p"),
        BarRow::new("Tuesday", Some(12.0), "12 p"),
        BarRow::new("Wed", Some(0.0), "0 p"),
        BarRow::new("Thu", None, "\u{2014}").with_note("  (away)"),
    ])
}

#[test]
fn a_bar_is_drawn_to_an_eighth_of_a_cell() {
    for (value, maximum, width, expected) in [
        (12.5, 12.5, 8, "████████"),
        (6.0, 12.0, 8, "████"),
        (1.0, 9.0, 8, "█"),
        (7.0, 12.0, 34, "███████████████████▉"),
        (11.9, 12.0, 34, "█████████████████████████████████▊"),
        (3.0, 7.0, 5, "██▎"),
    ] {
        assert_eq!(build_bar(value, maximum, width), expected, "{value}");
    }
}

#[test]
fn a_sliver_shows_and_a_bar_never_passes_its_width() {
    assert_eq!(build_bar(0.01, 12.0, 8), "▏");
    assert_eq!(build_bar(20.0, 12.0, 4), "████");
    assert_eq!(build_bar(0.1 + 0.2, 0.3, 10), "██████████");
    assert_eq!(build_bar(0.7, 1.0, 10), "███████");
}

#[test]
fn nothing_to_draw_is_an_empty_bar() {
    for (value, maximum, width) in [
        (0.0, 12.0, 8),
        (-1.0, 12.0, 8),
        (5.0, 0.0, 8),
        (5.0, 12.0, 0),
        (f64::NAN, 12.0, 8),
        (f64::INFINITY, 12.0, 8),
        (5.0, f64::INFINITY, 8),
    ] {
        assert_eq!(build_bar(value, maximum, width), "", "{value} of {maximum}");
    }
}

#[test]
fn printed_rows_line_up_on_one_scale() {
    let mut settings = BarChartSettings::default();
    settings.bar_width = 8;
    let lines = pages_read()
        .with_settings(settings)
        .to_lines(WidthLimit::Natural, &theme());
    assert_eq!(
        to_texts(&lines),
        [
            "Mon      6 p ████",
            "Tuesday 12 p ████████",
            "Wed      0 p ",
            "Thu        \u{2014}   (away)",
        ]
    );
}

#[test]
fn a_narrow_row_loses_its_bar_and_then_its_text() {
    let draw = |width| to_texts(&pages_read().to_lines(WidthLimit::Cells(width), &theme()));
    assert_eq!(draw(17)[1], "Tuesday 12 p ████");
    assert_eq!(draw(16)[1], "Tuesday 12 p ");
    assert_eq!(draw(16)[3], "Thu        \u{2014}   …");
    assert_eq!(draw(6), ["Mon  …", "Tuesd…", "Wed  …", "Thu  …"]);
    assert_eq!(draw(0), [""; 0]);
}

#[test]
fn the_peak_is_the_largest_value_above_zero() {
    assert_eq!(pages_read().peak(), Some(12.0));
    let nothing =
        [Some(0.0), None, Some(-3.0), Some(f64::NAN)].map(|value| BarRow::new("", value, ""));
    assert_eq!(BarChart::new(nothing).peak(), None);
    assert_eq!(BarChart::new([]).peak(), None);
}

#[test]
fn a_row_has_one_style_and_its_note_is_muted() {
    let green = Style::new().fg(Color::Green);
    let row = BarRow::new("Mon", Some(1.0), "1")
        .with_paint(green)
        .with_note(" so far");
    let lines = BarChart::new([row, BarRow::new("Tue", Some(1.0), "1")])
        .to_lines(WidthLimit::Natural, &theme());
    let styles: Vec<_> = lines[0].spans.iter().map(|span| span.style).collect();
    assert_eq!(styles, [green, theme().style(Role::Muted)]);
    assert_eq!(lines[1].spans[0].style, theme().style(Role::Value));
}

#[test]
fn the_settings_start_from_the_documented_values() {
    let settings = BarChartSettings::default();
    let widths = (
        settings.bar_width,
        settings.minimum_label_width,
        settings.minimum_figure_width,
    );
    assert_eq!(widths, (34, 0, 0));
}

#[test]
fn text_is_untouched_when_printed_and_portable_on_a_screen() {
    for text in TRICKY_TEXTS {
        let chart = BarChart::new([BarRow::new(text, Some(1.0), text).with_note(text)]);
        let printed = to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]);
        assert_eq!(printed.matches(text).count(), 3, "{printed:?}");
        let shown = to_text(&chart.to_lines(WidthLimit::Cells(80), &theme())[0]);
        assert_eq!(
            shown.matches(&*text_to_portable(text)).count(),
            3,
            "{shown:?}"
        );
    }
}

#[test]
fn the_widget_draws_the_lines() {
    let unusual = BarChart::new(TRICKY_TEXTS.map(|text| BarRow::new(text, Some(f64::NAN), text)));
    for chart in [pages_read(), unusual, BarChart::new([])] {
        check_part(
            |size, theme| {
                let mut lines = chart.to_lines(WidthLimit::Cells(size.width), theme);
                lines.truncate(usize::from(size.height));
                lines
            },
            |theme| chart.to_widget(theme),
        );
    }
}
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod format;
mod sparkline;
```

with:

```rust
mod bar;
mod format;
mod sparkline;
mod support;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts bar`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::BarChart` `` and three more names.

- [ ] **Step 3: Write the shared row and widget, then the bars**

In `crates/avandar-tui-charts/src/cells.rs`, replace:

```rust

/// The value to draw: `None` when it is missing, and zero when it is negative.
```

with:

```rust

/// `length` as a `u16`, or the largest one when it is longer.
pub fn to_u16(length: usize) -> u16 {
    u16::try_from(length).unwrap_or(u16::MAX)
}

/// The value to draw: `None` when it is missing, and zero when it is negative.
```

In `crates/avandar-tui-charts/src/cells.rs`, replace:

```rust
    use super::{find_peak, to_drawn_value, to_whole_cells};
```

with:

```rust
    use super::{find_peak, to_drawn_value, to_u16, to_whole_cells};
```

In `crates/avandar-tui-charts/src/cells.rs`, replace:

```rust
        assert_eq!(to_whole_cells(5.0, 0), 0);
```

with:

```rust
        assert_eq!(to_whole_cells(5.0, 0), 0);
        assert_eq!(to_u16(70_000), u16::MAX);
```

In `crates/avandar-tui-charts/src/glyph.rs`, replace:

```rust
//! the glyphs measured in every supported terminal.
```

with:

```rust
//! the glyphs measured in every supported terminal.

/// Horizontal bars, from one eighth of a cell to a whole one.
pub const HORIZONTAL_EIGHTHS: [char; 8] = [
    '\u{258F}', '\u{258E}', '\u{258D}', '\u{258C}', '\u{258B}', '\u{258A}', '\u{2589}', '\u{2588}',
];
```

Create `crates/avandar-tui-charts/src/row.rs`:

```rust
//! Building one row out of styled pieces.

use std::borrow::Cow;

use avandar_tui_widgets::style::width::{WidthLimit, cell_width, text_to_portable};
use ratatui::{
    style::Style,
    text::{Line, Span},
};

/// Pieces of a row. Neighbors with equal styles become one span, so an app
/// that turns lines into escape codes writes one code per run.
#[derive(Debug, Default)]
pub struct RowBuilder {
    spans: Vec<Span<'static>>,
}

impl RowBuilder {
    /// Adds `text` at the end of the row.
    pub fn push(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        match self.spans.last_mut() {
            Some(last) if last.style == style => last.content.to_mut().push_str(text),
            _ => self.spans.push(Span::styled(text.to_owned(), style)),
        }
    }

    /// The row. Its text keeps every character, line breaks included.
    pub fn into_line(self) -> Line<'static> {
        Line::default().spans(self.spans)
    }
}

/// `text` as `limit` wants it: portable on a screen, untouched otherwise.
pub fn to_drawn_text(text: &str, limit: WidthLimit) -> Cow<'_, str> {
    match limit {
        WidthLimit::Natural => Cow::Borrowed(text),
        WidthLimit::Cells(_) => text_to_portable(text),
    }
}

/// The width of a column: its widest text, and at least `minimum`.
pub fn measure_column<'a>(texts: impl IntoIterator<Item = &'a str>, minimum: u16) -> usize {
    texts
        .into_iter()
        .map(cell_width)
        .fold(usize::from(minimum), usize::max)
}

#[cfg(test)]
mod tests {
    use ratatui::style::{Color, Style};

    use super::RowBuilder;

    #[test]
    fn neighbors_with_equal_styles_share_a_span() {
        let red = Style::new().fg(Color::Red);
        let mut row = RowBuilder::default();
        row.push("a", red);
        row.push("", Style::new());
        row.push("b\n", red);
        row.push("c", Style::new());
        let line = row.into_line();
        let pieces: Vec<_> = line.spans.iter().map(|span| &*span.content).collect();
        assert_eq!(pieces, ["ab\n", "c"]);
    }
}
```

Create `crates/avandar-tui-charts/src/widget.rs`:

```rust
//! The one widget every part draws itself with.

use avandar_tui_widgets::style::theme::Theme;
use ratatui::{buffer::Buffer, layout::Rect, text::Line};

#[cfg(test)]
mod tests;

/// A part and a copy of the theme to draw it with. Made by each part's
/// `to_widget`.
#[derive(Debug)]
pub struct ChartWidget<'a, Part> {
    pub(crate) part: &'a Part,
    pub(crate) theme: Theme,
}

impl<'a, Part> ChartWidget<'a, Part> {
    pub(crate) const fn new(part: &'a Part, theme: &Theme) -> Self {
        Self {
            part,
            theme: *theme,
        }
    }
}

/// Draws `lines` from the top left of `area`, one per row. Cells no line
/// reaches keep what they hold.
pub(crate) fn draw_lines(lines: &[Line<'_>], area: Rect, buffer: &mut Buffer) {
    let area = area.intersection(buffer.area);
    for (line, row) in lines.iter().zip(area.rows()) {
        if row.width > 0 && !line.spans.is_empty() {
            buffer.set_style(row, line.style);
            buffer.set_line(row.x, row.y, line, row.width);
        }
    }
}
```

Create `crates/avandar-tui-charts/src/bar.rs`:

```rust
//! Horizontal bars, one per row.

use avandar_tui_widgets::style::{
    fit::truncate_line,
    theme::{Paint, Role, Theme},
    width::WidthLimit,
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect},
    text::Line,
    widgets::Widget,
};

use crate::{
    cells::{find_peak, to_u16, to_whole_cells},
    format::pad_to_width,
    glyph::HORIZONTAL_EIGHTHS,
    row::{RowBuilder, measure_column, to_drawn_text},
    widget::{ChartWidget, draw_lines},
};

/// Bars narrower than this say nothing, so they are left out.
const MINIMUM_BAR_WIDTH: u16 = 4;

/// A horizontal bar `width` cells wide, filled to `value / maximum` at an
/// eighth of a cell. Empty for zero, and at least one eighth for anything
/// above it.
#[must_use]
pub fn build_bar(value: f64, maximum: f64, width: u16) -> String {
    let is_drawable = |number: f64| number.is_finite() && number > 0.0;
    if !is_drawable(value) || !is_drawable(maximum) || width == 0 {
        return String::new();
    }
    let filled = (value / maximum).clamp(0.0, 1.0) * f64::from(width);
    let num_whole = to_whole_cells(filled, width);
    let remainder = filled - f64::from(num_whole);
    let [.., full] = HORIZONTAL_EIGHTHS;
    let mut bar = full.to_string().repeat(usize::from(num_whole));
    if num_whole < width && remainder > 0.0 {
        let num_eighths = to_whole_cells((remainder * 8.0).ceil(), 8).max(1);
        bar.push(HORIZONTAL_EIGHTHS[usize::from(num_eighths) - 1]);
    }
    bar
}

/// One row of a [`BarChart`].
#[derive(Debug, Clone, PartialEq)]
pub struct BarRow {
    label: String,
    value: Option<f64>,
    figure: String,
    paint: Paint,
    note: String,
}

impl BarRow {
    /// `figure` is the value as the app writes it. `None` draws no bar.
    pub fn new(label: impl Into<String>, value: Option<f64>, figure: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value,
            figure: figure.into(),
            paint: Paint::Role(Role::Value),
            note: String::new(),
        }
    }

    /// The style of the whole row except its note. Default: `Role::Value`.
    #[must_use]
    pub fn with_paint(mut self, paint: impl Into<Paint>) -> Self {
        self.paint = paint.into();
        self
    }

    /// Text after the bar, with its own leading spaces. Drawn muted.
    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
}

/// How wide the columns of a [`BarChart`] are.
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

impl Default for BarChartSettings {
    fn default() -> Self {
        Self {
            bar_width: 34,
            minimum_label_width: 0,
            minimum_figure_width: 0,
        }
    }
}

/// One labelled bar per row, all on one scale from zero to the largest value.
#[derive(Debug, Clone, PartialEq)]
pub struct BarChart {
    rows: Vec<BarRow>,
    settings: BarChartSettings,
}

/// Cells for the label, the figure and the bar.
#[derive(Debug, Clone, Copy)]
struct Widths {
    label: usize,
    figure: usize,
    bar: u16,
}

impl BarChart {
    /// Rows from top to bottom, in the order given.
    pub fn new(rows: impl IntoIterator<Item = BarRow>) -> Self {
        Self {
            rows: rows.into_iter().collect(),
            settings: BarChartSettings::default(),
        }
    }

    /// The same chart with other column widths.
    #[must_use]
    pub const fn with_settings(mut self, settings: BarChartSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The largest value, or `None` when no row has one above zero. The app
    /// asks this before it decides to draw at all.
    #[must_use]
    pub fn peak(&self) -> Option<f64> {
        find_peak(self.rows.iter().map(|row| row.value))
    }

    /// One line per row. Bars and then text give way when `width` is narrow.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        if width == WidthLimit::Cells(0) {
            return Vec::new();
        }
        let widths = self.measure(width);
        let peak = self.peak().unwrap_or_default();
        self.rows
            .iter()
            .map(|row| row.to_line(peak, widths, width, theme))
            .map(|line| match width {
                WidthLimit::Natural => line,
                WidthLimit::Cells(width) => truncate_line(&line, usize::from(width)),
            })
            .collect()
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    fn measure(&self, limit: WidthLimit) -> Widths {
        let settings = &self.settings;
        let labels: Vec<_> = self
            .rows
            .iter()
            .map(|row| to_drawn_text(&row.label, limit))
            .collect();
        let figures: Vec<_> = self
            .rows
            .iter()
            .map(|row| to_drawn_text(&row.figure, limit))
            .collect();
        let label = measure_column(
            labels.iter().map(AsRef::as_ref),
            settings.minimum_label_width,
        );
        let figure = measure_column(
            figures.iter().map(AsRef::as_ref),
            settings.minimum_figure_width,
        );
        let bar = match limit {
            WidthLimit::Natural => settings.bar_width,
            WidthLimit::Cells(width) => {
                let num_free = to_u16(usize::from(width).saturating_sub(label + figure + 2));
                Some(num_free.min(settings.bar_width))
                    .filter(|bar| *bar >= MINIMUM_BAR_WIDTH)
                    .unwrap_or_default()
            }
        };
        Widths { label, figure, bar }
    }
}

impl BarRow {
    fn to_line(
        &self,
        peak: f64,
        widths: Widths,
        limit: WidthLimit,
        theme: &Theme,
    ) -> Line<'static> {
        let style = self.paint.to_style(theme);
        let label = to_drawn_text(&self.label, limit);
        let figure = to_drawn_text(&self.figure, limit);
        let mut row = RowBuilder::default();
        row.push(
            &pad_to_width(&label, widths.label, HorizontalAlignment::Left),
            style,
        );
        row.push(" ", style);
        row.push(
            &pad_to_width(&figure, widths.figure, HorizontalAlignment::Right),
            style,
        );
        row.push(" ", style);
        row.push(
            &build_bar(self.value.unwrap_or_default(), peak, widths.bar),
            style,
        );
        row.push(&to_drawn_text(&self.note, limit), theme.style(Role::Muted));
        row.into_line()
    }
}

impl Widget for ChartWidget<'_, BarChart> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self
            .part
            .to_lines(WidthLimit::Cells(area.width), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust

mod cells;
```

with:

```rust

pub mod bar;
mod cells;
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub mod sparkline;

pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
pub use sparkline::build_sparkline;
```

with:

```rust
mod row;
pub mod sparkline;
pub mod widget;

pub use avandar_tui_widgets::style::theme::Paint;
pub use bar::{BarChart, BarChartSettings, BarRow, build_bar};
pub use format::{MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing};
pub use sparkline::build_sparkline;
pub use widget::ChartWidget;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts`

Expected: PASS, 5 unit tests, 2 in `dependencies` and 18 in `parts`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): draw labelled bars on one scale"
```

### Task 4: Marks to cells

**Files:**

- Create: `crates/avandar-tui-charts/src/stripes/mod.rs`,
  `src/stripes/raster.rs`, `tests/parts/stripe_raster.rs`
- Change: `src/lib.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-charts/tests/parts/stripe_raster.rs`:

```rust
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
fn a_whole_day_lands_where_it_did_before() {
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
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod sparkline;
```

with:

```rust
mod sparkline;
mod stripe_raster;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts stripe_raster`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::StripeCell` `` and three more names.

- [ ] **Step 3: Write the rasterizer**

A band compares the middle of each cell instead of computing its ends, so the
rounding is that of the comparison in the spec's table.

Create `crates/avandar-tui-charts/src/stripes/raster.rs`:

```rust
//! Placing marks into the cells of a strip.

use std::ops::Range;

use crate::cells::to_whole_cells;

/// Where a mark falls, as fractions of the row's period from 0.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StripeSpan {
    /// Every cell whose middle is in `from..to`. For backgrounds.
    Band {
        /// Where it starts.
        from: f64,
        /// Where it ends.
        to: f64,
    },
    /// Every cell `from..to` touches. For things that lasted.
    Block {
        /// Where it starts.
        from: f64,
        /// Where it ends.
        to: f64,
    },
    /// The one cell that holds `at`. For things that happened.
    Tick {
        /// Where it falls.
        at: f64,
    },
}

/// A span and what it is. `Kind` is the app's own type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripeMark<Kind> {
    /// Where it falls.
    pub span: StripeSpan,
    /// What it is.
    pub kind: Kind,
}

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
#[must_use]
pub fn rasterize_stripe<Kind: Copy>(
    marks: &[StripeMark<Kind>],
    elapsed: Option<f64>,
    num_cells: u16,
) -> Vec<StripeCell<Kind>> {
    let mut cells = vec![StripeCell::Empty; usize::from(num_cells)];
    for mark in marks {
        if let Some(range) = find_cells(mark.span, num_cells) {
            cells[range].fill(StripeCell::Marked(mark.kind));
        }
    }
    if let Some(elapsed) = elapsed.filter(|elapsed| elapsed.is_finite()) {
        let num_elapsed = to_whole_cells((elapsed * f64::from(num_cells)).ceil(), num_cells);
        cells[usize::from(num_elapsed)..].fill(StripeCell::Pending);
    }
    cells
}

/// The cells `span` covers, or `None` when it covers none.
fn find_cells(span: StripeSpan, num_cells: u16) -> Option<Range<usize>> {
    let cells = f64::from(num_cells);
    let to_cell = |cell: f64| usize::from(to_whole_cells(cell, num_cells));
    let (first, end) = match span {
        StripeSpan::Band { from, to } => {
            let (from, to) = clamp_ends(from, to)?;
            (
                count_middles_before(from, num_cells),
                count_middles_before(to, num_cells),
            )
        }
        StripeSpan::Block { from, to } => {
            let (from, to) = clamp_ends(from, to)?;
            (to_cell(from * cells), to_cell((to * cells).ceil()))
        }
        StripeSpan::Tick { at } => {
            let last = usize::from(num_cells).checked_sub(1)?;
            let cell = to_cell(clamp_position(at)? * cells).min(last);
            (cell, cell + 1)
        }
    };
    (first < end).then_some(first..end)
}

/// How many cells have their middle before `position`.
fn count_middles_before(position: f64, num_cells: u16) -> usize {
    (0..num_cells)
        .take_while(|cell| (f64::from(*cell) + 0.5) / f64::from(num_cells) < position)
        .count()
}

/// Both ends inside the period, or `None` when one is missing or they are the
/// wrong way around.
fn clamp_ends(from: f64, to: f64) -> Option<(f64, f64)> {
    let ends = (clamp_position(from)?, clamp_position(to)?);
    (from <= to).then_some(ends)
}

/// `position` inside the period, or `None` when it is missing.
pub fn clamp_position(position: f64) -> Option<f64> {
    position.is_finite().then(|| position.clamp(0.0, 1.0))
}
```

Create `crates/avandar-tui-charts/src/stripes/mod.rs`:

```rust
//! One strip of cells per period, with marks where things happened.
//!
//! Positions are fractions of the row's own period, so a day of 23 or 25
//! hours fills its strip.

mod raster;

pub use raster::{StripeCell, StripeMark, StripeSpan, rasterize_stripe};
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub mod sparkline;
```

with:

```rust
pub mod sparkline;
pub mod stripes;
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub use sparkline::build_sparkline;
```

with:

```rust
pub use sparkline::build_sparkline;
pub use stripes::{StripeCell, StripeMark, StripeSpan, rasterize_stripe};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts --test parts`

Expected: PASS, 25 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): place marks into the cells of a strip"
```

### Task 5: The stripe chart

**Files:**

- Create: `crates/avandar-tui-charts/src/stripes/ruler.rs`,
  `tests/parts/stripe_chart.rs`
- Change: `src/stripes/mod.rs`, `src/row.rs`, `src/glyph.rs`, `src/lib.rs`,
  `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-charts/tests/parts/stripe_chart.rs`:

```rust
use avandar_tui_charts::{
    Paint, StripeChart, StripeGlyph, StripeMark, StripeRow, StripeSettings, StripeSpan, StripeTick,
};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::{WidthLimit, text_to_portable},
};
use ratatui::style::{Color, Style};

use crate::support::{TRICKY_TEXTS, check_part, to_text, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

const fn block(from: f64, to: f64, symbol: char) -> StripeMark<StripeGlyph> {
    let paint = Paint::Role(Role::Info);
    StripeMark {
        span: StripeSpan::Block { from, to },
        kind: StripeGlyph { symbol, paint },
    }
}

fn ruler(opening_hour: f64) -> [StripeTick; 4] {
    [0.0, 6.0, 12.0, 18.0].map(|hour: f64| StripeTick {
        position: (hour - opening_hour).rem_euclid(24.0) / 24.0,
        label: format!("{hour:02.0}"),
    })
}

fn settings(num_cells: u16, cell_multiple: u16) -> StripeSettings {
    let mut settings = StripeSettings::default();
    settings.num_cells = num_cells;
    settings.cell_multiple = cell_multiple;
    settings
}

/// Two days a machine was busy, eight cells each.
fn busy_days() -> StripeChart {
    StripeChart::new([
        StripeRow::new("Mon", vec![block(0.0, 0.5, '#')]).with_figure("12h"),
        StripeRow::new("Tuesday", vec![block(0.25, 0.5, '#')])
            .with_figure("6h")
            .with_elapsed(0.5),
    ])
    .with_settings(settings(8, 4))
}

#[test]
fn printed_rows_line_up_under_the_ruler() {
    let lines = busy_days()
        .with_ruler(ruler(0.0))
        .to_lines(WidthLimit::Natural, &theme());
    assert_eq!(
        to_texts(&lines),
        [
            "        00061218",
            "Mon    │####    │12h",
            "Tuesday│  ##    │ 6h",
        ]
    );
    assert_eq!(busy_days().to_lines(WidthLimit::Natural, &theme()).len(), 2);
}

#[test]
fn a_ruler_label_starts_at_the_cell_that_holds_it() {
    for (opening_hour, expected) in [
        (0.0, "00          06          12          18          "),
        (20.0, "        00          06          12          18  "),
        (19.25, "          00          06          12          18"),
        (23.5, " 00          06          12          18         "),
    ] {
        let chart = StripeChart::new([]).with_ruler(ruler(opening_hour));
        let line = to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]);
        assert_eq!(line.strip_prefix(' '), Some(expected), "{opening_hour}");
    }
}

#[test]
fn a_ruler_label_ends_with_its_strip_and_covers_an_earlier_one() {
    let draw = |ticks: &[(f64, &str)]| {
        let ticks = ticks.iter().map(|&(position, label)| StripeTick {
            position,
            label: label.into(),
        });
        let chart = StripeChart::new([])
            .with_ruler(ticks)
            .with_settings(settings(8, 4));
        to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]).split_off(1)
    };
    assert_eq!(
        draw(&[(0.75, "noon"), (1.0, "end"), (f64::NAN, "?")]),
        "      no"
    );
    assert_eq!(draw(&[(0.0, "abcdef"), (0.25, "XY")]), "abXYef  ");
    // Half of a wide character is not a character.
    assert_eq!(
        draw(&[(0.0, "\u{6F22}\u{5B57}"), (0.125, "X")]),
        " X\u{5B57}    "
    );
    assert_eq!(draw(&[(0.25, "\u{6F22}"), (0.125, "XY")]), " XY     ");
    assert_eq!(draw(&[(0.875, "\u{6F22}")]), "        ");
}

#[test]
fn a_narrow_strip_keeps_whole_steps_and_then_gives_up_its_figures() {
    let draw = |width| to_texts(&busy_days().to_lines(WidthLimit::Cells(width), &theme()));
    assert_eq!(draw(20)[0], "Mon    │####    │12h");
    assert_eq!(draw(19)[0], "Mon    │##  │12h");
    assert_eq!(draw(16)[0], "Mon    │##  │12h");
    assert_eq!(draw(15)[0], "Mon    │##  │");
    assert_eq!(draw(13)[0], "Mon    │##  │");
    assert_eq!(draw(12)[0], "Mon    │## …");
    assert_eq!(draw(3)[0], "Mo…");
    assert_eq!(draw(0), [""; 0]);
}

#[test]
fn a_step_of_zero_cells_counts_as_one() {
    let chart = busy_days().with_settings(settings(8, 0));
    assert_eq!(
        to_texts(&chart.to_lines(WidthLimit::Cells(19), &theme()))[0],
        "Mon    │####   │12h"
    );
    let empty = busy_days().with_settings(settings(0, 0));
    assert_eq!(
        to_texts(&empty.to_lines(WidthLimit::Cells(40), &theme()))[0],
        "Mon    ││12h"
    );
}

#[test]
fn each_piece_has_its_style_unless_the_row_has_one() {
    let green = Style::new().fg(Color::Green);
    let rows = [
        StripeRow::new("Mon", vec![block(0.0, 0.5, '#')]).with_figure("12h"),
        StripeRow::new("Tue", vec![block(0.0, 0.5, '#')])
            .with_figure("12h")
            .with_paint(green),
    ];
    let lines = StripeChart::new(rows)
        .with_ruler(ruler(0.0))
        .to_lines(WidthLimit::Natural, &theme());
    let styles: Vec<_> = lines[1].spans.iter().map(|span| span.style).collect();
    let expected = [
        Role::Accent,
        Role::Muted,
        Role::Info,
        Role::Muted,
        Role::Value,
    ];
    assert_eq!(styles, expected.map(|role| theme().style(role)));
    assert_eq!(lines[0].spans[0].style, theme().style(Role::Muted));
    assert_eq!((lines[2].spans.len(), lines[2].spans[0].style), (1, green));
}

#[test]
fn a_symbol_that_is_not_one_cell_wide_does_not_move_the_strip() {
    let mut wide_border = settings(4, 4);
    wide_border.border = '\u{6F22}';
    let marks = vec![
        block(0.0, 0.25, '\u{6F22}'),
        block(0.25, 0.5, '\t'),
        block(0.5, 0.75, '\u{301}'),
    ];
    let chart = StripeChart::new([StripeRow::new("a", marks)]).with_settings(wide_border);
    assert_eq!(
        to_texts(&chart.to_lines(WidthLimit::Cells(9), &theme())),
        ["a???? ?"]
    );
    let printed = to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]);
    assert_eq!(printed, "a\u{6F22}\u{6F22}\t\u{301} \u{6F22}");
}

#[test]
fn the_settings_start_from_the_documented_values() {
    let settings = StripeSettings::default();
    assert_eq!((settings.num_cells, settings.cell_multiple), (48, 12));
    assert_eq!(
        (settings.minimum_label_width, settings.minimum_figure_width),
        (0, 0)
    );
    assert_eq!(settings.border, '\u{2502}');
}

#[test]
fn text_is_untouched_when_printed_and_portable_on_a_screen() {
    for text in TRICKY_TEXTS {
        let tick = StripeTick {
            position: 0.25,
            label: text.into(),
        };
        let chart = StripeChart::new([StripeRow::new(text, Vec::new()).with_figure(text)])
            .with_ruler([tick]);
        let printed = to_texts(&chart.to_lines(WidthLimit::Natural, &theme()));
        assert_eq!(printed[0].matches(text).count(), 1, "{printed:?}");
        assert_eq!(printed[1].matches(text).count(), 2, "{printed:?}");
        let shown = to_texts(&chart.to_lines(WidthLimit::Cells(80), &theme()));
        let portable = text_to_portable(text);
        assert_eq!(shown[0].matches(&*portable).count(), 1, "{shown:?}");
        assert_eq!(shown[1].matches(&*portable).count(), 2, "{shown:?}");
    }
}

#[test]
fn the_widget_draws_the_lines() {
    let unusual = TRICKY_TEXTS.map(|text| {
        StripeRow::new(text, vec![block(0.0, 1.0, '\u{1F468}')])
            .with_figure(text)
            .with_elapsed(f64::NAN)
    });
    let charts = [
        busy_days().with_ruler(ruler(20.0)),
        StripeChart::new(unusual),
        StripeChart::new([]),
    ];
    for chart in charts {
        check_part(
            |size, theme| {
                let mut lines = chart.to_lines(WidthLimit::Cells(size.width), theme);
                lines.truncate(usize::from(size.height));
                lines
            },
            |theme| chart.to_widget(theme),
        );
    }
}
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod sparkline;
```

with:

```rust
mod sparkline;
mod stripe_chart;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts stripe_chart`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::StripeChart` `` and four more names.

- [ ] **Step 3: Write the ruler and the chart**

The ruler works cell by cell, because a label may cover half of a wide
character of an earlier one. ratatui splits text into clusters but leaves
control characters out, so those are split off first.

In `crates/avandar-tui-charts/src/glyph.rs`, replace:

```rust
/// What stands for a value nobody recorded.
pub const MISSING: &str = "\u{2014}";
```

with:

```rust
/// A vertical line: the sides of a strip and the edge of a scale.
pub const VERTICAL_LINE: char = '\u{2502}';

/// What stands for a value nobody recorded.
pub const MISSING: &str = "\u{2014}";

/// Drawn for an app's symbol that is not one cell wide.
pub const UNFIT_SYMBOL: char = '?';
```

In `crates/avandar-tui-charts/src/row.rs`, replace:

```rust
};
```

with:

```rust
};

use crate::glyph;
```

In `crates/avandar-tui-charts/src/row.rs`, replace:

```rust

/// The width of a column: its widest text, and at least `minimum`.
```

with:

```rust

/// `symbol` as `limit` wants it: on a screen it takes one cell or is replaced.
pub fn to_drawn_symbol(symbol: char, limit: WidthLimit) -> char {
    let is_kept = limit == WidthLimit::Natural || cell_width(symbol.encode_utf8(&mut [0; 4])) == 1;
    if is_kept { symbol } else { glyph::UNFIT_SYMBOL }
}

/// The width of a column: its widest text, and at least `minimum`.
```

Create `crates/avandar-tui-charts/src/stripes/ruler.rs`:

```rust
//! The row of labels above the strips.

use avandar_tui_widgets::style::width::{WidthLimit, cell_width};
use ratatui::{style::Style, text::Span};

use super::{StripeTick, raster::clamp_position};
use crate::{cells::to_whole_cells, row::to_drawn_text};

/// The labels of `ticks` over a strip of `num_cells` cells, each starting at
/// the cell that holds its position. A later label covers an earlier one, and
/// what passes the end of the strip is dropped.
pub fn build_ruler(ticks: &[StripeTick], num_cells: u16, limit: WidthLimit) -> String {
    let mut ruler = Ruler::new(num_cells);
    for tick in ticks {
        if let Some(position) = clamp_position(tick.position) {
            let start = to_whole_cells((position * f64::from(num_cells)).round(), num_cells);
            ruler.write(usize::from(start), &to_drawn_text(&tick.label, limit));
        }
    }
    ruler.into_text()
}

/// The text of every cell. `None` is the second cell of a wide character.
struct Ruler {
    cells: Vec<Option<String>>,
}

impl Ruler {
    fn new(num_cells: u16) -> Self {
        Self {
            cells: vec![Some(" ".to_owned()); usize::from(num_cells)],
        }
    }

    fn write(&mut self, start: usize, label: &str) {
        let mut column = start;
        for cluster in split_clusters(label) {
            let width = cell_width(&cluster);
            if column + width > self.cells.len() {
                return;
            }
            if width == 0 {
                self.attach(column, &cluster);
                continue;
            }
            self.clear(column..column + width);
            self.cells[column] = Some(cluster);
            self.cells[column + 1..column + width].fill(None);
            column += width;
        }
    }

    /// Puts a cluster that takes no cell after the one before `column`.
    fn attach(&mut self, column: usize, cluster: &str) {
        let before = self.cells[..column].iter_mut().rev().flatten().next();
        if let Some(text) = before {
            text.push_str(cluster);
        }
    }

    /// Blanks `range`, and the other half of a wide character it cuts.
    fn clear(&mut self, range: std::ops::Range<usize>) {
        let is_covered = |cell: Option<&Option<String>>| matches!(cell, Some(None));
        let mut start = range.start;
        while is_covered(self.cells.get(start)) {
            start -= 1;
        }
        let mut end = range.end;
        while is_covered(self.cells.get(end)) {
            end += 1;
        }
        self.cells[start..end].fill(Some(" ".to_owned()));
    }

    fn into_text(self) -> String {
        self.cells.into_iter().flatten().collect()
    }
}

/// The grapheme clusters of `text`. ratatui leaves control characters out of
/// a span's clusters, so each one is split off first.
fn split_clusters(text: &str) -> Vec<String> {
    let mut clusters = Vec::new();
    for piece in text.split_inclusive(char::is_control) {
        let printable = piece.strip_suffix(char::is_control).unwrap_or(piece);
        clusters.extend(
            Span::raw(printable)
                .styled_graphemes(Style::new())
                .map(|grapheme| grapheme.symbol.to_owned()),
        );
        let control = &piece[printable.len()..];
        if !control.is_empty() {
            clusters.push(control.to_owned());
        }
    }
    clusters
}
```

In `crates/avandar-tui-charts/src/stripes/mod.rs`, replace:

```rust

pub use raster::{StripeCell, StripeMark, StripeSpan, rasterize_stripe};
```

with:

```rust
mod ruler;

use avandar_tui_widgets::style::{
    fit::truncate_line,
    theme::{Paint, Role, Theme},
    width::WidthLimit,
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect},
    text::Line,
    widgets::Widget,
};

pub use raster::{StripeCell, StripeMark, StripeSpan, rasterize_stripe};

use crate::{
    cells::to_u16,
    format::pad_to_width,
    glyph::VERTICAL_LINE,
    row::{RowBuilder, measure_column, to_drawn_symbol, to_drawn_text},
    widget::{ChartWidget, draw_lines},
};

/// How a mark is drawn in a [`StripeChart`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripeGlyph {
    /// One character, one cell wide.
    pub symbol: char,
    /// Its style.
    pub paint: Paint,
}

/// One period of a [`StripeChart`].
#[derive(Debug, Clone, PartialEq)]
pub struct StripeRow {
    label: String,
    marks: Vec<StripeMark<StripeGlyph>>,
    elapsed: Option<f64>,
    figure: String,
    paint: Option<Paint>,
}

impl StripeRow {
    /// A row with its marks, where a later mark covers an earlier one.
    pub fn new(label: impl Into<String>, marks: Vec<StripeMark<StripeGlyph>>) -> Self {
        Self {
            label: label.into(),
            marks,
            elapsed: None,
            figure: String::new(),
            paint: None,
        }
    }

    /// The share of the period that has passed. Default: all of it.
    #[must_use]
    pub const fn with_elapsed(mut self, elapsed: f64) -> Self {
        self.elapsed = Some(elapsed);
        self
    }

    /// Text after the strip, aligned right.
    #[must_use]
    pub fn with_figure(mut self, figure: impl Into<String>) -> Self {
        self.figure = figure.into();
        self
    }

    /// One style for the whole row, in place of a style per piece.
    #[must_use]
    pub fn with_paint(mut self, paint: impl Into<Paint>) -> Self {
        self.paint = Some(paint.into());
        self
    }
}

/// A label above the strips, starting at the cell that holds `position`.
#[derive(Debug, Clone, PartialEq)]
pub struct StripeTick {
    /// A fraction of the period, from 0.0 to 1.0.
    pub position: f64,
    /// The text.
    pub label: String,
}

/// The sizes and the border of a [`StripeChart`].
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripeSettings {
    /// Cells per strip when there is room. Default 48, half an hour each for
    /// a day.
    pub num_cells: u16,
    /// A narrower strip has a multiple of this many cells. Default 12.
    pub cell_multiple: u16,
    /// The label column is at least this wide. Default 0.
    pub minimum_label_width: u16,
    /// The figure column is at least this wide. Default 0.
    pub minimum_figure_width: u16,
    /// The character on each side of a strip. Default U+2502.
    pub border: char,
}

impl Default for StripeSettings {
    fn default() -> Self {
        Self {
            num_cells: 48,
            cell_multiple: 12,
            minimum_label_width: 0,
            minimum_figure_width: 0,
            border: VERTICAL_LINE,
        }
    }
}

/// Strips one above the other, with an optional ruler.
#[derive(Debug, Clone, PartialEq)]
pub struct StripeChart {
    rows: Vec<StripeRow>,
    ticks: Vec<StripeTick>,
    settings: StripeSettings,
}

/// Cells for each column. No figure column when there is no room for it.
#[derive(Debug, Clone, Copy)]
struct Widths {
    label: usize,
    strip: u16,
    figure: Option<usize>,
}

impl StripeChart {
    /// Rows from top to bottom, in the order given.
    pub fn new(rows: impl IntoIterator<Item = StripeRow>) -> Self {
        Self {
            rows: rows.into_iter().collect(),
            ticks: Vec::new(),
            settings: StripeSettings::default(),
        }
    }

    /// The labels of the ruler row. Without any there is no ruler.
    #[must_use]
    pub fn with_ruler(mut self, ticks: impl IntoIterator<Item = StripeTick>) -> Self {
        self.ticks = ticks.into_iter().collect();
        self
    }

    /// The same chart with other sizes or another border.
    #[must_use]
    pub const fn with_settings(mut self, settings: StripeSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The ruler, then one line per row.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        if width == WidthLimit::Cells(0) {
            return Vec::new();
        }
        let widths = self.measure(width);
        let ruler = (!self.ticks.is_empty()).then(|| self.draw_ruler(widths, width, theme));
        let rows = self
            .rows
            .iter()
            .map(|row| self.draw_row(row, widths, width, theme));
        ruler
            .into_iter()
            .chain(rows)
            .map(|line| match width {
                WidthLimit::Natural => line,
                WidthLimit::Cells(width) => truncate_line(&line, usize::from(width)),
            })
            .collect()
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    fn measure(&self, limit: WidthLimit) -> Widths {
        let settings = &self.settings;
        let labels: Vec<_> = self
            .rows
            .iter()
            .map(|row| to_drawn_text(&row.label, limit))
            .collect();
        let figures: Vec<_> = self
            .rows
            .iter()
            .map(|row| to_drawn_text(&row.figure, limit))
            .collect();
        let label = measure_column(
            labels.iter().map(AsRef::as_ref),
            settings.minimum_label_width,
        );
        let figure = measure_column(
            figures.iter().map(AsRef::as_ref),
            settings.minimum_figure_width,
        );
        let WidthLimit::Cells(width) = limit else {
            return Widths {
                label,
                strip: settings.num_cells,
                figure: Some(figure),
            };
        };
        // Beside the label and the two borders.
        let num_free = usize::from(width).saturating_sub(label + 2);
        let full = settings
            .fit_strip(num_free.saturating_sub(figure))
            .map(|strip| Widths {
                label,
                strip,
                figure: Some(figure),
            });
        full.unwrap_or_else(|| Widths {
            label,
            strip: settings
                .fit_strip(num_free)
                .unwrap_or_else(|| settings.cell_multiple.clamp(1, settings.num_cells.max(1))),
            figure: None,
        })
    }

    fn draw_ruler(&self, widths: Widths, limit: WidthLimit, theme: &Theme) -> Line<'static> {
        let mut row = RowBuilder::default();
        let muted = theme.style(Role::Muted);
        row.push(&" ".repeat(widths.label + 1), muted);
        row.push(&ruler::build_ruler(&self.ticks, widths.strip, limit), muted);
        row.into_line()
    }

    fn draw_row(
        &self,
        row: &StripeRow,
        widths: Widths,
        limit: WidthLimit,
        theme: &Theme,
    ) -> Line<'static> {
        let to_style = |paint: Paint| row.paint.unwrap_or(paint).to_style(theme);
        let muted = to_style(Role::Muted.into());
        let border = to_drawn_symbol(self.settings.border, limit).to_string();
        let label = to_drawn_text(&row.label, limit);
        let mut line = RowBuilder::default();
        line.push(
            &pad_to_width(&label, widths.label, HorizontalAlignment::Left),
            to_style(Role::Accent.into()),
        );
        line.push(&border, muted);
        for cell in rasterize_stripe(&row.marks, row.elapsed, widths.strip) {
            match cell {
                StripeCell::Marked(StripeGlyph { symbol, paint }) => {
                    line.push(&to_drawn_symbol(symbol, limit).to_string(), to_style(paint));
                }
                StripeCell::Empty | StripeCell::Pending => line.push(" ", muted),
            }
        }
        line.push(&border, muted);
        if let Some(width) = widths.figure {
            let figure = to_drawn_text(&row.figure, limit);
            line.push(
                &pad_to_width(&figure, width, HorizontalAlignment::Right),
                to_style(Role::Value.into()),
            );
        }
        line.into_line()
    }
}

impl StripeSettings {
    /// The cells of a strip that has `num_free` cells of room, or `None` when
    /// not even the smallest strip fits.
    fn fit_strip(&self, num_free: usize) -> Option<u16> {
        let num_free = to_u16(num_free);
        if self.num_cells <= num_free {
            return Some(self.num_cells);
        }
        let multiple = self.cell_multiple.max(1);
        Some(num_free / multiple * multiple).filter(|num_cells| *num_cells > 0)
    }
}

impl Widget for ChartWidget<'_, StripeChart> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self
            .part
            .to_lines(WidthLimit::Cells(area.width), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub use stripes::{StripeCell, StripeMark, StripeSpan, rasterize_stripe};
```

with:

```rust
pub use stripes::{
    StripeCell, StripeChart, StripeGlyph, StripeMark, StripeRow, StripeSettings, StripeSpan,
    StripeTick, rasterize_stripe,
};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts --test parts`

Expected: PASS, 35 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): draw stripes with a ruler and figures"
```

### Task 6: Columns

**Files:**

- Create: `crates/avandar-tui-charts/src/columns/mod.rs`,
  `src/columns/grid.rs`, `src/fit.rs`, `tests/parts/columns.rs`
- Change: `src/glyph.rs`, `src/lib.rs`, `tests/parts/main.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-charts/tests/parts/columns.rs`:

```rust
use avandar_tui_charts::{ChartFit, ColumnChart, ColumnChartSettings, ColumnLabel, Paint};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::cell_width,
};
use ratatui::{
    layout::Size,
    style::{Color, Style},
    text::Line,
};

use crate::support::{TRICKY_TEXTS, check_part, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

fn draw(chart: &ColumnChart, width: u16, height: u16) -> Vec<String> {
    to_texts(&chart.to_lines(Size::new(width, height), &theme()))
}

fn label(full: &str, short: &str) -> ColumnLabel {
    ColumnLabel {
        full: full.into(),
        short: short.into(),
    }
}

/// Five days of rain, one of them without a reading.
fn rainfall() -> ColumnChart {
    ColumnChart::new([Some(3.0), Some(7.5), None, Some(5.2), Some(0.2)])
}

/// Every cell of a line with its style.
fn to_cells(line: &Line<'_>) -> Vec<(char, Style)> {
    let cells = line.spans.iter();
    cells
        .flat_map(|span| span.content.chars().map(|symbol| (symbol, span.style)))
        .collect()
}

#[test]
fn bars_stand_on_zero_and_never_touch() {
    assert_eq!(
        draw(&rainfall(), 31, 6),
        [
            "    7.5│    ████               ",
            "       │    ████     ▁▁▁▁      ",
            "       │    ████     ████      ",
            "       │▃▃▃ ████     ████      ",
            "       │███ ████     ████      ",
            "      0│███ ████     ████ ▁▁▁▁ ",
        ]
    );
}

#[test]
fn the_average_crosses_every_column_with_its_number_on_the_scale() {
    assert_eq!(
        draw(&rainfall().with_average(Some(5.0)), 33, 5),
        [
            "    7.5│     ████                ",
            "    5.0│·························",
            "       │     ████      ████      ",
            "       │████ ████      ████      ",
            "      0│████ ████      ████ ▁▁▁▁ ",
        ]
    );
}

#[test]
fn an_average_at_the_edge_of_the_scale_keeps_its_number() {
    for (average, row, number) in [
        (0.0, 3, "0.0"),
        (8.0, 0, "8.0"),
        (99.0, 0, "99.0"),
        (-5.0, 3, "-5.0"),
    ] {
        let chart = ColumnChart::new([Some(8.0)]).with_average(Some(average));
        let lines = chart.to_lines(Size::new(18, 4), &theme());
        let info = theme().style(Role::Info);
        assert_eq!(to_texts(&lines)[row], format!("{number:>7}│··········"));
        assert_eq!(lines[row].spans[0].style, info, "{average}");
    }
    let missing = rainfall().with_average(Some(f64::NAN));
    assert_eq!(missing, rainfall());
}

#[test]
fn a_dot_over_a_bar_keeps_the_color_of_the_bar() {
    let (filled, average) = (
        Style::new().fg(Color::Green).bg(Color::Blue),
        Style::new().fg(Color::Red),
    );
    for (bar, expected) in [
        (filled, Color::Blue),
        (Style::new().fg(Color::Green), Color::Green),
    ] {
        let mut settings = ColumnChartSettings::default();
        settings.bar_paint = Paint::Style(bar);
        settings.average_paint = Paint::Style(average);
        // The average falls on the partial cell of the bar of 1.
        let chart = ColumnChart::new([Some(1.0), Some(9.0), None]).with_average(Some(1.0));
        let lines = chart
            .with_settings(settings)
            .to_lines(Size::new(23, 6), &theme());
        let cells = to_cells(&lines[5]);
        assert!(cells[8..].iter().all(|(symbol, _)| *symbol == '·'));
        assert_eq!(
            (cells[8].1, cells[14].1),
            (average.bg(expected), average.bg(expected))
        );
        assert_eq!((cells[12].1, cells[20].1), (average, average));
        assert_eq!(to_cells(&lines[4])[13], ('█', bar));
    }
}

#[test]
fn a_label_takes_the_longest_form_its_slot_has_room_for() {
    let labels = [
        label("Mar 01", "01"),
        label("Mar 02", "02"),
        label("Mar 03", "03"),
    ];
    let chart = ColumnChart::new([Some(1.0); 3]).with_labels(labels);
    assert_eq!(draw(&chart, 29, 3)[2], "        Mar 01 Mar 02 Mar 03 ");
    assert_eq!(draw(&chart, 26, 3)[2], "          01    02    03  ");
    assert_eq!(draw(&chart, 14, 3)[2], "        010203");
    let long = chart.with_labels([label("Monday", "Mon"), label("", "")]);
    assert_eq!(draw(&long, 14, 3)[2], "              ");
}

#[test]
fn a_chart_says_what_keeps_it_from_drawing() {
    let labelled = rainfall().with_labels([label("a", "a")]);
    assert_eq!(rainfall().minimum_size(), Size::new(18, 1));
    assert_eq!(labelled.minimum_size(), Size::new(18, 2));
    assert_eq!(labelled.fit(Size::new(18, 2)), ChartFit::Fits);
    assert_eq!(labelled.fit(Size::new(17, 2)), ChartFit::TooSmall);
    assert_eq!(labelled.fit(Size::new(18, 1)), ChartFit::TooSmall);
    for empty in [
        ColumnChart::new([]),
        ColumnChart::new([None, Some(f64::NAN)]),
    ] {
        assert_eq!(empty.fit(Size::new(80, 24)), ChartFit::NoData);
        assert_eq!(empty.fit(Size::ZERO), ChartFit::NoData);
        assert_eq!(draw(&empty, 80, 3), ["", "", ""]);
    }
}

#[test]
fn one_row_shows_the_maximum_and_zeros_still_have_a_scale() {
    assert_eq!(draw(&rainfall(), 18, 1), ["    7.5│▃ █   ▆   "]);
    assert_eq!(
        draw(&ColumnChart::new([Some(0.0), Some(-4.0)]), 12, 2),
        ["    0.1│    ", "      0│    "]
    );
}

#[test]
fn a_wide_number_widens_the_scale_instead_of_moving_its_line() {
    let chart = ColumnChart::new([Some(1_234_567.0), Some(0.0)]).with_average(Some(2.0));
    assert_eq!(chart.minimum_size(), Size::new(14, 1));
    assert_eq!(
        draw(&chart, 14, 3),
        ["1234567.0│█   ", "         │█   ", "      2.0│····"]
    );
    let mut settings = ColumnChartSettings::default();
    settings.num_scale_decimals = 0;
    settings.minimum_scale_width = 0;
    assert_eq!(
        draw(&chart.with_settings(settings), 12, 2),
        ["1234567│█   ", "      2│····"]
    );
}

#[test]
fn the_settings_start_from_the_documented_values() {
    let settings = ColumnChartSettings::default();
    assert_eq!(
        (settings.num_scale_decimals, settings.minimum_scale_width),
        (1, 7)
    );
    assert_eq!(settings.bar_paint, Role::Accent.into());
    assert_eq!(settings.average_paint, Role::Info.into());
    assert_eq!(settings.scale_paint, Role::Accent.into());
}

#[test]
fn slots_share_the_width_and_keep_their_last_cell_blank() {
    for num_values in 1..=12 {
        for width in (8 + 2 * num_values)..70 {
            let chart = ColumnChart::new(vec![Some(1.0); usize::from(num_values)]);
            let row = &draw(&chart, width, 1)[0];
            let bars: Vec<_> = row.chars().skip(8).collect();
            let num_bars = bars
                .split(|symbol| *symbol == ' ')
                .filter(|bar| !bar.is_empty())
                .count();
            assert_eq!(num_bars, usize::from(num_values), "{row:?}");
            assert_eq!(
                (bars.last(), cell_width(row)),
                (Some(&' '), usize::from(width))
            );
        }
    }
}

#[test]
fn the_widget_draws_the_lines() {
    let unusual = TRICKY_TEXTS.map(|text| label(text, text));
    let charts = [
        rainfall()
            .with_average(Some(5.0))
            .with_labels([label("Monday", "Mo")]),
        ColumnChart::new([Some(2.0), Some(f64::INFINITY), Some(1.0)]).with_labels(unusual),
        ColumnChart::new([]),
    ];
    for chart in charts {
        check_part(
            |size, theme| {
                let lines = chart.to_lines(size, theme);
                assert_eq!(lines.len(), usize::from(size.height));
                lines
            },
            |theme| chart.to_widget(theme),
        );
    }
}
```

In `crates/avandar-tui-charts/tests/parts/main.rs`, replace:

```rust
mod bar;
```

with:

```rust
mod bar;
mod columns;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-charts --test parts columns`

Expected: FAIL to compile, with
``unresolved imports `avandar_tui_charts::ChartFit` `` and three more names.

- [ ] **Step 3: Write the columns**

Create `crates/avandar-tui-charts/src/fit.rs`:

```rust
//! Whether a chart of a fixed size can draw.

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
```

In `crates/avandar-tui-charts/src/glyph.rs`, replace:

```rust
pub const VERTICAL_LINE: char = '\u{2502}';
```

with:

```rust
pub const VERTICAL_LINE: char = '\u{2502}';

/// One cell of an average.
pub const AVERAGE_DOT: char = '\u{B7}';
```

Create `crates/avandar-tui-charts/src/columns/grid.rs`:

```rust
//! Which cell of a column chart holds what.

use std::ops::Range;

use crate::cells::to_whole_cells;

/// The cells of slot `index` out of `num_slots` in a plot `width` cells wide.
pub const fn find_slot(index: usize, num_slots: usize, width: u16) -> Range<usize> {
    let width = width as usize;
    index * width / num_slots..(index + 1) * width / num_slots
}

/// How many eighths of row `row` a bar fills, counted from the bottom of the
/// row. Row 0 is the top one of `height`.
pub fn count_filled_eighths(value: f64, maximum: f64, height: u16, row: u16) -> u16 {
    let num_filled_rows = value / maximum * f64::from(height);
    let num_rows_below = f64::from(height - row - 1);
    let filled = (num_filled_rows - num_rows_below).clamp(0.0, 1.0);
    to_whole_cells((filled * 8.0).round(), 8)
}

/// The row an average falls on.
pub fn find_average_row(average: f64, maximum: f64, height: u16) -> u16 {
    let num_rows_above = (1.0 - average / maximum) * f64::from(height);
    to_whole_cells(num_rows_above.floor(), height.saturating_sub(1))
}
```

Create `crates/avandar-tui-charts/src/columns/mod.rs`:

```rust
//! Vertical bars, one per period, with an optional average across them.

mod grid;

use avandar_tui_widgets::style::{
    theme::{Paint, Role, Theme},
    width::{cell_width, text_to_portable},
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect, Size},
    style::Style,
    text::Line,
    widgets::Widget,
};

use crate::{
    cells::{find_peak, to_drawn_value, to_u16},
    fit::ChartFit,
    format::{number_to_text, pad_to_width},
    glyph::{AVERAGE_DOT, VERTICAL_EIGHTHS, VERTICAL_LINE},
    row::{RowBuilder, measure_column},
    widget::{ChartWidget, draw_lines},
};

/// A scale never ends below this, so a chart of zeros has one.
const SMALLEST_MAXIMUM: f64 = 0.1;

/// A period's label, in a long and a short form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnLabel {
    /// Used when the slot has a cell to spare.
    pub full: String,
    /// Used when only this one fits.
    pub short: String,
}

/// The scale and the styles of a [`ColumnChart`].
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

impl Default for ColumnChartSettings {
    fn default() -> Self {
        Self {
            num_scale_decimals: 1,
            minimum_scale_width: 7,
            bar_paint: Paint::Role(Role::Accent),
            average_paint: Paint::Role(Role::Info),
            scale_paint: Paint::Role(Role::Accent),
        }
    }
}

/// One vertical bar per period, all on one scale from zero.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnChart {
    values: Vec<Option<f64>>,
    labels: Vec<ColumnLabel>,
    average: Option<f64>,
    settings: ColumnChartSettings,
}

/// The plot beside the scale, once its size is known.
#[derive(Debug, Clone, Copy)]
struct Plot {
    width: u16,
    height: u16,
    maximum: f64,
    average_row: Option<u16>,
}

impl ColumnChart {
    /// Oldest first. `None` keeps an empty slot for a missing period.
    pub fn new(values: impl IntoIterator<Item = Option<f64>>) -> Self {
        Self {
            values: values.into_iter().map(to_drawn_value).collect(),
            labels: Vec::new(),
            average: None,
            settings: ColumnChartSettings::default(),
        }
    }

    /// One label per value. Without any there is no label row.
    #[must_use]
    pub fn with_labels(mut self, labels: impl IntoIterator<Item = ColumnLabel>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }

    /// The app decides what the average covers.
    #[must_use]
    pub fn with_average(mut self, average: Option<f64>) -> Self {
        self.average = average.filter(|average| average.is_finite());
        self
    }

    /// The same chart with another scale or other styles.
    #[must_use]
    pub const fn with_settings(mut self, settings: ColumnChartSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The smallest size that draws: the scale's column plus two cells per
    /// value, and one row above the labels.
    #[must_use]
    pub fn minimum_size(&self) -> Size {
        let width = self.measure_scale() + 1 + self.values.len() * 2;
        Size::new(to_u16(width), 1 + self.count_label_rows())
    }

    /// Whether the chart draws at `size`, and why not.
    #[must_use]
    pub fn fit(&self, size: Size) -> ChartFit {
        let minimum = self.minimum_size();
        if self.values.iter().all(Option::is_none) {
            ChartFit::NoData
        } else if size.width < minimum.width || size.height < minimum.height {
            ChartFit::TooSmall
        } else {
            ChartFit::Fits
        }
    }

    /// The scale and the bars from top to bottom, then the labels. Blank lines
    /// when [`Self::fit`] is not [`ChartFit::Fits`].
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        if self.fit(size) != ChartFit::Fits {
            return vec![Line::default(); usize::from(size.height)];
        }
        let plot = self.create_plot(size);
        let mut lines: Vec<_> = (0..plot.height)
            .map(|row| self.draw_row(&plot, row, theme))
            .collect();
        if !self.labels.is_empty() {
            lines.push(self.draw_labels(plot.width, theme));
        }
        lines
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    fn count_label_rows(&self) -> u16 {
        u16::from(!self.labels.is_empty())
    }

    fn maximum(&self) -> f64 {
        find_peak(self.values.iter().copied())
            .unwrap_or_default()
            .max(SMALLEST_MAXIMUM)
    }

    fn number(&self, value: f64) -> String {
        number_to_text(Some(value), self.settings.num_scale_decimals)
    }

    /// The width of the scale's numbers.
    fn measure_scale(&self) -> usize {
        let maximum = self.number(self.maximum());
        let average = self
            .average
            .map(|average| self.number(average))
            .unwrap_or_default();
        measure_column([&*maximum, &*average], self.settings.minimum_scale_width)
    }

    fn create_plot(&self, size: Size) -> Plot {
        let height = size.height - self.count_label_rows();
        let maximum = self.maximum();
        Plot {
            width: size.width - to_u16(self.measure_scale() + 1),
            height,
            maximum,
            average_row: self
                .average
                .map(|average| grid::find_average_row(average, maximum, height)),
        }
    }

    fn draw_row(&self, plot: &Plot, row: u16, theme: &Theme) -> Line<'static> {
        let scale_style = self.settings.scale_paint.to_style(theme);
        let average_style = self.settings.average_paint.to_style(theme);
        let average = self.average.filter(|_| plot.average_row == Some(row));
        let (number, number_style) = match average {
            Some(average) => (self.number(average), average_style),
            None if row == 0 => (self.number(plot.maximum), scale_style),
            None if row == plot.height - 1 => ("0".to_owned(), scale_style),
            None => (String::new(), scale_style),
        };
        let mut line = RowBuilder::default();
        let number = pad_to_width(&number, self.measure_scale(), HorizontalAlignment::Right);
        line.push(&number, number_style);
        line.push(&VERTICAL_LINE.to_string(), scale_style);
        let bar_style = self.settings.bar_paint.to_style(theme);
        for symbol in self.find_bar_cells(plot, row) {
            let (symbol, style) = match (average.is_some(), symbol) {
                (true, None) => (AVERAGE_DOT, average_style),
                (true, Some(_)) => (AVERAGE_DOT, lay_over(average_style, bar_style)),
                (false, None) => (' ', Style::new()),
                (false, Some(symbol)) => (symbol, bar_style),
            };
            line.push(&symbol.to_string(), style);
        }
        line.into_line()
    }

    /// The bar's glyph in every cell of a row, or `None` where there is none.
    fn find_bar_cells(&self, plot: &Plot, row: u16) -> Vec<Option<char>> {
        let mut cells = vec![None; usize::from(plot.width)];
        for (index, value) in self.values.iter().enumerate() {
            let Some(value) = value else { continue };
            let num_eighths = grid::count_filled_eighths(*value, plot.maximum, plot.height, row);
            let Some(eighth) = usize::from(num_eighths).checked_sub(1) else {
                continue;
            };
            let slot = grid::find_slot(index, self.values.len(), plot.width);
            // The last cell stays blank, so bars never touch.
            cells[slot.start..slot.end - 1].fill(Some(VERTICAL_EIGHTHS[eighth]));
        }
        cells
    }

    fn draw_labels(&self, plot_width: u16, theme: &Theme) -> Line<'static> {
        let mut text = " ".repeat(self.measure_scale() + 1);
        for index in 0..self.values.len() {
            let slot = grid::find_slot(index, self.values.len(), plot_width).len();
            let label = self
                .labels
                .get(index)
                .map(|label| label.fit(slot))
                .unwrap_or_default();
            text.push_str(&pad_to_width(&label, slot, HorizontalAlignment::Center));
        }
        let mut line = RowBuilder::default();
        line.push(&text, theme.style(Role::Muted));
        line.into_line()
    }
}

impl ColumnLabel {
    /// The form that fits in `width` cells, or nothing.
    fn fit(&self, width: usize) -> String {
        let (full, short) = (text_to_portable(&self.full), text_to_portable(&self.short));
        if cell_width(&full) < width {
            full.into_owned()
        } else if cell_width(&short) <= width {
            short.into_owned()
        } else {
            String::new()
        }
    }
}

/// An average's dot over a bar: its own text color on the bar's color.
fn lay_over(average: Style, bar: Style) -> Style {
    Style {
        bg: bar.bg.or(bar.fg).or(average.bg),
        ..average
    }
}

impl Widget for ChartWidget<'_, ColumnChart> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self.part.to_lines(area.as_size(), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
mod cells;
```

with:

```rust
mod cells;
pub mod columns;
pub mod fit;
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub use bar::{BarChart, BarChartSettings, BarRow, build_bar};
```

with:

```rust
pub use bar::{BarChart, BarChartSettings, BarRow, build_bar};
pub use columns::{ColumnChart, ColumnChartSettings, ColumnLabel};
pub use fit::ChartFit;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-charts`

Expected: PASS, 5 unit tests, 2 in `dependencies` and 46 in `parts`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-charts
git commit -m "feat(charts): draw columns with an average across them"
```

### Task 7: Finish

**Files:**

- Create: `crates/avandar-tui-charts/README.md`, `docs/charts.md`
- Change: `crates/avandar-tui-charts/src/lib.rs`, `docs/architecture.md`
- Delete: `docs/plans/m5-charts-series.md`

- [ ] **Step 1: Write the docs**

Create `crates/avandar-tui-charts/README.md`:

````markdown
# avandar-tui-charts

Text charts for [ratatui](https://ratatui.rs) apps: labelled bars, sparklines,
timeline stripes, and daily columns with an average across them. Every chart is
laid out as rows of ratatui `Line`s, so the same chart goes to a panel, to an
inline prompt or to a pipe.

It has no default features and never touches the terminal. It needs Rust 1.88,
ratatui 0.30, and the styles of `avandar-tui-widgets`.

## When ratatui's own widgets are enough

An app that only fills panels often needs nothing from here:

| ratatui widget | What it covers | What this crate adds |
| --- | --- | --- |
| `Sparkline` | One row or more, scaled from zero | The same as text, for output that is not a screen |
| `BarChart` | Vertical and horizontal bars, grouped | Rows to print, an average line, missing periods |

## An example

```rust
use avandar_tui_charts::{BarChart, BarChartSettings, BarRow};
use avandar_tui_widgets::style::{
    theme::{Palette, Theme},
    width::WidthLimit,
};

let mut settings = BarChartSettings::default();
settings.bar_width = 8;
let chart = BarChart::new([
    BarRow::new("Mon", Some(6.0), "6 pages"),
    BarRow::new("Tue", Some(12.0), "12 pages"),
    BarRow::new("Wed", None, "not recorded"),
])
.with_settings(settings);

// On a screen: `chart.to_widget(&theme)` in a frame. In a pipe: its rows.
let theme = Theme::from_palette(Palette::NoColor);
let rows: Vec<String> = chart
    .to_lines(WidthLimit::Natural, &theme)
    .iter()
    .map(ToString::to_string)
    .collect();
assert_eq!(rows[0], "Mon      6 pages ████");
assert_eq!(rows[1], "Tue     12 pages ████████");
```

## What every part promises

- Every scale starts at zero. A missing value is a gap or a dash, never a zero.
  A value that is not finite is a missing one.
- A chart stays inside the size it is given, down to nothing. `fit` says why a
  chart of a fixed size cannot draw, and the app writes the message.
- Averages and marks have a cue besides color: a dot, a symbol, a number.
- The app passes numbers, labels and finished text. The crate knows no units,
  dates or metrics, and writes no words.
- On a screen, text that terminals disagree about is rewritten to what they all
  draw alike. With `WidthLimit::Natural`, for a file or a pipe, it stays byte
  for byte as the app wrote it.

Colors come from a `Theme` of `avandar-tui-widgets`. Where an app has a role of
its own, it passes a style: every `Paint` is one or the other.
````

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
//! Text charts for ratatui apps, laid out as rows of ratatui `Line`s.
```

with:

```rust
//! Text charts for ratatui apps, laid out as rows of ratatui `Line`s.
//!
//! Each part takes numbers and finished text, and returns its rows. Its widget
//! draws exactly those rows, so a chart looks the same in a panel, in an inline
//! prompt and in a pipe.
//!
//! | Part | Draws |
//! | --- | --- |
//! | [`BarChart`], [`build_bar`] | One horizontal bar per row, on one scale |
//! | [`build_sparkline`] | A series in one row of text |
//! | [`StripeChart`], [`rasterize_stripe`] | One strip of cells per period, with marks where things happened |
//! | [`ColumnChart`] | One vertical bar per period, with an average across them |
//!
//! Every scale starts at zero, and a value that is missing or not finite is
//! never drawn or written as a zero: see [`MISSING`]. A chart of a fixed size
//! says why it cannot draw through [`ChartFit`]. The crate knows no units,
//! dates or wording, and never touches the terminal.
//!
//! An app that only fills panels and never prints a chart is often served by
//! ratatui's own `Sparkline` and `BarChart`.
```

In `crates/avandar-tui-charts/src/lib.rs`, replace:

```rust
pub use widget::ChartWidget;
```

with:

```rust
pub use widget::ChartWidget;

/// Compiles the README's example.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
```

Create `docs/charts.md`:

```markdown
# Charts

`avandar-tui-charts` draws numbers as text: labelled bars, a sparkline, strips
of a timeline, and daily columns with an average. It is a building block with
no features, and it needs only ratatui and the `style` module of
`avandar-tui-widgets`.

## Rows first

Each part returns its rows as ratatui `Line`s, and its widget
(`to_widget`) draws those rows and no others. So one chart serves a panel, an
inline prompt with no frame, and a pipe, and a test can read it line by line.

| Part | Rows it returns | Takes |
| --- | --- | --- |
| `BarChart` | One per value | A width |
| `build_sparkline` | One, as a `String` | A width |
| `StripeChart` | One per period, and a ruler above them | A width |
| `ColumnChart` | As many as the height it is given | A size |

The width is a `WidthLimit` of the shared styles:

- `Cells(width)` is a screen. The text is made portable, so every terminal
  agrees on its width, and what does not fit gives way in a fixed order: first
  bars and strips get shorter, then a column goes, then the row is cut.
- `Natural` is a file or a pipe. Nothing is cut, wrapped or rewritten, and the
  app's text comes out byte for byte. A ruler label is the one exception: it
  ends where its strip ends.

## Honest numbers

- Every scale starts at zero, and all rows of a chart share one scale.
- `None` and a value that is not finite are missing. A missing value has no bar,
  a blank cell or an empty slot, and is written as `MISSING`, a dash.
- A negative value is drawn as zero. Its text is the app's and is not touched.
- A bar above zero always shows at least one eighth of a cell. A column rounds
  to the nearest eighth, so a value under a sixteenth of a row draws nothing.
- An average does not change the scale. Its row carries its number even at the
  top or bottom of the scale.

## Stripes

`rasterize_stripe` turns marks into cells, for any type of mark an app has.
Positions are fractions of the row's own period, so a day of 23 or 25 hours
fills its strip. There are three kinds of span, because each rounds another
way: a background covers a cell when it covers the cell's middle, a thing that
lasted covers every cell it touches, and a thing that happened has one cell.
The order of the marks is the only precedence: the app lists what matters most
last.

`StripeChart` draws such strips with labels, figures and a ruler. On a narrow
screen a strip shrinks in whole steps (`cell_multiple`), so that each cell still
stands for a round span of time.

## When a chart cannot draw

A chart of a fixed size answers `fit(size)`: `Fits`, `NoData` or `TooSmall`.
When it does not fit it returns blank rows, and the app writes the message.
`NoData` comes first, since a larger panel would not help. No part panics on any
input, so no function returns an error.

## Styles

Every piece has a role of the theme, and the pieces an app has roles of its own
for take a `Paint`: a role, or a finished style. The crate never changes a
finished style, so an app resolves the palette and `NO_COLOR` in its own roles.
Neighboring pieces with equal styles are one span, so an app that prints escape
codes writes one code per run.

## Inside the crate

| Private module | Why it exists |
| --- | --- |
| `cells` | The one place a fraction becomes a number of cells |
| `row` | Joins styled pieces into a line, keeping text ratatui would change |
| `glyph` | Every character the crate draws, checked against the ones measured in every supported terminal |

A new glyph goes in `glyph.rs`, written as an escape. The test beside it fails
until the [terminal measurements](terminals.md) cover the glyph.

The settings types are `#[non_exhaustive]`: an app starts from `default()` and
sets fields. The crate has no example program, because it never writes to the
terminal: test layers 1 and 2 cover all of it.
```

In `docs/architecture.md`, before:

```text
├── avandar-tui-kit/    the umbrella crate: re-exports the others behind features
```

add:

```text
├── avandar-tui-charts/ text charts, as rows to draw or to print
```

In `docs/architecture.md`, before:

```text
├── code-walkthroughs/  dated code walkthroughs copied from review-prep
```

add:

```text
├── charts.md           text charts: rows, scales, stripes, and what fits where
```

In `docs/architecture.md`, before:

```markdown
## Public READMEs and crate docs
```

add:

```markdown
## avandar-tui-charts

The [chart building block](charts.md) lays numbers out as rows of ratatui
`Line`s, and each part's widget draws those rows. It is pure: no terminal, no
clock, no keys, and so no example program.

| Dependency | Charts crate use |
| --- | --- |
| `ratatui` | Lines, styles, sizes, buffers and the widget traits, with default features disabled. |
| `avandar-tui-widgets` | The `style` module: theme, widths, truncation and the list of measured glyphs. No features. |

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
```

Expected: each command exits with 0. Clippy runs twice because CI lints with
Rust 1.88 on Linux and with stable elsewhere. The README's example runs as a
doc test of `avandar-tui-charts`, and `check-features.sh` counts one crate more
than before. Fix what they report, then run all of them again.

- [ ] **Step 3: Terminal layers**

None. The crate never writes to a terminal, so layers 1 and 2 cover it, and the
glyph test rests on the measurements `m4-style` recorded.

- [ ] **Step 4: Delete this plan**

```sh
git rm docs/plans/m5-charts-series.md
```

The spec stays in `docs/specs/`: the next slice needs it.

- [ ] **Step 5: Commit, push the branch and wait for CI**

```sh
git add docs/charts.md docs/architecture.md crates/avandar-tui-charts
git commit -m "docs(charts): describe the charts crate"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on macOS, Linux and Windows. Read the Windows job:
`tests/dependencies.rs` starts `cargo` there for the first time.

Landing this slice puts the crate on `main` unpublished and outside the
umbrella, so no app sees it until `m5-charts-tables` completes it.
