# `m9b-document-editing` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A plain text in `avandar-tui-document` can be edited, with the keys of
nano or of vim, when the app allows it, and every one of those keys is proved in
every first-class terminal.

**Architecture:** The text stays one string. A command replaces one range of it,
splits only the lines it touches again, and lays out only those. A key becomes a
private `EditCommand` in the table of a style, so the two styles share every
edit, the undo steps and the pastes. The app saves and leaves: the document only
says that the reader asked. `document_lab` is such an app, and three drivers
press the keys of one shared table in it.

**Tech Stack:** Rust 1.88, edition 2024, ratatui 0.30, crossterm 0.29,
unicode-segmentation 1, and the `command` module of `avandar-tui-widgets`. The
laboratory also uses `avandar-tui-term` and `serde_json` 1. Its drivers are the
ones of `rig/`.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M9.b](../specs/roadmap.md#m9b-avandar-tui-document-editing),
and the document spec: [editing](../specs/avandar-tui-document.md#editing-provisional),
its [keys](../specs/avandar-tui-document.md#keys) and
[M9.b in the test plan](../specs/avandar-tui-document.md#m9b).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks), including the lab setup and Python check.

This slice needs `m9a-document-open` and `m12-form`. One command for each shows
that it has landed:

```sh
grep -c 'pub trait Opener' crates/avandar-tui-document/src/open/mod.rs   # 1
grep -c '^full = \[' crates/avandar-tui-kit/Cargo.toml   # 1
```

Record the passing tests by suite, including doc tests, with
`cargo test --locked -p avandar-tui-document --all-features` before Task 1.
Keep that coverage as each task adds the checks listed below.

The [completed survey](../specs/avandar-tui-document.md#survey-result)
chose the crate's own buffer. The read-only motion code now lives in
`document/motion/keys.rs` and `document/motion/cursor.rs`. Preserve
zero-count motions, border reveal, drawn-column clamping, hidden
header targets and the ATK-77 and ATK-82 selections while adding the
editing paths. Run the existing `copying`, `targets`, `motions` and
`markdown_tables` tests with all features before and after Task 1.

Keep edit and cursor boundaries on the original text. ATK-37 permits a
drawn cluster to map to part of an original grapheme. Run the document
copy regression and check left, right, delete and undo around the original
pair at bytes 7..15. No edit may split that pair at byte 11.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `avandar_tui_widgets::command` has what is under [Consumes](#consumes), and the functions marked `const` there are | `grep -rn 'pub const fn\|pub fn' crates/avandar-tui-widgets/src/command/motion crates/avandar-tui-widgets/src/command/vim.rs` | For another name, use the name it has. If `VimGrammar::clear` is not `const`, take `const` from `VimKeys::clear` and `Editor::drop_pending_keys` |
| This crate has the private parts under [Consumes](#consumes) | `grep -rn 'fn from_plain_text\|fn move_to_line\|fn lay_out_line\|fn rows_of_line\|fn next_start\|fn is_wrapped\|fn drawn_text' crates/avandar-tui-document/src` | Use the names it has now. If one line can no longer be laid out by itself, stop: an edit rests on that |
| The terminal crate has the guard, the reader and the output under [Consumes](#consumes), and a row in `[workspace.dependencies]` | `grep -n 'avandar-tui-term' Cargo.toml` and `grep -rn 'pub fn next_event\|pub fn install_panic_hook' crates/avandar-tui-term/src` | Follow what `examples/widget_lab.rs` of the widgets crate does. If only the row is missing, add `avandar-tui-term = { path = "crates/avandar-tui-term", version = "0.1.0" }` above the one of the widgets crate |
| `InputReader` gives a burst of keys on Windows as one `Event::Paste` | `grep -rn 'Event::Paste' crates/avandar-tui-term/src/input` | Stop: the paste scenario rests on it |
| The widget laboratory's helpers are where [Consumes](#consumes) says. This slice reads them and changes none | `grep -n '^export' rig/xterm/src/labs/widget_lab/steps.mjs rig/xterm/src/labs/widget_lab/chord_keys.mjs rig/orca/labs/widget_lab/key_bytes.mjs` and `grep -n '^def \|^class \|    def ' rig/iterm2/driver/labs/widget_scenarios/session.py` | If one moved, change the import. If one is gone, write it in this laboratory's own `session` file |
| A laboratory is found from its files. No script, workflow or recipe names one, and CI runs what the entry `ci` of the file in `rig/xterm/src/labs/` asks for | `cargo test -p rig-checks --test lab_names` passes | Add `document_lab` where `widget_lab` is named |
| The umbrella's `full` lists the features of the umbrella, and a test checks that | `grep -n -A20 '^full = \[' crates/avandar-tui-kit/Cargo.toml` | Nothing to do: this slice adds no feature |

## Interfaces

### Consumes

From `avandar_tui_widgets::command`:

```rust
impl KeyChord {
    pub const fn new(code: KeyCode, modifiers: KeyModifiers) -> Self;
    pub const fn plain(code: KeyCode) -> Self;
    pub const fn character(character: char) -> Self;
    pub const fn ctrl(character: char) -> Self;
    pub const fn alt(character: char) -> Self;
    pub fn matches(&self, key: &KeyEvent) -> bool;
}
impl VimGrammar {
    pub fn handle_key(&mut self, key: &KeyEvent) -> VimOutcome;
    pub const fn pending_count(&self) -> Option<u16>;
    pub const fn is_start_pending(&self) -> bool;
    pub const fn take_count(&mut self) -> Option<u16>;
    pub const fn clear(&mut self);
}
```

with `Motion`, `VimOutcome::{Moved, Pending, Ignored}` and, for the laboratory,
`is_press`.

Private parts of this crate: `Document`, `LogicalLine::from_plain_text`,
`lay_out_line`, `LayoutRules`, `DocumentRow::{next_start, is_wrapped,
source_range, drawn_text, move_to_line}`, `CursorSpace`, `RowWindow` and
`rows_of_line`.

For the laboratory, from `avandar_tui_term`:
`guard::{TerminalGuard, TerminalSettings}`, `input::InputReader`,
`panic::install_panic_hook` and `screen::{ScreenChoice, TerminalOutput}`.

From the harness:

| Driver | What is used |
| --- | --- |
| xterm.js | `widget_lab/steps.mjs`: `pressKey`, `pasteText`, `runAwaitedStep`. `widget_lab/chord_keys.mjs`: `chordToPlaywrightKey`, which knows `Delete`, `Esc` and `Tab`. `support/managed_session.mjs`: `withManagedSession` |
| Orca | `widget_lab/key_bytes.mjs`: `chordToBytes`, which knows `Delete` and `Esc`, and `textToPasteBytes`. `support/terminal_session.mjs`: `withOrcaSession` |
| iTerm2 | `widget_scenarios/session.py`: `open_widget_lab`, `WidgetLab`, `Record`, `find_key`, `require` |

### Produces

Re-exported from the crate root. The modules are private, and the crate gets no
new feature.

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

`editor_hints` has `#[must_use]`, as every method above that only reads has.

The keys of the two styles:

| Action | Nano | Vim, normal mode |
| --- | --- | --- |
| Characters, rows | Arrows | `h` `j` `k` `l`, arrows |
| Words | Alt+Left, Alt+Right | `w` `b` `e` |
| Ends of the row | Home, End, Ctrl+A, Ctrl+E | `0` `^` `$` |
| Half a page | | Ctrl+D, Ctrl+U |
| A page | Page Up, Page Down, Ctrl+Y, Ctrl+V | Page Up, Page Down |
| Ends of the document | Ctrl+Home, Ctrl+End | `gg` `G` |
| Start typing | always | `i` `a` `I` `A` `o` `O` |
| Stop typing | | Esc |
| Delete | Backspace, Delete, Ctrl+D | `x`, `dd` |
| Cut a line, put it back | Ctrl+K, Ctrl+U | |
| Undo, redo | Ctrl+Z, Ctrl+R | `u`, Ctrl+R |
| Save | Ctrl+O, Ctrl+S | Ctrl+S |
| Leave | Ctrl+X | Esc with nothing pending |

## Files

Paths without a directory of their own start at `crates/avandar-tui-document/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/document/edit/mod.rs` | Create | `EditorStyle`, `EditorMode`, and private: `EditCommand`, `Editor`, and what a key means while typing |
| `src/document/edit/buffer.rs`, `src/document/edit/buffer/tests.rs` | Create | The lines of a text under edits, each with its own ending |
| `src/document/edit/history.rs`, `src/document/edit/history/tests.rs` | Create | Undo steps |
| `src/document/edit/nano.rs`, `src/document/edit/vim.rs` | Create | The two tables, and vim's counts and `d` |
| `src/document/edit/hints.rs` | Create | `editor_hints` |
| `src/document/motion/cursor/editing.rs` | Create | Where motions lead in a text that is edited |
| `src/document/state/editing.rs` | Create | The public methods for editing, and replacing a range |
| `src/document/state/editing/commands.rs` | Create | What each command does |
| `src/document/mod.rs`, `src/document/motion/mod.rs`, `src/document/motion/keys.rs`, `src/document/motion/cursor.rs`, `src/document/settings.rs`, `src/document/source.rs`, `src/document/state.rs`, `src/document/state/tests.rs`, `src/row_window.rs` | Change | The settings and outcomes, where a cursor may stand, whole characters, and laying out single lines |
| `src/lib.rs`, `Cargo.toml` | Change | Exports, crate docs, the laboratory's development dependencies |
| `tests/editing.rs`, `tests/editing_motions.rs`, `tests/editing_steps.rs`, `tests/editing_nano.rs`, `tests/editing_vim.rs`, `tests/editor_hints.rs` | Create | One file per area |
| `tests/key_steps.rs` | Create | The harness's own steps, without a terminal |
| `tests/common/mod.rs`, `tests/settings.rs`, `tests/redaction.rs` | Change | Pressing chords by name, the new settings, `Debug` after edits |
| `examples/document_lab.rs`, `examples/document_lab/app.rs`, `args.rs`, `log.rs` | Create | The laboratory |
| `rig/xterm/src/labs/document_lab.mjs`, and in `rig/xterm/src/labs/document_lab/`: `key_steps.json`, `expected.mjs`, `session.mjs`, `scenarios.mjs` | Create | Layers 3, 4 and 7, and what every driver expects |
| `rig/orca/labs/document_lab.mjs`, `rig/orca/labs/document_lab/session.mjs`, `scenarios.mjs`, `rig/orca/test/document_lab.test.mjs` | Create | Layer 5 |
| `rig/iterm2/driver/labs/document_lab.py`, and in `rig/iterm2/driver/labs/document_scenarios/`: `__init__.py`, `session.py`, `keys.py`, and `rig/iterm2/tests/test_document_scenarios_unit.py` | Create | Layer 6 |
| `README.md`, the root `README.md`, `docs/document.md`, `docs/architecture.md`, `docs/decisions.md`, `docs/terminals.md` | Change | Editing, its keys, and why they are these |

## Rules for this slice

- The code style is in [the Rust rules](../rules/rust.md) and
  [the TUI rules](../rules/tui.md).
- **A key is in a table only if every first-class configuration delivers it.** One
  that does not leaves the table, and is never kept with a note.
- **Nothing here writes a file.** The document says that the reader asked to save.
- **What nobody edited stays byte for byte the same.**
- **No `Debug` shows a text**, also not one that was cut, undone or saved.
- The drivers wait for a record of the laboratory and never for a time.
- `widget_lab` and its files are read and not changed.
- `docs/terminals.md` and `docs/decisions.md` are edited by one slice at a time.
  Rebase before Task 7.

## Tasks

In the lists of files, `src/`, `tests/` and `examples/` are those of
`crates/avandar-tui-document/`.

### Task 1: Type, break lines and delete

**Files:**

- Create: `src/document/edit/mod.rs`, `src/document/edit/buffer.rs`,
  `src/document/motion/cursor/editing.rs`, `src/document/state/editing.rs`,
  `src/document/state/editing/commands.rs`
- Change: `src/lib.rs`, `src/row_window.rs`, and in `src/document/`: `mod.rs`,
  `motion/mod.rs`, `motion/keys.rs`, `motion/cursor.rs`, `settings.rs`, `source.rs`, `state.rs`
- Test: `src/document/edit/buffer/tests.rs`, `src/document/state/tests.rs`,
  `tests/editing.rs`, `tests/editing_motions.rs`, `tests/settings.rs`,
  `tests/common/mod.rs`

- [ ] **Step 1: Write the failing tests**

`text_with_cursor` in `tests/common/mod.rs` shows a text with a `|` where the
cursor is. Every later test reads like that.

In `crates/avandar-tui-document/tests/common/mod.rs`, replace:

```rust
    Document, DocumentCell, DocumentOutcome, DocumentPosition, DocumentSettings, DocumentState,
};
use avandar_tui_widgets::style::{Palette, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    Document, DocumentCell, DocumentOutcome, DocumentPosition, DocumentSettings, DocumentState,
    EditorStyle,
};
use avandar_tui_widgets::style::{Palette, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `crates/avandar-tui-document/tests/common/mod.rs`, replace:

```rust
    DocumentCell { row, column }
}
```

with:

```rust
    DocumentCell { row, column }
}

/// An editable view of `text`.
pub fn create_editor(text: &str, style: EditorStyle, width: u16, height: u16) -> DocumentState {
    let mut settings = DocumentSettings::default();
    settings.is_editable = true;
    settings.editor_style = style;
    let mut state = DocumentState::new(Document::from_text(text), settings);
    state.lay_out(Size::new(width, height), &dark_theme());
    state
}

/// The key a chord such as `Ctrl+K`, `Alt+Left`, `Esc` or `G` names.
pub fn chord_to_key(chord: &str) -> KeyEvent {
    let (modifiers, name) = match chord.split_once('+') {
        Some(("Ctrl", name)) => (KeyModifiers::CONTROL, name),
        Some(("Alt", name)) => (KeyModifiers::ALT, name),
        Some((modifier, _)) => panic!("no modifier is called {modifier}"),
        None => (KeyModifiers::NONE, chord),
    };
    let code = match name {
        "Up" => KeyCode::Up,
        "Down" => KeyCode::Down,
        "Left" => KeyCode::Left,
        "Right" => KeyCode::Right,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        "Page Up" => KeyCode::PageUp,
        "Page Down" => KeyCode::PageDown,
        "Enter" => KeyCode::Enter,
        "Tab" => KeyCode::Tab,
        "Space" => KeyCode::Char(' '),
        "Backspace" => KeyCode::Backspace,
        "Delete" => KeyCode::Delete,
        "Esc" => KeyCode::Esc,
        _ if modifiers.is_empty() => KeyCode::Char(name.parse().unwrap()),
        _ => KeyCode::Char(name.to_ascii_lowercase().parse().unwrap()),
    };
    KeyEvent::new(code, modifiers)
}

/// Presses one chord.
pub fn press_chord(state: &mut DocumentState, chord: &str) -> DocumentOutcome {
    state.handle_key(&chord_to_key(chord))
}

/// Presses chords with a space between them, one after another. Each has to be
/// a key of the editor.
pub fn press_all(state: &mut DocumentState, chords: &str) {
    for chord in chords.split_whitespace() {
        assert_ne!(press_chord(state, chord), DocumentOutcome::Ignored, "{chord}");
    }
}

/// Presses each chord, and compares what it did and the text with its cursor.
pub fn assert_steps(state: &mut DocumentState, steps: &[(&str, DocumentOutcome, &str)]) {
    for (chord, outcome, text) in steps {
        assert_eq!(press_chord(state, chord), *outcome, "{chord}");
        assert_eq!(text_with_cursor(state), *text, "{chord}");
    }
}

/// The text with a `|` where the cursor is.
pub fn text_with_cursor(state: &DocumentState) -> String {
    let cursor = state.cursor().unwrap();
    let document = state.document();
    let before = document.source_text(DocumentPosition::default()..cursor);
    let end = position(document.num_lines(), 0);
    format!("{before}|{}", document.source_text(cursor..end))
}
```

Create `crates/avandar-tui-document/tests/editing.rs`:

```rust
//! Typing and deleting in an editable text, and what that leaves alone.

mod common;

use avandar_tui_document::{
    Document, DocumentOutcome, DocumentSettings, DocumentState, EditorMode, EditorStyle,
};
use common::{
    FAMILY, create_editor, create_view, dark_theme, drawn_rows, press_chord, press_all, text_with_cursor,
};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;

const NANO: EditorStyle = EditorStyle::Nano;

#[test]
fn typing_inserts_at_the_cursor() {
    let mut state = create_editor("two", NANO, 20, 5);
    assert_eq!(state.mode(), Some(EditorMode::Insert));
    press_all(&mut state, "O n e");
    assert_eq!(press_chord(&mut state, "Enter"), DocumentOutcome::Edited);
    assert_eq!(text_with_cursor(&state), "One\n|two");
    press_all(&mut state, "Tab \u{e9}");
    assert_eq!(state.text().unwrap(), "One\n\t\u{e9}two");
    assert_eq!(drawn_rows(&state), ["One", "    \u{e9}two"]);
}

#[test]
fn an_empty_text_and_the_place_after_a_last_line_ending_take_typing() {
    let mut state = create_editor("", NANO, 20, 5);
    assert_eq!(state.rows().len(), 1);
    assert_eq!(press_chord(&mut state, "a"), DocumentOutcome::Edited);
    assert_eq!(state.text().unwrap(), "a");
    let mut state = create_editor("a\n", NANO, 20, 5);
    assert_eq!(state.document().num_lines(), 2);
    press_all(&mut state, "Down b");
    assert_eq!(state.text().unwrap(), "a\nb");
}

#[test]
fn a_text_that_was_not_edited_is_byte_for_byte_the_same() {
    for text in [
        "",
        "a",
        "a\n",
        "a\r\nb\rc\nd",
        "\u{feff}a\tb  \n\n",
        "e\u{301}\u{200b}\0\n",
    ] {
        let mut state = create_editor(text, NANO, 3, 2);
        press_all(&mut state, "Down Right End Down Up Home");
        assert_eq!(state.text().unwrap(), text);
    }
}

#[test]
fn a_new_line_ends_like_the_line_it_is_split_from() {
    let mut state = create_editor("ab\r\ncd\ref", NANO, 20, 5);
    press_all(&mut state, "Right Enter");
    assert_eq!(state.text().unwrap(), "a\r\nb\r\ncd\ref");
    press_all(&mut state, "Down Right Enter");
    assert_eq!(state.text().unwrap(), "a\r\nb\r\nc\rd\ref");
    // The last line has no ending. The nearest one before it does.
    press_all(&mut state, "Down Right Enter");
    assert_eq!(text_with_cursor(&state), "a\r\nb\r\nc\rd\re\r|f");
}

#[test]
fn deleting_takes_whole_characters_and_line_endings() {
    let mut state = create_editor(&format!("a{FAMILY}\r\nb"), NANO, 20, 5);
    press_all(&mut state, "End");
    assert_eq!(press_chord(&mut state, "Backspace"), DocumentOutcome::Edited);
    assert_eq!(text_with_cursor(&state), "a|\r\nb");
    assert_eq!(press_chord(&mut state, "Delete"), DocumentOutcome::Edited);
    assert_eq!(text_with_cursor(&state), "a|b");
    press_all(&mut state, "Enter Backspace");
    assert_eq!(text_with_cursor(&state), "a|b");
    press_all(&mut state, "Home");
    assert_eq!(press_chord(&mut state, "Backspace"), DocumentOutcome::Consumed);
    press_all(&mut state, "End");
    assert_eq!(press_chord(&mut state, "Delete"), DocumentOutcome::Consumed);
    assert_eq!(state.text().unwrap(), "ab");
}

#[test]
fn what_an_edit_joins_to_one_character_is_one() {
    let mut state = create_editor("e\n\u{301}x", NANO, 20, 5);
    press_all(&mut state, "End Delete");
    assert_eq!(text_with_cursor(&state), "e\u{301}|x");
    press_all(&mut state, "Backspace");
    assert_eq!(state.text().unwrap(), "x");
}

#[test]
fn a_byte_order_mark_stays_the_first_character() {
    let mut state = create_editor("\u{feff}ab", NANO, 20, 5);
    assert_eq!(press_chord(&mut state, "Backspace"), DocumentOutcome::Consumed);
    press_all(&mut state, "Left x");
    assert_eq!(text_with_cursor(&state), "\u{feff}x|ab");
}

#[test]
fn an_edit_is_drawn_at_once() {
    let mut state = create_editor("one two\nthree", NANO, 8, 3);
    press_all(&mut state, "End x");
    assert_eq!(drawn_rows(&state), ["one", "twox", "three"]);
    let lines = state.to_lines(Size::new(8, 3), &dark_theme());
    assert_eq!(lines[1], Line::from("twox"));
}

#[test]
fn read_only_ignores_every_edit() {
    let lines = Document::from_lines([Line::from("one")]);
    let mut settings = DocumentSettings::default();
    settings.is_editable = true;
    let mut styled = DocumentState::new(lines, settings);
    styled.lay_out(Size::new(20, 5), &dark_theme());
    for mut state in [create_view(Document::from_text("one"), 20, 5), styled] {
        for chord in [
            "x",
            "Enter",
            "Tab",
            "Backspace",
            "Delete",
            "Ctrl+K",
            "Ctrl+S",
        ] {
            assert_eq!(
                press_chord(&mut state, chord),
                DocumentOutcome::Ignored,
                "{chord}"
            );
        }
        assert_eq!(state.mode(), None);
        assert_eq!(state.document().line_text(0), Some("one"));
        assert_eq!(press_chord(&mut state, "Right"), DocumentOutcome::Consumed);
    }
}

#[cfg(feature = "markdown")]
#[test]
fn markdown_is_not_edited() {
    let settings = avandar_tui_document::MarkdownSettings::default();
    let document = Document::from_markdown("# one", settings);
    let mut editable = DocumentSettings::default();
    editable.is_editable = true;
    let mut state = DocumentState::new(document, editable);
    assert_eq!(state.mode(), None);
    assert_eq!(press_chord(&mut state, "x"), DocumentOutcome::Ignored);
    assert_eq!(state.text().unwrap(), "# one");
}

#[test]
fn an_editable_document_has_a_cursor_and_a_view_without_one_scrolls() {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    settings.is_editable = true;
    let state = DocumentState::new(Document::from_text("a"), settings.clone());
    assert!(state.cursor().is_some());
    settings.is_editable = false;
    let state = DocumentState::new(Document::from_text("a"), settings);
    assert_eq!(state.cursor(), None);
}

#[test]
fn a_release_does_nothing_and_a_held_key_types_again() {
    let mut state = create_editor("", NANO, 20, 5);
    let mut key = KeyEvent::from(KeyCode::Char('a'));
    key.kind = KeyEventKind::Release;
    assert_eq!(state.handle_key(&key), DocumentOutcome::Ignored);
    key.kind = KeyEventKind::Repeat;
    assert_eq!(state.handle_key(&key), DocumentOutcome::Edited);
}

#[test]
fn shift_and_alt_graph_type_and_other_chords_are_the_apps() {
    let mut state = create_editor("", NANO, 20, 5);
    let alt_graph = KeyModifiers::CONTROL.union(KeyModifiers::ALT);
    for (code, modifiers, outcome) in [
        (
            KeyCode::Char('A'),
            KeyModifiers::SHIFT,
            DocumentOutcome::Edited,
        ),
        (KeyCode::Enter, KeyModifiers::SHIFT, DocumentOutcome::Edited),
        (KeyCode::Char('@'), alt_graph, DocumentOutcome::Edited),
        (KeyCode::Char('q'), alt_graph, DocumentOutcome::Ignored),
        (
            KeyCode::Char('p'),
            KeyModifiers::CONTROL,
            DocumentOutcome::Ignored,
        ),
        (
            KeyCode::Char('x'),
            KeyModifiers::ALT,
            DocumentOutcome::Ignored,
        ),
        (KeyCode::Enter, KeyModifiers::ALT, DocumentOutcome::Ignored),
        (
            KeyCode::Left,
            KeyModifiers::CONTROL,
            DocumentOutcome::Ignored,
        ),
        (KeyCode::F(2), KeyModifiers::NONE, DocumentOutcome::Ignored),
    ] {
        let key = KeyEvent::new(code, modifiers);
        assert_eq!(state.handle_key(&key), outcome, "{key:?}");
    }
    assert_eq!(state.text().unwrap(), "A\n@");
}
```

Create `crates/avandar-tui-document/tests/editing_motions.rs`:

```rust
//! Where the cursor goes and is drawn in an editable text.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, EditorStyle,
    LineOverflow,
};
use common::{
    FAMILY, cell, create_editor, create_view, dark_theme, drawn_rows, position, press_chord, press_all,
    text_with_cursor,
};
use ratatui::layout::{Position, Rect, Size};

const NANO: EditorStyle = EditorStyle::Nano;

/// The text with the cursor after each of `chords`.
fn walk(state: &mut DocumentState, chords: &str) -> Vec<String> {
    let mut places = Vec::new();
    for chord in chords.split_whitespace() {
        assert_eq!(press_chord(state, chord), DocumentOutcome::Consumed, "{chord}");
        places.push(text_with_cursor(state));
    }
    places
}

#[test]
fn left_and_right_go_over_line_ends() {
    let mut state = create_editor("a\r\nb", NANO, 20, 5);
    let places = ["a|\r\nb", "a\r\n|b", "a\r\nb|", "a\r\nb|"];
    assert_eq!(walk(&mut state, "Right Right Right Right"), places);
    assert_eq!(walk(&mut state, "Left Left Left Left")[3], "|a\r\nb");
}

#[test]
fn the_cursor_can_stand_after_the_last_character_of_a_row() {
    let mut state = create_editor("long line\nab", NANO, 20, 5);
    let places = ["long line|\nab", "long line\nab|", "long line|\nab"];
    assert_eq!(walk(&mut state, "End Down Up"), places);
}

#[test]
fn the_place_after_a_full_row_is_in_view() {
    let area = Rect::new(0, 0, 5, 3);
    let mut state = create_editor("abcd efgh", NANO, 5, 3);
    assert_eq!(drawn_rows(&state), ["abcd", "efgh"]);
    press_all(&mut state, "End");
    // Before the space the wrap dropped.
    assert_eq!(state.cursor(), Some(position(0, 4)));
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(4, 0))
    );
    press_all(&mut state, "Right");
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(0, 1))
    );
    press_all(&mut state, "End");
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(4, 1))
    );
    press_all(&mut state, "i j");
    assert_eq!(drawn_rows(&state), ["abcd", "efgh", "ij"]);
    state.lay_out(area.as_size(), &dark_theme());
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(2, 2))
    );
}

