# `m10-keys` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the widgets crate its keyboard: chords that match however a
terminal reports them, tables of motions, vim's counts, Alt keys in both forms,
the order of an app's key layers, and a one-line editor, each proved with real
keys in every configuration.

**Architecture:** A chord is brought to one form when it is made, and a pressed
key is brought to the same form before the two are compared, so no table and no
part looks at a `KeyEvent` itself. Tables, the grammar and the editor only
answer what a key means. `widget_lab` logs those answers for every event, and
the harness presses the keys and reads the log.

**Tech Stack:** Rust 1.88, `ratatui` 0.30 without default features, `crossterm`
0.29, `unicode-segmentation` 1. The laboratory also uses `avandar-tui-term`,
ratatui's `crossterm` feature and `serde_json` 1.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M10](../specs/roadmap.md#m10-widgets-layout-and-command) and
its [pending proofs](../specs/roadmap.md#pending-proofs), and of the widgets
spec: [list settings](../specs/avandar-tui-widgets.md#settings-and-words),
[the line editor](../specs/avandar-tui-widgets.md#the-line-editor),
[motions](../specs/avandar-tui-widgets.md#motions),
[vim](../specs/avandar-tui-widgets.md#vim-counts-and-gg),
[keys](../specs/avandar-tui-widgets.md#keys),
[the slices of M10](../specs/avandar-tui-widgets.md#slices-of-m10) and
[`widget_lab`](../specs/avandar-tui-widgets.md#widget_lab).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks), including the lab setup and Python check.

This slice needs `m10-layout` and `m7-pty-render`. These show that they have
landed:

```sh
grep -n 'pub fn first_row_to_show' crates/avandar-tui-widgets/src/layout/scroll.rs
ls crates/avandar-tui-pty/src
ls rig/xterm/src/labs/pane_lab.mjs
```

Expected: one line for the function, the sources of the pty crate, and the
descriptor of its laboratory.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The crate's `lib.rs` has the lines `mod draw;`, `mod error;` and `pub mod layout;` in one group | `grep -n 'mod ' crates/avandar-tui-widgets/src/lib.rs` | Put `pub mod command;` and `pub mod input;` where the alphabet puts them |
| `layout::scroll::first_row_to_show(first_row, row, visible_rows, num_rows) -> usize` is the crate's one rule for keeping a row on screen | `grep -n -A6 'fn first_row_to_show' crates/avandar-tui-widgets/src/layout/scroll.rs` | Change the one call in `examples/widget_lab/draw.rs` |
| `tests/redacted_debug.rs` has `MARKER`, `debug_texts()` with a `vec!` of cases, and `format_both`, and `tests/settings.rs` has one test per settings type | `grep -n 'MARKER\|vec!\|fn ' crates/avandar-tui-widgets/tests/redacted_debug.rs crates/avandar-tui-widgets/tests/settings.rs` | Add the cases of Tasks 3, 5 and 6 the way those files have theirs |
| The terminal crate has `guard::{TerminalGuard, TerminalSettings}`, `input::InputReader`, `panic::install_panic_hook` and `screen::{ScreenChoice, TerminalOutput}`, and a `[workspace.dependencies]` row | `grep -rn 'pub fn enter\|pub fn next_event\|pub fn install_panic_hook\|pub fn open\|pub const fn full_screen' crates/avandar-tui-term/src` | Follow what `examples/term_lab/main.rs` of that crate does. If only the row is missing, add `avandar-tui-term = { path = "crates/avandar-tui-term", version = "0.1.0" }` above the one of the widgets crate |
| A lab is one descriptor per driver, and its scenarios are beside it. The helpers are `withManagedSession`, `waitForLogRecords`, `waitForProbeReady` and `readCompleteJsonLines` for xterm.js, `withOrcaSession` for Orca, and `launch_iterm_session`, `read_measured` and `PersistentLabVnc` for iTerm2 | `grep -n 'run_labs\|withOrcaSession\|read_measured' docs/testing.md` | Use the names `docs/testing.md` has |

## Interfaces

### Consumes

- `style::width::{cell_width, text_to_portable}` and
  `style::glyph::find_unmeasured_glyph` from `m4-style`.
- For the laboratory only: `layout::scroll::first_row_to_show`,
  `style::theme::{Palette, Role, Theme}`, and of `avandar-tui-term` the guard,
  the input reader, the panic hook and `TerminalOutput`.

### Produces

`command` re-exports everything of its modules, and `input` everything of
`input::line`.

```rust
// command::motion
/// How a list looks and which keys move it. Each list part has its own
/// defaults.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct ListSettings {
    /// The keys. An app's own table, or one of the built-in ones.
    pub keys: MotionTable<Motion>,
    /// Drawn before the highlighted row. Other rows get spaces.
    pub marker: &'static str,
    /// Whether rows are numbered from one.
    pub is_numbered: bool,
    /// Whether moving past an end goes to the other end.
    pub should_wrap: bool,
    /// The last row, muted. `None` leaves the row to the list.
    pub hint: Option<String>,
}
impl ListSettings {
    /// Marker `› `, no numbers, no wrapping, no hint.
    pub const fn new(keys: MotionTable<Motion>) -> Self;
    pub fn with_keys(self, keys: MotionTable<Motion>) -> Self;
    pub const fn with_marker(self, marker: &'static str) -> Self;
    pub const fn with_numbers(self, is_numbered: bool) -> Self;
    pub const fn with_wrapping(self, should_wrap: bool) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
}
```

```rust
// input::line
/// One line of text and a cursor.
#[derive(Clone, Default)]
pub struct LineEditor { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineOutcome {
    /// Not an editing key, or nothing for it to act on.
    Ignored,
    /// The cursor moved, or could not move further. The text is the same.
    Consumed,
    /// The text changed.
    Edited,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineSettings {
    /// Whether keys move the cursor. Without it the cursor stays at the end
    /// and Left, Right, Home, End and their chords are `Ignored`, so an app
    /// can use Left to go back. Default: yes.
    pub is_cursor_movable: bool,
    /// The most grapheme clusters the line holds. Typing and pasting stop
    /// there. Default: no limit.
    pub max_clusters: Option<usize>,
}
impl Default for LineSettings;
impl LineSettings {
    pub const fn with_cursor_movable(self, is_cursor_movable: bool) -> Self;
    pub const fn with_max_clusters(self, max_clusters: usize) -> Self;
}

impl LineEditor {
    pub fn new() -> Self;
    /// The cursor starts at the end. Line breaks and control characters are
    /// treated as in a paste.
    pub fn from_text(text: impl Into<String>) -> Self;
    pub fn with_settings(self, settings: LineSettings) -> Self;

    pub fn text(&self) -> &str;
    /// The cursor as a byte offset on a grapheme boundary.
    pub fn cursor(&self) -> usize;

    pub fn handle_key(&mut self, key: &KeyEvent) -> LineOutcome;
    pub fn handle_paste(&mut self, text: &str) -> LineOutcome;
    /// Replace the text and put the cursor at its end.
    pub fn set_text(&mut self, text: impl Into<String>);
    pub fn clear(&mut self);

    /// What to draw in `width` cells, and where the cursor is in it.
    pub fn view(&self, width: u16, mask: Option<char>) -> LineView;
}

/// The visible part of a line editor.
#[derive(Clone, PartialEq, Eq)]
pub struct LineView {
    /// Portable text, no wider than the width.
    pub text: String,
    /// Cells from the left, always inside the width.
    pub cursor_column: u16,
}
```

```rust
// command::motion
/// A movement, or the two answers every list knows. The number is how many
/// times. 0 moves nothing.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Motion {
    /// By rows.
    Up(u16),
    Down(u16),
    /// By characters, or by columns.
    Left(u16),
    Right(u16),
    /// To the start of a later word.
    WordForward(u16),
    /// To the last character of this word or a later one.
    WordEnd(u16),
    /// To the start of an earlier word.
    WordBack(u16),
    /// To the first cell of the row.
    RowStart,
    /// To the first character of the row that is not a space.
    RowTextStart,
    /// To the last character of the row.
    RowEnd,
    HalfPageUp(u16),
    HalfPageDown(u16),
    PageUp(u16),
    PageDown(u16),
    /// To the first row.
    Start,
    /// To the last row.
    End,
    /// To the row or line with this number, from 1.
    Numbered(u16),
    /// Take the highlighted row.
    Open,
    /// Leave the way one came.
    Back,
}

impl Motion {
    /// The same motion with its number multiplied. `Start` and `End` become
    /// `Numbered(count)`. A motion without a number is unchanged.
    #[must_use]
    pub const fn with_count(self, count: u16) -> Self;
}

/// A key with its modifiers, as an app writes it in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord { /* private */ }

impl KeyChord {
    pub const fn new(code: KeyCode, modifiers: KeyModifiers) -> Self;
    /// A key without modifiers.
    pub const fn plain(code: KeyCode) -> Self;
    /// A character as typed: `G` and `g` are different.
    pub const fn character(character: char) -> Self;
    pub const fn ctrl(character: char) -> Self;
    pub const fn alt(character: char) -> Self;
    /// Whether `key` is this chord, whatever its kind.
    pub fn matches(&self, key: &KeyEvent) -> bool;
}
/// `Ctrl+R`, `Alt+Enter`, `Page Down`, `j`.
impl Display for KeyChord;

/// Keys to the app's own motion type. An app may use the toolkit's `Motion`
/// or its own enum.
#[derive(Debug, Clone)]
pub struct MotionTable<M> { /* private */ }

impl<M: Clone> MotionTable<M> {
    pub fn new(bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    /// Adds bindings. One for a chord already in the table replaces it.
    pub fn with_bindings(self, bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn without(self, chords: &[KeyChord]) -> Self;
    /// Motions for which a held key counts once: `motion_for` answers `None`
    /// to a repeat of them.
    pub fn with_press_only(self, is_press_only: impl Fn(&M) -> bool) -> Self;
    /// Lets every `Alt` binding also answer to the character macOS types for
    /// Option and that key. For tables used where no text is typed.
    pub fn with_option_glyphs(self) -> Self;

    /// `None` for a release and for a key that is not in the table.
    pub fn motion_for(&self, key: &KeyEvent) -> Option<&M>;
    /// Whether `key` repeats a press-only motion. Such a key does nothing at
    /// all: it is neither the motion nor a key for something else.
    pub fn is_repeat_to_drop(&self, key: &KeyEvent) -> bool;
    /// The chords bound to `motion`, for help text.
    pub fn chords_for<'a>(&'a self, motion: &'a M) -> impl Iterator<Item = KeyChord> + 'a
    where
        M: PartialEq;
}

impl MotionTable<Motion> {
    /// For a list below a field being typed into.
    pub fn typing() -> Self;
    /// For a list where letters are free, reachable with either hand.
    pub fn one_handed() -> Self;
    /// For text, as in vim, without operators.
    pub fn vim() -> Self;
}
```

```rust
// command::vim
/// Reads vim's counts and `gg` in front of a motion table.
#[derive(Debug, Clone)]
pub struct VimGrammar { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VimOutcome {
    /// Not a motion. Anything pending is dropped.
    Ignored,
    /// Part of a motion: a digit, or the first `g`.
    Pending,
    /// A whole motion, its count applied.
    Moved(Motion),
}

impl Default for VimGrammar;
impl VimGrammar {
    /// `MotionTable::vim()`.
    pub fn new() -> Self;
    pub fn with_table(table: MotionTable<Motion>) -> Self;
    pub fn handle_key(&mut self, key: &KeyEvent) -> VimOutcome;

    /// The count typed so far, for a status line.
    pub fn pending_count(&self) -> Option<u16>;
    /// Whether one `g` was typed.
    pub fn is_start_pending(&self) -> bool;
    /// Takes the count, for an operator the caller handles itself: `3x`, or
    /// the 3 of `3dd`.
    pub fn take_count(&mut self) -> Option<u16>;
    /// Drops everything pending.
    pub fn clear(&mut self);
}
```

```rust
// command::keys
/// Whether a key was pressed for the first time, not repeated or released.
pub const fn is_press(key: &KeyEvent) -> bool;

/// A key held with Alt, however the terminal reported it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AltKey {
    /// The key, without the modifier.
    pub character: char,
    /// Whether the terminal reported Alt. Otherwise it sent the character
    /// macOS types for Option and that key, and an app with no use for the
    /// key should treat it as text.
    pub is_from_chord: bool,
}

/// `key` as an Alt key. `None` when it is neither an Alt chord with a
/// character nor one of the characters of [`option_glyph_to_key`].
pub fn decode_alt_key(key: &KeyEvent) -> Option<AltKey>;

/// The key that types `glyph` with Option on the US layout of macOS.
pub const fn option_glyph_to_key(glyph: char) -> Option<char>;
```

```rust
// command::keys
/// One layer of an app's keyboard.
pub struct KeyLayer<'a, L> {
    /// The app's name for it.
    pub id: L,
    pub claim: KeyClaim<'a>,
}

/// Which keys a layer takes.
pub enum KeyClaim<'a> {
    /// The layer is not there right now.
    Closed,
    /// Every key. Layers below see none.
    AllKeys,
    /// The keys the function answers `true` to.
    Keys(&'a dyn Fn(&KeyEvent) -> bool),
}

impl KeyClaim<'_> {
    /// Every key while `is_open`, none otherwise: a modal.
    pub const fn when_open(is_open: bool) -> Self;
}

/// The first layer that takes `key`, from the top down.
pub fn find_key_layer<L: Copy>(
    key: &KeyEvent,
    layers: &[KeyLayer<'_, L>],
) -> Option<L>;
```

## Files

`src/`, `tests/` and `examples/` are those of `crates/avandar-tui-widgets/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/lib.rs` | Change | The modules `command` and `input` |
| `src/command/mod.rs` | Create | The module list and the re-exports |
| `src/command/motion.rs` | Create | `Motion`, `MotionTable` |
| `src/command/motion/chord.rs` | Create | `KeyChord`: the one form of a key, how two match, how one reads |
| `src/command/motion/tables.rs`, `settings.rs` | Create | The three built-in tables, `ListSettings` |
| `src/command/vim.rs` | Create | `VimGrammar` |
| `src/command/keys.rs`, `keys/option_glyph.rs`, `keys/layer.rs` | Create | Alt keys, the characters macOS types for Option, the layers of an app |
| `src/input/mod.rs`, `src/input/line.rs`, `line/keys.rs`, `line/view.rs` | Create | `LineEditor`, what each key asks of it, the part that is drawn |
| `src/command/**/tests.rs`, `src/input/line/tests.rs`, `line/view/tests.rs` | Create | Unit tests beside each module |
| `tests/settings.rs`, `tests/redacted_debug.rs` | Change | Two cases each |
| `Cargo.toml`, `Cargo.lock` | Change | What the laboratory needs, for development only |
| `examples/widget_lab.rs`, `examples/widget_lab/*.rs` | Create | The laboratory |
| `rig/xterm/src/labs/widget_lab.mjs`, `widget_lab/*.mjs` | Create | Layers 3, 4 and 7 |
| `rig/orca/labs/widget_lab.mjs`, `widget_lab/*.mjs`, `rig/orca/test/widget_lab.test.mjs` | Create | Layer 5 |
| `rig/iterm2/driver/labs/widget_lab.py`, `widget_scenarios/*.py`, `rig/iterm2/tests/test_widget_scenarios_unit.py` | Create | Layer 6 |
| `docs/widgets.md`, `docs/terminals.md`, `docs/architecture.md`, `crates/avandar-tui-widgets/README.md` | Change | The chapter, what was measured, the crate |

## Rules for this slice

- Later slices of four crates use these signatures. If one has to change, stop
  and report it.
- `docs/terminals.md` is edited by one slice at a time. Rebase before Task 9.
- No part looks at `KeyEvent` fields to find out which key it is.
  `KeyChord::matches`, `decode_alt_key` and `is_press` do.
- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply. A test module lives beside its file, in `{file}/tests.rs`.

## Tasks

### Task 1: Chords, Alt keys and layers

**Files:**

- Create: `src/command/mod.rs`, `src/command/motion.rs`,
  `src/command/motion/chord.rs`, `src/command/keys.rs`,
  `src/command/keys/option_glyph.rs`, `src/command/keys/layer.rs` and the two
  `tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Run `cargo check --locked -p avandar-tui-widgets --no-default-features --all-targets`.
On the layout base with Cargo 1.100 expect an unused dependency warning
for `crossterm`. Task 1 uses
the existing normal dependency in the command module, including when
default features are off. Keep that use unconditional.

`motion.rs` has only the chord until Task 3.

Create `crates/avandar-tui-widgets/src/command/keys/tests.rs`:

```rust
//! Alt as each terminal reports it, and the order of an app's layers.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::{
    AltKey, KeyClaim, KeyLayer, decode_alt_key, find_key_layer, is_press, option_glyph_to_key,
};
use crate::command::motion::KeyChord;

/// Every key of the table and what macOS types for it with Option.
const OPTION_GLYPHS: [(char, char); 45] = [
    ('1', '\u{00A1}'),
    ('2', '\u{2122}'),
    ('3', '\u{00A3}'),
    ('4', '\u{00A2}'),
    ('5', '\u{221E}'),
    ('6', '\u{00A7}'),
    ('7', '\u{00B6}'),
    ('8', '\u{2022}'),
    ('9', '\u{00AA}'),
    ('0', '\u{00BA}'),
    ('a', '\u{00E5}'),
    ('b', '\u{222B}'),
    ('c', '\u{00E7}'),
    ('d', '\u{2202}'),
    ('f', '\u{0192}'),
    ('g', '\u{00A9}'),
    ('h', '\u{02D9}'),
    ('j', '\u{2206}'),
    ('k', '\u{02DA}'),
    ('l', '\u{00AC}'),
    ('m', '\u{00B5}'),
    ('o', '\u{00F8}'),
    ('p', '\u{03C0}'),
    ('q', '\u{0153}'),
    ('r', '\u{00AE}'),
    ('s', '\u{00DF}'),
    ('t', '\u{2020}'),
    ('v', '\u{221A}'),
    ('w', '\u{2211}'),
    ('x', '\u{2248}'),
    ('y', '\u{00A5}'),
    ('z', '\u{03A9}'),
    ('[', '\u{201C}'),
    (']', '\u{2018}'),
    ('-', '\u{2013}'),
    ('=', '\u{2260}'),
    (';', '\u{2026}'),
    (',', '\u{2264}'),
    ('.', '\u{2265}'),
    ('/', '\u{00F7}'),
    ('\\', '\u{00AB}'),
    // The dead keys, in both forms terminals send.
    ('u', '\u{00A8}'),
    ('u', '\u{0308}'),
    ('e', '\u{00B4}'),
    ('e', '\u{0301}'),
];

fn key(character: char, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(character), modifiers)
}

#[test]
fn every_option_glyph_names_its_key() {
    for (character, glyph) in OPTION_GLYPHS {
        assert_eq!(option_glyph_to_key(glyph), Some(character), "{glyph:?}");
        assert_eq!(option_glyph_to_key(character), None, "{character:?}");
        let expected = AltKey {
            character,
            is_from_chord: false,
        };
        let decoded = decode_alt_key(&key(glyph, KeyModifiers::NONE));
        assert_eq!(decoded, Some(expected));
    }
}

#[test]
fn an_alt_chord_is_decoded_with_its_case() {
    let shifted = KeyModifiers::ALT | KeyModifiers::SHIFT;
    for (typed, modifiers, character) in [
        ('h', KeyModifiers::ALT, 'h'),
        ('h', KeyModifiers::META, 'h'),
        ('H', shifted, 'H'),
        ('h', shifted, 'H'),
        ('1', KeyModifiers::ALT, '1'),
    ] {
        let expected = AltKey {
            character,
            is_from_chord: true,
        };
        assert_eq!(decode_alt_key(&key(typed, modifiers)), Some(expected));
    }
}

#[test]
fn other_keys_are_not_alt_keys() {
    let alt_gr = KeyModifiers::ALT | KeyModifiers::CONTROL;
    for event in [
        key('h', KeyModifiers::NONE),
        key('h', KeyModifiers::CONTROL),
        key('h', alt_gr),
        key('\u{02D9}', KeyModifiers::CONTROL),
        KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT),
    ] {
        assert_eq!(decode_alt_key(&event), None, "{event:?}");
    }
}

#[test]
fn only_the_first_report_of_a_key_is_a_press() {
    let pressed = key('j', KeyModifiers::NONE);
    assert!(is_press(&pressed));
    for kind in [KeyEventKind::Repeat, KeyEventKind::Release] {
        assert!(!is_press(&KeyEvent { kind, ..pressed }));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    Quit,
    Modal,
    Global,
    Pane,
}

fn layer_for(event: &KeyEvent, is_modal_open: bool) -> Option<Layer> {
    let quit = KeyChord::ctrl('q');
    let global = KeyChord::ctrl('t');
    find_key_layer(
        event,
        &[
            KeyLayer {
                id: Layer::Quit,
                claim: KeyClaim::Keys(&|key| quit.matches(key)),
            },
            KeyLayer {
                id: Layer::Modal,
                claim: KeyClaim::when_open(is_modal_open),
            },
            KeyLayer {
                id: Layer::Global,
                claim: KeyClaim::Keys(&|key| global.matches(key)),
            },
            KeyLayer {
                id: Layer::Pane,
                claim: KeyClaim::AllKeys,
            },
        ],
    )
}

#[test]
fn the_first_layer_that_takes_a_key_gets_it() {
    for (typed, is_modal_open, expected) in [
        ('q', false, Layer::Quit),
        ('q', true, Layer::Quit),
        ('t', false, Layer::Global),
        ('t', true, Layer::Modal),
        ('x', false, Layer::Pane),
        ('x', true, Layer::Modal),
    ] {
        let event = key(typed, KeyModifiers::CONTROL);
        assert_eq!(layer_for(&event, is_modal_open), Some(expected));
    }
}

#[test]
fn a_key_no_layer_takes_belongs_to_nobody() {
    let layers = [KeyLayer {
        id: Layer::Modal,
        claim: KeyClaim::when_open(false),
    }];
    assert_eq!(find_key_layer(&key('x', KeyModifiers::NONE), &layers), None);
}
```

Create `crates/avandar-tui-widgets/src/command/mod.rs`:

```rust
//! What keys mean: motions and their tables, vim's counts, keys held with Alt,
//! and which layer of an app a key belongs to.
//!
//! Nothing here acts on a key. A table or a grammar says what a key asks for,
//! and the part or the app that asked does it.

pub mod keys;
pub mod motion;

pub use keys::{
    AltKey, KeyClaim, KeyLayer, decode_alt_key, find_key_layer, is_press, option_glyph_to_key,
};
pub use motion::KeyChord;
```

Create `crates/avandar-tui-widgets/src/command/motion.rs`:

```rust
//! Keys with their modifiers.

mod chord;

pub use chord::KeyChord;
```

Create `crates/avandar-tui-widgets/src/command/motion/chord/tests.rs`:

```rust
//! Chords as terminals report them.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::KeyChord;

const CTRL: KeyModifiers = KeyModifiers::CONTROL;
const ALT: KeyModifiers = KeyModifiers::ALT;
const SHIFT: KeyModifiers = KeyModifiers::SHIFT;

fn character(typed: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(typed), KeyModifiers::NONE)
}

fn with(typed: char, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(typed), modifiers)
}

fn named(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn the_character_decides_without_ctrl_or_alt() {
    let chord = KeyChord::character('G');
    assert!(chord.matches(&character('G')));
    assert!(chord.matches(&with('G', SHIFT)));
    assert!(!chord.matches(&character('g')));
    assert!(!chord.matches(&with('G', CTRL)));
    assert!(!chord.matches(&with('G', ALT)));
}

#[test]
fn ctrl_and_a_letter_match_in_either_case() {
    for chord in [KeyChord::ctrl('r'), KeyChord::ctrl('R')] {
        assert!(chord.matches(&with('r', CTRL)));
        assert!(chord.matches(&with('R', CTRL)));
        assert!(chord.matches(&with('R', CTRL | SHIFT)));
        assert!(!chord.matches(&character('r')));
    }
}

#[test]
fn a_chord_with_ctrl_and_shift_needs_the_shift_bit() {
    let chord = KeyChord::new(KeyCode::Char('k'), CTRL | SHIFT);
    assert!(chord.matches(&with('k', CTRL | SHIFT)));
    assert!(!chord.matches(&with('k', CTRL)));
}

#[test]
fn enter_with_ctrl_is_ctrl_j() {
    let line_feed = KeyEvent::new(KeyCode::Enter, CTRL);
    assert!(KeyChord::ctrl('j').matches(&line_feed));
    assert!(KeyChord::new(KeyCode::Enter, CTRL).matches(&line_feed));
    assert!(!KeyChord::ctrl('j').matches(&named(KeyCode::Enter)));
    assert!(!KeyChord::ctrl('m').matches(&line_feed));
    assert!(!KeyChord::new(KeyCode::Enter, CTRL).matches(&with('j', CTRL)));
}

#[test]
fn alt_and_a_letter_keep_their_case_and_meta_is_alt() {
    let small = KeyChord::alt('h');
    assert!(small.matches(&with('h', ALT)));
    assert!(small.matches(&with('h', KeyModifiers::META)));
    assert!(!small.matches(&with('H', ALT | SHIFT)));
    // The kitty flags report the small letter and the Shift bit.
    let large = KeyChord::alt('H');
    assert!(large.matches(&with('H', ALT | SHIFT)));
    assert!(large.matches(&with('h', ALT | SHIFT)));
}

#[test]
fn back_tab_is_shift_and_tab() {
    let chord = KeyChord::new(KeyCode::Tab, SHIFT);
    assert_eq!(chord, KeyChord::plain(KeyCode::BackTab));
    assert!(chord.matches(&named(KeyCode::BackTab)));
    assert!(chord.matches(&KeyEvent::new(KeyCode::BackTab, SHIFT)));
    assert!(!chord.matches(&named(KeyCode::Tab)));
}

#[test]
fn other_keys_need_exactly_their_modifiers() {
    let chord = KeyChord::new(KeyCode::Enter, ALT);
    assert!(chord.matches(&KeyEvent::new(KeyCode::Enter, ALT)));
    assert!(!chord.matches(&named(KeyCode::Enter)));
    assert!(!KeyChord::plain(KeyCode::Up).matches(&KeyEvent::new(KeyCode::Up, SHIFT)));
}

#[test]
fn a_chord_reads_as_on_the_keyboard() {
    for (chord, expected) in [
        (KeyChord::ctrl('r'), "Ctrl+R"),
        (KeyChord::new(KeyCode::Enter, ALT), "Alt+Enter"),
        (KeyChord::plain(KeyCode::PageDown), "Page Down"),
        (KeyChord::character('j'), "j"),
        (KeyChord::character('G'), "G"),
        (KeyChord::character(' '), "Space"),
        (KeyChord::alt('h'), "Alt+H"),
        (KeyChord::alt('H'), "Alt+Shift+H"),
        (
            KeyChord::new(KeyCode::Char('k'), CTRL | SHIFT),
            "Ctrl+Shift+K",
        ),
        (KeyChord::plain(KeyCode::BackTab), "Shift+Tab"),
        (KeyChord::plain(KeyCode::F(5)), "F5"),
    ] {
        assert_eq!(chord.to_string(), expected);
    }
}
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust

mod draw;
```

with:

```rust

pub mod command;
mod draw;
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: FAIL with `error[E0583]: file not found for module` for `keys` and
`chord`.

- [ ] **Step 3: Write the modules**

`KeyChord::new` is the one place that knows how terminals differ. Everything
that reports a key goes through it, so equality is most of matching.

Create `crates/avandar-tui-widgets/src/command/motion/chord.rs`:

```rust
//! A key with its modifiers, in the one form every terminal's report of it is
//! brought to.

use std::fmt::{self, Display, Formatter};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// A key with its modifiers, as an app writes it in a table.
///
/// Terminals report one key in several ways. A chord holds the form they have
/// in common, so `KeyChord::new(KeyCode::BackTab, KeyModifiers::NONE)` equals
/// the same chord made from Tab and Shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord {
    code: KeyCode,
    modifiers: KeyModifiers,
}

impl KeyChord {
    /// A key with modifiers.
    #[must_use]
    pub const fn new(code: KeyCode, modifiers: KeyModifiers) -> Self {
        let modifiers = if modifiers.contains(KeyModifiers::META) {
            modifiers
                .difference(KeyModifiers::META)
                .union(KeyModifiers::ALT)
        } else {
            modifiers
        };
        match code {
            KeyCode::BackTab => Self {
                code: KeyCode::Tab,
                modifiers: modifiers.union(KeyModifiers::SHIFT),
            },
            KeyCode::Char(character) => Self::from_character(character, modifiers),
            _ => Self { code, modifiers },
        }
    }

    /// Ctrl and a letter are one byte for both cases, so the letter is kept
    /// small and Shift is kept as a bit. Everywhere else the character already
    /// says whether Shift was held, except that the kitty flags report Alt,
    /// Shift and a letter with the small one.
    const fn from_character(character: char, modifiers: KeyModifiers) -> Self {
        if modifiers.contains(KeyModifiers::CONTROL) {
            return Self {
                code: KeyCode::Char(character.to_ascii_lowercase()),
                modifiers,
            };
        }
        let has_shifted_alt = modifiers.contains(KeyModifiers::ALT.union(KeyModifiers::SHIFT));
        let character = if has_shifted_alt {
            character.to_ascii_uppercase()
        } else {
            character
        };
        Self {
            code: KeyCode::Char(character),
            modifiers: modifiers.difference(KeyModifiers::SHIFT),
        }
    }

    /// A key without modifiers.
    #[must_use]
    pub const fn plain(code: KeyCode) -> Self {
        Self::new(code, KeyModifiers::NONE)
    }

    /// A character as typed: `G` and `g` are different.
    #[must_use]
    pub const fn character(character: char) -> Self {
        Self::plain(KeyCode::Char(character))
    }

    /// Ctrl and a character, either case.
    #[must_use]
    pub const fn ctrl(character: char) -> Self {
        Self::new(KeyCode::Char(character), KeyModifiers::CONTROL)
    }

    /// Alt and a character. The case counts.
    #[must_use]
    pub const fn alt(character: char) -> Self {
        Self::new(KeyCode::Char(character), KeyModifiers::ALT)
    }

    /// Whether `key` is this chord, whatever its kind.
    ///
    /// Ctrl and a letter also match with Shift held, because most terminals do
    /// not say that it is. A chord made with Ctrl and Shift needs both, which
    /// only the kitty flags report.
    ///
    /// Ctrl+J also matches Enter with Ctrl: both are the line feed byte, and
    /// the Windows console turns that byte into Enter with Ctrl.
    #[must_use]
    pub fn matches(&self, key: &KeyEvent) -> bool {
        self.is_answered_by(Self::from_key(key))
    }

    /// The chord `key` is.
    pub(super) const fn from_key(key: &KeyEvent) -> Self {
        Self::new(key.code, key.modifiers)
    }

    /// Whether pressing `pressed` counts as pressing this chord.
    pub(super) fn is_answered_by(self, pressed: Self) -> bool {
        let is_same_byte = matches!(self.code, KeyCode::Char(_))
            && self.modifiers.contains(KeyModifiers::CONTROL)
            && self.code == pressed.code
            && self.modifiers == pressed.modifiers.difference(KeyModifiers::SHIFT);
        let ctrl_enter = Self::new(KeyCode::Enter, KeyModifiers::CONTROL);
        let is_line_feed = self == Self::ctrl('j') && pressed == ctrl_enter;
        self == pressed || is_same_byte || is_line_feed
    }
}

/// `Ctrl+R`, `Alt+Enter`, `Page Down`, `j`.
impl Display for KeyChord {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        for (modifier, name) in [
            (KeyModifiers::CONTROL, "Ctrl+"),
            (KeyModifiers::ALT, "Alt+"),
            (KeyModifiers::SHIFT, "Shift+"),
            (KeyModifiers::SUPER, "Super+"),
            (KeyModifiers::HYPER, "Hyper+"),
        ] {
            if self.modifiers.contains(modifier) {
                formatter.write_str(name)?;
            }
        }
        match self.code {
            KeyCode::Char(character) => self.fmt_character(character, formatter),
            code => fmt_named_key(code, formatter),
        }
    }
}

impl KeyChord {
    /// A letter held with a modifier is written large, as on the key. With
    /// Alt, where the case counts, a large one names Shift too.
    fn fmt_character(self, character: char, formatter: &mut Formatter<'_>) -> fmt::Result {
        if character == ' ' {
            return formatter.write_str("Space");
        }
        if self.modifiers.is_empty() {
            return write!(formatter, "{character}");
        }
        let is_shifted_alt = !self.modifiers.contains(KeyModifiers::CONTROL)
            && self.modifiers.contains(KeyModifiers::ALT)
            && character.is_ascii_uppercase();
        if is_shifted_alt {
            formatter.write_str("Shift+")?;
        }
        write!(formatter, "{}", character.to_ascii_uppercase())
    }
}

fn fmt_named_key(code: KeyCode, formatter: &mut Formatter<'_>) -> fmt::Result {
    let name = match code {
        KeyCode::Backspace => "Backspace",
        KeyCode::Enter => "Enter",
        KeyCode::Left => "Left",
        KeyCode::Right => "Right",
        KeyCode::Up => "Up",
        KeyCode::Down => "Down",
        KeyCode::Home => "Home",
        KeyCode::End => "End",
        KeyCode::PageUp => "Page Up",
        KeyCode::PageDown => "Page Down",
        KeyCode::Tab => "Tab",
        KeyCode::Delete => "Delete",
        KeyCode::Insert => "Insert",
        KeyCode::Esc => "Esc",
        KeyCode::F(number) => return write!(formatter, "F{number}"),
        // The keys nobody binds have crossterm's own names.
        other => return write!(formatter, "{other}"),
    };
    formatter.write_str(name)
}

#[cfg(test)]
mod tests;
```

The accent of Option+U and Option+E is in the table in both forms a terminal
could send. Task 2 finds out which one it is.

Create `crates/avandar-tui-widgets/src/command/keys.rs`:

```rust
//! Keys that terminals report in more than one way, and who a key belongs to.

mod layer;
mod option_glyph;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

pub use layer::{KeyClaim, KeyLayer, find_key_layer};
pub use option_glyph::option_glyph_to_key;

/// Whether a key was pressed for the first time, not repeated or released.
#[must_use]
pub const fn is_press(key: &KeyEvent) -> bool {
    matches!(key.kind, KeyEventKind::Press)
}

/// A key held with Alt, however the terminal reported it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AltKey {
    /// The key, without the modifier.
    pub character: char,
    /// Whether the terminal reported Alt. Otherwise it sent the character
    /// macOS types for Option and that key, and an app with no use for the
    /// key should treat it as text.
    pub is_from_chord: bool,
}

/// `key` as an Alt key, whatever its kind. `None` when it is neither an Alt
/// chord with a character nor one of the characters of
/// [`option_glyph_to_key`].
#[must_use]
pub fn decode_alt_key(key: &KeyEvent) -> Option<AltKey> {
    let KeyCode::Char(typed) = key.code else {
        return None;
    };
    let alt = KeyModifiers::ALT.union(KeyModifiers::META);
    let without_shift = key.modifiers.difference(KeyModifiers::SHIFT);
    if without_shift.is_empty() {
        return option_glyph_to_key(typed).map(|character| AltKey {
            character,
            is_from_chord: false,
        });
    }
    let is_alt_alone = without_shift.difference(alt).is_empty();
    // The kitty flags report Alt, Shift and `h` where other terminals report
    // Alt and `H`.
    let is_shifted = key.modifiers.contains(KeyModifiers::SHIFT);
    let character = if is_shifted {
        typed.to_ascii_uppercase()
    } else {
        typed
    };
    is_alt_alone.then_some(AltKey {
        character,
        is_from_chord: true,
    })
}

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-widgets/src/command/keys/option_glyph.rs`:

```rust
//! What macOS types for Option and a key of the US layout.

/// The key that types `glyph` with Option on the US layout of macOS.
///
/// Option and `u` or `e` are dead keys: the accent waits for the next letter,
/// and terminals send it alone in either of two forms.
#[must_use]
pub const fn option_glyph_to_key(glyph: char) -> Option<char> {
    match option_glyph_to_letter(glyph) {
        Some(letter) => Some(letter),
        None => option_glyph_to_symbol(glyph),
    }
}

const fn option_glyph_to_letter(glyph: char) -> Option<char> {
    let letter = match glyph {
        '\u{00E5}' => 'a',
        '\u{222B}' => 'b',
        '\u{00E7}' => 'c',
        '\u{2202}' => 'd',
        '\u{00B4}' | '\u{0301}' => 'e',
        '\u{0192}' => 'f',
        '\u{00A9}' => 'g',
        '\u{02D9}' => 'h',
        '\u{2206}' => 'j',
        '\u{02DA}' => 'k',
        '\u{00AC}' => 'l',
        '\u{00B5}' => 'm',
        '\u{00F8}' => 'o',
        '\u{03C0}' => 'p',
        '\u{0153}' => 'q',
        '\u{00AE}' => 'r',
        '\u{00DF}' => 's',
        '\u{2020}' => 't',
        '\u{00A8}' | '\u{0308}' => 'u',
        '\u{221A}' => 'v',
        '\u{2211}' => 'w',
        '\u{2248}' => 'x',
        '\u{00A5}' => 'y',
        '\u{03A9}' => 'z',
        _ => return None,
    };
    Some(letter)
}

const fn option_glyph_to_symbol(glyph: char) -> Option<char> {
    let symbol = match glyph {
        '\u{00A1}' => '1',
        '\u{2122}' => '2',
        '\u{00A3}' => '3',
        '\u{00A2}' => '4',
        '\u{221E}' => '5',
        '\u{00A7}' => '6',
        '\u{00B6}' => '7',
        '\u{2022}' => '8',
        '\u{00AA}' => '9',
        '\u{00BA}' => '0',
        '\u{201C}' => '[',
        '\u{2018}' => ']',
        '\u{2013}' => '-',
        '\u{2260}' => '=',
        '\u{2026}' => ';',
        '\u{2264}' => ',',
        '\u{2265}' => '.',
        '\u{00F7}' => '/',
        '\u{00AB}' => '\\',
        _ => return None,
    };
    Some(symbol)
}
```

Create `crates/avandar-tui-widgets/src/command/keys/layer.rs`:

```rust
//! Which part of an app a key belongs to.

use crossterm::event::KeyEvent;

/// One layer of an app's keyboard.
pub struct KeyLayer<'a, L> {
    /// The app's name for it.
    pub id: L,
    /// Which keys it takes.
    pub claim: KeyClaim<'a>,
}

/// Which keys a layer takes.
pub enum KeyClaim<'a> {
    /// The layer is not there right now.
    Closed,
    /// Every key. Layers below see none.
    AllKeys,
    /// The keys the function answers `true` to.
    Keys(&'a dyn Fn(&KeyEvent) -> bool),
}

impl KeyClaim<'_> {
    /// Every key while `is_open`, none otherwise: a modal.
    #[must_use]
    pub const fn when_open(is_open: bool) -> Self {
        if is_open { Self::AllKeys } else { Self::Closed }
    }

    /// Whether the layer takes `key`.
    fn takes(&self, key: &KeyEvent) -> bool {
        match self {
            Self::Closed => false,
            Self::AllKeys => true,
            Self::Keys(is_taken) => is_taken(key),
        }
    }
}

/// The first layer that takes `key`, from the top down.
pub fn find_key_layer<L: Copy>(key: &KeyEvent, layers: &[KeyLayer<'_, L>]) -> Option<L> {
    layers
        .iter()
        .find(|layer| layer.claim.takes(key))
        .map(|layer| layer.id)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: PASS, 14 tests.

Run `cargo check --locked -p avandar-tui-widgets --no-default-features --all-targets`
again, then with `--all-features` in place of `--no-default-features`.
Require both to pass and rerun `./scripts/ci/check-features.sh`.
Check that the widgets build no longer reports unused `crossterm`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): match keys however a terminal reports them"
```

### Task 2: The laboratory, and the two dead keys

The proof this slice owes. On the US layout Option+U and Option+E are dead keys:
the accent waits for the next letter. What iTerm2 sends for one alone is
measured here, before anything else is built on the table.

**Files:**

- Create: `examples/widget_lab.rs`, `examples/widget_lab/{app,args,log,records}.rs`
  in `crates/avandar-tui-widgets/`; `rig/xterm/src/labs/widget_lab.mjs` and
  `widget_lab/{alt_keys,exits,steps}.mjs` beside it;
  `rig/iterm2/driver/labs/widget_lab.py` and
  `widget_scenarios/{__init__,option_keys,session}.py` beside it;
  `rig/iterm2/tests/test_widget_scenarios_unit.py`
- Modify: `crates/avandar-tui-widgets/Cargo.toml`, `Cargo.lock`

- [ ] **Step 1: Write the failing scenarios for xterm.js**

Every step ends with F2, which the laboratory answers with a numbered fence, so
a key that sends nothing is told from one that is slow. The scenario of the
glyphs types the characters themselves, because xterm.js on macOS sends nothing
for Option.

Create `rig/xterm/src/labs/widget_lab.mjs`:

```js
/** The widget laboratory: keys, chords and pastes as the parts that read them see them. */

import { runAltKeysScenario, runOptionGlyphsScenario } from './widget_lab/alt_keys.mjs';
import { runPanicScenario, runQuitScenario } from './widget_lab/exits.mjs';

const EVERYWHERE = Object.freeze({
  isInAll: true,
  tmux: ['none', 'stock', 'full'],
  platforms: ['linux', 'macos', 'windows'],
});

export default Object.freeze({
  package: 'avandar-tui-widgets',
  features: [],
  summary: 'Alt keys as each terminal reports them',
  defaultScenario: 'all',
  timeoutMs: 20000,
  scenarios: {
    quit: { ...EVERYWHERE, summary: 'No mode is left on after Ctrl+Q', run: runQuitScenario },
    panic: { ...EVERYWHERE, summary: 'No mode is left on after a panic', run: runPanicScenario },
    'alt-keys': {
      ...EVERYWHERE,
      summary: 'Alt and a letter arrives as measured',
      run: runAltKeysScenario,
    },
    'option-glyphs': {
      ...EVERYWHERE,
      platforms: ['linux', 'macos'],
      summary: 'The characters macOS types for Option and a key name that key',
      run: runOptionGlyphsScenario,
    },
  },
  ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
});
```

Create `rig/xterm/src/labs/widget_lab/alt_keys.mjs`:

```js
/** Keys held with Alt, or Option, however the terminal reports them. */

import assert from 'node:assert/strict';

import { pressKey, runFencedStep, withWidgetLab } from './steps.mjs';

const LETTERS_AND_DIGITS = Object.freeze([...'abcdefghijklmnopqrstuvwxyz0123456789']);

// Option and h, j, 1, 8, u and e on the US layout of macOS.
const OPTION_GLYPHS = Object.freeze({
  '\u02D9': 'h', '\u2206': 'j', '\u00A1': '1', '\u2022': '8', '\u00A8': 'u', '\u00B4': 'e',
});

/** Holds Alt with every letter and digit of the US layout. */
export function runAltKeysScenario(runtime) {
  return withWidgetLab(runtime, 'alt-keys', async (context) => {
    const decoded = {};
    for (const character of LETTERS_AND_DIGITS) {
      const records = await pressKey(context, `Alt+${character}`);
      const answer = records.find((record) => record.decoded === 'alt') ?? null;
      if (process.platform === 'darwin') {
        // xterm.js keeps Option to itself on macOS unless its embedder says otherwise.
        assert.deepEqual(records, [], `Option+${character} must send nothing on macOS`);
      } else {
        assert.deepEqual(answer, { decoded: 'alt', character, is_from_chord: true });
      }
      decoded[character] = answer;
    }
    return { decoded };
  });
}

/** Types the characters themselves, as a terminal that sends the layout's does. */
export function runOptionGlyphsScenario(runtime) {
  return withWidgetLab(runtime, 'option-glyphs', async (context) => {
    for (const [glyph, character] of Object.entries(OPTION_GLYPHS)) {
      const records = await runFencedStep(
        context, () => context.bridge.page.keyboard.insertText(glyph), `the glyph of ${character}`,
      );
      assert.deepEqual(
        records.find((record) => record.decoded === 'alt'),
        { decoded: 'alt', character, is_from_chord: false },
        JSON.stringify(records),
      );
    }
    return { glyphs: OPTION_GLYPHS };
  });
}
```

Create `rig/xterm/src/labs/widget_lab/exits.mjs`:

```js
/** Leaving the widget laboratory gives the terminal back as it was. */

import assert from 'node:assert/strict';

import { waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';

function assertModesAreOff(state) {
  assert.equal(state.bracketedPasteMode, false, 'pastes must be plain again');
  assert.equal(state.mouseTrackingMode, 'none', 'no mouse mode may be left on');
}

/** Quits with Ctrl+Q and checks the terminal's modes. */
export function runQuitScenario(runtime) {
  return runExitScenario(runtime, 'quit', 'Control+q', (outcome) => {
    assert.equal(outcome.exitCode, 0, 'Ctrl+Q must exit with 0');
  });
}

/** Panics with Ctrl+X and checks the same. */
export function runPanicScenario(runtime) {
  return runExitScenario(runtime, 'panic', 'Control+x', (outcome) => {
    assert.ok(outcome.exitCode !== 0 || outcome.signal, 'a panic must not exit with 0');
  });
}

function runExitScenario(runtime, label, key, assertOutcome) {
  return withManagedSession(runtime, [], async (context) => {
    await waitForProbeReady(context.logPath, context.timeoutMs, context.session.exitPromise);
    await context.bridge.page.keyboard.press(key);
    const outcome = await context.session.waitForExit(context.timeoutMs);
    assertOutcome(outcome);
    const stateAfterExit = await context.bridge.getTerminalState(context.timeoutMs);
    assertModesAreOff(stateAfterExit);
    return { scenario: label, exitCode: outcome.exitCode, stateAfterExit };
  }, label);
}
```

Create `rig/xterm/src/labs/widget_lab/steps.mjs`:

```js
/** Presses, pastes and fences, and the records the laboratory wrote for each. */

import assert from 'node:assert/strict';

import { readCompleteJsonLines, waitForLogRecords, waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';

function waitForRecords(context, selectRecords, description) {
  return waitForLogRecords(context.logPath, selectRecords, {
    timeoutMs: context.timeoutMs,
    processExitPromise: context.session.exitPromise,
    description,
  });
}

/**
 * Runs `performAction`, presses F2, and returns the records the laboratory
 * wrote before the fence. Releases, which only Windows reports, are left out.
 */
export async function runFencedStep(context, performAction, label) {
  const numRecords = readCompleteJsonLines(context.logPath).length;
  await performAction();
  await context.bridge.page.keyboard.press('F2');
  const records = await waitForRecords(context, (allRecords) => {
    const newRecords = allRecords.slice(numRecords);
    const fenceIndex = newRecords.findIndex((record) => record.fence !== undefined);
    return fenceIndex < 0 ? null : newRecords.slice(0, fenceIndex);
  }, `the fence after ${label}`);
  return records.filter((record) => record.kind !== 'Release');
}

/** Presses one key, named as Playwright names it, and returns its records. */
export function pressKey(context, key) {
  return runFencedStep(context, () => context.bridge.page.keyboard.press(key), key);
}

/**
 * Starts the laboratory, runs `runSteps` once it reads keys, quits it, and
 * checks that it left cleanly.
 */
export function withWidgetLab(runtime, label, runSteps) {
  return withManagedSession(runtime, [], async (context) => {
    const readyRecords = await waitForProbeReady(
      context.logPath, context.timeoutMs, context.session.exitPromise,
    );
    const result = await runSteps({ ...context, readyRecords });
    await context.bridge.page.keyboard.press('Control+q');
    const exitOutcome = await context.session.waitForExit(context.timeoutMs);
    assert.equal(exitOutcome.exitCode, 0, 'the laboratory must quit cleanly');
    return { scenario: label, tmuxServerInfo: context.session.tmuxServerInfo ?? null, ...result };
  }, label);
}
```

- [ ] **Step 2: Run them**

Run: `just xterm widget_lab`

Expected: FAIL with ``no example target named `widget_lab` in
`avandar-tui-widgets` package``.

- [ ] **Step 3: Write the laboratory**

Until Task 7 it has no part to give a key to: it logs each event and what
`decode_alt_key` says.

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
[dev-dependencies]
```

with:

```toml
[dev-dependencies]
# The laboratory runs in a real terminal: a guard, an input reader, a backend.
avandar-tui-term.workspace = true
ratatui = { workspace = true, features = ["crossterm"] }
```

Create `crates/avandar-tui-widgets/examples/widget_lab.rs`:

```rust
//! A laboratory for the parts that read keys. It logs every event it gets and
//! what the crate makes of it, so a harness can press real keys and check.
#[path = "widget_lab/app.rs"]
mod app;
#[path = "widget_lab/args.rs"]
mod args;
#[path = "widget_lab/log.rs"]
mod log;
#[path = "widget_lab/records.rs"]
mod records;

use std::error::Error;
use std::process::ExitCode;
use std::time::Duration;

use app::{App, Step};
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
use avandar_tui_term::input::InputReader;
use avandar_tui_term::panic::install_panic_hook;
use avandar_tui_term::screen::{ScreenChoice, TerminalOutput};
use log::LabLog;
use ratatui::{Terminal, backend::CrosstermBackend, text::Line};

/// The whole screen.
const SCREEN: &str = "widget_lab: F2 fence, Ctrl+Q quit, Ctrl+X panic";

/// How long one wait for an event lasts. The loop then waits again.
const EVENT_WAIT: Duration = Duration::from_secs(60);

fn main() -> ExitCode {
    let log_path = match args::parse_args(std::env::args().skip(1)) {
        Ok(Some(log_path)) => log_path,
        Ok(None) => {
            print!("{}", args::HELP);
            return ExitCode::SUCCESS;
        }
        Err(problem) => {
            eprintln!("widget_lab: {problem}\n\n{}", args::HELP);
            return ExitCode::from(2);
        }
    };
    match run(&log_path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("widget_lab: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(log_path: &str) -> Result<(), Box<dyn Error>> {
    let mut log = LabLog::create(log_path)?;
    install_panic_hook();
    let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen())?;
    let output = TerminalOutput::open(ScreenChoice::Stdout)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(output))?;
    let mut reader = InputReader::new();
    let mut app = App::new();
    terminal.draw(|frame| frame.render_widget(Line::from(SCREEN), frame.area()))?;
    log.mark_ready()?;
    loop {
        let Some(event) = reader.next_event(EVENT_WAIT)? else {
            continue;
        };
        match app.handle_event(&event) {
            Step::Quit => break,
            Step::Panic => panic!("widget_lab was asked to panic"),
            Step::Continue(records) => log.write_all(&records)?,
        }
    }
    guard.restore()?;
    Ok(())
}
```

Create `crates/avandar-tui-widgets/examples/widget_lab/app.rs`:

```rust
//! What the laboratory does with each event.

use avandar_tui_widgets::command::{KeyChord, decode_alt_key, is_press};
use crossterm::event::{Event, KeyCode, KeyEvent};
use serde_json::{Value, json};

use crate::records::record_from_event;

const QUIT: KeyChord = KeyChord::ctrl('q');
const PANIC: KeyChord = KeyChord::ctrl('x');
const FENCE: KeyChord = KeyChord::plain(KeyCode::F(2));

/// What the loop does after an event.
pub enum Step {
    Continue(Vec<Value>),
    Quit,
    Panic,
}

/// The laboratory's state.
pub struct App {
    num_fences: u32,
}

impl App {
    pub const fn new() -> Self {
        Self { num_fences: 0 }
    }

    /// Reads one event. The records say what it was and what the crate makes
    /// of it.
    pub fn handle_event(&mut self, event: &Event) -> Step {
        let mut records: Vec<Value> = record_from_event(event).into_iter().collect();
        if let Event::Key(key) = event {
            if FENCE.matches(key) {
                return Step::Continue(self.write_fence(key));
            }
            if is_press(key) && QUIT.matches(key) {
                return Step::Quit;
            }
            if is_press(key) && PANIC.matches(key) {
                return Step::Panic;
            }
            records.extend(record_from_alt_key(key));
        }
        Step::Continue(records)
    }

    /// The fence key is no event of its own: a harness reads up to its record.
    fn write_fence(&mut self, key: &KeyEvent) -> Vec<Value> {
        if !is_press(key) {
            return Vec::new();
        }
        self.num_fences += 1;
        vec![json!({"fence": self.num_fences})]
    }
}

/// What the crate says `key` is with Alt or Option held.
fn record_from_alt_key(key: &KeyEvent) -> Option<Value> {
    let alt_key = decode_alt_key(key)?;
    Some(json!({
        "decoded": "alt",
        "character": alt_key.character,
        "is_from_chord": alt_key.is_from_chord,
    }))
}
```

Create `crates/avandar-tui-widgets/examples/widget_lab/args.rs`:

```rust
//! The laboratory's command line.

/// What `--help` prints.
pub const HELP: &str = "\
Log every key, and what the crate makes of it.

Usage: widget_lab --log <path>

Options:
  --log <path>  Write one JSON object per line to this file. An empty file
                <path>.ready appears once the terminal is set up.
  -h, --help    Show this help

Keys: F2 writes a numbered fence to the log, Ctrl+Q quits, Ctrl+X panics.
";

/// The log's path, or `None` when help was asked for.
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<String>, String> {
    let mut args = args.into_iter();
    let mut log_path = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--log" => log_path = Some(args.next().ok_or("--log needs a path")?),
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    log_path
        .map(Some)
        .ok_or_else(|| "--log <path> is missing".to_owned())
}
```

Create `crates/avandar-tui-widgets/examples/widget_lab/log.rs`:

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

Create `crates/avandar-tui-widgets/examples/widget_lab/records.rs`:

```rust
//! Events as records of the log.

use crossterm::event::{Event, KeyEvent, KeyModifiers};
use serde_json::{Value, json};

/// The record of `event`. `None` for events the laboratory has no use for.
pub fn record_from_event(event: &Event) -> Option<Value> {
    match event {
        Event::Key(key) => Some(record_from_key(key)),
        Event::Paste(text) => Some(json!({"event": "paste", "text": text})),
        _ => None,
    }
}

fn record_from_key(key: &KeyEvent) -> Value {
    json!({
        "event": "key",
        "code": format!("{:?}", key.code),
        "modifiers": modifiers_to_names(key.modifiers),
        "kind": format!("{:?}", key.kind),
    })
}

/// `Ctrl+Alt`, or nothing. crossterm's own names differ between platforms.
fn modifiers_to_names(modifiers: KeyModifiers) -> String {
    [
        (KeyModifiers::CONTROL, "Ctrl"),
        (KeyModifiers::ALT, "Alt"),
        (KeyModifiers::SHIFT, "Shift"),
        (KeyModifiers::SUPER, "Super"),
        (KeyModifiers::HYPER, "Hyper"),
        (KeyModifiers::META, "Meta"),
    ]
    .into_iter()
    .filter(|(modifier, _)| modifiers.contains(*modifier))
    .map(|(_, name)| name)
    .collect::<Vec<_>>()
    .join("+")
}
```

- [ ] **Step 4: Run them again**

Cargo adds the new dependency of the crate to `Cargo.lock`. Read that diff: only
the crate's own list grows.

Run: `just xterm widget_lab`

Expected: PASS for `quit`, `panic`, `alt-keys` and, on macOS and Linux,
`option-glyphs`. On macOS every value of `alt-keys` is `null`, because xterm.js
keeps Option to itself there. On Linux and Windows each is the letter, with
`is_from_chord` true.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-widgets rig/xterm/src/labs
git commit -m "test(widgets): add a laboratory for keys"
```

- [ ] **Step 6: Write the failing tests for the iTerm2 scenarios**

They run the scenarios on a laboratory that answers as told, so a wrong key, and
a key that sends nothing, are seen to fail before the virtual machine is used.

Create `rig/iterm2/tests/test_widget_scenarios_unit.py`:

```python
"""What the widget laboratory's scenarios press in iTerm2, and what they refuse."""

from __future__ import annotations

from collections.abc import Callable, Iterator, Sequence
from contextlib import contextmanager
import json
from pathlib import Path
import sys
import tempfile
from types import ModuleType
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs.widget_scenarios import option_keys  # noqa: E402
from driver.labs.widget_scenarios.session import Record, WidgetLab, chord_to_tokens  # noqa: E402
from driver.vnc_input import ModifierMap  # noqa: E402

MODIFIERS = ModifierMap(option_key="meta", command_key="alt")
FENCE = ("key", "f2")

AnswerTokens = Callable[[tuple[str, ...]], list[Record]]


def run_with_fake_lab(
    module: ModuleType, scenario_name: str, answer_tokens: AnswerTokens
) -> dict[str, object]:
    """Runs a scenario of `module` on a laboratory that logs what `answer_tokens` returns, then a fence."""
    with tempfile.TemporaryDirectory() as directory:
        log_path = Path(directory) / "lab.jsonl"
        log_path.touch()

        def run_tokens(tokens: Sequence[str]) -> None:
            has_fence = tuple(tokens[-2:]) == FENCE
            records = answer_tokens(tuple(tokens[:-2] if has_fence else tokens))
            with log_path.open("a", encoding="utf-8") as log:
                for record in [*records, *([{"fence": 1}] if has_fence else [])]:
                    log.write(json.dumps(record) + "\n")

        context = mock.Mock(timeout_seconds=0.05, tmux_mode=None)
        session = mock.Mock(host_log_path=log_path, host_exit_path=Path(directory) / "exit.json")
        lab = WidgetLab(context, mock.Mock(run_tokens=run_tokens), session, MODIFIERS, [])

        @contextmanager
        def open_fake_lab(*_args: object, **_options: object) -> Iterator[WidgetLab]:
            yield lab

        with mock.patch.object(module, "open_widget_lab", open_fake_lab):
            return getattr(module, scenario_name)(context)


def answer_glyphs(glyphs: dict[str, tuple[str, str]]) -> AnswerTokens:
    """Answers `key <name>` with the character and the decoded key of `glyphs`."""

    def answer(tokens: tuple[str, ...]) -> list[Record]:
        if "key" not in tokens:
            return []
        glyph = glyphs.get(tokens[tokens.index("key") + 1])
        if glyph is None:
            return []
        typed, character = glyph
        return [
            {"event": "key", "code": f"Char('{typed}')", "modifiers": "", "kind": "Press"},
            {"decoded": "alt", "character": character, "is_from_chord": False},
        ]

    return answer


class ChordTests(unittest.TestCase):
    def test_chords_are_pressed_as_on_a_us_keyboard(self) -> None:
        for chord, tokens in (
            ("Page Down", ["key", "pgdn"]),
            ("j", ["key", "j"]),
            ("G", ["keydown", "shift", "key", "g", "keyup", "shift"]),
            ("$", ["keydown", "shift", "key", "4", "keyup", "shift"]),
            ("Ctrl+P", ["keydown", "ctrl", "key", "p", "keyup", "ctrl"]),
            ("Ctrl+Home", ["keydown", "ctrl", "key", "home", "keyup", "ctrl"]),
            ("Alt+Enter", ["keydown", "meta", "key", "enter", "keyup", "meta"]),
        ):
            self.assertEqual(chord_to_tokens(chord, MODIFIERS), tokens, chord)


class DeadKeyTests(unittest.TestCase):
    def test_both_dead_keys_are_reported_as_they_arrived(self) -> None:
        answer = answer_glyphs({"u": ("\u00a8", "u"), "e": ("\u00b4", "e")})
        report = run_with_fake_lab(option_keys, "run_dead_keys_scenario", answer)
        self.assertEqual(report["arrivals"]["u"]["code"], "Char('\u00a8')")

    def test_a_key_that_sends_nothing_before_the_next_one_is_refused(self) -> None:
        with self.assertRaisesRegex(DriverRuntimeError, r"what Option\+u sends before another key"):
            run_with_fake_lab(option_keys, "run_dead_keys_scenario", answer_glyphs({}))

    def test_another_character_is_refused_with_what_arrived(self) -> None:
        answer = answer_glyphs({"u": ("\u0308", "i")})
        with self.assertRaisesRegex(DriverRuntimeError, r"Option\+u was not decoded.*\u0308"):
            run_with_fake_lab(option_keys, "run_dead_keys_scenario", answer)


if __name__ == "__main__":
    unittest.main()
```

- [ ] **Step 7: Run them**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expected: FAIL with
`ModuleNotFoundError: No module named 'driver.labs.widget_scenarios'`.

- [ ] **Step 8: Write the iTerm2 scenarios**

`dead-keys` waits for a record before it presses F2. F2 would otherwise be the
next key the accent waits for, and hide that nothing came on its own.

Create `rig/iterm2/driver/labs/widget_lab.py`:

```python
"""The widget laboratory in iTerm2, driven through a real keyboard and pasteboard."""

from __future__ import annotations

from driver.labs.widget_scenarios.option_keys import (
    run_dead_keys_scenario,
    run_option_keys_scenario,
)
from driver.labs.widget_scenarios.session import run_panic_scenario, run_quit_scenario

DEFAULT_SCENARIO = "all"
SCENARIOS = {
    "quit": run_quit_scenario,
    "panic": run_panic_scenario,
    "dead-keys": run_dead_keys_scenario,
    "option-keys": run_option_keys_scenario,
}
IN_ALL = tuple(SCENARIOS)
```

Create `rig/iterm2/driver/labs/widget_scenarios/__init__.py`:

```python
"""What the widget laboratory's scenarios press in iTerm2, and what must come back."""
```

Create `rig/iterm2/driver/labs/widget_scenarios/option_keys.py`:

```python
"""Keys held with Option, with each of iTerm2's settings for that key."""

from __future__ import annotations

from collections.abc import Sequence

from driver.labs.widget_scenarios.session import (
    Record, WidgetLab, find_key, open_widget_lab, require,
)
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import build_chord_tokens

# Dead keys on the US layout: the accent waits for the next letter.
DEAD_KEYS = ("u", "e")

# Every other key of the US layout that the crate knows with Option.
OPTION_KEYS = "1234567890abcdfghjklmopqrstvwxyz[]-=;,./\\"

# With Escape before them these two start sequences of their own.
SEQUENCE_STARTS = "[]"

# iTerm2's settings for the Option key.
OPTION_SENDS_NORMAL = 0
OPTION_SENDS_ESCAPE = 2


def find_alt_key(records: Sequence[Record]) -> Record | None:
    """Returns what the crate made of a key held with Option, or None."""
    return next((record for record in records if record.get("decoded") == "alt"), None)


def _press_option(lab: WidgetLab, character: str) -> list[str]:
    return build_chord_tokens(character, (lab.modifiers.option_key,))


def run_dead_keys_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Option+U and Option+E are decoded, and arrive before another key is pressed."""
    arrivals = {}
    with open_widget_lab(context, "dead-keys") as lab:
        for key in DEAD_KEYS:
            # F2 would be the next key, so the record has to come before it is pressed.
            records = lab.run_until_logged(_press_option(lab, key), f"Option+{key}")
            expected = {"decoded": "alt", "character": key, "is_from_chord": False}
            require(find_alt_key(records) == expected, f"Option+{key} was not decoded: {records}.")
            arrivals[key] = find_key(records)
    return {"scenario": "dead-keys", "arrivals": arrivals, "passed": True}


def run_option_keys_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Option and a key is the same key with iTerm2's default and with Esc+."""
    report: dict[str, object] = {"scenario": "option-keys"}
    for setting, option_sends in (("normal", OPTION_SENDS_NORMAL), ("escape", OPTION_SENDS_ESCAPE)):
        is_escape = option_sends == OPTION_SENDS_ESCAPE
        arrivals = {}
        with open_widget_lab(context, f"option-keys-{setting}", option_sends) as lab:
            for character in OPTION_KEYS:
                if is_escape and character in SEQUENCE_STARTS:
                    continue
                records = lab.run_fenced(_press_option(lab, character), f"Option+{character}")
                expected = {"decoded": "alt", "character": character, "is_from_chord": is_escape}
                require(
                    find_alt_key(records) == expected,
                    f"Option+{character} with {setting} was not decoded: {records}.",
                )
                arrivals[character] = find_key(records).get("code")
        report[setting] = arrivals
    return {**report, "passed": True}
```

Create `rig/iterm2/driver/labs/widget_scenarios/session.py`:

```python
"""One session of the widget laboratory in iTerm2, and the keys sent to it."""

from __future__ import annotations

from collections.abc import Iterator, Sequence
from contextlib import contextmanager
from dataclasses import dataclass
import shutil

from driver.cli_args import DriverRuntimeError
from driver.interactive_steps import ensure_iterm_window_focused, wait_for_session_exit_and_teardown
from driver.iterm_window import (
    GuestItermSession, SessionLaunchSpec, launch_iterm_session, resolve_session_geometry,
)
from driver.mouse_scenarios.vnc_bridge import PersistentLabVnc
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import ModifierMap, build_chord_tokens
from driver.wait_helpers import poll_until, read_complete_jsonl_records, wait_for_probe_ready

Record = dict[str, object]

# The names the crate prints for keys that vncdo calls something else.
VNC_KEY_NAMES = {
    "Up": "up", "Down": "down", "Left": "left", "Right": "right", "Home": "home", "End": "end",
    "Page Up": "pgup", "Page Down": "pgdn", "Enter": "enter", "Space": "space", "Tab": "tab",
    "Backspace": "bsp", "Delete": "del",
}

# Characters a US keyboard types with Shift. The VNC server presses the key without it.
SHIFTED_CHARACTERS = {"$": "4", "^": "6"}


def require(is_met: bool, message: str) -> None:
    """Raises a driver error with `message` when a requirement is not met."""
    if not is_met:
        raise DriverRuntimeError(message, "Read the laboratory's log, which RIG_ITERM2_LOG_DIR keeps.")


def find_key(records: Sequence[Record]) -> Record:
    """Returns the first key a step delivered, or an empty record."""
    return next((record for record in records if record.get("event") == "key"), {})


def find_line(records: Sequence[Record]) -> Record:
    """Returns what the line editor last said about itself in a step, or an empty record."""
    return next((record for record in reversed(records) if record.get("part") == "line"), {})


def chord_to_tokens(chord: str, modifiers: ModifierMap) -> list[str]:
    """Turns a chord as the crate prints it, such as `Ctrl+P` or `Page Down`, into VNC tokens."""
    *prefixes, key_name = chord.split("+")
    held = [{"Ctrl": modifiers.ctrl_key, "Alt": modifiers.option_key}[prefix] for prefix in prefixes]
    if key_name in VNC_KEY_NAMES:
        return build_chord_tokens(VNC_KEY_NAMES[key_name], held)
    if key_name in SHIFTED_CHARACTERS:
        return build_chord_tokens(SHIFTED_CHARACTERS[key_name], [*held, modifiers.shift_key])
    # A letter with Ctrl or Option is printed large and pressed without Shift.
    if key_name.isupper() and not held:
        held.append(modifiers.shift_key)
    return build_chord_tokens(key_name.lower(), held)


@dataclass(frozen=True)
class WidgetLab:
    """A laboratory that reads keys, in a focused iTerm2 window."""

    context: ScenarioRuntimeContext
    vnc: PersistentLabVnc
    session: GuestItermSession
    modifiers: ModifierMap
    ready_records: list[Record]

    def read_records(self) -> list[Record]:
        """Returns every whole record of the log."""
        return read_complete_jsonl_records(self.session.host_log_path)

    def send(self, tokens: Sequence[str]) -> None:
        """Presses keys without waiting for what they cause."""
        self.vnc.run_tokens(tokens)

    def run_fenced(self, tokens: Sequence[str], label: str) -> list[Record]:
        """Presses keys and F2, and returns what the laboratory logged before the fence."""
        num_records = len(self.read_records())
        self.send([*tokens, "key", "f2"])
        return self.wait_for_fence(num_records, label)

    def run_until_logged(self, tokens: Sequence[str], label: str) -> list[Record]:
        """Presses keys and waits for a record before it presses F2, then does the same."""
        num_records = len(self.read_records())
        self.send(tokens)
        poll_until(
            lambda: len(self.read_records()) > num_records or None, self.context.timeout_seconds,
            f"what {label} sends before another key",
        )
        self.send(("key", "f2"))
        return self.wait_for_fence(num_records, label)

    def press(self, chord: str) -> list[Record]:
        """Presses one chord as the crate prints it."""
        return self.run_fenced(chord_to_tokens(chord, self.modifiers), chord)

    def type_text(self, text: str) -> list[Record]:
        """Types small letters and spaces, one key after another."""
        tokens = [
            token
            for character in text
            for token in build_chord_tokens("space" if character == " " else character)
        ]
        return self.run_fenced(tokens, f"typing {text!r}")

    def wait_for_fence(self, num_records: int, label: str) -> list[Record]:
        """Returns the records after the first `num_records` up to the next fence."""

        def find_fence() -> list[Record] | None:
            new_records = self.read_records()[num_records:]
            for index, record in enumerate(new_records):
                if "fence" in record:
                    return new_records[:index]
            require(not self.session.host_exit_path.is_file(), f"The laboratory ended after {label}.")
            return None

        return poll_until(find_fence, self.context.timeout_seconds, f"the fence after {label}")


@contextmanager
def open_widget_lab(
    context: ScenarioRuntimeContext, label: str, option_sends: int = 0, last_chord: str = "Ctrl+Q",
) -> Iterator[WidgetLab]:
    """Runs one laboratory, gives it the keyboard, and checks how it ends.

    `option_sends` is iTerm2's setting for the Option key: 0 is Normal, 2 is Esc+.
    """
    # A tips dialog could otherwise cover the window. The run restores every preference.
    context.vm.exec_guest("defaults write com.googlecode.iterm2 NoSyncTipsDisabled -bool true")
    session_id = context.next_session_id(label.replace("-", "_"))
    session = launch_iterm_session(context.vm, SessionLaunchSpec(
        session_id, context.guest_program_path, list(context.extra_args), context.tmux_mode,
        context.get_guest_tmux_config_path_from_mode(context.tmux_mode), option_sends=option_sends,
    ))
    timeout = context.timeout_seconds
    try:
        ready_records = wait_for_probe_ready(session.host_log_path, timeout, session.host_exit_path)
        modifiers = context.vnc.calibrate_modifiers(context.vm)
        with PersistentLabVnc(context.vnc) as vnc:
            geometry = resolve_session_geometry(context.vm, session, timeout)
            ensure_iterm_window_focused(context.vm, vnc, geometry, timeout)
            yield WidgetLab(context, vnc, session, modifiers, ready_records)
            vnc.run_tokens(chord_to_tokens(last_chord, modifiers))
            # This also fails when a terminal mode was left on.
            exit_code = wait_for_session_exit_and_teardown(session, timeout)["exitCode"]
        is_panic = last_chord == "Ctrl+X"
        require((exit_code != 0) == is_panic, f"The laboratory ended with {exit_code} after {last_chord}.")
    finally:
        if context.artifact_dir and session.host_log_path.is_file():
            context.artifact_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(session.host_log_path, context.artifact_dir / f"{session_id}.jsonl")


def run_quit_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """No mode is left on after Ctrl+Q."""
    with open_widget_lab(context, "quit"):
        pass
    return {"scenario": "quit", "passed": True}


def run_panic_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """No mode is left on after a panic."""
    with open_widget_lab(context, "panic", last_chord="Ctrl+X"):
        pass
    return {"scenario": "panic", "passed": True}
```

- [ ] **Step 9: Run them again**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expected: PASS. `test_widget_scenarios_unit.py` has 4 tests.

- [ ] **Step 10: Press the two dead keys in iTerm2**

On the machine that has the virtual machine:

```sh
just iterm2 widget_lab dead-keys
just iterm2 widget_lab option-keys
```

Expected: PASS. In the first report `arrivals.u.code` is `Char('¨')` or the
combining accent `Char('\u{308}')`, and `arrivals.e.code` is `Char('´')` or
`Char('\u{301}')`. The second report has 41 keys under `normal` and 39 under
`escape`.

If it fails:

- **Another character arrived** (`Option+u was not decoded`, with the records).
  The table is wrong and the terminal is right. Replace both characters of that
  key in `src/command/keys/option_glyph.rs` by the one that arrived, change its
  two rows of `OPTION_GLYPHS` in `src/command/keys/tests.rs` to one, run
  `cargo test -p avandar-tui-widgets --lib command`, and press again. A
  character of another key in `option-keys` is corrected the same way.
- **Nothing arrived before the next key** (`Timed out` waiting for `what
  Option+u sends before another key`). No table can decode it. Take that key
  out of `option_glyph.rs`, of the test's table and of `DEAD_KEYS`, note it in
  the report of this slice, and go on: what its commands use instead is a
  change to the spec, which is not made here. The rest of the table stands.

- [ ] **Step 11: Commit**

```sh
git add crates/avandar-tui-widgets rig/iterm2
git commit -m "test(widgets): press the Option keys in iTerm2"
```

### Task 3: Motions and their tables

**Files:**

- Create: `src/command/motion/settings.rs`, `src/command/motion/tables.rs`,
  `src/command/motion/tests.rs`, `src/command/motion/tables/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `src/command/mod.rs`, `src/command/motion.rs`, `tests/settings.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
pub use motion::KeyChord;
```

with:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
```

In `crates/avandar-tui-widgets/src/command/motion.rs`, replace:

```rust

pub use chord::KeyChord;
```

with:

```rust
mod settings;
mod tables;

pub use chord::KeyChord;
pub use settings::ListSettings;
```

Create `crates/avandar-tui-widgets/src/command/motion/tests.rs`:

```rust
//! Tables of any motion type, and counts.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::{KeyChord, Motion, MotionTable};

const CTRL: KeyModifiers = KeyModifiers::CONTROL;
const SHIFT: KeyModifiers = KeyModifiers::SHIFT;

fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, modifiers)
}

fn typed(character: char, modifiers: KeyModifiers) -> KeyEvent {
    press(KeyCode::Char(character), modifiers)
}

fn of_kind(key: KeyEvent, kind: KeyEventKind) -> KeyEvent {
    KeyEvent { kind, ..key }
}

#[test]
fn the_closer_of_two_ctrl_chords_wins_in_any_order() {
    let plain = (KeyChord::ctrl('k'), "plain");
    let shifted = (KeyChord::new(KeyCode::Char('k'), CTRL | SHIFT), "shifted");
    for bindings in [[plain, shifted], [shifted, plain]] {
        let table = MotionTable::new(bindings);
        assert_eq!(table.motion_for(&typed('k', CTRL)), Some(&"plain"));
        let pressed = typed('K', CTRL | SHIFT);
        assert_eq!(table.motion_for(&pressed), Some(&"shifted"));
    }
}

#[test]
fn enter_with_ctrl_runs_ctrl_j_unless_it_has_a_row_of_its_own() {
    let line_feed = press(KeyCode::Enter, CTRL);
    let table = MotionTable::new([(KeyChord::ctrl('j'), "j")]);
    assert_eq!(table.motion_for(&line_feed), Some(&"j"));
    let ctrl_enter = KeyChord::new(KeyCode::Enter, CTRL);
    let table = table.with_bindings([(ctrl_enter, "enter")]);
    assert_eq!(table.motion_for(&line_feed), Some(&"enter"));
    assert_eq!(table.motion_for(&typed('j', CTRL)), Some(&"j"));
}

#[test]
fn a_later_binding_replaces_one_for_the_same_chord() {
    let back_tab = press(KeyCode::BackTab, SHIFT);
    let table = MotionTable::new([(KeyChord::plain(KeyCode::BackTab), 1)])
        .with_bindings([(KeyChord::new(KeyCode::Tab, SHIFT), 2)]);
    assert_eq!(table.motion_for(&back_tab), Some(&2));
    assert_eq!(table.chords_for(&1).count(), 0);
    let chords: Vec<KeyChord> = table.chords_for(&2).collect();
    assert_eq!(chords, [KeyChord::plain(KeyCode::BackTab)]);
    let without = table.without(&chords);
    assert_eq!(without.motion_for(&back_tab), None);
}

#[test]
fn a_release_is_nothing_and_a_repeat_of_a_press_only_motion_is_dropped() {
    let table = MotionTable::new([
        (KeyChord::character('j'), Motion::Down(1)),
        (KeyChord::plain(KeyCode::Enter), Motion::Open),
    ])
    .with_press_only(|motion| *motion == Motion::Open);
    let down = typed('j', KeyModifiers::NONE);
    let released = of_kind(down, KeyEventKind::Release);
    assert_eq!(table.motion_for(&released), None);
    assert!(!table.is_repeat_to_drop(&released));

    let held_down = of_kind(down, KeyEventKind::Repeat);
    assert_eq!(table.motion_for(&held_down), Some(&Motion::Down(1)));
    assert!(!table.is_repeat_to_drop(&held_down));

    let enter = press(KeyCode::Enter, KeyModifiers::NONE);
    let held_enter = of_kind(enter, KeyEventKind::Repeat);
    assert_eq!(table.motion_for(&enter), Some(&Motion::Open));
    assert_eq!(table.motion_for(&held_enter), None);
    assert!(table.is_repeat_to_drop(&held_enter));
}

#[test]
fn option_glyphs_answer_for_alt_only_when_asked() {
    let table = MotionTable::new([(KeyChord::alt('h'), "left")]);
    let glyph = typed('\u{02D9}', KeyModifiers::NONE);
    assert_eq!(table.motion_for(&glyph), None);
    let table = table.with_option_glyphs();
    assert_eq!(table.motion_for(&glyph), Some(&"left"));
    assert_eq!(
        table.motion_for(&typed('h', KeyModifiers::ALT)),
        Some(&"left")
    );
    // A binding for the glyph itself comes first.
    let table = table.with_bindings([(KeyChord::character('\u{02D9}'), "typed")]);
    assert_eq!(table.motion_for(&glyph), Some(&"typed"));
}

#[test]
fn a_count_multiplies_what_can_be_counted() {
    assert_eq!(Motion::Down(1).with_count(5), Motion::Down(5));
    assert_eq!(Motion::PageUp(2).with_count(3), Motion::PageUp(6));
    assert_eq!(Motion::WordBack(1).with_count(0), Motion::WordBack(0));
    assert_eq!(Motion::Left(9999).with_count(9999), Motion::Left(u16::MAX));
    assert_eq!(Motion::Start.with_count(5), Motion::Numbered(5));
    assert_eq!(Motion::End.with_count(5), Motion::Numbered(5));
    assert_eq!(Motion::Numbered(3).with_count(5), Motion::Numbered(3));
    assert_eq!(Motion::Open.with_count(5), Motion::Open);
}
```

Create `crates/avandar-tui-widgets/src/command/motion/tables/tests.rs`:

```rust
//! Every key of the three tables.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::command::motion::{Motion, MotionTable};

const CTRL: KeyModifiers = KeyModifiers::CONTROL;
const SHIFT: KeyModifiers = KeyModifiers::SHIFT;

fn character(typed: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(typed), KeyModifiers::NONE)
}

fn with(typed: char, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(typed), modifiers)
}

fn named(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

/// Every key of `keys` runs `motion` in `table`.
fn assert_all_run(table: &MotionTable<Motion>, motion: Motion, keys: &[KeyEvent]) {
    for key in keys {
        assert_eq!(table.motion_for(key), Some(&motion), "{key:?}");
    }
}

#[test]
fn the_typing_table_leaves_letters_to_the_field() {
    let table = MotionTable::typing();
    let ups = [named(KeyCode::Up), with('p', CTRL), with('k', CTRL)];
    let downs = [named(KeyCode::Down), with('n', CTRL), with('j', CTRL)];
    assert_all_run(&table, Motion::Up(1), &ups);
    assert_all_run(&table, Motion::Down(1), &downs);
    assert_all_run(&table, Motion::PageUp(1), &[named(KeyCode::PageUp)]);
    assert_all_run(&table, Motion::PageDown(1), &[named(KeyCode::PageDown)]);
    assert_all_run(&table, Motion::Start, &[KeyEvent::new(KeyCode::Home, CTRL)]);
    assert_all_run(&table, Motion::End, &[KeyEvent::new(KeyCode::End, CTRL)]);
    assert_all_run(&table, Motion::Open, &[named(KeyCode::Enter)]);
    for typed in (' '..='~').map(character) {
        assert_eq!(table.motion_for(&typed), None, "{typed:?}");
    }
    assert_eq!(table.motion_for(&named(KeyCode::Home)), None);
    assert_eq!(table.motion_for(&named(KeyCode::Esc)), None);
}

#[test]
fn the_one_handed_table_works_from_both_sides() {
    let table = MotionTable::one_handed();
    let both = |letters: [char; 2]| {
        letters.map(|letter| [character(letter), with(letter.to_ascii_uppercase(), SHIFT)])
    };
    assert_all_run(&table, Motion::Up(1), both(['k', 'w']).as_flattened());
    assert_all_run(&table, Motion::Down(1), both(['j', 's']).as_flattened());
    assert_all_run(&table, Motion::Open, both(['l', 'd']).as_flattened());
    assert_all_run(&table, Motion::Back, both(['h', 'a']).as_flattened());
    assert_all_run(
        &table,
        Motion::Up(1),
        &[named(KeyCode::Up), with('p', CTRL)],
    );
    assert_all_run(
        &table,
        Motion::Down(1),
        &[named(KeyCode::Down), with('n', CTRL)],
    );
    assert_all_run(&table, Motion::PageUp(1), &[named(KeyCode::PageUp)]);
    assert_all_run(&table, Motion::PageDown(1), &[named(KeyCode::PageDown)]);
    assert_all_run(
        &table,
        Motion::Start,
        &[named(KeyCode::Home), character('g')],
    );
    assert_all_run(&table, Motion::End, &[named(KeyCode::End), character('G')]);
    let opens = [named(KeyCode::Enter), character(' '), named(KeyCode::Right)];
    assert_all_run(&table, Motion::Open, &opens);
    let backs = [named(KeyCode::Left), named(KeyCode::Backspace)];
    assert_all_run(&table, Motion::Back, &backs);
    for (digit, number) in ('1'..='9').zip(1..) {
        assert_all_run(&table, Motion::Numbered(number), &[character(digit)]);
    }
    for unbound in [character('0'), named(KeyCode::Esc)] {
        assert_eq!(table.motion_for(&unbound), None);
    }
}

#[test]
fn the_vim_table_has_vims_motions_and_no_answers() {
    let table = MotionTable::vim();
    for (motion, keys) in [
        (Motion::Up(1), vec![named(KeyCode::Up), character('k')]),
        (Motion::Down(1), vec![named(KeyCode::Down), character('j')]),
        (Motion::Left(1), vec![named(KeyCode::Left), character('h')]),
        (
            Motion::Right(1),
            vec![named(KeyCode::Right), character('l')],
        ),
        (Motion::WordForward(1), vec![character('w')]),
        (Motion::WordEnd(1), vec![character('e')]),
        (Motion::WordBack(1), vec![character('b')]),
        (Motion::RowStart, vec![character('0'), named(KeyCode::Home)]),
        (Motion::RowTextStart, vec![with('^', SHIFT)]),
        (Motion::RowEnd, vec![with('$', SHIFT), named(KeyCode::End)]),
        (Motion::HalfPageUp(1), vec![with('u', CTRL)]),
        (Motion::HalfPageDown(1), vec![with('d', CTRL)]),
        (Motion::PageUp(1), vec![named(KeyCode::PageUp)]),
        (Motion::PageDown(1), vec![named(KeyCode::PageDown)]),
        (Motion::End, vec![with('G', SHIFT)]),
    ] {
        assert_all_run(&table, motion, &keys);
    }
    for unbound in [named(KeyCode::Enter), character('g'), character('5')] {
        assert_eq!(table.motion_for(&unbound), None);
    }
}

#[test]
fn a_held_key_moves_again_and_chooses_once() {
    let held = |code| KeyEvent {
        kind: KeyEventKind::Repeat,
        ..named(code)
    };
    for table in [MotionTable::typing(), MotionTable::one_handed()] {
        let down = held(KeyCode::Down);
        assert_eq!(table.motion_for(&down), Some(&Motion::Down(1)));
        assert_eq!(table.motion_for(&held(KeyCode::Enter)), None);
    }
    let table = MotionTable::one_handed();
    assert!(table.is_repeat_to_drop(&held(KeyCode::Char('3'))));
    assert!(!table.is_repeat_to_drop(&held(KeyCode::Backspace)));
}
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
use avandar_tui_widgets::layout::{SplitSettings, SplitSide, TabStripSettings};
```

with:

```rust
use avandar_tui_widgets::command::{KeyChord, ListSettings, Motion, MotionTable};
use avandar_tui_widgets::layout::{SplitSettings, SplitSide, TabStripSettings};
use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
    assert_eq!(settings.prefix.as_deref(), Some("view"));
}
```

with:

```rust
    assert_eq!(settings.prefix.as_deref(), Some("view"));
}

#[test]
fn list_settings() {
    let settings = ListSettings::new(MotionTable::typing());
    assert_eq!(settings.marker, "› ");
    assert_eq!(find_unmeasured_glyph(settings.marker), None);
    assert!(!settings.is_numbered && !settings.should_wrap);
    assert_eq!(settings.hint, None);

    let back = KeyChord::character('b');
    let settings = settings
        .with_keys(MotionTable::new([(back, Motion::Back)]))
        .with_marker("> ")
        .with_numbers(true)
        .with_wrapping(true)
        .with_hint("b goes back");
    let chords: Vec<KeyChord> = settings.keys.chords_for(&Motion::Back).collect();
    assert_eq!(chords, [back]);
    assert_eq!(settings.marker, "> ");
    assert!(settings.is_numbered && settings.should_wrap);
    assert_eq!(settings.hint.as_deref(), Some("b goes back"));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: FAIL with `error[E0583]: file not found for module` for `settings` and
`tables`.

- [ ] **Step 3: Write the table, the built-in ones and the settings**

In `crates/avandar-tui-widgets/src/command/motion.rs`, replace:

```rust
//! Keys with their modifiers.
```

with:

```rust
//! Movements, and the tables that turn keys into them.
```

In `crates/avandar-tui-widgets/src/command/motion.rs`, replace:

```rust
pub use chord::KeyChord;
pub use settings::ListSettings;
```

with:

```rust
use crossterm::event::{KeyEvent, KeyEventKind};

pub use chord::KeyChord;
pub use settings::ListSettings;

use super::keys::decode_alt_key;

/// A movement, or the two answers every list knows. The number is how many
/// times. 0 moves nothing.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Motion {
    /// By rows.
    Up(u16),
    /// By rows.
    Down(u16),
    /// By characters, or by columns.
    Left(u16),
    /// By characters, or by columns.
    Right(u16),
    /// To the start of a later word.
    WordForward(u16),
    /// To the last character of this word or a later one.
    WordEnd(u16),
    /// To the start of an earlier word.
    WordBack(u16),
    /// To the first cell of the row.
    RowStart,
    /// To the first character of the row that is not a space.
    RowTextStart,
    /// To the last character of the row.
    RowEnd,
    /// By half pages.
    HalfPageUp(u16),
    /// By half pages.
    HalfPageDown(u16),
    /// By pages.
    PageUp(u16),
    /// By pages.
    PageDown(u16),
    /// To the first row.
    Start,
    /// To the last row.
    End,
    /// To the row or line with this number, from 1.
    Numbered(u16),
    /// Take the highlighted row.
    Open,
    /// Leave the way one came.
    Back,
}

impl Motion {
    /// The same motion with its number multiplied. `Start` and `End` become
    /// `Numbered(count)`. A motion without a number is unchanged, and so is
    /// `Numbered`, whose number is a place and not how many times.
    #[must_use]
    pub const fn with_count(self, count: u16) -> Self {
        match self {
            Self::Up(times) => Self::Up(times.saturating_mul(count)),
            Self::Down(times) => Self::Down(times.saturating_mul(count)),
            Self::Left(times) => Self::Left(times.saturating_mul(count)),
            Self::Right(times) => Self::Right(times.saturating_mul(count)),
            Self::WordForward(times) => Self::WordForward(times.saturating_mul(count)),
            Self::WordEnd(times) => Self::WordEnd(times.saturating_mul(count)),
            Self::WordBack(times) => Self::WordBack(times.saturating_mul(count)),
            Self::HalfPageUp(times) => Self::HalfPageUp(times.saturating_mul(count)),
            Self::HalfPageDown(times) => Self::HalfPageDown(times.saturating_mul(count)),
            Self::PageUp(times) => Self::PageUp(times.saturating_mul(count)),
            Self::PageDown(times) => Self::PageDown(times.saturating_mul(count)),
            Self::Start | Self::End => Self::Numbered(count),
            Self::RowStart
            | Self::RowTextStart
            | Self::RowEnd
            | Self::Numbered(_)
            | Self::Open
            | Self::Back => self,
        }
    }
}

/// One row of a table.
#[derive(Debug, Clone)]
struct Binding<M> {
    chord: KeyChord,
    motion: M,
    is_press_only: bool,
}

/// Keys to the app's own motion type. An app may use the toolkit's `Motion`
/// or its own enum.
#[derive(Debug, Clone)]
pub struct MotionTable<M> {
    bindings: Vec<Binding<M>>,
    has_option_glyphs: bool,
}

impl<M: Clone> MotionTable<M> {
    /// A table with these bindings. Of two for one chord the later one counts.
    pub fn new(bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self {
        let empty = Self {
            bindings: Vec::new(),
            has_option_glyphs: false,
        };
        empty.with_bindings(bindings)
    }

    /// Adds bindings. One for a chord already in the table replaces it.
    #[must_use]
    pub fn with_bindings(mut self, bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self {
        for (chord, motion) in bindings {
            self.bindings.retain(|binding| binding.chord != chord);
            self.bindings.push(Binding {
                chord,
                motion,
                is_press_only: false,
            });
        }
        self
    }

    /// The table without these chords.
    #[must_use]
    pub fn without(mut self, chords: &[KeyChord]) -> Self {
        self.bindings
            .retain(|binding| !chords.contains(&binding.chord));
        self
    }

    /// Motions for which a held key counts once: `motion_for` answers `None`
    /// to a repeat of them. This looks at the bindings the table has now, so
    /// it comes after [`MotionTable::with_bindings`].
    #[must_use]
    pub fn with_press_only(mut self, is_press_only: impl Fn(&M) -> bool) -> Self {
        for binding in &mut self.bindings {
            binding.is_press_only = is_press_only(&binding.motion);
        }
        self
    }

    /// Lets every `Alt` binding also answer to the character macOS types for
    /// Option and that key. For tables used where no text is typed.
    #[must_use]
    pub const fn with_option_glyphs(mut self) -> Self {
        self.has_option_glyphs = true;
        self
    }

    /// `None` for a release and for a key that is not in the table.
    #[must_use]
    pub fn motion_for(&self, key: &KeyEvent) -> Option<&M> {
        let binding = self.find_binding(key)?;
        let is_dropped = binding.is_press_only && key.kind == KeyEventKind::Repeat;
        (!is_dropped).then_some(&binding.motion)
    }

    /// Whether `key` repeats a press-only motion. Such a key does nothing at
    /// all: it is neither the motion nor a key for something else.
    #[must_use]
    pub fn is_repeat_to_drop(&self, key: &KeyEvent) -> bool {
        key.kind == KeyEventKind::Repeat
            && self
                .find_binding(key)
                .is_some_and(|binding| binding.is_press_only)
    }

    /// The chords bound to `motion`, for help text.
    pub fn chords_for<'a>(&'a self, motion: &'a M) -> impl Iterator<Item = KeyChord> + 'a
    where
        M: PartialEq,
    {
        self.bindings
            .iter()
            .filter(move |binding| binding.motion == *motion)
            .map(|binding| binding.chord)
    }

    /// The row for `key`, unless it is a release.
    fn find_binding(&self, key: &KeyEvent) -> Option<&Binding<M>> {
        if key.kind == KeyEventKind::Release {
            return None;
        }
        self.find_chord(KeyChord::from_key(key)).or_else(|| {
            let alt_key = decode_alt_key(key).filter(|_| self.has_option_glyphs)?;
            self.find_chord(KeyChord::alt(alt_key.character))
        })
    }

    /// The row a pressed chord runs. A row made with Shift as well is the
    /// closer answer when both fit.
    fn find_chord(&self, pressed: KeyChord) -> Option<&Binding<M>> {
        self.bindings
            .iter()
            .filter(|binding| binding.chord.is_answered_by(pressed))
            .max_by_key(|binding| binding.chord == pressed)
    }
}

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-widgets/src/command/motion/settings.rs`:

```rust
//! How every list part looks and which keys move it.

use super::{Motion, MotionTable};

/// How a list looks and which keys move it. Each list part has its own
/// defaults.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct ListSettings {
    /// The keys. An app's own table, or one of the built-in ones.
    pub keys: MotionTable<Motion>,
    /// Drawn before the highlighted row. Other rows get spaces.
    pub marker: &'static str,
    /// Whether rows are numbered from one.
    pub is_numbered: bool,
    /// Whether moving past an end goes to the other end.
    pub should_wrap: bool,
    /// The last row, muted. `None` leaves the row to the list.
    pub hint: Option<String>,
}

impl ListSettings {
    /// Marker `› `, no numbers, no wrapping, no hint.
    #[must_use]
    pub const fn new(keys: MotionTable<Motion>) -> Self {
        Self {
            keys,
            marker: "› ",
            is_numbered: false,
            should_wrap: false,
            hint: None,
        }
    }

    /// Other keys.
    #[must_use]
    pub fn with_keys(mut self, keys: MotionTable<Motion>) -> Self {
        self.keys = keys;
        self
    }

    /// Another marker. An empty one leaves the highlight to the row's style.
    #[must_use]
    pub const fn with_marker(mut self, marker: &'static str) -> Self {
        self.marker = marker;
        self
    }

    /// With or without numbers.
    #[must_use]
    pub const fn with_numbers(mut self, is_numbered: bool) -> Self {
        self.is_numbered = is_numbered;
        self
    }

    /// With or without wrapping from one end to the other.
    #[must_use]
    pub const fn with_wrapping(mut self, should_wrap: bool) -> Self {
        self.should_wrap = should_wrap;
        self
    }

    /// A last row that says what the keys do.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}
```

Create `crates/avandar-tui-widgets/src/command/motion/tables.rs`:

```rust
//! The three tables the toolkit brings.

use crossterm::event::{KeyCode, KeyModifiers};

use super::{KeyChord, Motion, MotionTable};

impl MotionTable<Motion> {
    /// For a list below a field being typed into.
    #[must_use]
    pub fn typing() -> Self {
        let ctrl_home = KeyChord::new(KeyCode::Home, KeyModifiers::CONTROL);
        let ctrl_end = KeyChord::new(KeyCode::End, KeyModifiers::CONTROL);
        with_answers_once(Self::new([
            (KeyChord::plain(KeyCode::Up), Motion::Up(1)),
            (KeyChord::ctrl('p'), Motion::Up(1)),
            (KeyChord::ctrl('k'), Motion::Up(1)),
            (KeyChord::plain(KeyCode::Down), Motion::Down(1)),
            (KeyChord::ctrl('n'), Motion::Down(1)),
            (KeyChord::ctrl('j'), Motion::Down(1)),
            (KeyChord::plain(KeyCode::PageUp), Motion::PageUp(1)),
            (KeyChord::plain(KeyCode::PageDown), Motion::PageDown(1)),
            (ctrl_home, Motion::Start),
            (ctrl_end, Motion::End),
            (KeyChord::plain(KeyCode::Enter), Motion::Open),
        ]))
    }

    /// For a list where letters are free, reachable with either hand.
    #[must_use]
    pub fn one_handed() -> Self {
        let keys = [
            (KeyCode::Up, Motion::Up(1)),
            (KeyCode::Down, Motion::Down(1)),
            (KeyCode::PageUp, Motion::PageUp(1)),
            (KeyCode::PageDown, Motion::PageDown(1)),
            (KeyCode::Home, Motion::Start),
            (KeyCode::Char('g'), Motion::Start),
            (KeyCode::End, Motion::End),
            (KeyCode::Char('G'), Motion::End),
            (KeyCode::Enter, Motion::Open),
            (KeyCode::Char(' '), Motion::Open),
            (KeyCode::Right, Motion::Open),
            (KeyCode::Left, Motion::Back),
            (KeyCode::Backspace, Motion::Back),
        ];
        let letters = [
            ('k', Motion::Up(1)),
            ('w', Motion::Up(1)),
            ('j', Motion::Down(1)),
            ('s', Motion::Down(1)),
            ('l', Motion::Open),
            ('d', Motion::Open),
            ('h', Motion::Back),
            ('a', Motion::Back),
        ];
        let digits = ('1'..='9')
            .zip(1..)
            .map(|(digit, number)| (KeyChord::character(digit), Motion::Numbered(number)));
        with_answers_once(
            Self::new(keys.map(|(code, motion)| (KeyChord::plain(code), motion)))
                .with_bindings(letters.into_iter().flat_map(in_both_cases))
                .with_bindings([
                    (KeyChord::ctrl('p'), Motion::Up(1)),
                    (KeyChord::ctrl('n'), Motion::Down(1)),
                ])
                .with_bindings(digits),
        )
    }

    /// For text, as in vim, without operators.
    #[must_use]
    pub fn vim() -> Self {
        with_answers_once(Self::new([
            (KeyChord::plain(KeyCode::Up), Motion::Up(1)),
            (KeyChord::character('k'), Motion::Up(1)),
            (KeyChord::plain(KeyCode::Down), Motion::Down(1)),
            (KeyChord::character('j'), Motion::Down(1)),
            (KeyChord::plain(KeyCode::Left), Motion::Left(1)),
            (KeyChord::character('h'), Motion::Left(1)),
            (KeyChord::plain(KeyCode::Right), Motion::Right(1)),
            (KeyChord::character('l'), Motion::Right(1)),
            (KeyChord::character('w'), Motion::WordForward(1)),
            (KeyChord::character('e'), Motion::WordEnd(1)),
            (KeyChord::character('b'), Motion::WordBack(1)),
            (KeyChord::character('0'), Motion::RowStart),
            (KeyChord::plain(KeyCode::Home), Motion::RowStart),
            (KeyChord::character('^'), Motion::RowTextStart),
            (KeyChord::character('$'), Motion::RowEnd),
            (KeyChord::plain(KeyCode::End), Motion::RowEnd),
            (KeyChord::ctrl('u'), Motion::HalfPageUp(1)),
            (KeyChord::ctrl('d'), Motion::HalfPageDown(1)),
            (KeyChord::plain(KeyCode::PageUp), Motion::PageUp(1)),
            (KeyChord::plain(KeyCode::PageDown), Motion::PageDown(1)),
            (KeyChord::character('G'), Motion::End),
        ]))
    }
}

/// A held key moves again and again, and chooses once.
fn with_answers_once(table: MotionTable<Motion>) -> MotionTable<Motion> {
    table.with_press_only(|motion| matches!(motion, Motion::Open | Motion::Numbered(_)))
}

/// A letter's bindings with and without Caps Lock.
const fn in_both_cases((letter, motion): (char, Motion)) -> [(KeyChord, Motion); 2] {
    [
        (KeyChord::character(letter), motion),
        (KeyChord::character(letter.to_ascii_uppercase()), motion),
    ]
}

#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: PASS, 24 tests.

Run: `cargo test -p avandar-tui-widgets --test settings`

Expected: PASS, 3 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add motions and three key tables"
```

### Task 4: Vim's counts and `gg`

**Files:**

- Create: `src/command/vim.rs`, `src/command/vim/tests.rs` in
  `crates/avandar-tui-widgets/`
- Modify: `src/command/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
pub mod motion;
```

with:

```rust
pub mod motion;
pub mod vim;
```

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
```

with:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
pub use vim::{VimGrammar, VimOutcome};
```

Create `crates/avandar-tui-widgets/src/command/vim/tests.rs`:

```rust
//! Counts, `gg`, and what a caller builds on top.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::{VimGrammar, VimOutcome};
use crate::command::motion::{KeyChord, Motion, MotionTable};

fn press(typed: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(typed), KeyModifiers::NONE)
}

/// The outcome of the last of `keys`, all typed into a new grammar.
fn read(keys: &str) -> VimOutcome {
    let mut grammar = VimGrammar::new();
    keys.chars()
        .map(|typed| grammar.handle_key(&press(typed)))
        .last()
        .unwrap_or(VimOutcome::Ignored)
}

#[test]
fn a_count_applies_to_the_motion_after_it() {
    assert_eq!(read("j"), VimOutcome::Moved(Motion::Down(1)));
    assert_eq!(read("5j"), VimOutcome::Moved(Motion::Down(5)));
    assert_eq!(read("12w"), VimOutcome::Moved(Motion::WordForward(12)));
    assert_eq!(read("10j"), VimOutcome::Moved(Motion::Down(10)));
    assert_eq!(read("9999j"), VimOutcome::Moved(Motion::Down(9999)));
    assert_eq!(read("99999j"), VimOutcome::Moved(Motion::Down(9999)));
}

#[test]
fn a_first_zero_is_the_start_of_the_row() {
    assert_eq!(read("0"), VimOutcome::Moved(Motion::RowStart));
    assert_eq!(read("5"), VimOutcome::Pending);
    assert_eq!(read("50"), VimOutcome::Pending);
}

#[test]
fn two_gs_go_to_the_start_and_a_count_names_a_row() {
    assert_eq!(read("g"), VimOutcome::Pending);
    assert_eq!(read("gg"), VimOutcome::Moved(Motion::Start));
    assert_eq!(read("5gg"), VimOutcome::Moved(Motion::Numbered(5)));
    assert_eq!(read("G"), VimOutcome::Moved(Motion::End));
    assert_eq!(read("5G"), VimOutcome::Moved(Motion::Numbered(5)));
}

#[test]
fn anything_else_drops_what_was_pending() {
    for keys in ["gj", "5x", "g5", "5gx"] {
        assert_eq!(read(keys), VimOutcome::Ignored, "{keys}");
    }
    let mut grammar = VimGrammar::new();
    for typed in "5g".chars() {
        assert_eq!(grammar.handle_key(&press(typed)), VimOutcome::Pending);
    }
    assert_eq!(grammar.pending_count(), Some(5));
    assert!(grammar.is_start_pending());
    assert_eq!(grammar.handle_key(&press('x')), VimOutcome::Ignored);
    assert_eq!(grammar.pending_count(), None);
    assert!(!grammar.is_start_pending());
    assert_eq!(
        grammar.handle_key(&press('j')),
        VimOutcome::Moved(Motion::Down(1))
    );
}

#[test]
fn a_release_drops_nothing() {
    let mut grammar = VimGrammar::new();
    assert_eq!(grammar.handle_key(&press('5')), VimOutcome::Pending);
    let released = KeyEvent {
        kind: KeyEventKind::Release,
        ..press('5')
    };
    assert_eq!(grammar.handle_key(&released), VimOutcome::Ignored);
    assert_eq!(grammar.pending_count(), Some(5));
}

#[test]
fn a_held_answer_is_dropped_and_drops_nothing() {
    let table = MotionTable::vim()
        .with_bindings([(KeyChord::plain(KeyCode::Enter), Motion::Open)])
        .with_press_only(|motion| *motion == Motion::Open);
    let mut grammar = VimGrammar::with_table(table);
    assert_eq!(grammar.handle_key(&press('3')), VimOutcome::Pending);
    let held = KeyEvent {
        kind: KeyEventKind::Repeat,
        ..KeyEvent::from(KeyCode::Enter)
    };
    assert_eq!(grammar.handle_key(&held), VimOutcome::Pending);
    assert_eq!(grammar.pending_count(), Some(3));
}

#[test]
fn a_caller_takes_the_count_for_its_own_operator() {
    // `3d2w`: the caller owns `d`, the grammar reads the rest.
    let mut grammar = VimGrammar::new();
    assert_eq!(grammar.handle_key(&press('3')), VimOutcome::Pending);
    assert_eq!(grammar.take_count(), Some(3));
    assert_eq!(grammar.take_count(), None);
    assert_eq!(grammar.handle_key(&press('2')), VimOutcome::Pending);
    let moved = grammar.handle_key(&press('w'));
    assert_eq!(moved, VimOutcome::Moved(Motion::WordForward(2)));
}

#[test]
fn a_pager_adds_its_own_half_pages() {
    let table = MotionTable::vim().with_bindings([
        (KeyChord::character('d'), Motion::HalfPageDown(1)),
        (KeyChord::character('u'), Motion::HalfPageUp(1)),
    ]);
    let mut grammar = VimGrammar::with_table(table);
    let moved = grammar.handle_key(&press('d'));
    assert_eq!(moved, VimOutcome::Moved(Motion::HalfPageDown(1)));
}

#[test]
fn clear_forgets_a_count_and_a_first_g() {
    let mut grammar = VimGrammar::default();
    for typed in "7g".chars() {
        assert_eq!(grammar.handle_key(&press(typed)), VimOutcome::Pending);
    }
    grammar.clear();
    assert_eq!(grammar.handle_key(&press('g')), VimOutcome::Pending);
    assert_eq!(grammar.pending_count(), None);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: FAIL with ``error[E0583]: file not found for module `vim` ``.

- [ ] **Step 3: Write the grammar**

Create `crates/avandar-tui-widgets/src/command/vim.rs`:

```rust
//! Vim's counts and `gg`, in front of a motion table.

use crossterm::event::{KeyEvent, KeyEventKind};

use super::motion::{KeyChord, Motion, MotionTable};

/// More digits leave the count here.
const MAX_COUNT: u16 = 9999;

/// Reads vim's counts and `gg` in front of a motion table.
#[derive(Debug, Clone)]
pub struct VimGrammar {
    table: MotionTable<Motion>,
    count: Option<u16>,
    is_start_pending: bool,
}

/// What a key was to the grammar.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VimOutcome {
    /// Not a motion. Anything pending is dropped.
    Ignored,
    /// Part of a motion: a digit, or the first `g`.
    Pending,
    /// A whole motion, its count applied.
    Moved(Motion),
}

impl Default for VimGrammar {
    fn default() -> Self {
        Self::new()
    }
}

impl VimGrammar {
    /// `MotionTable::vim()`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_table(MotionTable::vim())
    }

    /// Another table. Digits and `g` stay the grammar's, whatever it binds.
    #[must_use]
    pub const fn with_table(table: MotionTable<Motion>) -> Self {
        Self {
            table,
            count: None,
            is_start_pending: false,
        }
    }

    /// Reads one key.
    ///
    /// A release is `Ignored` and, unlike any other key, drops nothing. A
    /// caller that drops an operator of its own on `Ignored` therefore looks
    /// at presses and repeats only. A repeat that the table drops is `Pending`:
    /// nothing moves and nothing is lost.
    pub fn handle_key(&mut self, key: &KeyEvent) -> VimOutcome {
        if key.kind == KeyEventKind::Release {
            return VimOutcome::Ignored;
        }
        if self.table.is_repeat_to_drop(key) {
            return VimOutcome::Pending;
        }
        if self.is_start_pending {
            return self.finish_start(key);
        }
        if let Some(digit) = self.digit_of_count(key) {
            let count = self.count.unwrap_or(0).saturating_mul(10);
            self.count = Some(count.saturating_add(digit).min(MAX_COUNT));
            return VimOutcome::Pending;
        }
        if is_character(key, 'g') {
            self.is_start_pending = true;
            return VimOutcome::Pending;
        }
        self.finish_with_table(key)
    }

    /// The count typed so far, for a status line.
    #[must_use]
    pub const fn pending_count(&self) -> Option<u16> {
        self.count
    }

    /// Whether one `g` was typed.
    #[must_use]
    pub const fn is_start_pending(&self) -> bool {
        self.is_start_pending
    }

    /// Takes the count, for an operator the caller handles itself: `3x`, or
    /// the 3 of `3dd`.
    pub const fn take_count(&mut self) -> Option<u16> {
        self.count.take()
    }

    /// Drops everything pending.
    pub const fn clear(&mut self) {
        self.count = None;
        self.is_start_pending = false;
    }

    /// The key after a first `g`.
    fn finish_start(&mut self, key: &KeyEvent) -> VimOutcome {
        if is_character(key, 'g') {
            return self.moved(Motion::Start);
        }
        self.clear();
        VimOutcome::Ignored
    }

    fn finish_with_table(&mut self, key: &KeyEvent) -> VimOutcome {
        let motion = self.table.motion_for(key).copied();
        if let Some(motion) = motion {
            return self.moved(motion);
        }
        self.clear();
        VimOutcome::Ignored
    }

    /// `motion` with the pending count, and nothing pending after it.
    const fn moved(&mut self, motion: Motion) -> VimOutcome {
        let counted = match self.count {
            Some(count) => motion.with_count(count),
            None => motion,
        };
        self.clear();
        VimOutcome::Moved(counted)
    }

    /// The digit `key` adds to a count. A first `0` is not one, because it is
    /// a motion.
    fn digit_of_count(&self, key: &KeyEvent) -> Option<u16> {
        let first_digit = if self.count.is_some() { '0' } else { '1' };
        (first_digit..='9')
            .find(|digit| is_character(key, *digit))
            .and_then(|digit| digit.to_digit(10))
            .and_then(|digit| u16::try_from(digit).ok())
    }
}

/// Whether `key` types `character` and nothing else.
fn is_character(key: &KeyEvent, character: char) -> bool {
    KeyChord::character(character).matches(key)
}

#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: PASS, 33 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): read vim's counts in front of a key table"
```

### Task 5: The line editor

**Files:**

- Create: `src/input/mod.rs`, `src/input/line.rs`, `src/input/line/keys.rs`,
  `src/input/line/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `src/lib.rs`, `tests/settings.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-widgets/src/input/line/tests.rs`:

```rust
//! Every key of the line editor, over wide, joined and combining text.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use unicode_segmentation::UnicodeSegmentation;

use super::{LineEditor, LineOutcome, LineSettings};

const NONE: KeyModifiers = KeyModifiers::NONE;
const CTRL: KeyModifiers = KeyModifiers::CONTROL;
const ALT: KeyModifiers = KeyModifiers::ALT;

/// A family of three, joined into one cluster.
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
/// `e` and a combining accent, one cluster of two characters.
const ACCENTED: &str = "e\u{0301}";

fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, modifiers)
}

fn typed(character: char, modifiers: KeyModifiers) -> KeyEvent {
    key(KeyCode::Char(character), modifiers)
}

/// `text` with a `|` where the cursor is.
fn editor_at(marked: &str) -> LineEditor {
    let (before, after) = marked.split_once('|').unwrap_or((marked, ""));
    let mut editor = LineEditor::from_text([before, after].concat());
    while editor.cursor() > before.len() {
        assert_eq!(
            editor.handle_key(&key(KeyCode::Left, NONE)),
            LineOutcome::Consumed
        );
    }
    editor
}

fn marked(editor: &LineEditor) -> String {
    let (before, after) = editor.text().split_at(editor.cursor());
    format!("{before}|{after}")
}

/// Presses `event` on `start` and compares the text and the cursor.
fn assert_key(event: KeyEvent, start: &str, outcome: LineOutcome, end: &str) {
    let mut editor = editor_at(start);
    assert_eq!(editor.handle_key(&event), outcome, "{event:?} on {start}");
    assert_eq!(marked(&editor), end, "{event:?} on {start}");
}

#[test]
fn a_character_is_inserted_at_the_cursor() {
    assert_key(typed('x', NONE), "a|b", LineOutcome::Edited, "ax|b");
    let shifted = typed('X', KeyModifiers::SHIFT);
    assert_key(shifted, "|", LineOutcome::Edited, "X|");
    assert_key(typed(' ', NONE), "a|", LineOutcome::Edited, "a |");
    assert_key(
        typed('\u{4F60}', NONE),
        "a|b",
        LineOutcome::Edited,
        "a\u{4F60}|b",
    );
}

#[test]
fn alt_gr_types_and_ctrl_alt_letters_do_not() {
    for character in ['@', '\u{20AC}', '{'] {
        let expected = format!("{character}|");
        assert_key(
            typed(character, CTRL | ALT),
            "|",
            LineOutcome::Edited,
            &expected,
        );
    }
    for character in ['h', 'Q', '7'] {
        assert_key(
            typed(character, CTRL | ALT),
            "a|",
            LineOutcome::Ignored,
            "a|",
        );
    }
}

#[test]
fn deleting_takes_one_whole_cluster() {
    let backspace = key(KeyCode::Backspace, NONE);
    let delete = key(KeyCode::Delete, NONE);
    for cluster in ["x", "\u{4F60}", FAMILY, ACCENTED] {
        let before = format!("a{cluster}|b");
        assert_key(backspace, &before, LineOutcome::Edited, "a|b");
        let after = format!("a|{cluster}b");
        assert_key(delete, &after, LineOutcome::Edited, "a|b");
    }
    assert_key(backspace, "|ab", LineOutcome::Consumed, "|ab");
    assert_key(delete, "ab|", LineOutcome::Consumed, "ab|");
}

#[test]
fn deleting_in_an_empty_line_is_not_the_editors_key() {
    for event in [
        key(KeyCode::Backspace, NONE),
        key(KeyCode::Backspace, CTRL),
        key(KeyCode::Delete, NONE),
        typed('w', CTRL),
        typed('u', CTRL),
        typed('k', CTRL),
    ] {
        assert_key(event, "|", LineOutcome::Ignored, "|");
    }
}

#[test]
fn a_word_is_deleted_with_the_spaces_after_it() {
    for event in [
        typed('w', CTRL),
        key(KeyCode::Backspace, ALT),
        key(KeyCode::Backspace, CTRL),
    ] {
        assert_key(event, "one two|", LineOutcome::Edited, "one |");
        assert_key(event, "one two  |x", LineOutcome::Edited, "one |x");
        assert_key(event, "one|", LineOutcome::Edited, "|");
        assert_key(event, "|one", LineOutcome::Consumed, "|one");
    }
}

#[test]
fn ctrl_u_and_ctrl_k_delete_to_the_ends() {
    assert_key(typed('u', CTRL), "one t|wo", LineOutcome::Edited, "|wo");
    assert_key(typed('k', CTRL), "one t|wo", LineOutcome::Edited, "one t|");
}

#[test]
fn the_cursor_moves_by_cluster() {
    let start = format!("a{FAMILY}|b");
    let left = format!("a|{FAMILY}b");
    let right = format!("a{FAMILY}b|");
    for event in [key(KeyCode::Left, NONE), typed('b', CTRL)] {
        assert_key(event, &start, LineOutcome::Consumed, &left);
        assert_key(event, "|a", LineOutcome::Consumed, "|a");
    }
    for event in [key(KeyCode::Right, NONE), typed('f', CTRL)] {
        assert_key(event, &start, LineOutcome::Consumed, &right);
        assert_key(event, "a|", LineOutcome::Consumed, "a|");
    }
}

#[test]
fn the_cursor_moves_by_word() {
    for event in [
        key(KeyCode::Left, CTRL),
        key(KeyCode::Left, ALT),
        typed('b', ALT),
    ] {
        assert_key(event, "one  two|", LineOutcome::Consumed, "one  |two");
        assert_key(event, "one  |two", LineOutcome::Consumed, "|one  two");
    }
    for event in [
        key(KeyCode::Right, CTRL),
        key(KeyCode::Right, ALT),
        typed('f', ALT),
    ] {
        assert_key(event, "o|ne  two", LineOutcome::Consumed, "one  |two");
        assert_key(event, "one  |two", LineOutcome::Consumed, "one  two|");
    }
}

#[test]
fn the_cursor_goes_to_the_ends() {
    for event in [key(KeyCode::Home, NONE), typed('a', CTRL)] {
        assert_key(event, "ab|c", LineOutcome::Consumed, "|abc");
    }
    for event in [key(KeyCode::End, NONE), typed('e', CTRL)] {
        assert_key(event, "a|bc", LineOutcome::Consumed, "abc|");
    }
}

#[test]
fn other_keys_and_releases_are_ignored() {
    for event in [
        key(KeyCode::Enter, NONE),
        key(KeyCode::Tab, NONE),
        key(KeyCode::Esc, NONE),
        key(KeyCode::Up, NONE),
        key(KeyCode::Home, CTRL),
        typed('h', CTRL),
        typed('x', ALT),
        typed('x', KeyModifiers::SUPER),
        KeyEvent {
            kind: KeyEventKind::Release,
            ..typed('x', NONE)
        },
    ] {
        assert_key(event, "a|b", LineOutcome::Ignored, "a|b");
    }
}

#[test]
fn a_fixed_cursor_leaves_the_moving_keys_to_the_app() {
    let settings = LineSettings::default().with_cursor_movable(false);
    let mut editor = editor_at("a|b").with_settings(settings);
    assert_eq!(marked(&editor), "ab|");
    for event in [
        key(KeyCode::Left, NONE),
        key(KeyCode::Right, NONE),
        key(KeyCode::Home, NONE),
        key(KeyCode::End, NONE),
        key(KeyCode::Left, CTRL),
        typed('a', CTRL),
        typed('b', ALT),
    ] {
        assert_eq!(editor.handle_key(&event), LineOutcome::Ignored);
    }
    let backspace = key(KeyCode::Backspace, NONE);
    assert_eq!(editor.handle_key(&backspace), LineOutcome::Edited);
    assert_eq!(marked(&editor), "a|");
}

#[test]
fn a_paste_becomes_one_line() {
    for (pasted, expected) in [
        ("one\ntwo", "one two|"),
        ("one\r\ntwo\rthree", "one two three|"),
        ("a\tb\u{1b}[0mc\u{7f}", "ab[0mc|"),
        ("\n", " |"),
    ] {
        let mut editor = LineEditor::new();
        assert_eq!(editor.handle_paste(pasted), LineOutcome::Edited);
        assert_eq!(marked(&editor), expected);
        assert_eq!(marked(&LineEditor::from_text(pasted)), expected);
    }
    let mut editor = editor_at("a|b");
    assert_eq!(editor.handle_paste("\u{1b}\t"), LineOutcome::Consumed);
    assert_eq!(editor.handle_paste(""), LineOutcome::Consumed);
    assert_eq!(editor.handle_paste("--"), LineOutcome::Edited);
    assert_eq!(marked(&editor), "a--|b");
}

#[test]
fn a_limit_stops_typing_and_pasting() {
    let limited = |text: &str| {
        let settings = LineSettings::default().with_max_clusters(3);
        LineEditor::from_text(text).with_settings(settings)
    };
    let mut editor = limited("ab");
    let pasted = [FAMILY, FAMILY].concat();
    assert_eq!(editor.handle_paste(&pasted), LineOutcome::Edited);
    assert_eq!(editor.text(), ["ab", FAMILY].concat());
    let full = editor.handle_key(&typed('x', NONE));
    assert_eq!(full, LineOutcome::Consumed);

    // A mark joins the last cluster, so it still fits.
    let mut editor = limited("abe");
    let accent = editor.handle_key(&typed('\u{0301}', NONE));
    assert_eq!(accent, LineOutcome::Edited);
    assert_eq!(editor.text(), ["ab", ACCENTED].concat());

    // What the app set stays whole, and can only become shorter.
    let mut editor = limited("abcde");
    assert_eq!(editor.text(), "abcde");
    assert_eq!(editor.handle_key(&typed('x', NONE)), LineOutcome::Consumed);
    let backspace = key(KeyCode::Backspace, NONE);
    assert_eq!(editor.handle_key(&backspace), LineOutcome::Edited);
    assert_eq!(editor.text(), "abcd");
}

#[test]
fn text_joined_by_an_edit_never_holds_the_cursor() {
    // Without the `x`, the accent belongs to the `e` before the cursor.
    let mut editor = LineEditor::from_text("ex\u{0301}");
    let _ = editor.handle_key(&key(KeyCode::Home, NONE));
    let _ = editor.handle_key(&key(KeyCode::Right, NONE));
    let delete = editor.handle_key(&key(KeyCode::Delete, NONE));
    assert_eq!(delete, LineOutcome::Edited);
    assert_eq!(marked(&editor), "e|");
}

/// Numbers that look random and are the same in every run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap_or(0) % limit
    }
}

#[test]
fn the_cursor_is_on_a_boundary_after_any_edit() {
    let pastes = [
        "ab ",
        "\u{4F60}\u{597D}",
        FAMILY,
        "\u{200D}",
        "\u{0301}",
        "\u{1F1FA}",
        "\u{1F3FD}",
    ];
    let keys = [
        key(KeyCode::Backspace, NONE),
        key(KeyCode::Delete, NONE),
        key(KeyCode::Left, NONE),
        key(KeyCode::Right, NONE),
        key(KeyCode::Left, CTRL),
        key(KeyCode::Home, NONE),
        typed('w', CTRL),
    ];
    let mut numbers = Numbers(7);
    let mut editor = LineEditor::new();
    for _ in 0..5_000 {
        let _ = if numbers.below(2) == 0 {
            editor.handle_paste(pastes[numbers.below(pastes.len())])
        } else {
            editor.handle_key(&keys[numbers.below(keys.len())])
        };
        let is_boundary = editor.cursor() == editor.text().len()
            || editor
                .text()
                .grapheme_indices(true)
                .any(|(offset, _)| offset == editor.cursor());
        assert!(is_boundary, "cursor {}", editor.cursor());
        if editor.text().len() > 200 {
            editor.clear();
        }
    }
}
```

Create `crates/avandar-tui-widgets/src/input/mod.rs`:

```rust
//! Parts that take what a person types.

pub mod line;

pub use line::{LineEditor, LineOutcome, LineSettings};
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
mod error;
```

with:

```rust
mod error;
pub mod input;
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
use avandar_tui_widgets::layout::{SplitSettings, SplitSide, TabStripSettings};
use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;
```

with:

```rust
use avandar_tui_widgets::input::{LineEditor, LineOutcome, LineSettings};
use avandar_tui_widgets::layout::{SplitSettings, SplitSide, TabStripSettings};
use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;
use crossterm::event::{KeyCode, KeyEvent};
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
    assert_eq!(settings.hint.as_deref(), Some("b goes back"));
}
```

with:

```rust
    assert_eq!(settings.hint.as_deref(), Some("b goes back"));
}

