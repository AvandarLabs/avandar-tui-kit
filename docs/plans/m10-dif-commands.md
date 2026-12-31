# `m10-dif-commands` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** dif's palette, shortcut table, help window, status line, vim motions
and order of keys come from the toolkit's `command` family, and one test presses
every key dif names.

**Architecture:** `commands.rs` lists what a person can ask for by name, and
`shortcuts.rs` every key and gesture. Palette, help window and status line are
made from the two. `keys.rs` holds the chords and asks `find_key_layer` for the
topmost part of dif that takes a key. `overlays.rs` places and frames the two
windows.

**Tech Stack:** Rust edition 2024, `avandar-tui-kit` with the features dif has
and from the commit it has.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M10](../specs/roadmap.md#m10-widgets-layout-and-command),
[the adoption](../specs/avandar-tui-widgets.md#dif),
[which layer a key belongs to](../specs/avandar-tui-widgets.md#which-layer-a-key-belongs-to),
[the catalog](../specs/avandar-tui-widgets.md#the-command-catalog),
[the palette](../specs/avandar-tui-widgets.md#the-command-palette),
[shortcuts](../specs/avandar-tui-widgets.md#shortcuts) and
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-commands`. While the pull
request of `m9a-dif-documents` is open, start from its branch instead, and
rebase when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m10-command`, in the toolkit commit dif has | `git clone --quiet https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && git -C "$TOOLKIT" checkout --quiet "$(grep -m 1 -oE '[0-9a-f]{40}' apps/difit-wrapper/Cargo.toml)" && grep -rn 'pub struct HelpState' "$TOOLKIT/crates/avandar-tui-widgets/src/command"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | One line |
| `m9a-dif-documents` | `grep -rn 'fn apply_guide_motion' apps/difit-wrapper/src/tui/app/scroll.rs` | One line |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 646 tests |

Tests that run a program in a pane start `$SHELL -ic` and wait up to 10 seconds.
A slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
the tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures | Read `$TOOLKIT/crates/avandar-tui-widgets/src/command/mod.rs` and the files it names | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| `MotionTable::vim()` has no `d`, `u` or `o` of its own, and `Ctrl+D` and `Ctrl+U` | `$TOOLKIT/crates/avandar-tui-widgets/src/command/motion/tables.rs` | Bind only what is missing |
| The dif files have the shape `m9a-dif-documents` left | Every edit below finds its text once | Apply the edit by its meaning |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::command
pub struct CatalogEntry<C, R = ()> { pub command: C, pub label: &'static str, pub requirement: Option<R> }
impl<C: Clone + PartialEq, R> Catalog<C, R> {
    pub const fn new(entries: &'static [CatalogEntry<C, R>]) -> Self;
    pub fn to_palette_rows(
        &self,
        shortcuts: &ShortcutTable<C>,
        to_label: impl FnMut(&CatalogEntry<C, R>) -> Option<String>,
    ) -> Vec<PaletteRow<C>>;
}
pub enum PaletteOutcome<A> { Ignored, Consumed, Chosen(A), Cancelled }
impl PaletteSettings {
    pub fn with_no_match(self, no_match: impl Into<String>) -> Self;
    pub fn with_list(self, list: ListSettings) -> Self;
}
impl ListSettings {
    pub const fn with_marker(self, marker: &'static str) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
}
impl<A: Clone> PaletteState<A> {
    pub fn new(title: impl Into<String>, rows: Vec<PaletteRow<A>>) -> Self;
    pub fn with_settings(self, settings: PaletteSettings) -> Self;
    pub fn title(&self) -> &str;
    pub fn query(&self) -> &str;
    pub fn handle_key(&mut self, key: &KeyEvent) -> PaletteOutcome<A>;
    pub fn handle_paste(&mut self, text: &str) -> PaletteOutcome<A>;
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}

pub enum ShortcutKeys { Chords(&'static [KeyChord]), Text(&'static str) }
pub enum ShortcutCommands<C: 'static> { Runs(&'static [C]), None(&'static str) }
pub struct Shortcut<C: 'static> {
    pub keys: ShortcutKeys,
    pub label: &'static str,
    pub description: &'static str,
    pub group: &'static str,
    pub is_in_footer: bool,
    pub commands: ShortcutCommands<C>,
}
impl<C: Clone + PartialEq> ShortcutTable<C> {
    pub const fn new(rows: &'static [Shortcut<C>]) -> Self;
    pub fn footer_line(&self, width: u16, pinned: &Line<'_>, theme: &Theme) -> Line<'static>;
}
pub enum HelpOutcome { Ignored, Consumed, Closed }
impl HelpState {
    pub fn from_shortcuts<C: Clone + PartialEq>(table: &ShortcutTable<C>) -> Self;
    pub fn with_closing_chords(self, chords: Vec<KeyChord>) -> Self;
    pub fn handle_key(&mut self, key: &KeyEvent) -> HelpOutcome;
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
pub fn find_parity_problems<C: Clone + PartialEq, R>(
    catalog: &Catalog<C, R>,
    shortcuts: &ShortcutTable<C>,
    command_for: impl Fn(&KeyEvent) -> Option<C>,
) -> Vec<ParityProblem<C>>;

impl KeyChord {
    pub const fn new(code: KeyCode, modifiers: KeyModifiers) -> Self;
    pub const fn plain(code: KeyCode) -> Self;
    pub const fn character(character: char) -> Self;
    pub const fn ctrl(character: char) -> Self;
    pub const fn alt(character: char) -> Self;
}
impl<M: Clone> MotionTable<M> {
    pub fn new(bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn with_bindings(self, bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn motion_for(&self, key: &KeyEvent) -> Option<&M>;
}
impl MotionTable<Motion> { pub fn vim() -> Self; }
pub enum VimOutcome { Ignored, Pending, Moved(Motion) }
impl VimGrammar {
    pub fn with_table(table: MotionTable<Motion>) -> Self;
    pub fn handle_key(&mut self, key: &KeyEvent) -> VimOutcome;
    pub fn clear(&mut self);
}
pub struct KeyLayer<'a, L> { pub id: L, pub claim: KeyClaim<'a> }
pub enum KeyClaim<'a> { Closed, AllKeys, Keys(&'a dyn Fn(&KeyEvent) -> bool) }
impl KeyClaim<'_> { pub const fn when_open(is_open: bool) -> Self; }
pub fn find_key_layer<L: Copy>(key: &KeyEvent, layers: &[KeyLayer<'_, L>]) -> Option<L>;
// avandar_tui_kit::widgets::layout and ::style::fit
pub fn inset_rect(area: Rect, horizontal: u16, vertical: u16) -> Rect;
pub fn join_to_width(left: &Line<'_>, right: &Line<'_>, width: u16) -> Line<'static>;
```

### Produces

```rust
// src/tui/commands.rs
pub enum Command {
    RefreshDiff, RegenerateGuide, OpenInBrowser, NewLlmSession, ResyncGithub, CritiqueDiff, SelectText,
}
pub const COMMANDS: Catalog<Command>;
pub fn create_palette() -> PaletteState<Command>;
// src/tui/shortcuts.rs
pub const SHORTCUTS: ShortcutTable<Command>;
pub fn create_help() -> HelpState;
pub fn help_hint(theme: &Theme) -> Line<'static>;
// src/tui/overlays.rs
pub fn draw_palette(f: &mut Frame, palette: &mut PaletteState<Command>, theme: &Theme);
pub fn draw_help(f: &mut Frame, help: &mut HelpState, theme: &Theme);
// src/tui/keys.rs, for the event loop, the startup and the tests
pub(super) fn handle_key(app: &mut App, key: &KeyEvent);
pub(super) fn create_document_grammar() -> VimGrammar;
// src/tui/app
pub struct App {
    pub palette: Option<PaletteState<Command>>, // the toolkit's
    pub help: Option<HelpState>, // was `help_open`
    pub vim: VimGrammar,
    /* and what it had */
}
impl App {
    pub fn run_command(&mut self, command: Command);
    pub fn open_help(&mut self);
    pub fn close_help(&mut self);
    pub fn move_as_in_vim(&mut self, key: &KeyEvent);
}
```

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/tui/commands.rs` | Create | The commands, and the palette over them |
| `src/tui/shortcuts.rs` | Change, all of it | Every key and gesture, the help window, and the hint beside the status line |
| `src/tui/overlays.rs` | Create | Where the palette and the help window are, and their frame |
| `src/tui/palette.rs`, `src/tui/draw_palette.rs`, `src/tui/draw_help.rs` | Delete | The toolkit filters, moves and draws |
| `src/tui/keys.rs`, `src/tui/keys_tests.rs` | Create | The layers of keys, the chords, and the parity test |
| `src/tui/vim.rs` | Delete | The toolkit reads counts and `gg` |
| `src/tui/event_loop.rs` | Change | The loop, the mouse and pastes. What a key does moves to `keys.rs`. |
| `src/tui/draw.rs` | Change | The status line from the table, the two windows, and the keys in the titles and hints as the table spells them |
| `src/tui/app/mod.rs`, `app/scroll.rs`, `app/select.rs`, `src/tui/mod.rs`, `src/tui/startup/mod.rs` | Change | The state of the two windows, the commands, and vim's motions |
| `src/tui/app/command_tests.rs` | Create | The palette, the help window and the status line, by key and screen |
| `src/tui/app/document_key_tests.rs` | Create | The keys of the two documents, and the ones that do nothing there |
| `src/tui/app/color_tests.rs`, `app/document_tests.rs`, `app/pane_tests.rs`, `app/select_tests.rs`, `app/typing_tests.rs` | Change | The new names, the spelling of a key, and Ctrl+Alt+P for the agent |
| `AGENTS.md`, `docs/architecture.md`, `docs/config.md`, `docs/features.md`, `docs/keybindings.md`, `docs/testing.md` | Change | The commands, the shortcut table and the order of keys |

What becomes of the tests that go: filtering, numbering, wrapping around, the
cursor in the filter, counts and `gg` are tests of the toolkit. The tests that
named single rows of the shortcut table are one test now, which presses all of
their chords.

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- Every key dif names keeps doing what it does. The palette stays 60 columns
  wide with its rounded border. The help window is as large as its text, within
  the screen.
- A key has one spelling on the whole screen, the one `KeyChord` has: `Ctrl+R`,
  `Alt+H`, `Tab`. `^` is only the key that goes to the start of a row, like `0`.
- A key that does not fit whole is left out: in the status line, in the titles of
  the panes, beside the tabs and beside the address of the review. The names, the
  tabs and the address never give up a cell for a key. Where the agent's title has
  room for one of its two shortcuts, it is `Ctrl+Q quit`: the status line names
  the palette's key as well. So the title is `Claude (Alt+L) · Ctrl+Q quit` at 80
  columns, and `Claude (Alt+L) · Ctrl+P cmds · Ctrl+Q quit` at 100.
- `find_parity_problems` presses the chords of the table. It skips the rows whose
  keys are `ShortcutKeys::Text`: `gg/G`, the wheel, a drag, the clicks and
  `Ctrl+P Select text`. Each of these has a test that does it for real:
  `gg` and `G` in `document_key_tests.rs`, three clicks in `document_tests.rs`,
  the others in `select_tests.rs` and `forward_tests.rs`. A new row of this kind
  needs one too.
- A key with a modifier that no layer names is not the key without it. It goes to
  the focused pane as it is.
- An open window takes every key, so nothing reaches the LLM below it.
- `with_option_glyphs` stays off. A character someone types with Option in the
  LLM pane is text.
- The palette's two commands without a key stay without one.
- `src/tui/modal_layout.rs`, the split, the tab strip and the notice are
  `m10-dif-layout`'s. The start-review question is `m12-dif-confirm`'s.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: The commands and the shortcuts as tables

**Files:** `src/tui/app/command_tests.rs`, `src/tui/app/mod.rs`,
`src/tui/commands.rs`, `src/tui/shortcuts.rs`, `src/tui/overlays.rs`,
`src/tui/palette.rs`, `src/tui/draw_palette.rs`, `src/tui/draw_help.rs`,
`src/tui/mod.rs`, `src/tui/draw.rs`, `src/tui/event_loop.rs`,
`src/tui/app/select.rs`, `src/tui/startup/mod.rs`, `src/tui/app/color_tests.rs`,
`src/tui/app/pane_tests.rs`, `src/tui/app/select_tests.rs`,
`src/tui/app/typing_tests.rs`

- [ ] **Step 1: Write the tests of what a person types and sees**

Create `apps/difit-wrapper/src/tui/app/command_tests.rs`:

```rust
//! The command palette, the help window and the status line as a person uses
//! them: keys in, cells out.

use std::time::Instant;

use avandar_tui_kit::widgets::style::theme::Role;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::buffer::Cell;
use ratatui::layout::Position;
use ratatui::style::Modifier;
use ratatui::{Terminal, backend::TestBackend};
use tempfile::TempDir;

use super::App;
use super::select::tests::fixture;
use crate::agent::AgentKind;
use crate::tui::{draw::draw, event_loop::dispatch_input};

/// dif on a screen of `width` by `height` cells.
struct Person {
    _dir: TempDir,
    app: App,
    terminal: Terminal<TestBackend>,
}

impl Person {
    fn at(width: u16, height: u16) -> Self {
        let (dir, app) = fixture();
        let terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        Self {
            _dir: dir,
            app,
            terminal,
        }
    }

    fn press(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        let key = Event::Key(KeyEvent::new(code, modifiers));
        dispatch_input(&mut self.app, &key, Instant::now(), &mut |_| {
            panic!("no key here copies")
        });
    }

    fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            self.press(KeyCode::Char(character), KeyModifiers::NONE);
        }
    }

    fn open_palette(&mut self) {
        self.press(KeyCode::Char('p'), KeyModifiers::CONTROL);
    }

    fn open_help(&mut self) {
        self.press(KeyCode::Char('s'), KeyModifiers::ALT);
    }

    /// The rows of the screen, each run of blanks as one.
    fn screen(&mut self) -> Vec<String> {
        let app = &mut self.app;
        self.terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = self.terminal.backend().buffer();
        let rows = buffer.area.rows().map(|row| {
            let cells: String = row.positions().map(|at| buffer[at].symbol()).collect();
            cells.split_whitespace().collect::<Vec<_>>().join(" ")
        });
        rows.collect()
    }

    fn shows(&mut self, text: &str) -> bool {
        self.screen().iter().any(|row| row.contains(text))
    }

    /// The screen as one text without borders, so that a text that goes on in
    /// the next row can be found whole.
    fn text(&mut self) -> String {
        let screen = self.screen().join(" ").replace(['│', '┐', '┘'], " ");
        screen.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Where `text` starts on the screen.
    fn find(&mut self, text: &str) -> Option<Position> {
        self.screen();
        let buffer = self.terminal.backend().buffer();
        buffer.area.positions().find(|start| {
            let cells = (start.x..buffer.area.right()).map(|x| buffer[(x, start.y)].symbol());
            cells.collect::<String>().starts_with(text)
        })
    }

    /// The cell where `text` starts on the screen.
    fn cell_of(&mut self, text: &str) -> &Cell {
        let start = self.find(text).unwrap();
        &self.terminal.backend().buffer()[start]
    }
}

#[test]
fn the_palette_numbers_its_commands_and_names_the_keys_that_run_them() {
    let mut person = Person::at(100, 40);
    person.open_palette();
    for row in [
        "1. Refresh diff Ctrl+R │",
        "2. Regenerate diff guide Ctrl+G │",
        "3. Open diff in browser Ctrl+O │",
        "4. New LLM session Ctrl+N │",
        "5. Resync with GitHub Ctrl+S │",
        "6. Critique the diff │",
        "7. Select text │",
    ] {
        assert!(person.shows(row), "{row}\n{:#?}", person.screen());
    }
}

#[test]
fn the_palette_has_a_band_muted_numbers_and_a_blank_row_below_its_filter() {
    let mut person = Person::at(100, 40);
    person.open_palette();
    let filter = person.find("> ").unwrap();
    let first = person.find("1. Refresh diff").unwrap();
    assert_eq!(first.y, filter.y + 2);
    assert_eq!(person.screen()[usize::from(filter.y) + 1], "│ │ │ │");

    let muted = person.app.theme.style(Role::Muted).fg;
    assert_eq!(Some(person.cell_of("2. Regenerate").fg), muted);
    let is_in_band = |cell: &Cell| cell.modifier.contains(Modifier::REVERSED);
    let gap = Position::new(person.find("Ctrl+R │").unwrap().x - 1, first.y);
    for (row, is_highlighted) in [(0, true), (1, false)] {
        for x in [first.x, first.x + 5, gap.x, gap.x + 2] {
            let cell = &person.terminal.backend().buffer()[(x, first.y + row)];
            assert_eq!(is_in_band(cell), is_highlighted, "{x} in row {row}");
        }
    }
}

#[test]
fn the_filter_of_the_palette_is_edited_like_a_line() {
    let mut person = Person::at(100, 40);
    person.open_palette();
    person.type_text("open in difd");
    for (code, modifiers, filter) in [
        (KeyCode::Left, KeyModifiers::NONE, "open in difd"),
        (KeyCode::Char('f'), KeyModifiers::NONE, "open in diffd"),
        (KeyCode::Delete, KeyModifiers::NONE, "open in diff"),
        (KeyCode::Char('w'), KeyModifiers::CONTROL, "open in"),
        (KeyCode::Home, KeyModifiers::NONE, "open in"),
        (KeyCode::Char('x'), KeyModifiers::NONE, "xopen in"),
        (KeyCode::End, KeyModifiers::NONE, "xopen in"),
        (KeyCode::Char('u'), KeyModifiers::CONTROL, ""),
    ] {
        person.press(code, modifiers);
        let row = format!("> {filter}");
        assert!(
            person.shows(row.trim_end()),
            "{code:?} {:#?}",
            person.screen()
        );
    }
    assert!(person.shows("1. Refresh diff"), "no filter is left");
}

#[test]
fn a_line_break_in_a_paste_is_a_space_in_the_filter_and_runs_nothing() {
    let mut person = Person::at(100, 40);
    let difit = person.app.difit.child_pid();
    person.open_palette();
    let paste = Event::Paste("refresh\ndiff\r\n".into());
    dispatch_input(&mut person.app, &paste, Instant::now(), &mut |_| {
        panic!("a paste copies nothing")
    });
    assert!(person.app.palette_open());
    assert!(person.shows("> refresh diff"));
    assert!(person.shows("Refresh diff"));
    assert_eq!(person.app.difit.child_pid(), difit, "nothing was refreshed");
}

#[test]
fn the_palette_keeps_commands_that_have_every_word_typed() {
    let mut person = Person::at(100, 40);
    person.open_palette();
    person.type_text("DIFF open");
    assert!(person.shows("3. Open diff in browser"));
    assert!(!person.shows("1. Refresh diff"));
}

#[test]
fn enter_with_no_command_left_keeps_the_palette_open_with_what_was_typed() {
    let mut person = Person::at(100, 40);
    person.open_palette();
    person.type_text("browserz");
    person.press(KeyCode::Enter, KeyModifiers::NONE);
    assert!(person.shows("> browserz"));

    person.press(KeyCode::Backspace, KeyModifiers::NONE);
    person.press(KeyCode::Enter, KeyModifiers::NONE);
    assert!(
        !person.app.palette_open(),
        "it ran the command that is left"
    );
}

#[test]
fn the_help_window_shows_each_description_whole() {
    let mut person = Person::at(120, 50);
    person.open_help();
    for description in [
        "Scroll the focused view a half-page up / down (works even while the LLM is focused)",
        "Copy the word / the line under the pointer (a line never runs past its pane)",
        "Show all keyboard shortcuts",
    ] {
        assert!(person.shows(description), "{:#?}", person.screen());
    }
}

#[test]
fn the_help_window_wraps_descriptions_and_scrolls_to_the_end_of_the_last_one() {
    for (width, height) in [(80, 24), (44, 14)] {
        let mut person = Person::at(width, height);
        person.open_help();
        let first = "Focus the left diff view / the right LLM pane";
        let last = "Show all keyboard shortcuts (this modal)";
        assert!(person.text().contains(first), "{:#?}", person.screen());
        assert!(!person.text().contains(last));

        let mut num_steps = 0;
        while !person.text().contains(last) {
            person.press(KeyCode::Down, KeyModifiers::NONE);
            num_steps += 1;
            assert!(num_steps < 200, "{:#?}", person.screen());
        }

        assert!(!person.text().contains(first));
        let window = person.find("╭ Keyboard shortcuts").unwrap();
        let end = person.find("╰").unwrap();
        assert!(end.y - window.y <= height, "the frame is on the screen");
        person.press(KeyCode::Home, KeyModifiers::NONE);
        assert!(person.text().contains(first));
    }
}

#[test]
fn the_help_window_is_no_wider_than_its_text() {
    let mut person = Person::at(200, 60);
    person.open_help();
    let window = person.find("╭ Keyboard shortcuts").unwrap();
    let longest =
        "Scroll the focused view a half-page up / down (works even while the LLM is focused)";
    let end = person.find(longest).unwrap().x + u16::try_from(longest.len()).unwrap();
    assert_eq!(
        person.terminal.backend().buffer()[(end + 1, window.y)].symbol(),
        "╮"
    );
}

#[test]
fn the_help_window_closes_on_the_key_that_opened_it_and_on_esc_and_ctrl_c() {
    for (code, modifiers) in [
        (KeyCode::Char('s'), KeyModifiers::ALT),
        (KeyCode::Char('S'), KeyModifiers::ALT),
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Char('c'), KeyModifiers::CONTROL),
    ] {
        let mut person = Person::at(80, 24);
        person.open_help();
        person.type_text("q");
        assert!(person.app.modal_open(), "other keys do not close it");
        person.press(code, modifiers);
        assert!(!person.app.modal_open(), "{code:?}");
    }
}

#[test]
fn the_status_line_leaves_out_a_shortcut_that_does_not_fit_whole() {
    let first = "Alt+U/Alt+D scroll Alt+K/Alt+J line Ctrl+P palette";
    for (width, shortcuts) in [
        (85, format!("{first} Ctrl+G guide Alt+S shortcuts")),
        (84, format!("{first} Alt+S shortcuts")),
        (80, format!("{first} Alt+S shortcuts")),
        (37, "Alt+U/Alt+D scroll Alt+S shortcuts".into()),
        (36, "Alt+S shortcuts".into()),
    ] {
        let mut person = Person::at(width, 24);
        let status_line = person.screen().pop().unwrap();
        assert_eq!(status_line, shortcuts, "on {width} columns");
    }
}

#[test]
fn every_key_on_the_panes_is_spelled_as_in_the_help_window() {
    let mut person = Person::at(100, 24);
    person.app.open_url = Some("http://127.0.0.1:4675/".into());
    for text in [
        "┌ difit · . · :0 (Alt+H) ─",
        "┌ Claude (Alt+L) · Ctrl+P cmds · Ctrl+Q quit ─",
        "review · http://127.0.0.1:4675/ (Ctrl+O open)",
        "Diff guide (Tab)",
    ] {
        assert!(person.shows(text), "{text}\n{:#?}", person.screen());
    }
    assert!(person.screen().iter().all(|row| !row.contains('^')));
}

#[test]
fn the_title_of_the_agent_leaves_out_a_key_that_does_not_fit_whole() {
    for agent_kind in [AgentKind::Claude, AgentKind::Codex] {
        let agent = agent_kind.label();
        for (width, keys) in [
            (100, "(Alt+L) · Ctrl+P cmds · Ctrl+Q quit ─"),
            (80, "(Alt+L) · Ctrl+Q quit ─"),
            (60, "(Alt+L) ─"),
            (38, "(Alt+L) ─"),
            (32, "─"),
        ] {
            let mut person = Person::at(width, 24);
            person.app.agent_kind = agent_kind;
            let title = format!("┌ {agent} {keys}");
            assert!(person.shows(&title), "{title}\n{:#?}", person.screen());
        }
    }
}

#[test]
fn the_left_pane_has_its_hints_only_where_they_fit_whole() {
    for (width, text, hint) in [
        (100, "┌ difit · @ feat/a-long-branch · :0", " (Alt+H) ─"),
        (80, "┌ difit · @ feat/a-long-branch · :0", " ─"),
        (100, "review · http://127.0.0.1:4675/", " (Ctrl+O open)│"),
        (98, "review · http://127.0.0.1:4675/", " ││"),
        (80, "review · http://127.0.0.1:4675/", " ││"),
        (94, "Test plan · Diff guide", " (Tab)│"),
        (92, "Test plan · Diff guide", " ││"),
    ] {
        let mut person = Person::at(width, 24);
        person.app.comparison_label = "@ feat/a-long-branch".into();
        person.app.open_url = Some("http://127.0.0.1:4675/".into());
        let row = format!("{text}{hint}");
        assert!(person.shows(&row), "{width}: {row}\n{:#?}", person.screen());
    }
}
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
#[cfg(test)]
mod command_tests;

#[cfg(test)]
```

The titles, the address of the review and the text of an ended session name keys
as well. The tests in `draw.rs` still call its functions as they are now.

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
            " Claude (alt+l) · ^P cmds · ^Q quit "
```

with:

```rust
            " Claude (Alt+L) · Ctrl+P cmds · Ctrl+Q quit "
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
            " Codex (alt+l) · ^P cmds · ^Q quit "
```

with:

```rust
            " Codex (Alt+L) · Ctrl+P cmds · Ctrl+Q quit "
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        assert_eq!(text, " review · http://127.0.0.1:4675/   (^O open)");
```

with:

```rust
        assert_eq!(text, " review · http://127.0.0.1:4675/   (Ctrl+O open)");
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
    assert!(ended.contains("  Press ^Q to quit dif."), "{ended}");
```

with:

```rust
    assert!(ended.contains("  Press Ctrl+Q to quit dif."), "{ended}");
```

- [ ] **Step 2: Run the tests**

Run:

```sh
cargo test --lib -- command_tests tui::draw review_surface
```

Expected: FAIL. Of the 14 command tests 13 fail. For example, `DIFF open` leaves
no command, a pasted line break is lost, and the last line of the help window is
never reached. The one about closing the help window passes: what closes it
stays. In `draw.rs` two fail, and in `pane_tests.rs` two, all at `^Q` or `^O`.

- [ ] **Step 3: List the commands**

Create `apps/difit-wrapper/src/tui/commands.rs`:

```rust
//! What a person can have dif do by name: the commands of the palette.
//!
//! [`COMMANDS`] is the one list of them. The palette shows it in this order,
//! and takes the keys beside each name from [`SHORTCUTS`].

use avandar_tui_kit::widgets::command::{Catalog, CatalogEntry, PaletteSettings, PaletteState};

use super::shortcuts::SHORTCUTS;

/// One thing a person can ask for. `App::run_command` does it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    /// Relaunch the difit server with the same comparison, port and comments.
    RefreshDiff,
    /// Ask the LLM to write the diff guide again. dif does not write it itself.
    RegenerateGuide,
    /// Open the review in the default browser, without restarting anything.
    OpenInBrowser,
    /// End the LLM session and start a new one that gets the review prompt.
    /// Unlike typing `/new`, this does not wait for the LLM to be done.
    NewLlmSession,
    /// Pull the branch's pull request now, as the browser's Sync button does.
    ResyncGithub,
    /// Ask the LLM to critique the diff.
    CritiqueDiff,
    /// Start keyboard selection in the focused pane.
    SelectText,
}

/// Every command, in the order the palette numbers them.
pub const COMMANDS: Catalog<Command> = Catalog::new(&[
    entry(Command::RefreshDiff, "Refresh diff"),
    entry(Command::RegenerateGuide, "Regenerate diff guide"),
    entry(Command::OpenInBrowser, "Open diff in browser"),
    entry(Command::NewLlmSession, "New LLM session"),
    entry(Command::ResyncGithub, "Resync with GitHub"),
    entry(Command::CritiqueDiff, "Critique the diff"),
    entry(Command::SelectText, "Select text"),
]);

const fn entry(command: Command, label: &'static str) -> CatalogEntry<Command> {
    CatalogEntry {
        command,
        label,
        requirement: None,
    }
}

/// The palette as it opens: every command, and nothing typed.
#[must_use]
pub fn create_palette() -> PaletteState<Command> {
    let rows = COMMANDS.to_palette_rows(&SHORTCUTS, |entry| Some(entry.label.to_owned()));
    let settings = PaletteSettings::default().with_no_match("no matches");
    let list = settings.list.clone();
    let hint = "↑↓ navigate  Enter run  Esc close";
    PaletteState::new("Command palette", rows)
        .with_settings(settings.with_list(list.with_marker("▎ ").with_hint(hint)))
}
```

- [ ] **Step 4: List the keys and gestures**

Replace all of `apps/difit-wrapper/src/tui/shortcuts.rs` with:

```rust
//! dif's keys and mouse gestures as one table, for a person to read.
//!
//! The status line shows the rows that are `in_footer`, and the help window
//! (`Alt+S`) shows them all. What a key does is decided in `event_loop`.

use avandar_tui_kit::widgets::command::{
    HelpState, KeyChord, Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable,
};
use avandar_tui_kit::widgets::style::theme::{Role, Theme};
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::text::{Line, Span};

use super::commands::Command;

use ShortcutCommands::Runs;
use ShortcutKeys::{Chords, Text};

const FOCUS: &str = "Focus & scroll";
const COMMANDS: &str = "Commands";
const MAIN_VIEW: &str = "Main (diff) view";
const DOCUMENTS: &str = "Diff guide (vim pager)";
const GLOBAL: &str = "Global";

const MOVES: ShortcutCommands<Command> = ShortcutCommands::None("it only moves in a pane");
const MOUSE: ShortcutCommands<Command> = ShortcutCommands::None("it is no key");
const FRAME: ShortcutCommands<Command> = ShortcutCommands::None("it is about dif itself");

/// The key that opens the help window.
pub(super) const HELP: KeyChord = KeyChord::alt('s');

/// Every shortcut, once. The groups are listed in the order they first appear,
/// and the status line leaves out what has no room, from the right.
pub const SHORTCUTS: ShortcutTable<Command> = ShortcutTable::new(&[
    row(
        FOCUS,
        Chords(&[KeyChord::alt('h'), KeyChord::alt('l')]),
        MOVES,
        "focus",
        "Focus the left diff view / the right LLM pane",
    ),
    in_footer(row(
        FOCUS,
        Chords(&[KeyChord::alt('u'), KeyChord::alt('d')]),
        MOVES,
        "scroll",
        "Scroll the focused view a half-page up / down (works even while the LLM is focused)",
    )),
    in_footer(row(
        FOCUS,
        Chords(&[KeyChord::alt('k'), KeyChord::alt('j')]),
        MOVES,
        "line",
        "Scroll the focused view one line up / down (works even while the LLM is focused)",
    )),
    row(
        FOCUS,
        Text("Wheel"),
        MOUSE,
        "scroll",
        "Scroll under the pointer or send to the agent",
    ),
    row(
        FOCUS,
        Text("Drag"),
        MOUSE,
        "copy",
        "Drag to copy. Shift/Alt overrides agent capture",
    ),
    row(
        FOCUS,
        Text("2× / 3× click"),
        MOUSE,
        "word",
        "Copy the word / the line under the pointer (a line never runs past its pane)",
    ),
    row(
        FOCUS,
        Text("Ctrl+P Select text"),
        ShortcutCommands::None("it is a row of the palette, not a key"),
        "select text",
        "Arrows move, v/W/V select, y copy, Esc cancel",
    ),
    in_footer(row(
        COMMANDS,
        Chords(&[KeyChord::ctrl('p')]),
        FRAME,
        "palette",
        "Open the command palette",
    )),
    in_footer(row(
        COMMANDS,
        Chords(&[KeyChord::ctrl('g')]),
        Runs(&[Command::RegenerateGuide]),
        "guide",
        "Regenerate the diff guide (ask the LLM)",
    )),
    in_footer(row(
        COMMANDS,
        Chords(&[KeyChord::ctrl('o')]),
        Runs(&[Command::OpenInBrowser]),
        "browser",
        "Open the review in the browser web shell",
    )),
    in_footer(row(
        COMMANDS,
        Chords(&[KeyChord::ctrl('r')]),
        Runs(&[Command::RefreshDiff]),
        "refresh",
        "Refresh the diff",
    )),
    row(
        COMMANDS,
        Chords(&[KeyChord::ctrl('s')]),
        Runs(&[Command::ResyncGithub]),
        "resync",
        "Resync with GitHub: pull new PR comments and commits now",
    ),
    row(
        COMMANDS,
        Chords(&[KeyChord::ctrl('n')]),
        Runs(&[Command::NewLlmSession]),
        "new session",
        "Start a fresh LLM session (auto-submits the review prompt)",
    ),
    in_footer(row(
        COMMANDS,
        Chords(&[KeyChord::ctrl('q')]),
        FRAME,
        "quit",
        "Quit dif (tears down difit, LLM, and the poller)",
    )),
    in_footer(row(
        MAIN_VIEW,
        Chords(&[
            KeyChord::plain(KeyCode::Tab),
            KeyChord::new(KeyCode::Tab, KeyModifiers::SHIFT),
        ]),
        MOVES,
        "view",
        "Cycle the main view (Logs ↔ Diff guide)",
    )),
    row(
        MAIN_VIEW,
        Chords(&[KeyChord::plain(KeyCode::Up), KeyChord::plain(KeyCode::Down)]),
        MOVES,
        "scroll",
        "Scroll the active view 3 rows",
    ),
    row(
        MAIN_VIEW,
        Chords(&[
            KeyChord::plain(KeyCode::PageUp),
            KeyChord::plain(KeyCode::PageDown),
        ]),
        MOVES,
        "page",
        "Scroll the active view a page",
    ),
    row(
        DOCUMENTS,
        Chords(&[KeyChord::character('j'), KeyChord::character('k')]),
        MOVES,
        "line",
        "Move the cursor down / up a line (accepts a count, e.g. 3j)",
    ),
    row(
        DOCUMENTS,
        Chords(&[KeyChord::character('h'), KeyChord::character('l')]),
        MOVES,
        "col",
        "Move the cursor left / right a column",
    ),
    row(
        DOCUMENTS,
        Chords(&[KeyChord::character('w'), KeyChord::character('b')]),
        MOVES,
        "word",
        "Move the cursor forward / back a word",
    ),
    row(
        DOCUMENTS,
        Chords(&[KeyChord::character('d'), KeyChord::character('u')]),
        MOVES,
        "½-page",
        "Scroll the guide down / up a half-page",
    ),
    row(
        DOCUMENTS,
        Text("gg/G"),
        MOVES,
        "ends",
        "Jump to the top / bottom of the guide",
    ),
    row(
        DOCUMENTS,
        Chords(&[KeyChord::character('o')]),
        MOVES,
        "open",
        "Open the file path or URL under the cursor",
    ),
    row(
        GLOBAL,
        Chords(&[HELP]),
        FRAME,
        "shortcuts",
        "Show all keyboard shortcuts (this modal)",
    ),
]);

const fn row(
    group: &'static str,
    keys: ShortcutKeys,
    commands: ShortcutCommands<Command>,
    label: &'static str,
    description: &'static str,
) -> Shortcut<Command> {
    Shortcut {
        keys,
        label,
        description,
        group,
        is_in_footer: false,
        commands,
    }
}

const fn in_footer(shortcut: Shortcut<Command>) -> Shortcut<Command> {
    Shortcut {
        is_in_footer: true,
        ..shortcut
    }
}

/// The help window as it opens, at the first shortcut.
#[must_use]
pub fn create_help() -> HelpState {
    HelpState::from_shortcuts(&SHORTCUTS).with_closing_chords(vec![HELP, KeyChord::alt('S')])
}

/// How to open the help window, for the right end of the status line.
#[must_use]
pub fn help_hint(theme: &Theme) -> Line<'static> {
    Line::from(vec![
        Span::styled(HELP.to_string(), theme.style(Role::Accent)),
        Span::styled(" shortcuts", theme.style(Role::Muted)),
    ])
}
```

- [ ] **Step 5: Place the palette and the help window**

Create `apps/difit-wrapper/src/tui/overlays.rs`:

```rust
//! The two windows a person opens over the panes: the command palette and the
//! keyboard shortcuts. The toolkit lists what is in them, and this module
//! places and frames them.

use avandar_tui_kit::widgets::command::{HelpState, PaletteState};
use avandar_tui_kit::widgets::layout::inset_rect;
use avandar_tui_kit::widgets::style::theme::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear};

use super::commands::Command;
use super::modal_layout::centered_rect;

/// How wide the palette is where there is room.
const PALETTE_WIDTH: u16 = 60;
/// The blank columns between a window's border and what is in it.
const GUTTER: u16 = 1;

/// Draw the command palette over the panes, with the cursor in its filter.
pub fn draw_palette(f: &mut Frame, palette: &mut PaletteState<Command>, theme: &Theme) {
    let height = palette.wanted_size(f.area().as_size()).height;
    let title = Line::styled(palette.title().to_owned(), theme.style(Role::Heading));
    let inside = draw_window(f, title, Size::new(PALETTE_WIDTH, height), theme);
    f.render_widget(palette.to_widget_mut(theme), inside);
    if let Some(position) = palette.cursor_position(inside) {
        f.set_cursor_position(position);
    }
}

/// Draw the keyboard shortcuts over the panes, as much of them as fits.
pub fn draw_help(f: &mut Frame, help: &mut HelpState, theme: &Theme) {
    let wanted = help.wanted_size(inset_rect(f.area(), GUTTER, 0).as_size());
    let title = Line::from(vec![
        Span::styled("Keyboard shortcuts", theme.style(Role::Heading)),
        Span::styled("  ·  Esc to close", theme.style(Role::Muted)),
    ]);
    let size = Size::new(wanted.width + 2 * GUTTER, wanted.height);
    let inside = draw_window(f, title, size, theme);
    f.render_widget(help.to_widget_mut(theme), inside);
}

/// Draw an empty window of `size` in the middle of the screen, and return the
/// area for what is in it.
fn draw_window(f: &mut Frame, title: Line<'static>, size: Size, theme: &Theme) -> Rect {
    let window = centered_rect(size.width, size.height, f.area());
    let mut spans = vec![Span::raw(" ")];
    spans.extend(title);
    spans.push(Span::raw(" "));
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .title(Line::from(spans));
    let inside = inset_rect(block.inner(window), GUTTER, 0);
    f.render_widget(Clear, window);
    f.render_widget(block, window);
    inside
}
```

Delete `apps/difit-wrapper/src/tui/palette.rs`.

Delete `apps/difit-wrapper/src/tui/draw_palette.rs`.

Delete `apps/difit-wrapper/src/tui/draw_help.rs`.

In `apps/difit-wrapper/src/tui/mod.rs`, replace:

```rust
pub mod draw;
pub mod draw_help;
pub mod draw_palette;
```

with:

```rust
pub mod commands;
pub mod draw;
```

In `apps/difit-wrapper/src/tui/mod.rs`, replace:

```rust
pub mod palette;
```

with:

```rust
pub mod overlays;
```

- [ ] **Step 6: Draw them, make the status line from the table, and spell keys as it does, whole or not at all**

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use avandar_tui_kit::pty::{Pane, PaneView, PaneViewState};
```

with:

```rust
use avandar_tui_kit::pty::{Pane, PaneView, PaneViewState};
use avandar_tui_kit::widgets::layout::inset_rect;
use avandar_tui_kit::widgets::style::fit::join_to_width;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Modifier;
```

with:

```rust
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use super::shortcuts::{self, Group};
```

with:

```rust
use super::overlays::{draw_help, draw_palette};
use super::shortcuts::{SHORTCUTS, help_hint};
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
const SESSION_ENDED: &str = "\n  The LLM session has ended.\n  Press ^Q to quit dif.";
```

with:

```rust
const SESSION_ENDED: &str = "\n  The LLM session has ended.\n  Press Ctrl+Q to quit dif.";
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    // The command palette and help modal overlay both panes when open; drawn
    // last so their borders and cursor sit on top. Only one is ever open.
    if let Some(palette) = app.palette.as_ref() {
        super::draw_palette::draw_palette(f, palette, f.area(), &theme);
    }
    if app.help_open {
        super::draw_help::draw_help(f, f.area(), &theme);
```

with:

```rust
    // The command palette and the help window lie over both panes when open;
    // drawn last so their borders and cursor sit on top. Only one is ever open.
    if let Some(palette) = app.palette.as_mut() {
        draw_palette(f, palette, &theme);
    }
    if let Some(help) = app.help.as_mut() {
        draw_help(f, help, &theme);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
/// The bottom keyboard-shortcut statusline: the curated command chips on the
/// left (or a brief `notice` in their place), and the `Alt+S` help hint pinned
/// to the far right so it always shows.
fn draw_statusline(f: &mut Frame, area: Rect, notice: Option<&str>, theme: &Theme) {
    let key = emphasis(theme);
    let lbl = theme.style(Role::Muted);
    let sep = theme.style(Role::Faint);

    let mut left = vec![Span::raw(" ")];
    if let Some(text) = notice {
        left.push(Span::styled(text.to_owned(), theme.style(Role::Value)));
    }
    let mut first = true;
    for s in shortcuts::footer_subset()
        .into_iter()
        .filter(|s| notice.is_none() && s.group != Group::Global)
    {
        if !first {
            left.push(Span::styled("  ·  ", sep));
        }
        first = false;
        left.push(Span::styled(s.keys, key));
        left.push(Span::raw(" "));
        left.push(Span::styled(s.label, lbl));
    }

    // The Global-group chip (Alt+S) pinned right.
    let mut right = Vec::new();
    for s in shortcuts::footer_subset()
        .into_iter()
        .filter(|s| s.group == Group::Global)
    {
        right.push(Span::styled(s.keys, key));
        right.push(Span::raw(" "));
        right.push(Span::styled(s.label, lbl));
        right.push(Span::raw(" "));
    }

    let split = Layout::horizontal([Constraint::Min(0), Constraint::Length(20)]).split(area);
    f.render_widget(Paragraph::new(Line::from(left)), split[0]);
    f.render_widget(
        Paragraph::new(Line::from(right)).alignment(Alignment::Right),
        split[1],
    );
```

with:

```rust
/// The status line at the bottom: a brief `notice`, or the shortcuts there is
/// room for. The key of the help window is always at the right end.
fn draw_statusline(f: &mut Frame, area: Rect, notice: Option<&str>, theme: &Theme) {
    let row = inset_rect(area, 1, 0);
    let pinned = help_hint(theme);
    let line = notice.map_or_else(
        || SHORTCUTS.footer_line(row.width, &pinned, theme),
        |text| {
            let message = Line::styled(text.to_owned(), theme.style(Role::Value));
            join_to_width(&message, &pinned, row.width)
        },
    );
    f.render_widget(line, row);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let title = if app.guide_ready {
        format!(" difit · {} · :{} (alt+h) ", app.comparison_label, app.port)
    } else {
        format!(
            " difit · {} · :{} · preparing guide (alt+h) ",
            app.comparison_label, app.port
        )
    };
    let block = bordered(&title, focused, &app.theme);
```

with:

```rust
    let preparing = if app.guide_ready {
        ""
    } else {
        " · preparing guide"
    };
    let name = format!(
        "difit · {} · :{}{preparing}",
        app.comparison_label, app.port
    );
    let title = pane_title(&name, &[" (Alt+H)"], area.width);
    let block = bordered(title, focused, &app.theme);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let strip = tab_strip(app.active_diff_view, &app.theme);
    f.render_widget(Paragraph::new(strip), rows[0]);
    if let Some(url) = app.open_url.as_deref() {
        f.render_widget(Paragraph::new(review_url_line(url, &app.theme)), rows[1]);
```

with:

```rust
    let strip = tab_strip(app.active_diff_view, rows[0].width, &app.theme);
    f.render_widget(Paragraph::new(strip), rows[0]);
    if let Some(url) = app.open_url.as_deref() {
        let line = review_url_line(url, rows[1].width, &app.theme);
        f.render_widget(Paragraph::new(line), rows[1]);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
/// The `view · Logs · Diff guide` strip, active view bold. Mirrors `tasks`.
fn tab_strip(active: MainDiffView, theme: &Theme) -> Line<'static> {
```

with:

```rust
/// Put the first of `choices` that is whole in `width` cells at the end of
/// `line`, or none. Each of them names keys.
fn push_keys(line: &mut Line<'static>, choices: &[&'static str], width: u16, style: Style) {
    let room = usize::from(width).saturating_sub(line.width());
    if let Some(keys) = choices.iter().find(|keys| cell_width(keys) <= room) {
        line.push_span(Span::styled(*keys, style));
    }
}

/// The title of a pane that is `pane_width` cells wide: its name, and the first
/// of `choices` that fits whole.
fn pane_title(name: &str, choices: &[&'static str], pane_width: u16) -> Line<'static> {
    let mut title = Line::from(format!(" {name}"));
    // Two corners and the blank at the end.
    push_keys(
        &mut title,
        choices,
        pane_width.saturating_sub(3),
        Style::new(),
    );
    title.push_span(" ");
    title
}

/// The `view · Logs · Diff guide` strip, active view bold. Mirrors `tasks`.
fn tab_strip(active: MainDiffView, width: u16, theme: &Theme) -> Line<'static> {
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    spans.push(Span::styled("   (tab)", dim));
    Line::from(spans)
```

with:

```rust
    let mut strip = Line::from(spans);
    push_keys(&mut strip, &["   (Tab)"], width, dim);
    strip
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
fn review_url_line(url: &str, theme: &Theme) -> Line<'static> {
    let dim = theme.style(Role::Muted);
    Line::from(vec![
```

with:

```rust
/// The key beside it gives way to the URL where `width` has no room for both.
fn review_url_line(url: &str, width: u16, theme: &Theme) -> Line<'static> {
    let dim = theme.style(Role::Muted);
    let mut line = Line::from(vec![
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        Span::styled("   (^O open)", dim),
    ])
```

with:

```rust
    ]);
    push_keys(&mut line, &["   (Ctrl+O open)"], width, dim);
    line
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        llm_title(app.agent_kind)
    } else {
        llm_session_ended_title(app.agent_kind)
    };
    let block = bordered(&title, focused, &app.theme);
```

with:

```rust
        llm_title(app.agent_kind, area.width)
    } else {
        llm_session_ended_title(app.agent_kind).into()
    };
    let block = bordered(title, focused, &app.theme);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
fn llm_title(agent_kind: AgentKind) -> String {
    format!(" {} (alt+l) · ^P cmds · ^Q quit ", agent_kind.label())
```

with:

```rust
fn llm_title(agent_kind: AgentKind, pane_width: u16) -> Line<'static> {
    // The palette's key goes first: the status line names it as well.
    let choices = [
        " (Alt+L) · Ctrl+P cmds · Ctrl+Q quit",
        " (Alt+L) · Ctrl+Q quit",
        " (Alt+L)",
    ];
    pane_title(agent_kind.label(), &choices, pane_width)
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
fn bordered<'a>(title: &'a str, focused: bool, theme: &Theme) -> Block<'a> {
```

with:

```rust
fn bordered(title: Line<'static>, focused: bool, theme: &Theme) -> Block<'static> {
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
            llm_title(AgentKind::Claude),
```

with:

```rust
            llm_title(AgentKind::Claude, 50).to_string(),
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
            llm_title(AgentKind::Codex),
            " Codex (Alt+L) · Ctrl+P cmds · Ctrl+Q quit "
        );
        assert!(!llm_title(AgentKind::Claude).contains("LLM panel"));
```

with:

```rust
            llm_title(AgentKind::Codex, 50).to_string(),
            " Codex (Alt+L) · Ctrl+P cmds · Ctrl+Q quit "
        );
        let title = llm_title(AgentKind::Claude, 50).to_string();
        assert!(!title.contains("LLM panel"));
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        let text: String = review_url_line("http://127.0.0.1:4675/", &theme)
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(text, " review · http://127.0.0.1:4675/   (Ctrl+O open)");
```

with:

```rust
        let line = review_url_line("http://127.0.0.1:4675/", 48, &theme);
        assert_eq!(
            line.to_string(),
            " review · http://127.0.0.1:4675/   (Ctrl+O open)"
        );
```

- [ ] **Step 7: Hold their state in the app, and give them keys and pastes**

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::theme::Theme;

use super::mouse::Target;
use super::open_target::{self, SharedOpener};
use super::palette::{PaletteAction, PaletteState};
```

with:

```rust
use avandar_tui_kit::widgets::command::{HelpState, PaletteState};
use avandar_tui_kit::widgets::style::theme::Theme;

use super::commands::{Command, create_palette};
use super::mouse::Target;
use super::open_target::{self, SharedOpener};
use super::shortcuts::create_help;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub palette: Option<PaletteState>,
    /// Whether the `Alt+S` keyboard-shortcuts help modal is open.
    pub help_open: bool,
```

with:

```rust
    pub palette: Option<PaletteState<Command>>,
    /// The window with every keyboard shortcut, open when `Some`.
    pub help: Option<HelpState>,
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
            self.palette = Some(PaletteState::new());
```

with:

```rust
            self.palette = Some(create_palette());
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// Toggle the `Alt+S` keyboard-shortcuts help modal.
    pub const fn toggle_help(&mut self) {
        self.help_open = !self.help_open;
    }

    /// Close the help modal.
    pub const fn close_help(&mut self) {
        self.help_open = false;
    }

    /// Run a palette action and close the palette.
    pub fn execute_palette_action(&mut self, action: PaletteAction) {
        match action {
            PaletteAction::RestartDifit => self.restart_difit(),
            PaletteAction::RegenerateGuide => self.regenerate_guide(),
            PaletteAction::CritiqueDiff => self.critique_diff(),
            PaletteAction::OpenInBrowser => self.open_in_browser(),
            PaletteAction::NewLlmSession => self.new_llm_session(),
            PaletteAction::ResyncGithub => self.resync_with_github(),
            PaletteAction::SelectText => self.select_text(),
        }
        self.close_palette();
```

with:

```rust
    /// Open the window with every keyboard shortcut.
    pub fn open_help(&mut self) {
        self.help = Some(create_help());
    }

    /// Close the window with the keyboard shortcuts.
    pub fn close_help(&mut self) {
        self.help = None;
    }

    /// Do what `command` says.
    pub fn run_command(&mut self, command: Command) {
        match command {
            Command::RefreshDiff => self.restart_difit(),
            Command::RegenerateGuide => self.regenerate_guide(),
            Command::CritiqueDiff => self.critique_diff(),
            Command::OpenInBrowser => self.open_in_browser(),
            Command::NewLlmSession => self.new_llm_session(),
            Command::ResyncGithub => self.resync_with_github(),
            Command::SelectText => self.select_text(),
        }
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
        self.start_review.is_some() || self.help_open || self.palette.is_some()
```

with:

```rust
        self.start_review.is_some() || self.help.is_some() || self.palette.is_some()
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        help_open: false,
```

with:

```rust
        help: None,
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
use avandar_tui_kit::term::input::InputReader;
```

with:

```rust
use avandar_tui_kit::term::input::InputReader;
use avandar_tui_kit::widgets::command::{HelpOutcome, PaletteOutcome};
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
        let characters = text.chars().filter(|character| !character.is_control());
        characters.for_each(|character| palette.append(character));
```

with:

```rust
        let _ = palette.handle_paste(text);
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
    if app.help_open {
```

with:

```rust
    if app.help.is_some() {
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
                app.toggle_help();
```

with:

```rust
                app.open_help();
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
/// Drive the open help modal: `Esc`, `Alt+S`, or `Ctrl+C` close it; every other
/// key is swallowed (the modal is read-only).
const fn handle_help_key(app: &mut App, k: &KeyEvent) {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let alt = k.modifiers.contains(KeyModifiers::ALT);
    match k.code {
        KeyCode::Esc => app.close_help(),
        KeyCode::Char('c' | 'C') if ctrl => app.close_help(),
        KeyCode::Char('s' | 'S') if alt => app.close_help(),
        _ => {}
```

with:

```rust
/// Scroll or close the open help window. It takes every other key as well.
fn handle_help_key(app: &mut App, k: &KeyEvent) {
    let outcome = app.help.as_mut().map(|help| help.handle_key(k));
    if outcome == Some(HelpOutcome::Closed) {
        app.close_help();
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
/// Drive the open command palette. `Esc` / `Ctrl+C` close it, `Enter` runs the
/// selection, arrows (and `Ctrl+J` / `Ctrl+K`) navigate, and printable
/// characters filter. Mirrors the `tasks` palette key handler.
fn handle_palette_key(app: &mut App, k: &KeyEvent) {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let Some(palette) = app.palette.as_mut() else {
        return;
    };
    match k.code {
        KeyCode::Esc => app.close_palette(),
        KeyCode::Char('c' | 'C') if ctrl => app.close_palette(),
        KeyCode::Enter => {
            if let Some(action) = palette.selected_action() {
                app.execute_palette_action(action);
            } else {
                app.close_palette();
            }
        }
        KeyCode::Up => palette.move_up(),
        KeyCode::Down => palette.move_down(),
        KeyCode::Char('j' | 'J') if ctrl => palette.move_down(),
        KeyCode::Char('k' | 'K') if ctrl => palette.move_up(),
        KeyCode::Backspace => palette.pop(),
        KeyCode::Char(c) if !ctrl => palette.append(c),
```

with:

```rust
/// Filter, move in, or close the open palette, or run the command `Enter` is
/// on. It takes every other key as well.
fn handle_palette_key(app: &mut App, k: &KeyEvent) {
    let outcome = app.palette.as_mut().map(|palette| palette.handle_key(k));
    match outcome {
        Some(PaletteOutcome::Chosen(command)) => {
            app.run_command(command);
            app.close_palette();
        }
        Some(PaletteOutcome::Cancelled) => app.close_palette(),
```

- [ ] **Step 8: Use the new names in the tests**

A line break in a paste is a space in the filter now.

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, delete:

```rust
use crate::tui::palette::PaletteState;
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
    app.palette = Some(PaletteState::new());
    buffers.push(frame(app).backend().buffer().clone());
    app.palette = None;
    app.help_open = true;
    buffers.push(frame(app).backend().buffer().clone());
    app.help_open = false;
```

with:

```rust
    app.open_palette();
    buffers.push(frame(app).backend().buffer().clone());
    app.close_palette();
    app.open_help();
    buffers.push(frame(app).backend().buffer().clone());
    app.close_help();
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        help_open: false,
```

with:

```rust
        help: None,
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
        assert_eq!(app.palette.as_ref().unwrap().filter(), "Selecttext");
```

with:

```rust
        assert_eq!(app.palette.as_ref().unwrap().query(), "Select text");
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
    app.toggle_help();
    send(&mut app, &paste);
    assert!(app.help_open);
```

with:

```rust
    app.open_help();
    send(&mut app, &paste);
    assert!(app.help.is_some());
```

- [ ] **Step 9: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS.

- [ ] **Step 10: Commit**

```sh
git add src
git commit -m "feat(difit-wrapper): make the palette and the shortcuts from tables"
```

### Task 2: The order of keys and vim's motions

**Files:** `src/tui/app/document_key_tests.rs`, `src/tui/app/document_tests.rs`,
`src/tui/app/typing_tests.rs`, `src/tui/keys_tests.rs`,
`src/tui/mod.rs`, `src/tui/keys.rs`, `src/tui/event_loop.rs`, `src/tui/vim.rs`,
`src/tui/app/mod.rs`, `src/tui/app/scroll.rs`, `src/tui/startup/mod.rs`,
`src/tui/app/select_tests.rs`, `src/tui/shortcuts.rs`

- [ ] **Step 1: Write the tests of the keys of a document, and of the ones that are none**

Create `apps/difit-wrapper/src/tui/app/document_key_tests.rs`:

```rust
//! The keys of the two Markdown views: which ones move, and which ones do not.

use std::time::Instant;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::Reader;
use crate::tui::event_loop::dispatch_input;

const PLAIN: KeyModifiers = KeyModifiers::NONE;

/// A reader of 40 rows. Each starts at column 2 with two blanks of its own, and
/// ends at column 17.
fn with_forty_rows() -> Reader {
    let rows: Vec<String> = (1..=40)
        .map(|row| format!("  row {row:02} of code"))
        .collect();
    Reader::new(&format!("```\n{}\n```\n", rows.join("\n")))
}

/// Presses a key, and returns the cell of the view the cursor is then on.
fn press(reader: &mut Reader, code: KeyCode, modifiers: KeyModifiers) -> (u16, u16) {
    let key = Event::Key(KeyEvent::new(code, modifiers));
    dispatch_input(&mut reader.app, &key, Instant::now(), &mut |_| {
        panic!("no key here copies")
    });
    reader.cursor_after("")
}

#[test]
fn the_ends_of_a_row_and_counted_jumps_have_vims_keys_in_both_documents() {
    for is_test_plan in [false, true] {
        let mut reader = with_forty_rows();
        if is_test_plan {
            press(&mut reader, KeyCode::BackTab, KeyModifiers::SHIFT);
        }
        for (keys, cell) in [
            ("$", (17, 0)),
            ("0", (2, 0)),
            ("5l", (7, 0)),
            ("^", (2, 0)),
            ("12G", (2, 11)),
            ("3gg", (2, 2)),
            ("2j", (2, 4)),
            ("gg", (2, 0)),
        ] {
            assert_eq!(reader.cursor_after(keys), cell, "{keys}");
        }
        for (code, column) in [
            (KeyCode::Right, 3),
            (KeyCode::End, 17),
            (KeyCode::Left, 16),
            (KeyCode::Home, 2),
        ] {
            assert_eq!(press(&mut reader, code, PLAIN), (column, 0), "{code:?}");
        }
        reader.cursor_after("G");
        assert_eq!(reader.rows(19)[18], "    row 40 of code");
    }
}

#[test]
fn a_g_before_another_key_moves_nothing_and_is_forgotten_with_its_count() {
    let mut reader = with_forty_rows();
    for (keys, row) in [
        ("5G", 4),
        ("gj", 4),
        ("j", 5),
        ("3gj", 5),
        ("j", 6),
        ("gg", 0),
    ] {
        assert_eq!(reader.cursor_after(keys), (2, row), "{keys}");
    }
}

#[test]
fn a_letter_with_ctrl_or_alt_is_no_document_key_but_for_half_pages() {
    let mut reader = with_forty_rows();
    let start = reader.cursor_after("12G3l");
    for letter in "jkhlwbe0".chars() {
        let cell = press(&mut reader, KeyCode::Char(letter), KeyModifiers::CONTROL);
        assert_eq!(cell, start, "Ctrl and {letter}");
    }
    for letter in "wbeo0".chars() {
        let cell = press(&mut reader, KeyCode::Char(letter), KeyModifiers::ALT);
        assert_eq!(cell, start, "Alt and {letter}");
    }
    let half_page_down = press(&mut reader, KeyCode::Char('d'), KeyModifiers::CONTROL);
    assert_ne!(half_page_down, start);
    let half_page_up = press(&mut reader, KeyCode::Char('u'), KeyModifiers::CONTROL);
    assert_ne!(half_page_up, half_page_down);
    // The view goes back to its first row before the same jump.
    reader.cursor_after("gg");
    assert_eq!(reader.cursor_after("12G3l"), start);
    assert_eq!(reader.cursor_after("d"), half_page_down, "as without Ctrl");
}
```

In `apps/difit-wrapper/src/tui/app/document_tests.rs`, replace:

```rust

#[path = "markdown_tests.rs"]
```

with:

```rust

#[path = "document_key_tests.rs"]
mod keys;
#[path = "markdown_tests.rs"]
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
    assert!(app.should_quit);
    assert_eq!(take_agent_input(&mut app, &dir.path().join("input")), b"");
}
```

with:

```rust
    assert!(app.should_quit);
    assert_eq!(take_agent_input(&mut app, &dir.path().join("input")), b"");
}

#[test]
fn ctrl_alt_p_reaches_the_focused_agent_and_opens_no_palette() {
    let (dir, mut app) = with_recording_agent("");
    let modifiers = KeyModifiers::CONTROL | KeyModifiers::ALT;
    let ctrl_alt_p = Event::Key(KeyEvent::new(KeyCode::Char('p'), modifiers));
    send(&mut app, &ctrl_alt_p);
    assert!(!app.palette_open());

    // An open window takes it, and the left pane has no use for it.
    app.open_help();
    send(&mut app, &ctrl_alt_p);
    app.close_help();
    app.focus_difit();
    send(&mut app, &ctrl_alt_p);
    assert!(!app.palette_open());

    assert_eq!(
        take_agent_input(&mut app, &dir.path().join("input")),
        b"\x1b\x10"
    );
}
```

- [ ] **Step 2: Run the tests**

Run:

```sh
cargo test --lib -- scroll::tests::keys ctrl_alt_p
```

Expected: FAIL, all 4 at an assertion. `$` leaves the cursor at the first column,
`gj` moves down, Ctrl with `j` moves too, and Ctrl+Alt+P opens the palette.

- [ ] **Step 3: Write the tests of the layers, the chords and their agreement**

The layers are a table in the test, as they are in the app.

Create `apps/difit-wrapper/src/tui/keys_tests.rs`:

```rust
//! Which part of dif a key belongs to, and whether what the palette, the help
//! window and the status line say about keys is what they do.

use avandar_tui_kit::widgets::command::find_parity_problems;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{GlobalAction, Layer, OpenWindows, find_global_action, find_layer};
use crate::tui::commands::{COMMANDS, Command};
use crate::tui::shortcuts::SHORTCUTS;

fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, modifiers)
}

fn command_for(key: &KeyEvent) -> Option<Command> {
    match find_global_action(key) {
        Some(GlobalAction::Run(command)) => Some(command),
        _ => None,
    }
}

#[test]
fn the_palette_the_shortcuts_and_the_keys_agree() {
    let problems = find_parity_problems(&COMMANDS, &SHORTCUTS, command_for);
    let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_key_belongs_to_the_topmost_part_that_takes_it() {
    let none = OpenWindows::default();
    let palette = OpenWindows {
        palette: true,
        ..none
    };
    let help = OpenWindows {
        help: true,
        ..palette
    };
    let start_review = OpenWindows {
        start_review: true,
        ..help
    };
    let ctrl_r = key(KeyCode::Char('r'), KeyModifiers::CONTROL);
    let alt_j = key(KeyCode::Char('j'), KeyModifiers::ALT);
    let letter = key(KeyCode::Char('j'), KeyModifiers::NONE);
    let ctrl_c = key(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for (windows, pressed, layer) in [
        (start_review, ctrl_r, Layer::StartReview),
        (start_review, letter, Layer::StartReview),
        (help, ctrl_r, Layer::Help),
        (help, letter, Layer::Help),
        (palette, ctrl_r, Layer::Palette),
        (palette, letter, Layer::Palette),
        (none, ctrl_r, Layer::CtrlChords),
        (none, alt_j, Layer::AltChords),
        (none, letter, Layer::FocusedPane),
        (none, ctrl_c, Layer::FocusedPane),
    ] {
        assert_eq!(find_layer(&pressed, windows), layer, "{pressed:?}");
    }
}

#[test]
fn global_chords_work_with_caps_lock_and_never_from_an_option_character() {
    for (code, modifiers, action) in [
        (
            'R',
            KeyModifiers::CONTROL,
            GlobalAction::Run(Command::RefreshDiff),
        ),
        ('H', KeyModifiers::ALT, GlobalAction::FocusDiff),
        ('J', KeyModifiers::ALT, GlobalAction::ScrollLineDown),
    ] {
        let pressed = key(KeyCode::Char(code), modifiers);
        assert_eq!(find_global_action(&pressed), Some(action));
    }
    // Option and h on a Mac whose terminal does not send Alt.
    let typed = key(KeyCode::Char('˙'), KeyModifiers::NONE);
    assert_eq!(find_global_action(&typed), None);
}
```

In `apps/difit-wrapper/src/tui/mod.rs`, replace:

```rust
pub mod guide;
```

with:

```rust
pub mod guide;
mod keys;
```

- [ ] **Step 4: Run them**

Run:

```sh
cargo test --lib tui::keys
```

Expected: FAIL to compile, with ``file not found for module `keys` ``.

- [ ] **Step 5: Decide what each key does in one module**

Create `apps/difit-wrapper/src/tui/keys.rs`:

```rust
//! What a key does.
//!
//! A key goes to the topmost [`Layer`] that takes it: an open window first,
//! then the chords that work from either pane, then the focused pane. The LLM
//! gets what is left while its pane has the focus, so it never sees a chord of
//! dif's own.

use std::sync::LazyLock;

use avandar_tui_kit::widgets::command::{
    HelpOutcome, KeyChord, KeyClaim, KeyLayer, Motion, MotionTable, PaletteOutcome, VimGrammar,
    find_key_layer,
};
use crossterm::event::{KeyCode, KeyEvent};

use super::app::{App, Panel};
use super::commands::Command;
use super::start_review::handle_start_review_key;

/// Rows an arrow key scrolls the left pane.
const SCROLL_STEP: usize = 3;
/// Rows a page key scrolls the left pane.
const PAGE_STEP: usize = 20;

/// The parts of dif that take keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// The question asked at launch, answered before anything else.
    StartReview,
    /// The window with the keyboard shortcuts.
    Help,
    /// The command palette.
    Palette,
    /// The commands on Ctrl, from either pane.
    CtrlChords,
    /// Focus and scrolling on Alt, from either pane.
    AltChords,
    /// The pane that has the focus.
    FocusedPane,
}

/// Which windows are open over the panes.
#[derive(Debug, Clone, Copy, Default)]
struct OpenWindows {
    start_review: bool,
    help: bool,
    palette: bool,
}

/// What a chord does from either pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlobalAction {
    Run(Command),
    OpenPalette,
    OpenHelp,
    Quit,
    FocusDiff,
    FocusLlm,
    ScrollHalfPageUp,
    ScrollHalfPageDown,
    ScrollLineUp,
    ScrollLineDown,
}

static CTRL_CHORDS: LazyLock<MotionTable<GlobalAction>> = LazyLock::new(|| {
    MotionTable::new([
        (KeyChord::ctrl('p'), GlobalAction::OpenPalette),
        (KeyChord::ctrl('r'), GlobalAction::Run(Command::RefreshDiff)),
        (
            KeyChord::ctrl('s'),
            GlobalAction::Run(Command::ResyncGithub),
        ),
        (
            KeyChord::ctrl('g'),
            GlobalAction::Run(Command::RegenerateGuide),
        ),
        (
            KeyChord::ctrl('o'),
            GlobalAction::Run(Command::OpenInBrowser),
        ),
        (
            KeyChord::ctrl('n'),
            GlobalAction::Run(Command::NewLlmSession),
        ),
        (KeyChord::ctrl('q'), GlobalAction::Quit),
    ])
});

/// Each letter in both cases, for Caps Lock and Shift. The characters that
/// Option types on a Mac are not chords: the LLM pane takes them as text.
static ALT_CHORDS: LazyLock<MotionTable<GlobalAction>> = LazyLock::new(|| {
    let actions = [
        ('h', GlobalAction::FocusDiff),
        ('l', GlobalAction::FocusLlm),
        ('u', GlobalAction::ScrollHalfPageUp),
        ('d', GlobalAction::ScrollHalfPageDown),
        ('k', GlobalAction::ScrollLineUp),
        ('j', GlobalAction::ScrollLineDown),
        ('s', GlobalAction::OpenHelp),
    ];
    MotionTable::new(actions.into_iter().flat_map(|(letter, action)| {
        [letter, letter.to_ascii_uppercase()].map(|letter| (KeyChord::alt(letter), action))
    }))
});

/// Vim's motions, with `d` and `u` for half a page and `o` for opening what is
/// under the cursor.
#[must_use]
pub(super) fn create_document_grammar() -> VimGrammar {
    VimGrammar::with_table(MotionTable::vim().with_bindings([
        (KeyChord::character('d'), Motion::HalfPageDown(1)),
        (KeyChord::character('u'), Motion::HalfPageUp(1)),
        (KeyChord::character('o'), Motion::Open),
    ]))
}

/// Give a key to the part of dif it belongs to.
pub(super) fn handle_key(app: &mut App, key: &KeyEvent) {
    let windows = OpenWindows {
        start_review: app.start_review_open(),
        help: app.help.is_some(),
        palette: app.palette_open(),
    };
    match find_layer(key, windows) {
        Layer::StartReview => handle_start_review_key(app, key),
        Layer::Help => handle_help_key(app, key),
        Layer::Palette => handle_palette_key(app, key),
        Layer::CtrlChords | Layer::AltChords => {
            if let Some(action) = find_global_action(key) {
                run_global_action(app, action);
            }
        }
        Layer::FocusedPane => match app.focus {
            Panel::Difit => handle_left_pane_key(app, key),
            // Once the session has ended there is nobody to type to.
            Panel::Llm => drop(app.llm_pane_mut().write_key(key)),
        },
    }
}

/// The topmost part that takes `key`.
fn find_layer(key: &KeyEvent, windows: OpenWindows) -> Layer {
    let is_ctrl_chord = |key: &KeyEvent| CTRL_CHORDS.motion_for(key).is_some();
    let is_alt_chord = |key: &KeyEvent| ALT_CHORDS.motion_for(key).is_some();
    let layers = [
        (
            Layer::StartReview,
            KeyClaim::when_open(windows.start_review),
        ),
        (Layer::Help, KeyClaim::when_open(windows.help)),
        (Layer::Palette, KeyClaim::when_open(windows.palette)),
        (Layer::CtrlChords, KeyClaim::Keys(&is_ctrl_chord)),
        (Layer::AltChords, KeyClaim::Keys(&is_alt_chord)),
    ]
    .map(|(id, claim)| KeyLayer { id, claim });
    find_key_layer(key, &layers).unwrap_or(Layer::FocusedPane)
}

/// What `key` does from either pane while no window is open.
fn find_global_action(key: &KeyEvent) -> Option<GlobalAction> {
    let tables = [&*CTRL_CHORDS, &*ALT_CHORDS];
    tables
        .iter()
        .find_map(|table| table.motion_for(key))
        .copied()
}

fn run_global_action(app: &mut App, action: GlobalAction) {
    match action {
        GlobalAction::Run(command) => app.run_command(command),
        GlobalAction::OpenPalette => app.open_palette(),
        GlobalAction::OpenHelp => app.open_help(),
        GlobalAction::Quit => app.quit(),
        GlobalAction::FocusDiff => app.focus_difit(),
        GlobalAction::FocusLlm => app.focus_llm(),
        GlobalAction::ScrollHalfPageUp => app.scroll_focused_half_page(true),
        GlobalAction::ScrollHalfPageDown => app.scroll_focused_half_page(false),
        GlobalAction::ScrollLineUp => app.scroll_focused_up(1),
        GlobalAction::ScrollLineDown => app.scroll_focused_down(1),
    }
}

/// Scroll or close the open help window. It takes every other key as well.
fn handle_help_key(app: &mut App, key: &KeyEvent) {
    let outcome = app.help.as_mut().map(|help| help.handle_key(key));
    if outcome == Some(HelpOutcome::Closed) {
        app.close_help();
    }
}

/// Filter, move in, or close the open palette, or run the command `Enter` is
/// on. It takes every other key as well.
fn handle_palette_key(app: &mut App, key: &KeyEvent) {
    let outcome = app.palette.as_mut().map(|palette| palette.handle_key(key));
    match outcome {
        Some(PaletteOutcome::Chosen(command)) => {
            app.run_command(command);
            app.close_palette();
        }
        Some(PaletteOutcome::Cancelled) => app.close_palette(),
        _ => {}
    }
}

/// The left pane only reads. `Tab` and `Shift+Tab` change its view, the arrows
/// and the page keys scroll it, and a document takes vim's motions besides.
/// Letters are free here, because this pane never forwards a key to the LLM.
fn handle_left_pane_key(app: &mut App, key: &KeyEvent) {
    match key.code {
        KeyCode::Tab => app.cycle_main_view_next(),
        KeyCode::BackTab => app.cycle_main_view_prev(),
        KeyCode::Up => app.scroll_focused_up(SCROLL_STEP),
        KeyCode::Down => app.scroll_focused_down(SCROLL_STEP),
        KeyCode::PageUp => app.scroll_focused_up(PAGE_STEP),
        KeyCode::PageDown => app.scroll_focused_down(PAGE_STEP),
        _ if app.markdown_view_active() => app.move_as_in_vim(key),
        _ => {}
    }
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
//! Keystrokes route to the focused pane. The difit pane is read-only (scroll
//! keys only); the LLM pane receives full keyboard input and pastes.
//! `Alt+H`/`Alt+L` switch focus; `Ctrl+P` opens the command palette, `Ctrl+R`
//! refreshes the diff, `Ctrl+S` resyncs with GitHub, `Ctrl+N` starts a fresh LLM
//! session, and `Ctrl+Q` quits (all intercepted globally, so they never reach
//! the LLM).
```

with:

```rust
//! An event goes to the mouse and the selection first. A key they do not take
//! goes where `keys.rs` says, and a paste to whatever takes typing.
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
use avandar_tui_kit::widgets::command::{HelpOutcome, PaletteOutcome};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
use crossterm::event::{Event, KeyEventKind};
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
use super::start_review::handle_start_review_key;
use super::terminal::{DrawingTerminal, repaint_after_background_panic};
use super::theme::{ask_for_theme, take_late_theme};

/// Rows scrolled per arrow press in the read-only difit pane.
const SCROLL_STEP: usize = 3;
/// Rows scrolled per page key.
const PAGE_STEP: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AltScroll {
    LineUp,
    LineDown,
}
```

with:

```rust
use super::keys::handle_key;
use super::terminal::{DrawingTerminal, repaint_after_background_panic};
use super::theme::{ask_for_theme, take_late_theme};
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, delete:

```rust

fn handle_key(app: &mut App, k: &KeyEvent) {
    // The start-review question is asked at launch and answered before anything
    // else, so it captures all keys while open.
    if app.start_review_open() {
        handle_start_review_key(app, k);
        return;
    }
    // The help modal is a read-only overlay: while open it captures all keys and
    // only closes.
    if app.help.is_some() {
        handle_help_key(app, k);
        return;
    }
    // The palette is a modal overlay: while open it captures all keys.
    if app.palette_open() {
        handle_palette_key(app, k);
        return;
    }

    // Global commands intercepted before keys reach the focused pane. The
    // palette (Ctrl+P), refresh (Ctrl+R), and quit (Ctrl+Q) work from either
    // pane; Alt+H / Alt+L switch focus. These Ctrl keys are not forwarded to
    // the LLM.
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    if ctrl {
        match k.code {
            KeyCode::Char('p' | 'P') => {
                app.open_palette();
                return;
            }
            KeyCode::Char('r' | 'R') => {
                app.restart_difit();
                return;
            }
            KeyCode::Char('s' | 'S') => {
                app.resync_with_github();
                return;
            }
            KeyCode::Char('g' | 'G') => {
                app.regenerate_guide();
                return;
            }
            KeyCode::Char('o' | 'O') => {
                app.open_in_browser();
                return;
            }
            KeyCode::Char('n' | 'N') => {
                app.new_llm_session();
                return;
            }
            KeyCode::Char('q' | 'Q') => {
                app.quit();
                return;
            }
            _ => {}
        }
    }
    if k.modifiers.contains(KeyModifiers::ALT) {
        match k.code {
            KeyCode::Char('h' | 'H') => {
                app.focus_difit();
                return;
            }
            KeyCode::Char('l' | 'L') => {
                app.focus_llm();
                return;
            }
            KeyCode::Char('u' | 'U') => {
                app.scroll_focused_half_page(true);
                return;
            }
            KeyCode::Char('d' | 'D') => {
                app.scroll_focused_half_page(false);
                return;
            }
            // Alt+S opens the keyboard-shortcuts help modal.
            KeyCode::Char('s' | 'S') => {
                app.open_help();
                return;
            }
            _ => {
                if let Some(action) = alt_scroll_action(k) {
                    match action {
                        AltScroll::LineUp => app.scroll_focused_up(1),
                        AltScroll::LineDown => app.scroll_focused_down(1),
                    }
                    return;
                }
            }
        }
    }

    match app.focus {
        Panel::Difit => handle_difit_keys(app, k),
        Panel::Llm => forward_to_llm(app, k),
    }
}

const fn alt_scroll_action(k: &KeyEvent) -> Option<AltScroll> {
    if !k.modifiers.contains(KeyModifiers::ALT) {
        return None;
    }
    match k.code {
        KeyCode::Char('k' | 'K') => Some(AltScroll::LineUp),
        KeyCode::Char('j' | 'J') => Some(AltScroll::LineDown),
        _ => None,
    }
}

/// Scroll or close the open help window. It takes every other key as well.
fn handle_help_key(app: &mut App, k: &KeyEvent) {
    let outcome = app.help.as_mut().map(|help| help.handle_key(k));
    if outcome == Some(HelpOutcome::Closed) {
        app.close_help();
    }
}

/// Filter, move in, or close the open palette, or run the command `Enter` is
/// on. It takes every other key as well.
fn handle_palette_key(app: &mut App, k: &KeyEvent) {
    let outcome = app.palette.as_mut().map(|palette| palette.handle_key(k));
    match outcome {
        Some(PaletteOutcome::Chosen(command)) => {
            app.run_command(command);
            app.close_palette();
        }
        Some(PaletteOutcome::Cancelled) => app.close_palette(),
        _ => {}
    }
}

/// The main diff pane is read-only. `Tab` / `Shift+Tab` cycle between the log
/// and diff guide views (there are no bare-letter shortcuts to switch views).
/// In the **diff guide** view, bare letters drive a basic vim pager via the
/// [`vim`](super::vim) navigator (`jkhl`, `w`/`b`, `d`/`u`, `gg`/`G`, and `o` to
/// open the path/URL under the cursor). Arrows / `PageUp` / `PageDown` scroll in
/// either view. (Bare letters are safe here because the main pane never forwards
/// keystrokes to the LLM.)
fn handle_difit_keys(app: &mut App, k: &KeyEvent) {
    match k.code {
        KeyCode::Tab => app.cycle_main_view_next(),
        KeyCode::BackTab => app.cycle_main_view_prev(),
        KeyCode::Up => app.scroll_focused_up(SCROLL_STEP),
        KeyCode::Down => app.scroll_focused_down(SCROLL_STEP),
        KeyCode::PageUp => app.scroll_focused_up(PAGE_STEP),
        KeyCode::PageDown => app.scroll_focused_down(PAGE_STEP),
        KeyCode::Char(c) if app.markdown_view_active() => app.guide_vim_char(c),
        _ => {}
    }
}

/// Forward a keystroke to the LLM session, snapping its pane to the live tail.
fn forward_to_llm(app: &mut App, k: &KeyEvent) {
    // Once the session has ended there is nobody to type to.
    let _ = app.llm_pane_mut().write_key(k);
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::{AltScroll, alt_scroll_action};

    fn alt_key(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::ALT)
    }

    fn plain_key(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    #[test]
    fn alt_j_and_alt_k_are_single_line_scrolls() {
        assert_eq!(alt_scroll_action(&alt_key('j')), Some(AltScroll::LineDown));
        assert_eq!(alt_scroll_action(&alt_key('J')), Some(AltScroll::LineDown));
        assert_eq!(alt_scroll_action(&alt_key('k')), Some(AltScroll::LineUp));
        assert_eq!(alt_scroll_action(&alt_key('K')), Some(AltScroll::LineUp));
    }

    #[test]
    fn bare_j_and_k_are_not_global_scrolls() {
        assert_eq!(alt_scroll_action(&plain_key('j')), None);
        assert_eq!(alt_scroll_action(&plain_key('k')), None);
    }
}
```

- [ ] **Step 6: Move in a document as vim does**

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
use avandar_tui_kit::pty::Pane;
```

with:

```rust
use avandar_tui_kit::pty::Pane;
use avandar_tui_kit::widgets::command::{Motion, VimOutcome};
use crossterm::event::KeyEvent;
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, delete:

```rust
use crate::tui::vim::VimMotion;
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    /// Feed a character to the active markdown view's vim navigator and apply
    /// the motion it completes, if any.
    pub fn guide_vim_char(&mut self, c: char) {
        if let Some(motion) = self.vim.feed(c) {
            self.apply_guide_motion(motion);
```

with:

```rust
    /// Read a key as vim does, and make the motion it completes in the active
    /// markdown view.
    pub fn move_as_in_vim(&mut self, key: &KeyEvent) {
        if let VimOutcome::Moved(motion) = self.vim.handle_key(key) {
            self.apply_motion(motion);
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    /// Apply a completed [`VimMotion`] to the diff guide view.
    fn apply_guide_motion(&mut self, motion: VimMotion) {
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

with:

```rust
    /// A motion with no meaning here moves nothing.
    fn apply_motion(&mut self, motion: Motion) {
        let motion = match motion {
            Motion::Down(rows) => DocumentMotion::Down(rows),
            Motion::Up(rows) => DocumentMotion::Up(rows),
            Motion::Left(columns) => DocumentMotion::Left(columns),
            Motion::Right(columns) => DocumentMotion::Right(columns),
            Motion::WordForward(words) => DocumentMotion::WordForward(words),
            Motion::WordBack(words) => DocumentMotion::WordBack(words),
            Motion::RowStart | Motion::RowTextStart => DocumentMotion::RowStart,
            Motion::RowEnd => DocumentMotion::RowEnd,
            Motion::HalfPageDown(_) => DocumentMotion::HalfPageDown,
            Motion::HalfPageUp(_) => DocumentMotion::HalfPageUp,
            Motion::Start => DocumentMotion::Start,
            Motion::End => DocumentMotion::End,
            Motion::Numbered(row) => {
                self.move_in_markdown(DocumentMotion::Start);
                DocumentMotion::Down(row.saturating_sub(1))
            }
            Motion::Open => return self.open_under_cursor(),
            _ => return,
        };
        self.move_in_markdown(motion);
```

Delete `apps/difit-wrapper/src/tui/vim.rs`.

In `apps/difit-wrapper/src/tui/mod.rs`, delete:

```rust
pub mod vim;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::command::{HelpState, PaletteState};
```

with:

```rust
use avandar_tui_kit::widgets::command::{HelpState, PaletteState, VimGrammar};
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, delete:

```rust
use super::vim::VimState;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// Vim-motion accumulator for the diff guide view (count + `gg` prefix).
    pub vim: VimState,
```

with:

```rust
    /// Reads the counts and motions typed in a markdown view.
    pub vim: VimGrammar,
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
        self.vim.reset();
```

with:

```rust
        self.vim.clear();
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use super::guide::Guide;
```

with:

```rust
use super::guide::Guide;
use super::keys::create_document_grammar;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
use super::vim::VimState;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        vim: VimState::new(),
```

with:

```rust
        vim: create_document_grammar(),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    draw::draw, event_loop::dispatch_input, guide::Guide, main_diff_view::MainDiffView,
    vim::VimState,
```

with:

```rust
    draw::draw, event_loop::dispatch_input, guide::Guide, keys::create_document_grammar,
    main_diff_view::MainDiffView,
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        vim: VimState::new(),
```

with:

```rust
        vim: create_document_grammar(),
```

- [ ] **Step 7: Name the new keys in the table**

In `apps/difit-wrapper/src/tui/shortcuts.rs`, replace:

```rust
        DOCUMENTS,
        Text("gg/G"),
```

with:

```rust
        DOCUMENTS,
        Chords(&[KeyChord::character('0'), KeyChord::character('$')]),
        MOVES,
        "row",
        "Move the cursor to the start / end of the row",
    ),
    row(
        DOCUMENTS,
        Text("gg/G"),
```

In `apps/difit-wrapper/src/tui/shortcuts.rs`, replace:

```rust
        "Jump to the top / bottom of the guide",
```

with:

```rust
        "Jump to the top / bottom of the guide, or to a row with a count (12G)",
```

- [ ] **Step 8: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS.

- [ ] **Step 9: Commit**

```sh
git add src
git commit -m "feat(difit-wrapper): decide in one place which part of dif takes a key"
```

### Task 3: Finish

**Files:** `AGENTS.md`, `docs/architecture.md`, `docs/config.md`,
`docs/features.md`, `docs/keybindings.md`, `docs/testing.md`

- [ ] **Step 1: Update the app's docs and its rule about keys**

In `apps/difit-wrapper/AGENTS.md`, replace:

```markdown
- **A command-palette action that also has a direct key must advertise it.**
  Whenever you add or change a shortcut that is *also* a command-palette action,
  the palette row must show the key as a dimmed gray `[…]` hint, and the hint
  must update if the key changes. The hint is derived from
  `palette::shortcut_for`, so the rule is: add/update a `shortcut_for` arm for
  that `PaletteAction` and the dimmed hint renders automatically
  (`draw_palette.rs`). Don't hand-write the key into the label. (We deliberately
  do *not* carry a separate "show in palette" boolean: `PALETTE_COMMANDS` is the
  palette, so every entry in it is already a palette action - a flag would be
  redundant with our registry shape. Plain hotkeys that are *not* palette
  actions, like `d` / `l` / `Tab`, live only in the event loop + `keybindings.md`
  and get no `shortcut_for` arm.)
```

with:

```markdown
- **A command that also has a direct key must advertise it.** The palette shows
  the key beside the command, and takes it from the row of `SHORTCUTS`
  (`src/tui/shortcuts.rs`) that `Runs` the command. So a new or changed chord is
  two edits: its table in `src/tui/keys.rs`, which decides what it does, and its
  row in `SHORTCUTS`. Don't write the key into a label. A test in `keys_tests.rs`
  presses every chord of `SHORTCUTS` and fails when a row, a command and a key
  disagree. A row for a key that runs no command says why not.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    │   ├── mod.rs     App state + focus + main-view switching + palette
```

with:

```markdown
    │   ├── mod.rs     App state + focus + main-view switching + running a command
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    │   ├── scroll.rs  markdown scroll + vim motions + open-under-cursor; per-pane scrolling for the wheel
    │   └── select.rs  mouse reports, pane surfaces, and clipboard notices
    ├── draw.rs        two-half layout, main-view tab strip + log/test-plan/guide routing, palette overlay
    ├── draw_palette.rs  the command-palette modal renderer
```

with:

```markdown
    │   ├── scroll.rs  scrolling and vim motions in a markdown view + open-under-cursor; per-pane scrolling for the wheel
    │   └── select.rs  mouse reports, pane surfaces, and clipboard notices
    ├── draw.rs        two-half layout, main-view tab strip + log/test-plan/guide routing, status line
    ├── overlays.rs    the command palette and the help window, placed and framed
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    ├── palette.rs     command registry (PALETTE_COMMANDS) + PaletteState
    ├── main_diff_view.rs  the MainDiffView cycle (log view ↔ test plan ↔ diff guide)
    ├── guide.rs       a markdown file, re-read on change, and the document that shows it
    ├── vim.rs         pure vim-motion parser (count/gg prefixes) → VimMotion
    ├── open_target.rs  how a path or URL opens: text in nvim (new tmux window or iTerm2 tab), the rest with the system
    ├── change_alert.rs  pure change-author attribution + restart-alert wording
    ├── event_loop.rs  50ms loop: draw, inject, route input (incl. palette + main-view keys)
```

with:

```markdown
    ├── commands.rs    what a person can ask for by name (COMMANDS), and the palette over it
    ├── shortcuts.rs   every key and gesture as a table, for the status line, the help window and the palette
    ├── main_diff_view.rs  the MainDiffView cycle (log view ↔ test plan ↔ diff guide)
    ├── guide.rs       a markdown file, re-read on change, and the document that shows it
    ├── keys.rs        which part of dif a key belongs to, and what it does there
    ├── open_target.rs  how a path or URL opens: text in nvim (new tmux window or iTerm2 tab), the rest with the system
    ├── change_alert.rs  pure change-author attribution + restart-alert wording
    ├── event_loop.rs  50ms loop: draw, inject, give each event to the mouse, the keys or the paste
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
`event_loop.rs` routes bare letters to `vim::VimState` (the pure motion grammar:
counts, `gg`, etc.) while a markdown view is active, and `app::App::apply_guide_motion`
maps each `VimMotion` onto a `DocumentMotion`. `o` asks the document what the
```

with:

```markdown
While a markdown view is active, `keys.rs` gives it every key the left pane has
no other use for. The toolkit's `VimGrammar` reads counts and `gg`, with `d`, `u`
and `o` added to its motions, and `App::move_as_in_vim` hands the result to the
document. `o` asks the document what the
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
## Command palette, Refresh diff & Resync with GitHub

`Ctrl+P` opens an in-memory command palette (`palette.rs`); the event loop
captures its keys while open and `App::execute_palette_action` dispatches the
chosen `PaletteAction` (`RestartDifit`, `RegenerateGuide`, `OpenInBrowser`,
`NewLlmSession`, or `ResyncGithub`). `Ctrl+R` / `Ctrl+G` / `Ctrl+O` / `Ctrl+N`
/ `Ctrl+S` run those directly; each is also the palette row's dimmed `[^R]` /
`[^G]` / `[^O]` / `[^N]` / `[^S]` shortcut hint, via `palette::shortcut_for` (the source of truth
for the hint, per the shortcut-label rule in `AGENTS.md`). "Regenerate diff
```

with:

```markdown
## Which part of dif a key belongs to

`keys.rs` asks the toolkit's `find_key_layer` for the topmost part that takes a
key. From the top:

1. the start-review question, the help window, or the command palette, while it
   is open: every key, used or not, so none reaches the pane below,
2. the chords on `Ctrl`, then the ones on `Alt`: only those `dif` has, from
   either pane,
3. the focused pane: every other key.

What a key does is written once, in the chord tables of `keys.rs`. What a person
reads about keys is written once too, in `SHORTCUTS` (`shortcuts.rs`): the status
line, the help window and the keys in the palette are made from it. A test
presses every chord of `SHORTCUTS` and compares the two.

The characters macOS types for Option and a letter are not taken for `Alt`
chords. In the LLM pane they are text.

## Command palette, Refresh diff & Resync with GitHub

`Ctrl+P` opens the command palette over the catalog in `commands.rs`. It is the
toolkit's `PaletteState`: the filter, the numbers, the highlight and the drawing.
`App::run_command` runs what is chosen there, and what `Ctrl+R`, `Ctrl+G`,
`Ctrl+O`, `Ctrl+N` and `Ctrl+S` run directly. "Regenerate diff
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
typing `/new` so it takes effect immediately even when the LLM is mid-thought. The
palette is a
pure registry + filter/selection state, so it is unit-tested without a terminal.
```

with:

```markdown
typing `/new` so it takes effect immediately even when the LLM is mid-thought.
```

In `apps/difit-wrapper/docs/config.md`, replace:

```markdown
rather than an editable file: the flat, ordered table `PALETTE_COMMANDS` in
`src/tui/palette.rs`. Each entry is a `PaletteCommand { label, action }`, and
each `PaletteAction` variant is dispatched by `App::execute_palette_action`
(`src/tui/app/mod.rs`).

The registry has seven entries. The direct shortcuts cover "Refresh diff" → `PaletteAction::RestartDifit`
(`Ctrl+R`), "Regenerate diff guide" → `PaletteAction::RegenerateGuide`
(`Ctrl+G`), "Open diff in browser" → `PaletteAction::OpenInBrowser`
(`Ctrl+O`), "New LLM session" → `PaletteAction::NewLlmSession`
(`Ctrl+N`), and "Resync with GitHub" → `PaletteAction::ResyncGithub`
(`Ctrl+S`), each shown with its direct key as a dimmed
`[^R]` / `[^G]` / `[^O]` / `[^N]` / `[^S]` hint on its row (`palette::shortcut_for`). **Critique the diff** is available
in the palette. Adding a command is three edits: add a
`PaletteAction` variant, add a row to `PALETTE_COMMANDS`, and handle the variant
in `execute_palette_action`; add a `shortcut_for` arm if it also gets a direct
key (and the dimmed hint then renders automatically; keep it current with the
key, per the shortcut-label rule in `AGENTS.md`). The 1-based number shown next
to a command is its position in the table.

**Select text** starts keyboard selection in the focused pane.
```

with:

```markdown
rather than an editable file: the ordered catalog `COMMANDS` in
`src/tui/commands.rs`. Each entry is a `Command` with its label, and
`App::run_command` (`src/tui/app/mod.rs`) does what each one says.

| Command | Key |
| --- | --- |
| Refresh diff | `Ctrl+R` |
| Regenerate diff guide | `Ctrl+G` |
| Open diff in browser | `Ctrl+O` |
| New LLM session | `Ctrl+N` |
| Resync with GitHub | `Ctrl+S` |
| Critique the diff | none |
| Select text | none |

Adding a command is three edits: a variant of `Command`, a row of `COMMANDS`,
and what `run_command` does for it. If it also gets a key, add the chord in
`src/tui/keys.rs` and a row in `src/tui/shortcuts.rs`, and the palette shows the
key beside it (see the rule in `AGENTS.md`). The number shown next to a command
is its position in the catalog.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
    half-page, `gg`/`G` are top/bottom, all with count prefixes (`3j`, `8w`).
```

with:

```markdown
    half-page, `0`/`$` are the ends of a row, `gg`/`G` are top/bottom, with count
    prefixes (`3j`, `8w`, `12G`).
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
with a filter input and a numbered command list. Type to filter, `↑`/`↓` (or
`Ctrl+J`/`Ctrl+K`) to navigate, `Enter` to run the selection, `Esc` (or
`Ctrl+C`) to close. The available commands are a fixed in-code registry; see
```

with:

```markdown
with a filter input and a numbered command list. Type words of a command in any
order, or its number, to filter, `↑`/`↓` (or `Ctrl+J`/`Ctrl+K`) to navigate,
`Enter` to run the selection, `Esc` (or `Ctrl+C`) to close. When no command is
left, `Enter` does nothing, so a mistyped letter can be taken back. The available commands are a fixed in-code registry; see
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
"Refresh diff", the palette command, or its direct **`Ctrl+R`** shortcut (shown
dimmed as `[^R]` on the palette row), relaunches only the **difit server** (the
```

with:

```markdown
"Refresh diff", the palette command, or its direct **`Ctrl+R`** shortcut (shown on the palette row), relaunches only the **difit server** (the
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
shortcut (shown dimmed as `[^G]` on the palette row), asks the LLM to rebuild the
```

with:

```markdown
shortcut (shown on the palette row), asks the LLM to rebuild the
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
shortcut (shown dimmed as `[^O]` on the palette row), opens the running difit
```

with:

```markdown
shortcut (shown on the palette row), opens the running difit
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
(shown dimmed as `[^N]` on the palette row), starts a fresh LLM session. It
```

with:

```markdown
(shown on the palette row), starts a fresh LLM session. It
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
(shown dimmed as `[^S]` on the palette row), does exactly what the browser's
```

with:

```markdown
(shown on the palette row), does exactly what the browser's
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
| `Alt+S` | show the keyboard-shortcuts help modal (also pinned at the right of the bottom statusline) |
```

with:

```markdown
| `Alt+S` | show every keyboard shortcut in a window (also pinned at the right of the bottom statusline). `j` / `k`, the arrows and the page keys scroll it, `Esc`, `Ctrl+C` or `Alt+S` close it |
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
| `Ctrl+J` / `Ctrl+K` | move the selection (vim-style) |
| printable chars | filter the command list |
| `Backspace` | delete a filter character |
| `Enter` | run the selected command |
```

with:

```markdown
| `Ctrl+J` / `Ctrl+K` | move the selection (vim-style). `Ctrl+N` / `Ctrl+P` do the same |
| `PageUp` / `PageDown` | move the selection a page |
| printable chars | keep the commands that have every word typed, in any order, or the number |
| `Backspace`, `Ctrl+W`, `Ctrl+U` | delete a character, a word, or everything before the cursor |
| `←` / `→`, `Home` / `End` | move in the filter |
| `Enter` | run the selected command. With no command left the palette stays open |
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
| `h` / `l` | move the cursor left / right one character |
| `w` / `b` | move the cursor forward / back one word (`8w`) |
| `d` / `u` | scroll down / up half a page |
| `gg` / `G` | jump to the top / bottom |
| `o` | open the file path or URL **under the cursor** |
| (any motion) | accepts a numeric count prefix, e.g. `3j`, `8w` |
```

with:

```markdown
| `h` / `l`, `←` / `→` | move the cursor left / right one character |
| `w` / `b` | move the cursor forward / back one word (`8w`) |
| `0`, `^` or `Home` / `$` or `End` | move the cursor to the start / end of the row |
| `d` / `u`, `Ctrl+D` / `Ctrl+U` | scroll down / up half a page |
| `gg` / `G` | jump to the top / bottom, or to a row with a count (`12G`) |
| `o` | open the file path or URL **under the cursor** |
| a number before a motion | repeats it, e.g. `3j`, `8w`. Half pages and `o` take none |
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
When a shortcut is **also** a command-palette action (today: `Ctrl+R` →
"Refresh diff", `Ctrl+G` → "Regenerate diff guide", `Ctrl+O` → "Open
diff in browser", `Ctrl+N` → "New LLM session", `Ctrl+S` → "Resync with
GitHub"), its dimmed `[…]` hint on the
palette row is derived from
`palette::shortcut_for`. If you add or change such a
shortcut, update `shortcut_for` so the hint matches - the rule is enforced in
`AGENTS.md`.
```

with:

```markdown
The status line, the help window and the keys in the palette all come from
`SHORTCUTS` in `src/tui/shortcuts.rs`, and a test presses its chords. If you add
or change a key, change its row there and this page. The rule is in
`AGENTS.md`.

The titles of the panes, the tabs and the address of the review name keys too. One
that does not fit whole is left out there, as in the status line, and never takes
room from the text before it.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `tui::palette`: command registry (Refresh diff, Regenerate diff guide,
  Open diff in browser, New LLM session, Resync with GitHub), filter (by label
  and row number), selection/navigation, empty-match handling, and the `^R` /
  `^G` / `^O` / `^N` / `^S` shortcut hints.
- `tui::vim`: count and `gg` prefix accumulation, the bare-letter motions
  (`jkhl`, `w`/`b`, `d`/`u`, `G`, `o`), and unknown-key count reset.
```

with:

```markdown
- `tui::keys`: the commands, the shortcut table and the chords agree; a table of
  which part of dif takes a key, by what is open; chords with Caps Lock, and an
  Option character that stays text. The first test presses the chords of the
  table, so it skips the rows that name none. `gg` / `G` and the triple-click are
  tested in `tui::app::scroll`, and the wheel, a drag, the double-click and
  **Select text** in `tui::app::select`, each by doing it.
- `tui::app::command_tests`: keys in, screens out. The palette's rows with their
  keys and its band, its filter by words, the editing of the filter, a pasted line
  break, `Enter` with no command left, the help window at three sizes down to
  its last line, what closes it, the status line with and without room for one
  more shortcut, one spelling of the keys on the panes, and the titles and hints
  at widths where a key fits and where it does not. The toolkit covers the
  palette, the help window and vim's grammar themselves.
- `tui::app::scroll`, `keys`: the ends of a row, counts and jumps in both
  documents, a `g` before another key, and letters with Ctrl or Alt, which do
  nothing but `Ctrl+D` and `Ctrl+U`.
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 633 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone with `-- --test-threads=1`: its tests
pick free ports, and two of them can pick the same one.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'PaletteAction|PALETTE_COMMANDS|shortcut_for|VimState|VimMotion|help_open|alt_scroll_action|draw_palette\.rs|draw_help\.rs|vim\.rs' src tests docs AGENTS.md
ls src/tui/palette.rs src/tui/draw_palette.rs src/tui/draw_help.rs src/tui/vim.rs
```

Expected: no line from the first command, and `No such file or directory` for
each of the four.

- [ ] **Step 4: Commit and push the branch**

```sh
git add docs AGENTS.md
git commit -m "docs(difit-wrapper): describe the commands and the order of keys"
git push -u origin HEAD
```

- [ ] **Step 5: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m9a-dif-documents` while that one is open. Merging needs the maintainer's
approval, and the next dif slice may build on this branch until then.

Title: `feat(difit-wrapper): take commands and keys from avandar-tui-kit`

```markdown
The palette, the help window, the status line, vim's motions and the order in
which parts of dif take a key come from `avandar-tui-kit`. dif keeps two tables:
its commands and its shortcuts.

What a person sees:

- The palette keeps the commands that have every word typed, in any order.
  `Enter` with no command left keeps it open.
- Keys are called `Ctrl+R` instead of `^R` everywhere: in the palette, the help
  window, the status line, the titles of both panes, beside the address of the
  review and after a session has ended. All of these leave out a key that does
  not fit whole. At 80 columns the agent's title keeps `Ctrl+Q quit` and has no
  room for `Ctrl+P cmds`, which the status line names as `Ctrl+P palette`.
- The palette has a blank row for its rule, muted numbers, keys at the right edge
  and a band over the highlighted row. Its filter has a cursor that moves,
  `Ctrl+W` and `Ctrl+U`, and a pasted line break is a space in it.
- The help window is as large as its text, wraps descriptions and scrolls to the
  last one when the screen is small.
- In a document, `0`, `^`, `$`, `Home`, `End` and the side arrows move in the row,
  and `12G` goes to row 12. `gj` moves nothing.
- A letter with Ctrl is no document key but for `Ctrl+D` and `Ctrl+U`, and
  Ctrl+Alt+P goes to the focused agent.

What each key that dif names did, it still does. One new test presses every chord
of the table and compares what runs. The rows without a chord, such as `gg/G` and
the mouse, have tests that do them.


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