#[test]
fn blanks_at_the_end_of_a_line_move_the_cursor_as_far_as_there_is_room() {
    let area = Rect::new(0, 0, 6, 3);
    let mut state = create_editor("ab", NANO, 6, 3);
    press_all(&mut state, "End");
    for column in [3, 4, 5, 5, 5] {
        press_all(&mut state, "Space");
        state.lay_out(area.as_size(), &dark_theme());
        let place = state.cursor_screen_position(area);
        assert_eq!(place, Some(Position::new(column, 0)));
    }
    press_all(&mut state, "c");
    assert_eq!(drawn_rows(&state), ["ab", "c"]);
}

#[test]
fn a_word_that_was_split_has_no_place_between_its_rows() {
    let mut state = create_editor("abcdefgh", NANO, 5, 3);
    assert_eq!(drawn_rows(&state), ["abcd", "efgh"]);
    assert_eq!(walk(&mut state, "End")[0], "abc|defgh");
    assert_eq!(walk(&mut state, "Right End")[1], "abcdefgh|");
}

#[test]
fn a_row_that_keeps_its_width_scrolls_to_the_place_after_it() {
    let mut settings = DocumentSettings::default();
    settings.is_editable = true;
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("abcdefgh"), settings);
    let area = Rect::new(0, 0, 5, 2);
    state.lay_out(area.as_size(), &dark_theme());
    press_all(&mut state, "End x");
    state.lay_out(area.as_size(), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 5));
    assert_eq!(
        state.cursor_screen_position(area),
        Some(Position::new(4, 0))
    );
}

#[test]
fn columns_count_cells_after_edits_among_wide_characters() {
    let area = Rect::new(0, 0, 20, 2);
    let mut state = create_editor(&format!("\u{4e00}{FAMILY}\u{4e8c}"), NANO, 20, 2);
    for (chord, column) in [
        ("Right", 2),
        ("Right", 4),
        ("x", 5),
        ("End", 7),
        ("Backspace", 5),
        ("Left", 4),
        ("Backspace", 2),
        ("Delete", 2),
    ] {
        press_all(&mut state, chord);
        let place = state.cursor_screen_position(area);
        assert_eq!(place, Some(Position::new(column, 0)), "{chord}");
    }
    assert_eq!(state.text().unwrap(), "\u{4e00}");
}

#[test]
fn a_very_narrow_view_still_edits() {
    for width in 0..4 {
        let mut state = create_editor("a\u{4e00}b", NANO, width, 2);
        press_all(&mut state, "Right Right x Enter Right y");
        assert_eq!(state.text().unwrap(), "a\u{4e00}x\nby", "{width}");
        state.lay_out(Size::new(width, 2), &dark_theme());
    }
}

#[test]
fn words_go_on_over_lines() {
    let mut state = create_editor("one  two\n\n three", NANO, 20, 5);
    for (motion, place) in [
        (DocumentMotion::WordForward(1), "one  |two\n\n three"),
        (DocumentMotion::WordForward(1), "one  two\n\n |three"),
        (DocumentMotion::WordForward(1), "one  two\n\n three|"),
        (DocumentMotion::WordBack(2), "one  |two\n\n three"),
    ] {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(text_with_cursor(&state), place, "{motion:?}");
    }
}

#[test]
fn pages_and_ends() {
    let mut state = create_editor("0\n1\n2\n3\n4\n5\n6\n7\n8\n9", NANO, 20, 4);
    for (motion, place) in [
        (DocumentMotion::PageDown, position(4, 0)),
        (DocumentMotion::HalfPageDown, position(6, 0)),
        (DocumentMotion::PageUp, position(2, 0)),
        (DocumentMotion::HalfPageUp, position(0, 0)),
        (DocumentMotion::End, position(9, 1)),
        (DocumentMotion::Start, position(0, 0)),
    ] {
        assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
        assert_eq!(state.cursor(), Some(place), "{motion:?}");
    }
}

#[test]
fn a_click_moves_to_the_nearest_place() {
    let mut state = create_editor("abc\nd", NANO, 20, 5);
    for (clicked, place) in [
        (cell(0, 1), "a|bc\nd"),
        (cell(0, 9), "abc|\nd"),
        (cell(9, 0), "abc\n|d"),
    ] {
        assert_eq!(state.move_cursor_to(clicked), DocumentOutcome::Consumed);
        assert_eq!(text_with_cursor(&state), place);
    }
    let mut state = create_view(Document::from_text("abc\nd"), 20, 5);
    assert_eq!(state.move_cursor_to(cell(0, 9)), DocumentOutcome::Consumed);
    assert_eq!(state.cursor(), Some(position(0, 2)));
    let mut state = common::create_view_without_cursor(Document::from_text("abc"), 20, 5);
    assert_eq!(state.move_cursor_to(cell(0, 1)), DocumentOutcome::Ignored);
}

#[test]
fn a_motion_of_the_app_moves_like_a_key() {
    let mut state = create_editor("ab\ncd", NANO, 20, 1);
    let _ = state.apply(DocumentMotion::Right(3));
    assert_eq!(text_with_cursor(&state), "ab\n|cd");
    let _ = state.apply(DocumentMotion::End);
    assert_eq!(text_with_cursor(&state), "ab\ncd|");
    state.lay_out(Size::new(20, 1), &dark_theme());
    assert_eq!(state.scroll_by(-1), -1);
    assert_eq!(text_with_cursor(&state), "ab|\ncd");
}
```

In `crates/avandar-tui-document/tests/settings.rs`, replace:

```rust
use avandar_tui_document::{DocumentSettings, LineOverflow, LogSettings, TailSettings};
```

with:

```rust
use avandar_tui_document::{
    DocumentSettings, EditorStyle, LineOverflow, LogSettings, TailSettings,
};
```

In `crates/avandar-tui-document/tests/settings.rs`, replace:

```rust
    settings.preformatted_overflow = LineOverflow::Wrap;
```

with:

```rust
    settings.preformatted_overflow = LineOverflow::Wrap;
    assert_ne!(settings, DocumentSettings::default());
}

#[test]
fn a_document_is_read_only_until_the_app_says_otherwise() {
    let mut settings = DocumentSettings::default();
    assert!(!settings.is_editable);
    assert_eq!(settings.editor_style, EditorStyle::Nano);
    settings.is_editable = true;
```

Create `crates/avandar-tui-document/src/document/edit/buffer/tests.rs`:

```rust
//! An edited text is split into the same lines as a new one.

use super::LineChange;
use crate::document::{Document, DocumentPosition};

fn create_editable(text: &str) -> Document {
    Document::from_text(text).into_editable()
}

fn assert_equals_a_new_one(document: &Document) {
    let source = document.source().unwrap();
    assert!(*document == create_editable(source), "{source:?}");
}

/// The numbers of a small generator. The same ones every time.
struct Numbers(usize);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = (self.0 * 1_103 + 12_345) % 1_000_003;
        self.0 % limit
    }
}

#[test]
fn a_text_that_ends_a_line_has_one_more_to_type_in() {
    for (text, num_lines) in [("", 1), ("a", 1), ("a\n", 2), ("a\r\n\r", 3), ("\n", 2)] {
        assert_eq!(create_editable(text).num_lines(), num_lines, "{text:?}");
        assert_eq!(create_editable(text).source(), Some(text));
    }
}

#[test]
fn any_edit_leaves_the_lines_of_a_new_document() {
    const PIECES: [&str; 8] = ["", "a", "\r", "\n", "\r\n", "x\ny", "\u{301}", "\r\r\nb\n"];
    let mut numbers = Numbers(7);
    let mut document = create_editable("one\r\ntwo\rthree\n\nfour");
    for _ in 0..2_000 {
        let source = document.source().unwrap();
        let ends: Vec<usize> = (0..=source.len())
            .filter(|offset| source.is_char_boundary(*offset))
            .collect();
        let start = numbers.below(ends.len());
        let end = ends.len().min(start + 1 + numbers.below(4)) - 1;
        let text = PIECES[numbers.below(PIECES.len())];
        let _ = document.replace_range(ends[start]..ends[end], text);
        assert_equals_a_new_one(&document);
    }
}

#[test]
fn an_edit_says_which_lines_it_touched() {
    let mut document = create_editable("one\ntwo\nthree");
    let change = document.replace_range(5..5, "x");
    assert_eq!(change, touched(1, 1, 1));
    let change = document.replace_range(5..5, "\n");
    assert_eq!(change, touched(1, 1, 2));
    let change = document.replace_range(3..4, "");
    assert_eq!(change, touched(0, 2, 1));
    assert_eq!(document.source(), Some("onet\nxwo\nthree"));
}

#[test]
fn a_line_feed_after_a_carriage_return_joins_it() {
    let mut document = create_editable("a\rX\nb");
    let change = document.replace_range(2..3, "");
    assert_eq!(change, touched(0, 2, 1));
    assert_eq!(document.num_lines(), 2);
    let change = document.replace_range(2..2, "X");
    assert_eq!(change, touched(0, 1, 2));
    assert_equals_a_new_one(&document);
}

const fn touched(first_line: usize, num_removed: usize, num_added: usize) -> LineChange {
    LineChange {
        first_line,
        num_removed,
        num_added,
    }
}

#[test]
fn a_new_line_ends_like_the_one_it_is_split_from() {
    let document = create_editable("a\r\nb\rc\nd");
    let breaks: Vec<&str> = (0..4).map(|line| document.line_break_at(line)).collect();
    assert_eq!(breaks, ["\r\n", "\r", "\n", "\n"]);
    assert_eq!(create_editable("a\rb").line_break_at(1), "\r");
    assert_eq!(create_editable("a").line_break_at(0), "\n");
}

#[test]
fn positions_and_bytes_of_the_source_name_the_same_places() {
    let document = create_editable("\u{e9}\r\ne\u{301}x\n");
    for (offset, line, line_offset) in [(0, 0, 0), (2, 0, 2), (4, 1, 0), (7, 1, 3), (9, 2, 0)] {
        let position = DocumentPosition {
            line,
            offset: line_offset,
        };
        assert_eq!(document.position_at(offset), position);
        assert_eq!(document.source_offset(position), offset);
    }
    // Between a letter and its accent, and between the two bytes of an ending.
    assert_eq!(document.position_at(5).offset, 3);
    assert_eq!(document.position_at(3).offset, 2);
}
```

In `crates/avandar-tui-document/src/document/state/tests.rs`, replace:

```rust
//! How often a document is laid out.

use avandar_tui_widgets::style::{Palette, Theme};
```

with:

```rust
//! How often a document is laid out, and which lines after an edit.

