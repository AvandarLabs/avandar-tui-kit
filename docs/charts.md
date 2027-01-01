# Charts

`avandar-tui-charts` draws numbers as text: labelled bars, a sparkline, strips
of a timeline, daily columns with an average, line plots, a table to browse and
a table to print. It is a building block with no features, and it needs only
ratatui and the `style` module of `avandar-tui-widgets`. The umbrella has it as
`charts`, which turns on `widgets` too.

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
| `LinePlot` | As many as the height it is given | A size |
| `DataTable` | Headings and one per row; browsed, as many as the height | A width; browsed, a size and a state |
| `RecordTable` | A box, or stacked records when the box is too wide | A width |

The width is a `WidthLimit` of the shared styles:

- `Cells(width)` is a screen. The text is made portable, so every terminal
  agrees on its width. Bars do not make room for a note: a note that runs past
  the width is cut. Below four available cells the bars disappear, then the row
  itself is cut. A strip shortens before losing a column. A narrow
  sparkline drops the oldest values and rescales to the ones left, so a value
  can draw a different block at another width.
- `Natural` is a file or a pipe. Nothing is cut, wrapped or rewritten, and the
  app's text comes out byte for byte. There are two exceptions: a ruler label
  ends where its strip ends, and `RecordTable` draws each control character,
  a line break or tab included, as one space.

## Honest numbers

- Every scale starts at zero, and all rows of a chart share one scale.
- `None` and a value that is not finite are missing. A missing value has no bar,
  a blank cell or an empty slot, and is written as `MISSING`, a dash.
- A negative value is drawn as zero. Its text is the app's and is not touched.
- A bar above zero always shows at least one eighth of a cell. A column rounds
  to the nearest eighth, so a value under a sixteenth of a row draws nothing.
- An average does not change the scale. Its row carries its number even at the
  top or bottom of the scale.
- At an exact row boundary, an average sits on the top row filled by a bar of
  the same value, also where the division rounds just off the boundary.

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
follows the cells would jump while scrolling. The label column is as wide as
its longest label, its heading or its minimum width. On a screen narrower than
that the row is cut and no other column shows. In print the columns follow the
cells too, because nothing is cut there.

Notes scroll with the rows and are drawn at the left, whatever their alignment.
The printed table leaves them out.

A panel too short for every heading row and a row of data drops the subgroup
headings first, then the group headings, then the column headings.
`split_table_and_chart` shares a panel between a table and the chart below it:
the chart keeps a share of the height, the table takes the rows it needs of the
rest, and the chart gets what is left over.

## When a chart cannot draw

A chart of a fixed size answers `fit(size)`: `Fits`, `NoData` or `TooSmall`.
When it does not fit it returns blank rows, and the app writes the message.
`NoData` comes first, since a larger panel would not help. A column chart that
needs more than `u16::MAX` cells of width never fits. No part panics on any
input, so no function returns an error.

## Styles

Every piece has a role of the theme, and the pieces an app has roles of its own
for take a `Paint`: a role, or a finished style. The crate never changes a
finished style, with one exception, so an app resolves the palette and
`NO_COLOR` in its own roles. The exception is a column chart's average dot over
a bar: it keeps the average's style and takes the bar's color as its
background, unless that is the dot's own text color. Under columns, only a
label's own text is styled, not the spaces around it.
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
terminal: test layers 1 and 2 cover all of it. Its `docs/recipes.md` shows what
needs no part of its own, and its code is tested with the crate.
