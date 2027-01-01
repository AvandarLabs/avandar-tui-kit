# `m9a-document-view` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new crate, `avandar-tui-document`, that shows plain text, styled
lines and markdown in one scrolling view, with a cursor that stays on its
character and copies that return the text as the app gave it.

**Architecture:** A `Document` is logical lines without a width or a theme. The
layout turns them into rows, and each row keeps a map from its cells to the
text they stand for. `DocumentState` owns the rows of one layout, the scroll
position and the cursor, and everything it returns or draws comes from those
rows. A survey of ready-made viewers and editors comes first.

**Tech Stack:** Rust 1.88, edition 2024, ratatui 0.30, crossterm 0.29,
unicode-segmentation 1, pulldown-cmark 0.13 behind `markdown`, `ratatui-mouse`
behind `mouse`.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M9.a](../specs/roadmap.md#m9a-avandar-tui-document-viewing-and-opening) and the document
spec: [the survey](../specs/avandar-tui-document.md#the-survey),
[documents, logical lines and rows](../specs/avandar-tui-document.md#documents-logical-lines-and-rows),
[from cells to text](../specs/avandar-tui-document.md#from-cells-to-text),
[the view](../specs/avandar-tui-document.md#the-view),
[moving](../specs/avandar-tui-document.md#moving),
[selecting text](../specs/avandar-tui-document.md#selecting-text),
[markdown](../specs/avandar-tui-document.md#markdown),
[test plan](../specs/avandar-tui-document.md#test-plan).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks) on the prepared base.
Both `m4-style` and `m4-style-corrections` have landed. Check selection
contrast (ATK-35), the split flag at byte 7 and the seeded differential
cases (ATK-37) on this checkout before the survey. Require all three
named tests to run and pass.

```sh
test ! -e docs/plans/m4-style-corrections.md || exit 1
cargo +1.88.0 --version || exit 1
for name in near_black_bands_meet_contrast drawn_flag_owns_one_range portable_rows_match_the_seeded_reference; do
  git grep -q "fn $name(" -- crates/avandar-tui-widgets/src/style || exit 1
done
cargo test --locked -p avandar-tui-widgets --lib style:: || exit 1
grep -c 'pub struct WrappedRow' crates/avandar-tui-widgets/src/style/wrap.rs   # 1
grep -c '^avandar-tui-widgets = { path' Cargo.toml                             # 1
grep -nE 'the umbrella crate: re-exports|inventory/  |^. .crossterm. . The|^## Public READMEs' docs/architecture.md  # 4
```

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `avandar_tui_widgets::style` exports `Palette`, `Role`, `Theme`, `WidthLimit`, `WrappedRow`, `allocate_column_widths`, `cell_width`, `find_unmeasured_glyph`, `text_to_portable`, `truncate_to_width` and `wrap_line_to_rows`, with the signatures under [Consumes](#consumes) | `grep -A3 '^pub use' crates/avandar-tui-widgets/src/style/mod.rs` | Use the path or name it has now. If one of them does not exist, stop: the layout rests on it. |
| A wrap leaves out the whitespace at a break, keeps it at both ends of a line, gives no rows for a width of 0 and one row for an empty line | The tests of Task 3 | Read [wrapping](../specs/avandar-tui-widgets.md#wrapping). If that spec changed, change the expected rows. If not, it is a bug there: stop. |
| Each of `─ │ ┌ ┐ └ ┘ ├ ┤ ┬ ┴ ┼ • …` is one cell in every configuration, and `find_unmeasured_glyph` says so | `every_glyph_is_one_measured_cell` in Tasks 6 and 7 | Replace the glyph by a measured one, first in the document spec and then in the constants at the top of `markdown/table.rs` or `markdown/containers.rs` |
| The root `Cargo.toml` has a row for `avandar-tui-widgets` and one for `unicode-segmentation` | The manifest check above and `grep unicode-segmentation Cargo.toml` | Add the missing row there |
| `docs/architecture.md` has the crate and docs trees, a table that starts with `ratatui`, `crossterm`, and the heading "Public READMEs and crate docs" | The architecture check above prints four lines | Put the rows and the section of Finish in the same places by hand |

## Interfaces

### Consumes

From `avandar_tui_widgets::style`:

```rust
pub enum WidthLimit { Natural, Cells(u16) }
pub fn cell_width(text: &str) -> usize;
pub fn text_to_portable(text: &str) -> Cow<'_, str>;
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;
pub fn allocate_column_widths(natural_widths: &[u16], available_width: u16) -> Vec<u16>;
pub fn wrap_line_to_rows(line: &Line<'_>, width: u16) -> Vec<WrappedRow>;
pub fn find_unmeasured_glyph(text: &str) -> Option<char>;

impl WrappedRow {
    pub const fn line(&self) -> &Line<'static>;
    pub fn into_line(self) -> Line<'static>;
    pub fn source_range(&self) -> Range<usize>;
    pub const fn next_start(&self) -> usize;
    pub fn source_at(&self, column: u16) -> Range<usize>;
}

impl Theme {
    pub const fn from_palette(palette: Palette) -> Self;
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self;
    pub const fn palette(&self) -> Palette;
    pub const fn style(&self, role: Role) -> Style;
}
```

From `ratatui_mouse`, behind `mouse`: `SelectableSurface`, `ContentPoint`,
`ContentRange` and `WordCharacters`, as they are on `main`.

### Produces

Every item is re-exported from the crate root, and the modules are private.
`#[must_use]` attributes are left out here.

Documents and rows:

```rust
/// What a view shows. It has no cursor and no scroll position: those belong
/// to [`DocumentState`]. `Debug` shows counts and no text.
#[derive(Clone, PartialEq, Eq)]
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
    pub const fn is_empty(&self) -> bool;

    /// How many logical lines there are.
    pub const fn num_lines(&self) -> usize;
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
    /// per line and never rewrites, wraps or truncates.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}
```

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

Settings:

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

The view:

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
    pub const fn page_rows(&self) -> u16;
}

/// Draws a [`DocumentState`]. Made by [`DocumentState::to_widget_mut`].
/// `Debug` shows what the state's does.
#[derive(Debug)]
pub struct DocumentView<'a> { /* private */ }

impl DocumentState {
    /// The view, drawn with `theme`. Drawing keeps the layout it made.
    pub const fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> DocumentView<'a>;
}

impl Widget for DocumentView<'_> {
    // Calls `lay_out` with the area's size, then draws `to_lines`.
}
```

Moving:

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

Markdown, behind `markdown`:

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

Selecting, behind `mouse`:

```rust
/// A document or a log as something text can be selected in. Made by
/// [`DocumentState::to_surface_mut`]. `Debug` shows counts and no text.
#[cfg(feature = "mouse")]
pub struct DocumentSurface<'a> { /* private */ }

#[cfg(feature = "mouse")]
impl ratatui_mouse::SelectableSurface for DocumentSurface<'_> { /* below */ }
```

## Files

Paths without a directory of their own start at `crates/avandar-tui-document/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `docs/specs/avandar-tui-document.md`, `docs/decisions.md` | Change | The survey's answers and its choice |
| `Cargo.toml` (root) | Change | The shared version of `pulldown-cmark` |
| `Cargo.toml`, `src/lib.rs` | Create | The manifest, unpublished. The crate docs and re-exports. |
| `src/document/mod.rs` | Create | `Document` and its sources |
| `src/document/logical_line.rs` | Create | Private: a line before wrapping |
| `src/document/source.rs` | Create | `DocumentPosition`, `line_text`, `source_text`, words |
| `src/document/line_map.rs` | Create | Private: tabs and added signs, and the way back |
| `src/document/layout.rs` | Create | Private: logical lines to rows |
| `src/document/row.rs` | Create | `DocumentRow`, `DocumentCell`, and what each cell says |
| `src/document/settings.rs` | Create | `DocumentSettings`, `LineOverflow` |
| `src/document/motion.rs` | Create | `DocumentMotion`, `DocumentOutcome`, the default keys, where a motion lands |
| `src/document/state.rs`, `src/document/state/tests.rs` | Create | `DocumentState`, and the count of layouts |
| `src/document/view.rs` | Create | `DocumentView` |
| `src/row_window.rs` | Create | Private: the rows of a layout and the part in view |
| `src/markdown/mod.rs` | Create | `MarkdownSettings`, `from_markdown`, `markdown_to_lines` |
| `src/markdown/renderer.rs`, `src/markdown/inline.rs`, `src/markdown/containers.rs` | Create | Private: events to lines, the open styles, the open quotes and lists |
| `src/markdown/table_builder.rs`, `src/markdown/table.rs` | Create | Private: cells to lines, and lines to a grid or a stack |
| `src/surface.rs` | Create | `DocumentSurface` |
| `tests/` | Create | One file per area, and `tests/common/mod.rs` |
| `docs/document.md` | Create | How the parts fit together |
| `docs/architecture.md` | Change | Two rows in the trees, a dependency and a section |

## Rules for this slice

- The code style is in [the Rust rules](../rules/rust.md) and
  [the TUI rules](../rules/tui.md).
- **Nothing is read back from drawn cells.** A new way to draw something says
  what each of its cells stands for, in `RowBuilder`.
- **No type of `pulldown-cmark` in a public signature.**
- The crate stays `publish = false`, out of the umbrella, and out of the crate
  table in the root `README.md`. `m9a-document-open` changes all three.
- Coordinate the survey entry in `docs/decisions.md` before Task 1.
  Keep the reviewed base and preserve all landed decisions when integrating.
- The compiler names private functions that nothing calls yet after Tasks 2, 3
  and 4. Each is called by the next tasks, and none is left after Task 5.

## Tasks

In the lists of files, `src/` and `tests/` are those of
`crates/avandar-tui-document/`.

### Task 1: The survey

This is the roadmap's
[pending proof](../specs/roadmap.md#pending-proofs) "Which viewer
or editor crate fits, if any". It adds no dependency and no code to the
repository. Everything it builds is in a directory outside of it.

**Files:**

- Change: `docs/specs/avandar-tui-document.md`, `docs/decisions.md`

The answers and the choice in Steps 5 and 6 are what the commands below gave,
and what the named sources say, when this plan was written. Run and read all of
it again: a release may have changed an answer. Correct every cell that differs.
Question 8 was answered from release dates only, so read the issues as well.

- [ ] **Step 1: Look for newer versions and newer crates**

Run:

```sh
set -o pipefail
for name in ratatui-textarea tui-textarea edtui rat-text modalkit-ratatui \
  ratatui-code-editor tui-markdown ratatui-markdown tui-scrollview tui-logger \
  tui-textarea-2; do
  cargo info "$name" | grep -E '^(version|license|rust-version|repository):' | paste -sd' ' - || exit 1
done
for words in "ratatui editor" "ratatui viewer" "ratatui pager" "ratatui markdown"; do
  cargo search --limit 30 "$words" || exit 1
done
```

Expected: eleven lines, then four lists. The first ten crates are the spec's
candidates, and `tui-textarea-2` is one the lists gave: a second continuation of
`tui-textarea`. Use the versions of the first part in the next steps where they
are newer than the ones written there. Another crate from the lists joins the
candidates when it is a widget for ratatui 0.30 that shows or edits text, had a
release in the last year, and is a library that apps other than its author's
use. Give it a row in Step 5.

- [ ] **Step 2: Build each candidate at the Rust floor**

Run:

````sh
SURVEY="$(mktemp -d "${TMPDIR:-/tmp}/document-survey.XXXXXXXX")" || exit 1
export SURVEY
cat > "$SURVEY/survey.sh" <<'SCRIPT'
#!/usr/bin/env bash
# One throwaway project per candidate: does it build on Rust 1.88 next to
# ratatui 0.30 and crossterm 0.29, and with which copies of them?
set -euo pipefail
survey="$1"
export CARGO_TARGET_DIR="$survey/target"
while read -r name version flags; do
  project="$survey/$name"
  cargo init --quiet --edition 2024 --vcs none --lib --name "probe-$name" "$project"
  sed -i.bak '/^edition = /a\
rust-version = "1.88"
' "$project/Cargo.toml"
  (
    cd "$project" || exit 1
    cargo add --quiet ratatui@0.30 --no-default-features
    cargo add --quiet crossterm@0.29
    # Allow the exact candidate into the manifest even when it declares
    # a newer compiler. The unmodified 1.88 check below judges the build.
    # shellcheck disable=SC2086
    cargo add --quiet --ignore-rust-version "$name@=$version" $flags
    if cargo +1.88.0 check --quiet 2>"$survey/$name.log"; then builds=yes; else builds=no; fi
    cargo tree --locked --prefix none --format '{p}' > "$survey/$name.tree"
    grep -F "$name v$version" "$survey/$name.tree" >/dev/null || exit 1
    copies="$(cut -d' ' -f1,2 "$survey/$name.tree" | grep -E '^(ratatui|crossterm) v' | sort -u | paste -sd, -)"
    crates="$(cut -d' ' -f1,2 "$survey/$name.tree" | sort -u | wc -l | tr -d ' ')"
    echo "$name $version | builds on 1.88: $builds | $copies | $crates crates"
  )
done <<'CANDIDATES'
ratatui-textarea 0.9.5
tui-textarea 0.7.0
edtui 0.11.11 --no-default-features
rat-text 4.0.3
modalkit-ratatui 0.0.32
ratatui-code-editor 0.0.6
tui-markdown 0.3.15 --no-default-features
ratatui-markdown 0.3.7 --no-default-features --features markdown,scroll,viewer
tui-scrollview 0.6.8
tui-logger 0.18.3 --features crossterm
tui-textarea-2 0.14.1
CANDIDATES
SCRIPT
bash "$SURVEY/survey.sh" "$SURVEY" || exit 1
````

Check the named candidate appears at its intended version in each tree.
An unavailable registry, failed setup or dependency listing is inconclusive.
Read the compiler log before attributing a failure to the Rust floor.
Use another fresh directory if the survey has to be repeated.

Expected: one line per candidate. `tui-textarea` brings ratatui 0.29 and
crossterm 0.28 along. `ratatui-code-editor` and `ratatui-markdown` do not build
at 1.88, and their `.log` files say why. The others build with one copy of
ratatui and crossterm, in 64 to 132 crates. ratatui and crossterm alone are 62.

- [ ] **Step 3: Ask the editors that build**

One small program per editor puts awkward text in and takes it out again, walks
the cursor over clusters, and draws at four widths.

Run:

````sh
mkdir -p "$SURVEY/probe/src/bin"
cat > "$SURVEY/probe/Cargo.toml" <<'FILE'
[package]
name = "probe"
version = "0.0.0"
edition = "2024"
rust-version = "1.88"

[workspace]

[dependencies]
edtui = { version = "=0.11.11", default-features = false }
rat-text = "=4.0.3"
ratatui = { version = "0.30", default-features = false }
ratatui-textarea = "=0.9.5"
unicode-segmentation = "1"
FILE
cat > "$SURVEY/probe/src/lib.rs" <<'FILE'
//! What every editor candidate is asked: does it keep a text, and does its
//! cursor move by characters and stand on the cells ratatui draws?

use unicode_segmentation::UnicodeSegmentation;

/// Texts that have to come back byte for byte.
pub const TEXTS: [(&str, &str); 6] = [
    ("line feeds", "one\ntwo\n"),
    ("no last line feed", "one\ntwo"),
    ("mixed line endings", "one\r\ntwo\nthree\r\n"),
    ("a lone carriage return", "one\rtwo\n"),
    ("tabs", "\tone\t two\n"),
    ("a zero-width space and an escape", "a\u{200B}b\u{1B}[0m\n"),
];

/// Characters a cursor has to pass in whole clusters.
pub const CLUSTERS: [(&str, &str); 6] = [
    ("CJK", "界"),
    ("skin tone", "\u{1F44D}\u{1F3FD}"),
    ("family", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"),
    ("combining accent", "e\u{301}"),
    ("lam and alef", "\u{644}\u{627}"),
    ("a conjunct", "\u{915}\u{94D}\u{937}"),
];

/// Prints the answers of one candidate. `keep` gives a text back, and `walk`
/// gives the column of the cursor after each step to the right, as it is
/// drawn, until it stops or goes back to the left edge. An editor that never
/// stands after the last character gives one column less.
pub fn report(name: &str, keep: impl Fn(&str) -> String, walk: impl Fn(&str) -> Vec<u16>) {
    println!("== {name}");
    for (what, text) in TEXTS {
        let kept = keep(text);
        let answer = if kept == text { "kept" } else { "CHANGED" };
        println!("text, {what}: {answer} {kept:?}");
    }
    for (what, cluster) in CLUSTERS {
        let text = format!("a{cluster}b");
        let mut column = 0;
        let expected: Vec<u16> = text
            .graphemes(true)
            .map(|cluster| {
                column += ratatui::buffer::CellWidth::cell_width(cluster);
                column
            })
            .collect();
        let columns = walk(&text);
        let is_right = columns == expected || columns == expected[..expected.len() - 1];
        let answer = if is_right { "right" } else { "WRONG" };
        println!("cursor, {what}: {answer} {columns:?}, ratatui draws {expected:?}");
    }
}
FILE
cat > "$SURVEY/probe/src/bin/textarea.rs" <<'FILE'
use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};
use ratatui_textarea::{CursorMove, TextArea, WrapMode};

fn create(text: &str) -> TextArea<'static> {
    TextArea::from(text.split('\n').map(str::to_owned))
}

fn draw(area: &TextArea<'_>, width: u16) {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, 4));
    area.render(buffer.area, &mut buffer);
}

fn main() {
    probe::report(
        "ratatui-textarea",
        |text| create(text).lines().join("\n"),
        |text| {
            let mut area = create(text);
            let mut columns = Vec::new();
            loop {
                let before = area.cursor();
                area.move_cursor(CursorMove::Forward);
                if area.cursor() == before {
                    return columns;
                }
                draw(&area, 40);
                columns.push(u16::try_from(area.screen_cursor().col).unwrap());
            }
        },
    );
    let mut area = create("one two three four five");
    area.set_wrap_mode(WrapMode::WordOrGlyph);
    area.move_cursor(CursorMove::Jump(0, 14));
    for width in [40, 9, 5, 40] {
        draw(&area, width);
        println!(
            "wrap at {width}: cursor {:?}, drawn at {:?}",
            area.cursor(),
            area.screen_cursor()
        );
    }
}
FILE
cat > "$SURVEY/probe/src/bin/edtui.rs" <<'FILE'
use edtui::actions::{Execute, MoveForward};
use edtui::{EditorState, EditorView, Index2, Lines};
use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

fn draw(state: &mut EditorState, width: u16) -> Option<ratatui::layout::Position> {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, 6));
    EditorView::new(state)
        .wrap(true)
        .render(buffer.area, &mut buffer);
    state.cursor_screen_position()
}

fn main() {
    probe::report(
        "edtui",
        |text| EditorState::new(Lines::from(text)).lines.to_string(),
        |text| {
            let mut state = EditorState::new(Lines::from(text));
            let mut columns = Vec::new();
            loop {
                let before = state.cursor;
                MoveForward(1).execute(&mut state);
                if state.cursor == before {
                    return columns;
                }
                columns.push(draw(&mut state, 40).map_or(0, |position| position.x));
            }
        },
    );
    let mut state = EditorState::new(Lines::from("one two three four five"));
    state.cursor = Index2::new(0, 14);
    for width in [40, 9, 5, 40] {
        let drawn = draw(&mut state, width);
        println!(
            "wrap at {width}: cursor {:?}, drawn at {drawn:?}",
            state.cursor
        );
    }
}
FILE
cat > "$SURVEY/probe/src/bin/rat_text.rs" <<'FILE'
use rat_text::HasScreenCursor;
use rat_text::text_area::{TextArea, TextAreaState, TextWrap};
use ratatui::{buffer::Buffer, layout::Rect, widgets::StatefulWidget};

fn create(text: &str) -> TextAreaState {
    let mut state = TextAreaState::new();
    state.focus.set(true);
    state.set_text(text);
    state
}

fn draw(state: &mut TextAreaState, width: u16) -> Option<(u16, u16)> {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, 6));
    TextArea::new()
        .text_wrap(TextWrap::Word(2))
        .render(buffer.area, &mut buffer, state);
    state.screen_cursor()
}

fn main() {
    probe::report(
        "rat-text",
        |text| create(text).text(),
        |text| {
            let mut state = create(text);
            draw(&mut state, 40);
            let mut columns = Vec::new();
            loop {
                let before = state.cursor();
                state.move_right(1, false);
                let column = draw(&mut state, 40).map_or(0, |(column, _)| column);
                if state.cursor() == before || column == 0 {
                    return columns;
                }
                columns.push(column);
            }
        },
    );
    let mut state = create("one two three four five");
    draw(&mut state, 40);
    state.set_cursor((14, 0), false);
    for width in [40, 9, 5, 40] {
        let drawn = draw(&mut state, width);
        println!(
            "wrap at {width}: cursor {:?}, drawn at {drawn:?}",
            state.cursor()
        );
    }
}
FILE
for editor in textarea edtui rat_text; do
  (cd "$SURVEY/probe" && cargo +1.88.0 run --quiet --bin "$editor") || exit 1
done
````

Expected: three reports. `CHANGED` appears once, for the mixed line endings in
`edtui`. `WRONG` appears for the skin tone, the family, the accent and the
conjunct in `ratatui-textarea` and `edtui`, and for the conjunct in `rat-text`.
Each `wrap at` line shows the same cursor, drawn in another place.

If a newer version changed a name the programs use, follow its docs.rs page:
the questions stay the same. `tui-textarea-2` has the API of
`ratatui-textarea` except for the drawn position of the cursor. Counting its
steps is enough: `CursorMove::Forward` needs 7 to pass `a`, the family and `b`.

- [ ] **Step 4: Read what a program cannot show**

The source of every candidate is in cargo's registry after Step 2. Print where:

```sh
ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/{ratatui-textarea,edtui,rat-text,modalkit,modalkit-ratatui}-[0-9]*
```

| Question | Yes means | Where to look |
| --- | --- | --- |
| 1. Text kept | Every line of Step 3 says `kept` | For `modalkit-ratatui`: what `TextBoxState::set_text` and `get_text` do to the text |
| 2. Cursor and columns | Every `cursor` line says `right`. What the editor draws for the family can be its [portable form](../specs/avandar-tui-widgets.md#portable-text) while the text keeps the family. | The function that draws the text. For `modalkit-ratatui`, `src/textbox.rs`: whether it counts `chars()` or clusters |
| 3. Keys | A public method for each row of the spec's [key tables](../specs/avandar-tui-document.md#keys), and a way to turn the built-in keys off | `TextArea::input_without_shortcuts`; `edtui::actions`; `rat_text::text_area::TextAreaState`; `modalkit::env` |
| 4. Soft wrap | The `wrap at` lines keep the cursor on the `f` of `four` | Step 3 |
| 5. Read only, styled lines | A setting that refuses every edit, and content made of styled `Line`s | The constructor and the settings of each type |
| 6. Reports | No clipboard, file, thread or process-wide state is touched unless the app asks | Search the source for `static`, `thread::spawn`, `Clipboard` and `std::fs` |
| 7. Floor | Step 2 says `yes` with one copy of ratatui and crossterm, and no license besides MIT, Apache or one as permissive | Step 2, and `cargo tree --format '{p} {l}'` in its project |
| 8. Maintained | A release in the last year, answers to issues in the last months | The crate's page and its repository |

For a viewer, questions 1, 3 and 4 do not apply. It fits when it returns its rows
as lines at a given size, as [Rows as lines](../specs/roadmap.md#rows-as-lines)
asks, measures them as ratatui draws them, and says what text a cell stands for.

- [ ] **Step 5: Choose, and write the answers into the spec**

The rule is the spec's: an editor is taken for `m9b-document-editing` only when
1, 2, 6 and 7 are yes, and either 3 is yes or its own styles cover the key
tables. A viewer is taken for this slice only when it fits as above.

| Outcome | What it changes here |
| --- | --- |
| No crate fits | Nothing. This is what the rest of the plan assumes. |
| An editor fits | Nothing in Tasks 3 to 9: a view that only reads has no use for a buffer, and the crate arrives in M9.b behind a feature. Before Task 2, check that its cursor can be turned into a `DocumentPosition` and back without loss, for each text of Step 3. If it cannot, stop and report: `DocumentPosition` is public and would have to change first. Name the crate in both texts below, add its row to the dependency tables of the document and architecture specs, and say that `m9b-document-editing` needs a new plan before it starts. |
| `tui-markdown` meets the rules for tables, roles and wrapping, and says which text a cell stands for | Do Tasks 2 to 5, then stop and report. Tasks 6 and 7 need a new plan, and Task 8 builds on it. |
| Another viewer fits | Stop after this task and report. Tasks 3 to 8 would wrap that crate and need a new plan. |

In `docs/specs/avandar-tui-document.md`, replace:

```markdown
**This is the first task of `m9a-document-view`, and it has not been done.**
Until it is, the contracts below are planning assumptions. The survey reads
documentation and source and builds small throwaway programs. It adds no
dependency.
```

with:

```markdown
**This was the first task of `m9a-document-view`, and it is done**: see the
[survey result](#survey-result). It read documentation and source, built small
throwaway programs, and added no dependency.
```

In `docs/specs/avandar-tui-document.md`, before:

```markdown
## Viewing and opening
```

add:

```markdown
### Survey result

The numbers are the [questions](#questions) above. A dash means that the
question does not apply, or that an earlier answer had already settled it.

| Crate | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `ratatui-textarea` 0.9.5 | yes | no: a skin tone, a family and an accent take several steps | yes | yes | no: no read-only setting, and lines without styles | yes | yes | yes |
| `tui-textarea` 0.7.0 | - | - | - | - | - | - | no: ratatui 0.29 and crossterm 0.28 | no: last release in October 2024 |
| `edtui` 0.11.11 | no: the carriage returns of mixed line endings are lost | no: the same as above | yes | yes | no: highlights only | yes, without its default features | yes | yes |
| `rat-text` 4.0.3 | yes | no: it measures with its own table, a conjunct of two letters as one cell, and draws a family as it is | yes | yes | yes: a read-only handler, and styles by range | yes, once its shared clipboard is replaced | yes, with 34 more crates, dates and locales among them | yes |
| `modalkit-ratatui` 0.0.32 | - | no: it counts characters, not clusters | its own vim and emacs styles | - | read-only yes, styled lines no | - | yes, with 70 more crates | yes |
| `ratatui-code-editor` 0.0.6 | - | - | - | - | - | - | no: a parser it needs asks for Rust 1.90 | yes |
| `tui-markdown` 0.3.15 | - | no: text without a width, and tables that do not say which text a cell stands for | - | - | - | yes | yes | yes |
| `ratatui-markdown` 0.3.7 | - | - | - | - | - | - | no: Rust 1.90, and a license of its own | yes |
| `tui-scrollview` 0.6.8 | - | no: it scrolls drawn cells and knows no text | - | - | - | yes | yes | yes |
| `tui-logger` 0.18.3 | - | - | - | - | - | no: it collects the log of the whole process | yes | yes |
| `tui-textarea-2` 0.14.1, found by the survey | yes | no: a skin tone, a family and an accent take several steps | yes | yes | no: no read-only setting, and lines without styles | yes | yes | yes |

**Choice: our own.** No editor passes question 2. Three of them come close
enough to be worth another look when they move by grapheme cluster and draw
with ratatui's own widths. No viewer returns rows and says which text they
stand for. Nothing below changes.

```

- [ ] **Step 6: Record the decision**

Append to `docs/decisions.md`:

```markdown
## The document crate shows and edits text with its own buffer

**Decision.** `avandar-tui-document` has its own document, view and, later,
editing buffer. No viewer or editor crate is taken. Markdown is parsed by
`pulldown-cmark` and laid out here.

**Why.** Eleven crates were tried against eight questions, with a program for each
editor that builds at the Rust floor. None moves its cursor by whole characters
and measures them as ratatui draws them: a skin tone or an accent takes two
steps, or a letter pair counts as one cell where ratatui draws two. An editor
that disagrees with the terminal about a cell puts the cursor beside the text.
None of the viewers says which text a drawn cell stands for, which copying
needs because wrapping and portable drawing change what is on screen.

**Consequences.** The buffer, the undo history and the key styles of the
editor are the toolkit's to write and to test. A document keeps the bytes it
was given, line endings included. The answers of every crate are in the
[document spec](specs/avandar-tui-document.md#survey-result).

**Revisit when.** `ratatui-textarea`, `edtui` or `rat-text` moves by grapheme
cluster with ratatui's widths and leaves the text as it was.
```

- [ ] **Step 7: Clean up and commit**

```sh
rm -rf "$SURVEY"
git add docs/specs/avandar-tui-document.md docs/decisions.md
git commit -m "docs(document): survey ready-made viewers and editors"
```

### Task 2: Documents and their text

**Files:**

- Create: `Cargo.toml`, `src/lib.rs`, `src/document/mod.rs`,
  `src/document/logical_line.rs`, `src/document/source.rs`
- Test: `tests/source.rs`, `tests/common/mod.rs`

- [ ] **Step 1: Write the manifest, the root module and the failing tests**

Create `crates/avandar-tui-document/Cargo.toml`:

```toml
[package]
name = "avandar-tui-document"
description = "Markdown, scrollable documents, logs and opening files for ratatui apps."
keywords = ["ratatui", "tui", "markdown", "viewer", "pager"]
categories = ["command-line-interface"]
# Reading documents is not complete yet: `m9a-document-open` removes this line.
publish = false
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
authors.workspace = true

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]

[features]
default = []

[dependencies]
avandar-tui-widgets.workspace = true
crossterm.workspace = true
ratatui.workspace = true
unicode-segmentation.workspace = true

[lints]
workspace = true
```

Create `crates/avandar-tui-document/src/lib.rs`:

```rust
//! Reading documents in a [ratatui](https://ratatui.rs) app: plain text, lines
//! the app styled and markdown in one view that scrolls, with or without a
//! cursor.

#![cfg_attr(docsrs, feature(doc_cfg))]
```

Create `crates/avandar-tui-document/tests/common/mod.rs`:

```rust
//! Helpers shared by the tests of this crate.
#![allow(dead_code, reason = "each test file uses its own part")]

use avandar_tui_document::DocumentPosition;
use avandar_tui_widgets::style::{Palette, Theme};
use ratatui::text::Line;

/// A man, a woman and a girl joined to one emoji.
pub const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
/// The first person of [`FAMILY`], which is what is drawn for it.
pub const FIRST_PERSON: &str = "\u{1F468}";

/// The theme of a dark terminal.
pub const fn dark_theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

/// The text of a drawn line.
pub fn line_to_text(line: &Line<'_>) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

/// The text of each drawn line.
pub fn lines_to_text(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(line_to_text).collect()
}

/// A place in a document.
pub const fn position(line: usize, offset: usize) -> DocumentPosition {
    DocumentPosition { line, offset }
}
```

Create `crates/avandar-tui-document/tests/source.rs`:

```rust
//! What a document keeps of the text it was given.

mod common;

use avandar_tui_document::Document;
use common::{FAMILY, position};
use ratatui::text::Line;

/// Text with every kind of character that a screen draws differently.
fn awkward_text() -> String {
    format!("a\tb  \r\n\u{1B}[1mbold\r{FAMILY} \u{2764}\u{FE0F}\n\n\u{200B}e\u{301}\r\nend")
}

#[test]
fn every_line_ending_ends_a_line() {
    let document = Document::from_text("one\ntwo\r\nthree\rfour\n\nsix");
    let lines: Vec<_> = (0..document.num_lines())
        .map(|line| document.line_text(line).unwrap())
        .collect();
    assert_eq!(lines, ["one", "two", "three", "four", "", "six"]);
    assert_eq!(document.line_text(6), None);
}

#[test]
fn a_line_ending_at_the_end_starts_no_line() {
    assert_eq!(Document::from_text("one\n").num_lines(), 1);
    assert_eq!(Document::from_text("\n").num_lines(), 1);
    assert_eq!(Document::from_text("one\r\n\r\n").num_lines(), 2);
    assert!(Document::from_text("").is_empty());
    assert!(!Document::from_text("\n").is_empty());
}

#[test]
fn the_source_is_kept_and_styled_lines_have_none() {
    let text = awkward_text();
    assert_eq!(
        Document::from_text(text.clone()).source(),
        Some(text.as_str())
    );
    assert_eq!(Document::from_lines([Line::from("a")]).source(), None);
}

#[test]
fn text_between_positions_is_a_piece_of_the_source() {
    let document = Document::from_text("one  \r\n\r\ntwo");
    let whole = position(0, 0)..position(2, 3);
    assert_eq!(document.source_text(whole), "one  \r\n\r\ntwo");
    assert_eq!(document.source_text(position(0, 1)..position(0, 3)), "ne");
    assert_eq!(
        document.source_text(position(0, 5)..position(2, 1)),
        "\r\n\r\nt"
    );
}

#[test]
fn text_of_styled_lines_is_joined_with_line_feeds() {
    let document = Document::from_lines([Line::from("one"), Line::default(), Line::from("two")]);
    assert_eq!(
        document.source_text(position(0, 1)..position(2, 2)),
        "ne\n\ntw"
    );
}

#[test]
fn text_ends_at_whole_clusters_and_at_the_end() {
    let document = Document::from_text(format!("x{FAMILY}y"));
    let inside_family = position(0, 0)..position(0, 5);
    assert_eq!(document.source_text(inside_family), format!("x{FAMILY}"));
    let from_inside = position(0, 5)..position(9, 9);
    assert_eq!(document.source_text(from_inside), format!("{FAMILY}y"));
}

#[test]
fn an_empty_or_backward_range_is_empty_text() {
    let document = Document::from_text("one\ntwo");
    assert_eq!(document.source_text(position(0, 1)..position(0, 1)), "");
    assert_eq!(document.source_text(position(1, 0)..position(0, 0)), "");
    assert_eq!(
        Document::from_text("").source_text(position(0, 0)..position(1, 0)),
        ""
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test source`

Expected: FAIL, does not compile: "unresolved import
`avandar_tui_document::DocumentPosition`" and "unresolved import
`avandar_tui_document::Document`".

- [ ] **Step 3: Write the document, its lines and its positions**

A logical line has a prefix and roles that only markdown uses. They are here
from the start so the layout of the next task is written once.

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
#![cfg_attr(docsrs, feature(doc_cfg))]
```

with:

```rust
#![cfg_attr(docsrs, feature(doc_cfg))]

mod document;

pub use document::{Document, DocumentPosition};
```

Create `crates/avandar-tui-document/src/document/mod.rs`:

```rust
//! What a view shows, and the state of reading it.

use std::fmt;

use ratatui::text::Line;

pub mod logical_line;
pub mod source;

pub use source::DocumentPosition;

use logical_line::LogicalLine;

/// What a view shows. It has no cursor and no scroll position: those belong
/// to [`DocumentState`]. `Debug` shows counts and no text.
#[derive(Clone, PartialEq, Eq)]
pub struct Document {
    source: Option<String>,
    lines: Vec<LogicalLine>,
    /// Where each line starts in the source, when the lines are its own.
    line_starts: Option<Vec<usize>>,
}

impl Document {
    /// Plain text. Line feeds, carriage returns with a line feed, and lone
    /// carriage returns all end a line.
    pub fn from_text(text: impl Into<String>) -> Self {
        let source = text.into();
        let mut lines = Vec::new();
        let mut line_starts = Vec::new();
        let mut start = 0;
        while start < source.len() {
            let rest = &source[start..];
            let length = rest.find(['\n', '\r']).unwrap_or(rest.len());
            let ending = &rest[length..];
            let ending_length = if ending.starts_with("\r\n") {
                2
            } else {
                ending.len().min(1)
            };
            lines.push(LogicalLine::from_plain_text(&rest[..length]));
            line_starts.push(start);
            start += length + ending_length;
        }
        Self {
            source: Some(source),
            lines,
            line_starts: Some(line_starts),
        }
    }

    /// Lines the app styled itself. Each is one logical line.
    pub fn from_lines(lines: impl IntoIterator<Item = Line<'static>>) -> Self {
        Self {
            source: None,
            lines: lines
                .into_iter()
                .map(|line| LogicalLine::from_styled_line(&line))
                .collect(),
            line_starts: None,
        }
    }

    /// The text this was made from, unchanged. `None` for
    /// [`Document::from_lines`].
    #[must_use]
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// Whether there is nothing to show.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

impl fmt::Debug for Document {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Document")
            .field("num_lines", &self.lines.len())
            .field("num_source_bytes", &self.source.as_ref().map(String::len))
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-document/src/document/logical_line.rs`:

```rust
//! One line of a document before it is wrapped: what it says and how each part
//! of it looks. The look names roles, so it does not depend on a theme.

use std::ops::Range;

use avandar_tui_widgets::style::{Role, Theme};
use ratatui::layout::Alignment;
use ratatui::style::Style;
use ratatui::text::Line;

/// A line before wrapping.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct LogicalLine {
    /// What the line says. The cursor walks through it and copies slice it.
    pub text: String,
    /// The parts of `text` after its prefix, in order and without gaps.
    pub pieces: Vec<LinePiece>,
    /// What is drawn before the pieces.
    pub prefix: Vec<PrefixPart>,
    /// The style of the whole row.
    pub style: Style,
    /// Where the row stands in a view that is wider.
    pub alignment: Option<Alignment>,
}

/// A part of a line's text drawn in one style.
#[derive(Clone, PartialEq, Eq)]
pub struct LinePiece {
    /// The bytes of the line's text.
    pub range: Range<usize>,
    /// How they look.
    pub style: PieceStyle,
}

/// How a piece looks, once a theme is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PieceStyle {
    /// The role whose style comes first.
    pub role: Option<Role>,
    /// What is added to it.
    pub style: Style,
    /// Whether the piece gets backticks when there are no colors.
    pub is_code: bool,
}

impl PieceStyle {
    /// The style in `theme`.
    pub fn to_style(self, theme: &Theme) -> Style {
        self.role
            .map_or_else(Style::default, |role| theme.style(role))
            .patch(self.style)
    }
}

/// Something drawn before the text of a line.
#[derive(Clone, PartialEq, Eq)]
pub struct PrefixPart {
    /// What the first row shows.
    pub text: String,
    /// Whether `text` is part of what the line says, as a list marker is.
    pub is_text: bool,
    /// Whether later rows repeat it. Otherwise they are indented as far.
    pub is_repeated: bool,
}

impl LogicalLine {
    /// A line of plain text.
    pub fn from_plain_text(text: &str) -> Self {
        let piece = LinePiece {
            range: 0..text.len(),
            style: PieceStyle::default(),
        };
        Self {
            text: text.to_owned(),
            pieces: if text.is_empty() {
                Vec::new()
            } else {
                vec![piece]
            },
            ..Self::default()
        }
    }

    /// A line the app styled.
    pub fn from_styled_line(line: &Line<'_>) -> Self {
        let mut logical_line = Self {
            style: line.style,
            alignment: line.alignment,
            ..Self::default()
        };
        for span in &line.spans {
            let style = PieceStyle {
                style: span.style,
                ..PieceStyle::default()
            };
            logical_line.push_piece(&span.content, style);
        }
        logical_line
    }

    /// Adds text at the end.
    pub fn push_piece(&mut self, text: &str, style: PieceStyle) {
        let start = self.text.len();
        self.text.push_str(text);
        self.pieces.push(LinePiece {
            range: start..self.text.len(),
            style,
        });
    }

}
```

Create `crates/avandar-tui-document/src/document/source.rs`:

```rust
//! Places in a document's own text, and the text between them.

use std::borrow::Cow;
use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use super::Document;
use super::logical_line::LogicalLine;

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

impl Document {
    /// How many logical lines there are.
    #[must_use]
    pub const fn num_lines(&self) -> usize {
        self.lines.len()
    }

    /// What one logical line says, without its line ending.
    #[must_use]
    pub fn line_text(&self, line: usize) -> Option<&str> {
        self.lines.get(line).map(|line| line.text.as_str())
    }

    /// The text from one position to another, in the app's own characters.
    ///
    /// For [`Document::from_text`] this is a piece of the source, line
    /// endings included. Otherwise lines are joined with `\n`. An end inside
    /// a grapheme cluster takes the whole cluster, and one past the end of
    /// the document stops there. A range that is empty or runs backward is
    /// empty text.
    #[must_use]
    pub fn source_text(&self, range: Range<DocumentPosition>) -> Cow<'_, str> {
        let lines = self.lines.as_slice();
        let Some(range) = snap_range(lines, range) else {
            return Cow::Borrowed("");
        };
        if let (Some(source), Some(starts)) = (&self.source, &self.line_starts) {
            let start = starts[range.start.line] + range.start.offset;
            let end = starts[range.end.line] + range.end.offset;
            return Cow::Borrowed(&source[start..end]);
        }
        join_lines(lines, range)
    }
}

/// `range` with whole clusters at both ends. `None` when nothing is in it.
pub fn snap_range(
    lines: &[LogicalLine],
    range: Range<DocumentPosition>,
) -> Option<Range<DocumentPosition>> {
    if lines.is_empty() || range.start >= range.end {
        return None;
    }
    let start = clamp_position(lines, range.start, false);
    let end = clamp_position(lines, range.end, true);
    (start < end).then_some(start..end)
}

/// The text of a snapped range, its lines joined with `\n`.
pub fn join_lines(lines: &[LogicalLine], range: Range<DocumentPosition>) -> Cow<'_, str> {
    let (start, end) = (range.start, range.end);
    if start.line == end.line {
        return Cow::Borrowed(&lines[start.line].text[start.offset..end.offset]);
    }
    let mut text = lines[start.line].text[start.offset..].to_owned();
    for line in &lines[start.line + 1..end.line] {
        text.push('\n');
        text.push_str(&line.text);
    }
    text.push('\n');
    text.push_str(&lines[end.line].text[..end.offset]);
    Cow::Owned(text)
}

/// The nearest place that exists. An offset inside a cluster becomes its end
/// when `is_end`, and its start otherwise.
pub fn clamp_position(
    lines: &[LogicalLine],
    position: DocumentPosition,
    is_end: bool,
) -> DocumentPosition {
    let Some(last_line) = lines.len().checked_sub(1) else {
        return DocumentPosition::default();
    };
    if position.line > last_line {
        return DocumentPosition {
            line: last_line,
            offset: lines[last_line].text.len(),
        };
    }
    let text = &lines[position.line].text;
    DocumentPosition {
        line: position.line,
        offset: snap_offset(text, position.offset, is_end),
    }
}

/// Round a selection endpoint outwards in its original line.
pub fn snap_offset(text: &str, offset: usize, is_end: bool) -> usize {
    let cluster = text
        .grapheme_indices(true)
        .map(|(start, cluster)| start..start + cluster.len())
        .find(|cluster| offset < cluster.end);
    match cluster {
        Some(cluster) if is_end && offset > cluster.start => cluster.end,
        Some(cluster) => cluster.start,
        None => text.len(),
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document`

Expected: PASS, 7 tests in `source`. `Cargo.lock` has gained the crate.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-document
git commit -m "feat(document): add documents of text and styled lines"
```

### Task 3: Rows

**Files:**

- Create: `src/document/line_map.rs`, `src/document/row.rs`,
  `src/document/settings.rs`, `src/document/layout.rs`
- Change: `src/lib.rs`, `src/document/mod.rs`
- Test: `tests/layout.rs`, `tests/settings.rs`, `tests/source.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/layout.rs`:

```rust
//! How lines become rows.

mod common;

use avandar_tui_document::Document;
use avandar_tui_widgets::style::{WidthLimit, cell_width};
use common::{FAMILY, FIRST_PERSON, dark_theme, line_to_text, lines_to_text};

fn rows_at(text: &str, width: u16) -> Vec<String> {
    let document = Document::from_text(text);
    lines_to_text(&document.to_lines(WidthLimit::Cells(width), &dark_theme()))
}

#[test]
fn rows_break_at_whitespace_and_inside_a_long_word() {
    assert_eq!(rows_at("one two  three", 8), ["one two", "three"]);
    assert_eq!(
        rows_at("ab internationalize", 6),
        ["ab", "intern", "ationa", "lize"]
    );
}

#[test]
fn an_empty_line_is_one_row_and_no_width_gives_none() {
    assert_eq!(rows_at("a\n\nb", 5), ["a", "", "b"]);
    assert_eq!(rows_at("a\n\nb", 0).len(), 0);
}

#[test]
fn a_tab_reaches_the_next_multiple_of_four() {
    assert_eq!(rows_at("\tx", 20), ["    x"]);
    assert_eq!(rows_at("a\tx", 20), ["a   x"]);
    assert_eq!(rows_at("abc\tx", 20), ["abc x"]);
    assert_eq!(rows_at("abcd\tx", 20), ["abcd    x"]);
    assert_eq!(rows_at("界\tx\ty", 20), ["界  x   y"]);
}

#[test]
fn a_wide_character_never_hangs_over_the_edge() {
    assert_eq!(rows_at("a界界", 4), ["a界", "界"]);
    assert_eq!(rows_at("ab界", 4), ["ab界"]);
}

#[test]
fn a_family_is_drawn_as_its_first_person_and_kept_whole() {
    let document = Document::from_text(format!("a{FAMILY}b"));
    let rows = document.to_lines(WidthLimit::Cells(10), &dark_theme());
    assert_eq!(lines_to_text(&rows), [format!("a{FIRST_PERSON}b")]);
    assert_eq!(document.source(), Some(format!("a{FAMILY}b").as_str()));
}

#[test]
fn no_row_is_wider_than_the_limit() {
    let text =
        format!("one\ttwo 界界界 {FAMILY}{FAMILY} internationalization\n\n\u{1B}[0m e\u{301}");
    let document = Document::from_text(text);
    for width in 0..40 {
        for row in document.to_lines(WidthLimit::Cells(width), &dark_theme()) {
            assert!(cell_width(&line_to_text(&row)) <= usize::from(width));
        }
    }
}
```

Create `crates/avandar-tui-document/tests/settings.rs`:

```rust
//! Settings are made from their defaults, from outside the crate.

use avandar_tui_document::{DocumentSettings, LineOverflow};

#[test]
fn document_settings_can_be_changed_field_by_field() {
    let mut settings = DocumentSettings::default();
    assert!(settings.has_cursor);
    assert_eq!(settings.text_overflow, LineOverflow::Wrap);
    assert_eq!(settings.preformatted_overflow, LineOverflow::Scroll);
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    settings.preformatted_overflow = LineOverflow::Wrap;
    assert_ne!(settings, DocumentSettings::default());
}
```

In `crates/avandar-tui-document/tests/source.rs`, replace:

```rust
use common::{FAMILY, position};
use ratatui::text::Line;
```

with:

```rust
use avandar_tui_widgets::style::WidthLimit;
use common::{FAMILY, dark_theme, lines_to_text, position};
use ratatui::layout::Alignment;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
```

In `crates/avandar-tui-document/tests/source.rs`, replace:

```rust
    assert_eq!(Document::from_lines([Line::from("a")]).source(), None);
```

with:

```rust
    assert_eq!(Document::from_lines([Line::from("a")]).source(), None);
}

#[test]
fn natural_rows_are_the_lines_byte_for_byte() {
    let text = awkward_text();
    let rows = Document::from_text(text.clone()).to_lines(WidthLimit::Natural, &dark_theme());
    let endings = ["\r\n", "\r", "\n", "\n", "\r\n", ""];
    assert_eq!(rows.len(), endings.len());
    let mut joined = String::new();
    for (row, ending) in lines_to_text(&rows).iter().zip(endings) {
        joined.push_str(row);
        joined.push_str(ending);
    }
    assert_eq!(joined, text);
}

#[test]
fn natural_rows_of_styled_lines_are_those_lines() {
    let lines = vec![
        Line::from(vec![Span::raw("a\tb"), "c".red(), Span::raw("")]),
        Line::styled(FAMILY, Style::new().bold()).alignment(Alignment::Center),
        Line::default(),
    ];
    let document = Document::from_lines(lines.clone());
    assert_eq!(document.to_lines(WidthLimit::Natural, &dark_theme()), lines);
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test layout`

Expected: FAIL, does not compile: "no method named `to_lines` found for struct
`Document`".

- [ ] **Step 3: Write the layout**

`line_map.rs` prepares a line for the wrapper and remembers what each part of
it stands for. `row.rs` keeps that per cell. `layout.rs` puts the prefix, the
alignment and the wrapped cells together.

Create `crates/avandar-tui-document/src/document/line_map.rs`:

```rust
//! A line's text as it goes into the wrapper, with tabs expanded and signs
//! added, and the way back to the text itself.

use std::ops::Range;

use avandar_tui_widgets::style::{Palette, Theme, cell_width, text_to_portable};
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::logical_line::LogicalLine;

/// The distance between two tab stops, in cells.
const TAB_WIDTH: usize = 4;

/// A line ready for the wrapper.
#[derive(Default)]
pub struct PreparedLine {
    /// The spans to wrap.
    spans: Vec<Span<'static>>,
    /// Where each part of the prepared text comes from, without gaps.
    parts: Vec<PreparedPart>,
    /// The bytes pushed so far.
    length: usize,
}

/// A run of prepared text.
struct PreparedPart {
    prepared: Range<usize>,
    origin: Origin,
}

/// Where prepared text comes from.
enum Origin {
    /// The same bytes, starting here in the line's text.
    Copied(usize),
    /// All of it stands for this piece of text, as spaces do for a tab.
    Whole(Range<usize>),
    /// The layout added it.
    Added,
}

impl PreparedLine {
    /// The text of `line` after its prefix. Tab stops are counted from the
    /// start of the line's text.
    pub fn from_logical_line(line: &LogicalLine, theme: &Theme) -> Self {
        let mut prepared = Self::default();
        // Include the logical prefix, but never layout-only signs.
        let mut segment_start = 0;
        for piece in &line.pieces {
            let style = piece.style.to_style(theme);
            let is_marked = piece.style.is_code && theme.palette() == Palette::NoColor;
            if is_marked {
                prepared.push_added("`", style);
            }
            prepared.push_with_tabs(&line.text, piece.range.clone(), &mut segment_start, style);
            if is_marked {
                prepared.push_added("`", style);
            }
        }
        prepared
    }

    /// Adds text that is not in the line.
    pub fn push_added(&mut self, text: &str, style: Style) {
        self.push(text.to_owned(), Origin::Added, style);
    }

    /// Adds a piece of the line as it is.
    pub fn push_copied(&mut self, text: &str, source_start: usize, style: Style) {
        self.push(text.to_owned(), Origin::Copied(source_start), style);
    }

    /// Measures each run between tabs once, across style changes. The last
    /// tab ended on a multiple of TAB_WIDTH, so only this run counts.
    fn push_with_tabs(
        &mut self,
        text: &str,
        range: Range<usize>,
        segment_start: &mut usize,
        style: Style,
    ) {
        let mut start = range.start;
        for (tab, _) in text[range.clone()].match_indices('\t') {
            let tab = range.start + tab;
            let before = &text[start..tab];
            self.push_copied(before, start, style);
            let column = cell_width(&text_to_portable(&text[*segment_start..tab]));
            let num_spaces = TAB_WIDTH - column % TAB_WIDTH;
            start = tab + 1;
            self.push(" ".repeat(num_spaces), Origin::Whole(tab..start), style);
            *segment_start = start;
        }
        let rest = &text[start..range.end];
        self.push_copied(rest, start, style);
    }

    fn push(&mut self, text: String, origin: Origin, style: Style) {
        if text.is_empty() {
            return;
        }
        let start = self.length;
        self.length += text.len();
        self.parts.push(PreparedPart {
            prepared: start..self.length,
            origin,
        });
        self.spans.push(Span::styled(text, style));
    }

    /// The line to wrap. Offsets of its rows are what the other methods take.
    pub fn take_line(&mut self) -> Line<'static> {
        Line::from(std::mem::take(&mut self.spans))
    }

    /// The parts of the prepared text inside `prepared`, cut to it.
    pub fn sources_in(&self, prepared: Range<usize>) -> impl Iterator<Item = PreparedSource> + '_ {
        let first = self
            .parts
            .partition_point(|part| part.prepared.end <= prepared.start);
        self.parts[first..]
            .iter()
            .take_while(move |part| part.prepared.start < prepared.end)
            .map(move |part| {
                let start = part.prepared.start.max(prepared.start);
                let end = part.prepared.end.min(prepared.end);
                PreparedSource::from_part(part, start..end)
            })
    }

    /// The text a prepared range stands for. `None` when all of it was added.
    pub fn to_source(&self, prepared: Range<usize>) -> Option<Range<usize>> {
        let mut sources = self
            .sources_in(prepared)
            .filter_map(|source| source.to_range());
        let first = sources.next()?;
        let end = sources.last().map_or(first.end, |last| last.end);
        Some(first.start..end)
    }

    /// Where the first text at or after a prepared offset starts, or `None`
    /// when only added text follows.
    pub fn source_start_from(&self, prepared: usize) -> Option<usize> {
        self.sources_in(prepared..self.length)
            .find_map(|source| source.to_range())
            .map(|range| range.start)
    }
}

/// What a run of prepared text stands for.
pub enum PreparedSource {
    /// These bytes, one for one.
    Copied(Range<usize>),
    /// This piece as a whole, drawn as `num_bytes` spaces.
    Whole {
        /// The piece of text.
        source: Range<usize>,
        /// The length of what is drawn for it.
        num_bytes: usize,
    },
    /// Nothing, for this many bytes.
    Added(usize),
}

impl PreparedSource {
    fn from_part(part: &PreparedPart, prepared: Range<usize>) -> Self {
        let num_bytes = prepared.len();
        match &part.origin {
            Origin::Copied(source_start) => {
                let start = source_start + prepared.start - part.prepared.start;
                Self::Copied(start..start + num_bytes)
            }
            Origin::Whole(source) => Self::Whole {
                source: source.clone(),
                num_bytes,
            },
            Origin::Added => Self::Added(num_bytes),
        }
    }

    fn to_range(&self) -> Option<Range<usize>> {
        match self {
            Self::Copied(source) | Self::Whole { source, .. } => Some(source.clone()),
            Self::Added(_) => None,
        }
    }
}
```

Create `crates/avandar-tui-document/src/document/row.rs`:

```rust
//! One drawn row, and what each of its cells says.

use std::fmt;
use std::ops::Range;

use avandar_tui_widgets::style::cell_width;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

/// A cell in the laid-out rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DocumentCell {
    /// The row, from 0 at the top of the document.
    pub row: usize,
    /// The column in cells, from 0 at the left edge of the document.
    pub column: u32,
}