use avandar_tui_widgets::style::{Palette, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `crates/avandar-tui-document/src/document/state/tests.rs`, replace:

```rust
    assert_eq!(state.rows().len(), 1);
}
```

with:

```rust
    assert_eq!(state.rows().len(), 1);
}

const SIZE: Size = Size::new(12, 4);
const SAVED: &str = "one two three four five\r\nsix\r\n\r\nseven eight nine ten\n";

fn create_editor(text: &str) -> DocumentState {
    let settings = DocumentSettings {
        is_editable: true,
        ..DocumentSettings::default()
    };
    let mut state = DocumentState::new(Document::from_text(text), settings);
    state.lay_out(SIZE, &DARK);
    state
}

#[test]
fn an_edit_lays_out_the_lines_it_touches() {
    let mut state = create_editor("one two three four five\nsix\nseven\n");
    for (key, num_lines) in [
        (KeyCode::Char('a'), 1),
        (KeyCode::Enter, 2),
        (KeyCode::Backspace, 1),
        (KeyCode::Tab, 1),
        // A motion lays out nothing.
        (KeyCode::Down, 0),
    ] {
        let num_before = state.num_lines_laid_out;
        let _ = state.handle_key(&KeyEvent::from(key));
        state.lay_out(SIZE, &DARK);
        assert_eq!(state.num_lines_laid_out - num_before, num_lines, "{key:?}");
    }
    assert_eq!(state.num_layouts, 1);
}

#[test]
fn rows_after_any_edits_are_those_of_a_new_layout() {
    let keys = [
        (KeyCode::Char('w'), KeyModifiers::NONE),
        (KeyCode::Char(' '), KeyModifiers::NONE),
        (KeyCode::Enter, KeyModifiers::NONE),
        (KeyCode::Backspace, KeyModifiers::NONE),
        (KeyCode::Down, KeyModifiers::NONE),
        (KeyCode::Up, KeyModifiers::NONE),
        (KeyCode::Delete, KeyModifiers::NONE),
    ];
    let mut state = create_editor(SAVED);
    let mut number = 3;
    for _ in 0..1_500 {
        number = (number * 1_103 + 12_345) % 1_000_003;
        let (code, modifiers) = keys[number % keys.len()];
        let _ = state.handle_key(&KeyEvent::new(code, modifiers));
        let new_state = create_editor(&state.text().unwrap());
        assert!(state.rows() == new_state.rows(), "{:?}", state.text());
    }
    assert_eq!(state.num_layouts, 1);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test editing`

Expected: FAIL, does not compile: "unresolved imports
`avandar_tui_document::EditorMode`, `avandar_tui_document::EditorStyle`" and "no
field `is_editable` on type `DocumentSettings`".

- [ ] **Step 3: Write the buffer**

`replace_range` starts one line earlier when that line ends with a carriage
return, because a line feed that comes to stand after it makes one ending of the
two. A text that is empty or ends with a line ending has one empty line more here,
to type in. `create_lines` reuses `source::split_lines` like `from_text`, so there is one place that
splits lines.

Create `crates/avandar-tui-document/src/document/edit/mod.rs`:

```rust
//! Editing a plain text: the styles, what their keys ask for, and what an
//! editor remembers besides the text and the cursor.

use avandar_tui_widgets::command::{KeyChord, Motion};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

pub mod buffer;

/// Which keys an editable document follows.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorStyle {
    /// Typing inserts. Commands are chords.
    #[default]
    Nano,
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

/// What a key asks of an editable document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditCommand {
    /// Move the cursor.
    Move(Motion),
    /// Insert a character.
    Type(char),
    /// Insert a line ending.
    BreakLine,
    /// Delete the character before the cursor, or the line ending there.
    DeleteBefore,
    /// Delete the character at the cursor, or the line ending there.
    DeleteAfter,
}

/// What an editable document has besides its text and its cursor.
#[derive(Clone)]
pub struct Editor {
    /// The mode.
    pub mode: EditorMode,
}

/// What `key` asks for. `None` for a release and for a key that is in no
/// table.
pub fn command_from_key(key: &KeyEvent) -> Option<EditCommand> {
    if key.kind == KeyEventKind::Release {
        return None;
    }
    typing_command_from_key(key)
}

/// What a key means wherever keys are text.
fn typing_command_from_key(key: &KeyEvent) -> Option<EditCommand> {
    if let Some(character) = typed_character(key) {
        return Some(EditCommand::Type(character));
    }
    // The kitty flags report Shift with keys it does not change.
    let command = match (key.code, key.modifiers.difference(KeyModifiers::SHIFT)) {
        (KeyCode::Enter, KeyModifiers::NONE) => EditCommand::BreakLine,
        (KeyCode::Backspace, KeyModifiers::NONE) => EditCommand::DeleteBefore,
        _ => return find_command(&TYPING_KEYS, key),
    };
    Some(command)
}

/// The other keys that mean the same in both styles while typing.
const TYPING_KEYS: [(KeyChord, EditCommand); 8] = [
    (KeyChord::plain(KeyCode::Tab), EditCommand::Type('\t')),
    (KeyChord::plain(KeyCode::Delete), EditCommand::DeleteAfter),
    (KeyChord::plain(KeyCode::Up), move_with(Motion::Up(1))),
    (KeyChord::plain(KeyCode::Down), move_with(Motion::Down(1))),
    (KeyChord::plain(KeyCode::Left), move_with(Motion::Left(1))),
    (KeyChord::plain(KeyCode::Right), move_with(Motion::Right(1))),
    (KeyChord::plain(KeyCode::Home), move_with(Motion::RowStart)),
    (KeyChord::plain(KeyCode::End), move_with(Motion::RowEnd)),
];

const fn move_with(motion: Motion) -> EditCommand {
    EditCommand::Move(motion)
}

/// The command `key` has in `bindings`.
fn find_command(bindings: &[(KeyChord, EditCommand)], key: &KeyEvent) -> Option<EditCommand> {
    bindings
        .iter()
        .find(|(chord, _)| chord.matches(key))
        .map(|(_, command)| *command)
}

/// The character `key` types. Windows reports `AltGr` as Ctrl and Alt.
fn typed_character(key: &KeyEvent) -> Option<char> {
    let KeyCode::Char(character) = key.code else {
        return None;
    };
    let alt_graph = KeyModifiers::CONTROL.union(KeyModifiers::ALT);
    let modifiers = key.modifiers.difference(KeyModifiers::SHIFT);
    let is_typed =
        modifiers.is_empty() || (modifiers == alt_graph && !character.is_ascii_alphanumeric());
    (is_typed && !character.is_control()).then_some(character)
}
```

Create `crates/avandar-tui-document/src/document/edit/buffer.rs`:

```rust
//! The text of a document under edits: its lines, each with its own ending.

use std::ops::Range;

use crate::document::logical_line::LogicalLine;
use crate::document::source::boundary_at_or_after;
use crate::document::{Document, DocumentPosition};

/// The mark some editors put before the first character of a file.
const BYTE_ORDER_MARK: char = '\u{feff}';

/// Which lines an edit replaced with which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineChange {
    /// The first line that differs.
    pub first_line: usize,
    /// How many lines went, from there on.
    pub num_removed: usize,
    /// How many came in their place.
    pub num_added: usize,
}

/// The lines of `text`, and where each starts when `text` starts at `offset`.
pub fn create_lines(text: &str, offset: usize) -> (Vec<usize>, Vec<LogicalLine>) {
    crate::document::source::split_lines(text)
        .map(|(start, line)| (offset + start, LogicalLine::from_plain_text(line)))
        .unzip()
}

/// The line that holds the byte at `offset`.
fn line_at(line_starts: &[usize], offset: usize) -> usize {
    line_starts
        .partition_point(|start| *start <= offset)
        .saturating_sub(1)
}

impl Document {
    /// This plain text with a line to type in after its last line ending.
    pub(crate) fn into_editable(mut self) -> Self {
        if let (Some(source), Some(line_starts)) = (&self.source, &mut self.line_starts)
            && is_last_line_missing(source)
        {
            self.lines.push(LogicalLine::from_plain_text(""));
            line_starts.push(source.len());
        }
        self
    }

    /// Replaces `range` of the source and splits the lines it touches again.
    /// Every other line keeps its rows.
    pub(crate) fn replace_range(&mut self, range: Range<usize>, text: &str) -> LineChange {
        let (Some(source), Some(line_starts)) = (&mut self.source, &mut self.line_starts) else {
            return LineChange::default();
        };
        let mut first_line = line_at(line_starts, range.start);
        // A line feed that comes to stand after a carriage return joins it.
        if source[..line_starts[first_line]].ends_with('\r') {
            first_line -= 1;
        }
        let end_line = line_at(line_starts, range.end) + 1;
        let has_last_line = end_line == line_starts.len();
        let start = line_starts[first_line];
        let old_end = line_starts.get(end_line).copied().unwrap_or(source.len());
        let to_new_offset = |offset: usize| offset - range.len() + text.len();
        let end = to_new_offset(old_end);
        for line_start in &mut line_starts[end_line..] {
            *line_start = to_new_offset(*line_start);
        }
        source.replace_range(range.clone(), text);
        let (mut new_starts, mut new_lines) = create_lines(&source[start..end], start);
        if has_last_line && is_last_line_missing(source) {
            new_starts.push(end);
            new_lines.push(LogicalLine::from_plain_text(""));
        }
        let change = LineChange {
            first_line,
            num_removed: end_line - first_line,
            num_added: new_lines.len(),
        };
        line_starts.splice(first_line..end_line, new_starts);
        self.lines.splice(first_line..end_line, new_lines);
        change
    }

    /// Where the text a person writes starts: after a byte order mark.
    pub(crate) fn text_start(&self) -> usize {
        self.source
            .as_ref()
            .filter(|source| source.starts_with(BYTE_ORDER_MARK))
            .map_or(0, |_| BYTE_ORDER_MARK.len_utf8())
    }

    /// The byte of the source a position names. 0 without a plain text.
    pub(crate) fn source_offset(&self, position: DocumentPosition) -> usize {
        let line_starts = self.line_starts.as_deref().unwrap_or_default();
        line_starts
            .get(position.line)
            .map_or(0, |line_start| line_start + position.offset)
    }

    /// The position at a byte of the source, or after the cluster it is in.
    pub(crate) fn position_at(&self, offset: usize) -> DocumentPosition {
        let line_starts = self.line_starts.as_deref().unwrap_or_default();
        let line = line_at(line_starts, offset);
        let line_start = line_starts.get(line).copied().unwrap_or_default();
        let text = self.line_text(line).unwrap_or_default();
        let offset = offset.saturating_sub(line_start).min(text.len());
        DocumentPosition {
            line,
            offset: boundary_at_or_after(text, offset),
        }
    }

    /// The bytes of the lines from `first_line` up to `end_line`, endings
    /// included.
    pub(crate) fn lines_range(&self, first_line: usize, end_line: usize) -> Range<usize> {
        let line_starts = self.line_starts.as_deref().unwrap_or_default();
        let length = self.source.as_ref().map_or(0, String::len);
        let start_of = |line: usize| line_starts.get(line).copied().unwrap_or(length);
        start_of(first_line)..start_of(end_line)
    }

    /// How a line that is split from `line` ends: like it, or like the nearest
    /// earlier line that has an ending, or with a line feed.
    pub(crate) fn line_break_at(&self, line: usize) -> &str {
        (0..=line)
            .rev()
            .map(|line| self.line_ending(line))
            .find(|ending| !ending.is_empty())
            .unwrap_or("\n")
    }

    fn line_ending(&self, line: usize) -> &str {
        let text_length = self.line_text(line).map_or(0, str::len);
        let range = self.lines_range(line, line + 1);
        self.source
            .as_ref()
            .and_then(|source| source.get(range.start + text_length..range.end))
            .unwrap_or_default()
    }
}

/// Whether nothing is drawn yet for the place after the last line ending.
fn is_last_line_missing(source: &str) -> bool {
    source.is_empty() || source.ends_with(['\n', '\r'])
}

#[cfg(test)]
mod tests;
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust

pub mod layout;
```

with:

```rust

pub mod edit;
pub mod layout;
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust

pub use motion::{DocumentMotion, DocumentOutcome};
```

with:

```rust

pub use edit::{EditorMode, EditorStyle};
pub use motion::{DocumentMotion, DocumentOutcome};
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust

    /// Every row by `rules`.
```

with:

```rust

    /// Whether every line is a piece of the source.
    pub(crate) const fn is_plain_text(&self) -> bool {
        self.line_starts.is_some()
    }

    /// One line, for the layout.
    pub(crate) fn line(&self, index: usize) -> Option<&LogicalLine> {
        self.lines.get(index)
    }

    /// Every row by `rules`.
```

In `crates/avandar-tui-document/src/document/settings.rs`, replace:

```rust
//! How a document view behaves.
```

with:

```rust
//! How a document view behaves.

use super::edit::EditorStyle;
```

In `crates/avandar-tui-document/src/document/settings.rs`, replace:

```rust
    /// Whether the view has a cursor. Without one, motions scroll.
    /// Default: `true`.
```

with:

```rust
    /// Whether the view has a cursor. Without one, motions scroll. An editable
    /// document always has one. Default: `true`.
```

In `crates/avandar-tui-document/src/document/settings.rs`, replace:

```rust
    pub preformatted_overflow: LineOverflow,
```

with:

```rust
    pub preformatted_overflow: LineOverflow,
    /// Whether keys and pastes may change the text. Only a document from
    /// [`Document::from_text`](crate::Document::from_text) can be edited.
    /// Default: `false`.
    pub is_editable: bool,
    /// The keys, when it is editable. Default: `Nano`.
    pub editor_style: EditorStyle,
```

In `crates/avandar-tui-document/src/document/settings.rs`, replace:

```rust
            preformatted_overflow: LineOverflow::Scroll,
```

with:

```rust
            preformatted_overflow: LineOverflow::Scroll,
            is_editable: false,
            editor_style: EditorStyle::Nano,
```

The ATK-37 implementation already imports `GraphemeCursor` and
`UnicodeSegmentation` in `source.rs`. Keep `snap_offset` there.

In `crates/avandar-tui-document/src/document/source.rs`, replace:

```rust

/// Where the last character of `text` starts, with what draws nothing after
```

with:

```rust

/// The start of the cluster before `offset`. 0 at the start.
pub fn boundary_before(text: &str, offset: usize) -> usize {
    GraphemeCursor::new(offset, text.len(), true)
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(0)
}

/// The end of the cluster at `offset`. The length of the text at its end.
pub fn boundary_after(text: &str, offset: usize) -> usize {
    GraphemeCursor::new(offset, text.len(), true)
        .next_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(text.len())
}

/// `offset`, or the end of the cluster it is inside of.
pub fn boundary_at_or_after(text: &str, offset: usize) -> usize {
    match GraphemeCursor::new(offset, text.len(), true).is_boundary(text, 0) {
        Ok(true) => offset,
        _ => boundary_after(text, offset),
    }
}

/// Where the last character of `text` starts, with what draws nothing after
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
    DocumentSettings, DocumentState, DocumentView, LineOverflow,
```

with:

```rust
    DocumentSettings, DocumentState, DocumentView, EditorMode, EditorStyle, LineOverflow,
```

- [ ] **Step 4: Write where a cursor may stand**

Reading stands on what is drawn. Typing also stands after the last character of a
row and goes over line endings. For that the rows of an editable text are one
cell narrower than the view. The third stance, for vim's commands, stays unused
until Task 4.

The editing motions use the private landing helpers in `cursor.rs`.
Keep them in its child module. Re-export the stance alongside the cursor.

In `crates/avandar-tui-document/src/document/motion/mod.rs`, replace:

```rust
pub use cursor::{Cursor, CursorSpace, cursor_cell};
```

with:

```rust
pub use cursor::{Cursor, CursorSpace, CursorStance, cursor_cell};
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
use crate::row_window::rows_of_line;
```

with:

```rust
use crate::row_window::rows_of_line;

mod editing;
```

In `crates/avandar-tui-document/src/document/motion/keys.rs`, replace:

```rust
    Consumed,
```

with:

```rust
    Consumed,
    /// The text changed.
    Edited,
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust

/// What a cursor moves in: a document and its rows in a view.
```

with:

```rust

/// Where a cursor may stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorStance {
    /// On what is drawn, and after the last character of a line.
    Reading,
    /// Between the characters of an editable text, line ends included.
    Typing,
    /// On the characters of an editable text.
    Commanding,
}

/// What a cursor moves in: a document and its rows in a view.
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
    pub size: Size,
```

with:

```rust
    pub size: Size,
    /// Where the cursor may stand.
    pub stance: CursorStance,
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
    pub fn land(self, cursor: Cursor, motion: DocumentMotion) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position, self.size.width) else {
```

with:

```rust
    pub fn land(self, cursor: Cursor, motion: DocumentMotion) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position, self.size.width, self.stance) else {
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
    pub fn carry_into(self, cursor: Cursor, first: usize, end: usize) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position, self.size.width) else {
```

with:

```rust
    pub fn carry_into(self, cursor: Cursor, first: usize, end: usize) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position, self.size.width, self.stance) else {
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
    /// The character of `row` at `column`, or the nearest one.
    fn land_in_row(self, row: usize, column: u32, direction: Direction) -> Cursor {
        let row = &self.rows[row];
```

with:

```rust
    /// The place drawn at `cell`, or the nearest one.
    pub fn land_at(self, cell: DocumentCell) -> Option<Cursor> {
        let last_row = self.rows.len().checked_sub(1)?;
        Some(self.land_near(cell.row.min(last_row), Direction::Down, cell.column))
    }

    /// The character of `row` at `column`, or the nearest one. While typing,
    /// the place after the last character is one too.
    fn land_in_row(self, row: usize, column: u32, direction: Direction) -> Cursor {
        let row = &self.rows[row];
        if self.stance == CursorStance::Typing
            && column >= row.num_cells()
            && let Some(offset) = place_after(row)
        {
            return create_cursor(row, offset);
        }
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
        let offset = end.map_or(start, |end| last_character_start(&text[..end]));
```

with:

```rust
        let offset = match self.stance {
            CursorStance::Typing => text.len(),
            CursorStance::Reading | CursorStance::Commanding => {
                end.map_or(start, |end| last_character_start(&text[..end]))
            }
        };
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
/// The cell a cursor at `position` is drawn on. A place on whitespace that a
/// wrap dropped is shown on the row after it. A place on a line without rows
```

with:

```rust
/// The place after the last character of a plain-text row. `None` when that is
/// the first character of the next row.
fn place_after(row: &DocumentRow) -> Option<usize> {
    if row.is_wrapped() {
        let end = row.source_range().end;
        (end < row.next_start()).then_some(end)
    } else {
        Some(row.next_start())
    }
}

/// The cell a cursor at `position` is drawn on. A place on whitespace that a
/// wrap dropped is shown on the row after it when reading and at the end of
/// the preceding row when editing. A place on a line without rows
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
    width: u16,
) -> Option<DocumentCell> {
```

with:

```rust
    width: u16,
    stance: CursorStance,
) -> Option<DocumentCell> {
```

In `crates/avandar-tui-document/src/document/motion/cursor.rs`, replace:

```rust
        .find(|index| position.offset < rows[*index].source_range().end)
```

with:

```rust
        .find(|index| {
            let end = match stance {
                CursorStance::Reading => rows[*index].source_range().end,
                CursorStance::Typing | CursorStance::Commanding => rows[*index].next_start(),
            };
            position.offset < end
        })
```

Create `crates/avandar-tui-document/src/document/motion/cursor/editing.rs`:

```rust
//! Where motions lead in an editable document: they go through the text, not
//! only over what is drawn, and typing has places after the last character.

use avandar_tui_widgets::command::Motion;

use super::{Cursor, CursorSpace, CursorStance, Direction, DocumentMotion, cursor_cell};
use crate::document::DocumentPosition;
use crate::document::source::{boundary_after, boundary_before};

impl CursorSpace<'_> {
    /// Where `motion` puts the cursor of an editable document.
    pub fn land_editing(self, cursor: Cursor, motion: Motion) -> Cursor {
        let landed = match motion {
            Motion::Up(count) => self.land(cursor, DocumentMotion::Up(count)),
            Motion::Down(count) => self.land(cursor, DocumentMotion::Down(count)),
            Motion::Left(count) => self.step(cursor, count, Self::position_before),
            Motion::Right(count) => self.step(cursor, count, Self::position_after),
            Motion::WordForward(count) => self.land(cursor, DocumentMotion::WordForward(count)),
            Motion::WordBack(count) => self.land(cursor, DocumentMotion::WordBack(count)),
            Motion::RowStart => self.land(cursor, DocumentMotion::RowStart),
            Motion::RowEnd => self.land(cursor, DocumentMotion::RowEnd),
            Motion::HalfPageUp(count) => self.turn_pages(cursor, count, true, Direction::Up),
            Motion::HalfPageDown(count) => self.turn_pages(cursor, count, true, Direction::Down),
            Motion::PageUp(count) => self.turn_pages(cursor, count, false, Direction::Up),
            Motion::PageDown(count) => self.turn_pages(cursor, count, false, Direction::Down),
            Motion::Start => self.land(cursor, DocumentMotion::Start),
            Motion::End if self.stance == CursorStance::Typing => at(self.end_of_text()),
            Motion::End => self.land(cursor, DocumentMotion::End),
            // No key of a style asks for the others.
            _ => cursor,
        };
        self.settle(landed)
    }

    /// `cursor` at a place where one can stand: after a byte order mark, and
    /// for commands on a character, unless the line has none.
    pub fn settle(self, mut cursor: Cursor) -> Cursor {
        let position = &mut cursor.position;
        if position.line == 0 {
            position.offset = position.offset.max(self.document.text_start());
        }
        let text = self.document.line_text(position.line).unwrap_or_default();
        position.offset = crate::document::source::boundary_at_or_after(text, position.offset);
        let is_after_last = position.offset > 0 && position.offset == text.len();
        if self.stance == CursorStance::Commanding && is_after_last {
            position.offset = boundary_before(text, text.len());
        }
        cursor
    }

    /// The place one character back, over a line ending while typing.
    pub fn position_before(self, position: DocumentPosition) -> Option<DocumentPosition> {
        let text = self.document.line_text(position.line)?;
        if position.offset > 0 {
            let offset = boundary_before(text, position.offset);
            return Some(DocumentPosition { offset, ..position });
        }
        if self.stance == CursorStance::Commanding {
            return None;
        }
        let line = position.line.checked_sub(1)?;
        let offset = self.document.line_text(line)?.len();
        Some(DocumentPosition { line, offset })
    }

    /// The place one character on, over a line ending while typing.
    pub fn position_after(self, position: DocumentPosition) -> Option<DocumentPosition> {
        let text = self.document.line_text(position.line)?;
        if position.offset < text.len() {
            let offset = boundary_after(text, position.offset);
            return Some(DocumentPosition { offset, ..position });
        }
        let line = position.line + 1;
        let is_there = self.stance == CursorStance::Typing && line < self.document.num_lines();
        is_there.then_some(DocumentPosition { line, offset: 0 })
    }

    /// Takes `count` steps, or as many as there are.
    fn step(
        self,
        cursor: Cursor,
        count: u16,
        find_step: impl Fn(Self, DocumentPosition) -> Option<DocumentPosition>,
    ) -> Cursor {
        let mut position = cursor.position;
        for _ in 0..count {
            let Some(landed) = find_step(self, position) else {
                break;
            };
            position = landed;
        }
        at(position)
    }

    fn turn_pages(self, cursor: Cursor, count: u16, is_half: bool, direction: Direction) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position, self.size.width, self.stance) else {
            return cursor;
        };
        let height = self.size.height;
        let page = if is_half {
            super::half_page(height)
        } else {
            height
        };
        self.land_on_page(cursor, cell, page.saturating_mul(count), direction)
    }

    fn end_of_text(self) -> DocumentPosition {
        let line = self.document.num_lines().saturating_sub(1);
        DocumentPosition {
            line,
            offset: self.document.line_text(line).map_or(0, str::len),
        }
    }
}

/// A cursor at `position`, in the column that is there.
const fn at(position: DocumentPosition) -> Cursor {
    Cursor {
        position,
        chosen_column: None,
    }
}
```

- [ ] **Step 5: Write the edits**

An edit gives its rows to `RowWindow::replace_lines`, which counts the lines after
them again and lays out nothing else.

In `crates/avandar-tui-document/src/row_window.rs`, replace:

```rust

use crate::document::{DocumentCell, DocumentPosition, DocumentRow};
```

with:

```rust

use crate::document::edit::buffer::LineChange;
use crate::document::{DocumentCell, DocumentPosition, DocumentRow};
```

In `crates/avandar-tui-document/src/row_window.rs`, replace:

```rust
        self.rows.extend(rows);
```

with:

```rust
        self.rows.extend(rows);
    }

    /// Draws `rows` for the lines of `change`, and counts the lines after them
    /// again. The view stays where it is.
    pub fn replace_lines(&mut self, change: LineChange, rows: Vec<DocumentRow>) {
        let old_end = change.first_line + change.num_removed;
        let new_end = change.first_line + change.num_added;
        let start = rows_of_line(&self.rows, change.first_line).start;
        let end = rows_of_line(&self.rows, old_end).start;
        let rows_after = start + rows.len();
        self.rows.splice(start..end, rows);
        if new_end != old_end {
            for row in &mut self.rows[rows_after..] {
                row.move_to_line(row.document_line() - old_end + new_end);
            }
        }
        self.widest_row = widest_of(&self.rows);
        self.wanted_row = self.wanted_row.min(self.rows.len().saturating_sub(1));
        self.anchor = self.anchor_of(self.wanted_row);
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
use super::layout::LayoutRules;
use super::motion::{
    Cursor, CursorSpace, DocumentMotion, DocumentOutcome, cursor_cell, half_page, motion_from_key,
```

with:

```rust
use super::edit::{Editor, EditorMode};
use super::layout::LayoutRules;
use super::motion::{
    Cursor, CursorSpace, CursorStance, DocumentMotion, DocumentOutcome, cursor_cell, half_page,
    motion_from_key,
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust

#[cfg(test)]
```

with:

```rust

use editing::{start_editing, to_command_motion};

mod editing;
#[cfg(test)]
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
/// A document being read: its content, cursor and scroll position. `Debug`
/// shows counts and positions and no text.
```

with:

```rust
/// A document being read, or edited: its content, cursor and scroll position.
/// `Debug` shows counts and positions and no text.
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    #[cfg(test)]
    num_layouts: usize,
```

with:

```rust
    /// What editing needs besides the text. `None` when it is read-only.
    editor: Option<Editor>,
    #[cfg(test)]
    num_layouts: usize,
    #[cfg(test)]
    num_lines_laid_out: usize,
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    pub fn new(document: Document, settings: DocumentSettings) -> Self {
        Self {
```

with:

```rust
    pub fn new(document: Document, mut settings: DocumentSettings) -> Self {
        let (document, editor) = start_editing(document, &settings);
        settings.has_cursor |= editor.is_some();
        let mut state = Self {
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
            #[cfg(test)]
            num_layouts: 0,
            #[cfg(test)]
            num_copies: std::cell::Cell::new(0),
        }
    }

    /// What is being shown.
```

with:

```rust
            editor,
            #[cfg(test)]
            num_layouts: 0,
            #[cfg(test)]
            num_lines_laid_out: 0,
            #[cfg(test)]
            num_copies: std::cell::Cell::new(0),
        };
        state.place_cursor(Cursor::default());
        state
    }

    /// What is being shown. An editable text that is empty or ends with a line
    /// ending has one empty line more, to type in.
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
        self.document = document;
        self.cursor.position = self.document.clamp_position(self.cursor.position);
```

with:

```rust
        (self.document, self.editor) = start_editing(document, &self.settings);
        let position = self.document.clamp_position(self.cursor.position);
        self.place_cursor(Cursor {
            position,
            ..self.cursor
        });
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
            let rules = LayoutRules {
                width: if has_cells { size.width } else { 0 },
                theme,
                settings: &self.settings,
            };
```

with:

```rust
            let width = if has_cells { size.width } else { 0 };
            let rules = layout_rules(width, theme, &self.settings, self.editor.is_some());
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
        cursor_cell(self.window.rows(), self.cursor()?, self.window.size().width)
```

with:

```rust
        cursor_cell(self.window.rows(), self.cursor()?, self.window.size().width, self.stance())
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
        self.cursor = self.cursor_space().land(self.cursor, motion);
        self.is_reveal_due = true;
```

with:

```rust
        self.place_cursor(self.land(motion));
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// Handles the arrows, Page Up, Page Down, Home and End, the last two with
    /// Ctrl too, and ignores every other key. Without a cursor Left and Right
    /// are ignored as well.
    pub fn handle_key(&mut self, key: &KeyEvent) -> DocumentOutcome {
```

with:

```rust
    /// Handles a key.
    ///
    /// A document that is read-only takes the arrows, Page Up, Page Down, Home
    /// and End, the last two with Ctrl too, and ignores every other key.
    /// Without a cursor Left and Right are ignored as well. An editable one
    /// takes the keys of its [`EditorStyle`](crate::EditorStyle).
    pub fn handle_key(&mut self, key: &KeyEvent) -> DocumentOutcome {
        if self.editor.is_some() {
            return self.handle_editor_key(key);
        }
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
            self.cursor = self.cursor_space().carry_into(self.cursor, first, end);
```

with:

```rust
            let cursor = self.cursor_space().carry_into(self.cursor, first, end);
            if cursor != self.cursor {
                self.place_cursor(cursor);
            }
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    fn cursor_space(&self) -> CursorSpace<'_> {
```

with:

```rust
    /// Where `motion` puts the cursor.
    fn land(&self, motion: DocumentMotion) -> Cursor {
        let space = self.cursor_space();
        if self.editor.is_some() {
            space.land_editing(self.cursor, to_command_motion(motion))
        } else {
            space.land(self.cursor, motion)
        }
    }

    /// Where the cursor may stand.
    fn stance(&self) -> CursorStance {
        match self.mode() {
            None => CursorStance::Reading,
            Some(EditorMode::Insert) => CursorStance::Typing,
            Some(EditorMode::Normal) => CursorStance::Commanding,
        }
    }

    fn cursor_space(&self) -> CursorSpace<'_> {
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
            size: self.window.size(),
        }
```

with:

```rust
            size: self.window.size(),
            stance: self.stance(),
        }
    }
}

/// How a view of `width` is laid out. An editable text leaves the last column
/// free, so that the place after the last character of a row is in view.
fn layout_rules<'a>(
    width: u16,
    theme: &'a Theme,
    settings: &'a DocumentSettings,
    is_editable: bool,
) -> LayoutRules<'a> {
    // A character that is two cells wide still fits.
    let has_free_column = is_editable && width > 2;
    LayoutRules {
        width: width - u16::from(has_free_column),
        theme,
        settings,
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
            .field("cursor", &self.cursor())
```

with:

```rust
            .field("cursor", &self.cursor())
            .field("mode", &self.mode())
```

Create `crates/avandar-tui-document/src/document/state/editing.rs`:

```rust
//! Changing the text of a document that is being read.

use std::borrow::Cow;
use std::ops::Range;

use avandar_tui_widgets::command::Motion;
use crossterm::event::KeyEvent;

use super::{DocumentState, layout_rules};
use crate::document::edit::buffer::LineChange;
use crate::document::edit::{Editor, command_from_key};
use crate::document::layout::lay_out_line;
use crate::document::motion::Cursor;
use crate::document::{
    Document, DocumentCell, DocumentMotion, DocumentOutcome, DocumentPosition, DocumentSettings,
    EditorMode,
};

mod commands;

/// `document` with an editor, when `settings` ask for one and it is a plain
/// text.
pub(super) fn start_editing(
    document: Document,
    settings: &DocumentSettings,
) -> (Document, Option<Editor>) {
    if !settings.is_editable || !document.is_plain_text() {
        return (document, None);
    }
    let editor = Editor {
        mode: EditorMode::Insert,
    };
    (document.into_editable(), Some(editor))
}

impl DocumentState {
    /// The whole text, with its own line endings. `None` for a document from
    /// [`Document::from_lines`], which has none.
    #[must_use]
    pub fn text(&self) -> Option<Cow<'_, str>> {
        self.document.source().map(Cow::Borrowed)
    }

    /// The mode. `None` when the document is read-only.
    #[must_use]
    pub fn mode(&self) -> Option<EditorMode> {
        self.editor.as_ref().map(|editor| editor.mode)
    }

    /// Moves the cursor to `cell` of the last layout, or to the nearest place,
    /// for a click. `Ignored` without a cursor.
    pub fn move_cursor_to(&mut self, cell: DocumentCell) -> DocumentOutcome {
        if !self.settings.has_cursor {
            return DocumentOutcome::Ignored;
        }
        if let Some(cursor) = self.cursor_space().land_at(cell) {
            self.place_cursor(cursor);
        }
        DocumentOutcome::Consumed
    }

    /// A key of an editable document.
    pub(super) fn handle_editor_key(&mut self, key: &KeyEvent) -> DocumentOutcome {
        command_from_key(key).map_or(DocumentOutcome::Ignored, |command| self.perform(command))
    }

    /// Moves the cursor of an editable document.
    pub(super) fn move_by(&mut self, motion: Motion) -> DocumentOutcome {
        let cursor = self.cursor_space().land_editing(self.cursor, motion);
        self.place_cursor(cursor);
        DocumentOutcome::Consumed
    }

    /// Puts the cursor at `cursor`, or at the nearest place it may stand.
    pub(super) fn place_cursor(&mut self, cursor: Cursor) {
        self.cursor = if self.editor.is_some() {
            self.cursor_space().settle(cursor)
        } else {
            cursor
        };
        self.is_reveal_due = true;
    }

    fn set_cursor_position(&mut self, position: DocumentPosition) {
        self.place_cursor(Cursor {
            position,
            chosen_column: None,
        });
    }

    /// Puts the cursor at a byte of the source.
    fn put_cursor_at(&mut self, offset: usize) {
        self.set_cursor_position(self.document.position_at(offset));
    }

    fn insert(&mut self, text: &str) -> DocumentOutcome {
        let offset = self.document.source_offset(self.cursor.position);
        self.edit(offset..offset, text)
    }

    fn delete_between(
        &mut self,
        start: DocumentPosition,
        end: DocumentPosition,
    ) -> DocumentOutcome {
        let start = self.document.source_offset(start);
        let end = self.document.source_offset(end);
        self.edit(start..end, "")
    }

    /// Replaces a range of the source and puts the cursor after the new text.
    /// A byte order mark stays where it is.
    fn edit(&mut self, range: Range<usize>, text: &str) -> DocumentOutcome {
        let start = range.start.max(self.document.text_start());
        let range = start..range.end.max(start);
        if range.is_empty() && text.is_empty() {
            return DocumentOutcome::Consumed;
        }
        self.replace_text(range, text);
        self.put_cursor_at(start + text.len());
        DocumentOutcome::Edited
    }

    /// Replaces a range of the source and lays out the lines it touched.
    fn replace_text(&mut self, range: Range<usize>, text: &str) {
        let change = self.document.replace_range(range, text);
        self.lay_out_lines(change);
    }

    /// Draws the lines of `change`. The others keep their rows.
    fn lay_out_lines(&mut self, change: LineChange) {
        let Some((width, theme)) = self.layout_key else {
            return;
        };
        let rules = layout_rules(width, &theme, &self.settings, self.editor.is_some());
        let lines = change.first_line..change.first_line + change.num_added;
        let rows = lines
            .filter_map(|index| Some(lay_out_line(self.document.line(index)?, index, rules)))
            .flatten()
            .collect();
        self.window.replace_lines(change, rows);
        #[cfg(test)]
        {
            self.num_lines_laid_out += change.num_added;
        }
    }
}

/// The same motion in the words of `command`.
pub(super) const fn to_command_motion(motion: DocumentMotion) -> Motion {
    match motion {
        DocumentMotion::Up(count) => Motion::Up(count),
        DocumentMotion::Down(count) => Motion::Down(count),
        DocumentMotion::Left(count) => Motion::Left(count),
        DocumentMotion::Right(count) => Motion::Right(count),
        DocumentMotion::WordForward(count) => Motion::WordForward(count),
        DocumentMotion::WordBack(count) => Motion::WordBack(count),
        DocumentMotion::HalfPageUp => Motion::HalfPageUp(1),
        DocumentMotion::HalfPageDown => Motion::HalfPageDown(1),
        DocumentMotion::PageUp => Motion::PageUp(1),
        DocumentMotion::PageDown => Motion::PageDown(1),
        DocumentMotion::Start => Motion::Start,
        DocumentMotion::End => Motion::End,
        DocumentMotion::RowStart => Motion::RowStart,
        DocumentMotion::RowEnd => Motion::RowEnd,
    }
}
```

Create `crates/avandar-tui-document/src/document/state/editing/commands.rs`:

```rust
//! What each command does to the text and the cursor.

use crate::document::edit::EditCommand;
use crate::document::{DocumentOutcome, DocumentState};

impl DocumentState {
    /// Does what a key asked for.
    pub(super) fn perform(&mut self, command: EditCommand) -> DocumentOutcome {
        let position = self.cursor.position;
        match command {
            EditCommand::Move(motion) => self.move_by(motion),
            EditCommand::Type(character) => self.insert(character.encode_utf8(&mut [0; 4])),
            EditCommand::BreakLine => {
                let line_break = self.document.line_break_at(position.line).to_owned();
                self.insert(&line_break)
            }
            EditCommand::DeleteBefore => {
                let start = self.cursor_space().position_before(position);
                self.delete_between(start.unwrap_or(position), position)
            }
            EditCommand::DeleteAfter => {
                let end = self.cursor_space().position_after(position);
                self.delete_between(position, end.unwrap_or(position))
            }
        }
    }
}
```

- [ ] **Step 6: Run the tests again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS. New are 13 in `editing`, 12 in
`editing_motions`, 8 in the crate and 1 in `settings`.

- [ ] **Step 7: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): type and delete in a plain text"
```

### Task 2: Undo, pastes and what was saved

**Files:**

- Create: `src/document/edit/history.rs`
- Change: `src/document/edit/mod.rs`, `src/document/settings.rs`, `src/document/motion/keys.rs`,
  `src/document/state.rs`, `src/document/state/editing.rs`,
  `src/document/state/editing/commands.rs`
- Test: `src/document/edit/history/tests.rs`, `src/document/state/tests.rs`,
  `tests/editing_steps.rs`, `tests/redaction.rs`, `tests/settings.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/editing_steps.rs`:

```rust
//! Undo, redo, what counts as changed, and pastes.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, EditorStyle,
};
use common::{create_editor, create_view, press_all, text_with_cursor};

const NANO: EditorStyle = EditorStyle::Nano;

/// Takes every step back, and returns the text after each.
fn undo_all(state: &mut DocumentState) -> Vec<String> {
    let mut texts = Vec::new();
    while state.undo() == DocumentOutcome::Edited {
        texts.push(text_with_cursor(state));
    }
    texts
}

#[test]
fn a_run_of_typing_and_a_run_of_deleting_are_a_step_each() {
    let mut state = create_editor("end", NANO, 20, 5);
    press_all(&mut state, "a b Enter c Backspace Backspace d");
    assert_eq!(text_with_cursor(&state), "abd|end");
    let texts = ["ab|end", "ab\nc|end", "|end"];
    assert_eq!(undo_all(&mut state), texts);
}

#[test]
fn a_motion_ends_a_step() {
    let mut state = create_editor("", NANO, 20, 5);
    press_all(&mut state, "a b Left Right c");
    assert_eq!(undo_all(&mut state), ["ab|", "|"]);
    press_all(&mut state, "a");
    let _ = state.apply(DocumentMotion::RowEnd);
    press_all(&mut state, "b");
    let _ = state.move_cursor_to(common::cell(0, 2));
    press_all(&mut state, "c");
    assert_eq!(undo_all(&mut state).len(), 3);
}

#[test]
fn redo_repeats_what_was_taken_back() {
    let mut state = create_editor("one", NANO, 20, 5);
    press_all(&mut state, "End x Enter Left Backspace");
    assert_eq!(state.redo(), DocumentOutcome::Ignored);
    let edited = text_with_cursor(&state);
    assert_eq!(undo_all(&mut state).len(), 2);
    assert_eq!(state.redo(), DocumentOutcome::Edited);
    assert_eq!(text_with_cursor(&state), "onex\n|");
    assert_eq!(state.redo(), DocumentOutcome::Edited);
    assert_eq!(text_with_cursor(&state), edited);
    assert_eq!(state.redo(), DocumentOutcome::Ignored);
    assert_eq!(state.undo(), DocumentOutcome::Edited);
    press_all(&mut state, "y");
    assert_eq!(state.redo(), DocumentOutcome::Ignored);
}

#[test]
fn undo_brings_back_a_whole_family() {
    let text = format!("a{}\r\n", common::FAMILY);
    let mut state = create_editor(&text, NANO, 20, 5);
    press_all(&mut state, "End Backspace Backspace");
    assert_eq!(state.text().unwrap(), "\r\n");
    assert_eq!(state.undo(), DocumentOutcome::Edited);
    assert_eq!(state.text().unwrap(), text);
}

#[test]
fn only_so_many_steps_are_kept() {
    let mut settings = DocumentSettings::default();
    settings.is_editable = true;
    settings.max_undo_steps = 2;
    let mut state = DocumentState::new(Document::from_text(""), settings);
    for text in ["a", "b", "c"] {
        assert_eq!(state.handle_paste(text), DocumentOutcome::Edited);
    }
    assert_eq!(undo_all(&mut state), ["ab|", "a|"]);
}

#[test]
fn dirty_means_different_from_what_was_saved() {
    let mut state = create_editor("one", NANO, 20, 5);
    assert!(!state.is_dirty());
    press_all(&mut state, "x");
    assert!(state.is_dirty());
    press_all(&mut state, "Backspace");
    assert!(!state.is_dirty());
    press_all(&mut state, "x");
    state.mark_saved();
    assert!(!state.is_dirty());
    press_all(&mut state, "y");
    assert!(state.is_dirty());
    // Saving ends a step, so undo leads back to what was saved.
    assert_eq!(state.undo(), DocumentOutcome::Edited);
    assert_eq!(state.text().unwrap(), "xone");
    assert!(!state.is_dirty());
    assert_eq!(state.undo(), DocumentOutcome::Edited);
    assert!(state.is_dirty());
}