#[test]
fn line_settings() {
    let defaults = LineSettings::default();
    assert!(defaults.is_cursor_movable);
    assert_eq!(defaults.max_clusters, None);

    let settings = defaults.with_cursor_movable(false).with_max_clusters(3);
    let mut editor = LineEditor::from_text("ab").with_settings(settings);
    let left = KeyEvent::from(KeyCode::Left);
    assert_eq!(editor.handle_key(&left), LineOutcome::Ignored);
    assert_eq!(editor.handle_paste("cd"), LineOutcome::Edited);
    assert_eq!(editor.text(), "abc");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib input`

Expected: FAIL with ``error[E0583]: file not found for module `line` ``.

- [ ] **Step 3: Write the editor**

`line/keys.rs` says what a key asks for, and `line.rs` does it. An edit can join
the text on its two sides into one cluster, so the cursor is put on a boundary
after every edit.

Create `crates/avandar-tui-widgets/src/input/line.rs`:

```rust
//! One line of text being typed, shared by every field of the crate.

mod keys;

use crossterm::event::KeyEvent;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use keys::{LineCommand, Step};

/// One line of text and a cursor.
#[derive(Clone, Default)]
pub struct LineEditor {
    text: String,
    /// A byte offset on a grapheme boundary of `text`.
    cursor: usize,
    settings: LineSettings,
}

/// What a key or a paste did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineOutcome {
    /// Not an editing key, or nothing for it to act on.
    Ignored,
    /// The cursor moved, or could not move further. The text is the same.
    Consumed,
    /// The text changed.
    Edited,
}

