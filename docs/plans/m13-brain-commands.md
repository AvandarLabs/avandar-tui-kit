# `m13-brain-commands` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** brain's palette, help and movements are the toolkit's, and one table
says what every key does, in the footers, the help and the palette alike.

**Architecture:** `tui::keymap` turns a key into what it is for: `shell` for the
chords that work everywhere and `tasks` for the list. `TasksState` keeps a
`VimGrammar`, so a count goes in front of every movement. The catalog is a
`Catalog<Command, Requirement>`, and the palette, the actions of a task and the
picker of a task are a `PaletteState`. `tasks::shortcuts` holds a
`ShortcutTable`, and its tests press every key and compare what runs with the
command its row names.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `widgets`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-widgets`, brain's adoption](../specs/avandar-tui-widgets.md#brain),
[layout and command](../specs/avandar-tui-widgets.md#layout-and-command),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

`m13-brain-layout` is on brain's `main`, and `m10-command` is on the toolkit's.

```sh
git fetch origin && git switch -c refactor/toolkit-commands origin/main
ls src/tui/draw_help.rs src/tui/draw_palette.rs src/tui/palette/model.rs src/tasks/shortcuts/table.rs
grep -c 'ModalHost<Overlay>' src/tui/mod.rs
```

Expected: the four files, and `1`.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The open modal is `self.overlay.modal()`, and `Overlay::Help` holds a state | `rg 'Overlay::Help' src` | Follow the host's names in Task 4 |
| `src/tui/app_brain/tests/help.rs` has the two tests about the last shortcut | `rg '^fn ' src/tui/app_brain/tests/help.rs` | Keep every test there and add the new one |
| `handle_agent_paste` in `src/tui/event_loop/paste.rs` decides which text takes a paste | `rg 'enum TextTarget' src/tui/event_loop/paste.rs` | Give the palette's filter a branch where that decision is made |
| `ShortcutTable::footer_line` fits whole hints and puts the last one at the right end | `docs/widgets.md` in the toolkit | Task 4's test `a_footer_has_whole_hints_and_ends_with_the_way_to_all_of_them` says what is needed |

## Interfaces

### Consumes

From `avandar_tui_kit::widgets::command`:

```rust
KeyChord::{character, plain, ctrl, alt, new, matches}
MotionTable::<A>::new([(KeyChord, A); N]), with_bindings, motion_for(&KeyEvent) -> Option<&A>
VimGrammar::{with_table, press, pending_count, reset}, Motion, find_key_layer
Catalog::<C, R>::new(&'static [CatalogEntry<C, R>]), Catalog::entries
PaletteState::<A>::{new, with_hint, with_no_match, press, insert, highlighted}, PaletteRow, PaletteOutcome
Shortcut { keys, label, description, group, is_in_footer, commands }, ShortcutKeys::{Chords, Text}
ShortcutCommands::{Runs(&'static [C]), None(&'static str)}
ShortcutTable::{new, footer_line, key_hint_for}, HelpState::{from_shortcuts, with_closing_chords, press}
find_parity_problems(&Catalog<C, R>, &ShortcutTable<C>, |&KeyEvent| -> Option<C>) -> Vec<ParityProblem>
```

From `m13-brain-layout`: `ModalHost`, `ShellState::split`, `TabsState`,
`create_status_line`. From `m13-brain-style`: `Theme` and the roles.

### Produces

```rust
// brain::tui::keymap
pub(crate) enum KeyOwner { QuitChord, Window, ErrorBanner, Shell, FocusedPanel }
pub(crate) struct KeyContext { is_window_open: bool, has_error: bool, focus: Panel, num_tabs: usize }
pub(crate) enum ShellKey { Run(Command), CloseActiveSession, OpenPalette, CycleMainView(Dir), SelectTab(usize), ScrollHalfPage { is_up: bool } }
pub(crate) fn find_key_owner(key: &KeyEvent, context: KeyContext) -> KeyOwner;
pub(crate) fn find_shell_key(key: &KeyEvent, focus: Panel) -> Option<ShellKey>;
pub(crate) enum TaskKey { Run(Command), ClearFiltersOrQuit, CycleView { is_forward: bool }, CollapseNotesOrShowHabits, ExpandNotes, CollapseNotes, OpenActions }
pub(crate) fn find_task_key(key: &KeyEvent) -> Option<TaskKey>;
pub(crate) fn create_task_movement() -> VimGrammar;

// brain::tui::palette
pub(crate) static CATALOG: Catalog<Command, Requirement>;
pub(crate) fn create_command_palette(context: &PaletteContext) -> PaletteState<Command>;
pub(crate) fn create_task_actions(context: &PaletteContext) -> PaletteState<Command>;

// brain::tasks::shortcuts
pub(crate) static SHORTCUTS: LazyLock<ShortcutTable<Command>>;
pub(crate) fn create_help() -> HelpState;
pub(crate) fn tasks_footer_line(theme: &Theme, width: u16, count: Option<u16>) -> Line<'static>;
pub(crate) fn filter_footer_line(theme: &Theme, width: u16) -> Line<'static>;   // and search_, tree_

// brain::tui::draw
pub(crate) fn draw_palette<A: Clone>(f: &mut Frame, theme: &Theme, title: &str, state: &mut PaletteState<A>, area: Rect);
pub(crate) fn draw_help(f: &mut Frame, theme: &Theme, state: &mut HelpState, area: Rect);
```

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/tui/keymap/shell.rs`, `src/tui/keymap/shell/tests.rs` | create | The chords of the shell and who takes a key |
| `src/tui/keymap/tasks.rs`, `src/tui/keymap/tasks/tests.rs` | create | The keys and movements of the list |
| `src/tasks/shortcuts/tasks.rs`, `directory.rs`, `shell.rs`, `row.rs` | create | Every key, by the place it works in |
| `src/tui/draw/palette.rs`, `src/tui/draw/help.rs` | create | Where the two windows stand |
| `src/tui/app_brain/tests/keys.rs`, `motions.rs`, `palette.rs`, `hints.rs` | create | Tests on the running app |
| `src/tui/tests/keymap_sections/task_removal_confirmation.rs` | create | What stays of `link_and_task_removal.rs` |
| `src/tasks/shortcuts/table.rs` | delete | The table is typed now |
| `src/tui/draw_help.rs`, `src/tui/draw_palette.rs` | delete | Replaced by the toolkit's drawing |
| `src/tui/palette/model.rs`, `src/tui/palette/model_tests.rs` | delete | Replaced by `PaletteState` |
| `src/tui/tests/palette_sections/row_numbering.rs` | delete | The toolkit numbers the rows |
| `src/tui/tests/keymap_sections/alternate_scroll.rs`, `brain_tab_cycles_and_links.rs`, `brain_tab_selection.rs`, `count_entry.rs`, `count_lifecycle.rs`, `link_and_task_removal.rs`, `palette_and_quit.rs`, `view_shortcuts.rs` | delete | They tested the functions that go away |
| `src/tui/keymap.rs`, `src/tui/event_loop/`, `src/tui/handlers/` | change | They ask the tables |
| `src/tui/palette/`, `src/tui/overlay/mod.rs`, `src/tui/modal_state.rs`, `src/tui/search_view.rs` | change | The catalog and the two states |
| `src/tui/state/tasks.rs`, `src/tui/state/tasks/`, `src/tasks/render/`, `src/picker/view.rs`, `src/tree/view.rs`, `src/tui/draw/` | change | The grammar, and footers from the table |
| `tests/tui_dependencies_architecture/`, `tests/tui_state_aggregates_architecture/` | change | The new functions and fields |
| `AGENTS.md` and 7 files in `docs/` | change | The same, in words |

## Rules for this slice

- Every commit bumps brain's version, as its `AGENTS.md` asks: the patch number.
- What a person did yesterday still works. What changes is in the list below, and
  each line has a test.
- A key is added in `tui::keymap`, and its row in `tasks::shortcuts`. A test fails
  when only one of the two was done.
- Which commands there are, what they need and what they are called stay brain's.
- brain's guards read the source and stop at a character literal that is not
  ASCII: write `"…"`, not `'…'`.
- Do not run `cargo fmt` over the repository. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

What a person sees change:

- A count goes in front of every movement: `12g`, `12G`, `3 Ctrl+U`, `2 PgDn`. It
  was lost before `g`, `G`, half pages and pages.
- A letter with Alt or Ctrl is not the bare letter. `Alt+Q` quit brain, `Alt+T`
  changed the view and `Ctrl+G` jumped to the first task.
- A character typed with AltGr is text in every filter.
- The filter of the palette has a cursor, `Ctrl+W`, `Ctrl+U` and a paste.
- The palette no longer promises that a digit jumps. A digit is text there.
- `Ctrl+Backspace` is named where a task is removed, not the key of the window
  that follows it.
- A footer has whole hints and ends with `Alt+S all shortcuts`.
- The help has one row per key, scrolls also with `PgUp`, `PgDn`, `Home`, `End`,
  `g` and `G`, and says where it is.

### Task 1: One answer for who takes a key

**Files:** Create `src/tui/keymap/shell.rs`, `src/tui/keymap/shell/tests.rs`,
`src/tui/app_brain/tests/keys.rs`. Change `src/tui/keymap.rs`,
`src/tui/event_loop/run.rs`, `src/main_view.rs`, 5 test files, one guard,
`AGENTS.md`, 3 files in `docs/`. Delete three files in
`src/tui/tests/keymap_sections/`.

- [ ] **Step 1: Write the failing tests**

The first is about the running app: a character typed with AltGr goes into the
filter. The others say who takes a key and what it does. `shell/tests.rs` is
compiled once Step 3 declares its module.

Create `src/tui/app_brain/tests/keys.rs`:

```rust
//! What a key does in the whole app.

use crossterm::event::{Event, KeyEvent, KeyModifiers};

use super::colors::app;
use super::*;
use crate::tui::event_loop::update_application;

pub(super) fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) -> bool {
    update_application(app, &Event::Key(KeyEvent::new(code, modifiers)))
}

#[test]
fn a_character_typed_with_alt_gr_is_no_chord() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    // Windows reports AltGr as Ctrl and Alt.
    let alt_gr = KeyModifiers::CONTROL | KeyModifiers::ALT;

    press(&mut app, KeyCode::Char('p'), alt_gr);
    assert!(!app.overlay.is_open());
    press(&mut app, KeyCode::Char('p'), KeyModifiers::CONTROL);
    assert!(app.overlay.is_open());
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod input;
```

with:

```rust
mod input;
mod keys;
```

Create `src/tui/keymap/shell/tests.rs`:

```rust
//! Who takes a key, and the chords that work from more than one view.

use super::*;

const NOTHING_OPEN: KeyContext = KeyContext {
    is_window_open: false,
    has_error: false,
    focus: Panel::Tasks,
    num_tabs: 0,
};

fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, modifiers)
}

fn ctrl(letter: char) -> KeyEvent {
    key(KeyCode::Char(letter), KeyModifiers::CONTROL)
}

fn alt(letter: char) -> KeyEvent {
    key(KeyCode::Char(letter), KeyModifiers::ALT)
}

fn typed(character: char) -> KeyEvent {
    key(KeyCode::Char(character), KeyModifiers::NONE)
}

fn run(action: GlobalAction) -> ShellKey {
    ShellKey::Run(Command::Global(action))
}

#[test]
fn a_key_belongs_to_the_topmost_part_that_takes_it() {
    let window = KeyContext {
        is_window_open: true,
        has_error: true,
        ..NOTHING_OPEN
    };
    let error = KeyContext {
        has_error: true,
        ..NOTHING_OPEN
    };
    let escape = key(KeyCode::Esc, KeyModifiers::NONE);
    for (context, pressed, owner) in [
        (window, ctrl('q'), KeyOwner::QuitChord),
        (window, escape, KeyOwner::Window),
        (window, ctrl('t'), KeyOwner::Window),
        (window, typed('j'), KeyOwner::Window),
        (error, escape, KeyOwner::ErrorBanner),
        (error, typed('j'), KeyOwner::FocusedPanel),
        (NOTHING_OPEN, ctrl('t'), KeyOwner::Shell),
        (NOTHING_OPEN, escape, KeyOwner::FocusedPanel),
        (NOTHING_OPEN, typed('q'), KeyOwner::FocusedPanel),
        (NOTHING_OPEN, ctrl('c'), KeyOwner::FocusedPanel),
    ] {
        assert_eq!(find_key_owner(&pressed, context), owner, "{pressed:?}");
    }
}

#[test]
fn chords_for_the_brain_panel_work_from_either_panel_and_in_both_cases() {
    for (letter, shell_key) in [
        ('m', run(GlobalAction::MessageBrain)),
        ('x', ShellKey::CloseActiveSession),
        ('n', run(GlobalAction::NewConversation)),
    ] {
        for focus in [Panel::Tasks, Panel::Brain] {
            assert_eq!(find_shell_key(&ctrl(letter), focus), Some(shell_key));
        }
        let with_caps_lock = ctrl(letter.to_ascii_uppercase());
        assert_eq!(
            find_shell_key(&with_caps_lock, Panel::Tasks),
            Some(shell_key)
        );
    }
    for (letter, shell_key) in [
        ('s', run(GlobalAction::ShowShortcuts)),
        ('h', run(GlobalAction::FocusMainPanel)),
        ('l', run(GlobalAction::FocusBrainPanel)),
        ('u', ShellKey::ScrollHalfPage { is_up: true }),
        ('d', ShellKey::ScrollHalfPage { is_up: false }),
        ('[', run(GlobalAction::CycleBrainTab(false))),
        (']', run(GlobalAction::CycleBrainTab(true))),
    ] {
        for pressed in [alt(letter), alt(letter.to_ascii_uppercase())] {
            assert_eq!(find_shell_key(&pressed, Panel::Brain), Some(shell_key));
        }
    }
}

#[test]
fn the_agent_keeps_the_chords_that_are_for_the_main_view() {
    for (letter, shell_key) in [
        ('h', ShellKey::CycleMainView(Dir::Left)),
        ('l', ShellKey::CycleMainView(Dir::Right)),
        ('t', run(GlobalAction::ShowTasks)),
        ('b', run(GlobalAction::ShowBrainSearch)),
        ('e', run(GlobalAction::OpenFileExplorer)),
        ('p', ShellKey::OpenPalette),
        ('a', run(GlobalAction::OpenAgenda)),
    ] {
        assert_eq!(find_shell_key(&ctrl(letter), Panel::Tasks), Some(shell_key));
        assert_eq!(find_shell_key(&ctrl(letter), Panel::Brain), None);
    }
}

#[test]
fn shift_tells_a_message_about_a_task_from_the_panel_itself() {
    let modifiers = KeyModifiers::CONTROL | KeyModifiers::SHIFT;
    let about_task = ShellKey::Run(Command::Task(TaskCommand::MessageBrainAbout));
    // The kitty flags report either letter.
    for letter in ['m', 'M'] {
        let pressed = key(KeyCode::Char(letter), modifiers);
        assert_eq!(find_shell_key(&pressed, Panel::Tasks), Some(about_task));
        assert_eq!(find_shell_key(&pressed, Panel::Brain), None);
    }
}

#[test]
fn a_key_without_its_modifier_is_no_chord() {
    for character in ['m', 'M', 'h', '1', '[', ']', 's', 'u'] {
        assert_eq!(find_shell_key(&typed(character), Panel::Tasks), None);
    }
    for pressed in [alt('0'), alt('a'), ctrl('k'), ctrl('c')] {
        assert_eq!(find_shell_key(&pressed, Panel::Tasks), None);
    }
}

#[test]
fn tabs_and_scrolling_work_from_the_characters_option_types() {
    for (glyph, shell_key) in [
        ('\u{00a1}', ShellKey::SelectTab(0)),
        ('\u{2122}', ShellKey::SelectTab(1)),
        ('\u{00aa}', ShellKey::SelectTab(8)),
        ('\u{201c}', run(GlobalAction::CycleBrainTab(false))),
        ('\u{2018}', run(GlobalAction::CycleBrainTab(true))),
        ('\u{00a8}', ShellKey::ScrollHalfPage { is_up: true }),
        ('\u{0308}', ShellKey::ScrollHalfPage { is_up: true }),
        ('\u{2202}', ShellKey::ScrollHalfPage { is_up: false }),
    ] {
        assert_eq!(
            find_shell_key(&typed(glyph), Panel::Brain),
            Some(shell_key),
            "{glyph:?}"
        );
    }
}

#[test]
fn the_characters_option_types_for_other_chords_are_text() {
    // Option with h, l and s. The last one is a letter of German.
    for glyph in ['\u{02d9}', '\u{00ac}', '\u{00df}'] {
        assert_eq!(find_shell_key(&typed(glyph), Panel::Brain), None);
    }
}

#[test]
fn only_a_chord_for_a_tab_that_is_not_there_is_swallowed() {
    let one_tab = KeyContext {
        focus: Panel::Brain,
        num_tabs: 1,
        ..NOTHING_OPEN
    };
    for (context, pressed, owner) in [
        (one_tab, alt('1'), KeyOwner::Shell),
        (one_tab, alt('2'), KeyOwner::Shell),
        (one_tab, typed('\u{00a1}'), KeyOwner::Shell),
        // 50 pounds, typed on a Mac.
        (one_tab, typed('\u{00a3}'), KeyOwner::FocusedPanel),
        (NOTHING_OPEN, typed('\u{00a1}'), KeyOwner::FocusedPanel),
    ] {
        assert_eq!(find_key_owner(&pressed, context), owner, "{pressed:?}");
    }
}

#[test]
fn closing_a_session_is_a_chord_only_while_there_is_one() {
    let one_tab = KeyContext {
        num_tabs: 1,
        ..NOTHING_OPEN
    };
    assert_eq!(find_key_owner(&ctrl('x'), one_tab), KeyOwner::Shell);
    let without_a_session = find_key_owner(&ctrl('x'), NOTHING_OPEN);
    assert_eq!(without_a_session, KeyOwner::FocusedPanel);
}
```

In `tests/tui_dependencies_architecture/boundaries.rs`, replace:

```rust
fn direct_global_shortcuts_cross_the_application_mediator() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(root.join("src/tui/event_loop/run.rs"))
        .expect("read event loop source");
    let file = syn::parse_file(&source).expect("parse event loop source");
    let mut audit = DirectShortcutAudit::default();
    audit.visit_file(&file);

    assert!(
        audit.bypasses.is_empty(),
        "direct GlobalAction shortcuts bypass App::execute_global_action:\n{}",
        audit.bypasses.join("\n")
    );
    assert_eq!(
        audit.mediated,
        BTreeSet::from([
            "FocusBrainPanel".to_owned(),
            "FocusMainPanel".to_owned(),
            "MessageBrain".to_owned(),
            "NewConversation".to_owned(),
            "OpenAgenda".to_owned(),
            // Ctrl+E: a view jump, so it is mediated here beside Ctrl+T/Ctrl+B
            // rather than handled inside the brain-directory view.
            "OpenFileExplorer".to_owned(),
            "ShowBrainSearch".to_owned(),
            "ShowShortcuts".to_owned(),
            "ShowTasks".to_owned(),
        ]),
        "every direct GlobalAction shortcut must appear at the event-loop mediator boundary"
```

with:

```rust
fn the_shell_runs_a_chord_only_through_its_command() {
    let mut event_loop = CommandShortcutAudit::default();
    event_loop.visit_file(&parse_source("src/tui/event_loop/run.rs"));
    assert!(
        event_loop.bypasses.is_empty(),
        "the event loop does by itself what a command does:\n{}",
        event_loop.bypasses.join("\n")
    );
    assert_eq!(
        event_loop.actions,
        BTreeSet::new(),
        "the event loop picks a command by itself, where tui::keymap picks it"
    );

    let mut chords = CommandShortcutAudit::default();
    chords.visit_file(&parse_source("src/tui/keymap/shell.rs"));
    assert_eq!(
        chords.actions,
        BTreeSet::from(
            [
                "CycleBrainTab",
                "FocusBrainPanel",
                "FocusMainPanel",
                "MessageBrain",
                "NewConversation",
                "OpenAgenda",
                "OpenFileExplorer",
                "ShowBrainSearch",
                "ShowShortcuts",
                "ShowTasks",
            ]
            .map(str::to_owned)
        ),
        "every global command with a chord of the shell is in its tables"
```

In `tests/tui_dependencies_architecture/boundaries.rs`, replace:

```rust
#[derive(Default)]
struct DirectShortcutAudit {
    mediated: BTreeSet<String>,
```

with:

```rust
fn parse_source(path: &str) -> syn::File {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(root.join(path)).expect("read a source file");
    syn::parse_file(&source).expect("parse a source file")
}

/// The global commands a file names, and what it does without one.
#[derive(Default)]
struct CommandShortcutAudit {
    actions: BTreeSet<String>,
```

In `tests/tui_dependencies_architecture/boundaries.rs`, replace:

```rust
impl<'ast> Visit<'ast> for DirectShortcutAudit {
```

with:

```rust
impl<'ast> Visit<'ast> for CommandShortcutAudit {
```

In `tests/tui_dependencies_architecture/boundaries.rs`, replace:

```rust
        if method == "execute_global_action"
            && let Some(action) = call.args.first().and_then(global_action_variant)
        {
            self.mediated.insert(action);
        }
        syn::visit::visit_expr_method_call(self, call);
```

with:

```rust
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        self.actions.extend(global_action_variant(path));
        syn::visit::visit_path(self, path);
```

In `tests/tui_dependencies_architecture/boundaries.rs`, replace:

```rust
fn global_action_variant(expression: &syn::Expr) -> Option<String> {
    let syn::Expr::Path(path) = expression else {
        return None;
    };
    let mut segments = path.path.segments.iter().rev();
```

with:

```rust
fn global_action_variant(path: &syn::Path) -> Option<String> {
    let mut segments = path.segments.iter().rev();
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib tests::keys
cargo test --profile fast-test --test tui_dependencies_architecture
```

Expected: FAIL. `a_character_typed_with_alt_gr_is_no_chord` finds a window that the
character opened, and the guard lists ten commands the event loop picks by itself.

- [ ] **Step 3: Say it in one place**

Create `src/tui/keymap/shell.rs`:

```rust
//! Who a key belongs to, and what the chords of the shell do.
//!
//! A key goes to the topmost [`KeyOwner`] that takes it. The agent in the
//! brain panel gets what is left while its panel has the focus, so it never
//! sees a chord of brain's own.

use std::sync::LazyLock;

use avandar_tui_kit::widgets::command::{
    KeyChord, KeyClaim, KeyLayer, MotionTable, decode_alt_key, find_key_layer,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::main_view::Dir;
use crate::tui::action::GlobalAction;
use crate::tui::model::Panel;
use crate::tui::palette::{Command, TaskCommand};

/// The parts of brain that take keys, from the top down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyOwner {
    /// Leaving works from everywhere, also from an open window.
    QuitChord,
    /// The open window takes every key.
    Window,
    /// An error is dismissed before Esc means anything else.
    ErrorBanner,
    /// The chords that work whatever the focused panel shows.
    Shell,
    /// The agent, or the main view that is showing.
    FocusedPanel,
}

/// What is on the screen that decides who takes a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyContext {
    pub(crate) is_window_open: bool,
    pub(crate) has_error: bool,
    pub(crate) focus: Panel,
    /// The tabs of the brain panel. Without one there is no brain panel.
    pub(crate) num_tabs: usize,
}

/// What a chord of the shell does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShellKey {
    /// Runs the command its palette row runs.
    Run(Command),
    /// Closes the session on the screen. The command asks which one.
    CloseActiveSession,
    OpenPalette,
    CycleMainView(Dir),
    /// A tab of the brain panel by its place in the strip, from 0.
    SelectTab(usize),
    ScrollHalfPage {
        is_up: bool,
    },
}

/// The panel that has to have the focus for a chord to work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    EitherPanel,
    /// In the brain panel the chord is the agent's.
    MainPanel,
}

/// Most of them need no more than one byte, so they work in every terminal.
/// Letters on Ctrl match in both cases.
static SHELL_KEYS: LazyLock<MotionTable<(Reach, ShellKey)>> = LazyLock::new(|| {
    let run = |action| ShellKey::Run(Command::Global(action));
    let about_task = ShellKey::Run(Command::Task(TaskCommand::MessageBrainAbout));
    // Only the kitty flags tell this one from Ctrl+M.
    let ctrl_shift_m = KeyChord::new(
        KeyCode::Char('m'),
        KeyModifiers::CONTROL.union(KeyModifiers::SHIFT),
    );
    let from_either_panel = [
        (KeyChord::ctrl('m'), run(GlobalAction::MessageBrain)),
        (KeyChord::ctrl('x'), ShellKey::CloseActiveSession),
        (KeyChord::ctrl('n'), run(GlobalAction::NewConversation)),
    ]
    .into_iter()
    .chain(alt_letter('s', run(GlobalAction::ShowShortcuts)))
    .chain(alt_letter('h', run(GlobalAction::FocusMainPanel)))
    .chain(alt_letter('l', run(GlobalAction::FocusBrainPanel)));
    let from_the_main_panel = [
        (KeyChord::ctrl('h'), ShellKey::CycleMainView(Dir::Left)),
        (KeyChord::ctrl('l'), ShellKey::CycleMainView(Dir::Right)),
        (KeyChord::ctrl('t'), run(GlobalAction::ShowTasks)),
        (KeyChord::ctrl('b'), run(GlobalAction::ShowBrainSearch)),
        (KeyChord::ctrl('e'), run(GlobalAction::OpenFileExplorer)),
        (KeyChord::ctrl('p'), ShellKey::OpenPalette),
        (KeyChord::ctrl('a'), run(GlobalAction::OpenAgenda)),
        (ctrl_shift_m, about_task),
    ];
    let within = |reach| move |(chord, key)| (chord, (reach, key));
    MotionTable::new(from_either_panel.map(within(Reach::EitherPanel)))
        .with_bindings(from_the_main_panel.map(within(Reach::MainPanel)))
});

/// Tabs and scrolling, also as the characters Option types on a Mac whose
/// terminal does not send Alt. The letters above are left out of that: their
/// characters are ordinary text in an agent's prompt.
static OPTION_KEYS: LazyLock<MotionTable<ShellKey>> = LazyLock::new(|| {
    let cycle = |forward| ShellKey::Run(Command::Global(GlobalAction::CycleBrainTab(forward)));
    let tabs = ('1'..='9')
        .enumerate()
        .map(|(slot, digit)| (KeyChord::alt(digit), ShellKey::SelectTab(slot)));
    MotionTable::new([
        (KeyChord::alt(']'), cycle(true)),
        (KeyChord::alt('['), cycle(false)),
    ])
    .with_bindings(tabs)
    .with_bindings(alt_letter('u', ShellKey::ScrollHalfPage { is_up: true }))
    .with_bindings(alt_letter('d', ShellKey::ScrollHalfPage { is_up: false }))
    .with_option_glyphs()
});

/// A letter on Alt in both cases, for Caps Lock and Shift.
fn alt_letter(letter: char, key: ShellKey) -> [(KeyChord, ShellKey); 2] {
    [letter, letter.to_ascii_uppercase()].map(|letter| (KeyChord::alt(letter), key))
}

/// The topmost part that takes `key`.
pub(crate) fn find_key_owner(key: &KeyEvent, context: KeyContext) -> KeyOwner {
    let is_quit_chord = |key: &KeyEvent| KeyChord::ctrl('q').matches(key);
    let dismisses_error =
        |key: &KeyEvent| context.has_error && KeyChord::plain(KeyCode::Esc).matches(key);
    let is_shell_key = |key: &KeyEvent| is_shell_key(key, context);
    let layers = [
        (KeyOwner::QuitChord, KeyClaim::Keys(&is_quit_chord)),
        (
            KeyOwner::Window,
            KeyClaim::when_open(context.is_window_open),
        ),
        (KeyOwner::ErrorBanner, KeyClaim::Keys(&dismisses_error)),
        (KeyOwner::Shell, KeyClaim::Keys(&is_shell_key)),
    ]
    .map(|(id, claim)| KeyLayer { id, claim });
    find_key_layer(key, &layers).unwrap_or(KeyOwner::FocusedPanel)
}

/// What `key` does as a chord of the shell while `focus` has the focus.
pub(crate) fn find_shell_key(key: &KeyEvent, focus: Panel) -> Option<ShellKey> {
    SHELL_KEYS
        .motion_for(key)
        .filter(|(reach, _)| *reach == Reach::EitherPanel || focus == Panel::Tasks)
        .map(|(_, shell_key)| *shell_key)
        .or_else(|| OPTION_KEYS.motion_for(key).copied())
}

/// Whether the shell takes `key`. A chord for a tab that is not there is still
/// a chord. The character Option types for it is text, so without such a tab
/// it goes to the panel.
fn is_shell_key(key: &KeyEvent, context: KeyContext) -> bool {
    match find_shell_key(key, context.focus) {
        None => false,
        Some(ShellKey::CloseActiveSession) => context.num_tabs > 0,
        Some(ShellKey::SelectTab(slot)) => {
            slot < context.num_tabs || decode_alt_key(key).is_some_and(|alt| alt.is_from_chord)
        }
        Some(_) => true,
    }
}

#[cfg(test)]
mod tests;
```

In `src/tui/keymap.rs`, replace:

```rust
//! Pure key-decision helpers (no `App` mutation).

use crate::tasks::view::View;
use crossterm::event::{KeyCode, KeyModifiers};
```

with:

```rust
//! What each key does, decided without the app.
//!
//! [`shell`] has the order in which the parts of brain get a key, and the
//! chords that work from more than one view. The helpers here are for one view
//! or one dialog.

mod shell;

use crossterm::event::KeyCode;
```

In `src/tui/keymap.rs`, replace:

```rust
use super::model::Panel;
```

with:

```rust
use super::model::Panel;
use crate::tasks::view::View;

pub(crate) use shell::{KeyContext, KeyOwner, ShellKey, find_key_owner, find_shell_key};
```

In `src/tui/keymap.rs`, delete:

```rust
/// Whether a Ctrl-modified keystroke opens the global command palette.
/// Bound to `Ctrl+P`; `Ctrl+K` was retired so it stays available as a
/// palette-internal up-navigation alias.
pub(crate) fn ctrl_opens_palette(code: KeyCode) -> bool {
    matches!(code, KeyCode::Char('p' | 'P'))
}

/// Whether a keystroke is the unconditional "quit the whole shell" chord.
/// Bound to `Ctrl+Q` (`0x11`, so no kitty-protocol dependency). Intercepted
/// before modal routing and panel dispatch so nothing can swallow it: it
/// quits from either panel and even while a modal is open — unlike bare `q` /
/// `Ctrl+C`, which stay contextual (dismiss modals, quit only from the tasks
/// panel's normal mode, forwarded to claude in the brain panel).
pub(crate) fn ctrl_quits(code: KeyCode, ctrl: bool) -> bool {
    ctrl && matches!(code, KeyCode::Char('q' | 'Q'))
}

/// Whether a keystroke scrolls the focused panel by a half page. Normally this
/// is `Alt+U` / `Alt+D`. In richer keyboard modes on macOS, Option can surface
/// as the produced glyph instead of an Alt-modified ASCII key, so accept those
/// equivalent glyphs too.
#[must_use]
pub(crate) fn alt_scroll_direction(code: KeyCode, modifiers: KeyModifiers) -> Option<bool> {
    let modified = modifiers.intersects(KeyModifiers::ALT | KeyModifiers::META);
    match code {
        KeyCode::Char('u' | 'U') if modified => Some(true),
        KeyCode::Char('d' | 'D') if modified => Some(false),
        KeyCode::Char('\u{00a8}' | '\u{0308}') => Some(true),
        KeyCode::Char('\u{2202}') => Some(false),
        _ => None,
    }
}

/// A brain-panel tab a keystroke asks for: which slot, and whether it arrived as
/// a deliberate `Alt`-modified chord.
///
/// The distinction decides what happens when the slot holds no tab. A chord is a
/// tab request that simply missed, so the shell swallows it. A bare
/// Option-produced glyph is *also* ordinary text (`£50`), so it must reach the
/// panel rather than vanish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BrainTabSlot {
    pub(crate) index: usize,
    pub(crate) from_chord: bool,
}

/// Which brain-panel tab *slot* a keystroke selects, if any: `0` for `Alt+1` (the
/// main session) and `n` for `Alt+<n+1>` (the nth open skill session). The caller
/// resolves a slot against the tabs actually open, so an unoccupied digit selects
/// nothing. We use `Alt+digit` rather than `Ctrl+digit` because most terminals
/// don't distinguish `Ctrl+1` from a bare `1` (only the kitty keyboard protocol
/// does), whereas `Alt+digit` arrives as a distinct Meta sequence everywhere. On
/// macOS layouts where Option surfaces the produced glyph instead of an
/// Alt-modified ASCII digit, accept the `Option+<digit>` glyphs too — flagged as
/// not-a-chord, since those glyphs are typeable characters in their own right.
#[must_use]
pub(crate) fn alt_selects_brain_tab_slot(
    code: KeyCode,
    modifiers: KeyModifiers,
) -> Option<BrainTabSlot> {
    let modified = modifiers.intersects(KeyModifiers::ALT | KeyModifiers::META);
    match code {
        KeyCode::Char(digit @ '1'..='9') if modified => Some(BrainTabSlot {
            index: digit.to_digit(10)? as usize - 1,
            from_chord: true,
        }),
        // macOS US-layout Option+1..Option+9 glyphs, in digit order.
        KeyCode::Char(glyph) => MAC_OPTION_DIGIT_GLYPHS
            .iter()
            .position(|&candidate| candidate == glyph)
            .map(|index| BrainTabSlot {
                index,
                from_chord: false,
            }),
        _ => None,
    }
}

/// The glyphs a macOS US layout produces for `Option+1` … `Option+9`, in digit
/// order, for terminals that send the glyph instead of an Alt-modified digit.
const MAC_OPTION_DIGIT_GLYPHS: [char; 9] = [
    '\u{00a1}', // ¡
    '\u{2122}', // ™
    '\u{00a3}', // £
    '\u{00a2}', // ¢
    '\u{221e}', // ∞
    '\u{00a7}', // §
    '\u{00b6}', // ¶
    '\u{2022}', // •
    '\u{00aa}', // ª
];

/// Whether a keystroke cycles the brain-panel tab, and in which direction:
/// `Some(true)` = next (`Alt+]`), `Some(false)` = previous (`Alt+[`). This is
/// the *reliable* tab switch: unlike `Alt+digit` (which many terminals can't
/// distinguish from a bare digit), the bracket keys resolve either as an
/// Alt-modified `[` / `]` or, on macOS US layouts with Option-as-glyph, as the
/// Option-produced smart-quote glyphs — both of which we accept. The order is
/// the tab strip's: the main session, then each open skill session.
#[must_use]
pub(crate) fn alt_cycles_brain_tab(code: KeyCode, modifiers: KeyModifiers) -> Option<bool> {
    let modified = modifiers.intersects(KeyModifiers::ALT | KeyModifiers::META);
    match code {
        KeyCode::Char(']') if modified => Some(true),
        KeyCode::Char('[') if modified => Some(false),
        // macOS US-layout Option+] (‘ U+2018) / Option+[ (“ U+201C).
        KeyCode::Char('\u{2018}') => Some(true),
        KeyCode::Char('\u{201C}') => Some(false),
        _ => None,
    }
}

```

In `src/tui/keymap.rs`, delete:

```rust
}

/// Whether a keystroke opens (or focuses) the persistent brain panel. Bound
/// to `Ctrl+M` *without* Shift. Many terminals encode Ctrl+M identically to
/// `Enter` (both → 0x0D), so this only fires distinctly under the kitty
/// keyboard protocol; without it, Ctrl+M collapses to `Enter`. The `!shift`
/// guard keeps it distinct from its Shift-modified sibling
/// [`ctrl_messages_brain_about_task`]. We match both `'m'` and `'M'` because
/// terminals differ on whether they report the shifted glyph.
pub(crate) fn ctrl_opens_brain(code: KeyCode, ctrl: bool, shift: bool) -> bool {
    ctrl && !shift && matches!(code, KeyCode::Char('m' | 'M'))
}

/// Whether a keystroke fires the task-scoped "message brain about this task"
/// action. Bound to `Ctrl+Shift+M` — the Shift-modified sibling of
/// [`ctrl_opens_brain`]. Telling the two apart requires the kitty keyboard
/// protocol's modifier reporting; on terminals without it, Ctrl+Shift+M
/// collapses to `Enter` and the palette / task-actions modal is the fallback.
pub(crate) fn ctrl_messages_brain_about_task(code: KeyCode, ctrl: bool, shift: bool) -> bool {
    ctrl && shift && matches!(code, KeyCode::Char('m' | 'M'))
```

In `src/tui/event_loop/run.rs`, replace:

```rust
//! The event loop: run one runtime tick, draw, poll for input, and dispatch
//! each keystroke through the fixed precedence: app-level quit request → modal
//! overlays → panel-close/new chords → focus/scroll chords → app-level view
//! switches → palette/brain/agenda accelerators → the focused panel/view.
//!
//! Every accelerator here runs the same [`GlobalAction`] or
//! [`Command`](crate::tui::palette::Command) its palette row runs, so a key and
//! its row can never drift apart.
```

with:

```rust
//! The event loop: run one runtime tick, draw, poll for input, and hand each
//! key to the part of brain it belongs to, which `tui::keymap` decides.
//!
//! A chord of the shell runs the same [`Command`](crate::tui::palette::Command)
//! its palette row runs, so a key and its row can never drift apart.
```

In `src/tui/event_loop/run.rs`, replace:

```rust
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent};

use crate::main_view::{self, MainView};
use crate::tui::App;
use crate::tui::action::GlobalAction;
```

with:

```rust
use crossterm::event::{Event, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent};

use crate::main_view::{Dir, MainView};
use crate::tui::App;
```

In `src/tui/event_loop/run.rs`, replace:

```rust
    alt_cycles_brain_tab, alt_scroll_direction, alt_selects_brain_tab_slot,
    ctrl_messages_brain_about_task, ctrl_opens_brain, ctrl_opens_palette, ctrl_quits,
    is_count_relevant_key,
```

with:

```rust
    KeyContext, KeyOwner, ShellKey, find_key_owner, find_shell_key, is_count_relevant_key,
```

In `src/tui/event_loop/run.rs`, replace:

```rust
use crate::tui::palette::{Command, CommandPaletteState, TaskCommand};
```

with:

```rust
use crate::tui::palette::CommandPaletteState;
```

In `src/tui/event_loop/run.rs`, replace:

```rust
    // App-level quit is available from every surface, including modals.
    // All exit routes still wait for accepted task changes to settle.
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    if ctrl_quits(k.code, ctrl) {
        return app.task_changes_allow_quit().then_some(TuiExit::Quit);
    }

    // The palette's "Quit brain" and "Restart brain" rows leave through the
    // same task-settlement gate as `Ctrl+Q`.
```

with:

```rust
    // Every way out, the palette's "Quit brain" and "Restart brain" rows
    // among them, waits for accepted task changes to settle.
```

In `src/tui/event_loop/run.rs`, replace:

```rust
fn dispatch_key(app: &mut App, k: &KeyEvent) -> bool {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let alt = k.modifiers.contains(KeyModifiers::ALT);
    let shift = k.modifiers.contains(KeyModifiers::SHIFT);

    // Any keystroke clears a transient flash from the previous action,
    // so the status line never lingers across user interactions.
```

with:

```rust
/// Gives a key to the part of brain it belongs to. `true` asks to leave.
fn dispatch_key(app: &mut App, k: &KeyEvent) -> bool {
    let owner = find_key_owner(k, key_context(app));
    // A flash is about the last action, so the next key ends it.
```

In `src/tui/event_loop/run.rs`, replace:

```rust
    let preserves_count = app.shell.focus() == Panel::Tasks
        && !app.tasks.is_searching()
        && !app.overlay.is_open()
```

with:

```rust
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let preserves_count = owner == KeyOwner::FocusedPanel
        && app.shell.focus() == Panel::Tasks
        && !app.tasks.is_searching()
```

In `src/tui/event_loop/run.rs`, replace:

```rust
    // Modal overlays take all input, resolved before any panel / chord /
    // leader handling.
    if route_modal_key(app, k, ctrl) {
        return false;
    }

    if main_view::esc_dismisses_error(k.code) && app.status.dismiss_error() {
        return false;
    }

    // Ctrl+M (no Shift) opens or focuses Main from either pane with no text.
    if ctrl_opens_brain(k.code, ctrl, shift) {
        app.execute_global_action(GlobalAction::MessageBrain);
        return false;
    }

    // Ctrl+X closes the active admitted session from either panel through the
    // shared session-close dispatcher.
    if ctrl && matches!(k.code, KeyCode::Char('x' | 'X')) && app.brain.any_panel_visible() {
        app.close_active_session();
        return false;
    }

    // Ctrl+N starts a new agent session in the brain panel through the
    // selected adapter's semantic new-session sequence.
    // Intercepted before forwarding so it fires from either panel.
    if ctrl && matches!(k.code, KeyCode::Char('n' | 'N')) {
        app.execute_global_action(GlobalAction::NewConversation);
        return false;
    }

    // Alt+S opens the keyboard-shortcuts help modal. Bound to Alt+S (not a
    // bare key) so a literal `s` still types into the always-filtering
    // brain-search view; the Meta sequence is distinct on every terminal,
    // no kitty protocol needed.
    if main_view::alt_opens_help(k.code, alt) {
        app.execute_global_action(GlobalAction::ShowShortcuts);
        return false;
    }

    // Alt+H / Alt+L cycle panel focus. Alt+H always returns focus to the
    // tasks panel, the reliable way back from the brain panel, where
    // every other key (Space, arrows) is forwarded to the agent's input.
    // Alt+L focuses the brain panel when one is open (no-op otherwise).
    // We use Alt+letter rather than a Space leader or Alt+arrow because
    // both of those collide with editing inside the agent's prompt.
    if alt {
        match k.code {
            KeyCode::Char('h' | 'H') => {
                app.execute_global_action(GlobalAction::FocusMainPanel);
                return false;
            }
            KeyCode::Char('l' | 'L') => {
                app.execute_global_action(GlobalAction::FocusBrainPanel);
                return false;
            }
            _ => {}
        }
    }
    // Alt+1 selects Main and Alt+<n> the corresponding additional tab,
    // focusing the panel from either side. Handled before the
    // panel-key dispatch so they work while the brain panel is focused
    // (where a bare digit types into the agent). A digit with no tab behind
    // it is a no-op. Some macOS layouts surface the Option glyph instead of
    // an Alt-modified digit, which the classifier accepts.
    // A deliberate Alt chord is consumed either way (a tab request that
    // missed is still a tab request). A bare Option-produced glyph is also a
    // typeable character, so when it selects nothing it must fall through to
    // the panel rather than vanish.
    if let Some(slot) = alt_selects_brain_tab_slot(k.code, k.modifiers)
        && (app.select_brain_tab_slot(slot.index) || slot.from_chord)
    {
        return false;
    }
    // Alt+[ / Alt+] cycle the brain-panel tab (previous / next). The
    // reliable switch: terminal Alt+digit handling above is flaky, while
    // the bracket keys resolve either as Alt-modified brackets or the macOS
    // Option smart-quote glyphs. From either panel.
    if let Some(forward) = alt_cycles_brain_tab(k.code, k.modifiers) {
        app.execute_global_action(GlobalAction::CycleBrainTab(forward));
        return false;
    }
    // Alt+U / Alt+D scroll the focused panel a half-page up / down.
    // Handled here (before the panel-key dispatch below forwards to the
    // child agent) so they work even while the brain panel is focused or
    // the search filter is active. Some terminals report macOS Option
    // glyphs instead of Alt-modified ASCII in richer keyboard modes.
    if let Some(up) = alt_scroll_direction(k.code, k.modifiers) {
        app.scroll_focused_half_page(up);
        return false;
    }

    if app.shell.focus() == Panel::Tasks && main_panel_accelerator(app, k, ctrl, shift) {
        return false;
    }

    match app.shell.focus() {
        // The brain panel routes to whichever tab is active: an additional
        // session gets a plain forwarder; the main session keeps the
        // receiver/turn-aware handler.
        Panel::Brain => match app.effective_brain_tab() {
            Some(BrainTab::Session(_)) => {
                handle_session_tab_input(app, AgentInput::Key(k));
                false
            }
            Some(BrainTab::Main) => {
                handle_brain_input(app, AgentInput::Key(k));
                false
            }
            None => {
                app.shell.focus_tasks();
                false
            }
        },
        // The main panel routes to whichever main view is showing. The
        // tasks view has its own normal/search modes; the brain-directory
        // view routes on to whichever sub-view is in front, the
        // always-filtering picker or the directory tree.
        Panel::Tasks => match app.shell.main_view() {
            MainView::BrainSearch => {
                let effect = match app.shell.brain_dir_view() {
                    BrainDirView::Search => handle_search_view_key(&mut app.shell, k, ctrl, alt),
                    BrainDirView::Tree => handle_tree_view_key(&mut app.shell, k, ctrl, alt),
                };
                apply_brain_dir_effect(app, effect)
            }
            MainView::Logs => handle_logs_key(&mut app.shell, k.code, ctrl),
            MainView::Tasks if app.tasks.is_searching() => {
                match handle_search_key(&mut app.tasks, k.code, ctrl) {
                    TaskSearchEffect::None => false,
                    TaskSearchEffect::DelegateNormal => handle_normal_key(app, k.code, ctrl),
                }
            }
            MainView::Tasks => handle_normal_key(app, k.code, ctrl),
        },
```

with:

```rust
    match owner {
        KeyOwner::QuitChord => return true,
        KeyOwner::Window => {
            route_modal_key(app, k, ctrl);
        }
        KeyOwner::ErrorBanner => {
            app.status.dismiss_error();
        }
        KeyOwner::Shell => {
            if let Some(shell_key) = find_shell_key(k, app.shell.focus()) {
                run_shell_key(app, shell_key);
            }
        }
        KeyOwner::FocusedPanel => return handle_panel_key(app, k),
    }
    false
}

fn key_context(app: &App) -> KeyContext {
    KeyContext {
        is_window_open: app.overlay.is_open(),
        has_error: app.status.error().is_some(),
        focus: app.shell.focus(),
        num_tabs: app.brain.projected_handles().len(),
```

In `src/tui/event_loop/run.rs`, replace:

```rust
/// The accelerators that only fire while the main panel has focus, so the
/// brain panel keeps the agent's own readline chords when it is focused.
/// Returns whether the key was consumed.
fn main_panel_accelerator(app: &mut App, k: &KeyEvent, ctrl: bool, shift: bool) -> bool {
    // Ctrl+H / Ctrl+L cycle the main view left / right; Ctrl+T, Ctrl+B and
    // Ctrl+E jump straight to one. The brain panel stays open across a switch.
    if let Some(dir) = main_view::ctrl_cycles_view(k.code, ctrl) {
        app.shell.cycle_main_view(dir);
        // Cycling into the logs view must never land on a blank panel: load
        // this run's log the first time.
        if app.shell.main_view() == MainView::Logs && app.shell.logs_view_mut().is_none() {
            app.show_logs_view(LogKind::Brain);
        }
        return true;
    }
    if let Some(view) = main_view::ctrl_jumps_view(k.code, ctrl) {
        match view {
            MainView::Tasks => app.execute_global_action(GlobalAction::ShowTasks),
            MainView::BrainSearch | MainView::Logs => {
                app.execute_global_action(GlobalAction::ShowBrainSearch);
            }
        }
        return true;
    }
    if main_view::ctrl_opens_explorer(k.code, ctrl) {
        app.execute_global_action(GlobalAction::OpenFileExplorer);
        return true;
    }

    // Ctrl+P opens the one global command palette, from whichever main view is
    // showing. In the brain panel it stays a readline binding for the child.
    if ctrl && ctrl_opens_palette(k.code) {
        let context = app.palette_context();
        let _ = app
            .overlay
            .open(Overlay::CommandPalette(CommandPaletteState::new(&context)));
        return true;
    }

    // Ctrl+A: open today's agenda, offering to generate it when missing. In
    // the brain panel Ctrl+A is the readline "beginning of line" binding and
    // we don't want to steal it from the child.
    if ctrl && matches!(k.code, KeyCode::Char('a' | 'A')) {
        app.execute_global_action(GlobalAction::OpenAgenda);
        return true;
    }

    // Ctrl+Shift+M: the task-scoped counterpart to Ctrl+M. Telling it apart
    // from the bare chord relies on the kitty protocol reporting Shift;
    // without it, Ctrl+Shift+M collapses to Enter and the palette is the
    // fallback. With nothing highlighted it asks which task, exactly as the
    // palette row does.
    if ctrl_messages_brain_about_task(k.code, ctrl, shift) {
        app.execute_command(Command::Task(TaskCommand::MessageBrainAbout));
        return true;
    }

    false
```

with:

```rust
fn run_shell_key(app: &mut App, shell_key: ShellKey) {
    match shell_key {
        ShellKey::Run(command) => app.execute_command(command),
        ShellKey::CloseActiveSession => app.close_active_session(),
        ShellKey::OpenPalette => {
            let context = app.palette_context();
            let _ = app
                .overlay
                .open(Overlay::CommandPalette(CommandPaletteState::new(&context)));
        }
        ShellKey::CycleMainView(direction) => cycle_main_view(app, direction),
        ShellKey::SelectTab(slot) => {
            app.select_brain_tab_slot(slot);
        }
        ShellKey::ScrollHalfPage { is_up } => app.scroll_focused_half_page(is_up),
    }
}

/// Shows the main view beside this one. The brain panel stays open.
fn cycle_main_view(app: &mut App, direction: Dir) {
    app.shell.cycle_main_view(direction);
    // The logs are read when they are first shown.
    if app.shell.main_view() == MainView::Logs && app.shell.logs_view_mut().is_none() {
        app.show_logs_view(LogKind::Brain);
    }
}

/// Hands a key that is no chord of the shell to the focused panel.
fn handle_panel_key(app: &mut App, k: &KeyEvent) -> bool {
    match app.shell.focus() {
        Panel::Brain => {
            match app.effective_brain_tab() {
                Some(BrainTab::Session(_)) => handle_session_tab_input(app, AgentInput::Key(k)),
                Some(BrainTab::Main) => handle_brain_input(app, AgentInput::Key(k)),
                None => app.shell.focus_tasks(),
            }
            false
        }
        Panel::Tasks => handle_main_view_key(app, k),
    }
}

/// Hands a key to the main view that is showing. The brain directory routes on
/// to whichever sub-view is in front.
fn handle_main_view_key(app: &mut App, k: &KeyEvent) -> bool {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let alt = k.modifiers.contains(KeyModifiers::ALT);
    match app.shell.main_view() {
        MainView::BrainSearch => {
            let effect = match app.shell.brain_dir_view() {
                BrainDirView::Search => handle_search_view_key(&mut app.shell, k, ctrl, alt),
                BrainDirView::Tree => handle_tree_view_key(&mut app.shell, k, ctrl, alt),
            };
            apply_brain_dir_effect(app, effect)
        }
        MainView::Logs => handle_logs_key(&mut app.shell, k.code, ctrl),
        MainView::Tasks if app.tasks.is_searching() => {
            match handle_search_key(&mut app.tasks, k.code, ctrl) {
                TaskSearchEffect::None => false,
                TaskSearchEffect::DelegateNormal => handle_normal_key(app, k.code, ctrl),
            }
        }
        MainView::Tasks => handle_normal_key(app, k.code, ctrl),
    }
```

In `src/main_view.rs`, replace:

```rust
//! The app-level "main view" axis and its view-switching key decisions.
```

with:

```rust
//! The app-level "main view" axis.
```

In `src/main_view.rs`, replace:

```rust
//! module owns the pure logic for that axis: the [`MainView`] enum, cycling
//! ([`MainView::step`]), and the pure key-classifiers that map a keystroke to
//! a view switch. The `App` applies the result; nothing here mutates state.

use crossterm::event::KeyCode;
```

with:

```rust
//! module owns the pure logic for that axis: the [`MainView`] enum and cycling
//! ([`MainView::step`]). `tui::keymap` has the keys. The `App` applies the
//! result; nothing here mutates state.
```

In `src/main_view.rs`, delete:

```rust
/// Whether a keystroke cycles the main view, and in which direction.
///
/// `Ctrl+H` → [`Dir::Left`], `Ctrl+L` → [`Dir::Right`]. `None` for anything
/// else. Matches both cases of the letter since terminals differ on whether
/// they report the shifted glyph. Note: `Ctrl+H` is `0x08` (BS) and collapses
/// to a bare `Backspace` on terminals without the kitty keyboard protocol;
/// there the palette's "cycle view" rows are the fallback.
#[must_use]
pub const fn ctrl_cycles_view(code: KeyCode, ctrl: bool) -> Option<Dir> {
    if !ctrl {
        return None;
    }
    match code {
        KeyCode::Char('h' | 'H') => Some(Dir::Left),
        KeyCode::Char('l' | 'L') => Some(Dir::Right),
        _ => None,
    }
}

/// Whether a keystroke jumps directly to a specific main view.
///
/// `Ctrl+T` → [`MainView::Tasks`], `Ctrl+B` → [`MainView::BrainSearch`].
/// `None` for anything else.
#[must_use]
pub const fn ctrl_jumps_view(code: KeyCode, ctrl: bool) -> Option<MainView> {
    if !ctrl {
        return None;
    }
    match code {
        KeyCode::Char('t' | 'T') => Some(MainView::Tasks),
        KeyCode::Char('b' | 'B') => Some(MainView::BrainSearch),
        _ => None,
    }
}

/// Whether a keystroke opens the file explorer.
///
/// `Ctrl+E` is a view jump like `Ctrl+T` / `Ctrl+B`, not a brain-directory
/// binding: it carries no cursor and no scope, so reaching it from the tasks
/// view should not mean pressing `Ctrl+B` first. Matches both cases since
/// terminals differ on the reported glyph.
#[must_use]
pub const fn ctrl_opens_explorer(code: KeyCode, ctrl: bool) -> bool {
    ctrl && matches!(code, KeyCode::Char('e' | 'E'))
}

/// Whether a keystroke opens the shortcuts help modal.
///
/// Bound to `Alt+S` (not a bare key), so that in the always-filtering
/// brain-search view a literal `s` still types into the fuzzy query. `Alt+S`
/// arrives as a distinct Meta sequence on every terminal, so it never depends
/// on the kitty protocol. Matches both cases since terminals differ on the
/// reported glyph.
#[must_use]
pub const fn alt_opens_help(code: KeyCode, alt: bool) -> bool {
    alt && matches!(code, KeyCode::Char('s' | 'S'))
}

/// Esc acknowledges a pending error after any captive modal has handled input.
#[must_use]
pub(crate) const fn esc_dismisses_error(code: KeyCode) -> bool {
    matches!(code, KeyCode::Esc)
}

```

In `src/main_view.rs`, delete:

```rust
    }

    #[test]
    fn ctrl_h_cycles_left_and_ctrl_l_cycles_right() {
        assert_eq!(ctrl_cycles_view(KeyCode::Char('h'), true), Some(Dir::Left));
        assert_eq!(ctrl_cycles_view(KeyCode::Char('H'), true), Some(Dir::Left));
        assert_eq!(ctrl_cycles_view(KeyCode::Char('l'), true), Some(Dir::Right));
        assert_eq!(ctrl_cycles_view(KeyCode::Char('L'), true), Some(Dir::Right));
    }

    #[test]
    fn cycle_view_requires_ctrl_and_ignores_other_keys() {
        assert_eq!(ctrl_cycles_view(KeyCode::Char('h'), false), None);
        assert_eq!(ctrl_cycles_view(KeyCode::Char('l'), false), None);
        assert_eq!(ctrl_cycles_view(KeyCode::Char('j'), true), None);
    }

    #[test]
    fn ctrl_t_jumps_to_tasks_and_ctrl_b_jumps_to_brain() {
        assert_eq!(
            ctrl_jumps_view(KeyCode::Char('t'), true),
            Some(MainView::Tasks)
        );
        assert_eq!(
            ctrl_jumps_view(KeyCode::Char('T'), true),
            Some(MainView::Tasks)
        );
        assert_eq!(
            ctrl_jumps_view(KeyCode::Char('b'), true),
            Some(MainView::BrainSearch)
        );
        assert_eq!(
            ctrl_jumps_view(KeyCode::Char('B'), true),
            Some(MainView::BrainSearch)
        );
    }

    #[test]
    fn jump_view_requires_ctrl_and_ignores_other_keys() {
        assert_eq!(ctrl_jumps_view(KeyCode::Char('t'), false), None);
        assert_eq!(ctrl_jumps_view(KeyCode::Char('b'), false), None);
        assert_eq!(ctrl_jumps_view(KeyCode::Char('x'), true), None);
    }

    #[test]
    fn ctrl_e_opens_the_explorer_from_any_view() {
        // A view jump, so it belongs beside Ctrl+T / Ctrl+B rather than inside
        // the brain-directory view: from the tasks view it must not need a
        // Ctrl+B first.
        assert!(ctrl_opens_explorer(KeyCode::Char('e'), true));
        assert!(ctrl_opens_explorer(KeyCode::Char('E'), true));
    }

    #[test]
    fn opening_the_explorer_requires_ctrl_and_ignores_other_keys() {
        assert!(!ctrl_opens_explorer(KeyCode::Char('e'), false));
        assert!(!ctrl_opens_explorer(KeyCode::Char('x'), true));
        assert!(!ctrl_opens_explorer(KeyCode::Enter, true));
    }

    #[test]
    fn alt_s_opens_help_bare_s_does_not() {
        assert!(alt_opens_help(KeyCode::Char('s'), true));
        assert!(alt_opens_help(KeyCode::Char('S'), true));
        assert!(!alt_opens_help(KeyCode::Char('s'), false));
        assert!(!alt_opens_help(KeyCode::Char('?'), true));
        assert!(!alt_opens_help(KeyCode::Char('a'), true));
```

- [ ] **Step 4: Follow in the tests**

The new tests replace three files about the functions that went away.

Delete `src/tui/tests/keymap_sections/alternate_scroll.rs`.

Delete `src/tui/tests/keymap_sections/brain_tab_selection.rs`.

Delete `src/tui/tests/keymap_sections/palette_and_quit.rs`.

In `src/tui/app_brain/tests/skill_session/configured.rs`, replace:

```rust
use crate::tui::keymap::alt_selects_brain_tab_slot;
```

with:

```rust
use crate::tui::app_brain::tests::keys::press;
```

In `src/tui/app_brain/tests/skill_session/configured.rs`, replace:

```rust
    let option_one = alt_selects_brain_tab_slot(
        KeyCode::Char('\u{00a1}'),
        crossterm::event::KeyModifiers::NONE,
    )
    .expect("Option+1 slot");

    let consumed = app.select_brain_tab_slot(option_one.index) || option_one.from_chord;

    assert_eq!(option_one.index, 0);
    assert!(!option_one.from_chord);
    assert!(
        !consumed,
        "Option+1 must fall through when no sessions are admitted"
    );
```

with:

```rust

    // What Option and 1 type on a Mac.
    let option_one = KeyCode::Char('\u{00a1}');
    press(&mut app, option_one, crossterm::event::KeyModifiers::NONE);

```

In `src/tui/tests/brain_keys.rs`, replace:

```rust
//! Tests for the brain-open / message-about-task Ctrl+M classifiers and
//! the Alt+Enter newline rule.

use crate::tui::handlers::brain_key_starts_turn;
use crate::tui::keymap::{ctrl_messages_brain_about_task, ctrl_opens_brain, enter_inserts_newline};
```

with:

```rust
//! Tests for the Alt+Enter newline rule and for the keys that start a turn.

use crate::tui::handlers::brain_key_starts_turn;
use crate::tui::keymap::enter_inserts_newline;
```

In `src/tui/tests/brain_keys.rs`, delete:

```rust
// --- ctrl_opens_brain vs ctrl_messages_brain_about_task: Shift is what
//     splits Ctrl+M (panel) from Ctrl+Shift+M (task-scoped message) ---

#[test]
fn ctrl_m_without_shift_opens_brain() {
    assert!(ctrl_opens_brain(KeyCode::Char('m'), true, false));
    // Kitty may report the shifted glyph; the chord still resolves.
    assert!(ctrl_opens_brain(KeyCode::Char('M'), true, false));
}

#[test]
fn ctrl_shift_m_does_not_open_brain() {
    // Shift held → that's the task-scoped message, not the panel toggle.
    assert!(!ctrl_opens_brain(KeyCode::Char('m'), true, true));
    assert!(!ctrl_opens_brain(KeyCode::Char('M'), true, true));
}

#[test]
fn bare_m_does_not_open_brain() {
    // No Ctrl → that's the "jump to MIT view" letter, not a brain chord.
    assert!(!ctrl_opens_brain(KeyCode::Char('m'), false, false));
}

#[test]
fn ctrl_shift_m_messages_brain_about_task() {
    assert!(ctrl_messages_brain_about_task(
        KeyCode::Char('m'),
        true,
        true
    ));
    assert!(ctrl_messages_brain_about_task(
        KeyCode::Char('M'),
        true,
        true
    ));
}

#[test]
fn ctrl_m_without_shift_does_not_message_about_task() {
    assert!(!ctrl_messages_brain_about_task(
        KeyCode::Char('m'),
        true,
        false
    ));
}

#[test]
fn shift_m_without_ctrl_does_not_message_about_task() {
    // Plain Shift+M (a capital M keystroke) is not a chord.
    assert!(!ctrl_messages_brain_about_task(
        KeyCode::Char('M'),
        false,
        true
    ));
}

```

In `src/tui/tests/keymap.rs`, delete:

```rust
include!("keymap_sections/palette_and_quit.rs");
include!("keymap_sections/alternate_scroll.rs");
include!("keymap_sections/brain_tab_selection.rs");
```

In `src/tui/tests/keymap_sections/brain_tab_cycles_and_links.rs`, delete:

```rust

#[test]
fn option_generated_macos_quote_glyphs_cycle_the_brain_tab() {
    // On US layouts Option+] / Option+[ surface as smart-quote glyphs with no
    // modifier; those are the reliable path on such terminals.
    assert_eq!(
        alt_cycles_brain_tab(KeyCode::Char('\u{2018}'), KeyModifiers::NONE),
        Some(true)
    );
    assert_eq!(
        alt_cycles_brain_tab(KeyCode::Char('\u{201C}'), KeyModifiers::NONE),
        Some(false)
    );
}

#[test]
fn a_bare_bracket_never_cycles_the_brain_tab() {
    assert_eq!(
        alt_cycles_brain_tab(KeyCode::Char('['), KeyModifiers::NONE),
        None
    );
    assert_eq!(
        alt_cycles_brain_tab(KeyCode::Char('a'), KeyModifiers::ALT),
        None
    );
}
```

In `src/tui/tests/keymap_support.rs`, replace:

```rust
// Tests for the pure key classifiers: count prefix, view shortcuts, search
// delegation, and the app-level chords.
```

with:

```rust
// Tests for the pure key classifiers: count prefix, view shortcuts and search
// delegation.
```

In `src/tui/tests/keymap_support.rs`, replace:

```rust
    MAX_COUNT, accumulate_count, alt_cycles_brain_tab, alt_scroll_direction,
    alt_selects_brain_tab_slot, ctrl_opens_links, ctrl_opens_palette, ctrl_quits,
    ctrl_removes_task, h_collapses_notes,
```

with:

```rust
    MAX_COUNT, accumulate_count, ctrl_opens_links, ctrl_removes_task, h_collapses_notes,
```

In `src/tui/tests/keymap_support.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyModifiers};
```

with:

```rust
use crossterm::event::KeyCode;
```

- [ ] **Step 5: Watch them pass**

```sh
cargo test --profile fast-test --lib -- tests::keys keymap brain_keys skill_session main_view
cargo test --profile fast-test --test tui_dependencies_architecture
```

Expected: PASS.

- [ ] **Step 6: Bring the docs along**

In `AGENTS.md`, replace:

```markdown
| **Any keyboard shortcut** (tasks view, brain directory, or app-level) | `docs/keybindings.md`, the `src/tasks/shortcuts/` table — including each row's `commands` field, which the parity guard test reads — `compact_footer_line` in `src/tasks/render/chrome.rs`, the pure classifiers in `src/main_view.rs` / `src/tui/keymap.rs`, **and** the matching palette command (see the shortcut-parity rule below) |
```

with:

```markdown
| **Any keyboard shortcut** (tasks view, brain directory, or app-level) | `docs/keybindings.md`, the `src/tasks/shortcuts/` table — including each row's `commands` field, which the parity guard test reads — `compact_footer_line` in `src/tasks/render/chrome.rs`, the key tables in `src/tui/keymap/`, **and** the matching palette command (see the shortcut-parity rule below) |
```

In `docs/architecture.md`, replace:

```markdown
`MainView::step` cycling, and the pure key-classifiers `ctrl_cycles_view`
(`Ctrl+H`/`Ctrl+L`), `ctrl_jumps_view` (`Ctrl+T`/`Ctrl+B`), and
`alt_opens_help` (`Alt+S`). Pure and unit-tested; the merged `tui` App applies
the results.
```

with:

```markdown
and `MainView::step` cycling. Pure and unit-tested; the merged `tui` App applies
the results. The keys are in `tui/keymap/shell.rs`.

### `tui/keymap/`
What a key is, before anything runs.

- `shell.rs` says who takes a key and what a chord of the shell does.
  `find_key_owner` goes through the layers from the top down: `Ctrl+Q`, the open
  window, Esc on an error, the chords of the shell, and then the focused panel.
  `find_shell_key` is one table of chords, matched with the toolkit's
  `KeyChord`, so a key with another modifier is another key.
```

In `docs/glossary.md`, replace:

```markdown
| **cycle main views** | Change *which main view* is shown (tasks ↔ brain directory ↔ logs). | `Ctrl+H` (left) / `Ctrl+L` (right) | `main_view::ctrl_cycles_view` → `MainView::step` |
| **jump to a main view** | Go straight to one named main view. | `Ctrl+T` (tasks) / `Ctrl+B` (brain directory) | `main_view::ctrl_jumps_view` |
```

with:

```markdown
| **cycle main views** | Change *which main view* is shown (tasks ↔ brain directory ↔ logs). | `Ctrl+H` (left) / `Ctrl+L` (right) | `ShellKey::CycleMainView` → `MainView::step` |
| **jump to a main view** | Go straight to one named main view. | `Ctrl+T` (tasks) / `Ctrl+B` (brain directory) | `GlobalAction::{ShowTasks, ShowBrainSearch}` |
```

In `docs/keybindings.md`, replace:

```markdown
Keys are resolved in this precedence (see `tui/event_loop/run.rs`):
```

with:

```markdown
Keys are resolved in this precedence (see `find_key_owner` in
`tui/keymap/shell.rs`):
```

In `docs/keybindings.md`, replace:

```markdown
5. **The active main view:** tasks, brain-search, or logs handlers consume the key.
```

with:

```markdown
5. **The active main view:** tasks, brain-search, or logs handlers consume the key.

A character typed with AltGr is text. Windows reports AltGr as Ctrl and Alt, and
brain has no chord with both.
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src tests docs AGENTS.md
git commit -m "refactor: decide in one place who takes a key (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: A count goes with every movement

**Files:** Create `src/tui/keymap/tasks.rs`, `src/tui/keymap/tasks/tests.rs`,
`src/tui/app_brain/tests/motions.rs`,
`src/tui/tests/keymap_sections/task_removal_confirmation.rs`. Change
`src/tui/keymap.rs`, `src/tui/event_loop/run.rs`,
`src/tui/handlers/tasks_view.rs`, `src/tui/state/tasks.rs`,
`src/tui/state/tasks/interaction.rs`, `src/tui/state/tasks/panel.rs`,
`src/tasks/render/chrome.rs`, 5 test files, one guard, 3 files in `docs/`.
Delete five files in `src/tui/tests/keymap_sections/`.

- [ ] **Step 1: Write the failing tests**

Create `src/tui/app_brain/tests/motions.rs`:

```rust
//! How keys move in the list of tasks, and which keys do something else there.

use crossterm::event::KeyModifiers;

use super::colors::{app, frame};
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::tasks::view::View;

const NUM_TASKS: usize = 40;

/// The app with tasks `T01` to `T40`, the first highlighted.
fn app_with_many_tasks(temporary: &tempfile::TempDir) -> App {
    let mut app = app(temporary);
    let tasks = (1..=NUM_TASKS)
        .map(|number| crate::tasks::task::test_task(&format!("T{number:02}"), "not_started"))
        .collect();
    app.tasks.replace_rows(tasks, Vec::new());
    app.tasks.set_view(View::All);
    // A page has a size once it was drawn.
    frame(&mut app);
    app
}

fn type_keys(app: &mut App, keys: &str) {
    for character in keys.chars() {
        press(app, KeyCode::Char(character), KeyModifiers::NONE);
    }
}

fn highlighted_task(app: &App) -> String {
    let (id, _) = app
        .tasks
        .selected_identity()
        .expect("a task is highlighted");
    id
}

#[test]
fn a_count_goes_with_every_movement() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);

    type_keys(&mut app, "3j");
    assert_eq!(highlighted_task(&app), "T04");
    type_keys(&mut app, "2k");
    assert_eq!(highlighted_task(&app), "T02");
    type_keys(&mut app, "12G");
    assert_eq!(highlighted_task(&app), "T12");
    type_keys(&mut app, "7g");
    assert_eq!(highlighted_task(&app), "T07");
    type_keys(&mut app, "99G");
    assert_eq!(highlighted_task(&app), "T40");
}