#[test]
fn a_paste_is_text_and_one_step() {
    let mut state = create_editor("a\r\nb", NANO, 20, 5);
    press_all(&mut state, "x");
    let pasted = "1\n2\r\n3\r4\t\u{1b}[31m\0";
    assert_eq!(state.handle_paste(pasted), DocumentOutcome::Edited);
    let text = "x1\r\n2\r\n3\r\n4\t[31m|a\r\nb";
    assert_eq!(text_with_cursor(&state), text);
    press_all(&mut state, "y");
    let texts = [text, "x|a\r\nb", "|a\r\nb"];
    assert_eq!(undo_all(&mut state), texts);
    assert_eq!(state.handle_paste("\0"), DocumentOutcome::Consumed);
    assert!(!state.is_dirty());
}

#[test]
fn a_read_only_document_takes_no_paste_and_has_no_steps() {
    let mut state = create_view(Document::from_text("one"), 20, 5);
    assert_eq!(state.handle_paste("two"), DocumentOutcome::Ignored);
    assert_eq!(state.undo(), DocumentOutcome::Ignored);
    assert_eq!(state.redo(), DocumentOutcome::Ignored);
    state.mark_saved();
    assert!(!state.is_dirty());
    assert_eq!(state.text().unwrap(), "one");
}

#[test]
fn another_document_starts_over() {
    let mut state = create_editor("one\ntwo", NANO, 20, 5);
    press_all(&mut state, "Down x");
    assert!(state.is_dirty());
    state.replace_document(Document::from_text("other"));
    assert!(!state.is_dirty());
    assert_eq!(state.undo(), DocumentOutcome::Ignored);
    press_all(&mut state, "Home x");
    assert_eq!(text_with_cursor(&state), "x|other");
}
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    LogSettings, LogState, LogTail, Opener, PathStyle, Platform, RevealAction, TailSettings,
    Target, TmuxWindowOpener,
```

with:

```rust
    EditorStyle, LogSettings, LogState, LogTail, Opener, PathStyle, Platform, RevealAction,
    TailSettings, Target, TmuxWindowOpener,
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    ));
```

with:

```rust
    ));
}

#[test]
fn an_edited_document_shows_no_text() {
    let mut state = common::create_editor("a\n", EditorStyle::Nano, 20, 5);
    assert_eq!(state.handle_paste(MARKER), DocumentOutcome::Edited);
    common::press_all(&mut state, "Backspace");
    assert_eq!(state.undo(), DocumentOutcome::Edited);
    assert_no_marker(&state);
    assert_no_marker(&state.document().clone());
```

In `crates/avandar-tui-document/tests/settings.rs`, replace:

```rust
    settings.is_editable = true;
```

with:

```rust
    assert_eq!(settings.max_undo_steps, 1_000);
    settings.is_editable = true;
    settings.max_undo_steps = 5;
```

Create `crates/avandar-tui-document/src/document/edit/history/tests.rs`:

```rust
//! Which edits are one step.

use super::{History, Run, Step};

fn insert(start: usize, text: &str) -> Step {
    Step {
        start,
        removed: String::new(),
        inserted: text.to_owned(),
        cursor_before: start,
        cursor_after: start + text.len(),
    }
}

fn delete(start: usize, text: &str, cursor_before: usize) -> Step {
    Step {
        start,
        removed: text.to_owned(),
        inserted: String::new(),
        cursor_before,
        cursor_after: start,
    }
}

/// The steps from the last to the first.
fn take_all(history: &mut History) -> Vec<(usize, String, String)> {
    std::iter::from_fn(|| history.undo())
        .map(|step| (step.start, step.removed, step.inserted))
        .collect()
}

#[test]
fn typing_in_a_row_is_one_step() {
    let mut history = History::new(10);
    for (offset, text) in ["a", "\n", "b"].into_iter().enumerate() {
        history.record(insert(offset, text), Some(Run::Typing));
    }
    // Typing before a line break that was typed just now, as after vim's `O`.
    history.record(insert(1, "c"), Some(Run::Typing));
    let step = history.undo().unwrap();
    assert_eq!((step.start, step.inserted.as_str()), (0, "ac\nb"));
    assert_eq!((step.cursor_before, step.cursor_after), (0, 2));
    assert!(history.undo().is_none());
}

#[test]
fn deleting_in_both_directions_is_one_step() {
    let mut history = History::new(10);
    history.record(delete(3, "d", 4), Some(Run::Deleting));
    history.record(delete(2, "c", 3), Some(Run::Deleting));
    history.record(delete(2, "e", 2), Some(Run::Deleting));
    let step = history.undo().unwrap();
    assert_eq!((step.start, step.removed.as_str()), (2, "cde"));
    assert_eq!((step.cursor_before, step.cursor_after), (4, 2));
}

#[test]
fn another_kind_another_place_or_a_motion_starts_a_step() {
    let mut history = History::new(10);
    history.record(insert(0, "a"), Some(Run::Typing));
    history.record(delete(0, "a", 1), Some(Run::Deleting));
    history.record(insert(0, "b"), Some(Run::Typing));
    history.record(insert(9, "c"), Some(Run::Typing));
    history.end_run();
    history.record(insert(10, "d"), Some(Run::Typing));
    history.record(insert(11, "paste"), None);
    history.record(insert(16, "e"), Some(Run::Typing));
    assert_eq!(take_all(&mut history).len(), 7);
}

#[test]
fn an_edit_forgets_the_steps_that_were_taken_back() {
    let mut history = History::new(10);
    history.record(insert(0, "a"), None);
    let undone = history.undo().unwrap();
    let redone = history.redo().unwrap();
    assert!(undone == redone);
    assert!(history.undo().is_some());
    history.record(insert(0, "b"), None);
    assert!(history.redo().is_none());
}

#[test]
fn the_oldest_step_goes_first() {
    let mut history = History::new(2);
    for text in ["a", "b", "c"] {
        history.record(insert(0, text), None);
    }
    let texts: Vec<String> = take_all(&mut history)
        .into_iter()
        .map(|(_, _, inserted)| inserted)
        .collect();
    assert_eq!(texts, ["c", "b"]);
    let mut history = History::new(0);
    history.record(insert(0, "a"), Some(Run::Typing));
    history.record(insert(1, "b"), Some(Run::Typing));
    assert!(history.undo().is_none());
}
```

In `crates/avandar-tui-document/src/document/state/tests.rs`, replace:

```rust
        assert!(state.rows() == new_state.rows(), "{:?}", state.text());
```

with:

```rust
        assert!(state.rows() == new_state.rows(), "{:?}", state.text());
        assert_eq!(state.is_dirty(), state.text() != Some(SAVED.into()));
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test editing_steps`

Expected: FAIL, does not compile: "no method named `undo` found for struct
`DocumentState`", and the same for `redo`, `handle_paste`, `is_dirty` and
`mark_saved`.

- [ ] **Step 3: Write the steps**

A step is the replaced range: what was there, what is there now, and the cursor
before and after. An edit of the same kind right next to the last one joins its
step. Every way the cursor moves goes through `place_cursor`, which ends the run,
so no clock is needed. Dirty compares the texts, which is why undoing makes a
document clean again.

Extend `DocumentOutcome` when `handle_paste` arrives in this task.

In `crates/avandar-tui-document/src/document/motion/keys.rs`, replace:

```rust
/// What a document did with a key or a motion.
```

with:

```rust
/// What a document did with a key, a motion or a paste.
```

Create `crates/avandar-tui-document/src/document/edit/history.rs`:

```rust
//! Undo steps.

use std::collections::VecDeque;

/// One step of undo: a piece of the source that was replaced.
#[derive(Clone, PartialEq, Eq)]
pub struct Step {
    /// The first byte that changed.
    pub start: usize,
    /// What was there.
    pub removed: String,
    /// What is there now.
    pub inserted: String,
    /// The cursor's byte before the step, and after it.
    pub cursor_before: usize,
    /// See `cursor_before`.
    pub cursor_after: usize,
}

/// Edits of one kind in a row, with no motion between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// Characters and line breaks. All of them are one step.
    Typing,
    /// Single characters. All of them are one step.
    Deleting,
}

/// The steps that can be taken back, and those that were.
#[derive(Clone)]
pub struct History {
    steps: VecDeque<Step>,
    undone_steps: Vec<Step>,
    max_steps: usize,
    run: Option<Run>,
}

impl History {
    /// No steps yet, and at most `max_steps` at any time.
    pub const fn new(max_steps: usize) -> Self {
        Self {
            steps: VecDeque::new(),
            undone_steps: Vec::new(),
            max_steps,
            run: None,
        }
    }

    /// Makes the next edit a step of its own.
    pub const fn end_run(&mut self) {
        self.run = None;
    }

    /// Keeps `step`, as part of the last one when `run` goes on. Steps that
    /// were taken back are gone. The oldest step goes when there are too many.
    pub fn record(&mut self, step: Step, run: Option<Run>) {
        self.undone_steps.clear();
        let is_same_run = run.is_some() && run == self.run;
        self.run = run;
        let last = self.steps.back_mut().filter(|_| is_same_run);
        let Some(step) = extend_step(last, step, run) else {
            return;
        };
        self.steps.push_back(step);
        if self.steps.len() > self.max_steps {
            self.steps.pop_front();
        }
    }

    /// The step to take back now.
    pub fn undo(&mut self) -> Option<Step> {
        self.end_run();
        let step = self.steps.pop_back()?;
        self.undone_steps.push(step.clone());
        Some(step)
    }

    /// The step to repeat now.
    pub fn redo(&mut self) -> Option<Step> {
        self.end_run();
        let step = self.undone_steps.pop()?;
        self.steps.push_back(step.clone());
        Some(step)
    }
}

/// Makes `step` part of `last`. Returns it when it does not belong there.
fn extend_step(last: Option<&mut Step>, step: Step, run: Option<Run>) -> Option<Step> {
    let Some(last) = last else {
        return Some(step);
    };
    match run {
        Some(Run::Typing) => {
            let place = step.start.checked_sub(last.start);
            let Some(place) = place.filter(|place| *place <= last.inserted.len()) else {
                return Some(step);
            };
            last.inserted.insert_str(place, &step.inserted);
        }
        Some(Run::Deleting) if step.start == last.start => last.removed.push_str(&step.removed),
        Some(Run::Deleting) if step.start + step.removed.len() == last.start => {
            last.removed.insert_str(0, &step.removed);
            last.start = step.start;
        }
        _ => return Some(step),
    }
    last.cursor_after = step.cursor_after;
    None
}

#[cfg(test)]
mod tests;
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
pub mod buffer;
```

with:

```rust
pub mod buffer;
pub mod history;

use history::History;
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    pub mode: EditorMode,
```

with:

```rust
    pub mode: EditorMode,
    /// The steps to take back and to repeat.
    pub history: History,
    /// The text as the app last saved it.
    pub saved_text: String,
}