/// How a line editor behaves.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineSettings {
    /// Whether keys move the cursor. Without it the cursor stays at the end
    /// and Left, Right, Home, End and their chords are `Ignored`, so an app
    /// can use Left to go back. Default: yes.
    pub is_cursor_movable: bool,
    /// The most grapheme clusters the line holds. Typing and pasting stop
    /// there. Text the app sets is kept whole. Default: no limit.
    pub max_clusters: Option<usize>,
}

impl Default for LineSettings {
    fn default() -> Self {
        Self {
            is_cursor_movable: true,
            max_clusters: None,
        }
    }
}

impl LineSettings {
    /// Whether keys move the cursor.
    #[must_use]
    pub const fn with_cursor_movable(mut self, is_cursor_movable: bool) -> Self {
        self.is_cursor_movable = is_cursor_movable;
        self
    }

    /// The most grapheme clusters the line holds.
    #[must_use]
    pub const fn with_max_clusters(mut self, max_clusters: usize) -> Self {
        self.max_clusters = Some(max_clusters);
        self
    }
}

impl LineEditor {
    /// An empty line.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The cursor starts at the end. Line breaks and control characters are
    /// treated as in a paste.
    pub fn from_text(text: impl Into<String>) -> Self {
        let mut editor = Self::new();
        editor.set_text(text);
        editor
    }

