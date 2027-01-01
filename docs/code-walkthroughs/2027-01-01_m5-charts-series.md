# Text charts that draw in a panel or print to a pipe, in the new `avandar-tui-charts` crate

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>27</td><td>Insertions (+)</td><td>2,889</td></tr>
> <tr><td>Added</td><td>26</td><td>Deletions (-)</td><td>0</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+2,889</td></tr>
> </table>

</small>

## 1. Purpose

A terminal app often shows the same numbers in two places: a panel of a
full-screen view, and plain output that a user pipes to a file or another
program. ratatui, the terminal UI library the toolkit builds on, has bar and
sparkline widgets<sup>G25</sup> that draw only into a screen buffer<sup> G17</sup>, and its bar chart has no
average line, takes only whole numbers, and has no form for a day with no record. So an app such
as `jpsyx/huckleberry-cli` writes its own bars, timeline strips<sup>G20</sup> and daily
columns, and the next app would write them again.

This change:

- Adds an unreleased charts library whose bar, stripe and column charts read the same at a given width, on screen or printed (§4).
- Draws labelled bars and sparklines from zero. A missing value draws nothing, and the text beside a bar, which the app writes, tells it from a zero (§5).
- Draws one timeline per day or other period<sup>G13</sup>, with marks<sup>G9</sup> where things happened, labels above and text beside, shortened on narrow screens (§6).
- Draws daily columns with an optional average across them, or reports why they cannot be drawn (§7).

## 2. Background technical context

```text
crates/
├── avandar-tui-charts/      (new)
├── avandar-tui-widgets/
│   └── src/style/
└── avandar-tui-kit/
docs/
└── specs/
    └── avandar-tui-charts.md    (changed)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-charts` | The new library of text charts. It is a separate crate<sup>G5</sup> (a Rust package) in the repository's cargo workspace, the group of crates that are built together. |
| `style` | The rules for color and text that the toolkit's crates<sup>G5</sup> share: theme<sup>G22</sup> colors chosen by purpose, how many screen cells<sup>G3</sup> text takes, and how text is wrapped or cut. The charts crate calls it. |
| `avandar-tui-kit` | The umbrella crate<sup> G24</sup>, which holds no code of its own. An app turns on one of its cargo features (a compile-time switch) to get the matching crate<sup>G5</sup> through it. |
| `avandar-tui-charts.md` | The design document for the charts crate<sup>G5</sup>, covering the charts built here and the plots and tables still to come. |

</small>

## 3. Shape of the solution

The change adds one crate<sup>G5</sup>, `avandar-tui-charts`. Nothing else in the repository
calls it, so no app's output changes. It depends on two libraries: ratatui, and
the `style` module of the sibling crate `avandar-tui-widgets`, which supplies
colors by purpose (the theme<sup>G22</sup>), text widths and text cutting. A test in
`crates/avandar-tui-charts/tests/dependencies.rs` fails if a third direct dependency
appears. It does not count development or build dependencies.

An app hands a chart numbers, labels and text it has already formatted. The
chart returns rows, each a ratatui `Line` (one row of text made of styled
runs<sup> G21</sup>). A widget<sup>G25</sup> can draw those rows into a panel, or the app can print them
itself. No part reads or writes the terminal, reads a clock or keeps state
between calls.

```mermaid
flowchart TD
    app["An app passes numbers, labels and text it already formatted"] --> part["BarChart, StripeChart or ColumnChart lays them out"]
    shared["avandar-tui-widgets style: theme colors, text width, rewriting and cutting text"] --> part
    helpers["Private helpers: turn a number into a count of whole cells, join styled pieces into one row, and declare every non-ASCII character the crate draws"] --> part
    part -->|"to_lines returns rows for a width or a size"| rows["Rows of ratatui Lines"]
    rows -->|"to_widget draws them"| panel["A panel's screen buffer"]
    rows -->|"the app prints them itself"| pipe["An inline prompt or a pipe"]
```

> *The widget<sup>G25</sup> and the app's own printing start from the same rows, so at the
> same width a chart reads the same in a panel and in print.*

| Public part | What it returns | Sized by |
| --- | --- | --- |
| `BarChart` | One row per value | A width |
| `StripeChart` | An optional ruler<sup>G15</sup> row, then one row per period<sup>G13</sup> | A width |
| `ColumnChart` | As many rows as the height given | A width and a height |
| `build_bar`, `build_sparkline` | A `String`, with no widget<sup>G25</sup> | A width |
| `rasterize_stripe` | What each cell<sup>G3</sup> of one strip<sup>G20</sup> holds | A number of cells<sup>G3</sup> |
| `pad_to_width` | The app's text with spaces added | A width |
| `number_to_text`, `quantity_to_text`, `text_or_missing` | Text | - |

The three chart parts are independent of one another. §4 covers what they
share, and §5 to §7 can be read in any order.

## 4. Every chart is a list of rows, and its widget draws exactly those rows

This section covers what the three charts have in common: how a width changes
the rows, how rows reach the screen, and what keeps the two the same.