impl Editor {
    /// An editor for `text`, which counts as saved.
    pub fn new(text: &str, max_undo_steps: usize) -> Self {
        Self {
            mode: EditorMode::Insert,
            history: History::new(max_undo_steps),
            saved_text: text.to_owned(),
        }
    }
```

In `crates/avandar-tui-document/src/document/settings.rs`, replace:

```rust
    pub editor_style: EditorStyle,
```

with:

```rust
    pub editor_style: EditorStyle,
    /// How many undo steps are kept. Default: 1,000.
    pub max_undo_steps: usize,
```

In `crates/avandar-tui-document/src/document/settings.rs`, replace:

```rust
            editor_style: EditorStyle::Nano,
```

with:

```rust
            editor_style: EditorStyle::Nano,
            max_undo_steps: 1_000,
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// Starts at the top of `document`.
```

with:

```rust
    /// Starts at the top of `document`. The text of an editable one counts as
    /// saved.
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// are, moved back only as far as the new content requires.
```

with:

```rust
    /// are, moved back only as far as the new content requires. In an editable
    /// state the new text counts as saved, and there is nothing to undo.
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
use crate::document::edit::buffer::LineChange;
```

with:

```rust
use crate::document::edit::buffer::LineChange;
use crate::document::edit::history::{Run, Step};
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
    let editor = Editor {
        mode: EditorMode::Insert,
    };
```

with:

```rust
    let text = document.source().unwrap_or_default();
    let editor = Editor::new(text, settings.max_undo_steps);
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
impl DocumentState {
```

with:

```rust
impl DocumentState {
    /// Inserts pasted text at the cursor. Its line endings become the
    /// document's, and control characters other than tabs are left out. All of
    /// it is one undo step. `Ignored` when the document is read-only.
    pub fn handle_paste(&mut self, text: &str) -> DocumentOutcome {
        if self.editor.is_none() {
            return DocumentOutcome::Ignored;
        }
        let line_break = self.document.line_break_at(self.cursor.position.line);
        let text = to_pasted_text(text, line_break);
        self.insert(&text, None)
    }

```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
        self.document.source().map(Cow::Borrowed)
```

with:

```rust
        self.document.source().map(Cow::Borrowed)
    }

    /// Whether the text differs from what was last saved. Undoing or typing
    /// back to that text makes it clean again.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|editor| Some(editor.saved_text.as_str()) != self.document.source())
    }

    /// Records that the app saved the current text. The next edit is an undo
    /// step of its own, so that undoing it leads back to what was saved.
    pub fn mark_saved(&mut self) {
        if let (Some(editor), Some(source)) = (&mut self.editor, self.document.source()) {
            source.clone_into(&mut editor.saved_text);
            editor.history.end_run();
        }
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust

    /// A key of an editable document.
```

with:

```rust

    /// Takes back the last step: a run of typing or of deleting with no motion
    /// between, or one command. `Ignored` when there is none.
    pub fn undo(&mut self) -> DocumentOutcome {
        let step = self
            .editor
            .as_mut()
            .and_then(|editor| editor.history.undo());
        let Some(step) = step else {
            return DocumentOutcome::Ignored;
        };
        let inserted = step.start..step.start + step.inserted.len();
        self.replace_text(inserted, &step.removed);
        self.put_cursor_at(step.cursor_before);
        DocumentOutcome::Edited
    }

    /// Repeats the last step taken back. `Ignored` when there is none, or when
    /// the text was edited since.
    pub fn redo(&mut self) -> DocumentOutcome {
        let step = self
            .editor
            .as_mut()
            .and_then(|editor| editor.history.redo());
        let Some(step) = step else {
            return DocumentOutcome::Ignored;
        };
        let removed = step.start..step.start + step.removed.len();
        self.replace_text(removed, &step.inserted);
        self.put_cursor_at(step.cursor_after);
        DocumentOutcome::Edited
    }

    /// A key of an editable document.
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
    /// Puts the cursor at `cursor`, or at the nearest place it may stand.
    pub(super) fn place_cursor(&mut self, cursor: Cursor) {
```

with:

```rust
    /// Puts the cursor where a motion led. An undo step ends there.
    pub(super) fn place_cursor(&mut self, cursor: Cursor) {
        if let Some(editor) = &mut self.editor {
            editor.history.end_run();
        }
        self.set_cursor(cursor);
    }

    /// Puts the cursor at `cursor`, or at the nearest place it may stand.
    fn set_cursor(&mut self, cursor: Cursor) {
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
        self.place_cursor(Cursor {
```

with:

```rust
        self.set_cursor(Cursor {
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
    fn insert(&mut self, text: &str) -> DocumentOutcome {
        let offset = self.document.source_offset(self.cursor.position);
        self.edit(offset..offset, text)
```

with:

```rust
    fn insert(&mut self, text: &str, run: Option<Run>) -> DocumentOutcome {
        let offset = self.document.source_offset(self.cursor.position);
        self.edit(offset..offset, text, run)
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
        self.edit(start..end, "")
    }

    /// Replaces a range of the source and puts the cursor after the new text.
    /// A byte order mark stays where it is.
    fn edit(&mut self, range: Range<usize>, text: &str) -> DocumentOutcome {
        let start = range.start.max(self.document.text_start());
        let range = start..range.end.max(start);
```

with:

```rust
        self.edit(start..end, "", Some(Run::Deleting))
    }

    /// Replaces a range of the source, keeps that as an undo step, and puts
    /// the cursor after the new text. A byte order mark stays where it is.
    fn edit(&mut self, range: Range<usize>, text: &str, run: Option<Run>) -> DocumentOutcome {
        let start = range.start.max(self.document.text_start());
        let range = start..range.end.max(start);
        let cursor_before = self.document.source_offset(self.cursor.position);
        let (Some(editor), Some(source)) = (&mut self.editor, self.document.source()) else {
            return DocumentOutcome::Ignored;
        };
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
        self.replace_text(range, text);
        self.put_cursor_at(start + text.len());
```

with:

```rust
        let cursor_after = start + text.len();
        let step = Step {
            start,
            removed: source[range.clone()].to_owned(),
            inserted: text.to_owned(),
            cursor_before,
            cursor_after,
        };
        editor.history.record(step, run);
        self.replace_text(range, text);
        self.put_cursor_at(cursor_after);
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust

/// The same motion in the words of `command`.
```

with:

```rust

/// `text` as it goes into a document whose lines end with `line_break`.
fn to_pasted_text(text: &str, line_break: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| {
            line.replace(
                |character: char| character != '\t' && character.is_control(),
                "",
            )
        })
        .collect::<Vec<_>>()
        .join(line_break)
}

/// The same motion in the words of `command`.
```

In `crates/avandar-tui-document/src/document/state/editing/commands.rs`, replace:

```rust
use crate::document::edit::EditCommand;
```

with:

```rust
use crate::document::edit::EditCommand;
use crate::document::edit::history::Run;
```

In `crates/avandar-tui-document/src/document/state/editing/commands.rs`, replace:

```rust
            EditCommand::Type(character) => self.insert(character.encode_utf8(&mut [0; 4])),
            EditCommand::BreakLine => {
                let line_break = self.document.line_break_at(position.line).to_owned();
                self.insert(&line_break)
```

with:

```rust
            EditCommand::Type(character) => {
                self.insert(character.encode_utf8(&mut [0; 4]), Some(Run::Typing))
            }
            EditCommand::BreakLine => {
                let line_break = self.document.line_break_at(position.line).to_owned();
                self.insert(&line_break, Some(Run::Typing))
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS. New are 9 in `editing_steps`, 5 in the crate and 1 in
`redaction`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): undo, redo, paste and know what was saved"
```

### Task 3: The keys of nano

**Files:**

- Create: `src/document/edit/nano.rs`
- Change: `src/document/edit/mod.rs`, `src/document/edit/history.rs`,
  `src/document/motion/keys.rs`, `src/document/state/editing/commands.rs`
- Test: `src/document/edit/history/tests.rs`, `src/document/state/tests.rs`,
  `tests/editing_nano.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/editing_nano.rs`:

```rust
//! The keys of nano style.

mod common;

use avandar_tui_document::{DocumentOutcome, EditorStyle};
use common::{
    assert_steps, chord_to_key, create_editor, position, press_chord, press_all, text_with_cursor,
};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

const NANO: EditorStyle = EditorStyle::Nano;
const EDITED: DocumentOutcome = DocumentOutcome::Edited;
const CONSUMED: DocumentOutcome = DocumentOutcome::Consumed;

#[test]
fn chords_move_and_delete() {
    let mut state = create_editor("one two\nthree", NANO, 20, 5);
    assert_steps(
        &mut state,
        &[
            ("Ctrl+E", CONSUMED, "one two|\nthree"),
            ("Ctrl+A", CONSUMED, "|one two\nthree"),
            ("Ctrl+D", EDITED, "|ne two\nthree"),
            ("Alt+Right", CONSUMED, "ne |two\nthree"),
            ("Alt+F", CONSUMED, "ne two\n|three"),
            ("Alt+Left", CONSUMED, "ne |two\nthree"),
            ("Alt+B", CONSUMED, "|ne two\nthree"),
        ],
    );
    // iTerm2 reports Option with an arrow like this.
    let key = KeyEvent::new(KeyCode::Right, KeyModifiers::SUPER);
    assert_eq!(state.handle_key(&key), CONSUMED);
    assert_eq!(text_with_cursor(&state), "ne |two\nthree");
}

#[test]
fn pages_and_ends_have_two_keys_each() {
    let mut state = create_editor("0\n1\n2\n3\n4\n5\n6\n7\n8\n9", NANO, 20, 4);
    for (chord, place) in [
        ("Page Down", position(4, 0)),
        ("Ctrl+V", position(8, 0)),
        ("Page Up", position(4, 0)),
        ("Ctrl+Y", position(0, 0)),
        ("Ctrl+End", position(9, 1)),
        ("Ctrl+Home", position(0, 0)),
    ] {
        assert_eq!(press_chord(&mut state, chord), CONSUMED, "{chord}");
        assert_eq!(state.cursor(), Some(place), "{chord}");
    }
}

#[test]
fn cut_lines_are_put_back_together() {
    let mut state = create_editor("a\r\nb\nc\nd", NANO, 20, 5);
    assert_steps(
        &mut state,
        &[
            ("Ctrl+U", CONSUMED, "|a\r\nb\nc\nd"),
            ("Right", CONSUMED, "a|\r\nb\nc\nd"),
            ("Ctrl+K", EDITED, "|b\nc\nd"),
            ("Ctrl+K", EDITED, "|c\nd"),
            ("Down", CONSUMED, "c\n|d"),
            ("Ctrl+U", EDITED, "c\na\r\nb\n|d"),
            // The lines cut so far were put back, so this starts anew.
            ("Ctrl+K", EDITED, "c\na\r\nb\n|"),
            ("Ctrl+K", CONSUMED, "c\na\r\nb\n|"),
            ("Ctrl+U", EDITED, "c\na\r\nb\nd|"),
            ("Ctrl+Z", EDITED, "c\na\r\nb\n|"),
            ("Ctrl+Z", EDITED, "c\na\r\nb\n|d"),
            ("Ctrl+R", EDITED, "c\na\r\nb\n|"),
            ("Ctrl+R", EDITED, "c\na\r\nb\nd|"),
            ("Ctrl+R", CONSUMED, "c\na\r\nb\nd|"),
        ],
    );
}

#[test]
fn a_byte_order_mark_is_not_cut() {
    let mut state = create_editor("\u{feff}ab", NANO, 20, 5);
    press_all(&mut state, "Ctrl+K");
    assert_eq!(state.text().unwrap(), "\u{feff}");
    assert_eq!(press_chord(&mut state, "Ctrl+K"), CONSUMED);
}

#[test]
fn saving_and_leaving_are_asked_of_the_app() {
    let asks_to_leave = |is_dirty| DocumentOutcome::CancelRequested { is_dirty };
    let mut state = create_editor("a", NANO, 20, 5);
    assert_eq!(press_chord(&mut state, "Ctrl+X"), asks_to_leave(false));
    press_all(&mut state, "b");
    assert_eq!(press_chord(&mut state, "Ctrl+X"), asks_to_leave(true));
    for chord in ["Ctrl+O", "Ctrl+S"] {
        assert_eq!(press_chord(&mut state, chord), DocumentOutcome::SaveRequested);
        assert!(state.is_dirty());
        // A held key asks once.
        let mut held_key = chord_to_key(chord);
        held_key.kind = KeyEventKind::Repeat;
        assert_eq!(state.handle_key(&held_key), CONSUMED);
    }
    assert_eq!(press_chord(&mut state, "Esc"), DocumentOutcome::Ignored);
}
```

In `crates/avandar-tui-document/src/document/edit/history/tests.rs`, replace:

```rust
#[test]
fn an_edit_forgets_the_steps_that_were_taken_back() {
```

with:

```rust
#[test]
fn each_cut_is_a_step() {
    let mut history = History::new(10);
    history.record(delete(0, "a\n", 0), Some(Run::Cutting));
    assert_eq!(history.run(), Some(Run::Cutting));
    history.record(delete(0, "b\n", 0), Some(Run::Cutting));
    assert_eq!(take_all(&mut history).len(), 2);
    assert_eq!(history.run(), None);
}

#[test]
fn an_edit_forgets_the_steps_that_were_taken_back() {
```

In `crates/avandar-tui-document/src/document/state/tests.rs`, replace:

```rust
        (KeyCode::Up, KeyModifiers::NONE),
        (KeyCode::Delete, KeyModifiers::NONE),
```

with:

```rust
        (KeyCode::Char('k'), KeyModifiers::CONTROL),
        (KeyCode::Char('u'), KeyModifiers::CONTROL),
        (KeyCode::Up, KeyModifiers::NONE),
        (KeyCode::Char('z'), KeyModifiers::CONTROL),
        (KeyCode::Char('d'), KeyModifiers::CONTROL),
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test editing_nano`

Expected: FAIL, does not compile: "no variant named `CancelRequested` found for
enum `DocumentOutcome`" and "no variant or associated item named
`SaveRequested`".

- [ ] **Step 3: Write the table**

Nano's own chords for undo and redo are Alt+U and Alt+E, and for words also Ctrl
with an arrow. macOS and its terminals keep or change all of them, so they are
Ctrl+Z, Ctrl+R and Alt with an arrow here. Alt with an arrow has three forms in
the table, because terminals report it in three ways. Lines cut one after another
are put back together, and each cut is an undo step of its own.

Create `crates/avandar-tui-document/src/document/edit/nano.rs`:

```rust
//! The keys of nano style.

use avandar_tui_widgets::command::{KeyChord, Motion};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{EditCommand, find_command, move_with, typing_command_from_key};

const ALT: KeyModifiers = KeyModifiers::ALT;
const CTRL: KeyModifiers = KeyModifiers::CONTROL;
/// The modifier iTerm2 reports for Option with a key that types nothing.
const ITERM_OPTION: KeyModifiers = KeyModifiers::SUPER;

const WORD_BACK: EditCommand = move_with(Motion::WordBack(1));
const WORD_FORWARD: EditCommand = move_with(Motion::WordForward(1));
const PAGE_UP: EditCommand = move_with(Motion::PageUp(1));
const PAGE_DOWN: EditCommand = move_with(Motion::PageDown(1));

/// The commands. A key that is not here types, moves by one or deletes one.
///
/// Alt and an arrow is one key with three forms: Alt, what iTerm2 reports, and
/// Alt with `b` or `f`, which it sends with its keys for text editing.
const NANO_KEYS: [(KeyChord, EditCommand); 22] = [
    (KeyChord::new(KeyCode::Left, ALT), WORD_BACK),
    (KeyChord::new(KeyCode::Left, ITERM_OPTION), WORD_BACK),
    (KeyChord::alt('b'), WORD_BACK),
    (KeyChord::new(KeyCode::Right, ALT), WORD_FORWARD),
    (KeyChord::new(KeyCode::Right, ITERM_OPTION), WORD_FORWARD),
    (KeyChord::alt('f'), WORD_FORWARD),
    (KeyChord::ctrl('a'), move_with(Motion::RowStart)),
    (KeyChord::ctrl('e'), move_with(Motion::RowEnd)),
    (KeyChord::plain(KeyCode::PageUp), PAGE_UP),
    (KeyChord::ctrl('y'), PAGE_UP),
    (KeyChord::plain(KeyCode::PageDown), PAGE_DOWN),
    (KeyChord::ctrl('v'), PAGE_DOWN),
    (KeyChord::new(KeyCode::Home, CTRL), move_with(Motion::Start)),
    (KeyChord::new(KeyCode::End, CTRL), move_with(Motion::End)),
    (KeyChord::ctrl('d'), EditCommand::DeleteAfter),
    (KeyChord::ctrl('k'), EditCommand::CutLine),
    (KeyChord::ctrl('u'), EditCommand::PutBack),
    (KeyChord::ctrl('z'), EditCommand::Undo),
    (KeyChord::ctrl('r'), EditCommand::Redo),
    (KeyChord::ctrl('o'), EditCommand::Save),
    (KeyChord::ctrl('s'), EditCommand::Save),
    (KeyChord::ctrl('x'), EditCommand::Leave),
];

/// What `key` asks for in nano style.
pub fn command_from_key(key: &KeyEvent) -> Option<EditCommand> {
    find_command(&NANO_KEYS, key).or_else(|| typing_command_from_key(key))
}
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
pub mod history;
```

with:

```rust
pub mod history;
pub mod nano;
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
pub enum EditCommand {
```

with:

```rust
pub enum EditCommand {
    /// Nothing yet, or nothing at all: the key belongs to the editor.
    Wait,
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    DeleteAfter,
```

with:

```rust
    DeleteAfter,
    /// Take the line out and keep it.
    CutLine,
    /// Insert the lines that were taken out.
    PutBack,
    /// Take the last step back.
    Undo,
    /// Repeat the last step taken back.
    Redo,
    /// Ask the app to save.
    Save,
    /// Ask the app to leave.
    Leave,
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    pub saved_text: String,
```

with:

```rust
    pub saved_text: String,
    /// The lines nano style took out.
    pub cut_text: String,
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
            saved_text: text.to_owned(),
```

with:

```rust
            saved_text: text.to_owned(),
            cut_text: String::new(),
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    typing_command_from_key(key)
```

with:

```rust
    let command = nano::command_from_key(key)?;
    // A held key asks once.
    let is_question = matches!(command, EditCommand::Save | EditCommand::Leave);
    if is_question && key.kind == KeyEventKind::Repeat {
        return Some(EditCommand::Wait);
    }
    Some(command)
```

In `crates/avandar-tui-document/src/document/edit/history.rs`, replace:

```rust
    Deleting,
```

with:

```rust
    Deleting,
    /// Whole lines, which are put back together. Each is its own step.
    Cutting,
```

In `crates/avandar-tui-document/src/document/edit/history.rs`, replace:

```rust
            run: None,
        }
    }
```

with:

```rust
            run: None,
        }
    }

    /// The kind of edit that goes on for as long as nothing else happens.
    pub const fn run(&self) -> Option<Run> {
        self.run
    }
```

In `crates/avandar-tui-document/src/document/motion/keys.rs`, replace:

```rust
    Edited,
```

with:

```rust
    Edited,
    /// The reader asked to save. Nothing was written: the app writes
    /// [`DocumentState::text`](crate::DocumentState::text) and calls
    /// [`DocumentState::mark_saved`](crate::DocumentState::mark_saved).
    SaveRequested,
    /// The reader asked to leave.
    CancelRequested {
        /// Whether the text differs from what was last saved.
        is_dirty: bool,
    },
```

In `crates/avandar-tui-document/src/document/state/editing/commands.rs`, replace:

```rust
        match command {
            EditCommand::Move(motion) => self.move_by(motion),
```

with:

```rust
        let outcome = match command {
            EditCommand::Wait => DocumentOutcome::Consumed,
            EditCommand::Move(motion) => return self.move_by(motion),
```

In `crates/avandar-tui-document/src/document/state/editing/commands.rs`, replace:

```rust
        }
    }
```

with:

```rust
            EditCommand::CutLine => self.cut_line(),
            EditCommand::PutBack => self.put_back(),
            EditCommand::Undo => self.undo(),
            EditCommand::Redo => self.redo(),
            EditCommand::Save => DocumentOutcome::SaveRequested,
            EditCommand::Leave => DocumentOutcome::CancelRequested {
                is_dirty: self.is_dirty(),
            },
        };
        // A command with nothing to act on is still the editor's key.
        match outcome {
            DocumentOutcome::Ignored => DocumentOutcome::Consumed,
            outcome => outcome,
        }
    }

    /// Takes the cursor's line out. Lines cut one after another are kept
    /// together.
    fn cut_line(&mut self) -> DocumentOutcome {
        let line = self.cursor.position.line;
        let mut range = self.document.lines_range(line, line + 1);
        range.start = range.start.max(self.document.text_start()).min(range.end);
        let (Some(editor), Some(source)) = (&mut self.editor, self.document.source()) else {
            return DocumentOutcome::Ignored;
        };
        if range.is_empty() {
            return DocumentOutcome::Consumed;
        }
        if editor.history.run() != Some(Run::Cutting) {
            editor.cut_text.clear();
        }
        editor.cut_text.push_str(&source[range.clone()]);
        self.edit(range, "", Some(Run::Cutting))
    }

    /// Inserts what was cut last at the cursor.
    fn put_back(&mut self) -> DocumentOutcome {
        let editor = self.editor.as_ref();
        let text = editor.map_or_else(String::new, |editor| editor.cut_text.clone());
        self.insert(&text, None)
    }
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS. New are 5 in `editing_nano` and 1 in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): edit with the keys of nano"
```

### Task 4: The keys of vim, and hints

**Files:**

- Create: `src/document/edit/vim.rs`, `src/document/edit/hints.rs`
- Change: `src/lib.rs`, and in `src/document/`: `mod.rs`, `edit/mod.rs`,
  `edit/history.rs`, `motion/keys.rs`, `motion/cursor/editing.rs`, `source.rs`, `state.rs`,
  `state/editing.rs`, `state/editing/commands.rs`
- Test: `tests/editing_vim.rs`, `tests/editor_hints.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/editing_vim.rs`:

```rust
//! The keys of vim style.

mod common;

use avandar_tui_document::{Document, DocumentOutcome, EditorMode, EditorStyle};
use common::{assert_steps, create_editor, press_chord, press_all, text_with_cursor};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

const VIM: EditorStyle = EditorStyle::Vim;
const EDITED: DocumentOutcome = DocumentOutcome::Edited;
const CONSUMED: DocumentOutcome = DocumentOutcome::Consumed;
const INSERTING: DocumentOutcome = DocumentOutcome::ModeChanged(EditorMode::Insert);

#[test]
fn normal_mode_stands_on_characters() {
    let mut state = create_editor("ab\ncd", VIM, 20, 5);
    assert_eq!(state.mode(), Some(EditorMode::Normal));
    press_all(&mut state, "l l l");
    assert_eq!(text_with_cursor(&state), "a|b\ncd");
    press_all(&mut state, "j h h h");
    assert_eq!(text_with_cursor(&state), "ab\n|cd");
    let mut state = create_editor("long line\nab", VIM, 20, 5);
    assert_steps(
        &mut state,
        &[
            ("$", CONSUMED, "long lin|e\nab"),
            ("j", CONSUMED, "long line\na|b"),
            ("k", CONSUMED, "long lin|e\nab"),
        ],
    );
}

#[test]
fn motions_take_counts() {
    let text = "  one two three\n\nlast\n";
    let mut state = create_editor(text, VIM, 11, 4);
    let steps = [
        ("w", "  |one two three\n\nlast\n"),
        ("e", "  on|e two three\n\nlast\n"),
        ("$", "  one tw|o three\n\nlast\n"),
        ("0", "|  one two three\n\nlast\n"),
        ("^", "  |one two three\n\nlast\n"),
        ("2", "  |one two three\n\nlast\n"),
        ("w", "  one two |three\n\nlast\n"),
        ("b", "  one |two three\n\nlast\n"),
        ("G", "  one two three\n\nlast\n|"),
        ("3", "  one two three\n\nlast\n|"),
        ("G", "  one two three\n\n|last\n"),
        ("g", "  one two three\n\n|last\n"),
        ("g", "|  one two three\n\nlast\n"),
        ("Ctrl+D", "  one two three\n|\nlast\n"),
        ("Page Down", "  one two three\n\nlast\n|"),
        ("Ctrl+U", "  one two three\n|\nlast\n"),
        ("Page Up", "|  one two three\n\nlast\n"),
    ];
    assert_steps(
        &mut state,
        &steps.map(|(chord, text)| (chord, CONSUMED, text)),
    );
}

#[test]
fn word_ends_go_on_over_lines() {
    let mut state = create_editor("one  two\n\n three", VIM, 20, 5);
    assert_steps(
        &mut state,
        &[
            ("e", CONSUMED, "on|e  two\n\n three"),
            ("e", CONSUMED, "one  tw|o\n\n three"),
            ("e", CONSUMED, "one  two\n\n thre|e"),
            ("e", CONSUMED, "one  two\n\n thre|e"),
            ("b", CONSUMED, "one  two\n\n |three"),
        ],
    );
}

#[test]
fn typing_starts_in_six_places() {
    for (chord, outcome, text) in [
        ("i", INSERTING, " a|b\r\n"),
        ("a", INSERTING, " ab|\r\n"),
        ("I", INSERTING, " |ab\r\n"),
        ("A", INSERTING, " ab|\r\n"),
        ("o", EDITED, " ab\r\n|\r\n"),
        ("O", EDITED, "|\r\n ab\r\n"),
    ] {
        let mut state = create_editor(" ab\r\n", VIM, 20, 5);
        press_all(&mut state, "$");
        assert_eq!(press_chord(&mut state, chord), outcome, "{chord}");
        assert_eq!(state.mode(), Some(EditorMode::Insert));
        assert_eq!(text_with_cursor(&state), text, "{chord}");
        // A new line and what is typed on it are one step.
        press_all(&mut state, "x y Esc");
        assert_eq!(state.mode(), Some(EditorMode::Normal));
        assert_eq!(state.undo(), EDITED);
        assert_eq!(state.text().unwrap(), " ab\r\n", "{chord}");
    }
}

#[test]
fn insert_mode_types_until_esc() {
    let mut state = create_editor("ab", VIM, 20, 5);
    assert_eq!(press_chord(&mut state, "a"), INSERTING);
    press_all(
        &mut state,
        "d d Enter Tab x Backspace Left Delete Home End Up",
    );
    assert_eq!(text_with_cursor(&state), "a|dd\nb");
    assert_eq!(press_chord(&mut state, "Ctrl+S"), DocumentOutcome::Ignored);
    press_all(&mut state, "End");
    let outcome = DocumentOutcome::ModeChanged(EditorMode::Normal);
    assert_eq!(press_chord(&mut state, "Esc"), outcome);
    assert_eq!(text_with_cursor(&state), "ad|d\nb");
}

#[test]
fn commands_delete_characters_and_lines() {
    let mut state = create_editor("abcd\r\n  e\nf", VIM, 20, 5);
    assert_steps(
        &mut state,
        &[
            ("x", EDITED, "|bcd\r\n  e\nf"),
            ("2", CONSUMED, "|bcd\r\n  e\nf"),
            ("x", EDITED, "|d\r\n  e\nf"),
            ("9", CONSUMED, "|d\r\n  e\nf"),
            ("x", EDITED, "|\r\n  e\nf"),
            ("x", CONSUMED, "|\r\n  e\nf"),
            ("d", CONSUMED, "|\r\n  e\nf"),
            ("d", EDITED, "  |e\nf"),
            ("u", EDITED, "|\r\n  e\nf"),
            ("Ctrl+R", EDITED, "  |e\nf"),
            ("G", CONSUMED, "  e\n|f"),
            // The line ending before the last line goes with it.
            ("d", CONSUMED, "  e\n|f"),
            ("d", EDITED, "  |e"),
            ("d", CONSUMED, "  |e"),
            ("d", EDITED, "|"),
            ("d", CONSUMED, "|"),
            ("d", CONSUMED, "|"),
        ],
    );
}

#[test]
fn counts_before_and_after_the_first_d_multiply() {
    let mut state = create_editor("1\n2\n3\n4\n5\n6", VIM, 20, 9);
    press_all(&mut state, "2 d 2 d");
    assert_eq!(text_with_cursor(&state), "|5\n6");
    press_all(&mut state, "9 d d");
    assert_eq!(text_with_cursor(&state), "|");
}

#[test]
fn what_makes_no_command_is_dropped() {
    let mut state = create_editor("ab cd\nef", VIM, 20, 5);
    // A character after `d` or `g` belongs to it. Another key does not.
    for chords in ["d w", "g x", "d Esc", "g Esc", "3 Esc", "d 2 Esc", "d g"] {
        press_all(&mut state, chords);
        assert_eq!(text_with_cursor(&state), "|ab cd\nef", "{chords}");
    }
    assert_eq!(press_chord(&mut state, "d"), CONSUMED);
    assert_eq!(press_chord(&mut state, "Ctrl+P"), DocumentOutcome::Ignored);
    assert_steps(
        &mut state,
        &[
            ("d", CONSUMED, "|ab cd\nef"),
            ("Down", CONSUMED, "ab cd\n|ef"),
            ("d", CONSUMED, "ab cd\n|ef"),
        ],
    );
    assert_eq!(press_chord(&mut state, "z"), CONSUMED);
    for chord in ["z", "Enter", "Tab", "Delete", "Backspace"] {
        assert_eq!(
            press_chord(&mut state, chord),
            DocumentOutcome::Ignored,
            "{chord}"
        );
    }
    assert!(!state.is_dirty());
}

#[test]
fn a_paste_in_normal_mode_is_no_command() {
    let mut state = create_editor("one", VIM, 20, 5);
    press_all(&mut state, "l 3 d");
    assert_eq!(state.handle_paste("dd\nx"), DocumentOutcome::Edited);
    assert_eq!(text_with_cursor(&state), "odd\nx|ne");
    assert_eq!(state.mode(), Some(EditorMode::Normal));
    // Nothing that was pending before it is left.
    assert_eq!(press_chord(&mut state, "x"), DocumentOutcome::Edited);
    assert_eq!(state.text().unwrap(), "odd\nxe");
}

#[test]
fn saving_and_leaving_are_asked_of_the_app() {
    let asks_to_leave = |is_dirty| DocumentOutcome::CancelRequested { is_dirty };
    let mut state = create_editor("a", VIM, 20, 5);
    assert_eq!(press_chord(&mut state, "Esc"), asks_to_leave(false));
    press_all(&mut state, "x");
    assert_eq!(press_chord(&mut state, "Ctrl+S"), DocumentOutcome::SaveRequested);
    let mut key = KeyEvent::from(KeyCode::Esc);
    assert_eq!(state.handle_key(&key), asks_to_leave(true));
    key.kind = KeyEventKind::Repeat;
    assert_eq!(state.handle_key(&key), CONSUMED);
}

#[test]
fn another_document_is_in_normal_mode() {
    let mut state = create_editor("one\ntwo", VIM, 20, 5);
    press_all(&mut state, "j i x");
    state.replace_document(Document::from_text("other"));
    assert_eq!(state.mode(), Some(EditorMode::Normal));
    assert_eq!(text_with_cursor(&state), "othe|r");
}
```

Create `crates/avandar-tui-document/tests/editor_hints.rs`:

```rust
//! The keys a status line shows.

mod common;

use avandar_tui_document::{EditorMode, EditorStyle, editor_hints};
use common::{create_editor, press_all};

const NANO: EditorStyle = EditorStyle::Nano;
const VIM: EditorStyle = EditorStyle::Vim;

#[test]
fn every_hint_names_a_key() {
    for (style, mode) in [
        (NANO, EditorMode::Insert),
        (VIM, EditorMode::Normal),
        (VIM, EditorMode::Insert),
    ] {
        let hints = editor_hints(style, mode);
        assert_ne!(hints, []);
        for (keys, action) in hints {
            let mut state = create_editor("a\nb", style, 20, 5);
            if mode == EditorMode::Insert && style == VIM {
                press_all(&mut state, "i");
            }
            let chords = if *keys == "dd" { "d d" } else { keys };
            press_all(&mut state, chords);
            assert_ne!(*action, "", "{keys}");
        }
    }
    assert_eq!(
        editor_hints(NANO, EditorMode::Insert)[0],
        ("Ctrl+S", "save")
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test editing_vim`

Expected: FAIL, does not compile: "no variant or associated item named `Vim`
found for enum `EditorStyle`" and "no variant or associated item named
`ModeChanged`".

- [ ] **Step 3: Read the keys**

`VimGrammar` reads motions and counts. `VimKeys` looks at a key first and handles
`d` and `x` itself, with the count it takes from the grammar. A character after
`d` or `g` that makes no command is swallowed with it, so that `dw` does not
delete nothing and then move by a word.

Create `crates/avandar-tui-document/src/document/edit/vim.rs`:

```rust
//! The keys of vim style.

use avandar_tui_widgets::command::{KeyChord, VimGrammar, VimOutcome};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{EditCommand, TypingStart, find_command, typing_command_from_key};

const ESCAPE: KeyChord = KeyChord::plain(KeyCode::Esc);
const DELETE: KeyChord = KeyChord::character('d');
const DELETE_CHARACTER: KeyChord = KeyChord::character('x');

/// The commands of normal mode that take no count.
const NORMAL_KEYS: [(KeyChord, EditCommand); 9] = [
    (KeyChord::character('i'), start_typing(TypingStart::Here)),
    (
        KeyChord::character('a'),
        start_typing(TypingStart::AfterCharacter),
    ),
    (
        KeyChord::character('I'),
        start_typing(TypingStart::LineText),
    ),
    (KeyChord::character('A'), start_typing(TypingStart::LineEnd)),
    (
        KeyChord::character('o'),
        start_typing(TypingStart::LineBelow),
    ),
    (
        KeyChord::character('O'),
        start_typing(TypingStart::LineAbove),
    ),
    (KeyChord::character('u'), EditCommand::Undo),
    (KeyChord::ctrl('r'), EditCommand::Redo),
    (KeyChord::ctrl('s'), EditCommand::Save),
];

const fn start_typing(start: TypingStart) -> EditCommand {
    EditCommand::StartTyping(start)
}

/// What `key` asks for in insert mode.
pub fn insert_command_from_key(key: &KeyEvent) -> Option<EditCommand> {
    if ESCAPE.matches(key) {
        return Some(EditCommand::StopTyping);
    }
    typing_command_from_key(key)
}

/// Normal mode: motions with counts, and what was typed of a command so far.
#[derive(Debug, Clone, Default)]
pub struct VimKeys {
    grammar: VimGrammar,
    /// The count before a first `d`, once that was typed.
    delete_count: Option<u16>,
}

impl VimKeys {
    /// Drops everything pending.
    pub const fn clear(&mut self) {
        self.grammar.clear();
        self.delete_count = None;
    }

    /// What `key` asks for in normal mode. Not for a release.
    pub fn read_key(&mut self, key: &KeyEvent) -> Option<EditCommand> {
        if ESCAPE.matches(key) {
            let is_pending = self.is_letter_pending() || self.grammar.pending_count().is_some();
            self.clear();
            return Some(if is_pending {
                EditCommand::Wait
            } else {
                EditCommand::Leave
            });
        }
        if self.is_letter_pending() && is_character(key) {
            return Some(self.finish_letter(key));
        }
        self.delete_count = None;
        if DELETE.matches(key) {
            self.delete_count = Some(self.take_count());
            return Some(EditCommand::Wait);
        }
        if DELETE_CHARACTER.matches(key) {
            return Some(EditCommand::DeleteCharacters(self.take_count()));
        }
        if let Some(command) = find_command(&NORMAL_KEYS, key) {
            self.clear();
            return Some(command);
        }
        match self.grammar.handle_key(key) {
            VimOutcome::Moved(motion) => Some(EditCommand::Move(motion)),
            VimOutcome::Pending => Some(EditCommand::Wait),
            _ => None,
        }
    }

    /// The character after a first `d` or `g`. One that makes no command of
    /// the two drops both.
    fn finish_letter(&mut self, key: &KeyEvent) -> EditCommand {
        let Some(count) = self.delete_count else {
            return match self.grammar.handle_key(key) {
                VimOutcome::Moved(motion) => EditCommand::Move(motion),
                _ => EditCommand::Wait,
            };
        };
        if DELETE.matches(key) {
            let count = count.saturating_mul(self.take_count());
            self.clear();
            return EditCommand::DeleteLines(count);
        }
        let is_digit =
            self.grammar.handle_key(key) == VimOutcome::Pending && !self.grammar.is_start_pending();
        if !is_digit {
            self.clear();
        }
        EditCommand::Wait
    }

    const fn is_letter_pending(&self) -> bool {
        self.delete_count.is_some() || self.grammar.is_start_pending()
    }

    fn take_count(&mut self) -> u16 {
        self.grammar.take_count().unwrap_or(1)
    }
}

/// Whether `key` types a character.
const fn is_character(key: &KeyEvent) -> bool {
    let modifiers = key.modifiers.difference(KeyModifiers::SHIFT);
    matches!(key.code, KeyCode::Char(_)) && modifiers.is_empty()
}
```

Create `crates/avandar-tui-document/src/document/edit/hints.rs`:

```rust
//! What a status line can say about the keys.

use super::{EditorMode, EditorStyle};

const NANO: &[(&str, &str)] = &[
    ("Ctrl+S", "save"),
    ("Ctrl+X", "leave"),
    ("Ctrl+K", "cut line"),
    ("Ctrl+U", "put back"),
    ("Ctrl+Z", "undo"),
    ("Ctrl+R", "redo"),
];

const VIM_NORMAL: &[(&str, &str)] = &[
    ("i", "insert"),
    ("dd", "delete line"),
    ("u", "undo"),
    ("Ctrl+R", "redo"),
    ("Ctrl+S", "save"),
    ("Esc", "leave"),
];

const VIM_INSERT: &[(&str, &str)] = &[("Esc", "normal mode")];

/// The keys to show in a hint line, with what each does. The most important
/// ones come first.
#[must_use]
pub const fn editor_hints(
    style: EditorStyle,
    mode: EditorMode,
) -> &'static [(&'static str, &'static str)] {
    match (style, mode) {
        (EditorStyle::Nano, _) => NANO,
        (EditorStyle::Vim, EditorMode::Normal) => VIM_NORMAL,
        (EditorStyle::Vim, EditorMode::Insert) => VIM_INSERT,
    }
}
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
pub mod history;
pub mod nano;

use history::History;
```

with:

```rust
pub mod hints;
pub mod history;
pub mod nano;
pub mod vim;

pub use hints::editor_hints;

use history::History;
use vim::VimKeys;
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    Nano,
```

with:

```rust
    Nano,
    /// A normal mode for commands and an insert mode for typing.
    Vim,
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    DeleteAfter,
```

with:

```rust
    DeleteAfter,
    /// Delete this many characters of the line, from the cursor on.
    DeleteCharacters(u16),
    /// Delete this many lines.
    DeleteLines(u16),
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    PutBack,
```

with:

```rust
    PutBack,
    /// Go to insert mode.
    StartTyping(TypingStart),
    /// Go to normal mode.
    StopTyping,
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    Leave,
```

with:

```rust
    Leave,
}

/// Where typing starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypingStart {
    /// At the cursor.
    Here,
    /// After the character at the cursor.
    AfterCharacter,
    /// At the first character of the line that is not blank.
    LineText,
    /// After the last character of the line.
    LineEnd,
    /// On a new line below.
    LineBelow,
    /// On a new line above.
    LineAbove,
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    pub cut_text: String,
```

with:

```rust
    pub cut_text: String,
    /// The commands of vim style, or `None` in nano style.
    vim_keys: Option<VimKeys>,
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
    pub fn new(text: &str, max_undo_steps: usize) -> Self {
        Self {
            mode: EditorMode::Insert,
```

with:

```rust
    pub fn new(text: &str, style: EditorStyle, max_undo_steps: usize) -> Self {
        let (mode, vim_keys) = match style {
            EditorStyle::Nano => (EditorMode::Insert, None),
            EditorStyle::Vim => (EditorMode::Normal, Some(VimKeys::default())),
        };
        Self {
            mode,
```

In `crates/avandar-tui-document/src/document/edit/mod.rs`, replace:

```rust
        }
    }
}

/// What `key` asks for. `None` for a release and for a key that is in no
/// table.
pub fn command_from_key(key: &KeyEvent) -> Option<EditCommand> {
    if key.kind == KeyEventKind::Release {
        return None;
    }
    let command = nano::command_from_key(key)?;
    // A held key asks once.
    let is_question = matches!(command, EditCommand::Save | EditCommand::Leave);
    if is_question && key.kind == KeyEventKind::Repeat {
        return Some(EditCommand::Wait);
    }
    Some(command)
```

with:

```rust
            vim_keys,
        }
    }

    /// What `key` asks for. `None` for a release and for a key that is in no
    /// table.
    pub fn read_key(&mut self, key: &KeyEvent) -> Option<EditCommand> {
        if key.kind == KeyEventKind::Release {
            return None;
        }
        let command = match (&mut self.vim_keys, self.mode) {
            (None, _) => nano::command_from_key(key),
            (Some(_), EditorMode::Insert) => vim::insert_command_from_key(key),
            (Some(keys), EditorMode::Normal) => keys.read_key(key),
        }?;
        // A held key asks once.
        let is_question = matches!(command, EditCommand::Save | EditCommand::Leave);
        if is_question && key.kind == KeyEventKind::Repeat {
            return Some(EditCommand::Wait);
        }
        Some(command)
    }

    /// Drops the count and the operator that were typed so far.
    pub const fn drop_pending_keys(&mut self) {
        if let Some(keys) = &mut self.vim_keys {
            keys.clear();
        }
    }
```

In `crates/avandar-tui-document/src/document/mod.rs`, replace:

```rust
pub use edit::{EditorMode, EditorStyle};
```

with:

```rust
pub use edit::{EditorMode, EditorStyle, editor_hints};
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
    DocumentSettings, DocumentState, DocumentView, EditorMode, EditorStyle, LineOverflow,
```

with:

```rust
    DocumentSettings, DocumentState, DocumentView, EditorMode, EditorStyle, LineOverflow,
    editor_hints,
```

- [ ] **Step 4: Do what they ask**

`o` and `O` break the line as part of the typing that follows, so one undo takes
the line and its text back. For `O` the cursor stays above the break, which is
why a step can be told where it left the cursor.

In `crates/avandar-tui-document/src/document/edit/history.rs`, replace:

```rust

    /// The step to take back now.
```

with:

```rust

    /// Says where the last step left the cursor, when that is not after its
    /// text.
    pub fn move_cursor_after(&mut self, offset: usize) {
        if let Some(step) = self.steps.back_mut() {
            step.cursor_after = offset;
        }
    }

    /// The step to take back now.
```

In `crates/avandar-tui-document/src/document/source.rs`, replace:

```rust

/// The start of the cluster before `offset`. 0 at the start.
```

with:

```rust

/// Where the first character of `text` that is not blank starts, or its length.
pub fn first_word_start(text: &str) -> usize {
    word_starts(text).first().copied().unwrap_or(text.len())
}

/// Where the word that `text` starts with, or that follows blanks, ends: the
/// start of its last character. `None` when only blanks are left.
pub fn first_word_end(text: &str) -> Option<usize> {
    let mut end = None;
    for (offset, cluster) in text.grapheme_indices(true) {
        let drawn = text_to_portable(cluster);
        if drawn.is_empty() {
            continue;
        }
        let is_blank = drawn.trim().is_empty();
        if is_blank && end.is_some() {
            break;
        }
        if !is_blank {
            end = Some(offset);
        }
    }
    end
}

/// The start of the cluster before `offset`. 0 at the start.
```

In `crates/avandar-tui-document/src/document/motion/keys.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::document::edit::EditorMode;
```

In `crates/avandar-tui-document/src/document/motion/keys.rs`, replace:

```rust
    /// The text changed.
    Edited,
```

with:

```rust
    /// The text changed. Vim's `o` and `O` change the mode with it.
    Edited,
    /// The mode changed, and the text did not.
    ModeChanged(EditorMode),
```

In `crates/avandar-tui-document/src/document/motion/cursor/editing.rs`, replace:

```rust
use crate::document::source::{boundary_after, boundary_before};
```

with:

```rust
use crate::document::source::{boundary_after, boundary_before, first_word_end};
```

In `crates/avandar-tui-document/src/document/motion/cursor/editing.rs`, replace:

```rust
            Motion::RowStart => self.land(cursor, DocumentMotion::RowStart),
```

with:

```rust
            Motion::WordEnd(count) => self.step(cursor, count, Self::find_word_end),
            Motion::RowStart => self.land(cursor, DocumentMotion::RowStart),
            Motion::RowTextStart => self.land_on_row_text(cursor),
```

In `crates/avandar-tui-document/src/document/motion/cursor/editing.rs`, replace:

```rust
            // No key of a style asks for the others.
```

with:

```rust
            Motion::Numbered(number) => self.land_on_line(number),
            // Opening and going back are the app's.
```

In `crates/avandar-tui-document/src/document/motion/cursor/editing.rs`, replace:

```rust

    /// Takes `count` steps, or as many as there are.
```

with:

```rust

    /// The last character of the word after `position`, or of the one that
    /// goes on there.
    fn find_word_end(self, position: DocumentPosition) -> Option<DocumentPosition> {
        let text = self.document.line_text(position.line)?;
        let start = boundary_after(text, position.offset).min(text.len());
        let here = first_word_end(&text[start..]).map(|end| DocumentPosition {
            line: position.line,
            offset: start + end,
        });
        here.or_else(|| {
            (position.line + 1..self.document.num_lines()).find_map(|line| {
                let offset = first_word_end(self.document.line_text(line)?)?;
                Some(DocumentPosition { line, offset })
            })
        })
    }

    /// Takes `count` steps, or as many as there are.
```

In `crates/avandar-tui-document/src/document/motion/cursor/editing.rs`, replace:

```rust

    fn end_of_text(self) -> DocumentPosition {
```

with:

```rust

    /// The first character of the cursor's row that is not blank.
    fn land_on_row_text(self, cursor: Cursor) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position, self.size.width, self.stance) else {
            return cursor;
        };
        let row = &self.rows[cell.row];
        let text = self
            .document
            .line_text(row.document_line())
            .unwrap_or_default();
        let is_blank = |text: &str| text.trim().is_empty();
        let first = row
            .drawn_text()
            .find(|drawn| !is_blank(&text[drawn.source.clone()]));
        first.map_or_else(
            || self.land(cursor, DocumentMotion::RowEnd),
            |drawn| self.settle(super::create_cursor(row, drawn.source.start)),
        )
    }

    /// The first character of a line, counted from 1.
    fn land_on_line(self, number: u16) -> Cursor {
        let last_line = self.document.num_lines().saturating_sub(1);
        at(DocumentPosition {
            line: usize::from(number).saturating_sub(1).min(last_line),
            offset: 0,
        })
    }

    fn end_of_text(self) -> DocumentPosition {
```

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
    /// state the new text counts as saved, and there is nothing to undo.
```

with:

```rust
    /// state the new text counts as saved, there is nothing to undo, and vim
    /// style is back in normal mode.
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
use crate::document::edit::buffer::LineChange;
use crate::document::edit::history::{Run, Step};
use crate::document::edit::{Editor, command_from_key};
```

with:

```rust
use crate::document::edit::Editor;
use crate::document::edit::buffer::LineChange;
use crate::document::edit::history::{Run, Step};
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
    let text = document.source().unwrap_or_default();
    let editor = Editor::new(text, settings.max_undo_steps);
```

with:

```rust
    let editor = Editor::new(
        document.source().unwrap_or_default(),
        settings.editor_style,
        settings.max_undo_steps,
    );
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
    /// Inserts pasted text at the cursor. Its line endings become the
    /// document's, and control characters other than tabs are left out. All of
    /// it is one undo step. `Ignored` when the document is read-only.
    pub fn handle_paste(&mut self, text: &str) -> DocumentOutcome {
        if self.editor.is_none() {
            return DocumentOutcome::Ignored;
        }
```

with:

```rust
    /// Inserts pasted text at the cursor, in every mode. Its line endings
    /// become the document's, and control characters other than tabs are left
    /// out. All of it is one undo step. `Ignored` when the document is
    /// read-only.
    pub fn handle_paste(&mut self, text: &str) -> DocumentOutcome {
        let Some(editor) = &mut self.editor else {
            return DocumentOutcome::Ignored;
        };
        editor.drop_pending_keys();
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust
        command_from_key(key).map_or(DocumentOutcome::Ignored, |command| self.perform(command))
```

with:

```rust
        let command = self.editor.as_mut().and_then(|editor| editor.read_key(key));
        command.map_or(DocumentOutcome::Ignored, |command| self.perform(command))
```

In `crates/avandar-tui-document/src/document/state/editing.rs`, replace:

```rust

    /// Replaces a range of the source and lays out the lines it touched.
```

with:

```rust

    /// Puts the cursor elsewhere after an edit, and has the step remember it.
    fn put_cursor_after_edit(&mut self, offset: usize) {
        if let Some(editor) = &mut self.editor {
            editor.history.move_cursor_after(offset);
        }
        self.put_cursor_at(offset);
    }

    /// Replaces a range of the source and lays out the lines it touched.
```

In `crates/avandar-tui-document/src/document/state/editing/commands.rs`, replace:

```rust
use crate::document::edit::EditCommand;
use crate::document::edit::history::Run;
use crate::document::{DocumentOutcome, DocumentState};
```

with:

```rust
use crate::document::edit::history::Run;
use crate::document::edit::{EditCommand, TypingStart};
use crate::document::source::{boundary_after, first_word_start};
use crate::document::{DocumentOutcome, DocumentPosition, DocumentState, EditorMode};
```

In `crates/avandar-tui-document/src/document/state/editing/commands.rs`, replace:

```rust
            EditCommand::CutLine => self.cut_line(),
            EditCommand::PutBack => self.put_back(),
```

with:

```rust
            EditCommand::DeleteCharacters(count) => self.delete_characters(count),
            EditCommand::DeleteLines(count) => self.delete_lines(count),
            EditCommand::CutLine => self.cut_line(),
            EditCommand::PutBack => self.put_back(),
            EditCommand::StartTyping(start) => self.start_typing(start),
            EditCommand::StopTyping => self.stop_typing(),
```

In `crates/avandar-tui-document/src/document/state/editing/commands.rs`, replace:

```rust
        }
    }
```

with:

```rust
        }
    }