    /// The same line with other settings. A cursor that keys cannot move goes
    /// to the end.
    #[must_use]
    pub const fn with_settings(mut self, settings: LineSettings) -> Self {
        if !settings.is_cursor_movable {
            self.cursor = self.text.len();
        }
        self.settings = settings;
        self
    }

    /// What was typed.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The cursor as a byte offset on a grapheme boundary.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> LineOutcome {
        match keys::command_for_key(key) {
            Some(LineCommand::Insert(character)) => self.insert(character.encode_utf8(&mut [0; 4])),
            Some(LineCommand::Delete(step)) if !self.text.is_empty() => self.delete(step),
            Some(LineCommand::Move(step)) if self.settings.is_cursor_movable => {
                self.cursor = self.offset_after(step);
                LineOutcome::Consumed
            }
            Some(LineCommand::Delete(_) | LineCommand::Move(_)) | None => LineOutcome::Ignored,
        }
    }

    /// Inserts pasted text. Each line break becomes a space, and other control
    /// characters are left out.
    pub fn handle_paste(&mut self, text: &str) -> LineOutcome {
        self.insert(&text_to_one_line(text))
    }

    /// Replace the text and put the cursor at its end.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text_to_one_line(&text.into());
        self.cursor = self.text.len();
    }

    /// Empty the line.
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }

    /// Inserts as much of `addition` as the limit leaves room for.
    fn insert(&mut self, addition: &str) -> LineOutcome {
        let num_free = self.settings.max_clusters.map_or(usize::MAX, |max| {
            max.saturating_sub(count_clusters(&self.text))
        });
        // One cluster more than there is room for: a combining mark joins the
        // cluster before it and adds none.
        let mut end = addition
            .grapheme_indices(true)
            .nth(num_free.saturating_add(1))
            .map_or(addition.len(), |(offset, _)| offset);
        while end > 0 {
            let joined = [
                &self.text[..self.cursor],
                &addition[..end],
                &self.text[self.cursor..],
            ]
            .concat();
            if self.is_within_limit(&joined) {
                self.cursor = boundary_at_or_after(&joined, self.cursor + end);
                self.text = joined;
                return LineOutcome::Edited;
            }
            end = boundary_before(addition, end);
        }
        LineOutcome::Consumed
    }

    fn is_within_limit(&self, text: &str) -> bool {
        self.settings
            .max_clusters
            .is_none_or(|max| count_clusters(text) <= max.max(count_clusters(&self.text)))
    }

    /// Deletes from the cursor to where `step` leads.
    fn delete(&mut self, step: Step) -> LineOutcome {
        let target = self.offset_after(step);
        if target == self.cursor {
            return LineOutcome::Consumed;
        }
        let start = target.min(self.cursor);
        let end = target.max(self.cursor);
        self.text.replace_range(start..end, "");
        // What was on both sides may now be one cluster.
        self.cursor = boundary_at_or_after(&self.text, start);
        LineOutcome::Edited
    }

    fn offset_after(&self, step: Step) -> usize {
        match step {
            Step::ClusterBack => boundary_before(&self.text, self.cursor),
            Step::ClusterForward => boundary_after(&self.text, self.cursor),
            Step::WordBack => word_start_before(&self.text, self.cursor),
            Step::WordForward => word_start_after(&self.text, self.cursor),
            Step::Start => 0,
            Step::End => self.text.len(),
        }
    }
}