/// One row of a laid-out document or log. `Debug` shows counts and no text.
///
/// Its line is for drawing only. What the row says is in the line's own text,
/// which [`DocumentRow::source_at`] points into.
#[derive(Clone, PartialEq)]
pub struct DocumentRow {
    line: Line<'static>,
    document_line: usize,
    is_wrapped: bool,
    /// Whether the row says nothing and a cursor passes over it, as over the
    /// border of a table.
    is_border: bool,
    runs: Vec<CellRun>,
    num_cells: u32,
    /// The column after the prefix.
    text_column: u32,
    source: Range<usize>,
    /// Where the text goes on after this row.
    next_start: usize,
}

/// Cells next to each other that stand for text in the same way.
#[derive(Clone, PartialEq)]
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

/// A piece of text with the cells it is drawn in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnText {
    /// The first cell.
    pub column: u32,
    /// The number of cells.
    pub num_cells: u32,
    /// The piece of the line's text.
    pub source: Range<usize>,
}

impl DrawnText {
    /// The last cell.
    pub const fn last_column(&self) -> u32 {
        self.column + self.num_cells - 1
    }
}

/// A count of cells as columns are counted.
pub fn to_columns(num_cells: usize) -> u32 {
    u32::try_from(num_cells).unwrap_or(u32::MAX)
}

impl DocumentRow {
    /// The styled row, prefix included.
    #[must_use]
    pub const fn line(&self) -> &Line<'static> {
        &self.line
    }

    /// The logical line this row belongs to, from 0.
    #[must_use]
    pub const fn document_line(&self) -> usize {
        self.document_line
    }

    /// Whether that line continues on the next row.
    #[must_use]
    pub const fn is_wrapped(&self) -> bool {
        self.is_wrapped
    }

    /// The part of the line's text this row draws.
    #[must_use]
    pub fn source_range(&self) -> Range<usize> {
        self.source.clone()
    }

    /// The whole character drawn at `column`, as a range of the line's text.
    /// `None` past the last cell, and on a cell the layout added.
    #[must_use]
    pub fn source_at(&self, column: u32) -> Option<Range<usize>> {
        self.text_from(column)
            .filter(|drawn| drawn.column <= column)
            .map(|drawn| drawn.source)
    }

    /// The column where the character holding `offset` is drawn. The column
    /// after the last cell when this row does not draw it.
    #[must_use]
    pub fn column_of(&self, offset: usize) -> u32 {
        self.drawn_text()
            .find(|drawn| drawn.source.contains(&offset))
            .map_or(self.num_cells, |drawn| drawn.column)
    }

    /// The number of cells, prefix included.
    pub(crate) const fn num_cells(&self) -> u32 {
        self.num_cells
    }

    /// Whether the row says nothing and a cursor passes over it.
    pub(crate) const fn is_border(&self) -> bool {
        self.is_border
    }

    /// Where the text goes on after this row.
    pub(crate) const fn next_start(&self) -> usize {
        self.next_start
    }

    /// Every character with its cells, from left to right.
    pub(crate) fn drawn_text(&self) -> impl Iterator<Item = DrawnText> + '_ {
        let mut column = 0;
        self.runs.iter().flat_map(move |run| {
            let start = column;
            column += run.num_cells();
            run.drawn_text(start)
        })
    }

    /// The first character that ends at or after `column`.
    pub(crate) fn text_from(&self, column: u32) -> Option<DrawnText> {
        self.drawn_text()
            .find(|drawn| drawn.last_column() >= column)
    }

    /// The last character that starts at or before `column`.
    pub(crate) fn text_until(&self, column: u32) -> Option<DrawnText> {
        self.drawn_text()
            .take_while(|drawn| drawn.column <= column)
            .last()
    }

    /// Whether a cursor can stand after the last character, because no added
    /// cell is there.
    pub(crate) fn ends_with_text(&self) -> bool {
        self.runs
            .last()
            .is_some_and(|run| !matches!(run, CellRun::Added(_)))
    }

    /// Where a cursor at `offset` is drawn. A place this row does not draw is
    /// shown on the character after it, or at the end of the row.
    pub(crate) fn cursor_column(&self, offset: usize) -> u32 {
        let mut last = None;
        for drawn in self.drawn_text() {
            if drawn.source.end > offset {
                return drawn.column;
            }
            last = Some(drawn.column);
        }
        if self.ends_with_text() {
            self.num_cells
        } else {
            last.unwrap_or(self.text_column)
        }
    }
}

impl fmt::Debug for DocumentRow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DocumentRow")
            .field("document_line", &self.document_line)
            .field("is_wrapped", &self.is_wrapped)
            .field("num_cells", &self.num_cells)
            .field("source_range", &self.source)
            .finish_non_exhaustive()
    }
}

impl CellRun {
    fn num_cells(&self) -> u32 {
        match self {
            Self::Added(num_cells) | Self::Whole { num_cells, .. } => *num_cells,
            Self::Bytes(source) => to_columns(source.len()),
        }
    }

    /// The characters of a run that starts at `column`.
    fn drawn_text(&self, column: u32) -> impl Iterator<Item = DrawnText> + use<> {
        let (bytes, whole) = match self {
            Self::Added(_) => (0..0, None),
            Self::Bytes(source) => (source.clone(), None),
            Self::Whole { source, num_cells } => (
                0..0,
                Some(DrawnText {
                    column,
                    num_cells: *num_cells,
                    source: source.clone(),
                }),
            ),
        };
        bytes
            .zip(column..)
            .map(|(byte, column)| {
                let end = byte + 1;
                DrawnText {
                    column,
                    num_cells: 1,
                    source: byte..end,
                }
            })
            .chain(whole)
    }
}

