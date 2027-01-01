# A crate for reading documents in a terminal: `avandar-tui-document`

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>42</td><td>Insertions (+)</td><td>7,431</td></tr>
> <tr><td>Added</td><td>40</td><td>Deletions (-)</td><td>0</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+7,431</td></tr>
> </table>

</small>

## 1. Purpose

The toolkit had no part for showing text that a person reads, such as a markdown
guide or a long plain file. Text drawn in a terminal is not the text it came
from: wrapping a line drops the spaces at each break, a narrow table shortens its
cells, and borders and quote bars<sup> G17</sup> appear that nobody wrote. A reader who selects
a wrapped paragraph or a table and copies it from the screen gets broken lines,
missing characters and box-drawing signs. With this change an app can show such
text in a scrolling view, with or without a cursor, and get back the document's
own text for any selection. No app uses it yet.

This change:

- Holds a document as lines that do not depend on the screen width or the color
  theme (§4).
- Draws those lines as rows that remember which part of the text each character
  on screen came from (§5).
- Shows markdown, including lists, quotes, code blocks and tables (§6).
- Copies a selection from the document's text, never from the screen (§7).
- Keeps a cursor on its character, and the reader's place, when the view is
  resized (§8).
- Records why the toolkit builds its own viewer instead of adopting a ready-made
  viewer or editor library, and updates the design documents to match (§10).

## 2. Background technical context

```text
crates/
├── avandar-tui-document/                   (new)
│   └── src/
│       └── row_window.rs                   (new)
├── avandar-tui-widgets/
│   └── src/style/
└── ratatui-mouse/
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-document` | The new library that shows text a person reads in a terminal app. It sits beside the other crates of the toolkit, and draws with the `ratatui` library. |
| `row_window.rs` | Holds the rows drawn by the last layout<sup>G11</sup> and tracks which of them are in view. `DocumentState` uses its `RowWindow` type to scroll, and to turn two cells of the drawn rows<sup> G7</sup> (each a row number and a column) into a range of the document's text. |
| `style` | The part of the widgets crate that holds color themes and measures, wraps and shortens text to fit a width. The new crate draws its rows through it. |
| `ratatui-mouse` | The toolkit's library for mouse input, including selecting and copying text on screen. The new crate plugs into its selection interface when the `mouse` feature is on. |

</small>

## 3. Shape of the solution

Sections 4 to 8 follow one path, from the app's text to the screen and back. The app hands text to a `Document`. A `DocumentState` lays that
document out at the width of the view and keeps the resulting rows, the scroll
position and the cursor. The app draws the state as a ratatui widget, or asks it
for the rows as styled lines. A copy goes the other way: two cells of the drawn
rows<sup> G7</sup>, each a row number and a column, become a range of the document's text.

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 340}}}%%
flowchart TD
  APP["The app's text:<br/>plain text, styled lines or markdown"]
  DOC["Document:<br/>logical lines, with no width and no theme"]
  ROWS["Layout at a width and theme:<br/>rows, each with a record of<br/>what its cells stand for"]
  STATE["DocumentState:<br/>kept rows, cursor, scroll position"]
  DRAW["Screen rows:<br/>DocumentView widget or to_lines"]
  COPY["Copied text:<br/>positions_between, then source_text"]
  APP -->|"read once"| DOC
  DOC -->|"laid out when width or theme changes"| ROWS
  ROWS -->|"stored in"| STATE
  STATE -->|"draws"| DRAW
  STATE -->|"the app passes the two end cells of a selection"| COPY
  DOC -->|"supplies the text"| COPY