/// `text` as one line: each line break is a space, other control characters
/// are gone.
fn text_to_one_line(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .map(|character| match character {
            '\n' | '\r' => ' ',
            other => other,
        })
        .filter(|character| !character.is_control())
        .collect()
}

fn count_clusters(text: &str) -> usize {
    text.graphemes(true).count()
}

fn boundary_before(text: &str, offset: usize) -> usize {
    GraphemeCursor::new(offset, text.len(), true)
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(0)
}

fn boundary_after(text: &str, offset: usize) -> usize {
    GraphemeCursor::new(offset, text.len(), true)
        .next_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(text.len())
}

fn boundary_at_or_after(text: &str, offset: usize) -> usize {
    match GraphemeCursor::new(offset, text.len(), true).is_boundary(text, 0) {
        Ok(true) => offset,
        _ => boundary_after(text, offset),
    }
}

/// The start of the word before `offset`: whitespace is passed over first.
fn word_start_before(text: &str, offset: usize) -> usize {
    text[..offset]
        .grapheme_indices(true)
        .rev()
        .skip_while(|(_, cluster)| is_blank(cluster))
        .take_while(|(_, cluster)| !is_blank(cluster))
        .last()
        .map_or(0, |(start, _)| start)
}

/// The start of the next word after `offset`, or the end of the line.
fn word_start_after(text: &str, offset: usize) -> usize {
    text[offset..]
        .grapheme_indices(true)
        .skip_while(|(_, cluster)| !is_blank(cluster))
        .find(|(_, cluster)| !is_blank(cluster))
        .map_or(text.len(), |(start, _)| offset + start)
}