#[test]
fn a_count_repeats_half_pages_and_pages() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);
    let half_page = (app.tasks.tasks_per_page() / 2).max(1);

    type_keys(&mut app, "3d");
    assert_eq!(highlighted_task(&app), format!("T{:02}", 1 + 3 * half_page));
    type_keys(&mut app, "2u");
    assert_eq!(highlighted_task(&app), format!("T{:02}", 1 + half_page));
}

#[test]
fn one_g_goes_to_the_first_task_and_capital_g_to_the_last() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);

    type_keys(&mut app, "G");
    assert_eq!(highlighted_task(&app), "T40");
    type_keys(&mut app, "g");
    assert_eq!(highlighted_task(&app), "T01");
}

#[test]
fn a_count_is_shown_until_the_key_that_takes_it() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);
    let footer = |app: &mut App| rows(&frame(app))[23].clone();

    type_keys(&mut app, "12");
    assert!(footer(&mut app).starts_with(" 12\u{d7} "));
    // A key that moves nothing drops it.
    type_keys(&mut app, "l");
    assert!(!footer(&mut app).contains('\u{d7}'));
    type_keys(&mut app, "j");
    assert_eq!(highlighted_task(&app), "T02");
}

#[test]
fn a_letter_with_another_modifier_is_not_the_bare_letter() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);
    type_keys(&mut app, "5j");

    assert!(!press(&mut app, KeyCode::Char('q'), KeyModifiers::ALT));
    press(&mut app, KeyCode::Char('t'), KeyModifiers::ALT);
    assert_eq!(app.tasks.active_view(), Some(View::All));
    press(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert_eq!(highlighted_task(&app), "T06");
    // These two go with the hand that is on Ctrl.
    press(&mut app, KeyCode::Char('j'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('j'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('k'), KeyModifiers::CONTROL);
    assert_eq!(highlighted_task(&app), "T07");
}

#[test]
fn h_collapses_expanded_notes_before_it_shows_the_habits() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);
    let mut task = crate::tasks::task::test_task("T01", "not_started");
    task.notes = "first line\nsecond line".to_owned();
    app.tasks.replace_rows(vec![task], Vec::new());

    type_keys(&mut app, "l");
    assert!(app.tasks.current_notes_expanded());
    type_keys(&mut app, "h");
    assert!(!app.tasks.current_notes_expanded());
    assert_eq!(app.tasks.active_view(), Some(View::All));
    type_keys(&mut app, "h");
    assert_eq!(app.tasks.active_view(), Some(View::Habits));
}