### 4.1 Text is adjusted to fit a screen, and passed through untouched to a file or pipe

`BarChart`, `StripeChart` and `build_sparkline` take a `WidthLimit`, defined by
the shared styles, with two values.

| | `Cells(width)`: a screen | `Natural`: a file or a pipe |
| --- | --- | --- |
| The app's text | Rewritten so that terminals agree on its width, for example a joined family emoji drawn as its first person | Passed through byte for byte, tabs and line breaks included |
| Too little room | Bars and strips<sup>G20</sup> get shorter, then bars or the figures<sup>G6</sup> beside strips are left out, then the row is cut with `…`. A bar row's note is the exception to this order: it is cut before any bar shortens | Nothing is cut or wrapped |
| `Cells(0)` | No rows at all | Does not apply |

A sparkline has no label or figure<sup>G6</sup> to leave out: on a narrow screen it drops
its oldest values (§5.4). `Natural` output has one exception to keeping text
whole: a label above a stripe chart's strips<sup>G20</sup> ends where the strips end (§6.3).
Because `Natural` keeps control characters and counts them as zero cells<sup>G3</sup> wide,
a label holding a line break splits its printed row and shifts what follows.

`ColumnChart` has no `Natural` form. It always takes a width and a height, so
its labels are rewritten even when an app prints its rows.

### 4.2 A widget that meets the edge of the screen ends the row there

Each chart's `to_widget` returns a `ChartWidget`, which calls `to_lines` for
the area it is given and writes the rows from the top left. Cells<sup>G3</sup> that no row
reaches keep what they held. A bar or stripe chart with more rows than the area
is tall shows only its first rows, with no scrolling and no sign that rows are
missing.

The area can reach past the screen buffer<sup> G17</sup>. With ratatui's own way of writing a
line, a two-cell<sup>G3</sup> character that does not fit at the edge is left out, and the
next styled run<sup> G21</sup> moves into the cell it left free. The widget<sup>G25</sup> writes each styled run itself and
stops at the first one that does not fit whole.

**File: `crates/avandar-tui-charts/src/widget.rs`**

```rust {5-7}
fn draw_spans(line: &Line<'_>, row: Rect, buffer: &mut Buffer) {
    ...
    for span in line {
        ...
        let (end, _) = buffer.set_stringn(column, row.y, &span.content, num_free, style);
        if usize::from(end - column) < cell_width(&span.content) {
            return;
        }
        column = end;
    }
}
```

### 4.3 A row keeps the app's text and joins adjacent pieces that share a style

All three charts build their rows the same way, through a private `RowBuilder`.
It places text in ratatui `Span`s (one styled run<sup> G21</sup> of a row) and never builds a
row from plain text with `Line::raw` or `Line::from`, because those drop line breaks and
`Natural` must keep them. It also joins neighbors that share a style into one
styled run, so an app that turns rows into terminal escape codes writes one
code per styled run.

By default, every colored piece takes its style from a theme role<sup> G23</sup>, such as
`Accent` or `Muted`. The pieces an app may want in its own colors take a `Paint`, which is
either a role or a finished style. A finished style is used as it is, so the
app applies its own `NO_COLOR` setting to it. The one case where the chart
changes such a style is the average dot drawn over a column chart's bar, which
can take the bar's color as its background (§7.3).

Every non-ASCII character the crate<sup>G5</sup> draws on its own is declared in `glyph.rs`, and a
test there fails if one is not in the shared styles' list of characters
measured as one cell<sup>G3</sup> wide in every supported terminal.

### 4.4 One shared test compares each widget with its rows, cell by cell

The tests for all three charts call one function, `check_part` in
`crates/avandar-tui-charts/tests/parts/support.rs`. For every size from 0 by 0 to 40 by 12 it checks that
no row is wider than asked, that the text is already rewritten for screens,
that no two neighboring runs share a style, and that the widget<sup>G25</sup> fills the same
cells<sup>G3</sup> as the rows rendered on their own. Two sizes are repeated with eight
themes<sup>G22</sup>: the four palettes<sup>G11</sup>, each with and without changed styles for some roles<sup>G23</sup>.

## 5. Bars and sparklines start at zero, and a missing value draws nothing

This section covers the two simplest charts and the number rules they share with
the others. Bar, sparkline and column charts each use one scale<sup>G16</sup>. It starts at
zero and ends at the largest value the chart holds, including a bar row that a
short area leaves out. A narrow sparkline counts only the values it draws
(§5.4), and a column chart whose values are all below 0.1 ends at 0.1.

### 5.1 Bar and column charts draw no bar for a missing, negative or zero value, and a sparkline leaves only a missing value blank

| The app passes | Bar row | Sparkline | Column chart |
| --- | --- | --- | --- |
| No value, NaN or an infinity | No bar | A blank cell<sup>G3</sup> | An empty slot<sup>G19</sup> |
| A negative value | Drawn as zero | Lowest block `▁` | Drawn as zero |
| Zero | No bar | Lowest block `▁` | No bar |