/// A space with a mark on it is not blank.
fn is_blank(cluster: &str) -> bool {
    cluster.chars().all(char::is_whitespace)
}

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-widgets/src/input/line/keys.rs`:

```rust
//! What each key asks of a line editor.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// Where a movement or a deletion leads from the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    ClusterBack,
    ClusterForward,
    WordBack,
    WordForward,
    Start,
    End,
}

/// One thing a key can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LineCommand {
    Insert(char),
    Delete(Step),
    Move(Step),
}

/// What `key` asks for. `None` for a release and for any other key.
pub(super) fn command_for_key(key: &KeyEvent) -> Option<LineCommand> {
    if key.kind == KeyEventKind::Release {
        return None;
    }
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let has_alt = key
        .modifiers
        .intersects(KeyModifiers::ALT.union(KeyModifiers::META));
    let has_other = key
        .modifiers
        .intersects(KeyModifiers::SUPER.union(KeyModifiers::HYPER));
    if has_other {
        return None;
    }
    if let KeyCode::Char(character) = key.code {
        return match (has_ctrl, has_alt) {
            (false, false) => insert(character),
            (true, false) => command_for_ctrl(character),
            (false, true) => command_for_alt(character),
            // Windows reports AltGr as Ctrl and Alt.
            (true, true) if !character.is_ascii_alphanumeric() => insert(character),
            (true, true) => None,
        };
    }
    command_for_named_key(key.code, has_ctrl || has_alt)
}

fn insert(character: char) -> Option<LineCommand> {
    (!character.is_control()).then_some(LineCommand::Insert(character))
}

const fn command_for_ctrl(character: char) -> Option<LineCommand> {
    match character.to_ascii_lowercase() {
        'w' => Some(LineCommand::Delete(Step::WordBack)),
        'u' => Some(LineCommand::Delete(Step::Start)),
        'k' => Some(LineCommand::Delete(Step::End)),
        'b' => Some(LineCommand::Move(Step::ClusterBack)),
        'f' => Some(LineCommand::Move(Step::ClusterForward)),
        'a' => Some(LineCommand::Move(Step::Start)),
        'e' => Some(LineCommand::Move(Step::End)),
        _ => None,
    }
}

const fn command_for_alt(character: char) -> Option<LineCommand> {
    match character.to_ascii_lowercase() {
        'b' => Some(LineCommand::Move(Step::WordBack)),
        'f' => Some(LineCommand::Move(Step::WordForward)),
        _ => None,
    }
}

const fn command_for_named_key(code: KeyCode, is_by_word: bool) -> Option<LineCommand> {
    let command = match (code, is_by_word) {
        (KeyCode::Backspace, false) => LineCommand::Delete(Step::ClusterBack),
        (KeyCode::Backspace, true) => LineCommand::Delete(Step::WordBack),
        (KeyCode::Delete, false) => LineCommand::Delete(Step::ClusterForward),
        (KeyCode::Left, false) => LineCommand::Move(Step::ClusterBack),
        (KeyCode::Left, true) => LineCommand::Move(Step::WordBack),
        (KeyCode::Right, false) => LineCommand::Move(Step::ClusterForward),
        (KeyCode::Right, true) => LineCommand::Move(Step::WordForward),
        (KeyCode::Home, false) => LineCommand::Move(Step::Start),
        (KeyCode::End, false) => LineCommand::Move(Step::End),
        _ => return None,
    };
    Some(command)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib input`

Expected: PASS, 15 tests.

Run: `cargo test -p avandar-tui-widgets --test settings`

Expected: PASS, 4 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): edit one line of text"
```

### Task 6: The part of a line that is drawn

**Files:**

- Create: `src/input/line/view.rs`, `src/input/line/view/tests.rs` in
  `crates/avandar-tui-widgets/`
- Modify: `src/input/mod.rs`, `src/input/line.rs`, `tests/redacted_debug.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
mod keys;
```

with:

```rust
mod keys;
mod view;
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};
```

with:

```rust
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

pub use view::LineView;
```

Create `crates/avandar-tui-widgets/src/input/line/view/tests.rs`:

```rust
//! The part of a line that is drawn, over wide, joined and combining text.

use unicode_segmentation::UnicodeSegmentation;

use super::build_view;
use crate::input::line::LineEditor;
use crate::style::width::cell_width;

/// A family of three, joined into one cluster.
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

#[test]
fn the_whole_line_is_shown_when_the_cursor_fits_too() {
    for (before, after, width, text, column) in [
        ("abc", "", 4, "abc", 3),
        ("abc", "", 3, "bc", 2),
        ("ab", "c", 3, "abc", 2),
        ("", "abcdef", 3, "abc", 0),
        ("abcd", "ef", 3, "cde", 2),
        ("abcdef", "", 1, "", 0),
        ("", "", 1, "", 0),
        ("ab", "", 0, "", 0),
    ] {
        let view = build_view(before, after, width, None);
        assert_eq!(
            (view.text.as_str(), view.cursor_column),
            (text, column),
            "{before}|{after} in {width}"
        );
    }
}

#[test]
fn a_view_is_portable_and_never_too_wide() {
    let line = format!("a{FAMILY}\u{4F60}\u{2764}\u{FE0F}\u{200B}e\u{0301} z");
    for (offset, _) in line.grapheme_indices(true) {
        let (before, after) = line.split_at(offset);
        for width in 1..=20 {
            for mask in [None, Some('*')] {
                let view = build_view(before, after, width, mask);
                assert!(cell_width(&view.text) <= usize::from(width));
                assert!(view.cursor_column < width);
                assert!(!view.text.contains('\u{200D}'));
            }
        }
    }
}

#[test]
fn a_mask_says_how_many_clusters_were_typed_and_nothing_else() {
    let editor = LineEditor::from_text(["a\u{4F60}", FAMILY].concat());
    let view = editor.view(10, Some('*'));
    assert_eq!((view.text.as_str(), view.cursor_column), ("***", 3));
}
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub use line::{LineEditor, LineOutcome, LineSettings};
```

with:

```rust
pub use line::{LineEditor, LineOutcome, LineSettings, LineView};
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust

use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
```

with:

```rust

use avandar_tui_widgets::input::LineEditor;
use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
    vec![("WrappedRow", format_both(&rows))]
```

with:

```rust
    let mut editor = LineEditor::from_text(MARKER);
    let _ = editor.handle_paste(MARKER);
    let view = editor.view(80, None);
    vec![
        ("WrappedRow", format_both(&rows)),
        ("LineEditor", format_both(&editor)),
        ("LineView", format_both(&view)),
    ]
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
    );
}
```

with:

```rust
    );
}

#[test]
fn a_line_shows_how_much_was_typed_and_its_cursor() {
    let editor = LineEditor::from_text("e\u{0301}t\u{00E9}");
    assert_eq!(
        format!("{editor:?} {:?}", editor.view(80, None)),
        "LineEditor { num_clusters: 3, cursor: 6, .. } \
         LineView { num_clusters: 3, cursor_column: 3 }"
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib input`

Expected: FAIL with ``error[E0583]: file not found for module `view` ``.

- [ ] **Step 3: Write the view, and what `Debug` shows**

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
mod view;
```

with:

```rust
mod view;

use std::fmt::{self, Debug, Formatter};
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust

    /// Inserts as much of `addition` as the limit leaves room for.
```

with:

```rust

    /// What to draw in `width` cells, and where the cursor is in it.
    ///
    /// With a `mask`, every cluster is that one character.
    #[must_use]
    pub fn view(&self, width: u16, mask: Option<char>) -> LineView {
        let (before, after) = self.text.split_at(self.cursor);
        view::build_view(before, after, width, mask)
    }

    /// Inserts as much of `addition` as the limit leaves room for.
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
            Step::End => self.text.len(),
        }
    }
```

with:

```rust
            Step::End => self.text.len(),
        }
    }
}

/// Counts and the cursor, never the text.
impl Debug for LineEditor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LineEditor")
            .field("num_clusters", &count_clusters(&self.text))
            .field("cursor", &self.cursor)
            .finish_non_exhaustive()
    }
```

Create `crates/avandar-tui-widgets/src/input/line/view.rs`:

```rust
//! The part of a line that fits, and where the cursor is in it.

use std::borrow::Cow;
use std::fmt::{self, Debug, Formatter};

use unicode_segmentation::UnicodeSegmentation;

use crate::style::width::{cell_width, text_to_portable};

/// The visible part of a line editor.
#[derive(Clone, PartialEq, Eq)]
pub struct LineView {
    /// Portable text, no wider than the width.
    pub text: String,
    /// Cells from the left, always inside the width.
    pub cursor_column: u16,
}

/// Counts and the cursor, never the text.
impl Debug for LineView {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LineView")
            .field("num_clusters", &self.text.graphemes(true).count())
            .field("cursor_column", &self.cursor_column)
            .finish()
    }
}

/// Shows the whole line when it and the cursor fit. Otherwise shows the end of
/// `before`, one cell for the cursor, and as much of `after` as fits.
pub(super) fn build_view(before: &str, after: &str, width: u16, mask: Option<char>) -> LineView {
    let before = to_drawn(before, mask);
    let after = to_drawn(after, mask);
    let width = usize::from(width);
    let width_before = cell_width(&before);
    let width_after = cell_width(&after);
    // A cursor after the last character needs a cell of its own.
    let is_whole = width_before + width_after.max(1) <= width;
    let shown_before = if is_whole {
        &before
    } else {
        end_within(&before, width.saturating_sub(1))
    };
    let column = cell_width(shown_before);
    let shown_after = start_within(&after, width.saturating_sub(column));
    LineView {
        text: [shown_before, shown_after].concat(),
        cursor_column: u16::try_from(column).unwrap_or(u16::MAX),
    }
}

/// `text` as it is drawn: portable, or one mask character per cluster.
fn to_drawn(text: &str, mask: Option<char>) -> Cow<'_, str> {
    mask.map_or_else(
        || text_to_portable(text),
        |mask| Cow::Owned(text.graphemes(true).map(|_| mask).collect()),
    )
}

/// The longest start of `text` that fits in `width` cells.
fn start_within(text: &str, width: usize) -> &str {
    let mut used = 0;
    let end = text
        .grapheme_indices(true)
        .find(|(_, cluster)| {
            used += cell_width(cluster);
            used > width
        })
        .map_or(text.len(), |(offset, _)| offset);
    &text[..end]
}

/// The longest end of `text` that fits in `width` cells.
fn end_within(text: &str, width: usize) -> &str {
    let mut used = 0;
    let start = text
        .grapheme_indices(true)
        .rev()
        .find(|(_, cluster)| {
            used += cell_width(cluster);
            used > width
        })
        .map_or(0, |(offset, cluster)| offset + cluster.len());
    &text[start..]
}

#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib input`

Expected: PASS, 18 tests.

Run: `cargo test -p avandar-tui-widgets --test redacted_debug`

Expected: PASS, with `a_line_shows_how_much_was_typed_and_its_cursor` among the
tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): show the part of a line that fits"
```

### Task 7: Every key, in xterm.js and tmux

**Files:**

- Create: `examples/widget_lab/draw.rs` in `crates/avandar-tui-widgets/`;
  `rig/xterm/src/labs/widget_lab/{chord_keys,expected,keys}.mjs`
- Modify: `examples/widget_lab.rs`, `examples/widget_lab/{app,args}.rs`,
  `rig/xterm/src/labs/widget_lab.mjs`, `widget_lab/steps.mjs`

- [ ] **Step 1: Write the failing scenarios**

`motions` presses what the laboratory says its tables hold, so a chord that is
added to a table later is pressed without a change here. `expected.mjs` has what
the parts must answer, and the Orca driver uses it too.

The Windows column of `ARRIVALS` is what the Windows console does with these
bytes by its own sources. It is the one table here that no run has filled in
yet: CI does, in Task 9.

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
import { runPanicScenario, runQuitScenario } from './widget_lab/exits.mjs';
```

with:

```js
import { runPanicScenario, runQuitScenario } from './widget_lab/exits.mjs';
import {
  runArrivalsScenario, runEditingScenario, runMotionsScenario, runPasteScenario,
} from './widget_lab/keys.mjs';
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
  summary: 'Alt keys as each terminal reports them',
```

with:

```js
  summary: 'Chords, Alt keys, line editing and pastes',
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
    panic: { ...EVERYWHERE, summary: 'No mode is left on after a panic', run: runPanicScenario },
```

with:

```js
    panic: { ...EVERYWHERE, summary: 'No mode is left on after a panic', run: runPanicScenario },
    motions: {
      ...EVERYWHERE,
      summary: 'Every chord of the three built-in tables gives its motion',
      run: runMotionsScenario,
    },
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
    },
  },
```

with:

```js
    },
    editing: {
      ...EVERYWHERE,
      summary: 'The line editor deletes and moves with each of its keys',
      run: runEditingScenario,
    },
    arrivals: {
      ...EVERYWHERE,
      summary: 'Enter, Ctrl+J, Backspace and Ctrl+H arrive as measured',
      run: runArrivalsScenario,
    },
    paste: {
      ...EVERYWHERE,
      summary: 'A paste of two lines is one edit',
      run: runPasteScenario,
    },
  },
```

Create `rig/xterm/src/labs/widget_lab/chord_keys.mjs`:

```js
/** The names the crate prints for chords, as the keys Playwright presses. */

const KEY_NAMES = Object.freeze({
  Up: 'ArrowUp',
  Down: 'ArrowDown',
  Left: 'ArrowLeft',
  Right: 'ArrowRight',
  'Page Up': 'PageUp',
  'Page Down': 'PageDown',
  Home: 'Home',
  End: 'End',
  Enter: 'Enter',
  Space: 'Space',
  Backspace: 'Backspace',
});

/**
 * Turns a chord such as `Ctrl+P`, `Page Down` or `G` into Playwright's name
 * for it. A letter with Ctrl is pressed without Shift, as a person would.
 */
export function chordToPlaywrightKey(chordName) {
  const [, prefix, keyName] = /^((?:Ctrl\+|Alt\+)*)(.+)$/.exec(chordName);
  const modifiers = prefix.replaceAll('Ctrl+', 'Control+');
  if (KEY_NAMES[keyName] !== undefined) {
    return `${modifiers}${KEY_NAMES[keyName]}`;
  }
  if ([...keyName].length !== 1) {
    throw new Error(`No key is known for the chord '${chordName}'.`);
  }
  return `${modifiers}${modifiers === '' ? keyName : keyName.toLowerCase()}`;
}
```

Create `rig/xterm/src/labs/widget_lab/expected.mjs`:

```js
/** What each key must do, for the drivers that press them. */

import assert from 'node:assert/strict';

/** The line of the editing steps, short enough to type at once on Windows. */
export const EDITED_LINE = 'ab cd e';

/** Each key, what the line editor answers, and the line and cursor after it. */
export const EDITING_STEPS = Object.freeze([
  ['Backspace', 'Edited', 'ab cd ', 6],
  ['Alt+Backspace', 'Edited', 'ab ', 3],
  ['ArrowLeft', 'Consumed', 'ab ', 2],
  ['Control+ArrowLeft', 'Consumed', 'ab ', 0],
  ['Delete', 'Edited', 'b ', 0],
  ['End', 'Consumed', 'b ', 2],
  ['Home', 'Consumed', 'b ', 0],
  ['Control+ArrowRight', 'Consumed', 'b ', 2],
  ['Control+a', 'Consumed', 'b ', 0],
  ['Control+e', 'Consumed', 'b ', 2],
  ['ArrowLeft', 'Consumed', 'b ', 1],
  ['Control+k', 'Edited', 'b', 1],
  ['Control+w', 'Edited', '', 0],
  ['Control+u', 'Ignored', '', 0],
  ['Backspace', 'Ignored', '', 0],
]);

/** The line each key of `ARRIVALS` acts on. */
export const ARRIVALS_LINE = 'ab cd';

/**
 * What each key arrives as, and what is left of `ab cd` after it. The Windows
 * console turns the bytes back into keys of its own: Ctrl+H and Ctrl+Backspace
 * into Backspace with Ctrl, and Ctrl+J into Enter with Ctrl.
 */
export const ARRIVALS = Object.freeze({
  unix: [
    ['Enter', 'Enter', '', 'ab cd'],
    ['Alt+Enter', 'Enter', 'Alt', 'ab cd'],
    ['Control+j', "Char('j')", 'Ctrl', 'ab cd'],
    ['Backspace', 'Backspace', '', 'ab c'],
    ['Alt+Backspace', 'Backspace', 'Alt', 'ab '],
    ['Control+h', "Char('h')", 'Ctrl', 'ab cd'],
    ['Control+Backspace', "Char('h')", 'Ctrl', 'ab cd'],
  ],
  windows: [
    ['Enter', 'Enter', '', 'ab cd'],
    ['Alt+Enter', 'Enter', 'Alt', 'ab cd'],
    ['Control+j', 'Enter', 'Ctrl', 'ab cd'],
    ['Backspace', 'Backspace', '', 'ab c'],
    ['Alt+Backspace', 'Backspace', 'Alt', 'ab '],
    ['Control+h', 'Backspace', 'Ctrl', 'ab '],
    ['Control+Backspace', 'Backspace', 'Ctrl', 'ab '],
  ],
});

/** A paste long enough for Windows, where it is a burst of keys. */
export const LONG_PASTE = 'first line\nsecond line';

/** A paste that stays a burst of keys on Windows. */
export const SHORT_PASTE = 'a\nb';

/** Checks one key of `ARRIVALS` against the records it caused. */
export function assertArrival(records, [key, ...expected]) {
  const { code, modifiers } = findKey(records) ?? {};
  const { text } = findLine(records) ?? {};
  assert.deepEqual([code, modifiers, text], expected, `${key}: ${JSON.stringify(records)}`);
  return { code, modifiers, text };
}

/** The first key a step delivered, or null. */
export function findKey(records) {
  return records.find((record) => record.event === 'key') ?? null;
}

/** What the line editor last said about itself in a step, or null. */
export function findLine(records) {
  return records.findLast((record) => record.part === 'line') ?? null;
}
```

Create `rig/xterm/src/labs/widget_lab/keys.mjs`:

```js
/** What the laboratory's parts make of keys and pastes. */

import assert from 'node:assert/strict';

import { chordToPlaywrightKey } from './chord_keys.mjs';
import {
  ARRIVALS, ARRIVALS_LINE, assertArrival, EDITED_LINE, EDITING_STEPS, findLine, LONG_PASTE, SHORT_PASTE,
} from './expected.mjs';
import { moveFocus, pasteText, pressKey, typeText, withWidgetLab } from './steps.mjs';

/** Presses every chord the laboratory says its tables have. */
export function runMotionsScenario(runtime) {
  return withWidgetLab(runtime, 'motions', async (context) => {
    await moveFocus(context, 'list');
    const tables = context.readyRecords.filter((record) => record.chords !== undefined);
    assert.deepEqual(tables.map((record) => record.table), ['typing', 'one_handed', 'vim']);
    const numChords = {};
    for (const { table, chords } of tables) {
      for (const [chordName, motion] of Object.entries(chords)) {
        const records = await pressKey(context, chordToPlaywrightKey(chordName));
        const answer = records.find((record) => record.table === table)?.motion;
        assert.equal(answer, motion, `${chordName} in ${table}: ${JSON.stringify(records)}`);
      }
      numChords[table] = Object.keys(chords).length;
    }
    const { chords } = tables[0];
    assert.equal(chords['Ctrl+J'], 'Down(1)');
    assert.equal(chords.Enter, 'Open');
    return { numChords, startOfText: await pressStartOfText(context) };
  });
}

/** `gg` and `5G` through the grammar. */
async function pressStartOfText(context) {
  const grammars = [];
  for (const key of ['g', 'g', '5', 'G']) {
    const records = await pressKey(context, key);
    grammars.push(records.find((record) => record.grammar !== undefined)?.grammar);
  }
  assert.deepEqual(grammars, ['Pending', 'Moved(Start)', 'Pending', 'Moved(Numbered(5))']);
  return grammars;
}

/** Edits one line with each key that works everywhere. */
export function runEditingScenario(runtime) {
  return withWidgetLab(runtime, 'editing', async (context) => {
    await typeText(context, EDITED_LINE);
    const steps = [];
    for (const [key, outcome, text, cursor] of EDITING_STEPS) {
      const records = await pressKey(context, key);
      const line = findLine(records);
      assert.deepEqual(
        { outcome: line?.outcome, text: line?.text, cursor: line?.cursor },
        { outcome, text, cursor },
        `${key}: ${JSON.stringify(records)}`,
      );
      steps.push({ key, outcome, text, cursor });
    }
    return { steps };
  });
}

/** The keys one terminal reports in one way and another in another. */
export function runArrivalsScenario(runtime) {
  return withWidgetLab(runtime, 'arrivals', async (context) => {
    const arrivals = {};
    for (const arrival of ARRIVALS[process.platform === 'win32' ? 'windows' : 'unix']) {
      await pressKey(context, 'Control+u');
      await typeText(context, ARRIVALS_LINE);
      const records = await pressKey(context, arrival[0]);
      arrivals[arrival[0]] = assertArrival(records, arrival);
    }
    return { arrivals };
  });
}

/** A long paste is one edit everywhere. A short one is keys on Windows. */
export function runPasteScenario(runtime) {
  return withWidgetLab(runtime, 'paste', async (context) => {
    const long = await pasteText(context, LONG_PASTE, (records) => findLine(records) !== null);
    assert.deepEqual(long[0], { event: 'paste', text: LONG_PASTE });
    assert.equal(long.filter((record) => record.part === 'line').length, 1, 'a paste must be one edit');
    assert.equal(findLine(long).text, 'first line second line');
    await pressKey(context, 'Control+u');
    const short = await pasteText(context, SHORT_PASTE, (records) => (findLine(records)?.text ?? '').endsWith('b'));
    if (process.platform === 'win32') {
      const codes = short.filter((record) => record.event === 'key').map((record) => record.code);
      assert.deepEqual(codes, ["Char('a')", 'Enter', "Char('b')"]);
    } else {
      assert.deepEqual(short[0], { event: 'paste', text: SHORT_PASTE });
      assert.equal(findLine(short).text, 'a b');
    }
    return { long, short };
  });
}
```

In `rig/xterm/src/labs/widget_lab/steps.mjs`, replace:

```js
}

/**
 * Starts the laboratory, runs `runSteps` once it reads keys, quits it, and
```

with:

```js
}

/** Types `text`. Windows joins keys that come this fast into a paste from 8 characters on. */
export function typeText(context, text) {
  assert.ok(text.length < 8, `'${text}' is too long to type at once`);
  return runFencedStep(context, () => context.bridge.page.keyboard.type(text), `typing ${text}`);
}

/** Pastes `text` and waits for `isArrived` before the fence, which is typed. */
export function pasteText(context, text, isArrived) {
  return runFencedStep(context, async () => {
    const numRecords = readCompleteJsonLines(context.logPath).length;
    await context.bridge.pasteText(text);
    await waitForRecords(
      context,
      (allRecords) => (isArrived(allRecords.slice(numRecords)) ? true : null),
      'the paste',
    );
  }, 'a paste');
}

/** Moves the focus between the field and the list. */
export async function moveFocus(context, expectedPart) {
  const records = await pressKey(context, 'Tab');
  assert.ok(records.some((record) => record.focus === expectedPart), `Tab must focus the ${expectedPart}`);
}

/**
 * Starts the laboratory, runs `runSteps` once it reads keys, quits it, and
```

- [ ] **Step 2: Run them**

Run: `just xterm widget_lab`

Expected: FAIL with `Tab must focus the list`.

- [ ] **Step 3: Give the laboratory its parts**

Replace all of `crates/avandar-tui-widgets/examples/widget_lab/app.rs` with:

```rust
//! The laboratory's state: two parts, one of them focused, and every table.

use avandar_tui_widgets::command::{
    KeyChord, Motion, MotionTable, VimGrammar, VimOutcome, decode_alt_key, is_press,
};
use avandar_tui_widgets::input::LineEditor;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use serde_json::{Map, Value, json};

use crate::records::record_from_event;

const QUIT: KeyChord = KeyChord::ctrl('q');
const PANIC: KeyChord = KeyChord::ctrl('x');
const FOCUS: KeyChord = KeyChord::plain(KeyCode::Tab);
const FENCE: KeyChord = KeyChord::plain(KeyCode::F(2));

/// The motions the built-in tables have a key for, but the numbered ones.
const PLAIN_MOTIONS: [Motion; 18] = [
    Motion::Up(1),
    Motion::Down(1),
    Motion::Left(1),
    Motion::Right(1),
    Motion::WordForward(1),
    Motion::WordEnd(1),
    Motion::WordBack(1),
    Motion::RowStart,
    Motion::RowTextStart,
    Motion::RowEnd,
    Motion::HalfPageUp(1),
    Motion::HalfPageDown(1),
    Motion::PageUp(1),
    Motion::PageDown(1),
    Motion::Start,
    Motion::End,
    Motion::Open,
    Motion::Back,
];

/// The part that gets the keys.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Field,
    List,
}

/// What the loop does after an event.
pub enum Step {
    Continue(Vec<Value>),
    Quit,
    Panic,
}

/// Everything on the screen.
pub struct App {
    pub focus: Focus,
    pub field: LineEditor,
    pub motions: Vec<Motion>,
    pub highlighted: usize,
    tables: [(&'static str, MotionTable<Motion>); 3],
    grammar: VimGrammar,
    num_fences: u32,
}

impl App {
    pub fn new() -> Self {
        Self {
            focus: Focus::Field,
            field: LineEditor::new(),
            motions: PLAIN_MOTIONS
                .into_iter()
                .chain((1..=9).map(Motion::Numbered))
                .collect(),
            highlighted: 0,
            tables: [
                ("typing", MotionTable::typing()),
                ("one_handed", MotionTable::one_handed()),
                ("vim", MotionTable::vim()),
            ],
            grammar: VimGrammar::new(),
            num_fences: 0,
        }
    }

    /// Every chord of every table with its motion, for a harness to press.
    pub fn describe_tables(&self) -> Vec<Value> {
        let describe = |(name, table): &(&str, MotionTable<Motion>)| {
            let chords: Map<String, Value> = self
                .motions
                .iter()
                .flat_map(|motion| {
                    let motion_name = format!("{motion:?}");
                    table
                        .chords_for(motion)
                        .map(move |chord| (chord.to_string(), json!(motion_name)))
                })
                .collect();
            json!({"table": name, "chords": chords})
        };
        self.tables.iter().map(describe).collect()
    }

    /// Reads one event. The records say what it was and what it did.
    pub fn handle_event(&mut self, event: &Event) -> Step {
        let Event::Key(key) = event else {
            return Step::Continue(self.handle_other(event));
        };
        if FENCE.matches(key) {
            return Step::Continue(self.write_fence(key));
        }
        if is_press(key) && QUIT.matches(key) {
            return Step::Quit;
        }
        if is_press(key) && PANIC.matches(key) {
            return Step::Panic;
        }
        let mut records: Vec<Value> = record_from_event(event).into_iter().collect();
        if key.kind != KeyEventKind::Release {
            records.extend(self.read_key(key));
            records.push(self.move_part(key));
        }
        Step::Continue(records)
    }

    /// What the crate's key functions make of `key`, whoever has the focus.
    fn read_key(&mut self, key: &KeyEvent) -> Vec<Value> {
        let motions = self.tables.iter().filter_map(|(name, table)| {
            let motion = table.motion_for(key)?;
            Some(json!({"motion": format!("{motion:?}"), "table": name}))
        });
        let grammar = match self.grammar.handle_key(key) {
            VimOutcome::Ignored => None,
            outcome => Some(json!({"grammar": format!("{outcome:?}")})),
        };
        let decoded = record_from_alt_key(key);
        decoded.into_iter().chain(motions).chain(grammar).collect()
    }

    /// Gives `key` to the focused part, or moves the focus.
    fn move_part(&mut self, key: &KeyEvent) -> Value {
        if FOCUS.matches(key) {
            self.focus = match self.focus {
                Focus::Field => Focus::List,
                Focus::List => Focus::Field,
            };
            let part = match self.focus {
                Focus::Field => "line",
                Focus::List => "list",
            };
            return json!({"focus": part});
        }
        if self.focus == Focus::Field {
            let outcome = self.field.handle_key(key);
            return self.record_line(&format!("{outcome:?}"));
        }
        let previous = self.highlighted;
        let last = self.motions.len() - 1;
        self.highlighted = match self.tables[1].1.motion_for(key) {
            Some(Motion::Up(rows)) => previous.saturating_sub(usize::from(*rows)),
            Some(Motion::Down(rows)) => last.min(previous + usize::from(*rows)),
            Some(Motion::Start) => 0,
            Some(Motion::End) => last,
            _ => previous,
        };
        json!({
            "part": "list",
            "did_change": self.highlighted != previous,
            "highlighted": self.highlighted,
        })
    }

    fn handle_other(&mut self, event: &Event) -> Vec<Value> {
        let edit = match event {
            Event::Paste(text) if self.focus == Focus::Field => {
                let outcome = self.field.handle_paste(text);
                Some(self.record_line(&format!("{outcome:?}")))
            }
            _ => None,
        };
        record_from_event(event).into_iter().chain(edit).collect()
    }

    fn record_line(&self, outcome: &str) -> Value {
        json!({
            "part": "line",
            "outcome": outcome,
            "text": self.field.text(),
            "cursor": self.field.cursor(),
        })
    }

    /// The fence key is no event of its own: a harness reads up to its record.
    fn write_fence(&mut self, key: &KeyEvent) -> Vec<Value> {
        if !is_press(key) {
            return Vec::new();
        }
        self.num_fences += 1;
        vec![json!({"fence": self.num_fences})]
    }
}

/// What the crate says `key` is with Alt or Option held.
fn record_from_alt_key(key: &KeyEvent) -> Option<Value> {
    let alt_key = decode_alt_key(key)?;
    Some(json!({
        "decoded": "alt",
        "character": alt_key.character,
        "is_from_chord": alt_key.is_from_chord,
    }))
}
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
mod args;
```

with:

```rust
mod args;
#[path = "widget_lab/draw.rs"]
mod draw;
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
use ratatui::{Terminal, backend::CrosstermBackend, text::Line};

/// The whole screen.
const SCREEN: &str = "widget_lab: F2 fence, Ctrl+Q quit, Ctrl+X panic";
```

with:

```rust
use ratatui::{Terminal, backend::CrosstermBackend};
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
    terminal.draw(|frame| frame.render_widget(Line::from(SCREEN), frame.area()))?;
```

with:

```rust
    terminal.draw(|frame| draw::draw(frame, &app))?;
    log.write_all(&app.describe_tables())?;
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
            Step::Continue(records) => log.write_all(&records)?,
        }
    }
```

with:

```rust
            Step::Continue(records) => log.write_all(&records)?,
        }
        terminal.draw(|frame| draw::draw(frame, &app))?;
    }
```

In `crates/avandar-tui-widgets/examples/widget_lab/args.rs`, replace:

```rust
Log every key, and what the crate makes of it.
```

with:

```rust
Show the parts that read keys, and log what they make of every event.
```

In `crates/avandar-tui-widgets/examples/widget_lab/args.rs`, replace:

```rust
Keys: F2 writes a numbered fence to the log, Ctrl+Q quits, Ctrl+X panics.
```

with:

```rust
Keys: Tab moves the focus, F2 writes a numbered fence to the log, Ctrl+Q
quits, Ctrl+X panics. Every other key goes to the focused part.
```

Create `crates/avandar-tui-widgets/examples/widget_lab/draw.rs`:

```rust
//! Draws the two parts, one below the other.

use avandar_tui_widgets::layout::scroll::first_row_to_show;
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::text::{Line, Span};

use crate::app::{App, Focus};

const KEYS: &str = "Tab focus  F2 fence  Ctrl+Q quit  Ctrl+X panic";
const FIELD_LABEL: &str = "Field: ";

/// Draws one frame.
pub fn draw(frame: &mut Frame<'_>, app: &App) {
    let theme = Theme::from_palette(Palette::NoColor);
    let [keys_row, field_row, list_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(frame.area());
    frame.render_widget(Line::styled(KEYS, theme.style(Role::Muted)), keys_row);
    draw_field(frame, app, field_row, &theme);
    draw_list(frame, app, list_area, &theme);
}

fn draw_field(frame: &mut Frame<'_>, app: &App, row: Rect, theme: &Theme) {
    let [label_area, text_area] =
        Layout::horizontal([Constraint::Length(7), Constraint::Min(0)]).areas(row);
    let label_role = if app.focus == Focus::Field {
        Role::Heading
    } else {
        Role::Muted
    };
    frame.render_widget(
        Line::styled(FIELD_LABEL, theme.style(label_role)),
        label_area,
    );
    let view = app.field.view(text_area.width, None);
    frame.render_widget(Line::from(view.text), text_area);
    if app.focus == Focus::Field {
        frame.set_cursor_position(Position::new(text_area.x + view.cursor_column, text_area.y));
    }
}

fn draw_list(frame: &mut Frame<'_>, app: &App, area: Rect, theme: &Theme) {
    let num_rows = app.motions.len();
    let first_row = first_row_to_show(0, app.highlighted, usize::from(area.height), num_rows);
    let rows = app.motions.iter().enumerate().skip(first_row);
    for ((index, motion), row_area) in rows.zip(area.rows()) {
        let is_highlighted = index == app.highlighted && app.focus == Focus::List;
        let line = if is_highlighted {
            let style = theme.selected_over(ratatui::style::Style::new());
            Line::from(Span::styled(format!("> {motion:?}"), style))
        } else {
            Line::from(format!("  {motion:?}"))
        };
        frame.render_widget(line, row_area);
    }
}
```

- [ ] **Step 4: Run them again**

```sh
just xterm widget_lab
just xterm-tmux stock widget_lab
just xterm-tmux full widget_lab
```

Expected: PASS, three times. The report of `motions` has 11 chords in `typing`,
40 in `one_handed` and 21 in `vim`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets rig/xterm/src/labs
git commit -m "test(widgets): press every chord, edit and paste in xterm.js"
```

### Task 8: Every key, in Orca and iTerm2

**Files:**

- Create: `rig/orca/labs/widget_lab.mjs`,
  `rig/orca/labs/widget_lab/{key_bytes,scenarios}.mjs`,
  `rig/orca/test/widget_lab.test.mjs`,
  `rig/iterm2/driver/labs/widget_scenarios/keys.py`
- Modify: `rig/iterm2/driver/labs/widget_lab.py`,
  `rig/iterm2/tests/test_widget_scenarios_unit.py`

- [ ] **Step 1: Write the failing tests for Orca**

Orca's command line sends text, not keys, so the driver sends the bytes xterm.js
makes of each key.

Create `rig/orca/test/widget_lab.test.mjs`:

```js
import assert from 'node:assert/strict';
import { appendFileSync, writeFileSync } from 'node:fs';
import test from 'node:test';

import { readCommandPaths } from './command_paths.mjs';

import { chordToBytes, textToPasteBytes } from '../labs/widget_lab/key_bytes.mjs';
import { runArrivalsScenario, runMotionsScenario } from '../labs/widget_lab/scenarios.mjs';

const FENCE = chordToBytes('F2');

/** A terminal that answers each send with the records `answerBytes` returns, and a fence. */
function createFakeDriver(answerBytes) {
  let paths = null;
  const record = (value) => appendFileSync(paths.logPath, `${JSON.stringify(value)}\n`);
  return {
    async create(command) {
      paths = readCommandPaths(command);
      writeFileSync(paths.logPath, '');
      for (const table of ['typing', 'one_handed', 'vim']) record({ table, chords: { 'Ctrl+J': 'Down(1)' } });
      record({ kind: 'ready' });
      writeFileSync(`${paths.logPath}.ready`, '');
      return 'term_test';
    },
    async send(_handle, text) {
      if (text === '\x11') return writeFileSync(paths.exitPath, '0');
      assert.ok(text.endsWith(FENCE), 'every step ends in a fence');
      answerBytes(text.slice(0, -FENCE.length)).forEach(record);
      return record({ fence: 1 });
    },
    async waitExit() {},
    async close() {},
  };
}

const createRuntime = (answerBytes) => ({
  program: 'widget_lab', binaryPath: '/bin/widget_lab', programArgs: [], tmuxMode: null,
  timeoutMs: 10_000, driver: createFakeDriver(answerBytes),
});

test('chords become the bytes xterm.js sends', () => {
  for (const [chordName, bytes] of [
    ['Ctrl+J', '\n'], ['Ctrl+Home', '\x1b[1;5H'], ['Page Down', '\x1b[6~'], ['Alt+Enter', '\x1b\r'],
    ['Alt+Backspace', '\x1b\x7f'], ['Space', ' '], ['G', 'G'], ['$', '$'],
  ]) {
    assert.equal(chordToBytes(chordName), bytes, chordName);
  }
  assert.throws(() => chordToBytes('Ctrl+Enter'), /No bytes are known for the chord 'Ctrl\+Enter'/);
  assert.equal(textToPasteBytes('a\nb'), '\x1b[200~a\rb\x1b[201~');
});

test('every chord is sent and its motion checked in its own table', async () => {
  const answer = (motion) => () => ['typing', 'one_handed', 'vim'].map((table) => ({ motion, table }));
  const report = await runMotionsScenario(createRuntime(answer('Down(1)')));
  assert.deepEqual(report.numChords, { typing: 1, one_handed: 1, vim: 1 });
  await assert.rejects(runMotionsScenario(createRuntime(answer('Up(1)'))), /Ctrl\+J in typing/);
});

test('a key that arrives as another is refused', async () => {
  const answerEnterOnly = () => [
    { event: 'key', code: 'Enter', modifiers: '' }, { part: 'line', text: 'ab cd' },
  ];
  await assert.rejects(runArrivalsScenario(createRuntime(answerEnterOnly)), /Alt\+Enter: /);
});
```

Use the runner's `readCommandPaths` for both files. After the fixture
passes, run `node --test "rig/orca/test/*.test.mjs"`. Require the whole
suite to pass and check that this fake has no direct or computed matcher
for the log or exit path. Keep the runner's quoted-directory test.

- [ ] **Step 2: Run them**

Run: `node --test "rig/orca/test/*.test.mjs"`

Expected: FAIL with `ERR_MODULE_NOT_FOUND` for `key_bytes.mjs`.

- [ ] **Step 3: Write the Orca scenarios**

Create `rig/orca/labs/widget_lab.mjs`:

```js
/** The widget laboratory in live Orca, driven by keys and pastes as Orca sends them. */

import { runArrivalsScenario, runMotionsScenario, runPasteScenario } from './widget_lab/scenarios.mjs';

const EVERYWHERE = Object.freeze({ isInAll: true, tmux: ['none', 'stock', 'full'] });

export default Object.freeze({
  summary: 'Chords, line editing and pastes',
  defaultScenario: 'all',
  scenarios: {
    motions: {
      ...EVERYWHERE,
      summary: 'Every chord of the three built-in tables gives its motion',
      run: runMotionsScenario,
    },
    arrivals: {
      ...EVERYWHERE,
      summary: 'Enter, Ctrl+J, Backspace and Ctrl+H arrive as measured',
      run: runArrivalsScenario,
    },
    paste: { ...EVERYWHERE, summary: 'A paste of two lines is one edit', run: runPasteScenario },
  },
});
```

Create `rig/orca/labs/widget_lab/key_bytes.mjs`:

```js
/** The bytes xterm.js, and so Orca, sends for a key. */