#[test]
fn escape_clears_an_assignee_filter_before_it_quits() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);
    let user = crate::users::UserId::parse("wife").expect("valid user id");
    app.tasks.set_assignment_filter(Some(user));

    assert!(!press(&mut app, KeyCode::Esc, KeyModifiers::NONE));
    assert!(!app.tasks.has_active_filter());
    assert!(press(&mut app, KeyCode::Esc, KeyModifiers::NONE));
}

#[test]
fn a_count_goes_to_a_task_of_the_filtered_list() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);
    // The best matches come first: T30 to T39.
    type_keys(&mut app, "/T3");
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);

    type_keys(&mut app, "3G");
    assert_eq!(highlighted_task(&app), "T32");
    type_keys(&mut app, "5g");
    assert_eq!(highlighted_task(&app), "T34");
    type_keys(&mut app, "g");
    assert_eq!(highlighted_task(&app), "T30");
}

#[test]
fn an_empty_list_has_nothing_to_go_to() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);
    app.tasks.replace_rows(Vec::new(), Vec::new());
    frame(&mut app);

    type_keys(&mut app, "g3jG12G2d");
    assert_eq!(app.tasks.selected_identity(), None);
}

#[test]
fn a_count_is_gone_once_another_view_was_shown() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_many_tasks(&temporary);

    type_keys(&mut app, "12");
    press(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('t'), KeyModifiers::CONTROL);
    type_keys(&mut app, "j");
    assert_eq!(highlighted_task(&app), "T02");
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod manual_session;
```

with:

```rust
mod manual_session;
mod motions;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib tests::motions
```

Expected: FAIL, 4 of 10. `a_count_goes_with_every_movement` stands on `T40` and not
on `T12`, `a_count_repeats_half_pages_and_pages` on `T03` and not on `T07`,
`a_count_goes_to_a_task_of_the_filtered_list` on `T23` and not on `T32`, and
`a_letter_with_another_modifier_is_not_the_bare_letter` quits.

- [ ] **Step 3: Name what each key does**

Create `src/tui/keymap/tasks.rs`:

```rust
//! What a key does in the list of tasks.

use std::sync::LazyLock;

use avandar_tui_kit::widgets::command::{KeyChord, Motion, MotionTable, VimGrammar};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::tasks::view::View;
use crate::tui::action::GlobalAction;
use crate::tui::palette::{Command, TaskCommand};

#[cfg(test)]
mod tests;

/// What a key does to the list or to the highlighted task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TaskKey {
    /// Runs the command its palette row runs.
    Run(Command),
    /// Clears the filters. Without one it quits.
    ClearFiltersOrQuit,
    CycleView {
        is_forward: bool,
    },
    /// Shows the habits, unless there are expanded notes to collapse.
    CollapseNotesOrShowHabits,
    ExpandNotes,
    CollapseNotes,
    /// The commands for the highlighted task.
    OpenActions,
}

static TASK_KEYS: LazyLock<MotionTable<TaskKey>> = LazyLock::new(|| {
    let global = |action| TaskKey::Run(Command::Global(action));
    let task = |command| TaskKey::Run(Command::Task(command));
    let show = |view| global(GlobalAction::ShowTaskView(view));
    let ctrl_backspace = KeyChord::new(KeyCode::Backspace, KeyModifiers::CONTROL);
    // While a filter is typed Enter keeps it, so Ctrl+Enter opens the actions.
    let enter = [
        KeyModifiers::NONE,
        KeyModifiers::CONTROL,
        KeyModifiers::ALT,
        KeyModifiers::SHIFT,
    ]
    .map(|modifiers| {
        (
            KeyChord::new(KeyCode::Enter, modifiers),
            TaskKey::OpenActions,
        )
    });
    MotionTable::new([
        (KeyChord::character('t'), show(View::Today)),
        (KeyChord::character('m'), show(View::Mit)),
        (KeyChord::character('p'), show(View::PastDue)),
        (KeyChord::character('w'), show(View::Week)),
        (KeyChord::character('b'), show(View::Backlog)),
        (KeyChord::character('a'), show(View::All)),
        (KeyChord::character('h'), TaskKey::CollapseNotesOrShowHabits),
        (
            KeyChord::plain(KeyCode::Tab),
            TaskKey::CycleView { is_forward: true },
        ),
        (
            KeyChord::plain(KeyCode::BackTab),
            TaskKey::CycleView { is_forward: false },
        ),
        (KeyChord::character('l'), task(TaskCommand::ToggleNotes)),
        (KeyChord::plain(KeyCode::Right), TaskKey::ExpandNotes),
        (KeyChord::plain(KeyCode::Left), TaskKey::CollapseNotes),
        (KeyChord::ctrl('d'), task(TaskCommand::MarkComplete)),
        (KeyChord::ctrl('o'), task(TaskCommand::OpenLinks)),
        // Backspace alone is too easy to hit.
        (ctrl_backspace, task(TaskCommand::Remove)),
        (KeyChord::character('r'), global(GlobalAction::ReloadTasks)),
        (KeyChord::ctrl('r'), global(GlobalAction::ReloadTasks)),
        (KeyChord::character('/'), global(GlobalAction::SearchTasks)),
        (KeyChord::plain(KeyCode::Esc), TaskKey::ClearFiltersOrQuit),
        (KeyChord::character('q'), global(GlobalAction::Quit)),
        (KeyChord::character('Q'), global(GlobalAction::Quit)),
        (KeyChord::ctrl('c'), global(GlobalAction::Quit)),
    ])
    .with_bindings(enter)
});

/// What `key` does in the list of tasks. `None` for a movement and for a key
/// without a use.
pub(crate) fn find_task_key(key: &KeyEvent) -> Option<TaskKey> {
    TASK_KEYS.motion_for(key).copied()
}

/// The movements in the list, with vim's counts in front of them. A single `g`
/// goes to the first task, which the state sees to, because here nothing else
/// starts with `g`.
pub(crate) fn create_task_movement() -> VimGrammar {
    let step = [
        (KeyCode::Up, 'k', Motion::Up(1)),
        (KeyCode::Down, 'j', Motion::Down(1)),
    ];
    let bindings = step.into_iter().flat_map(|(arrow, letter, motion)| {
        [
            (KeyChord::plain(arrow), motion),
            (KeyChord::character(letter), motion),
            (KeyChord::ctrl(letter), motion),
        ]
    });
    VimGrammar::with_table(MotionTable::new(bindings).with_bindings([
        (KeyChord::character('u'), Motion::HalfPageUp(1)),
        (KeyChord::ctrl('u'), Motion::HalfPageUp(1)),
        (KeyChord::character('d'), Motion::HalfPageDown(1)),
        (KeyChord::plain(KeyCode::PageUp), Motion::PageUp(1)),
        (KeyChord::plain(KeyCode::PageDown), Motion::PageDown(1)),
        (KeyChord::plain(KeyCode::Home), Motion::Start),
        (KeyChord::plain(KeyCode::End), Motion::End),
        (KeyChord::character('G'), Motion::End),
    ]))
}
```

Create `src/tui/keymap/tasks/tests.rs`:

```rust
use super::*;

fn find(code: KeyCode, modifiers: KeyModifiers) -> Option<TaskKey> {
    find_task_key(&KeyEvent::new(code, modifiers))
}

fn show(view: View) -> TaskKey {
    TaskKey::Run(Command::Global(GlobalAction::ShowTaskView(view)))
}

#[test]
fn a_bare_letter_shows_its_view_and_ctrl_with_it_does_not() {
    for (letter, view) in [
        ('t', View::Today),
        ('m', View::Mit),
        ('p', View::PastDue),
        ('w', View::Week),
        ('b', View::Backlog),
        ('a', View::All),
    ] {
        let code = KeyCode::Char(letter);
        assert_eq!(find(code, KeyModifiers::NONE), Some(show(view)));
        assert_eq!(find(code, KeyModifiers::CONTROL), None);
    }
    assert_eq!(find(KeyCode::Char('z'), KeyModifiers::NONE), None);
}

#[test]
fn enter_opens_the_actions_with_ctrl_too_because_a_filter_keeps_enter() {
    assert_eq!(
        find(KeyCode::Enter, KeyModifiers::NONE),
        Some(TaskKey::OpenActions)
    );
    assert_eq!(
        find(KeyCode::Enter, KeyModifiers::CONTROL),
        Some(TaskKey::OpenActions)
    );
}

#[test]
fn only_ctrl_opens_links_and_removes_a_task() {
    let run = |command| Some(TaskKey::Run(Command::Task(command)));
    let ctrl = KeyModifiers::CONTROL;

    assert_eq!(find(KeyCode::Char('o'), ctrl), run(TaskCommand::OpenLinks));
    assert_eq!(
        find(KeyCode::Char('O'), ctrl | KeyModifiers::SHIFT),
        run(TaskCommand::OpenLinks)
    );
    assert_eq!(find(KeyCode::Backspace, ctrl), run(TaskCommand::Remove));
    for (code, modifiers) in [
        (KeyCode::Char('o'), KeyModifiers::NONE),
        (KeyCode::Backspace, KeyModifiers::NONE),
        (KeyCode::Delete, ctrl),
        (KeyCode::Char('l'), ctrl),
    ] {
        assert_eq!(find(code, modifiers), None);
    }
}
```

In `src/tui/keymap.rs`, replace:

```rust
//! chords that work from more than one view. The helpers here are for one view
//! or one dialog.

mod shell;
```

with:

```rust
//! chords that work from more than one view. [`tasks`] has the keys of the list
//! of tasks. The helpers here are for one view or one dialog.

mod shell;
mod tasks;
```

In `src/tui/keymap.rs`, replace:

```rust
use crate::tasks::view::View;

pub(crate) use shell::{KeyContext, KeyOwner, ShellKey, find_key_owner, find_shell_key};
```

with:

```rust

pub(crate) use shell::{KeyContext, KeyOwner, ShellKey, find_key_owner, find_shell_key};
pub(crate) use tasks::{TaskKey, create_task_movement, find_task_key};
```

In `src/tui/keymap.rs`, delete:

```rust
/// Upper bound on a vim-style count prefix. The list is clamped anyway,
/// but capping keeps the displayed prefix sane and avoids absurd values.
pub(crate) const MAX_COUNT: usize = 9999;

/// Fold a typed digit into a vim-style count prefix. `current` is the
/// count accumulated so far (`None` when no prefix is in progress).
/// Returns the new count, or `None` for a leading `0` (which isn't a
/// count prefix and leaves `0` free for other uses).
pub(crate) fn accumulate_count(current: Option<usize>, digit: u32) -> Option<usize> {
    if current.is_none() && digit == 0 {
        return None;
    }
    let next = current
        .unwrap_or(0)
        .saturating_mul(10)
        .saturating_add(digit as usize)
        .min(MAX_COUNT);
    Some(next)
}

/// Whether a keystroke is one that builds or consumes a vim-style count
/// prefix: a bare digit (accumulates) or a bare `j`/`k`/↓/↑ motion
/// (consumes). Every other key clears any pending count. Ctrl-modified
/// keys never participate.
pub(crate) fn is_count_relevant_key(code: KeyCode, ctrl: bool) -> bool {
    !ctrl
        && matches!(
            code,
            KeyCode::Char('0'..='9' | 'j' | 'k') | KeyCode::Up | KeyCode::Down
        )
}

/// Bare `h` is the habits-view shortcut everywhere except one case: when
/// the highlighted entry already has its notes expanded, `h` collapses
/// them instead (mirroring `l`). This is the only exception where `h`
/// does not switch to the habits view.
pub(crate) fn h_collapses_notes(has_notes: bool, notes_expanded: bool) -> bool {
    has_notes && notes_expanded
}

/// The view a bare single-letter shortcut jumps to, if any. Ctrl-modified
/// keys never switch views — that keeps `Ctrl+P` (and friends) free for the
/// command palette and other chords instead of colliding with the bare
/// `p` = past-due shortcut. `h` is intentionally absent: it doubles as a
/// notes-collapse key, so it's handled inline with that extra context.
/// `b` = backlog view; full-page-up navigation moved to PgUp only when
/// `b` was reclaimed as a view jump.
pub(crate) fn view_shortcut(code: KeyCode, ctrl: bool) -> Option<View> {
    if ctrl {
        return None;
    }
    match code {
        KeyCode::Char('t') => Some(View::Today),
        KeyCode::Char('m') => Some(View::Mit),
        KeyCode::Char('p') => Some(View::PastDue),
        KeyCode::Char('w') => Some(View::Week),
        KeyCode::Char('b') => Some(View::Backlog),
        KeyCode::Char('a') => Some(View::All),
        _ => None,
    }
}

/// Whether a keystroke fires the "open links" action (Linear issue +
/// notes URLs). Bound to `Ctrl+O`; a single link opens directly, multiple
/// links raise the picker modal.
pub(crate) fn ctrl_opens_links(code: KeyCode, ctrl: bool) -> bool {
    ctrl && matches!(code, KeyCode::Char('o' | 'O'))
}

/// Whether a keystroke fires the destructive "remove task" shortcut. Bound
/// to `Ctrl+Backspace`: bare Backspace is too easy to hit by accident, so
/// removal requires the modifier. (Reachable on terminals that report the
/// modifier via the kitty protocol; the palette / task-actions modal is the
/// always-available fallback.)
pub(crate) fn ctrl_removes_task(code: KeyCode, ctrl: bool) -> bool {
    ctrl && matches!(code, KeyCode::Backspace)
}

```

- [ ] **Step 4: Move with the grammar**

The state answers a movement and gives back every key that is none. A count is
dropped by the key that takes it, by any other key, and by leaving the view.

In `src/tui/state/tasks.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Theme, line_to_portable};
```

with:

```rust

use avandar_tui_kit::widgets::command::VimGrammar;
use avandar_tui_kit::widgets::style::{Theme, line_to_portable};
```

In `src/tui/state/tasks.rs`, replace:

```rust
use crate::tasks::view::{self, TaskViewOptions, View, ViewSpec};
```

with:

```rust
use crate::tasks::view::{self, TaskViewOptions, View, ViewSpec};
use crate::tui::keymap::create_task_movement;
```

In `src/tui/state/tasks.rs`, replace:

```rust
    pending_count: Option<usize>,
```

with:

```rust
    /// Keeps a count until the movement it belongs to.
    movement: VimGrammar,
```

In `src/tui/state/tasks.rs`, replace:

```rust
            pending_count: None,
```

with:

```rust
            movement: create_task_movement(),
```

In `src/tui/state/tasks/interaction.rs`, replace:

```rust

use ratatui::layout::Rect;
```

with:

```rust

