# Widgets

`avandar-tui-widgets` is the crate of parts most apps share. An app uses it
directly, or as `avandar_tui_kit::widgets` with the umbrella's `widgets`
feature. This page is the crate's guide: a chapter per family of modules.

## The crate

- Each part is something the app calls. No part owns the event loop, reads or
  writes the terminal, or starts a thread.
- Every family's module re-exports its public items, so `style::Theme` and
  `style::theme::Theme` are one type. The crate root has `Theme`, `Role`,
  `Palette` and `WidgetsError`.
- Without features the crate depends on ratatui, crossterm and
  unicode-segmentation, and on nothing else.
  `./scripts/ci/check-features.sh` fails when that changes.
- `WidgetsError` is the same enum with any set of features. Most of the crate
  cannot fail. A lookup that may find nothing returns an `Option`.
- A type that can hold what a person typed never shows it in `Debug`. The cases
  are one list, in `tests/redacted_debug.rs`.

## Style

`style` is what the charts, document and pty crates share with this one. It
imports nothing from the rest of the crate, which `rig/style-alone` checks by
compiling it alone, so it could move to a crate of its own.

| Module | What it has |
| --- | --- |
| `theme` | `Role`, `Palette`, `Theme`, and `Paint` for apps with roles of their own |
| `oklab` | Making a color lighter or darker by a visible amount |
| `width` | `cell_width`, `text_to_portable`, `line_to_portable`, `WidthLimit` |
| `wrap` | Rows that know the source of every cell |
| `fit` | Cutting text, two texts on one row, sharing a width between columns |
| `elide` | Cutting file names and paths in the middle |
| `glyph` | Which characters take one cell in every terminal |

### Theme

A part asks for a role. The theme has a style for each role in four palettes:

| Role | For | Dark | Light | Unknown | No color |
| --- | --- | --- | --- | --- | --- |
| `Heading` | A section title | bright magenta, bold | magenta, bold | magenta, bold | bold |
| `Accent` | A key, a command, a label, the focused border | bright cyan | blue | cyan | plain |
| `Value` | Text that carries the answer | bright white | default, bold | default, bold | bold |
| `Selected` | The selected row, selected text | a band, or reversed | a band, or reversed | reversed | reversed |
| `Muted` | Secondary text, an unfocused border | bright black | bright black | dim | dim |
| `Faint` | Text that recedes further | bright black, dim | bright black, dim | dim | dim |
| `Success` | Something went well | bright green | green | green | plain |
| `Warning` | Something needs attention | bright yellow | yellow | yellow | bold |
| `Error` | Something failed | bright red | red | red | bold |
| `Info` | A neutral notice | bright blue | cyan | cyan | plain |
| `Prompt` | A question waiting on an answer | bright cyan, bold | blue, bold | cyan, bold | bold |

- **Sixteen colors by name.** The user's own color scheme decides what they
  look like. ratatui calls bright black `DarkGray`, bright white `White`, and
  the other bright colors `Light*`.
- **Choosing.** `Theme::from_background` takes the terminal's answer. A
  background with a WCAG relative luminance below 0.179 is dark. No answer, or
  a color without channels, gives the unknown palette, which uses no black,
  white, bright color or blue. A disabled color wins over any answer.
- **The band** behind a selected row is the terminal's own background, moved
  0.125 of Oklab lightness toward the text. On a dark background its lightness
  is at least 0.25, so it still shows on black. It needs a known background:
  `Theme::from_palette` has none, so its selected rows are reversed.
- **`selected_over(base)`** keeps the text color of a row under the band.

A late answer means a new theme, so an app that changes a role does it in the
one function that makes its theme:

```rust
/// The only place this app makes a theme.
fn create_theme(background: Option<Color>, is_color_disabled: bool) -> Theme {
    let theme = Theme::from_background(background, is_color_disabled);
    if theme.palette() != Palette::Dark {
        return theme;
    }
    let bold = Style::new().add_modifier(Modifier::BOLD);
    theme.with_role(Role::Selected, bold.fg(Color::White))
}
```

The check of the palette keeps the change out of the palettes it was not made
for, `NO_COLOR` among them. Roles only one app has stay in that app, and reach a
part as `Paint::Style`.

### Width

Text is measured by summing what ratatui gives each grapheme cluster when it
places text in a buffer. `cell_width` does that, and a crate that does not
depend on this one, such as `ratatui-mouse`, sums the same itself.
`clippy.toml` disallows the measures that count a whole string at once.