    /// Deletes `count` characters from the cursor on, up to the line's end.
    fn delete_characters(&mut self, count: u16) -> DocumentOutcome {
        let start = self.cursor.position;
        let text = self.document.line_text(start.line).unwrap_or_default();
        let mut offset = start.offset;
        for _ in 0..count {
            offset = boundary_after(text, offset);
        }
        let end = DocumentPosition { offset, ..start };
        let range = self.document.source_offset(start)..self.document.source_offset(end);
        self.edit(range, "", None)
    }

    /// Deletes `count` lines from the cursor's on. With the last line goes the
    /// line ending before it, so that no empty line is left.
    fn delete_lines(&mut self, count: u16) -> DocumentOutcome {
        let first_line = self.cursor.position.line;
        let end_line = first_line + usize::from(count);
        let mut range = self.document.lines_range(first_line, end_line);
        if end_line >= self.document.num_lines() && first_line > 0 {
            let line = first_line - 1;
            let offset = self.document.line_text(line).map_or(0, str::len);
            range.start = self
                .document
                .source_offset(DocumentPosition { line, offset });
        }
        let outcome = self.edit(range, "", None);
        if outcome == DocumentOutcome::Edited {
            let line = first_line.min(self.document.num_lines() - 1);
            self.put_cursor_after_edit(self.line_text_offset(line));
        }
        outcome
    }
```

In `crates/avandar-tui-document/src/document/state/editing/commands.rs`, replace:

```rust
    }
}
```

with:

```rust
    }

    /// Goes to insert mode, with the cursor where typing starts.
    fn start_typing(&mut self, start: TypingStart) -> DocumentOutcome {
        self.set_mode(EditorMode::Insert);
        let position = self.cursor.position;
        let text = self.document.line_text(position.line).unwrap_or_default();
        let offset = match start {
            TypingStart::Here => position.offset,
            TypingStart::AfterCharacter => boundary_after(text, position.offset),
            TypingStart::LineText => first_word_start(text),
            TypingStart::LineEnd => text.len(),
            TypingStart::LineBelow => return self.open_line_below(),
            TypingStart::LineAbove => return self.open_line_above(),
        };
        self.set_cursor_position(DocumentPosition { offset, ..position });
        DocumentOutcome::ModeChanged(EditorMode::Insert)
    }

    /// Breaks the line after its last character. The break is the first
    /// character of the typing that follows, so one undo takes both back.
    fn open_line_below(&mut self) -> DocumentOutcome {
        let line = self.cursor.position.line;
        let offset = self.document.line_text(line).map_or(0, str::len);
        let end = self
            .document
            .source_offset(DocumentPosition { line, offset });
        let line_break = self.document.line_break_at(line).to_owned();
        self.edit(end..end, &line_break, Some(Run::Typing))
    }

    /// Breaks the line before its first character and stays above.
    fn open_line_above(&mut self) -> DocumentOutcome {
        let line = self.cursor.position.line;
        let line_start = self.document.lines_range(line, line).start;
        let start = line_start.max(self.document.text_start());
        let line_break = self.document.line_break_at(line).to_owned();
        let outcome = self.edit(start..start, &line_break, Some(Run::Typing));
        self.put_cursor_after_edit(start);
        outcome
    }

    /// Goes to normal mode, onto the character that was typed last.
    fn stop_typing(&mut self) -> DocumentOutcome {
        self.set_mode(EditorMode::Normal);
        let mut position = self.cursor.position;
        if let Some(before) = self.cursor_space().position_before(position) {
            position = before;
        }
        self.set_cursor_position(position);
        DocumentOutcome::ModeChanged(EditorMode::Normal)
    }

    /// Changes the mode. An undo step ends there.
    const fn set_mode(&mut self, mode: EditorMode) {
        if let Some(editor) = &mut self.editor {
            editor.mode = mode;
            editor.history.end_run();
        }
    }

    /// The byte of the first character of a line that is not blank.
    fn line_text_offset(&self, line: usize) -> usize {
        let text = self.document.line_text(line).unwrap_or_default();
        self.document.source_offset(DocumentPosition {
            line,
            offset: first_word_start(text),
        })
    }
}
```

- [ ] **Step 5: Run the tests again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS. New are 11 in `editing_vim` and 1 in `editor_hints`.

- [ ] **Step 6: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): edit with the keys of vim"
```

### Task 5: Every key, in xterm.js

**Files:**

- Create: `examples/document_lab.rs`, `examples/document_lab/app.rs`,
  `examples/document_lab/args.rs`, `examples/document_lab/log.rs`,
  `rig/xterm/src/labs/document_lab.mjs`, and in
  `rig/xterm/src/labs/document_lab/`: `key_steps.json`, `expected.mjs`,
  `session.mjs`, `scenarios.mjs`
- Change: `Cargo.toml`
- Test: `tests/key_steps.rs`

- [ ] **Step 1: Write the failing test**

The steps are one file that the three drivers read. This test runs the same steps
without a terminal, so a wrong expectation fails here and not in a driver. A
package has no `rig/` directory, so the test is not in it.

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml
# This test includes the surface contract of ratatui-mouse, which the package
# does not have.
exclude = ["tests/surface.rs"]
```

with:

```toml
# These tests read the surface contract of ratatui-mouse and the key steps in
# rig/, which the package does not have.
exclude = ["tests/key_steps.rs", "tests/surface.rs"]
```

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml

[lints]
```

with:

```toml

[dev-dependencies]
# The laboratory runs in a real terminal: a guard, an input reader, a backend.
avandar-tui-term.workspace = true
ratatui = { workspace = true, features = ["crossterm"] }
serde_json.workspace = true

[lints]
```

Create `crates/avandar-tui-document/tests/key_steps.rs`:

```rust
//! The steps the harness presses in real terminals, without one: what the file
//! says each key does is what the editor does.

mod common;

use std::path::Path;

use avandar_tui_document::{DocumentOutcome, EditorStyle};
use common::{create_editor, press_chord, text_with_cursor};
use serde_json::Value;

const STEPS_FILE: &str = "../../rig/xterm/src/labs/document_lab/key_steps.json";

fn read_steps() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(STEPS_FILE);
    let text = std::fs::read_to_string(path).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn each_key_does_what_the_harness_expects() {
    let all_steps = read_steps();
    for (name, style) in [("nano", EditorStyle::Nano), ("vim", EditorStyle::Vim)] {
        let text = all_steps[name]["text"].as_str().unwrap();
        // The harness's own size, and one that Orca or iTerm2 may have.
        for (width, height) in [(100, 29), (60, 12)] {
            let mut state = create_editor(text, style, width, height);
            for step in all_steps[name]["steps"].as_array().unwrap() {
                let [chord, outcome, text] = [0, 1, 2].map(|index| step[index].as_str().unwrap());
                let done = press_chord(&mut state, chord);
                assert_eq!(format!("{done:?}"), outcome, "{name}: {chord}");
                assert_eq!(text_with_cursor(&state), text, "{name}: {chord}");
                // The laboratory saves as soon as it is asked to.
                if done == DocumentOutcome::SaveRequested {
                    state.mark_saved();
                }
            }
        }
    }
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p avandar-tui-document --test key_steps`

Expected: FAIL: "called `Result::unwrap()` on an `Err` value" with "No such file
or directory".

- [ ] **Step 3: Write the steps**

Each step is a chord as the crate prints it, what the document answers, and the
text after it.

Create `rig/xterm/src/labs/document_lab/key_steps.json`:

```json
{
  "nano": {
    "text": "one two\nthree\n",
    "steps": [
      ["Right", "Consumed", "o|ne two\nthree\n"],
      ["Left", "Consumed", "|one two\nthree\n"],
      ["Alt+Right", "Consumed", "one |two\nthree\n"],
      ["Alt+Left", "Consumed", "|one two\nthree\n"],
      ["End", "Consumed", "one two|\nthree\n"],
      ["Home", "Consumed", "|one two\nthree\n"],
      ["Ctrl+E", "Consumed", "one two|\nthree\n"],
      ["Ctrl+A", "Consumed", "|one two\nthree\n"],
      ["Down", "Consumed", "one two\n|three\n"],
      ["Up", "Consumed", "|one two\nthree\n"],
      ["Page Down", "Consumed", "one two\nthree\n|"],
      ["Page Up", "Consumed", "|one two\nthree\n"],
      ["Ctrl+V", "Consumed", "one two\nthree\n|"],
      ["Ctrl+Y", "Consumed", "|one two\nthree\n"],
      ["Ctrl+End", "Consumed", "one two\nthree\n|"],
      ["Ctrl+Home", "Consumed", "|one two\nthree\n"],
      ["x", "Edited", "x|one two\nthree\n"],
      ["Enter", "Edited", "x\n|one two\nthree\n"],
      ["Backspace", "Edited", "x|one two\nthree\n"],
      ["Tab", "Edited", "x\t|one two\nthree\n"],
      ["Backspace", "Edited", "x|one two\nthree\n"],
      ["Delete", "Edited", "x|ne two\nthree\n"],
      ["Ctrl+D", "Edited", "x|e two\nthree\n"],
      ["Ctrl+K", "Edited", "|three\n"],
      ["Ctrl+U", "Edited", "xe two\n|three\n"],
      ["Ctrl+Z", "Edited", "|three\n"],
      ["Ctrl+R", "Edited", "xe two\n|three\n"],
      ["Ctrl+O", "SaveRequested", "xe two\n|three\n"],
      ["Z", "Edited", "xe two\nZ|three\n"],
      ["Ctrl+X", "CancelRequested { is_dirty: true }", "xe two\nZ|three\n"],
      ["Ctrl+S", "SaveRequested", "xe two\nZ|three\n"],
      ["Ctrl+X", "CancelRequested { is_dirty: false }", "xe two\nZ|three\n"]
    ]
  },
  "vim": {
    "text": "one two\n  three\nfour",
    "steps": [
      ["l", "Consumed", "o|ne two\n  three\nfour"],
      ["h", "Consumed", "|one two\n  three\nfour"],
      ["j", "Consumed", "one two\n|  three\nfour"],
      ["k", "Consumed", "|one two\n  three\nfour"],
      ["Right", "Consumed", "o|ne two\n  three\nfour"],
      ["Left", "Consumed", "|one two\n  three\nfour"],
      ["Down", "Consumed", "one two\n|  three\nfour"],
      ["Up", "Consumed", "|one two\n  three\nfour"],
      ["w", "Consumed", "one |two\n  three\nfour"],
      ["b", "Consumed", "|one two\n  three\nfour"],
      ["e", "Consumed", "on|e two\n  three\nfour"],
      ["$", "Consumed", "one tw|o\n  three\nfour"],
      ["0", "Consumed", "|one two\n  three\nfour"],
      ["j", "Consumed", "one two\n|  three\nfour"],
      ["^", "Consumed", "one two\n  |three\nfour"],
      ["k", "Consumed", "on|e two\n  three\nfour"],
      ["Ctrl+D", "Consumed", "one two\n  three\nfo|ur"],
      ["Ctrl+U", "Consumed", "on|e two\n  three\nfour"],
      ["Page Down", "Consumed", "one two\n  three\nfo|ur"],
      ["Page Up", "Consumed", "on|e two\n  three\nfour"],
      ["G", "Consumed", "one two\n  three\n|four"],
      ["g", "Consumed", "one two\n  three\n|four"],
      ["g", "Consumed", "|one two\n  three\nfour"],
      ["2", "Consumed", "|one two\n  three\nfour"],
      ["G", "Consumed", "one two\n|  three\nfour"],
      ["i", "ModeChanged(Insert)", "one two\n|  three\nfour"],
      ["x", "Edited", "one two\nx|  three\nfour"],
      ["Esc", "ModeChanged(Normal)", "one two\n|x  three\nfour"],
      ["u", "Edited", "one two\n|  three\nfour"],
      ["Ctrl+R", "Edited", "one two\nx|  three\nfour"],
      ["a", "ModeChanged(Insert)", "one two\nx | three\nfour"],
      ["y", "Edited", "one two\nx y| three\nfour"],
      ["Esc", "ModeChanged(Normal)", "one two\nx |y three\nfour"],
      ["x", "Edited", "one two\nx | three\nfour"],
      ["I", "ModeChanged(Insert)", "one two\n|x  three\nfour"],
      ["Tab", "Edited", "one two\n\t|x  three\nfour"],
      ["Esc", "ModeChanged(Normal)", "one two\n|\tx  three\nfour"],
      ["A", "ModeChanged(Insert)", "one two\n\tx  three|\nfour"],
      ["Enter", "Edited", "one two\n\tx  three\n|\nfour"],
      ["Backspace", "Edited", "one two\n\tx  three|\nfour"],
      ["Left", "Consumed", "one two\n\tx  thre|e\nfour"],
      ["Right", "Consumed", "one two\n\tx  three|\nfour"],
      ["Up", "Consumed", "one two|\n\tx  three\nfour"],
      ["Down", "Consumed", "one two\n\tx  three|\nfour"],
      ["Home", "Consumed", "one two\n|\tx  three\nfour"],
      ["End", "Consumed", "one two\n\tx  three|\nfour"],
      ["Esc", "ModeChanged(Normal)", "one two\n\tx  thre|e\nfour"],
      ["o", "Edited", "one two\n\tx  three\n|\nfour"],
      ["z", "Edited", "one two\n\tx  three\nz|\nfour"],
      ["Esc", "ModeChanged(Normal)", "one two\n\tx  three\n|z\nfour"],
      ["O", "Edited", "one two\n\tx  three\n|\nz\nfour"],
      ["Backspace", "Edited", "one two\n\tx  three|\nz\nfour"],
      ["Delete", "Edited", "one two\n\tx  three|z\nfour"],
      ["Esc", "ModeChanged(Normal)", "one two\n\tx  thre|ez\nfour"],
      ["d", "Consumed", "one two\n\tx  thre|ez\nfour"],
      ["d", "Edited", "one two\n|four"],
      ["Ctrl+S", "SaveRequested", "one two\n|four"],
      ["3", "Consumed", "one two\n|four"],
      ["x", "Edited", "one two\n|r"],
      ["Esc", "CancelRequested { is_dirty: true }", "one two\n|r"]
    ]
  }
}
```

- [ ] **Step 4: Run it again**

Run: `cargo test -p avandar-tui-document --test key_steps`

Expected: PASS, 1 test.

- [ ] **Step 5: Write the laboratory**

It logs the key, then what the document says of itself, with one write for both.
F2 is the fence: a harness reads up to its record and needs no waiting time. With
`--fail` the key that asks to leave ends the program with an error or a panic.

Create `crates/avandar-tui-document/examples/document_lab.rs`:

```rust
//! A laboratory for editing. It shows one editable document and logs what each
//! key and paste did to it, so a harness can press real keys and check.
#[path = "document_lab/app.rs"]
mod app;
#[path = "document_lab/args.rs"]
mod args;
#[path = "document_lab/log.rs"]
mod log;

use std::error::Error;
use std::process::ExitCode;
use std::time::Duration;

use app::{App, Step};
use args::{Failure, LabArgs};
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
use avandar_tui_term::input::InputReader;
use avandar_tui_term::panic::install_panic_hook;
use avandar_tui_term::screen::{ScreenChoice, TerminalOutput};
use log::LabLog;
use ratatui::{Terminal, backend::CrosstermBackend};

/// How long one wait for an event lasts. The loop then waits again.
const EVENT_WAIT: Duration = Duration::from_secs(60);

fn main() -> ExitCode {
    let args = match args::parse_args(std::env::args().skip(1)) {
        Ok(Some(args)) => args,
        Ok(None) => {
            print!("{}", args::HELP);
            return ExitCode::SUCCESS;
        }
        Err(problem) => {
            eprintln!("document_lab: {problem}\n\n{}", args::HELP);
            return ExitCode::from(2);
        }
    };
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("document_lab: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &LabArgs) -> Result<(), Box<dyn Error>> {
    let mut log = LabLog::create(&args.log_path)?;
    install_panic_hook();
    let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen())?;
    let output = TerminalOutput::open(ScreenChoice::Stdout)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(output))?;
    let mut reader = InputReader::new();
    let mut app = App::new(args);
    terminal.draw(|frame| app.draw(frame))?;
    log.mark_ready()?;
    loop {
        let Some(event) = reader.next_event(EVENT_WAIT)? else {
            continue;
        };
        match app.handle_event(&event) {
            Step::Continue(records) => log.write_all(&records)?,
            Step::Quit => break,
            Step::Fail(Failure::Error) => return Err("asked to end with an error".into()),
            Step::Fail(Failure::Panic) => panic!("asked to panic"),
        }
        terminal.draw(|frame| app.draw(frame))?;
    }
    guard.restore()?;
    Ok(())
}
```

Create `crates/avandar-tui-document/examples/document_lab/app.rs`:

```rust
//! The laboratory's state: one document, and a line about it.

use avandar_tui_document::{
    Document, DocumentOutcome, DocumentPosition, DocumentSettings, DocumentState, editor_hints,
};
use avandar_tui_widgets::command::{KeyChord, is_press};
use avandar_tui_widgets::style::{Palette, Role, Theme};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::text::Line;
use serde_json::{Value, json};

use crate::args::{Failure, LabArgs};

const QUIT: KeyChord = KeyChord::ctrl('q');
const FENCE: KeyChord = KeyChord::plain(KeyCode::F(2));

/// What the program does after an event.
pub enum Step {
    /// Logs these records and goes on.
    Continue(Vec<Value>),
    /// Ends well.
    Quit,
    /// Ends in this way.
    Fail(Failure),
}

/// Everything on the screen.
pub struct App {
    document: DocumentState,
    failure: Option<Failure>,
    num_fences: u32,
}

impl App {
    /// The document `args` ask for, editable.
    pub fn new(args: &LabArgs) -> Self {
        let mut settings = DocumentSettings::default();
        settings.is_editable = true;
        settings.editor_style = args.style;
        Self {
            document: DocumentState::new(Document::from_text(&args.text), settings),
            failure: args.failure,
            num_fences: 0,
        }
    }

    /// Reads one event. The records say what it was and what it did.
    pub fn handle_event(&mut self, event: &Event) -> Step {
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Release => Step::Continue(Vec::new()),
            Event::Key(key) if is_press(key) && QUIT.matches(key) => Step::Quit,
            // The fence key is no event of its own: a harness reads up to its
            // record.
            Event::Key(key) if FENCE.matches(key) => {
                self.num_fences += 1;
                Step::Continue(vec![json!({"fence": self.num_fences})])
            }
            Event::Key(key) => {
                let outcome = self.document.handle_key(key);
                if let (DocumentOutcome::CancelRequested { .. }, Some(failure)) =
                    (&outcome, self.failure)
                {
                    return Step::Fail(failure);
                }
                Step::Continue(vec![record_from_key(key), self.record_document(&outcome)])
            }
            Event::Paste(text) => {
                let outcome = self.document.handle_paste(text);
                let paste = json!({"event": "paste", "text": text});
                Step::Continue(vec![paste, self.record_document(&outcome)])
            }
            _ => Step::Continue(Vec::new()),
        }
    }

    /// What the document answered, and the text with a `|` at the cursor.
    fn record_document(&mut self, outcome: &DocumentOutcome) -> Value {
        if *outcome == DocumentOutcome::SaveRequested {
            self.document.mark_saved();
        }
        let document = self.document.document();
        let cursor = self.document.cursor().unwrap_or_default();
        let end = DocumentPosition {
            line: document.num_lines(),
            offset: 0,
        };
        let before = document.source_text(DocumentPosition::default()..cursor);
        let after = document.source_text(cursor..end);
        json!({
            "part": "document",
            "outcome": format!("{outcome:?}"),
            "text": format!("{before}|{after}"),
            "mode": self.document.mode().map(|mode| format!("{mode:?}")),
        })
    }

    /// Draws one frame.
    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        let theme = Theme::from_palette(Palette::NoColor);
        let [hint_row, area] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(frame.area());
        frame.render_widget(
            Line::styled(self.hint_text(), theme.style(Role::Muted)),
            hint_row,
        );
        frame.render_widget(self.document.to_widget_mut(&theme), area);
        if let Some(position) = self.document.cursor_screen_position(area) {
            frame.set_cursor_position(position);
        }
    }

    /// `* Insert  Ctrl+S save  ...`, with the star while there are changes.
    fn hint_text(&self) -> String {
        let style = self.document.settings().editor_style;
        let Some(mode) = self.document.mode() else {
            return String::new();
        };
        let mark = if self.document.is_dirty() { "*" } else { " " };
        let hints: Vec<String> = editor_hints(style, mode)
            .iter()
            .map(|(keys, action)| format!("{keys} {action}"))
            .collect();
        format!("{mark} {mode:?}  {}", hints.join("  "))
    }
}

/// The key as it arrived, to explain a step that did something else.
fn record_from_key(key: &KeyEvent) -> Value {
    let modifiers = [
        (KeyModifiers::CONTROL, "Ctrl"),
        (KeyModifiers::ALT, "Alt"),
        (KeyModifiers::SHIFT, "Shift"),
        (KeyModifiers::SUPER, "Super"),
        (KeyModifiers::META, "Meta"),
    ]
    .into_iter()
    .filter(|(modifier, _)| key.modifiers.contains(*modifier))
    .map(|(_, name)| name)
    .collect::<Vec<_>>()
    .join("+");
    json!({
        "event": "key",
        "code": format!("{:?}", key.code),
        "modifiers": modifiers,
        "kind": format!("{:?}", key.kind),
    })
}
```

Create `crates/avandar-tui-document/examples/document_lab/args.rs`:

```rust
//! The laboratory's command line.

use avandar_tui_document::EditorStyle;

/// What `--help` prints.
pub const HELP: &str = "\
Edit one document, and log what every key and paste did to it.

Usage: document_lab --log <path> [--style nano|vim] [--text <text>]
                    [--fail error|panic]

Options:
  --log <path>   Write one JSON object per line to this file. An empty file
                 <path>.ready appears once the terminal is set up.
  --style <name> The keys: nano, or vim. Default: nano
  --text <text>  The document at the start. Default: a few lines
  --fail <how>   When a key asks to leave, end with an error or with a panic.
                 Without this, the log only notes that it asked
  -h, --help     Show this help

Keys: F2 writes a numbered fence to the log, Ctrl+Q quits. Every other key goes
to the document. Saving only notes that the text was saved.
";

const DEFAULT_TEXT: &str = "Type here.\n\nNothing is written to a file.\n";

/// How the laboratory fails when it is asked to.
#[derive(Clone, Copy)]
pub enum Failure {
    /// An error comes back through `main`.
    Error,
    /// The interface panics.
    Panic,
}

/// What the command line asks for.
pub struct LabArgs {
    /// Where the log goes.
    pub log_path: String,
    /// The keys.
    pub style: EditorStyle,
    /// The document at the start.
    pub text: String,
    /// What a key that asks to leave causes.
    pub failure: Option<Failure>,
}

/// The arguments, or `None` when help was asked for.
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<LabArgs>, String> {
    let mut args = args.into_iter();
    let mut lab_args = LabArgs {
        log_path: String::new(),
        style: EditorStyle::Nano,
        text: DEFAULT_TEXT.to_owned(),
        failure: None,
    };
    while let Some(arg) = args.next() {
        let mut take_value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--log" => lab_args.log_path = take_value()?,
            "--text" => lab_args.text = take_value()?,
            "--style" => lab_args.style = style_from_name(&take_value()?)?,
            "--fail" => lab_args.failure = Some(failure_from_name(&take_value()?)?),
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    if lab_args.log_path.is_empty() {
        return Err("--log <path> is missing".to_owned());
    }
    Ok(Some(lab_args))
}

fn style_from_name(name: &str) -> Result<EditorStyle, String> {
    match name {
        "nano" => Ok(EditorStyle::Nano),
        "vim" => Ok(EditorStyle::Vim),
        _ => Err(format!("no style is called '{name}'")),
    }
}

fn failure_from_name(name: &str) -> Result<Failure, String> {
    match name {
        "error" => Ok(Failure::Error),
        "panic" => Ok(Failure::Panic),
        _ => Err(format!("no way to fail is called '{name}'")),
    }
}
```

Create `crates/avandar-tui-document/examples/document_lab/log.rs`:

```rust
//! The log a harness reads: one JSON object per line, flushed at once.

use std::fs::File;
use std::io::{self, Write};

use serde_json::{Value, json};

/// The open log.
pub struct LabLog {
    file: File,
    ready_path: String,
}

impl LabLog {
    /// Creates the file, empty.
    pub fn create(path: &str) -> io::Result<Self> {
        Ok(Self {
            file: File::create(path)?,
            ready_path: format!("{path}.ready"),
        })
    }

    /// Writes all of `records` with one call, so that a reader never sees half
    /// of what one event caused.
    pub fn write_all(&mut self, records: &[Value]) -> io::Result<()> {
        let mut lines = String::new();
        for record in records {
            lines.push_str(&record.to_string());
            lines.push('\n');
        }
        self.file.write_all(lines.as_bytes())
    }

    /// Says that the terminal is set up and keys are being read.
    pub fn mark_ready(&mut self) -> io::Result<()> {
        self.write_all(&[json!({"kind": "ready"})])?;
        File::create(&self.ready_path).map(drop)
    }
}
```

- [ ] **Step 6: Write the scenarios**

In tmux a key that follows an Esc at once arrives as that key with Alt. So the
fence after an Esc is pressed only when the record of the Esc is there. Every run
of the laboratory ends with a look at the terminal's modes.

Create `rig/xterm/src/labs/document_lab/expected.mjs`:

```js
/** What each key and paste must do to the laboratory's document. */

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

/**
 * For each style, the text at the start and the steps: the chord as the crate
 * prints it, what the document answers, and the text after it with a `|` where
 * the cursor is.
 */
export const KEY_STEPS = JSON.parse(
  readFileSync(new URL('./key_steps.json', import.meta.url), 'utf8'),
);

/** A paste long enough for Windows, where it is a burst of keys. */
export const PASTE = 'first line\nsecond line';

/** The document before the paste. */
export const PASTE_START = 'ab';

/**
 * The ways the laboratory ends: its arguments, the chord that ends it, and
 * whether it reports a failure. Ctrl+X asks an editor to leave.
 */
export const EXITS = Object.freeze({
  clean: { programArgs: [], chord: 'Ctrl+Q', isFailure: false },
  error: { programArgs: ['--fail', 'error'], chord: 'Ctrl+X', isFailure: true },
  panic: { programArgs: ['--fail', 'panic'], chord: 'Ctrl+X', isFailure: true },
});

/** The arguments that start the laboratory with `text`. */
export function buildLabArgs(style, text) {
  return ['--style', style, '--text', text];
}

/** What the document said about itself in a step, or an empty record. */
export function findDocument(records) {
  return records.findLast((record) => record.part === 'document') ?? {};
}

/** Checks one step of `KEY_STEPS` against the records it caused. */
export function assertKeyStep(records, [chord, outcome, text]) {
  const document = findDocument(records);
  assert.deepEqual(
    { outcome: document.outcome, text: document.text },
    { outcome, text },
    `${chord}: ${JSON.stringify(records)}`,
  );
}

/** Checks that a paste arrived whole and was one edit, in vim's normal mode too. */
export function assertPaste(records) {
  assert.deepEqual(records[0], { event: 'paste', text: PASTE });
  assert.equal(records.length, 2, 'a paste must be one edit');
  assertKeyStep(records, ['a paste', 'Edited', `${PASTE}|${PASTE_START}`]);
}
```

Create `rig/xterm/src/labs/document_lab/session.mjs`:

```js
/** Runs the document laboratory once and checks that it gives the terminal back. */

import assert from 'node:assert/strict';

import { waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';

/**
 * Starts the laboratory with `programArgs`, runs `runSteps` once it reads keys,
 * and presses `lastKey`. After that it must have failed or not, as `isFailure`
 * says, and must leave no mode on.
 */
export function withDocumentLab(runtime, lab, runSteps) {
  const { label, programArgs, lastKey = 'Control+q', isFailure = false } = lab;
  return withManagedSession(runtime, programArgs, async (context) => {
    await waitForProbeReady(context.logPath, context.timeoutMs, context.session.exitPromise);
    const result = await runSteps(context);
    await context.bridge.page.keyboard.press(lastKey);
    const { exitCode, signal } = await context.session.waitForExit(context.timeoutMs);
    const modes = await context.bridge.getTerminalState(context.timeoutMs);
    assert.equal(modes.bracketedPasteMode, false, 'pastes must be plain again');
    assert.equal(modes.mouseTrackingMode, 'none', 'no mouse mode may be left on');
    assert.equal(exitCode !== 0 || Boolean(signal), isFailure, `${label} ended with ${exitCode}`);
    return { scenario: label, exitCode, ...result };
  }, label);
}
```

Create `rig/xterm/src/labs/document_lab/scenarios.mjs`:

```js
/** Real keys and pastes in the document laboratory, and its ways to end. */

import { chordToPlaywrightKey } from '../widget_lab/chord_keys.mjs';
import { pasteText, pressKey, runAwaitedStep } from '../widget_lab/steps.mjs';
import {
  assertKeyStep, assertPaste, buildLabArgs, EXITS, findDocument, KEY_STEPS, PASTE, PASTE_START,
} from './expected.mjs';
import { withDocumentLab } from './session.mjs';

/** Presses every key of `style` and checks what each did. */
export function runKeysScenario(runtime, style) {
  const { text, steps } = KEY_STEPS[style];
  const lab = { label: style, programArgs: buildLabArgs(style, text) };
  return withDocumentLab(runtime, lab, async (context) => {
    for (const step of steps) {
      assertKeyStep(await pressChord(context, step[0]), step);
    }
    return { numSteps: steps.length };
  });
}

/** Presses one chord. In tmux a fence right after an Esc would make one key of the two. */
function pressChord(context, chord) {
  const key = chordToPlaywrightKey(chord);
  if (chord !== 'Esc') return pressKey(context, key);
  const press = () => context.bridge.page.keyboard.press(key);
  return runAwaitedStep(context, press, (record) => record.part === 'document', chord);
}

/** Pastes two lines into each style. */
export async function runPasteScenario(runtime) {
  const styles = Object.keys(KEY_STEPS);
  for (const style of styles) {
    const lab = { label: `paste-${style}`, programArgs: buildLabArgs(style, PASTE_START) };
    await withDocumentLab(runtime, lab, async (context) => {
      const isArrived = (records) => findDocument(records).text !== undefined;
      assertPaste(await pasteText(context, PASTE, isArrived));
    });
  }
  return { scenario: 'paste', styles };
}

/** Ends the laboratory in each way. */
export async function runExitsScenario(runtime) {
  const exitCodes = {};
  for (const [name, { chord, ...exit }] of Object.entries(EXITS)) {
    const lab = { ...exit, label: `exit-${name}`, lastKey: chordToPlaywrightKey(chord) };
    const { exitCode } = await withDocumentLab(runtime, lab, async () => {});
    exitCodes[name] = exitCode;
  }
  return { scenario: 'exits', exitCodes };
}
```

Create `rig/xterm/src/labs/document_lab.mjs`:

```js
/** The document laboratory: every key of both editor styles, and pastes. */

import { runExitsScenario, runKeysScenario, runPasteScenario } from './document_lab/scenarios.mjs';

const EVERYWHERE = Object.freeze({
  isInAll: true,
  tmux: ['none', 'stock', 'full'],
  platforms: ['linux', 'macos', 'windows'],
});

export default Object.freeze({
  package: 'avandar-tui-document',
  features: [],
  summary: 'Editing with the keys of nano and of vim',
  defaultScenario: 'all',
  timeoutMs: 20000,
  scenarios: {
    nano: {
      ...EVERYWHERE,
      summary: 'Every key of nano style does its edit',
      run: (runtime) => runKeysScenario(runtime, 'nano'),
    },
    vim: {
      ...EVERYWHERE,
      summary: 'Every key of vim style does its edit',
      run: (runtime) => runKeysScenario(runtime, 'vim'),
    },
    paste: {
      ...EVERYWHERE,
      summary: 'A paste of two lines is one edit in both styles',
      run: runPasteScenario,
    },
    exits: {
      ...EVERYWHERE,
      summary: 'No mode is left on after a quit, an error and a panic',
      run: runExitsScenario,
    },
  },
  ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
});
```

- [ ] **Step 7: Run them in xterm.js, alone and in tmux**

```sh
just xterm document_lab
just xterm-tmux stock document_lab
just xterm-tmux full document_lab
```

Expected: PASS for `nano` with 32 steps, `vim` with 60, `paste` in both styles and
`exits`, where only `clean` has the exit code 0. A step that fails names its chord
and prints what arrived.

- [ ] **Step 8: Commit**

```sh
git add Cargo.lock crates/avandar-tui-document rig/xterm
git commit -m "test(document): press every editor key in xterm.js"
```

### Task 6: Every key, in Orca and iTerm2

**Files:**

- Create: `rig/orca/labs/document_lab.mjs`,
  `rig/orca/labs/document_lab/session.mjs`,
  `rig/orca/labs/document_lab/scenarios.mjs`,
  `rig/iterm2/driver/labs/document_lab.py`, and in
  `rig/iterm2/driver/labs/document_scenarios/`: `__init__.py`, `session.py`,
  `keys.py`
- Test: `rig/orca/test/document_lab.test.mjs`,
  `rig/iterm2/tests/test_document_scenarios_unit.py`

- [ ] **Step 1: Write the failing tests**

They run each scenario on a pretended laboratory. Nothing opens.

Create `rig/orca/test/document_lab.test.mjs`:

```js
import assert from 'node:assert/strict';
import { appendFileSync, writeFileSync } from 'node:fs';
import test from 'node:test';

import { readCommandPaths } from './command_paths.mjs';

import { KEY_STEPS, PASTE } from '../../xterm/src/labs/document_lab/expected.mjs';
import { runExitsScenario, runKeysScenario, runPasteScenario } from '../labs/document_lab/scenarios.mjs';
import { chordToBytes, textToPasteBytes } from '../labs/widget_lab/key_bytes.mjs';

const FENCE = chordToBytes('F2');
const QUIT = chordToBytes('Ctrl+Q');

/**
 * A laboratory that answers each send with the records `answerBytes` returns,
 * or ends with the exit status it returns.
 */
function createRuntime(answerBytes) {
  let paths = null;
  const commands = [];
  const record = (value) => appendFileSync(paths.logPath, `${JSON.stringify(value)}\n`);
  const driver = {
    async create(command) {
      commands.push(command);
      paths = readCommandPaths(command);
      writeFileSync(paths.logPath, '{"kind":"ready"}\n');
      writeFileSync(`${paths.logPath}.ready`, '');
      return 'term_test';
    },
    async send(_handle, text) {
      if (text === QUIT) return writeFileSync(paths.exitPath, '0');
      const bytes = text.endsWith(FENCE) ? text.slice(0, -FENCE.length) : text;
      const answer = bytes === '' ? [] : answerBytes(bytes);
      if (typeof answer === 'string') return writeFileSync(paths.exitPath, answer);
      answer.forEach(record);
      return text.endsWith(FENCE) ? record({ fence: 1 }) : undefined;
    },
    async waitExit() {},
    async close() {},
  };
  return {
    commands,
    program: 'document_lab', binaryPath: '/bin/document_lab', programArgs: [], tmuxMode: null,
    timeoutMs: 10_000, driver,
  };
}

/** Answers each send with what the next step of `style` expects. */
function answerSteps(style, sentBytes) {
  let index = 0;
  return (bytes) => {
    sentBytes.push(bytes);
    const [, outcome, text] = KEY_STEPS[style].steps[index];
    index += 1;
    return [{ event: 'key' }, { part: 'document', outcome, text }];
  };
}

test('every key of both styles is sent as Orca sends it', async () => {
  for (const [style, chord, bytes] of [
    ['nano', 'Alt+Left', '\x1b[1;3D'], ['nano', 'Delete', '\x1b[3~'], ['nano', 'Ctrl+End', '\x1b[1;5F'],
    ['vim', 'Esc', '\x1b'], ['vim', '^', '^'], ['vim', 'Ctrl+R', '\x12'],
  ]) {
    const sentBytes = [];
    const runtime = createRuntime(answerSteps(style, sentBytes));
    const report = await runKeysScenario(runtime, style);
    assert.equal(report.numSteps, KEY_STEPS[style].steps.length);
    assert.match(runtime.commands[0], new RegExp(`'--style' '${style}'`));
    assert.equal(sentBytes[KEY_STEPS[style].steps.findIndex((step) => step[0] === chord)], bytes, chord);
  }
});

test('a key that does something else is refused', async () => {
  const answer = () => [{ part: 'document', outcome: 'Ignored', text: '|one two\nthree\n' }];
  await assert.rejects(runKeysScenario(createRuntime(answer), 'nano'), /Right: /);
});

test('a paste must arrive whole, as one edit', async () => {
  const text = `${PASTE}|ab`;
  const paste = { event: 'paste', text: PASTE };
  const edit = { part: 'document', outcome: 'Edited', text };
  const answer = (records) => (bytes) => {
    assert.equal(bytes, textToPasteBytes(PASTE));
    return records;
  };
  const report = await runPasteScenario(createRuntime(answer([paste, edit])));
  assert.deepEqual(report.styles, ['nano', 'vim']);
  await assert.rejects(runPasteScenario(createRuntime(answer([paste, edit, edit]))), /one edit/);
});

test('an error and a panic must end the laboratory with a failure', async () => {
  const runtime = createRuntime(() => '101');
  const report = await runExitsScenario(runtime);
  assert.deepEqual(report.exitCodes, { clean: 0, error: 101, panic: 101 });
  assert.match(runtime.commands[1], /'--fail' 'error'/);
  assert.match(runtime.commands[2], /'--fail' 'panic'/);
  await assert.rejects(runExitsScenario(createRuntime(() => '0')), /ended with 0 after Ctrl\+X/);
});
```

Use the runner's `readCommandPaths` for both files. After the fixture
passes, run `node --test "rig/orca/test/*.test.mjs"`. Require the whole
suite to pass and check that this fake has no direct or computed matcher
for the log or exit path. Keep the runner's quoted-directory test.

Create `rig/iterm2/tests/test_document_scenarios_unit.py`:

```python
"""What the document laboratory's scenarios press in iTerm2, and what they refuse."""

from __future__ import annotations

from collections.abc import Callable, Iterator, Sequence
from contextlib import contextmanager
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs.document_scenarios import keys, session  # noqa: E402
from driver.labs.widget_scenarios.session import Record, WidgetLab  # noqa: E402
from driver.scenarios.runtime_context import ScenarioRuntimeContext  # noqa: E402
from driver.vnc_input import ModifierMap  # noqa: E402

MODIFIERS = ModifierMap(option_key="meta", command_key="alt")
FENCE = ("key", "f2")


class FakeLab:
    """A laboratory that logs the next of `answers` for each press, and what it was asked."""

    def __init__(self, answers: Sequence[Sequence[Record]] = ()) -> None:
        self.presses: list[tuple[str, ...]] = []
        self.runs: list[tuple[list[str], str]] = []
        self._answers = iter(answers)

    def run(self, scenario: Callable[..., dict[str, object]]) -> dict[str, object]:
        """Runs a scenario on this laboratory."""
        context = ScenarioRuntimeContext(
            vm=mock.Mock(), vnc=mock.Mock(), program="document_lab", guest_program_path="/lab",
            tmux_mode=None, guest_tmux_stocks={}, timeout_ms=200, extra_args=["--extra"],
        )
        with mock.patch.object(session, "open_widget_lab", self._open):
            return scenario(context)

    @contextmanager
    def _open(
        self, context: ScenarioRuntimeContext, _label: str, last_chord: str,
    ) -> Iterator[WidgetLab]:
        self.runs.append((context.extra_args, last_chord))
        with tempfile.TemporaryDirectory() as directory:
            log_path = Path(directory) / "lab.jsonl"
            log_path.touch()
            vnc = mock.Mock(run_tokens=lambda tokens: self._press(tuple(tokens), log_path))
            window = mock.Mock(host_log_path=log_path, host_exit_path=Path(directory) / "exit.json")
            yield WidgetLab(context, vnc, window, MODIFIERS, [], mock.Mock())

    def _press(self, tokens: tuple[str, ...], log_path: Path) -> None:
        has_fence = tokens[-2:] == FENCE
        pressed = tokens[:-2] if has_fence else tokens
        records = list(next(self._answers)) if pressed else []
        if pressed:
            self.presses.append(pressed)
        with log_path.open("a", encoding="utf-8") as log:
            for record in [*records, *([{"fence": 1}] if has_fence else [])]:
                log.write(json.dumps(record) + "\n")


def answer_steps(style: str) -> list[list[Record]]:
    """What a laboratory logs when every key of `style` does its edit."""
    return [
        [
            {"event": "key", "code": chord, "modifiers": ""},
            {"part": "document", "outcome": outcome, "text": text},
        ]
        for chord, outcome, text in keys.KEY_STEPS[style]["steps"]
    ]


class KeyTests(unittest.TestCase):
    def test_every_key_is_pressed_in_order(self) -> None:
        scenarios = {"nano": keys.run_nano_scenario, "vim": keys.run_vim_scenario}
        for style, chord, tokens in (
            ("nano", "Alt+Left", ("keydown", "meta", "key", "left", "keyup", "meta")),
            ("nano", "Page Down", ("key", "pgdn")),
            ("nano", "Ctrl+K", ("keydown", "ctrl", "key", "k", "keyup", "ctrl")),
            ("vim", "Esc", ("key", "esc")),
            ("vim", "^", ("keydown", "shift", "key", "6", "keyup", "shift")),
        ):
            lab = FakeLab(answer_steps(style))
            report = lab.run(scenarios[style])
            steps = keys.KEY_STEPS[style]["steps"]
            self.assertEqual(len(lab.presses), len(steps))
            self.assertEqual(lab.presses[[step[0] for step in steps].index(chord)], tokens, chord)
            self.assertEqual(report["arrivals"][chord], [chord, ""])
            text = keys.KEY_STEPS[style]["text"]
            self.assertEqual(lab.runs, [(["--style", style, "--text", text, "--extra"], "Ctrl+Q")])

    def test_a_key_that_does_something_else_is_refused(self) -> None:
        answers = answer_steps("nano")
        answers[2] = [{"event": "key", "code": "Left", "modifiers": ""}, answers[0][1]]
        with self.assertRaisesRegex(DriverRuntimeError, r"Alt\+Right gave"):
            FakeLab(answers).run(keys.run_nano_scenario)


class PasteTests(unittest.TestCase):
    def test_a_paste_must_be_one_edit(self) -> None:
        paste = {"event": "paste", "text": keys.PASTE}
        edit = {"part": "document", "outcome": "Edited", "text": f"{keys.PASTE}|ab"}
        lab = FakeLab([[paste, edit]] * 2)
        report = lab.run(keys.run_paste_scenario)
        self.assertEqual(report["styles"], ["nano", "vim"])
        self.assertEqual(lab.presses, [("keydown", "alt", "key", "v", "keyup", "alt")] * 2)
        self.assertEqual([args[1] for args, _ in lab.runs], ["nano", "vim"])
        with self.assertRaisesRegex(DriverRuntimeError, "one edit in nano"):
            FakeLab([[paste, edit, edit]]).run(keys.run_paste_scenario)


class ExitTests(unittest.TestCase):
    def test_each_way_to_end_is_asked_for(self) -> None:
        lab = FakeLab()
        self.assertEqual(lab.run(keys.run_exits_scenario)["exits"], ["clean", "error", "panic"])
        self.assertEqual(lab.runs, [
            (["--extra"], "Ctrl+Q"),
            (["--fail", "error", "--extra"], "Ctrl+X"),
            (["--fail", "panic", "--extra"], "Ctrl+X"),
        ])


if __name__ == "__main__":
    unittest.main()
```

- [ ] **Step 2: Run them**

```sh
node --test rig/orca/test/document_lab.test.mjs
python3 -m unittest discover -s rig/iterm2/tests -p 'test_document*.py'
```

Expected: FAIL twice: "Cannot find module" with
`rig/orca/labs/document_lab/scenarios.mjs`, and "No module named
'driver.labs.document_scenarios'" or "cannot import name 'keys'".

- [ ] **Step 3: Write the Orca scenarios**

Orca's command line sends bytes, so a chord is sent as xterm.js would send it.
Nothing there reads a terminal's modes: `exits` checks the exit codes, and that no
mode stays on in Orca is what `term_lab` proves for the same guard.

Create `rig/orca/labs/document_lab/session.mjs`:

```js
/** Bytes sent to the document laboratory in Orca, and the records it wrote for them. */

import assert from 'node:assert/strict';

import { withOrcaSession } from '../support/terminal_session.mjs';
import { chordToBytes } from '../widget_lab/key_bytes.mjs';

const FENCE = chordToBytes('F2');

/** What xterm.js sends for Option with an arrow. */
const OPTION_ARROWS = Object.freeze({ 'Alt+Left': '\x1b[1;3D', 'Alt+Right': '\x1b[1;3C' });

/** Sends one chord as Orca sends it, and returns its records. */
export function pressChord(session, chord) {
  const bytes = OPTION_ARROWS[chord] ?? chordToBytes(chord);
  return chord === 'Esc' ? runAwaitedStep(session, bytes) : runFencedStep(session, bytes);
}

/** Sends `bytes` and F2, and returns what the laboratory logged before the fence. */
export async function runFencedStep(session, bytes) {
  const numRecords = session.readRecords().length;
  await session.send(`${bytes}${FENCE}`);
  return waitForFence(session, numRecords, bytes);
}

/** The same with the fence sent once a record has arrived. tmux would join it to an Esc. */
async function runAwaitedStep(session, bytes) {
  const numRecords = session.readRecords().length;
  await session.send(bytes);
  await session.waitForRecords(
    (records) => (records.length > numRecords ? true : null), `a record of ${JSON.stringify(bytes)}`,
  );
  await session.send(FENCE);
  return waitForFence(session, numRecords, bytes);
}

function waitForFence(session, numRecords, bytes) {
  return session.waitForRecords((records) => {
    const newRecords = records.slice(numRecords);
    const fenceIndex = newRecords.findIndex((record) => record.fence !== undefined);
    return fenceIndex < 0 ? null : newRecords.slice(0, fenceIndex);
  }, `the fence after ${JSON.stringify(bytes)}`);
}

/**
 * Starts the laboratory with `programArgs`, runs `runSteps` once it reads keys,
 * and sends `chord`. After that it must have failed or not, as `isFailure` says.
 */
export function withDocumentLab(runtime, lab, runSteps) {
  const { programArgs, chord = 'Ctrl+Q', isFailure = false } = lab;
  return withOrcaSession(runtime, [...programArgs, ...runtime.programArgs], async (session) => {
    await session.waitForReady();
    const result = await runSteps(session);
    await session.send(chordToBytes(chord));
    const exitCode = await session.waitForExit();
    assert.equal(exitCode !== 0, isFailure, `the laboratory ended with ${exitCode} after ${chord}`);
    return { exitCode, ...result };
  });
}
```

Create `rig/orca/labs/document_lab/scenarios.mjs`:

```js
/** Keys and pastes sent to the document laboratory in Orca, checked over its own records. */

import {
  assertKeyStep, assertPaste, buildLabArgs, EXITS, KEY_STEPS, PASTE, PASTE_START,
} from '../../../xterm/src/labs/document_lab/expected.mjs';
import { textToPasteBytes } from '../widget_lab/key_bytes.mjs';
import { pressChord, runFencedStep, withDocumentLab } from './session.mjs';

/** Sends every key of `style` and checks what each did. */
export async function runKeysScenario(runtime, style) {
  const { text, steps } = KEY_STEPS[style];
  await withDocumentLab(runtime, { programArgs: buildLabArgs(style, text) }, async (session) => {
    for (const step of steps) {
      assertKeyStep(await pressChord(session, step[0]), step);
    }
  });
  return { scenario: style, numSteps: steps.length };
}

/** Pastes two lines into each style. */
export async function runPasteScenario(runtime) {
  const styles = Object.keys(KEY_STEPS);
  for (const style of styles) {
    const lab = { programArgs: buildLabArgs(style, PASTE_START) };
    await withDocumentLab(runtime, lab, async (session) => {
      assertPaste(await runFencedStep(session, textToPasteBytes(PASTE)));
    });
  }
  return { scenario: 'paste', styles };
}

/** Ends the laboratory in each way. Orca has no command that reads a terminal's modes. */
export async function runExitsScenario(runtime) {
  const exitCodes = {};
  for (const [name, exit] of Object.entries(EXITS)) {
    const { exitCode } = await withDocumentLab(runtime, exit, async () => {});
    exitCodes[name] = exitCode;
  }
  return { scenario: 'exits', exitCodes };
}
```

Create `rig/orca/labs/document_lab.mjs`:

```js
/** The document laboratory in live Orca, driven by keys and pastes as Orca sends them. */

import { runExitsScenario, runKeysScenario, runPasteScenario } from './document_lab/scenarios.mjs';

const EVERYWHERE = Object.freeze({ isInAll: true, tmux: ['none', 'stock', 'full'] });

export default Object.freeze({
  summary: 'Editing with the keys of nano and of vim',
  defaultScenario: 'all',
  scenarios: {
    nano: {
      ...EVERYWHERE,
      summary: 'Every key of nano style does its edit',
      run: (runtime) => runKeysScenario(runtime, 'nano'),
    },
    vim: {
      ...EVERYWHERE,
      summary: 'Every key of vim style does its edit',
      run: (runtime) => runKeysScenario(runtime, 'vim'),
    },
    paste: {
      ...EVERYWHERE,
      summary: 'A paste of two lines is one edit in both styles',
      run: runPasteScenario,
    },
    exits: {
      ...EVERYWHERE,
      summary: 'A quit, an error and a panic end it',
      run: runExitsScenario,
    },
  },
});
```

- [ ] **Step 4: Write the iTerm2 scenarios**

They use the widget laboratory's window and keyboard with the arguments of this
one. That session already fails when a mode stays on. The report has what each key
arrived as, for `docs/terminals.md`.

Create `rig/iterm2/driver/labs/document_scenarios/__init__.py`:

```python
"""What the document laboratory's scenarios press in iTerm2, and what must come back."""
```

Create `rig/iterm2/driver/labs/document_scenarios/session.py`:

```python
"""One session of the document laboratory in iTerm2, on the widget laboratory's keyboard."""

from __future__ import annotations

from collections.abc import Sequence
from contextlib import AbstractContextManager
import dataclasses

from driver.labs.widget_scenarios.session import Record, WidgetLab, open_widget_lab
from driver.scenarios.runtime_context import ScenarioRuntimeContext


def open_document_lab(
    context: ScenarioRuntimeContext, label: str, program_args: Sequence[str], last_chord: str = "Ctrl+Q",
) -> AbstractContextManager[WidgetLab]:
    """Runs the laboratory with `program_args` until `last_chord`, and checks how it ends.

    After Ctrl+Q it must end with 0, and after Ctrl+X, which asks an editor to leave,
    with a failure. No mode may be left on after either.
    """
    context = dataclasses.replace(context, extra_args=[*program_args, *context.extra_args])
    return open_widget_lab(context, label, last_chord=last_chord)


def press_chord(lab: WidgetLab, chord: str) -> list[Record]:
    """Presses one chord and returns its records."""
    if chord == "Esc":
        # In tmux a fence right after an Esc would make one key of the two.
        return lab.run_until_logged(("key", "esc"), chord)
    return lab.press(chord)


def find_document(records: Sequence[Record]) -> Record:
    """Returns what the document last said about itself in a step, or an empty record."""
    return next((record for record in reversed(records) if record.get("part") == "document"), {})
```

Create `rig/iterm2/driver/labs/document_scenarios/keys.py`:

```python
"""Every key of both editor styles, a paste, and the ways the laboratory ends."""

from __future__ import annotations

import json

from driver.labs.document_scenarios.session import find_document, open_document_lab, press_chord
from driver.labs.support import REPOSITORY_ROOT
from driver.labs.widget_scenarios.session import find_key, require
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import build_chord_tokens

# For each style, the text at the start and the steps: the chord as the crate prints it,
# what the document answers, and the text after it with a `|` where the cursor is.
KEY_STEPS = json.loads(
    (REPOSITORY_ROOT / "rig/xterm/src/labs/document_lab/key_steps.json").read_text(encoding="utf-8")
)

PASTE = "first line\nsecond line"
PASTE_START = "ab"

# The ways the laboratory ends: its arguments and the chord that ends it.
EXITS = {
    "clean": ((), "Ctrl+Q"),
    "error": (("--fail", "error"), "Ctrl+X"),
    "panic": (("--fail", "panic"), "Ctrl+X"),
}


def _build_lab_args(style: str, text: str) -> tuple[str, ...]:
    return ("--style", style, "--text", text)


def _run_keys(context: ScenarioRuntimeContext, style: str) -> dict[str, object]:
    text, steps = KEY_STEPS[style]["text"], KEY_STEPS[style]["steps"]
    arrivals = {}
    with open_document_lab(context, style, _build_lab_args(style, text)) as lab:
        for chord, *expected in steps:
            records = press_chord(lab, chord)
            document = find_document(records)
            answered = [document.get("outcome"), document.get("text")]
            require(answered == expected, f"{chord} gave {answered}, not {expected}: {records}.")
            key = find_key(records)
            arrivals[chord] = [key.get("code"), key.get("modifiers")]
    return {"scenario": style, "numSteps": len(steps), "arrivals": arrivals, "passed": True}


def run_nano_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Every key of nano style does its edit."""
    return _run_keys(context, "nano")


def run_vim_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Every key of vim style does its edit."""
    return _run_keys(context, "vim")


def run_paste_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """A paste of two lines is one edit in both styles."""
    clipboard = context.vm.read_guest_clipboard()
    try:
        context.vm.write_guest_clipboard(PASTE)
        for style in KEY_STEPS:
            with open_document_lab(context, f"paste_{style}", _build_lab_args(style, PASTE_START)) as lab:
                command_v = build_chord_tokens("v", (lab.modifiers.command_key,))
                records = lab.run_until_logged(command_v, "Command+V")
                require({"event": "paste", "text": PASTE} in records, f"No paste arrived: {records}.")
                document = find_document(records)
                pasted = [len(records), document.get("outcome"), document.get("text")]
                expected = [2, "Edited", f"{PASTE}|{PASTE_START}"]
                require(pasted == expected, f"A paste must be one edit in {style}: {records}.")
    finally:
        context.vm.write_guest_clipboard(clipboard)
    return {"scenario": "paste", "styles": list(KEY_STEPS), "passed": True}


def run_exits_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """No mode is left on after a quit, an error and a panic."""
    for name, (program_args, last_chord) in EXITS.items():
        with open_document_lab(context, f"exit_{name}", program_args, last_chord):
            pass
    return {"scenario": "exits", "exits": list(EXITS), "passed": True}
```

Create `rig/iterm2/driver/labs/document_lab.py`:

```python
"""The document laboratory in iTerm2, driven through a real keyboard and pasteboard."""

from __future__ import annotations

from driver.labs.document_scenarios.keys import (
    run_exits_scenario,
    run_nano_scenario,
    run_paste_scenario,
    run_vim_scenario,
)

DEFAULT_SCENARIO = "all"
SCENARIOS = {
    "nano": run_nano_scenario,
    "vim": run_vim_scenario,
    "paste": run_paste_scenario,
    "exits": run_exits_scenario,
}
IN_ALL = tuple(SCENARIOS)
```

- [ ] **Step 5: Run the tests again**

Run the two commands of Step 2.

Expected: PASS, 4 tests in each.

- [ ] **Step 6: Commit**

```sh
git add rig/orca rig/iterm2
git commit -m "test(document): press every editor key in Orca and iTerm2"
```

### Task 7: Finish

**Files:**

- Change: `src/lib.rs`, `README.md`, the root `README.md`, `docs/document.md`,
  `docs/architecture.md`, `docs/decisions.md`, `docs/terminals.md`
- Delete: `docs/plans/m9b-document-editing.md`

- [ ] **Step 1: Write the docs**

The README's example is compiled and run as a doc test.

In `crates/avandar-tui-document/README.md`, replace:

```markdown
opening the file or address under the cursor.
```

with:

```markdown
opening the file or address under the cursor. A plain text can be edited, with
the keys of nano or of vim.
```

In `crates/avandar-tui-document/README.md`, replace:

```markdown
| Documents, logs, targets | nothing | The view, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |
```

with:

```markdown
| Documents, editing, logs, targets | nothing | The view, the editor, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |
```

In `crates/avandar-tui-document/README.md`, replace:

```markdown
one line, and an emoji family is whole.
```

with:

````markdown
one line, and an emoji family is whole.

## Editing

A document is read-only until the app says otherwise. Then keys and pastes
change it, and the app still decides when it is saved and closed:

```rust
use avandar_tui_document::{
    Document, DocumentOutcome, DocumentSettings, DocumentState, EditorStyle,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

let mut settings = DocumentSettings::default();
settings.is_editable = true;
settings.editor_style = EditorStyle::Nano;
let mut state = DocumentState::new(Document::from_text("two\n"), settings);

let _ = state.handle_paste("one\n");
assert!(state.is_dirty());

let mut saved = String::new();
match state.handle_key(&KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)) {
    DocumentOutcome::SaveRequested => {
        saved = state.text().unwrap().into_owned();
        state.mark_saved();
    }
    DocumentOutcome::CancelRequested { is_dirty } => println!("ask first: {is_dirty}"),
    _ => {}
}
assert_eq!(saved, "one\ntwo\n");
```

| Action | Nano | Vim, normal mode |
| --- | --- | --- |
| Characters, rows | Arrows | `h` `j` `k` `l`, arrows |
| Words | Alt+Left, Alt+Right | `w` `b` `e` |
| Ends of the row | Home, End, Ctrl+A, Ctrl+E | `0` `^` `$` |
| Half a page | | Ctrl+D, Ctrl+U |
| A page | Page Up, Page Down, Ctrl+Y, Ctrl+V | Page Up, Page Down |
| Ends of the document | Ctrl+Home, Ctrl+End | `gg` `G` |
| Start typing | always | `i` `a` `I` `A` `o` `O` |
| Stop typing | | Esc |
| Delete | Backspace, Delete, Ctrl+D | `x`, `dd` |
| Cut a line, put it back | Ctrl+K, Ctrl+U | |
| Undo, redo | Ctrl+Z, Ctrl+R | `u`, Ctrl+R |
| Save | Ctrl+O, Ctrl+S | Ctrl+S |
| Leave | Ctrl+X | Esc with nothing pending |

These are the keys that arrive in every terminal the toolkit is tested in. Motions,
`x` and `dd` take counts. A key that is not here is `Ignored`, so your own chords
still reach your app. `editor_hints` has the most important ones for a status line.

What was not edited stays byte for byte the same, line endings included. Undo
takes back a run of typing at once, and a document is dirty only while it differs
from what was saved. Markdown is edited as its source, in a plain-text document.
````

In `crates/avandar-tui-document/README.md`, replace:

```markdown

- A path with a space in it is not recognized in a text.
```

with:

```markdown

- There is no selection, search or replace in the editor, and of vim's operators
  it has `dd` only.
- A path with a space in it is not recognized in a text.
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
//! and opening the file or address a text names.
```

with:

```rust
//! and opening the file or address a text names. A plain text can be edited.
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
//! | Documents, logs, targets | nothing | The view, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |
```

with:

```rust
//! | Documents, editing, logs, targets | nothing | The view, the editor, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
//! # }
//! ```
//!
```

with:

```rust
//! # }
//! ```
//!
//! # Editing
//!
//! With [`DocumentSettings::is_editable`], [`DocumentState::handle_key`] and
//! [`DocumentState::handle_paste`] change a plain text, with the keys of an
//! [`EditorStyle`]. Nothing is written to a file: the app answers
//! [`DocumentOutcome::SaveRequested`] with [`DocumentState::text`] and
//! [`DocumentState::mark_saved`], and [`DocumentOutcome::CancelRequested`] by
//! closing the view, or by asking first. [`editor_hints`] names the keys, and
//! the README lists all of them.
//!
```

In `docs/document.md`, replace:

```markdown
styled itself, markdown, and logs. It also says what a text names, a file or an
address, and opens it. Its types and their contracts are in its rustdoc. This
page says how the parts fit together and which rules hold them.
```

with:

```markdown
styled itself, markdown, and logs. It lets them edit plain text when the app
allows it, says what a text names, a file or an address, and opens it. Its types
and their contracts are in its rustdoc. This page says how the parts fit
together and which rules hold them.
```

In `docs/document.md`, replace:

```markdown
| Source | The text the app gave. It is never changed. |
```

with:

```markdown
| Source | The text the app gave. Only [editing](#editing) changes it. |
```

In `docs/document.md`, replace:

```markdown
Home actions: it turns a key into a `DocumentMotion`, or handles it before it
asks the view.
```

with:

```markdown
Home actions: it turns a key into a `DocumentMotion`, or handles it before it
asks the view.

## Editing

`DocumentSettings::is_editable` lets keys and pastes change a document from
`from_text`. Everything else stays read-only: markdown is edited as its source,
in a document of its own. The app keeps the file. `SaveRequested` writes nothing,
so the app writes `text()` and calls `mark_saved`, and an app that never does
has edited nothing.

| Part | Does |
| --- | --- |
| `edit/nano.rs`, `edit/vim.rs` | Turn a key into an `EditCommand`, or say that it is the app's |
| `state/editing/commands.rs` | Turns a command into one replaced range of the source, or a motion |
| `edit/buffer.rs` | Replaces the range and splits only the lines it touches again |
| `edit/history.rs` | Keeps the range as an undo step, joined to the last one while a run of typing or deleting goes on |
| `RowWindow::replace_lines` | Takes the new rows of those lines, and numbers the later ones again |
| `motion/cursor/editing.rs` | Where motions lead in a text that is being edited |

The source stays one string, and each line keeps the ending it has there. So
whatever nobody edited is byte for byte the same, `source_text` and copies work
as in a read-only document, and a document after any edit equals a new one made
from its text. The tests check that after thousands of edits.

Editing needs places that reading does not:

| Place | Reading | Editing |
| --- | --- | --- |
| An empty text, and after the last line ending | No line | One empty line more |
| After the last character of a line | Only with Right, and only where the view has a cell for it | While typing, always. Rows are laid out one cell narrower, so the cell is there. |
| The space a wrap dropped | Shown on the row after it | Shown at the end of the row before it |
| Left and Right at the end of a row | Stay in the row | Go on in the text, and while typing over a line ending |

Normal mode stands on characters, as reading does, and Left and Right stay in
the line.

A document is dirty when it differs from what was saved, so undoing or typing
back to that text makes it clean. Saving ends an undo step, which leaves a step
that leads back to the saved text.

`editor_hints` has the most important keys for a status line. The README has all
of them. A chord is in neither style unless every first-class terminal delivers
it: `document_lab` presses each one in every configuration, with the steps in
`key_steps.json`, and a test of the crate runs the same steps without a terminal.
Two things come from the terminal and not from here:

- In tmux, a key that follows an Esc within its `escape-time` arrives as that key
  with Alt.
- The Windows console delivers a short paste as single keys. In normal mode those
  are commands.
```

In `docs/document.md`, replace:

```markdown
Layers 1 and 2 of [testing.md](testing.md): the crate neither reads nor writes a
terminal, and every glyph it adds is one the capability probe measured. The copy
tests put text through every width and compare what comes back with the source.
```

with:

```markdown
Layers 1 and 2 of [testing.md](testing.md) for reading: the crate neither reads
nor writes a terminal, and every glyph it adds is one the capability probe
measured. The copy tests put text through every width and compare what comes back
with the source. The keys of an editor are proved in layers 3 to 7 with
`examples/document_lab.rs`.
```

In `docs/architecture.md`, replace:

```markdown
├── avandar-tui-document/  documents with a cursor and scrolling, markdown, logs, openers
```

with:

```markdown
├── avandar-tui-document/  documents with a cursor, editing, markdown, logs, openers
```

In `docs/architecture.md`, replace:

```markdown
├── document.md         documents: rows, the way back to the text, cursor, markdown, logs, opening
```

with:

```markdown
├── document.md         documents: rows, the way back to the text, cursor, editing, markdown, logs, opening
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-document` | Opening, viewing and (in M9.b) opt-in editing of documents: markdown, scrollable documents, live-tail logs, target opening, nano/vim editing | pulldown-cmark behind `markdown`, open; upstream editor crate if chosen in M9.a |
```

with:

```markdown
| `avandar-tui-document` | Opening, viewing and opt-in editing of documents: markdown, scrollable documents, live-tail logs, target opening, nano/vim editing | pulldown-cmark behind `markdown`, open |
```

In `docs/architecture.md`, replace:

```markdown

Modules are private and the crate root re-exports the public items. The umbrella
```

with:

```markdown

With `is_editable`, a `DocumentState` of plain text also takes edits, with the
keys of nano or of vim. The app saves. `examples/document_lab.rs` logs what each
key did, and the harness presses real keys in it. The terminal crate is a
development dependency for that program only.

Modules are private and the crate root re-exports the public items. The umbrella
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-widgets` | Its `style` module: roles, cell widths, wrapping with its map to the source, truncation and column widths. No feature of it is turned on. |
```

with:

```markdown
| `avandar-tui-widgets` | Its `style` module: roles, cell widths, wrapping with its map to the source, truncation and column widths. For editing, its `command` module: chords, motions and vim's counts. No feature of it is turned on. |
```

In `README.md`, replace:

```markdown
| [`avandar-tui-document`](crates/avandar-tui-document/README.md) | `document`, `markdown` | Documents with a cursor, markdown, logs that follow their end, and opening the file or address a text names |
```

with:

```markdown
| [`avandar-tui-document`](crates/avandar-tui-document/README.md) | `document`, `markdown` | Documents with a cursor and opt-in editing, markdown, logs that follow their end, and opening the file or address a text names |
```

Append to `docs/decisions.md`:

```markdown
## An editor's keys are the ones that arrive everywhere

**Decision.** A chord is in the nano or the vim style of
`avandar-tui-document` only when every first-class configuration delivers it.
Nano's own chords for undo and redo, Alt+U and Alt+E, are Ctrl+Z and Ctrl+R here.
Words are Alt with an arrow and not Ctrl with an arrow.

**Why.** On macOS, xterm.js sends nothing for Option and a letter, and iTerm2
sends the character that Option types, which is text in an editor. macOS keeps
Ctrl with an arrow for its own spaces. A key that works in one terminal and is
silently lost in the next is worse than another key: the reader has no way to
tell a lost key from a mistake.

**Consequences.** Someone who knows nano finds two chords changed, and the hint
line shows both. An app cannot add keys to a style. It handles its own chords
before the document, or after the document ignored them. A laboratory presses
every key of both styles in every configuration, so a terminal that stops
delivering one fails a test.

**Revisit when.** An app needs a key table of its own, or both terminals report
Option as Alt by default.
```

- [ ] **Step 2: Run every check**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
node --test "rig/orca/test/*.test.mjs"
python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
```

Expected: no warning and no failure. Check that the document crate runs
its starting suite and every added test on macOS and Linux, including doc tests.
Fix what they report, then run all of them again.

- [ ] **Step 3: Run the terminal layers**

Layers 3 and 4, on macOS and in the Linux container:

```sh
just xterm document_lab
just xterm-tmux stock document_lab
just xterm-tmux full document_lab
just linux ./rig/xterm/run.sh document_lab
just linux ./rig/xterm/run-tmux.sh stock document_lab
just linux ./rig/xterm/run-tmux.sh full document_lab
```

Layer 5, on a machine with Orca running:

```sh
just orca document_lab
just orca --tmux stock document_lab
just orca --tmux full document_lab
```

Layer 6, on the machine that has the virtual machine:

```sh
just iterm2 document_lab
just iterm2 document_lab --tmux stock
just iterm2 document_lab --tmux full
just iterm2 document_lab --tmux cc-stock
just iterm2 document_lab --tmux cc-full
```

Expected: PASS for `nano`, `vim`, `paste` and `exits` in each. Keep the report of
`just iterm2 document_lab`: the next step reads it. Layer 7 is CI, in Step 6. It
runs all four scenarios on the three platforms, and in both tmux configurations
where there is tmux.

A step that fails says which chord it pressed and what arrived. The chord to watch
is Alt with an arrow in iTerm2, which no laboratory has pressed there before:

| What arrived | Do this |
| --- | --- |
| Another form of the same key, one that types nothing and that no other key of the table has | Add it to `NANO_KEYS` in `src/document/edit/nano.rs` next to the three that are there, and to `chords_move_and_delete` in `tests/editing_nano.rs` |
| Nothing, or a form that another key has | The chord leaves the table, as below |
| The right key, and the document did something else | That is a mistake in this crate. Write a test in `tests/` for it first |

**Taking a chord out of a table** means all of these, and then the checks of Step 2
and this step again:

1. Its rows in `src/document/edit/nano.rs` or `vim.rs`, and in
   `src/document/edit/hints.rs` if it is there. For Alt with an arrow these are the
   six rows of `WORD_BACK` and `WORD_FORWARD`, and the constants only they use.
2. Its steps in `key_steps.json`, and its lines in `tests/editing_nano.rs` or
   `tests/editing_vim.rs`.
3. Its cell in the key table of `README.md`, in the decision of Step 1, and in the
   [spec's table of keys](../specs/avandar-tui-document.md#keys).

If an action has no chord left, its cell stays empty. Nano style can do without
words: the arrows and the ends of a row are left.

- [ ] **Step 4: Record what was measured**

`{option-left}` is `arrivals["Alt+Left"]` of the scenario `nano`, in the report of
`just iterm2 document_lab` without tmux: the key, then its modifiers.

In `docs/terminals.md`, after:

```markdown
| Option or Alt with a letter | Default `Option Key Sends = Normal` sends the macOS layout character (`å` for `Option+a`, even with Kitty `>1u` pushed); `Esc+` sends `Esc` + letter (`alt=true`) | macOS sends nothing (`macOptionIsMeta` off by default); Linux sends `alt=true` | Sends `alt=true` |
```

add:

```markdown
| Option or Alt with an arrow | `Option+Left` arrives as `{option-left}` (`Option = Normal`) | Sends `alt=true` on macOS and on Linux | Sends `alt=true` |
```

If a report with tmux has another value there, the tmux table of that page gets a
row that says so.

- [ ] **Step 5: Delete this plan and commit**

```sh
git rm docs/plans/m9b-document-editing.md
git add README.md docs crates/avandar-tui-document
git commit -m "docs(document): describe editing and its keys"
```

- [ ] **Step 6: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows. If a chord fails on
Windows, the tables of Step 3 say what to do.

Landing completes the document crate: every key of both styles is proved in layers
3 to 7, and an app can turn editing on. `roadmap-acceptance` is the only slice that
waits for it.