/// Puts a row together from left to right.
#[derive(Default)]
pub struct RowBuilder {
    spans: Vec<Span<'static>>,
    runs: Vec<CellRun>,
    num_cells: u32,
    text_column: u32,
}

impl RowBuilder {
    /// Draws text the layout adds.
    pub fn push_added(&mut self, text: impl Into<String>, style: Style) {
        let text = text.into();
        self.push_added_cells(to_columns(cell_width(&text)));
        self.push_drawn(text, style);
    }

    /// Draws `text` for the whole of `source`.
    pub fn push_whole(&mut self, text: impl Into<String>, source: Range<usize>, style: Style) {
        let text = text.into();
        self.push_whole_cells(source, to_columns(cell_width(&text)));
        self.push_drawn(text, style);
    }

    /// Draws spans whose cells the next calls describe.
    pub fn push_spans(&mut self, spans: Vec<Span<'static>>) {
        self.spans.extend(spans);
    }

    /// Says that the next cells were added.
    pub fn push_added_cells(&mut self, num_cells: u32) {
        if num_cells == 0 {
            return;
        }
        self.num_cells += num_cells;
        if let Some(CellRun::Added(num_added)) = self.runs.last_mut() {
            *num_added += num_cells;
        } else {
            self.runs.push(CellRun::Added(num_cells));
        }
    }

    /// Says that each of the next cells is one byte of `source`.
    pub fn push_byte_cells(&mut self, source: Range<usize>) {
        if source.is_empty() {
            return;
        }
        self.num_cells += to_columns(source.len());
        match self.runs.last_mut() {
            Some(CellRun::Bytes(last)) if last.end == source.start => last.end = source.end,
            _ => self.runs.push(CellRun::Bytes(source)),
        }
    }

    /// Says that the next cells are all of `source`.
    pub fn push_whole_cells(&mut self, source: Range<usize>, num_cells: u32) {
        if num_cells == 1 && source.len() == 1 {
            self.push_byte_cells(source);
        } else if num_cells > 0 {
            self.num_cells += num_cells;
            self.runs.push(CellRun::Whole { source, num_cells });
        }
    }

    fn push_drawn(&mut self, text: String, style: Style) {
        match self.spans.last_mut() {
            _ if text.is_empty() => {}
            Some(last) if last.style == style => last.content.to_mut().push_str(&text),
            _ => self.spans.push(Span::styled(text, style)),
        }
    }

    /// Says that the prefix ends here.
    pub const fn end_prefix(&mut self) {
        self.text_column = self.num_cells;
    }

    /// The cells pushed so far.
    pub const fn num_cells(&self) -> u32 {
        self.num_cells
    }

    /// The finished row.
    pub fn build(self, place: RowPlace) -> DocumentRow {
        let mut line = Line::from(self.spans);
        line.style = place.style;
        DocumentRow {
            line,
            document_line: place.document_line,
            is_wrapped: place.is_wrapped,
            is_border: place.is_border,
            runs: self.runs,
            num_cells: self.num_cells,
            text_column: self.text_column,
            source: place.source,
            next_start: place.next_start,
        }
    }
}

/// Where a row stands in its line.
#[derive(Default)]
pub struct RowPlace {
    /// The logical line, from 0.
    pub document_line: usize,
    /// Whether the line continues on the next row.
    pub is_wrapped: bool,
    /// Whether the row says nothing and a cursor passes over it.
    pub is_border: bool,
    /// The part of the line's text the row draws.
    pub source: Range<usize>,
    /// Where the text goes on after the row.
    pub next_start: usize,
    /// The style of the whole row.
    pub style: Style,
}
```

Create `crates/avandar-tui-document/src/document/settings.rs`:

```rust
//! How a document view behaves.

/// What happens to a line that is wider than the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineOverflow {
    /// It continues on the next row.
    #[default]
    Wrap,
    /// It keeps one row, and the view scrolls sideways.
    Scroll,
}

/// How a [`DocumentState`](crate::DocumentState) behaves.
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

impl Default for DocumentSettings {
    fn default() -> Self {
        Self {
            has_cursor: true,
            text_overflow: LineOverflow::Wrap,
            preformatted_overflow: LineOverflow::Scroll,
        }
    }
}
```

Create `crates/avandar-tui-document/src/document/layout.rs`:

```rust
//! Logical lines to rows.

use std::ops::Range;

use avandar_tui_widgets::style::{Palette, Role, Theme, WrappedRow, cell_width, wrap_line_to_rows};
use ratatui::layout::Alignment;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::line_map::{PreparedLine, PreparedSource};
use super::logical_line::LogicalLine;
use super::row::{DocumentRow, RowBuilder, RowPlace, to_columns};
use super::settings::{DocumentSettings, LineOverflow};

/// What decides how lines become rows, besides the lines.
#[derive(Clone, Copy)]
pub struct LayoutRules<'a> {
    /// The width of the view.
    pub width: u16,
    /// The styles.
    pub theme: &'a Theme,
    /// Which lines wrap.
    pub settings: &'a DocumentSettings,
}

/// The rows of `line`, which is number `document_line`. None without a width.
pub fn lay_out_line(
    line: &LogicalLine,
    document_line: usize,
    rules: LayoutRules<'_>,
) -> Vec<DocumentRow> {
    if rules.width == 0 {
        return Vec::new();
    }
    let prepared = PreparedLine::from_logical_line(line, rules.theme);
    let row_width = match rules.settings.text_overflow {
        LineOverflow::Wrap => rules.width,
        LineOverflow::Scroll => u16::MAX,
    };
    let end = line.text.len();
    let part = LinePart {
        range: 0..end,
        next_start: end,
        is_last: true,
        is_border: false,
    };
    WrappedLine {
        line,
        document_line,
        row_width,
        view_width: rules.width,
        theme: rules.theme,
    }
    .to_rows(prepared, &part)
}

/// `line` as it is, for output that is not a screen.
pub fn to_natural_lines(line: &LogicalLine, theme: &Theme) -> Vec<Line<'static>> {
    let mut spans: Vec<Span<'static>> = line
        .prefix
        .iter()
        .map(|part| Span::styled(part.text.clone(), theme.style(Role::Muted)))
        .collect();
    for piece in &line.pieces {
        let text = &line.text[piece.range.clone()];
        let is_marked = piece.style.is_code && theme.palette() == Palette::NoColor;
        let text = if is_marked {
            format!("`{text}`")
        } else {
            text.to_owned()
        };
        spans.push(Span::styled(text, piece.style.to_style(theme)));
    }
    let mut natural_line = Line::from(spans);
    natural_line.style = line.style;
    natural_line.alignment = line.alignment;
    vec![natural_line]
}

/// Draws the prefix of `line`, cut so that one cell is left for its text.
pub fn push_prefix(
    builder: &mut RowBuilder,
    line: &LogicalLine,
    is_first_row: bool,
    row_width: u16,
    theme: &Theme,
) {
    let style = theme.style(Role::Muted);
    let limit = u32::from(row_width.saturating_sub(1));
    let mut offset = 0;
    for part in &line.prefix {
        for (start, cluster) in part.text.grapheme_indices(true) {
            let num_cells = cell_width(cluster);
            if builder.num_cells() + to_columns(num_cells) > limit {
                break;
            }
            let source = offset + start..offset + start + cluster.len();
            match (is_first_row, part) {
                (true, part) if part.is_text => builder.push_whole(cluster, source, style),
                (false, part) if !part.is_repeated => {
                    builder.push_added(" ".repeat(num_cells), style);
                }
                _ => builder.push_added(cluster, style),
            }
        }
        if part.is_text {
            offset += part.text.len();
        }
    }
    builder.end_prefix();
}

/// A line on its way through the wrapper.
pub struct WrappedLine<'a> {
    /// The line, for its prefix.
    pub line: &'a LogicalLine,
    /// Its number.
    pub document_line: usize,
    /// The most cells of a row.
    pub row_width: u16,
    /// The width of the view, which an aligned row is placed in.
    pub view_width: u16,
    /// The styles.
    pub theme: &'a Theme,
}

/// The part of a line's text that is wrapped by itself, such as a table cell.
pub struct LinePart {
    /// Its bytes.
    pub range: Range<usize>,
    /// Where the line's text goes on after it.
    pub next_start: usize,
    /// Whether the line ends with it.
    pub is_last: bool,
    /// Whether its rows say nothing, as an empty cell's do.
    pub is_border: bool,
}

impl WrappedLine<'_> {
    /// The rows of `part`, which `prepared` holds, each after the line's
    /// prefix.
    pub fn to_rows(&self, mut prepared: PreparedLine, part: &LinePart) -> Vec<DocumentRow> {
        let prepared_line = prepared.take_line();
        let mut prefix = RowBuilder::default();
        push_prefix(&mut prefix, self.line, true, self.row_width, self.theme);
        let prefix_cells = u16::try_from(prefix.num_cells()).unwrap_or(u16::MAX);
        let wrapped_rows = wrap_line_to_rows(&prepared_line, self.row_width - prefix_cells);
        let num_rows = wrapped_rows.len();
        let mut rows = Vec::with_capacity(num_rows);
        let mut start = part.range.start;
        for (index, wrapped) in wrapped_rows.into_iter().enumerate() {
            let is_last = index + 1 == num_rows;
            let next_start = if is_last {
                None
            } else {
                prepared.source_start_from(wrapped.next_start())
            };
            let next_start = next_start.unwrap_or(part.next_start);
            let end = prepared
                .to_source(wrapped.source_range())
                .map_or(start, |source| source.end);
            let builder = self.build_row(&prepared, wrapped, index == 0 && start == 0);
            rows.push(builder.build(RowPlace {
                document_line: self.document_line,
                is_wrapped: !(is_last && part.is_last),
                is_border: part.is_border,
                source: start..end,
                next_start,
                style: self.line.style,
            }));
            start = next_start;
        }
        rows
    }

    fn build_row(
        &self,
        prepared: &PreparedLine,
        wrapped: WrappedRow,
        is_first_row: bool,
    ) -> RowBuilder {
        let mut builder = RowBuilder::default();
        let text_cells = line_cells(wrapped.line());
        self.push_alignment(&mut builder, text_cells);
        push_prefix(
            &mut builder,
            self.line,
            is_first_row,
            self.row_width,
            self.theme,
        );
        push_wrapped_cells(&mut builder, prepared, &wrapped, text_cells);
        builder.push_spans(wrapped.into_line().spans);
        builder
    }

    /// The blanks before a centered or right-aligned row of `text_cells`.
    fn push_alignment(&self, builder: &mut RowBuilder, text_cells: u32) {
        let room = u32::from(self.view_width).saturating_sub(text_cells);
        let num_blanks = match self.line.alignment {
            Some(Alignment::Center) => room / 2,
            Some(Alignment::Right) => room,
            Some(Alignment::Left) | None => 0,
        };
        let num_blanks = usize::try_from(num_blanks).unwrap_or_default();
        builder.push_added(" ".repeat(num_blanks), self.line.style);
    }
}

/// The cells of a line's spans.
fn line_cells(line: &Line<'_>) -> u32 {
    let num_cells = line.spans.iter().map(|span| cell_width(&span.content));
    to_columns(num_cells.sum())
}

/// Says what each cell of a wrapped row stands for.
fn push_wrapped_cells(
    builder: &mut RowBuilder,
    prepared: &PreparedLine,
    wrapped: &WrappedRow,
    num_cells: u32,
) {
    let range = wrapped.source_range();
    if is_one_cell_per_byte(wrapped, &range, num_cells) {
        push_byte_cells(builder, prepared, range);
        return;
    }
    let num_cells = u16::try_from(num_cells).unwrap_or(u16::MAX);
    let mut column = 0;
    while column < num_cells {
        let character = wrapped.source_at(column);
        let mut end = column + 1;
        while end < num_cells && wrapped.source_at(end) == character {
            end += 1;
        }
        match prepared.to_source(character) {
            Some(source) => builder.push_whole_cells(source, u32::from(end - column)),
            None => builder.push_added_cells(u32::from(end - column)),
        }
        column = end;
    }
}

/// Whether a row is printable ASCII, which needs no look at single cells.
fn is_one_cell_per_byte(wrapped: &WrappedRow, range: &Range<usize>, num_cells: u32) -> bool {
    to_columns(range.len()) == num_cells
        && wrapped
            .line()
            .spans
            .iter()
            .all(|span| span.content.bytes().all(|byte| matches!(byte, b' '..=b'~')))
}

fn push_byte_cells(builder: &mut RowBuilder, prepared: &PreparedLine, range: Range<usize>) {
    for source in prepared.sources_in(range) {
        match source {
            PreparedSource::Copied(source) => builder.push_byte_cells(source),
            PreparedSource::Whole { source, num_bytes } => {
                builder.push_whole_cells(source, to_columns(num_bytes));
            }
            PreparedSource::Added(num_bytes) => builder.push_added_cells(to_columns(num_bytes)),
        }
    }
}
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust
use ratatui::text::Line;

pub mod logical_line;
pub mod source;

pub use source::DocumentPosition;

```

with:

```rust
use avandar_tui_widgets::style::{Theme, WidthLimit};
use ratatui::text::Line;

pub mod layout;
pub mod line_map;
pub mod logical_line;
pub mod row;
pub mod settings;
pub mod source;

pub use row::{DocumentCell, DocumentRow};
pub use settings::{DocumentSettings, LineOverflow};
pub use source::DocumentPosition;

use layout::{LayoutRules, lay_out_line, to_natural_lines};
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust
        self.lines.is_empty()
    }
}
```

with:

```rust
        self.lines.is_empty()
    }

    /// Every row, for output that is not a view.
    ///
    /// With `Cells`, no row is wider than the limit, so preformatted lines
    /// wrap here too, and `Cells(0)` gives no rows. `Natural` gives one row
    /// per line and never rewrites, wraps or truncates.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let width = match width {
            WidthLimit::Natural => {
                let lines = self.lines.iter();
                return lines
                    .flat_map(|line| to_natural_lines(line, theme))
                    .collect();
            }
            WidthLimit::Cells(width) => width,
        };
        let settings = DocumentSettings {
            preformatted_overflow: LineOverflow::Wrap,
            ..DocumentSettings::default()
        };
        let rules = LayoutRules {
            width,
            theme,
            settings: &settings,
        };
        self.lay_out(rules)
            .into_iter()
            .map(|row| row.line().clone())
            .collect()
    }

    /// Every row by `rules`.
    pub(crate) fn lay_out(&self, rules: LayoutRules<'_>) -> Vec<DocumentRow> {
        self.lines
            .iter()
            .enumerate()
            .flat_map(|(index, line)| lay_out_line(line, index, rules))
            .collect()
    }
}
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
pub use document::{Document, DocumentPosition};
```

with:

```rust
pub use document::{
    Document, DocumentCell, DocumentPosition, DocumentRow, DocumentSettings, LineOverflow,
};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document`

Expected: PASS, 16 tests: 6 in `layout`, 1 in `settings`, 9 in `source`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): lay lines out as rows that know their text"
```

### Task 4: A view that scrolls

**Files:**

- Create: `src/row_window.rs`, `src/document/motion.rs`,
  `src/document/state.rs`, `src/document/state/tests.rs`,
  `src/document/view.rs`
- Change: `src/lib.rs`, `src/document/mod.rs`
- Test: `tests/without_cursor.rs`, `tests/rows_as_lines.rs`,
  `tests/redaction.rs`, `tests/layout.rs`, `tests/common/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-document/tests/common/mod.rs`, replace:

```rust
use avandar_tui_document::DocumentPosition;
use avandar_tui_widgets::style::{Palette, Theme};
```

with:

```rust
use avandar_tui_document::{
    Document, DocumentCell, DocumentPosition, DocumentSettings, DocumentState,
};
use avandar_tui_widgets::style::{Palette, Theme};
use ratatui::layout::Size;
```

In `crates/avandar-tui-document/tests/common/mod.rs`, replace:

```rust

/// A place in a document.
```

with:

```rust

/// A view of `document`, laid out for `width` and `height`.
pub fn create_view(document: Document, width: u16, height: u16) -> DocumentState {
    let mut state = DocumentState::new(document, DocumentSettings::default());
    state.lay_out(Size::new(width, height), &dark_theme());
    state
}

/// The same without a cursor.
pub fn create_view_without_cursor(document: Document, width: u16, height: u16) -> DocumentState {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    let mut state = DocumentState::new(document, settings);
    state.lay_out(Size::new(width, height), &dark_theme());
    state
}

/// What the rows of the last layout show.
pub fn drawn_rows(state: &DocumentState) -> Vec<String> {
    state
        .rows()
        .iter()
        .map(|row| line_to_text(row.line()))
        .collect()
}

/// A place in a document.
```

In `crates/avandar-tui-document/tests/common/mod.rs`, replace:

```rust
    DocumentPosition { line, offset }
}
```

with:

```rust
    DocumentPosition { line, offset }
}

/// A cell of a layout.
pub const fn cell(row: usize, column: u32) -> DocumentCell {
    DocumentCell { row, column }
}
```

Create `crates/avandar-tui-document/tests/without_cursor.rs`:

```rust
//! A view without a cursor: motions, keys and calls scroll it.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, LineOverflow,
};
use common::{cell, create_view_without_cursor, dark_theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Size;

const DIGITS: &str = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";

#[test]
fn scrolling_returns_the_rows_moved_and_keeps_the_last_page_full() {
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    assert_eq!(state.scroll_by(2), 2);
    assert_eq!(state.scroll_by(-5), -2);
    assert_eq!(state.scroll_by(i32::MAX), 6);
    assert_eq!(state.scroll_by(1), 0);
    assert_eq!(state.scroll_by(i32::MIN), -6);
    assert_eq!(state.scroll_by(0), 0);
    let mut short = create_view_without_cursor(Document::from_text("a\nb"), 5, 4);
    assert_eq!(short.scroll_by(1), 0);
}

#[test]
fn the_ends_are_the_first_and_the_last_page() {
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    state.scroll_to_end();
    assert_eq!(state.scroll_offset(), cell(6, 0));
    state.scroll_to_start();
    assert_eq!(state.scroll_offset(), cell(0, 0));
}

#[test]
fn the_first_line_in_view_is_kept_across_a_resize() {
    let text = "one two three four\nfive six seven eight\nnine ten eleven twelve\nlast";
    let mut state = create_view_without_cursor(Document::from_text(text), 10, 2);
    state.scroll_by(3);
    let first = state.rows()[state.scroll_offset().row].clone();
    assert_eq!((first.document_line(), first.source_range()), (1, 9..14));
    state.lay_out(Size::new(30, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(1, 0));
    state.lay_out(Size::new(10, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(3, 0));
    state.lay_out(Size::new(10, 20), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 0));
    state.lay_out(Size::new(10, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(3, 0));
}

#[test]
fn motions_scroll() {
    use DocumentMotion::{
        Down, End, HalfPageDown, HalfPageUp, Left, PageDown, PageUp, Right, RowEnd, RowStart,
        Start, Up, WordBack, WordForward,
    };
    let mut state = create_view_without_cursor(Document::from_text(DIGITS), 5, 4);
    let steps = [
        (Down(1), 1),
        (Down(2), 3),
        (Up(1), 2),
        (PageDown, 6),
        (PageDown, 6),
        (HalfPageUp, 4),
        (PageUp, 0),
        (HalfPageDown, 2),
        (End, 6),
        (Start, 0),
        (Left(1), 0),
        (Right(1), 0),
    ];
    for (motion, row) in steps {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(state.scroll_offset(), cell(row, 0), "after {motion:?}");
    }
    for motion in [WordForward(1), WordBack(1), RowStart, RowEnd] {
        assert_eq!(state.apply(motion), DocumentOutcome::Ignored);
    }
}

#[test]
fn sideways_scrolling_stops_at_the_widest_row() {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("0123456789\nabc"), settings);
    state.lay_out(Size::new(4, 2), &dark_theme());
    for (motion, column) in [
        (DocumentMotion::Right(2), 2),
        (DocumentMotion::Right(99), 6),
        (DocumentMotion::Left(1), 5),
        (DocumentMotion::Left(99), 0),
    ] {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(state.scroll_offset(), cell(0, column));
    }
}

fn press(state: &mut DocumentState, code: KeyCode, modifiers: KeyModifiers) -> DocumentOutcome {
    state.handle_key(&KeyEvent::new(code, modifiers))
}

#[test]
fn the_default_keys_scroll() {
    let text = "0\n1\n2\n3\n4\n5";
    let keys = [
        (KeyCode::Down, KeyModifiers::NONE, 1),
        (KeyCode::Up, KeyModifiers::NONE, 0),
        (KeyCode::PageDown, KeyModifiers::NONE, 2),
        (KeyCode::PageUp, KeyModifiers::NONE, 0),
        (KeyCode::End, KeyModifiers::NONE, 4),
        (KeyCode::Home, KeyModifiers::NONE, 0),
        (KeyCode::End, KeyModifiers::CONTROL, 4),
        (KeyCode::Home, KeyModifiers::CONTROL, 0),
    ];
    let mut state = create_view_without_cursor(Document::from_text(text), 5, 2);
    for (code, modifiers, row) in keys {
        assert_eq!(
            press(&mut state, code, modifiers),
            DocumentOutcome::Consumed
        );
        assert_eq!(
            state.scroll_offset(),
            cell(row, 0),
            "after {code} {modifiers}"
        );
    }
    for code in [KeyCode::Left, KeyCode::Right] {
        let outcome = press(&mut state, code, KeyModifiers::NONE);
        assert_eq!(outcome, DocumentOutcome::Ignored);
    }
}
```

Use the three-cell check below as an independent regression. A whole
span containing U+0644 U+0627 can measure one cell while its graphemes
occupy two. A comparison with `Line::render` or `Text::render` alone
can hide an overwritten second cell. Run the focused test with the
original `line.render(row, buffer)` first. Expect X in column 1. Then
use `Buffer::set_line`, which advances by the cells actually written.
Keep the existing broad comparisons for ordinary rows.

Run `cargo test -p avandar-tui-document --test rows_as_lines document_cells_follow_graphemes`
after the widget builds. Check the raw map independently of buffer symbols.

Create `crates/avandar-tui-document/tests/rows_as_lines.rs`:

```rust
//! A view draws the rows it returns as lines, and no others.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, LineOverflow,
};
use common::{FAMILY, dark_theme, drawn_rows, lines_to_text};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect, Size};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

#[test]
fn document_cells_follow_graphemes() {
    use ratatui::style::Color;
    for line in [
        Line::from(vec!["\u{0644}\u{0627}".red(), "X".blue()]),
        Line::from(vec!["\u{0644}".red(), "\u{0627}".red(), "X".blue()]),
    ] {
        let area = Rect::new(0, 0, 3, 1);
        let mut buffer = Buffer::empty(area);
        let mut state = common::create_view_without_cursor(Document::from_lines([line]), 3, 1);
        state.to_widget_mut(&dark_theme()).render(area, &mut buffer);
        let row = &state.rows()[0];
        assert_eq!(row.source_at(0), Some(0..2));
        assert_eq!(row.source_at(1), Some(2..4));
        assert_eq!(row.source_at(2), Some(4..5));
        assert_eq!(row.column_of(4), 2);
        for (column, symbol) in [(0, "\u{0644}"), (1, "\u{0627}"), (2, "X")] {
            assert_eq!(buffer[(column, 0)].symbol(), symbol);
            let expected = if column == 2 { Color::Blue } else { Color::Red };
            assert_eq!(buffer[(column, 0)].fg, expected);
        }
    }
}

fn styled_document() -> Document {
    Document::from_lines([
        Line::from(vec![
            Span::raw("plain "),
            "red words".red(),
            Span::raw(" 界界 end"),
        ]),
        Line::styled("a line with a background", Style::new().on_blue()),
        Line::default(),
        Line::from(format!("tab\tand {FAMILY} family")),
        Line::from("the last line of a document that is longer than a small view"),
    ])
}

/// What `lines` look like in an area of `size`.
fn draw_lines(lines: &[Line<'static>], size: Size) -> Buffer {
    let mut buffer = Buffer::empty(Rect::from((Position::ORIGIN, size)));
    for (line, row) in lines.iter().zip(buffer.area.rows()) {
        line.render(row, &mut buffer);
    }
    buffer
}

fn assert_widget_draws_its_lines(
    document: &Document,
    settings: &DocumentSettings,
    motion: DocumentMotion,
) {
    let theme = dark_theme();
    for width in 0..=40 {
        for height in 0..=12 {
            let size = Size::new(width, height);
            let mut state = DocumentState::new(document.clone(), settings.clone());
            state.lay_out(size, &theme);
            assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
            let lines = state.to_lines(size, &theme);
            let mut buffer = Buffer::empty(Rect::from((Position::ORIGIN, size)));
            state.to_widget_mut(&theme).render(buffer.area, &mut buffer);
            assert_eq!(buffer, draw_lines(&lines, size), "at {size}");
            assert_eq!(
                state.to_lines(size, &theme),
                lines,
                "after drawing at {size}"
            );
        }
    }
}

#[test]
fn the_widget_draws_its_lines_at_every_size() {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(5, 1)).unwrap();
    let text = Document::from_text(format!("界{FAMILY}X"));
    let mut state = common::create_view_without_cursor(text, 5, 1);
    let theme = dark_theme();
    terminal
        .draw(|frame| frame.render_widget(state.to_widget_mut(&theme), frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(0, 0)].symbol(), "界");
    assert_eq!(buffer[(2, 0)].symbol(), common::FIRST_PERSON);
    assert_eq!(buffer[(4, 0)].symbol(), "X");

    let document = styled_document();
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::Down(3));
    settings.text_overflow = LineOverflow::Scroll;
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::Right(7));
}

#[test]
fn a_size_without_cells_gives_no_rows_and_forgets_nothing() {
    let theme = dark_theme();
    let mut state = DocumentState::new(styled_document(), DocumentSettings::default());
    state.lay_out(Size::new(12, 3), &theme);
    let _ = state.apply(DocumentMotion::Down(5));
    let before = state.to_lines(Size::new(12, 3), &theme);
    for size in [Size::new(0, 3), Size::new(12, 0), Size::ZERO] {
        assert_eq!(state.to_lines(size, &theme), []);
        state.lay_out(size, &theme);
        assert_eq!(state.rows().len(), 0);
    }
    assert_eq!(state.to_lines(Size::new(12, 3), &theme), before);
}

#[test]
fn drawing_stays_inside_the_buffer() {
    let mut state = DocumentState::new(styled_document(), DocumentSettings::default());
    let mut buffer = Buffer::empty(Rect::new(0, 0, 10, 4));
    let area = Rect::new(5, 2, 20, 20);
    state.to_widget_mut(&dark_theme()).render(area, &mut buffer);
    assert_eq!(state.page_rows(), 2);
    assert_eq!(drawn_rows(&state)[0], "plain");
}

#[test]
fn a_wide_character_at_the_edge_of_a_sideways_view_is_a_space() {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("a界b界c"), settings);
    let size = Size::new(3, 1);
    state.lay_out(size, &dark_theme());
    let mut shown = Vec::new();
    for _ in 0..5 {
        shown.extend(lines_to_text(&state.to_lines(size, &dark_theme())));
        let _ = state.apply(DocumentMotion::Right(1));
    }
    assert_eq!(shown, ["a界", "界b", " b ", "b界", "界c"]);
}
```

Create `crates/avandar-tui-document/tests/redaction.rs`:

```rust
//! `Debug` shows counts and places, and never a document's text.

mod common;

use std::fmt::Debug;

use avandar_tui_document::{Document, DocumentMotion, DocumentOutcome};
use common::{create_view, dark_theme};
use ratatui::text::Line;

const MARKER: &str = "s3cr3t";

fn assert_no_marker(value: &impl Debug) {
    for shown in [format!("{value:?}"), format!("{value:#?}")] {
        assert!(!shown.contains(MARKER), "{shown}");
        assert!(shown.contains(char::is_numeric), "{shown}");
    }
}

fn assert_document_is_redacted(document: Document) {
    assert_no_marker(&document);
    let mut state = create_view(document, 20, 5);
    assert_eq!(
        state.apply(DocumentMotion::Right(1)),
        DocumentOutcome::Consumed
    );
    assert_no_marker(&state);
    assert_no_marker(&state.rows()[0]);
    assert_no_marker(&state.to_widget_mut(&dark_theme()));
}

#[test]
fn no_type_shows_the_text_it_holds() {
    let text = format!("before {MARKER} after\nsecond {MARKER}");
    assert_document_is_redacted(Document::from_text(text.as_str()));
    assert_document_is_redacted(Document::from_lines([Line::from(text)]));
}
```

In `crates/avandar-tui-document/tests/layout.rs`, replace:

```rust
use avandar_tui_document::Document;
use avandar_tui_widgets::style::{WidthLimit, cell_width};
use common::{FAMILY, FIRST_PERSON, dark_theme, line_to_text, lines_to_text};
```

with:

```rust
use avandar_tui_document::{Document, DocumentSettings, DocumentState, LineOverflow};
use avandar_tui_widgets::style::{WidthLimit, cell_width};
use common::{
    FAMILY, FIRST_PERSON, create_view, dark_theme, drawn_rows, line_to_text, lines_to_text,
};
use ratatui::layout::{Alignment, Size};
use ratatui::text::Line;
```

In `crates/avandar-tui-document/tests/layout.rs`, replace:

```rust
    }
}
```

with:

```rust
    }
}

#[test]
fn an_aligned_line_is_placed_in_the_view() {
    let document = Document::from_lines([
        Line::from("ab").alignment(Alignment::Center),
        Line::from("ab").alignment(Alignment::Right),
        Line::from("ab").alignment(Alignment::Left),
    ]);
    let state = create_view(document, 7, 3);
    assert_eq!(drawn_rows(&state), ["  ab", "     ab", "ab"]);
    assert_eq!(state.rows()[0].source_at(1), None);
    assert_eq!(state.rows()[0].source_at(2), Some(0..1));
    assert_eq!(state.rows()[0].line().alignment, None);
}

#[test]
fn a_line_that_scrolls_keeps_one_row() {
    let mut settings = DocumentSettings::default();
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("one two three\nfour"), settings);
    state.lay_out(Size::new(5, 4), &dark_theme());
    assert_eq!(drawn_rows(&state), ["one two three", "four"]);
    assert!(!state.rows()[0].is_wrapped());
}

#[test]
fn a_row_knows_its_line_and_where_its_text_is() {
    let state = create_view(Document::from_text("x\none two  three"), 8, 4);
    let [_, first, second] = state.rows() else {
        panic!("three rows expected")
    };
    assert_eq!((first.document_line(), second.document_line()), (1, 1));
    assert_eq!((first.is_wrapped(), second.is_wrapped()), (true, false));
    assert_eq!((first.source_range(), second.source_range()), (0..7, 9..14));
    assert_eq!(second.source_at(4), Some(13..14));
    assert_eq!(second.source_at(5), None);
    assert_eq!((second.column_of(11), second.column_of(3)), (2, 5));
}

#[test]
fn every_cell_of_a_character_stands_for_all_of_it() {
    let state = create_view(Document::from_text(format!("a\t界{FAMILY}")), 20, 4);
    let row = &state.rows()[0];
    let cells: Vec<_> = (0..9).map(|column| row.source_at(column)).collect();
    let (tab, wide, family) = (Some(1..2), Some(2..5), Some(5..5 + FAMILY.len()));
    let expected = [
        Some(0..1),
        tab.clone(),
        tab.clone(),
        tab,
        wide.clone(),
        wide,
        family.clone(),
        family,
        None,
    ];
    assert_eq!(cells, expected);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test without_cursor`

Expected: FAIL, does not compile: "unresolved imports
`avandar_tui_document::DocumentMotion`, `avandar_tui_document::DocumentOutcome`,
`avandar_tui_document::DocumentState`".

- [ ] **Step 3: Write the state and the view**

A motion scrolls here, whatever `has_cursor` says. The cursor comes in Task 5.

Create `crates/avandar-tui-document/src/row_window.rs`:

```rust
//! The rows of a layout and the part of them in view, shared by documents and
//! logs.

use std::ops::Range;

use avandar_tui_widgets::style::cell_width;
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use crate::document::row::to_columns;
use crate::document::{DocumentCell, DocumentPosition, DocumentRow};

/// The rows of the last layout, and which of them are in view.
#[derive(Clone, Default)]
pub struct RowWindow {
    rows: Vec<DocumentRow>,
    /// The cell at the top left.
    first: DocumentCell,
    /// The first row before a tall view moved it up. A smaller view goes back
    /// to it.
    wanted_row: usize,
    /// What the wanted row shows, for a layout with other rows.
    anchor: RowAnchor,
    size: Size,
    widest_row: u32,
}

/// The place in the text that the first row in view shows.
#[derive(Clone, Copy, Default)]
struct RowAnchor {
    position: DocumentPosition,
    /// Whether it was the first row of its line, which may be a border.
    is_line_start: bool,
}

impl RowWindow {
    /// Every row.
    pub fn rows(&self) -> &[DocumentRow] {
        &self.rows
    }

    /// The cell at the top left of the view.
    pub const fn first(&self) -> DocumentCell {
        self.first
    }

    /// The size of the last layout.
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Takes the rows of a new layout. What was at the top stays there.
    pub fn set_rows(&mut self, rows: Vec<DocumentRow>) {
        self.widest_row = rows.iter().map(DocumentRow::num_cells).max().unwrap_or(0);
        self.rows = rows;
        self.wanted_row = self.row_of(self.anchor);
    }

    /// Takes the size of the view and keeps its last page full.
    pub fn resize(&mut self, size: Size) {
        self.size = size;
        self.first.row = self.wanted_row.min(self.last_first_row());
        let last_column = self.widest_row.saturating_sub(u32::from(size.width));
        self.first.column = self.first.column.min(last_column);
    }

    /// Scrolls by `rows` and returns the rows moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let before = self.first.row;
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        let row = if rows < 0 {
            before.saturating_sub(distance)
        } else {
            before.saturating_add(distance)
        };
        self.scroll_to_row(row.min(self.last_first_row()));
        let moved = i32::try_from(self.first.row.abs_diff(before)).unwrap_or(i32::MAX);
        if rows < 0 { -moved } else { moved }
    }

    /// Scrolls sideways by `columns` cells, up to the widest row.
    pub fn scroll_sideways(&mut self, columns: i32) {
        let last_column = self.widest_row.saturating_sub(u32::from(self.size.width));
        let column = self.first.column.saturating_add_signed(columns);
        self.first.column = column.min(last_column);
    }

    /// Puts `row` at the top.
    pub fn scroll_to_row(&mut self, row: usize) {
        self.first.row = row;
        self.wanted_row = row;
        self.anchor = self.anchor_of(row);
    }

    /// Puts the first column at the left edge.
    pub const fn scroll_to_first_column(&mut self) {
        self.first.column = 0;
    }

    /// The first row in view when the last row is at the bottom.
    pub fn last_first_row(&self) -> usize {
        self.rows
            .len()
            .saturating_sub(usize::from(self.size.height))
    }

    /// The rows in view, cut to it.
    pub fn visible_lines(&self) -> Vec<Line<'static>> {
        self.rows
            .iter()
            .skip(self.first.row)
            .take(usize::from(self.size.height))
            .map(|row| cut_row(row, self.first.column, self.size.width))
            .collect()
    }

    /// The text between two cells, both included, in either order.
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        let (first, last) = (first.min(last), first.max(last));
        let start = self.rows.get(first.row).map_or_else(
            || self.end(),
            |row| DocumentPosition {
                line: row.document_line(),
                offset: row
                    .text_from(first.column)
                    .map_or_else(|| row.next_start(), |drawn| drawn.source.start),
            },
        );
        let end = self.rows.get(last.row).map_or_else(
            || self.end(),
            |row| DocumentPosition {
                line: row.document_line(),
                offset: row
                    .text_until(last.column)
                    .map_or_else(|| row.source_range().start, |drawn| drawn.source.end),
            },
        );
        start..end.max(start)
    }

    /// The end of the last row's line.
    fn end(&self) -> DocumentPosition {
        self.rows
            .last()
            .map_or_else(DocumentPosition::default, |row| DocumentPosition {
                line: row.document_line(),
                offset: row.next_start(),
            })
    }

    fn anchor_of(&self, row: usize) -> RowAnchor {
        let Some(first) = self.rows.get(row) else {
            return RowAnchor::default();
        };
        let line = first.document_line();
        let above = row.checked_sub(1).and_then(|above| self.rows.get(above));
        RowAnchor {
            position: DocumentPosition {
                line,
                offset: first.source_range().start,
            },
            is_line_start: above.is_none_or(|above| above.document_line() != line),
        }
    }

    fn row_of(&self, anchor: RowAnchor) -> usize {
        let rows = rows_of_line(&self.rows, anchor.position.line);
        if anchor.is_line_start || rows.is_empty() {
            return rows.start.min(self.rows.len().saturating_sub(1));
        }
        let offset = anchor.position.offset;
        let num_before =
            self.rows[rows.clone()].partition_point(|row| row.source_range().start <= offset);
        rows.start + num_before.saturating_sub(1)
    }
}

/// The rows that draw one logical line. Where they would be when none does.
pub fn rows_of_line(rows: &[DocumentRow], line: usize) -> Range<usize> {
    let start = rows.partition_point(|row| row.document_line() < line);
    let end = rows.partition_point(|row| row.document_line() <= line);
    start..end
}

/// The part of a row from `first_column` that fits `width`. A wide character
/// that the edge cuts in half is drawn as a space.
fn cut_row(row: &DocumentRow, first_column: u32, width: u16) -> Line<'static> {
    let end_column = first_column.saturating_add(u32::from(width));
    if first_column == 0 && row.num_cells() <= end_column {
        return row.line().clone();
    }
    let mut column = 0;
    let mut spans = Vec::new();
    for span in &row.line().spans {
        let mut content = String::new();
        for cluster in span.content.graphemes(true) {
            let start = column;
            column += to_columns(cell_width(cluster));
            if start >= first_column && column <= end_column {
                content.push_str(cluster);
            } else {
                let num_visible = column
                    .min(end_column)
                    .saturating_sub(start.max(first_column));
                content.extend((0..num_visible).map(|_| ' '));
            }
        }
        if !content.is_empty() {
            spans.push(Span::styled(content, span.style));
        }
        if column >= end_column {
            break;
        }
    }
    Line::from(spans).style(row.line().style)
}

/// Draws one line per row from the top of `area`.
pub fn render_lines(lines: &[Line<'static>], area: Rect, buffer: &mut Buffer) {
    let area = area.intersection(buffer.area);
    for (line, row) in lines.iter().zip(area.rows()) {
        if row.width > 0 && !line.spans.is_empty() {
            buffer.set_style(row, line.style);
            buffer.set_line(row.x, row.y, line, row.width);
        }
    }
}
```

Create `crates/avandar-tui-document/src/document/motion.rs`:

```rust
//! Moving in a document: the motions and the default keys.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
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

/// The motion of a key by default. Letters are left to the app.
pub fn motion_from_key(key: &KeyEvent, has_cursor: bool) -> Option<DocumentMotion> {
    if key.kind == KeyEventKind::Release {
        return None;
    }
    let motion = match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Up) => DocumentMotion::Up(1),
        (KeyModifiers::NONE, KeyCode::Down) => DocumentMotion::Down(1),
        (KeyModifiers::NONE, KeyCode::Left) if has_cursor => DocumentMotion::Left(1),
        (KeyModifiers::NONE, KeyCode::Right) if has_cursor => DocumentMotion::Right(1),
        (KeyModifiers::NONE, KeyCode::PageUp) => DocumentMotion::PageUp,
        (KeyModifiers::NONE, KeyCode::PageDown) => DocumentMotion::PageDown,
        (KeyModifiers::NONE, KeyCode::Home) if has_cursor => DocumentMotion::RowStart,
        (KeyModifiers::NONE, KeyCode::End) if has_cursor => DocumentMotion::RowEnd,
        (KeyModifiers::NONE | KeyModifiers::CONTROL, KeyCode::Home) => DocumentMotion::Start,
        (KeyModifiers::NONE | KeyModifiers::CONTROL, KeyCode::End) => DocumentMotion::End,
        _ => return None,
    };
    Some(motion)
}

/// Half a page of `height` rows, at least one.
pub const fn half_page(height: u16) -> u16 {
    if height < 2 { 1 } else { height / 2 }
}
```

Create `crates/avandar-tui-document/src/document/state.rs`:

```rust
//! A document being read.

use std::fmt;
use std::ops::Range;

use avandar_tui_widgets::style::Theme;
use crossterm::event::KeyEvent;
use ratatui::layout::Size;
use ratatui::text::Line;

use super::Document;
use super::layout::LayoutRules;
use super::motion::{DocumentMotion, DocumentOutcome, half_page, motion_from_key};
use super::row::{DocumentCell, DocumentRow};
use super::settings::DocumentSettings;
use super::source::DocumentPosition;
use crate::row_window::RowWindow;

#[cfg(test)]
mod tests;

/// A document being read: its content and scroll position. `Debug` shows
/// counts and positions and no text.
#[derive(Clone)]
pub struct DocumentState {
    document: Document,
    settings: DocumentSettings,
    window: RowWindow,
    /// The width and theme the rows were laid out for.
    layout_key: Option<(u16, Theme)>,
    #[cfg(test)]
    num_layouts: usize,
}

impl DocumentState {
    /// Starts at the top of `document`.
    #[must_use]
    pub fn new(document: Document, settings: DocumentSettings) -> Self {
        Self {
            document,
            settings,
            window: RowWindow::default(),
            layout_key: None,
            #[cfg(test)]
            num_layouts: 0,
        }
    }

    /// What is being shown.
    #[must_use]
    pub const fn document(&self) -> &Document {
        &self.document
    }

    /// How the view behaves.
    #[must_use]
    pub const fn settings(&self) -> &DocumentSettings {
        &self.settings
    }

    /// Shows other content. The scroll position stays where it is, moved back
    /// only as far as the new content requires.
    pub fn replace_document(&mut self, document: Document) {
        self.document = document;
        if let Some((_, theme)) = self.layout_key.take() {
            self.lay_out(self.window.size(), &theme);
        }
    }

    /// Lays the document out for a view of `size`, records its height as the
    /// page size, and keeps the last page full. Drawing does this. A host that
    /// uses only lines calls it before it handles keys. The same arguments
    /// again cost nothing.
    pub fn lay_out(&mut self, size: Size, theme: &Theme) {
        let has_cells = size.width > 0 && size.height > 0;
        let key = has_cells.then_some((size.width, *theme));
        if self.layout_key != key {
            let rules = LayoutRules {
                width: if has_cells { size.width } else { 0 },
                theme,
                settings: &self.settings,
            };
            self.window.set_rows(self.document.lay_out(rules));
            self.layout_key = key;
            #[cfg(test)]
            {
                self.num_layouts += 1;
            }
        }
        self.window.resize(size);
    }

    /// The rows inside a view of `size`, cut to it on both sides. Fewer rows
    /// than its height when the document ends first. This is exactly what
    /// [`DocumentView`](crate::DocumentView) draws.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let is_current =
            self.layout_key == Some((size.width, *theme)) && self.window.size() == size;
        if is_current {
            return self.window.visible_lines();
        }
        let mut state = self.clone();
        state.lay_out(size, theme);
        state.window.visible_lines()
    }

    /// Every row of the last layout.
    #[must_use]
    pub fn rows(&self) -> &[DocumentRow] {
        self.window.rows()
    }

    /// The cell shown at the top left of the view.
    #[must_use]
    pub const fn scroll_offset(&self) -> DocumentCell {
        self.window.first()
    }

    /// The text between two cells of the last layout, both included, as
    /// positions for [`Document::source_text`].
    #[must_use]
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        self.window.positions_between(first, last)
    }

    /// Scrolls.
    pub fn apply(&mut self, motion: DocumentMotion) -> DocumentOutcome {
        self.scroll_with(motion)
    }

    /// Handles the arrows, Page Up, Page Down, Home and End, the last two with
    /// Ctrl too, and ignores every other key. Without a cursor Left and Right
    /// are ignored as well.
    pub fn handle_key(&mut self, key: &KeyEvent) -> DocumentOutcome {
        motion_from_key(key, self.settings.has_cursor)
            .map_or(DocumentOutcome::Ignored, |motion| self.apply(motion))
    }

    /// A motion in a view without a cursor.
    fn scroll_with(&mut self, motion: DocumentMotion) -> DocumentOutcome {
        let height = self.window.size().height;
        let rows = match motion {
            DocumentMotion::Up(count) => -i32::from(count),
            DocumentMotion::Down(count) => i32::from(count),
            DocumentMotion::HalfPageUp => -i32::from(half_page(height)),
            DocumentMotion::HalfPageDown => i32::from(half_page(height)),
            DocumentMotion::PageUp => -i32::from(height),
            DocumentMotion::PageDown => i32::from(height),
            DocumentMotion::Start => i32::MIN,
            DocumentMotion::End => i32::MAX,
            DocumentMotion::Left(count) => {
                self.window.scroll_sideways(-i32::from(count));
                0
            }
            DocumentMotion::Right(count) => {
                self.window.scroll_sideways(i32::from(count));
                0
            }
            DocumentMotion::WordForward(_)
            | DocumentMotion::WordBack(_)
            | DocumentMotion::RowStart
            | DocumentMotion::RowEnd => return DocumentOutcome::Ignored,
        };
        self.window.scroll_by(rows);
        DocumentOutcome::Consumed
    }

    /// Scrolls by `rows`, negative toward the start, and returns the rows
    /// moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.window.scroll_by(rows)
    }

    /// Shows the first row.
    pub fn scroll_to_start(&mut self) {
        self.scroll_to_edge(0);
    }

    /// Shows the last row.
    pub fn scroll_to_end(&mut self) {
        self.scroll_to_edge(self.window.last_first_row());
    }

    fn scroll_to_edge(&mut self, row: usize) {
        self.window.scroll_to_row(row);
        self.window.scroll_to_first_column();
    }

    /// The height given to the last layout. 0 before the first.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.window.size().height
    }
}

impl fmt::Debug for DocumentState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DocumentState")
            .field("document", &self.document)
            .field("settings", &self.settings)
            .field("num_rows", &self.rows().len())
            .field("scroll_offset", &self.scroll_offset())
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-document/src/document/state/tests.rs`:

```rust
//! How often a document is laid out.

use avandar_tui_widgets::style::{Palette, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::widgets::Widget;

use super::DocumentState;
use crate::{Document, DocumentMotion, DocumentOutcome, DocumentSettings};

const DARK: Theme = Theme::from_palette(Palette::Dark);

fn create_state() -> DocumentState {
    let document = Document::from_text("one two three four five\nsix seven eight");
    DocumentState::new(document, DocumentSettings::default())
}

#[test]
fn draws_motions_and_heights_share_one_layout() {
    let mut state = create_state();
    for height in [3, 3, 5, 1] {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 10, height));
        state.to_widget_mut(&DARK).render(buffer.area, &mut buffer);
        state.lay_out(Size::new(10, height), &DARK);
        assert_eq!(
            state.apply(DocumentMotion::Down(1)),
            DocumentOutcome::Consumed
        );
        state.scroll_by(1);
    }
    assert_eq!(state.num_layouts, 1);
}

#[test]
fn a_width_a_theme_or_a_document_lays_out_again() {
    let mut state = create_state();
    state.lay_out(Size::new(10, 3), &DARK);
    state.lay_out(Size::new(11, 3), &DARK);
    assert_eq!(state.num_layouts, 2);
    state.lay_out(Size::new(11, 3), &Theme::from_palette(Palette::Light));
    assert_eq!(state.num_layouts, 3);
    state.replace_document(Document::from_text("other"));
    assert_eq!(state.num_layouts, 4);
    assert_eq!(state.rows().len(), 1);
}
```

Create `crates/avandar-tui-document/src/document/view.rs`:

```rust
//! Drawing a document.

use avandar_tui_widgets::style::Theme;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::state::DocumentState;
use crate::row_window::render_lines;

/// Draws a [`DocumentState`]. Made by [`DocumentState::to_widget_mut`].
/// `Debug` shows what the state's does.
#[derive(Debug)]
pub struct DocumentView<'a> {
    state: &'a mut DocumentState,
    theme: &'a Theme,
}

impl DocumentState {
    /// The view, drawn with `theme`. Drawing keeps the layout it made.
    pub const fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> DocumentView<'a> {
        DocumentView { state: self, theme }
    }
}

impl Widget for DocumentView<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area);
        self.state.lay_out(area.as_size(), self.theme);
        let lines = self.state.to_lines(area.as_size(), self.theme);
        render_lines(&lines, area, buffer);
    }
}
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust
pub mod logical_line;
```

with:

```rust
pub mod logical_line;
pub mod motion;
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust
pub mod source;

```

with:

```rust
pub mod source;
pub mod state;
pub mod view;

pub use motion::{DocumentMotion, DocumentOutcome};
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust
pub use source::DocumentPosition;
```

with:

```rust
pub use source::DocumentPosition;
pub use state::DocumentState;
pub use view::DocumentView;
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust

pub use document::{
    Document, DocumentCell, DocumentPosition, DocumentRow, DocumentSettings, LineOverflow,
```

with:

```rust
mod row_window;

pub use document::{
    Document, DocumentCell, DocumentMotion, DocumentOutcome, DocumentPosition, DocumentRow,
    DocumentSettings, DocumentState, DocumentView, LineOverflow,
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document`

Expected: PASS, 34 tests: 2 in the crate, 10 in `layout`, 1 in `redaction`, 5
in `rows_as_lines`, 1 in `settings`, 9 in `source`, 6 in `without_cursor`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): scroll a document, as lines or as a widget"
```

### Task 5: The cursor

**Files:**

- Change: `src/document/motion.rs`, `src/document/state.rs`,
  `src/document/source.rs`, `src/row_window.rs`
- Test: `tests/cursor.rs`, `tests/motions.rs`, `tests/scrolling.rs`,
  `tests/rows_as_lines.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/cursor.rs`:

```rust
//! The cursor is a place in the text.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState,
};
use common::{FAMILY, cell, create_view, create_view_without_cursor, dark_theme, position};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

fn apply(state: &mut DocumentState, motion: DocumentMotion) {
    assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
}

#[test]
fn it_starts_at_the_first_character() {
    let state = create_view(Document::from_text("one\ntwo"), 10, 5);
    assert_eq!(state.cursor(), Some(position(0, 0)));
    assert_eq!(state.cursor_cell(), Some(cell(0, 0)));
}

#[test]
fn it_stays_on_its_character_at_every_width() {
    let text = "one two three four five six seven eight nine ten eleven";
    let mut state = create_view(Document::from_text(text), 20, 3);
    apply(&mut state, DocumentMotion::WordForward(8));
    let place = position(0, text.find("nine").unwrap());
    for width in [3, 4, 5, 7, 10, 13, 17, 25, 40, 80, 20] {
        state.lay_out(Size::new(width, 3), &dark_theme());
        assert_eq!(state.cursor(), Some(place));
        let cell = state.cursor_cell().unwrap();
        let row = &state.rows()[cell.row];
        let source = row.source_at(cell.column).unwrap();
        assert_eq!((source.start, source.len()), (place.offset, 1));
    }
    assert_eq!(state.cursor_cell(), Some(cell(2, 0)));
}

#[test]
fn it_never_stands_inside_a_wide_character() {
    let flags = "\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x";
    let mut regrouped = create_view(Document::from_text(flags), 4, 2);
    for motion in [DocumentMotion::Right(1), DocumentMotion::Right(1), DocumentMotion::Left(1)] {
        apply(&mut regrouped, motion);
        assert_ne!(regrouped.cursor(), Some(position(0, 11)));
    }
    let mut state = create_view(Document::from_text(format!("a界{FAMILY}b\nabcdef")), 10, 5);
    let mut columns = Vec::new();
    for _ in 0..5 {
        columns.push(state.cursor_cell().unwrap().column);
        apply(&mut state, DocumentMotion::Right(1));
    }
    assert_eq!(columns, [0, 1, 3, 5, 6]);
    apply(&mut state, DocumentMotion::Down(1));
    apply(&mut state, DocumentMotion::Left(4));
    assert_eq!(state.cursor_cell(), Some(cell(1, 1)));
    apply(&mut state, DocumentMotion::Right(1));
    apply(&mut state, DocumentMotion::Up(1));
    assert_eq!(state.cursor(), Some(position(0, 1)));
    assert_eq!(state.cursor_cell(), Some(cell(0, 1)));
}

#[test]
fn a_place_the_wrap_dropped_is_shown_on_the_next_row() {
    let mut state = create_view(Document::from_text("one two  three"), 20, 5);
    apply(&mut state, DocumentMotion::Right(8));
    assert_eq!(state.cursor_cell(), Some(cell(0, 8)));
    state.lay_out(Size::new(8, 5), &dark_theme());
    assert_eq!(state.cursor(), Some(position(0, 8)));
    assert_eq!(state.cursor_cell(), Some(cell(1, 0)));
    state.lay_out(Size::new(20, 5), &dark_theme());
    assert_eq!(state.cursor_cell(), Some(cell(0, 8)));
}

#[test]
fn it_can_stand_after_the_last_character_when_there_is_a_cell() {
    let mut state = create_view(Document::from_text("abc\nabcde"), 5, 5);
    apply(&mut state, DocumentMotion::Right(9));
    assert_eq!(state.cursor(), Some(position(0, 3)));
    apply(&mut state, DocumentMotion::Left(1));
    assert_eq!(state.cursor(), Some(position(0, 2)));
    apply(&mut state, DocumentMotion::Down(1));
    apply(&mut state, DocumentMotion::Right(9));
    assert_eq!(state.cursor(), Some(position(1, 4)));
}

#[test]
fn it_passes_over_the_blanks_of_an_aligned_line() {
    let line = Line::from("ab").right_aligned();
    let mut state = create_view(Document::from_lines([line, Line::default()]), 6, 3);
    assert_eq!(state.cursor_cell(), Some(cell(0, 4)));
    apply(&mut state, DocumentMotion::Down(1));
    assert_eq!(state.cursor_cell(), Some(cell(1, 0)));
    apply(&mut state, DocumentMotion::Up(1));
    assert_eq!(state.cursor_cell(), Some(cell(0, 4)));
}

#[test]
fn it_moves_back_only_as_far_as_new_content_requires() {
    let mut state = create_view(Document::from_text("one\ntwo\nthree four"), 20, 2);
    apply(&mut state, DocumentMotion::Down(2));
    apply(&mut state, DocumentMotion::Right(7));
    state.replace_document(Document::from_text("one\ntwo\nthree four five"));
    assert_eq!(state.cursor(), Some(position(2, 7)));
    assert_eq!(state.scroll_offset(), cell(1, 0));
    state.replace_document(Document::from_text(format!("one\ntwo\nthree {FAMILY}")));
    assert_eq!(state.cursor(), Some(position(2, 6)));
    state.replace_document(Document::from_text("one\nab"));
    assert_eq!(state.cursor(), Some(position(1, 2)));
    assert_eq!(state.scroll_offset(), cell(0, 0));
    state.replace_document(Document::from_text(""));
    assert_eq!(state.cursor(), Some(position(0, 0)));
    assert_eq!(state.cursor_cell(), None);
}

#[test]
fn its_place_on_screen_follows_the_scroll_position() {
    let area = Rect::new(3, 2, 10, 2);
    let mut state = create_view(Document::from_text("one\ntwo\nthree"), 10, 2);
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(3, 2))
    );
    apply(&mut state, DocumentMotion::Down(2));
    apply(&mut state, DocumentMotion::Right(1));
    assert_eq!(state.cursor_screen_position(area), None);
    state.lay_out(area.as_size(), &dark_theme());
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(4, 3))
    );
}

#[test]
fn a_view_without_one_has_none() {
    let state = create_view_without_cursor(Document::from_text("one"), 10, 2);
    assert_eq!(state.cursor(), None);
    assert_eq!(state.cursor_cell(), None);
    assert_eq!(state.cursor_screen_position(Rect::new(0, 0, 10, 2)), None);
}

#[test]
fn an_empty_document_and_a_state_before_its_layout_have_no_cursor_cell() {
    let mut state = DocumentState::new(Document::from_text("one two"), DocumentSettings::default());
    apply(&mut state, DocumentMotion::WordForward(1));
    apply(&mut state, DocumentMotion::End);
    assert_eq!(state.cursor(), Some(position(0, 0)));
    assert_eq!(state.cursor_cell(), None);
    let mut empty = create_view(Document::from_text(""), 10, 2);
    apply(&mut empty, DocumentMotion::Down(1));
    assert_eq!(empty.cursor_cell(), None);
}
```

Create `crates/avandar-tui-document/tests/motions.rs`:

```rust
//! Every motion of a cursor.

mod common;

use avandar_tui_document::{Document, DocumentMotion, DocumentOutcome, DocumentState};
use common::{create_view, dark_theme, position};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

/// `one two` wraps at width 7: rows `one two`, `three`, ``, `four`.
const TEXT: &str = "one two three\n\nfour";

fn cursor_after(state: &mut DocumentState, motions: &[DocumentMotion]) -> (usize, u32) {
    for motion in motions {
        assert_eq!(state.apply(*motion), DocumentOutcome::Consumed);
    }
    let cell = state.cursor_cell().unwrap();
    (cell.row, cell.column)
}

fn land(motions: &[DocumentMotion]) -> (usize, u32) {
    cursor_after(&mut create_view(Document::from_text(TEXT), 7, 2), motions)
}

#[test]
fn rows_and_characters() {
    use DocumentMotion::{Down, Left, Right, Up};
    assert_eq!(land(&[Down(1)]), (1, 0));
    assert_eq!(land(&[Down(3)]), (3, 0));
    assert_eq!(land(&[Down(99), Up(2)]), (1, 0));
    assert_eq!(land(&[Down(99), Up(99)]), (0, 0));
    assert_eq!(land(&[Right(4)]), (0, 4));
    assert_eq!(land(&[Right(99)]), (0, 6));
    assert_eq!(land(&[Right(4), Left(3)]), (0, 1));
    assert_eq!(land(&[Right(4), Left(99)]), (0, 0));
    assert_eq!(land(&[Down(1), Left(1)]), (1, 0));
}

#[test]
fn a_count_of_zero_moves_nothing() {
    use DocumentMotion::{Down, Left, Right, Up, WordBack, WordForward};
    for motion in [
        Down(0),
        Up(0),
        Left(0),
        Right(0),
        WordForward(0),
        WordBack(0),
    ] {
        assert_eq!(land(&[Down(1), Right(2), motion]), (1, 2));
    }
}

#[test]
fn a_column_is_kept_past_shorter_rows() {
    use DocumentMotion::{Down, Left, Right, RowEnd, Up};
    let text = "abcdefgh\nab\n\nabcdefgh";
    let mut state = create_view(Document::from_text(text), 20, 9);
    assert_eq!(cursor_after(&mut state, &[Right(6), Down(1)]), (1, 1));
    assert_eq!(cursor_after(&mut state, &[Down(1)]), (2, 0));
    assert_eq!(cursor_after(&mut state, &[Down(1)]), (3, 6));
    assert_eq!(cursor_after(&mut state, &[Up(2), Left(1), Up(1)]), (0, 0));
    assert_eq!(cursor_after(&mut state, &[RowEnd, Down(3)]), (3, 7));
}

#[test]
fn words_cross_rows_and_lines() {
    use DocumentMotion::{WordBack, WordForward};
    assert_eq!(land(&[WordForward(1)]), (0, 4));
    assert_eq!(land(&[WordForward(2)]), (1, 0));
    assert_eq!(land(&[WordForward(3)]), (3, 0));
    assert_eq!(land(&[WordForward(4)]), (3, 3));
    assert_eq!(land(&[WordForward(4), WordBack(1)]), (3, 0));
    assert_eq!(land(&[WordForward(4), WordBack(2)]), (1, 0));
    assert_eq!(land(&[WordForward(4), WordBack(99)]), (0, 0));
}

#[test]
fn a_word_starts_after_whitespace_only() {
    use DocumentMotion::WordForward;
    let text = "  a-b, c\t\u{200B}d";
    let mut state = create_view(Document::from_text(text), 40, 2);
    let mut offsets = Vec::new();
    for _ in 0..3 {
        cursor_after(&mut state, &[WordForward(1)]);
        offsets.push(state.cursor().unwrap().offset);
    }
    let last = text.find('d').unwrap();
    assert_eq!(offsets, [2, 7, last]);
}