In a bar or column chart, a missing value and a zero therefore look the same.
A bar row's figure<sup>G6</sup> tells them apart: it is the app's own text, so the app
writes `MISSING` (a dash, U+2014) or anything else there. A column chart has no
figures, so the app has to show its numbers somewhere else, such as in a table
beside the chart. `number_to_text` writes `MISSING` for a value
that is not finite and never writes `-0`.

The standard library has no checked conversion from a fraction to an integer,
and the project's lint settings reject the unchecked `as` cast. So the charts
turn a fraction into a count of cells<sup>G3</sup> through one function, which searches for
the largest whole number, up to a limit, that is not above the value. The one
exception is a stripe chart's background mark<sup>G9</sup> (`Band`, §6.1), which counts the
cells whose middle comes before each of its ends.

**File: `crates/avandar-tui-charts/src/cells.rs`**

```rust
pub fn to_whole_cells(value: f64, limit: u16) -> u16 {
    ...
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
```

### 5.2 Each chart rounds a value its own way

| Chart | Smallest step | Rounding | A very small positive value |
| --- | --- | --- | --- |
| Bar | An eighth of a cell<sup>G3</sup> | Up | Always shows one eighth |
| Column | An eighth of a row | To the nearest | Draws nothing under a sixteenth of a row |
| Sparkline | One of 8 block heights | To the nearest | Looks like zero, the lowest block |

**File: `crates/avandar-tui-charts/src/bar.rs`**

```rust {8,9}
pub fn build_bar(value: f64, maximum: f64, width: u16) -> String {
    ...
    let filled = (value / maximum).clamp(0.0, 1.0) * f64::from(width);
    let num_whole = to_whole_cells(filled, width);
    let remainder = filled - f64::from(num_whole);
    ...
    // A positive ratio can round to zero, and still gets its eighth.
    if num_whole < width && (remainder > 0.0 || num_whole == 0) {
        let num_eighths = to_whole_cells((remainder * 8.0).ceil(), 8).max(1);
        bar.push(HORIZONTAL_EIGHTHS[usize::from(num_eighths) - 1]);
    }
    bar
}
```

For 7 out of 12 across 34 cells<sup>G3</sup>, `filled` is about 19.83. That gives 19 full
blocks, and the remaining 0.83 of a cell is 6.67 eighths, rounded up to the
seven-eighths block. The `num_whole == 0` test in the highlighted condition
covers a ratio so small that the division yields exactly zero, such as 1e-200
out of 1e200.

### 5.3 A bar row is a label, a figure, a bar and a note

No screenshots: the crate<sup>G5</sup> is a library with no app or example program to run,
so each drawing in this document is a text wireframe.

```text
Mon      6 p ████
Tuesday 12 p ████████
Wed      0 p
Thu     none   (away)

Columns, left to right: label, figure (aligned right), bar, note.
Wed is zero and Thu has no value, so neither has a bar.
"(away)" is Thu's note, drawn muted. Bars here are at most 8 cells.
```

A bar is at most `bar_width` cells<sup>G3</sup> (34 by default). On a screen the bar gets
the room the label and figure<sup>G6</sup> leave. Below 4 cells the bars are left out
altogether, and a row still too long is cut.

| Screen width | The Tuesday row |
| --- | --- |
| 17 | `Tuesday 12 p ████` |
| 16 | `Tuesday 12 p` and no bar |
| 6 | `Tuesd…` |

`BarChart::peak` returns the largest value above zero, or nothing, so the app
can decide to show a message instead of a chart with no bars.

### 5.4 A narrow sparkline drops the oldest values and rescales the rest

`build_sparkline` writes one cell<sup>G3</sup> per value. The app passes `[11, 12, 13]` and
gets `▇▇█`: scaling<sup>G16</sup> from zero keeps three close values looking close. A series
of zeros draws a flat line of the lowest block, `▁▁▁`, and a missing value is a
blank.

On a screen narrower than the series, only the last values are drawn, and the
scale<sup>G16</sup> is taken from those alone. The series `[100, 1, 2]` shows as `█▁▁` with
room for all three, and as `▅█` in two cells<sup>G3</sup>. The same value can therefore
draw a different block at another width.

## 6. A stripe chart draws when things happened in each period, and shortens 12 cells at a time on narrow screens

This section covers the second chart, and is independent of §5. A stripe chart shows
one period<sup>G13</sup> per row, such as a day, as a strip<sup>G20</sup> of cells<sup>G3</sup>. The app passes marks<sup>G9</sup>
for the things that happened: each mark is a span (when) and a kind (what),
which `StripeChart` takes as the symbol and style to draw. Positions are
fractions of the row's own period, from 0.0 to 1.0, so a day of 23 or 25 hours
still fills its strip.

```text
        00061218
Mon    │####    │12h
Tuesday│  ##    │ 6h

Top row: four labels (00, 06, 12, 18) over 8-cell strips.
Each row: label, border, strip, border, figure.
"#" marks something that lasted. Half of Tuesday has not happened
yet, and those cells are blank like any other empty cell.
```

### 6.1 A background, a thing that lasted and a single event each cover cells differently

