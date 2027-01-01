# `avandar-tui-document` spec

Reading documents in a ratatui app: markdown rendered at a width, a scrollable
view with or without a cursor, a log that follows its end, finding the file or
link under the cursor, and opening it. Later, opt-in editing of plain text.

It follows [`architecture.md`](architecture.md) for conventions,
[`roadmap.md`](roadmap.md) for everything that crosses a crate boundary, and
[`../terminals.md`](../terminals.md) for every claim about what a terminal
does.

The crate is built in two parts:

| Part | Milestone | Status of this text |
| --- | --- | --- |
| [Viewing and opening](#viewing-and-opening) | M9.a | Landed in the toolkit. App adoption and the checks below remain. |
| [Editing](#editing-provisional) | M9.b | Provisional. The [survey](#survey-result) took no crate, so the buffer is this crate's own. |

## Goals

1. **One view for every document.** Plain text, lines the app styled itself,
   and markdown scroll, wrap and move the same way.
2. **The cursor says where the reader is.** It is a place in the text, not on
   the screen, so a resize or a theme change leaves it on the same character.
   The scroll position follows from it.
3. **Cells, not characters.** Every column is a terminal cell and every
   movement is a whole grapheme cluster.
4. **Text from the app is never altered.** What is drawn may be rewritten to
   suit terminals. What is stored, copied and later saved is not.
5. **Opening works on three platforms**, and what would be run can be checked
   without running it.
6. **Room for an editor.** Adding editing breaks no app that only reads.

## Non-goals

- Syntax highlighting, language servers, images, HTML, math and footnotes.
- Reading, watching or saving files, except for one bounded read of a log's
  end. The app reads its files and hands over text.
- Deciding what closes a document. Back, Home and quit are the app's keys.
- Writing to a clipboard. The crate says what a selection copies, and the app
  puts it there.
- Opening a new tab in a particular terminal app. That is an app's own
  `Opener`.
- Moving files to the trash.
- Searching inside a document. An app that needs it filters its lines first.

## What it is, honestly

The crate README and the rustdoc header open with this, in these terms:

| Part | A thin layer over | What this crate adds | Use the base crate instead when |
| --- | --- | --- | --- |
| `markdown` | `pulldown-cmark` | Styled, wrapped terminal rows with tables measured in cells and the toolkit's color roles | You need HTML, or your own layout from the parser's events |
| `open` | `open` | One trait, revealing a file, an editor in a new tmux window, and command lines a test can read | You only open a file or a URL with the system handler |
| `document`, `log`, `target` | nothing | The view, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |

The README also names `tui-markdown` for someone who wants only a markdown to
`Text` conversion. No published text names the apps this crate came from.

## Dependencies and features

| Dependency | When | Why |
| --- | --- | --- |
| `avandar-tui-widgets` | always | Its `style` module: roles, cell widths, wrapping with its map to the source, truncation, column fitting. No feature of it is turned on. |
| `ratatui` 0.30 | always | `Line`, `Span`, `Rect`, `Buffer` |
| `crossterm` 0.29 | always | `KeyEvent` |
| `unicode-segmentation` 1 | always | Called directly: the cursor, the ends of a copied range and words stand on grapheme clusters of the source. Already in ratatui's tree. |
| `open` 5 | always | The system handler on three platforms. 5.4 needs Rust 1.62. |
| `pulldown-cmark` 0.13, without its default features | `markdown` | The parser. Needs Rust 1.71. Its command-line and HTML features stay off. |
| `ratatui-mouse` | `mouse` | `SelectableSurface`, which `DocumentSurface` implements |

- `m9a-document-view` adds every row but `open`, which `m9a-document-open`
  adds.
- Two features, `markdown` and `mouse`, both off by default. Each adds items
  and changes none.
- At `m9a-document-open` the umbrella's `document` feature also enables
  `widgets` for its `Theme`. Check drawing with `document` alone and
  default features off. Only `markdown` adds the parser.
- In the umbrella, `document` with `mouse` turns on this crate's `mouse`. That
  key also carries the glue of other crates, so the roadmap spec says which
  slice adds the entry.
- No type of `pulldown-cmark` or `open` appears in a public signature.
- The [survey](#survey-result) took no upstream editor crate, so editing
  brings none.

## The survey

**This was the first task of `m9a-document-view`, and it is done**: see the
[survey result](#survey-result). It read documentation and source, built small
throwaway programs, and added no dependency.

### Questions

1. Can the crate's buffer hold text byte for byte, mixed line endings, tabs
   and a missing final newline included, and give it back unchanged?
2. Does its cursor move by grapheme cluster, and are its columns the cells
   ratatui draws? Checked with CJK, an emoji with a skin tone, a joined
   family, a combining accent and a lam followed by an alef.
3. Can its keys be replaced, so nano and vim styles and an app's own keys can
   drive it through methods?
4. Does it soft-wrap, and can a cursor stay on its character through a
   resize?
5. Can one view be read-only, and can its content be lines that were styled
   elsewhere?
6. Does it report what happened, or does it act: clipboard, files, threads,
   global state?
7. Does it work with ratatui 0.30 and crossterm 0.29 at Rust 1.88, with no
   `unsafe` this workspace would have to write? What does it bring along?
8. Is it maintained: releases in the last year, answered issues, an MIT or
   Apache license?

### Candidates

Versions as listed on crates.io on 2026-12-31. The survey rechecks them.

| Crate | Version | Kind | Known before the survey |
| --- | --- | --- | --- |
| `ratatui-textarea` | 0.9.5 | Multi-line editor widget | Declares Rust 1.86, MIT |
| `tui-textarea` | 0.7.0 | The older line of the same widget | Last release in 2024 |
| `tui-textarea-2` | 0.14.1 | The same widget, kept up by others | Found while planning |
| `edtui` | 0.11.11 | Vim-style editor widget | Declares no Rust version, MIT |
| `rat-text` | 4.0.3 | Text input widgets of a larger framework | MIT or Apache |
| `modalkit-ratatui` | 0.0.32 | Modal editing toolkit | Declares Rust 1.88, Apache |
| `ratatui-code-editor` | 0.0.6 | Code editor with a syntax parser | Highlighting is a non-goal here |
| `tui-markdown` | 0.3.15 | Markdown to `Text` | Declares Rust 1.88. Conversion only. |
| `ratatui-markdown` | 0.3.7 | Markdown view | Declares Rust 1.90, above this workspace's floor, and a license that is not MIT or Apache |
| `tui-scrollview` | 0.6.8 | Scrolls any drawn content | No text model |
| `tui-logger` | 0.18.3 | Log widget tied to a logger | Collects the app's log itself |

The survey also searches crates.io for viewers and editors released since.

### Choosing

A crate is taken for M9.b only when questions 1, 2, 6 and 7 are answered yes,
and either question 3 or its own nano and vim styles cover the key tables in
[Editing](#editing-provisional). Otherwise the buffer is this crate's own. A
viewer crate is taken for M9.a only when it meets
[Rows as lines](roadmap.md#rows-as-lines) and measures as ratatui draws.

### Where the result goes

- A "Survey result" section in this spec: one row per candidate with an
  answer per question, the choice, and what it changed below.
- An entry in [`../decisions.md`](../decisions.md) with the choice.
- If a crate is taken: its row in the dependency tables here and in the
  architecture spec, and a rewritten plan for `m9b-document-editing`.

### What it may and may not change

| May change | May not change |
| --- | --- |
| The private buffer | The signatures in the roadmap spec: rows as lines, scrolling, handlers |
| `DocumentPosition`, if an upstream cursor cannot be mapped to it without loss | Read-only unless the app asks for editing |
| The fields M9.b adds to `DocumentSettings` | Cells as the only unit of width |
| Everything under [Editing](#editing-provisional) | Source text left as it was given |
| `markdown`, if `tui-markdown` meets the rules for tables, roles and wrapping | Saving belongs to the caller |

### Survey result

The numbers are the [questions](#questions) above. A dash means that the
question does not apply, or that an earlier answer had already settled it.
The licenses of a crate and of what it brings are answered under question 7,
not question 8.

| Crate | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `ratatui-textarea` 0.9.5 | yes | no: a skin tone, a family and an accent take several steps | yes | yes | no: no read-only setting, and lines without styles | yes | yes | yes |
| `tui-textarea` 0.7.0 | - | - | - | - | - | - | no: ratatui 0.29 and crossterm 0.28 | no: last release in October 2024 |
| `edtui` 0.11.11 | no: the carriage returns of mixed line endings are lost | no: the same as above | yes | yes | no: highlights only | yes, without its default features | yes | yes |
| `rat-text` 4.0.3 | yes | no: it measures with its own table, a conjunct of two letters as one cell, and draws a family as it is | yes | yes | yes: a read-only handler, and styles by range | yes, once its shared clipboard is replaced | yes, with 34 more crates, dates and locales among them | yes |
| `modalkit-ratatui` 0.0.32 | - | no: it counts characters, not clusters | its own vim and emacs styles | - | read-only yes, styled lines no | - | no: one of its 70 more crates is under the MPL | yes |
| `ratatui-code-editor` 0.0.6 | yes | yes | no: no public action for words, row ends, pages, document ends or forward delete, and no nano or vim style | no: no soft wrap | no: no read-only setting, and only highlighting and background marks | no: copy, cut and paste use the system clipboard | yes, with 61 more crates, syntax parsers among them | no: issues opened since August 2026 have no answer |
| `tui-markdown` 0.3.15 | - | no: text without a width, and tables that do not say which text a cell stands for | - | - | - | yes | yes | yes |
| `ratatui-markdown` 0.3.7 | - | - | - | - | - | - | no: Rust 1.90, and a license of its own | yes |
| `tui-scrollview` 0.6.8 | - | no: it scrolls drawn cells and knows no text | - | - | - | yes | yes | yes |
| `tui-logger` 0.18.3 | - | - | - | - | - | no: it collects the log of the whole process | yes | yes |
| `tui-textarea-2` 0.14.1 | yes | no: a skin tone, a family and an accent take several steps | yes | yes | no: no read-only setting, and lines without styles | yes | yes | yes |
| `karet-editor` 0.8.0, found by the survey | - | - | - | - | - | - | no: Rust 1.92 | yes |
| `limner` 0.10.0, found by the survey | - | no: its rows do not say which text a cell stands for | - | - | - | yes | yes | yes |
| `codewandler-markdown-ratatui` 0.2.1, found by the survey | - | no: its rows do not say which text a cell stands for | - | - | - | yes | yes | yes |
| `daat-locus-md` 0.3.6, found by the survey | - | no: its rows do not say which text a cell stands for | - | - | - | yes | yes | no: the repository it names is gone |
| `the-other-tui-markdown` 0.2.1, found by the survey | - | - | - | - | - | - | no: GPL-3.0-or-later | no: its repository is archived |

**Choice: our own.** Of the editors examined, `ratatui-textarea`,
`tui-textarea-2`, `edtui`, `rat-text` and `modalkit-ratatui` fail question 2.
`ratatui-code-editor` passes it and fails questions 3 and 6: its public actions
leave out much of the key tables, and its copy, cut and paste go to the system
clipboard. It has no soft wrap either. `ratatui-textarea`, `edtui` and
`rat-text` come close enough to be worth another look when they move by
grapheme cluster and draw with ratatui's own widths, and `ratatui-code-editor`
when it gains the missing actions, soft wrap and a clipboard the app can
replace. No viewer that passes question 7 returns rows and says which text they
stand for. Nothing below changes.

## Viewing and opening

### Modules

Modules are private. The crate root re-exports every public item, as
`ratatui-mouse` does, so an app writes `avandar_tui_kit::document::Document`.

| File | Holds |
| --- | --- |
| `lib.rs` | Re-exports and the crate docs |
| `error.rs` | `DocumentError` |
| `document/mod.rs` | `Document` and its three sources |
| `document/logical_line.rs` | One unwrapped line: spans, prefixes, whether it is preformatted. Private. |
| `document/layout.rs` | Logical lines to rows, and the cache. Private. |
| `document/line_map.rs` | From a line with its tabs expanded back to its own text. Private. |
| `document/row.rs` | `DocumentRow`, and the map from its cells to the line's text |
| `document/source.rs` | `DocumentPosition`, `line_text`, `source_text` |
| `document/state.rs` | `DocumentState`: content, cursor, scroll |
| `document/state/selection.rs` | Looking up the displayed target and recognizing whole table records in M9.a |
| `document/motion/mod.rs` | Re-exports of the two below |
| `document/motion/keys.rs` | `DocumentMotion`, `DocumentOutcome`, the default keys |
| `document/motion/cursor.rs` | Where a motion lands, and the cell the cursor is drawn on |
| `document/settings.rs` | `DocumentSettings`, `LineOverflow` |
| `document/view.rs` | `DocumentView` |
| `markdown/mod.rs` | `MarkdownSettings`, `markdown_to_lines` |
| `markdown/renderer.rs` | The parser's events to logical lines. Private. |
| `markdown/inline.rs` | The stack of inline styles. Private. |
| `markdown/containers.rs` | The open quotes and lists, and what they draw before a line. Private. |
| `markdown/table.rs` | Tables. Private. |
| `markdown/table_builder.rs` | The parser's cells to one logical line per table row. Private. |
| `log/mod.rs` | `LogState`, `LogSettings`, `LogOutcome` |
| `log/lines.rs` | The lines kept, and dropping old ones. Private. |
| `log/view.rs` | `LogView` |
| `log/tail.rs` | `LogTail`, `TailSettings` |
| `row_window.rs` | Scroll arithmetic and `positions_between`, shared by documents and logs. Private. |
| `row_paint.rs` | Cutting rows to the view and drawing them. Private. |
| `surface.rs` | `DocumentSurface`, behind `mouse` |
| `target/mod.rs` | `Target`, `PathTarget`, `PathStyle` |
| `target/token.rs` | The token under a column |
| `target/line_reference.rs` | `:12`, `:L12`, `:L1-L6`, `:12:5`, `:12:5-9`. Private. |
| `target/urls.rs` | URLs in text |
| `open/mod.rs` | `Opener`, `SystemOpener`, `CommandOpener` |
| `open/command_line.rs` | `CommandLine` and running one |
| `open/platform.rs` | `Platform`. The crate's only `#[cfg]` on the platform. |
| `open/reveal.rs` | `RevealAction`, `RevealOpener` |
| `open/editor.rs` | `EditorCommand`, `TmuxWindowOpener` |
| `open/text_file.rs` | Whether a file is text |

No file passes 400 lines of production code and no function 45. `document/`,
`markdown/`, `row_window.rs` and `surface.rs` land in `m9a-document-view`, and
`document/state/selection.rs`, `log/`, `target/`, `open/` and `error.rs` in `m9a-document-open`.

### Documents, logical lines and rows

Four words carry the design:

| Word | Means |
| --- | --- |
| **Source** | The text the app gave. Never changed. |
| **Logical line** | A line before wrapping. For plain text, one line of the source. For markdown, one heading, paragraph, list item, code line or table row. |
| **Line text** | What a logical line says, in the app's own characters. It does not depend on a width, a theme or a terminal. It is what the cursor walks through and what is copied. |
| **Row** | A logical line, or a part of one, as it is drawn at a width. Its cells may differ from the line text: see [From cells to text](#from-cells-to-text). |

```rust
/// What a view shows. It has no cursor and no scroll position: those belong
/// to [`DocumentState`]. `Debug` shows counts and no text.
#[derive(Clone, PartialEq)]
pub struct Document { /* private */ }

impl Document {
    /// Plain text. Line feeds, carriage returns with a line feed, and lone
    /// carriage returns all end a line.
    pub fn from_text(text: impl Into<String>) -> Self;

    /// Lines the app styled itself. Each is one logical line.
    pub fn from_lines(lines: impl IntoIterator<Item = Line<'static>>) -> Self;

    /// Markdown, read once here and laid out when a width is known.
    #[cfg(feature = "markdown")]
    pub fn from_markdown(markdown: impl Into<String>, settings: MarkdownSettings) -> Self;

    /// The text this was made from, unchanged. `None` for
    /// [`Document::from_lines`].
    pub fn source(&self) -> Option<&str>;

    /// Whether there is nothing to show.
    pub fn is_empty(&self) -> bool;

    /// How many logical lines there are.
    pub fn num_lines(&self) -> usize;
    /// What one logical line says, without its line ending.
    pub fn line_text(&self, line: usize) -> Option<&str>;
    /// The text from one position to another, in the app's own characters.
    ///
    /// For [`Document::from_text`] this is a piece of the source, line
    /// endings included. Otherwise lines are joined with `\n`. An end inside
    /// a grapheme cluster takes the whole cluster, and one past the end of
    /// the document stops there. A range that is empty or runs backward is
    /// empty text.
    pub fn source_text(&self, range: Range<DocumentPosition>) -> Cow<'_, str>;

    /// Every row, for output that is not a view.
    ///
    /// With `Cells`, no row is wider than the limit, so preformatted lines
    /// wrap here too, and `Cells(0)` gives no rows. `Natural` gives one row
    /// per line, and a table's borders, and never rewrites, wraps or
    /// truncates.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}
```

`Natural` is for output that is not a screen. The rows of a `from_text`
document are then its lines byte for byte: tabs, escapes, joined emoji and
zero-width characters included. Joined with the source's own line endings they
are the source. A `from_lines` document gives back the lines it was given. A
line ending at the very end of a text starts no further line.

An app that polls a file compares its new text with `document.source()` and
replaces the document only when they differ. It keeps no second copy.

Laying out a logical line for a screen:

- A tab becomes spaces up to the next multiple of 4 cells, counted from the
  start of the line. Measure the portable text between tab stops as a whole,
  including any cluster split across differently styled spans.
- `style::wrap_line_to_rows` does the rest: clusters the terminals disagree on
  are drawn in their portable form, also when a cluster is split between two
  styled spans, any other control character is one space, and rows break at
  whitespace or, in a word longer than the row, between clusters.
- Later rows start with the line's continuation prefix, such as a list item's
  indent. The text gets at least one cell: a prefix that leaves none is cut.
- A width of 0 gives no rows. A line that does not wrap is one row up to
  65,535 cells and then continues on another.

```rust
/// One row of a laid-out document or log. `Debug` shows counts and no text.
///
/// Its line is for drawing only. What the row says is in the line's own text,
/// which [`DocumentRow::source_at`] points into.
#[derive(Clone, PartialEq)]
pub struct DocumentRow { /* private */ }

impl DocumentRow {
    /// The styled row, prefix included.
    pub const fn line(&self) -> &Line<'static>;
    /// The logical line this row belongs to, from 0.
    pub const fn document_line(&self) -> usize;
    /// Whether that line continues on the next row.
    pub const fn is_wrapped(&self) -> bool;
    /// The part of the line's text this row draws.
    pub fn source_range(&self) -> Range<usize>;
    /// The whole character drawn at `column`, as a range of the line's text.
    /// `None` past the last cell, and on a cell the layout added.
    pub fn source_at(&self, column: u32) -> Option<Range<usize>>;
    /// The column where the character holding `offset` is drawn. The column
    /// after the last cell when this row does not draw it.
    pub fn column_of(&self, offset: usize) -> u32;
}
```

### From cells to text

Use the final grapheme boundaries from `m4-style-corrections` (ATK-37).
Preserve raw UTF-8 character offsets through tab expansion, wrapping and
hit testing. Form one range from the first through the last selected cell.
Widen only its outer ends to original grapheme boundaries once, in
`source_text` or when a mouse surface extracts text from the last layout.
Apply the surface's trimming rules afterwards. Never concatenate
individually widened cells or rows.
Cursor movement and editing still use original graphemes.

A row's cells are not the document's text. A wrap drops spaces, an emoji
sequence is drawn in a plainer form, and a bullet or a border was never in the
source. So nothing is read back from the cells. Each row keeps a map from its
cells to its line's text, made of `WrappedRow` from `style::wrap`, the map of
expanded tabs, and what the layout added:

| Drawn | Its line's text |
| --- | --- |
| A drawn grapheme | The same contiguous source range from every cell, even if a boundary falls inside an original grapheme |
| A cluster that draws nothing, such as a zero-width space | Part of the cluster before it, or of the row's first one |
| The spaces of a tab | The tab, from each of them |
| Spaces a wrap dropped | Still in the text, between two rows |
| A cell cut with `…` | The `…` stands for everything it hides |
| Heading, paragraph, strong, link and other inline text | The text without its markup |
| `• `, `3. ` and `[x] `, with the indent of a nested item | Part of the text, as drawn |
| The space between two table cells | One tab |
| A blank row, a rule | A line with no text |
| A quote's bar, a continuation indent, a code line's added indent, the backticks of the `NoColor` palette | None |
| A table's borders and padding, the `Header: ` of a stacked table | None |

A marker is part of the text because it says something: without it a copied
list loses its numbers and which tasks are done.

A table's top border belongs to the header's line, the line under the header
to the first body row, and the bottom border to the last row.

From a pair of cells, `DocumentState::positions_between` gives the text
between them:

- Both cells are included, in either order. A character is whole when any of
  its cells is.
- A first cell without text takes the next character on its row. Past the last
  one, it takes the start of the next row when the line continues there, and
  the end of the line otherwise.
- A last cell without text takes the character before it on its row, or the
  start of the row's text.
- The answer is one range. `source_text` returns it exactly, so everything a
  wrap dropped or a cell rewrote comes back.
- For a complete table record, count from byte zero, even when an
  empty first cell leaves a tab before the first drawn value. A partial
  selection keeps the cell rules above. Only present cells have separators.

### Settings

```rust
/// What happens to a line that is wider than the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineOverflow {
    /// It continues on the next row.
    #[default]
    Wrap,
    /// It keeps one row, and the view scrolls sideways.
    Scroll,
}

/// How a [`DocumentState`] behaves.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSettings {
    /// Whether the view has a cursor. Without one, motions scroll.
    /// Default: `true`.
    pub has_cursor: bool,
    /// Prose, plain text and styled lines. Default: `Wrap`.
    pub text_overflow: LineOverflow,
    /// Markdown code lines. Default: `Scroll`.
    pub preformatted_overflow: LineOverflow,
}

impl Default for DocumentSettings { /* the defaults above */ }
```

Every settings type here (`DocumentSettings`, `MarkdownSettings`,
`LogSettings`, `TailSettings`) is `#[non_exhaustive]`, has public fields and
implements `Default`. That is how an app makes one:

```rust
let mut settings = DocumentSettings::default();
settings.has_cursor = false;
```

M9.b can therefore add `is_editable` and the editor style without a breaking
change. They are not present in M9.a: a setting that
does nothing would be a lie.

### The view

```rust
/// A place in a document that does not depend on the width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DocumentPosition {
    /// The logical line, from 0.
    pub line: usize,
    /// Byte offset in [`Document::line_text`]. Cell selections can end at
    /// any UTF-8 character boundary. Cursors use original grapheme boundaries.
    /// The text's length means after its last character.
    pub offset: usize,
}

/// A cell in the laid-out rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DocumentCell {
    /// The row, from 0 at the top of the document.
    pub row: usize,
    /// The column in cells, from 0 at the left edge of the document.
    pub column: u32,
}

/// A document being read: its content, cursor and scroll position. `Debug`
/// shows counts and positions and no text.
#[derive(Clone)]
pub struct DocumentState { /* private */ }

impl DocumentState {
    /// Starts at the top of `document`.
    pub fn new(document: Document, settings: DocumentSettings) -> Self;

    /// What is being shown.
    pub const fn document(&self) -> &Document;
    /// How the view behaves.
    pub const fn settings(&self) -> &DocumentSettings;

    /// Shows other content. The cursor and scroll position stay where they
    /// are, moved back only as far as the new content requires.
    pub fn replace_document(&mut self, document: Document);

    /// Lays the document out for a view of `size`, records its height as the
    /// page size, and brings the cursor into view. Drawing does this. A host
    /// that uses only lines calls it before it handles keys. The same
    /// arguments again cost nothing.
    pub fn lay_out(&mut self, size: Size, theme: &Theme);

    /// The rows inside a view of `size`, cut to it on both sides. Fewer rows
    /// than its height when the document ends first. This is exactly what
    /// [`DocumentView`] draws.
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;

    /// Every row of the last layout.
    pub fn rows(&self) -> &[DocumentRow];
    /// The cell shown at the top left of the view.
    pub const fn scroll_offset(&self) -> DocumentCell;
    /// The text between two cells of the last layout, both included, as
    /// positions for [`Document::source_text`].
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition>;
    /// The document as something text can be selected in.
    #[cfg(feature = "mouse")]
    pub fn to_surface_mut(&mut self) -> DocumentSurface<'_>;

    /// Where the cursor is. `None` without a cursor.
    pub const fn cursor(&self) -> Option<DocumentPosition>;
    /// The cell the cursor is on in the last layout.
    pub fn cursor_cell(&self) -> Option<DocumentCell>;
    /// Where to put the terminal's cursor when the view is drawn in `area`.
    /// `None` without a cursor, or when its cell is not visible.
    pub fn cursor_screen_position(&self, area: Rect) -> Option<Position>;

    /// Lets sideways scrolling follow `column` instead of the cursor, for as
    /// long as it is `Some`. For a selection whose moving end is elsewhere.
    pub const fn follow_column(&mut self, column: Option<u32>);

    /// Moves the cursor, or scrolls when there is none.
    pub fn apply(&mut self, motion: DocumentMotion) -> DocumentOutcome;
    /// Handles the keys in the table below and ignores every other.
    pub fn handle_key(&mut self, key: &KeyEvent) -> DocumentOutcome;

    /// Scrolls by `rows`, negative toward the start, and returns the rows
    /// moved. A cursor that would leave the view moves to its nearest row.
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    /// Shows the first row, with the cursor on it.
    pub fn scroll_to_start(&mut self);
    /// Shows the last row, with the cursor on it.
    pub fn scroll_to_end(&mut self);
    /// The height given to the last layout. 0 before the first.
    pub fn page_rows(&self) -> u16;

    /// The whitespace-delimited token under the cursor, trimmed as
    /// [`token_at`] trims it. A token broken over two rows is whole, and so
    /// is one in a table cell that was cut.
    pub fn token_under_cursor(&self) -> Option<&str>;
    /// What the token under the cursor names.
    pub fn target_under_cursor(&self, path_style: PathStyle) -> Option<Target>;
}

/// Draws a [`DocumentState`]. Made by [`DocumentState::to_widget_mut`].
/// `Debug` shows what the state's does.
#[derive(Debug)]
pub struct DocumentView<'a> { /* private */ }

impl DocumentState {
    /// The view, drawn with `theme`. Drawing keeps the layout it made.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> DocumentView<'a>;
}

impl Widget for DocumentView<'_> {
    // Calls `lay_out` with the area's size, then draws `to_lines`.
}
```

Drawing order in an app:

```rust
frame.render_widget(state.to_widget_mut(&theme), area);
if let Some(position) = state.cursor_screen_position(area) {
    frame.set_cursor_position(position);
}
```

A host with no frame calls `state.lay_out(size, &theme)` and then
`state.to_lines(size, &theme)`. The first call is what records the page size,
so Page Down moves by the host's own height. `to_lines` alone gives the same
rows but keeps nothing, because it takes `&self`.

A size with no cells gives no rows and forgets nothing: the cursor and the
first line in view are positions in the text, and the next real size shows
them again.

If a resize hides a table header, look up a target in the logical text
of the character now under the cursor. If that cell has no text there is
no target. Keep the saved position for when the header returns. A cut
value still names the whole file. Before layout the saved logical
position determines the token.

`target_under_cursor` and `token_under_cursor` arrive with `target` in
`m9a-document-open`. Everything else here is `m9a-document-view`.

### Moving

```rust
/// A movement in a document. Counts of 0 move nothing.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentMotion {
    /// Toward the start by rows.
    Up(u16),
    /// Toward the end by rows.
    Down(u16),
    /// Left by characters, or by cells when there is no cursor.
    Left(u16),
    /// Right by characters, or by cells when there is no cursor.
    Right(u16),
    /// To the start of a later word.
    WordForward(u16),
    /// To the start of an earlier word.
    WordBack(u16),
    /// Up by half the view, at least one row.
    HalfPageUp,
    /// Down by half the view, at least one row.
    HalfPageDown,
    /// Up by the view's height.
    PageUp,
    /// Down by the view's height.
    PageDown,
    /// To the first character of the first row.
    Start,
    /// To the first character of the last row.
    End,
    /// To the first character of the row.
    RowStart,
    /// To the last character of the row.
    RowEnd,
}

/// What a document did with a key or a motion.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentOutcome {
    /// Not for this view. The app handles it.
    Ignored,
    /// Handled. There is nothing for the app to do.
    Consumed,
}
```

With a cursor:

- The cursor stands on a character of the text, or after the last one of a row
  that does not wrap when the view has a cell for it. It never stands on a cell the layout added, or inside a
  wide character, except on a `---` rule: a line with no text that it stops on,
  though the layout added all it draws. It steps over the tab between two table
  cells.
- A cursor on a space the wrap dropped is shown on the first character of the
  next row and keeps its place in the text.
- Rows without text of their own (the borders of a table, and a row that holds
  only a wrapped `Header:` label or a lone backtick) are passed over. When
  the cursor's row is brought into view, the borders next to it come along if
  there is room.
- `Left` and `Right` stop at the ends of the row. `Up` and `Down` keep the
  column the reader last chose, so passing a short row does not lose it.
- A word starts at a character that follows whitespace or starts a logical
  line. `WordForward` and `WordBack` cross rows. With no further word they go
  to the last character and to the start.
- A motion moves the cursor. The scroll position follows at the next layout,
  by the smallest distance that shows it.

Without a cursor, `Up`, `Down`, the pages, `Start` and `End` scroll by rows,
`Left` and `Right` by cells, and the word and row motions are `Ignored`. The
last page stays full: scrolling stops when the last row reaches the bottom.

Before the first layout there are no rows, and a motion does nothing.

The keys `handle_key` takes. They have no letters, so an app's own letters
never collide with them:

| Key | With a cursor | Without |
| --- | --- | --- |
| Up, Down | `Up(1)`, `Down(1)` | the same |
| Left, Right | `Left(1)`, `Right(1)` | `Ignored`, so an app may use them to go back |
| PageUp, PageDown | `PageUp`, `PageDown` | the same |
| Home, End | `RowStart`, `RowEnd` | `Start`, `End` |
| Ctrl+Home, Ctrl+End | `Start`, `End` | the same |
| Anything else, any other modifier, any release | `Ignored` | `Ignored` |

An app with its own key map, a vim grammar for one, turns its keys into
`DocumentMotion` and calls `apply`. Keys that leave the document are matched
by the app before it calls `handle_key`. Back and Home stay two different
answers because the document never sees either.

### Selecting text

A `ratatui_mouse::LineSurface` over the drawn rows must not be used here: it
would copy the plainer emoji and lose the spaces at each wrap. The `mouse`
feature has a surface that copies through the map instead:

```rust
/// A document or a log as something text can be selected in. Made by
/// [`DocumentState::to_surface_mut`] and [`LogState::to_surface_mut`].
/// `Debug` shows counts and no text.
#[cfg(feature = "mouse")]
pub struct DocumentSurface<'a> { /* private */ }

#[cfg(feature = "mouse")]
impl ratatui_mouse::SelectableSurface for DocumentSurface<'_> { /* below */ }
```

| Method | For a document |
| --- | --- |
| `origin`, `line_bounds` | The scroll offset, and every row of the last layout. A content line is a row. |
| `character_at` | All cells of the character: both of a wide one, every space of a tab. The cell itself where there is no text. |
| `word_at` | The word in the line's text, over as many rows as it takes. `None` on a cell without text. |
| `line_at` | Every row of the logical line |
| `text` | `source_text(positions_between(..))`, with what the trait asks of every surface: lines joined with `\n`, and trailing blanks of each line and trailing line breaks dropped |
| `scroll_by` | `scroll_by` of the state |
| `pane_request` | `None` |

PX99 narrows PX21 to the same logical source range. Order the endpoints
before deciding which lines it covers. In a stack with records the header
has no row of its own. Even a drag across the whole stack therefore starts
with the first record. A range from preceding text into the body passes
through the header once. A grid header and the header of a table without
records have their own rows. A triple click takes just the logical record
at that row, through every wrap. These rules apply in either direction.

An app without a mouse copies the same way: `positions_between` for its two
cells, then `source_text`, which drops nothing.

A log's surface numbers its rows from the first line the log held, so a
selection stays on its text when old lines go. If each selected row is
now above the first retained row, the range copies nothing. If part
remains, copy only that part. Drop points when a fresh layout renumbers
the rows after a width or theme change, or after `replace_lines`.

These are test cases, with the exact result. Rows and columns count from 0,
and `[family]` is the man, woman and girl joined by U+200D, 18 bytes.

| Source | Width | Drawn | From, to | `text` returns |
| --- | --- | --- | --- | --- |
| `one two  three`, two spaces before `three` | 8 | `one two` / `three` | 0:0, 1:4 | `one two  three` |
| The same | 8 | | 0:7, 1:4 | `three` |
| `a` U+200B `b` | 10 | `ab` | 0:0, 0:0 | `a` U+200B |
| U+200B `a` | 10 | `a` | 0:0, 0:0 | U+200B `a` |
| `from_lines`: `e` in red, U+0301 `x` in blue | 10 | `éx`, the `é` red | 0:0, 0:0 | `e` U+0301 |
| `from_lines`: man U+200D in red, woman in blue | 10 | The man, red | 0:1, 0:1 | man U+200D woman |
| `a` tab `b` | 10 | `a`, three spaces, `b` | 0:2, 0:4 | tab `b` |
| `ab` tab `cd` | 4 | `ab` / `cd` | 0:1, 1:0 | `b` tab `c` |
| `x[family]y` | 10 | `x`, the man, `y` | 0:0, 0:1 | `x[family]` |
| The same | 10 | | 0:2, 0:3 | `[family]y` |
| `ab [family] cd` | 4 | `ab` / the man / `cd` | 0:1, 1:0 | `b [family]` |
| U+2764 U+FE0F `a` escape `b` | 10 | U+2764 `a b` | the row | The source |
| `a`, two spaces, CR LF, CR LF, `b` | 10 | `a` / blank / `b` | 0:0, 2:0 | `a` LF LF `b`. `source_text` returns the source. |
| `see https://example.com/a/b now` | 12 | `see` / `https://exam` / `ple.com/a/b` / `now` | the word at 2:3 | `https://example.com/a/b` |

The same for markdown:

| Markdown | Width | From, to | `text` returns |
| --- | --- | --- | --- |
| `- alpha` / `- beta` | 20 | all | `• alpha` LF `• beta` |
| The same | 20 | 0:2, 1:5 | `alpha` LF `• beta` |
| `- a` / `  - b` | 20 | all | `• a` LF `  • b` |
| `- [x] done` | 20 | all | `• [x] done` |
| `3. one two three` | 10 | all | `3. one two three` |
| The same, from the indent of its second row | 10 | 1:0, 1:7 | `three` |
| `> one two three` | 9 | all | `one two three` |
| The same, the bar alone | 9 | 0:0, 0:0 | nothing |
| A code block of `fn a() {`, a blank line and `}` | 20 | all | `fn a() {` LF LF `}` |
| `a **b** c`, a blank line, `d` | 20 | all | `a b c` LF LF `d` |
| `` use `x y` now ``, drawn with `NoColor` | 20 | all | `use x y now` |
| A table: `File`, `Status`, then `a.rs`, `done` | 30 | all | `File` tab `Status` LF `a.rs` tab `done` |
| The same, from the line under the header | 30 | 2:0, 4:16 | `a.rs` tab `done` |
| The same, stacked | 8 | all displayed rows, or the single record | `a.rs` tab `done` |
| The same, stacked | 8 | just `File:` | nothing |
| The same after a paragraph `intro` and one blank line | 8 | from the start through the last value | `intro` LF LF `File` tab `Status` LF `a.rs` tab `done` |
| Only the header of this table, no records | 8 | all | `File` tab `Status` |
| A record with an empty first cell followed by `done` | 8, 14, 60 | the whole record | tab `done` |
| The File and Status grid, one border row | 30 | 0:0, 0:16 | nothing |
| A table of one column: `File`, then `src/version.rs`, drawn as `src/ver…` | 12 | 3:0, 3:11 | `src/version.rs` |
| The same, the `…` alone | 12 | 3:9, 3:9 | `sion.rs` |

### The layout cache

Rendering markdown and wrapping happen once for each combination of content,
width, theme and settings, and are kept in the state. A redraw at the same
width, a motion and a scroll reuse them. A new height reuses them too. A unit
test counts layouts to prove it.

### Markdown

```rust
/// How markdown is rendered.
#[non_exhaustive]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownSettings {
    /// Writes a link's address after its text, in parentheses, unless the
    /// text is the address. Default: `false`.
    pub has_link_addresses: bool,
}

/// Markdown as styled rows no wider than `width`.
///
/// The same as `Document::from_markdown(..).to_lines(..)`, for output that
/// needs no document.
pub fn markdown_to_lines(
    markdown: &str,
    width: WidthLimit,
    theme: &Theme,
    settings: &MarkdownSettings,
) -> Vec<Line<'static>>;
```

CommonMark plus tables, strikethrough and task lists.

| Element | Drawn as | Style |
| --- | --- | --- |
| Heading 1 | Its text, a blank row before and after | `Heading`, underlined |
| Heading 2 | The same | `Heading` |
| Heading 3 to 6 | The same | `Accent`, bold and italic |
| Paragraph | Wrapped, then a blank row. No blank row inside a list. | the terminal's own |
| Strong, emphasis, strikethrough | Its text | bold, italic, crossed out, added to what surrounds it |
| Inline code | Its text, with its backticks when the palette is `NoColor` | `Info` |
| Code block | Each line indented by two cells, blank lines kept. Preformatted. | `Info` |
| Unordered item | `• ` and its text, two more cells per level | the marker is `Muted` |
| Ordered item | `3. ` counting from the list's own start | the marker is `Muted` |
| Task item | `[x] ` or `[ ] ` after the marker | the marker is `Muted` |
| Block quote | `│ ` before every row, once per level | the bar is `Muted` |
| Link | Its text, and its address when the setting asks | `Accent`, underlined |
| Image | Its alternative text | `Muted` |
| Rule | `─` across the width, or three with `Natural` | `Muted` |
| Table | See below | the border is `Muted`, the header is `Heading` |
| Soft break, hard break | A space, a new row | |
| Raw HTML | Not drawn. The rustdoc says so. | |

At most 32 levels of quotes and lists are drawn. Deeper ones are drawn at
level 32, with their text and markers. A heading that starts a quote or a list
item adds no blank row before it.

No meaning rests on color alone: headings differ by modifier, links are
underlined, and code is indented or keeps its backticks.

Tables:

- A border of single lines, a header row, a line under it, one row per table
  row. A cell is one row of plain text: inline styles inside it are dropped.
- Natural column widths are the widest cell of each column by `cell_width`.
  When the table does not fit, `allocate_column_widths` shares out what is
  left after borders and padding, and cells are cut with `truncate_to_width`.
- Alignment follows the source: left, center, right. Center puts the odd cell
  on the right.
- A width too small for one cell per column turns each body row into
  `Header: value` lines, wrapped, with a blank row between them. No row is
  ever wider than the limit. The header in a label is cut to 32 cells with
  `truncate_to_width`, and then to 256 bytes after the last whole grapheme
  cluster that fits, ending with `…`.
- A cell that a row does not have is blank in the grid, has no line when the
  table is stacked and adds no tab to the line's text.

**Glyphs.** This crate draws `─ │ ┌ ┐ └ ┘ ├ ┤ ┬ ┴ ┼ • …`. All thirteen
measured one cell in every configuration by `m4-style`. Check each with
`find_unmeasured_glyph`. Any replacement needs the same evidence.

### Logs

```rust
/// How a [`LogState`] behaves.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSettings {
    /// The most lines kept. The oldest go first. Default: 10,000.
    pub max_lines: usize,
    /// What happens to a wide line. Default: `Wrap`.
    pub overflow: LineOverflow,
}

impl Default for LogSettings { /* the defaults above */ }

/// A log that shows its newest lines until the reader scrolls away. `Debug`
/// shows counts and no text.
#[derive(Clone)]
pub struct LogState { /* private */ }

impl LogState {
    /// An empty log that follows its end.
    pub fn new(settings: LogSettings) -> Self;

    /// Adds a line at the end.
    pub fn push_line(&mut self, line: impl Into<Line<'static>>);
    /// Shows these lines instead, for a log that was read again. Whether it
    /// follows, and otherwise the first line in view, stay as they were.
    pub fn replace_lines<L: Into<Line<'static>>>(&mut self, lines: impl IntoIterator<Item = L>);
    /// Removes every line and follows again.
    pub fn clear(&mut self);

    /// How many lines are kept.
    pub fn num_lines(&self) -> usize;
    /// Whether no line is kept.
    pub fn is_empty(&self) -> bool;
    /// Whether the view stays at the end as lines arrive.
    pub const fn is_following(&self) -> bool;

    /// Lays the log out for a view of `size` and records its height as the
    /// page size. Drawing does this, and a host that uses only lines calls it.
    pub fn lay_out(&mut self, size: Size, theme: &Theme);
    /// The rows inside a view of `size`: exactly what [`LogView`] draws.
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    /// Every row of the last layout.
    pub fn rows(&self) -> &[DocumentRow];
    /// The cell shown at the top left of the view.
    pub const fn scroll_offset(&self) -> DocumentCell;
    /// The same as [`DocumentState::positions_between`]. Lines are counted
    /// from the oldest one kept.
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition>;
    /// The same as [`Document::source_text`].
    pub fn source_text(&self, range: Range<DocumentPosition>) -> Cow<'_, str>;
    /// The log as something text can be selected in.
    #[cfg(feature = "mouse")]
    pub fn to_surface_mut(&mut self) -> DocumentSurface<'_>;

    /// Up, Down, PageUp, PageDown, Home and End. Every other key is ignored.
    pub fn handle_key(&mut self, key: &KeyEvent) -> LogOutcome;
    /// Scrolls by `rows` and returns the rows moved. Moving up stops
    /// following. Reaching the last row starts it again.
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    /// Scrolls sideways by `columns` cells, up to the widest row. Lines are
    /// wider than the view only with `LineOverflow::Scroll`.
    pub fn scroll_sideways(&mut self, columns: i32);
    /// Shows the first row and stops following, unless the log fits the view.
    pub fn scroll_to_start(&mut self);
    /// Shows the last row and follows.
    pub fn scroll_to_end(&mut self);
    /// The height given to the last layout. 0 before the first.
    pub fn page_rows(&self) -> u16;
}

/// What a log did with a key.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogOutcome {
    /// Not for the log. The app handles it.
    Ignored,
    /// Handled. There is nothing for the app to do.
    Consumed,
}

/// Draws a [`LogState`]. Made by [`LogState::to_widget_mut`].
#[derive(Debug)]
pub struct LogView<'a> { /* private */ }

impl LogState {
    /// The view, drawn with `theme`. Drawing keeps the layout it made.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> LogView<'a>;
}

impl Widget for LogView<'_> { /* the same way */ }
```

- **Following is a fact of its own**, never a scroll offset past the end. One
  row up from the end moves one row up, at once.
- **Lines arrive outside the draw.** The app pushes them, or replaces them
  after reading a file on its own schedule. Drawing reads nothing.
- When the oldest lines go while the reader is scrolled up, the text in view
  stays in view. If it is the text that goes, the oldest line left is shown.
- A log that fits the view does not scroll and keeps following.
- Offsets are `usize`, so a long log does not stop at 65,535 rows.
- Pushing a line wraps that line only.

Reading a log's end, for an app that shows a file:

```rust
/// How much of a file's end is read.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailSettings {
    /// Default: 262,144.
    pub max_bytes: u64,
    /// Default: 2,000.
    pub max_lines: usize,
}

impl Default for TailSettings { /* the defaults above */ }

/// The end of a text file. `Debug` shows the number of bytes and the two
/// flags.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct LogTail {
    /// Whole lines, except when one line is longer than `max_bytes`.
    pub text: String,
    /// Whether earlier content was left out.
    pub is_truncated: bool,
    /// Whether bytes that are not UTF-8 were replaced.
    pub is_lossy: bool,
}

impl LogTail {
    /// Reads the end of the file at `path`. An empty file gives empty text.
    ///
    /// # Errors
    ///
    /// [`DocumentError::NotAFile`] for anything but a regular file, which is
    /// checked before it is opened, and [`DocumentError::ReadLog`] when
    /// reading fails.
    pub fn read(path: &Path, settings: &TailSettings) -> Result<Self, DocumentError>;

    /// The end of `bytes`. `has_earlier_content` says that they start in the
    /// middle of a file, so a first partial line, or the rest of a broken
    /// character, is dropped.
    pub fn from_bytes(bytes: &[u8], has_earlier_content: bool, settings: &TailSettings) -> Self;
}
```

`read` is a thin shell around `from_bytes`: metadata, seek, one bounded read.
A header with the source or a version, and a filter by line, are the app's.

### Targets

```rust
/// What a token in a text names. `Debug` shows its kind, length and line.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// An `http` or `https` address.
    Url(String),
    /// A file or directory. Nothing has checked that it exists.
    Path(PathTarget),
}

/// A path, with the line a reference names. `Debug` shows its length and line.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathTarget {
    /// The path as written, without its line reference.
    pub path: PathBuf,
    /// The line, from 1.
    pub line: Option<u32>,
}

/// Which system's paths a text holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathStyle {
    /// `/` separates.
    Posix,
    /// `\` and `/` separate, and a path may start with a drive.
    Windows,
}

impl PathStyle {
    /// The style of the system this was built for.
    pub const fn native() -> Self;
}

impl Target {
    /// Reads a token. `None` for a word that is neither a URL nor like a
    /// path.
    pub fn from_token(token: &str, path_style: PathStyle) -> Option<Self>;

    /// The same target with a relative path joined to `base_directory`.
    #[must_use]
    pub fn resolved_against(self, base_directory: &Path) -> Self;
}

/// The token in `line` that covers `column`, in cells, without the
/// punctuation around it. `None` on whitespace or past the end.
pub fn token_at(line: &str, column: u32) -> Option<&str>;

/// The addresses in `text`, in order, each once.
pub fn find_urls(text: &str) -> Vec<&str>;
```

- A token runs between whitespace. Leading `` ` ( [ < " ' * `` and trailing
  `` ` ) ] > " ' , ; . * `` are dropped, and so is a lone `:` at the end. A
  colon with a line reference stays.
- A URL starts with `http://` or `https://` and runs to whitespace or one of
  `< > ( ) [ ] { } | \ ^`. Trailing `. , ; : ! ? " ' » …` and a backtick are
  dropped.
- Any other `scheme://` is not a target, so an address in a text cannot start
  the handler of another scheme. A path can still name a program, and
  `SystemOpener` runs one: a macOS `.app` or a Windows `.exe`, for example.
- A path holds a `.` or a `/`, or a `\` in the Windows style.
- Line references: `:12`, `:L12`, `:L1-L6` (the first), `:12:5`, `:12-20`,
  `:12:5-9` and `:12:5-13:1`.
  A column, or a range of columns, is read and dropped, so `file.rs:12:5` is line 12 of `file.rs`.
  Line 0 becomes 1. In the Windows style the
  colon of `C:\` is never a reference.
- A path with spaces is not recognized, and the docs say so.

### Opening

```rust
/// Opens what a target names. An app adds its own way, such as a new tab in
/// its terminal, by implementing this.
pub trait Opener {
    /// Opens `target` without taking over this terminal.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Unsupported`] when this opener cannot open that kind
    /// of target, and [`DocumentError::Open`] or
    /// [`DocumentError::CommandFailed`] when trying failed.
    fn open(&self, target: &Target) -> Result<(), DocumentError>;
}

/// The program the system uses for the file or address. A line is ignored.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemOpener;

/// Shows a file in the system's file manager. An address is unsupported.
#[derive(Debug, Clone, Copy, Default)]
pub struct RevealOpener;

/// Opens a file in an editor in a new tmux window. An address is unsupported.
///
/// The window starts in the app's own directory. For use inside tmux: the app
/// checks that before it chooses this opener.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxWindowOpener { /* private */ }

impl TmuxWindowOpener {
    /// Opens files with `editor`.
    pub const fn new(editor: EditorCommand) -> Self;
}

/// Runs a command line the app builds from the target.
pub struct CommandOpener<F> { /* private */ }

impl<F: Fn(&Target) -> CommandLine> CommandOpener<F> {
    /// `to_command_line` is called once for each target opened.
    pub const fn new(to_command_line: F) -> Self;
}

impl Opener for SystemOpener { /* ... */ }
impl Opener for RevealOpener { /* ... */ }
impl Opener for TmuxWindowOpener { /* ... */ }
impl<F: Fn(&Target) -> CommandLine> Opener for CommandOpener<F> { /* ... */ }

/// A program and its arguments. Building one runs nothing. `Debug` shows the
/// program and the number of arguments.
#[derive(Clone, PartialEq, Eq)]
pub struct CommandLine {
    /// The program, found through `PATH` unless it is a path.
    pub program: OsString,
    /// Each argument, unquoted.
    pub arguments: Vec<OsString>,
}

impl CommandLine {
    /// A command line of a program and its arguments.
    pub fn new<A: Into<OsString>>(
        program: impl Into<OsString>,
        arguments: impl IntoIterator<Item = A>,
    ) -> Self;

    /// An editor in a new tmux window, started in the app's own directory. The
    /// editor looks for a relative `path` in that directory too.
    pub fn from_tmux_window(editor: &EditorCommand, path: &Path, line: Option<u32>) -> Self;

    /// Runs it with no input or output, and waits for it to end.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Open`] when it did not start, and
    /// [`DocumentError::CommandFailed`] when it reported a failure.
    pub fn run(&self) -> Result<(), DocumentError>;
}

/// A terminal editor and its fixed arguments. `Debug` shows the program and
/// the number of arguments.
#[derive(Clone, PartialEq, Eq)]
pub struct EditorCommand { /* private */ }

impl EditorCommand {
    /// An editor that takes a line as `+12`, as vi, vim, nvim, nano, emacs
    /// and micro do.
    pub fn new(program: impl Into<OsString>) -> Self;

    /// The first of the two values that is not blank, split at whitespace.
    /// Pass the values of `VISUAL` and `EDITOR`.
    pub fn from_environment_values(visual: Option<&str>, editor: Option<&str>) -> Option<Self>;

    /// Adds a fixed argument.
    #[must_use]
    pub fn with_argument(self, argument: impl Into<OsString>) -> Self;

    /// Never passes a line, for an editor that does not take `+12`.
    #[must_use]
    pub fn without_line_argument(self) -> Self;

    /// The editor on `path`, at `line`. A path that starts with `-` or `+` gets
    /// `./` in front: an editor would read it as an option or as a command to
    /// run, and the path comes from text on screen.
    pub fn to_command_line(&self, path: &Path, line: Option<u32>) -> CommandLine;
}

/// The systems whose commands this crate knows.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform { MacOs, Linux, Windows }

impl Platform {
    /// The system this was built for. Any other Unix counts as Linux.
    pub const fn current() -> Self;
}

/// How a file is revealed. `Debug` shows the kind and no path.
#[derive(Clone, PartialEq, Eq)]
pub enum RevealAction {
    /// Run this. Its exit status says nothing on Windows.
    Run(CommandLine),
    /// Open this directory with the system handler.
    OpenDirectory(PathBuf),
}

impl RevealAction {
    /// How `platform` reveals `path`.
    pub fn from_path(platform: Platform, path: &Path) -> Self;
}

/// Whether the bytes at the start of a file look like text: a byte order
/// mark, or no zero byte.
pub fn is_probably_text(bytes: &[u8]) -> bool;

/// Whether an editor should open `path`. A missing, empty or unreadable file
/// counts as text, and a directory does not. Reads at most 8 KiB.
pub fn is_text_file(path: &Path) -> bool;
```

The command lines, as pure functions a test on any platform can call:

| Action | macOS | Linux | Windows |
| --- | --- | --- | --- |
| System handler | Built by the `open` crate | The same | The same |
| Reveal a file | `open`, `-R`, the path | The parent directory with the system handler, which `RevealOpener` gives it only when it is a directory | `explorer.exe`, `/select,`, the path with `\` as its only separator |
| Reveal a directory with no parent | The directory with the system handler | The same | The same |
| Editor in tmux | `tmux`, `new-window`, `--`, the editor, its arguments, `+12`, the path | The same | None: use another opener |

On Windows the reveal command is built but not run: revealing is held, and
`RevealOpener` returns `Unsupported` there. On macOS a relative path gets `./`
in front.

- `SystemOpener` hands an address or path to the `open` crate, which chooses
  its launcher and protects a path that looks like an option. On macOS that
  call waits for the launcher. Elsewhere it watches for a failure for up to a
  quarter of a second for each launcher it tries, and a thread of the `open`
  crate collects the launcher later. An app that cannot spare the pause calls it
  from a task. The rustdoc says all of this.
- A relative path gets `./` in front before `SystemOpener` hands it over,
  because a name such as `mailto:a@b.com` is also an address.
- tmux gets the editor and each argument separately, so it starts the editor
  directly and no shell reads the path. One thing tmux itself would read is
  escaped: a `;` that ends an argument.
- A line reaches the file only through an editor that takes one, which is what
  `EditorCommand` builds. The system handler opens the file at its start.
- `CommandLine::run` waits for the launcher, not for what it opened. Standard
  input, output and error are closed off from the app's screen.
- An app that prepares something first (a file lock tied to the editor's
  shell, a tab in its own terminal) builds the whole command line itself and
  uses `CommandOpener`, or implements `Opener`.
- Choosing between an editor and the system handler is the app's: usually
  `is_text_file` for a path, and the system handler for everything else.
- An app resolves a relative path with `Target::resolved_against` before it
  opens one. An opener does not guess a base directory.
- The openers work on three platforms, except `RevealOpener`, which is held on
  Windows. Which systems an app supports is still
  that app's own statement, and adopting this crate changes none.

### Errors

```rust
/// Why reading or opening failed.
#[non_exhaustive]
#[derive(Debug)]
pub enum DocumentError {
    /// The end of a log could not be read.
    ReadLog { path: PathBuf, source: std::io::Error },
    /// The path is a directory, a pipe or a device.
    NotAFile { path: PathBuf },
    /// Nothing could be started to open the target.
    Open { program: Option<OsString>, source: std::io::Error },
    /// The command ran and reported a failure.
    CommandFailed { program: OsString, status: std::process::ExitStatus },
    /// This opener cannot do that.
    Unsupported { what: &'static str },
}

impl std::fmt::Display for DocumentError { /* one sentence */ }
impl std::error::Error for DocumentError { /* `source` where there is one */ }
```

An error names a program or the log file the app asked for, and never a
target, an argument or a line of text. The `open` crate writes its whole
command, target included, into its error text, so `SystemOpener` keeps that
error's kind and system code and drops the text.

Laying out, moving, scrolling, copying and parsing cannot fail. Odd input has a
defined result: a view with no cells draws nothing, a wide character at the
edge of a sideways-scrolled view draws as a space, and markdown that is not
well formed renders as the parser reads it.

### What `Debug` shows

A document or a log may hold anything, and a debug line ends up in a file. So
no `Debug` output, and no error, holds text that came from one:

| Type | Shows |
| --- | --- |
| `Document`, `DocumentRow`, `DocumentState`, `DocumentView`, `LogState`, `LogView`, `DocumentSurface` | Numbers of lines, rows, cells and bytes, positions, and whether a log follows |
| `LogTail` | The number of bytes, `is_truncated`, `is_lossy` |
| `Target`, `PathTarget`, `RevealAction` | The kind, the number of bytes, the line |
| `CommandLine`, `EditorCommand`, `TmuxWindowOpener` | The program and the number of arguments |

A test makes each type from text that holds a marker, formats it with `{:?}`
and `{:#?}`, and finds no marker. The same test covers each error with
`Display`, `Debug` and its sources, after a failed launch with the marker in
the target.

## Editing (provisional)

The [survey](#survey-result) took no upstream crate, so the buffer is this
crate's own. This section is detailed so that M9.a leaves room for it and so
that its plan can be written.

### What is added

```rust
/// Which keys an editable document follows.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorStyle {
    /// Typing inserts. Commands are chords.
    #[default]
    Nano,
    /// A normal mode for commands and an insert mode for typing.
    Vim,
}

/// The mode of an editable document.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    /// Keys are commands. Vim style only.
    Normal,
    /// Keys are text. Always, in nano style.
    Insert,
}

pub struct DocumentSettings {
    // The fields of M9.a, and:
    /// Whether keys and pastes may change the text. Default: `false`.
    pub is_editable: bool,
    /// The keys, when it is editable. Default: `Nano`.
    pub editor_style: EditorStyle,
    /// How many undo steps are kept. Default: 1,000.
    pub max_undo_steps: usize,
}

/// What a document did with a key, a motion or a paste.
pub enum DocumentOutcome {
    // The variants of M9.a, and:
    /// The text changed.
    Edited,
    /// The mode changed.
    ModeChanged(EditorMode),
    /// The reader asked to save. Nothing was written.
    SaveRequested,
    /// The reader asked to leave.
    CancelRequested {
        /// Whether there are changes since the last save.
        is_dirty: bool,
    },
}

impl DocumentState {
    /// Handles a whole paste. `Ignored` when the document is read-only.
    pub fn handle_paste(&mut self, text: &str) -> DocumentOutcome;
    /// The whole text, with its own line endings.
    pub fn text(&self) -> Option<Cow<'_, str>>;
    /// Whether the text differs from what was last saved.
    pub fn is_dirty(&self) -> bool;
    /// Records that the app saved the current text.
    pub fn mark_saved(&mut self);
    /// The mode. `None` when the document is read-only.
    pub fn mode(&self) -> Option<EditorMode>;
    /// Moves the cursor, for a click. `Ignored` without a cursor.
    pub fn move_cursor_to(&mut self, cell: DocumentCell) -> DocumentOutcome;
    /// Takes back the last step. `Ignored` when there is none.
    pub fn undo(&mut self) -> DocumentOutcome;
    /// Repeats the last step taken back.
    pub fn redo(&mut self) -> DocumentOutcome;
}

/// The keys to show in a hint line, with what each does.
pub const fn editor_hints(style: EditorStyle, mode: EditorMode) -> &'static [(&'static str, &'static str)];
```

`mode()` and `editor_hints` give an app what it needs for a status line. The
crate draws none.

### Rules

- **Only plain text is edited.** `is_editable` has no effect on a document
  from `from_lines` or `from_markdown`, and `mode()` says `None` for them. To
  edit markdown, an app shows its source with `from_text`.
- **Nothing changes that was not edited.** `text()` right after `from_text`
  is byte for byte the same: mixed endings, tabs, a byte order mark, trailing
  spaces and a missing final newline included.
- **Each line keeps its own ending.** A new line takes the ending of the line
  it was split from, or of the nearest earlier line that has one, or a line
  feed.
- **Read-only means read-only.** With `is_editable` off, every key that would
  edit is `Ignored`, and every motion works as in M9.a.
- **The app saves.** `SaveRequested` writes nothing. The app writes `text()`
  and calls `mark_saved`. There is no helper that writes files: an app's
  locks, permissions and replace rules are its own.
- **Editing works on whole characters.** Backspace and Delete take a whole
  grapheme cluster, a joined family included, and undo brings all of it back.
- **Dirty means different**, not touched: undoing back to the saved text makes
  the document clean again.
- **A paste is text.** Its line breaks become the document's, other control
  characters except tabs are dropped, it is one undo step, and in normal mode
  it is inserted too, never read as commands. Where Windows delivers a paste
  as single keys, it arrives as typing.
- **One undo step** is a run of typing or of deleting with no motion between,
  or one command. There is no clock in it.
  `mark_saved` ends the step. `o` and `O` answer `Edited`, and the typing after
  them is the same step. Consecutive Ctrl+K cuts are put back together, and each
  is a step of its own.
- **Laying out after an edit** touches the edited logical line only.
- **An editable view** is laid out one cell narrower than it is, when it is wider
  than two cells, so the cursor has a cell after the last character. White space
  that a wrap dropped is reached at the end of the row before.
- **While typing, the cursor may stand after the last character.** End and
  Ctrl+End go there, and Left and Right go over line ends. A text that is empty
  or ends with a line ending has one empty line more while it is editable, in
  `document()` too, so the cursor can stand there.
- `is_editable` includes a cursor, whatever `has_cursor` says.
- `replace_document` starts over: saved, no undo steps, normal mode in vim style.
- A command of the table with nothing to do is `Consumed`. `undo()` and `redo()`
  called by the app are `Ignored` then.
- A byte order mark stays the first thing in the text. No edit goes before it.
- A letter after `d` or `g` that makes no command with it is dropped, not run by
  itself. `dd` on the last line takes the line ending before it. Counts work for
  motions, `x` and `dd`.
- Holding the key for Save or Leave asks once.
- In tmux, a key within its escape time after an Esc arrives as Alt with that
  key. On Windows a paste shorter than eight characters arrives as single keys,
  which are commands in normal mode.

### Keys

Motions are those of `command::motion`, with counts in normal mode. Chords and
the Option key are decoded by `command::keys`, so they behave alike in every
first-class terminal.

| Action | Nano | Vim, normal mode |
| --- | --- | --- |
| Characters, rows | Arrows | `h` `j` `k` `l`, arrows |
| Words | Alt+Left, Alt+Right | `w` `b` `e` |
| Ends of the row | Home, End, Ctrl+A, Ctrl+E | `0` `^` `$` |
| Half a page | | Ctrl+D, Ctrl+U |
| A page | PageUp, PageDown, Ctrl+Y, Ctrl+V | PageUp, PageDown |
| Ends of the document | Ctrl+Home, Ctrl+End | `gg` `G` |
| Start typing | always | `i` `a` `I` `A` `o` `O` |
| Stop typing | | Esc |
| Delete | Backspace, Delete, Ctrl+D | `x`, `dd` |
| Cut a line, put it back | Ctrl+K, Ctrl+U | |
| Undo, redo | Ctrl+Z, Ctrl+R | `u`, Ctrl+R |
| Save | Ctrl+O, Ctrl+S | Ctrl+S |
| Leave | Ctrl+X | Esc with nothing pending |

`document_lab` presses every key of this table in each configuration. A key
that one of them does not deliver leaves the table through a change to this
spec, and is never kept with a note. nano's own Alt+U and Alt+E left it that
way: Option with a letter does not arrive as Alt on macOS. Ctrl with an arrow
switches desktops there.

Insert mode in vim style takes arrows, Home, End, Backspace, Delete, Enter and
Tab. A key that is in no table is `Ignored`, in normal mode too, so an app's
own chords still reach it. An Esc is acted on at once: crossterm has already
decided that it is not the start of a longer key.

### Files

| File | Holds |
| --- | --- |
| `document/edit/mod.rs` | `EditorStyle`, `EditorMode`, the entry from `handle_key` |
| `document/edit/buffer.rs` | Lines with their endings, insert and delete by position. Private. |
| `document/edit/history.rs` | Undo steps and the saved state. Private. |
| `document/edit/nano.rs` | The nano table |
| `document/edit/vim.rs` | Pending counts and operators, and the vim table |
| `document/edit/hints.rs` | `editor_hints` |
| `document/motion/cursor/editing.rs` | Where a motion ends while typing. Private. |
| `document/state/editing.rs`, `document/state/editing/commands.rs` | What an edit does to the text, the cursor and the rows. Private. |
| `examples/document_lab.rs` | The lab. Its guard is `avandar-tui-term`, a development dependency. |

## Test plan

### Where the terminal comes in

**In M9.a this crate never writes to a terminal and never reads from one.** It
returns rows, takes key events as values, and starts other programs with their
input and output closed. Its two slices are therefore layers 1 and 2 of
[`../testing.md`](../testing.md), with layer 1 run on macOS, Linux and Windows,
because the openers and paths differ. What they rely on in a real terminal is
proved by others:

| Relied on | Proved by |
| --- | --- |
| Every glyph this crate draws is one cell, and the first person of a joined family is two, in all 13 configurations | The capability probe, in `m4-style`, before `m9a-document-view` starts |
| The rows hold those glyphs and portable text and nothing else | Layer 1 here |
| Arrows, Page Up, Page Down, Home and End, the last two with Ctrl too, arrive as the key events `handle_key` names | `widget_lab`, in `m10-keys`, layers 3 to 7: all of them are in its motion tables |
| A pointer drag becomes a range of cells | `mouse_lab`, which has passed. What a surface answers for the range is layer 1 here. |
| A document on a real screen inside an app | The adopting app's own terminal checks, first in `m9a-huckleberry-pager` and `m9a-dif-documents` |

The first slice of this crate that reads keys and pastes from a terminal is
`m9b-document-editing`, through its lab. It proves them in layers 3 to 7
before it lands.

### Layer 1

| Area | Proves |
| --- | --- |
| Drawn positions | A red U+0644 U+0627 followed by a blue X fills three cells with the X in the third. Inspect the cells, colors and source ranges directly with both one and two red spans. |
| Rows as lines | `DocumentView` and `LogView` draw the cells of `to_lines` and no others, for every size from 0 by 0 to 40 by 12. No row of `Document::to_lines` is wider than its limit, by `cell_width`. `Cells(0)` and a size without cells give no rows. |
| Natural | The rows of a text with tabs, escapes, a joined family, a variation selector, a zero-width space and mixed line endings are its lines byte for byte, and joined with those endings they are the source. |
| Copying | Every row of the two tables in [Selecting text](#selecting-text), through `DocumentSurface` and through `positions_between` with `source_text`. For generated texts at widths 2 to 30, the text between the first and last cell is the source, but for whitespace at either end. `character_at` from each cell of a wide character and of a tab. A surface with no rows. The rules every surface follows, as `ratatui-mouse` tests its own. |
| Layout | Wrapping at whitespace, a word longer than the row, continuation prefixes and one wider than the row, tabs at each offset, CJK at the last cell, a family drawn as its first person while `source()` keeps it. |
| Cache | One layout for any number of draws, motions and heights at one width. A new width, theme or document lays out again. |
| Cursor | Stays on its character through ten widths and back. Never inside a wide character or on an added cell. On a space the wrap dropped, and back at the next width. Over a table's borders. Clamped when content shrinks. Column kept past a short row. |
| Motions | Each row of the motion list, with counts, across wrapped rows, at both ends, in an empty document, before the first layout, with and without a cursor. |
| Page size | A host that calls `lay_out` and never draws gets Page Down by its own height, in documents and logs. |
| Settings | From outside the crate, each settings type is made from its default and every field is set. |
| Keys | Each row of the key table. A release, a letter and Alt with an arrow are `Ignored`. Left is `Ignored` without a cursor. |
| Scrolling | Smallest distance to the cursor, the last page full, `scroll_by` returning rows moved and carrying the cursor, `follow_column` winning over the cursor. |
| Markdown | Each row of the element table in all four palettes, nested lists and quotes, blank code lines, a rule, an unclosed fence. Styles compose and unwind. |
| Tables | Borders, each alignment, CJK cells, a cut cell, a table that does not fit, the stacked form, a row with missing cells. |
| Glyphs | `find_unmeasured_glyph` finds nothing in the crate's constants. |
| Log | Following through pushes, one row up from the end, resuming at the end, old lines dropped while reading and while following, replaced content that is the same and that is longer, more than 65,535 rows. A selection stays on its text while old lines go. |
| Tail | A cut inside a line and inside a character, a single line longer than the limit, line and byte limits, an empty file, a directory, a file that is not UTF-8. |
| Targets | Every line reference, both path styles, `C:\a.rs:12`, `\\server\share`, punctuation, other schemes, a column on each half of a wide character. |
| URLs | Brackets, trailing punctuation, repeats, order. |
| Openers | `RevealAction`, `CommandLine` and `EditorCommand` compared as values for all three platforms on every platform. A path with spaces, `#`, `'` and a final `;`. On each platform, the first command of the `open` crate names the target as data. Nothing is launched. |
| Command runs | `CommandLine::run` on the test program itself: success, a failure status, a program that does not exist. |
| Errors | Each variant's sentence and source. |
| Redaction | The marker test in [What `Debug` shows](#what-debug-shows). |

One more test, in the Linux container and on macOS where tmux is installed:
`from_tmux_window` runs in a private tmux server with a program that writes its
directory and its arguments to a file. The directory is the app's, not the
file's, and the arguments arrive unchanged for the paths in the opener row.
For adoption evidence require a working tmux and a run of the private
server test on Unix. A skipped case cannot establish argument fidelity.
Include native argument bytes in ATK-86.

On the Windows runner, `RevealOpener` returns `Unsupported` for a path.

### Layer 2 and features

`open/platform.rs` type-checks and lints for the Windows and Linux targets.
Feature checks: none, `markdown`, `mouse`, all.

### M9.b

Layers 1 and 2: read-only documents ignore every edit; each row of the key
table; each mode change; undo and redo to both ends and the dirty state on the
way; a paste of several lines in both styles; a joined family deleted and
brought back whole; `text()` unchanged for a set of awkward files; cursor
columns after edits among CJK and emoji.

Layers 3 to 7, in every configuration, with `document_lab`: each key of the
editing table pressed as a real key, in both styles; a paste of several lines
as one edit where a paste arrives whole; the text after each script; and a clean
exit, an error and a panic, each with its exit code and with no mode left on. In
Orca only the exit codes are checked: its command line cannot read the modes.
`term_lab` proves them there with the same guard.

The lab has a descriptor file, scenarios and key fixtures of its own.
`widget_lab` and its fixtures are not touched.

## How the apps adopt it

### dif: `m9a-dif-documents`

| In dif today (`AvandarLabs/avandar`, `apps/difit-wrapper`) | Becomes |
| --- | --- |
| `src/tui/markdown/` | `Document::from_markdown`. Deleted with its tests. |
| `src/tui/guide.rs`: cursor, scroll, word motions | A `DocumentState` for the guide and one for the test plan. The file path and reading it stay in dif, and `refresh` compares with `document().source()`. |
| `src/tui/draw.rs`, the markdown view | `DocumentView`, then `cursor_screen_position`. The hint for a missing file stays. |
| `src/tui/app/scroll.rs`, the guide's motions | dif's motions mapped to `DocumentMotion`. The wheel and the arrow keys keep moving the cursor by their own step, through `Up` and `Down`. |
| `src/tui/app/select/surfaces.rs`, `MarkdownSurface` | `DocumentSurface`. Deleted. |
| The selection column passed to the draw | `follow_column` |
| `src/tui/open_target.rs`: token and line reference | `target_under_cursor(PathStyle::native())` and `resolved_against` the repository |
| `src/tui/open_target.rs`: openers | `SystemOpener`, `CommandLine::from_tmux_window` inside dif's own `Opener`, because dif opens a file without a line at line 1, `is_text_file`. The new iTerm2 tab stays as dif's own `Opener`, for macOS outside tmux. |

What a dif user sees change, each with a test in dif:

- Quotes have a bar, and blank lines in code blocks stay.
- A table that is too wide gives narrow columns their space first.
- Moving past a short row keeps the column. The cursor passes over borders.
- A wrapped paragraph copies as one line, with its own spaces and emoji.
- A table copies as its cells with tabs between them and one line per row, also
  where the view cuts a cell. Code copies with its own indentation and blank
  lines and without the indent the view adds. dif copies the drawn borders and
  indent today.
- Drag in both directions across a table with one record and one with
  several. In the stack the drag starts on the body. A triple click takes
  a single record, including a leading tab for an empty first cell. A
  selected header contributes once and a generated label contributes nothing.
- `file.rs:12:5` opens line 12 in an editor that takes a line.
- A word or an address wider than the pane goes on in the next row, and opens
  whole from any of its rows. Code still scrolls sideways.
- Nested lists start on their own row, punctuation stays with its word where it
  fits, no empty row is added at the end, an image's text is muted, inline code
  shows its backticks when color is off, and a table with no room for a cell per
  column becomes `Header: value` rows.
- A triple click selects the logical line: the whole paragraph, or one table
  row, list item or line of code. An empty guide has no cursor.

dif gets openers that also work elsewhere. The systems dif supports stay what
they are.

### huckleberry-cli: `m9a-huckleberry-pager`

| In huckleberry-cli today (`jpsyx/huckleberry-cli`) | Becomes |
| --- | --- |
| `page` in `src/prompt/host.rs` | A `DocumentState` from `Document::from_text` with `has_cursor` off. The loop calls `lay_out` for the panel's size less its hint row, which also sets the page size, sends `to_lines`, and adds the hint. |
| Its keys | Left, `h`, `a`, `q`, Backspace and Enter go back and Esc goes Home, matched first. `j`, `k`, `w`, `s` map to `Down(1)` and `Up(1)`. The rest go to `handle_key`. |
| Help and hosted details as lines of text | Unchanged as input. The `markdown` feature stays off. |

Left never reaches the document, a resize wraps again, and the first line in
view is kept across it.

### brain: `m13-brain-documents`

| In brain today (`jpsyx/brain`) | Becomes |
| --- | --- |
| `src/tui/logs_view.rs` | `LogState` and `LogView`. Kinds, titles and the line filter stay. |
| `src/tui/draw_sync_log.rs` | `LogState` with `overflow` set to `Scroll`, fed by `replace_lines` from the app's tick. The words for an empty log stay. |
| `src/logging/export.rs` | `LogTail::read`. Its header and version line stay, and so does its refusal of text that is not UTF-8, through `is_lossy`. |
| `src/tui/links.rs` | `find_urls`. Labels and the choice between links stay. |
| `src/open_target.rs` | `SystemOpener`, also for a directory, which brain opens rather than selects, and `RevealOpener` for a file. The iTerm2 tab with its file lock is brain's own `Opener`, built on `CommandLine`. The extension list, PDF creation and the trash stay. |

The stuck `k` in the log modal is gone because following is a fact of its own.
The clipboard is `avandar_tui_term::clipboard` and not part of this crate. The
move to it keeps an app's own route order.

## Which slice builds what

| Slice | Needs | From this spec | Proved in |
| --- | --- | --- | --- |
| `m9a-document-view` | `m4-style`, `m4-style-corrections` | The survey. The crate with `document`, `markdown`, `row_window`, `surface`, both features, and every dependency but `open`: this is where its direct use of `unicode-segmentation` starts. `docs/document.md`. | Layers 1 and 2 |
| `m9a-document-open` | `m9a-document-view` | `log`, `target`, `open` and `error`, the two methods that read the cursor's token, ATK-77 and ATK-82 checks before publication, the README, the umbrella's `document` and `markdown` | Layers 1 and 2, natively on three platforms |
| `m9b-document-editing` | `m12-form`, `m9a-document-open` | [Editing](#editing-provisional), `document_lab` and its key fixtures. | Layers 1 to 7 |

Reading and opening landed in `e20b671`. The crate is publishable and the
umbrella exposes `document` and `markdown`. Editing preserves those APIs.

Before `m9a-dif-documents`, land the MS-9 toolkit follow-ups for native
tmux arguments (ATK-86), home-relative tokens (ATK-87) and grep-style
line references (ATK-88). Settle the token rules and revise the parsing
contract and examples with those changes before adopting the pin. Check
literal colons and tildes, drive letters and the existing line forms.
Before `m13-brain-documents` uses `is_lossy` for strict export, verify
ATK-85 on the pin with both `LogTail::read` and `LogTail::from_bytes`.
A valid UTF-8 character split at the byte limit alone leaves `is_lossy`
false. A stray continuation byte at the cut or immediately after that
split sets it to true.

## Decisions

### Made for the user, not by them

| ID | What it settles here |
| --- | --- |
| [PX5](roadmap.md#made-for-the-user-not-by-them) | `Document`, `DocumentState` and `LogState` return their rows as lines at a width or a size, `Natural` serves output that is not a screen, and a test compares each view with its lines cell by cell. |
| [PX6](roadmap.md#made-for-the-user-not-by-them) | A host whose frames are lines uses this crate without a widget: `lay_out` and `to_lines` are the whole interface, and no ANSI code is made here. |
| [PX11](roadmap.md#made-for-the-user-not-by-them) | Editing uses this crate's own buffer, since the [survey](#survey-result) found no crate that fits. Source text is never altered. |
| [PX14](roadmap.md#made-for-the-user-not-by-them) | The dependency on `avandar-tui-widgets` and the Rust floor of 1.88 stand. The [survey](#survey-result) took no upstream crate. |
| [PX16](roadmap.md#made-for-the-user-not-by-them) | A joined emoji family is drawn as its first person, while the source, a copy and an edit keep the whole cluster, across soft wraps and span boundaries. |
| [PX17](roadmap.md#made-for-the-user-not-by-them) | In dif, blank code lines stay, a wrapped paragraph copies as one line, quotes get a bar, wide tables share the width, the cursor keeps its column, `file.rs:12:5` opens line 12 in a line-aware editor, and openers for three platforms widen no app's supported systems. |
| [PX19](roadmap.md#made-for-the-user-not-by-them) | The crate stays `publish = false` and out of the umbrella until `m9a-document-open` completes reading and opening, and editing later leaves those APIs usable as they are. |
| [PX20](roadmap.md#made-for-the-user-not-by-them) | The first version of this spec was sent back for changes, which this version has. |
| [PX21](roadmap.md#made-for-the-user-not-by-them) | In dif the same source range copies identically at any width (see PX99). A copied table is its cells with tabs between them and one line per row, whole where the view cuts them. Copied code has its own indentation and blank lines without the added indent. A border alone copies nothing, and the cursor passes over borders. |
| [PX24](roadmap.md#made-for-the-user-not-by-them) | This version was approved for the user as the basis for the plans. The [editor survey](#survey-result) found no crate that fits, so the buffer is this crate's own. |
| [PX99](roadmap.md#made-for-the-user-not-by-them) | A drag across a stack with records selects the body. Only a range that reaches the actual header copies it. This keeps a drag and a triple click on the same cells identical without adding a second header or a new mouse API. |

### Made in this spec

| Decision | Rejected | Why |
| --- | --- | --- |
| The cursor is a logical line and a byte offset | A row and a column, as dif has now | A row and column mean another character after a resize, and an editor needs the offset anyway |
| Content and view state are two types | One type that also owns a file path | One content can be printed without a view, and reading files is the app's |
| A copy is read from the line's text through a map | A `LineSurface` over the drawn rows | The drawn rows have lost the spaces at each wrap and the original emoji |
| Bullets, numbers and task boxes are part of the text | Copying only what the markdown's own characters say | A copied list would lose its numbers and which tasks are done, and dif copies them today |
| Table cells copy with a tab between them | The borders as drawn | A border is the layout's and moves with the width, and a cut cell would copy cut |
| A word is whole across a soft wrap | One row at a time, as `LineSurface` does | A long address is split between rows, and a double click must copy all of it |
| Editing settings arrive in M9.b | Adding `is_editable` now, with no effect | `#[non_exhaustive]` already leaves the room, and a setting that does nothing misleads |
| `handle_key` binds no letters | `hjkl` built in | One app uses `h` and `a` to go back. An app's own table maps letters. |
| `lay_out` records the page size | A second method that only sets it | A host has to lay out before it can page, so one call is enough |
| Code lines scroll sideways in a view and wrap in `to_lines` | One rule for both | A view keeps code aligned, and output with a limit must not exceed it |
| A cursor keeps its column past short rows | Losing it, as dif does now | It is what every editor does, and M9.b would have to change it later |
| Table cells hold plain text | Styles inside cells | Cutting a styled cell is more code for little. dif drops them too. |
| Link addresses are a setting that writes them out | A link lookup by position | A printed address is reachable by the cursor, by selection and on paper |
| Following is a flag | An offset past the end | That offset is what makes the first `k` do nothing |
| A tail replaces bad bytes and says so | Refusing the file | One bad byte must not hide a log. A caller that must refuse can. |
| tmux gets separate arguments | One quoted shell line | Nothing to quote, and no dependency on the agent crate's quoting |
| Only `http` and `https` are addresses | Any scheme | An address in a text should not start any registered handler |
| No regular expressions | A `regex` dependency for URLs | The rule is a scan over one set of characters |
| No save helper | `write_text(path, text)` | Locks, permissions and atomic replacement differ per app |

## Open questions

| # | Question | Recommendation |
| --- | --- | --- |
| 1 | Wrap an upstream editor, or own the buffer? | Settled by the [survey](#survey-result): own the buffer. |
| 2 | Should raw HTML in markdown be shown? | No for now, and the docs say so. Show it in `Faint` if an app's documents lose text that matters. |
| 3 | Can the hosted Windows runner show that Explorer selected the revealed file? | It was tried in `m9a-document-open` and the hosted run failed, so revealing on Windows is held until this spec is changed, and does not count as done. See the [pending proofs](roadmap.md#pending-proofs). |
| 4 | Should a long log lay out only what is in view? | Not until 10,000 lines are measured to be slow. |
