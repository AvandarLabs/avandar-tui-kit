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
| [Viewing and opening](#viewing-and-opening) | M9.a | The contract to build, after the [survey](#the-survey) confirms it |
| [Editing](#editing-provisional) | M9.b | Provisional. The survey may replace how it is built. |

## Goals

1. **One view for every document.** Plain text, lines the app styled itself,
   and markdown scroll, wrap and move the same way.
2. **The cursor says where the reader is.** It is a place in the text, not on
   the screen, so a resize or a theme change leaves it on the same character.
   The scroll position follows from it.
3. **Cells, not characters.** Every column is a terminal cell and every
   movement is a whole grapheme cluster.
4. **Text from the app is never altered.** What is drawn may be rewritten to
   suit terminals. What is stored, and later what is saved, is not.
5. **Opening works on three platforms**, and what would be run can be checked
   without running it.
6. **Room for an editor.** Adding editing breaks no app that only reads.

## Non-goals

- Syntax highlighting, language servers, images, HTML, math and footnotes.
- Reading, watching or saving files, except for one bounded read of a log's
  end. The app reads its files and hands over text.
- Deciding what closes a document. Back, Home and quit are the app's keys.
- Copying. Selection over a document goes through `ratatui-mouse`.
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
| `avandar-tui-widgets` | always | Its `style` module: roles, cell widths, wrapping, truncation, column fitting. No feature of it is turned on. |
| `ratatui` 0.30 | always | `Line`, `Span`, `Rect`, `Buffer` |
| `crossterm` 0.29 | always | `KeyEvent` |
| `unicode-segmentation` 1 | always | Grapheme clusters, to move the cursor. Already in ratatui's tree. |
| `open` 5 | always | The system handler on three platforms. 5.4 needs Rust 1.62. |
| `pulldown-cmark` 0.13, without its default features | `markdown` | The parser. Needs Rust 1.71. Its command-line and HTML features stay off. |

- One feature, `markdown`, off by default. It adds items and changes none.
- No type of `pulldown-cmark` or `open` appears in a public signature.
- If the survey picks an upstream editor crate, it arrives in M9.b behind a
  feature of its own, and an app that only reads never compiles it.

## The survey

**This is the first task of `m9a-document-view`, and it has not been done.**
Until it is, the contracts below are planning assumptions. The survey reads
documentation and source and builds small throwaway programs. It adds no
dependency.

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
| `document/row.rs` | `DocumentRow`, and the map from drawn cells to source offsets |
| `document/state.rs` | `DocumentState`: content, cursor, scroll |
| `document/motion.rs` | `DocumentMotion`, the default keys, where a motion lands |
| `document/settings.rs` | `DocumentSettings`, `LineOverflow` |
| `document/view.rs` | `DocumentView` |
| `markdown/mod.rs` | `MarkdownSettings`, `markdown_to_lines` |
| `markdown/renderer.rs` | The parser's events to logical lines. Private. |
| `markdown/inline.rs` | The stack of inline styles. Private. |
| `markdown/table.rs` | Tables. Private. |
| `log/mod.rs` | `LogState`, `LogSettings`, `LogOutcome` |
| `log/view.rs` | `LogView` |
| `log/tail.rs` | `LogTail`, `TailSettings` |
| `row_window.rs` | Scroll arithmetic shared by documents and logs. Private. |
| `target/mod.rs` | `Target`, `PathTarget`, `PathStyle` |
| `target/token.rs` | The token under a column |
| `target/line_reference.rs` | `:12`, `:L12`, `:L1-L6`, `:12:5`. Private. |
| `target/urls.rs` | URLs in text |
| `open/mod.rs` | `Opener`, `SystemOpener`, `CommandOpener` |
| `open/command_line.rs` | `CommandLine` and running one |
| `open/platform.rs` | `Platform`. The crate's only `#[cfg]` on the platform. |
| `open/reveal.rs` | `RevealAction`, `RevealOpener` |
| `open/editor.rs` | `EditorCommand`, `TmuxWindowOpener` |
| `open/text_file.rs` | Whether a file is text |

No file passes 400 lines of production code and no function 45. `document/`
and `markdown/` land in `m9a-document-view`, and `log/`, `target/` and `open/`
in `m9a-document-open`.

### Documents, logical lines and rows

Three words carry the design:

| Word | Means |
| --- | --- |
| **Source** | The text the app gave. Never changed. |
| **Logical line** | A line before wrapping. For plain text, one line of the source. For markdown, one heading, paragraph, list item, code line or table row. |
| **Row** | A logical line, or a part of one, as it is drawn at a width. |

```rust
/// What a view shows. It has no cursor and no scroll position: those belong
/// to [`DocumentState`].
#[derive(Debug, Clone, PartialEq)]
pub struct Document { /* private */ }

impl Document {
    /// Plain text. Line feeds, carriage returns with a line feed, and lone
    /// carriage returns all end a line.
    pub fn from_text(text: impl Into<String>) -> Self;

    /// Lines the app styled itself. Each is one logical line.
    pub fn from_lines(lines: impl IntoIterator<Item = Line<'static>>) -> Self;

    /// Markdown, rendered when a width is known.
    #[cfg(feature = "markdown")]
    pub fn from_markdown(markdown: impl Into<String>, settings: MarkdownSettings) -> Self;

    /// The text this was made from, unchanged. `None` for
    /// [`Document::from_lines`].
    pub fn source(&self) -> Option<&str>;

    /// Whether there is nothing to show.
    pub fn is_empty(&self) -> bool;

    /// Every row, for output that is not a view. No row is wider than the
    /// limit, so preformatted lines wrap here too. `Cells(0)` is treated as
    /// `Cells(1)`, and `Natural` never wraps or truncates.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}
```

An app that polls a file compares its new text with `document.source()` and
replaces the document only when they differ. It keeps no second copy.

Laying out a logical line:

- Each grapheme cluster goes through `text_to_portable`. A tab becomes spaces
  up to the next multiple of 4 cells. Other control characters are not drawn.
- The result is wrapped at whitespace by `style::wrap`. A word longer than the
  row is broken at a cluster. Whitespace at a break is not drawn.
- Rows after the first start with the line's continuation prefix, such as a
  list item's indent.
- Every drawn cluster remembers the source offset it came from. That map is
  what lets a cursor survive a new width.

```rust
/// One row of a laid-out document or log.
///
/// It reads as its drawn text, so a slice of rows can be given to
/// `ratatui_mouse::LineSurface`.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentRow { /* private */ }

impl DocumentRow {
    /// The drawn text, prefix included.
    pub fn text(&self) -> &str;
    /// The styled row.
    pub const fn line(&self) -> &Line<'static>;
    /// The logical line this row belongs to, from 0.
    pub const fn document_line(&self) -> usize;
}

impl AsRef<str> for DocumentRow { /* the drawn text */ }
```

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

The struct is `#[non_exhaustive]`, so M9.b adds `is_editable` and the editor
style without a breaking change. They are not present in M9.a: a setting that
does nothing would be a lie.

### The view

```rust
/// A place in a document that does not depend on the width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DocumentPosition {
    /// The logical line, from 0.
    pub line: usize,
    /// The byte offset in that line's own text, on a grapheme boundary. The
    /// line's length means after its last character.
    pub offset: usize,
}

/// A cell in the laid-out rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DocumentCell {
    /// The row, from 0 at the top of the document.
    pub row: usize,
    /// The column in cells, from 0 at the left edge of the document.
    pub column: u32,
}

/// A document being read: its content, cursor and scroll position.
#[derive(Debug, Clone)]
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

    /// Lays the document out for a view of `size` and brings the cursor into
    /// view. Drawing does this. Call it directly when there is no frame.
    /// The same arguments again cost nothing.
    pub fn lay_out(&mut self, size: Size, theme: &Theme);

    /// The rows inside a view of `size`, cut to it on both sides. Fewer rows
    /// than its height when the document ends first. This is exactly what
    /// [`DocumentView`] draws.
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;

    /// Every row of the last layout.
    pub fn rows(&self) -> &[DocumentRow];
    /// For each row of [`DocumentState::rows`], whether it continues on the
    /// next one.
    pub fn wrapped_rows(&self) -> &[bool];
    /// The cell shown at the top left of the view.
    pub const fn scroll_offset(&self) -> DocumentCell;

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
    /// The rows of the view in the last layout. 0 before the first.
    pub fn page_rows(&self) -> u16;

    /// The whitespace-delimited token under the cursor, trimmed as
    /// [`token_at`] trims it. A token broken over two rows is whole.
    pub fn token_under_cursor(&self) -> Option<&str>;
    /// What the token under the cursor names.
    pub fn target_under_cursor(&self, path_style: PathStyle) -> Option<Target>;
}

/// Draws a [`DocumentState`]. Made by [`DocumentState::to_widget_mut`].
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
`state.to_lines(size, &theme)`. `to_lines` gives the same result without the
first call. It is only slower, because `&self` cannot keep the layout.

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
    /// To the first row.
    Start,
    /// To the last row.
    End,
    /// To the first character of the row.
    RowStart,
    /// To the last character of the row.
    RowEnd,
}

/// What a document did with a key, a motion or a paste.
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

- The cursor stands on a character, or after the last one of a row that does
  not wrap. It never stands on an indent the layout added, or inside a wide
  character.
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

The crate has no `mouse` feature. An app puts a `LineSurface` over
`state.rows()` and `state.wrapped_rows()`, takes the origin from
`state.scroll_offset()`, and forwards `scroll_by` to the state. Copied text is
the drawn text: soft-wrapped rows join, and markdown copies as it looks.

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
  ever wider than the limit.

**Glyphs.** This crate draws `─ │ ┌ ┐ └ ┘ ├ ┤ ┬ ┴ ┼ • …`. The probe has
measured `─ │ ┌ └ ├ …` and not the other seven. They need probe samples and
places in `style::glyph` before this crate draws them. If one fails, a table
falls back to spaces and `─`, and the bullet to the measured `·`.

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

/// A log that shows its newest lines until the reader scrolls away.
#[derive(Debug, Clone)]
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

    /// Lays the log out for a view of `size`. Drawing does this.
    pub fn lay_out(&mut self, size: Size, theme: &Theme);
    /// The rows inside a view of `size`: exactly what [`LogView`] draws.
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    /// Every row of the last layout.
    pub fn rows(&self) -> &[DocumentRow];
    /// For each row, whether it continues on the next one.
    pub fn wrapped_rows(&self) -> &[bool];
    /// The cell shown at the top left of the view.
    pub const fn scroll_offset(&self) -> DocumentCell;

    /// Up, Down, PageUp, PageDown, Home and End. Every other key is ignored.
    pub fn handle_key(&mut self, key: &KeyEvent) -> LogOutcome;
    /// Scrolls by `rows` and returns the rows moved. Moving up stops
    /// following. Reaching the last row starts it again.
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    /// Shows the first row and stops following.
    pub fn scroll_to_start(&mut self);
    /// Shows the last row and follows.
    pub fn scroll_to_end(&mut self);
    /// The rows of the view in the last layout. 0 before the first.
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

/// The end of a text file.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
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
/// What a token in a text names.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// An `http` or `https` address.
    Url(String),
    /// A file or directory. Nothing has checked that it exists.
    Path(PathTarget),
}

/// A path, with the line a reference names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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
  `< > ( ) [ ] { } | \ ^`. Trailing `. , ; : ! ? " ' » …` are dropped.
- Any other `scheme://` is not a target. Text on screen must not be able to
  start an arbitrary handler.
- A path holds a `.` or a `/`, or a `\` in the Windows style.
- Line references: `:12`, `:L12`, `:L1-L6` (the first), `:12:5` and `:12-20`.
  A column is read and dropped. Line 0 becomes 1. In the Windows style the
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
/// For use inside tmux. The app checks that before it chooses this opener.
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

/// A program and its arguments. Building one runs nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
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

    /// An editor in a new tmux window, started in the file's directory.
    pub fn from_tmux_window(editor: &EditorCommand, path: &Path, line: Option<u32>) -> Self;

    /// Runs it with no input or output, and waits for it to end.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Open`] when it did not start, and
    /// [`DocumentError::CommandFailed`] when it reported a failure.
    pub fn run(&self) -> Result<(), DocumentError>;
}