use avandar_tui_kit::widgets::command::{KeyChord, Motion, VimOutcome};
use crossterm::event::KeyEvent;
use ratatui::layout::Rect;
```

In `src/tui/state/tasks/interaction.rs`, replace:

```rust
    pub(crate) fn push_count_digit(&mut self, digit: u32) -> bool {
        let Some(count) = crate::tui::keymap::accumulate_count(self.pending_count, digit) else {
            return false;
        };
        self.pending_count = Some(count);
        true
    }

    pub(crate) fn take_count(&mut self) -> usize {
        self.pending_count.take().unwrap_or(1)
    }

    pub(crate) fn clear_count(&mut self) {
        self.pending_count = None;
```

with:

```rust
    /// Moves the highlight when `key` is a movement, or keeps the count it
    /// adds to.
    pub(crate) fn move_with_key(&mut self, key: &KeyEvent) {
        let motion = if KeyChord::character('g').matches(key) {
            let count = self.movement.take_count();
            count.map_or(Motion::Start, Motion::Numbered)
        } else {
            match self.movement.handle_key(key) {
                VimOutcome::Moved(motion) => motion,
                _ => return,
            }
        };
        self.move_highlight(motion);
    }

    fn move_highlight(&mut self, motion: Motion) {
        let page = self.tasks_per_page();
        let half_page = (page / 2).max(1);
        match motion {
            Motion::Up(times) => self.select_prev(usize::from(times)),
            Motion::Down(times) => self.select_next(usize::from(times)),
            Motion::HalfPageUp(times) => self.select_prev(half_page * usize::from(times)),
            Motion::HalfPageDown(times) => self.select_next(half_page * usize::from(times)),
            Motion::PageUp(times) => self.select_prev(page * usize::from(times)),
            Motion::PageDown(times) => self.select_next(page * usize::from(times)),
            Motion::Start => self.select_first(),
            Motion::End => self.select_last(),
            Motion::Numbered(number) => self.set_selected(usize::from(number).saturating_sub(1)),
            _ => {}
        }
    }

    pub(crate) const fn clear_count(&mut self) {
        self.movement.clear();
```

In `src/tui/state/tasks/panel.rs`, replace:

```rust
    pub(crate) const fn pending_count(&self) -> Option<usize> {
        self.state.pending_count
```

with:

```rust
    pub(crate) const fn pending_count(&self) -> Option<u16> {
        self.state.movement.pending_count()
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
//! Key handlers for the tasks main view: `handle_normal_key` (scroll /
//! navigation / view shortcuts / task actions) and `handle_search_key` (the
//! `/` fuzzy-filter input mode, which delegates ctrl chords back to normal).

use crossterm::event::KeyCode;
```

with:

```rust
//! What the tasks main view does with a key: `handle_normal_key` in the list,
//! `handle_search_key` while a filter is typed, which hands chords with Ctrl
//! back to the list.

use crossterm::event::{KeyCode, KeyEvent};
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
use crate::tui::keymap::{
    ctrl_opens_links, ctrl_removes_task, h_collapses_notes, search_delegates_ctrl_chord,
    search_edit_key_exits_when_empty, search_key_abandons_filter, view_shortcut,
};
use crate::tui::overlay::Overlay;
use crate::tui::palette::{Command, CommandPaletteState, TaskCommand};
use crate::tui::state::TasksState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EscapeAction {
    ClearFilters,
    Quit,
}

pub(crate) const fn normal_escape_action(has_active_filter: bool) -> EscapeAction {
    if has_active_filter {
        EscapeAction::ClearFilters
    } else {
        EscapeAction::Quit
    }
}
```

with:

```rust
use crate::tui::action::GlobalAction;
use crate::tui::keymap::{
    TaskKey, find_task_key, search_delegates_ctrl_chord, search_edit_key_exits_when_empty,
    search_key_abandons_filter,
};
use crate::tui::overlay::Overlay;
use crate::tui::palette::{Command, CommandPaletteState};
use crate::tui::state::TasksState;
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
/// Returns `true` when the loop should exit. Navigation operates on the
/// selected task rather than on raw lines: j / k / ↓ / ↑ move one task,
/// d / u jump half a screen of tasks, PgDn / PgUp move a full
/// screen, and g / G jump to the first / last task. Scroll follows the
/// selection automatically via `ensure_selected_visible`.
pub(crate) fn handle_normal_key(app: &mut App, code: KeyCode, ctrl: bool) -> bool {
    // Vim-style count prefix: bare digits accumulate into `pending_count`
    // and wait for a motion key. Every other keystroke consumes (and thus
    // clears) the pending count below via `.take()`.
    if !ctrl
        && let KeyCode::Char(c) = code
        && let Some(d) = c.to_digit(10)
        && app.tasks.push_count_digit(d)
    {
        return false;
    }
    let count = app.tasks.take_count();

    // Single-letter view shortcuts (bare letters only). `view_shortcut`
    // returns `None` for ctrl-modified keys, so `Ctrl+P` (palette) and the
    // other chords never collide with the bare view letters. `h` is handled
    // in the match below because it doubles as a notes-collapse key.
    if let Some(view) = view_shortcut(code, ctrl) {
        app.tasks.set_view(view);
        return false;
    }

    // Ctrl+O opens the selected task's links (Linear issue + notes URLs):
    // one link opens directly, several raise the picker modal. It runs the
    // same command the palette row runs, so with nothing highlighted it asks
    // which entry instead of silently doing nothing.
    if ctrl_opens_links(code, ctrl) {
        app.execute_command(Command::Task(TaskCommand::OpenLinks));
        return false;
    }

    match code {
        KeyCode::Char('q' | 'Q') => return true,
        KeyCode::Char('c') if ctrl => return true,
        KeyCode::Esc => match normal_escape_action(app.tasks.has_active_filter()) {
            EscapeAction::ClearFilters => app.tasks.clear_active_filters(),
            EscapeAction::Quit => return true,
        },
        KeyCode::Char('/') => app.tasks.enter_search(),
        KeyCode::Tab => app.tasks.cycle_view_next(),
        KeyCode::BackTab => app.tasks.cycle_view_prev(),

        KeyCode::Char('h') if !ctrl => {
            // Sole exception to "`h` = habits view": when the highlighted
            // entry's notes are expanded, `h` collapses them instead.
            if h_collapses_notes(
                app.tasks.current_has_notes(),
                app.tasks.current_notes_expanded(),
            ) {
                app.tasks.toggle_notes();
            } else {
                app.tasks.set_view(View::Habits);
            }
        }

        // Re-read the CSVs from disk and repaint. Useful when tasks
        // have been completed or deferred from outside the tasks shell (or via
        // the brain panel in a way that didn't trigger an auto-reload).
        KeyCode::Char('r') => app.refresh(),

        // (Help moved to the app-level `Alt+S` accelerator, handled in
        // `event_loop`; bare `?` is no longer a help binding.)

        // Ctrl+D ("done") on a selected task is a direct mark-complete
        // shortcut (with a Yes/No confirmation, since this mutates
        // tasks.csv). Unlike Ctrl+Enter, Ctrl+D is 0x04 and has no Enter
        // aliasing, so it works on every terminal regardless of the kitty
        // keyboard protocol.
        KeyCode::Char('d') if ctrl => {
            app.execute_command(Command::Task(TaskCommand::MarkComplete));
        }

        // Ctrl+Backspace on a highlighted task is a destructive shortcut for
        // the Remove action — opens the confirmation modal first, then
        // the Yes path calls `run_remove`. Bare Backspace is intentionally a
        // no-op (too easy to fat-finger into a deletion). Skipped for habits
        // since their removal path is different (handled elsewhere via the
        // brain agent's habit-specific flow).
        KeyCode::Backspace if ctrl_removes_task(code, ctrl) => {
            app.execute_command(Command::Task(TaskCommand::Remove));
        }

        // Enter on a selected entry opens a focused palette of only
        // task-scoped actions. Habit-incompatible commands are filtered
        // out automatically. No-op when nothing is selected. Ctrl+Enter
        // routes here too (no `if ctrl` arm precedes it): in search mode
        // bare Enter exits `/`, so Ctrl+Enter is how the user opens the
        // actions modal without leaving the search input.
        KeyCode::Enter => {
            let context = app.palette_context();
            if context.task.is_some() {
                let _ = app.overlay.open(Overlay::CommandPalette(
                    CommandPaletteState::new_task_actions(&context),
                ));
            }
        }

        // One task at a time, or `count` tasks when a vim-style numeric
        // prefix preceded the motion (e.g. `3j` moves down 3).
        KeyCode::Down | KeyCode::Char('j') => app.tasks.select_next(count),
        KeyCode::Up | KeyCode::Char('k') => app.tasks.select_prev(count),

        // Page-step navigation. `d`/`u` ~ half a screen; PgDn pages down,
        // PgUp pages up. (Bare `b` is the backlog-view jump, handled by
        // `view_shortcut` above; the letter aliases `f`/`b` were retired in
        // favor of the dedicated page keys.)
        KeyCode::Char('d') => {
            let step = (app.tasks.tasks_per_page() / 2).max(1);
            app.tasks.select_next(step);
        }
        KeyCode::Char('u') => {
            let step = (app.tasks.tasks_per_page() / 2).max(1);
            app.tasks.select_prev(step);
        }
        KeyCode::PageDown => {
            app.tasks.select_next(app.tasks.tasks_per_page().max(1));
        }
        KeyCode::PageUp => {
            app.tasks.select_prev(app.tasks.tasks_per_page().max(1));
        }
        KeyCode::Home | KeyCode::Char('g') => app.tasks.select_first(),
        KeyCode::End | KeyCode::Char('G') => app.tasks.select_last(),

        // Toggle the selected task's notes between a single-line preview and
        // the full markdown-rendered body.
        KeyCode::Char('l') => app.execute_command(Command::Task(TaskCommand::ToggleNotes)),

        // Arrow aliases for notes on a task that has them: → expands,
        // ← collapses. No-op otherwise.
        KeyCode::Right => app.tasks.expand_notes(),
        KeyCode::Left => app.tasks.collapse_notes(),

        _ => {}
    }
    false
```

with:

```rust
/// Runs what a key says in the list of tasks. A key without a use of its own
/// moves the highlight, which goes from task to task and never by rows.
pub(crate) fn handle_normal_key(app: &mut App, key: &KeyEvent) {
    let Some(task_key) = find_task_key(key) else {
        app.tasks.move_with_key(key);
        return;
    };
    app.tasks.clear_count();
    match task_key {
        TaskKey::Run(command) => app.execute_command(command),
        TaskKey::ClearFiltersOrQuit if app.tasks.has_active_filter() => {
            app.tasks.clear_active_filters();
        }
        TaskKey::ClearFiltersOrQuit => run_global(app, GlobalAction::Quit),
        TaskKey::CycleView { is_forward: true } => app.tasks.cycle_view_next(),
        TaskKey::CycleView { is_forward: false } => app.tasks.cycle_view_prev(),
        TaskKey::CollapseNotesOrShowHabits => {
            if app.tasks.current_has_notes() && app.tasks.current_notes_expanded() {
                app.tasks.collapse_notes();
            } else {
                run_global(app, GlobalAction::ShowTaskView(View::Habits));
            }
        }
        TaskKey::ExpandNotes => app.tasks.expand_notes(),
        TaskKey::CollapseNotes => app.tasks.collapse_notes(),
        TaskKey::OpenActions => open_task_actions(app),
    }
}

fn run_global(app: &mut App, action: GlobalAction) {
    app.execute_command(Command::Global(action));
}

/// Opens the palette with the commands for the highlighted task only. Nothing
/// happens when no task is highlighted.
fn open_task_actions(app: &mut App) {
    let context = app.palette_context();
    if context.task.is_some() {
        let _ = app.overlay.open(Overlay::CommandPalette(
            CommandPaletteState::new_task_actions(&context),
        ));
    }
```

In `src/tui/event_loop/run.rs`, replace:

```rust
use crate::tui::keymap::{
    KeyContext, KeyOwner, ShellKey, find_key_owner, find_shell_key, is_count_relevant_key,
};
```

with:

```rust
use crate::tui::keymap::{KeyContext, KeyOwner, ShellKey, find_key_owner, find_shell_key};
```

In `src/tui/event_loop/run.rs`, replace:

```rust
    // The vim-style count prefix only survives between consecutive
    // digit keystrokes and the `j`/`k`/↓/↑ motion that consumes them,
    // and only in the unmodal tasks panel. Any other action (a chord,
    // a modal key, a search keystroke, or a non-motion normal key) clears
    // it the moment it happens.
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let preserves_count = owner == KeyOwner::FocusedPanel
        && app.shell.focus() == Panel::Tasks
        && !app.tasks.is_searching()
        && is_count_relevant_key(k.code, ctrl);
    if !preserves_count {
```

with:

```rust
    // A count belongs to the list of tasks. A key for anything else drops it.
    let is_for_task_list = owner == KeyOwner::FocusedPanel
        && app.shell.focus() == Panel::Tasks
        && !app.tasks.is_searching();
    if !is_for_task_list {
```

In `src/tui/event_loop/run.rs`, replace:

```rust
            route_modal_key(app, k, ctrl);
```

with:

```rust
            route_modal_key(app, k, k.modifiers.contains(KeyModifiers::CONTROL));
```

In `src/tui/event_loop/run.rs`, replace:

```rust
        MainView::Tasks if app.tasks.is_searching() => {
            match handle_search_key(&mut app.tasks, k.code, ctrl) {
                TaskSearchEffect::None => false,
                TaskSearchEffect::DelegateNormal => handle_normal_key(app, k.code, ctrl),
            }
        }
        MainView::Tasks => handle_normal_key(app, k.code, ctrl),
```

with:

```rust
        MainView::Tasks => {
            if !app.tasks.is_searching()
                || handle_search_key(&mut app.tasks, k.code, ctrl)
                    == TaskSearchEffect::DelegateNormal
            {
                handle_normal_key(app, k);
            }
            false
        }
```

In `src/tasks/render/chrome.rs`, replace:

```rust
    pending_count: Option<usize>,
```

with:

```rust
    pending_count: Option<u16>,
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "max_scroll",
```

with:

```rust
    "max_scroll",
    "move_with_key",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, delete:

```rust
    "push_count_digit",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, delete:

```rust
    "take_count",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "pending_count",
```

with:

```rust
    "movement",
```

- [ ] **Step 5: Follow in the tests**

What the deleted sections said about counts, views and links is in the new
tests. The confirmation of a removal keeps its own.

In `src/tui/tests/assignment.rs`, replace:

```rust
use crate::tasks::task::{AssignmentUiMode, AssignmentUser};
```

with:

```rust
use crate::tasks::task::AssignmentUser;
```

In `src/tui/tests/assignment.rs`, delete:

```rust
use crate::tui::handlers::tasks_view::{EscapeAction, normal_escape_action};
```

In `src/tui/tests/assignment.rs`, delete:

```rust
fn escape_clears_a_startup_assignment_filter_before_quitting() {
    let one_user_mode = AssignmentUiMode {
        show_in_detail: false,
        show_create_control: false,
        show_reassign_control: false,
        show_filter: false,
    };

    assert!(!one_user_mode.show_filter);
    assert_eq!(normal_escape_action(true), EscapeAction::ClearFilters);
    assert_eq!(normal_escape_action(false), EscapeAction::Quit);
}

#[test]
```

In `src/tui/tests/keymap.rs`, delete:

```rust
include!("keymap_sections/count_entry.rs");
include!("keymap_sections/count_lifecycle.rs");
```

In `src/tui/tests/keymap.rs`, replace:

```rust
include!("keymap_sections/view_shortcuts.rs");
include!("keymap_sections/brain_tab_cycles_and_links.rs");
include!("keymap_sections/link_and_task_removal.rs");
```

with:

```rust
include!("keymap_sections/task_removal_confirmation.rs");
```

In `src/tui/tests/keymap_support.rs`, replace:

```rust
// Tests for the pure key classifiers: count prefix, view shortcuts and search
// delegation.

use crate::tasks::view::View;
use crate::tui::keymap::{
    MAX_COUNT, accumulate_count, ctrl_opens_links, ctrl_removes_task, h_collapses_notes,
    is_count_relevant_key, search_delegates_ctrl_chord, search_edit_key_exits_when_empty,
    search_key_abandons_filter, view_shortcut,
};
use crossterm::event::KeyCode;

// --- accumulate_count (vim-style count prefix) ---
```

with:

```rust
// Tests for the pure key helpers: what the filter does with a key, and what
// confirms that a task is removed.

use crate::tui::keymap::{
    search_delegates_ctrl_chord, search_edit_key_exits_when_empty, search_key_abandons_filter,
};
use crossterm::event::KeyCode;
```

Delete `src/tui/tests/keymap_sections/brain_tab_cycles_and_links.rs`.

Delete `src/tui/tests/keymap_sections/count_entry.rs`.

Delete `src/tui/tests/keymap_sections/count_lifecycle.rs`.

Delete `src/tui/tests/keymap_sections/link_and_task_removal.rs`.

Create `src/tui/tests/keymap_sections/task_removal_confirmation.rs`:

```rust
#[test]
fn delete_confirmation_requires_a_plain_d_press() {
    use crate::tui::keymap::confirms_task_removal;
    use crossterm::event::{KeyEvent, KeyEventKind, KeyModifiers};

    assert!(confirms_task_removal(&KeyEvent::new(
        KeyCode::Char('d'),
        KeyModifiers::NONE
    )));
    for modifiers in [
        KeyModifiers::CONTROL,
        KeyModifiers::ALT,
        KeyModifiers::SHIFT,
        KeyModifiers::SUPER,
    ] {
        assert!(!confirms_task_removal(&KeyEvent::new(
            KeyCode::Char('d'),
            modifiers
        )));
    }
    for kind in [KeyEventKind::Repeat, KeyEventKind::Release] {
        assert!(!confirms_task_removal(&KeyEvent::new_with_kind(
            KeyCode::Char('d'),
            KeyModifiers::NONE,
            kind
        )));
    }
    for code in [KeyCode::Char('D'), KeyCode::Enter, KeyCode::Char('y')] {
        assert!(!confirms_task_removal(&KeyEvent::new(
            code,
            KeyModifiers::NONE
        )));
    }
}
```

In `src/tui/tests/keymap_sections/search_command_delegation.rs`, replace:

```rust

#[test]
fn h_switches_to_habits_when_notes_collapsed() {
    // Entry has notes but they're collapsed — `h` is the habits
    // shortcut as usual.
    assert!(!h_collapses_notes(true, false));
}

#[test]
fn h_switches_to_habits_when_entry_has_no_notes() {
    // No notes to collapse (even if `full_notes` reports "expanded"),
    // so `h` stays the habits shortcut and never dead-ends.
    assert!(!h_collapses_notes(false, true));
    assert!(!h_collapses_notes(false, false));
}

// --- search_delegates_ctrl_chord ---
```

with:

```rust
#[test]
fn bare_letter_stays_in_search_mode() {
    // Without ctrl, letters are text input for the query, never a shortcut
    // of the list.
    assert!(!search_delegates_ctrl_chord(KeyCode::Char('t'), false));
    assert!(!search_delegates_ctrl_chord(KeyCode::Char('a'), false));
}
```

Delete `src/tui/tests/keymap_sections/view_shortcuts.rs`.

- [ ] **Step 6: Watch them pass**

```sh
cargo test --profile fast-test --lib -- tests::motions keymap assignment state::tasks chrome
cargo test --profile fast-test --test tui_state_aggregates_architecture
```

Expected: PASS.

- [ ] **Step 7: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
  `KeyChord`, so a key with another modifier is another key.
```

with:

```markdown
  `KeyChord`, so a key with another modifier is another key.
- `tasks.rs` is the same for the list of tasks: `find_task_key` for the keys
  that do something, and `create_task_movement` for the ones that move the
  highlight, with the counts of the toolkit's `VimGrammar`. `TasksState` holds
  the grammar and applies its motions.
```

In `docs/keybindings.md`, replace:

```markdown
| `j` / `k` / `↓` / `↑` | Next / previous task (accepts a count prefix, e.g. `3j`) |
| `d` / `u` | Half-page down / up |
| `PgDn` / `PgUp` | Full page down / up |
| `g` / `G` (`Home` / `End`) | First / last task |
```

with:

```markdown
| `1` to `9`, then also `0` | A count for the movement that follows, up to 9999. The footer shows it as `12×` |
| `j` / `k` / `↓` / `↑` (`Ctrl+J` / `Ctrl+K`) | Next / previous task. With a count that many: `3j` |
| `d` / `u` (`Ctrl+U`) | Half-page down / up. With a count that many half-pages |
| `PgDn` / `PgUp` | Full page down / up. With a count that many pages |
| `g` / `G` (`Home` / `End`) | First / last task. With a count, all four go to the task with that number in the present order: `12g` |
```

In `docs/keybindings.md`, replace:

```markdown
`Ctrl+H` binding became the cycle-view accelerator).
```

with:

```markdown
`Ctrl+H` binding became the cycle-view accelerator).

Any other key drops a count: it never repeats an action, and it does not outlive
a change of view, a window or a click. A bare letter is only that letter:
`Alt+Q` and `Alt+T` do nothing here, and neither does `Ctrl+G`, which makes a PDF
in the brain directory.
```

In `docs/testing.md`, replace:

```markdown
  `selected_path`).
```

with:

```markdown
  `selected_path`).
- **Movements in the list of tasks** (`tui/app_brain/tests/motions.rs`). Counts
  before every movement, in a filtered and in an empty list, what drops a count,
  and letters that keep to themselves when Alt or Ctrl is held.
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src tests docs
git commit -m "feat: let a count go with every movement (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: The palette is the toolkit's

**Files:** Create `src/tui/draw/palette.rs`, `src/tui/app_brain/tests/palette.rs`.
Delete `src/tui/draw_palette.rs`, `src/tui/palette/model.rs`,
`src/tui/palette/model_tests.rs`,
`src/tui/tests/palette_sections/row_numbering.rs`. Change `src/tui/palette/`,
`src/tui/draw/mod.rs`, `src/tui/event_loop/`, `src/tui/handlers/`,
`src/tui/overlay/mod.rs`, `src/tui/mod.rs`, `src/tui/search_view.rs`, 10 test
files, 5 files in `docs/`.

- [ ] **Step 1: Write the failing tests**

Create `src/tui/app_brain/tests/palette.rs`:

```rust
//! The command palette in the whole app.

use crossterm::event::{Event, KeyModifiers};

use super::colors::{app, frame};
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::tui::event_loop::update_application;

fn screen(app: &mut App) -> String {
    rows(&frame(app)).join("\n")
}

/// The app with the palette open and `query` typed into it.
fn app_with_query(temporary: &tempfile::TempDir, query: &str) -> App {
    let mut app = app(temporary);
    press(&mut app, KeyCode::Char('p'), KeyModifiers::CONTROL);
    for character in query.chars() {
        press(&mut app, KeyCode::Char(character), KeyModifiers::NONE);
    }
    app
}

#[test]
fn the_palette_names_the_keys_it_has_and_no_other() {
    let temporary = tempfile::tempdir().unwrap();
    let screen = screen(&mut app_with_query(&temporary, ""));

    assert!(
        screen.contains("↑↓ navigate  Enter run  Esc close"),
        "{screen}"
    );
    assert!(!screen.contains("jump"), "{screen}");
}

#[test]
fn a_digit_is_part_of_the_filter_and_runs_nothing() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_query(&temporary, "12");

    assert!(app.overlay.is_open());
    let screen = screen(&mut app);
    assert!(screen.contains(" 12. "), "{screen}");
    assert!(!screen.contains(" 13. "), "{screen}");
}

#[test]
fn the_filter_can_be_changed_in_the_middle() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_query(&temporary, "syc brain now");
    for _ in 0.."c brain now".len() {
        press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    }
    press(&mut app, KeyCode::Char('n'), KeyModifiers::NONE);

    let screen = screen(&mut app);
    assert!(screen.contains("Sync brain now"), "{screen}");
}

#[test]
fn a_paste_is_text_for_the_filter_on_one_line() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_query(&temporary, "");
    let pasted = Event::Paste("sync\nbrain now".to_owned());
    assert!(!update_application(&mut app, &pasted));

    assert!(app.overlay.is_open());
    let screen = screen(&mut app);
    assert!(screen.contains("Sync brain now"), "{screen}");
    assert!(!screen.contains("Quit brain"), "{screen}");
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod overlay_draw;
```

with:

```rust
mod overlay_draw;
mod palette;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib tests::palette
```

Expected: FAIL, 2 of the 4 new ones: `the_palette_names_the_keys_it_has_and_no_other`
(it says `# jump`) and `the_filter_can_be_changed_in_the_middle`.

- [ ] **Step 3: Build the rows, and let the toolkit keep the rest**

In `src/tui/palette/state.rs`, replace:

```rust
//! The two command surfaces built on the shared filterable palette: the
//! global command palette and the per-task actions modal.

use crossterm::event::KeyEvent;
```

with:

```rust
//! The two lists of commands: the command palette and the actions of one task.

use avandar_tui_kit::widgets::command::{PaletteRow, PaletteSettings, PaletteState};
```

In `src/tui/palette/state.rs`, replace:

```rust
use super::model::{CommandPalette, PaletteControls, PaletteRow, PaletteStep};

/// The global command palette (`Ctrl+P`) and the task actions modal (`Enter`
/// on a task) share this state; `task_actions` says which one is open.
pub(crate) struct CommandPaletteState {
    palette: CommandPalette<Command>,
    task_actions: bool,
}

impl CommandPaletteState {
    /// The global command palette: every command brain declares, worded for
    /// the targets `context` supplies.
    pub(crate) fn new(context: &PaletteContext) -> Self {
        let rows = catalog_rows(context);
        Self {
            palette: palette_over("Command palette", None, rows),
            task_actions: false,
        }
    }

    /// The task actions modal. The caller must put the pressed-on task in
    /// `context.task`; its ID titles the modal and its name is the subtitle.
    pub(crate) fn new_task_actions(context: &PaletteContext) -> Self {
        let rows = task_action_rows(context);
        let (title, subtitle) = context.task.as_ref().map_or_else(
            || ("Task actions".to_owned(), None),
            |task| {
                (
                    format!("Task {} actions", task.id),
                    Some(task.label.clone()),
                )
            },
        );
        Self {
            palette: palette_over(title, subtitle, rows),
            task_actions: true,
        }
    }

    pub(crate) const fn task_actions_modal(&self) -> bool {
        self.task_actions
    }

    pub(crate) fn title(&self) -> &str {
        self.palette.title()
    }

    pub(crate) fn subtitle(&self) -> Option<&str> {
        self.palette.subtitle()
    }

    pub(crate) fn query(&self) -> &str {
        self.palette.query()
    }

    pub(crate) fn selected(&self) -> usize {
        self.palette.selected()
    }

    #[cfg(test)]
    pub(crate) fn visible(&self) -> Vec<&PaletteRow<Command>> {
        self.palette.visible()
    }

    /// The rendered rows: each visible row's numbered label (`"N. …"`) paired
    /// with its direct-key shortcut hint, if any.
    pub(crate) fn numbered_entries(&self) -> Vec<(String, Option<&'static str>)> {
        self.palette.numbered_entries()
    }

    #[cfg(test)]
    pub(crate) fn rows(&self) -> &[PaletteRow<Command>] {
        self.palette.rows()
    }

    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> PaletteStep<Command> {
        self.palette.handle_key(key)
```

with:

```rust

/// The command palette (`Ctrl+P`): every command brain has, worded for the
/// targets `context` supplies.
pub(crate) fn create_command_palette(context: &PaletteContext) -> PaletteState<Command> {
    create_palette("Command palette", None, catalog_rows(context))
}

/// The actions of a task (`Enter` on it). The caller puts the task into
/// `context.task`: its ID is in the title and its name below it.
pub(crate) fn create_task_actions(context: &PaletteContext) -> PaletteState<Command> {
    let rows = task_action_rows(context);
    match &context.task {
        Some(task) => {
            let title = format!("Task {} actions", task.id);
            create_palette(title, Some(&task.label), rows)
        }
        None => create_palette("Task actions", None, rows),
```

In `src/tui/palette/state.rs`, replace:

```rust
fn palette_over(
    title: impl Into<String>,
    subtitle: Option<String>,
    rows: Vec<PaletteRow<Command>>,
) -> CommandPalette<Command> {
    CommandPalette::new(title, subtitle, rows, PaletteControls::COMMANDS)
```

with:

```rust
/// A palette in brain's words.
pub(super) fn create_palette<A: Clone>(
    title: impl Into<String>,
    subtitle: Option<&str>,
    rows: Vec<PaletteRow<A>>,
) -> PaletteState<A> {
    let settings = PaletteSettings::default().with_no_match("no matches");
    let list = settings
        .list
        .clone()
        .with_hint("↑↓ navigate  Enter run  Esc close");
    let settings = settings.with_list(list);
    let settings = match subtitle {
        Some(subtitle) => settings.with_subtitle(subtitle),
        None => settings,
    };
    PaletteState::new(title, rows).with_settings(settings)
```

In `src/tui/palette/mod.rs`, replace:

```rust
//!   - `model`    — the generic filterable palette widget state
//!   - `sessions` — the per-session data rows the catalog splices in
//!   - `state`    — the global palette and the task actions modal
```

with:

```rust
//!   - `sessions` — the per-session data rows the catalog splices in
//!   - `state`    — the global palette and the task actions modal, in the
//!     toolkit's `PaletteState`
```

In `src/tui/palette/mod.rs`, delete:

```rust
mod model;
```

In `src/tui/palette/mod.rs`, replace:

```rust
#[cfg(test)]
mod model_tests;

pub(crate) use command::{Command, EntryCommand, TaskCommand};
pub(crate) use context::{EntryContext, PaletteContext, TaskContext};
pub(crate) use model::PaletteStep;
pub(crate) use state::CommandPaletteState;
```

with:

```rust
pub(crate) use command::{Command, EntryCommand, TaskCommand};
pub(crate) use context::{EntryContext, PaletteContext, TaskContext};
pub(crate) use state::{create_command_palette, create_task_actions};
```

In `src/tui/palette/mod.rs`, delete:

```rust
#[cfg(test)]
pub(crate) use model::{CommandPalette, PaletteControls, PaletteRow};
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust

use crate::entry::Bucket;
```

with:

```rust

use avandar_tui_kit::widgets::command::PaletteRow;

use crate::entry::Bucket;
```

In `src/tui/palette/command/catalog.rs`, delete:

```rust
use crate::tui::palette::model::PaletteRow;
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
/// Every row of the global command palette, in canonical order and *before*
/// the text filter, each carrying the stable 1-based number the palette shows
/// (so the digit a user types always points at the same row).
```

with:

```rust
/// Every row of the global command palette, in canonical order.
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
        push_row_with_shortcut(
            &mut rows,
            label_for(command, context, LabelStyle::Palette),
            command,
            hint,
        );
        if command == Global(GlobalAction::ShowMainBrainSession) {
            for (label, action, slot_hint) in
                session_rows(&context.runnable_skill_sessions, &context.user_sessions)
            {
                push_row_with_shortcut(&mut rows, label, Global(action), slot_hint);
            }
```

with:

```rust
        rows.push(PaletteRow {
            action: command,
            label: label_for(command, context, LabelStyle::Palette),
            shortcut: hint.map(str::to_owned),
        });
        if command == Global(GlobalAction::ShowMainBrainSession) {
            rows.extend(session_rows(
                &context.runnable_skill_sessions,
                &context.user_sessions,
            ));
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
        push_row(
            &mut rows,
            label_for(command, context, LabelStyle::TaskActions),
            command,
        );
    }
    rows
}

/// Append one row, numbering it by its position. The number is what the
/// palette shows and what a typed digit selects, so it must stay 1-based and
/// gapless.
fn push_row(rows: &mut Vec<PaletteRow<Command>>, label: String, command: Command) {
    push_row_with_shortcut(rows, label, command, shortcut_for(command));
}

fn push_row_with_shortcut(
    rows: &mut Vec<PaletteRow<Command>>,
    label: String,
    command: Command,
    shortcut: Option<&'static str>,
) {
    let mut row = PaletteRow::new(label, command, shortcut);
    row.number = rows.len() + 1;
    rows.push(row);
```

with:

```rust
        rows.push(PaletteRow {
            action: command,
            label: label_for(command, context, LabelStyle::TaskActions),
            shortcut: shortcut_for(command).map(str::to_owned),
        });
    }
    rows
```

In `src/tui/palette/command/catalog.rs`, delete:

```rust
    fn rows_are_numbered_from_one_without_gaps() {
        let rows = catalog_rows(&shared());
        for (index, row) in rows.iter().enumerate() {
            assert_eq!(row.number, index + 1);
        }
    }

    #[test]
```

In `src/tui/palette/sessions.rs`, replace:

```rust

use crate::skill_session::SkillSessionKey;
```

with:

```rust

use avandar_tui_kit::widgets::command::PaletteRow;

use super::command::Command;
use crate::skill_session::SkillSessionKey;
```

In `src/tui/palette/sessions.rs`, replace:

```rust
) -> Vec<(String, GlobalAction, Option<&'static str>)> {
    let mut rows: Vec<(String, GlobalAction, Option<&'static str>)> = runnable
        .iter()
        .map(|(key, label)| (label.clone(), GlobalAction::RunSkillSession(*key), None))
        .collect();
    rows.extend(open.iter().map(|entry| {
        (
            format!("Show {} session", entry.title),
            GlobalAction::ShowSessionTab(entry.id),
            slot_shortcut_hint(entry.slot),
        )
    }));
    rows
```

with:

```rust
) -> Vec<PaletteRow<Command>> {
    let to_row = |action, label, shortcut: Option<&str>| PaletteRow {
        action: Command::Global(action),
        label,
        shortcut: shortcut.map(str::to_owned),
    };
    let start_rows = runnable
        .iter()
        .map(|(key, label)| to_row(GlobalAction::RunSkillSession(*key), label.clone(), None));
    let show_rows = open.iter().map(|entry| {
        to_row(
            GlobalAction::ShowSessionTab(entry.id),
            format!("Show {} session", entry.title),
            slot_shortcut_hint(entry.slot),
        )
    });
    start_rows.chain(show_rows).collect()
```

In `src/tui/palette/target.rs`, replace:

```rust

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust

use avandar_tui_kit::widgets::command::{PaletteRow, PaletteState};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `src/tui/palette/target.rs`, replace:

```rust
use super::model::{CommandPalette, PaletteControls, PaletteRow, PaletteStep};
```

with:

```rust
use super::state::create_palette;
```

In `src/tui/palette/target.rs`, replace:

```rust
    choices: Vec<TaskChoice>,
    palette: CommandPalette<usize>,
```

with:

```rust
    palette: PaletteState<TaskChoice>,
```

In `src/tui/palette/target.rs`, replace:

```rust
            .iter()
            .enumerate()
            .map(|(index, choice)| {
                PaletteRow::new(format!("{} · {}", choice.id, choice.label), index, None)
            })
            .collect();
        Self {
            command,
            choices,
            palette: CommandPalette::new(
                command.picker_title(),
                None,
                rows,
                PaletteControls::COMMANDS,
            ),
```

with:

```rust
            .into_iter()
            .map(|choice| {
                let label = format!("{} · {}", choice.id, choice.label);
                PaletteRow::new(choice, label)
            })
            .collect();
        let subtitle = Some("choose the task this command runs on");
        Self {
            command,
            palette: create_palette(command.picker_title(), subtitle, rows),
```

In `src/tui/palette/target.rs`, replace:

```rust
        self.choices.is_empty()
    }

    pub(crate) fn title(&self) -> &str {
        self.palette.title()
    }

    pub(crate) fn query(&self) -> &str {
        self.palette.query()
    }

    pub(crate) fn selected(&self) -> usize {
        self.palette.selected()
    }

    pub(crate) fn numbered_entries(&self) -> Vec<(String, Option<&'static str>)> {
        self.palette.numbered_entries()
    }

    /// Route a keystroke; a confirmation resolves to the chosen task.
    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> PaletteStep<TaskChoice> {
        match self.palette.handle_key(key) {
            PaletteStep::Continue => PaletteStep::Continue,
            PaletteStep::Cancel => PaletteStep::Cancel,
            PaletteStep::Confirm(index) => self
                .choices
                .get(index)
                .cloned()
                .map_or(PaletteStep::Continue, PaletteStep::Confirm),
        }
```

with:

```rust
        self.palette.rows().is_empty()
    }

    pub(crate) const fn palette_mut(&mut self) -> &mut PaletteState<TaskChoice> {
        &mut self.palette
```

In `src/tui/palette/target.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_kit::widgets::command::PaletteOutcome;

```

In `src/tui/palette/target.rs`, replace:

```rust
        let picker = TaskTargetPicker::new(TaskCommand::MarkComplete, choices());
        assert_eq!(picker.title(), "Mark which entry complete?");
```

with:

```rust
        let mut picker = TaskTargetPicker::new(TaskCommand::MarkComplete, choices());
        assert_eq!(picker.palette_mut().title(), "Mark which entry complete?");
```

In `src/tui/palette/target.rs`, replace:

```rust
        let mut picker = TaskTargetPicker::new(TaskCommand::Start, choices());
        for character in "ship".chars() {
            picker.handle_key(key(KeyCode::Char(character)));
        }
        let rows = picker.numbered_entries();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].0.contains("T2"), "{rows:?}");
```

with:

```rust
        for query in ["ship", "T2"] {
            let mut picker = TaskTargetPicker::new(TaskCommand::Start, choices());
            let palette = picker.palette_mut();
            let _ = palette.handle_paste(query);
            let visible: Vec<usize> = palette.visible_rows().collect();
            assert_eq!(visible, [1]);
            assert_eq!(palette.rows()[1].label, "T2 · Ship the thing");
        }
```

In `src/tui/palette/target.rs`, replace:

```rust
        picker.handle_key(key(KeyCode::Down));
        match picker.handle_key(key(KeyCode::Enter)) {
            PaletteStep::Confirm(choice) => assert_eq!(choice.id, "T2"),
            _ => panic!("Enter should confirm the highlighted row"),
        }
```

with:

```rust
        let _ = picker.palette_mut().handle_key(&key(KeyCode::Down));
        let outcome = picker.palette_mut().handle_key(&key(KeyCode::Enter));
        assert_eq!(outcome, PaletteOutcome::Chosen(choices().remove(1)));
```

In `src/tui/palette/target.rs`, replace:

```rust
        assert!(matches!(
            picker.handle_key(key(KeyCode::Enter)),
            PaletteStep::Continue
        ));
    }

    #[test]
    fn escape_cancels_the_task_picker() {
        let mut picker = TaskTargetPicker::new(TaskCommand::Reassign, choices());
        assert!(matches!(
            picker.handle_key(key(KeyCode::Esc)),
            PaletteStep::Cancel
        ));
```

with:

```rust
        let outcome = picker.palette_mut().handle_key(&key(KeyCode::Enter));
        assert_eq!(outcome, PaletteOutcome::Consumed);
```

Delete `src/tui/palette/model.rs`.

Delete `src/tui/palette/model_tests.rs`.

- [ ] **Step 4: Draw it, and give it keys and pastes**

Create `src/tui/draw/palette.rs`:

```rust
//! The windows that ask for one row of a list: the command palette, the
//! actions of a task, and the two pickers for what a command runs on.

use avandar_tui_kit::widgets::command::PaletteState;
use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear};

use crate::tui::palette::EntryTargetPicker;

/// The fewest rows the entry picker gets on a screen with room to spare.
const MIN_PICKER_HEIGHT: u16 = 12;

/// Draws a palette over `area`, as large as its rows need.
pub(crate) fn draw_palette<A: Clone>(
    f: &mut Frame,
    theme: &Theme,
    state: &mut PaletteState<A>,
    area: Rect,
) {
    let window = centered_rect(area, state.wanted_size(area.as_size()));
    let inner = draw_window(f, theme, state.title(), window);
    f.render_widget(state.to_widget_mut(theme), inner);
    if let Some(position) = state.cursor_position(inner) {
        f.set_cursor_position(position);
    }
}

/// The entry picker is the search of the brain directory in a window, so it
/// looks and works the same wherever a command opens it.
pub(crate) fn draw_entry_target_picker(
    f: &mut Frame,
    theme: &Theme,
    state: &mut EntryTargetPicker,
    area: Rect,
) {
    let width = area
        .width
        .saturating_sub(area.width / 6)
        .max(40)
        .min(area.width);
    let window = centered_rect(area, Size::new(width, picker_height(area.height)));
    let inner = draw_window(f, theme, state.title(), window);
    crate::picker::draw_into(f, theme, state.picker_mut(), inner);
}

/// Three fifths of the screen, so what is behind the picker stays in sight.
/// A small screen gives it more.
fn picker_height(available: u16) -> u16 {
    let three_fifths = u16::try_from(u32::from(available) * 3 / 5).unwrap_or(available);
    three_fifths.max(MIN_PICKER_HEIGHT).min(available)
}

/// Clears `window`, frames it and returns the area inside.
fn draw_window(f: &mut Frame, theme: &Theme, title: &str, window: Rect) -> Rect {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Info))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(title.to_owned(), theme.style(Role::Heading)),
            Span::raw(" "),
        ]));
    let inner = block.inner(window);
    f.render_widget(Clear, window);
    f.render_widget(block, window);
    inner
}

#[cfg(test)]
mod tests {
    use super::picker_height;

    #[test]
    fn a_picker_leaves_room_around_it_and_gets_a_whole_small_screen() {
        assert_eq!(picker_height(50), 30);
        assert_eq!(picker_height(15), 12);
        assert_eq!(picker_height(8), 8);
        assert_eq!(picker_height(0), 0);
    }
}
```

Delete `src/tui/draw_palette.rs`.

In `src/tui/draw/mod.rs`, replace:

```rust
//!   - `bands`: the rows below the panels
```

with:

```rust
//!   - `bands`: the rows below the panels
//!   - `palette`: the command palette and the pickers for a command's target
```

In `src/tui/draw/mod.rs`, replace:

```rust
pub(crate) mod geometry;
```

with:

```rust
pub(crate) mod geometry;
mod palette;
```

In `src/tui/draw/mod.rs`, replace:

```rust
use crate::tui::draw::brain_panel::{BrainPanelContext, draw_brain};
```

with:

```rust
use crate::tui::draw::brain_panel::{BrainPanelContext, draw_brain};
use crate::tui::draw::palette::{draw_entry_target_picker, draw_palette};
```

In `src/tui/draw/mod.rs`, delete:

```rust
use crate::tui::draw_palette::{draw_entry_target_picker, draw_palette, draw_task_target_picker};
```

In `src/tui/draw/mod.rs`, replace:

```rust
        Some(Overlay::TaskTargetPicker(state)) => draw_task_target_picker(f, theme, state, area),
```

with:

```rust
        Some(Overlay::TaskTargetPicker(state)) => draw_palette(f, theme, state.palette_mut(), area),
```

In `src/tui/mod.rs`, replace:

```rust
//! - `draw` / `draw_palette` / `draw_modals` / `draw_help` — the rendering of
//!   each surface.
```

with:

```rust
//! - `draw` / `draw_modals` / `draw_help` — the rendering of each surface.
```

In `src/tui/mod.rs`, delete:

```rust
mod draw_palette;
```

In `src/tui/overlay/mod.rs`, replace:

```rust
//! it, and opens, replaces and closes it, is the toolkit's.
```

with:

```rust
//! it, and opens, replaces and closes it, is the toolkit's.

use avandar_tui_kit::widgets::command::PaletteState;
```

In `src/tui/overlay/mod.rs`, replace:

```rust
use crate::tui::palette::{CommandPaletteState, EntryTargetPicker, TaskTargetPicker};
```

with:

```rust
use crate::tui::palette::{Command, EntryTargetPicker, TaskTargetPicker};
```

In `src/tui/overlay/mod.rs`, replace:

```rust
    CommandPalette(CommandPaletteState),
```

with:

```rust
    CommandPalette(PaletteState<Command>),
```

In `src/tui/overlay/mod.rs`, replace:

```rust
        CommandPaletteState, EntryCommand, EntryTargetPicker, PaletteContext, TaskCommand,
        TaskTargetPicker,
```

with:

```rust
        EntryCommand, EntryTargetPicker, PaletteContext, TaskCommand, TaskTargetPicker,
        create_command_palette,
```

In `src/tui/overlay/mod.rs`, replace:

```rust
        Overlay::CommandPalette(CommandPaletteState::new(&PaletteContext::default()))
```

with:

```rust
        Overlay::CommandPalette(create_command_palette(&PaletteContext::default()))
```

In `src/tui/handlers/overlay.rs`, replace:

```rust

use crossterm::event::{KeyCode, KeyModifiers};
```

with:

```rust

