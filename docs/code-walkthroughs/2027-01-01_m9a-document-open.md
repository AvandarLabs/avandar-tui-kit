# A log view that follows new lines, and opening a file or web address named in text: `avandar-tui-document`

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>54</td><td>Insertions (+)</td><td>4,129</td></tr>
> <tr><td>Added</td><td>35</td><td>Deletions (-)</td><td>120</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+4,009</td></tr>
> </table>

</small>

## 1. Purpose

The document crate of the toolkit could show a text that a person reads, such
as a markdown guide, and copy a selection from the text rather than from the
screen. It could not show text that keeps arriving, such as the log of a
running job: an app had no view that stays at the newest line until the reader
scrolls up. A reader who saw `src/main.rs:12` or a web address in a text had
no way to open it. A table row whose first cell is empty could copy without
that cell's tab, which moves every value one column to the left in a
spreadsheet. The crate also could not be published, and it was missing from
the toolkit's umbrella crate<sup> G22</sup>, which re-exports toolkit crates, each behind
a named cargo feature, though not every crate. No app uses the crate yet.

This change:

- Adds a log view that follows<sup>G5</sup> new lines and stays put once the reader scrolls
  up (§4).
- Copies selections from a log while old lines are dropped, and keeps an empty
  first cell when a whole table record<sup> G18</sup> is copied (§5).
- Reads the end of a log file in whole lines (§6).
- Says which file and line, or which web address, a piece of text names (§7).
- Opens that file or address with the system's program, in the file manager,
  in a new tmux window or with the app's own command (§8).
- Makes the crate publishable, gives it a README and adds it to the umbrella
  crate<sup> G22</sup> (§9).

## 2. Background technical context

```text
crates/
├── avandar-tui-document/src/    (changed)
│   ├── document/                (changed)
│   ├── markdown/                (changed)
│   ├── row_window.rs            (changed)
│   ├── surface.rs               (changed)
│   ├── log/                     (new)
│   ├── target/                  (new)
│   └── open/                    (new)
├── avandar-tui-widgets/
├── ratatui-mouse/
└── avandar-tui-kit/             (changed)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-document` | The toolkit's library for reading text in a terminal app: plain text, lines the app styled and markdown, in a view that scrolls. This change adds logs and opening files and web addresses to it. |
| `document/` | `Document` holds the text, and `DocumentState` holds the cursor<sup>G2</sup>, scroll position and last layout<sup>G10</sup>, which `DocumentView` draws. Its `lay_out_line` function wraps one line of text into screen rows. |
| `markdown/` | Turns markdown into a `Document`'s styled lines, including tables, when the `markdown` cargo feature is on. |
| `row_window.rs` | `RowWindow` keeps the screen rows of the last layout<sup>G10</sup> and which of them are in view. Documents used it before this change, and logs now use it too. |
| `surface.rs` | With the `mouse` cargo feature, lets `ratatui-mouse` select text in a view and copy the underlying text rather than the screen cells. |
| `log/` | The log view, and the reader for the end of a log file. |
| `target/` | Reads a file path or a web address from a piece of text. |
| `open/` | Starts a program for such a path or address. |
| `avandar-tui-widgets` | The toolkit crate that supplies the color `Theme`, and the measuring and wrapping of text, that the document crate draws with. |
| `ratatui-mouse` | The toolkit crate for mouse reporting and text selection. It selects in anything that implements its `SelectableSurface` trait. |
| `avandar-tui-kit` | The umbrella crate<sup> G22</sup>. It re-exports toolkit crates, though not every one, each behind a named cargo feature. |

</small>

## 3. Shape of the solution

The change adds three parts to the crate, and they meet only through plain
values. The **log** draws lines that keep coming. The **target<sup>G20</sup> parser** turns a
piece of text into a file path or a web address. The **openers<sup>G11</sup>** take such a
target and start a program for it. The app connects them: it decides when to
read a file, which key opens something, and which opener to use.

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 340}}}%%
flowchart TD
  FILE["A log file the app chose,<br/>or lines the app pushes"]
  LOG["LogState:<br/>keeps the newest lines and lays them out"]
  SCREEN["Screen rows and copied text"]
  TEXT["A token of text: from the document's cursor,<br/>or one the app found"]
  TARGET["Target:<br/>a web address, or a path<br/>with an optional line"]
  OPEN["An Opener:<br/>system program, file manager,<br/>tmux window or the app's command"]
  FILE -->|"LogTail::read, then replace_lines,<br/>or push_line"| LOG
  LOG -->|"LogView, to_lines, a selection"| SCREEN
  TEXT -->|"Target::from_token"| TARGET
  TARGET -->|"the app calls open"| OPEN