/// A terminal editor and its fixed arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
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

    /// The editor on `path`, at `line`.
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

/// How a file is revealed.
#[derive(Debug, Clone, PartialEq, Eq)]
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
| Reveal a file | `open`, `-R`, the path | The parent directory with the system handler | `explorer.exe`, `/select,`, the path |
| Reveal a directory with no parent | The directory with the system handler | The same | The same |
| Editor in tmux | `tmux`, `new-window`, `-c`, the parent directory, `--`, the editor, its arguments, `+12`, the path | The same | None: use another opener |

- `SystemOpener` hands an address or path to the `open` crate, which chooses
  its launcher and protects a path that looks like an option. On macOS that
  call waits for the launcher. Elsewhere it watches for a failure for up to a
  quarter of a second, and a thread of the `open` crate collects the launcher
  later. An app that cannot spare the pause calls it from a task. The rustdoc
  says all of this.
- tmux gets the editor and each argument separately, so it starts the editor
  directly and no shell reads the path. Two things tmux itself would read are
  escaped: `#` in the start directory, and a `;` that ends an argument.
- `CommandLine::run` waits for the launcher, not for what it opened. Standard
  input, output and error are closed off from the app's screen.
- An app that prepares something first (a file lock tied to the editor's
  shell, a tab in its own terminal) builds the whole command line itself and
  uses `CommandOpener`, or implements `Opener`.