use avandar_tui_kit::widgets::command::PaletteOutcome;
use crossterm::event::{KeyCode, KeyModifiers};
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
use crate::tui::palette::{EntryPickerStep, PaletteStep};
```

with:

```rust
use crate::tui::palette::EntryPickerStep;
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    match palette.handle_key(*k) {
        PaletteStep::Continue => {}
        PaletteStep::Cancel => {
            app.overlay.close();
        }
        PaletteStep::Confirm(command) => app.execute_command(command),
```

with:

```rust
    match palette.handle_key(k) {
        PaletteOutcome::Cancelled => {
            app.overlay.close();
        }
        PaletteOutcome::Chosen(command) => app.execute_command(command),
        _ => {}
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    match picker.handle_key(*k) {
        PaletteStep::Continue => {}
        PaletteStep::Cancel => {
            app.overlay.close();
        }
        PaletteStep::Confirm(choice) => {
```

with:

```rust
    match picker.palette_mut().handle_key(k) {
        PaletteOutcome::Cancelled => {
            app.overlay.close();
        }
        PaletteOutcome::Chosen(choice) => {
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
            app.run_task_command(command, &choice);
        }
    }
```

with:

```rust
            app.run_task_command(command, &choice);
        }
        _ => {}
    }
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
use crate::tui::palette::{Command, CommandPaletteState};
```

with:

```rust
use crate::tui::palette::{Command, create_task_actions};
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
        let _ = app.overlay.open(Overlay::CommandPalette(
            CommandPaletteState::new_task_actions(&context),
        ));
```

with:

```rust
        let actions = create_task_actions(&context);
        let _ = app.overlay.open(Overlay::CommandPalette(actions));
```

In `src/tui/event_loop/run.rs`, replace:

```rust
use crate::tui::palette::CommandPaletteState;
```

with:

```rust
use crate::tui::palette::create_command_palette;
```

In `src/tui/event_loop/run.rs`, replace:

```rust
                .open(Overlay::CommandPalette(CommandPaletteState::new(&context)));
```

with:

```rust
                .open(Overlay::CommandPalette(create_command_palette(&context)));
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
use crate::tui::overlay::{ModalInput, modal_input_target};
```

with:

```rust
use crate::tui::overlay::{ModalInput, Overlay, modal_input_target};
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
    Modal(bool),
```

with:

```rust
    Modal(bool),
    /// The filter of the command palette or of the task picker.
    PaletteFilter,
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        Some(TextTarget::SessionAgent) => handle_session_tab_input(app, AgentInput::Paste(text)),
```

with:

```rust
        Some(TextTarget::SessionAgent) => handle_session_tab_input(app, AgentInput::Paste(text)),
        Some(TextTarget::PaletteFilter) => paste_into_filter(app, text),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        ModalInput::CommandPalette
        | ModalInput::TaskTargetPicker
        | ModalInput::EntryTargetPicker
```

with:

```rust
        ModalInput::CommandPalette | ModalInput::TaskTargetPicker => {
            Some(TextTarget::PaletteFilter)
        }
        ModalInput::EntryTargetPicker
```

In `src/tui/event_loop/paste.rs`, replace:

```rust

/// Types `text` into an input of brain's own, past every shortcut.
```

with:

```rust

/// Puts `text` into the filter of the open palette. Text chooses no row.
fn paste_into_filter(app: &mut App, text: &str) {
    match app.overlay.modal_mut() {
        Some(Overlay::CommandPalette(palette)) => drop(palette.handle_paste(text)),
        Some(Overlay::TaskTargetPicker(picker)) => {
            drop(picker.palette_mut().handle_paste(text));
        }
        _ => {}
    }
}

/// Types `text` into an input of brain's own, past every shortcut.
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
            TextTarget::Modal(_) | TextTarget::MainAgent | TextTarget::SessionAgent => {
```

with:

```rust
            TextTarget::Modal(_)
            | TextTarget::PaletteFilter
            | TextTarget::MainAgent
            | TextTarget::SessionAgent => {
```

In `src/tui/search_view.rs`, replace:

```rust
use crate::tui::palette::{CommandPaletteState, EntryCommand};
```

with:

```rust
use crate::tui::palette::{EntryCommand, create_command_palette};
```

In `src/tui/search_view.rs`, replace:

```rust
                .open(Overlay::CommandPalette(CommandPaletteState::new(&context)));
```

with:

```rust
                .open(Overlay::CommandPalette(create_command_palette(&context)));
```

- [ ] **Step 5: Follow in the tests**

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    let Some(Overlay::TaskTargetPicker(picker)) = app.overlay.modal() else {
        panic!("expected the task picker");
    };
    assert_eq!(picker.title(), "Mark which entry complete?");
```

with:

```rust
    let Some(Overlay::TaskTargetPicker(picker)) = app.overlay.modal_mut() else {
        panic!("expected the task picker");
    };
    assert_eq!(picker.palette_mut().title(), "Mark which entry complete?");
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
fn palette_rows(app: &App) -> Vec<(String, GlobalAction, Option<&'static str>)> {
```

with:

```rust
fn palette_rows(app: &App) -> Vec<(String, GlobalAction, Option<String>)> {
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
                Some((row.label.clone(), action, row.shortcut))
```

with:

```rust
                Some((row.label.clone(), action, row.shortcut.clone()))
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
                rows.contains(&(label.to_owned(), action, shortcut)),
```

with:

```rust
                rows.contains(&(label.to_owned(), action, shortcut.map(str::to_owned))),
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
                    && *shortcut == Some("⌥4")),
```

with:

```rust
                    && shortcut.as_deref() == Some("⌥4")),
```

In `src/tui/app_brain/tests/receiver.rs`, replace:

```rust
    app.overlay
        .replace(crate::tui::overlay::Overlay::CommandPalette(
            crate::tui::palette::CommandPaletteState::new(&context),
        ));
    for character in "enable receiver".chars() {
```

with:

```rust
    app.overlay
        .replace(crate::tui::overlay::Overlay::CommandPalette(
            crate::tui::palette::create_command_palette(&context),
        ));
    for character in "enable receiver".chars() {
```

In `src/tui/app_brain/tests/receiver.rs`, replace:

```rust
    app.overlay
        .replace(crate::tui::overlay::Overlay::CommandPalette(
            crate::tui::palette::CommandPaletteState::new(&context),
        ));
    for character in "disable receiver".chars() {
```

with:

```rust
    app.overlay
        .replace(crate::tui::overlay::Overlay::CommandPalette(
            crate::tui::palette::create_command_palette(&context),
        ));
    for character in "disable receiver".chars() {
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
use crate::tui::palette::{Command, CommandPaletteState, PaletteContext, shortcut_for};
```

with:

```rust
use crate::tui::palette::{Command, PaletteContext, create_command_palette, shortcut_for};
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let palette = CommandPaletteState::new(&PaletteContext::default());
    let rows: Vec<(String, Command, Option<&str>)> = palette
        .visible()
        .iter()
        .map(|row| (row.label.clone(), row.action, row.shortcut))
```

with:

```rust
    let palette = create_command_palette(&PaletteContext::default());
    let rows: Vec<(String, Command, Option<String>)> = palette
        .rows()
        .iter()
        .map(|row| (row.label.clone(), row.action, row.shortcut.clone()))
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let labels: Vec<&str> = palette
        .visible()
```

with:

```rust
    let labels: Vec<&str> = palette
        .rows()
```

In `src/tui/tests/palette.rs`, delete:

```rust
include!("palette_sections/row_numbering.rs");
```

In `src/tui/tests/palette_support.rs`, replace:

```rust
// vs. generic wording, the session rows, and the task actions modal.
```

with:

```rust
// vs. generic wording, the session rows, and the task actions modal.

use avandar_tui_kit::widgets::command::PaletteState;
```

In `src/tui/tests/palette_support.rs`, replace:

```rust
    Command, CommandPaletteState, EntryCommand, EntryContext, PaletteContext, TaskCommand,
    TaskContext, shortcut_for,
```

with:

```rust
    Command, EntryCommand, EntryContext, PaletteContext, TaskCommand, TaskContext,
    create_command_palette, create_task_actions, shortcut_for,
```

In `src/tui/tests/palette_support.rs`, replace:

```rust
fn palette(context: &PaletteContext) -> CommandPaletteState {
    CommandPaletteState::new(context)
}

fn actions(state: &CommandPaletteState) -> Vec<Command> {
    state.visible().iter().map(|row| row.action).collect()
}

fn label_of(state: &CommandPaletteState, command: Command) -> Option<String> {
    state
        .visible()
```

with:

```rust
fn palette(context: &PaletteContext) -> PaletteState<Command> {
    create_command_palette(context)
}

fn actions(state: &PaletteState<Command>) -> Vec<Command> {
    state.rows().iter().map(|row| row.action).collect()
}

/// The top line of the drawn palette: the subtitle, when it has one.
fn first_line_of(state: &PaletteState<Command>) -> String {
    let theme = crate::render::theme::create_theme(None, false);
    let lines = state.to_lines(ratatui::layout::Size::new(60, 12), &theme);
    lines[0].to_string().trim().to_owned()
}

fn label_of(state: &PaletteState<Command>, command: Command) -> Option<String> {
    state
        .rows()
```

Delete `src/tui/tests/palette_sections/row_numbering.rs`.

In `src/tui/tests/palette_sections/session_rows.rs`, replace:

```rust
    for row in state.visible() {
```

with:

```rust
    for row in state.rows() {
```

In `src/tui/tests/palette_sections/task_actions_modal.rs`, replace:

```rust
fn task_actions(context: &PaletteContext) -> CommandPaletteState {
    CommandPaletteState::new_task_actions(context)
}

#[test]
fn the_actions_modal_lists_only_task_commands_in_catalog_order() {
    let state = task_actions(&with_task(task("T1", true, false, LinkKind::None)));
```

with:

```rust
#[test]
fn the_actions_modal_lists_only_task_commands_in_catalog_order() {
    let state = create_task_actions(&with_task(task("T1", true, false, LinkKind::None)));
```

In `src/tui/tests/palette_sections/task_actions_modal.rs`, replace:

```rust
    let state = task_actions(&with_task(task("T1", true, true, LinkKind::Multiple)));

    assert_eq!(state.title(), "Task T1 actions");
    assert_eq!(state.subtitle(), Some("a task"));
```

with:

```rust
    let state = create_task_actions(&with_task(task("T1", true, true, LinkKind::Multiple)));

    assert_eq!(state.title(), "Task T1 actions");
    assert_eq!(first_line_of(&state), "a task");
```

In `src/tui/tests/palette_sections/task_actions_modal.rs`, replace:

```rust
    let state = task_actions(&with_task(task("H1", false, false, LinkKind::SingleNotes)));
```

with:

```rust
    let state = create_task_actions(&with_task(task("H1", false, false, LinkKind::SingleNotes)));
```

In `src/tui/tests/palette_sections/task_actions_modal.rs`, replace:

```rust
    assert!(!state.task_actions_modal());
```

with:

```rust
    assert_eq!(first_line_of(&state), ">");
```

- [ ] **Step 6: Watch them pass**

```sh
cargo test --profile fast-test --lib -- palette command_targets log_modals receiver paste
```

Expected: PASS.

- [ ] **Step 7: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
- `model.rs` is the generic filterable widget state (rows, filter, selection,
  key handling) with one `PaletteControls::COMMANDS` set — the union of what
  the two pre-merge palettes each accepted. `sessions.rs` supplies the
  per-session data rows the catalog splices in after the session block.
```

with:

```markdown
- `sessions.rs` supplies the per-session data rows the catalog splices in after
  the session block.

The list itself is the toolkit's `PaletteState`: the filter with its cursor, the
numbered rows, the highlight and the keys. `state.rs` gives it brain's words.
```

In `docs/architecture.md`, replace:

```markdown
zero disabled entries. The shared state owns
the filtered row indices and key handling (each row's matchable text includes
its 1-based number) and returns `Continue`/`Confirm`/`Cancel`; `Cancel` (Esc)
drops the overlay rather than exiting. Rendering for all four list surfaces goes
through one `draw_palette_view`, which sizes the modal to its widest row and
scrolls a list too long for the terminal.
```

with:

```markdown
zero disabled entries. `tui/draw/palette.rs` frames the palette, the task
actions and the task picker as large as `PaletteState::wanted_size` says, and
the entry picker around the search of the brain directory.
```

In `docs/decisions.md`, replace:

```markdown
catalog, one renderer, and one `PaletteControls` set that is the union of what
each surface previously accepted, so no muscle memory was dropped.
```

with:

```markdown
catalog, one renderer, and one set of keys that is the union of what each
surface previously accepted, so no muscle memory was dropped. The list and its
keys are the toolkit's `PaletteState` now. A digit is part of the filter there
too, so a task or a link can be searched by its number: the hint that promised a
jump is gone.
```

In `docs/glossary.md`, replace:

```markdown
| **command palette** | The one filterable list of **every** command, opened with `Ctrl+P` from any main view. The set never changes with app state; only each row's wording does. | `tui::palette::{Command, CommandPaletteState, catalog_rows}` |
| **named row** / **generic row** | A palette row whose target is already highlighted ("Mark T123 as complete") versus one whose target is missing ("Mark a task as complete"). | `palette::command::naming::label_for` |
| **target picker** | The "which task?" / "which file or directory?" modal a generic row raises before it runs. | `TaskTargetPicker`, `EntryTargetPicker`; `Overlay::{TaskTargetPicker, EntryTargetPicker}` |
| **task actions modal** | The palette's task rows, bound to the entry `Enter` was pressed on, with the ID dropped from each label. | `CommandPaletteState::new_task_actions` |
```

with:

```markdown
| **command palette** | The one filterable list of **every** command, opened with `Ctrl+P` from any main view. The set never changes with app state; only each row's wording does. | `tui::palette::{Command, create_command_palette, catalog_rows}` |
| **named row** / **generic row** | A palette row whose target is already highlighted ("Mark T123 as complete") versus one whose target is missing ("Mark a task as complete"). | `palette::command::naming::label_for` |
| **target picker** | The "which task?" / "which file or directory?" modal a generic row raises before it runs. | `TaskTargetPicker`, `EntryTargetPicker`; `Overlay::{TaskTargetPicker, EntryTargetPicker}` |
| **task actions modal** | The palette's task rows, bound to the entry `Enter` was pressed on, with the ID dropped from each label. | `palette::create_task_actions` |
```

In `docs/keybindings.md`, replace:

```markdown
- **Command palette** (`Ctrl+P`, any main view) — filterable; numbered rows;
  `Enter` runs, `Esc` closes. It takes at most three fifths of the terminal's
  height and scrolls inside that, keeping the selection visible and what's
  behind it as context; the footer shows your position (`31/55`) whenever the
  list is longer than the box.
```

with:

```markdown
- **Command palette** (`Ctrl+P`, any main view): numbered rows below a filter.
  Every word of the filter has to be in the row, in any order, and the number
  counts as part of the row: `12` finds row 12 and runs nothing. `Enter` runs,
  `Esc` and `Ctrl+C` close. `↑`/`↓`, `Ctrl+K`/`Ctrl+J` and `Ctrl+P`/`Ctrl+N` move
  and go round at the ends, `PgUp`/`PgDn` move by the rows shown, and
  `Ctrl+Home`/`Ctrl+End` go to the first and last row. In the filter `←`/`→`,
  `Home`/`End`, `Ctrl+U` and `Ctrl+W` work as in every field, and a line break in
  a paste is a space. It takes at most three fifths of the terminal's height and
  scrolls inside that, and shows your position (`31/71`) whenever the list is
  longer than the box.
```

In `docs/testing.md`, replace:

```markdown
- **Palette state and navigation.** The generic `CommandPalette<A>` is a pure
  state machine tested for word-atom/number filtering in any order and any
  case, empty-query restoration and empty results, selection clamping, wrapping
  movement, both Ctrl navigation alias families (`Ctrl+J/K`, `Ctrl+P/N`, upper
  and lower case), Alt-modified characters as plain text, Enter confirmation,
  and Esc/Ctrl-c cancellation.
```

with:

```markdown
- **The palette in the whole app** (`tui/app_brain/tests/palette.rs`). The keys
  named below the list, a digit that filters and runs nothing, a change in the
  middle of the filter, and a paste. The list itself is tested in the toolkit.
```

In `docs/testing.md`, replace:

```markdown
  nothing else. Row numbering stays 1-based and gapless, and one guard asserts
  the merged catalog is long enough to need the renderer's viewport.
```

with:

```markdown
  nothing else.
```

In `docs/testing.md`, delete:

```markdown
- **The palette viewport and sizing** (`tui/draw_palette.rs`). `viewport_start`
  is pure: a list that fits never scrolls, a long one scrolls only far enough to
  keep the selection visible, it stops at the last page, and a zero-height list
  is inert. `palette_height` caps a long list well short of the full terminal
  while still leaving a usable run of rows, sizes a short list (the task actions
  modal) to its own content, and hands a tiny terminal everything it has.
  `scroll_position` labels a capped list and stays silent for one that fits.
  `palette_width` fits the widest row plus its shortcut hint, and a guard proves
  `FOOTER_MIN` leaves room for the hint row and its position label.
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs
git commit -m "refactor: show the commands in the toolkit's palette (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: One table for the footers, the help and the hints

**Files:** Create `src/tasks/shortcuts/tasks.rs`,
`src/tasks/shortcuts/directory.rs`, `src/tasks/shortcuts/shell.rs`,
`src/tasks/shortcuts/row.rs`, `src/tui/draw/help.rs`,
`src/tui/app_brain/tests/hints.rs`. Delete `src/tasks/shortcuts/table.rs`,
`src/tui/draw_help.rs`. Change `src/tasks/`, `src/picker/view.rs`,
`src/tree/view.rs`, `src/render/mod.rs`, `src/tui/action/global.rs`,
`src/tui/palette/`, `src/tui/draw/`, `src/tui/handlers/overlay.rs`, the modal
states, 12 test files, `AGENTS.md`, 7 files in `docs/`.

- [ ] **Step 1: Write the failing tests**

Create `src/tui/app_brain/tests/hints.rs`:

```rust
//! The keys brain names on the screen, and that they do what they say.

use crossterm::event::KeyModifiers;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::colors::app;
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::tui::overlay::Overlay;

/// What a screen `width` cells wide and 24 rows high shows.
fn screen(app: &mut App, width: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, app))
        .unwrap();
    rows(terminal.backend().buffer())
}

/// The app in the search of the brain directory, which has `projects/plan.md`
/// and `projects/tax.md`.
fn app_in_the_directory(temporary: &tempfile::TempDir) -> App {
    let mut app = app(temporary);
    std::fs::write(
        app.context.workspace_root().join("projects/tax.md"),
        "# tax",
    )
    .unwrap();
    press(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    app
}

#[test]
fn the_search_names_the_keys_that_move_its_highlight() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_in_the_directory(&temporary);
    let footer = screen(&mut app, 100)[23].clone();
    assert!(footer.contains("Ctrl+J/Ctrl+K move"), "{footer}");

    let first = app.shell.selected_search_path();
    press(&mut app, KeyCode::Char('j'), KeyModifiers::CONTROL);
    assert_ne!(app.shell.selected_search_path(), first);
    press(&mut app, KeyCode::Char('k'), KeyModifiers::CONTROL);
    assert_eq!(app.shell.selected_search_path(), first);
}

#[test]
fn a_footer_has_whole_hints_and_ends_with_the_way_to_all_of_them() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);

    let wide = screen(&mut app, 100)[23].clone();
    assert!(wide.starts_with(" j/Down next  k/Up previous  "), "{wide}");
    assert!(wide.ends_with("  Alt+S all shortcuts "), "{wide}");
    assert!(!wide.contains("…"), "{wide}");
    let narrow = screen(&mut app, 40)[23].clone();
    assert_eq!(narrow, " j/Down next        Alt+S all shortcuts ");
}

#[test]
fn a_filter_being_typed_has_whole_hints_too() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    press(&mut app, KeyCode::Char('/'), KeyModifiers::NONE);

    let footer = screen(&mut app, 60)[23].clone();
    assert!(footer.starts_with(" type to filter  "), "{footer}");
    assert!(footer.trim_end().ends_with("  Esc cancel"), "{footer}");
}

#[test]
fn the_palette_names_the_key_that_shows_what_a_removal_does() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    press(&mut app, KeyCode::Char('p'), KeyModifiers::CONTROL);
    for character in "remove".chars() {
        press(&mut app, KeyCode::Char(character), KeyModifiers::NONE);
    }

    let screen = screen(&mut app, 100).join("\n");
    assert!(screen.contains("Ctrl+Backspace"), "{screen}");
    assert!(!screen.contains("d in modal"), "{screen}");
}

#[test]
fn ctrl_g_makes_a_pdf_in_the_directory_and_nothing_in_the_tasks() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_in_the_directory(&temporary);
    for character in "plan".chars() {
        press(&mut app, KeyCode::Char(character), KeyModifiers::NONE);
    }
    press(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert!(matches!(
        app.overlay.close(),
        Some(Overlay::SearchConfirmation(_))
    ));

    press(&mut app, KeyCode::Char('t'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert!(!app.overlay.is_open());
}

#[test]
fn the_removal_key_stops_at_the_preview() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    press(&mut app, KeyCode::Backspace, KeyModifiers::CONTROL);

    assert!(matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(_))));
    let (id, _) = app.tasks.selected_identity().unwrap();
    assert_eq!(id, "T1");
}
```

In `src/tui/app_brain/tests/help.rs`, replace:

```rust
    assert_ne!(narrow_frame(&mut app), at_the_end);
}
```

with:

```rust
    assert_ne!(narrow_frame(&mut app), at_the_end);
}

#[test]
fn capital_g_goes_to_the_last_shortcut_and_g_back_to_the_first() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    open_help(&mut app);
    let at_the_start = narrow_frame(&mut app);

    press(&mut app, KeyCode::Char('G'));
    let at_the_end = narrow_frame(&mut app);
    assert_ne!(at_the_end, at_the_start);
    press(&mut app, KeyCode::PageDown);
    assert_eq!(narrow_frame(&mut app), at_the_end);
    press(&mut app, KeyCode::Char('g'));
    assert_eq!(narrow_frame(&mut app), at_the_start);
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod help;
```

with:

```rust
mod help;
mod hints;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib -- tests::hints tests::help
```

Expected: FAIL, 5: `the_search_names_the_keys_that_move_its_highlight`,
`a_footer_has_whole_hints_and_ends_with_the_way_to_all_of_them`,
`a_filter_being_typed_has_whole_hints_too`,
`the_palette_names_the_key_that_shows_what_a_removal_does` and
`capital_g_goes_to_the_last_shortcut_and_g_back_to_the_first`.

- [ ] **Step 3: Write every key down once**

Create `src/tasks/shortcuts/row.rs`:

```rust
//! What the rows of every table are made of.

use avandar_tui_kit::widgets::command::{KeyChord, Shortcut, ShortcutCommands, ShortcutKeys};
use crossterm::event::{KeyCode, KeyModifiers};

use crate::tui::palette::Command;

use ShortcutCommands::None as NoCommand;

pub(super) type Row = Shortcut<Command>;
pub(super) type Commands = ShortcutCommands<Command>;

// Why a key has no command.
pub(super) const MOVES: Commands = NoCommand("it only moves the highlight");
pub(super) const SCROLLS: Commands = NoCommand("it only scrolls");
pub(super) const GOES_ROUND: Commands = NoCommand("each stop has a command of its own");
pub(super) const LISTS: Commands = NoCommand("it opens a list of commands");
pub(super) const EDITS: Commands = NoCommand("it edits or closes the field that has the keyboard");

pub(super) const UP: KeyChord = KeyChord::plain(KeyCode::Up);
pub(super) const DOWN: KeyChord = KeyChord::plain(KeyCode::Down);
pub(super) const LEFT: KeyChord = KeyChord::plain(KeyCode::Left);
pub(super) const RIGHT: KeyChord = KeyChord::plain(KeyCode::Right);
pub(super) const ESCAPE: KeyChord = KeyChord::plain(KeyCode::Esc);
pub(super) const ENTER: KeyChord = KeyChord::plain(KeyCode::Enter);
pub(super) const CTRL_ENTER: KeyChord = KeyChord::new(KeyCode::Enter, KeyModifiers::CONTROL);

/// A bare letter or sign.
pub(super) const fn key(character: char) -> KeyChord {
    KeyChord::character(character)
}

/// Keys that do the same. `group` is a heading of the help window, `label`
/// stands in a footer and `description` in the help window.
pub(super) const fn row(
    group: &'static str,
    keys: &'static [KeyChord],
    label: &'static str,
    description: &'static str,
    commands: Commands,
) -> Row {
    Shortcut {
        keys: ShortcutKeys::Chords(keys),
        label,
        description,
        group,
        is_in_footer: false,
        commands,
    }
}

/// `row` with keys that a list of chords cannot say.
pub(super) const fn with_text(keys: &'static str, row: Row) -> Row {
    Shortcut {
        keys: ShortcutKeys::Text(keys),
        ..row
    }
}

pub(super) const fn in_footer(row: Row) -> Row {
    Shortcut {
        is_in_footer: true,
        ..row
    }
}

/// A row of a table that is only a footer.
pub(super) const fn hint(
    keys: &'static [KeyChord],
    label: &'static str,
    commands: Commands,
) -> Row {
    in_footer(row("", keys, label, label, commands))
}
```

Create `src/tasks/shortcuts/tasks.rs`:

```rust
//! The keys of the list of tasks.

use avandar_tui_kit::widgets::command::{KeyChord, ShortcutCommands::Runs};
use crossterm::event::{KeyCode, KeyModifiers};

use super::row::{
    CTRL_ENTER, DOWN, EDITS, ENTER, ESCAPE, GOES_ROUND, LEFT, LISTS, MOVES, RIGHT, Row, UP, hint,
    in_footer, key, row, with_text,
};
use crate::tasks::view::View;
use crate::tui::action::GlobalAction as Action;
use crate::tui::palette::Command::{Global, Task};
use crate::tui::palette::TaskCommand;

const NAVIGATION: &str = "Navigation";
const VIEWS: &str = "Views";
const TASK_ACTIONS: &str = "Task actions";
const TASK_FILTERS: &str = "Task filters";

const PAGE_UP: KeyChord = KeyChord::plain(KeyCode::PageUp);
const PAGE_DOWN: KeyChord = KeyChord::plain(KeyCode::PageDown);
const HOME: KeyChord = KeyChord::plain(KeyCode::Home);
const END: KeyChord = KeyChord::plain(KeyCode::End);
const TAB: KeyChord = KeyChord::plain(KeyCode::Tab);
const SHIFT_TAB: KeyChord = KeyChord::plain(KeyCode::BackTab);
const BACKSPACE: KeyChord = KeyChord::plain(KeyCode::Backspace);
const CTRL_BACKSPACE: KeyChord = KeyChord::new(KeyCode::Backspace, KeyModifiers::CONTROL);

pub(super) const LIST: &[Row] = &[
    in_footer(row(
        NAVIGATION,
        &[key('j'), DOWN],
        "next",
        "Next task. A count before it repeats it, as in 3j",
        MOVES,
    )),
    in_footer(row(
        NAVIGATION,
        &[key('k'), UP],
        "previous",
        "Previous task. It takes a count",
        MOVES,
    )),
    row(
        NAVIGATION,
        &[key('d')],
        "half down",
        "Half a page down. It takes a count",
        MOVES,
    ),
    row(
        NAVIGATION,
        &[key('u')],
        "half up",
        "Half a page up. It takes a count",
        MOVES,
    ),
    row(
        NAVIGATION,
        &[PAGE_DOWN],
        "page down",
        "A page down. It takes a count",
        MOVES,
    ),
    row(
        NAVIGATION,
        &[PAGE_UP],
        "page up",
        "A page up. It takes a count",
        MOVES,
    ),
    row(
        NAVIGATION,
        &[key('g'), HOME],
        "first",
        "First task. After a count the task with that number, as in 12g",
        MOVES,
    ),
    row(
        NAVIGATION,
        &[key('G'), END],
        "last",
        "Last task. After a count the task with that number, as in 12G",
        MOVES,
    ),
    row(
        NAVIGATION,
        &[key('l')],
        "notes",
        "Expand or collapse the notes of the highlighted entry",
        Runs(&[Task(TaskCommand::ToggleNotes)]),
    ),
    row(
        NAVIGATION,
        &[RIGHT],
        "expand",
        "Expand its notes",
        Runs(&[Task(TaskCommand::ToggleNotes)]),
    ),
    row(
        NAVIGATION,
        &[LEFT],
        "collapse",
        "Collapse its notes",
        Runs(&[Task(TaskCommand::ToggleNotes)]),
    ),
    in_footer(row(
        VIEWS,
        &[TAB],
        "view",
        "Next view of the tasks",
        GOES_ROUND,
    )),
    row(
        VIEWS,
        &[SHIFT_TAB],
        "previous view",
        "Previous view of the tasks",
        GOES_ROUND,
    ),
    row(
        VIEWS,
        &[key('t')],
        "today",
        "Today's tasks",
        Runs(&[Global(Action::ShowTaskView(View::Today))]),
    ),
    row(
        VIEWS,
        &[key('m')],
        "MIT",
        "The most important tasks",
        Runs(&[Global(Action::ShowTaskView(View::Mit))]),
    ),
    row(
        VIEWS,
        &[key('p')],
        "past due",
        "Past-due tasks",
        Runs(&[Global(Action::ShowTaskView(View::PastDue))]),
    ),
    row(
        VIEWS,
        &[key('w')],
        "week",
        "This week's tasks",
        Runs(&[Global(Action::ShowTaskView(View::Week))]),
    ),
    row(
        VIEWS,
        &[key('h')],
        "habits",
        "Habits. Expanded notes are collapsed first",
        Runs(&[Global(Action::ShowTaskView(View::Habits))]),
    ),
    row(
        VIEWS,
        &[key('b')],
        "backlog",
        "The backlog",
        Runs(&[Global(Action::ShowTaskView(View::Backlog))]),
    ),
    row(
        VIEWS,
        &[key('a')],
        "all",
        "All tasks",
        Runs(&[Global(Action::ShowTaskView(View::All))]),
    ),
    in_footer(row(
        TASK_ACTIONS,
        &[ENTER],
        "actions",
        "Choose an action for the highlighted entry",
        LISTS,
    )),
    in_footer(row(
        TASK_ACTIONS,
        &[KeyChord::ctrl('d')],
        "done",
        "Complete the highlighted entry, after a question",
        Runs(&[Task(TaskCommand::MarkComplete)]),
    )),
    row(
        TASK_ACTIONS,
        &[CTRL_BACKSPACE],
        "remove",
        "Show what removing the highlighted task does. Habits have no removal here",
        Runs(&[Task(TaskCommand::Remove)]),
    ),
    with_text(
        "d",
        row(
            TASK_ACTIONS,
            &[],
            "delete",
            "In that window: delete the task, when the window offers it. Cancel is the default",
            Runs(&[Task(TaskCommand::Remove)]),
        ),
    ),
    in_footer(row(
        TASK_ACTIONS,
        &[KeyChord::ctrl('o')],
        "links",
        "Open the links of the highlighted entry: Linear and those in its notes",
        Runs(&[Task(TaskCommand::OpenLinks)]),
    )),
    row(
        TASK_ACTIONS,
        &[key('r')],
        "reload",
        "Read tasks.csv and habits.csv again",
        Runs(&[Global(Action::ReloadTasks)]),
    ),
    in_footer(row(
        TASK_FILTERS,
        &[key('/')],
        "search",
        "Filter the tasks while you type",
        Runs(&[Global(Action::SearchTasks)]),
    )),
    row(
        TASK_FILTERS,
        &[ESCAPE],
        "clear",
        "Clear the filters of the tasks. Without one, quit",
        Runs(&[Global(Action::ClearTaskFilters)]),
    ),
];

/// The footer while a filter is typed.
pub(super) const FILTER_FOOTER: &[Row] = &[
    with_text("type", hint(&[], "to filter", EDITS)),
    hint(&[BACKSPACE], "delete", EDITS),
    hint(&[ESCAPE], "cancel", EDITS),
    hint(&[ENTER], "keep filter", EDITS),
    hint(&[CTRL_ENTER], "actions", LISTS),
    hint(
        &[KeyChord::ctrl('d')],
        "done",
        Runs(&[Task(TaskCommand::MarkComplete)]),
    ),
    hint(&[KeyChord::ctrl('u')], "clear", EDITS),
    hint(&[UP, DOWN], "move", MOVES),
];
```

Create `src/tasks/shortcuts/directory.rs`:

```rust
//! The keys of the brain directory, in its search and in its tree.

use avandar_tui_kit::widgets::command::KeyChord;
use avandar_tui_kit::widgets::command::ShortcutCommands::{None as NoCommand, Runs};
use crossterm::event::{KeyCode, KeyModifiers};

use super::row::{
    CTRL_ENTER, Commands, DOWN, EDITS, ENTER, ESCAPE, LEFT, LISTS, MOVES, RIGHT, Row, UP, hint,
    key, row, with_text,
};
use crate::tui::action::GlobalAction as Action;
use crate::tui::palette::Command::{Entry, Global};
use crate::tui::palette::EntryCommand;

const BRAIN_DIRECTORY: &str = "Brain directory";
const DIRECTORY_TREE: &str = "Directory tree";

const ALT_ENTER: KeyChord = KeyChord::new(KeyCode::Enter, KeyModifiers::ALT);
const BACK_TO_SEARCH: Commands = NoCommand("the search has a command of its own");

/// In both, as far as they act on the highlighted entry.
pub(super) const ENTRIES: &[Row] = &[
    row(
        BRAIN_DIRECTORY,
        &[ENTER],
        "open",
        "Open the highlighted entry: text in an editor tab, a directory in Finder, the rest in its app. On ../ in the tree, one directory up",
        Runs(&[Entry(EntryCommand::Open)]),
    ),
    row(
        BRAIN_DIRECTORY,
        &[CTRL_ENTER],
        "reveal",
        "Show its directory in Finder",
        Runs(&[Entry(EntryCommand::Reveal)]),
    ),
    row(
        BRAIN_DIRECTORY,
        &[ALT_ENTER],
        "explore",
        "Show it in the tree, and from the tree go back to the search",
        Runs(&[Entry(EntryCommand::Explore)]),
    ),
    row(
        BRAIN_DIRECTORY,
        &[KeyChord::ctrl('g')],
        "PDF",
        "Make a PDF of the highlighted markdown file, after a question",
        Runs(&[Entry(EntryCommand::CreatePdf)]),
    ),
    row(
        BRAIN_DIRECTORY,
        &[KeyChord::ctrl('d')],
        "trash",
        "Move the highlighted entry to the Trash, after a question",
        Runs(&[Entry(EntryCommand::Delete)]),
    ),
    row(
        BRAIN_DIRECTORY,
        &[KeyChord::ctrl('r')],
        "refresh",
        "Read the brain directory again and keep the query",
        Runs(&[Global(Action::RefreshBrainDirectory)]),
    ),
];

/// In the tree only.
pub(super) const TREE: &[Row] = &[
    row(DIRECTORY_TREE, &[key('j'), DOWN], "next", "Next row", MOVES),
    row(
        DIRECTORY_TREE,
        &[key('k'), UP],
        "previous",
        "Previous row",
        MOVES,
    ),
    row(
        DIRECTORY_TREE,
        &[key('l'), RIGHT],
        "expand",
        "Expand the highlighted directory",
        MOVES,
    ),
    row(
        DIRECTORY_TREE,
        &[key('h'), LEFT],
        "collapse",
        "Collapse it, or go to the directory it is in",
        MOVES,
    ),
    row(
        DIRECTORY_TREE,
        &[key(' ')],
        "toggle",
        "Expand or collapse it",
        MOVES,
    ),
    row(
        DIRECTORY_TREE,
        &[key('H')],
        "first sibling",
        "First row of the same directory",
        MOVES,
    ),
    row(
        DIRECTORY_TREE,
        &[key('L')],
        "last sibling",
        "Last row of the same directory",
        MOVES,
    ),
    row(
        DIRECTORY_TREE,
        &[key('.')],
        "hidden",
        "Show or hide names that start with a dot. The workspace's other machines follow",
        Runs(&[Global(Action::ToggleHiddenFiles)]),
    ),
    row(
        DIRECTORY_TREE,
        &[ESCAPE],
        "search",
        "Back to the search",
        BACK_TO_SEARCH,
    ),
];

/// The footer of the search.
pub(super) const SEARCH_FOOTER: &[Row] = &[
    with_text("type", hint(&[], "to filter", EDITS)),
    hint(&[KeyChord::ctrl('j'), KeyChord::ctrl('k')], "move", MOVES),
    hint(&[ENTER], "open", Runs(&[Entry(EntryCommand::Open)])),
    hint(
        &[CTRL_ENTER],
        "reveal",
        Runs(&[Entry(EntryCommand::Reveal)]),
    ),
    hint(&[KeyChord::ctrl('p')], "palette", LISTS),
    hint(&[ESCAPE], "quit", Runs(&[Global(Action::Quit)])),
];

/// The footer of the tree. The arrows do the same as the letters.
pub(super) const TREE_FOOTER: &[Row] = &[
    hint(&[key('j'), key('k')], "move", MOVES),
    hint(&[key('h'), key('l')], "collapse/expand", MOVES),
    hint(&[ENTER], "open", Runs(&[Entry(EntryCommand::Open)])),
    hint(
        &[key('.')],
        "hidden",
        Runs(&[Global(Action::ToggleHiddenFiles)]),
    ),
    hint(&[ESCAPE], "search", BACK_TO_SEARCH),
];
```

Create `src/tasks/shortcuts/shell.rs`:

```rust
//! The keys that work whatever view is showing.

use avandar_tui_kit::widgets::command::KeyChord;
use avandar_tui_kit::widgets::command::ShortcutCommands::{None as NoCommand, Runs};
use crossterm::event::{KeyCode, KeyModifiers};

use super::row::{GOES_ROUND, LISTS, Row, SCROLLS, in_footer, key, row, with_text};
use crate::tui::action::GlobalAction as Action;
use crate::tui::palette::Command::{Global, Task};
use crate::tui::palette::TaskCommand;

const BRAIN_PANEL: &str = "Brain panel";
const GLOBAL: &str = "Global";

const CTRL_SHIFT_M: KeyChord = KeyChord::new(
    KeyCode::Char('m'),
    KeyModifiers::CONTROL.union(KeyModifiers::SHIFT),
);

pub(super) const EVERYWHERE: &[Row] = &[
    in_footer(row(
        BRAIN_PANEL,
        &[KeyChord::ctrl('m')],
        "brain",
        "Open or focus Main from either panel. A terminal that sends Enter for it: Alt+H, then Ctrl+P and Message brain",
        Runs(&[Global(Action::MessageBrain)]),
    )),
    row(
        BRAIN_PANEL,
        &[CTRL_SHIFT_M],
        "about task",
        "Message brain about the highlighted entry, in terminals that tell this key from Ctrl+M",
        Runs(&[Task(TaskCommand::MessageBrainAbout)]),
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::ctrl('x')],
        "close session",
        "Close the session on the screen. Closing a receiver's cancels its request and tells the sender, unless it was answered",
        Runs(&[Global(Action::CloseSession)]),
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::ctrl('n')],
        "new conversation",
        "Start a new conversation in the session on the screen: it types /new. Not for a receiver's, nor while the session starts or closes",
        Runs(&[Global(Action::NewConversation)]),
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::alt('h')],
        "main view",
        "Give the keyboard to the main view",
        Runs(&[Global(Action::FocusMainPanel)]),
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::alt('l')],
        "brain panel",
        "Give the keyboard to the brain panel",
        Runs(&[Global(Action::FocusBrainPanel)]),
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::alt(']')],
        "next tab",
        "Next tab of the brain panel",
        Runs(&[Global(Action::CycleBrainTab(true))]),
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::alt('[')],
        "previous tab",
        "Previous tab of the brain panel",
        Runs(&[Global(Action::CycleBrainTab(false))]),
    ),
    with_text(
        "Alt+1 to Alt+9",
        row(
            BRAIN_PANEL,
            &[],
            "tab",
            "The tab with that number, in terminals that send Alt with a digit",
            NoCommand("each open session has a row of its own"),
        ),
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::alt('u')],
        "scroll up",
        "Half a page up in the focused panel",
        SCROLLS,
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::alt('d')],
        "scroll down",
        "Half a page down in the focused panel",
        SCROLLS,
    ),
    row(
        BRAIN_PANEL,
        &[KeyChord::ctrl('a')],
        "agenda",
        "Open today's agenda. Without one brain asks whether to make it",
        Runs(&[Global(Action::OpenAgenda)]),
    ),
    with_text(
        "Esc",
        row(
            GLOBAL,
            &[],
            "dismiss",
            "Dismiss an error, once no window is open",
            NoCommand("it only closes a message"),
        ),
    ),
    row(
        GLOBAL,
        &[KeyChord::ctrl('l')],
        "next main view",
        "Next main view: tasks, brain directory, logs",
        GOES_ROUND,
    ),
    row(
        GLOBAL,
        &[KeyChord::ctrl('h')],
        "previous main view",
        "Previous main view",
        GOES_ROUND,
    ),
    row(
        GLOBAL,
        &[KeyChord::ctrl('t')],
        "tasks",
        "Show the tasks",
        Runs(&[Global(Action::ShowTasks)]),
    ),
    row(
        GLOBAL,
        &[KeyChord::ctrl('b')],
        "brain directory",
        "Show the search of the brain directory",
        Runs(&[Global(Action::ShowBrainSearch)]),
    ),
    row(
        GLOBAL,
        &[KeyChord::ctrl('e')],
        "explorer",
        "Show the brain directory as a tree, from its root and collapsed",
        Runs(&[Global(Action::OpenFileExplorer)]),
    ),
    in_footer(row(
        GLOBAL,
        &[KeyChord::ctrl('p')],
        "palette",
        "Choose from every command brain has",
        LISTS,
    )),
    row(
        GLOBAL,
        &[KeyChord::alt('s')],
        "all shortcuts",
        "Show this list",
        Runs(&[Global(Action::ShowShortcuts)]),
    ),
    row(
        GLOBAL,
        &[KeyChord::ctrl('q')],
        "quit",
        "Quit from everywhere, once changes to tasks are saved",
        Runs(&[Global(Action::Quit)]),
    ),
    in_footer(row(
        GLOBAL,
        &[key('q')],
        "quit",
        "Quit from the list of tasks",
        Runs(&[Global(Action::Quit)]),
    )),
    row(
        GLOBAL,
        &[KeyChord::ctrl('c')],
        "quit",
        "Quit from the tasks or the brain directory",
        Runs(&[Global(Action::Quit)]),
    ),
];
```

In `src/tasks/shortcuts.rs`, replace:

```rust
//! The single source of truth for every keybinding the shell exposes.
//!
//! Both the compact footer (a curated subset + `Alt+S`) and the full help modal
//! (`Alt+S` → everything, grouped) render from [`ALL`]. The actual key
//! *handling* lives in `tui::handlers` / `tui::keymap`; this table is the
//! human-facing catalogue, so when you add or change a binding, update its row
//! here and the footer + help modal follow automatically.
//!
//! Each row also names the [`Command`]s it runs. That is what keeps brain's
//! shortcut-parity invariant honest: **no shortcut without a command-palette
//! row**. A binding that is pure navigation or modal-internal input (moving the
//! cursor, paging, typing into a filter) carries an empty list and says so in
//! its description; anything that *does* something carries the command the
//! palette runs for it, and a guard test proves the palette lists it.
//!
//! Keep `keys` short — it's what shows in the footer chip. `label` is the
//! one-word footer caption; `desc` is the fuller sentence the help modal uses.
//!
//! This file owns the model; `table` owns the rows, and `tests` owns the two
//! guards.
```

with:

```rust
//! Every key of the shell, in one table.
//!
//! The footers, the help window (`Alt+S`) and the hints beside the rows of the
//! command palette are made from it. What a key does is decided in
//! `tui::keymap` and in the handlers: when you add or change a key there,
//! change its row here. The tests press every key of the table and compare
//! what it runs with the command its row names, so the two cannot drift apart.
//!
//! A row names the [`Command`] its keys run, and the catalog of the palette
//! has to list it: **no shortcut without a command-palette row**. A key that
//! only moves, or opens something that is not one command, says why it has
//! none.
//!
//! This file owns what is made from the rows. `tasks`, `directory` and `shell`
//! own the rows, each for the place its keys work in.

use std::sync::LazyLock;

use avandar_tui_kit::widgets::command::{HelpState, KeyChord, ShortcutTable};
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
use ratatui::text::{Line, Span};
```

In `src/tasks/shortcuts.rs`, replace:

```rust
mod table;

pub(crate) use table::ALL;

/// Which surface a shortcut belongs to. Drives the grouping in the help modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Navigation,
    Views,
    TaskActions,
    BrainDirectory,
    Brain,
    Search,
    Global,
}

impl Group {
    /// Section heading shown in the help modal, in display order.
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Navigation => "Navigation",
            Self::Views => "Views",
            Self::TaskActions => "Task actions",
            Self::BrainDirectory => "Brain directory",
            Self::Brain => "Brain panel",
            Self::Search => "Search",
            Self::Global => "Global",
        }
    }

    /// Groups in the order the help modal lists them.
    pub(crate) const ORDER: [Self; 7] = [
        Self::Navigation,
        Self::Views,
        Self::TaskActions,
        Self::BrainDirectory,
        Self::Brain,
        Self::Search,
        Self::Global,
    ];
}

/// One keybinding row.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shortcut {
    /// Display form of the key(s), e.g. `"j / k"`, `"^D"`, `"Alt+S"`.
    pub(crate) keys: &'static str,
    /// One-word caption for the compact footer.
    pub(crate) label: &'static str,
    /// Fuller description shown in the help modal.
    pub(crate) desc: &'static str,
    /// Which surface this belongs to.
    pub(crate) group: Group,
    /// Whether the compact footer shows this binding (before the ellipsis).
    pub(crate) in_footer: bool,
    /// The command-palette command(s) this binding runs. Empty **only** for
    /// pure navigation or modal-internal input, which is not a command.
    ///
    /// This is a specification, not runtime data: nothing dispatches through
    /// it, and the guard test beside it is what reads it to prove every acting
    /// key has a palette row.
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the parity guard test"))]
    pub(crate) commands: &'static [Command],
}

/// The curated subset rendered in the compact footer (those flagged
/// `in_footer`), in table order.
pub(crate) fn footer_subset() -> Vec<&'static Shortcut> {
    ALL.iter().filter(|s| s.in_footer).collect()
}

/// Shortcuts belonging to `group`, in table order. Used by the help modal.
pub(crate) fn in_group(group: Group) -> Vec<&'static Shortcut> {
    ALL.iter().filter(|s| s.group == group).collect()
```

with:

```rust
mod directory;
mod row;
mod shell;
mod tasks;

/// Every key, in the order of the help window.
pub(crate) static SHORTCUTS: LazyLock<ShortcutTable<Command>> = LazyLock::new(|| {
    let parts = [
        tasks::LIST,
        directory::ENTRIES,
        directory::TREE,
        shell::EVERYWHERE,
    ];
    ShortcutTable::new(parts.concat().leak())
});

/// The keys while a filter of the tasks is typed.
static FILTER_KEYS: ShortcutTable<Command> = ShortcutTable::new(tasks::FILTER_FOOTER);

/// The keys in the search of the brain directory.
static SEARCH_KEYS: ShortcutTable<Command> = ShortcutTable::new(directory::SEARCH_FOOTER);

/// The keys in the tree of the brain directory.
static TREE_KEYS: ShortcutTable<Command> = ShortcutTable::new(directory::TREE_FOOTER);

/// The help window, at its first shortcut.
pub(crate) fn create_help() -> HelpState {
    HelpState::from_shortcuts(&SHORTCUTS)
        .with_closing_chords(['q', 'Q', '?'].map(KeyChord::character).to_vec())
}

/// The footer of the list of tasks: the shortcuts that fit, and at the right
/// end the key that shows them all. `count` is a count typed so far.
pub(crate) fn tasks_footer_line(theme: &Theme, width: u16, count: Option<u16>) -> Line<'static> {
    let start = count.map_or_else(|| " ".to_owned(), |count| format!(" {count}× "));
    let start_width = u16::try_from(cell_width(&start)).unwrap_or(u16::MAX);
    let all_shortcuts = Line::from(vec![
        Span::styled("Alt+S", theme.style(Role::Accent)),
        Span::styled(" all shortcuts", theme.style(Role::Muted)),
    ]);
    // One cell stays free at the right, as at the left.
    let room = width.saturating_sub(start_width + 1);
    let hints = SHORTCUTS.footer_line(room, &all_shortcuts, theme);
    let mut spans = vec![Span::styled(start, theme.style(Role::Warning))];
    spans.extend(hints.spans);
    Line::from(spans)
}

/// The footer while a filter of the tasks is typed.
pub(crate) fn filter_footer_line(theme: &Theme, width: u16) -> Line<'static> {
    hints_line(&FILTER_KEYS, theme, width)
}

/// The footer of the search of the brain directory.
pub(crate) fn search_footer_line(theme: &Theme, width: u16) -> Line<'static> {
    hints_line(&SEARCH_KEYS, theme, width)
}

/// The footer of the tree of the brain directory.
pub(crate) fn tree_footer_line(theme: &Theme, width: u16) -> Line<'static> {
    hints_line(&TREE_KEYS, theme, width)
}

fn hints_line(keys: &ShortcutTable<Command>, theme: &Theme, width: u16) -> Line<'static> {
    let hints = keys.footer_line(width.saturating_sub(1), &Line::default(), theme);
    let mut spans = vec![Span::raw(" ")];
    spans.extend(hints.spans);
    Line::from(spans)
```

Delete `src/tasks/shortcuts/table.rs`.

- [ ] **Step 4: Make the footers from it**

In `src/tasks/render/chrome.rs`, replace:

```rust
//! Renders the header banner (title, view strip, active-filter chips), the
//! normal and search-mode footers, the live search bar, and the empty-state
//! body for a zero-match search.

use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

with:

```rust
//! Renders the header banner (title, view strip, active-filter chips), the live
//! search bar, and the empty-state body for a zero-match search. The footers are
//! made from the table in `tasks::shortcuts`.

use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tasks/render/chrome.rs`, delete:

```rust
use crate::tasks::shortcuts;
```

In `src/tasks/render/chrome.rs`, delete:

```rust
/// The compact footer.
///
/// The curated `shortcuts::footer_subset()` rendered
/// left-to-right until the row is nearly full, then a `…  ? all` tail that
/// points at the help modal (`?`). Width-aware so it never overflows the
/// panel — when the brain panel halves the width, fewer chips fit and the
/// ellipsis appears earlier; the full list is always one `?` away.
///
/// This renders straight off the `shortcuts` table, the single source of
/// truth, so adding a binding there updates the footer automatically.
#[must_use]
pub fn compact_footer_line(
    theme: &Theme,
    width: u16,
    pending_count: Option<u16>,
) -> Line<'static> {
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let lbl = theme.style(Role::Muted);
    let dot = theme.style(Role::Faint);

    // The tail (`…   Alt+S all shortcuts`) is always shown; reserve room for it.
    let tail = "…   Alt+S all shortcuts";
    let tail_w = cell_width(tail) + 1; // + leading space
    let budget = usize::from(width);

    let mut spans: Vec<Span<'static>> = vec![Span::raw(" ")];
    let mut used = 1usize;

    // Vim-style count prefix indicator, shown while digits are pending.
    if let Some(n) = pending_count {
        let chip = format!("{n}× ");
        used += cell_width(&chip);
        spans.push(Span::styled(
            chip,
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ));
    }

    for s in shortcuts::footer_subset() {
        // `keys label   ` — width of this chunk including the trailing gap.
        let chunk_w = cell_width(s.keys) + 1 + cell_width(s.label) + 3;
        if used + chunk_w + tail_w > budget {
            break;
        }
        spans.push(Span::styled(s.keys, key));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(s.label, lbl));
        spans.push(Span::styled("   ", dot));
        used += chunk_w;
    }

    spans.push(Span::styled("…   ", dot));
    spans.push(Span::styled("Alt+S", key));
    spans.push(Span::styled(" all shortcuts", lbl));
    Line::from(spans)
}

#[must_use]
pub fn search_footer_line(theme: &Theme) -> Line<'static> {
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let lbl = theme.style(Role::Muted);
    let dot = theme.style(Role::Faint);
    Line::from(vec![
        Span::raw(" "),
        Span::styled("type", key),
        Span::styled(" to filter", lbl),
        Span::styled("   ", dot),
        Span::styled("⌫", key),
        Span::styled(" delete", lbl),
        Span::styled("   ", dot),
        Span::styled("Esc", key),
        Span::styled(" cancel", lbl),
        Span::styled("   ", dot),
        Span::styled("Enter", key),
        Span::styled(" keep filter", lbl),
        Span::styled("   ", dot),
        Span::styled("^⏎", key),
        Span::styled(" actions", lbl),
        Span::styled("   ", dot),
        Span::styled("^D", key),
        Span::styled(" done", lbl),
        Span::styled("   ", dot),
        Span::styled("^U", key),
        Span::styled(" clear", lbl),
        Span::styled("   ", dot),
        Span::styled("↑↓ PgUp/Dn", key),
        Span::styled(" scroll", lbl),
    ])
}

```

In `src/tasks/render/mod.rs`, replace:

```rust
pub(crate) use chrome::{
    compact_footer_line, header_lines, no_matches_lines, search_bar_line, search_footer_line,
};
```

with:

```rust
pub(crate) use chrome::{header_lines, no_matches_lines, search_bar_line};
```

In `src/render/mod.rs`, delete:

```rust
    ])
}