const ESCAPE = '\x1b';

const NAMED_KEYS = Object.freeze({
  Up: '\x1b[A',
  Down: '\x1b[B',
  Right: '\x1b[C',
  Left: '\x1b[D',
  Home: '\x1b[H',
  End: '\x1b[F',
  'Page Up': '\x1b[5~',
  'Page Down': '\x1b[6~',
  Enter: '\r',
  Space: ' ',
  Backspace: '\x7f',
  Tab: '\t',
  F2: '\x1bOQ',
});

/** The keys whose bytes change with Ctrl. */
const CTRL_KEYS = Object.freeze({ Home: '\x1b[1;5H', End: '\x1b[1;5F', Backspace: '\b' });

/** Turns a chord as the crate prints it, such as `Ctrl+P` or `Page Down`, into bytes. */
export function chordToBytes(chordName) {
  const [, prefix, keyName] = /^((?:Ctrl\+|Alt\+)?)(.+)$/.exec(chordName);
  if (prefix === 'Alt+') return `${ESCAPE}${chordToBytes(keyName)}`;
  const isCharacter = [...keyName].length === 1;
  if (prefix === 'Ctrl+' && isCharacter) {
    return String.fromCharCode(keyName.toUpperCase().charCodeAt(0) & 0x1f);
  }
  const bytes = prefix === 'Ctrl+' ? CTRL_KEYS[keyName] : isCharacter ? keyName : NAMED_KEYS[keyName];
  if (bytes === undefined) throw new Error(`No bytes are known for the chord '${chordName}'.`);
  return bytes;
}

/** `text` as a terminal sends it when the program asked for bracketed pastes. */
export function textToPasteBytes(text) {
  return `${ESCAPE}[200~${text.replaceAll('\n', '\r')}${ESCAPE}[201~`;
}
```

Create `rig/orca/labs/widget_lab/scenarios.mjs`:

```js
/** Keys and pastes sent to the widget laboratory in Orca, checked over its own records. */

import assert from 'node:assert/strict';

import {
  ARRIVALS, ARRIVALS_LINE, assertArrival, findLine, LONG_PASTE,
} from '../../../xterm/src/labs/widget_lab/expected.mjs';
import { withOrcaSession } from '../support/terminal_session.mjs';
import { chordToBytes, textToPasteBytes } from './key_bytes.mjs';

/** Sends `bytes` and F2, and returns what the laboratory logged before the fence. */
async function runFencedStep(session, bytes) {
  const numRecords = session.readRecords().length;
  await session.send(`${bytes}${chordToBytes('F2')}`);
  return session.waitForRecords((records) => {
    const newRecords = records.slice(numRecords);
    const fenceIndex = newRecords.findIndex((record) => record.fence !== undefined);
    return fenceIndex < 0 ? null : newRecords.slice(0, fenceIndex);
  }, `the fence after ${JSON.stringify(bytes)}`);
}

/** Starts the laboratory, runs `runSteps`, quits it, and checks that it left cleanly. */
function withWidgetLab(runtime, scenario, runSteps) {
  return withOrcaSession(runtime, runtime.programArgs, async (session) => {
    const readyRecords = await session.waitForReady();
    const result = await runSteps(session, readyRecords);
    await session.send(chordToBytes('Ctrl+Q'));
    assert.equal(await session.waitForExit(), 0, 'the laboratory must quit cleanly');
    return { scenario, ...result };
  });
}

/** Sends every chord the laboratory says its tables have. */
export function runMotionsScenario(runtime) {
  return withWidgetLab(runtime, 'motions', async (session, readyRecords) => {
    await runFencedStep(session, chordToBytes('Tab'));
    const tables = readyRecords.filter((record) => record.chords !== undefined);
    assert.deepEqual(tables.map((record) => record.table), ['typing', 'one_handed', 'vim']);
    const numChords = {};
    for (const { table, chords } of tables) {
      for (const [chordName, motion] of Object.entries(chords)) {
        const records = await runFencedStep(session, chordToBytes(chordName));
        const answer = records.find((record) => record.table === table)?.motion;
        assert.equal(answer, motion, `${chordName} in ${table}: ${JSON.stringify(records)}`);
      }
      numChords[table] = Object.keys(chords).length;
    }
    return { numChords };
  });
}

/** The names Playwright has for keys, as the crate prints them. */
function toChordName(key) {
  const [modifier, keyName] = key.includes('+') ? key.split('+') : ['', key];
  return `${{ Control: 'Ctrl+', Alt: 'Alt+' }[modifier] ?? ''}${keyName}`;
}

/** The keys one terminal reports in one way and another in another. */
export function runArrivalsScenario(runtime) {
  return withWidgetLab(runtime, 'arrivals', async (session) => {
    const arrivals = {};
    for (const arrival of ARRIVALS.unix) {
      await runFencedStep(session, `${chordToBytes('Ctrl+U')}${ARRIVALS_LINE}`);
      const records = await runFencedStep(session, chordToBytes(toChordName(arrival[0])));
      arrivals[arrival[0]] = assertArrival(records, arrival);
    }
    return { arrivals };
  });
}

/** One paste is one edit, with its line break as a space. */
export function runPasteScenario(runtime) {
  return withWidgetLab(runtime, 'paste', async (session) => {
    const records = await runFencedStep(session, textToPasteBytes(LONG_PASTE));
    assert.deepEqual(records[0], { event: 'paste', text: LONG_PASTE });
    assert.equal(records.filter((record) => record.part === 'line').length, 1, 'a paste must be one edit');
    assert.equal(findLine(records).text, 'first line second line');
    return { records };
  });
}
```

- [ ] **Step 4: Run them again**

Run: `node --test "rig/orca/test/*.test.mjs"`

Expected: PASS. `widget_lab.test.mjs` has 3 tests.

- [ ] **Step 5: Commit**

```sh
git add rig/orca
git commit -m "test(widgets): send chords and pastes in Orca"
```

- [ ] **Step 6: Write the failing test for iTerm2**

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python
from driver.labs.widget_scenarios import option_keys  # noqa: E402
```

with:

```python
from driver.labs.widget_scenarios import keys, option_keys  # noqa: E402
```

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python

if __name__ == "__main__":
```

with:

```python

class ArrivalTests(unittest.TestCase):
    def test_a_key_that_arrives_as_another_is_refused(self) -> None:
        def answer(tokens: tuple[str, ...]) -> list[Record]:
            is_enter = "enter" in tokens
            code = "Enter" if is_enter else "Char('x')"
            return [
                {"event": "key", "code": code, "modifiers": ""},
                {"part": "line", "outcome": "Ignored", "text": "ab cd", "cursor": 5},
            ]

        with self.assertRaisesRegex(DriverRuntimeError, r"Ctrl\+J arrived as"):
            run_with_fake_lab(keys, "run_arrivals_scenario", answer)


if __name__ == "__main__":
```

- [ ] **Step 7: Run it**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expected: FAIL with `cannot import name 'keys'`.

- [ ] **Step 8: Write the iTerm2 scenarios**

Alt+Enter is compared with the answer recorded for each configuration, because
iTerm2 alone sends a plain Enter for it and tmux with extended keys does not.
What Alt+Backspace and Ctrl+Backspace send depends on iTerm2's own key mappings,
so they are only recorded.

In `rig/iterm2/driver/labs/widget_lab.py`, replace:

```python

from driver.labs.widget_scenarios.option_keys import (
```

with:

```python

from driver.labs.widget_scenarios.keys import (
    run_arrivals_scenario,
    run_editing_scenario,
    run_motions_scenario,
    run_paste_scenario,
)
from driver.labs.widget_scenarios.option_keys import (
```

In `rig/iterm2/driver/labs/widget_lab.py`, replace:

```python
    "option-keys": run_option_keys_scenario,
```

with:

```python
    "option-keys": run_option_keys_scenario,
    "motions": run_motions_scenario,
    "arrivals": run_arrivals_scenario,
    "editing": run_editing_scenario,
    "paste": run_paste_scenario,
```

Create `rig/iterm2/driver/labs/widget_scenarios/keys.py`:

```python
"""What the laboratory's parts make of keys and pastes."""

from __future__ import annotations

from driver.labs.support import read_measured
from driver.labs.widget_scenarios.session import find_key, find_line, open_widget_lab, require
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import build_chord_tokens

LONG_PASTE = "first line\nsecond line"

# Each chord, what the line editor answers, and the line and cursor after it. macOS
# keeps Ctrl with an arrow key to itself.
EDITING_STEPS = (
    ("Backspace", "Edited", "ab cd ", 6),
    ("Ctrl+W", "Edited", "ab ", 3),
    ("Left", "Consumed", "ab ", 2),
    ("Home", "Consumed", "ab ", 0),
    ("Delete", "Edited", "b ", 0),
    ("End", "Consumed", "b ", 2),
    ("Ctrl+A", "Consumed", "b ", 0),
    ("Right", "Consumed", "b ", 1),
    ("Ctrl+K", "Edited", "b", 1),
    ("Ctrl+E", "Consumed", "b", 1),
    ("Ctrl+U", "Edited", "", 0),
    ("Backspace", "Ignored", "", 0),
)


def run_motions_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Every chord of the three built-in tables gives its motion."""
    num_chords = {}
    with open_widget_lab(context, "motions") as lab:
        require({"focus": "list"} in lab.press("Tab"), "Tab must focus the list.")
        tables = [record for record in lab.ready_records if "chords" in record]
        require(
            [table["table"] for table in tables] == ["typing", "one_handed", "vim"],
            f"Unexpected tables: {tables}.",
        )
        for table in tables:
            for chord, motion in table["chords"].items():
                records = lab.press(chord)
                expected = {"motion": motion, "table": table["table"]}
                require(expected in records, f"{chord} in {table['table']}: {records}.")
            num_chords[table["table"]] = len(table["chords"])
    return {"scenario": "motions", "numChords": num_chords, "passed": True}


def run_arrivals_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Enter, Ctrl+J, Backspace and Ctrl+H arrive as measured."""
    measured_enter = read_measured(context.tmux_mode)["interactive"]["keyboard"]["alt_enter"][0]
    expected_arrivals = {
        "Enter": ("Enter", "", "ab cd"),
        "Alt+Enter": ("Enter", "Alt" if measured_enter["alt"] else "", "ab cd"),
        "Ctrl+J": ("Char('j')", "Ctrl", "ab cd"),
        "Backspace": ("Backspace", "", "ab c"),
        "Ctrl+H": ("Char('h')", "Ctrl", "ab cd"),
    }
    arrivals = {}
    with open_widget_lab(context, "arrivals") as lab:
        # The last two are only recorded: what they send depends on iTerm2's key mappings.
        for chord in (*expected_arrivals, "Alt+Backspace", "Ctrl+Backspace"):
            lab.press("Ctrl+U")
            lab.type_text("ab cd")
            records = lab.press(chord)
            key, line = find_key(records), find_line(records)
            arrived = (key.get("code"), key.get("modifiers"), line.get("text"))
            expected = expected_arrivals.get(chord, arrived)
            require(arrived == expected, f"{chord} arrived as {arrived}, not {expected}.")
            arrivals[chord] = arrived
    return {"scenario": "arrivals", "arrivals": arrivals, "passed": True}


def run_editing_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """The line editor deletes and moves with each of its keys."""
    with open_widget_lab(context, "editing") as lab:
        lab.type_text("ab cd e")
        for chord, *expected in EDITING_STEPS:
            line = find_line(lab.press(chord))
            edited = [line.get("outcome"), line.get("text"), line.get("cursor")]
            require(edited == expected, f"{chord} gave {edited}, not {expected}.")
    return {"scenario": "editing", "numSteps": len(EDITING_STEPS), "passed": True}


def run_paste_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """A paste of two lines is one edit."""
    clipboard = context.vm.read_guest_clipboard()
    try:
        context.vm.write_guest_clipboard(LONG_PASTE)
        with open_widget_lab(context, "paste") as lab:
            command_v = build_chord_tokens("v", (lab.modifiers.command_key,))
            records = lab.run_until_logged(command_v, "Command+V")
            require({"event": "paste", "text": LONG_PASTE} in records, f"No paste arrived: {records}.")
            edits = [record for record in records if record.get("part") == "line"]
            require(
                [edit.get("text") for edit in edits] == ["first line second line"],
                f"A paste must be one edit: {edits}.",
            )
    finally:
        context.vm.write_guest_clipboard(clipboard)
    return {"scenario": "paste", "passed": True}
```

- [ ] **Step 9: Run them again**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expected: PASS. `test_widget_scenarios_unit.py` has 5 tests.

- [ ] **Step 10: Commit**

```sh
git add rig/iterm2
git commit -m "test(widgets): press every chord, edit and paste in iTerm2"
```

### Task 9: Finish

**Files:**

- Modify: `crates/avandar-tui-widgets/README.md`,
  `crates/avandar-tui-widgets/src/lib.rs`, `docs/widgets.md`,
  `docs/architecture.md`, `docs/terminals.md`
- Delete: `docs/plans/m10-keys.md`

- [ ] **Step 1: Write the docs**

The crate's page. The example is compiled and run as a doc test.

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
It has two modules so far:
```

with:

```markdown
Its modules so far:
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
  and a banner.
```

with:

```markdown
  and a banner.
- `input`: a line of text being typed.
- `command`: keys that match however a terminal reports them, tables that turn
  them into motions, and vim's counts.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown

## License
```

with:

````markdown

## Keys that work everywhere

Terminals report one key in several ways: Ctrl+Shift+R as Ctrl+R, Option+H as
`˙`, a line feed as Enter with Ctrl. A `KeyChord` matches all of them. A table
turns chords into motions, the toolkit's or your own, and a line editor takes
the keys that are left.

```rust
use avandar_tui_widgets::command::{KeyChord, Motion, MotionTable};
use avandar_tui_widgets::input::{LineEditor, LineOutcome};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

// A list below a field: the arrows and Ctrl move, letters are typed.
let next = KeyChord::alt('n');
let keys = MotionTable::typing().with_bindings([(next, Motion::Down(1))]);
let mut field = LineEditor::new();

let ctrl_n = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL);
assert_eq!(keys.motion_for(&ctrl_n), Some(&Motion::Down(1)));

let letter = KeyEvent::from(KeyCode::Char('n'));
assert_eq!(keys.motion_for(&letter), None);
assert_eq!(field.handle_key(&letter), LineOutcome::Edited);
assert_eq!(field.text(), "n");
assert_eq!(next.to_string(), "Alt+N");
```

## License
````

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! modals, a frame and its panels, a status line and a banner.
```

with:

```rust
//! modals, a frame and its panels, a status line and a banner.
//!
//! [`command`] says what a key means: chords, tables of motions, vim's counts,
//! Alt keys and an app's key layers. [`input`] has a line of text being typed.
```

The guide:

Append to `docs/widgets.md`:

```markdown
## Keys and typing

`command` says what a key means, and `input` takes what a person types. No part
of either acts on its own: a table answers with a motion, and whoever asked
moves. `widget_lab` is the program the harness presses these keys in, in every
configuration of [terminals](terminals.md).

### Chords

An app writes a key as a `KeyChord`. Terminals report one key in several ways,
and `matches` accepts them:

| The app writes | It also matches |
| --- | --- |
| A character, `G` | The same character with the Shift bit set |
| Ctrl and a letter | The other case, and the Shift bit. One made with Ctrl and Shift needs both, which only the kitty flags report. |
| Ctrl+J | Enter with Ctrl: the Windows console makes that of the same byte |
| Alt and a letter | Meta and that letter. The case counts, so `alt('H')` is with Shift. |
| Shift and Tab | `BackTab` |

If a table has both chords that a key fits, the exact one runs. A chord's
`Display` is what help text shows: `Ctrl+R`, `Alt+Shift+H`, `Page Down`.

Some chords cannot be used, whatever the table says:

- Ctrl+I, Ctrl+M and Ctrl+[ are Tab, Enter and Esc. Bind those.
- Ctrl+H is Ctrl and Backspace in some terminals, and both ways in others.
- macOS keeps Ctrl with an arrow key for its own spaces.
- Alt+[ and Alt+] begin escape sequences where Alt is sent as Escape.
- xterm.js on macOS sends nothing for Option and a letter, so no command may be
  reachable by Alt alone.

### Tables

`MotionTable<M>` has the app's own motion type or the toolkit's `Motion`. Three
come with the crate:

| Table | For | Keys |
| --- | --- | --- |
| `typing()` | A list below a field | The arrows, Ctrl+P and N, Ctrl+K and J, pages, Ctrl+Home and End, Enter |
| `one_handed()` | A list where letters are free | The arrows, k j h l and w s a d in both cases, g and G, digits, Space, Enter, Backspace |
| `vim()` | Text | vim's motions, without operators |

- `with_bindings` adds or replaces, and `without` takes out.
- `with_press_only` names motions that a held key runs once. The built-in tables
  do it for `Open` and `Numbered`, so a held Enter does not answer the next
  question too. `is_repeat_to_drop` says that such a repeat is nobody's key.
- `with_option_glyphs` lets a table's Alt chords answer to what macOS types for
  Option. Only for a table used where no text is typed.
- Esc is in no table. What it leaves is for the part or the app to say.

`VimGrammar` reads counts and `gg` in front of a table. An editor puts operators
on top of it: it looks at a key first, takes the count with `take_count`, and
gives the next `Moved` motion to its operator. `Ignored` drops the operator.

### Alt keys

`decode_alt_key` reads both forms: the modifier, and the character the US layout
of macOS types for Option and that key, which iTerm2 sends by default.
`is_from_chord` tells them apart, because a character may also be meant as text.
Other layouts type other characters. An app that relies on Alt says in its docs
that iTerm2's `Option Key Sends: Esc+` works for every layout.

### Layers

`find_key_layer` takes an app's layers from the top down and answers whose key it
is. A chord that must always work stands above the modal, and a modal claims
every key, so nothing it does not use reaches the pane below it. The order is one
list that a test reads as a table.

### The line editor

`LineEditor` is one line with a cursor. Every field of the crate is built on it.

| Key | Does |
| --- | --- |
| Backspace, Delete | Deletes one cluster |
| Ctrl+W, Alt+Backspace, Ctrl+Backspace | Deletes the word before the cursor |
| Ctrl+U, Ctrl+K | Deletes to the start, to the end |
| Left, Right, Ctrl+B, Ctrl+F | One cluster |
| Ctrl+Left, Ctrl+Right, Alt+Left, Alt+Right, Alt+B, Alt+F | One word |
| Home, End, Ctrl+A, Ctrl+E | The start, the end |

- Ctrl+W is the word key to name in help text. The other two are the same key as
  another one in some terminals.
- A word is a run of clusters that are not spaces.
- Deleting in an empty line is `Ignored`, so a filter can close on Backspace.
- AltGr types: Windows reports it as Ctrl and Alt.
- A paste becomes one line, with a space for each line break.
- `text` is what was typed. `view` is what to draw in a number of cells, as
  portable text, or as one mask character per cluster.
- `max_clusters` stops typing and pasting. Text the app sets is kept whole.
```

The architecture page:

In `docs/architecture.md`, replace:

```markdown
| `unicode-segmentation` | Grapheme clusters, the unit of measuring and wrapping. |
```

with:

```markdown
| `unicode-segmentation` | Grapheme clusters, the unit of measuring, wrapping and editing. |
```

In `docs/architecture.md`, replace:

```markdown
| `layout` | Rectangles, splits, tabs, modals, frames, the status line and the banner |
```

with:

```markdown
| `layout` | Rectangles, splits, tabs, modals, frames, the status line and the banner |
| `input` | A line of text being typed |
| `command` | Chords and motions, vim's counts, Alt keys, an app's key layers |
```

In `docs/architecture.md`, replace:

```markdown
`tests/measured_glyphs.rs` compares them.
```

with:

```markdown
`tests/measured_glyphs.rs` compares them.

`command` and `input` are the crate's keyboard. `command/motion/chord.rs` brings
a key to one form, when a chord is made and when a key is pressed, so what
terminals do differently is known in that file alone. Tables, the vim grammar and
the line editor build on it, and none of them acts on a key.
`examples/widget_lab.rs` logs what they answer, and the harness presses real keys
in it. The terminal crate is a development dependency for that program only.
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

Expected: no warning and no failure. `rig-checks` passes too: it fails when a
script, a workflow or the `justfile` names a laboratory. Fix what they report,
then run all of them again.

- [ ] **Step 3: Run the terminal layers**

Layers 3 and 4, on macOS and in the Linux container:

```sh
just xterm widget_lab
just xterm-tmux stock widget_lab
just xterm-tmux full widget_lab
just linux ./rig/xterm/run.sh widget_lab
just linux ./rig/xterm/run-tmux.sh stock widget_lab
just linux ./rig/xterm/run-tmux.sh full widget_lab
```

Expected: PASS. In the container each value of `alt-keys` is a letter with
`is_from_chord` true.

Layer 5, on a machine with Orca running:

```sh
just orca widget_lab
just orca --tmux stock widget_lab
just orca --tmux full widget_lab
```

Expected: PASS for `motions`, `arrivals` and `paste`.

Layer 6, on the machine that has the virtual machine:

```sh
just iterm2 widget_lab
just iterm2 widget_lab --tmux stock
just iterm2 widget_lab --tmux full
just iterm2 widget_lab --tmux cc-stock
just iterm2 widget_lab --tmux cc-full
```

Expected: PASS for all eight scenarios. Keep the reports: the next step reads
them.

Layer 7 is CI, in Step 6. It runs `all` of this laboratory on the three
platforms, alone and in both tmux configurations where there is tmux.

- [ ] **Step 4: Record what was measured**

Four cells are filled from the reports of `just iterm2 widget_lab`, without
tmux:

| Placeholder | Field of the report |
| --- | --- |
| `{u}` | The character in `dead-keys`, `arrivals.u.code` |
| `{e}` | The character in `dead-keys`, `arrivals.e.code` |
| `{alt-backspace}` | `arrivals`, `arrivals["Alt+Backspace"]`: the key, then its modifiers |
| `{ctrl-backspace}` | `arrivals`, `arrivals["Ctrl+Backspace"]`, the same way |

The Windows cells are what the scenario `arrivals` asserts there. They stand
once CI passes.

In `docs/terminals.md`, before:

```markdown
| Kitty keyboard protocol | Yes (`?u`, `>1u`, `<u`) | Yes in Orca (`?u`, `>1u`, `<u`); not answered in standalone browser `xterm.js` | Not answered across ConPTY |
```

add:

```markdown
| Dead keys alone: `Option+U`, `Option+E` | `{u}` and `{e}` at once, before another key is pressed (`Option = Normal`); `Esc` + letter with `Esc+` | macOS sends nothing; Linux sends `alt=true` | Sends `alt=true` |
| `Backspace`, `Ctrl+H`, `Ctrl+J` | `Backspace` arrives as itself, `Ctrl+H` and `Ctrl+J` as the letter with `ctrl=true`. `Alt+Backspace` arrives as `{alt-backspace}` and `Ctrl+Backspace` as `{ctrl-backspace}`, which depend on iTerm2's key mappings | `Backspace` and `Ctrl+J` the same. `Ctrl+H` and `Ctrl+Backspace` are one byte and both arrive as `h` with `ctrl=true`; `Alt+Backspace` arrives with `alt=true` | The console makes keys of the bytes: `Ctrl+H` and `Ctrl+Backspace` both arrive as `Backspace` with `ctrl=true`, and `Ctrl+J` as `Enter` with `ctrl=true`; `Alt+Backspace` arrives with `alt=true` |
```

If a report of another configuration differs from the one without tmux, the
tmux table gets a row that says how.

- [ ] **Step 5: Delete this plan and commit**

```sh
git rm docs/plans/m10-keys.md
git add README.md docs crates/avandar-tui-widgets
git commit -m "docs(widgets): describe keys, tables and the line editor"
```

- [ ] **Step 6: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows.

If `arrivals` fails on Windows, the message has the key and what arrived. That
is the measurement: put it in `ARRIVALS.windows` in
`rig/xterm/src/labs/widget_lab/expected.mjs` and in the row of
`docs/terminals.md`, and push again. Two answers would need more than that.
Ctrl+J must still be `Down(1)` in `typing`, which the scenario `motions`
checks, and Backspace alone must delete one character.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.