```

> *The log and the opening of files share no data: nothing in a log is opened
> unless the app passes one of its tokens<sup>G21</sup> to the parser.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **token<sup>G21</sup>** | A run of text without whitespace in it, without the punctuation around it. |
> | **`LogTail::read`** | Reads the end of a log file. |
> | **`replace_lines`, `push_line`** | Replace all the log's lines, or add one line. |
> | **`LogView`, `to_lines`** | The widget that draws the log, and the method that returns its rows in view as text. |
> | **`Target::from_token`** | Reads a token<sup>G21</sup> as a web address or a file path. |
> | **`open`** | The method of an opener<sup>G11</sup> that starts the program. |

The log is built from the parts the document view<sup> G4</sup> already has. A document and
a log lay out<sup> G10</sup> each line with the same function, keep the resulting rows in the
same type, `RowWindow`, and let the mouse select and copy their text through
the same type, `DocumentSurface`. The target<sup>G20</sup> parser and the openers<sup>G11</sup> are new
and depend on neither view.

The crate still creates no thread of its own, watches no file, owns no event
loop, writes nothing to the terminal and touches no clipboard. It reads a file
or starts a program only when the app calls the function that does it. On Linux
and Windows, the `open` crate that `SystemOpener` calls does start a thread, to
collect the program it launched once that program ends.

## 4. A log shows the newest lines until the reader scrolls away

This section covers the log view, the first of the three new parts. An app
creates a `LogState`, pushes lines into it or replaces them all, and draws it.
The state keeps at most 10,000 lines by default, and the oldest go first.

### 4.1 Whether the log follows new lines is stored, and only scrolling or clearing the log changes it

A reader watching a job wants new lines to appear. A reader who has scrolled up
to read an error wants the screen to hold still. In a pane<sup>G12</sup> of three lines the
two states look like this:

```text
Following: line 5 is the newest      One line up: paused
+----------------------+             +----------------------+
| line 3               |             | line 2               |
| line 4               |             | line 3               |
| line 5               |             | line 4               |
+----------------------+             +----------------------+
                                     A sixth line arrives and
                                     the pane does not change.

The box is drawn here to mark the pane. The log view draws no border.
```

No screenshot is possible: the change is a library with no program to run, and a
capture would need a terminal window, so the screens in this document are drawn
from the text the crate returns.

`LogState` stores this as the boolean `is_following`. It is not derived from the
scroll position, so one Up from the end moves one row at once.

```mermaid
stateDiagram-v2
  state "Following: the last row stays in view" as Following
  state "Paused: the row in view stays in view" as Paused
  state "Start asked for while nothing is laid out" as Pending
  [*] --> Following
  Following --> Paused: a scroll leaves the last row out of view
  Paused --> Following: a scroll reaches the last row, End, or clear
  Following --> Pending: Home while nothing<br/>is laid out
  Paused --> Pending: Home while nothing<br/>is laid out
  Pending --> Paused: next layout, the log<br/>does not fit
  Pending --> Following: next layout and the log<br/>fits, End, or clear