#[test]
fn pages_and_ends() {
    use DocumentMotion::{
        Down, End, HalfPageDown, HalfPageUp, PageDown, PageUp, Right, RowEnd, RowStart, Start,
    };
    assert_eq!(land(&[PageDown]), (2, 0));
    assert_eq!(land(&[PageDown, PageDown]), (3, 0));
    assert_eq!(land(&[End, PageUp]), (1, 0));
    assert_eq!(land(&[HalfPageDown]), (1, 0));
    assert_eq!(land(&[End, HalfPageUp]), (2, 0));
    assert_eq!(land(&[Right(3), End]), (3, 0));
    assert_eq!(land(&[End, Start]), (0, 0));
    assert_eq!(land(&[Down(1), RowEnd]), (1, 4));
    assert_eq!(land(&[Down(1), RowEnd, RowStart]), (1, 0));
    assert_eq!(land(&[Down(2), RowEnd]), (2, 0));
}

#[test]
fn half_a_page_is_at_least_one_row() {
    let mut state = create_view(Document::from_text("a\nb\nc"), 5, 1);
    assert_eq!(
        cursor_after(&mut state, &[DocumentMotion::HalfPageDown]),
        (1, 0)
    );
}

#[test]
fn a_page_is_the_hosts_own_height_without_drawing() {
    let text = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";
    let mut state = create_view(Document::from_text(text), 5, 4);
    assert_eq!(state.page_rows(), 4);
    assert_eq!(
        cursor_after(&mut state, &[DocumentMotion::PageDown]),
        (4, 0)
    );
    state.lay_out(Size::new(5, 3), &dark_theme());
    assert_eq!(state.page_rows(), 3);
    assert_eq!(
        cursor_after(&mut state, &[DocumentMotion::PageDown]),
        (7, 0)
    );
}

fn press(state: &mut DocumentState, code: KeyCode, modifiers: KeyModifiers) -> DocumentOutcome {
    state.handle_key(&KeyEvent::new(code, modifiers))
}

#[test]
fn the_default_keys_move_a_cursor() {
    let text = "one two\nthree\nfour\nfive";
    let keys = [
        (KeyCode::Down, KeyModifiers::NONE, position(1, 0)),
        (KeyCode::Right, KeyModifiers::NONE, position(1, 1)),
        (KeyCode::Left, KeyModifiers::NONE, position(1, 0)),
        (KeyCode::End, KeyModifiers::NONE, position(1, 4)),
        (KeyCode::Home, KeyModifiers::NONE, position(1, 0)),
        (KeyCode::PageDown, KeyModifiers::NONE, position(3, 0)),
        (KeyCode::PageUp, KeyModifiers::NONE, position(1, 0)),
        (KeyCode::Up, KeyModifiers::NONE, position(0, 0)),
        (KeyCode::End, KeyModifiers::CONTROL, position(3, 0)),
        (KeyCode::Home, KeyModifiers::CONTROL, position(0, 0)),
    ];
    let mut state = create_view(Document::from_text(text), 10, 2);
    for (code, modifiers, place) in keys {
        assert_eq!(
            press(&mut state, code, modifiers),
            DocumentOutcome::Consumed
        );
        assert_eq!(state.cursor(), Some(place), "after {code} {modifiers}");
    }
}

#[test]
fn every_other_key_is_left_to_the_app() {
    let mut state = create_view(Document::from_text(TEXT), 10, 2);
    let keys = [
        (KeyCode::Char('j'), KeyModifiers::NONE),
        (KeyCode::Char(' '), KeyModifiers::NONE),
        (KeyCode::Enter, KeyModifiers::NONE),
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Down, KeyModifiers::ALT),
        (KeyCode::Right, KeyModifiers::CONTROL),
        (KeyCode::Down, KeyModifiers::SHIFT),
        (KeyCode::PageDown, KeyModifiers::CONTROL),
    ];
    for (code, modifiers) in keys {
        assert_eq!(press(&mut state, code, modifiers), DocumentOutcome::Ignored);
    }
    let release = KeyEvent::new_with_kind(KeyCode::Down, KeyModifiers::NONE, KeyEventKind::Release);
    assert_eq!(state.handle_key(&release), DocumentOutcome::Ignored);
    assert_eq!(state.cursor(), Some(position(0, 0)));
    let repeat = KeyEvent::new_with_kind(KeyCode::Down, KeyModifiers::NONE, KeyEventKind::Repeat);
    assert_eq!(state.handle_key(&repeat), DocumentOutcome::Consumed);
}
```

Create `crates/avandar-tui-document/tests/scrolling.rs`:

```rust
//! The scroll position follows the cursor, and takes it along.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, LineOverflow,
};
use common::{cell, create_view, dark_theme, lines_to_text, position};
use ratatui::layout::Size;

const DIGITS: &str = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";

fn lay_out_after(state: &mut DocumentState, motion: DocumentMotion) -> usize {
    assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
    let size = Size::new(5, state.page_rows());
    state.lay_out(size, &dark_theme());
    state.scroll_offset().row
}

#[test]
fn it_follows_the_cursor_by_the_smallest_distance() {
    let mut state = create_view(Document::from_text(DIGITS), 5, 4);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::Down(3)), 0);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::Down(1)), 1);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::Up(3)), 1);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::Up(1)), 0);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::End), 6);
}

#[test]
fn lines_for_a_view_follow_a_motion_before_the_next_layout() {
    let mut state = create_view(Document::from_text(DIGITS), 5, 3);
    let _ = state.apply(DocumentMotion::Down(5));
    let lines = state.to_lines(Size::new(5, 3), &dark_theme());
    assert_eq!(lines_to_text(&lines), ["3", "4", "5"]);
    assert_eq!(state.scroll_offset(), cell(0, 0));
}

#[test]
fn it_carries_a_cursor_that_would_leave_the_view() {
    let mut state = create_view(Document::from_text("abc\nabc\na\nabc\nabc\nabc"), 5, 2);
    let _ = state.apply(DocumentMotion::Right(2));
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.cursor(), Some(position(1, 2)));
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.cursor(), Some(position(2, 0)));
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.cursor(), Some(position(3, 2)));
    assert_eq!(state.scroll_by(-3), -3);
    assert_eq!(state.cursor(), Some(position(1, 2)));
    state.lay_out(Size::new(5, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 0));
}

#[test]
fn the_ends_take_the_cursor_with_them() {
    let mut state = create_view(Document::from_text(DIGITS), 5, 4);
    state.scroll_to_end();
    assert_eq!(state.scroll_offset(), cell(6, 0));
    assert_eq!(state.cursor(), Some(position(9, 0)));
    state.scroll_to_start();
    assert_eq!(state.scroll_offset(), cell(0, 0));
    assert_eq!(state.cursor(), Some(position(0, 0)));
}

#[test]
fn it_follows_the_cursor_sideways_or_a_chosen_column() {
    let mut settings = DocumentSettings::default();
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("0123456789abcdefghij"), settings);
    let size = Size::new(5, 1);
    state.lay_out(size, &dark_theme());
    let _ = state.apply(DocumentMotion::Right(7));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 3));
    state.follow_column(Some(15));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 11));
    state.follow_column(None);
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 7));
    let _ = state.apply(DocumentMotion::Right(99));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 16));
}
```

In `crates/avandar-tui-document/tests/rows_as_lines.rs`, replace:

```rust
    settings.has_cursor = false;
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::Down(3));
    settings.text_overflow = LineOverflow::Scroll;
```

with:

```rust
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::Down(3));
    settings.text_overflow = LineOverflow::Scroll;
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::RowEnd);
    settings.has_cursor = false;
```

In `crates/avandar-tui-document/tests/rows_as_lines.rs`, replace:

```rust
        assert_eq!(state.rows().len(), 0);
```

with:

```rust
        assert_eq!(state.rows().len(), 0);
        assert_eq!(state.cursor_cell(), None);
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test cursor`

Expected: FAIL, does not compile: "no method named `cursor` found for struct
`DocumentState`" and the same for `cursor_cell`.

- [ ] **Step 3: Write where a motion lands**

The cursor is a position in the text. Its cell is looked up in the rows each
time, so nothing has to be moved when the width changes. `Start` and `End` go to
the first character of the row they land on.

In `crates/avandar-tui-document/src/document/source.rs`, replace:

```rust

use unicode_segmentation::UnicodeSegmentation;
```

with:

```rust

use avandar_tui_widgets::style::text_to_portable;
use unicode_segmentation::UnicodeSegmentation;
```

In `crates/avandar-tui-document/src/document/source.rs`, replace:

```rust
        join_lines(lines, range)
```

with:

```rust
        join_lines(lines, range)
    }

    /// The nearest place that exists: not past the end, and at the start of a
    /// cluster.
    pub(crate) fn clamp_position(&self, position: DocumentPosition) -> DocumentPosition {
        clamp_position(&self.lines, position, false)
```

In `crates/avandar-tui-document/src/document/source.rs`, replace:

```rust
        offset,
    }
}
```

with:

```rust
        offset,
    }
}

/// Where each word of `text` starts: at a character that follows whitespace
/// or starts the line.
pub fn word_starts(text: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut is_after_blank = true;
    for (offset, cluster) in text.grapheme_indices(true) {
        let drawn = text_to_portable(cluster);
        if drawn.is_empty() {
            continue;
        }
        let is_blank = drawn.trim().is_empty();
        if is_after_blank && !is_blank {
            starts.push(offset);
        }
        is_after_blank = is_blank;
    }
    starts
}

/// Where the last character of `text` starts, with what draws nothing after
/// it. 0 for an empty text.
pub fn last_character_start(text: &str) -> usize {
    text.grapheme_indices(true)
        .rev()
        .find(|(_, cluster)| !text_to_portable(cluster).is_empty())
        .map_or(0, |(start, _)| start)
}
```

In `crates/avandar-tui-document/src/document/motion.rs`, replace:

```rust
//! Moving in a document: the motions and the default keys.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
//! Moving in a document: the motions, the default keys, and where a motion
//! puts the cursor.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

use super::Document;
use super::row::{DocumentCell, DocumentRow};
use super::source::{DocumentPosition, last_character_start, word_starts};
use crate::row_window::rows_of_line;

```

In `crates/avandar-tui-document/src/document/motion.rs`, replace:

```rust
    if height < 2 { 1 } else { height / 2 }
}
```

with:

```rust
    if height < 2 { 1 } else { height / 2 }
}

/// A cursor, and the column it goes back to after a shorter row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cursor {
    /// Its place in the text.
    pub position: DocumentPosition,
    /// The column the reader chose. `None` while it is the cursor's own.
    pub chosen_column: Option<u32>,
}

/// What a cursor moves in: a document and its rows in a view.
#[derive(Clone, Copy)]
pub struct CursorSpace<'a> {
    /// The document.
    pub document: &'a Document,
    /// All of its rows.
    pub rows: &'a [DocumentRow],
    /// The size of the view.
    pub size: Size,
}

/// Which way to look for a row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
}

impl CursorSpace<'_> {
    /// Where `motion` puts the cursor.
    pub fn land(self, cursor: Cursor, motion: DocumentMotion) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position) else {
            return cursor;
        };
        let height = self.size.height;
        let page = |rows, direction| self.land_on_page(cursor, cell, rows, direction);
        match motion {
            DocumentMotion::Up(0)
            | DocumentMotion::Down(0)
            | DocumentMotion::Left(0)
            | DocumentMotion::Right(0) => cursor,
            DocumentMotion::Up(count) => self.land_on_row(cursor, cell, count, Direction::Up),
            DocumentMotion::Down(count) => self.land_on_row(cursor, cell, count, Direction::Down),
            DocumentMotion::HalfPageUp => page(half_page(height), Direction::Up),
            DocumentMotion::HalfPageDown => page(half_page(height), Direction::Down),
            DocumentMotion::PageUp => page(height, Direction::Up),
            DocumentMotion::PageDown => page(height, Direction::Down),
            DocumentMotion::Left(count) => self.land_left(cell, count),
            DocumentMotion::Right(count) => self.land_right(cell, count),
            DocumentMotion::WordForward(count) => self.land_on_later_word(cursor, count),
            DocumentMotion::WordBack(count) => self.land_on_earlier_word(cursor, count),
            DocumentMotion::Start => self.land_near(0, Direction::Down, 0),
            DocumentMotion::End => self.land_near(self.rows.len() - 1, Direction::Up, 0),
            DocumentMotion::RowStart => self.land_in_row(cell.row, 0),
            DocumentMotion::RowEnd => self.land_in_row(cell.row, u32::MAX),
        }
    }

    /// The cursor on the row nearest to its own among `first..end`, in the
    /// column the reader chose.
    pub fn carry_into(self, cursor: Cursor, first: usize, end: usize) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position) else {
            return cursor;
        };
        let (row, direction) = if cell.row < first {
            (first, Direction::Down)
        } else if cell.row >= end {
            (end.saturating_sub(1), Direction::Up)
        } else {
            return cursor;
        };
        let column = cursor.chosen_column.unwrap_or(cell.column);
        keep_column(self.land_near(row, direction, column), column)
    }

    /// `count` rows on, not counting borders.
    fn land_on_row(
        self,
        cursor: Cursor,
        cell: DocumentCell,
        count: u16,
        direction: Direction,
    ) -> Cursor {
        let is_text_row = |row: &usize| !self.rows[*row].is_border();
        let count = usize::from(count);
        let row = match direction {
            Direction::Up => (0..cell.row).rev().filter(is_text_row).take(count).last(),
            Direction::Down => (cell.row + 1..self.rows.len())
                .filter(is_text_row)
                .take(count)
                .last(),
        };
        let column = cursor.chosen_column.unwrap_or(cell.column);
        keep_column(self.land_in_row(row.unwrap_or(cell.row), column), column)
    }

    /// `num_rows` rows on, borders included.
    fn land_on_page(
        self,
        cursor: Cursor,
        cell: DocumentCell,
        num_rows: u16,
        direction: Direction,
    ) -> Cursor {
        let num_rows = usize::from(num_rows);
        let row = match direction {
            Direction::Up => cell.row.saturating_sub(num_rows),
            Direction::Down => (cell.row + num_rows).min(self.rows.len() - 1),
        };
        let column = cursor.chosen_column.unwrap_or(cell.column);
        keep_column(self.land_near(row, direction, column), column)
    }

    /// The row with text nearest to `row`, looking in `direction` first.
    fn land_near(self, row: usize, direction: Direction, column: u32) -> Cursor {
        let row = find_text_row(self.rows, row, direction).unwrap_or(row);
        self.land_in_row(row, column)
    }

    /// Cell ranges can end inside an original grapheme. Only the reader's
    /// position is rounded here. The row's source map stays exact.
    fn at_source(self, row: &DocumentRow, offset: usize, forward: bool) -> Cursor {
        let text = self.document.line_text(row.document_line()).unwrap_or_default();
        create_cursor(row, super::source::snap_offset(text, offset, forward))
    }

    /// The character of `row` at `column`, or the nearest one.
    fn land_in_row(self, row: usize, column: u32) -> Cursor {
        let row = &self.rows[row];
        let drawn = row.text_until(column).or_else(|| row.text_from(column));
        self.at_source(
            row,
            drawn.map_or_else(|| row.source_range().start, |drawn| drawn.source.start),
            false,
        )
    }

    fn land_left(self, cell: DocumentCell, count: u16) -> Cursor {
        let row = &self.rows[cell.row];
        let starts: Vec<usize> = row
            .drawn_text()
            .take_while(|drawn| drawn.column < cell.column)
            .map(|drawn| drawn.source.start)
            .collect();
        let index = starts.len().saturating_sub(usize::from(count));
        starts.get(index).map_or_else(
            || self.land_in_row(cell.row, cell.column),
            |start| self.at_source(row, *start, false),
        )
    }

    fn land_right(self, cell: DocumentCell, count: u16) -> Cursor {
        let row = &self.rows[cell.row];
        let mut num_left = count;
        let mut landed = None;
        for drawn in row.drawn_text().filter(|drawn| drawn.column > cell.column) {
            landed = Some(drawn.source.start);
            num_left -= 1;
            if num_left == 0 {
                break;
            }
        }
        if num_left > 0 && self.has_place_after(row) {
            landed = Some(row.next_start());
        }
        landed.map_or_else(
            || self.land_in_row(cell.row, cell.column),
            |offset| self.at_source(row, offset, true),
        )
    }

    /// Whether a cursor can stand after the last character of `row`: the line
    /// ends there, and the view has a cell for it.
    fn has_place_after(self, row: &DocumentRow) -> bool {
        !row.is_wrapped() && row.ends_with_text() && row.num_cells() != u32::from(self.size.width)
    }

    fn land_on_later_word(self, cursor: Cursor, count: u16) -> Cursor {
        let mut position = cursor.position;
        for _ in 0..count {
            let Some(word) = self.find_later_word(position) else {
                position = self.last_character();
                break;
            };
            position = word;
        }
        move_to(cursor, position)
    }

    fn land_on_earlier_word(self, cursor: Cursor, count: u16) -> Cursor {
        let mut position = cursor.position;
        for _ in 0..count {
            position = self.find_earlier_word(position).unwrap_or_default();
        }
        move_to(cursor, position)
    }

    fn find_later_word(self, from: DocumentPosition) -> Option<DocumentPosition> {
        (from.line..self.document.num_lines()).find_map(|line| {
            word_starts(self.document.line_text(line)?)
                .into_iter()
                .map(|offset| DocumentPosition { line, offset })
                .find(|word| *word > from)
        })
    }

    fn find_earlier_word(self, from: DocumentPosition) -> Option<DocumentPosition> {
        (0..=from.line).rev().find_map(|line| {
            word_starts(self.document.line_text(line)?)
                .into_iter()
                .rev()
                .map(|offset| DocumentPosition { line, offset })
                .find(|word| *word < from)
        })
    }

    fn last_character(self) -> DocumentPosition {
        let line = self.document.num_lines().saturating_sub(1);
        let text = self.document.line_text(line).unwrap_or_default();
        DocumentPosition {
            line,
            offset: last_character_start(text),
        }
    }
}

/// The cell a cursor at `position` is drawn on. A place on whitespace that a
/// wrap dropped is shown on the row after it.
pub fn cursor_cell(rows: &[DocumentRow], position: DocumentPosition) -> Option<DocumentCell> {
    let line_rows = rows_of_line(rows, position.line);
    let mut found = None;
    for index in line_rows.clone() {
        if rows[index].is_border() {
            continue;
        }
        found = Some(index);
        if position.offset < rows[index].source_range().end {
            break;
        }
    }
    let row = match found {
        Some(row) => row,
        None => find_text_row(rows, line_rows.start, Direction::Down)?,
    };
    Some(DocumentCell {
        row,
        column: rows[row].cursor_column(position.offset),
    })
}

/// The nearest row that is no border, from `row` on in `direction`, or else
/// the other way.
fn find_text_row(rows: &[DocumentRow], row: usize, direction: Direction) -> Option<usize> {
    let is_text_row = |row: &usize| !rows[*row].is_border();
    let above = || (0..rows.len().min(row + 1)).rev().find(is_text_row);
    let below = || (row..rows.len()).find(is_text_row);
    match direction {
        Direction::Up => above().or_else(below),
        Direction::Down => below().or_else(above),
    }
}

const fn create_cursor(row: &DocumentRow, offset: usize) -> Cursor {
    Cursor {
        position: DocumentPosition {
            line: row.document_line(),
            offset,
        },
        chosen_column: None,
    }
}

const fn keep_column(cursor: Cursor, column: u32) -> Cursor {
    Cursor {
        chosen_column: Some(column),
        ..cursor
    }
}

/// `cursor` at `position`, with its column kept when it did not move.
fn move_to(cursor: Cursor, position: DocumentPosition) -> Cursor {
    if position == cursor.position {
        return cursor;
    }
    Cursor {
        position,
        chosen_column: None,
    }
}
```

In `crates/avandar-tui-document/src/row_window.rs`, replace:

```rust
            .saturating_sub(usize::from(self.size.height))
