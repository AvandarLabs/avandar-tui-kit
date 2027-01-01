# `m9a-dif-documents` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** dif shows, moves through and copies from the diff guide and the test
plan with the toolkit's document view, and opens what they name with the
toolkit's openers.

**Architecture:** `Guide` keeps the file's path and reads it. What the view
shows is a `DocumentState` in it, which holds the cursor and the scroll
position. dif's motions become `DocumentMotion`s, and the drag, the wheel past
an edge and `v` use the view's own `DocumentSurface`. `App` gets an opener,
which starts `nvim` for text and leaves the rest to the system.

**Tech Stack:** Rust edition 2024, `avandar-tui-kit` with `markdown` and the
features dif has, from one commit of `AvandarLabs/avandar-tui-kit`.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M9.a](../specs/roadmap.md#m9a-avandar-tui-document-viewing-and-opening),
[the adoption](../specs/avandar-tui-document.md#dif-m9a-dif-documents) and
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-documents`. While the
pull request of `m8-dif-agent` is open, start from its branch instead, and
rebase when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m9a-document-open`, on the toolkit's `main` | `git clone --quiet --branch main https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && grep -n 'pub use open' "$TOOLKIT/crates/avandar-tui-document/src/lib.rs"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | At least one line |
| A tmux window that starts in the app's own directory | `test "$(grep -c '"-c"' "$TOOLKIT/crates/avandar-tui-document/src/open/command_line.rs")" = 0` | Success |
| `m10-widget-lab`, on the toolkit's `main` | `grep -n 'avandar-tui-document?/mouse' "$TOOLKIT/crates/avandar-tui-kit/Cargo.toml"` | One line |
| `m8-dif-agent` | `grep -rn 'type LlmSession' apps/difit-wrapper/src/agent.rs` | One line |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 650 tests |

Require three MS-9 toolkit repairs before starting this slice. Review
the token grammar and examples separately before implementing ATK-87
and ATK-88. Use the adopted signatures and examples throughout this
plan, including the call to `resolved_against`. Keep parsing and tmux
argument handling in the toolkit.

From the landing records set `ATK86_FIX`, `ATK87_FIX` and `ATK88_FIX` to
the full toolkit commits. Keep the same checkout and revision for Task 1.
Run on macOS or Linux with tmux installed.

```sh
export TOOLKIT_REV="$(git -C "$TOOLKIT" rev-parse HEAD)"
(
set -eu
cd "$TOOLKIT"
for repair in "${ATK86_FIX:?}" "${ATK87_FIX:?}" "${ATK88_FIX:?}"; do
    git merge-base --is-ancestor "$repair" "$TOOLKIT_REV"
done
tmux -V
log=$(mktemp)
echo "$log"
cargo test --locked -p avandar-tui-document --all-features --test tmux_window -- --nocapture >"$log" 2>&1
cat "$log"
grep -F 'an_editor_in_a_tmux_window_gets_its_arguments_unchanged ... ok' "$log"
if grep -Ei 'skipped:|[1-9][0-9]* ignored' "$log"; then exit 1; fi
cargo test --locked -p avandar-tui-document --all-features
)
```

Check the regressions in the checkout against the test output. Stop on
a missing test, skip or mismatch, even with a successful exit.

- ATK-86 requires a real editor fixture in a private tmux server. Compare
  received native bytes including a non-UTF-8 argument ending in `;`.
  Check ordinary arguments, embedded and final semicolons and a final
  semicolon preceded by a backslash. Require the app's working directory.
- ATK-87 covers `~/a`, `~user/a`, a literal directory named `~` and an
  ordinary relative path. Never join a home-relative token to the repo.
- ATK-88 covers `src/a.rs:12:use`, literal colons, `a.rs:twelve`, Windows
  drives, `:12:5` and ranges. Check the agreed results through token
  parsing, resolution and the cursor used by dif.

Check ATK-77 and ATK-82 on the exact toolkit pin before adoption.
Run `cargo test --locked -p avandar-tui-document --all-features --test copying --test targets`
in `$TOOLKIT`. Require `whole_records_keep_an_empty_first_column`,
`only_a_selected_source_header_is_copied`,
`a_hidden_header_does_not_open_its_file` and
`the_logical_cursor_names_a_target_before_layout` to pass. A missing case holds
the pin. See [PX99](../specs/roadmap.md#made-for-the-user-not-by-them).

Tests that run a program in a pane start `$SHELL -ic` and wait up to 10 seconds.
A slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
the tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures, at the root of `avandar_tui_kit::document` | Read `$TOOLKIT/crates/avandar-tui-document/src/lib.rs` and the files it names | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| `DocumentSurface` exists when the umbrella has `markdown` and `mouse` | `cargo check` after the pin in Task 1 | Stop: `m10-widget-lab` is not on the pinned commit |
| The dif files have the shape `m8-dif-agent` left | Every edit below finds its text once | Apply the edit by its meaning |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::document
impl Document {
    pub fn from_markdown(markdown: impl Into<String>, settings: MarkdownSettings) -> Self;
    pub fn source(&self) -> Option<&str>;
}
impl DocumentState {
    pub fn new(document: Document, settings: DocumentSettings) -> Self;
    pub const fn document(&self) -> &Document;
    pub fn replace_document(&mut self, document: Document);
    pub fn lay_out(&mut self, size: Size, theme: &Theme);
    pub fn rows(&self) -> &[DocumentRow];
    pub const fn scroll_offset(&self) -> DocumentCell;
    pub fn cursor_cell(&self) -> Option<DocumentCell>;
    pub fn cursor_screen_position(&self, area: Rect) -> Option<Position>;
    pub const fn follow_column(&mut self, column: Option<u32>);
    pub fn apply(&mut self, motion: DocumentMotion) -> DocumentOutcome;
    pub const fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> DocumentView<'a>;
    pub fn to_surface_mut(&mut self) -> DocumentSurface<'_>; // with `mouse`
    pub fn target_under_cursor(&self, path_style: PathStyle) -> Option<Target>;
}
pub enum DocumentMotion {
    Up(u16), Down(u16), Left(u16), Right(u16), WordForward(u16), WordBack(u16),
    HalfPageUp, HalfPageDown, Start, End, /* others */
}
impl PathStyle { pub const fn native() -> Self; }
pub enum Target { Url(String), Path(PathTarget) }
impl Target { pub fn resolved_against(self, base_directory: &Path) -> Self; }
pub struct PathTarget { pub path: PathBuf, pub line: Option<u32> }

pub trait Opener { fn open(&self, target: &Target) -> Result<(), DocumentError>; }
pub struct SystemOpener; // implements `Opener`
pub struct CommandOpener { pub command: CommandLine } // implements `Opener`
pub struct CommandLine { pub program: OsString, pub arguments: Vec<OsString> }
impl CommandLine {
    pub fn new<A: Into<OsString>>(
        program: impl Into<OsString>,
        arguments: impl IntoIterator<Item = A>,
    ) -> Self;
    pub fn from_tmux_window(editor: &EditorCommand, path: &Path, line: Option<u32>) -> Self; // in the app's own directory
    pub fn run(&self) -> Result<(), DocumentError>;
}
impl EditorCommand { pub fn new(program: impl Into<OsString>) -> Self; }
pub fn is_text_file(path: &Path) -> bool;
```

### Produces

```rust
// src/tui/guide.rs
impl Guide {
    pub fn new(path: PathBuf) -> Self;
    pub fn refresh(&mut self) -> bool;
    pub fn path(&self) -> &Path;
    pub const fn view(&self) -> Option<&DocumentState>;
    pub const fn view_mut(&mut self) -> Option<&mut DocumentState>;
}
// src/tui/open_target.rs
pub type SharedOpener = Arc<dyn Opener + Send + Sync>;
pub struct ReviewOpener { /* private */ } // implements `Opener`
impl ReviewOpener { pub fn from_environment() -> Self; }
pub fn open_in_background(opener: &SharedOpener, target: Target);
pub fn open_url(url: &str);
// src/tui/app
pub struct App { pub opener: SharedOpener, /* and what it had */ }
```

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | The feature `markdown`. `pulldown-cmark` is no longer dif's own dependency. |
| `src/tui/guide.rs` | Change, all of it | A Markdown file and the document that shows it |
| `src/tui/markdown/mod.rs`, `markdown/inline.rs`, `markdown/table.rs`, `markdown/theme_tests.rs` | Delete | The toolkit reads and lays out Markdown |
| `src/tui/open_target.rs` | Change, all of it | dif's opener: `nvim` in tmux or iTerm2, and the system's launcher |
| `src/tui/app/scroll.rs` | Change | dif's motions as `DocumentMotion`, and `o` |
| `src/tui/app/select.rs`, `app/select/surfaces.rs` | Change | The toolkit's surface instead of `MarkdownSurface` |
| `src/tui/draw.rs`, `src/tui/mod.rs`, `src/tui/app/mod.rs`, `src/tui/startup/mod.rs` | Change | Drawing the view, the module list, and the opener |
| `src/tui/app/document_tests.rs` | Create | Where a reader moves, and what they copy and open |
| `src/tui/app/markdown_tests.rs` | Create | What a reader sees |
| `src/tui/app/select_tests.rs`, `src/tui/terminal_tests.rs` | Change | The view's own names, and a document on a terminal |
| `docs/architecture.md`, `docs/features.md`, `docs/keybindings.md`, `docs/testing.md` | Change | The document view and the opener |

What becomes of the tests that go: headings, lists, tables, code, wrapping, the
colors of Markdown, word motions, the token under the cursor and whether a file
is text are tests of the toolkit. dif keeps its own for reading the file, for
each change a reader sees, and for the program that opens a file.

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- dif reads its files itself, and only `Guide::refresh` does.
- The wheel, the arrow keys and `j`/`k` move the cursor. The view follows it.
- Every keybinding and every message stays.
- No test opens a window or starts a program for a file: the fixture's opener
  runs `false`, and one test puts its own opener there.
- `nvim` starts in dif's own directory, in tmux too, as today.
- `select_tests.rs` is just under the app's limit of 400 lines. New tests go in
  `document_tests.rs` and `markdown_tests.rs`.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: The guide and the test plan as documents

**Files:** `src/tui/app/document_tests.rs`, `src/tui/app/markdown_tests.rs`,
`src/tui/app/scroll.rs`, `Cargo.toml`, `Cargo.lock`, `src/tui/guide.rs`,
`src/tui/markdown/mod.rs`,
`src/tui/markdown/inline.rs`, `src/tui/markdown/table.rs`,
`src/tui/markdown/theme_tests.rs`, `src/tui/mod.rs`, `src/tui/draw.rs`,
`src/tui/app/select.rs`, `src/tui/app/select/surfaces.rs`,
`src/tui/app/select_tests.rs`, `src/tui/terminal_tests.rs`

- [ ] **Step 1: Write the tests of what a reader sees and copies**

They draw the diff guide on a screen, move in it with keys, and copy with a drag
or with three clicks, which go through the mouse controller like any others. A
triple click lands on a middle row of its paragraph, and an agent's text stands
beside it. In the table test, use a fresh reader per gesture so click
counts cannot carry over. A screen of 20 columns leaves eight inside
the guide. A drag across the four displayed rows and a triple click
inside that one record must agree. Keep the wide grid check too.

Create `apps/difit-wrapper/src/tui/app/document_tests.rs`:

````rust
//! Reading, moving through and copying from the two Markdown views.

use std::time::Instant;

use avandar_tui_kit::term::clipboard::CopyDelivery;
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use ratatui::style::Modifier;
use ratatui::{Terminal, backend::TestBackend};
use tempfile::TempDir;

use super::super::select::tests::fixture;
use super::App;
use crate::tui::{draw::draw, event_loop::dispatch_input};

/// Where the view starts on the screen, and how many cells wide it is.
const VIEW: Position = Position::new(1, 3);
const VIEW_WIDTH: u16 = 48;

/// A joined family, drawn as its first person.
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

/// dif with the diff guide in front, showing a file that says `markdown`.
struct Reader {
    _dir: TempDir,
    app: App,
    terminal: Terminal<TestBackend>,
}

impl Reader {
    fn new(markdown: &str) -> Self {
        let (dir, mut app) = fixture();
        std::fs::write(app.guide.path(), markdown).unwrap();
        app.update_difit_log();
        app.focus_difit();
        let terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
        let mut reader = Self {
            _dir: dir,
            app,
            terminal,
        };
        reader.draw();
        reader
    }

    fn draw(&mut self) {
        let app = &mut self.app;
        self.terminal.draw(|frame| draw(frame, app)).unwrap();
    }

    /// Gives the screen `width` columns. The view has half of them.
    fn resize(&mut self, width: u16) {
        self.terminal.backend_mut().resize(width, 24);
        self.draw();
    }

    /// What the first `count` rows of the view show, without blanks at the end.
    fn rows(&self, count: u16) -> Vec<String> {
        let buffer = self.terminal.backend().buffer();
        // Half of the screen without the border on both sides.
        let columns = VIEW.x..VIEW.x + buffer.area.width / 2 - 2;
        (VIEW.y..VIEW.y + count)
            .map(|y| columns.clone().map(|x| buffer[(x, y)].symbol()).collect())
            .map(|row: String| row.trim_end().to_owned())
            .collect()
    }

    /// Types `keys`, and returns the cell of the view the cursor is then on.
    fn cursor_after(&mut self, keys: &str) -> (u16, u16) {
        for key in keys.chars() {
            let key = KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE);
            let never = &mut |_: &str| panic!("moving must not copy");
            dispatch_input(&mut self.app, &Event::Key(key), Instant::now(), never);
        }
        self.draw();
        let position = self.terminal.get_cursor_position().unwrap();
        (position.x - VIEW.x, position.y - VIEW.y)
    }

    /// Drags from one cell of the view to another, and returns what is copied.
    fn copy(&mut self, first: (u16, u16), last: (u16, u16)) -> Option<String> {
        use MouseEventKind::{Down, Drag, Up};
        let button = MouseButton::Left;
        self.mouse(&[
            (Down(button), first),
            (Drag(button), last),
            (Up(button), last),
        ])
    }

    /// Presses and releases the button three times on one cell of the view, and
    /// returns what is copied in the end.
    fn triple_click(&mut self, cell: (u16, u16)) -> Option<String> {
        use MouseEventKind::{Down, Up};
        let button = MouseButton::Left;
        self.mouse(&[(Down(button), cell), (Up(button), cell)].repeat(3))
    }

    /// Sends mouse events on cells of the view, and returns what is copied last.
    fn mouse(&mut self, events: &[(MouseEventKind, (u16, u16))]) -> Option<String> {
        let mut copied = None;
        for &(kind, (column, row)) in events {
            let event = Event::Mouse(MouseEvent {
                kind,
                column: VIEW.x + column,
                row: VIEW.y + row,
                modifiers: KeyModifiers::NONE,
            });
            dispatch_input(&mut self.app, &event, Instant::now(), &mut |text| {
                copied = Some(text.to_owned());
                Ok(CopyDelivery::Confirmed)
            });
        }
        copied
    }

    /// The part of each row of the screen that is drawn as selected, without
    /// blanks at the end.
    fn selected(&mut self) -> Vec<String> {
        self.draw();
        let buffer = self.terminal.backend().buffer();
        let is_selected = |at: &Position| buffer[*at].modifier.contains(Modifier::REVERSED);
        let rows = buffer.area.rows();
        rows.map(|row| {
            row.positions()
                .filter(is_selected)
                .map(|at| buffer[at].symbol())
                .collect()
        })
        .map(|row: String| row.trim_end().to_owned())
        .filter(|row| !row.is_empty())
        .collect()
    }
}

#[test]
fn moving_past_a_short_row_keeps_the_column() {
    let mut reader = Reader::new("a long first row\n\nab\n\nanother long row\n");
    assert_eq!(reader.cursor_after("6ljj"), (1, 2));
    assert_eq!(reader.cursor_after("jj"), (6, 4));
}

#[test]
fn the_cursor_passes_over_the_borders_of_a_table() {
    let mut reader = Reader::new("| File |\n| --- |\n| a.rs |\n\nend\n");
    assert_eq!(
        reader.cursor_after(""),
        (2, 1),
        "the header, not the border"
    );
    assert_eq!(reader.cursor_after("j"), (2, 3), "the first body row");
}

#[test]
fn a_wrapped_paragraph_is_copied_as_one_line_in_its_own_characters() {
    let text = format!("one two three four five six seven eight nine ten  {FAMILY} eleven");
    let mut reader = Reader::new(&format!("{text}\n"));
    let second_row = reader.rows(2).remove(1);
    assert!(second_row.starts_with("\u{1F468} "), "{second_row}");

    assert_eq!(reader.copy((0, 0), (8, 1)), Some(text));
}

#[test]
fn a_triple_click_copies_the_whole_paragraph_from_its_middle_row() {
    let text = "one two three four five six seven ".repeat(4);
    let mut reader = Reader::new(&format!("before\n\n{text}\n\nafter\n"));
    let beside = "beside the guide\r\n".repeat(20);
    reader.app.llm_pane_mut().write_to_screen(&beside.into());
    reader.draw();
    let paragraph = reader.rows(5).split_off(2);

    let copied = reader.triple_click((9, 3));

    assert_eq!(copied.as_deref(), Some(text.trim_end()));
    assert_eq!(
        reader.selected(),
        paragraph,
        "and no cell of the other pane"
    );
}

#[test]
fn a_triple_click_keeps_to_one_item_table_row_line_of_code_or_quote() {
    let words = "several words that need more than one row of the pane";
    let mut reader = Reader::new(&format!(
        "- first\n- {words}: item\n- third\n\n\
         | File | Why |\n| --- | --- |\n| a.rs | {words} |\n| b.rs | no |\n\n\
         ```\nfn a() {{\n    b();\n}}\n```\n\n> {words}: quote\n"
    ));
    let rows = reader.rows(18);
    for (on_the_row, copied) in [
        ("pane: item", format!("• {words}: item")),
        ("a.rs", format!("a.rs\t{words}")),
        ("b();", "    b();".into()),
        ("pane: quote", format!("{words}: quote")),
    ] {
        let row = rows.iter().position(|row| row.contains(on_the_row));
        let row = row.unwrap_or_else(|| panic!("{on_the_row:?} in {rows:#?}"));
        let cell = (3, u16::try_from(row).unwrap());
        assert_eq!(reader.triple_click(cell), Some(copied));
    }
}

#[test]
fn a_table_is_copied_as_its_cells_and_a_border_copies_nothing() {
    let words = "several words that need more than one half of the pane";
    let table = format!("| File | Why |\n| --- | --- |\n| a.rs | {words} |\n");
    let mut reader = Reader::new(&table);

    let copied = format!("File\tWhy\na.rs\t{words}");
    assert_eq!(reader.copy((0, 0), (VIEW_WIDTH - 1, 4)), Some(copied));
    assert_eq!(reader.copy((0, 0), (VIEW_WIDTH - 1, 0)), None);
    check_stacked_copies();
}

fn stack(table: &str) -> Reader {
    let mut reader = Reader::new(table);
    reader.resize(20);
    reader
}

fn check_stacked_copies() {
    let header = "| File | Status |\n|-|-|";
    let one = format!("{header}\n| a.rs | done |");
    let many = format!("{one}\n| | next |");
    let record = "a.rs\tdone";
    let grid = "File\tStatus\na.rs\tdone";
    for (start, end) in [((0, 0), (7, 3)), ((7, 3), (0, 0))] {
        assert_eq!(stack(&one).copy(start, end).as_deref(), Some(record));
    }
    assert_eq!(stack(&one).triple_click((1, 3)).as_deref(), Some(record));
    assert_eq!(stack(&one).copy((0, 0), (4, 0)), None);
    assert_eq!(stack(&one).copy((0, 1), (1, 1)).as_deref(), Some("a."));
    assert_eq!(stack(header).copy((0, 0), (7, 1)).as_deref(), Some("File\tStatus"));
    let crossed = format!("intro\n\n{one}");
    assert_eq!(stack(&crossed).copy((7, 5), (0, 0)), Some(format!("intro\n\n{grid}")));
    for (start, end) in [((0, 0), (7, 7)), ((7, 7), (0, 0))] {
        assert_eq!(stack(&many).copy(start, end).as_deref(), Some("a.rs\tdone\n\tnext"));
    }
    assert_eq!(stack(&many).triple_click((1, 7)).as_deref(), Some("\tnext"));
    assert_eq!(Reader::new(&many).triple_click((10, 4)).as_deref(), Some("\tnext"));
    assert_eq!(Reader::new(&one).copy((0, 0), (16, 4)).as_deref(), Some(grid));
    assert_eq!(Reader::new(&one).copy((16, 4), (0, 2)).as_deref(), Some(record));
}

#[test]
fn code_is_copied_with_its_blank_lines_and_without_the_added_indent() {
    let mut reader = Reader::new("```\nfn a() {\n\n    b();\n}\n```\n");
    assert_eq!(
        reader.copy((0, 0), (9, 3)).as_deref(),
        Some("fn a() {\n\n    b();\n}")
    );
}

#[test]
fn a_scrolled_view_copies_the_row_under_the_pointer_and_stays_where_it_is() {
    let rows: Vec<String> = (0..40).map(|i| format!("row-{i}.rs:12")).collect();
    let mut reader = Reader::new(&format!("```\n{}\n```\n", rows.join("\n")));
    reader.cursor_after("30j");
    let first_row = reader.rows(1).remove(0);
    assert_ne!(first_row, "  row-0.rs:12");

    let copied = reader.copy((0, 0), (18, 0));
    assert_eq!(copied.as_deref(), Some(first_row.trim_start()));
    reader.draw();
    assert_eq!(reader.rows(1), [first_row]);
}

#[path = "markdown_tests.rs"]
mod markdown;
````

Create `apps/difit-wrapper/src/tui/app/markdown_tests.rs`:

```rust
//! What the two Markdown views draw.

use avandar_tui_kit::widgets::style::theme::{Palette, Role, Theme};

use super::{Reader, VIEW};

#[test]
fn a_quote_has_a_bar_and_blank_code_lines_stay() {
    let reader = Reader::new("> said\n\n```\nfirst\n\nsecond\n```\n");
    assert_eq!(
        reader.rows(5),
        ["│ said", "", "  first", "", "  second"].map(String::from)
    );
}

#[test]
fn a_table_that_is_too_wide_gives_narrow_columns_their_space_first() {
    let words = "several words that need more than one half of the pane";
    let reader = Reader::new(&format!(
        "| File | Why |\n| --- | --- |\n| a.rs | {words} |\n"
    ));
    let row = &reader.rows(4)[3];
    assert!(row.starts_with("│ a.rs │ several words"), "{row}");
    assert!(row.ends_with("… │"), "{row}");
}

#[test]
fn a_table_with_no_room_for_a_cell_of_each_column_lists_them() {
    let mut reader = Reader::new("| File | Why | Who |\n| --- | --- | --- |\n| a.rs | b | c |\n");
    reader.resize(28);
    assert_eq!(
        reader.rows(4),
        ["File: a.rs", "Why: b", "Who: c", ""].map(String::from)
    );
}

#[test]
fn a_word_wider_than_the_pane_goes_on_in_the_next_row_and_code_scrolls() {
    let word = "0123456789".repeat(6);
    let mut reader = Reader::new(&format!("{word}\n\n```\n{word}\n```\n"));
    let code = format!("  {}", &word[..46]);
    assert_eq!(reader.rows(4), [&word[..48], &word[48..], "", &code]);

    reader.cursor_after("G59l");

    let code = &reader.rows(4)[3];
    assert!(code.ends_with(&word[50..]), "{code}");
}

#[test]
fn a_nested_list_starts_on_its_own_row_and_is_indented_evenly() {
    let reader = Reader::new("- one\n  - two\n    - three\n- four\n");
    assert_eq!(
        reader.rows(4),
        ["• one", "  • two", "    • three", "• four"].map(String::from)
    );
}

#[test]
fn punctuation_stays_with_its_word_where_the_style_changes_between_them() {
    // The first row has room for the code, and not for the comma after it.
    let words = "four five ".repeat(4);
    let reader = Reader::new(&format!("{words}`eight678`, and **bold**.\n"));
    assert_eq!(reader.rows(2), [words.trim_end(), "eight678, and bold."]);
}

#[test]
fn the_text_of_an_image_is_muted() {
    let reader = Reader::new("![a diagram](diagram.png)\n");
    assert_eq!(reader.rows(1), ["a diagram"]);
    let cell = &reader.terminal.backend().buffer()[VIEW];
    assert_eq!(Some(cell.fg), reader.app.theme.style(Role::Muted).fg);
}

#[test]
fn inline_code_has_its_backticks_where_there_is_no_color() {
    let mut reader = Reader::new("run `cargo test` now\n");
    assert_eq!(reader.rows(1), ["run cargo test now"]);
    reader.app.theme = Theme::from_palette(Palette::NoColor);
    reader.draw();
    assert_eq!(reader.rows(1), ["run `cargo test` now"]);
}

#[test]
fn a_document_ends_at_its_last_line() {
    let mut reader = Reader::new("one\n\ntwo\n");
    assert_eq!(reader.cursor_after("G"), (0, 2));
}

#[test]
fn an_empty_guide_has_no_cursor() {
    let mut reader = Reader::new("");
    assert_eq!(reader.rows(1), [""]);
    assert!(!reader.terminal.backend().cursor_visible());

    std::fs::write(reader.app.guide.path(), "one\n").unwrap();
    reader.app.update_difit_log();
    reader.draw();
    assert!(reader.terminal.backend().cursor_visible());
}
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
}
```

with:

```rust
}

#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
```

- [ ] **Step 2: Run the tests**

Run:

```sh
cargo test --lib tui::app::scroll::tests
```

Expected: FAIL, all 18 at an assertion. For example, three clicks copy one drawn
row, the copied table still has its borders and the cells the view cut, and a
nested list is on one row.

- [ ] **Step 3: Turn on the toolkit's Markdown**

In `apps/difit-wrapper/Cargo.toml`, replace:

```toml
# The terminal, the panes and their programs, the agents, the mouse, colors by
# role, text measured in cells, and work on threads of its own.
```

with:

```toml
# The terminal, the panes and their programs, the agents, Markdown documents, the
# mouse, colors by role, text measured in cells, and work on threads of its own.
```

In `apps/difit-wrapper/Cargo.toml`, replace:

```toml
  "agent",
  "mouse",
```

with:

```toml
  "agent",
  "markdown",
  "mouse",
```

In `apps/difit-wrapper/Cargo.toml`, delete:

```toml
# CommonMark/GFM parser for rendering the diff guide markdown into the "Diff
# guide" view. The canonical Rust markdown parser (used by rustdoc + mdBook);
# we drive its event stream and render to ratatui ourselves (see
# src/tui/markdown/) so tables/headings/lists render as widgets, not plaintext.
pulldown-cmark = { version = "0.13", default-features = false }
```

- [ ] **Step 4: Pin the toolkit to the revision checked above**

Run:

```sh
test "${TOOLKIT_REV:?}" = "$(git -C "$TOOLKIT" rev-parse HEAD)" || exit 1
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo update -p avandar-tui-kit
grep -F "#$TOOLKIT_REV" Cargo.lock
git diff Cargo.toml Cargo.lock
```

Expected: a new commit in the toolkit's line of `Cargo.toml`. In the lockfile
`avandar-tui-document` is new with `open`, `is-docker` and `is-wsl`, which open
things for it. Every toolkit crate has that commit, and `pulldown-cmark` moves
from dif's dependencies to the new crate's. No other package changes its
version.

- [ ] **Step 5: Let the guide hold a document**

Replace all of `apps/difit-wrapper/src/tui/guide.rs` with:

```rust
//! The files behind the diff guide and the test plan: where each one is, and
//! the document that shows it.
//!
//! The `review-prep` skill writes the Markdown to disk, and `dif` only reads
//! it. [`Guide::refresh`] reads the file again and reports whether it changed,
//! so edits the skill makes (or a `Ctrl+G` regeneration) show up without
//! restarting the shell. The toolkit's [`DocumentState`] renders the Markdown
//! and holds the cursor and the scroll position, which a new version of the
//! file keeps.

use std::fs;
use std::path::{Path, PathBuf};

use avandar_tui_kit::document::{Document, DocumentSettings, DocumentState, MarkdownSettings};

/// A Markdown file and what the view of it shows.
pub struct Guide {
    path: PathBuf,
    /// `None` while there is no file.
    view: Option<DocumentState>,
}

impl Guide {
    /// Load the guide at `path` (absent file → nothing to view yet).
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        let mut guide = Self { path, view: None };
        guide.refresh();
        guide
    }

    /// Re-read the guide from disk; returns `true` when the contents changed
    /// (including the file appearing or disappearing). Cheap to call each tick.
    pub fn refresh(&mut self) -> bool {
        let text = fs::read_to_string(&self.path).ok();
        let shown = self.view.as_ref().and_then(|view| view.document().source());
        if text.as_deref() == shown {
            return false;
        }
        let document = text.map(|text| Document::from_markdown(text, MarkdownSettings::default()));
        match (&mut self.view, document) {
            (Some(view), Some(document)) => view.replace_document(document),
            (view, document) => {
                *view = document
                    .map(|document| DocumentState::new(document, DocumentSettings::default()));
            }
        }
        true
    }

    /// Path to the markdown file this guide watches.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The document with its cursor, if the file exists. The draw layer uses
    /// this to decide between the rendered guide and the "no guide yet" hint.
    #[must_use]
    pub const fn view(&self) -> Option<&DocumentState> {
        self.view.as_ref()
    }

    /// The document, to move in it, to draw it, and to select in it.
    #[must_use]
    pub const fn view_mut(&mut self) -> Option<&mut DocumentState> {
        self.view.as_mut()
    }
}