```

> *The screen rows are an end point: no arrow leads from them back to the copied
> text.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **draws** | The widget draws the state's rows, or `to_lines` returns them as styled lines. |

The crate never owns the event loop. It reads no file, stores no data, starts no
thread, writes nothing to the terminal and touches no clipboard: the app passes in key events
and text, and takes out rows and strings. Markdown support and mouse selection
are cargo features named `markdown` and `mouse`, both off by default.

## 4. A document holds its text as lines that do not depend on width or theme

This section covers the first layer, which answers what a document stores before
anything is drawn.

### 4.1 `Document` holds the content, and `DocumentState` holds the cursor and scroll position

**File: `crates/avandar-tui-document/src/document/mod.rs`**

```rust
pub struct Document {
    source: Option<String>,
    lines: Vec<LogicalLine>,
    /// Where each line starts in the source, when the lines are its own.
    line_starts: Option<Vec<usize>>,
}
```

A `Document` has no cursor and no scroll position. It can therefore be printed
without a view, with `Document::to_lines`, and shown again after the app reads a
changed file, with `DocumentState::replace_document`. With
`WidthLimit::Natural`, `Document::to_lines` wraps and cuts nothing: a logical
line<sup> G12</sup> stays one row and a table keeps its borders, which suits output to a pipe.
The three ways to make a `Document`
differ in what they can hand back:

| Constructor | One logical line is | What `source()` returns |
| --- | --- | --- |
| `from_text` | One line of the text. A line feed, a carriage return with a line feed, or a lone carriage return ends it. | The text, byte for byte |
| `from_lines` | One styled `Line` the app built, even if a span holds a line feed | Nothing |
| `from_markdown` | One heading, paragraph, list item, code line, table row, rule or blank row | The markdown, byte for byte |

Only `from_text` records `line_starts`, because only its lines are pieces of the
source<sup>G19</sup>. That is what lets a copy of plain text return the original line endings,
while a copy from the other two joins lines with `\n`.
Markdown also starts a new logical line<sup> G12</sup> at a hard line break and at each further
paragraph of a list item.

### 4.2 A line read from markdown stores style roles, such as heading or code, instead of colors

**File: `crates/avandar-tui-document/src/document/logical_line.rs`**

```rust {3,5,7}
pub struct LogicalLine {
    /// What the line says. The cursor walks through it and copies slice it.
    pub text: String,
    /// The parts of `text` after its prefix, in order and without gaps.
    pub pieces: Vec<LinePiece>,
    /// What is drawn before the pieces.
    pub prefix: Vec<PrefixPart>,
    ...
```

A logical line<sup> G12</sup> is one line before wrapping. Its `text` is what the line says:
for plain text the line itself, for markdown the words without their markup. Each of the
`pieces` gives one range of that text a style. Markdown gives it a role<sup>G4</sup>, such as
"heading" or "code", which becomes a color only when a theme is known. A line from
`from_lines` keeps the styles the app gave it, colors included. `prefix` is what is
drawn in front: a quote's bar, an indent or a list marker.

Because nothing here depends on a width or a theme, a position in a document can
be written as a line number and a byte offset into that line's `text`. That pair,
`DocumentPosition`, means the same character after any resize. The `Debug` output
of a document, a row and a state shows counts and positions and no text, so a log
of one does not record what the reader was reading.

## 5. Each drawn row records which text every cell stands for

This section covers the step from logical lines<sup> G12</sup> to rows, on which both copying
and the cursor depend.

### 5.1 A logical line becomes rows in five steps

The obvious way to copy from a terminal view is to read the characters back from
the screen buffer. This crate never does that. The function it uses to wrap
lines, `wrap_line_to_rows` in the widgets crate, returns for every cell of a wrapped row the range of its input
that the cell draws, and the layout<sup>G11</sup> keeps its own record of everything it added
around the wrapper's rows.

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 420}}}%%
flowchart TD
  A["1. lay_out_line:<br/>choose how this kind of line is drawn"]
  B["2. PreparedLine::from_logical_line:<br/>turn tabs into spaces and remember<br/>which tab each space came from"]
  C["3. wrap_line_to_rows:<br/>break at the width, and report<br/>which input each cell draws"]
  D["4. push_alignment and push_prefix:<br/>add blanks, bars, indents and markers"]
  E["5. push_wrapped_cells:<br/>translate each wrapped cell back<br/>to the line's own text"]
  A --> B --> C --> D --> E
```

> *Steps 2 and 3 each change the text on the way to the screen, and step 5 undoes
> both changes for the record that the row keeps.*

The result of step 5 is a `DocumentRow`: one styled line to draw, plus a list of
cell runs<sup> G3</sup> that describe its cells from left to right.

**File: `crates/avandar-tui-document/src/document/row.rs`**

```rust
enum CellRun {
    /// The layout added them.
    Added(u32),
    /// Each cell is one byte of the text.
    Bytes(Range<usize>),
    /// All of them are one piece of the text.
    Whole {
        source: Range<usize>,
        num_cells: u32,
    },
}
```

`Added` cells stand for nothing: a border, padding, a quote's bar. `Bytes` covers
a stretch where each cell is one byte of the text, as in printable ASCII, so a long
plain row needs one run and no entry per cell. `Whole` covers cells that stand
for one piece of text together: a wide character, the spaces of a tab, an emoji
sequence drawn in a shorter form, or the `…` of a cut table cell<sup> G5</sup>.

#### Step 1. `lay_out_line`

`lay_out_line` picks the row width by the kind of line. The view's settings say
whether that kind wraps, and then gets the view's width, or scrolls sideways,
and then gets 65,535 cells, which in practice keeps it on one row. By default
text wraps and markdown code scrolls. Without this step, code blocks would wrap
like prose and their columns would no longer line up. Horizontal rules and table
rows have their own layout<sup>G11</sup> (§6); a table too narrow for a grid<sup>G8</sup> is drawn as
`Header: value` lines, and each of those goes through steps 3 to 5. A view with
no width produces no rows. This step comes first because the width it picks is
what step 3 wraps to. It does not wrap anything itself.

#### Step 2. `PreparedLine::from_logical_line`

`PreparedLine::from_logical_line` walks the line's pieces and replaces each tab
with spaces up to the next multiple of four cells, counted from the start of the
line's text. In a theme without colors it also puts backticks around inline
code. It tags each stretch of the result in one of three ways: copied from the
text, standing as a whole for one character of the text (the spaces of a tab),
or added by the layout<sup>G11</sup> (a backtick). Without the tags, the added spaces and backticks would
be counted as bytes of the line's text, so a copy after a tab or after inline code
would return the wrong characters. It does not add the prefix<sup>G16</sup>, which is drawn per row
in step 4.

#### Step 3. `wrap_line_to_rows`

The widgets crate breaks the prepared line into rows no wider than what the
prefix<sup>G16</sup> leaves, drops the whitespace at each break, and rewrites characters that
terminals measure differently. It returns, for each row, which range of step 2's
output the row draws, and which range is behind each cell. Without that report the spaces dropped
at a break could not be found again.

#### Step 4. `push_alignment` and `push_prefix`

Each row gets its blanks for centered or right-aligned styled lines, then its
prefix<sup>G16</sup>. A list marker is drawn on the first row and counted as text there. Later
rows are indented by as much, and a quote's bar is repeated. The prefix is cut if
needed so that at least one cell is left for text.

#### Step 5. `push_wrapped_cells`

`push_wrapped_cells` records, for each wrapped row, which bytes of the line's
text its cells stand for. For a row of printable ASCII it does this from step
2's tagged stretches without looking at single cells. Any other row is walked cell by cell, and neighboring cells that stand for the
same text are merged into one run.

**File: `crates/avandar-tui-document/src/document/layout.rs`**

```rust {8,9,10}
fn push_wrapped_cells(...) {
    ...
    for column in 0..num_cells {
        ...
        match (&mut piece, source) {
            // A tab's last space takes a character that draws nothing with
            // it, so the tab's cells are one piece with that character.
            (Some(last), Some(source)) if source.start < last.end => {
                last.end = last.end.max(source.end);
            }
            ...
```

The highlighted arm does that merging, and it also keeps the runs from overlapping. A character that occupies no
cell, such as a zero-width space after a tab, is reported together with the tab's
last space, and treating that as a new piece would let two runs claim the same
bytes.

### 5.2 Copying across a tab gives the same text at width 20 and at width 4

The text `ab<TAB>cd` is one logical line<sup> G12</sup> of five bytes: `a`, `b`, the tab, `c`,
`d`.

| View width | Rows drawn | Cells and what they stand for | Copy from the `b` to the `c` |
| --- | --- | --- | --- |
| 20 | `ab  cd` | `a`, `b`, two cells for the tab, `c`, `d` | `b<TAB>c` |
| 4 | `ab` then `cd` | The tab falls at the break and is drawn nowhere | `b<TAB>c` |

The copy is the same at both widths because each row records which of the five
bytes it covers, and a copy takes everything from the first selected byte to the
last, drawn or not.

## 6. Markdown becomes the same kind of lines

This section covers the second way text enters a document. Nothing after it knows
that a line came from markdown, except that a line says whether it is ordinary
text, code, a rule or a table row.

### 6.1 The markdown is parsed once, when the document is made

`from_markdown` runs `pulldown-cmark` with tables, strikethrough and task lists
turned on, and turns its events into logical lines<sup> G12</sup>. Headings differ by color role<sup> G4</sup>
and by added modifiers (underline at level 1, none at level 2, bold italic from
level 3), links are underlined, and inline code keeps its backticks in a theme
without colors, so nothing is told by color alone. Raw HTML is not shown. A link's address is
written after its text only when `MarkdownSettings::has_link_addresses` is set.

### 6.2 Quotes and lists are drawn as prefixes

A quote bar<sup> G17</sup> and an indent go into the line's `prefix`, so a wrapped row keeps
them. A list marker is both drawn and part of the line's text, so a copied list
keeps its numbers and which tasks are done. At width 14, the markdown
`> - one two three` followed by `> - four` gives:

```text
│ • one two
│   three
│ • four
```

The three rows are two logical lines<sup> G12</sup>, whose texts are `• one two three` and
`• four`. The bar is not part of either.

At most 32 levels of quotes and lists are drawn. Deeper levels keep their text
and markers at the 32nd level, so nesting adds no more to the cost of drawing a
line than 32 levels and the markers that line shows.

### 6.3 A table row is one logical line, drawn in a grid or as `Header: value` lines

A table row's text is its cells with one tab between them, so a copy pastes into
a spreadsheet as columns. Each time the width changes, the layout<sup>G11</sup> picks one of two
drawings: a grid<sup>G8</sup> with borders, or a stack<sup>G20</sup> of `Header: value` lines.

**File: `crates/avandar-tui-document/src/markdown/table.rs`**

```rust {6-9}
impl Table {
    ...
    fn column_widths(&self, available: u16) -> Option<Vec<u16>> {
        ...
        // A border and two blanks for each column, and the last border.
        let num_frame_cells = num_columns.saturating_mul(3).saturating_add(1);
        let available = available.checked_sub(num_frame_cells)?;
        if available < num_columns {
            return None;
        }
        ...
```

The highlighted lines take the frame out of the width and give up on the grid<sup>G8</sup>,
by returning `None`, when a column would not get even one terminal cell<sup> G22</sup>.
Otherwise each column is as wide as its widest table cell<sup> G21</sup> when everything fits,
and the columns share the room through the widgets crate's
`allocate_column_widths` when it does not. For a table with
the columns `File` and `Status`, the frame is seven terminal cells, so the grid needs a
width of nine.

| Width | Drawing of the rows `a.rs`, `done` and `b.rs`, `open` |
| --- | --- |
| 24 | A grid<sup>G8</sup> with borders, a header row and both rows in full |
| 9 | A grid<sup>G8</sup> with one terminal cell<sup> G22</sup> per column, every table cell<sup> G21</sup> cut to `…` |
| 8 | Lines `File:`, `a.rs`, `Status:`, `done`, a blank row, then the same for `b.rs` |

A cut table cell<sup> G5</sup> draws the start of its text and `…`, and the `…` cell stands
for everything it hides. For a table with the headers `File` and `Status` and the one body row
`src/version.rs`, `done`, the crate draws this at width 21 and then at width 9:

```text
┌──────────┬────────┐
│ File     │ Status │
├──────────┼────────┤
│ src/ver… │ done   │
└──────────┴────────┘

┌───┬───┐
│ … │ … │
├───┼───┤
│ … │ … │
└───┴───┘
```

In the stacked<sup>G20</sup> drawing each cell follows its header, and the
header label is layout<sup>G11</sup>, not text. The label is cut to 32 terminal cells<sup> G22</sup> and then to
256 bytes, the second limit because characters that take no cell can make a short
label long. The header row itself draws nothing when stacked, unless the table
has no other row. A cell that a short row never had is left out: it is blank in
the grid<sup>G8</sup>, has no stacked line and adds no tab.

A cell is one row of plain text, so bold or code styling inside a cell is
dropped.

## 7. A copy is a range of the document's text, worked out from two cells

This section covers the way back from the screen, using the record from §5.

### 7.1 The two ends of a selection are moved onto text

**File: `crates/avandar-tui-document/src/row_window.rs`**

```rust {12,13,19,20}
impl RowWindow {
    ...
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        ...
            |row| DocumentPosition {
                line: row.document_line(),
                offset: row
                    .text_from(first.column)
                    .map_or_else(|| row.next_start(), |drawn| drawn.source.start),
            },
        ...
            |row| DocumentPosition {
                line: row.document_line(),
                offset: row
                    .text_until(last.column)
                    .map_or_else(|| row.source_range().start, |drawn| drawn.source.end),
            },
        ...
```

Both cells are included and may come in either order. For the start of the range,
the first highlighted pair takes the character at or after the first cell; when
that cell lies past the row's last character, it takes the point where the
line's text continues after the row. For the end, the second pair takes the
character at or before the last cell. The result is one range, so everything between the
two ends is included whether or not any cell showed it.
`Document::source_text` then widens the two ends to whole characters as a reader
sees them (grapheme clusters) and returns the text.

With `one two  three`, with two spaces before `three`, drawn at width 8 as
`one two` and `three`:

| Selection | Range of the text | Copied |
| --- | --- | --- |
| From the first cell to the `e` that ends `three` | bytes 0 to 14 | `one two  three`, both spaces |
| From past the end of the first row to the same `e` | bytes 9 to 14 | `three` |

The same method gives these results. An emoji family is
drawn as its first person, and selecting that drawing returns the whole family.
In a table cell<sup> G21</sup> holding
`src/version.rs` and cut to `src/ver…`, selecting the whole drawing returns
`src/version.rs`, and selecting the `…` alone returns `sion.rs`. A quote bar<sup> G17</sup> or a border row on its own copies
nothing.

A copy that starts at the first thing drawn can miss text that is drawn nowhere.
A stacked table's<sup> G20</sup> header is shown only as labels, so a selection starting at the
top of the table begins with the first body row, while the same selection over a grid<sup>G8</sup>
includes the header. This difference is filed as ATK-82. When the selection
starts above the table, the header line lies inside the range and is copied at
any width.

### 7.2 Mouse selection copies through the same record of what each cell stands for

With the `mouse` feature, `DocumentState::to_surface_mut` returns a
`DocumentSurface` that implements the selection trait of `ratatui-mouse`. A
double click takes the word from the line's text, even when the word is split
over several rows, and a triple click takes every row of the logical line<sup> G12</sup>. The
selection surface's<sup> G18</sup> copied text joins lines with `\n`, whatever line endings a plain text
had, and drops trailing blanks on each line and trailing line breaks, as that trait
asks of every surface. `source_text` keeps a plain text's line endings between lines and
trims nothing.

The mouse crate also offers `LineSurface`, which selects in drawn lines. An app
must not put one over a document's rows, because it would copy the drawing. The
two ends of a mouse selection are stored as drawn row<sup> G7</sup> numbers and columns, so an
app drops its selection when the width, the theme or the document changes.

## 8. The cursor is a place in the text, and the view keeps its place

This section covers what `DocumentState` does while the reader reads: lay out<sup> G11</sup>,
move, scroll and draw.

### 8.1 Layout happens only when the width, the theme or the document changes

```mermaid
%%{init: {'layout': 'elk', 'state': {'nodeSpacing': 100, 'rankSpacing': 100}, 'themeVariables': {'fontSize': '18px'}}}%%
stateDiagram-v2
  state "No layout yet:<br/>motions do nothing" as New
  state "Rows kept for one<br/>width and theme" as Laid
  state "Cursor moved,<br/>scroll position<br/>not yet following" as Due
  state "View without cells:<br/>no rows,<br/>place remembered" as Empty
  [*] --> New
  New --> Laid: lay_out with a size
  Laid --> Due: a motion with a cursor
  Due --> Laid: lay_out, drawing or scroll_by
  Laid --> Laid: new width, theme or document
  Laid --> Empty: lay_out with no width or height
  Empty --> Laid: lay_out with a size
```

> *A motion<sup>G14</sup> changes the cursor at once and leaves the scrolling for the next
> layout<sup>G11</sup>, so several keys read in one frame scroll once.*

A new height, a motion<sup>G14</sup>, a scroll and a redraw reuse the kept rows. `lay_out` also
records the height as the page size, so an app that draws the rows itself, with
no widget, calls `lay_out` before it handles keys. `DocumentState::to_lines`
returns exactly what the widget draws. Asked for a size or theme other than the last layout's<sup>G11</sup>, or
while the scroll position has yet to follow the cursor, it works on a temporary
clone of the state and changes nothing.

### 8.2 The top row is remembered by the text it shows

A row number means another place after a resize. The view therefore remembers its
first row as a logical line<sup> G12</sup> and the byte where that row starts, and finds the row
again in the new rows. A taller view may have to start higher up to keep its last
page full. The view remembers the first row it had before that, and returns to
it when the view shrinks. A view with no cursor over the four
lines `alpha beta gamma delta`, `second`, `third`, `fourth`, scrolled down one
row:

| Step | Size (width x height) | Rows in view |
| --- | --- | --- |
| After scrolling one row | 11 x 2 | `gamma delta`, `second` |
| Narrower | 6 x 2 | `gamma`, `delta` |
| Tall enough for everything | 6 x 20 | All seven rows, from `alpha` |
| Short again | 6 x 2 | `gamma`, `delta` |
| Wide again | 11 x 2 | `gamma delta`, `second` |

Rows that hold no text of their own, such as a table's border, share a start byte
with their neighbors, so for such a row the view also counts how many rows with
the same start byte stand above it. With a cursor, the cursor comes first: if the new layout<sup>G11</sup> leaves it outside
the view, the view scrolls to show it.

### 8.3 Where each cursor movement key puts the cursor

The cursor stands on a character, or just after the last character of a logical
line<sup> G12</sup>, on the line's last drawn row<sup> G7</sup>. Right does not move it past the last
character when that row exactly fills the view's width. Further rules:

- **Up and Down remember a column.** With the cursor on column 10 of
  `a longer first line`, Down goes to the `i` of the next line, `hi`, and Down
  again returns to column 10 of the line after. Moving sideways, or changing the
  width, forgets the column.
- **Only Right goes past a row's last character.** Up, Down and End stop on it.
  Why Up and Down do not stop after it is not recorded; while typing, the M9.b<sup>G13</sup>
  plan lets them.
- **Moving the cursor passes over table borders.** Moving one row never stops on a table border or on
  a row that holds only a wrapped stacked<sup>G20</sup> label. A page motion<sup>G14</sup> counts those rows,
  then lands on a row with text. A motion brings the borders next to its row into
  view when there is room, while a scroll does not pull them back, so a one-row
  scroll cannot get stuck on them.
- **The cursor stops on empty lines.** A blank line of the document or a horizontal rule has no
  text and the cursor still stops on it. Blank rows that belong to a table, such as the
  one between two stacked<sup>G20</sup> rows, are passed over like borders.
- **Word motions<sup>G14</sup> follow the text, not the drawn rows<sup> G7</sup>.** A word starts at a character after
  whitespace or at the start of a logical line<sup> G12</sup>, so a wrapped address is one word.

Without a cursor, the motions<sup>G14</sup> scroll: up, down and the pages by rows, left and
right by cells, and the word and row motions are reported as ignored. The default
keys are the arrows, Page Up, Page Down, Home and End, the last two also with
Ctrl. Without a cursor the Left and Right keys are left to the app. No letter is
bound. An app with its own key map turns its keys into a
`DocumentMotion` and calls `apply`.

## 9. Interface changes

No app changes, because none uses the crate yet. The new interface is the crate's
public items: `Document`, `DocumentState`, `DocumentView`, `DocumentRow`,
`DocumentCell`, `DocumentPosition`, `DocumentSettings`, `LineOverflow`,
`DocumentMotion` and `DocumentOutcome`, plus `MarkdownSettings` and
`markdown_to_lines` with `markdown`, and `DocumentSurface` with `mouse`.

No screenshot is included, because the repository has no program that draws a
document. The blocks below are the crate's own rows as text, without colors or
modifiers. A markdown document with a heading, two tasks, a quote and a table, at
width 24:

```text
Release

• [x] tag the build
• [ ] write notes

│ Ship on main only.

┌──────┬────────┐
│ File │ Status │
├──────┼────────┤
│ a.rs │ done   │
│ b.rs │ open   │
└──────┴────────┘
```

The same table at width 8:

```text
File:
a.rs
Status:
done

File:
b.rs
Status:
open
```

## 10. Decisions

Where a bullet states no condition for reversing it, the design documents record
none.

- **The crate has its own document and view, and later its own editing buffer,
  instead of wrapping a ready-made crate.** Sixteen crates were tried against
  eight questions: the editors either move the cursor differently from how
  ratatui measures characters or lack needed actions, and no viewer that fits
  the Rust version and license rules says which text a cell stands for. This
  would be reversed by one of the near candidates moving by whole characters with
  ratatui's widths, or gaining the missing actions, soft wrap and a replaceable
  clipboard.
- **A copy is read from the document's text through each row's record, not from
  the drawn rows<sup> G7</sup>.** Reading the screen was rejected because the rows have lost
  the spaces at each wrap and the original emoji.
- **The cursor is a line and a byte offset, not a row and a column.** A row and
  column mean another character after a resize, and an editor needs the offset
  anyway.
- **What is shown and where the reader is in it are two types, `Document` and
  `DocumentState`.** One type that also owned a
  file path was rejected: content can be printed without a view, and reading
  files is the app's job.
- **List markers are part of a line's text, and table cells<sup> G21</sup> are joined by tabs.**
  Copying only the markdown's own words would lose list numbers and task state,
  and copying the drawn borders would change with the width.
- **Table cells<sup> G21</sup> hold plain text.** Styles inside cells were rejected because
  cutting a styled cell takes more code for little gain.
- **A table with no room for one cell per column becomes `Header: value` lines.**
  A grid<sup>G8</sup> wider than the view was not taken, because no table row may be wider
  than the width it is laid out<sup> G11</sup> for.
- **In a view, code keeps one row and scrolls sideways, while `Document::to_lines` with
  a width limit wraps it.** One rule for both was rejected, because a view should keep
  code aligned and output with a limit must not exceed it.
- **The default keys bind no letters.** Building in `hjkl` was rejected because
  one app already uses `h` to go back.
- **There is no editing setting yet.** Adding one that does nothing was rejected
  as misleading. The settings types are marked `#[non_exhaustive]`, so editing
  can add fields later without breaking callers.
- **A link's address can be written after its text, as a setting.** A lookup of
  the link under the cursor was rejected: a printed address can be reached by the
  cursor, selected, and read on paper.

## 11. Decisions made for you

These are choices recorded while the toolkit was planned.
`docs/specs/roadmap.md` records them under the same ids, in other words and with any
alternatives that were rejected. Several concern apps and later milestones<sup>G13</sup> rather
than this crate.

### PX1 Size of a change

Keep each change independently testable. Split large crates by module family and move real callers early so interface gaps surface in time. Each app’s changes run in order because they share files.

### PX2 Shared edits

Only disjoint registration rows and derived lockfile updates may overlap. Order shared code, feature keys, glue and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.

### PX5 Rows for screens and streams

A row-based view returns ratatui lines at the requested size. The widget draws those same rows, verified cell by cell. Natural width preserves the app’s text for pipes. The app chooses the stream, ANSI styling, cursor movement and plain output.

### PX6 Native lines for hosted prompts

Huckleberry<sup>G10</sup>’s input queue keeps its frame type generic. From M9.a<sup>G13</sup>, hosted<sup>G9</sup> frames, ordinary output, notices and summaries use owned ratatui lines. Convert older senders at one app boundary until the last sender and consumer move in M12. Then delete the ANSI parser<sup> G1</sup>. This preserves styles and queued input.

### PX11 Document editing

Start M9.a<sup>G13</sup> with a viewer and editor survey. A small private buffer is provisional. Check upstream options against nano and vim modes, width, motions<sup>G14</sup>, paste and undo, then update the M9.b plan to match the choice. Editing stays opt-in, and the caller controls saving.

### PX14 Crate boundaries

The design uses one roadmap and seven crate specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The brain<sup>G2</sup> upgrade can start independently. Platform behavior and the editor choice require evidence in the slices that own them.

### PX16 Source text and display width

Draw an emoji family as its first person because its full form measures two, six or eight cells across terminals. Preserve its original cluster in storage, editing and copying, including soft wraps and split spans. Keep non-emoji joiners and emulator cell positions.

### PX17 Visible behavior during adoption

Keep blank code lines and original wrap spaces. Give quotes a bar, fit wide tables, retain the cursor column and copy wrapped paragraphs as a single line. `file.rs:12:5` means line 12 in an editor accepting a line number. The toolkit’s platform coverage does not widen dif’s<sup>G6</sup>.

### PX19 Complete capabilities only

Keep a new crate at `publish = false` and outside the umbrella<sup>G23</sup> until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features in every crate and package publishable crates with their dependencies. Publication requires separate approval.

### PX20 Verification and integration

Use the source<sup>G19</sup> mapping for selection so layout<sup>G11</sup> changes cannot corrupt text. Preserve original graphemes, tabs and wrap spaces. A width of zero returns no document lines. The host records the page size through layout, and the opener<sup>G15</sup> does not widen an app’s platform scope.

### PX21 Copy document content in dif

Copy table cells<sup> G21</sup> in dif<sup>G6</sup> with tabs between them and newlines between rows. Keep the contents of shortened cells, the code’s own indentation and blank lines. Exclude drawn borders, padding and the indent that the view added. A border alone copies nothing and the cursor skips border rows. This keeps copied data useful at any width. Cover narrow and partial selections, code and cursor motion<sup>G14</sup> in tests.

### PX24 Approval for planning

The revised roadmap and seven crate specifications are approved as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded user choices and closeout retain their separate approval requirements.

## 12. Deliberately not handled

**Left to later parts of this milestone<sup>G13</sup>, later milestones and the apps:**

- **Opening files and links, logs, and finding a path or address under the
  cursor** belong to the next part of this milestone<sup>G13</sup>, `m9a-document-open`.
- **Publishing, the re-export from the umbrella crate<sup> G23</sup> `avandar-tui-kit` and the
  row in the root README** come with that same part. The crate is
  `publish = false` until then.
- **Editing** is `m9b-document-editing`.
- **Use by apps** is a separate change in each app.

**Not part of this crate:** syntax highlighting, images, raw HTML, math,
footnotes, searching inside a document, and writing to the clipboard.

**Known defects, filed as tasks under `docs/product-manager/tasks/` on `main`.**
Only ATK-77 gates anything: it must land in `m9a-document-open` before that part
publishes the crate. ATK-78 to ATK-82 are ordinary tracker tasks with no
publication gate.

| Task | What a reader would see |
| --- | --- |
| ATK-77 | Copying a whole table row whose first cell is empty can drop the leading tab, so values shift one column |
| ATK-78 | A table cell<sup> G21</sup> longer than 65,535 characters breaks the border in output with no width limit, and is cut too early in output with one |
| ATK-79 | A tab inside a table cell<sup> G21</sup> is drawn as one space |
| ATK-80 | Widening a stacked table<sup> G20</sup> whose last cell is empty can leave only the bottom border in view |
| ATK-81 | After new content empties the table row the cursor is on, moving back one word can jump right on screen |
| ATK-82 | Selecting a whole stacked table<sup> G20</sup> leaves out the header row that a grid<sup>G8</sup> copies. Whether to change that is to be decided before `m9a-dif-documents`, the part that brings this crate into dif<sup>G6</sup> |

## 13. Open questions

There are no open questions for the reviewer.

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

The crate neither reads from nor writes to a terminal, and no program in the
repository draws a document, so these steps run its tests and a small program of
your own.

1. In a checkout of the branch, with a Rust toolchain installed, run the crate's
   tests with every feature. Every test target reports `ok`.

