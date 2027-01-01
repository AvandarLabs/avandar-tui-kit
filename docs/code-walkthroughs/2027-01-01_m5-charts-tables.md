# Line plots, tables and the `charts` feature for the terminal toolkit

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>42</td><td>Insertions (+)</td><td>4,572</td></tr>
> <tr><td>Added</td><td>29</td><td>Deletions (-)</td><td>23</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+4,549</td></tr>
> </table>

</small>

## 1. Purpose

A developer building a terminal app on this toolkit could draw bars,
sparklines, timeline strips and daily columns with its charts crate<sup> G5</sup>, but had to
write their own line plot, browsable<sup>G3</sup> table and printed table. They also could
not turn the charts crate on through the toolkit's umbrella crate<sup> G34</sup>, and the
crate was marked as one that cannot be published. One existing chart was also
wrong in a narrow case: a column chart<sup> G6</sup> of values up to 10, five rows high, with
an average of 8, drew the average's dots on the top row, above the bars of 8,
and showed `8.0` where the scale should read `10.0`.

This change:

- Adds a line plot in plain ASCII, with labels under the axis and a function
  that smooths a series<sup>G28</sup> (§4).
- Adds a table that shows as many columns as fit, and that also prints whole
  (§5).
- Keeps the cell<sup>G4</sup> a user selected in a table through redraws, resizes and data
  that briefly shrinks (§6).
- Adds a boxed table for receipts and statuses, a height rule for a table above
  a chart, and six tested examples (§7).
- Fixes average dots<sup> G1</sup> that sat one row too high at an exact row boundary (§8).
- Makes the charts crate<sup> G5</sup> publishable and reachable as `charts` on the umbrella
  crate<sup> G34</sup>, without publishing it (§9).

## 2. Background technical context

```text
crates/
├── avandar-tui-charts/           (changed)
│   ├── src/
│   │   ├── columns/              (changed)
│   │   ├── plot/                 (new)
│   │   ├── table/                (new)
│   │   ├── glyph.rs              (changed)
│   │   ├── row.rs
│   │   └── widget.rs
│   └── tests/parts/              (changed)
├── avandar-tui-kit/              (changed)
└── avandar-tui-widgets/src/
    └── style/
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-charts` | The toolkit's crate of text charts and, with this change, tables. An app gets rows of styled text from it, to draw on screen or to print. |
| `columns/` | The column chart<sup> G6</sup>: one vertical bar per period, with an optional dotted row marking an average. |
| `plot/` | The line plot, including the smoothing of a series<sup>G28</sup>. |
| `table/` | The browsable<sup>G3</sup> and printable data table<sup> G8</sup> with its selection state, the boxed record table<sup> G27</sup>, and the rule that splits a panel<sup>G21</sup> between a table and a chart. |
| `glyph.rs` | Holds the characters the crate draws. Its own test checks them against the `style` module's list of characters measured in every supported terminal. |
| `row.rs` | Builds a row from styled pieces and adjusts text to a screen's width. The charts and tables that return rows of `Line`s use it. |
| `widget.rs` | The shared ratatui widget: it copies a chart's or table's rows into the area of the screen it is given. |
| `tests/parts/` | The crate's tests of its charts and tables through the public API, with the helpers they share. |
| `avandar-tui-kit` | The umbrella crate<sup> G34</sup> an app can depend on instead of the individual crates. Each one it includes is behind a cargo feature. |
| `style` | The module of the widgets crate (the toolkit's own, not ratatui's widgets) that holds themes, text widths, wrapping and truncation. The charts crate<sup> G5</sup> calls it to style and measure what it draws. |

</small>

## 3. Shape of the solution

Every new chart and table follows the rule the charts crate<sup> G5</sup> already had: it
takes numbers and already formatted text from the app and returns rows of styled
text (ratatui `Line`s), and its widget copies those same rows into a frame. An
app can therefore put one plot or table in a full-screen panel<sup>G21</sup>, in an inline
prompt<sup> G13</sup>, or in a pipe. The crate reads no keys and writes nothing to the
terminal.

```mermaid
flowchart TD
    A["App holds numbers, labels and finished text"] --> B["A part: line plot, data table or record table"]
    K["App turns a key press into a table motion"] --> S["Data table state, owned by the app: selected cell and scroll position"]
    S -->|"which cell and which rows to show"| B
    B -->|"to_lines, for a width or a size"| C["Rows of ratatui Lines"]
    C -->|"the part's widget copies them"| D["ratatui frame buffer"]
    C -->|"the app writes them itself"| E["Inline prompt or pipe"]
```

> *Only the data table<sup> G8</sup> has state. Every other part<sup>G22</sup> is a function from the app's
> data and a size to rows.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **part<sup>G22</sup>** | One of the toolkit's building blocks, such as a plot or a table. |
> | **table motion<sup>G17</sup>** | One movement in a data table<sup> G8</sup>, such as next row or page up. |
> | **to_lines** | The method that returns a part's<sup>G22</sup> rows. |

The new parts<sup>G22</sup> are independent of each other. The line plot (§4) and the two
kinds of table (§5 and §7) share only the helpers the crate already used to
build rows and to draw them in a widget. The state in §6 belongs to the data table<sup> G8</sup> of §5. The
average-dot fix (§8) is a change to the existing column chart<sup> G6</sup> and depends on
nothing above it. No new outside dependency is added: the crate still depends
on ratatui and on the toolkit's widgets crate, for its theme and text widths.

Each part<sup>G22</sup> also keeps the crate's existing promises: lines never pass the size
asked for, neighboring text with one style is one span, and the widget draws
the same cells<sup>G4</sup> as the lines. One shared test helper, `check_part`, compares the
two cell by cell for every size up to 40 by 12.

## 4. The line plot computes its width first, then splits its height between axis labels and the drawing area