```

> *No arrow is labelled "new lines" or "new size": neither changes the state.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **`clear`** | The app's call that removes every line of the log. |

The diagram has two consequences.

- A paused<sup>G13</sup> log stays paused when the pane<sup>G12</sup> grows
  enough to show the last line. With five lines, scrolled up one row in a pane
  of three rows, a resize to ten rows shows all five, and lines 6 to 12 then
  arrive below without the view following<sup>G5</sup> them to line 12. It
  resumes when the reader scrolls down to line 12 or presses End.
- Home pressed while nothing is laid out<sup> G10</sup>, as before the first draw or while the
  pane<sup>G12</sup> has no cells, cannot know whether the log fits. The log
  records the request and settles it at the next layout that has
  cells.

`LogState::handle_key` takes Up, Down, Page Up, Page Down, Home and End with no
modifier. Every other key, including Ctrl+Home, is returned to the app as
`LogOutcome::Ignored`.

### 4.2 Drawing a log wraps only the new lines and removes the screen rows of dropped ones

Lines arrive between draws, possibly many, and wrapping 10,000 lines on every
frame would repeat work that has not changed. The log therefore does not wrap
a line when it is pushed. `push_line` only stores the line and counts how many
old lines the limit dropped. `lay_out`, which drawing calls, then wraps the
lines that have no screen rows yet and removes the rows of dropped lines.

**File: `crates/avandar-tui-document/src/log/mod.rs`**

```rust {5,6}
impl LogState {
    ...
    pub fn lay_out(&mut self, size: Size, theme: &Theme) {
        ...
        let is_full_layout = key.is_none() || self.layout_key != key;
        let first_line = if is_full_layout { 0 } else { self.num_laid_out };
        if self.num_laid_out < self.lines.len() {
            self.hold_shown_row();
        }
        let rows = self.wrap_lines_from(first_line, width, theme);
        ...
    }
}
```

The highlighted lines choose where wrapping starts: at the first line that has
no rows yet, unless the width or the theme differ from the last layout<sup>G10</sup>.

#### Step 1. `forget_dropped_lines`

Removes the screen rows of the dropped lines, renumbers the remaining rows'
lines from 0, and moves the scroll position up by the number of rows removed.
Without it, a paused<sup>G13</sup> view would slide toward newer text each time the limit
dropped a line. It runs first because the next steps count lines from the
oldest one kept.

#### Step 2. `hold_shown_row`

For a paused<sup>G13</sup> log that has new lines to add, this notes the row now at the top
as the row to return to. `RowWindow` keeps such a wanted row: when a pane<sup>G12</sup>
grows, it shows an earlier row to keep the last page full, but still wants the
later one. Without this step, new lines would make room below, and the view
would move forward to the wanted row while the reader is reading.

#### Step 3. `wrap_lines_from`, then `set_rows` or `push_rows`

Wraps the lines with the same `lay_out_line` function that documents use. A
full layout<sup> G6</sup> replaces all rows and restarts the row numbering that mouse
selections use (§5.1). An incremental one appends rows. A layout<sup>G10</sup> for a pane<sup>G12</sup> of
zero width or height counts as full and stores no width or theme, so the next
one wraps every line again.

#### Step 4. `resize`, then follow

Takes the new pane<sup>G12</sup> size. A following<sup>G5</sup> log then scrolls
to its last page. A paused<sup>G13</sup> one shows the row it wants to return
to, or an earlier one if the last page would not be full: with new lines that is
the row step 2 noted, and without them it is the row the reader last scrolled
to. This comes last because the last page is known only when all rows exist.

### 4.3 A paused log keeps the same text in view while old lines are dropped, until the limit drops that text

The trace below shows what is in view as old lines are dropped. It uses a limit of
6 lines and a pane<sup>G12</sup> of 3 rows.

| Action | Lines kept | In view | Following |
| --- | --- | --- | --- |
| Push lines 1 to 5, lay out<sup> G10</sup> | 1 to 5 | 3, 4, 5 | yes |
| Scroll up one row | 1 to 5 | 2, 3, 4 | no |
| Push line 6, lay out<sup> G10</sup> | 1 to 6 | 2, 3, 4 | no |
| Push 7 and 8, lay out<sup> G10</sup> | 3 to 8 | 3, 4, 5 | no |
| Push 9 and 10, lay out<sup> G10</sup> | 5 to 10 | 5, 6, 7 | no |
| Scroll down five rows (three are left) | 5 to 10 | 8, 9, 10 | yes |

Pushing lines 7 and 8 drops lines 1 and 2. Line 2 was at the top, so the
oldest line left takes its place. Pushing lines 9 and 10 drops lines 3 and 4,
including the top line, so the view starts at line 5.

### 4.4 Reading rows without drawing can duplicate the whole log in memory, and replaced lines keep the reader's line number

`to_lines` returns the rows in view as text, without drawing them. It takes
the state by shared reference, so it cannot store a new layout<sup>G10</sup>. When the
stored layout is current, it returns that layout's rows. When lines arrived or
the size changed since the last `lay_out`, it copies the whole state and lays
the copy out, on every call. An app that reads lines without a widget
therefore calls `lay_out` first. The line buffer removes dropped lines in
batches rather than one at a time, so it holds at most about twice the limit.

`replace_lines`, for a file that was read again, trims to the limit as the lines
are received, so a long input is never held whole. A paused<sup>G13</sup> view keeps its line
**number**, not its text: when the start of the new content differs from the
start of the old, the text under the reader moves.

### 4.5 Documents and logs share the rows and the row painting

`RowWindow`, which holds the rows and the scroll position, gained three
operations that only a log uses: `push_rows` appends rows, `drop_lines` removes
the rows of the first lines, and `scroll_to_start` goes to the first row even
before there are rows. The code that cuts a row to the pane's<sup>G12</sup>
width and draws it moved unchanged from `row_window.rs` to `row_paint.rs`, and
both `DocumentView` and `LogView` call it. A test draws a log at every size from
0 by 0 to 40 by 12 and compares the widget's cells with `to_lines`.

## 5. A selection in a log stays on its text, and copying a whole table record keeps its columns

This section covers what a selection returns, for the new log and for one case
in documents that the earlier copy rules got wrong.

### 5.1 A mouse selection in a log stays on its text while old lines are dropped

A mouse selection is two points, each a row number and a column, that the app
keeps while the screen changes. In a log, dropping an old line moves every later
row up. The log's selection surface<sup> G14</sup>, made by `LogState::to_surface_mut`, therefore
does not number rows from the oldest line kept. It adds `num_rows_gone`, the
count of rows removed since the last full layout<sup> G6</sup>, so a row keeps its number
until the next full layout.

With the limit of 6 from §4.3, a reader selects `line 3`. Two more pushes drop
lines 1 and 2, and the same two points still copy `line 3`.

| State of the selected rows | What the copy returns |
| --- | --- |
| All kept | The selected text |
| Some dropped | The part that is left |
| All dropped | Nothing |
| Dropped by a push since the last layout<sup>G10</sup> | Those lines add nothing |

A full layout<sup> G6</sup> restarts the numbering. The app has to clear its selection after
`replace_lines`, `clear`, a change of width or theme, or a layout<sup>G10</sup> of zero
width or height. The crate does not tell the app that this happened: the
rustdoc of `to_surface_mut` states the rule.

An app that makes selections without a mouse passes two cells of the last
layout<sup>G10</sup> to `LogState::positions_between`, and the positions it returns to
`source_text`. The cells are not terminal coordinates: their rows count from the
first row of that layout. Both methods count lines from the oldest one kept.

### 5.2 Copying a whole table record keeps the tab of an empty first cell

A copied table row is its cells with a tab between them. When the first cell is
empty, the row's text starts with the tab, and no character on screen stands for
it. Below, one table with such a row is drawn as a grid<sup>G7</sup> and, in a pane<sup>G12</sup> too narrow for
a grid, as `Header: value` lines (the stacked form<sup> G17</sup>):

```text
24 cells wide: grid                 8 cells wide: stacked
┌──────┬─────┐                      File:
│ File │ Why │                      Why: one
├──────┼─────┤
│      │ one │                      File:
│ b.rs │ two │                      b.rs
└──────┴─────┘                      Why: two