```

with:

```rust
            .saturating_sub(usize::from(self.size.height))
    }

    /// Brings `row` into view by the smallest distance, with the borders next
    /// to it when there is room.
    pub fn reveal_row_with_borders(&mut self, row: usize) {
        let height = usize::from(self.size.height);
        let line = self.rows[row].document_line();
        let is_border = |row: &DocumentRow| row.is_border() && row.document_line() == line;
        let num_above = self.rows[..row]
            .iter()
            .rev()
            .take_while(|row| is_border(row));
        let mut start = row - num_above.count();
        let num_below = self.rows[row + 1..].iter().take_while(|row| is_border(row));
        let mut end = row + 1 + num_below.count();
        if end - start > height {
            start = row;
            end = row + 1;
        }
        if start < self.first.row {
            self.scroll_to_row(start);
        } else if end > self.first.row + height {
            self.scroll_to_row(end - height);
        }
    }

    /// Brings `num_cells` cells from `column` into view.
    pub fn reveal_columns(&mut self, column: u32, num_cells: u32) {
        let width = u32::from(self.size.width);
        let end = column.saturating_add(num_cells);
        if column < self.first.column || num_cells > width {
            self.first.column = column;
        } else if end > self.first.column + width {
            self.first.column = end - width;
        }
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::layout::{Position, Rect, Size};
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
use super::motion::{DocumentMotion, DocumentOutcome, half_page, motion_from_key};
```

with:

```rust
use super::motion::{
    Cursor, CursorSpace, DocumentMotion, DocumentOutcome, cursor_cell, half_page, motion_from_key,
};
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
/// A document being read: its content and scroll position. `Debug` shows
/// counts and positions and no text.
```

with:

```rust
/// A document being read: its content, cursor and scroll position. `Debug`
/// shows counts and positions and no text.
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// The width and theme the rows were laid out for.
    layout_key: Option<(u16, Theme)>,
```

with:

```rust
    cursor: Cursor,
    /// The column sideways scrolling follows instead of the cursor's.
    followed_column: Option<u32>,
    /// The width and theme the rows were laid out for.
    layout_key: Option<(u16, Theme)>,
    /// Whether the scroll position has yet to follow a motion.
    is_reveal_due: bool,
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
            layout_key: None,
```

with:

```rust
            cursor: Cursor::default(),
            followed_column: None,
            layout_key: None,
            is_reveal_due: false,
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// Shows other content. The scroll position stays where it is, moved back
    /// only as far as the new content requires.
    pub fn replace_document(&mut self, document: Document) {
        self.document = document;
```

with:

```rust
    /// Shows other content. The cursor and scroll position stay where they
    /// are, moved back only as far as the new content requires.
    pub fn replace_document(&mut self, document: Document) {
        self.document = document;
        self.cursor.position = self.document.clamp_position(self.cursor.position);
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// page size, and keeps the last page full. Drawing does this. A host that
    /// uses only lines calls it before it handles keys. The same arguments
    /// again cost nothing.
```

with:

```rust
    /// page size, and brings the cursor into view. Drawing does this. A host
    /// that uses only lines calls it before it handles keys. The same
    /// arguments again cost nothing.
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
        self.window.resize(size);
```

with:

```rust
        self.window.resize(size);
        if has_cells {
            self.reveal();
        }
        self.is_reveal_due = false;
    }

    /// Scrolls by the smallest distance that shows the cursor, and the
    /// borders next to its row when there is room.
    fn reveal(&mut self) {
        let cell = self.cursor_cell();
        if let Some(cell) = cell {
            self.window.reveal_row_with_borders(cell.row);
        }
        if let Some(column) = self.followed_column {
            self.window.reveal_columns(column, 1);
        } else if let Some(cell) = cell {
            let drawn = self.window.rows()[cell.row].text_from(cell.column);
            let num_cells = drawn
                .filter(|drawn| drawn.column == cell.column)
                .map_or(1, |drawn| drawn.num_cells);
            self.window.reveal_columns(cell.column, num_cells);
        }
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
        let is_current =
            self.layout_key == Some((size.width, *theme)) && self.window.size() == size;
```

with:

```rust
        let is_current = self.layout_key == Some((size.width, *theme))
            && self.window.size() == size
            && !self.is_reveal_due;
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// Scrolls.
    pub fn apply(&mut self, motion: DocumentMotion) -> DocumentOutcome {
        self.scroll_with(motion)
```

with:

```rust
    /// Where the cursor is. `None` without a cursor.
    #[must_use]
    pub const fn cursor(&self) -> Option<DocumentPosition> {
        if self.settings.has_cursor {
            Some(self.cursor.position)
        } else {
            None
        }
    }

    /// The cell the cursor is on in the last layout.
    #[must_use]
    pub fn cursor_cell(&self) -> Option<DocumentCell> {
        cursor_cell(self.window.rows(), self.cursor()?)
    }

    /// Where to put the terminal's cursor when the view is drawn in `area`.
    /// `None` without a cursor, or when its cell is not visible.
    #[must_use]
    pub fn cursor_screen_position(&self, area: Rect) -> Option<Position> {
        let cell = self.cursor_cell()?;
        let first = self.window.first();
        let row = u16::try_from(cell.row.checked_sub(first.row)?).ok()?;
        let column = u16::try_from(cell.column.checked_sub(first.column)?).ok()?;
        let position = Position::new(area.x.checked_add(column)?, area.y.checked_add(row)?);
        area.contains(position).then_some(position)
    }

    /// Lets sideways scrolling follow `column` instead of the cursor, for as
    /// long as it is `Some`. For a selection whose moving end is elsewhere.
    pub const fn follow_column(&mut self, column: Option<u32>) {
        self.followed_column = column;
        self.is_reveal_due = true;
    }

    /// Moves the cursor, or scrolls when there is none.
    pub fn apply(&mut self, motion: DocumentMotion) -> DocumentOutcome {
        if !self.settings.has_cursor {
            return self.scroll_with(motion);
        }
        self.cursor = self.cursor_space().land(self.cursor, motion);
        self.is_reveal_due = true;
        DocumentOutcome::Consumed
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.window.scroll_by(rows)
    }

    /// Shows the first row.
    pub fn scroll_to_start(&mut self) {
        self.scroll_to_edge(0);
    }

    /// Shows the last row.
    pub fn scroll_to_end(&mut self) {
        self.scroll_to_edge(self.window.last_first_row());
    }

    fn scroll_to_edge(&mut self, row: usize) {
        self.window.scroll_to_row(row);
        self.window.scroll_to_first_column();
```

with:

```rust
    /// moved. A cursor that would leave the view moves to its nearest row.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let moved = self.window.scroll_by(rows);
        if self.settings.has_cursor {
            let first = self.window.first().row;
            let end = first + usize::from(self.window.size().height);
            self.cursor = self.cursor_space().carry_into(self.cursor, first, end);
        }
        moved
    }

    /// Shows the first row, with the cursor on it.
    pub fn scroll_to_start(&mut self) {
        self.scroll_to_edge(DocumentMotion::Start, 0);
    }

    /// Shows the last row, with the cursor on it.
    pub fn scroll_to_end(&mut self) {
        self.scroll_to_edge(DocumentMotion::End, self.window.last_first_row());
    }

    fn scroll_to_edge(&mut self, motion: DocumentMotion, row: usize) {
        self.window.scroll_to_row(row);
        self.window.scroll_to_first_column();
        if self.settings.has_cursor {
            self.cursor = self.cursor_space().land(self.cursor, motion);
            self.is_reveal_due = true;
        }
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
        self.window.size().height
```

with:

```rust
        self.window.size().height
    }

    fn cursor_space(&self) -> CursorSpace<'_> {
        CursorSpace {
            document: &self.document,
            rows: self.window.rows(),
            size: self.window.size(),
        }
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
            .field("num_rows", &self.rows().len())
```

with:

```rust
            .field("num_rows", &self.rows().len())
            .field("cursor", &self.cursor())
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document`

Expected: PASS, 59 tests. New are 10 in `cursor`, 10 in `motions` and 5 in
`scrolling`. No warning is left.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): move a cursor that stays on its character"
```

### Task 6: Markdown

**Files:**

- Create: `src/markdown/mod.rs`, `src/markdown/containers.rs`,
  `src/markdown/inline.rs`, `src/markdown/renderer.rs`,
  `src/markdown/tests.rs`
- Change: the root `Cargo.toml`, `Cargo.toml`, `src/lib.rs`,
  `src/document/mod.rs`, `src/document/logical_line.rs`,
  `src/document/layout.rs`
- Test: `tests/markdown.rs`, `tests/settings.rs`

- [ ] **Step 1: Add the feature and write the failing tests**

In `Cargo.toml`, replace:

```toml
unicode-segmentation = "1"
```

with:

```toml
unicode-segmentation = "1"
# The markdown parser of the document crate, behind its `markdown` feature.
pulldown-cmark = { version = "0.13", default-features = false }
```

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml
default = []
```

with:

```toml
default = []
# Rendering markdown.
markdown = ["dep:pulldown-cmark"]
```

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml
crossterm.workspace = true
```

with:

```toml
crossterm.workspace = true
pulldown-cmark = { workspace = true, optional = true }
```

Create `crates/avandar-tui-document/tests/markdown.rs`:

```rust
//! What each markdown element looks like.
#![cfg(feature = "markdown")]

mod common;

use avandar_tui_document::{Document, MarkdownSettings, markdown_to_lines};
use avandar_tui_widgets::style::{Palette, Role, Theme, WidthLimit};
use common::{create_view, dark_theme, drawn_rows, lines_to_text};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

const PALETTES: [Palette; 4] = [
    Palette::Dark,
    Palette::Light,
    Palette::Unknown,
    Palette::NoColor,
];

fn render(markdown: &str, width: u16, theme: &Theme) -> Vec<Line<'static>> {
    let settings = MarkdownSettings::default();
    markdown_to_lines(markdown, WidthLimit::Cells(width), theme, &settings)
}

fn rows(markdown: &str, width: u16) -> Vec<String> {
    lines_to_text(&render(markdown, width, &dark_theme()))
}

/// The style of the first span that contains `text`.
fn style_of(lines: &[Line<'_>], text: &str) -> Style {
    let mut spans = lines.iter().flat_map(|line| &line.spans);
    let span = spans.find(|span| span.content.contains(text));
    span.unwrap_or_else(|| panic!("{text} is not drawn")).style
}

#[test]
fn headings_have_blank_rows_around_them() {
    let markdown = "before\n\n# One\n## Two\ntext\n### Three\n";
    let expected = ["before", "", "One", "", "Two", "", "text", "", "Three"];
    assert_eq!(rows(markdown, 20), expected);
}

#[test]
fn headings_differ_without_colors() {
    let markdown = "# One\n\n## Two\n\n### Three\n\n###### Six";
    for palette in PALETTES {
        let theme = Theme::from_palette(palette);
        let lines = render(markdown, 20, &theme);
        let heading = theme.style(Role::Heading);
        let deeper = Modifier::BOLD | Modifier::ITALIC;
        let deeper = theme.style(Role::Accent).add_modifier(deeper);
        let underlined = heading.add_modifier(Modifier::UNDERLINED);
        assert_eq!(style_of(&lines, "One"), underlined);
        assert_eq!(style_of(&lines, "Two"), heading);
        assert_eq!(style_of(&lines, "Three"), deeper);
        assert_eq!(style_of(&lines, "Six"), deeper);
    }
}

#[test]
fn inline_styles_add_up_and_end() {
    let markdown = "a **b *c ~~d~~ e* f** g";
    for palette in PALETTES {
        let lines = render(markdown, 40, &Theme::from_palette(palette));
        let bold = Modifier::BOLD;
        let italic = bold | Modifier::ITALIC;
        let expected = [
            ("a ", Modifier::empty()),
            ("b ", bold),
            ("c ", italic),
            ("d", italic | Modifier::CROSSED_OUT),
            (" e", italic),
            (" f", bold),
            (" g", Modifier::empty()),
        ];
        let line = &lines[0];
        for (text, modifiers) in expected {
            let style = Style::new().add_modifier(modifiers);
            assert_eq!(style_of(std::slice::from_ref(line), text), style, "{text}");
        }
    }
}

#[test]
fn inline_code_has_backticks_only_without_colors() {
    let markdown = "use `a  b` now";
    for palette in PALETTES {
        let theme = Theme::from_palette(palette);
        let lines = render(markdown, 40, &theme);
        let is_marked = palette == Palette::NoColor;
        let expected = if is_marked {
            "use `a  b` now"
        } else {
            "use a  b now"
        };
        assert_eq!(lines_to_text(&lines), [expected]);
        assert_eq!(style_of(&lines, "a  b"), theme.style(Role::Info));
    }
}

#[test]
fn code_blocks_keep_their_blank_lines_and_indentation() {
    let markdown = "text\n\n```rust\nfn a() {\n\n    b();\n}\n```\nafter";
    let expected = [
        "text",
        "",
        "  fn a() {",
        "  ",
        "      b();",
        "  }",
        "",
        "after",
    ];
    assert_eq!(rows(markdown, 40), expected);
    let theme = dark_theme();
    let lines = render(markdown, 40, &theme);
    assert_eq!(style_of(&lines, "b();"), theme.style(Role::Info));
}

#[test]
fn an_unclosed_fence_is_code_to_the_end() {
    assert_eq!(rows("```\na\n\nb", 20), ["  a", "  ", "  b"]);
}

#[test]
fn code_wraps_as_rows_and_scrolls_in_a_view() {
    let markdown = "```\nabcdefgh\n```";
    assert_eq!(rows(markdown, 6), ["  abcd", "  efgh"]);
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    assert_eq!(drawn_rows(&create_view(document, 6, 3)), ["  abcdefgh"]);
}

#[test]
fn lists_have_markers_and_indent_what_follows() {
    let markdown = "- one two three\n- b\n  - c\n    1. d\n\nafter";
    let expected = [
        "• one two",
        "  three",
        "• b",
        "  • c",
        "    1. d",
        "",
        "after",
    ];
    assert_eq!(rows(markdown, 10), expected);
}

#[test]
fn ordered_lists_count_from_their_start() {
    assert_eq!(
        rows("9. a\n1. b b b", 6),
        ["9. a", "10. b", "    b", "    b"]
    );
}

#[test]
fn a_loose_item_indents_its_second_paragraph() {
    assert_eq!(rows("- a\n\n  b\n- c", 10), ["• a", "  b", "• c"]);
}

#[test]
fn tasks_show_what_is_done() {
    assert_eq!(rows("- [x] a\n- [ ] b", 20), ["• [x] a", "• [ ] b"]);
    let theme = dark_theme();
    let lines = render("- [x] a", 20, &theme);
    assert_eq!(style_of(&lines, "• [x] "), theme.style(Role::Muted));
}

#[test]
fn items_without_text_keep_their_marker() {
    assert_eq!(rows("-\n- a", 10), ["• ", "• a"]);
    assert_eq!(rows("- - a", 10), ["• ", "  • a"]);
    assert_eq!(rows("- ```\n  a\n  ```", 10), ["•   a"]);
}

#[test]
fn quotes_have_a_bar_for_every_level() {
    let markdown = "> one two three\n>\n> b\n> > c\n\nafter";
    let expected = [
        "│ one two",
        "│ three",
        "│ ",
        "│ b",
        "│ ",
        "│ │ c",
        "",
        "after",
    ];
    assert_eq!(rows(markdown, 9), expected);
    let theme = dark_theme();
    let lines = render("> a", 9, &theme);
    assert_eq!(style_of(&lines, "│"), theme.style(Role::Muted));
}

#[test]
fn a_quote_in_a_list_and_a_list_in_a_quote() {
    assert_eq!(rows("- a\n  > b b b", 7), ["• a", "  │ b b", "  │ b"]);
    assert_eq!(rows("> - a a a\n> - b", 7), ["│ • a a", "│   a", "│ • b"]);
}

#[test]
fn a_link_is_underlined_and_can_show_its_address() {
    let markdown = "[text](https://a.b) <https://c.d>";
    let theme = dark_theme();
    let lines = render(markdown, 60, &theme);
    assert_eq!(lines_to_text(&lines), ["text https://c.d"]);
    let underlined = theme.style(Role::Accent).add_modifier(Modifier::UNDERLINED);
    assert_eq!(style_of(&lines, "text"), underlined);
    let mut settings = MarkdownSettings::default();
    settings.has_link_addresses = true;
    let lines = markdown_to_lines(markdown, WidthLimit::Cells(60), &theme, &settings);
    assert_eq!(lines_to_text(&lines), ["text (https://a.b) https://c.d"]);
}

#[test]
fn an_image_is_its_alternative_text() {
    let theme = dark_theme();
    let lines = render("![a *cat*](cat.png)", 20, &theme);
    assert_eq!(lines_to_text(&lines), ["a cat"]);
    assert_eq!(style_of(&lines, "a "), theme.style(Role::Muted));
}

#[test]
fn a_rule_is_as_wide_as_the_view() {
    assert_eq!(rows("a\n\n---\n\n> ---", 6), ["a", "", "──────", "│ ────"]);
    let settings = MarkdownSettings::default();
    let lines = markdown_to_lines("---", WidthLimit::Natural, &dark_theme(), &settings);
    assert_eq!(lines_to_text(&lines), ["───"]);
}

#[test]
fn breaks_are_a_space_or_a_new_row() {
    assert_eq!(rows("a\nb  \nc\\\nd", 20), ["a b", "c", "d"]);
}

#[test]
fn raw_html_is_not_drawn() {
    assert_eq!(
        rows("a <b>c</b>\n\n<div>\nd\n</div>\n\ne", 20),
        ["a c", "", "e"]
    );
}

#[test]
fn a_prefix_leaves_one_cell_for_the_text() {
    assert_eq!(rows("> - ab", 2), ["│a", "│b"]);
    assert_eq!(rows("> - ab", 1), ["a", "b"]);
    assert_eq!(rows("- ab", 2), ["•a", " b"]);
}

#[test]
fn natural_rows_neither_wrap_nor_rewrite() {
    let markdown = "- one two three four five \u{2764}\u{FE0F}\n\n```\n\tx\n```";
    let settings = MarkdownSettings::default();
    let lines = markdown_to_lines(markdown, WidthLimit::Natural, &dark_theme(), &settings);
    let expected = ["• one two three four five \u{2764}\u{FE0F}", "", "  \tx"];
    assert_eq!(lines_to_text(&lines), expected);
}

#[test]
fn a_document_keeps_the_markdown_it_was_made_from() {
    let markdown = "# *a*\r\n";
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    assert_eq!(document.source(), Some(markdown));
    assert_eq!(document.line_text(0), Some("a"));
}
```

In `crates/avandar-tui-document/tests/settings.rs`, replace:

```rust
}
```

with:

```rust
}

#[cfg(feature = "markdown")]
#[test]
fn markdown_settings_can_be_changed_field_by_field() {
    let mut settings = avandar_tui_document::MarkdownSettings::default();
    assert!(!settings.has_link_addresses);
    settings.has_link_addresses = true;
    assert_ne!(settings, avandar_tui_document::MarkdownSettings::default());
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --features markdown --test markdown`

Expected: FAIL, does not compile: "unresolved imports
`avandar_tui_document::MarkdownSettings`,
`avandar_tui_document::markdown_to_lines`".

- [ ] **Step 3: Write the renderer**

A blank row is due after a block and is only written when another line follows,
so a document never ends in one. The marker of a list item waits until a line
shows it, which is how an item that starts with a quote or a code block keeps
its marker.

Create `crates/avandar-tui-document/src/markdown/mod.rs`:

```rust
//! Markdown as a document, and as styled rows.

use avandar_tui_widgets::style::{Theme, WidthLimit};
use ratatui::text::Line;

mod containers;
mod inline;
mod renderer;
#[cfg(test)]
mod tests;

use crate::document::Document;
use renderer::markdown_to_logical_lines;

/// What a rule is made of.
pub const HORIZONTAL_LINE: &str = "─";

/// How markdown is rendered.
#[non_exhaustive]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownSettings {
    /// Writes a link's address after its text, in parentheses, unless the
    /// text is the address. Default: `false`.
    pub has_link_addresses: bool,
}

impl Document {
    /// Markdown, read once here and laid out when a width is known.
    ///
    /// CommonMark with tables, strikethrough and task lists. Raw HTML is not
    /// shown.
    pub fn from_markdown(markdown: impl Into<String>, settings: MarkdownSettings) -> Self {
        let source = markdown.into();
        let lines = markdown_to_logical_lines(&source, settings);
        Self::from_logical_lines(source, lines)
    }
}

/// Markdown as styled rows no wider than `width`.
///
/// The same as `Document::from_markdown(..).to_lines(..)`, for output that
/// needs no document.
#[must_use]
pub fn markdown_to_lines(
    markdown: &str,
    width: WidthLimit,
    theme: &Theme,
    settings: &MarkdownSettings,
) -> Vec<Line<'static>> {
    Document::from_markdown(markdown, settings.clone()).to_lines(width, theme)
}
```

Create `crates/avandar-tui-document/src/markdown/containers.rs`:

```rust
//! The quotes and lists that are open around a line, and what they draw
//! before it.

use avandar_tui_widgets::style::cell_width;

use crate::document::logical_line::{LogicalLine, PrefixPart};

/// What is drawn before each row of a quote.
pub const QUOTE_BAR: &str = "│ ";
/// The marker of an unordered item.
pub const BULLET: &str = "• ";
/// The indent of each level of a list, and of a code line.
pub const INDENT: &str = "  ";

/// Something that is open around a line.
enum Container {
    /// A block quote.
    Quote,
    /// A list item.
    Item {
        /// Its marker, until a line has shown it.
        marker: Option<String>,
        /// How far the marker indents what follows it.
        num_cells: usize,
    },
}

/// The open quotes and lists, the innermost last.
#[derive(Default)]
pub struct Containers {
    open: Vec<Container>,
    /// The next number of each open list. `None` for an unordered one.
    lists: Vec<Option<u64>>,
}

impl Containers {
    /// Opens a quote.
    pub fn open_quote(&mut self) {
        self.open.push(Container::Quote);
    }

    /// Opens a list that starts at `first_number`, or one without numbers.
    pub fn open_list(&mut self, first_number: Option<u64>) {
        self.lists.push(first_number);
    }

    /// Closes the innermost list.
    pub fn close_list(&mut self) {
        self.lists.pop();
    }

    /// Whether a list is open.
    pub const fn is_in_list(&self) -> bool {
        !self.lists.is_empty()
    }

    /// Opens an item of the innermost list. Its marker waits for a line.
    pub fn open_item(&mut self) {
        let marker = match self.lists.last_mut() {
            Some(Some(number)) => {
                let marker = format!("{number}. ");
                *number += 1;
                marker
            }
            _ => BULLET.to_owned(),
        };
        self.open.push(Container::Item {
            num_cells: cell_width(&marker),
            marker: Some(marker),
        });
    }

    /// Adds a task box to the marker that is waiting.
    pub fn push_task_box(&mut self, is_done: bool) {
        let task_box = if is_done { "[x] " } else { "[ ] " };
        if let Some(Container::Item {
            marker: Some(marker),
            num_cells,
        }) = self.open.last_mut()
        {
            marker.push_str(task_box);
            *num_cells += cell_width(task_box);
        }
    }

    /// Closes the innermost quote or item.
    pub fn close(&mut self) {
        self.open.pop();
    }

    /// Whether a marker is waiting for a line.
    pub fn is_marker_waiting(&self) -> bool {
        self.open.iter().any(|container| {
            matches!(
                container,
                Container::Item {
                    marker: Some(_),
                    ..
                }
            )
        })
    }

    /// What comes before the next line. A marker is shown once, and with it
    /// the indent of the lists around it is part of the text.
    pub fn take_prefix(&mut self) -> Vec<PrefixPart> {
        let is_text = self.is_marker_waiting();
        let last_item = self
            .open
            .iter()
            .rposition(|container| matches!(container, Container::Item { .. }));
        let mut prefix = Vec::with_capacity(self.open.len());
        for (index, container) in self.open.iter_mut().enumerate() {
            prefix.push(match container {
                Container::Quote => repeated_part(QUOTE_BAR),
                Container::Item { marker, num_cells } => {
                    let num_blanks = if last_item == Some(index) {
                        *num_cells
                    } else {
                        INDENT.len()
                    };
                    PrefixPart {
                        text: marker.take().unwrap_or_else(|| " ".repeat(num_blanks)),
                        is_text,
                        is_repeated: false,
                    }
                }
            });
        }
        prefix
    }

    /// What comes before a blank row between two blocks: the bars of the
    /// quotes around it.
    pub fn take_blank_prefix(&mut self) -> Vec<PrefixPart> {
        let last_quote = self
            .open
            .iter()
            .rposition(|container| matches!(container, Container::Quote));
        let Some(last_quote) = last_quote else {
            return Vec::new();
        };
        let mut prefix = self.take_prefix();
        prefix.truncate(last_quote + 1);
        prefix
    }
}

/// A part of the prefix that every row has and that is no text.
pub fn repeated_part(text: &str) -> PrefixPart {
    PrefixPart {
        text: text.to_owned(),
        is_text: false,
        is_repeated: true,
    }
}

/// `line` with `prefix` drawn before it, and its marker put into its text.
pub fn with_prefix(mut line: LogicalLine, prefix: Vec<PrefixPart>) -> LogicalLine {
    line.prefix = prefix;
    let marker: String = line
        .prefix
        .iter()
        .filter(|part| part.is_text)
        .map(|part| part.text.as_str())
        .collect();
    for piece in &mut line.pieces {
        piece.range.start += marker.len();
        piece.range.end += marker.len();
    }
    line.text.insert_str(0, &marker);
    line
}
```

Create `crates/avandar-tui-document/src/markdown/inline.rs`:

```rust
//! The stack of inline styles: each one is added to what surrounds it.

use avandar_tui_widgets::style::Role;
use ratatui::style::Modifier;

use crate::document::logical_line::PieceStyle;

/// The styles that are open, the innermost last.
#[derive(Default)]
pub struct InlineStyles {
    open: Vec<PieceStyle>,
}

impl InlineStyles {
    /// The style of text here.
    pub fn current(&self) -> PieceStyle {
        self.open.last().copied().unwrap_or_default()
    }

    /// Opens a style that takes `role`, if there is one, and adds `modifiers`.
    pub fn push(&mut self, role: Option<Role>, modifiers: Modifier) {
        let outer = self.current();
        self.open.push(PieceStyle {
            role: role.or(outer.role),
            style: outer.style.add_modifier(modifiers),
            is_code: false,
        });
    }

    /// Closes the innermost style.
    pub fn pop(&mut self) {
        self.open.pop();
    }

    /// The style of inline code here.
    pub fn code(&self) -> PieceStyle {
        PieceStyle {
            role: Some(Role::Info),
            is_code: true,
            ..self.current()
        }
    }
}
```

Create `crates/avandar-tui-document/src/markdown/renderer.rs`:

```rust
//! The parser's events to logical lines.

use avandar_tui_widgets::style::Role;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::Modifier;

use super::MarkdownSettings;
use super::containers::{Containers, INDENT, repeated_part, with_prefix};
use super::inline::InlineStyles;
use crate::document::logical_line::{LineKind, LogicalLine, PieceStyle};

/// The lines of `markdown`.
pub fn markdown_to_logical_lines(markdown: &str, settings: MarkdownSettings) -> Vec<LogicalLine> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut renderer = Renderer {
        settings,
        ..Renderer::default()
    };
    for event in Parser::new_ext(markdown, options) {
        renderer.read(event);
    }
    renderer.finish_line();
    renderer.lines
}

/// The state of reading one text.
#[derive(Default)]
struct Renderer {
    settings: MarkdownSettings,
    lines: Vec<LogicalLine>,
    /// The line being read.
    line: LogicalLine,
    styles: InlineStyles,
    containers: Containers,
    /// Whether a blank row comes before the next line.
    is_blank_due: bool,
    /// The text of the open code block.
    code: Option<String>,
    /// The open links: their addresses and where their text starts.
    links: Vec<(String, usize)>,
}

impl Renderer {
    fn read(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.open(tag),
            Event::End(tag) => self.close(tag),
            Event::Text(text) => match &mut self.code {
                Some(code) => code.push_str(&text),
                None => self.push_text(&text, self.styles.current()),
            },
            Event::Code(text) => self.push_text(&text, self.styles.code()),
            Event::SoftBreak => self.push_text(" ", self.styles.current()),
            Event::HardBreak => self.finish_line(),
            Event::Rule => self.push_block_line(LogicalLine {
                kind: LineKind::Rule,
                ..LogicalLine::default()
            }),
            Event::TaskListMarker(is_done) => self.containers.push_task_box(is_done),
            _ => {}
        }
    }

    fn open(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Emphasis => self.styles.push(None, Modifier::ITALIC),
            Tag::Strong => self.styles.push(None, Modifier::BOLD),
            Tag::Strikethrough => self.styles.push(None, Modifier::CROSSED_OUT),
            Tag::Image { .. } => self.styles.push(Some(Role::Muted), Modifier::empty()),
            Tag::Link { dest_url, .. } => {
                self.links.push((dest_url.into_string(), self.text().len()));
                self.styles.push(Some(Role::Accent), Modifier::UNDERLINED);
            }
            block => self.open_block(block),
        }
    }

    fn open_block(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.finish_line();
                self.is_blank_due = true;
                let (role, modifiers) = heading_style(level);
                self.styles.push(Some(role), modifiers);
            }
            Tag::BlockQuote(_) => {
                self.finish_line();
                self.push_due_blank();
                self.containers.open_quote();
            }
            Tag::CodeBlock(_) => {
                self.finish_line();
                self.code = Some(String::new());
            }
            Tag::List(first_number) => {
                self.finish_marker();
                self.finish_line();
                self.containers.open_list(first_number);
            }
            Tag::Item => {
                self.finish_line();
                self.containers.open_item();
            }
            _ => {}
        }
    }

    fn close(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Image => {
                self.styles.pop();
            }
            TagEnd::Link => self.close_link(),
            block => self.close_block(block),
        }
    }

    fn close_block(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.finish_line();
                self.is_blank_due |= !self.containers.is_in_list();
            }
            TagEnd::Heading(_) => {
                self.styles.pop();
                self.finish_line();
                self.is_blank_due = true;
            }
            TagEnd::BlockQuote(_) => {
                self.finish_line();
                self.containers.close();
            }
            TagEnd::CodeBlock => self.close_code_block(),
            TagEnd::List(_) => {
                self.containers.close_list();
                self.is_blank_due |= !self.containers.is_in_list();
            }
            TagEnd::Item => {
                self.finish_marker();
                self.finish_line();
                self.containers.close();
            }
            _ => {}
        }
    }

    /// One line per line of code, blank ones included.
    fn close_code_block(&mut self) {
        let code = self.code.take().unwrap_or_default();
        let style = PieceStyle {
            role: Some(Role::Info),
            ..PieceStyle::default()
        };
        for text in code.lines() {
            let mut line = LogicalLine {
                kind: LineKind::Preformatted,
                ..LogicalLine::default()
            };
            if !text.is_empty() {
                line.push_piece(text, style);
            }
            self.push_line(line, true);
        }
        self.is_blank_due = true;
    }

    fn close_link(&mut self) {
        if let Some((address, start)) = self.links.pop()
            && self.settings.has_link_addresses
            && self.text().get(start..) != Some(address.as_str())
        {
            self.push_text(&format!(" ({address})"), self.styles.current());
        }
        self.styles.pop();
    }

    /// What was read of the open line.
    fn text(&self) -> &str {
        &self.line.text
    }

    fn push_text(&mut self, text: &str, style: PieceStyle) {
        if !text.is_empty() {
            self.line.push_piece(text, style);
        }
    }

    /// Gives a marker without text a line of its own.
    fn finish_marker(&mut self) {
        if self.containers.is_marker_waiting() && self.line.pieces.is_empty() {
            self.push_line(LogicalLine::default(), false);
        }
    }

    /// Ends the line being read, if anything is on it.
    fn finish_line(&mut self) {
        if !self.line.pieces.is_empty() {
            let line = std::mem::take(&mut self.line);
            self.push_line(line, false);
        }
    }

    /// Adds a line that is a block of its own.
    fn push_block_line(&mut self, line: LogicalLine) {
        self.finish_marker();
        self.finish_line();
        self.push_line(line, false);
    }

    /// Adds a line after the blank row that is due, with the prefix of its
    /// place.
    fn push_line(&mut self, line: LogicalLine, is_code: bool) {
        self.push_due_blank();
        let mut prefix = self.containers.take_prefix();
        if is_code {
            prefix.push(repeated_part(INDENT));
        }
        self.lines.push(with_prefix(line, prefix));
    }

    fn push_due_blank(&mut self) {
        if std::mem::take(&mut self.is_blank_due) && !self.lines.is_empty() {
            let prefix = self.containers.take_blank_prefix();
            self.lines.push(with_prefix(LogicalLine::default(), prefix));
        }
    }
}

/// How a heading looks. The levels differ by modifiers too, so they can be
/// told apart without colors.
const fn heading_style(level: HeadingLevel) -> (Role, Modifier) {
    match level {
        HeadingLevel::H1 => (Role::Heading, Modifier::UNDERLINED),
        HeadingLevel::H2 => (Role::Heading, Modifier::empty()),
        _ => (Role::Accent, Modifier::BOLD.union(Modifier::ITALIC)),
    }
}
```

Create `crates/avandar-tui-document/src/markdown/tests.rs`:

```rust
//! The glyphs that markdown adds.

use avandar_tui_widgets::style::{cell_width, find_unmeasured_glyph};

use super::{HORIZONTAL_LINE, containers};

#[test]
fn every_glyph_is_one_measured_cell() {
    let drawn = [containers::QUOTE_BAR, containers::BULLET, HORIZONTAL_LINE];
    for glyph in drawn {
        assert_eq!(find_unmeasured_glyph(glyph), None, "{glyph}");
        assert_eq!(cell_width(glyph), glyph.chars().count(), "{glyph}");
    }
}
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust

    /// The text this was made from, unchanged. `None` for
```

with:

```rust

    /// Lines that were read from `source` and say it in their own way.
    #[cfg(feature = "markdown")]
    pub(crate) const fn from_logical_lines(source: String, lines: Vec<LogicalLine>) -> Self {
        Self {
            source: Some(source),
            lines,
            line_starts: None,
        }
    }

    /// The text this was made from, unchanged. `None` for
```

In `crates/avandar-tui-document/src/document/logical_line.rs`, replace:

```rust
    pub alignment: Option<Alignment>,
```

with:

```rust
    pub alignment: Option<Alignment>,
    /// What the line is, which decides how it is laid out.
    pub kind: LineKind,
}