#[cfg(test)]
mod tests {
    use avandar_tui_kit::document::DocumentMotion;
    use avandar_tui_kit::widgets::style::theme::{Palette, Theme};
    use ratatui::layout::Size;

    use super::*;

    fn text(guide: &Guide) -> Option<&str> {
        guide.view().and_then(|view| view.document().source())
    }

    #[test]
    fn refresh_detects_content_changes_and_removal() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("guide.md");
        fs::write(&path, "# v1").expect("write");

        let mut guide = Guide::new(path.clone());
        assert_eq!(text(&guide), Some("# v1"));
        assert!(!guide.refresh(), "no change yet");

        fs::write(&path, "# v2").expect("write");
        assert!(guide.refresh(), "content changed");
        assert_eq!(text(&guide), Some("# v2"));

        fs::remove_file(&path).expect("remove");
        assert!(guide.refresh(), "file removal is a change");
        assert_eq!(text(&guide), None);
    }

    #[test]
    fn a_new_version_of_the_file_keeps_the_readers_place() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("guide.md");
        fs::write(&path, "one\n\ntwo\n\nthree\n").expect("write");
        let mut guide = Guide::new(path.clone());
        let view = guide.view_mut().expect("the file exists");
        view.lay_out(Size::new(20, 3), &Theme::from_palette(Palette::Dark));
        let _ = view.apply(DocumentMotion::Down(4));

        fs::write(&path, "one\n\nchanged\n\nthree\n").expect("write");
        assert!(guide.refresh());

        let cell = guide.view().and_then(DocumentState::cursor_cell);
        assert_eq!(cell.expect("a cursor").row, 4);
    }
}
```

- [ ] **Step 6: Draw it, move in it and select in it**

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
//! console; markdown-backed views render the test plan or diff guide through
//! [`super::markdown`]. The agent pane is a terminal pane of its own.
```