/// The tree sub-view's footer.
///
/// It names navigation rather than filtering, because the tree has no query
/// line. Only the four keys a reader needs to get moving fit: `hjkl` stands in
/// for the arrows it aliases, and reveal, expand and the explorer itself stay
/// discoverable through `Alt+S` and the palette.
#[must_use]
pub fn tree_footer_line(theme: &Theme) -> Line<'static> {
    let key = primary_bold(theme);
    let lbl = theme.style(Role::Muted);
    let dot = theme.style(Role::Faint);
    Line::from(vec![
        Span::raw(" "),
        Span::styled("hjkl", key),
        Span::styled(" move", lbl),
        Span::styled("   ", dot),
        Span::styled("↵", key),
        Span::styled(" open", lbl),
        Span::styled("   ", dot),
        Span::styled(".", key),
        Span::styled(" hidden", lbl),
        Span::styled("   ", dot),
        Span::styled("esc", key),
        Span::styled(" search", lbl),
    ])
}

#[must_use]
pub fn footer_line(theme: &Theme) -> Line<'static> {
    let key = primary_bold(theme);
    let lbl = theme.style(Role::Muted);
    let dot = theme.style(Role::Faint);
    Line::from(vec![
        Span::raw(" "),
        Span::styled("type", key),
        Span::styled(" filter", lbl),
        Span::styled("   ", dot),
        Span::styled("↑↓", key),
        Span::styled(" / ", dot),
        Span::styled("C-k C-n", key),
        Span::styled(" move", lbl),
        Span::styled("   ", dot),
        Span::styled("Enter", key),
        Span::styled(" open file", lbl),
        Span::styled("   ", dot),
        Span::styled("C-Enter", key),
        Span::styled(" reveal in Finder", lbl),
        Span::styled("   ", dot),
        Span::styled("C-p", key),
        Span::styled(" palette", lbl),
        Span::styled("   ", dot),
        Span::styled("Esc", key),
        Span::styled(" quit", lbl),
```

In `src/picker/view.rs`, replace:

```rust
use crate::render;
```

with:

```rust
use crate::render;
use crate::tasks::shortcuts::search_footer_line;
```

In `src/picker/view.rs`, replace:

```rust
    f.render_widget(Paragraph::new(render::footer_line(theme)), chunks[4]);
```

with:

```rust
    f.render_widget(
        Paragraph::new(search_footer_line(theme, chunks[4].width)),
        chunks[4],
    );
```

In `src/tree/view.rs`, replace:

```rust
use crate::render;
```

with:

```rust
use crate::render;
use crate::tasks::shortcuts::tree_footer_line;
```

In `src/tree/view.rs`, replace:

```rust
    f.render_widget(Paragraph::new(render::tree_footer_line(theme)), chunks[3]);
```

with:

```rust
    f.render_widget(
        Paragraph::new(tree_footer_line(theme, chunks[3].width)),
        chunks[3],
    );
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
use crate::tasks::render::{compact_footer_line, search_bar_line, search_footer_line};
```

with:

```rust
use crate::tasks::render::search_bar_line;
use crate::tasks::shortcuts::{filter_footer_line, tasks_footer_line};
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
        search_footer_line(theme)
    } else {
        compact_footer_line(theme, chunks[3].width, panel.pending_count())
```

with:

```rust
        filter_footer_line(theme, chunks[3].width)
    } else {
        tasks_footer_line(theme, chunks[3].width, panel.pending_count())
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
        spans.push(Span::styled("^X", key));
```

with:

```rust
        spans.push(Span::styled("Ctrl+X", key));
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
            assert!(!footer.to_string().contains("^X"));
```

with:

```rust
            assert!(!footer.to_string().contains("Ctrl+X"));
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
        assert!(!footer.to_string().contains("^X"));
```

with:

```rust
        assert!(!footer.to_string().contains("Ctrl+X"));
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
            assert!(footer.to_string().contains("^X close tab"));
```

with:

```rust
            assert!(footer.to_string().contains("Ctrl+X close tab"));
```

- [ ] **Step 5: Take the palette's hints from it**

A row of the catalog says what it needs, and nothing else. Its keys come from the
table.

In `src/tui/palette/command/catalog.rs`, replace:

```rust
use avandar_tui_kit::widgets::command::PaletteRow;

use crate::entry::Bucket;
```

with:

```rust
use avandar_tui_kit::widgets::command::{Catalog, CatalogEntry, PaletteRow};

use crate::entry::Bucket;
use crate::tasks::shortcuts::SHORTCUTS;
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
use crate::tui::palette::sessions::session_rows;

use super::naming::{LabelStyle, label_for};
use super::{Command, EntryCommand, TaskCommand, shortcut_for};
```

with:

```rust
use crate::tui::palette::sessions::{session_rows, slot_shortcut};

use super::naming::{LabelStyle, generic_label, label_for};
use super::{Command, EntryCommand, EntryRequirement, TaskCommand};
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
/// Every command brain declares, in display order. Per-session rows are
/// injected after [`GlobalAction::ShowMainBrainSession`].
const COMMANDS: &[Command] = &[
    // --- brain sessions ---
    Global(GlobalAction::MessageBrain),
    Global(GlobalAction::StartManualSession),
    Global(GlobalAction::RenameSession),
    Global(GlobalAction::CloseSession),
    Global(GlobalAction::ToggleManualSessions),
    Global(GlobalAction::RetryFailedSession),
    Global(GlobalAction::NewConversation),
    Global(GlobalAction::ShowMainBrainSession),
    // --- tasks ---
    Global(GlobalAction::AddTask),
    Task(TaskCommand::Start),
    Task(TaskCommand::MarkComplete),
    Task(TaskCommand::MessageBrainAbout),
    Task(TaskCommand::ToggleNotes),
    Task(TaskCommand::OpenLinks),
    Task(TaskCommand::Remove),
    Task(TaskCommand::Reassign),
    Task(TaskCommand::Defer(1)),
    Task(TaskCommand::Defer(7)),
    Task(TaskCommand::Defer(14)),
    Global(GlobalAction::ChooseAssigneeFilter),
    Global(GlobalAction::SearchTasks),
    Global(GlobalAction::ClearTaskFilters),
    Global(GlobalAction::ReloadTasks),
    Global(GlobalAction::ShowTaskView(View::Today)),
    Global(GlobalAction::ShowTaskView(View::Mit)),
    Global(GlobalAction::ShowTaskView(View::PastDue)),
    Global(GlobalAction::ShowTaskView(View::Week)),
    Global(GlobalAction::ShowTaskView(View::Habits)),
    Global(GlobalAction::ShowTaskView(View::Backlog)),
    Global(GlobalAction::ShowTaskView(View::All)),
    // --- brain directory ---
    Global(GlobalAction::CreateCaptureNote),
    Entry(EntryCommand::Open),
    Entry(EntryCommand::Reveal),
    Entry(EntryCommand::Explore),
    Global(GlobalAction::OpenFileExplorer),
    Global(GlobalAction::ToggleHiddenFiles),
    Entry(EntryCommand::CopyFilePath),
    Entry(EntryCommand::CopyDirPath),
    Entry(EntryCommand::CreatePdf),
    Entry(EntryCommand::Share),
    Entry(EntryCommand::ProtectFromSync),
    Entry(EntryCommand::StopProtecting),
    Entry(EntryCommand::Delete),
    Global(GlobalAction::SearchBucket(Bucket::Capture)),
    Global(GlobalAction::SearchBucket(Bucket::Projects)),
    Global(GlobalAction::SearchBucket(Bucket::Areas)),
    Global(GlobalAction::SearchBucket(Bucket::Resources)),
    Global(GlobalAction::SearchBucket(Bucket::Archive)),
    Global(GlobalAction::SearchEverything),
    Global(GlobalAction::RefreshBrainDirectory),
    // --- views and layout ---
    Global(GlobalAction::ShowTasks),
    Global(GlobalAction::ShowBrainSearch),
    Global(GlobalAction::ShowBrainLogs),
    Global(GlobalAction::CopyCurrentLogPath),
    Global(GlobalAction::SearchBrainLogs),
    Global(GlobalAction::OpenBrainLogs),
    Global(GlobalAction::CopyBrainLogs),
    Global(GlobalAction::ToggleLayout),
    Global(GlobalAction::FocusBrainPanel),
    Global(GlobalAction::FocusMainPanel),
    Global(GlobalAction::CycleBrainTab(true)),
    Global(GlobalAction::CycleBrainTab(false)),
    // --- workspace ---
    Global(GlobalAction::OpenAgenda),
    Global(GlobalAction::OpenHabits),
    Global(GlobalAction::SyncBrainNow),
    Global(GlobalAction::ShowSyncStatus),
    Global(GlobalAction::ReviewSyncConflicts),
    Global(GlobalAction::ToggleReceiver),
    Global(GlobalAction::ShowReceiverServerStatus),
    Global(GlobalAction::ShowReceiverServerLogs),
    Global(GlobalAction::ToggleDailyTriageAlert),
    Global(GlobalAction::ShowShortcuts),
    Global(GlobalAction::RestartBrain),
    Global(GlobalAction::Quit),
];
```

with:

```rust
/// What a command needs before it can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Requirement {
    /// A task, or also a habit.
    Task { accepts_habits: bool },
    /// A file or directory of the brain directory.
    Entry(EntryRequirement),
}

/// Every command brain has, in display order, with what it is called while
/// nothing is known about its target. Per-session rows go in after
/// [`GlobalAction::ShowMainBrainSession`].
pub(crate) static CATALOG: Catalog<Command, Requirement> = Catalog::new(&[
    // --- brain sessions ---
    entry(Global(GlobalAction::MessageBrain)),
    entry(Global(GlobalAction::StartManualSession)),
    entry(Global(GlobalAction::RenameSession)),
    entry(Global(GlobalAction::CloseSession)),
    entry(Global(GlobalAction::ToggleManualSessions)),
    entry(Global(GlobalAction::RetryFailedSession)),
    entry(Global(GlobalAction::NewConversation)),
    entry(Global(GlobalAction::ShowMainBrainSession)),
    // --- tasks ---
    entry(Global(GlobalAction::AddTask)),
    entry(Task(TaskCommand::Start)),
    entry(Task(TaskCommand::MarkComplete)),
    entry(Task(TaskCommand::MessageBrainAbout)),
    entry(Task(TaskCommand::ToggleNotes)),
    entry(Task(TaskCommand::OpenLinks)),
    entry(Task(TaskCommand::Remove)),
    entry(Task(TaskCommand::Reassign)),
    entry(Task(TaskCommand::Defer(1))),
    entry(Task(TaskCommand::Defer(7))),
    entry(Task(TaskCommand::Defer(14))),
    entry(Global(GlobalAction::ChooseAssigneeFilter)),
    entry(Global(GlobalAction::SearchTasks)),
    entry(Global(GlobalAction::ClearTaskFilters)),
    entry(Global(GlobalAction::ReloadTasks)),
    entry(Global(GlobalAction::ShowTaskView(View::Today))),
    entry(Global(GlobalAction::ShowTaskView(View::Mit))),
    entry(Global(GlobalAction::ShowTaskView(View::PastDue))),
    entry(Global(GlobalAction::ShowTaskView(View::Week))),
    entry(Global(GlobalAction::ShowTaskView(View::Habits))),
    entry(Global(GlobalAction::ShowTaskView(View::Backlog))),
    entry(Global(GlobalAction::ShowTaskView(View::All))),
    // --- brain directory ---
    entry(Global(GlobalAction::CreateCaptureNote)),
    entry(Entry(EntryCommand::Open)),
    entry(Entry(EntryCommand::Reveal)),
    entry(Entry(EntryCommand::Explore)),
    entry(Global(GlobalAction::OpenFileExplorer)),
    entry(Global(GlobalAction::ToggleHiddenFiles)),
    entry(Entry(EntryCommand::CopyFilePath)),
    entry(Entry(EntryCommand::CopyDirPath)),
    entry(Entry(EntryCommand::CreatePdf)),
    entry(Entry(EntryCommand::Share)),
    entry(Entry(EntryCommand::ProtectFromSync)),
    entry(Entry(EntryCommand::StopProtecting)),
    entry(Entry(EntryCommand::Delete)),
    entry(Global(GlobalAction::SearchBucket(Bucket::Capture))),
    entry(Global(GlobalAction::SearchBucket(Bucket::Projects))),
    entry(Global(GlobalAction::SearchBucket(Bucket::Areas))),
    entry(Global(GlobalAction::SearchBucket(Bucket::Resources))),
    entry(Global(GlobalAction::SearchBucket(Bucket::Archive))),
    entry(Global(GlobalAction::SearchEverything)),
    entry(Global(GlobalAction::RefreshBrainDirectory)),
    // --- views and layout ---
    entry(Global(GlobalAction::ShowTasks)),
    entry(Global(GlobalAction::ShowBrainSearch)),
    entry(Global(GlobalAction::ShowBrainLogs)),
    entry(Global(GlobalAction::CopyCurrentLogPath)),
    entry(Global(GlobalAction::SearchBrainLogs)),
    entry(Global(GlobalAction::OpenBrainLogs)),
    entry(Global(GlobalAction::CopyBrainLogs)),
    entry(Global(GlobalAction::ToggleLayout)),
    entry(Global(GlobalAction::FocusBrainPanel)),
    entry(Global(GlobalAction::FocusMainPanel)),
    entry(Global(GlobalAction::CycleBrainTab(true))),
    entry(Global(GlobalAction::CycleBrainTab(false))),
    // --- workspace ---
    entry(Global(GlobalAction::OpenAgenda)),
    entry(Global(GlobalAction::OpenHabits)),
    entry(Global(GlobalAction::SyncBrainNow)),
    entry(Global(GlobalAction::ShowSyncStatus)),
    entry(Global(GlobalAction::ReviewSyncConflicts)),
    entry(Global(GlobalAction::ToggleReceiver)),
    entry(Global(GlobalAction::ShowReceiverServerStatus)),
    entry(Global(GlobalAction::ShowReceiverServerLogs)),
    entry(Global(GlobalAction::ToggleDailyTriageAlert)),
    entry(Global(GlobalAction::ShowShortcuts)),
    entry(Global(GlobalAction::RestartBrain)),
    entry(Global(GlobalAction::Quit)),
]);

const fn entry(command: Command) -> CatalogEntry<Command, Requirement> {
    CatalogEntry {
        command,
        label: generic_label(command),
        requirement: match command {
            Global(_) => None,
            Task(task) => Some(Requirement::Task {
                accepts_habits: task.works_on_habits(),
            }),
            Entry(entry) => Some(Requirement::Entry(entry.requirement())),
        },
    }
}
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
fn workspace_offers(command: Command, context: &PaletteContext) -> bool {
```

with:

```rust
const fn workspace_offers(command: Command, context: &PaletteContext) -> bool {
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
    let mut rows: Vec<PaletteRow<Command>> = Vec::new();
    for command in COMMANDS
        .iter()
        .copied()
        .filter(|command| workspace_offers(*command, context))
    {
        let hint = if command == Global(GlobalAction::ShowMainBrainSession) {
            crate::tui::palette::sessions::slot_shortcut_hint(context.main_admitted.then_some(1))
        } else {
            shortcut_for(command)
        };
        rows.push(PaletteRow {
            action: command,
            label: label_for(command, context, LabelStyle::Palette),
            shortcut: hint.map(str::to_owned),
        });
        if command == Global(GlobalAction::ShowMainBrainSession) {
            rows.extend(session_rows(
                &context.runnable_skill_sessions,
                &context.user_sessions,
            ));
        }
```

with:

```rust
    let mut rows = CATALOG.to_palette_rows(&SHORTCUTS, |entry| {
        workspace_offers(entry.command, context)
            .then(|| label_for(entry, context, LabelStyle::Palette))
    });
    let show_main = Global(GlobalAction::ShowMainBrainSession);
    if let Some(index) = rows.iter().position(|row| row.action == show_main) {
        rows[index].shortcut = slot_shortcut(context.main_admitted.then_some(1));
        let sessions = session_rows(&context.runnable_skill_sessions, &context.user_sessions);
        let after_main = index + 1;
        drop(rows.splice(after_main..after_main, sessions));
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
/// The task actions modal's rows: the task-scoped slice of the same table,
/// bound to the entry the user pressed Enter on. Habit-incompatible commands
/// drop out, because that modal is already committed to one specific row.
pub(crate) fn task_action_rows(context: &PaletteContext) -> Vec<PaletteRow<Command>> {
    let habit = context.task.as_ref().is_some_and(|task| task.is_habit);
    let mut rows: Vec<PaletteRow<Command>> = Vec::new();
    for command in COMMANDS
        .iter()
        .copied()
        .filter(|command| workspace_offers(*command, context))
    {
        let Task(task) = command else { continue };
        if habit && !task.works_on_habits() {
            continue;
        }
        rows.push(PaletteRow {
            action: command,
            label: label_for(command, context, LabelStyle::TaskActions),
            shortcut: shortcut_for(command).map(str::to_owned),
        });
    }
    rows
```

with:

```rust
/// The task actions modal's rows: the commands that need a task, worded for
/// the entry the user pressed Enter on. What does not work on a habit is left
/// out for one, because that modal is already committed to one specific row.
pub(crate) fn task_action_rows(context: &PaletteContext) -> Vec<PaletteRow<Command>> {
    let is_habit = context.task.as_ref().is_some_and(|task| task.is_habit);
    CATALOG.to_palette_rows(&SHORTCUTS, |entry| {
        let Some(Requirement::Task { accepts_habits }) = entry.requirement else {
            return None;
        };
        let is_offered = (accepts_habits || !is_habit) && workspace_offers(entry.command, context);
        is_offered.then(|| label_for(entry, context, LabelStyle::TaskActions))
    })
```

In `src/tui/palette/command/catalog.rs`, replace:

```rust
        for command in COMMANDS {
            assert!(listed.contains(command), "{command:?} is missing");
```

with:

```rust
        for entry in CATALOG.entries() {
            assert!(listed.contains(&entry.command), "{entry:?} is missing");
```

In `src/tui/palette/command/mod.rs`, replace:

```rust

pub(crate) use catalog::{catalog_rows, task_action_rows};
```

with:

```rust

#[cfg(test)]
pub(crate) use catalog::CATALOG;
pub(crate) use catalog::{catalog_rows, task_action_rows};
```

In `src/tui/palette/command/mod.rs`, delete:

```rust
        }
    }

    pub(crate) const fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::MarkComplete => Some("^D"),
            Self::MessageBrainAbout => Some("^⇧M"),
            Self::ToggleNotes => Some("l"),
            Self::OpenLinks => Some("^O"),
            Self::Remove => Some("^⌫; d in modal"),
            Self::Start | Self::Reassign | Self::Defer(_) => None,
```

In `src/tui/palette/command/mod.rs`, delete:

```rust
    pub(crate) const fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::Open => Some("↵"),
            Self::Reveal => Some("^↵"),
            Self::Explore => Some("⌥↵"),
            Self::CreatePdf => Some("^G"),
            Self::Delete => Some("^D"),
            Self::CopyFilePath
            | Self::CopyDirPath
            | Self::Share
            | Self::ProtectFromSync
            | Self::StopProtecting => None,
        }
    }

```

In `src/tui/palette/command/mod.rs`, delete:

```rust
/// Direct keystroke that bypasses the palette for a given command, rendered as
/// a dim `[…]` annotation next to the palette label. `None` when a command has
/// no direct shortcut.
pub(crate) const fn shortcut_for(command: Command) -> Option<&'static str> {
    match command {
        Command::Global(action) => action.shortcut(),
        Command::Task(task) => task.shortcut(),
        Command::Entry(entry) => entry.shortcut(),
    }
}

```

In `src/tui/palette/command/mod.rs`, replace:

```rust
    fn explore_accepts_a_file_or_a_directory_and_advertises_alt_enter() {
```

with:

```rust
    fn explore_accepts_a_file_or_a_directory() {
```

In `src/tui/palette/command/mod.rs`, delete:

```rust
        assert_eq!(EntryCommand::Explore.shortcut(), Some("⌥↵"));
```

In `src/tui/palette/command/naming.rs`, replace:

```rust

use crate::entry::Bucket;
```

with:

```rust

use avandar_tui_kit::widgets::command::CatalogEntry;

use crate::entry::Bucket;
```

In `src/tui/palette/command/naming.rs`, replace:

```rust

use super::labels::{
```

with:

```rust

use super::catalog::Requirement;
use super::labels::{
```

In `src/tui/palette/command/naming.rs`, replace:

```rust
/// The row label for `command` under `context`.
pub(crate) fn label_for(command: Command, context: &PaletteContext, style: LabelStyle) -> String {
    match command {
        Command::Global(action) => global_label(action, context),
        Command::Task(task) => match (style, context.task_target(task)) {
            (LabelStyle::TaskActions, _) => bare_task_label(task, context.task.as_ref()),
            (LabelStyle::Palette, Some(target)) => named_task_label(task, target),
            (LabelStyle::Palette, None) => generic_task_label(task),
        },
        Command::Entry(entry) => context.entry_target(entry).map_or_else(
            || generic_entry_label(entry).to_owned(),
            |target| named_entry_label(entry, target),
        ),
```

with:

```rust
/// What `command` is called while nothing is known about its target.
pub(super) const fn generic_label(command: Command) -> &'static str {
    match command {
        Command::Global(action) => generic_global_label(action),
        Command::Task(task) => generic_task_label(task),
        Command::Entry(entry) => generic_entry_label(entry),
```

In `src/tui/palette/command/naming.rs`, replace:

```rust
fn global_label(action: GlobalAction, context: &PaletteContext) -> String {
    match action {
```

with:

```rust
/// The label of `entry`'s row under `context`.
pub(super) fn label_for(
    entry: &CatalogEntry<Command, Requirement>,
    context: &PaletteContext,
    style: LabelStyle,
) -> String {
    let named_label = match entry.command {
        Command::Global(action) => global_label(action, context),
        Command::Task(task) if style == LabelStyle::TaskActions => {
            Some(bare_task_label(task, context.task.as_ref()))
        }
        Command::Task(task) => context
            .task_target(task)
            .map(|target| named_task_label(task, target)),
        Command::Entry(entry) => context
            .entry_target(entry)
            .map(|target| named_entry_label(entry, target)),
    };
    named_label.unwrap_or_else(|| entry.label.to_owned())
}

/// The wording of the actions whose label moves with state. `None` for all
/// others.
fn global_label(action: GlobalAction, context: &PaletteContext) -> Option<String> {
    let label = match action {
```

In `src/tui/palette/command/naming.rs`, replace:

```rust
        other => static_global_label(other).to_owned(),
    }
```

with:

```rust
        _ => return None,
    };
    Some(label)
```

In `src/tui/palette/command/naming.rs`, replace:

```rust
/// The fixed wording for every global action whose label doesn't move with
/// state. The two dynamic rows (`ShowSessionTab`, `RunSkillSession`) carry
/// per-session labels supplied by the catalog; the fallbacks here are only
/// reached if one is ever listed without them.
fn static_global_label(action: GlobalAction) -> &'static str {
```

with:

```rust
/// What a global action is called. The palette words the ones that move with
/// state through [`global_label`], and the two per-session ones through their
/// session.
const fn generic_global_label(action: GlobalAction) -> &'static str {
```

In `src/tui/palette/command/naming.rs`, replace:

```rust
        // Resolved by `global_label` before reaching here.
        GlobalAction::ToggleReceiver
        | GlobalAction::ToggleDailyTriageAlert
        | GlobalAction::ToggleHiddenFiles
        | GlobalAction::ToggleLayout
        | GlobalAction::ToggleManualSessions
        | GlobalAction::RestartBrain => "",
```

with:

```rust
        GlobalAction::ToggleReceiver => "Enable or disable the receiver",
        GlobalAction::ToggleDailyTriageAlert => "Enable or disable the daily triage alert",
        GlobalAction::ToggleHiddenFiles => "Show or hide hidden files",
        GlobalAction::ToggleLayout => "Move the brain panel to the other side",
        GlobalAction::ToggleManualSessions => "Close or restore all manual sessions",
        GlobalAction::RestartBrain => "Restart brain",
```

In `src/tui/palette/command/naming.rs`, replace:

```rust
fn generic_task_label(command: TaskCommand) -> String {
    match command {
        TaskCommand::Start => "Start a task".to_owned(),
        TaskCommand::MarkComplete => "Mark a task as complete".to_owned(),
        TaskCommand::MessageBrainAbout => "Message brain about a task".to_owned(),
        TaskCommand::ToggleNotes => "Toggle a task's notes".to_owned(),
        TaskCommand::OpenLinks => "Open a task's link".to_owned(),
        TaskCommand::Remove => "Remove a task".to_owned(),
        TaskCommand::Reassign => "Reassign a task".to_owned(),
        TaskCommand::Defer(days) => format!("Defer a task +{days}d"),
```

with:

```rust
const fn generic_task_label(command: TaskCommand) -> &'static str {
    match command {
        TaskCommand::Start => "Start a task",
        TaskCommand::MarkComplete => "Mark a task as complete",
        TaskCommand::MessageBrainAbout => "Message brain about a task",
        TaskCommand::ToggleNotes => "Toggle a task's notes",
        TaskCommand::OpenLinks => "Open a task's link",
        TaskCommand::Remove => "Remove a task",
        TaskCommand::Reassign => "Reassign a task",
        TaskCommand::Defer(1) => "Defer a task +1d",
        TaskCommand::Defer(7) => "Defer a task +7d",
        TaskCommand::Defer(14) => "Defer a task +14d",
        TaskCommand::Defer(_) => "Defer a task",
```

In `src/tui/palette/mod.rs`, replace:

```rust
pub(crate) use command::{catalog_rows, shortcut_for};
```

with:

```rust
pub(crate) use command::{CATALOG, catalog_rows};
```

In `src/tui/palette/sessions.rs`, replace:

```rust
/// The dimmed `⌥1`..`⌥9` shortcut hint for a 1-based projected tab slot.
pub(crate) const fn slot_shortcut_hint(slot: Option<usize>) -> Option<&'static str> {
    match slot {
        Some(1) => Some("⌥1"),
        Some(2) => Some("⌥2"),
        Some(3) => Some("⌥3"),
        Some(4) => Some("⌥4"),
        Some(5) => Some("⌥5"),
        Some(6) => Some("⌥6"),
        Some(7) => Some("⌥7"),
        Some(8) => Some("⌥8"),
        Some(9) => Some("⌥9"),
        _ => None,
    }
```

with:

```rust
/// The keys that show the tab in a 1-based slot. Only nine slots have some.
pub(crate) fn slot_shortcut(slot: Option<usize>) -> Option<String> {
    slot.filter(|slot| (1..=9).contains(slot))
        .map(|slot| format!("Alt+{slot}"))
```

In `src/tui/palette/sessions.rs`, replace:

```rust
    let to_row = |action, label, shortcut: Option<&str>| PaletteRow {
        action: Command::Global(action),
        label,
        shortcut: shortcut.map(str::to_owned),
```

with:

```rust
    let to_row = |action, label, shortcut| PaletteRow {
        action: Command::Global(action),
        label,
        shortcut,
```

In `src/tui/palette/sessions.rs`, replace:

```rust
            slot_shortcut_hint(entry.slot),
```

with:

```rust
            slot_shortcut(entry.slot),
```

In `src/tui/action/global.rs`, delete:

```rust

impl GlobalAction {
    /// The direct keystroke that fires this action without the palette,
    /// rendered as the dim `[…]` hint next to its row. `None` when the action
    /// is palette-only.
    pub(crate) const fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::MessageBrain => Some("^M"),
            Self::CloseSession => Some("^X"),
            Self::NewConversation => Some("^N"),
            Self::CycleBrainTab(true) => Some("⌥]"),
            Self::CycleBrainTab(false) => Some("⌥["),
            Self::FocusBrainPanel => Some("⌥L"),
            Self::FocusMainPanel => Some("⌥H"),
            Self::ShowTasks => Some("^T"),
            Self::ShowBrainSearch => Some("^B"),
            Self::OpenFileExplorer => Some("^E"),
            Self::ToggleHiddenFiles => Some("."),
            Self::OpenAgenda => Some("^A"),
            Self::ClearTaskFilters => Some("Esc"),
            Self::SearchTasks => Some("/"),
            Self::ReloadTasks => Some("r"),
            Self::ShowTaskView(view) => Some(view_shortcut_hint(view)),
            Self::RefreshBrainDirectory => Some("^R"),
            Self::ShowShortcuts => Some("⌥S"),
            Self::Quit => Some("^Q"),
            Self::StartManualSession
            | Self::RenameSession
            | Self::ToggleManualSessions
            | Self::RetryFailedSession
            | Self::ToggleReceiver
            | Self::ToggleLayout
            | Self::ShowReceiverServerStatus
            | Self::ShowReceiverServerLogs
            | Self::ShowBrainLogs
            | Self::CopyCurrentLogPath
            | Self::SearchBrainLogs
            | Self::OpenBrainLogs
            | Self::CopyBrainLogs
            | Self::OpenHabits
            | Self::SyncBrainNow
            | Self::ShowSyncStatus
            | Self::ReviewSyncConflicts
            | Self::ToggleDailyTriageAlert
            | Self::ShowMainBrainSession
            | Self::RunSkillSession(_)
            | Self::ShowSessionTab(_)
            | Self::AddTask
            | Self::ChooseAssigneeFilter
            | Self::SearchBucket(_)
            | Self::SearchEverything
            | Self::CreateCaptureNote
            | Self::RestartBrain => None,
        }
    }
}

/// The bare letter that jumps to a tasks sub-view, mirroring `view_shortcut`
/// in `tui::keymap`.
const fn view_shortcut_hint(view: View) -> &'static str {
    match view {
        View::Today => "t",
        View::Mit => "m",
        View::PastDue => "p",
        View::Week => "w",
        View::Habits => "h",
        View::Backlog => "b",
        View::All => "a",
    }
}
```

In `src/tui/draw/palette.rs`, replace:

```rust
fn draw_window(f: &mut Frame, theme: &Theme, title: &str, window: Rect) -> Rect {
```

with:

```rust
pub(super) fn draw_window(f: &mut Frame, theme: &Theme, title: &str, window: Rect) -> Rect {
```

- [ ] **Step 6: Show the help with the toolkit**

Create `src/tui/draw/help.rs`:

```rust
//! The window with every shortcut.

use avandar_tui_kit::widgets::command::HelpState;
use avandar_tui_kit::widgets::layout::{centered_rect, inset_rect};
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Size};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::palette::draw_window;

/// The narrowest the window gets on a screen with room to spare. Below this
/// the descriptions wrap so hard that the two columns no longer read as one
/// table.
const MIN_WIDTH: u16 = 70;

/// The widest it gets. Past this a description is so far from its key that
/// the eye loses the row.
const MAX_WIDTH: u16 = 112;

/// The frame, the row of keys at the bottom, and the free row above and below
/// the window.
const ROWS_AROUND: u16 = 5;

/// How wide the window is on a screen `available` cells wide. It leaves a
/// tenth of the screen free, so that it reads as a window.
fn help_width(available: u16) -> u16 {
    available
        .saturating_sub(available / 10)
        .clamp(MIN_WIDTH, MAX_WIDTH)
        .min(available)
}

pub(crate) fn draw_help(f: &mut Frame, theme: &Theme, state: &mut HelpState, area: Rect) {
    let width = help_width(area.width);
    // A cell stays free on each side of the text, inside the frame.
    let room = Size::new(
        width.saturating_sub(2),
        area.height.saturating_sub(ROWS_AROUND - 2),
    );
    let height = state.wanted_size(room).height.saturating_add(1);
    let window = centered_rect(area, Size::new(width, height));
    let inner = draw_window(f, theme, "Keyboard shortcuts", window);

    let [body, keys] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
    f.render_widget(state.to_widget_mut(theme), inset_rect(body, 1, 0));
    f.render_widget(Paragraph::new(keys_line(theme)), keys);
}

fn keys_line(theme: &Theme) -> Line<'static> {
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let label = theme.style(Role::Muted);
    Line::from(vec![
        Span::raw(" "),
        Span::styled("↑↓", key),
        Span::styled(" scroll  ", label),
        Span::styled("Esc/q/?", key),
        Span::styled(" close", label),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_as_wide_as_reads_well_and_leaves_a_gutter() {
        assert_eq!(help_width(200), MAX_WIDTH);
        assert_eq!(help_width(100), 90);
        assert_eq!(help_width(72), MIN_WIDTH);
        assert_eq!(help_width(50), 50);
    }
}
```

Delete `src/tui/draw_help.rs`.

In `src/tui/draw/mod.rs`, replace:

```rust
//!   - `palette`: the command palette and the pickers for a command's target
```

with:

```rust
//!   - `palette`: the command palette and the pickers for a command's target
//!   - `help`: the window with every shortcut
```

In `src/tui/draw/mod.rs`, replace:

```rust
pub(crate) mod geometry;
```

with:

```rust
pub(crate) mod geometry;
mod help;
```

In `src/tui/draw/mod.rs`, replace:

```rust
use crate::tui::draw::brain_panel::{BrainPanelContext, draw_brain};
```

with:

```rust
use crate::tui::draw::brain_panel::{BrainPanelContext, draw_brain};
use crate::tui::draw::help::draw_help;
```

In `src/tui/draw/mod.rs`, delete:

```rust
use crate::tui::draw_help::draw_help;
```

In `src/tui/mod.rs`, replace:

```rust
//! - `draw` / `draw_modals` / `draw_help` — the rendering of each surface.
```

with:

```rust
//! - `draw` / `draw_modals` — the rendering of each surface.
```

In `src/tui/mod.rs`, delete:

```rust
mod draw_help;
```

In `src/tui/mod.rs`, replace:

```rust
mod keymap;
```

with:

```rust
pub(crate) mod keymap;
```

In `src/tui/mod.rs`, replace:

```rust
mod model;
```

with:

```rust
pub(crate) mod model;
```

In `src/tui/modal_state.rs`, delete:

```rust
}

/// State for the keyboard-shortcuts help modal (opened with `?`). Just a
/// scroll offset — the content is rendered straight off `shortcuts::ALL`.
pub(crate) struct HelpState {
    pub(crate) scroll: u16,
```

In `src/tui/overlay/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::command::PaletteState;
```

with:

```rust
use avandar_tui_kit::widgets::command::{HelpState, PaletteState};
```

In `src/tui/overlay/mod.rs`, replace:

```rust
    AssigneeFilterState, BrainInputState, CaptureNoteState, ConfirmState, HelpState,
    LinkPickerState, LogPathModalState, LogSearchState, ManualSessionRenameState,
    SessionClosePickerState, SessionRenamePickerState, SyncLogState,
```

with:

```rust
    AssigneeFilterState, BrainInputState, CaptureNoteState, ConfirmState, LinkPickerState,
    LogPathModalState, LogSearchState, ManualSessionRenameState, SessionClosePickerState,
    SessionRenamePickerState, SyncLogState,
```

In `src/tui/overlay/mod.rs`, replace:

```rust
    use crate::tui::modal_state::{
        AssigneeFilterState, BrainInputState, CaptureNoteState, ConfirmState, HelpState,
        LinkPickerState, LogCopyStatus, LogPathModalState, LogSearchState,
        ManualSessionRenameState, SessionClosePickerState, SessionRenamePickerState, SyncLogState,
```

with:

```rust
    use crate::tasks::shortcuts::create_help;
    use crate::tui::modal_state::{
        AssigneeFilterState, BrainInputState, CaptureNoteState, ConfirmState, LinkPickerState,
        LogCopyStatus, LogPathModalState, LogSearchState, ManualSessionRenameState,
        SessionClosePickerState, SessionRenamePickerState, SyncLogState,
```

In `src/tui/overlay/mod.rs`, replace:

```rust
            (Overlay::Help(HelpState { scroll: 0 }), ModalInput::Help),
```

with:

```rust
            (Overlay::Help(create_help()), ModalInput::Help),
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
use avandar_tui_kit::widgets::command::PaletteOutcome;
```

with:

```rust
use avandar_tui_kit::widgets::command::{HelpOutcome, PaletteOutcome};
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
/// Handle a keystroke for the keyboard-shortcuts help modal. `j`/`k`/arrows
/// scroll the (possibly long) list; `g`/`G` jump to the ends; `?` / `q` /
/// `Esc` / `Ctrl+C` dismiss it. Captive while open.
pub(crate) fn handle_help_key(app: &mut App, k: &crossterm::event::KeyEvent, ctrl: bool) {
    let Some(Overlay::Help(help)) = app.overlay.modal_mut() else {
        return;
    };
    match k.code {
        KeyCode::Char('q' | 'Q' | '?') | KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c') if ctrl => {
            app.overlay.close();
        }
        KeyCode::Char('j') | KeyCode::Down => help.scroll = help.scroll.saturating_add(1),
        KeyCode::Char('k') | KeyCode::Up => help.scroll = help.scroll.saturating_sub(1),
        KeyCode::Char('g') | KeyCode::Home => help.scroll = 0,
        KeyCode::PageDown => help.scroll = help.scroll.saturating_add(10),
        KeyCode::PageUp => help.scroll = help.scroll.saturating_sub(10),
        _ => {}
```

with:

```rust
/// Gives a key to the help window, which scrolls or closes.
pub(crate) fn handle_help_key(app: &mut App, k: &crossterm::event::KeyEvent) {
    if let Some(Overlay::Help(help)) = app.overlay.modal_mut()
        && help.handle_key(k) == HelpOutcome::Closed
    {
        app.overlay.close();
```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
        ModalInput::Help => handle_help_key(app, k, ctrl),
```

with:

```rust
        ModalInput::Help => handle_help_key(app, k),
```

In `src/tui/app_actions/global.rs`, replace:

```rust
use crate::main_view::MainView;
```

with:

```rust
use crate::main_view::MainView;
use crate::tasks::shortcuts::create_help;
```

In `src/tui/app_actions/global.rs`, replace:

```rust
use crate::tui::modal_state::{AssigneeFilterState, FlashKind, HelpState, SyncLogState};
```

with:

```rust
use crate::tui::modal_state::{AssigneeFilterState, FlashKind, SyncLogState};
```

In `src/tui/app_actions/global.rs`, replace:

```rust
                let _ = self.overlay.open(Overlay::Help(HelpState { scroll: 0 }));
```

with:

```rust
                let _ = self.overlay.open(Overlay::Help(create_help()));
```

- [ ] **Step 7: Press every key in the tests**

The tests of the table press each key and compare what runs with the command its
row names.

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
use super::{ALL, Group, footer_subset, in_group};
use crate::tasks::task::AssignmentUiMode;
use crate::tui::action::GlobalAction;
use crate::tui::palette::{Command, PaletteContext, catalog_rows};

/// A workspace with every capability turned on, so the catalog offers the
/// assignment controls a single-member workspace has no use for.
fn full_workspace() -> PaletteContext {
    PaletteContext {
        assignment_mode: AssignmentUiMode {
            show_in_detail: true,
            show_create_control: true,
            show_reassign_control: true,
            show_filter: true,
        },
        ..PaletteContext::default()
```

with:

```rust
//! Presses every key of the tables and compares what it runs with the command
//! its row names.

use std::path::{Path, PathBuf};

use avandar_tui_kit::widgets::command::{ShortcutCommands, find_parity_problems};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::row::Row;
use super::*;
use crate::entry::{Bucket, Entry};
use crate::state::PanelSide;
use crate::tasks::view::View;
use crate::tree::TreeView;
use crate::tree::input::handle_tree_input;
use crate::tui::action::GlobalAction;
use crate::tui::keymap::{
    KeyContext, KeyOwner, ShellKey, TaskKey, find_key_owner, find_shell_key, find_task_key,
    search_delegates_ctrl_chord,
};
use crate::tui::model::Panel;
use crate::tui::palette::{CATALOG, EntryCommand, TaskCommand};
use crate::tui::state::{BrainDirEffect, ShellState};

/// What is wrong with `rows` when `run_in_view` tells what a key that is no
/// chord of the shell runs in the view that has the keyboard.
fn problems(
    rows: &'static [Row],
    run_in_view: impl Fn(&KeyEvent) -> Option<Command>,
) -> Vec<String> {
    find_parity_problems(&CATALOG, &ShortcutTable::new(rows), |key| {
        command_for(key, &run_in_view)
    })
    .iter()
    .map(ToString::to_string)
    .collect()
}

fn command_for(
    key: &KeyEvent,
    run_in_view: impl Fn(&KeyEvent) -> Option<Command>,
) -> Option<Command> {
    let context = KeyContext {
        is_window_open: false,
        has_error: false,
        focus: Panel::Tasks,
        num_tabs: 9,
    };
    match find_key_owner(key, context) {
        KeyOwner::QuitChord => Some(Command::Global(GlobalAction::Quit)),
        KeyOwner::Shell => match find_shell_key(key, Panel::Tasks)? {
            ShellKey::Run(command) => Some(command),
            ShellKey::CloseActiveSession => Some(Command::Global(GlobalAction::CloseSession)),
            ShellKey::OpenPalette
            | ShellKey::CycleMainView(_)
            | ShellKey::SelectTab(_)
            | ShellKey::ScrollHalfPage { .. } => None,
        },
        KeyOwner::FocusedPanel => run_in_view(key),
        KeyOwner::Window | KeyOwner::ErrorBanner => None,
    }
}

fn run_in_tasks(key: &KeyEvent) -> Option<Command> {
    match find_task_key(key)? {
        TaskKey::Run(command) => Some(command),
        TaskKey::ClearFiltersOrQuit => Some(Command::Global(GlobalAction::ClearTaskFilters)),
        TaskKey::CollapseNotesOrShowHabits => {
            Some(Command::Global(GlobalAction::ShowTaskView(View::Habits)))
        }
        TaskKey::ExpandNotes | TaskKey::CollapseNotes => {
            Some(Command::Task(TaskCommand::ToggleNotes))
        }
        TaskKey::CycleView { .. } | TaskKey::OpenActions => None,
    }
}

/// While a filter is typed the list gets the chords with Ctrl.
fn run_in_filter(key: &KeyEvent) -> Option<Command> {
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    search_delegates_ctrl_chord(key.code, has_ctrl)
        .then(|| run_in_tasks(key))
        .flatten()
}

fn plan() -> Entry {
    Entry {
        path: PathBuf::from("/brain/projects/plan.md"),
        display: "~/brain/projects/plan.md".to_owned(),
        bucket: Bucket::Projects,
        is_dir: false,
        is_hidden: false,
    }
}

fn run_in_search(key: &KeyEvent) -> Option<Command> {
    let search = crate::picker::App::new(&[plan()], "");
    let mut shell = ShellState::new(search, PanelSide::Right, Path::new("/brain"), false);
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let has_alt = key.modifiers.contains(KeyModifiers::ALT);
    command_of(&shell.handle_search_input(key.code, has_ctrl, has_alt))
}

fn run_in_tree(key: &KeyEvent) -> Option<Command> {
    let mut tree = TreeView::explored(&[plan()], Path::new("/brain"), &plan().path, false);
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let has_alt = key.modifiers.contains(KeyModifiers::ALT);
    command_of(&handle_tree_input(&mut tree, key.code, has_ctrl, has_alt))
}

/// The command `apply_brain_dir_effect` runs for `effect`.
fn command_of(effect: &BrainDirEffect) -> Option<Command> {
    match effect {
        BrainDirEffect::Open(_) => Some(Command::Entry(EntryCommand::Open)),
        BrainDirEffect::Reveal(_) => Some(Command::Entry(EntryCommand::Reveal)),
        BrainDirEffect::Explore(_) => Some(Command::Entry(EntryCommand::Explore)),
        BrainDirEffect::ConfirmPdf(_) => Some(Command::Entry(EntryCommand::CreatePdf)),
        BrainDirEffect::ConfirmDelete(_) => Some(Command::Entry(EntryCommand::Delete)),
        BrainDirEffect::Refresh => Some(Command::Global(GlobalAction::RefreshBrainDirectory)),
        BrainDirEffect::ToggleHiddenFiles => Some(Command::Global(GlobalAction::ToggleHiddenFiles)),
        BrainDirEffect::Quit => Some(Command::Global(GlobalAction::Quit)),
        BrainDirEffect::OpenPalette
        | BrainDirEffect::BackToSearch
        | BrainDirEffect::Reroot(_)
        | BrainDirEffect::None => None,
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
fn every_shortcut_that_runs_something_has_a_command_palette_row() {
    // brain's shortcut-parity invariant: a key that performs an action must
    // also be reachable from the palette. Bindings that only move the cursor,
    // page, or feed a modal carry no command and are exempt by declaration.
    let listed: Vec<Command> = catalog_rows(&full_workspace())
        .into_iter()
        .map(|row| row.action)
        .collect();

    for shortcut in ALL {
        for command in shortcut.commands {
            assert!(
                listed.contains(command),
                "{} runs {command:?}, which the command palette does not list",
                shortcut.keys
            );
        }
    }
```

with:

```rust
fn every_key_of_the_tasks_runs_the_command_beside_it() {
    assert_eq!(problems(tasks::LIST, run_in_tasks), [""; 0]);
    assert_eq!(problems(tasks::FILTER_FOOTER, run_in_filter), [""; 0]);
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
fn only_navigation_and_modal_input_may_declare_no_command() {
    // Guards the escape hatch: the exemption is for keys that move or type,
    // and each one says so in its own description.
    let exempt: Vec<&str> = ALL
        .iter()
        .filter(|shortcut| shortcut.commands.is_empty())
        .map(|shortcut| shortcut.keys)
```

with:

```rust
fn every_key_of_the_shell_runs_the_command_beside_it() {
    assert_eq!(problems(shell::EVERYWHERE, run_in_tasks), [""; 0]);
}

#[test]
fn every_key_of_the_brain_directory_runs_the_command_beside_it() {
    assert_eq!(problems(directory::ENTRIES, run_in_search), [""; 0]);
    assert_eq!(problems(directory::SEARCH_FOOTER, run_in_search), [""; 0]);
    assert_eq!(problems(directory::TREE, run_in_tree), [""; 0]);
    assert_eq!(problems(directory::TREE_FOOTER, run_in_tree), [""; 0]);
}

#[test]
fn the_tree_keeps_the_keys_an_entry_has_in_the_search() {
    // Alt+Enter goes there and back.
    let rows: Vec<Row> = directory::ENTRIES
        .iter()
        .filter(|row| row.label != "explore")
        .copied()
        .collect();
    assert_eq!(problems(rows.leak(), run_in_tree), [""; 0]);
}

#[test]
fn ctrl_c_quits_from_the_brain_directory_too() {
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    let quit = Some(Command::Global(GlobalAction::Quit));
    assert_eq!(command_for(&ctrl_c, run_in_search), quit);
    assert_eq!(command_for(&ctrl_c, run_in_tree), quit);
}

/// The way out of the rule is for keys that move, type, or open a list. A key
/// that does something belongs to a command.
#[test]
fn only_these_keys_have_no_command() {
    let without_command: Vec<&str> = SHORTCUTS
        .rows()
        .iter()
        .filter(|row| matches!(row.commands, ShortcutCommands::None(_)))
        .map(|row| row.label)
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
        exempt,
        [
            "j / k",
            "d / u",
            "PgDn / PgUp",
            "g / G",
            // The tree sub-view's expand / collapse / toggle: it moves the
            // cursor and opens nodes, which is navigation, not a command.
            "→ / ← / Space",
            // Its vim aliases for the same moves, and the jump to the ends of
            // the selected node's own sibling list: cursor movement too.
            "h j k l",
            "H / L",
            "Alt+U / Alt+D",
            "Esc",
            "^P",
```

with:

```rust
        without_command,
        [
            "next",
            "previous",
            "half down",
            "half up",
            "page down",
            "page up",
            "first",
            "last",
            "view",
            "previous view",
            "actions",
            "next",
            "previous",
            "expand",
            "collapse",
            "toggle",
            "first sibling",
            "last sibling",
            "search",
            "tab",
            "scroll up",
            "scroll down",
            "dismiss",
            "next main view",
            "previous main view",
            "palette",
```

In `src/tasks/shortcuts/tests.rs`, delete:

```rust

#[test]
fn footer_subset_is_nonempty_and_all_flagged() {
    let subset = footer_subset();
    assert!(!subset.is_empty());
    assert!(subset.iter().all(|s| s.in_footer));
}

#[test]
fn every_shortcut_lands_in_exactly_one_ordered_group() {
    // Each row's group is one of the ORDER groups, and the grouped views
    // partition ALL (no row lost, none double-counted).
    let total: usize = Group::ORDER.iter().map(|g| in_group(*g).len()).sum();
    assert_eq!(total, ALL.len());
}

#[test]
fn help_lists_the_brain_close_and_new_conversation_shortcuts() {
    let brain = in_group(Group::Brain);
    assert!(
        brain
            .iter()
            .any(|s| s.keys == "^X" && s.desc.contains("session"))
    );
    assert!(
        brain
            .iter()
            .any(|s| s.keys == "^N" && s.desc.contains("/new"))
    );
    assert!(
        brain
            .iter()
            .any(|s| s.keys == "Alt+[ / Alt+]" && s.desc.contains("brain-panel tab"))
    );
}

#[test]
fn help_lists_the_brain_directory_bindings() {
    // The brain-directory view's keys used to be absent from help entirely.
    let rows = in_group(Group::BrainDirectory);
    let keys: Vec<&str> = rows.iter().map(|s| s.keys).collect();
    assert_eq!(
        keys,
        [
            "↵",
            "^↵",
            "⌥↵",
            "→ / ← / Space",
            "h j k l",
            "H / L",
            ".",
            "^G",
            "^D",
            "^R"
        ]
    );
}

#[test]
fn help_routes_receiver_enablement_and_everything_else_through_the_palette() {
    assert!(
        ALL.iter()
            .any(|s| s.keys == "^P" && s.desc.contains("every command"))
    );
}

#[test]
fn help_is_advertised_as_alt_s_not_a_bare_key() {
    assert!(
        ALL.iter()
            .any(|s| s.keys == "Alt+S" && s.desc.contains("shortcuts"))
    );
    assert!(!ALL.iter().any(|s| s.keys == "?" || s.keys == "Alt+?"));
}

#[test]
fn help_lists_the_main_view_switch_shortcuts() {
    assert!(
        ALL.iter()
            .any(|s| s.keys == "^L / ^H" && s.desc.contains("main view"))
    );
    assert!(
        ALL.iter()
            .any(|s| s.keys == "^T / ^B" && s.desc.contains("main view"))
    );
}

#[test]
fn showing_the_shortcuts_is_itself_a_palette_command() {
    assert!(
        catalog_rows(&full_workspace())
            .into_iter()
            .any(|row| row.action == Command::Global(GlobalAction::ShowShortcuts))
    );
}
```

In `src/tui/app_brain/tests/help.rs`, replace:

```rust
    handle_help_key(app, &KeyEvent::new(code, KeyModifiers::NONE), false);
```

with:

```rust
    handle_help_key(app, &KeyEvent::new(code, KeyModifiers::NONE));
```

In `src/tui/app_brain/tests/help.rs`, replace:

```rust
    let last = crate::tasks::shortcuts::ALL.last().unwrap();
    let last_word = last.desc.split(' ').next_back().unwrap();
```

with:

```rust
    let last = crate::tasks::shortcuts::SHORTCUTS.rows().last().unwrap();
    let last_word = last.description.split(' ').next_back().unwrap();
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
                Some("^X"),
```

with:

```rust
                Some("Ctrl+X"),
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
                Some("⌥1"),
```

with:

```rust
                Some("Alt+1"),
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
                Some("⌥2"),
```

with:

```rust
                Some("Alt+2"),
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
                Some("⌥3"),
```

with:

```rust
                Some("Alt+3"),
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
                    && shortcut.as_deref() == Some("⌥4")),
```

with:

```rust
                    && shortcut.as_deref() == Some("Alt+4")),
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
use crate::manual_session::ManualSessionName;
```

with:

```rust
use crate::manual_session::ManualSessionName;
use crate::tasks::shortcuts::create_help;
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
use crate::tui::modal_state::{FlashKind, HelpState};
```

with:

```rust
use crate::tui::modal_state::FlashKind;
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    app.overlay.replace(Overlay::Help(HelpState { scroll: 0 }));
```

with:

```rust
    app.overlay.replace(Overlay::Help(create_help()));
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
    app.overlay.replace(Overlay::Help(crate::tui::modal_state::HelpState { scroll: 0 }));
```

with:

```rust
    app.overlay.replace(Overlay::Help(crate::tasks::shortcuts::create_help()));
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
use crate::tui::modal_state::HelpState;
```

with:

```rust
use crate::tasks::shortcuts::create_help;
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
    app.overlay.replace(Overlay::Help(HelpState { scroll: 0 }));
```

with:

```rust
    app.overlay.replace(Overlay::Help(create_help()));
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
use crate::tui::palette::{Command, PaletteContext, create_command_palette, shortcut_for};
```

with:

```rust
use crate::tui::palette::{Command, PaletteContext, create_command_palette};
```

In `src/tui/tests/log_modals.rs`, delete:

```rust
        assert_eq!(shortcut_for(Command::Global(action)), None);
        assert_eq!(action.shortcut(), None);
```

In `src/tui/tests/palette_sections/capture_note.rs`, replace:

```rust
        shortcut_for(Command::Global(GlobalAction::CreateCaptureNote)),
```

with:

```rust
        SHORTCUTS.keys_for(&Command::Global(GlobalAction::CreateCaptureNote)),
```

In `src/tui/tests/palette_sections/parent_set.rs`, replace:

```rust
        (Command::Task(TaskCommand::MarkComplete), Some("^D")),
        (Command::Task(TaskCommand::OpenLinks), Some("^O")),
        (Command::Task(TaskCommand::Remove), Some("^⌫; d in modal")),
        (Command::Entry(EntryCommand::CreatePdf), Some("^G")),
        (Command::Entry(EntryCommand::Delete), Some("^D")),
        (Command::Global(GlobalAction::ShowShortcuts), Some("⌥S")),
        (Command::Global(GlobalAction::OpenFileExplorer), Some("^E")),
        (Command::Global(GlobalAction::ToggleHiddenFiles), Some(".")),
        (Command::Entry(EntryCommand::Explore), Some("⌥↵")),
        (Command::Global(GlobalAction::Quit), Some("^Q")),
```

with:

```rust
        (Command::Task(TaskCommand::MarkComplete), Some("Ctrl+D")),
        (Command::Task(TaskCommand::OpenLinks), Some("Ctrl+O")),
        (Command::Task(TaskCommand::Remove), Some("Ctrl+Backspace")),
        (Command::Entry(EntryCommand::CreatePdf), Some("Ctrl+G")),
        (Command::Entry(EntryCommand::Delete), Some("Ctrl+D")),
        (Command::Global(GlobalAction::ShowShortcuts), Some("Alt+S")),
        (
            Command::Global(GlobalAction::OpenFileExplorer),
            Some("Ctrl+E"),
        ),
        (Command::Global(GlobalAction::ToggleHiddenFiles), Some(".")),
        (Command::Entry(EntryCommand::Explore), Some("Alt+Enter")),
        (Command::Global(GlobalAction::Quit), Some("Ctrl+Q")),
```

In `src/tui/tests/palette_sections/parent_set.rs`, replace:

```rust
        assert_eq!(shortcut_for(command), expected, "{command:?}");
```

with:

```rust
        let keys = SHORTCUTS.keys_for(&command);
        assert_eq!(keys.as_deref(), expected, "{command:?}");
```

In `src/tui/tests/palette_support.rs`, replace:

```rust
use crate::skill_session::SkillSessionKey;
```

with:

```rust
use crate::skill_session::SkillSessionKey;
use crate::tasks::shortcuts::SHORTCUTS;
```

In `src/tui/tests/palette_support.rs`, replace:

```rust
    create_command_palette, create_task_actions, shortcut_for,
```

with:

```rust
    create_command_palette, create_task_actions,
```

- [ ] **Step 8: Watch them pass**

```sh
cargo test --profile fast-test --lib -- tests::hints tests::help shortcuts palette panel_geometry selection_tests triage_overlay log_modals
cargo test --profile fast-test --test tui_overlay_architecture --test tui_dependencies_architecture --test tui_state_aggregates_architecture
```

Expected: PASS.

- [ ] **Step 9: Bring the docs along**

In `AGENTS.md`, replace:

```markdown
| **Any keyboard shortcut** (tasks view, brain directory, or app-level) | `docs/keybindings.md`, the `src/tasks/shortcuts/` table — including each row's `commands` field, which the parity guard test reads — `compact_footer_line` in `src/tasks/render/chrome.rs`, the key tables in `src/tui/keymap/`, **and** the matching palette command (see the shortcut-parity rule below) |
```

with:

```markdown
| **Any keyboard shortcut** (tasks view, brain directory, or app-level) | `docs/keybindings.md`, the `src/tasks/shortcuts/` table, whose rows the footers, the help window and the palette's hints are made from and the parity tests press, the key tables in `src/tui/keymap/`, **and** the matching palette command (see the shortcut-parity rule below) |
```

In `AGENTS.md`, replace:

```markdown
  - add its row to `src/tasks/shortcuts/table.rs`, naming the `Command`(s) it
    runs in that row's `commands` field; the guard test beside it fails the
    build if the palette does not list them;
```

with:

```markdown
  - add a row for its key in `src/tasks/shortcuts/` (`tasks.rs`, `directory.rs`
    or `shell.rs`, by where the key works), naming the `Command` it runs; the
    tests beside it press the key and fail if it runs something else, or if the
    palette does not list the command;
```

In `AGENTS.md`, replace:

```markdown
  The **only** bindings that may carry an empty `commands` list are the ones
  that are not commands at all: cursor movement, paging, scrolling, and input
  typed into a captive modal. Each one says so in its own `desc`, and a second
  guard test pins that exempt list, so widening it is a deliberate edit.
```

with:

```markdown
  The **only** rows that may have no command are the ones whose key is not one
  command: movement, scrolling, going round the views and tabs, input typed into
  a captive modal, and the keys that open a list of commands. Each says why
  (`ShortcutCommands::None`), and a second guard test pins that exempt list, so
  widening it is a deliberate edit.
```

In `AGENTS.md`, replace:

```markdown
  palette row with a direct keystroke shows it as a gray `[…]` hint, driven by
  `shortcut_for` in `src/tui/palette/command/mod.rs`. Whenever you add or change
  a keybinding, update that in the same change so the hint matches the real
  binding. If I tell you a new (or changed) action's shortcut is `[abc]`,
  register `[abc]` there as part of the work. Don't make me ask for it.
```

with:

```markdown
  palette row with a direct keystroke shows it at its right end. The hint is the
  first row of `src/tasks/shortcuts/` that names the command, so a changed
  keybinding needs its row changed in the same change, and nothing else. If I
  tell you a new (or changed) action's shortcut is `[abc]`, give it its row as
  part of the work. Don't make me ask for it.
```

In `docs/architecture.md`, replace:

```markdown
  task/habit, or a brain-directory path. `catalog.rs` is the ordered table plus
  the two row builders (`catalog_rows` for the palette, `task_action_rows` for
  the actions modal); `naming.rs` turns a command plus a context into a row
```

with:

```markdown
  task/habit, or a brain-directory path. `catalog.rs` is the ordered table, `CATALOG`, a toolkit `Catalog` with what
  each command is called and what it requires, plus the two row builders
  (`catalog_rows` for the palette, `task_action_rows` for the actions modal); `naming.rs` turns a command plus a context into a row
```

In `docs/architecture.md`, replace:

```markdown
- **Every keyboard shortcut has a command-palette row.** Each row in
  `tasks::shortcuts::ALL` (`src/tasks/shortcuts/table.rs`) names the `Command`s
  its key runs, and a guard test
  fails the build if `catalog_rows` does not list one of them. A second guard
  pins the exempt list — cursor movement, paging, scrolling, `Esc` on an error
  banner, and `Ctrl+P` itself — so widening it is a deliberate edit. Every
```

with:

```markdown
- **Every keyboard shortcut has a command-palette row.** Each row of
  `tasks::shortcuts::SHORTCUTS` (`src/tasks/shortcuts/`) names the `Command` its
  keys run. The tests press each key, compare what runs with the row, and fail
  if `CATALOG` does not list the command. A second guard pins the exempt list
  (movement, scrolling, going round views and tabs, and the keys that open a
  list of commands), so widening it is a deliberate edit. Every
```

In `docs/data-model.md`, replace:

```markdown
command (`Focus Main` with `⌥1` when `context.main_admitted`, `Reopen Main`
```

with:

```markdown
command (`Focus Main` with `Alt+1` when `context.main_admitted`, `Reopen Main`
```

In `docs/decisions.md`, replace:

```markdown
palette. The keystrokes are surfaced as dim `[…]` hints on their palette rows
(the `tasks` convention, via `menu::shortcut_for`) so they're discoverable
without cluttering the layout. `Ctrl-m` shares Enter's byte (`0x0D`), so it
```

with:

```markdown
palette. The keystrokes are surfaced as dim hints at the right end of their
palette rows, so they're discoverable without cluttering the layout. `Ctrl-m` shares Enter's byte (`0x0D`), so it
```

In `docs/decisions.md`, replace:

```markdown
Rather than trust a convention, `tasks::shortcuts::ALL` now carries a
`commands: &'static [Command]` field per row, and a guard test fails the build
when the palette does not list one. Nothing dispatches through that field; it is
a specification the test reads, which is why it carries an explicit
`allow(dead_code)` outside test builds.

A slice rather than a single command because several bindings legitimately
reach more than one: `t m p w h b a` jumps to seven sub-views, `Alt+H`/`Alt+L`
move focus two ways, `Enter` on a task opens the whole task-scoped slice.

The escape hatch is an **empty** list, and a second guard pins exactly which
rows may use it: cursor movement, paging, panel scrolling, `Esc` dismissing an
error banner, and `Ctrl+P` itself. Those are not commands (they move, scroll, or open the palette), and each says
so in its own description. Pinning the list
means widening it is a visible, deliberate edit rather than a quiet omission.
```

with:

```markdown
Rather than trust a convention, each row of `tasks::shortcuts::SHORTCUTS` names
the command its keys run. That used to be a promise only: a test checked that
the palette lists the command, and nobody checked that the key runs it. Hints
drifted anyway. The search named `C-n` for a key it did not have, and the
palette named `d` for a removal, a key of the dialog that comes after it. So the
tests now press each key and compare, and everything that names a key on the
screen is made from the table: the footers, the help window, and the hints in
the palette.

That works only with one row per key, so a row that stood for several commands
is several rows: seven for `t m p w h b a`, two for `Alt+H` and `Alt+L`.

The escape hatch is a row without a command, which has to say why, and a second
guard pins which rows may use it: movement, scrolling, going round the views and
tabs, `Esc` on an error, and the keys that open a list of commands. Pinning the
list means widening it is a visible, deliberate edit rather than a quiet
omission.
```

In `docs/features.md`, replace:

```markdown
tabs). The **command palette** carries **Message brain** `[^M]`, **Start new
brain session**, **Rename session**, **Close a brain session** `[^X]`, **Close
all manual sessions (keep saved)** / **Restore manual sessions**, **Retry failed
session**, **Start a new conversation in this session** `[^N]`, contextual
**Focus Main** / **Reopen Main**, followed by **Show <title> session** rows for
every open tab including receivers (with dimmed `⌥1`..`⌥9` slot hints for
```

with:

```markdown
tabs). The **command palette** carries **Message brain** `Ctrl+M`, **Start new
brain session**, **Rename session**, **Close a brain session** `Ctrl+X`, **Close
all manual sessions (keep saved)** / **Restore manual sessions**, **Retry failed
session**, **Start a new conversation in this session** `Ctrl+N`, contextual
**Focus Main** / **Reopen Main**, followed by **Show <title> session** rows for
every open tab including receivers (with dimmed `Alt+1` to `Alt+9` slot hints for
```

In `docs/features.md`, replace:

```markdown
- **Brain sessions.** *Message brain* `[^M]` ensures and focuses Main;
```

with:

```markdown
- **Brain sessions.** *Message brain* `Ctrl+M` ensures and focuses Main;
```

In `docs/features.md`, replace:

```markdown
  *Retry failed session*; *Rename session* and *Close a brain session* `[^X]`
  open the all-session pickers (every admitted tab and waiting skill is
  closeable in Close); *Start a new conversation in this session* `[^N]`; each
  configured skill-session **Run** row; and a **Show** row per open non-Main tab
  (Additional Manual, Skill, or Receiver) with its occupied 1-based slot hint.
- **Tasks.** *Add task*, *Start*, *Mark as complete* `[^D]`, *Message brain
  about* `[^⇧M]`, *Expand / Collapse notes* `[l]`, *Open link* `[^O]`, *Remove*
  `[^⌫]`, *Reassign*, *Defer +1d / +7d / +14d*, *Filter by assignee*, *Search
  tasks* `[/]`, *Clear the task filters* `[Esc]`, *Reload tasks and habits*
  `[r]`, and a row per sub-view (*Show today's tasks* `[t]`, *MIT* `[m]`,
  *past-due* `[p]`, *this week's* `[w]`, *habits* `[h]`, *the backlog* `[b]`,
  *all tasks* `[a]`).
- **Brain directory.** *Create a new capture note*, *Open a file or directory*
  `[↵]`, *Reveal a directory in Finder* `[^↵]`, *Copy a file's path*, *Copy a
  directory's path*, *Create a PDF from a markdown file* `[^G]`, *Delete a file
  or directory* `[^D]`, the rescope rows (*Search capture* for the unfiled
  in-basket, *Search projects*, *areas*, *resources*, *archive*), *Global
  search* across all five, and *Refresh the brain directory* `[^R]`.
- **Views and layout.** *Show the tasks view* `[^T]`, *Show the brain
  directory* `[^B]`, *Show brain logs*, *Copy current log path*,
  *Search brain logs*, *Open brain logs as text file*,
  *Copy recent brain logs to clipboard*, *Move brain panel to the left / right*
  (the label names the direction it would move), *Focus the brain panel* `[⌥L]`,
  *Focus the main view* `[⌥H]`, *Next / Previous brain tab* `[⌥]` / `[⌥[`].
- **Workspace.** *Open today's agenda* `[^A]`, *Open habits in browser*,
```

with:

```markdown
  *Retry failed session*; *Rename session* and *Close a brain session* `Ctrl+X`
  open the all-session pickers (every admitted tab and waiting skill is
  closeable in Close); *Start a new conversation in this session* `Ctrl+N`; each
  configured skill-session **Run** row; and a **Show** row per open non-Main tab
  (Additional Manual, Skill, or Receiver) with its occupied 1-based slot hint.
- **Tasks.** *Add task*, *Start*, *Mark as complete* `Ctrl+D`, *Message brain
  about* `Ctrl+Shift+M`, *Expand / Collapse notes* `l`, *Open link* `Ctrl+O`, *Remove*
  `Ctrl+Backspace`, *Reassign*, *Defer +1d / +7d / +14d*, *Filter by assignee*, *Search
  tasks* `/`, *Clear the task filters* `Esc`, *Reload tasks and habits*
  `r`, and a row per sub-view (*Show today's tasks* `t`, *MIT* `m`,
  *past-due* `p`, *this week's* `w`, *habits* `h`, *the backlog* `b`,
  *all tasks* `a`).
- **Brain directory.** *Create a new capture note*, *Open a file or directory*
  `Enter`, *Reveal a directory in Finder* `Ctrl+Enter`, *Copy a file's path*, *Copy a
  directory's path*, *Create a PDF from a markdown file* `Ctrl+G`, *Delete a file
  or directory* `Ctrl+D`, the rescope rows (*Search capture* for the unfiled
  in-basket, *Search projects*, *areas*, *resources*, *archive*), *Global
  search* across all five, and *Refresh the brain directory* `Ctrl+R`.
- **Views and layout.** *Show the tasks view* `Ctrl+T`, *Show the brain
  directory* `Ctrl+B`, *Show brain logs*, *Copy current log path*,
  *Search brain logs*, *Open brain logs as text file*,
  *Copy recent brain logs to clipboard*, *Move brain panel to the left / right*
  (the label names the direction it would move), *Focus the brain panel* `Alt+L`,
  *Focus the main view* `Alt+H`, *Next / Previous brain tab* `Alt+]` / `Alt+[`.
- **Workspace.** *Open today's agenda* `Ctrl+A`, *Open habits in browser*,
```

In `docs/features.md`, replace:

```markdown
  alert*, *Show keyboard shortcuts* `[⌥S]`, *Restart brain*, and *Quit brain*
  `[^Q]`. *Restart brain* is always available in the palette (no direct
```

with:

```markdown
  alert*, *Show keyboard shortcuts* `Alt+S`, *Restart brain*, and *Quit brain*
  `Ctrl+Q`. *Restart brain* is always available in the palette (no direct
```

In `docs/features.md`, replace:

```markdown
disk I/O.) Its gray hint is `[⌥↵]`. Both wordings name the destination, so a
reader who knows they want "the explorer" and not "explore" still finds the
row. The two rows beside it are its cursor-free counterparts: **Open the file
explorer at the brain root** `[^E]`, which needs no target at all, and **Show
hidden files** / **Hide hidden files** `[.]`.
```

with:

```markdown
disk I/O.) Its gray hint is `Alt+Enter`. Both wordings name the destination, so a
reader who knows they want "the explorer" and not "explore" still finds the
row. The two rows beside it are its cursor-free counterparts: **Open the file
explorer at the brain root** `Ctrl+E`, which needs no target at all, and **Show
hidden files** / **Hide hidden files** `.`.
```

In `docs/features.md`, replace:

```markdown
  (`[^G]`), default-selected so `Ctrl-p` → `Enter` runs it immediately.
```

with:

```markdown
  (`Ctrl+G`), default-selected so `Ctrl-p` → `Enter` runs it immediately.
```

In `docs/features.md`, replace:

```markdown
- The **command palette** grows a trailing **"Delete '<file>'"** row (`[^D]`).
```

with:

```markdown
- The **command palette** grows a trailing **"Delete '<file>'"** row (`Ctrl+D`).
```

In `docs/glossary.md`, replace:

```markdown
| **shortcuts modal** / **help** | The `Alt+S` keyboard-shortcuts reference. (Was bare `?` in `tasks`.) | `shortcuts::ALL`, `tui::draw_help` |
| **status line `?` hint** | The dim `Alt+S  all shortcuts` pointer at the end of the compact footer. | `shortcuts::footer_subset`, footer renderer |
```

with:

```markdown
| **shortcuts modal** / **help** | The `Alt+S` keyboard-shortcuts reference. (Was bare `?` in `tasks`.) | `shortcuts::{SHORTCUTS, create_help}`, `tui::draw::help` |
| **footer hints** | The keys named in the last row of a main view, as many as fit. In the tasks the row ends with `Alt+S all shortcuts`. | `shortcuts::{tasks_footer_line, filter_footer_line, search_footer_line, tree_footer_line}` |
```

In `docs/keybindings.md`, replace:

```markdown
The table in `src/tasks/shortcuts/` records which command each binding runs,
and a guard test fails the build if the palette does not list it. The only
bindings exempt are the ones that are not commands at all: cursor movement
(`j`/`k`, `d`/`u`, `PgDn`/`PgUp`, `g`/`G`), expanding and collapsing a tree node
(`→`/`←`/`Space`, its `h j k l` aliases, and `H`/`L` for the ends of a sibling
list), panel scrolling (`Alt+U`/`Alt+D`), `Esc` dismissing an error
banner, and `Ctrl+P` itself. A second guard test pins that exempt list.
```

with:

```markdown
The table in `src/tasks/shortcuts/` has a row for each key and names the command
it runs. The footers, the help window and the hints beside the rows of the
palette are made from it. Its tests press every key and compare what runs with
the row, and fail if the palette does not list the command. The only bindings
exempt are the ones that are not one command: cursor movement, expanding and
collapsing a tree node, scrolling, going round the views and tabs (each has a
command of its own), and the keys that open a list of commands. A second guard
test pins that exempt list.
```

In `docs/keybindings.md`, replace:

```markdown
**Message brain** `[^M]`, **Start new brain session**, **Rename session**,
**Close a brain session** `[^X]`, **Close all manual sessions (keep saved)** /
**Restore manual sessions**, **Retry failed session**, **Start a new
conversation in this session** `[^N]`, contextual **Focus Main** / **Reopen
Main** (carrying `⌥1` when Main is admitted), configured skill starts, and
stable **Show \<title\> session** rows for every open tab including receivers
(carrying dimmed `⌥1`..`⌥9` slot hints for occupied slots 1–9). Start
```

with:

```markdown
**Message brain** `Ctrl+M`, **Start new brain session**, **Rename session**,
**Close a brain session** `Ctrl+X`, **Close all manual sessions (keep saved)** /
**Restore manual sessions**, **Retry failed session**, **Start a new
conversation in this session** `Ctrl+N`, contextual **Focus Main** / **Reopen
Main** (carrying `Alt+1` when Main is admitted), configured skill starts, and
stable **Show \<title\> session** rows for every open tab including receivers
(carrying dimmed `Alt+1` to `Alt+9` slot hints for occupied slots 1–9). Start
```

In `docs/keybindings.md`, replace:

```markdown
no gray `[…]` hint). It opens the *New capture note* modal — a captive
```

with:

```markdown
no hint beside its row). It opens the *New capture note* modal — a captive
```

In `docs/keybindings.md`, replace:

```markdown
five. None of them has a direct keystroke, so none carries a gray `[…]` hint.
```

with:

```markdown
five. None of them has a direct keystroke, so none carries a hint.
```

In `docs/keybindings.md`, replace:

```markdown
explorer finds it. Its gray hint is `[⌥↵]`.

**`Ctrl+E`** is its cursor-free sibling, listed as *Open the file explorer at
the brain root* `[^E]`. It takes no target at all: it re-roots at the brain
```

with:

```markdown
explorer finds it. Its hint is `Alt+Enter`.

**`Ctrl+E`** is its cursor-free sibling, listed as *Open the file explorer at
the brain root* `Ctrl+E`. It takes no target at all: it re-roots at the brain
```

In `docs/keybindings.md`, replace:

```markdown

## Modals
```

with:

```markdown

## Footers

Each main view names its most used keys in its last row, as many as fit whole.
The list of tasks ends its row with `Alt+S all shortcuts`. The keys come from the
table in `src/tasks/shortcuts/`, like the help window.

## Modals
```

In `docs/keybindings.md`, replace:

```markdown
- **Help** (`Alt+S`, or the palette's **Show keyboard shortcuts** row) — the
  `shortcuts::ALL` reference, grouped by surface (Navigation, Views, Task
  actions, Brain directory, Brain panel, Search, Global). Sized to the terminal
  (a ~10% gutter, 70–112 columns) so descriptions don't wrap to ribbons.
  `j/k`, `PgUp/PgDn`, `g`, `?`/`q`/`Esc` close.
```

with:

```markdown
- **Help** (`Alt+S`, or the palette's **Show keyboard shortcuts** row): every
  row of the table in `src/tasks/shortcuts/`, one per key, grouped by where the
  key works (Navigation, Views, Task actions, Task filters, Brain directory,
  Directory tree, Brain panel, Global). It is 70 to 112 columns wide and leaves a
  tenth of the terminal free, or takes all of a narrower one. Descriptions wrap
  beside their key. `j`/`k` and the arrows scroll, `PgUp`/`PgDn` page,
  `g`/`Home` and `G`/`End` go to the ends, and `q`, `?`, `Esc` and `Ctrl+C`
  close.
```

In `docs/testing.md`, replace:

```markdown
- **The shortcut-parity invariant** (`src/tasks/shortcuts/tests.rs`). Every row in
  `shortcuts::ALL` names the `Command`s its key runs, and the guard fails if
  `catalog_rows` does not list one. A second guard pins the exempt list —
  cursor movement, paging, scrolling, `Esc` on an error banner, and `Ctrl+P`
  itself — so widening it is a deliberate edit. A direct-shortcut architecture
```

with:

```markdown
- **The shortcut-parity invariant** (`src/tasks/shortcuts/tests.rs`). The tests
  press every key of the help window and of the footers in the view it belongs
  to, and compare what runs with the command its row names. They fail for a
  command `CATALOG` does not list, a chord a group has twice, and two commands
  with one label. A second guard pins the exempt list, so widening it is a
  deliberate edit. What a footer looks like, and that the keys it names for
  moving do move, is in `tui/app_brain/tests/hints.rs`. A direct-shortcut
  architecture
```

In `docs/testing.md`, replace:

```markdown
- **The help modal's width** (`tui/draw_help.rs`). `help_modal_width` is pure: a
  roomy terminal gets more than the old fixed 70 columns, a wide one keeps a
  gutter rather than filling edge to edge, and a narrow one never overflows.
```

with:

```markdown
- **The help window** (`tui/draw/help.rs`, `tui/app_brain/tests/help.rs`). Its
  width is pure: 70 to 112 columns with a gutter, or all of a narrower terminal.
  The other tests scroll it to its last row on a screen it does not fit.
```

- [ ] **Step 10: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs AGENTS.md
git commit -m "fix: name only keys that work, everywhere (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
git diff --diff-filter=D --name-only --no-renames origin/main... | wc -l
rg -n '# jump|\^⌫|C-k|C-n' src
rg -n 'fn (accumulate_count|view_shortcut|compact_footer_line|main_panel_accelerator|alt_selects_brain_tab_slot)' src
```

Expected: `14`, and nothing from both searches.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
python3 -B -m unittest discover -s tests/fixtures/m1
```

Expected: all succeed. Fix what they report, then run them again.

- [ ] **Step 3: Run the live matrices**

They drive the whole shell with real agent programs against local model servers
in throwaway homes, with no signed-in session. Read "The milestone gate" in
brain's `docs/testing.md` first. `$SUPPORTED` is a directory outside the
repository that holds a `claude` (2.1.345 or later) and a `codex` (0.178.0 or
later) program, and `$RESULTS` one for the reports.

```sh
cargo build --release --locked --bin brain --example m2_screen
cargo build --profile fast-test --locked --bin brain --features test-leases --target-dir target/test-leases
python3 -B scripts/check_m1_trust.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-commands-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-commands-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Needs a person: look at it once**

This holds nothing back. Someone opens brain on a workspace of their own in a
terminal 100 columns wide, with `target/release/brain -w <workspace>`, and

- types `12g`, `3` and `Ctrl+U`: the count stands at the left of the footer until
  the key that takes it;
- opens the palette with `Ctrl+P`, types a few letters and changes one in the
  middle;
- opens the help with `Alt+S` and tries three keys of it that they never used;
- on a keyboard with AltGr, types `@` or `[` into the filter of the tasks.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: four commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means a key, its help row and its hint are one thing, and
`m13-brain-pickers` can give the lists of brain the same movements.