/// What a logical line is.
#[derive(Clone, PartialEq, Eq, Default)]
pub enum LineKind {
    /// Prose, plain text or a line the app styled.
    #[default]
    Text,
    /// A line whose columns mean something, such as code.
    #[cfg(feature = "markdown")]
    Preformatted,
    /// A line across the whole width.
    #[cfg(feature = "markdown")]
    Rule,
```

In `crates/avandar-tui-document/src/document/layout.rs`, replace:

```rust
use super::logical_line::LogicalLine;
use super::row::{DocumentRow, RowBuilder, RowPlace, to_columns};
use super::settings::{DocumentSettings, LineOverflow};
```

with:

```rust
use super::logical_line::{LineKind, LogicalLine};
use super::row::{DocumentRow, RowBuilder, RowPlace, to_columns};
use super::settings::{DocumentSettings, LineOverflow};
#[cfg(feature = "markdown")]
use crate::markdown::HORIZONTAL_LINE;
```

In `crates/avandar-tui-document/src/document/layout.rs`, replace:

```rust
    let prepared = PreparedLine::from_logical_line(line, rules.theme);
    let row_width = match rules.settings.text_overflow {
```

with:

```rust
    let overflow = match &line.kind {
        LineKind::Text => rules.settings.text_overflow,
        #[cfg(feature = "markdown")]
        LineKind::Preformatted => rules.settings.preformatted_overflow,
        #[cfg(feature = "markdown")]
        LineKind::Rule => return vec![lay_out_rule(line, document_line, rules)],
    };
    let prepared = PreparedLine::from_logical_line(line, rules.theme);
    let row_width = match overflow {
```

In `crates/avandar-tui-document/src/document/layout.rs`, replace:

```rust
        .collect();
```

with:

```rust
        .collect();
    #[cfg(feature = "markdown")]
    if line.kind == LineKind::Rule {
        spans.push(Span::styled(
            HORIZONTAL_LINE.repeat(3),
            theme.style(Role::Muted),
        ));
    }
```

In `crates/avandar-tui-document/src/document/layout.rs`, replace:

```rust
    builder.end_prefix();
```

with:

```rust
    builder.end_prefix();
}

#[cfg(feature = "markdown")]
fn lay_out_rule(line: &LogicalLine, document_line: usize, rules: LayoutRules<'_>) -> DocumentRow {
    let mut builder = RowBuilder::default();
    push_prefix(&mut builder, line, true, rules.width, rules.theme);
    let num_cells = u32::from(rules.width) - builder.num_cells();
    let rule = HORIZONTAL_LINE.repeat(usize::try_from(num_cells).unwrap_or_default());
    builder.push_added(rule, rules.theme.style(Role::Muted));
    builder.build(RowPlace {
        document_line,
        style: line.style,
        ..RowPlace::default()
    })
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
mod document;
```

with:

```rust
mod document;
#[cfg(feature = "markdown")]
mod markdown;
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
};
```

with:

```rust
};
#[cfg(feature = "markdown")]
pub use markdown::{MarkdownSettings, markdown_to_lines};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --features markdown`

Expected: PASS, 83 tests. New are 22 in `markdown`, 1 in `settings` and 1 in the
crate. `Cargo.lock` has gained `pulldown-cmark` and `unicase`: read its diff.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-document
git commit -m "feat(document): render markdown into a document"
```

### Task 7: Tables

**Files:**

- Create: `src/markdown/table_builder.rs`, `src/markdown/table.rs`
- Change: `src/markdown/mod.rs`, `src/markdown/renderer.rs`,
  `src/markdown/tests.rs`, `src/document/logical_line.rs`,
  `src/document/layout.rs`
- Test: `tests/markdown_tables.rs`, `tests/rows_as_lines.rs`,
  `tests/redaction.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/markdown_tables.rs`:

```rust
//! Tables in every width.
#![cfg(feature = "markdown")]

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentRow, DocumentState, MarkdownSettings,
    markdown_to_lines,
};
use avandar_tui_widgets::style::{Role, WidthLimit, cell_width, truncate_to_width};
use common::{cell, create_view, dark_theme, drawn_rows, line_to_text, lines_to_text, position};
use ratatui::layout::Size;

const FILES: &str = "| File | Status |\n| --- | --- |\n| a.rs | done |\n| b.rs | |";

fn create_table(markdown: &str, width: u16) -> DocumentState {
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    create_view(document, width, 20)
}

fn rows(markdown: &str, width: u16) -> Vec<String> {
    drawn_rows(&create_table(markdown, width))
}

#[test]
fn a_table_has_borders_and_a_line_under_its_header() {
    let expected = [
        "┌──────┬────────┐",
        "│ File │ Status │",
        "├──────┼────────┤",
        "│ a.rs │ done   │",
        "│ b.rs │        │",
        "└──────┴────────┘",
    ];
    assert_eq!(rows(FILES, 30), expected);
    assert_eq!(rows(FILES, 17), expected);
}

#[test]
fn borders_belong_to_the_rows_next_to_them() {
    let state = create_table(FILES, 30);
    let lines: Vec<_> = state
        .rows()
        .iter()
        .map(DocumentRow::document_line)
        .collect();
    assert_eq!(lines, [0, 0, 1, 1, 2, 2]);
    let wrapped: Vec<_> = state.rows().iter().map(DocumentRow::is_wrapped).collect();
    assert_eq!(wrapped, [true, false, true, false, true, false]);
    assert_eq!(state.document().line_text(1), Some("a.rs\tdone"));
}

#[test]
fn columns_are_aligned_and_center_puts_the_odd_cell_on_the_right() {
    let markdown =
        "| left | center | right |\n| :-- | :-: | --: |\n| a | b | c |\n| a | bcd | 界 |";
    let rows = rows(markdown, 40);
    assert_eq!(rows[3], "│ a    │   b    │     c │");
    assert_eq!(rows[4], "│ a    │  bcd   │    界 │");
}

#[test]
fn a_wide_table_cuts_its_widest_column_first() {
    let markdown = "| Id | Title |\n| --- | --- |\n| 12 | a very long title |";
    let expected = [
        "┌────┬─────────┐",
        "│ Id │ Title   │",
        "├────┼─────────┤",
        "│ 12 │ a very… │",
        "└────┴─────────┘",
    ];
    assert_eq!(rows(markdown, 16), expected);
}

#[test]
fn a_cut_cell_is_what_the_shared_function_cuts() {
    for text in [
        "src/version.rs",
        "界界界界",
        "e\u{301}e\u{301}e\u{301}",
        "a\u{200B}bcdef",
    ] {
        let markdown = format!("| x |\n| --- |\n| {text} |");
        for width in 5..14 {
            let row = &rows(&markdown, width)[3];
            let shown = row
                .trim_start_matches("│ ")
                .trim_end_matches('│')
                .trim_end();
            let expected = truncate_to_width(text, usize::from(width) - 4);
            assert_eq!(shown, expected, "{text:?} at {width}");
        }
    }
}

#[test]
fn a_table_without_room_becomes_one_line_per_cell() {
    let markdown = "| File | Status |\n| --- | --- |\n| a.rs | is done |\n| b.rs | |";
    let expected = [
        "File:", "a.rs", "Status:", "is done", "", "File:", "b.rs", "Status:",
    ];
    let rows = rows(markdown, 8);
    let shown: Vec<_> = rows.iter().map(|row| row.trim_end()).collect();
    assert_eq!(shown, expected);
}

#[test]
fn a_header_alone_is_shown_in_every_form() {
    let markdown = "| File | Status |\n| --- | --- |";
    assert_eq!(rows(markdown, 30).len(), 3);
    assert_eq!(rows(markdown, 8), ["File", "Status"]);
}

#[test]
fn a_row_with_missing_cells_gets_empty_ones() {
    let markdown = "| a | b |\n| --- | --- |\n| c |";
    assert_eq!(rows(markdown, 20)[3], "│ c │   │");
}

#[test]
fn no_row_is_wider_than_the_limit_at_any_width() {
    let markdown = "> | File | 界 | c |\n> | --- | --- | --- |\n> | src/version.rs | 界界界 | |";
    let settings = MarkdownSettings::default();
    for width in 1..40 {
        let limit = WidthLimit::Cells(width);
        for row in markdown_to_lines(markdown, limit, &dark_theme(), &settings) {
            let text = line_to_text(&row);
            assert!(
                cell_width(&text) <= usize::from(width),
                "{text:?} at {width}"
            );
        }
    }
}

#[test]
fn natural_tables_keep_every_character() {
    let markdown = "| a |\n| --- |\n| \u{2764}\u{FE0F} long enough |";
    let settings = MarkdownSettings::default();
    let lines = markdown_to_lines(markdown, WidthLimit::Natural, &dark_theme(), &settings);
    let rows = lines_to_text(&lines);
    assert_eq!(rows[3], "│ \u{2764}\u{FE0F} long enough │");
    assert_eq!(cell_width(&rows[0]), cell_width(&rows[3]));
}

#[test]
fn the_header_stands_out_and_the_border_recedes() {
    let theme = dark_theme();
    let state = create_table(FILES, 30);
    let spans = &state.rows()[1].line().spans;
    let style_of = |text: &str| {
        spans
            .iter()
            .find(|span| span.content == text)
            .unwrap()
            .style
    };
    assert_eq!(style_of("File"), theme.style(Role::Heading));
    assert_eq!(style_of("│"), theme.style(Role::Muted));
}

#[test]
fn inline_styles_in_a_cell_are_dropped() {
    let markdown = "| a |\n| --- |\n| **b** `c` [d](https://e.f) |";
    assert_eq!(rows(markdown, 30)[3], "│ b c d │");
    let mut settings = MarkdownSettings::default();
    settings.has_link_addresses = true;
    let limit = WidthLimit::Cells(40);
    let lines = markdown_to_lines(markdown, limit, &dark_theme(), &settings);
    assert_eq!(line_to_text(&lines[3]), "│ b c d (https://e.f) │");
}

#[test]
fn the_cursor_passes_over_borders_and_tabs() {
    use DocumentMotion::{Down, Left, Right, RowEnd, Up, WordForward};
    let mut state = create_table(&format!("{FILES}\n\nend"), 30);
    let steps = [
        (Down(0), cell(1, 2)),
        (Down(1), cell(3, 2)),
        (Right(3), cell(3, 5)),
        (Right(1), cell(3, 9)),
        (Left(1), cell(3, 5)),
        (WordForward(1), cell(3, 9)),
        (RowEnd, cell(3, 12)),
        (Right(1), cell(3, 12)),
        (Down(1), cell(4, 5)),
        (Down(1), cell(6, 0)),
        (Up(1), cell(4, 5)),
    ];
    for (motion, expected) in steps {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(state.cursor_cell(), Some(expected), "after {motion:?}");
    }
}

#[test]
fn borders_come_into_view_with_the_row_next_to_them() {
    let theme = dark_theme();
    let mut state = create_table(&format!("above\n\n{FILES}\n\nend"), 30);
    state.lay_out(Size::new(30, 3), &theme);
    let _ = state.apply(DocumentMotion::Down(4));
    state.lay_out(Size::new(30, 3), &theme);
    assert_eq!(state.cursor_cell(), Some(cell(6, 2)));
    assert_eq!(state.scroll_offset(), cell(5, 0));
    let _ = state.apply(DocumentMotion::Up(2));
    state.lay_out(Size::new(30, 3), &theme);
    assert_eq!(state.scroll_offset(), cell(2, 0));
    state.lay_out(Size::new(30, 1), &theme);
    assert_eq!(state.scroll_offset(), cell(3, 0));
}

#[test]
fn a_cursor_on_the_header_survives_the_form_without_it() {
    let mut state = create_table(FILES, 30);
    let _ = state.apply(DocumentMotion::Right(2));
    state.lay_out(Size::new(8, 20), &dark_theme());
    assert_eq!(state.cursor(), Some(position(0, 2)));
    assert!(state.cursor_cell().is_some());
    state.lay_out(Size::new(30, 20), &dark_theme());
    assert_eq!(state.cursor_cell(), Some(cell(1, 4)));
}
```

In `crates/avandar-tui-document/tests/rows_as_lines.rs`, replace:

```rust
}

#[test]
fn a_size_without_cells_gives_no_rows_and_forgets_nothing() {
```

with:

```rust
}

#[cfg(feature = "markdown")]
#[test]
fn the_widget_draws_the_lines_of_markdown_at_every_size() {
    let markdown =
        "# One\n\n> - two three\n\n```\n\tcode 界\n```\n\n| a | b |\n| --- | --- |\n| c | d |";
    let settings = avandar_tui_document::MarkdownSettings::default();
    let document = Document::from_markdown(markdown, settings);
    let settings = DocumentSettings::default();
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::Down(4));
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::End);
}

#[test]
fn a_size_without_cells_gives_no_rows_and_forgets_nothing() {
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    assert_document_is_redacted(Document::from_lines([Line::from(text)]));
```

with:

```rust
    assert_document_is_redacted(Document::from_lines([Line::from(text)]));
    #[cfg(feature = "markdown")]
    assert_document_is_redacted(Document::from_markdown(
        format!("# {MARKER}\n\n| {MARKER} |\n| --- |\n| [{MARKER}](https://{MARKER}) |"),
        avandar_tui_document::MarkdownSettings::default(),
    ));
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --features markdown --test markdown_tables`

Expected: FAIL, 14 of 15 tests. The parser reads tables already, and their cells
run together: `left: ["FileStatusa.rsdoneb.rs"]`.

- [ ] **Step 3: Write the tables**

The rows of a table share its column widths through an `Arc`. Each one is a
logical line of its own, so the cursor and a copy treat it like any other line.
Its borders are rows that say nothing.

Create `crates/avandar-tui-document/src/markdown/table_builder.rs`:

```rust
//! The parser's cells to one logical line per table row.

use std::sync::Arc;

use avandar_tui_widgets::style::{cell_width, text_to_portable};
use ratatui::layout::Alignment;

use super::table::{Table, TableRow};
use crate::document::logical_line::{LineKind, LogicalLine, PieceStyle};

/// Collects the cells of a table while it is read.
pub struct TableBuilder {
    alignments: Vec<Alignment>,
    rows: Vec<Vec<String>>,
    cell: String,
}

impl TableBuilder {
    /// A table with a column for each alignment.
    pub fn new(alignments: Vec<pulldown_cmark::Alignment>) -> Self {
        Self {
            alignments: alignments.into_iter().map(to_alignment).collect(),
            rows: Vec::new(),
            cell: String::new(),
        }
    }

    /// Starts the header or a row.
    pub fn start_row(&mut self) {
        self.rows.push(Vec::new());
    }

    /// Adds text to the open cell.
    pub fn push_text(&mut self, text: &str) {
        self.cell.push_str(text);
    }

    /// The text of the open cell so far.
    pub fn cell_text(&self) -> &str {
        &self.cell
    }

    /// Ends the open cell.
    pub fn finish_cell(&mut self) {
        let cell = std::mem::take(&mut self.cell);
        if let Some(row) = self.rows.last_mut() {
            row.push(cell);
        }
    }

    /// One logical line per row. A row with missing cells gets empty ones.
    pub fn build(mut self) -> Vec<LogicalLine> {
        let num_columns = self.alignments.len();
        for row in &mut self.rows {
            row.resize(num_columns, String::new());
        }
        let table = Arc::new(Table {
            natural_widths: self.widest_cells(cell_width),
            drawn_widths: self.widest_cells(|cell| cell_width(&text_to_portable(cell))),
            header: self.rows.first().cloned().unwrap_or_default(),
            num_rows: self.rows.len(),
            alignments: self.alignments,
        });
        self.rows
            .iter()
            .enumerate()
            .map(|(index, cells)| create_table_line(&table, index, cells))
            .collect()
    }

    fn widest_cells(&self, measure: impl Fn(&str) -> usize) -> Vec<u16> {
        (0..self.alignments.len())
            .map(|column| {
                let cells = self.rows.iter().map(|row| measure(&row[column]));
                let widest = cells.max().unwrap_or(0).max(1);
                u16::try_from(widest).unwrap_or(u16::MAX)
            })
            .collect()
    }
}

const fn to_alignment(alignment: pulldown_cmark::Alignment) -> Alignment {
    match alignment {
        pulldown_cmark::Alignment::Center => Alignment::Center,
        pulldown_cmark::Alignment::Right => Alignment::Right,
        pulldown_cmark::Alignment::Left | pulldown_cmark::Alignment::None => Alignment::Left,
    }
}

fn create_table_line(table: &Arc<Table>, index: usize, cells: &[String]) -> LogicalLine {
    let mut line = LogicalLine::default();
    let mut ranges = Vec::with_capacity(cells.len());
    for (column, cell) in cells.iter().enumerate() {
        if column > 0 {
            line.push_piece("\t", PieceStyle::default());
        }
        let start = line.text.len();
        line.push_piece(cell, PieceStyle::default());
        ranges.push(start..line.text.len());
    }
    line.kind = LineKind::TableRow(TableRow {
        table: Arc::clone(table),
        index,
        cells: ranges,
    });
    line
}
```

Create `crates/avandar-tui-document/src/markdown/table.rs`:

```rust
//! Tables: a grid when it fits, and one `Header: value` line per cell when a
//! column would have no cell.

use std::ops::Range;
use std::sync::Arc;

use avandar_tui_widgets::style::{
    Role, Theme, WidthLimit, allocate_column_widths, cell_width, text_to_portable,
    wrap_line_to_rows,
};
use ratatui::layout::Alignment;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::document::layout::{LinePart, WrappedLine, push_prefix};
use crate::document::line_map::PreparedLine;
use crate::document::logical_line::LogicalLine;
use crate::document::row::{DocumentRow, RowBuilder, RowPlace};
use crate::markdown::HORIZONTAL_LINE;

/// The left end, the joint and the right end of each border.
const TOP: [&str; 3] = ["┌", "┬", "┐"];
const MIDDLE: [&str; 3] = ["├", "┼", "┤"];
const BOTTOM: [&str; 3] = ["└", "┴", "┘"];
const SIDE: &str = "│";
const CUT: &str = "…";

/// Every glyph drawn here that is not text of the document.
#[cfg(test)]
pub const GLYPHS: [&[&str]; 4] = [&TOP, &MIDDLE, &BOTTOM, &[SIDE, CUT]];

/// What the rows of a table share.
#[derive(PartialEq, Eq)]
pub struct Table {
    /// Where the text of each column stands.
    pub alignments: Vec<Alignment>,
    /// The cells of the header.
    pub header: Vec<String>,
    /// How many rows there are, the header included.
    pub num_rows: usize,
    /// The widest cell of each column as it is.
    pub natural_widths: Vec<u16>,
    /// The widest cell of each column as it is drawn on a screen.
    pub drawn_widths: Vec<u16>,
}

/// One row of a table. Its line's text is its cells with a tab between them.
#[derive(Clone, PartialEq, Eq)]
pub struct TableRow {
    /// The table it belongs to.
    pub table: Arc<Table>,
    /// Its number. The header is 0.
    pub index: usize,
    /// Where each cell is in the line's text.
    pub cells: Vec<Range<usize>>,
}

/// One table row on its way to drawn rows.
struct TableRowLayout<'a> {
    row: &'a TableRow,
    line: &'a LogicalLine,
    document_line: usize,
    row_width: u16,
    is_natural: bool,
    theme: &'a Theme,
}

impl TableRow {
    /// The drawn rows of this table row, its borders included.
    pub fn lay_out(
        &self,
        line: &LogicalLine,
        document_line: usize,
        width: WidthLimit,
        theme: &Theme,
    ) -> Vec<DocumentRow> {
        let mut layout = TableRowLayout {
            row: self,
            line,
            document_line,
            row_width: u16::MAX,
            is_natural: true,
            theme,
        };
        let WidthLimit::Cells(row_width) = width else {
            return layout.lay_out_grid(&self.table.natural_widths);
        };
        layout.row_width = row_width;
        layout.is_natural = false;
        let available = row_width.saturating_sub(layout.prefix_cells());
        self.table.column_widths(available).map_or_else(
            || layout.lay_out_stack(),
            |widths| layout.lay_out_grid(&widths),
        )
    }

    const fn is_header(&self) -> bool {
        self.index == 0
    }

    fn is_last(&self) -> bool {
        self.index + 1 == self.table.num_rows
    }
}

impl Table {
    /// The width of each column in `available` cells. `None` when a column
    /// would have none.
    fn column_widths(&self, available: u16) -> Option<Vec<u16>> {
        let num_columns = u16::try_from(self.alignments.len()).unwrap_or(u16::MAX);
        // A border and two blanks for each column, and the last border.
        let added = num_columns.saturating_mul(3).saturating_add(1);
        let available = available.checked_sub(added)?;
        if available < num_columns {
            return None;
        }
        let wanted: usize = self.drawn_widths.iter().copied().map(usize::from).sum();
        if wanted <= usize::from(available) {
            return Some(self.drawn_widths.clone());
        }
        Some(allocate_column_widths(&self.drawn_widths, available))
    }
}

impl TableRowLayout<'_> {
    fn prefix_cells(&self) -> u16 {
        let mut builder = RowBuilder::default();
        push_prefix(&mut builder, self.line, true, self.row_width, self.theme);
        u16::try_from(builder.num_cells()).unwrap_or(u16::MAX)
    }

    fn start_row(&self, is_first_row: bool) -> RowBuilder {
        let mut builder = RowBuilder::default();
        push_prefix(
            &mut builder,
            self.line,
            is_first_row,
            self.row_width,
            self.theme,
        );
        builder
    }

    fn lay_out_grid(&self, widths: &[u16]) -> Vec<DocumentRow> {
        let end = self.line.text.len();
        let mut rows = Vec::new();
        if self.row.is_header() {
            rows.push(self.lay_out_border(TOP, widths, 0, true));
        } else if self.row.index == 1 {
            rows.push(self.lay_out_border(MIDDLE, widths, 0, true));
        }
        let is_last = self.row.is_last();
        rows.push(self.lay_out_cells(widths, rows.is_empty()).build(RowPlace {
            document_line: self.document_line,
            is_wrapped: is_last,
            is_border: self.row.cells.iter().all(Range::is_empty),
            source: 0..end,
            next_start: end,
            ..RowPlace::default()
        }));
        if is_last {
            rows.push(self.lay_out_border(BOTTOM, widths, end, false));
        }
        rows
    }

    /// A border, which stands at `offset` of the text and says nothing.
    fn lay_out_border(
        &self,
        [left, joint, right]: [&str; 3],
        widths: &[u16],
        offset: usize,
        is_wrapped: bool,
    ) -> DocumentRow {
        let columns: Vec<String> = widths
            .iter()
            .map(|width| HORIZONTAL_LINE.repeat(usize::from(*width) + 2))
            .collect();
        let mut builder = self.start_row(offset == 0 && is_wrapped);
        builder.push_added(
            format!("{left}{}{right}", columns.join(joint)),
            self.theme.style(Role::Muted),
        );
        builder.build(RowPlace {
            document_line: self.document_line,
            is_wrapped,
            is_border: true,
            source: offset..offset,
            next_start: offset,
            ..RowPlace::default()
        })
    }

    fn lay_out_cells(&self, widths: &[u16], is_first_row: bool) -> RowBuilder {
        let border = self.theme.style(Role::Muted);
        let mut builder = self.start_row(is_first_row);
        builder.push_added(SIDE, border);
        let cells = self.row.cells.iter().zip(widths);
        for ((cell, width), alignment) in cells.zip(&self.row.table.alignments) {
            let num_blanks = width.saturating_sub(self.cell_cells(cell, *width));
            let num_left = match alignment {
                Alignment::Right => num_blanks,
                Alignment::Center => num_blanks / 2,
                Alignment::Left => 0,
            };
            builder.push_added(" ".repeat(usize::from(num_left) + 1), Style::new());
            self.push_cell(&mut builder, cell, *width);
            let num_right = usize::from(num_blanks - num_left) + 1;
            builder.push_added(" ".repeat(num_right), Style::new());
            builder.push_added(SIDE, border);
        }
        builder
    }

    /// How many cells of a column `width` wide a cell's text takes.
    fn cell_cells(&self, cell: &Range<usize>, width: u16) -> u16 {
        let mut builder = RowBuilder::default();
        self.push_cell(&mut builder, cell, width);
        u16::try_from(builder.num_cells()).unwrap_or(u16::MAX)
    }

    /// Draws a cell's text. What does not fit is `…`, which stands for the
    /// rest of the cell.
    fn push_cell(&self, builder: &mut RowBuilder, cell: &Range<usize>, width: u16) {
        let style = if self.row.is_header() {
            self.theme.style(Role::Heading)
        } else {
            Style::new()
        };
        let text = &self.line.text[cell.clone()];
        if self.is_natural {
            builder.push_whole(text, cell.clone(), style);
            return;
        }
        let num_cells = cell_width(&text_to_portable(text));
        let is_cut = num_cells > usize::from(width);
        let limit = if is_cut { width - 1 } else { width };
        let rows = wrap_line_to_rows(&Line::from(Span::raw(text.to_owned())), u16::MAX);
        let Some(row) = rows.first() else { return };
        let mut column = 0;
        while usize::from(column) < num_cells {
            let source = row.source_at(column);
            let drawn = text_to_portable(&text[source.clone()]);
            let end = column + u16::try_from(cell_width(&drawn)).unwrap_or(1).max(1);
            if end > limit {
                break;
            }
            builder.push_whole(
                drawn,
                cell.start + source.start..cell.start + source.end,
                style,
            );
            column = end;
        }
        if is_cut {
            let rest = cell.start + row.source_at(column).start..cell.end;
            builder.push_whole(CUT, rest, style);
        }
    }

    /// Each cell on its own wrapped line after its header. A blank row stands
    /// between two table rows. The header alone draws nothing, unless there
    /// are no other rows.
    fn lay_out_stack(&self) -> Vec<DocumentRow> {
        if self.row.is_header() && !self.row.is_last() {
            return Vec::new();
        }
        let mut rows = Vec::new();
        if self.row.index > 1 {
            rows.push(self.start_row(true).build(RowPlace {
                document_line: self.document_line,
                is_wrapped: true,
                is_border: true,
                ..RowPlace::default()
            }));
        }
        let heading = self.theme.style(Role::Heading);
        for (column, cell) in self.row.cells.iter().enumerate() {
            let mut prepared = PreparedLine::default();
            let text = &self.line.text[cell.clone()];
            if self.row.is_header() {
                prepared.push_copied(text, cell.start, heading);
            } else {
                let header = &self.row.table.header[column];
                prepared.push_added(&format!("{header}: "), heading);
                prepared.push_copied(text, cell.start, Style::new());
            }
            let following = self.row.cells.get(column + 1);
            let part = LinePart {
                range: cell.clone(),
                next_start: following.map_or(self.line.text.len(), |cell| cell.start),
                is_last: following.is_none(),
                is_border: cell.is_empty(),
            };
            let wrapped_line = WrappedLine {
                line: self.line,
                document_line: self.document_line,
                row_width: self.row_width,
                view_width: self.row_width,
                theme: self.theme,
            };
            rows.extend(wrapped_line.to_rows(prepared, &part));
        }
        rows
    }
}
```

In `crates/avandar-tui-document/src/markdown/mod.rs`, replace:

```rust
mod renderer;
```

with:

```rust
mod renderer;
pub mod table;
mod table_builder;
```

In `crates/avandar-tui-document/src/markdown/mod.rs`, replace:

```rust
/// What a rule is made of.
```

with:

```rust
/// What a rule and the horizontal edges of a table are made of.
```

In `crates/avandar-tui-document/src/markdown/renderer.rs`, replace:

```rust
use super::inline::InlineStyles;
```

with:

```rust
use super::inline::InlineStyles;
use super::table_builder::TableBuilder;
```

In `crates/avandar-tui-document/src/markdown/renderer.rs`, replace:

```rust
    code: Option<String>,
```

with:

```rust
    code: Option<String>,
    table: Option<TableBuilder>,
```

In `crates/avandar-tui-document/src/markdown/renderer.rs`, replace:

```rust
            }
            block => self.open_block(block),
```

with:

```rust
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.start_row();
                }
            }
            block => self.open_block(block),
```

In `crates/avandar-tui-document/src/markdown/renderer.rs`, replace:

```rust
                self.containers.open_item();
            }
            _ => {}
```

with:

```rust
                self.containers.open_item();
            }
            Tag::Table(alignments) => {
                self.finish_marker();
                self.finish_line();
                self.table = Some(TableBuilder::new(alignments));
            }
            _ => {}
```

In `crates/avandar-tui-document/src/markdown/renderer.rs`, replace:

```rust
            TagEnd::Link => self.close_link(),
```

with:

```rust
            TagEnd::Link => self.close_link(),
            TagEnd::TableCell => {
                if let Some(table) = &mut self.table {
                    table.finish_cell();
                }
            }
```

In `crates/avandar-tui-document/src/markdown/renderer.rs`, replace:

```rust
                self.finish_line();
                self.containers.close();
            }
            _ => {}
```

with:

```rust
                self.finish_line();
                self.containers.close();
            }
            TagEnd::Table => {
                for line in self.table.take().map_or_else(Vec::new, TableBuilder::build) {
                    self.push_line(line, false);
                }
                self.is_blank_due = true;
            }
            _ => {}
```

In `crates/avandar-tui-document/src/markdown/renderer.rs`, replace:

```rust
    /// What was read of the open line.
    fn text(&self) -> &str {
        &self.line.text
```

with:

```rust
    /// What was read of the open cell or line.
    fn text(&self) -> &str {
        self.table
            .as_ref()
            .map_or(self.line.text.as_str(), TableBuilder::cell_text)
```

In `crates/avandar-tui-document/src/markdown/renderer.rs`, replace:

```rust
        if !text.is_empty() {
            self.line.push_piece(text, style);
```

with:

```rust
        match &mut self.table {
            Some(table) => table.push_text(text),
            None if text.is_empty() => {}
            None => self.line.push_piece(text, style),
```

In `crates/avandar-tui-document/src/markdown/tests.rs`, replace:

```rust
use super::{HORIZONTAL_LINE, containers};
```

with:

```rust
use super::{HORIZONTAL_LINE, containers, table};
```

In `crates/avandar-tui-document/src/markdown/tests.rs`, replace:

```rust
    for glyph in drawn {
```

with:

```rust
    let glyphs = drawn
        .into_iter()
        .chain(table::GLYPHS.into_iter().flatten().copied());
    for glyph in glyphs {
```

In `crates/avandar-tui-document/src/document/logical_line.rs`, replace:

```rust
    Rule,
```

with:

```rust
    Rule,
    /// One row of a table.
    #[cfg(feature = "markdown")]
    TableRow(crate::markdown::table::TableRow),
```

In `crates/avandar-tui-document/src/document/layout.rs`, replace:

```rust

use avandar_tui_widgets::style::{Palette, Role, Theme, WrappedRow, cell_width, wrap_line_to_rows};
```

with:

```rust

#[cfg(feature = "markdown")]
use avandar_tui_widgets::style::WidthLimit;
use avandar_tui_widgets::style::{Palette, Role, Theme, WrappedRow, cell_width, wrap_line_to_rows};
```

In `crates/avandar-tui-document/src/document/layout.rs`, replace:

```rust
        LineKind::Rule => return vec![lay_out_rule(line, document_line, rules)],
```

with:

```rust
        LineKind::Rule => return vec![lay_out_rule(line, document_line, rules)],
        #[cfg(feature = "markdown")]
        LineKind::TableRow(row) => {
            let width = WidthLimit::Cells(rules.width);
            return row.lay_out(line, document_line, width, rules.theme);
        }
```

In `crates/avandar-tui-document/src/document/layout.rs`, replace:

```rust
pub fn to_natural_lines(line: &LogicalLine, theme: &Theme) -> Vec<Line<'static>> {
```

with:

```rust
pub fn to_natural_lines(line: &LogicalLine, theme: &Theme) -> Vec<Line<'static>> {
    #[cfg(feature = "markdown")]
    if let LineKind::TableRow(row) = &line.kind {
        let rows = row.lay_out(line, 0, WidthLimit::Natural, theme);
        return rows.iter().map(|row| row.line().clone()).collect();
    }
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --features markdown`

Expected: PASS, 99 tests. New are 15 in `markdown_tables` and 1 in
`rows_as_lines`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): draw markdown tables"
```

### Task 8: Selecting and copying

**Files:**

- Create: `src/surface.rs`
- Change: `Cargo.toml`, `src/lib.rs`
- Test: `tests/surface.rs`, `tests/copying.rs`, `tests/redaction.rs`

- [ ] **Step 1: Add the feature and write the failing tests**

`tests/surface.rs` runs the rules that `ratatui-mouse` tests its own surfaces
with, from that crate's test directory. `tests/copying.rs` holds every row of
the two tables in the spec's
[Selecting text](../specs/avandar-tui-document.md#selecting-text), and puts
generated texts through widths 2 to 30.

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml
authors.workspace = true
```

with:

```toml
authors.workspace = true
# This test includes the surface contract of ratatui-mouse, which the package
# does not have.
exclude = ["tests/surface.rs"]
```

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml
markdown = ["dep:pulldown-cmark"]
```

with:

```toml
markdown = ["dep:pulldown-cmark"]
# Selecting text in a document with ratatui-mouse.
mouse = ["dep:ratatui-mouse"]
```

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml
ratatui.workspace = true
```

with:

```toml
ratatui.workspace = true
ratatui-mouse = { workspace = true, optional = true }
```

Create `crates/avandar-tui-document/tests/surface.rs`:

```rust
//! A document follows the rules of every surface text is selected in.
#![cfg(feature = "mouse")]

mod common;
#[path = "../../ratatui-mouse/tests/common/surface_contract.rs"]
mod surface_contract;

use avandar_tui_document::{Document, DocumentRow};
use common::{FAMILY, create_view, create_view_without_cursor};
use ratatui_mouse::{ContentRange, SelectableSurface, WordCharacters};
use surface_contract::{
    ROWS, VISIBLE_ROWS, WIDTH, WRAPPED_ROWS, assert_surface_contract, create_point,
};

/// The rows of the shared fixture as the text they come from.
fn fixture_text() -> String {
    let [first, second, third, start, end] = ROWS;
    format!("{first}\n{second}\n{third}\n{start}{end}")
}

#[test]
fn a_document_follows_the_shared_contract() {
    let document = Document::from_text(fixture_text());
    let mut state = create_view_without_cursor(document.clone(), WIDTH, VISIBLE_ROWS);
    let is_wrapped: Vec<_> = state.rows().iter().map(DocumentRow::is_wrapped).collect();
    assert_eq!(is_wrapped, WRAPPED_ROWS);
    state.scroll_by(1);
    assert_surface_contract(&mut state.to_surface_mut());
    let mut state = create_view(document, WIDTH, VISIBLE_ROWS);
    state.scroll_by(1);
    assert_surface_contract(&mut state.to_surface_mut());
}

#[test]
fn a_character_is_all_of_its_cells() {
    let mut state = create_view(Document::from_text(format!("a\t{FAMILY}b")), 20, 2);
    let mut surface = state.to_surface_mut();
    let range = |first, last| ContentRange::new(create_point(0, first), create_point(0, last));
    for (columns, expected) in [
        (0..1, range(0, 0)),
        (1..4, range(1, 3)),
        (4..6, range(4, 5)),
        (6..7, range(6, 6)),
        (9..10, range(9, 9)),
    ] {
        for column in columns {
            assert_eq!(surface.character_at(create_point(0, column)), expected);
        }
    }
}

#[test]
fn a_word_and_a_line_cross_a_soft_wrap() {
    let text = "see https://example.com/a/b now";
    let mut state = create_view(Document::from_text(text), 12, 9);
    let mut surface = state.to_surface_mut();
    let words = WordCharacters::default();
    let word = surface.word_at(create_point(2, 3), &words).unwrap();
    assert_eq!(surface.text(word), "https://example.com/a/b");
    let line = surface.line_at(1);
    assert_eq!(surface.text(line), text);
    assert_eq!(surface.word_at(create_point(0, 9), &words), None);
}

#[test]
fn a_document_without_rows_has_nothing_to_select() {
    let mut state = create_view(Document::from_text("text"), 0, 5);
    let mut surface = state.to_surface_mut();
    let origin = create_point(0, 0);
    let all = ContentRange::new(origin, create_point(3, 3));
    assert!(surface.line_bounds().is_empty());
    assert_eq!(surface.text(all), "");
    assert_eq!(
        surface.character_at(origin),
        ContentRange::new(origin, origin)
    );
    assert_eq!(surface.word_at(origin, &WordCharacters::default()), None);
    assert_eq!(surface.line_at(0), ContentRange::new(origin, origin));
    assert_eq!(surface.scroll_by(1), 0);
}
```