with:

```rust
//! console; the other two show the test plan and the diff guide as documents.
//! The agent pane is a terminal pane of its own.
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use super::app::{App, Panel};
```

with:

```rust
use super::app::{App, Panel};
use super::guide::Guide;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        .map(|cursor| u16::try_from(cursor.column).unwrap_or(u16::MAX));
```

with:

```rust
        .map(|cursor| cursor.column);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
/// Draw a markdown-backed main view.
```

with:

```rust
/// Draw a markdown-backed main view, or what to do while there is no file.
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    doc: &mut super::guide::Guide,
    theme: &Theme,
    selection_column: Option<u16>,
```

with:

```rust
    guide: &mut Guide,
    theme: &Theme,
    selection_column: Option<u32>,
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    if area.height == 0 || area.width == 0 {
        return;
    }
    let Some(md) = doc.text() else {
        doc.set_lines(Vec::new());
```

with:

```rust
    let Some(view) = guide.view_mut() else {
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    // Render the markdown to styled (colored) lines and draw them. The guide
    // tracks a cursor over the same lines; we hand it the plain text so it can
    // clamp the cursor / move by word, derive the scroll that keeps the cursor
    // visible, then paint a real terminal block cursor at it.
    let text = super::markdown::render(md, area.width, theme);
    let lines: Vec<String> = text
        .lines
        .iter()
        .map(|l| {
            l.spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<String>()
        })
        .collect();
    doc.set_lines(lines);
    doc.set_viewport_with_selection((area.height, area.width), selection_column);
    let (vscroll, hscroll) = doc.scroll();
    f.render_widget(Paragraph::new(text).scroll((vscroll, hscroll)), area);
    if selection_column.is_none()
        && let Some(pos) = doc.cursor_screen_pos((area.x, area.y))
    {
        f.set_cursor_position(pos);
```