   ```sh
   cargo test -p avandar-tui-document --all-features
   ```

2. Check that every crate of the workspace, this one included, compiles with no
   feature, each feature alone and all of them. The script needs `python3` and
   exits 0.

   ```sh
   ./scripts/ci/check-features.sh
   ```

3. From the checkout, make a throwaway project in a temporary directory.

   ```sh
   TOOLKIT="$(git rev-parse --show-toplevel)"
   cd "$(mktemp -d)"
   cargo init --quiet --name document-try
   cargo add --path "$TOOLKIT/crates/avandar-tui-document" --features markdown
   cargo add --path "$TOOLKIT/crates/avandar-tui-widgets"
   cargo add ratatui@0.30 --no-default-features
   ```

4. Replace `src/main.rs` with:

   ```rust
   use avandar_tui_document::{Document, DocumentCell, DocumentSettings, DocumentState, MarkdownSettings};
   use avandar_tui_widgets::style::Theme;
   use ratatui::layout::Size;

   const MARKDOWN: &str = "## Release

   - [x] tag the build
   - [ ] write **notes**

   | File | Status |
   | --- | --- |
   | a.rs | done |
   ";

   fn main() {
       let width = std::env::args().nth(1).and_then(|text| text.parse().ok()).unwrap_or(24);
       let document = Document::from_markdown(MARKDOWN, MarkdownSettings::default());
       let mut state = DocumentState::new(document, DocumentSettings::default());
       state.lay_out(Size::new(width, 40), &Theme::from_background(None, false));
       for row in state.rows() {
           println!("{}", row.line());
       }
       let last = DocumentCell { row: state.rows().len() - 1, column: u32::from(width) };
       let range = state.positions_between(DocumentCell::default(), last);
       println!("--- copied ---\n{}", state.document().source_text(range));
   }
   ```

5. Run it at 24 cells. The table is a grid<sup>G8</sup>. The text under `--- copied ---` has
   no border, and has a tab between `a.rs` and `done`.