For ATK-37 preserve the raw `WrappedRow` ranges in `push_wrapped_cells`
and `positions_between`. Combine the endpoints first. Widen once in
`Document::source_text` via `snap_range`, including across wraps. On the
mouse path use the same `snap_offset` on the outer ends of the complete
range in `DocumentSurface::text` before trimming. Leave empty ranges
empty. Never expand each cell separately or use drawn boundaries for editing. Verify the test below rejects both per-cell
expansion and bypassing `snap_range`.

Create `crates/avandar-tui-document/tests/copying.rs`:

```rust
//! What a copy between two cells returns: the text, never the drawing.
#![cfg(all(feature = "markdown", feature = "mouse"))]

mod common;

use avandar_tui_document::{Document, DocumentSettings, DocumentState, MarkdownSettings};
use avandar_tui_widgets::style::{Palette, Theme};
use common::{FAMILY, FIRST_PERSON, cell, create_view, drawn_rows};
use ratatui::layout::Size;
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};
use ratatui_mouse::{ContentPoint, ContentRange, SelectableSurface, WordCharacters};

/// A row and a column.
type Cell = (usize, u32);

const END: Cell = (usize::MAX, u32::MAX);

fn text(text: impl Into<String>, width: u16) -> DocumentState {
    create_view(Document::from_text(text), width, 20)
}

fn markdown(markdown: &str, width: u16) -> DocumentState {
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    create_view(document, width, 20)
}

fn to_point((row, column): Cell) -> ContentPoint {
    ContentPoint {
        line: i64::try_from(row).unwrap(),
        column,
    }
}

/// `to`, or the last cell of all when it is [`END`].
fn last_cell(state: &DocumentState, to: Cell) -> Cell {
    if to == END {
        (state.rows().len() - 1, u32::MAX)
    } else {
        to
    }
}

/// What a selection from one cell to the other copies.
fn copy(state: &mut DocumentState, from: Cell, to: Cell) -> String {
    let to = last_cell(state, to);
    let range = ContentRange::new(to_point(from), to_point(to));
    state.to_surface_mut().text(range)
}

/// The same without a mouse, which drops nothing.
fn text_between(state: &DocumentState, from: Cell, to: Cell) -> String {
    let to = last_cell(state, to);
    let positions = state.positions_between(cell(from.0, from.1), cell(to.0, to.1));
    state.document().source_text(positions).into_owned()
}

/// Checks both ways to copy, and that the order of the cells does not matter.
#[track_caller]
fn assert_copies(state: &mut DocumentState, from: Cell, to: Cell, expected: &str) {
    assert_eq!(copy(state, from, to), expected);
    assert_eq!(text_between(state, from, to), expected);
    let to = last_cell(state, to);
    assert_eq!(text_between(state, to, from), expected, "backward");
}

#[test]
fn the_document_widens_only_the_final_copy() {
    let source = "\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x";
    for line in [
        Line::from(source),
        Line::from(vec![source[..7].red(), source[7..].blue()]),
    ] {
        let mut state = create_view(Document::from_lines([line.clone()]), 4, 2);
        let row = &state.rows()[0];
        assert_eq!(row.source_at(0), Some(0..11));
        assert_eq!(row.source_at(1), Some(0..11));
        assert_eq!(row.source_at(2), Some(11..15));
        assert_eq!(row.column_of(11), 2);
        let flag = state.positions_between(cell(0, 0), cell(0, 1));
        let last = state.positions_between(cell(0, 2), cell(0, 2));
        assert_eq!((flag.start.offset, flag.end.offset), (0, 11));
        assert_eq!((last.start.offset, last.end.offset), (11, 15));
        assert_copies(&mut state, (0, 1), (0, 1), &source[..15]);
        assert_copies(&mut state, (0, 2), (0, 2), &source[7..15]);
        assert_copies(&mut state, (0, 0), (0, 2), &source[..15]);
        let mut wrapped = create_view(Document::from_lines([line]), 2, 3);
        assert_copies(&mut wrapped, (0, 1), (1, 0), &source[..15]);
    }
}

#[test]
fn whitespace_a_wrap_dropped_comes_back() {
    let mut state = text("one two  three", 8);
    assert_eq!(drawn_rows(&state), ["one two", "three"]);
    assert_copies(&mut state, (0, 0), (1, 4), "one two  three");
    assert_copies(&mut state, (0, 7), (1, 4), "three");
}

#[test]
fn a_cluster_that_draws_nothing_goes_with_its_neighbour() {
    let mut state = text("a\u{200B}b", 10);
    assert_eq!(drawn_rows(&state), ["ab"]);
    assert_copies(&mut state, (0, 0), (0, 0), "a\u{200B}");
    let mut state = text("\u{200B}a", 10);
    assert_eq!(drawn_rows(&state), ["a"]);
    assert_copies(&mut state, (0, 0), (0, 0), "\u{200B}a");
}

#[test]
fn a_cluster_split_between_two_styles_is_whole() {
    let accent = Line::from(vec!["e".red(), "\u{301}x".blue()]);
    let mut state = create_view(Document::from_lines([accent]), 10, 5);
    assert_eq!(drawn_rows(&state), ["\u{E9}x"]);
    assert_eq!(state.rows()[0].line().spans[0], Span::from("\u{E9}").red());
    assert_copies(&mut state, (0, 0), (0, 0), "e\u{301}");
    let pair = Line::from(vec!["\u{1F468}\u{200D}".red(), "\u{1F469}".blue()]);
    let mut state = create_view(Document::from_lines([pair]), 10, 5);
    assert_eq!(state.rows()[0].line().spans, [FIRST_PERSON.red()]);
    assert_copies(&mut state, (0, 1), (0, 1), "\u{1F468}\u{200D}\u{1F469}");
}

#[test]
fn a_tab_is_whole_from_each_of_its_cells() {
    let split = Line::from(vec!["\u{1F468}\u{200D}".red(), "\u{1F469}\tx".blue()]);
    let mut state = create_view(Document::from_lines([split]), 10, 5);
    assert_eq!(drawn_rows(&state), [format!("{FIRST_PERSON}  x")]);
    assert_copies(&mut state, (0, 2), (0, 4), "\tx");
    let mut state = text("a\tb", 10);
    assert_eq!(drawn_rows(&state), ["a   b"]);
    assert_copies(&mut state, (0, 2), (0, 4), "\tb");
    let mut state = text("ab\tcd", 4);
    assert_eq!(drawn_rows(&state), ["ab", "cd"]);
    assert_copies(&mut state, (0, 1), (1, 0), "b\tc");
}

#[test]
fn a_family_is_whole_from_either_half() {
    let mut state = text(format!("x{FAMILY}y"), 10);
    assert_eq!(drawn_rows(&state), [format!("x{FIRST_PERSON}y")]);
    assert_copies(&mut state, (0, 0), (0, 1), &format!("x{FAMILY}"));
    assert_copies(&mut state, (0, 2), (0, 3), &format!("{FAMILY}y"));
    let mut state = text(format!("ab {FAMILY} cd"), 4);
    assert_eq!(drawn_rows(&state), ["ab", FIRST_PERSON, "cd"]);
    assert_copies(&mut state, (0, 1), (1, 0), &format!("b {FAMILY}"));
}

#[test]
fn rewritten_characters_come_back() {
    let source = "\u{2764}\u{FE0F}a\u{1B}b";
    let mut state = text(source, 10);
    assert_eq!(drawn_rows(&state), ["\u{2764}a b"]);
    assert_copies(&mut state, (0, 0), END, source);
}

#[test]
fn a_selection_drops_blanks_at_line_ends_and_a_range_does_not() {
    let source = "a  \r\n\r\nb";
    let mut state = text(source, 10);
    assert_eq!(copy(&mut state, (0, 0), (2, 0)), "a\n\nb");
    assert_eq!(text_between(&state, (0, 0), (2, 0)), source);
}

#[test]
fn a_word_is_whole_over_a_soft_wrap() {
    let mut state = text("see https://example.com/a/b now", 12);
    let expected = ["see", "https://exam", "ple.com/a/b", "now"];
    assert_eq!(drawn_rows(&state), expected);
    let mut surface = state.to_surface_mut();
    let point = to_point((2, 3));
    let word = surface.word_at(point, &WordCharacters::default()).unwrap();
    assert_eq!(surface.text(word), "https://example.com/a/b");
}

#[test]
fn list_markers_are_text() {
    let mut state = markdown("- alpha\n- beta", 20);
    assert_copies(&mut state, (0, 0), END, "• alpha\n• beta");
    assert_copies(&mut state, (0, 2), (1, 5), "alpha\n• beta");
    let mut state = markdown("- a\n  - b", 20);
    assert_copies(&mut state, (0, 0), END, "• a\n  • b");
    let mut state = markdown("- [x] done", 20);
    assert_copies(&mut state, (0, 0), END, "• [x] done");
}

#[test]
fn the_indent_of_a_later_row_is_not_text() {
    let mut state = markdown("3. one two three", 10);
    assert_eq!(drawn_rows(&state), ["3. one two", "   three"]);
    assert_copies(&mut state, (0, 0), END, "3. one two three");
    assert_copies(&mut state, (1, 0), (1, 7), "three");
}

#[test]
fn the_bar_of_a_quote_is_not_text() {
    let mut state = markdown("> one two three", 9);
    assert_eq!(drawn_rows(&state), ["│ one two", "│ three"]);
    assert_copies(&mut state, (0, 0), END, "one two three");
    assert_copies(&mut state, (0, 0), (0, 0), "");
}

#[test]
fn code_copies_with_its_own_indentation_and_blank_lines() {
    let mut state = markdown("```\nfn a() {\n\n}\n```", 20);
    assert_eq!(drawn_rows(&state), ["  fn a() {", "  ", "  }"]);
    assert_copies(&mut state, (0, 0), END, "fn a() {\n\n}");
    let mut state = markdown("```\nif a {\n    b\n}\n```", 20);
    assert_copies(&mut state, (1, 0), (1, 9), "    b");
}

#[test]
fn inline_markup_is_not_text() {
    let mut state = markdown("a **b** c\n\nd", 20);
    assert_eq!(drawn_rows(&state), ["a b c", "", "d"]);
    assert_copies(&mut state, (0, 0), END, "a b c\n\nd");
}

#[test]
fn backticks_that_replace_a_color_are_not_text() {
    let document = Document::from_markdown("use `x y` now", MarkdownSettings::default());
    let mut state = DocumentState::new(document, DocumentSettings::default());
    state.lay_out(Size::new(20, 5), &Theme::from_palette(Palette::NoColor));
    assert_eq!(drawn_rows(&state), ["use `x y` now"]);
    assert_copies(&mut state, (0, 0), END, "use x y now");
}

#[test]
fn table_cells_copy_with_a_tab_between_them() {
    let table = "| File | Status |\n| --- | --- |\n| a.rs | done |";
    let mut state = markdown(table, 30);
    assert_copies(&mut state, (0, 0), END, "File\tStatus\na.rs\tdone");
    assert_copies(&mut state, (2, 0), (4, 16), "a.rs\tdone");
    assert_copies(&mut state, (3, 0), (3, 7), "a.rs");
    assert_copies(&mut state, (3, 7), (3, 16), "done");
    assert_copies(&mut state, (0, 0), (0, 16), "");
}

#[test]
fn a_cut_table_cell_copies_whole() {
    let mut state = markdown("| File |\n| --- |\n| src/version.rs |", 12);
    assert_eq!(drawn_rows(&state)[3], "│ src/ver… │");
    assert_copies(&mut state, (3, 0), (3, 11), "src/version.rs");
    assert_copies(&mut state, (3, 2), (3, 4), "src");
    assert_copies(&mut state, (3, 9), (3, 9), "sion.rs");
}

#[test]
fn a_table_copies_the_same_in_every_form() {
    let table = "| File | Status |\n| --- | --- |\n| a.rs | is done |\n| b.rs | |";
    for width in 9..40 {
        let mut state = markdown(table, width);
        let expected = "File\tStatus\na.rs\tis done\nb.rs";
        assert_eq!(copy(&mut state, (0, 0), END), expected, "at {width}");
    }
}

/// The next number below `limit` of a fixed sequence.
fn next_number(seed: &mut u64, limit: usize) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    usize::try_from(*seed >> 33).unwrap() % limit
}

#[test]
fn every_text_comes_back_at_every_width() {
    let pieces = [
        "a",
        " ",
        "  ",
        "\t",
        "one",
        "界字",
        "e\u{301}",
        "\u{200B}",
        "\u{2764}\u{FE0F}",
        FAMILY,
        "longerword",
        "\n",
        "\r\n",
        "-",
    ];
    let is_edge = |character: char| character.is_whitespace() || character == '\u{200B}';
    let mut seed = 7;
    for _ in 0..1000 {
        let num_pieces = next_number(&mut seed, 14) + 1;
        let source: String = (0..num_pieces)
            .map(|_| pieces[next_number(&mut seed, pieces.len())])
            .collect();
        for width in 2..=30 {
            let state = text(source.clone(), width);
            let copied = text_between(&state, (0, 0), END);
            let expected = source.trim_matches(is_edge);
            assert_eq!(
                copied.trim_matches(is_edge),
                expected,
                "{source:?} at {width}"
            );
        }
    }
}
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    assert_no_marker(&state.to_widget_mut(&dark_theme()));
```

with:

```rust
    assert_no_marker(&state.to_widget_mut(&dark_theme()));
    #[cfg(feature = "mouse")]
    assert_no_marker(&state.to_surface_mut());
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --all-features --test surface`

Expected: FAIL, does not compile: "no method named `to_surface_mut` found for
struct `DocumentState`".

- [ ] **Step 3: Write the surface**

The surface asks a private trait for rows and text, because a log answers the
same questions in `m9a-document-open`.

Create `crates/avandar-tui-document/src/surface.rs`:

```rust
//! A document as something text can be selected in, through the map from its
//! cells to its text.

use std::fmt;
use std::ops::{Range, RangeInclusive};

use ratatui_mouse::{ContentPoint, ContentRange, SelectableSurface, WordCharacters};
use unicode_segmentation::UnicodeSegmentation;

use crate::document::source::snap_offset;
use crate::document::{DocumentCell, DocumentPosition, DocumentRow, DocumentState};
use crate::row_window::rows_of_line;

/// What a surface needs from the state it selects in. A content line is a row.
trait SurfaceSource {
    /// Every row of the last layout.
    fn rows(&self) -> &[DocumentRow];
    /// The number of the first of them.
    fn first_row(&self) -> i64;
    fn scroll_offset(&self) -> DocumentCell;
    fn positions_between(&self, first: DocumentCell, last: DocumentCell)
    -> Range<DocumentPosition>;
    /// One line of the text between two positions, from 0 at the first.
    fn line_text(&self, line: usize) -> Option<&str>;
    fn scroll_by(&mut self, rows: i32) -> i32;
}

impl SurfaceSource for DocumentState {
    fn rows(&self) -> &[DocumentRow] {
        Self::rows(self)
    }

    fn first_row(&self) -> i64 {
        0
    }

    fn scroll_offset(&self) -> DocumentCell {
        Self::scroll_offset(self)
    }

    fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        Self::positions_between(self, first, last)
    }

    fn line_text(&self, line: usize) -> Option<&str> {
        self.document().line_text(line)
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        Self::scroll_by(self, rows)
    }
}

/// A document or a log as something text can be selected in. Made by
/// [`DocumentState::to_surface_mut`]. `Debug` shows counts and no text.
pub struct DocumentSurface<'a> {
    source: &'a mut dyn SurfaceSource,
}

impl DocumentState {
    /// The document as something text can be selected in.
    pub fn to_surface_mut(&mut self) -> DocumentSurface<'_> {
        DocumentSurface { source: self }
    }
}

impl fmt::Debug for DocumentSurface<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DocumentSurface")
            .field("num_rows", &self.source.rows().len())
            .field("scroll_offset", &self.source.scroll_offset())
            .finish_non_exhaustive()
    }
}

impl DocumentSurface<'_> {
    /// The cell at `point`. A point above the first row is its first cell.
    fn cell_at(&self, point: ContentPoint) -> DocumentCell {
        let row = point.line.saturating_sub(self.source.first_row());
        if row < 0 {
            return DocumentCell::default();
        }
        DocumentCell {
            row: usize::try_from(row).unwrap_or(usize::MAX),
            column: point.column,
        }
    }

    fn row_at(&self, line: i64) -> Option<&DocumentRow> {
        let row = usize::try_from(line.checked_sub(self.source.first_row())?).ok()?;
        self.source.rows().get(row)
    }

    fn point_at(&self, row: usize, column: u32) -> ContentPoint {
        ContentPoint {
            line: self
                .source
                .first_row()
                .saturating_add(i64::try_from(row).unwrap_or(i64::MAX)),
            column,
        }
    }

    /// The first and the last cell that draw a part of `text` in `line`.
    fn cells_of(&self, line: usize, text: &Range<usize>) -> Option<ContentRange> {
        let rows = self.source.rows();
        let mut found: Option<ContentRange> = None;
        for index in rows_of_line(rows, line) {
            let drawn = rows[index]
                .drawn_text()
                .filter(|drawn| drawn.source.start < text.end && drawn.source.end > text.start);
            for drawn in drawn {
                let cells = ContentRange {
                    start: self.point_at(index, drawn.column),
                    end: self.point_at(index, drawn.last_column()),
                };
                found = Some(found.map_or(cells, |found| found.union(cells)));
            }
        }
        found
    }
}

impl SelectableSurface for DocumentSurface<'_> {
    fn origin(&self) -> ContentPoint {
        let first = self.source.scroll_offset();
        self.point_at(first.row, first.column)
    }

    fn line_bounds(&self) -> RangeInclusive<i64> {
        let num_rows = i64::try_from(self.source.rows().len()).unwrap_or(i64::MAX);
        let first = self.source.first_row();
        first..=first.saturating_add(num_rows).saturating_sub(1)
    }

    fn character_at(&mut self, point: ContentPoint) -> ContentRange {
        self.row_at(point.line)
            .and_then(|row| self.cells_of(row.document_line(), &row.source_at(point.column)?))
            .unwrap_or_else(|| ContentRange::new(point, point))
    }

    fn word_at(
        &mut self,
        point: ContentPoint,
        word_characters: &WordCharacters,
    ) -> Option<ContentRange> {
        let row = self.row_at(point.line)?;
        let character = row.source_at(point.column)?;
        let text = self.source.line_text(row.document_line())?;
        let word = find_word(text, character.start, word_characters)?;
        self.cells_of(row.document_line(), &word)
    }

    fn line_at(&mut self, line: i64) -> ContentRange {
        let Some(row) = self.row_at(line) else {
            let point = ContentPoint { line, column: 0 };
            return ContentRange::new(point, point);
        };
        let rows = self.source.rows();
        let line_rows = rows_of_line(rows, row.document_line());
        let last = line_rows.end - 1;
        ContentRange::new(
            self.point_at(line_rows.start, 0),
            self.point_at(last, rows[last].num_cells().saturating_sub(1)),
        )
    }

    fn text(&mut self, range: ContentRange) -> String {
        let positions = self
            .source
            .positions_between(self.cell_at(range.start), self.cell_at(range.end));
        if positions.start >= positions.end {
            return String::new();
        }
        let mut copied = String::new();
        for line in positions.start.line..=positions.end.line {
            let text = self.source.line_text(line).unwrap_or_default();
            let start = if line == positions.start.line {
                snap_offset(text, positions.start.offset, false)
            } else {
                0
            };
            let end = if line == positions.end.line {
                snap_offset(text, positions.end.offset, true)
            } else {
                text.len()
            };
            if line > positions.start.line {
                copied.push('\n');
            }
            copied.push_str(text.get(start..end).unwrap_or_default().trim_end());
        }
        copied.truncate(copied.trim_end_matches('\n').len());
        copied
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        self.source.scroll_by(rows)
    }
}

/// The word of `text` that holds `offset`.
fn find_word(text: &str, offset: usize, word_characters: &WordCharacters) -> Option<Range<usize>> {
    let mut start = None;
    for (cluster_start, cluster) in text.grapheme_indices(true) {
        let is_in_word = cluster.chars().next().is_some_and(|character| {
            !character.is_whitespace() && word_characters.contains(character)
        });
        if is_in_word {
            start.get_or_insert(cluster_start);
        } else if cluster_start > offset {
            return start.map(|start| start..cluster_start);
        } else {
            start = None;
        }
    }
    start.map(|start| start..text.len())
}
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
mod row_window;
```

with:

```rust
mod row_window;
#[cfg(feature = "mouse")]
mod surface;
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
pub use markdown::{MarkdownSettings, markdown_to_lines};
```

with:

```rust
pub use markdown::{MarkdownSettings, markdown_to_lines};
#[cfg(feature = "mouse")]
pub use surface::DocumentSurface;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS, 122 tests. New are 19 in `copying` and 4 in `surface`.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-document
git commit -m "feat(document): select and copy the text behind the rows"
```

### Task 9: Finish

**Files:**

- Create: `docs/document.md`
- Change: `src/lib.rs`, `docs/architecture.md`
- Delete: `docs/plans/m9a-document-view.md`

- [ ] **Step 1: Write the docs**

The two examples in the crate docs are compiled, and the first one runs.

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
//! cursor.
```

with:

```rust
//! cursor.
//!
//! | Part | A thin layer over | What this crate adds | Use the base crate instead when |
//! | --- | --- | --- | --- |
//! | Markdown (`markdown`) | [`pulldown-cmark`](https://docs.rs/pulldown-cmark) | Styled, wrapped terminal rows with tables measured in cells and the toolkit's color roles | You need HTML, or your own layout from the parser's events |
//! | Documents | nothing | The view, its cursor and the way from a cell back to the text | A plain `Paragraph` with a scroll offset is enough |
//!
//! A [`Document`] holds the text. A [`DocumentState`] has the cursor, the
//! scroll position and the rows of the last layout, and draws them:
//!
//! ```
//! use avandar_tui_document::{Document, DocumentMotion, DocumentSettings, DocumentState};
//! use avandar_tui_widgets::Theme;
//! use ratatui::layout::Size;
//!
//! let document = Document::from_text("one two  three\nfour");
//! let mut state = DocumentState::new(document, DocumentSettings::default());
//! let theme = Theme::from_background(None, false);
//! let size = Size::new(8, 2);
//!
//! // Drawing does this. A host that uses only the rows calls it itself.
//! state.lay_out(size, &theme);
//! let _ = state.apply(DocumentMotion::Down(2));
//!
//! let rows: Vec<String> = state.to_lines(size, &theme).iter().map(|row| row.to_string()).collect();
//! assert_eq!(rows, ["three", "four"]);
//! ```
//!
//! In a frame:
//!
//! ```no_run
//! # use avandar_tui_document::DocumentState;
//! # use avandar_tui_widgets::Theme;
//! # use ratatui::{Frame, layout::Rect};
//! # fn draw(frame: &mut Frame<'_>, state: &mut DocumentState, theme: &Theme, area: Rect) {
//! frame.render_widget(state.to_widget_mut(theme), area);
//! if let Some(position) = state.cursor_screen_position(area) {
//!     frame.set_cursor_position(position);
//! }
//! # }
//! ```
//!
//! # What a copy returns
//!
//! Rows are for drawing only. A wrap drops spaces, an emoji sequence is drawn
//! in a plainer form, and a bullet was never in the text. So nothing here reads
//! text back from cells: [`DocumentState::positions_between`] turns two cells
//! into a range of the document's own text, and [`Document::source_text`]
//! returns that text as the app gave it.
//!
//! # Features
//!
//! | Feature | Adds |
//! | --- | --- |
//! | `markdown` | `Document::from_markdown` and `markdown_to_lines` |
//! | `mouse` | `DocumentSurface`, for selecting text with `ratatui-mouse` |
//!
//! Both are off by default. None of this starts a thread, reads a file or
//! writes to the terminal.
```

Create `docs/document.md`:

````markdown
# Documents

`avandar-tui-document` shows text a person reads: plain text, lines the app
styled itself, and markdown. Its types and their contracts are in its rustdoc.
This page says how the parts fit together and which rules hold them.

## Four words

| Word | Means |
| --- | --- |
| Source | The text the app gave. It is never changed. |
| Logical line | A line before wrapping: a line of plain text, or one heading, paragraph, list item, code line or table row of markdown |
| Line text | What a logical line says, in the app's own characters. The cursor walks through it and copies are slices of it. |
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
returns that range as the app wrote it. `DocumentSurface`, behind the `mouse`
feature, answers `ratatui-mouse` through the same map. An app must not put a
`LineSurface` over the drawn rows: it would copy the drawing.

## The cursor

The cursor is a position in the text, so it stays on its character when the
width or the theme changes. It stands on characters only, never on something
the layout added, and passes over the borders of a table. A motion moves it at
once, and the scroll position follows at the next layout by the smallest
distance that shows it. A view without a cursor scrolls instead.

The default keys are the arrows, Page Up, Page Down, Home and End, the last two
also with Ctrl. Letters, Back and Home are the app's: it turns them into a
`DocumentMotion`, or handles them before it asks the view.

## Markdown

`pulldown-cmark` reads the text once, when the document is made, into logical
lines that name roles instead of colors. Lists and quotes are prefixes, and a
marker such as `3. ` or `[x] ` is part of what a line says, so a copied list
keeps its numbers. Code lines keep one row and scroll sideways. A table row is
one logical line with a tab between its cells. It is drawn as a grid when each
column gets at least one cell, and as `Header: value` lines when not.

No meaning rests on color alone. Headings differ by modifiers, links are
underlined, and inline code keeps its backticks when there are no colors.

## Tests

Layers 1 and 2 of [testing.md](testing.md): the crate neither reads nor writes a
terminal, and every glyph it adds is one the capability probe measured. The copy
tests put text through every width and compare what comes back with the source.
````

In `docs/architecture.md`, before:

```text
├── avandar-tui-kit/    the umbrella crate: re-exports the others behind features
```

add:

```text
├── avandar-tui-document/  documents with a cursor and scrolling, markdown
```

In `docs/architecture.md`, before:

```text
├── inventory/          every extractable UI element in the source apps
```

add:

```text
├── document.md         documents: rows, the way back to the text, cursor, markdown
```

In `docs/architecture.md`, after:

```markdown
| `crossterm` | The terminal backend and input event types. Pinned to the version ratatui 0.30 builds against. |
```

add:

```markdown
| `pulldown-cmark` | The markdown parser, behind the document crate's `markdown` feature, without its command-line and HTML features. |
```

In `docs/architecture.md`, before:

```markdown
## Public READMEs and crate docs
```

add:

```markdown
## avandar-tui-document

The [document building block](document.md) shows plain text, styled lines and
markdown in one view that scrolls. A `Document` holds text, a `DocumentState`
the cursor, the scroll position and the rows of the last layout. The app owns
its loop, its files and its clipboard. Everything drawn keeps a map to the
text it stands for, and copying goes through that map.

Modules are private and the crate root re-exports the public items. It is not
published and not in the umbrella until opening files is in it.

| Dependency | Document crate use |
| --- | --- |
| `avandar-tui-widgets` | Its `style` module: roles, cell widths, wrapping with its map to the source, truncation and column widths. No feature of it is turned on. |
| `ratatui` | Styled lines, areas and buffers, with default features disabled. |
| `crossterm` | The key events a view takes. |
| `unicode-segmentation` | Whole characters: where the cursor stands, words, and the ends of a copied range. |
| `pulldown-cmark` | The markdown parser behind feature `markdown`, without its default features. |
| `ratatui-mouse` | The surface trait that `DocumentSurface` implements, behind feature `mouse`. |

```

- [ ] **Step 2: Run the mechanical checks**

Run:

```sh
cargo test --locked -p avandar-tui-document --all-features --test copying the_document_widens_only_the_final_copy
cargo test --locked -p avandar-tui-document --all-features --test rows_as_lines
cargo +1.88.0 test --locked -p avandar-tui-document --all-features
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
```

Require named passes for `the_document_widens_only_the_final_copy`,
`document_cells_follow_graphemes` and `the_widget_draws_its_lines_at_every_size`.
Expect at least 122 tests and 2 doc tests with all features, and
`check-features.sh` checks it with no feature, `markdown`, `mouse` and all. If
one fails, fix what it reports, then run all of them again.

- [ ] **Step 3: Check what the crate brings**

Run: `cargo tree -p avandar-tui-document -e normal --depth 1`

Expected: `avandar-tui-widgets`, `crossterm`, `ratatui` and
`unicode-segmentation`, and nothing else.

This slice touches no terminal, so layers 3 to 6 do not apply. Layer 7 is CI in
Step 5, where the same tests run on Windows.

- [ ] **Step 4: Delete this plan**

Run: `git rm docs/plans/m9a-document-view.md`

- [ ] **Step 5: Commit, push and read CI**

```sh
git add crates/avandar-tui-document docs/document.md docs/architecture.md
git commit -m "docs(document): describe the document crate"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds, and the Windows job includes all three named
regressions for `avandar-tui-document`.

Landing gives `m9a-document-open` its base. No app uses the crate before that
slice has landed too.