with:

```rust
    // While text is selected with the keyboard, the view and the terminal's
    // cursor follow the end of the selection.
    view.follow_column(selection_column);
    f.render_widget(view.to_widget_mut(theme), area);
    if selection_column.is_none()
        && let Some(position) = view.cursor_screen_position(area)
    {
        f.set_cursor_position(position);
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust

use avandar_tui_kit::pty::Pane;
```

with:

```rust

use avandar_tui_kit::document::DocumentMotion;
use avandar_tui_kit::pty::Pane;
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    const fn active_markdown(&mut self) -> &mut Guide {
        match self.active_diff_view {
            MainDiffView::TestPlan => &mut self.test_plan,
            _ => &mut self.guide,
```

with:

```rust
    const fn active_markdown(&self) -> &Guide {
        match self.active_diff_view {
            MainDiffView::TestPlan => &self.test_plan,
            _ => &self.guide,
        }
    }

    /// Move the cursor of the active markdown view, if its file exists. The
    /// next draw scrolls to it.
    fn move_in_markdown(&mut self, motion: DocumentMotion) {
        let guide = match self.active_diff_view {
            MainDiffView::TestPlan => &mut self.test_plan,
            _ => &mut self.guide,
        };
        if let Some(view) = guide.view_mut() {
            let _ = view.apply(motion);
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
            self.active_markdown()
                .cursor_up(u16::try_from(num_rows).unwrap_or(u16::MAX));
```