The source rows are "| | one |" and "| b.rs | two |".
Copying the whole first record gives a tab and then "one", in both forms.
```

The first character drawn for that record is the `o` of `one`, which comes
after the tab, so a selection that starts there would leave the tab out.
`DocumentState::positions_between` therefore moves the start back to the
beginning of the record's source text<sup> G16</sup>, ahead of the tab, when the selected
cells cover the whole record.

**File: `crates/avandar-tui-document/src/document/state.rs`**

```rust {10,11}
impl DocumentState {
    ...
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        let positions = self.window.positions_between(first, last);
        #[cfg(feature = "markdown")]
        if positions.start.offset > 0
            && self.covers_record(first.min(last), first.max(last), positions.start.line)
        {
            ...
            return start..positions.end;
        }
        positions
    }
}
```

`covers_record` is true only for a table record<sup> G18</sup>, or a table's
header row, whose text starts with a tab, and only when the selection reaches
from the record's left edge on its first screen row of cells (in a
grid<sup>G7</sup>, its left border) to the last cell of its last such row.
Border rows and the blank row between stacked<sup>G17</sup> records do not
count, which is why a row now carries an `is_frame` mark. A partial drag copies
what it covers, as before. A record inside a quote or a list is measured from
its own left edge, not from the vertical line drawn beside quoted text.

### 5.3 A stacked table with records copies its header only when the selection also covers earlier text

A grid<sup>G7</sup> has a header row. A stacked table<sup> G17</sup> repeats the
header as a label on every record and has no header row of its own, unless the
table has no records: then the header is all it draws, and copying it returns
the header. The rule is that the same range of the source text<sup> G16</sup>
copies the same text at any width. A stacked table with records draws no header
row, so a selection of everything it shows starts at the first record in the
source, while the same gesture on a grid starts at the header:

| Selection | Grid | Stacked |
| --- | --- | --- |
| The whole table | Header, then records | Records only |
| Text before the table through its last cell | That text, header, records | The same |
| The labels alone | Not applicable | Nothing |
| A triple click on a record | That record | That record |

No code changed for the header. The change adds tests that hold this behavior
(task ATK-82), alongside the fix in §5.2 (task ATK-77). The alternatives are
in [Decisions](#11-decisions).

## 6. An app can read the end of a log file in whole lines

This section covers the file reader that feeds the log of §4. It is independent
of the view: `LogTail::read` returns a `LogTail` that holds the text as one
string, and the app passes its lines to `replace_lines`. The app chooses when to
read again.

`read` first checks that the path is a regular file, and only then opens it,
because opening a pipe blocks until another program opens it for writing. It
then reads once, from near the end of the file: the last `max_bytes` bytes
(262,144 by default) and the one byte before them. The point where those last
bytes begin is called the cut below, so the read starts one byte before the cut.
`LogTail::from_bytes` trims what was read to whole lines, and is public so that
it works on bytes from any source.

**File: `crates/avandar-tui-document/src/log/tail.rs`**

```rust {6,8,9}
impl LogTail {
    ...
    pub fn from_bytes(bytes: &[u8], has_earlier_content: bool, settings: &TailSettings) -> Self {
        ...
        let is_cut = has_earlier_content || start > 0;
        let is_line_start = start > 0 && bytes[start - 1] == b'\n';
        let mut end_bytes = &bytes[start..];
        if is_cut && !is_line_start {
            end_bytes = drop_partial_line(end_bytes);
        }
        let last_lines = keep_last_lines(end_bytes, settings.max_lines);
        let text = String::from_utf8_lossy(last_lines);
        ...
    }
}
```

The one extra byte answers whether the cut fell exactly between two lines. For
the 17 bytes of `alpha`, `beta` and `gamma`, each followed by a line feed:

| `max_bytes` | Byte before the cut | Kept text |
| --- | --- | --- |
| 11 | A line feed | `beta` and `gamma` |
| 10 | The `b` of `beta` | `gamma` |

A line longer than the whole limit is kept in part rather than dropped, since
dropping it would leave nothing. Only the remaining bytes of a character that
the cut split are removed: with a limit of 6 bytes, `xxé tail` gives a space and `tail`.
The result then keeps at most `max_lines` lines (2,000 by default), and reports
with two flags whether earlier content was left out (`is_truncated`) and whether
bytes that are not UTF-8 were replaced (`is_lossy`).

## 7. A word in the text is read as a web address, or as a file path with an optional line number

This section covers the second new part, which turns text on screen into
something that can be opened. It is pure parsing: it never looks at the disk.

An app gets a token<sup>G21</sup> from the document's cursor<sup>G2</sup> with
`DocumentState::token_under_cursor`, from a line and a column with `token_at`, or
by its own means. Punctuation around the token is trimmed, and
`Target::from_token` reads the rest in this order:

**File: `crates/avandar-tui-document/src/target/mod.rs`**

```rust {5,8}
impl Target {
    ...
    pub fn from_token(token: &str, path_style: PathStyle) -> Option<Self> {
        let token = trim_token(token);
        if let Some(url) = find_urls(token).first() {
            return Some(Self::Url((*url).to_owned()));
        }
        if token.contains("://") {
            return None;
        }
        let (path, line) = split_line_reference(token, path_style);
        // The caller may pass a phrase, which is no one path.
        if path.contains(char::is_whitespace) {
            return None;
        }
        ...
    }
}
```

The highlighted order matters. An `http` or `https` address is taken first, and
any other text with `://` is then refused, so that such an address in a text
cannot start the handler registered for another scheme. An address without
`://`, such as `mailto:a@b.com`, is not refused here: it is read as a file path,
and §8.2 shows what keeps the system from reading it as an address. What is left
is a path if it holds a `.` or a `/`, or a `\` in the Windows style.

| Token | Names |
| --- | --- |
| `https://example.com/a.` | The address, without the final period |
| `ssh://host/a.rs`, `git+https://example.com/a` | Nothing |
| `src/main.rs:12:5` | `src/main.rs`, line 12. The column is dropped. |
| `(see.rs:L3-L9),` | `see.rs`, line 3, the first of the range |
| `a/b:0` | `a/b`, line 1 |
| `README.md:` | `README.md`, no line |
| `Makefile`, `word` | Nothing: no `.` and no `/` |
| `v1.2`, `e.g.` | The paths `v1.2` and `e.g`, although they name no file |
| `mailto:a@b.com` | A path of that name |
| `src/a.rs:12:let` (a search tool's `path:line:text` output) | The path `src/a.rs:12:let`, no line (task ATK-88) |
| `src/a.ts(12,5):` (a compiler's `path(line,column):` form) | The path `src/a.ts(12,5`, no line. The final `):` is trimmed as punctuation. |
| `~/notes.md:3` | The path `~/notes.md`, line 3. `~` is not expanded (task ATK-87). |

A relative path stays relative until the app calls `resolved_against` with its
own directory. No opener<sup>G11</sup> guesses a directory. A path with a space is not
recognized, because a token<sup>G21</sup> ends at whitespace.

Refusing other schemes does not make every path safe to open. A path can name
a program, such as a macOS `.app` or a Windows `.exe`, and the system's
program for it runs it. Which targets<sup>G20</sup> to pass to which opener<sup>G11</sup> is the app's
choice.

The cursor's<sup>G2</sup> token<sup>G21</sup> is read from the text of the line, not from the drawn cells,
so a long address wrapped over two rows is whole, and so is one in a table cell
that the view shortened. When a resize hides the part of a table that the cursor
was on, the token is the one at the character now drawn under the cursor.

## 8. Opening a file or address starts another program and leaves the app's terminal alone

This section covers the third new part. `Opener` is a trait with one method,
`open`. The crate ships four implementations, and an app can write its own, for
example to open a new tab in its terminal.

| Opener | What it runs | A web address | A line number |
| --- | --- | --- | --- |
| `SystemOpener` | The program the system uses for the file or address, through the `open` crate | Yes | Ignored |
| `RevealOpener` | `open -R` on macOS. The file's directory on Linux. Nothing on Windows. | Unsupported | Ignored |
| `TmuxWindowOpener` | The app's terminal editor in a new tmux window | Unsupported | Passed as `+12` |
| `CommandOpener` | The command the app builds from the target<sup>G20</sup> | The app decides | The app decides |

### 8.1 The program to run and its arguments are built as data, so tests check them without starting anything

This subsection shows the two routes from a target<sup>G20</sup> to a started program.

```mermaid
flowchart TD
  T["Target"]
  V["CommandLine:<br/>a program and separate arguments"]
  R["CommandLine::run:<br/>no input or output, waits for the exit status"]
  C["The open crate chooses the launcher"]
  T -->|"TmuxWindowOpener, CommandOpener,<br/>RevealOpener on macOS"| V
  V --> R
  T -->|"SystemOpener, and RevealOpener<br/>when it opens a directory"| C
```

> *Only `run` and the `open` crate start a process. Everything above them is a
> value, so a test on one system checks the commands this crate builds for all
> three.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **`Target`** | A web address, or a file path with an optional line number. |
> | **`TmuxWindowOpener`** | Opens a file in the app's terminal editor in a new tmux window. |
> | **`CommandOpener`** | Runs the command the app builds. |
> | **`RevealOpener`** | Shows a file in the file manager. |
> | **`SystemOpener`** | Opens with the program the system uses for the file or address. |

`EditorCommand` holds an editor and its fixed arguments, and can be built from
the values of `VISUAL` and `EDITOR`. `Platform::current` is the only place in
the crate that asks which system it was built for. `RevealAction::from_path`,
whose result differs by system, takes the platform as an argument.

A call to `open` blocks. `CommandLine::run` waits for the program it started,
which for tmux is the `tmux` command and not the editor. `SystemOpener` waits
for the launcher<sup>G9</sup> on macOS and, elsewhere, up to a quarter of a second per
launcher for a failure.

### 8.2 Except for an app's own command, every opener passes a path from a text as one value, never as an option

A path comes from text on screen, which the app may not have written. None of
the commands the crate builds puts it into a shell command.

| Risk | What the code does |
| --- | --- |
| The system reads `mailto:a@b.com` as an address | `SystemOpener`, and `open -R`, get a relative path with `./` in front |
| An editor reads `-c` as an option or `+12` as a command | `EditorCommand` puts `./` in front of a path starting with `-` or `+` |
| tmux reads a final `;` as the end of its command | A path read from a text has its final `;` escaped |

Two limits are stated in the rustdoc rather than handled. `CommandOpener`
passes the path as it is, so the app's command needs `--` or its own guard.
Some editors read certain absolute paths as files on another machine, such as
`/ssh:host:/file` in emacs, so an app that shows text it did not write should
check that the file exists first. `is_text_file` is the companion check for
choosing an editor: it reads at most 8 KiB, and a missing or unreadable file
counts as text. The bytes it reads count as text when they start with a UTF-8
or UTF-16 byte order mark, or hold no zero byte.

### 8.3 Showing a file in the file manager selects it on macOS, opens its directory on Linux and is unsupported on Windows

Linux has no common command that selects a file, so `RevealOpener` opens the
parent directory with the system handler. It first checks that the parent is a
directory. The token<sup>G21</sup> `page.html/x` has the parent `page.html`, and the system
handler would open that file rather than a folder.

On Windows, `RevealAction::from_path` builds `explorer.exe /select,` followed
by the path, but `RevealOpener` does not run it and returns
`DocumentError::Unsupported`. A test on the hosted Windows runner asked the
shell which file the new window had selected, with the arguments given two
ways, and failed both times. The
[roadmap](docs/specs/roadmap.md#pending-proofs) lists selecting a file on
Windows as still unproven and links the failed run.

### 8.4 An error names a program, and neither errors nor debug output show the path or address being opened

`DocumentError` covers reading a log and opening a target<sup>G20</sup>. `ReadLog` and
`NotAFile` name the log path the app asked for. `Open` and `CommandFailed` name
the program only, and `Unsupported` names what cannot be done. The `open` crate
writes its whole command, target included, into its error text, so
`SystemOpener` keeps the error's kind and system code and discards the text.

The `Debug` output of the log, the tail<sup>G19</sup>, the targets<sup>G20</sup>
and the command values shows counts, lengths and line numbers, and for a command
the program's name. Tests fill each with a marker string and fail if the marker
appears.

## 9. The crate is publishable and the umbrella crate includes it

This section covers the packaging that the three parts above make possible,
because the crate was kept unpublishable until its read-only features (viewing,
following<sup>G5</sup>, copying and opening) were complete.

- The crate's manifest no longer has `publish = false`. It gains a README, whose
  examples are compiled as tests, and the dependency `open`, at 5.4.5 or newer.
  From that release a launcher<sup>G9</sup> is briefly watched for a failure on Linux and
  Windows, as `SystemOpener` documents. A launcher gets the file or address as
  one value: an argument, or for Windows PowerShell an environment variable.
- The umbrella crate<sup> G22</sup>, `avandar-tui-kit`, gains the feature `document`, which
  also turns on `widgets` because drawing takes its color theme, and the feature
  `markdown`, which turns on `document` and the markdown parser.
- The continuous-integration packaging check, `cargo publish --workspace
  --dry-run`, now includes the crate. Nothing has been published.

The umbrella crate's<sup> G22</sup> `mouse` feature does not yet turn on the document crate's `mouse`
feature. An app that wants `DocumentSurface` depends on the document crate
directly and enables `mouse` there.

## 10. Interface changes

This section lists what an app developer or a reader of an app can now see. The
screens are drawn in §4.1 and §5.2.

| New or changed | What is visible |
| --- | --- |
| `LogState`, `LogView`, `LogSettings`, `LogOutcome` | A pane<sup>G12</sup> that follows<sup>G5</sup> new lines and holds still once scrolled up |
| `LogState::to_surface_mut` (feature `mouse`) | Selecting and copying in a log |
| `LogTail`, `TailSettings` | The end of a file as whole lines |
| `DocumentState::token_under_cursor`, `target_under_cursor` | What the cursor<sup>G2</sup> stands on |
| `Target`, `PathTarget`, `PathStyle`, `token_at`, `find_urls` | Reading paths and addresses from any text |
| `Opener`, `SystemOpener`, `RevealOpener`, `TmuxWindowOpener`, `CommandOpener` | Opening a target<sup>G20</sup> |
| `CommandLine`, `EditorCommand`, `RevealAction`, `Platform` | What an opener<sup>G11</sup> would run |
| `is_probably_text`, `is_text_file` | Whether an editor should open a file |
| `DocumentError` | Why reading or opening failed |
| Whole-record copy | An empty first cell keeps its tab |
| Umbrella<sup>G22</sup> features `document`, `markdown` | `avandar_tui_kit::document` |

## 11. Decisions

This section lists the choices behind §4 to §9 and what would reverse them.
Some of the alternatives and reversal conditions are possible ones, not recorded
decisions. The project's specs, its decision log and the plan for this change
record no source for these alternatives: resuming after a resize, a separate
line widget for the log, finding the same text again after lines are replaced,
openers<sup>G11</sup> that spawn programs directly, the crate's own command lines for the
system handler, and adding the tab to every selection. Of the reversal
conditions, they record only the one for revealing on Windows. The nearest to a
second is open question 4 of the
[document spec](docs/specs/avandar-tui-document.md), under which a long log
would lay out<sup> G10</sup> only the lines in view once 10,000 lines are measured to be slow.

- **Whether a log follows<sup>G5</sup> new lines is a stored flag, not a scroll offset past the end.** The
  rejected form, an offset past the end, makes the first Up do nothing. It
  would be worth revisiting if following had to be derived from state the app
  already saves.
- **Only a scroll or `clear` changes whether a log follows<sup>G5</sup>; a resize does
  not.** The alternative is to resume when a larger pane<sup>G12</sup> shows the last line.
  The project's docs state the rule without a reason. A report that readers
  expect the log to resume after a resize would reverse it.
- **A log wraps, scrolls and copies with the same code as a document view<sup> G4</sup>.** A
  separate line widget was the alternative. The specs, decision log and plan
  record no reason for sharing the code. Its effect is that the log gets the
  same wrapping, glyph handling and way of finding the text behind a screen
  cell. A measurement showing that 10,000 rows are too slow or too large would
  reopen it.
- **A paused<sup>G13</sup> log view keeps its line number when the lines are replaced.** Finding
  the same text again is the alternative. The reason is not recorded.
- **The log file is read once per call, with no watcher or timer in the
  crate.** A watcher would give the crate a thread and a schedule that the
  app's event loop should own. An app that cannot schedule reads itself would
  reverse it.
- **Reading the end of a log file replaces bytes that are not UTF-8 and says so,
  rather than refusing the file.** One bad byte would otherwise hide a whole log. A caller that
  must refuse can check `is_lossy`.
- **Only `http` and `https` text is read as a web address.** Accepting any scheme would let
  an address in a text start any registered handler. A scheme an app needs
  would be added by name.
- **The parser that reads paths and web addresses is a scan over sets of characters,
  without regular expressions.** A `regex` dependency was the alternative for addresses.
  Address rules too intricate for a scan would reverse it.
- **A command that opens a file is built as data, and only `run` starts it.** Openers<sup>G11</sup> that spawn
  directly were the alternative, and they could not be tested without
  launching programs. A way of opening that is not a program with arguments
  would need its own `Opener`.
- **tmux receives the editor and each argument separately, not one quoted
  shell line.** With separate arguments there is nothing to quote, and the
  crate needs no quoting code. A supported tmux release that only accepts one
  line would reverse it.
- **The system handler comes from the `open` crate rather than from command
  lines of the crate's own.** The `open` crate chooses the launcher<sup>G9</sup> on each
  system. A target<sup>G20</sup> it hands to a launcher unsafely, or an error it cannot
  report, would reverse it.
- **Revealing on Windows returns `Unsupported` instead of running an unproven
  command.** Running it anyway was the alternative. The project's roadmap
  allows no claim that something works until a test has shown it, and
  Explorer's exit status says nothing. A hosted Windows test that sees the
  file selected reverses it.
- **A whole table record<sup> G18</sup> keeps its leading tab only when the selection covers the
  whole record.** The alternative is to add the tab to every selection that
  starts at the first value, which would change partial copies. The specs,
  decision log and plan record no reason for keeping the tab to whole records
  only. An app that needs partial drags to keep columns would reopen it.
- **A stacked table<sup> G17</sup> adds no header row and does not treat a triple click
  differently from a drag.** Repeating the header, or telling the selection
  code that the reader triple-clicked, were the alternatives; identical end
  points would then copy different text. An adopting app whose readers need
  the header from a narrow view would reopen it.

## 12. Deliberately not handled

This section lists the boundaries, so a reviewer does not have to rediscover
them. The numbers that start `ATK-` are tracked tasks, one file each under
`docs/product-manager/tasks/`.

- No file is revealed on Windows (§8.3), and a Linux file manager opens the
  directory without selecting the file.
- A path with a space is not recognized in a text.
- A path that starts with `~/` is not expanded, so `resolved_against` joins it
  to the app's directory and the result does not name the reader's file. This
  is due before the later slice<sup>G15</sup> `m9a-dif-documents` (ATK-87).
- A search result such as `src/a.rs:12:let`, with text straight after the line
  number, is read as one path with no line, so it does not name the file
  searched. This is due before the later slice<sup>G15</sup> `m9a-dif-documents` (ATK-88).
- Nothing watches a file, and no code in the crate reads one on a timer.
- Making the umbrella crate's<sup> G22</sup> `mouse` feature turn on the document crate's is
  planned for the later piece of work `m10-widget-lab` in the
  [roadmap](docs/specs/roadmap.md).
- Adoption by apps, document editing and publishing a release are later work.
- A layout<sup>G10</sup> with no cells, as when an app collapses the pane<sup>G12</sup>, discards the
  log's layout: a paused<sup>G13</sup> view can move, and selection points kept across it
  name other rows (ATK-83).
- `token_at` measures some emoji sequences differently from the drawn line
  (ATK-84).
- A stray continuation byte exactly at a tail's<sup>G19</sup> cut is removed without setting
  `is_lossy` (ATK-85).
- In the document view<sup> G4</sup>: a table cell wider than 65,535 columns is cut too
  early (ATK-78), a tab inside a markdown table cell is drawn as one space
  (ATK-79), widening the pane<sup>G12</sup> while it shows the end of a stacked table<sup> G17</sup> can
  leave only a border in view (ATK-80), and after new content empties the
  table row under the cursor<sup>G2</sup>, moving back one word can move the cursor right
  on screen (ATK-81).

## 13. Decisions made for you

These are the planning decisions recorded for this work, and most apply to the
whole roadmap rather than to this change alone. The `PX` numbers are their
identifiers in the [roadmap](docs/specs/roadmap.md).

### PX1 Size of a change

Keep each change independently testable. Split large crates by module family and move real callers early so interface gaps surface in time. Each app’s changes run in order because they share files.

### PX2 Shared edits

Only disjoint registration rows and derived lockfile updates may overlap. Order shared code, feature keys, glue and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.

### PX5 Rows for screens and streams

A row-based view returns ratatui lines at the requested size. The widget draws those same rows, verified cell by cell. Natural width preserves the app’s text for pipes. The app chooses the stream, ANSI styling, cursor<sup>G2</sup> movement and plain output.

### PX6 Native lines for hosted prompts

Huckleberry’s<sup>G8</sup> input queue keeps its frame type generic. From M9.a, hosted frames, ordinary output, notices and summaries use owned ratatui lines. Convert older senders at one app boundary until the last sender and consumer move in M12. Then delete the ANSI parser. This preserves styles and queued input.

### PX11 Document editing

Start M9.a with a viewer and editor survey. A small private buffer is provisional. Check upstream options against nano and vim modes, width, motions, paste and undo, then update the M9.b plan to match the choice. Editing stays opt-in, and the caller controls saving.

### PX14 Crate boundaries

The design uses one roadmap and seven crate specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The brain<sup>G1</sup> upgrade can start independently. Platform behavior and the editor choice require evidence in the slices<sup>G15</sup> that own them.

### PX16 Source text and display width

Draw an emoji family as its first person because its full form measures two, six or eight cells across terminals. Preserve its original cluster in storage, editing and copying, including soft wraps and split spans. Keep non-emoji joiners and emulator cell positions.

### PX17 Visible behavior during adoption

Keep blank code lines and original wrap spaces. Give quotes a bar, fit wide tables, retain the cursor<sup>G2</sup> column and copy wrapped paragraphs as a single line. `file.rs:12:5` means line 12 in an editor accepting a line number. The toolkit’s platform coverage does not widen dif’s<sup>G3</sup>.

### PX19 Complete capabilities only

Keep a new crate at `publish = false` and outside the umbrella<sup>G22</sup> until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features in every crate and package publishable crates with their dependencies. Publication requires separate approval.

### PX20 Verification and integration

Use the source mapping for selection so layout<sup>G10</sup> changes cannot corrupt text. Preserve original graphemes, tabs and wrap spaces. A width of zero returns no document lines. The host records the page size through layout, and the opener<sup>G11</sup> does not widen an app’s platform scope.

### PX21 Copy document content in dif

Copy table cells in dif<sup>G3</sup> with tabs between them and newlines between rows. Keep the contents of shortened cells, the code’s own indentation and blank lines. Exclude drawn borders, padding and the indent that the view added. A border alone copies nothing and the cursor<sup>G2</sup> skips border rows. This keeps copied data useful at any width. Cover narrow and partial selections, code and cursor motion in tests.

### PX24 Approval for planning

The revised roadmap and seven crate specifications are approved for the user as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded user choices and closeout retain their separate approval requirements.

## 14. Open questions

There are no open questions for the reviewer.

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

The change is a library with no program to run, so it is exercised through its
tests. None of them opens a window.

1. Install a Rust toolchain from [rustup.rs](https://rustup.rs) and check out
   this branch. No database, account or app is needed.

2. Run every test of the document crate. Every suite reports `ok`.

   ```sh
   cargo test -p avandar-tui-document --all-features
   ```

3. Check following<sup>G5</sup>, dropping and replacing in the log (§4).

   ```sh
   cargo test -p avandar-tui-document --all-features --test log
   ```

4. Check copying: whole table records<sup> G18</sup>, headers and log selections (§5).

   ```sh
   cargo test -p avandar-tui-document --all-features --test copying
   ```

   ```sh
   cargo test -p avandar-tui-document --all-features --test surface
   ```

   - **Before this change:** copying the whole record with an empty first cell
     could give `one`.
   - **Now:** it gives a tab and then `one`.

5. Check the end-of-file reader (§6).

   ```sh
   cargo test -p avandar-tui-document --all-features --test log_tail
   ```

6. Check what tokens<sup>G21</sup> name, and what each opener<sup>G11</sup> would run (§7, §8).

   ```sh
   cargo test -p avandar-tui-document --all-features --test targets
   ```

   ```sh
   cargo test -p avandar-tui-document --all-features --test openers
   ```

7. On macOS or Linux with tmux installed, run the editor test, which uses a
   private tmux server. The output does not contain `skipped`.

   ```sh
   cargo test -p avandar-tui-document --all-features --test tmux_window -- --nocapture
   ```

8. Check that the umbrella<sup>G22</sup> works with only one of the new features on (§9).

   ```sh
   cargo test -p avandar-tui-kit --no-default-features --features document --test document
   ```

   ```sh
   cargo test -p avandar-tui-kit --no-default-features --features markdown --test markdown
   ```

9. Check that the publishable crates package together. Nothing is uploaded.

   ```sh
   cargo publish --workspace --dry-run
   ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** brain | One of the apps the toolkit was built to serve, which will move onto its crates later. |
| **G2** Cursor | The marked position a reader moves through a document view<sup> G4</sup> with the keyboard. It is separate from the mouse pointer and the scroll position. The "cursor movement" of PX5 is the terminal's own cursor instead. |
| **G3** dif | One of the apps the toolkit was built to serve: it shows code changes in a terminal. |
| **G4** Document view | The crate's scrolling view of a complete text, such as a markdown guide, which a reader moves through and copies from. |
| **G5** Following (follow, follows) | The state of a log view that keeps its newest line in view as lines arrive. |
| **G6** Full layout | A layout<sup>G10</sup> that wraps every line again, as after a change of width or color theme. It renumbers the screen rows that mouse selections refer to. |
| **G7** Grid | A table drawn with columns side by side between border lines. |
| **G8** Huckleberry | huckleberry-cli, one of the apps the toolkit was built to serve. |
| **G9** Launcher | The system's own command that opens a file or address in whatever program is set for it. |
| **G10** Layout (lay out, lays out, laid out) | Working out which screen rows a text takes at a given width. The rows are kept until the text, the width or the color theme changes. |
| **G11** Opener | The part that starts a program for a file path or web address, for example the system's default program or a new tmux window. |
| **G12** Pane | The rectangle of the terminal in which an app draws one view. |
| **G13** Paused | The state of a log view after the reader scrolls up: it holds still while new lines arrive. |
| **G14** Selection surface | What lets the mouse select text in a view: it turns selected screen cells back into the underlying text. |
| **G15** Slice | One separately reviewed and merged piece of the toolkit's planned work. |
| **G16** Source text | The text a view holds behind what it draws, which is what a copy returns. For a table row it is the cells with a tab between them, not the markdown the table was written in. |
| **G17** Stacked form (stacked table, stacked) | How a table is drawn when the pane<sup>G12</sup> is too narrow for columns: each record as a list of `Header: value` lines. |
| **G18** Table record | One data row of a table, which may take several screen rows. |
| **G19** Tail | The last part of a log file, read as whole lines. |
| **G20** Target | What a piece of text was read as naming: a web address, or a file path with an optional line number. |
| **G21** Token | A run of text with no whitespace in it, without the punctuation around it, that may name a file or address. |
| **G22** Umbrella crate (umbrella) | `avandar-tui-kit`, a crate an app can depend on to get toolkit crates, each switched on by a named build option. It does not include every crate. |

</small>
