# Documents

`avandar-tui-document` shows text a person reads: plain text, lines the app
styled itself, markdown, and logs. It also says what a text names, a file or an
address, and opens it. Its types and their contracts are in its rustdoc. This
page says how the parts fit together and which rules hold them.

## Four words

| Word | Means |
| --- | --- |
| Source | The text the app gave. It is never changed. |
| Logical line | A line before wrapping: a line of plain text, or one heading, paragraph, list item, code line or table row of markdown |
| Line text | What a logical line says: plain text as it stands, markdown without its markup and with its markers as drawn. The cursor walks through it and copies are slices of it. |
| Row | A logical line or a part of one, as it is drawn at a width |

## How a row is made

```text
Document                source and logical lines, no width, no theme
  logical_line.rs       text, styled pieces, and the prefix drawn before them
  line_map.rs           tabs become spaces, code gets backticks without colors,
                        and each part remembers the text it stands for
  style::wrap           rows of portable text, each cell with its source
  layout.rs             prefix, alignment, rules and tables around those rows
DocumentRow             one styled line, and what each of its cells says
```

`DocumentState` keeps the rows of the last layout in a `RowWindow`, with the
scroll position and the cursor. A new width, theme or document lays out again.
A new height, a motion, a scroll and a redraw do not.

`DocumentState::to_lines` is what the widget draws, cell for cell. An app
without a frame calls `lay_out` and then `to_lines`, and Page Down moves by
its own height.

## Nothing is read back from cells

A wrap drops spaces, an emoji family is drawn as one person, a tab is spaces,
and a table's border was never in the text. So a row carries runs of cells that
each stand for text in one way:

| Run | Stands for |
| --- | --- |
| Added | Nothing: a quote's bar, an indent, padding, a border |
| Bytes | One byte of the line's text per cell, for printable ASCII |
| Whole | One piece of text for all of its cells: a wide character, a tab, a rewritten emoji, the rest of a cut table cell |

`positions_between` turns two cells into a range of the text, and `source_text`
returns that range. For plain text it is a piece of the source. For markdown it
is what the lines say, such as `• alpha` for `- alpha`, and `Document::source`
has the markdown itself. `DocumentSurface`, behind the `mouse` feature, answers
`ratatui-mouse` through the same map. An app must not put a `LineSurface` over
the drawn rows: it would copy the drawing. A mouse copy
(`DocumentSurface::text`) drops the trailing blanks of each line and trailing
line breaks, which `source_text` keeps.

## The cursor

The cursor is a position in the text, so it stays on its character when the
width or the theme changes. It stands on a character or at the end of a line.
A line with no text, such as an empty line, a blank quoted row or a `---` rule,
is a stop too, although a rule draws only what the layout added. Within a line
that has text it never stands on an added cell. It passes over the borders of a
table and over a line's rows that hold only added signs, such as a wrapped cell
label or a lone backtick, so a scroll by one row cannot stick on them. A line
with no row that holds text, such as the header of a stacked table, is passed by
word motions, and a cursor left on it by a resize is shown on the first text of
the next line that has some. A motion moves the cursor at once, and the scroll
position follows at the next layout by the smallest distance that shows it. A
view without a cursor scrolls instead.

The default keys are the arrows, Page Up, Page Down, Home and End, the last two
also with Ctrl. Letters are the app's, and so are the keys for its own Back and
Home actions: it turns a key into a `DocumentMotion`, or handles it before it
asks the view.

## Markdown

`pulldown-cmark` reads the text once, when the document is made, into logical
lines that name roles instead of colors. Lists and quotes are prefixes, and a
marker such as `3. ` or `[x] ` is part of what a line says, so a copied list
keeps its numbers. At most 32 levels of quotes and lists are drawn: deeper ones
are drawn at the last level, which bounds what a line costs. By default, in a
view, code lines keep one row and scroll sideways.

A table row is one logical line with a tab between its cells. It is drawn as a
grid when each column gets at least one cell, and as `Header: value` lines when
not. Cells that a short row never had are not kept, so a stacked row lists only
its own. The header in a stacked label is cut to 32 cells and to 256 bytes.

A whole record keeps the tab for an empty first field. Selecting every
displayed row of a stack with records copies the body. A selection from
earlier text through the header includes it once, as does selecting the
header in a grid or a table without records. Repeated labels and borders
add nothing. A triple click takes one logical record through all its wraps.