with:

```rust
            let count = u16::try_from(num_rows).unwrap_or(u16::MAX);
            self.move_in_markdown(DocumentMotion::Up(count));
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
            self.active_markdown()
                .cursor_down(u16::try_from(num_rows).unwrap_or(u16::MAX));
```

with:

```rust
            let count = u16::try_from(num_rows).unwrap_or(u16::MAX);
            self.move_in_markdown(DocumentMotion::Down(count));
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
            if up {
                self.active_markdown().half_page_up();
            } else {
                self.active_markdown().half_page_down();
            }
```

with:

```rust
            self.move_in_markdown(if up {
                DocumentMotion::HalfPageUp
            } else {
                DocumentMotion::HalfPageDown
            });
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        match motion {
            VimMotion::Down(n) => self.active_markdown().cursor_down(n),
            VimMotion::Up(n) => self.active_markdown().cursor_up(n),
            VimMotion::Left(n) => self.active_markdown().cursor_left(n),
            VimMotion::Right(n) => self.active_markdown().cursor_right(n),
            VimMotion::WordForward(n) => self.active_markdown().word_forward(n),
            VimMotion::WordBack(n) => self.active_markdown().word_back(n),
            VimMotion::HalfPageDown => self.active_markdown().half_page_down(),
            VimMotion::HalfPageUp => self.active_markdown().half_page_up(),
            VimMotion::Top => self.active_markdown().to_top(),
            VimMotion::Bottom => self.active_markdown().to_bottom(),
            VimMotion::Open => self.open_under_cursor(),
        }
```

with:

```rust
        self.move_in_markdown(match motion {
            VimMotion::Down(n) => DocumentMotion::Down(n),
            VimMotion::Up(n) => DocumentMotion::Up(n),
            VimMotion::Left(n) => DocumentMotion::Left(n),
            VimMotion::Right(n) => DocumentMotion::Right(n),
            VimMotion::WordForward(n) => DocumentMotion::WordForward(n),
            VimMotion::WordBack(n) => DocumentMotion::WordBack(n),
            VimMotion::HalfPageDown => DocumentMotion::HalfPageDown,
            VimMotion::HalfPageUp => DocumentMotion::HalfPageUp,
            VimMotion::Top => DocumentMotion::Start,
            VimMotion::Bottom => DocumentMotion::End,
            VimMotion::Open => return self.open_under_cursor(),
        });
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        let target = match self.active_diff_view {
            MainDiffView::TestPlan => self.test_plan.target_under_cursor(),
            _ => self.guide.target_under_cursor(),
        };
        if let Some(target) = target {
```

with:

```rust
        let view = self.active_markdown().view();
        let token = view.and_then(|view| view.token_under_cursor());
        if let Some(target) = token.and_then(open_target::classify) {
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust

use avandar_tui_kit::mouse::{
```

with:

```rust

use avandar_tui_kit::document::DocumentState;
use avandar_tui_kit::mouse::{
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
use crate::tui::{main_diff_view::MainDiffView, mouse::Target};
```

with:

```rust
use crate::tui::{guide::Guide, main_diff_view::MainDiffView, mouse::Target};
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
use surfaces::{MarkdownSurface, PaneSurfaces};
```

with:

```rust
use surfaces::PaneSurfaces;
```

In `apps/difit-wrapper/src/tui/app/select.rs`, delete:

```rust
        let main_area = self.hit_areas.area_of(&Target::Main(self.active_diff_view));
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
                .filter(|guide| !guide.lines().is_empty())
                .zip(main_area)
                .map(|(guide, area)| MarkdownSurface { guide, area }),
```

with:

```rust
                .and_then(Guide::view_mut)
                .map(DocumentState::to_surface_mut),
```

In `apps/difit-wrapper/src/tui/app/select/surfaces.rs`, replace:

```rust
//! Borrowed surfaces over dif's terminal and cursor-driven markdown panes.

use std::ops::RangeInclusive;

use avandar_tui_kit::mouse::{
    ContentPoint, ContentRange, LineSurface, ScrollPosition, SelectableSurface, SurfaceSet,
    WordCharacters,
};
use avandar_tui_kit::pty::PaneSurface;
use ratatui::layout::Rect;

use crate::tui::{guide::Guide, main_diff_view::MainDiffView, mouse::Target};
```

with:

```rust
//! Borrowed surfaces over dif's terminal and markdown panes.

use avandar_tui_kit::document::DocumentSurface;
use avandar_tui_kit::mouse::{SelectableSurface, SurfaceSet};
use avandar_tui_kit::pty::PaneSurface;

use crate::tui::{main_diff_view::MainDiffView, mouse::Target};
```

In `apps/difit-wrapper/src/tui/app/select/surfaces.rs`, replace:

```rust
    pub(super) markdown: Option<MarkdownSurface<'a>>,
```

with:

```rust
    pub(super) markdown: Option<DocumentSurface<'a>>,
```

In `apps/difit-wrapper/src/tui/app/select/surfaces.rs`, delete:

```rust

pub(super) struct MarkdownSurface<'a> {
    pub(super) guide: &'a mut Guide,
    pub(super) area: Rect,
}

impl MarkdownSurface<'_> {
    fn with_lines<R>(&self, f: impl FnOnce(&mut LineSurface<'_, String>) -> R) -> R {
        let mut scroll = ScrollPosition::default();
        f(&mut LineSurface::new(
            self.guide.lines(),
            &mut scroll,
            self.area.height,
        ))
    }
}

impl SelectableSurface for MarkdownSurface<'_> {
    fn origin(&self) -> ContentPoint {
        let (line, column) = self.guide.scroll();
        ContentPoint {
            line: i64::from(line),
            column: u32::from(column),
        }
    }

    fn line_bounds(&self) -> RangeInclusive<i64> {
        self.with_lines(|lines| lines.line_bounds())
    }

    fn character_at(&mut self, point: ContentPoint) -> ContentRange {
        self.with_lines(|lines| lines.character_at(point))
    }

    fn word_at(
        &mut self,
        point: ContentPoint,
        word_characters: &WordCharacters,
    ) -> Option<ContentRange> {
        self.with_lines(|lines| lines.word_at(point, word_characters))
    }

    fn line_at(&mut self, line: i64) -> ContentRange {
        self.with_lines(|lines| lines.line_at(line))
    }

    fn text(&mut self, range: ContentRange) -> String {
        self.with_lines(|lines| lines.text(range))
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        self.guide.scroll_selection_by(rows)
    }
}
```

- [ ] **Step 7: Delete dif's own Markdown renderer**

Delete `apps/difit-wrapper/src/tui/markdown/mod.rs`.

Delete `apps/difit-wrapper/src/tui/markdown/inline.rs`.

Delete `apps/difit-wrapper/src/tui/markdown/table.rs`.

Delete `apps/difit-wrapper/src/tui/markdown/theme_tests.rs`.

In `apps/difit-wrapper/src/tui/mod.rs`, delete:

```rust
pub mod markdown;
```

- [ ] **Step 8: Read the cursor and the scroll position from the view in the selection tests**

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust

fn mouse(kind: MouseEventKind, column: u16, row: u16) -> Event {
```

with:

```rust

/// The first row in view, and the row of the cursor.
fn rows_of(guide: &Guide) -> (usize, usize) {
    let view = guide.view().unwrap();
    let cursor = view.cursor_cell().unwrap();
    (view.scroll_offset().row, cursor.row)
}

fn mouse(kind: MouseEventKind, column: u16, row: u16) -> Event {
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    app.route_mouse(&wheel, now, &mut copy);
    assert_eq!(app.guide.cursor_screen_pos((0, 0)), Some((0, 3)));
```

with:

```rust
    app.route_mouse(&wheel, now, &mut copy);
    assert_eq!(rows_of(&app.guide), (0, 3));
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    assert_eq!(app.test_plan.cursor_screen_pos((0, 0)), Some((0, 3)));
    assert_eq!(app.guide.cursor_screen_pos((0, 0)), Some((0, 3)));
```

with:

```rust
    assert_eq!(rows_of(&app.test_plan), (0, 3));
    assert_eq!(rows_of(&app.guide), (0, 3));
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    app.route_mouse(&wheel, now, &mut copy);
    assert_eq!(app.test_plan.cursor_screen_pos((0, 0)), Some((0, 3)));
}
```

with:

```rust
    app.route_mouse(&wheel, now, &mut copy);
    assert_eq!(rows_of(&app.test_plan), (0, 3));
}
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    let before = app.guide.scroll().0;
```

with:

```rust
    let before = rows_of(&app.guide).0;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    assert!(app.guide.scroll().0 > before);
