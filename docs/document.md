# Documents

`avandar-tui-document` shows text a person reads: plain text, lines the app
styled itself, and markdown. Its types and their contracts are in its rustdoc.
This page says how the parts fit together and which rules hold them.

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

No meaning rests on color alone. Headings differ by modifiers, links are
underlined, and inline code keeps its backticks when there are no colors.

## Tests

Layers 1 and 2 of [testing.md](testing.md): the crate neither reads nor writes a
terminal, and every glyph it adds is one the capability probe measured. The copy
tests put text through every width and compare what comes back with the source.