| Span | Meant for | Cells it covers, in a strip of `n` |
| --- | --- | --- |
| `Band` | A background, such as night hours | Every cell<sup>G3</sup> whose middle is inside it |
| `Block` | Something that lasted, such as a sleep | Every cell<sup>G3</sup> it touches |
| `Tick` | Something that happened, such as a feed | The one cell<sup>G3</sup> that holds the instant |

**File: `crates/avandar-tui-charts/src/stripes/raster.rs`**

```rust {9,14}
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
```

A later mark<sup>G9</sup> overwrites an earlier one, so the order of the app's list is the
only precedence rule: the app puts what matters most last. Cells<sup>G3</sup> past the
`elapsed` share of the period<sup>G13</sup> become `Pending`, whatever marks them. A span
with a missing end, or one that ends before it starts, is skipped.

A day in 48 cells<sup>G3</sup>, from the crate's<sup>G5</sup> tests, with 81% of it elapsed:

| Mark, in list order | Span | Cells (from 0) | Letter in the test |
| --- | --- | --- | --- |
| Night | Band 0 to 0.45 | 0 to 21 | `n` |
| Sleep | Block 0.05 to 0.43 | 2 to 20 | `s` |
| Sleep | Block 0.62 to 0.66 | 29 to 31 | `s` |
| Two diapers | Tick 0.21 and 0.5 | 10 and 24 | `d` |
| Two feeds | Tick 0.21 and 0.58 | 10 and 27 | `m` |
| Elapsed 0.81 | Pending from cell<sup>G3</sup> 39 | 39 to 47 | `?` |

The test writes the resulting cells<sup>G3</sup> as text, one letter per cell, with `.` for
an empty cell and `?` for a pending one. These are the test's letters, not what
the chart draws:

```text
nnssssssssmssssssssssn..d..m.sss.......?????????
```

The first feed and the first diaper fall in cell<sup>G3</sup> 10, and the feed wins because
it is later in the list. `rasterize_stripe` is public and generic over what a
mark<sup>G9</sup> means, so an app can test its own marks without drawing them.

`StripeChart` draws `Pending` and `Empty` cells<sup>G3</sup> the same way, as a blank.

### 6.2 A narrow screen shortens each strip 12 cells at a time, and drops the text beside it rather than go under 12

A strip<sup>G20</sup> has 48 cells<sup>G3</sup> by default, half an hour each for a day. When the row does
not fit, shrinking by one cell would make each cell an odd span of time, so the
strip takes the largest multiple of 12 (`cell_multiple`) that fits.

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 320, 'rankSpacing': 35}}}%%
flowchart TD
    room["Room left: screen width less the label column and the two borders"] --> both{"Do a strip of at least 12 cells<br/>and the figure column fit?"}
    both -->|yes| keep["The longest strip that fits, with figures"]
    both -->|no| alone{"Does a strip of at least 12 cells<br/>fit on its own?"}
    alone -->|yes| drop["The longest strip that fits, figures dropped"]
    alone -->|no| cut["A 12-cell strip, figures dropped, and the row cut at the screen edge"]
```

> *The figures<sup>G6</sup> are left out when they would leave the strip<sup>G20</sup> under 12 cells<sup>G3</sup>. The
> strip is never laid out shorter than that.*

With a label column of 11 and a figure<sup>G6</sup> column of 8:

| Screen width | Room left | Strip | Figures |
| --- | --- | --- | --- |
| 60 | 47 | 36 | Shown |
| 30 | 17 | 12 | Dropped, since 17 less 8 is under 12, and 17 holds one step |
| 28 | 15 | 12 | Dropped |
| 24 | 11 | 12 | Dropped, and the row is cut |

### 6.3 A label above the strips starts at the nearest cell boundary and stops at the strip's end

The app passes labels with positions, such as `00` at midnight, and together
they form the ruler<sup>G15</sup>, the row above the strips<sup>G20</sup>. Each starts at the boundary
between cells<sup>G3</sup> that is closest to its position, while an event at the same
instant goes in the cell that holds it. On a 48-cell strip opening at 19:15,
midnight is 9.5 cells in: the `00` label starts at offset 10, and an event mark<sup>G9</sup>
(`Tick`) at midnight is drawn in cell 9, counting from 0.

A later label writes over an earlier one, and characters past the last cell<sup>G3</sup> are
dropped, with `Natural` too. A label whose start rounds to the end of the strip<sup>G20</sup>
is not drawn at all.

The ruler<sup>G15</sup> is built cell<sup>G3</sup> by cell because a label can cover half of a two-cell
character from an earlier label. The other half is then blanked. In
`Natural` output, characters that take no cell, such as a zero-width space or a
combining accent, stay attached to their own label, and a leading one stays ahead of the label's first
visible character.

### 6.4 An app can give a whole row one style, and on a screen a symbol that is not one cell wide is drawn as `?`

Without a style of its own, a row draws its label in the `Accent` color,
borders and blank cells<sup>G3</sup> muted, each mark<sup>G9</sup> in that mark's style and the figure<sup>G6</sup> in
the `Value` color. `StripeRow::with_paint` replaces all of them with one style
for the row, which leaves the ruler<sup>G15</sup> as it was. On a screen, a mark symbol or
border that is not exactly one cell wide is drawn as `?`, so the strip<sup>G20</sup> keeps its
length.

## 7. A column chart checks that it fits, then lays the average across its bars

A column chart draws one vertical bar per period<sup>G13</sup> beside a scale<sup>G16</sup>, and needs both
a width and a height. It shares the zero-based scale of §5 and nothing with §6.

```text
    7.5│     ████
    5.0│·························
       │     ████      ████
       │████ ████      ████
      0│████ ████      ████ ▁▁▁▁