```

with:

```rust
    assert!(rows_of(&app.guide).0 > before);
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, delete:

```rust
    app.cycle_main_view_prev();
    terminal.draw(|f| draw(f, &mut app)).unwrap();
    assert!(app.selection_highlight().is_none());
}

#[test]
fn a_scrolled_markdown_view_copies_from_its_cursor_derived_origin() {
    let (_dir, mut app) = fixture();
    let mut terminal = frame(&mut app);
    app.guide
        .set_lines((0..20).map(|i| format!("row-{i}.rs:12")).collect());
    app.guide.cursor_down(12);
    app.guide.set_viewport(7, 48);
    let first_row = app.guide.scroll().0;
    assert!(first_row > 0);
    let now = Instant::now();
    let mut copied = String::new();
    let mut copy = |text: &str| {
        copied = text.to_owned();
        Ok(CopyDelivery::Confirmed)
    };
    app.route_mouse(
        &mouse(MouseEventKind::Down(MouseButton::Left), 1, 3),
        now,
        &mut copy,
    );
    app.route_mouse(
        &mouse(MouseEventKind::Drag(MouseButton::Left), 18, 3),
        now,
        &mut copy,
    );
    app.route_mouse(
        &mouse(MouseEventKind::Up(MouseButton::Left), 18, 3),
        now,
        &mut copy,
    );
    assert_eq!(copied, format!("row-{first_row}.rs:12"));
    assert_eq!(app.guide.scroll().0, first_row);
```

- [ ] **Step 9: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS.

- [ ] **Step 10: Check a document on a terminal**

It draws a table with emoji and Chinese characters in it, then writes over it,
and reads the cells back from a terminal emulator. That is where a width the
view gets wrong shows as a border out of place.

In `apps/difit-wrapper/src/tui/terminal_tests.rs`, replace:

```rust
use anyhow::{Result, bail};
```

with:

```rust
use anyhow::{Result, bail};
use avandar_tui_kit::widgets::style::theme::{Palette, Theme};
```

In `apps/difit-wrapper/src/tui/terminal_tests.rs`, replace:

```rust
use super::terminal::{DrawingTerminal, repaint_after_background_panic, with_terminal};
```

with:

```rust
use super::guide::Guide;
use super::terminal::{DrawingTerminal, repaint_after_background_panic, with_terminal};
use crate::shell_pane::{spawn_shell_pane, tests::wait_for_text};
```

In `apps/difit-wrapper/src/tui/terminal_tests.rs`, replace:

```rust
                "background" => panic_on_another_thread(terminal),
```

with:

```rust
                "background" => panic_on_another_thread(terminal),
                "document" => show_a_document(terminal),
```

In `apps/difit-wrapper/src/tui/terminal_tests.rs`, replace:

```rust
    terminal.draw(|frame| frame.render_widget("dif-frame", frame.area()))?;
    Ok(())
```

with:

```rust
    terminal.draw(|frame| frame.render_widget("dif-frame", frame.area()))?;
    Ok(())
}

/// A quote, a joined family and a wide character beside a table's borders.
const DOCUMENT: &str = "> said\n\n| Who | What |\n| --- | --- |\n\
    | \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} | \u{65E5}\u{672C} |\n";

/// Draw [`DOCUMENT`] and leave it on the screen until a key arrives.
fn show_a_document(terminal: &mut DrawingTerminal) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("guide.md");
    std::fs::write(&path, DOCUMENT)?;
    let mut guide = Guide::new(path);
    let view = guide.view_mut().expect("the file exists");
    let theme = Theme::from_palette(Palette::Dark);
    terminal.draw(|frame| frame.render_widget(view.to_widget_mut(&theme), frame.area()))?;
    crossterm::event::read()?;
    Ok(())
```

In `apps/difit-wrapper/src/tui/terminal_tests.rs`, replace:

```rust
    assert!(repainted.contains("dif-frame"), "{output:?}");
}
```

with:

```rust
    assert!(repainted.contains("dif-frame"), "{output:?}");
}

#[test]
fn a_document_keeps_its_borders_straight_on_a_terminal() {
    let program = std::env::current_exe().unwrap();
    let command = format!(
        "{SCENARIO}=document exec '{}' --exact tui::terminal_tests::terminal_child --nocapture",
        program.display()
    );
    let mut pane = spawn_shell_pane(&command, &std::env::temp_dir()).unwrap();
    let expected = [
        "│ said",
        "",
        "┌─────┬──────┐",
        "│ Who │ What │",
        "├─────┼──────┤",
        "│ \u{1F468}  │ \u{65E5}\u{672C} │",
        "└─────┴──────┘",
    ];
    wait_for_text(&pane, expected[6]);
    let shown = pane.live_text();
    let rows: Vec<&str> = shown.lines().map(str::trim_end).take(7).collect();
    assert_eq!(rows, expected);
    pane.shutdown().unwrap();
}
```

Run:

```sh
cargo test --lib tui::terminal_tests
```

Expected: PASS, 4 tests. The new one passes at once: it checks the view, and
there is nothing to implement for it.

- [ ] **Step 11: Commit**

```sh
git add Cargo.toml Cargo.lock src
git commit -m "feat(difit-wrapper): show the guide and the test plan with the toolkit's documents"
```

### Task 2: The openers

**Files:** `src/tui/app/document_tests.rs`, `src/tui/app/select_tests.rs`,
`src/tui/open_target.rs`, `src/tui/app/mod.rs`, `src/tui/app/scroll.rs`,
`src/tui/startup/mod.rs`

- [ ] **Step 1: Write the test of `o`**

An opener that only takes note of its target shows what dif would open: the line
of a reference with a column, and the whole of a wrapped path or address from
each of its rows, also after the screen got another width.

In `apps/difit-wrapper/src/tui/app/document_tests.rs`, replace:

```rust
use std::time::Instant;

```

with:

```rust
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use avandar_tui_kit::document::{DocumentError, Opener, PathTarget, Target};
```

In `apps/difit-wrapper/src/tui/app/document_tests.rs`, replace:

```rust

#[path = "markdown_tests.rs"]
```

with:

```rust

/// Says what it was asked to open, and opens nothing.
struct RecordingOpener(mpsc::Sender<Target>);

impl Opener for RecordingOpener {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        self.0.send(target.clone()).unwrap();
        Ok(())
    }
}

/// A reader whose `o` only takes note of its target.
fn with_recording_opener(markdown: &str) -> (Reader, mpsc::Receiver<Target>) {
    let mut reader = Reader::new(markdown);
    let (sender, opened) = mpsc::channel();
    reader.app.opener = Arc::new(RecordingOpener(sender));
    (reader, opened)
}

#[test]
fn o_opens_a_wrapped_path_or_address_whole_from_each_of_its_rows() {
    let folders = "a-folder-with-a-long-name/".repeat(6);
    let path = PathBuf::from(format!("/{folders}file.rs"));
    let url = format!("https://example.com/{folders}?page=2");
    for (reference, target) in [
        (
            format!("/{folders}file.rs:12"),
            Target::Path(PathTarget {
                path,
                line: Some(12),
            }),
        ),
        (url.clone(), Target::Url(url)),
    ] {
        let (mut reader, opened) = with_recording_opener(&format!("{reference}\n\nend\n"));
        for width in [100, 60, 140] {
            reader.resize(width);
            let num_rows = reader.rows(12).iter().position(String::is_empty).unwrap();
            assert!(num_rows > 2, "{:#?}", reader.rows(12));
            reader.cursor_after("gg");
            for _ in 0..num_rows {
                reader.cursor_after("oj");
                let target_of_row = opened.recv_timeout(Duration::from_secs(10)).unwrap();
                assert_eq!(target_of_row, target, "at {width} columns");
            }
        }
    }
}

#[test]
fn o_opens_a_reference_with_a_column_at_its_line() {
    let (mut reader, opened) = with_recording_opener("in `src/file.rs:12:5`, twice\n");

    reader.cursor_after("owo");

    let target = opened.recv_timeout(Duration::from_secs(10)).unwrap();
    let path = reader.app.repo_root.join("src/file.rs");
    let line = Some(12);
    assert_eq!(target, Target::Path(PathTarget { path, line }));
}

#[path = "markdown_tests.rs"]
```

- [ ] **Step 2: Run the test**

Run:

```sh
cargo test --lib o_opens
```

Expected: FAIL to compile, with ``no field `opener` on type `app::App` ``.

- [ ] **Step 3: Say how dif opens a target**

Replace all of `apps/difit-wrapper/src/tui/open_target.rs` with:

```rust
//! Opening the path or URL under the cursor of a markdown view, and the review
//! in the browser.
//!
//! The toolkit reads the token under the cursor and says what it names. How
//! `dif` opens it follows the sibling `iterm-nvim` Semantic-History handler:
//!
//! - a **URL** → the system default handler,
//! - a **plain-text file** → `nvim` in a *new* surface (a new tmux window when
//!   we're inside tmux, else a new iTerm2 tab), so we never clobber the running
//!   `dif` TUI in the current pane,
//! - **anything else** (a directory, a binary, a non-text file) → the system
//!   default handler.
//!
//! "Text" is detected by content, not by an extension list, and a missing file
//! counts as text, so it can be created.

use std::sync::Arc;
use std::thread;

use avandar_tui_kit::agent::quote_for_user_shell;
use avandar_tui_kit::document::{
    CommandLine, DocumentError, EditorCommand, Opener, PathTarget, SystemOpener, Target,
    is_text_file,
};

/// An opener that a thread of its own can use.
pub type SharedOpener = Arc<dyn Opener + Send + Sync>;

/// How `dif` opens a target: text in `nvim`, everything else with the system.
#[derive(Debug, Clone, Copy)]
pub struct ReviewOpener {
    is_inside_tmux: bool,
}

impl ReviewOpener {
    /// The opener for the terminal this process runs in.
    #[must_use]
    pub fn from_environment() -> Self {
        Self {
            is_inside_tmux: std::env::var_os("TMUX").is_some(),
        }
    }
}

impl Opener for ReviewOpener {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        match target {
            Target::Path(file) if is_text_file(&file.path) => {
                editor_command_line(file, self.is_inside_tmux).run()
            }
            _ => SystemOpener.open(target),
        }
    }
}

/// Open `target` on a thread of its own, because a launcher takes its time and
/// the event loop has to keep drawing. Best-effort: when the launcher fails,
/// nothing opens.
pub fn open_in_background(opener: &SharedOpener, target: Target) {
    let opener = Arc::clone(opener);
    let _ = thread::Builder::new()
        .name("dif-opener".to_owned())
        .spawn(move || {
            let _ = opener.open(&target);
        });
}

/// Open a URL in the system default browser. Used to launch the web shell.
pub fn open_url(url: &str) {
    let opener: SharedOpener = Arc::new(SystemOpener);
    open_in_background(&opener, Target::Url(url.to_owned()));
}

/// `nvim` on `file`, in a new tmux window or a new iTerm2 tab. Without a line
/// it starts at the first one, whatever `nvim` remembers of the file.
fn editor_command_line(file: &PathTarget, is_inside_tmux: bool) -> CommandLine {
    let line = file.line.unwrap_or(1);
    if is_inside_tmux {
        let nvim = EditorCommand::new("nvim");
        return CommandLine::from_tmux_window(&nvim, &file.path, Some(line));
    }
    let path = quote_for_user_shell(&file.path.display().to_string());
    let script = iterm_new_tab_script(&format!("nvim '+{line}' {path}"));
    CommandLine::new("osascript", ["-e", &script])
}

/// AppleScript that opens a new iTerm2 tab running `cmd` (via `exec`, so `:q`
/// closes the tab). Mirrors `iterm-nvim`'s busy-pane branch.
fn iterm_new_tab_script(cmd: &str) -> String {
    let escaped = cmd.replace('"', "\\\"");
    format!(
        "tell application \"iTerm2\"\n\
         \ttell current window\n\
         \t\tset newTab to (create tab with default profile)\n\
         \tend tell\n\
         \ttell current session of newTab\n\
         \t\twrite text \"exec {escaped}\"\n\
         \tend tell\n\
         \tactivate\n\
         end tell"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(line: Option<u32>) -> PathTarget {
        PathTarget {
            path: "/work/a b.rs".into(),
            line,
        }
    }

    #[test]
    fn inside_tmux_nvim_gets_a_window_of_its_own_at_the_line() {
        let expected = |line| {
            let arguments = ["new-window", "--", "nvim", line, "/work/a b.rs"];
            CommandLine::new("tmux", arguments)
        };
        assert_eq!(editor_command_line(&file(Some(12)), true), expected("+12"));
        assert_eq!(editor_command_line(&file(None), true), expected("+1"));
    }

    #[test]
    fn outside_tmux_nvim_gets_an_iterm_tab_at_the_line() {
        let script = |line| {
            let command_line = editor_command_line(&file(line), false);
            assert_eq!(command_line.program, "osascript");
            command_line.arguments[1].clone().into_string().unwrap()
        };
        assert!(script(Some(12)).contains("\"exec nvim '+12' '/work/a b.rs'\""));
        assert!(script(None).contains("\"exec nvim '+1' '/work/a b.rs'\""));
    }

    #[test]
    fn iterm_script_escapes_quotes_and_uses_exec() {
        let s = iterm_new_tab_script("nvim '+1' \"a b\"");
        assert!(s.contains("exec nvim '+1' \\\"a b\\\""));
        assert!(s.contains("create tab with default profile"));
    }
}
```