   ```sh
   cargo run --quiet -- 24
   ```

6. Run it at 8 cells. The list items wrap and the table becomes `File:` and
   `Status:` lines. The copied text is the same as at 24 cells.

   ```sh
   cargo run --quiet -- 8
   ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** ANSI parser | Code in huckleberry-cli<sup>G10</sup> that reads text carrying terminal color codes and turns it back into styled lines. |
| **G2** brain | A terminal app that keeps tasks, search, a file tree and logs beside other sessions in tabs. It is one of the apps that will use the toolkit. |
| **G3** Cell run | A record that a stretch of neighboring terminal cells<sup> G22</sup> in a drawn row<sup> G7</sup> stands for a stretch of the text, for one piece of it, or for nothing. |
| **G4** Color role (role) | A name for what a piece of text is, such as a heading or code. The theme decides which color and styling that name gets. |
| **G5** Cut table cell (cut cell) | A table cell<sup> G21</sup> too wide for its column, drawn as the start of its text followed by `…`. |
| **G6** dif | A terminal app for reviewing code changes, with a diff server's log and markdown views. It is one of the apps that will use the toolkit. |
| **G7** Drawn row (screen row) | One line of the view as it appears after wrapping. One logical line<sup> G12</sup> can take several. |
| **G8** Grid | The drawing of a table with borders and columns side by side. |
| **G9** Hosted | Shown in a panel inside a running full-screen app, instead of being written straight to the terminal. |
| **G10** huckleberry-cli (Huckleberry) | A menu-driven terminal app with dashboards, forms and pickers. It is one of the apps that will use the toolkit. |
| **G11** Layout (lay out, lays out, laid out) | Working out, for one view width and theme, which drawn rows<sup> G7</sup> the document takes and what each of their cells stands for. |
| **G12** Logical line | One line of the document before wrapping: a line of plain text, or one heading, paragraph, list item, code line, table row, rule or blank row of markdown. A hard line break in markdown starts another. |
| **G13** Milestone (M9.a, M9.b, M12) | A numbered step of the toolkit's roadmap. This change is the first part of M9.a, editing is M9.b, and M12 comes later. |
| **G14** Motion | One cursor or scroll movement, such as down one row or forward one word. A key press is turned into one. |
| **G15** Opener | The part that opens the file or link a reader points at. It is not in this change. |
| **G16** Prefix | What is drawn in front of a line's text: a quote bar<sup> G17</sup>, an indent or a list marker. |
| **G17** Quote bar | The vertical line drawn to the left of quoted text. |
| **G18** Selection surface | What the mouse library selects text in: it answers which text is at a position and what a selection copies. |
| **G19** Source | The text the app gave the document, kept unchanged. |
| **G20** Stacked table (stacked, stack) | The drawing used when a grid<sup>G8</sup> does not fit: each table cell<sup> G21</sup> on its own line after its column's header, as in `File: a.rs`. |
| **G21** Table cell | One value of a table, where a row meets a column. |
| **G22** Terminal cell (screen cell) | One character position of the terminal screen. A wide character takes two. |
| **G23** Umbrella crate (umbrella) | `avandar-tui-kit`, the one library an app can depend on to get the toolkit's crates, each switched on by name. |

</small>