The first new part<sup>G22</sup> is the line plot, and this section covers how it turns the
app's points into rows. A **series<sup>G28</sup>** is one line of the plot: points in order of
`x`, a pattern<sup>G23</sup>, and a paint<sup>G20</sup> (a theme role<sup> G32</sup> or the app's own style). The app
passes any number of series and the end of the horizontal axis to
`LinePlot::new`.

Here is a plot at 40 by 9 cells<sup>G4</sup>, as the test
`every_series_keeps_its_own_pattern` asserts it. It plots pages read over a day.
The dotted series<sup>G28</sup> is the usual day and carries the end label<sup> G10</sup> `7.5`, text the app
attaches to one series and the plot writes on the row where that series ends.
The dashed series is another day, and the solid one is today, which stops
partway. Both have markers<sup>G15</sup> (single characters at exact points, §4.3). The
repository has no application that draws these parts<sup>G22</sup>, so the figures in this
document are rows the tests assert, not screenshots. The one exception is the
before-and-after chart in §8.

```text
   10|                                  
     |                        -- ---    
     |            x----- ...//...... 7.5
    5|           /  .....  /            
     |      o ---/--- --/               
     |    o-----o                       
    0|----| |                           
     +------------------------------
      06:00        18:00       06:00
```

Left to right the columns are the **value column<sup> G35</sup>** (the axis numbers), the `|`
of the axis, the drawing area<sup> G9</sup>, and the **end label<sup> G10</sup>** (`7.5`). The rows under
the `+---` line hold the **tick labels<sup> G33</sup>**, the app's own text for places along
the horizontal axis.

### 4.1 The drawing area's width does not depend on the plot's height or its tick labels

This matters to the app: it has to know how wide the drawing area<sup> G9</sup> is before it
can decide how many labels to make. `plot_width(width)` answers that, and the
layout is computed in one direction so the answer stays true.

**File: `crates/avandar-tui-charts/src/plot/mod.rs`**

```rust {9,16-19}
impl LinePlot {
    ...
    fn lay_out(&self, size: Size) -> Result<Layout, ChartFit> {
        ...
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
        // The height less the axis and the fewest rows a grid may have.
        let max_tick_rows = size.height.saturating_sub(MINIMUM_ROWS + 1);
        let tick_rows = axis::build_tick_rows(&self.ticks, &scale, max_tick_rows.into())
            .ok_or(ChartFit::TooSmall)?;
        scale.num_rows = size.height.saturating_sub(to_u16(tick_rows.len() + 1));
        ...
    }
}
```

The order is:

1. The largest value gives the **maximum<sup>G2</sup>**, the end of the vertical axis:
   the next 1, 2, 5 or 10 times a power of ten, and at least 0.1
   (`axis_maximum_for`, which is public so a legend or second chart can use the
   same maximum).
2. The maximum<sup>G2</sup> alone gives the value column's<sup> G35</sup> width.
3. The value column<sup> G35</sup> and the end label<sup> G10</sup> give the drawing area's<sup> G9</sup> width.
4. The width and the labels give the number of label rows.
5. The height that is left gives the rows of the drawing area<sup> G9</sup>.

The middle axis number complicates this order. The top, middle and bottom rows are
labelled, and the middle number depends on the row count, which is decided last.
It can be longer than the maximum<sup>G2</sup> itself: a maximum of 5,000 over 28 rows has
`2407.4` in the middle. `measure_value_column` therefore reserves the maximum's
own length plus one, and at least five cells<sup>G4</sup>, or six from a maximum of 5,000 up,
and never looks at the height. The tests draw a chosen list of maxima
and check that the axis stays in one column, and that no middle number is wider
than its column up to 20,000 rows.

In the example above, the largest value is 9, so the maximum<sup>G2</sup> is 10, the value
column<sup> G35</sup> is 5 cells<sup>G4</sup>, the end label<sup> G10</sup> with its space is 4, and the drawing area<sup> G9</sup> is
40 - 5 - 1 - 4 = 30 columns. One label row leaves 9 - 1 - 1 = 7 rows.

A plot that cannot draw returns blank lines, and `fit(size)` says why:
`NoData` when no series<sup>G28</sup> has a point to draw, `TooSmall` below 8 columns or 3
rows of drawing area<sup> G9</sup>. The words a reader<sup>G25</sup> sees are the app's.

One consequence of one-decimal axis numbers: when nothing drawn is above 0.1,
for example a series<sup>G28</sup> of all zeros, the plot gets the smallest maximum<sup>G2</sup>, 0.1.
With any odd number of rows from 3 to 85, the middle row of the drawing area<sup> G9</sup>
then reads `0.1`, the same as the top row; with an even number of rows it reads
`0.0`. Above 85 rows, rounding error makes some odd row counts read `0.0` too. A
test asserts the three-row case.

### 4.2 A series stops exactly at its cutoff, and a missing point breaks its line

`with_cutoff(x)` is for a series<sup>G28</sup> that has only happened up to some point, such
as today's total at 14:00. A point that is not a finite number means a missing
reading<sup> G16</sup>.

**File: `crates/avandar-tui-charts/src/plot/mod.rs`**

```rust {11-15}
impl PlotSeries {
    ...
    fn find_runs(&self) -> Vec<Vec<PlotPoint>> {
        ...
        for point in &self.points {
            if !point.is_finite() {
                runs.push(std::mem::take(&mut run));
            } else if point.x <= self.cutoff {
                run.push(*point);
            } else {
                let end = run
                    .last()
                    .filter(|last| last.x < self.cutoff)
                    .map(|last| cut_segment(*last, *point, self.cutoff));
                run.extend(end);
                break;
            }
        }
        ...
    }
}
```

Each unbroken stretch<sup>G31</sup> of points is drawn on its own, so nothing joins across a
missing reading<sup> G16</sup>. The first point past the cutoff<sup>G7</sup> is used only to interpolate
where the line ends. The `last.x < self.cutoff` filter keeps a line that
already ends at the cutoff from getting that same point twice, which would
redraw its last stroke, such as `/`, as `-`.

The interpolated end, not the later point, counts toward the maximum<sup>G2</sup>. A rising
line from (0, 0) to (20, 20) with a cutoff<sup>G7</sup> of 10 has a maximum of 10. The `o`
is a marker<sup>G15</sup> the test puts at (10, 10):

```text
   10|     o     
     |    /      
    5|  //       
     | /         
    0|/          
     +-----------
```

### 4.3 Patterns tell series apart without color, and markers are drawn over the lines

A solid line uses `-`, `|`, `/` and `\` by direction, a dotted line uses `.`,
and a dashed line is the solid one with some cells<sup>G4</sup> left out.

**File: `crates/avandar-tui-charts/src/plot/grid.rs`**

```rust {6,8}
impl Grid {
    ...
    fn stroke(
        ...
    ) {
        let is_left_out = (u32::from(cell.0) + u32::from(cell.1)) % 4 == 3;
        match pattern {
            PlotPattern::Dashed if is_left_out => {}
            PlotPattern::Solid | PlotPattern::Dashed => self.put(cell, symbol, series_index),
            PlotPattern::Dotted => self.put(cell, '.', series_index),
        }
    }
}
```

The gap is decided by the cell's<sup>G4</sup> position, not by how far along the line it is.
A stretch<sup>G31</sup> of one point could therefore vanish at some sizes and reappear at
others, so a dashed stretch of exactly one point is drawn solid. Longer dashed
stretches that the pattern<sup>G23</sup> hides are a known follow-up (§13).

All lines are drawn first, later series<sup>G28</sup> over earlier ones, and then all markers<sup>G15</sup>,
so a line never covers a marker. A **marker** is one character at an exact
point, such as `o` where something began and `x` where it ended. A marker counts
toward the maximum<sup>G2</sup>. One higher than the maximum the lines alone would give
therefore raises the axis, instead of being pressed onto the top row, where it
could sit on a line. A marker past its series' cutoff<sup>G7</sup> is neither drawn nor counted, and markers alone
do not make a plot: with no point in any series, `fit` says `NoData`.

### 4.4 Axis labels that would collide move to a new row, and the first and last labels are placed before the rest

Each label is centered under its `x`, pushed inward if it would hang off an
edge, and put on the first label row where it has a blank cell<sup>G4</sup> on both sides.
The first and last labels are placed before the others, so both are on the
first row whenever they fit there together. Thirteen hourly labels in a plot 14
columns wide need four rows:

```text
     +--------------
      00 04 06 09 12
      01  05 07 10  
       02     08 11 
        03          
```

Each label row is taken from the drawing area<sup> G9</sup>. Placement stops at the first
label that would need a row too many, and the plot is then `TooSmall`, so a
long list of labels stops costing work at that point. An empty label, or
one wider than the drawing area, is skipped before the first and last are
chosen, so a skipped label never takes the last one's place.

### 4.5 A smoothed series never rises above or falls below its neighboring samples

`smooth_curve(samples, num_steps)` returns more points along a curve through
the app's samples, which the app then plots. It exists for series<sup>G28</sup> such as a
running total, where an ordinary spline can dip between two rising samples and
make the total appear to fall.

The curve is a piecewise cubic with one slope chosen per sample: the weighted
harmonic mean of the straight-line slopes on either side [1]. The first and
last samples have a line on one side only, and take its slope.

**File: `crates/avandar-tui-charts/src/plot/smooth.rs`**

```rust
fn find_tangent(samples: &[PlotPoint], slopes: &[f64], index: usize) -> f64 {
    ...
    if is_turning {
        return 0.0;
    }
    ...
    let weight_before = twice_after + width_before;
    let weight_after = width_after + twice_before;
    (weight_before + weight_after) / (weight_before / slope_before + weight_after / slope_after)
}
```

For samples (0, 0), (1, 1) and (3, 2), the slopes on each side of the middle
sample are 1 and 0.5, and the intervals are 1 and 2 wide. Each slope's weight is
built from the two interval widths: the slope before gets twice the width after
plus the width before (2 x 2 + 1 = 5), and the slope after gets the width after
plus twice the width before (2 + 2 x 1 = 4). With weights 5 and 4, the slope
there is 9 / (5 / 1 + 4 / 0.5) = 9/13. Where the samples turn from rising to
falling, or one side is flat, the slope is 0, which keeps a plateau flat. Each
computed value is also clamped between its two samples.

A sample that is not finite, or whose `x` does not advance, is skipped. So the
smoothed curve continues across a missing reading<sup> G16</sup> without a break, unlike the
lines in §4.2. An app that
wants the gap smooths each stretch<sup>G31</sup> separately and joins them with a non-finite
point.

## 5. The data table draws the columns that fit beside a fixed label column

The second new part<sup>G22</sup> is the data table<sup> G8</sup>, and this section covers how it lays out
columns, on screen and in print. A `DataTable` has a **label column<sup> G14</sup>** on the
left (a day, a name) and any number of further columns, which can sit under a
group heading<sup> G11</sup> and a subgroup heading. Lines below the rows, called **notes<sup>G19</sup>**
here, explain the table.

### 5.1 One table can be printed whole or browsed one screenful at a time

`to_lines(width)` prints the table with nothing selected. `browse(state)` draws
it as a reader<sup>G25</sup> is using it, at a size.

| | Printed: `DataTable::to_lines` | Browsed: `BrowsedTable::to_lines` |
| --- | --- | --- |
| Given | A width limit | A width and height, and the reader's<sup>G25</sup> state |
| Columns | All of them for a pipe or file, else those that fit from the first | A window<sup>G36</sup> around the selected column |
| Rows | All | One screenful, from the scroll position |
| Notes<sup>G19</sup> | Left out | Wrapped to the width, below the last row |
| Selection | None | One cell<sup>G4</sup> and its heading in `[brackets]` |

A width limit of `Natural` means a pipe or a file: nothing is cut, the text is
byte for byte the app's, and columns widen to fit their cells<sup>G4</sup>. `Cells(n)` means
a screen: text is first rewritten to a **portable** form, which takes the same
width in every supported terminal except for a few kinds of character, such as
flags, that the repository's `README.md` lists. What does not fit is cut with an
ellipsis.

The whole example table, printed:

```text
      │     Weather      │            Trees             │        
      │                  │        Oak        │   Elm    │        
Day   │    Rain      Sun │   Planted    Lost │  Planted │   Hours
Mon   │     2.5      7.1 │        12       1          3 │     6.5
Tue   │       —      8.4 │         9       0          — │       5
Wed*  │   11.25      0.3 │         4       —          — │       —
```

A missing value is a dash, and never a zero.

The same table browsed<sup>G3</sup> at 40 by 8, one step down from the first row. The
selected cell<sup>G4</sup> and its column heading are in brackets, and the note<sup>G19</sup> wraps under
the rows:

```text
      │     Weather      │   Trees  
      │                  │    Oak   
Day   │  [Rain]      Sun │   Planted
Mon   │     2.5      7.1 │        12
Tue   │     [—]      8.4 │         9
Wed*  │   11.25      0.3 │         4
* still counting, and the rain gauge was
moved on Tuesday
```

### 5.2 On a screen, headings set column widths, and the shown columns shift only to keep the selected one visible

On a screen a table column is as wide as its heading or the minimum width the
app gives it, whichever is wider, plus two characters for the selection's
brackets. A longer value is cut instead of widening the column, because a width
that followed the values would change while the reader<sup>G25</sup> scrolled. The label
column<sup> G14</sup> is the exception: it is as wide as its longest label, its heading or its
minimum width.

The window<sup>G36</sup> is chosen from the previous first column and the selected column.

**File: `crates/avandar-tui-charts/src/table/window.rs`**

```rust {5-9,11-14}
impl ColumnWidths {
    ...
    pub fn find_window(&self, first: usize, selected: usize, width: usize) -> Range<usize> {
        ...
        let mut start = first.min(selected);
        let mut used_width = self.label + (start..=selected).map(cells).sum::<usize>();
        while start < selected && used_width > width {
            used_width -= cells(start);
            start += 1;
        }
        let mut end = selected + 1;
        while end < num_columns && used_width + cells(end) <= width {
            used_width += cells(end);
            end += 1;
        }
        start..end
    }
}
```

The window<sup>G36</sup> starts where it did unless the selected column is left of it, moves
right only until the selected column fits, and then takes as many further
columns as fit. It keeps one running sum, so jumping to the last of a thousand
columns stays linear.

With the table above, 40 cells<sup>G4</sup> wide and the last column selected, starting from
the first column needs 65 cells. Dropping Rain, Sun and the first Planted
leaves 34, so the window<sup>G36</sup> is the last three columns:

```text
             Trees       │        
        Oak   │   Elm    │        
Day      Lost │  Planted │ [Hours]
Mon         1          3 │   [6.5]
Tue         0          — │       5
```

At 32 cells<sup>G4</sup> those 34 no longer fit, and the window<sup>G36</sup> starts one column later:

```text
         Trees   │        
      │   Elm    │        
Day   │  Planted │ [Hours]
Mon            3 │   [6.5]
```

The window<sup>G36</sup> always holds at least the selected column, which is off screen
only when the row labels leave no room beside them (§13). When it alone is too
wide for that room, its text is first trimmed of outer spaces and then cut, and
a selected cell<sup>G4</sup> keeps
its closing bracket while there is room for one.

### 5.3 Neighboring columns share a group heading, and a short panel drops heading rows before data rows

The gap before a column depends on the column before it **in the table**, not
on screen. That is why the two windows<sup>G36</sup> above differ at the left: Lost follows a
column of its own subgroup, so no line separates it from the label, while the
Elm column opens a subgroup, so its headings get a line. A column therefore
looks the same wherever the window is.

Neighbors with the same group name share one heading centered over them, and a
heading row that no column names is not drawn. In a panel<sup>G21</sup> too short for every
heading row and one row of data, the subgroup row goes first, then the group
row, then the column headings.

A browsed<sup>G3</sup> table draws only the rows on screen. It still measures every label
each frame to size the label column<sup> G14</sup> (§13).

## 6. The table keeps what the reader selected apart from what is on screen

This section is about `DataTableState`, which the app owns and passes to every
draw. A draw in an ordinary ratatui app runs many times a second with whatever
data the app has at that moment, including none while it reloads. If drawing
could change the selection, one short read would lose the reader's<sup>G25</sup> place.

### 6.1 Only a motion changes the selected cell

The state has two halves:

| Half | What it holds | Who changes it |
| --- | --- | --- |
| Selection | One row and one column | Only `apply`, which performs a motion<sup>G17</sup> such as `NextRow` |
| View | First visible column, scroll position, page height | `record_size`, once per draw, motions<sup>G17</sup>, and the scroll methods of §6.3 |

The app binds its own keys to the thirteen `DataTableMotion` values. The
widget calls `record_size` itself. An app that only asks for lines calls it
with the size it draws at: before the first call, every motion<sup>G17</sup> returns
`Ignored`, because the state does not yet know how many rows there are.
Drawing the lines works either way, because `browse(...).to_lines` does that
step on a copy of the state.

```mermaid
%%{init: {'layout': 'elk', 'flowchart': {'nodeSpacing': 200, 'rankSpacing': 120}}}%%
stateDiagram-v2
    state "Selected cell exists in the table" as Inside
    state "Selected cell is past the end of the data: kept, and drawn as the last row or column" as Past
    [*] --> Inside: new state selects the first cell
    Inside --> Inside: a motion moves<br/>the selection
    Inside --> Past: the table is drawn with<br/>fewer rows or columns
    Past --> Inside: the rows or<br/>columns come back
    Past --> Inside: any motion first selects<br/>the cell that was drawn
```

> *A draw never changes the stored cell<sup>G4</sup>: the table leaves the second state only
> when the data returns or the reader<sup>G25</sup> makes a motion<sup>G17</sup>.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **motion<sup>G17</sup>** | One movement the user makes in the table, such as next row or page up. |

So `selected_row` and `selected_column` take the table as an argument: they
answer with the cell<sup>G4</sup> drawn as selected in that table. The tests select row 12 of
20, draw a table of 3 rows, then the 20 again, and row 12 is selected. If the
reader<sup>G25</sup> presses Up while only 3 rows show, the stored selection first moves to
the row drawn as selected (the last of the 3) and then one row up, and row 12 is
forgotten. Every motion<sup>G17</sup> takes that first step, `PageDown` and `Activate`
included.

### 6.2 A redraw scrolls to the selected row only when the page height or the selected row changed

**File: `crates/avandar-tui-charts/src/table/state.rs`**

```rust {7-8,11}
impl DataTableState {
    ...
    pub fn record_size(&mut self, table: &DataTable, size: Size) {
        ...
        let drawn_row = self.selected_row(table);
        // A reader past the row is reading the notes, and stays there.
        let is_past = self.drawn_row.is_some_and(|row| self.scroll > row);
        let is_changed = self.page != page || self.drawn_row != drawn_row;
        self.page = page;
        self.drawn_row = drawn_row;
        if let Some(row) = drawn_row.filter(|_| is_changed && !is_past) {
            self.reveal(row);
        }
        ...
    }
}
```

```mermaid
flowchart TD
    A["A draw records the new size and data"] --> B{"Did the page height or the row drawn as selected change since last time?"}
    B -->|"no"| D["Keep the scroll position, within its limit"]
    B -->|"yes"| C{"Had the reader scrolled past the selected row?"}
    C -->|"yes"| D
    C -->|"no"| E["Scroll just enough to show the selected row"]
```

> *Reading past the selection, into the notes<sup>G19</sup> or a later page, survives a
> resize.*

A motion<sup>G17</sup> updates `drawn_row` itself. Without that, moving down and then paging
up between two draws would look like a changed selection to the next draw,
which would undo the page.

With 20 rows, four lines of notes<sup>G19</sup>, three heading rows and row 12 selected by
pressing down twelve times in an 8-row panel<sup>G21</sup>, drawn at these heights in this
order (rows and lines are counted from 0):

| Panel height | Rows per page | First line shown | Why |
| --- | --- | --- | --- |
| 8 | 5 | 8 | Where the motions<sup>G17</sup> left it |
| 5 | 2 | 11 | Shorter page: scroll just enough to show row 12 |
| 12 | 9 | 11 | Row 12 is already visible |
| 20 | 17 | 7 | The scroll limit: 20 rows and 4 note<sup>G19</sup> lines, less the 17 on a page |

### 6.3 Paging moves the view and leaves the selection

`PageUp`, `PageDown`, `scroll_by` (for a mouse wheel), `scroll_to_start` and
`scroll_to_end` move only the view. Notes<sup>G19</sup> cannot be selected, so `NextRow` on
the last row scrolls one line further into them, and `PreviousRow` scrolls back
until the selected row is reached before it moves the selection.

Two results follow for an app. `Activate` returns the selected row and column
even when paging has moved that row off screen. And the returned positions
refer to the table recorded last, so an app that has since replaced its data
looks the row up again with `rows().get(row)`.

## 7. Also added: a boxed record table, a height rule for a table above a chart, and six examples

The record table<sup> G27</sup> and the height rule are independent of each other and of the
data table's<sup> G8</sup> state. One of the six examples uses the height rule and a
browsed<sup>G3</sup> data table together.

### 7.1 A record table becomes a list of records when its box does not fit

`RecordTable` is for a receipt or a status: headers, rows of text, an optional
title and an optional line for "no rows". It draws a box when every boxed line
fits the width. At 17 cells<sup>G4</sup> this one fits:

```text
Trees planted

┌──────┬────────┐
│ Tree │ Height │
├──────┼────────┤
│ Oak  │ 3.5 m  │
│ 漢字 │        │
│ Elm  │ 2 m    │
└──────┴────────┘
```

At 16 cells<sup>G4</sup> the same table is stacked<sup>G30</sup>, one `Header: value` line per cell, with
missing cells left out:

```text
Trees planted

Tree: Oak
Height: 3.5 m

Tree: 漢字

Tree: Elm
Height: 2 m
```

Values are never cut: a box is as wide as its longest values, and the stacked
form<sup> G30</sup> wraps them. The box's width is read from its
top border, which is as wide as every row, so no row is built to find that the
box will not fit. The title and the "no rows" line have to fit too. For a table
of names and values, `StackedLabels::FirstColumn` stacks a two-cell<sup>G4</sup> row as
`name: value`.

Unlike the data table<sup> G8</sup>, a record table<sup> G27</sup> changes text even for a pipe: each
control character, a line break or tab included, becomes one space, because a
line break inside a cell<sup>G4</sup> would break the box.

### 7.2 The chart under a table keeps a share of the panel's height

`split_table_and_chart(panel_height, num_fixed_rows, num_body_lines)` returns
how many rows go to the table's body, a blank gap and the chart. It is
arithmetic only: it draws nothing. `num_fixed_rows` is everything else in the
panel<sup>G21</sup> (titles, table headings and hints), and `num_body_lines` is what the table
would show if it could: its rows and its wrapped notes<sup>G19</sup>.

**File: `crates/avandar-tui-charts/src/table/split.rs`**

```rust {7-9}
pub fn split_table_and_chart(
    ...
) -> TableChartSplit {
    let num_free = panel_height.saturating_sub(num_fixed_rows);
    let num_gap_rows = u16::from(panel_height >= GAP_FROM_HEIGHT).min(num_free);
    let num_shared = num_free - num_gap_rows;
    let num_kept = (panel_height / 3)
        .clamp(4, 9)
        .min(num_shared.saturating_sub(1));
    ...
}
```

The chart keeps a third of the panel's<sup>G21</sup> height, at least 4 and at most 9 rows,
but never more than all but one of the rows left after the fixed rows and the
gap. The table takes what it needs of the rest, and the chart gets anything the
table leaves. In a 24-row panel with 4
fixed rows, a 30-line table gets 11 rows and the chart 8. A 3-line table gets
3 and the chart 16.

### 7.3 Six other displays are documented as examples that compile and run as tests

`docs/recipes.md` in the crate shows a panel<sup>G21</sup> of headline figures, ratatui's own
table above its sparkline, a numbered log, a browsed<sup>G3</sup> table above a chart of its
selected column, a printed trend report and a small version dialog. The new
`recipes` module has no items: it includes that file as its documentation, so
every example compiles and runs with the crate's tests.

## 8. The average dots now share the top row of a bar of the same value

This change is to the existing column chart<sup> G6</sup> and is independent of everything
above. A column chart can draw an average as a dotted row, and at an exact row
boundary the dots belong on the top row that an equal bar fills (ATK-42). The
five-row test chart, with an average of 8 on a scale to 10, draws as follows.

```text
Before this change          Now
    8.0│················       10.0│███
       │███ ███     ███         8.0│················
       │███ ███ ███ ███            │███ ███ ███ ███
       │███ ███ ███ ███            │███ ███ ███ ███
      0│███ ███ ███ ███           0│███ ███ ███ ███
```

> *Values 10, 8, 6 and 8 with an average of 8, in five rows. The numbers left
> of `│` are the scale, each `█` column is a bar, and `·` marks the average's
> dots, which are drawn across the bars too.*

The old code computed `floor((1 - average / maximum) * height)`. For an average
of 8 on a scale to 10 in 5 rows, `(1 - 8/10) * 5` comes out as
`0.9999999999999998`, which floors to row 0 instead of row 1, counting rows from
0 at the top.

**File: `crates/avandar-tui-charts/src/columns/grid.rs`**

```rust {3,7-12}
pub fn find_average_row(average: f64, maximum: f64, height: u16) -> u16 {
    let rows = f64::from(height);
    let filled_rows = (average / maximum).clamp(0.0, 1.0) * rows;
    let nearest_row = filled_rows.round();
    // Only the rounding error of the division may move a value onto a
    // boundary, so that the average shares the top row of an equal bar.
    let tolerance = 4.0 * f64::EPSILON * filled_rows;
    let top = if (filled_rows - nearest_row).abs() <= tolerance {
        nearest_row
    } else {
        filled_rows.ceil()
    };
    to_whole_cells(rows - top, height.saturating_sub(1))
}
```

In exact arithmetic the old and new formulas are the same, because
`floor(height - x)` equals `height - ceil(x)`. The clamps keep the old ends: an
average at or below zero is on the bottom row, and one at or above the maximum<sup>G2</sup>
on the top row. What differs is how rounding error lands. The new form counts
filled rows the way a bar does, and treats a result within a few units of
floating-point precision of a whole number as that number.

Counting filled rows is what corrects the example: `8/10 * 5` comes out as
exactly 4, so the dots go on the fourth row from the bottom. The tolerance is
for rounding error that lands just above a whole number. Seven on a scale to 25
in 25 rows gives `7.000000000000001` filled rows, which a bare `ceil` would turn
into 8 and put the dots one row above the bar. A unit test compares the result
with whole-number arithmetic for heights up to 30, including averages that are
sevenths.

## 9. The charts crate can now be published and turned on through the umbrella crate

With plots and tables in it, the crate drops `publish = false` from its
manifest, and the umbrella crate<sup> G34</sup> gains a feature.

**File: `crates/avandar-tui-kit/Cargo.toml`**

```toml {3-4}
[features]
default = []
# Drawing a chart takes a `Theme` of the widgets crate, so an app needs both.
charts = ["dep:avandar-tui-charts", "widgets"]
```

`charts` also turns on `widgets`, so an app can name the `Theme` and
`WidthLimit` a chart takes from the same umbrella<sup>G34</sup>. The widgets crate has no
default features, so nothing optional comes with it. Nothing is published by
this change. The finished implementation plan is deleted, and the docs and the
spec are updated for plots, tables and the three behaviors settled while
building: markers<sup>G15</sup> count toward the maximum<sup>G2</sup>, a lone dashed point is drawn, and
notes<sup>G19</sup> are drawn at the left.

The charts spec stays in `docs/specs/` instead of moving to `docs/archive/`,
because it also describes how huckleberry-cli<sup>G12</sup> is to adopt these parts<sup>G22</sup>.
`docs/milestones.md` moves the crate specs together, once the last app has
adopted its crates, in the work it calls `roadmap-acceptance`.

The crate never writes to or reads from a terminal, so no terminal test layer
applies. Its new box and separator characters are in the one glyph file that a
test checks against the characters measured in every supported terminal.

## 10. Interface changes

Every new item is exported from its module and from the crate root.

| Addition | Public items | Section |
| --- | --- | --- |
| Line plot | `LinePlot`, `PlotSeries`, `PlotPoint`, `PlotPattern`, `PlotMarker`, `PlotTick`, `smooth_curve`, `axis_maximum_for` | §4 |
| Data table<sup> G8</sup> | `DataTable`, `TableColumn`, `TableRow`, `BrowsedTable`, `DataTableState`, `DataTableMotion`, `DataTableOutcome` | §5, §6 |
| Smaller parts<sup>G22</sup> | `RecordTable`, `StackedLabels`, `split_table_and_chart`, `TableChartSplit`, the `recipes` module | §7 |
| Umbrella<sup>G34</sup> | The `charts` feature and `avandar_tui_kit::charts` | §9 |

`DataTableMotion` and `DataTableOutcome` are `#[non_exhaustive]`, so a `match`
on either outside the crate needs a wildcard arm.

One output that already existed changes: the column chart's<sup> G6</sup> average row<sup> G1</sup>, only
where the average falls on a row boundary that the old rounding missed (§8).
For values 10, 8, 6 and 8 with an average of 8 in five rows:

| | Top row | Second row |
| --- | --- | --- |
| Before | Scale reads `8.0`, dots across, above the bars of 8 | No dots |
| Now | Scale reads `10.0`, no dots | Scale reads `8.0`, dots across |

## 11. Decisions

- **Drawing a table never changes which cell<sup>G4</sup> is selected.** The alternative was
  to clamp the stored selection to the data at each draw; a briefly short read
  would then lose the reader's<sup>G25</sup> place. Revisit if apps turn out to act on a
  selection the reader cannot see.
- **The app turns key presses into table movements, and the data table<sup> G8</sup> reads no
  keys.** A `handle_key` method with default keys was rejected: it would give
  the crate a keyboard dependency, and each app's key map is its own. Revisit if
  several apps write the same map.
- **On a screen, a table column's width comes from its heading and minimum
  width, not from the values in it.** Widths that follow the cells<sup>G4</sup> were rejected
  because they would jump while scrolling. Revisit if apps report routine values
  cut to an ellipsis.
- **The call that tells the table state its size is public, so an app that draws
  the lines itself can make it, and drawing works without it.** Making
  `record_size` private to the widget was rejected because an app without a
  ratatui frame has no widget, and its motions<sup>G17</sup> would all be ignored. Revisit if
  no app draws that way.
- **Printing and browsing<sup>G3</sup> are two methods.** One method with an optional state
  argument was rejected so that each keeps the `to_lines` shape other parts<sup>G22</sup>
  have.
- **The line plot is drawn in ASCII characters.** Braille, which has finer resolution, was rejected: a
  plot is pasted into messages, and patterns<sup>G23</sup> must survive without color. Revisit
  if an app needs more points than columns and never pastes the result.
- **The charts crate<sup> G5</sup>, not each app, smooths a line plot's series<sup>G28</sup>.** Leaving it to each app was rejected
  because it shapes a drawing rather than the data it starts from.
- **A missing sample does not break a smoothed curve.** The alternative is to
  break the curve there, as an unsmoothed line does. The reason is not recorded;
  revisit if an app smooths a series<sup>G28</sup> whose gaps matter.
- **A record table<sup> G27</sup> turns control characters into spaces even for a pipe.**
  Keeping the bytes, as the data table<sup> G8</sup> does, was rejected because a line break in
  a cell<sup>G4</sup> breaks the box. Revisit if an app needs the exact text in piped output.
- **The app chooses with an option how a record table<sup> G27</sup> too wide for its box
  labels its values.** The two label forms are `Header: value` and `name: value`.
  Recognizing particular header words was rejected: an app's wording must not
  steer the layout.

## 12. Decisions made for you

These decisions were taken for the toolkit as a whole, so several reach past
this change. The table says where each one lands; the text of each follows with
its ID. Several name later work, in this toolkit's later milestones such as M9.a
and M12 or in huckleberry-cli<sup>G12</sup>, an app that is to move onto these parts<sup>G22</sup>; that
work is not part of this change.

| ID | Where it applies |
| --- | --- |
| PX1, PX2 | How the work is sliced<sup>G29</sup> and merged. This change is one slice. |
| PX5 | Here, for every new part<sup>G22</sup>. The two exceptions to untouched text at natural width<sup> G18</sup> are the record table's<sup> G27</sup> control characters (§7.1) and an existing strip chart's cut label. |
| PX6 | Later: huckleberry-cli's<sup>G12</sup> hosted prompts. |
| PX7 | Here: parts<sup>G22</sup> accept an app's own style and keep cues besides color. The app-side mapping comes later. |
| PX14 | Here: the crate depends on ratatui and the widgets crate and uses Rust 1.88. |
| PX16 | Here: plot and table text on a screen is made portable<sup> G24</sup>. |
| PX17 | Partly here: wrapped notes<sup>G19</sup>, separators in their row's paint<sup>G20</sup>, a straight plot axis. Apps adopt later. |
| PX18 | Later: huckleberry-cli's<sup>G12</sup> dark palette. |
| PX19 | Here (§9). Publication is still to be approved. |
| PX20 | Here (§4.1 and §6). |
| PX24 | Planning approval. No code. |
| PX86 to PX89 | Here (§5.1, §9, §4.3). |

### PX1: Size of a change

Keep each change independently testable. Split large crates by module family
and move real callers early so interface gaps surface in time. Each app's
changes run in order because they share files.

### PX2: Shared edits

Only disjoint registration rows and derived lockfile updates may overlap. Order
shared code, feature keys, glue and tests explicitly. Rebase the later change,
reconcile both sets of rows, regenerate and inspect the lockfile, and rerun
checks on the combined result.

### PX5: Rows for screens and streams

A row-based view returns ratatui lines at the requested size. The widget draws
those same rows, verified cell<sup>G4</sup> by cell. Natural width<sup> G18</sup> preserves the app's text
for pipes. The app chooses the stream, ANSI styling, cursor movement and plain
output.

### PX6: Native lines for hosted prompts

Huckleberry<sup>G12</sup>'s input queue keeps its frame type generic. From M9.a, hosted
frames, ordinary output, notices and summaries use owned ratatui lines. Convert
older senders at one app boundary until the last sender and consumer move in
M12. Then delete the ANSI parser. This preserves styles and queued input.

### PX7: Background and color

Use the background reply [the terminal's answer when the app asks for its
background color] when available and an unknown palette when absent. Respect
`NO_COLOR` throughout Huckleberry<sup>G12</sup>. Map its eleven additional roles [color roles
of its own, beyond the toolkit's] for every palette and retain cues besides
color for selection, bars and averages.

### PX14: Crate boundaries

The design uses one roadmap and seven crate specifications with shared
interfaces. Apps move after the capabilities they use, with Rust 1.88. The
brain upgrade [moving the `brain` app, `jpsyx/brain`, to ratatui 0.30] can start
independently. Platform behavior and the editor choice
require evidence in the slices<sup>G29</sup> that own them.

### PX16: Source text and display width

Draw an emoji family as its first person because its full form measures two, six
or eight cells<sup>G4</sup> across terminals. Preserve its original cluster [all the joined
characters that make up the one emoji] in storage, editing and copying,
including soft wraps and split spans. Keep non-emoji joiners and emulator cell
positions.

### PX17: Visible behavior during adoption

Align dashboard stripe hours [the hour figures beside the timeline strips on
Huckleberry<sup>G12</sup>'s dashboard] to the right, wrap summary notes<sup>G19</sup> at spaces, color
separators with their row and keep the plot axis straight. Check each
intentional change and preserve unrelated output.

### PX18: Keep Huckleberry's dark role styles

Use `Theme::with_role` in Huckleberry<sup>G12</sup>'s dark palette for bold bright white
selection and bold bright yellow warnings. This preserves the existing warning
emphasis and selection cues while other apps keep shared defaults. Apply
overrides when rebuilding the theme after a late reply [the terminal's
background color answer, arriving after the app stopped waiting for it]. Test
the widget and line paths with all palettes, including `NO_COLOR`.

### PX19: Complete capabilities only

Keep a new crate at `publish = false` and outside the umbrella<sup>G34</sup> until its first
complete capability passes its checks. Style and read-only documents qualify
separately from later extensions. Test features in every crate and package
publishable crates with their dependencies. Publication requires separate
approval.

### PX20: Verification and integration

Reserve the plot's value column<sup> G35</sup> independently of height and ticks. A maximum<sup>G2</sup> of
5,000 narrows the plot by one column, the explicit pipe exception. Table
drawing records geometry and keeps the stored selection, including across size
and data changes.

### PX24: Approval for planning

The revised roadmap and seven crate specifications are approved as the basis
for writing plans. This covers technical design only. Releases, merges,
signed-in access, changes to recorded user choices and closeout retain their
separate approval requirements.

### PX86: Draw browsed table notes from the left

Wrap notes<sup>G19</sup> at spaces with `wrap_line`. Each wrapped row starts at the table's
left edge, even if the supplied line was centered or right-aligned. Clearing
the alignment keeps the returned lines and the widget consistent. The
regression covers both supplied alignments and compares the two renderings.
Static `DataTable::to_lines` still omits notes.

### PX87: Enable widgets with the umbrella charts feature

Selecting `charts` on `avandar-tui-kit` also enables `widgets`. This lets an
app draw a chart using `Theme` and `WidthLimit` from the same umbrella<sup>G34</sup>. Charts
already depend on widgets for style. The umbrella test draws a bar chart using
those imports. Defaults remain empty and `charts` alone selects no optional
widget capabilities.

### PX88: Include markers in the vertical scale

A marker<sup>G15</sup> at 8 over a line at 1 used to land on the line under the label 1. For
a drawable plot, include finite markers at or before their own series<sup>G28</sup>' cutoff<sup>G7</sup>
when choosing the vertical maximum<sup>G2</sup>. Keep the clipped line endpoint and use the
same scale for the plot width and the drawing. Markers alone still do not
satisfy the series data requirement. Check that the scale reaches 10 and the
marker appears above the line, that moving it past the cutoff restores the
maximum of 1, and that a marker at 5,000 widens the value column<sup> G35</sup>.

### PX89: Keep the only point of a dashed run visible

Draw a dash for a run of exactly one point, even when the pattern<sup>G23</sup> would skip
that cell<sup>G4</sup>. This includes isolated readings between gaps and a single point left
by a cutoff<sup>G7</sup>. Otherwise resizing can hide the only reading. Keep the usual
pattern on longer runs, including their first cell, and preserve the other
patterns and drawing order. Verify isolated readings at multiple sizes. ATK-56
separately covers longer lines hidden by the pattern.

## 13. Deliberately not handled

- **Moving an app onto these parts<sup>G22</sup>.** huckleberry-cli<sup>G12</sup> adopts them in later
  slices<sup>G29</sup> (`m5-huckleberry-text-charts`, `m5-huckleberry-plots`,
  `m5-huckleberry-data-table`). Nothing here changes an app.
- **Publishing.** The crate can be published, and is not.
- **Keys, mouse areas and an example program.** The app binds keys to motions<sup>G17</sup>.
- **Negative values, logarithmic scales and sub-cell<sup>G4</sup> plots.**
- **An average just above a boundary.** 8.01 on a scale to 10 in 5 rows puts
  the dots on the top row, where a bar of 8.01 draws nothing, because bars round
  to eighths of a cell<sup>G4</sup> and the average's row does not. This is unchanged.
- **Known follow-ups, each tracked under `docs/product-manager/tasks/`:**
  - ATK-43: joined column labels can make a later label start left of its slot.
  - ATK-56: the dash pattern<sup>G23</sup> can hide some or all of a dashed line.
  - ATK-57: one long row label can leave a browsed<sup>G3</sup> table showing labels only.
  - ATK-59: a table frame measures every row's label three times.
  - ATK-60: rounding at a scale threshold can double the vertical axis.
  - ATK-63: a solid line with several points per cell<sup>G4</sup> loses its slope strokes.
  - ATK-64: in narrow panels<sup>G21</sup> the sparkline recipe<sup>G26</sup> shows the oldest values, and
    the version dialog recipe cuts a line without an ellipsis.
  - ATK-71: the charts spec and a code comment say both end labels<sup> G10</sup> are always on
    the first tick row, but when they would collide the last one goes to a later
    row.

## 14. Open questions

These choices are not settled. Merging this change as it is chooses the option
marked "No action required".

1. **Should a line plot whose axis ends at 0.1 go on writing `0.1` beside both its top and middle rows at some heights?** The axis ends at 0.1 when nothing drawn is above 0.1, for example when every total plotted is 0. In a drawing area<sup> G9</sup> with an odd number of rows from 3 to 85, the middle row stands for 0.05 and reads `0.1`, the same as the top row. With an even number of rows, and with some odd numbers above 85, it reads `0.0`.
   - **Recommendation:** Merge the plot as it is, and let ATK-70 decide it once huckleberry-cli<sup>G12</sup> draws with it. The app's own plot writes the same numbers today, and the charts spec promises that the app's `h summary --curve` output keeps its bytes unless the maximum<sup>G2</sup> is 5,000. A repeated `0.1` still misleads, which is why it is tracked.
     - **Required after merging:** ATK-70, already filed under `docs/product-manager/tasks/`.
   - **Alternative:** Keep these numbers for good. The plot goes on matching the app's, and readers<sup>G25</sup> of a plot of zeros can see `0.1` twice.
     - **No action required.** The change already writes these numbers, and a test expects them.
   - **Alternative:** Leave the middle row unnumbered when the axis ends at 0.1. `0.1` would never repeat, and the app's piped output would change for such a plot, which the charts spec would have to list.
     - **Required before merging:** The author changes `build_value_cell` in `crates/avandar-tui-charts/src/plot/mod.rs`, updates the rows the tests expect, and records the difference in `docs/specs/avandar-tui-charts.md`.

## 15. Sources

[1] F. N. Fritsch and J. Butland, "A method for constructing local monotone
piecewise cubic interpolants", *SIAM Journal on Scientific and Statistical
Computing*, vol. 5, no. 2, pp. 300-304, 1984.
https://doi.org/10.1137/0905021

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

1. From a fresh checkout of this branch, install a Rust toolchain
   ([rustup.rs](https://rustup.rs)). No database, application or account is
   needed.
2. Run every test of the charts crate<sup> G5</sup>, including the README and recipe<sup>G26</sup>
   examples. Each suite ends with `test result: ok`.

   ```sh
   cargo test -p avandar-tui-charts --all-features
   ```

3. Run the umbrella<sup>G34</sup>'s feature test.

   ```sh
   cargo test -p avandar-tui-kit --features charts --test charts
   ```

4. Check the average-row fix through the public API.

   ```sh
   cargo test -p avandar-tui-charts --test parts average_dots_follow_exact_boundaries
   ```

   - **Before this change:** the dots and `8.0` were on the top row, above the
     bars of 8.
   - **Now:** the top row reads `10.0`, and the dots are on the second row.
5. Compare that row with whole-number arithmetic.

   ```sh
   cargo test -p avandar-tui-charts --lib average_rows_match_integer_arithmetic
   ```

6. To see drawn output, read the expected rows in the tests, since no program in
   the repository draws these parts<sup>G22</sup>. In
   `crates/avandar-tui-charts/tests/parts/`, read `plot.rs`
   (`every_series_keeps_its_own_pattern`), `table_browse.rs`
   (`headings_are_cut_where_the_window_is`) and `record_table.rs`
   (`a_box_is_as_wide_as_its_texts`).
7. Run the table's reading-position tests on their own.

   ```sh
   cargo test -p avandar-tui-charts --test parts table_state
   ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Average dots (average row) | The dotted row a column chart<sup> G6</sup> can draw to mark the average of its values. |
| **G2** Axis maximum (maximum) | The value at the top of a plot's or chart's vertical axis. A line plot rounds it up from the largest value drawn; a column chart<sup> G6</sup> uses the largest value itself. |
| **G3** Browse (browsable) | To look through a table on screen, moving a selected cell<sup>G4</sup> and scrolling, as opposed to printing it once. |
| **G4** Cell | The space one character takes on a terminal, used as the unit of width; in a table, also the place where one row meets one column. |
| **G5** Charts crate | The toolkit library that produces text charts and tables for an app to draw or print. |
| **G6** Column chart | A chart with one vertical bar per period. |
| **G7** Cutoff | The point on the horizontal axis past which a series<sup>G28</sup> is not drawn, such as the current time for today's figures. |
| **G8** Data table | A table with a label column<sup> G14</sup> that can be printed whole or browsed<sup>G3</sup> with a selected cell<sup>G4</sup>. |
| **G9** Drawing area | The area of a line plot, between the axes and the end label<sup> G10</sup>, where the series<sup>G28</sup> are drawn. |
| **G10** End label | Text the app attaches to one series<sup>G28</sup>, shown to the right of the drawing area<sup> G9</sup> where that series ends. |
| **G11** Group heading (subgroup heading) | A heading centered over neighboring table columns; a subgroup heading is a second, narrower level under it. |
| **G12** huckleberry-cli (Huckleberry) | An app, in its own repository, that is to move onto these parts<sup>G22</sup> later. |
| **G13** Inline prompt | A terminal interface drawn among the normal lines of output instead of taking over the whole screen. |
| **G14** Label column | A data table's<sup> G8</sup> leftmost column, naming each row, which stays on screen while other columns shift. |
| **G15** Marker | A single character drawn at an exact point of a line plot, over the lines. |
| **G16** Missing reading | A point or value the app does not have, as opposed to zero. |
| **G17** Motion | One step a person takes in a data table<sup> G8</sup>, such as next row, page up or choosing the cell<sup>G4</sup>; the app decides which key does it. |
| **G18** Natural width | A width setting with no limit, used for pipes and files, where nothing is cut. |
| **G19** Note | A line of explanation the app attaches below a data table's<sup> G8</sup> rows. |
| **G20** Paint | The color and text style of a series<sup>G28</sup> or row: a theme role<sup> G32</sup> or a style the app supplies. |
| **G21** Panel | A rectangular area of an app's screen. |
| **G22** Part | One building block the toolkit offers an app, such as a plot or a table, which the app calls to get rows of text. |
| **G23** Pattern | The kind of stroke, solid, dashed or dotted, that tells one series<sup>G28</sup> from another without color. |
| **G24** Portable form (made portable) | Text rewritten so that every supported terminal gives it the same width, except for a few kinds of character such as flags. |
| **G25** Reader | The person looking at and operating the app's output. |
| **G26** Recipe | A documented example, built from a few calls, for something that needs no part<sup>G22</sup> of its own. |
| **G27** Record table | A small table for a receipt or status, drawn in a box, or as a list of records when the box does not fit. |
| **G28** Series | One set of points plotted as one line on a line plot. |
| **G29** Slice | One separately merged piece of the planned work. |
| **G30** Stacked form (stacked) | The layout of a record table<sup> G27</sup> that does not fit its box: one labelled line for each value, such as `Header: value`. |
| **G31** Stretch (dashed run) | An unbroken section of a series<sup>G28</sup>, between missing readings<sup> G16</sup> or up to its cutoff<sup>G7</sup>. |
| **G32** Theme role | A named use of color, such as muted or warning, that the app's theme turns into an actual style. |
| **G33** Tick label | Text the app places under a line plot's horizontal axis, such as a time of day. |
| **G34** Umbrella crate (umbrella) | The single toolkit library an app can depend on, switching each included library on as a feature. |
| **G35** Value column | The column of numbers at the left of a line plot's vertical axis. |
| **G36** Window | The run of neighboring table columns currently on screen, always including the selected one. |

</small>