- [ ] **Step 4: Give the app an opener, and tests one that opens nothing**

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use super::open_target;
```

with:

```rust
use super::open_target::{self, SharedOpener};
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub open_url: Option<String>,
```

with:

```rust
    pub open_url: Option<String>,
    /// How `o` in a markdown view opens the path or URL under the cursor.
    pub opener: SharedOpener,
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
use avandar_tui_kit::document::DocumentMotion;
```

with:

```rust
use avandar_tui_kit::document::{DocumentMotion, PathStyle};
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        let token = view.and_then(|view| view.token_under_cursor());
        if let Some(target) = token.and_then(open_target::classify) {
            open_target::open(&target, &self.repo_root);
```

with:

```rust
        let target = view.and_then(|view| view.target_under_cursor(PathStyle::native()));
        if let Some(target) = target {
            let target = target.resolved_against(&self.repo_root);
            open_target::open_in_background(&self.opener, target);
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use super::mouse;
```

with:

```rust
use super::mouse;
use super::open_target::ReviewOpener;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        open_url: Some(surface.open_url),
```

with:

```rust
        open_url: Some(surface.open_url),
        opener: Arc::new(ReviewOpener::from_environment()),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use avandar_tui_kit::agent::{PromptQueue, ReplyWatcher};
```

with:

```rust
use avandar_tui_kit::agent::{PromptQueue, ReplyWatcher};
use avandar_tui_kit::document::{CommandLine, CommandOpener};
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        open_url: None,
```

with:

```rust
        open_url: None,
        // No test opens a window: this opener runs a command that fails.
        opener: Arc::new(CommandOpener::new(|_| CommandLine::new("false", [""; 0]))),
```

- [ ] **Step 5: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS.

- [ ] **Step 6: Commit**

```sh
git add src
git commit -m "feat(difit-wrapper): open references with the toolkit's openers"
```

### Task 3: Finish

**Files:** `docs/architecture.md`, `docs/features.md`, `docs/keybindings.md`,
`docs/testing.md`

- [ ] **Step 1: Update the app's docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    ├── guide.rs       markdown view state: styled markdown (re-read on change) + a cursor overlay (cursor is source of truth; scroll derived to keep it visible)
    ├── vim.rs         pure vim-motion parser (count/gg prefixes) → VimMotion
    ├── open_target.rs  pure path/URL token parsing + classify; opener (nvim new tab/tmux, else `open`)
    ├── markdown/      diff-guide markdown → ratatui Text (mod.rs walk, inline.rs, table.rs)
```

with:

```markdown
    ├── guide.rs       a markdown file, re-read on change, and the document that shows it
    ├── vim.rs         pure vim-motion parser (count/gg prefixes) → VimMotion
    ├── open_target.rs  how a path or URL opens: text in nvim (new tmux window or iTerm2 tab), the rest with the system
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
view** (`guide.rs` markdown rendered by `markdown/`). `dif` starts focused on
```

with:

```markdown
view** (the markdown of a `Guide`, drawn by the toolkit). `dif` starts focused on
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
cursor**, drawn over the fully **styled** markdown render. `dif` keeps
the headings, bold, code, and tables. The cursor `(row, col)` in `Guide` is the single source
of truth: motions move it, and the scroll is *derived* each frame to keep it on
screen (`Guide::ensure_visible`, minimal movement). The draw layer renders the
styled `Text`, hands `Guide` the plain text of each line (to clamp the cursor /
move by word / resolve the token under it), then paints a real terminal block
cursor at the cursor cell (`f.set_cursor_position`, the same mechanism the PTY
panes use).
```

with:

```markdown
cursor**, drawn over the fully **styled** markdown. Each is a `Guide`: the file's
path, and the toolkit's `DocumentState` once the file exists. The state renders
the markdown for the pane's width, holds the cursor as a place in the text, and
scrolls as little as it can to show it. A new version of the file replaces the
document and keeps the reader's place.

The cursor stands on text only, so it passes over the borders of a table, and
moving up or down keeps the column the reader chose. A copy is made from the
document's own text and not from the drawn cells: a wrapped paragraph is one
line, a table is its cells with tabs between them, and code comes without the
indent the view adds. A drag across all displayed rows of a stacked
table with records copies the records. A range crossing the header
from earlier text includes it once. A triple click copies one record
even when it wraps, keeping the tab for an empty first field.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
maps each `VimMotion` onto a `Guide` cursor move. `o` reads the token under the
cursor (`Guide::target_under_cursor` → `open_target` pure parse + classify) and
opens the result; only the final `open_target::open` (and the browser-open for
`Ctrl+O`) shells out. The motion grammar, word-stepping, scroll-derivation, and
target parsing are all pure and unit-tested.

We render the cursor ourselves (rather than using a text-editor widget like
`tui-textarea`) specifically because such widgets render plain, unstyled text -
keeping the styled markdown render matters more than offloading the small
cursor/scroll overlay.
```

with:

```markdown
maps each `VimMotion` onto a `DocumentMotion`. `o` asks the document what the
token under the cursor names, joins a relative path to the repository, and gives
it to `App.opener`. That is `open_target::ReviewOpener`, which runs one command
on a thread of its own, so a slow launcher never holds up a frame. `Ctrl+O` opens
the browser the same way.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  notice stale-diff state without spawning git itself.
```

with:

```markdown
  notice stale-diff state without spawning git itself.
- **Opener threads** - one for each file or URL dif opens. It waits for the
  launcher (`tmux`, `osascript`, or the system's own) and ends.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  turns mouse events into gestures and selections. `widgets` has the theme and
  measures text in terminal cells. `tasks` runs the watchers and hands requests
```

with:

```markdown
  turns mouse events into gestures and selections. `markdown` shows and copies
  the test plan and the diff guide, and opens what they name. `widgets` has the
  theme and measures text in terminal cells. `tasks` runs the watchers and hands requests
```

In `apps/difit-wrapper/docs/architecture.md`, delete:

```markdown
- `pulldown-cmark` (default features off) - the canonical Rust CommonMark/GFM
  parser (used by rustdoc + mdBook). The diff guide view needs to render real
  markdown - crucially **tables** - and the sibling `tasks` crate's hand-rolled
  renderer does not do tables. We drive pulldown-cmark's event stream and render
  to ratatui ourselves (`tui/markdown/`) so the guide renders as widgets, not
  plaintext (crucially **tables**), and integrates with our pane layout. The
  diff guide view draws this styled output directly and overlays its own cursor
  (see "Diff guide navigation" above), so no text-editor widget is needed.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
    plain-text file opens in `nvim` in a new tmux window (inside tmux) or a new
```

with:

```markdown
    plain-text file opens in `nvim`, at the line of a reference such as
    `file.rs:12` or `file.rs:12:5`, in a new tmux window (inside tmux) or a new
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
scrolling, so a selection can be longer than the pane. Click the main view
```

with:

```markdown
scrolling, so a selection can be longer than the pane. From a markdown view the
text is copied, not its drawing: a wrapped paragraph as one line, a table as its
cells with tabs between them, and code without the indent the view adds. A
triple-click there takes the whole paragraph, list item or table row. Click the main view
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
| `h` / `l` | move the cursor left / right one column |
```

with:

```markdown
| `h` / `l` | move the cursor left / right one character |
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
goes to the system default handler (`open`); a plain-text file opens in `nvim`
in a new tmux window (when inside tmux) or a new iTerm2 tab otherwise.
```

with:

```markdown
goes to the system default handler; a plain-text file opens in `nvim`, at the
line of a reference such as `file.rs:12:5`, in a new tmux window (when inside
tmux) or a new iTerm2 tab otherwise.
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
| triple-click | select and copy the line under the pointer, clipped to its pane: a terminal pane's row plus its soft-wrapped rows, or a rendered markdown line. It never reaches into the other pane |
```

with:

```markdown
| triple-click | select and copy the line under the pointer, clipped to its pane: a terminal pane's row plus its soft-wrapped rows, or a whole paragraph, table row, or other line of a markdown view. It never reaches into the other pane |
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `tui::open_target`: token extraction under a column (with punctuation
  trimming that keeps `:`), URL vs path classification, line-ref parsing
  (`:L1-L6`, `:7`, none → 1), plain-word rejection, and the iTerm tab script.
```

with:

```markdown
- `tui::open_target`: the commands that open a file at its line in `nvim`,
  inside tmux and in an iTerm tab, and the iTerm tab script.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
  ticks, view-specific highlights, and copying from scrolled markdown and
```

with:

```markdown
  ticks, view-specific highlights, and copying from
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
  that ignores a hang-up.
```

with:

```markdown
  that ignores a hang-up.
- `tui::app::scroll`: whole frames of a markdown view. The cursor keeps its
  column and passes over borders. A drag copies a wrapped paragraph, a table,
  code and a scrolled view as text, and three clicks copy one paragraph, item,
  table row, line of code or quote, with an agent's text beside it. `o` asks for
  line 12 on `file.rs:12:5`, and for the whole of a wrapped path or address from
  each of its rows, at three widths, through an opener that only records.
- `tui::app::scroll`, `markdown`: what those views draw. Quotes, blank code
  lines, wide and very narrow tables, nested lists, a word wider than the pane,
  punctuation after a change of style, the text of an image, code without color,
  the last row, and an empty guide, which has no cursor. The toolkit covers
  markdown, motions, and the reading of paths and URLs.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
  its message. The mouse crate covers the underlying gesture, word, soft-wrap,
```

with:

```markdown
  its message. A document with an emoji family and wide characters keeps its
  table borders straight in a terminal pane. The mouse crate covers the underlying gesture, word, soft-wrap,
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
  real temp file; cursor motions moving + clamping within the content; word
  motions stepping between words across lines; `target_under_cursor` reading the
  token at the cursor; the scroll following the cursor off-screen; and
  `clamp_offset` scrolling minimally.
- `tui::change_alert`: agent-vs-manual attribution by injection recency, the
  selected-agent label, and that both alert wordings still say `Ctrl+R`.
- `tui::markdown`: headings bold, inline bold carries its modifier, unordered
  lists render bullets, tables render with borders and cells, prose word-wraps
  within the pane width; plus the inline style stack and table truncation.
  Wide characters wrap by terminal cells and keep a table's borders straight, an
  address wider than the pane stays on one row, and heading levels differ
  without color.
```

with:

```markdown
  real temp file, and a new version of the file keeping the reader's place.
- `tui::change_alert`: agent-vs-manual attribution by injection recency, the
  selected-agent label, and that both alert wordings still say `Ctrl+R`.
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 646 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone with `-- --test-threads=1`: its tests
pick free ports, and two of them can pick the same one.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'tui/markdown|tui::markdown|MarkdownSurface|word_at_cursor|pulldown' src tests docs AGENTS.md Cargo.toml
git ls-files src/tui/markdown
```

Expected: no line from either command.

- [ ] **Step 4: Commit and push the branch**

```sh
git add docs
git commit -m "docs(difit-wrapper): describe the document view and the openers"
git push -u origin HEAD
```

- [ ] **Step 5: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m8-dif-agent` while that one is open. Merging needs the maintainer's
approval, and the next dif slice may build on this branch until then.

Title: `feat(difit-wrapper): show and open documents with avandar-tui-kit`

```markdown
The diff guide and the test plan use the `document` part of `avandar-tui-kit`.
dif's own Markdown renderer, cursor, word motions and token parser are deleted.

What a person sees:

- Quotes have a bar, and blank lines in code blocks stay.
- A table that is too wide gives its narrow columns their space first.
- A word or an address that is wider than the pane goes on in the next row, and
  `o` opens the whole of it from any of its rows. Code still scrolls sideways.
- Nested lists start on their own row, punctuation stays with its word where it
  fits, and no empty row follows the last one. The text of an image is muted,
  code has its backticks without color, and a table without room for a cell of
  each column lists them as `Header: value`.
- Moving past a short row keeps the column, and the cursor passes over borders.
- A paragraph is copied as one line, a table as its cells with tabs between
  them, and code with its own indentation. A stack with records has no
  separate header row. Only a selection reaching the source header
  copies it. Repeated labels and borders add nothing.
- A triple click takes the whole paragraph, or one list item, table row or line
  of code.
- An empty guide has no cursor.
- `file.rs:12:5` opens line 12.

The keys, the messages, which program opens what and where it starts are the
same.

New tests read what a guide shows, copies and opens, and check one on a terminal
emulator.


Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` in `apps/difit-wrapper`.
```

- [ ] **Step 6: Read the checks once the pull request is open into `develop`**

They run on pull requests into `develop`, not on pushed branches.

Run:

```sh
gh pr checks --watch
```

Expected: `difit-wrapper` and `lint-pr-title` succeed, and no job fails.

The slice has landed when that pull request is merged into `develop`. This plan
is deleted in the toolkit's repository by a docs change after that.