No meaning rests on color alone. Headings differ by modifiers, links are
underlined, and inline code keeps its backticks when there are no colors.

## Logs

A `LogState` holds lines the app pushes, up to a limit, and draws rows from the
same layout as a document. Whether it follows its end is a fact of its own and
no scroll offset, so one row up from the end moves at once. Only a scroll or
`clear` changes it. A scroll that leaves the last row out of view stops
following, and one that reaches the last row starts it again. A resize that
brings the last row into view leaves a paused log paused.

Lines may come and go many times between two draws. The next layout catches up:

1. The rows of lines that went are taken out, and the others are counted from 0
   again. The row in view stays in view, or the oldest one left is shown.
2. Lines that came are wrapped. A new width or theme, and `replace_lines`, wrap
   all of them.
3. A log that follows goes to its last page.

A selection counts rows from the first line the log held, so it stays on its
text while old lines go. `LogState::lay_out` starts the numbering again for a
new width or theme, and after `replace_lines`, so the app drops the selection
then.

`LogTail` reads the end of a file. It checks that it is a regular file before it
opens it, because opening a pipe can block, and then does one bounded read from
its end. It gives whole lines, except when one line is longer than the byte
limit. There is no
watcher and no timer here. The app reads again when it wants to and calls
`replace_lines`.

## What a text names

A token runs between whitespace, without the punctuation around it.
`Target::from_token` reads it:

| Token | Names |
| --- | --- |
| Holds an `http` or `https` address | The address |
| Has any other `scheme://` | Nothing, so an address in a text cannot start the handler of another scheme |
| Holds a `.` or a `/`, or a `\` in the Windows style | A path, with the line of `:12`, `:L12`, `:L1-L6`, `:12:5`, `:12-20`, `:12:5-9` or `:12:5-13:1` |
| Anything else, a path with whitespace included | Nothing |

That rule covers addresses only. A path can name a program, and `SystemOpener`
runs one: a macOS `.app` or a Windows `.exe`, for example.

Nothing checks that the path exists. The app joins a relative path to its own
directory with `resolved_against`, and no opener guesses one. The cursor's token
is read from the line's text, so it is whole where the view wraps or cuts it.
When a resize hides the header, the displayed character determines the
target. Without one there is no target. Widening restores the saved place.

## Opening

An `Opener` opens a target without taking over the terminal. A command this
crate builds itself is a `CommandLine`, a value the tests compare on every
platform. `SystemOpener`, and `RevealOpener` on Linux, go through the `open`
crate instead.

| Opener | Runs |
| --- | --- |
| `SystemOpener` | What the `open` crate chooses for this system |
| `RevealOpener` | `open -R` on macOS. On Linux the system handler on the file's directory, after checking it is a directory. On Windows nothing yet: it returns `Unsupported`. |
| `TmuxWindowOpener` | An `EditorCommand` in a new tmux window, at the line. The window starts in the app's own directory. |
| `CommandOpener` | What the app builds |

A path comes from text on screen, so the openers that build its argument keep it
data:

- No path or address becomes part of a shell command. On Windows the `open`
  crate starts PowerShell, which reads the target from an environment variable.
  tmux gets the editor and each argument separately, with the one thing it would
  read itself escaped: a `;` that ends an argument.
- A relative path for the system handler or `open -R` gets `./` in front,
  because a name such as `mailto:a@b.com` is also an address.
- For an editor, a path that starts with `-` or `+` gets `./` in front, because
  it would be read as an option or a command.
- Some editors read a remote name in an absolute path, such as `/ssh:host:/file`
  in emacs. An app that shows text it did not write checks that the file exists
  first.
- An error names a program and never a target. The `open` crate writes the whole
  command into its error text, so that text is dropped.

`CommandOpener` hands the app the path as it is. `Platform` is the only place in
the crate that asks what it was built for.

## Tests

Layers 1 and 2 of [testing.md](testing.md): the crate neither reads nor writes a
terminal, and every glyph it adds is one the capability probe measured. The copy
tests put text through every width and compare what comes back with the source.

Command lines are compared as values for every platform. Two test files start
programs: one runs the test program itself, and one runs an editor in a private
tmux server on macOS and Linux.