Left of the line: the scale (maximum, average, zero).
Five days: 3.0, 7.5, no record, 5.2 and 0.2. The third slot is empty.
The dotted row is the average, 5.0.
```

### 7.1 A chart that cannot draw returns blank rows and says why

`fit(size)` answers `Fits`, `NoData` (every value is missing) or `TooSmall`.
`NoData` is checked first, since a larger panel would not help. When the answer
is not `Fits`, `to_lines` returns blank rows and the app writes its own
message. The smallest width is the scale<sup>G16</sup> column, its vertical line and two
cells<sup>G3</sup> per value. The smallest height is one row of bars, plus the label row
when there are labels.

**File: `crates/avandar-tui-charts/src/columns/mod.rs`**

```rust {7}
impl ColumnChart {
    ...
    pub fn fit(&self, size: Size) -> ChartFit {
        let minimum = self.minimum_size();
        if self.values.iter().all(Option::is_none) {
            ChartFit::NoData
        } else if usize::from(size.width) < self.measure_minimum_width()
            || size.height < minimum.height
        {
            ChartFit::TooSmall
        } else {
            ChartFit::Fits
        }
    }
    ...
}
```

`minimum_size` reports the width as a `Size`, which cannot exceed 65,535. The
highlighted comparison uses the width before that cap. At a width of
65,535, comparing the capped number would call a chart with 70,000 values a fit,
give some slots<sup>G19</sup> no cells<sup>G3</sup>,
and panic while drawing them. With the default scale<sup>G16</sup> column, 32,763 values fit
a 65,535-cell width and 32,764 do not.

### 7.2 Each value gets an equal share of the width, and the last cell of its share stays blank

The top row of the scale<sup>G16</sup> shows the largest value, never less than 0.1 so that a
chart of zeros still has a scale, and the bottom row shows `0` unless the average lands
there, which with five plot rows means an average of 20% of the top value or less. With a
single row of bars, the scale shows only one number: the largest value, or the
average when the chart has one. The plot width<sup> G14</sup>
is divided into one slot<sup>G19</sup> per value, and slot widths differ by at most one cell<sup>G3</sup>
when the division is uneven. A bar fills its slot except the last cell, so two
bars never touch. The scale column is at least 7 cells by default and widens for a longer
number, which narrows the bars.

Each period<sup>G13</sup> can carry a long and a short label, centered in its slot<sup>G19</sup>:

| Chart width, three values | Label row | Form used |
| --- | --- | --- |
| 29 | `Mar 01 Mar 02 Mar 03` | Long, which needs a spare cell<sup>G3</sup> |
| 26 | `01    02    03` | Short |
| 14 | `010203` | Short, filling each slot<sup>G19</sup> |

### 7.3 The average is a dotted row, and its dot stays visible over a bar

The app computes the average, since only it knows which periods<sup>G13</sup> count. The
chart finds its row, shows the number on the scale<sup>G16</sup> in the average's color, and
draws `·` in every plot cell<sup>G3</sup> of that row, bars included.

**File: `crates/avandar-tui-charts/src/columns/grid.rs`**

```rust
pub fn find_average_row(average: f64, maximum: f64, height: u16) -> u16 {
    let num_rows_above = (1.0 - average / maximum) * f64::from(height);
    to_whole_cells(num_rows_above.floor(), height.saturating_sub(1))
}
```

The average never raises the scale<sup>G16</sup>. Any average high enough to land on the
top row, above 80% of the largest value with five plot rows, puts its number
where the maximum's was, so the scale then shows no maximum. That includes an
average above the largest value.

Writing the average's number over the maximum's also makes a known defect more
visible. With values 10, 8, 6, 8, an average of 8 and 5 plot rows, the average
belongs on the second row, level with the top of the bars of 8. Floating-point
arithmetic puts 0.9999999999999998 rows above the average instead of 1, so the
dots land on the top row and the label `10.0` is replaced by `8.0`. This is
tracked as ATK-42 and is not fixed here.

Over a bar, a dot in the average's color could vanish into the bar's color. The
dot keeps its text color and takes the bar's color as its background, unless
those two are the same color.

**File: `crates/avandar-tui-charts/src/columns/mod.rs`**

```rust {3-7}
fn lay_over(average: Style, bar: Style) -> Style {
    Style {
        bg: bar
            .bg
            .or(bar.fg)
            .filter(|color| Some(*color) != average.fg)
            .or(average.bg),
        ..average
    }
}
```

In the palette<sup>G11</sup> used when the terminal's background is unknown, the bars and the
average are both cyan. Painting the bar color behind the dot would give a cyan
dot on cyan, so there the dot keeps the average's own style. Without any color,
the dot still shows because it breaks the solid bar.

## 8. Decisions

- **Each chart returns its rows, and its widget<sup>G25</sup> draws those rows and no others.** The rejected alternative is a widget that draws straight into the buffer, as ratatui's does, which cannot be printed. It would be the better choice if no app ever printed a chart or drew one outside a panel.
- **Only screen output rewrites and cuts the app's text.** Rewriting everywhere was rejected, because rewriting exists for terminals that disagree on widths, and a file or another program must get what the app passed. The one exception is a label above a stripe chart, which is cut where the strip<sup>G20</sup> ends in both forms (§6.3). Terminals agreeing on widths would remove the reason for rewriting.
- **An app can color bars, averages and rows with a theme<sup>G22</sup> color or with an exact style of its own.** Accepting roles<sup>G23</sup> only was rejected: the first adopting app<sup> G1</sup> has colors for averages and bars that the toolkit's roles do not cover. Apps whose colors all fit the shared roles would not need the second form.
- **The crate<sup>G5</sup> writes no words of its own.** A built-in message such as "too small" was rejected because wording belongs to the app, which gets `ChartFit` and blank rows.
- **When two stripe marks<sup>G9</sup> cover one cell<sup>G3</sup>, the later one in the app's list wins, and `rasterize_stripe` accepts an app's own kinds of mark.** A priority number per mark was rejected, as one rule is visible where the list is built. Limiting `rasterize_stripe` to marks made of a symbol and a style was rejected so an app can test what a cell means. `StripeChart` itself takes only that kind.
- **A label above the strips<sup>G20</sup> starts at the nearest cell<sup>G3</sup> boundary.** Starting at the cell that holds the instant was rejected, because the design document's layout rule already rounds to the nearest boundary. As a result, a label can sit one cell after the event mark<sup>G9</sup> at the same time (§6.3).
- **A strip<sup>G20</sup> shrinks in whole steps, and gives up its figures<sup>G6</sup> rather than go below the smallest step.** Shrinking one cell<sup>G3</sup> at a time was rejected because a cell would stand for an uneven span of time.
- **A strip<sup>G20</sup> draws time that has not happened yet as a blank, like time with nothing in it.** A separate mark<sup>G9</sup> for pending cells<sup> G12</sup> is the alternative. Drawing the two differently would change what `jpsyx/huckleberry-cli` prints to a pipe or a file, which the design document requires to stay byte for byte: the app draws both as a space today (`Cell::glyph` in `src/render/stripes.rs`).
- **An average above the maximum does not rescale the chart.** Raising the scale<sup>G16</sup> to include it was rejected. The design document states the rule without recording why.
- **A column chart compares the width it needs before capping it at 65,535.** Comparing `minimum_size` was rejected because it lets a chart with too many values reach drawing and panic.
- **At the edge of the screen, a widget<sup>G25</sup> ends a row at the first styled run<sup> G21</sup> that does not fit whole, and draws nothing after it.** ratatui's `Buffer::set_line` was rejected because it moves later text into the cells<sup>G3</sup> of a wide character it left out.
- **The sparkline is a function returning text, not a chart with its own widget<sup>G25</sup>.** The alternative is a sparkline type with its own widget, like the bar, stripe and column charts. The code records no reason for the difference.

## 9. Decisions made for you

Most of these choices apply to the toolkit's whole roadmap, and several concern
later slices<sup>G18</sup> or other apps rather than the code here. The last two are about
the charts in this change.

- **Size of a change.** Keep each change independently testable. Split large crates<sup>G5</sup> by module family and move real callers early so interface gaps surface in time. Each app's changes run in order because they share files.
- **Shared edits.** Only disjoint registration rows and derived lockfile updates may overlap. Order shared code, feature keys, glue and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.
- **Rows for screens and streams.** A row-based view returns ratatui lines at the requested size. The widget<sup>G25</sup> draws those same rows, verified cell<sup>G3</sup> by cell. Natural width<sup> G10</sup> preserves the app's text for pipes. The app chooses the stream, ANSI styling, cursor movement and plain output.
- **Native lines for hosted prompts<sup> G7</sup>.** The input queue of `jpsyx/huckleberry-cli` keeps its frame type generic. From milestone M9.a, hosted frames, ordinary output, notices and summaries use owned ratatui lines. Convert older senders at one app boundary until the last sender and consumer move in M12. Then delete the ANSI parser. This preserves styles and queued input.
- **Background and color.** Use the background reply<sup> G2</sup> when available and an unknown palette<sup>G11</sup> when absent. Respect `NO_COLOR` throughout `jpsyx/huckleberry-cli`. Map its eleven additional roles<sup>G23</sup> for every palette and retain cues besides color for selection, bars and averages.
- **Crate<sup>G5</sup> boundaries.** The design uses one roadmap and seven crate specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The `jpsyx/brain` upgrade can start independently. Platform behavior and the editor choice require evidence in the slices<sup>G18</sup> that own them.
- **Source text and display width.** Draw an emoji family as its first person because its full form measures two, six or eight cells<sup>G3</sup> across terminals. Preserve its original cluster<sup>G4</sup> in storage, editing and copying, including soft wraps and split spans. Keep non-emoji joiners<sup>G8</sup> and emulator cell positions.
- **Visible behavior during adoption<sup>G1</sup>.** Align dashboard stripe hours to the right, wrap summary notes at spaces, color separators with their row and keep the plot axis straight. Check each intentional change and preserve unrelated output.
- **Keep the dark role<sup>G23</sup> styles of `jpsyx/huckleberry-cli`.** Use `Theme::with_role` in its dark palette<sup>G11</sup> for bold bright white selection and bold bright yellow warnings. This preserves the existing warning emphasis and selection cues while other apps keep shared defaults. Apply overrides when rebuilding the theme<sup>G22</sup> after a late reply. Test the widget<sup>G25</sup> and line paths with all palettes, including `NO_COLOR`.
- **Complete capabilities only.** Keep a new crate<sup>G5</sup> at `publish = false` and outside the umbrella until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features in every crate and package publishable crates with their dependencies. Publication requires separate approval.
- **Verification and integration.** Compare widgets<sup>G25</sup> and lines cell<sup>G3</sup> by cell. Preserve piped text and machine payloads. Check widths, glyphs and narrow output in the same change.
- **Approval for planning.** The revised roadmap and seven crate<sup>G5</sup> specifications are approved as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded choices and closeout retain their separate approval requirements.
- **Stripe ruler<sup>G15</sup> labels.** Start each ruler label at the nearest cell<sup>G3</sup> boundary. On a 48-cell strip<sup>G20</sup> beginning at 19:15, midnight is 9.5 cells from the start, so its label begins at offset 10. An event at that instant still belongs to cell 9, counting from zero. This clarifies the existing layout.
- **Average dots over bars.** Use the bar's background, or its text color if it has no background, behind the average dot. If that color matches the dot's text, keep the average's own style instead. This avoids a cyan dot on cyan in the unknown palette<sup>G11</sup>. The dotted row and its number remain readable without color.

## 10. Deliberately not handled

- **The rest of the crate<sup>G5</sup>.** Line plots, curve smoothing, the browsable data table and the printed record table are a later slice<sup>G18</sup> of milestone M5.
- **Release and wiring.** The crate<sup>G5</sup> is `publish = false`. The umbrella crate<sup> G24</sup> has no `charts` feature, and the root README's crate table and the workspace dependency list do not name it. The later slice<sup>G18</sup> adds all three with the plots and tables.
- **App adoption<sup>G1</sup>.** `jpsyx/huckleberry-cli` keeps its own drawing code until its own slices<sup>G18</sup>.
- **Average row at an exact boundary.** The column chart can draw it one row high (ATK-42, §7.3).
- **Neighboring labels that join.** On screens, two labels that touch can merge into one shorter cluster<sup>G4</sup>, such as a thumbs up followed by a lone skin tone, so a later column or ruler<sup>G15</sup> label starts left of its slot<sup>G19</sup> (ATK-43).
- **Rounding at other exact boundaries.** The other formulas that turn values and positions into cells<sup>G3</sup> follow the spec as written even where floating-point rounding shows.
- **A negative zero from `quantity_to_text`.** A tiny negative number is written `-0`, unlike with `number_to_text`. No chart in this change calls `quantity_to_text`.
- **Symbols an app passes in.** On a screen, the crate<sup>G5</sup> replaces one that is not one cell<sup>G3</sup> wide, but it does not check it against the measured list.
- **Terminal tests.** Nothing here writes to a terminal, so the change adds no terminal-emulator tests. Character widths rest on the measurements the shared styles already record.

## 11. Open questions

These choices are not settled. Merging this change as it is chooses the option
labelled "No action required".

1. **Should a column chart draw something for every value above zero?** A
   column chart rounds the top of each bar to the nearest eighth of a row, so a
   value under a sixteenth of a row draws nothing and looks like a period<sup>G13</sup> with
   no record. A bar row always shows at least an eighth of a cell<sup>G3</sup> for a value
   above zero (§5.2), and the design document still lists this choice for
   columns as open.
   - **Recommendation:** Keep rounding to the nearest eighth.
     `jpsyx/huckleberry-cli` rounds the daily columns under its summary table
     this way today (`bar_row` in `src/render/summary/chart.rs`), so moving
     them onto this chart keeps every bar's height, and the table above them
     holds each day's number.
     - **No action required.** The change already rounds this way.
   - **Alternative:** Draw at least one eighth for every value above zero, as a
     bar row does. A very small value would then look different from a missing
     one, though a zero would still look like it, and the app's columns would
     show a sliver on days that are blank today.
     - **Required before merging:** The author makes `count_filled_eighths` in
       `crates/avandar-tui-charts/src/columns/grid.rs` fill at least one eighth
       of the bottom row for a value above zero, adds a test to
       `crates/avandar-tui-charts/tests/parts/columns.rs`, updates the rounding
       rule in `docs/charts.md` and `docs/specs/avandar-tui-charts.md`, and
       adds the sliver to the design document's list of what the app's users
       will notice.

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

The crate<sup>G5</sup> has no program to click through, so these steps read its output from
its tests.

1. From a fresh checkout with a Rust toolchain installed, run every test of the crate<sup>G5</sup>. A pass shows `test result: ok` for each group, the doc test of the README example included.

   ```sh
   cargo test -p avandar-tui-charts
   ```

2. Open `crates/avandar-tui-charts/tests/parts/bar.rs` and read the expected rows of `printed_rows_line_up_on_one_scale` and `a_narrow_row_loses_its_bar_and_then_its_text`. Then run the bar and sparkline tests.

   ```sh
   cargo test -p avandar-tui-charts --test parts bar
   ```

   ```sh
   cargo test -p avandar-tui-charts --test parts sparkline
   ```

3. Read `a_day_of_bands_blocks_and_ticks_draws_each_in_its_cells` in `crates/avandar-tui-charts/tests/parts/stripe_raster.rs` and the ruler<sup>G15</sup> cases in `crates/avandar-tui-charts/tests/parts/stripe_chart.rs`, then run both.

   ```sh
   cargo test -p avandar-tui-charts --test parts stripe
   ```

4. To see a strip<sup>G20</sup> change with its input, edit the `Some(0.81)` in that raster test to:

   > Some(0.5)

   Run step 3 again. The failure message shows the new strip<sup>G20</sup>, with `?` from cell<sup>G3</sup> 24 on. Restore the file.

5. Read `the_average_crosses_every_column_with_its_number_on_the_scale` and `a_chart_wider_than_the_widest_size_never_fits` in `crates/avandar-tui-charts/tests/parts/columns.rs`, then run the column tests.

   ```sh
   cargo test -p avandar-tui-charts --test parts columns
   ```

6. Check that only the two expected libraries are direct dependencies.

   ```sh
   cargo tree -p avandar-tui-charts --edges normal --depth 1
   ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Adoption (adopting app, adopting) | Moving an existing terminal app off its own drawing code and onto the toolkit's parts. |