- Choosing between an editor and the system handler is the app's: usually
  `is_text_file` for a path, and the system handler for everything else.
- An app resolves a relative path with `Target::resolved_against` before it
  opens one. An opener does not guess a base directory.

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

Laying out, moving, scrolling and parsing cannot fail. Odd input has a
defined result: a view with no cells draws nothing, a wide character at the
edge of a sideways-scrolled view draws as a space, and markdown that is not
well formed renders as the parser reads it.

## Editing (provisional)

Everything in this section waits for the [survey](#the-survey). It is
detailed so that M9.a leaves room for it and so that its plan can be written.
If the survey picks an upstream crate, this section is rewritten before
`m9b-document-editing` starts.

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
- **Dirty means different**, not touched: undoing back to the saved text makes
  the document clean again.
- **A paste is text.** Its line breaks become the document's, other control
  characters except tabs are dropped, it is one undo step, and in normal mode
  it is inserted too, never read as commands. Where Windows delivers a paste
  as single keys, it arrives as typing.
- **One undo step** is a run of typing or of deleting with no motion between,
  or one command. There is no clock in it.
- **Laying out after an edit** touches the edited logical line only.

### Keys

Motions are those of `command::motion`, with counts in normal mode. Chords and
the Option key are decoded by `command::keys`, so they behave alike in every
first-class terminal.

| Action | Nano | Vim, normal mode |
| --- | --- | --- |
| Characters, rows | Arrows | `h` `j` `k` `l`, arrows |
| Words | Ctrl+Left, Ctrl+Right | `w` `b` `e` |
| Ends of the row | Home, End, Ctrl+A, Ctrl+E | `0` `^` `$` |
| Half a page | | Ctrl+D, Ctrl+U |
| A page | PageUp, PageDown, Ctrl+Y, Ctrl+V | PageUp, PageDown |
| Ends of the document | Ctrl+Home, Ctrl+End | `gg` `G` |
| Start typing | always | `i` `a` `I` `A` `o` `O` |
| Stop typing | | Esc |
| Delete | Backspace, Delete, Ctrl+D | `x`, `dd` |
| Cut a line, put it back | Ctrl+K, Ctrl+U | |
| Undo, redo | Alt+U, Alt+E | `u`, Ctrl+R |
| Save | Ctrl+O, Ctrl+S | Ctrl+S |
| Leave | Ctrl+X | Esc with nothing pending |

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

## Test plan

M9.a needs layers 1 and 2 of [`../testing.md`](../testing.md): it writes
nothing to the terminal and reads no keys a lab has not covered. The
Linux, macOS and Windows runs of layer 1 are all required, because the
openers and paths differ.

### Layer 1

| Area | Proves |
| --- | --- |
| Rows as lines | `DocumentView` and `LogView` draw the cells of `to_lines` and no others, for every size from 0 by 0 to 40 by 12. No row of `Document::to_lines` is wider than its limit, by `cell_width`. `Natural` cuts nothing. |
| Layout | Wrapping at whitespace, a word longer than the row, continuation prefixes, tabs at each offset, CJK at the last cell, an emoji sequence drawn portable while `source()` keeps it. |
| Cache | One layout for any number of draws, motions and heights at one width. A new width, theme or document lays out again. |
| Cursor | Stays on its character through ten widths and back. Never inside a wide character or on an added indent. Clamped when content shrinks. Column kept past a short row. |
| Motions | Each row of the motion list, with counts, across wrapped rows, at both ends, in an empty document, with and without a cursor. |
| Keys | Each row of the key table. A release, a letter and Alt with an arrow are `Ignored`. Left is `Ignored` without a cursor. |
| Scrolling | Smallest distance to the cursor, the last page full, `scroll_by` returning rows moved and carrying the cursor, `follow_column` winning over the cursor. |
| Markdown | Each row of the element table in all four palettes, nested lists and quotes, blank code lines, a rule, an unclosed fence. Styles compose and unwind. |
| Tables | Borders, each alignment, CJK cells, a cut cell, a table that does not fit, the stacked form, a row with missing cells. |
| Glyphs | `find_unmeasured_glyph` finds nothing in the crate's constants. |
| Log | Following through pushes, one row up from the end, resuming at the end, old lines dropped while reading and while following, replaced content that is the same and that is longer, more than 65,535 rows. |
| Tail | A cut inside a line and inside a character, a single line longer than the limit, line and byte limits, an empty file, a directory, a file that is not UTF-8. |
| Targets | Every line reference, both path styles, `C:\a.rs:12`, `\\server\share`, punctuation, other schemes, a column on each half of a wide character. |
| URLs | Brackets, trailing punctuation, repeats, order. |
| Openers | `RevealAction`, `CommandLine` and `EditorCommand` compared as values for all three platforms on every platform. A path with spaces, `#`, `'` and a final `;`. On each platform, the first command of the `open` crate names the target as data. Nothing is launched. |
| Command runs | `CommandLine::run` on the test program itself: success, a failure status, a program that does not exist. |
| Errors | Each variant's sentence and source. |

One more test, in the Linux container and on macOS where tmux is installed:
`from_tmux_window` runs in a private tmux server with a program that writes
its arguments to a file, and they arrive unchanged for the paths in the opener
row.

### Layer 2 and features

`open/platform.rs` type-checks and lints for the Windows and Linux targets.
Feature checks: none, `markdown`, all.

### M9.b

Layers 1 and 2: read-only documents ignore every edit; each row of the key
table; each mode change; undo and redo to both ends and the dirty state on the
way; a paste of several lines in both styles; `text()` unchanged for a set of
awkward files; cursor columns after edits among CJK and emoji. If a key is not
in `widget_lab`'s fixtures from M10, it is added there and run through layers
3 to 7.

## How the apps adopt it

### dif: `m9a-dif-documents`

| In dif today (`AvandarLabs/avandar`, `apps/difit-wrapper`) | Becomes |
| --- | --- |
| `src/tui/markdown/` | `Document::from_markdown`. Deleted with its tests. |
| `src/tui/guide.rs`: cursor, scroll, word motions | A `DocumentState` for the guide and one for the test plan. The file path and reading it stay in dif, and `refresh` compares with `document().source()`. |
| `src/tui/draw.rs`, the markdown view | `DocumentView`, then `cursor_screen_position`. The hint for a missing file stays. |
| `src/tui/app/scroll.rs`, the guide's motions | dif's motions mapped to `DocumentMotion`. The wheel and the arrow keys keep moving the cursor by their own step, through `Up` and `Down`. |
| `src/tui/app/select/surfaces.rs`, `MarkdownSurface` | The same surface over `rows()`, `wrapped_rows()` and `scroll_offset()`, with `scroll_by` forwarded. A selected paragraph now copies as one line. |
| The selection column passed to the draw | `follow_column` |
| `src/tui/open_target.rs`: token and line reference | `target_under_cursor(PathStyle::native())` and `resolved_against` the repository |
| `src/tui/open_target.rs`: openers | `SystemOpener`, `TmuxWindowOpener`, `is_text_file`. The new iTerm2 tab stays as dif's own `Opener`, for macOS outside tmux. |

What a dif user sees change: colors come from roles, quotes have a bar, blank
lines in code blocks stay, a table that is too wide gives narrow columns their
space first, moving past a short row keeps the column, and `file.rs:12:5`
opens line 12.

### huckleberry-cli: `m9a-huckleberry-pager`

| In huckleberry-cli today (`jpsyx/huckleberry-cli`) | Becomes |
| --- | --- |
| `page` in `src/prompt/host.rs` | A `DocumentState` from `Document::from_text` with `has_cursor` off. The loop calls `lay_out` for the panel's size less its hint row, sends `to_lines`, and adds the hint. |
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
The clipboard is `avandar_tui_term::clipboard` and not part of this crate.

## Which slice builds what

| Slice | From this spec |
| --- | --- |
| `m9a-document-view` | The survey, the crate, `error`, `document`, `markdown`, `row_window` |
| `m9a-document-open` | `log`, `target`, `open`, the two methods that read the cursor's token, the README, the umbrella's `document` and `markdown` |
| `m9b-document-editing` | [Editing](#editing-provisional), then this spec moves to `docs/archive/` |

## Decisions made in this spec

| Decision | Rejected | Why |
| --- | --- | --- |
| The cursor is a logical line and a byte offset | A row and a column, as dif has now | A row and column mean another character after a resize, and an editor needs the offset anyway |
| Content and view state are two types | One type that also owns a file path | One content can be printed without a view, and reading files is the app's |
| Editing settings arrive in M9.b | Adding `is_editable` now, with no effect | `#[non_exhaustive]` already leaves the room, and a setting that does nothing misleads |
| `handle_key` binds no letters | `hjkl` built in | One app uses `h` and `a` to go back. An app's own table maps letters. |
| Code lines scroll sideways in a view and wrap in `to_lines` | One rule for both | A view keeps code aligned, and output with a limit must not exceed it |
| A cursor keeps its column past short rows | Losing it, as dif does now | It is what every editor does, and M9.b would have to change it later |
| Table cells hold plain text | Styles inside cells | Cutting a styled cell is more code for little. dif drops them too. |
| Link addresses are a setting that writes them out | A link lookup by position | A printed address is reachable by the cursor, by selection and on paper |
| Following is a flag | An offset past the end | That offset is what makes the first `k` do nothing |
| A tail replaces bad bytes and says so | Refusing the file | One bad byte must not hide a log. A caller that must refuse can. |
| tmux gets separate arguments | One quoted shell line | Nothing to quote, and no dependency on the agent crate's quoting |
| Only `http` and `https` are addresses | Any scheme | Text on screen should not start any registered handler |
| No regular expressions | A `regex` dependency for URLs | The rule is a scan over one set of characters |
| No save helper | `write_text(path, text)` | Locks, permissions and atomic replacement differ per app |

## Open questions

| # | Question | Recommendation |
| --- | --- | --- |
| 1 | Wrap an upstream editor, or own the buffer? | The survey decides. Plan on our own: a small buffer is what keeps source bytes, cells and shared motions together. |
| 2 | Do the seven unmeasured glyphs measure one cell everywhere? | Expect yes. Add probe samples with the `style` glyph check, so the answer arrives before `m9a-document-view`. |
| 3 | Should raw HTML in markdown be shown? | No for now, and the docs say so. Show it in `Faint` if an app's documents lose text that matters. |
| 4 | Does Explorer select a file when `/select,` and the path are separate arguments? | Build it so and compare the value in a test. The hosted Windows runner cannot show the window, so the docs mark it as not seen by a person until someone has. |
| 5 | Should a long log lay out only what is in view? | Not until 10,000 lines are measured to be slow. |