Terminals disagree on some clusters, so text is rewritten before it is drawn.
What each terminal answered is in
[How wide a character is](terminals.md#how-wide-a-character-is).

| Cluster | Is drawn as |
| --- | --- |
| A control character: a tab, a line break, an escape | One space |
| Joined emoji: a family, a rainbow flag | The first one |
| A joiner in an emoji that joins nothing | Without the joiner |
| A character with a variation selector | The character |
| An emoji with a skin tone | The emoji without it |
| A cluster without cells: a zero-width space | Nothing |
| A Latin, Greek, Cyrillic or kana letter with separate marks | One character, where there is one |

- Rewriting is for drawing only. What an app stores, edits and copies is the
  original text.
- The whole line is rewritten as one text, and the drawn clusters are the
  graphemes of the result. Each has the style of the first character that
  contributes to it, also when it is split between two spans. A variation
  selector does not contribute.
- Joiners inside words of Indic scripts shape letters and stay.
- The table of letters and marks is checked in, and a test compares it with the
  Unicode data.
- A part that shows source text expands tabs first: a string does not know its
  column.
- **Not covered:** a flag of two regional indicators is 4 cells in the Windows
  console and 2 elsewhere, and is left as it is. So is a letter whose mark has
  no one-character form (`q` with an acute accent, pointed Hebrew, Thai and
  Devanagari vowel signs), and the Windows console may give the mark a cell of
  its own. Hangul written in separate
  letters and keycaps were not measured. A keycap loses its variation
  selector, by the rule for a character with one; its width is otherwise not
  claimed.
- `WidthLimit::Natural` is for output that is not a screen. Nothing is cut,
  wrapped or rewritten there.

### Wrapping and copying

`wrap_line_to_rows` breaks at whitespace and drops the whitespace at the break.
A word longer than the width starts on its own row and is split between
clusters. Whitespace at the start of a line stays, and at the end it stays as
far as it fits.

Text cannot be copied from drawn rows: the break is gone and a family is one
person. `WrappedRow` keeps the way back. `source_at(column)` is the source of
the drawn cluster in a cell, and `column_of(offset)` is the reverse.

- Every cell of a drawn cluster gives the same range, and neighbors in a row do
  not overlap.
- A range starts and ends between characters, which can be inside a grapheme of
  the original. Take three flag halves A, B and C, with a zero-width space
  between A and B. The drawn flag is A and B, and its range ends before C,
  although the original pairs B with C.
- What draws nothing is part of the cluster before it, or of the first one. So
  joined emoji and characters that are left out come back as they were given.
- A cluster wider than the row is not drawn. It joins the range of the cluster
  before it, or of the first one. Before whitespace dropped at a break, it is
  dropped with that whitespace instead. A cluster whose characters take more
  than 65,535 cells is too wide for any row, since ratatui counts no further.

A copy is one slice of the original, from the start of the first cell's source
to the end of the last one's, on whatever rows the two are, so dropped
whitespace comes back. To keep from copying part of a character, the app then
moves those two outer ends, and nothing between them, out to grapheme
boundaries of the original. It does that once for the whole selection, never
cell by cell or row by row.

Offsets count bytes in the spans of the line, joined. ratatui's `Line::raw`
drops line breaks, so they are not offsets into the text such a line was made
from.

`wrap_line`, `wrap_ranges` and `wrapped_height` have the same breaks.
`wrap_line_with_indent` has the same first row, and wraps its later rows
narrower by the indent, so `wrapped_height` does not size it.

### Glyphs

The toolkit draws only printable ASCII and characters that took one cell in all
thirteen measured configurations. `find_unmeasured_glyph` finds any other, and
each crate that draws runs it over its constants in a test. To add a glyph:

1. Add a sample to `WIDTH_SAMPLES` in `rig/probe/src/widths.rs` and to
   `rig/width-samples.json`.
2. Run the capability probe in every configuration and record the answers in
   `rig/expected/`. See [testing](testing.md).
3. Add the character to the list in `style/glyph.rs`.
   `tests/measured_glyphs.rs` compares the list with the answers in both
   directions, so it cannot be listed without them.

## Parts that draw

`style` answers with lines and numbers. A part of another family that draws
rows of its own does it this way:

- `to_lines(width, theme)` gives the rows. With `WidthLimit::Cells` none is
  wider than the width, and a width of 0 gives none. `WidthLimit::Natural` is
  the app's own text, for a pipe or a file.
- `to_widget(theme)` gives a ratatui widget that draws exactly those lines. It
  exists because ratatui's `render` has no place for a theme.
- `to_widget_mut(theme)` is the same for a part that remembers something about
  its last draw. A draw changes nothing else, so drawing twice gives the same
  cells.
- What a part stores and returns is the app's text. Only what goes into cells
  is made portable, a whole line at a time.
- Positions a part takes or returns start at zero. Numbers people read or type
  start at one.
- Nothing panics: not with an empty list, a size of zero or a position past the
  end.
- A settings type has `Default` and a `with_*` method per field, since another
  crate cannot write one as a literal.

`Panel` draws no rows: it gives a ratatui `Block`.

`draw.rs` is the one place where these lines meet a buffer. With
`tests/support/drawing.rs`, each widget is compared with its lines, cell by
cell, at every size from 0 by 0 to 40 by 12, and at a few of those sizes with
every theme. A new part joins the integration test of its family, and a new
settings type joins `tests/settings.rs`.

## Layout

`layout` is where things go on the screen. It reads no key: the app decides
which key focuses a pane or closes a tab, and calls the method.

| Module | What it has |
| --- | --- |
| `rect` | `centered_rect` for a dialog, `inset_rect` |
| `scroll` | The rules for a list and for a scrolling text |
| `split` | `SplitState`: two panes, the focus, exchanged sides |
| `tabs` | `TabsState`, `TabIds`, and the row tabs are drawn on |
| `modal` | `ModalHost`: at most one window on top |
| `frame` | Header, body and footer, a drawer, two columns, `Panel` |
| `status` | `StatusLine`: the strongest of four messages, and a pinned text |
| `banner` | `Banner`: a message that stays, on as many rows as it needs |

### Keeping a row in view

`first_row_to_show` moves a list as little as possible for a row to be on
screen, and leaves no blank rows after the last one. `scroll_offset_by` moves a
text and says how far it went, so a wheel over a text that is at its end can be
handed on. The first is the rule for a list and the second for a scrolling
text.

### What gives way in a small window

| Helper | In this order |
| --- | --- |
| `split_frame` | The footer, then the header, then the body |
| `split_drawer` | The drawer, then what is above it |
| `split_columns` | The second column, below the width the app names |
| `SplitState` | The gutter, then the secondary pane |

### Splits

The panes are primary and secondary, and the sides are start and end: left and
right, or top and bottom. `swap_sides` moves the panes and leaves the focus with
its pane. `focus_side` goes by what is on the screen now, and says whether the
focus moved, so an app can hand the key to the pane when it did not.

### Tabs

- The id is the app's: an enum of views, a name, or a `TabId`. A `TabId` is
  never given out twice by one `TabIds`, so keep one for the whole app: an event
  that arrives late for a closed tab then finds nothing.
- There is always one tab, and one of them is active. `insert` does not select
  the new one: opening a tab in the background never takes the focus.
- The active label is `Accent` and bold, and so stands out without color.
  Numbers and the other labels are `Muted`.
- A strip wider than its row shows the active tab whole, or from its start
  when it does not fit, and `…` at each cut end. It moves no further than it
  has to, so going to a tab that is already visible does not shift it.
- With a prefix, no numbers and another separator, the same strip is a row of
  views: `view · list · board`.

### Modals

One field of the app holds a `ModalHost` over the app's enum of modals. `open`
gives a modal back when another one is open, so none is lost or stacked by
accident. `close` returns what was open. The app then has its whole state in
hand, and puts the modal back with `replace` when it is not done.

### Panels

`Panel::to_block` gives a ratatui `Block`. The panel with the focus has a heavy
border and the others a light one, so the difference is there without color.

### Status line and banner

| Tier | For | Default style |
| --- | --- | --- |
| `Flash` | An answer to something the person just did | `Value` |
| `Background` | Something running | `Info` |
| `Warning` | Something wrong that stays wrong | `Warning` |
| `Hint` | What keys do | `Muted` |

A flash ends with the next key or at a moment. The app calls `clear_on_key` on
every key press, before it handles the key, and `tick` when `next_deadline` has
come. Both say whether to draw again. The pinned text is at the right end beside
any message, and it is the last to go in a narrow window. The status line
ignores the alignment of its messages and of the pinned text.

A `Banner` is for what must not go away by itself. It names its kind in a word,
and `num_rows` tells the app how tall to make its area.