| **G2** Background reply | The terminal's answer when an app asks what its background color is, used to pick light or dark colors. It can arrive late or not at all. |
| **G3** Cell (screen cell) | One character position on a terminal screen. Most characters take one and some, such as many emoji, take two. |
| **G4** Cluster | What a reader sees as one character, which may be stored as several, such as an emoji with a skin tone. |
| **G5** Crate | A Rust package that an app can depend on. |
| **G6** Figure | The short text an app writes for a row's amount, such as `12h`, shown beside its bar or strip<sup>G20</sup>. |
| **G7** Hosted prompt (hosted frames) | A question from `huckleberry-cli` drawn inside the screen its input queue keeps up, where keys typed early wait for the next question. |
| **G8** Joiner | An invisible character that fuses neighboring characters into one, as in a family emoji. |
| **G9** Mark | Something a stripe chart shows on a strip<sup>G20</sup>: when it happened and what it is. |
| **G10** Natural width | Output as wide as its content needs, with the app's text unchanged, for a file or another program. |
| **G11** Palette | The set of colors a theme<sup>G22</sup> uses. The unknown palette is the one used when the app cannot tell whether the terminal's background is light or dark. |
| **G12** Pending cell | A cell<sup>G3</sup> of a strip<sup>G20</sup> for time that has not happened yet. |
| **G13** Period | The stretch of time one strip<sup>G20</sup> or one vertical bar stands for, such as a day. |
| **G14** Plot area (plot width, plot row) | The part of a column chart to the right of the scale<sup>G16</sup>, where the bars are drawn. |
| **G15** Ruler (ruler row) | The row of labels, such as hours, above the strips<sup>G20</sup> of a stripe chart. |
| **G16** Scale | The range of values a chart's bars are measured against, from zero to the largest. A column chart writes its numbers in the scale column at the left. |
| **G17** Screen buffer | The grid of cells<sup>G3</sup> ratatui draws into before it is shown on the terminal. |
| **G18** Slice | One piece of a roadmap milestone, built and merged on its own. |
| **G19** Slot | The share of a column chart's width that belongs to one value. |
| **G20** Strip | The horizontal row of cells<sup>G3</sup> that stands for one period<sup>G13</sup> of time in a stripe chart. |
| **G21** Styled run | A stretch of text in a row that shares one color and style. |
| **G22** Theme | The app's set of colors, chosen by what each color is for. |
| **G23** Theme role (role, roles) | A named purpose, such as accent or muted, that a theme<sup>G22</sup> turns into a color. |
| **G24** Umbrella crate | The one package that holds no code and gives access to the other crates<sup>G5</sup>. |
| **G25** Widget | A ratatui object that draws itself into an area of the screen. |

</small>
