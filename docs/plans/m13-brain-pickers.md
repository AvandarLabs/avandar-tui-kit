# `m13-brain-pickers` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every list of brain a person picks from is the toolkit's: the search
over the brain directory, the task list with its filter, the short lists in a
window, and the first-run checklist.

**Architecture:** The search is a `FuzzyState` over brain's entries. The task
list is a `BlockListState`, whose items are the rows of each task, and its filter
a `FilterState`. brain still says which tasks a filter finds. The links and the
assignees are a `QuickPickState` with numbers, the sessions and the log files a
`BlockListState`, and `tui::keymap::lists` has their keys. The checklist is a
`ChecklistState` with a `FilterState` for new items.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `widgets` and `fuzzy`, `fuzzy-matcher` 0.3 for the filter
of the tasks. `nucleo-matcher` leaves the manifest.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-widgets`, brain's adoption](../specs/avandar-tui-widgets.md#brain),
[what every list part has](../specs/avandar-tui-widgets.md#what-every-list-part-has),
[rows of different heights](../specs/avandar-tui-widgets.md#rows-of-different-heights),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

`m13-brain-commands` is on brain's `main`, and `m11-fuzzy-tree` is on the
toolkit's.

```sh
git fetch origin && git switch -c refactor/toolkit-pickers origin/main
ls src/picker/nav.rs src/picker/view.rs src/tui/draw_assignee.rs src/tui/keymap/tasks.rs
grep -c 'VimGrammar' src/tui/state/tasks.rs
```

Expected: the four files, and a number above `0`.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `TasksState` moves with a `VimGrammar` and `create_task_movement` | `rg 'create_task_movement' src/tui` | Give Task 2's list the movement the state has |
| Every footer comes from `tasks::shortcuts` | `rg 'fn .*_footer_line' src/tasks/shortcuts.rs` | Change the rows of the table where they are |
| `handle_agent_paste` in `src/tui/event_loop/paste.rs` decides which text takes a paste | `rg 'enum TextTarget' src/tui/event_loop/paste.rs` | Give each filter a branch where that decision is made |
| A page down in a `BlockListState` leaves no row out, also when the items differ in height | Task 2's test `paging_down_the_tasks_passes_no_row_unseen` | Stop: the toolkit's `main` is older than `m11-pick` asks |

## Interfaces

### Consumes

From `avandar_tui_kit::widgets::pick`:

```rust
FuzzyState::<T>::{new, with_words, with_query, items, replace_items, reload_items, handle_key, handle_paste, apply, highlighted_item, to_widget_mut, cursor_position}
FuzzyItem { text, group, paint, data }, FuzzyWords, FuzzyOutcome
BlockListState::{new, with_settings, replace_items, highlighted_row, highlight_row, handle_key, apply, to_widget_mut}, BlockItem, BlockListOutcome
FilterState::{new, start, clear, text, is_typing, handle_key, handle_paste, line, cursor_position}, FilterOutcome
QuickPickState::<V>::{new, with_settings, handle_key, to_widget_mut}, QuickPickRow, QuickPickOutcome
ChecklistState::<V>::{new, add_row, handle_key, checked_values, to_widget_mut}, ChecklistRow, ChecklistOutcome
```

From `m13-brain-commands`: `create_task_movement`, `tasks::shortcuts`,
`draw_palette`. From `m13-brain-layout`: `ModalHost`, `TabsState`. From
`m13-brain-style`: `Theme` and the roles.

### Produces

```rust
// brain::picker
pub struct App; // over FuzzyState<Entry>
pub(crate) fn set_entries(&mut self, entries: &[Entry]);     // another scope: no query
pub(crate) fn reload_entries(&mut self, entries: &[Entry]);  // read again: the query stays
pub fn draw_into(f: &mut Frame, theme: &Theme, app: &mut App, footer: Line<'static>, area: Rect) -> Option<Position>;

// brain::tui::keymap
pub(crate) fn create_list_keys() -> MotionTable<Motion>;
pub(crate) fn create_numbered_list_keys() -> MotionTable<Motion>;

// brain::tui::short_lists
pub(super) fn create_block_list(num_items: usize, settings: ListSettings) -> BlockListState;
pub(super) fn create_settings(keys: MotionTable<Motion>, hint: &str) -> ListSettings;

// brain::personalization::checklist
pub struct Checklist; // new, handle_key, handle_paste, result
```

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/picker/mod.rs`, `src/picker/selection.rs` | change | brain's entries in the toolkit's search, and what the highlighted one is |
| `src/picker/filter.rs`, `src/picker/haystack.rs`, `src/picker/nav.rs`, `src/picker/view.rs` | delete | Replaced by `FuzzyState` |
| `src/tui/state/tasks.rs`, `src/tui/state/tasks/`, `src/tasks/render/`, `src/tui/draw/tasks_panel.rs` | change | The list, its filter and the rows of a task |
| `src/tui/state/tasks/interaction/tests.rs` | delete | The scrolling it tested is the toolkit's |
| `src/tui/keymap/lists.rs` | create | The keys of a short list |
| `src/tui/short_lists.rs`, `src/tui/log_lists.rs` | create | The rows and states of the short lists and of the log files |
| `src/tui/draw/short_lists.rs`, `src/tui/handlers/short_lists.rs` | create | Where they stand, and what an answer does |
| `src/tui/draw_assignee.rs`, `src/tui/draw_modals/session_close.rs`, `src/tui/draw_modals/session_rename.rs` | delete | Drawn by the toolkit now |
| `src/tui/handlers/`, `src/tui/draw_modals/`, `src/tui/modal_state.rs`, `src/tui/overlay/mod.rs`, `src/tui/event_loop/`, `src/tui/app_actions/` | change | They hand keys, pastes and areas to the states |
| `src/tasks/shortcuts.rs`, `src/tasks/shortcuts/` | change | The rows of the keys that change |
| `src/personalization/checklist/mod.rs`, `src/personalization/checklist/run.rs` | change | The checklist |
| `src/personalization/checklist/tests.rs`, `src/tui/app_brain/tests/search.rs`, `task_filter.rs`, `task_pages.rs`, `short_lists.rs`, `log_search.rs` | create | Tests |
| `src/tui/tests/keymap_support.rs`, `src/tui/tests/keymap_sections/empty_search.rs`, `search_command_delegation.rs`, `search_exit_controls.rs`, `search_input.rs`, `task_removal_confirmation.rs` | delete | They tested a copy of the filter's keys, not the ones brain runs |
| `tests/tui_state_aggregates_architecture/` | change | The new fields |
| `Cargo.toml`, `Cargo.lock` | change | The feature `fuzzy`, and no `nucleo-matcher` |
| 10 files in `docs/` | change | The same, in words |

## Rules for this slice

- Every commit bumps brain's version, as its `AGENTS.md` asks: the patch number.
- What a person did yesterday still works. What changes is in the list below, and
  each line has a test.
- Which tasks a filter finds stays brain's: `src/tui/state/tasks/filter.rs` keeps
  its own matcher, and so does the search over the log files with its words
  `today` and `yesterday`.
- In a short list only Enter answers, and 1 to 9 where the list below says so.
  Space, Right, `l`, `d`, Left, `h`, `a` and Backspace do nothing there.
- Priority, due and status keep brain's own colors.
- brain's guards read the source and stop at a character literal that is not
  ASCII: write `"…"`, not `'…'`.
- Do not run `cargo fmt` over the repository. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

What a person sees change:

- The search over the brain directory has a line for its query with the
  terminal's cursor. Left, Right, Home and End move in it, `Ctrl+U` deletes up to
  the cursor and keeps what is behind it, and a paste goes in as one line.
  `Ctrl+Home` and `Ctrl+End` go to the first and last entry.
- `PgUp` and `PgDn` move by what the search shows. They moved ten entries.
- A refresh keeps the query and the highlighted entry.
- The highlighted entry has `› ` and a band to the edge, what the query found has
  the accent color, and a query without a hit has the color of a warning.
- The filter of the tasks has a cursor too. `Ctrl+U` deletes up to it and never
  leaves the filter. Home and End stay with the list.
- A page of the tasks is the rows on the screen. It was a computed number of
  tasks. A task taller than the list is read to its end before the next one.
- The short lists look like the palette. `g`, `G`, Home, End, `PgUp` and `PgDn`
  work in them.
- The search over the log files has a cursor, takes digits as text and pages by
  the files on the screen.
- The first-run checklist has no frames. Its line for new items is at the top,
  with a cursor, `Ctrl+W`, `Ctrl+U` and a paste. `Ctrl+C` closes that line first,
  and a second one leaves the checklist. It typed a `c`.

### Task 1: The search over the brain directory

**Files:** Create `src/tui/app_brain/tests/search.rs`. Delete
`src/picker/filter.rs`, `src/picker/haystack.rs`, `src/picker/nav.rs`,
`src/picker/view.rs`. Change `Cargo.toml`, `Cargo.lock`, `src/picker/`,
`src/tasks/shortcuts.rs`, `src/tasks/shortcuts/`, `src/tui/search_view.rs`,
`src/tui/overlay/mod.rs`, 9 more files in `src/`, 3 test files, 8 files in
`docs/`.

- [ ] **Step 1: Write the failing tests**

Create `src/tui/app_brain/tests/search.rs`:

```rust
//! The search over the brain directory, in the whole app.

use avandar_tui_kit::widgets::style::Role;
use crossterm::event::KeyModifiers;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::style::Modifier;

use super::colors::{app, cell_of};
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::tui::palette::EntryCommand;

/// The app in the search, with `note-00.md` to `note-39.md` in `projects/`.
fn app_with_notes(temporary: &tempfile::TempDir) -> App {
    let mut app = app(temporary);
    let projects = app.context.workspace_root().join("projects");
    std::fs::remove_file(projects.join("plan.md")).unwrap();
    for number in 0..40 {
        std::fs::write(projects.join(format!("note-{number:02}.md")), "# note").unwrap();
    }
    press(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    app
}

fn draw(app: &mut App, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(100, height)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, app))
        .unwrap();
    terminal.backend().buffer().clone()
}

fn type_keys(app: &mut App, keys: &str) {
    for character in keys.chars() {
        press(app, KeyCode::Char(character), KeyModifiers::NONE);
    }
}

fn highlighted_name(app: &App) -> String {
    let path = app.shell.selected_search_path().expect("a highlighted row");
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// The position of the highlighted note among the notes, in the order of the
/// search.
fn highlighted_note(app: &App) -> usize {
    let path = app.shell.selected_search_path().expect("a highlighted row");
    let entries = app.shell.search_entries();
    entries
        .iter()
        .position(|entry| entry.path == path)
        .expect("one of the entries")
}

#[test]
fn the_query_can_be_changed_at_its_start_and_in_the_middle() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "ote-7");
    press(&mut app, KeyCode::Home, KeyModifiers::NONE);
    type_keys(&mut app, "n");
    press(&mut app, KeyCode::End, KeyModifiers::NONE);
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    type_keys(&mut app, "1");

    assert_eq!(app.shell.search_query(), "note-17");
    assert_eq!(highlighted_name(&app), "note-17.md");
}

#[test]
fn ctrl_u_keeps_the_text_behind_the_cursor() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "plan 21");
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    press(&mut app, KeyCode::Char('u'), KeyModifiers::CONTROL);

    assert_eq!(app.shell.search_query(), "21");
    assert_eq!(highlighted_name(&app), "note-21.md");
    press(&mut app, KeyCode::Char('u'), KeyModifiers::CONTROL);
    assert_eq!(app.shell.search_query(), "21", "nothing is before it");
}

#[test]
fn ctrl_home_and_ctrl_end_go_to_the_ends_of_the_list() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "note");

    press(&mut app, KeyCode::End, KeyModifiers::CONTROL);
    assert_eq!(highlighted_note(&app), 39);
    press(&mut app, KeyCode::Home, KeyModifiers::NONE);
    assert_eq!(highlighted_note(&app), 39, "Home moves in the query");
    press(&mut app, KeyCode::Home, KeyModifiers::CONTROL);
    assert_eq!(highlighted_note(&app), 0);
}

#[test]
fn a_page_is_what_the_list_shows() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "note");

    for height in [24, 14, 30] {
        press(&mut app, KeyCode::Home, KeyModifiers::CONTROL);
        draw(&mut app, height);
        press(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
        // Three rows are above the list and one is below it.
        assert_eq!(highlighted_note(&app), usize::from(height) - 4, "{height}");
        cell_of(&draw(&mut app, height), &highlighted_name(&app));
        press(&mut app, KeyCode::PageUp, KeyModifiers::NONE);
        assert_eq!(highlighted_note(&app), 0, "{height}");
    }
}

#[test]
fn the_highlight_stays_on_the_screen_when_it_gets_smaller() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "note");
    draw(&mut app, 30);
    press(&mut app, KeyCode::PageDown, KeyModifiers::NONE);

    for height in [30, 12, 8] {
        let name = highlighted_name(&app);
        cell_of(&draw(&mut app, height), &name);
    }
}

#[test]
fn the_query_stands_in_its_field_and_what_it_finds_has_the_accent() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "note-07");

    let buffer = draw(&mut app, 24);
    let shown = rows(&buffer);
    assert_eq!(shown[0].trim_end(), " BRAIN · search 1 of 40");
    assert_eq!(shown[1].trim_end(), " › note-07");
    let found = cell_of(&buffer, "note-07.md");
    assert_eq!(found.fg, app.shell.theme().style(Role::Accent).fg.unwrap());
    assert!(found.modifier.contains(Modifier::BOLD));
}

#[test]
fn a_query_without_a_hit_says_so() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "zzz");

    let shown = rows(&draw(&mut app, 24));
    assert_eq!(shown[3].trim(), "No matches. Try a different query.");
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.shell.search_query(), "zzz", "Enter opens nothing");
}

#[test]
fn a_refresh_keeps_the_query_and_the_highlighted_entry() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "note");
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    let highlighted = highlighted_name(&app);
    let projects = app.context.workspace_root().join("projects");
    std::fs::write(projects.join("a-note.md"), "# note").unwrap();
    press(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);

    assert_eq!(app.shell.search_query(), "note");
    assert_eq!(highlighted_name(&app), highlighted);
}

/// The window that asks for an entry is the same search with keys of its own:
/// Esc closes it, and Ctrl+P moves up.
#[test]
fn the_window_that_asks_for_an_entry_names_its_own_keys() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    press(&mut app, KeyCode::Char('t'), KeyModifiers::CONTROL);
    app.execute_command(crate::tui::palette::Command::Entry(EntryCommand::Reveal));

    let shown = rows(&draw(&mut app, 24)).join("\n");
    assert!(
        shown.contains("type to filter  Up/Down move  Enter choose  Esc close"),
        "{shown}"
    );
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(!app.overlay.is_open());
}

#[test]
fn alt_d_and_alt_u_move_half_of_what_the_list_shows() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    draw(&mut app, 24);
    press(&mut app, KeyCode::Char('d'), KeyModifiers::ALT);
    assert_eq!(highlighted_note(&app), 10);
    press(&mut app, KeyCode::Char('u'), KeyModifiers::ALT);
    assert_eq!(highlighted_note(&app), 0);
}

/// The cursor of the terminal is where the next letter goes, and nowhere while
/// a window is over the search.
#[test]
fn the_cursor_is_in_the_query_while_the_query_takes_the_keys() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary);
    type_keys(&mut app, "ab");
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    let mut cursor = |app: &mut App| {
        terminal
            .draw(|frame| crate::tui::draw::draw(frame, app))
            .unwrap();
        let backend = terminal.backend();
        backend.cursor_visible().then(|| backend.cursor_position())
    };

    assert_eq!(cursor(&mut app), Some(Position::new(4, 1)));
    press(&mut app, KeyCode::Char('s'), KeyModifiers::ALT);
    assert_eq!(cursor(&mut app), None);
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod receiver_tab;
```

with:

```rust
mod receiver_tab;
mod search;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib tests::search
```

Expected: FAIL, 8 of the 11 new ones. The three about what stays pass:
`a_query_without_a_hit_says_so`,
`the_highlight_stays_on_the_screen_when_it_gets_smaller` and
`alt_d_and_alt_u_move_half_of_what_the_list_shows`.

- [ ] **Step 3: Move the pin and turn the search on**

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}(", features = \["agent"), /$1$ENV{TOOLKIT_REV}$2, "fuzzy", /' Cargo.toml
```

The search has its own matcher, so brain's leaves.

In `Cargo.toml`, delete:

```toml
nucleo-matcher = "0.3"
```

In `Cargo.toml`, replace:

```toml
# The tasks view keeps its own fuzzy matcher (`fuzzy-matcher`) distinct from
# the brain-search picker's `nucleo-matcher`; the two views were built against
# different libraries and unifying them is a follow-up, not a merge blocker.
```

with:

```toml
# The filter of the task list matches with its own library: a query that skips
# letters finds a task there. The brain directory's search is the toolkit's.
```

```sh
cargo update -p avandar-tui-kit
grep -c '"fuzzy"' Cargo.toml
```

Expected: `1`.

- [ ] **Step 4: Put the entries into the toolkit's search**

`set_entries` is for another scope and starts without a query. `reload_entries`
is for the same scope read again.

In `src/picker/mod.rs`, replace:

```rust
//! Ratatui-based fuzzy picker over collected `~/brain` entries.
//!
//! This module owns the picker's state (`App`), its matching/grouping logic,
//! and its rendering (`draw_into`). The interactive event loop lives in the
//! persistent shell (`tui/`), which embeds this `App` as the brain-search main
//! view and drives its keys directly — there is no standalone picker process.
//!
//! Matching is delegated to `nucleo-matcher` using substring atoms: every
//! whitespace-separated word in the query must appear as a contiguous run
//! of characters in the haystack. Before matching, each entry's
//! `~/brain/...` display string is normalized by dropping slug separators
//! (`-`, `_`, `.`) so a slug like `ann-afloat` is matched as `annafloat`
//! and both `annafloat` and `ann afloat` find it. Highlight indices nucleo
//! returns against the normalized string are mapped back to byte offsets
//! in the original display for rendering.
//!
//! Matches are grouped by `Bucket` (Projects → Areas → Resources) with a
//! section header per group. Headers occupy a display row but are not
//! selectable; the `selected` cursor only walks match indices.
//!
//! Layout (the `App` type lives here so every submodule can reach its private
//! fields; the impls are split by concern):
//!   - `haystack`  — per-entry match preprocessing + highlight mapping
//!   - `filter`    — constructors, `refilter`, section grouping
//!   - `nav`       — query edits + cursor movement + scroll
//!   - `selection`: the highlighted entry's path/filename/dir accessors and
//!     shell-owned palette construction data
//!   - `view`      — `draw_into` and its helpers

mod filter;
mod haystack;
mod nav;
mod selection;
mod view;

use std::collections::BTreeSet;

use nucleo_matcher::Matcher;

use crate::entry::{Bucket, Entry};

use haystack::HaystackBuf;

pub use view::draw_into;

struct Match {
    entry_idx: usize,
    bucket: Bucket,
    score: u32,
    /// Byte offsets into `Entry::display` for highlighting. Empty when the
    /// query is empty (everything is shown unfiltered).
    highlight_bytes: BTreeSet<usize>,
}

/// One row in the rendered list. Selection only ever lands on `Match`.
#[derive(Copy, Clone, Debug)]
enum DisplayRow {
    /// Section heading: bucket + how many matches in that section.
    Header(Bucket, usize),
    /// Index into `App::matches`.
    Match(usize),
}

pub struct App {
    /// Owned so the persistent TUI can rescope the search to a different
    /// bucket set in place with `set_entries`.
    entries: Vec<Entry>,
    /// `~/brain/...` display strings precomputed as `Utf32String` buffers
    /// for nucleo. Same indexing as `entries`.
    haystacks: Vec<HaystackBuf>,
    matcher: Matcher,
    pub(crate) query: String,
    /// All matches for the current query, sorted by bucket (P → A → R), then
    /// by score within each bucket.
    matches: Vec<Match>,
    /// Interleaved headers + matches in render order. Rebuilt with `matches`.
    display_rows: Vec<DisplayRow>,
    /// Index into `matches` of the currently-selected match.
    selected: usize,
    /// First visible display row. Kept consistent with `selected` so the
    /// cursor never scrolls off-screen and the section header above the
    /// selected match stays visible.
    top: usize,
}
```

with:

```rust
//! The search over the entries of the brain directory.
//!
//! [`App`] is the toolkit's fuzzy picker with brain's entries in it. The shell
//! shows it as a main view, and a command that needs an entry asks for one in
//! a window with it. Neither has a process or an event loop of its own.
//!
//! Every word of the query has to be in an entry's `~/brain/...` name. `-`,
//! `_` and `.` count for nothing there, so both `annafloat` and `ann afloat`
//! find `ann-afloat`. What is found is grouped by [`Bucket`](crate::entry::Bucket),
//! the best match of each first.
//!
//! `selection` says what the highlighted entry is.

use avandar_tui_kit::widgets::command::Motion;
use avandar_tui_kit::widgets::pick::{FuzzyItem, FuzzyOutcome, FuzzyState, FuzzyWords};
use avandar_tui_kit::widgets::style::Theme;
use crossterm::event::KeyEvent;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::text::Line;

use crate::entry::Entry;

mod selection;

pub struct App {
    state: FuzzyState<Entry>,
}

impl App {
    pub(crate) fn new(entries: &[Entry], initial: &str) -> Self {
        let words = FuzzyWords::default()
            .with_no_items("No entries found in this workspace.")
            .with_no_match("No matches. Try a different query.");
        let state = FuzzyState::new(" BRAIN · search", to_items(entries))
            .with_words(words)
            .with_query(initial);
        Self { state }
    }

    /// Shows other entries, without a query: the search got another scope.
    pub(crate) fn set_entries(&mut self, entries: &[Entry]) {
        self.state.replace_items(to_items(entries));
    }

    /// Shows the same entries after they were read again. The query stays, and
    /// so does the highlight while its entry is still there.
    pub(crate) fn reload_entries(&mut self, entries: &[Entry]) {
        self.state.reload_items(to_items(entries));
    }

    /// Every entry of the scope, whatever the query is.
    pub(crate) fn entries(&self) -> Vec<Entry> {
        let items = self.state.items().iter();
        items.map(|item| item.data.clone()).collect()
    }

    pub(crate) fn handle_key(&mut self, key: &KeyEvent) -> FuzzyOutcome {
        self.state.handle_key(key)
    }

    pub(crate) fn handle_paste(&mut self, text: &str) {
        let _ = self.state.handle_paste(text);
    }

    pub(crate) fn apply(&mut self, motion: Motion) {
        let _ = self.state.apply(motion);
    }

    #[cfg(test)]
    pub(crate) fn query(&self) -> &str {
        self.state.query()
    }

    fn highlighted(&self) -> Option<&Entry> {
        Some(&self.state.highlighted_item()?.data)
    }
}

/// Draws the search into `area` with `footer` as its last row, and returns
/// where the cursor of the query is.
pub fn draw_into(
    f: &mut Frame,
    theme: &Theme,
    app: &mut App,
    footer: Line<'static>,
    area: Rect,
) -> Option<Position> {
    let [body, last_row] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    f.render_widget(app.state.to_widget_mut(theme), body);
    f.render_widget(footer, last_row);
    app.state.cursor_position(body)
}

/// The entries of each bucket under its name, the buckets in their own order.
fn to_items(entries: &[Entry]) -> Vec<FuzzyItem<Entry>> {
    let mut entries = entries.to_vec();
    entries.sort_by_key(|entry| entry.bucket);
    entries
        .into_iter()
        .map(|entry| FuzzyItem {
            text: entry.display.clone(),
            group: Some(entry.bucket.label().to_owned()),
            paint: None,
            data: entry,
        })
        .collect()
}
```

In `src/picker/selection.rs`, replace:

```rust
//! Everything about the *highlighted* entry: the path/filename/directory
//! accessors that feed the contextual palette rows and confirmations, the
//! shell-owned palette construction data, and the pure bucket-relative path
//! helpers.
```

with:

```rust
//! What the highlighted entry is: its path, file name and directory, for the
//! rows of the palette and the confirmations that name it.
```

In `src/picker/selection.rs`, replace:

```rust
        let m = self.matches.get(self.selected)?;
        Some(self.entries[m.entry_idx].is_dir)
```

with:

```rust
        Some(self.highlighted()?.is_dir)
```

In `src/picker/selection.rs`, replace:

```rust
        let m = self.matches.get(self.selected)?;
        let entry = &self.entries[m.entry_idx];
```

with:

```rust
        let entry = self.highlighted()?;
```

In `src/picker/selection.rs`, replace:

```rust
    /// Every entry currently loaded, which is exactly the current search
    /// scope. The tree sub-view is built from these rather than a fresh walk,
    /// so entering it costs no disk I/O and it shows the same scope the search
    /// was showing.
    pub(crate) fn entries(&self) -> &[crate::entry::Entry] {
        &self.entries
    }

    pub(crate) fn selected_path(&self) -> Option<PathBuf> {
        self.matches
            .get(self.selected)
            .map(|m| self.entries[m.entry_idx].path.clone())
```

with:

```rust
    pub(crate) fn selected_path(&self) -> Option<PathBuf> {
        Some(self.highlighted()?.path.clone())
```

In `src/picker/selection.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_kit::widgets::command::Motion;

```

In `src/picker/selection.rs`, replace:

```rust
        app.move_down();
```

with:

```rust
        app.apply(Motion::Down(1));
```

Delete `src/picker/filter.rs`.

Delete `src/picker/haystack.rs`.

Delete `src/picker/nav.rs`.

Delete `src/picker/view.rs`.

In `src/render/mod.rs`, delete:

```rust

use std::collections::BTreeSet;
```

In `src/render/mod.rs`, replace:

```rust
pub fn header_line(theme: &Theme, scope: &str, total: usize, matched: usize) -> Line<'static> {
    let title = theme.style(Role::Heading);
    Line::from(vec![
        Span::raw(" "),
        Span::styled("BRAIN", title),
        sep_span(theme),
        Span::styled(scope.to_owned(), primary_bold(theme)),
        sep_span(theme),
        Span::styled(format!("{matched} of {total}"), theme.style(Role::Muted)),
    ])
}

#[must_use]
pub fn input_line(theme: &Theme, query: &str) -> Line<'static> {
    let prompt = theme.style(Role::Heading);
    let text = theme.style(Role::Value);
    // Block cursor: reversed space at the tail of the query.
    let cursor = Style::new().add_modifier(Modifier::REVERSED);
    Line::from(vec![
        Span::styled(" › ", prompt),
        Span::styled(query.to_owned(), text),
        Span::styled(" ", cursor),
    ])
}

#[must_use]
pub fn separator_line(theme: &Theme, width: usize) -> Line<'static> {
    Line::from(Span::styled("─".repeat(width), theme.style(Role::Faint)))
}

/// One-line section heading shown above each bucket's matches.
/// Example: " Projects · 12"
#[must_use]
pub fn section_header_line(theme: &Theme, label: &str, count: usize) -> Line<'static> {
    Line::from(vec![
        Span::raw(" "),
        Span::styled(
            label.to_owned(),
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ),
        sep_span(theme),
        Span::styled(format!("{count}"), theme.style(Role::Faint)),
    ])
}

#[must_use]
pub fn empty_line(theme: &Theme, query_empty: bool) -> Line<'static> {
    let msg = if query_empty {
        "  No entries found in this workspace."
    } else {
        "  No matches. Try a different query."
    };
    Line::from(Span::styled(
        msg,
        theme.style(Role::Muted).add_modifier(Modifier::ITALIC),
    ))
}

/// Render one entry with fuzzy-match highlights.
///
/// `match_byte_positions` are byte offsets into `display` (nucleo-matcher
/// returns char positions over a `Utf32Str`; callers convert them to byte
/// offsets before passing in here).
#[must_use]
pub fn entry_line(
    theme: &Theme,
    display: &str,
    match_byte_positions: &BTreeSet<usize>,
    selected: bool,
) -> Line<'static> {
    let base = if selected {
        on_the_selection(theme, theme.style(Role::Value))
    } else {
        theme.style(Role::Muted)
    };
    let hl = if selected {
        on_the_selection(theme, theme.style(Role::Warning))
    } else {
        theme.style(Role::Warning).add_modifier(Modifier::BOLD)
    };

    let arrow_style = if selected {
        on_the_selection(theme, theme.style(Role::Accent))
    } else {
        theme.style(Role::Faint)
    };
    let arrow = if selected { " ❯ " } else { "   " };

    let mut spans: Vec<Span<'static>> = Vec::with_capacity(display.len() + 1);
    spans.push(Span::styled(arrow.to_owned(), arrow_style));

    // Coalesce runs of same-style chars to keep the span count modest.
    let mut current_style = base;
    let mut current_text = String::new();
    for (byte_idx, ch) in display.char_indices() {
        let style = if match_byte_positions.contains(&byte_idx) {
            hl
        } else {
            base
        };
        if style != current_style && !current_text.is_empty() {
            spans.push(Span::styled(
                std::mem::take(&mut current_text),
                current_style,
            ));
        }
        current_style = style;
        current_text.push(ch);
    }
    if !current_text.is_empty() {
        spans.push(Span::styled(current_text, current_style));
    }

    Line::from(spans)
```

with:

```rust
pub fn separator_line(theme: &Theme, width: usize) -> Line<'static> {
    Line::from(Span::styled("─".repeat(width), theme.style(Role::Faint)))
```

In `src/render/mod.rs`, delete:

```rust

    /// Concatenate a line's span contents back into a plain string.
    fn text_of(line: &Line<'_>) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn header_shows_scope_and_match_counts() {
        let line = header_line(&create_dark_theme(), "search · 'rust'", 120, 7);
        let text = text_of(&line);
        assert!(text.contains("BRAIN"));
        assert!(text.contains("search · 'rust'"));
        assert!(text.contains("7 of 120"));
    }

    #[test]
    fn input_line_carries_query_and_a_cursor_cell() {
        let line = input_line(&create_dark_theme(), "borrow");
        let text = text_of(&line);
        assert!(text.contains("borrow"));
        // A trailing reversed-space cursor cell is appended.
        let has_cursor = line
            .spans
            .iter()
            .any(|s| s.style.add_modifier.contains(Modifier::REVERSED));
        assert!(has_cursor);
    }

    #[test]
    fn section_header_shows_label_and_count() {
        let text = text_of(&section_header_line(&create_dark_theme(), "Projects", 12));
        assert!(text.contains("Projects"));
        assert!(text.contains("12"));
    }

    #[test]
    fn empty_line_differs_for_empty_vs_no_match() {
        assert_eq!(
            text_of(&empty_line(&create_dark_theme(), true)),
            "  No entries found in this workspace."
        );
        assert!(text_of(&empty_line(&create_dark_theme(), false)).contains("No matches"));
    }

    #[test]
    fn entry_line_preserves_the_full_display_text() {
        let display = "~/brain/projects/ann-afloat/plan.md";
        let line = entry_line(&create_dark_theme(), display, &BTreeSet::new(), false);
        let text = text_of(&line);
        assert!(text.ends_with(display), "got: {text}");
    }

    #[test]
    fn highlighted_bytes_get_the_match_color() {
        let display = "afloat";
        // Highlight the first two bytes ('a','f').
        let hl: BTreeSet<usize> = [0usize, 1].into_iter().collect();
        let line = entry_line(&create_dark_theme(), display, &hl, false);
        // Find a span whose text is the highlighted run and confirm its fg.
        let highlighted = line
            .spans
            .iter()
            .find(|s| s.content.as_ref() == "af")
            .expect("the highlighted run should be coalesced into one span");
        assert_eq!(
            highlighted.style.fg,
            create_dark_theme().style(Role::Warning).fg
        );
    }

    #[test]
    fn selected_entry_uses_the_selection_background() {
        let line = entry_line(&create_dark_theme(), "note.md", &BTreeSet::new(), true);
        assert!(
            line.spans
                .iter()
                .any(|s| s.style.bg == create_dark_theme().style(Role::Selected).bg),
            "selected rows should paint the selection background"
        );
    }
```

- [ ] **Step 5: Give it keys, pastes and its cursor**

In `src/tui/search_view.rs`, replace:

```rust
use crate::tui::state::{BrainDirEffect, ShellState};
```

with:

```rust
use crate::tui::state::BrainDirEffect;
```

In `src/tui/search_view.rs`, delete:

```rust
}

pub(crate) fn handle_search_view_key(
    shell: &mut ShellState,
    k: &KeyEvent,
    ctrl: bool,
    alt: bool,
) -> BrainDirEffect {
    shell.handle_search_input(k.code, ctrl, alt)
```

In `src/tui/state/shell.rs`, replace:

```rust
use avandar_tui_kit::widgets::{
```

with:

```rust
use avandar_tui_kit::widgets::{
    command::Motion,
```

In `src/tui/state/shell.rs`, replace:

```rust
use crossterm::event::KeyCode;
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `src/tui/state/shell.rs`, replace:

```rust
use crate::state::PanelSide;
```

with:

```rust
use crate::state::PanelSide;
use crate::tasks::shortcuts::search_footer_line;
```

In `src/tui/state/shell.rs`, replace:

```rust
        self.tree.set_theme(self.search.entries(), theme);
```

with:

```rust
        self.tree.set_theme(&self.search.entries(), theme);
```

In `src/tui/state/shell.rs`, replace:

```rust
                BrainDirView::Search => match (up, half_page) {
                    (true, false) => self.search.move_up(),
                    (false, false) => self.search.move_down(),
                    (true, true) => self.search.page_up(),
                    (false, true) => self.search.page_down(),
                },
```

with:

```rust
                BrainDirView::Search => self.search.apply(match (up, half_page) {
                    (true, false) => Motion::Up(1),
                    (false, false) => Motion::Down(1),
                    (true, true) => Motion::HalfPageUp(1),
                    (false, true) => Motion::HalfPageDown(1),
                }),
```

In `src/tui/state/shell.rs`, replace:

```rust
        &self.search.query
```

with:

```rust
        self.search.query()
```

In `src/tui/state/shell.rs`, replace:

```rust
    pub(crate) fn search_entries(&self) -> &[Entry] {
```

with:

```rust
    pub(crate) fn search_entries(&self) -> Vec<Entry> {
```

In `src/tui/state/shell.rs`, replace:

```rust
    pub(crate) fn render_search(&mut self, frame: &mut Frame, area: Rect) {
        crate::picker::draw_into(frame, &self.theme, &mut self.search, area);
    }

    pub(crate) fn handle_search_input(
        &mut self,
        code: KeyCode,
        ctrl: bool,
        alt: bool,
    ) -> BrainDirEffect {
        match code {
            KeyCode::Esc => BrainDirEffect::Quit,
            KeyCode::Char('c') if ctrl => BrainDirEffect::Quit,
            KeyCode::Enter => self
                .search
                .selected_path()
                .map_or(BrainDirEffect::None, |path| {
                    if alt {
                        BrainDirEffect::Explore(path)
                    } else if ctrl {
                        BrainDirEffect::Reveal(path)
                    } else {
                        BrainDirEffect::Open(path)
                    }
                }),
            KeyCode::Char('p') if ctrl => BrainDirEffect::OpenPalette,
            // Cursor-free, so it is the same key in both sub-views: the
            // explorer at the brain root, however the query happens to be
            // filtered.
```

with:

```rust
    /// Draws the search. The cursor is in its query while the keys go there.
    pub(crate) fn render_search(&mut self, frame: &mut Frame, area: Rect, has_keyboard: bool) {
        let footer = search_footer_line(&self.theme, area.width);
        let cursor = crate::picker::draw_into(frame, &self.theme, &mut self.search, footer, area);
        if let Some(cursor) = cursor.filter(|_| has_keyboard) {
            frame.set_cursor_position(cursor);
        }
    }

    /// Runs what brain binds in the search. Every other key edits the query or
    /// moves the highlight.
    pub(crate) fn handle_search_input(&mut self, key: &KeyEvent) -> BrainDirEffect {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let of_selected = |effect: fn(PathBuf) -> BrainDirEffect| {
            let path = self.search.selected_path();
            path.map_or(BrainDirEffect::None, effect)
        };
        match key.code {
            KeyCode::Esc => BrainDirEffect::Quit,
            KeyCode::Char('c') if ctrl => BrainDirEffect::Quit,
            KeyCode::Enter if alt => of_selected(BrainDirEffect::Explore),
            KeyCode::Enter if ctrl => of_selected(BrainDirEffect::Reveal),
            KeyCode::Enter => of_selected(BrainDirEffect::Open),
            KeyCode::Char('p') if ctrl => BrainDirEffect::OpenPalette,
            // Ctrl+P does not move here, so its counterpart does not either.
            KeyCode::Char('n') if ctrl => BrainDirEffect::None,
```

In `src/tui/state/shell.rs`, replace:

```rust
            KeyCode::Char('d') if ctrl => self
                .search
                .selected_path()
                .map_or(BrainDirEffect::None, BrainDirEffect::ConfirmDelete),
            KeyCode::Up | KeyCode::Char('k') if code == KeyCode::Up || ctrl => {
                self.search.move_up();
                BrainDirEffect::None
            }
            KeyCode::Down | KeyCode::Char('j') if code == KeyCode::Down || ctrl => {
                self.search.move_down();
                BrainDirEffect::None
            }
            KeyCode::PageUp => {
                self.search.page_up();
                BrainDirEffect::None
            }
            KeyCode::PageDown => {
                self.search.page_down();
                BrainDirEffect::None
            }
            KeyCode::Home => {
                self.search.jump_first();
                BrainDirEffect::None
            }
            KeyCode::End => {
                self.search.jump_last();
                BrainDirEffect::None
            }
            KeyCode::Backspace => {
                self.search.pop_query();
                BrainDirEffect::None
            }
            KeyCode::Char('u') if ctrl => {
                self.search.clear_query();
                BrainDirEffect::None
            }
            KeyCode::Char('w') if ctrl => {
                self.search.delete_word();
                BrainDirEffect::None
            }
            KeyCode::Char(character) if !ctrl && !alt => {
                self.search.push_query(character);
                BrainDirEffect::None
            }
            _ => BrainDirEffect::None,
        }
```

with:

```rust
            KeyCode::Char('d') if ctrl => of_selected(BrainDirEffect::ConfirmDelete),
            _ => {
                let _ = self.search.handle_key(key);
                BrainDirEffect::None
            }
        }
    }

    pub(crate) fn paste_into_search(&mut self, text: &str) {
        self.search.handle_paste(text);
```

In `src/tui/state/shell.rs`, replace:

```rust
    use crossterm::event::KeyCode;
```

with:

```rust
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `src/tui/state/shell.rs`, replace:

```rust
        state.handle_search_input(KeyCode::Char('x'), false, false);
```

with:

```rust
        state.handle_search_input(&KeyCode::Char('x').into());
```

In `src/tui/state/shell.rs`, replace:

```rust
            state.handle_search_input(KeyCode::Char('x'), false, false),
```

with:

```rust
            state.handle_search_input(&KeyCode::Char('x').into()),
```

In `src/tui/state/shell.rs`, replace:

```rust
            state.handle_search_input(KeyCode::Char('r'), true, false),
```

with:

```rust
            state.handle_search_input(&KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL)),
```

In `src/tui/state/shell.rs`, replace:

```rust
            state.handle_search_input(KeyCode::Esc, false, false),
```

with:

```rust
            state.handle_search_input(&KeyCode::Esc.into()),
```

In `src/tui/state/shell.rs`, replace:

```rust
            state.handle_search_input(KeyCode::Char('e'), true, false),
```

with:

```rust
            state.handle_search_input(&KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL)),
```

In `src/tui/state/shell.rs`, replace:

```rust
        assert_eq!(
            state.handle_search_input(KeyCode::Enter, false, true),
            BrainDirEffect::Explore(PathBuf::from("/brain/projects/plan.md"))
```

with:

```rust
        assert_eq!(
            state.handle_search_input(&KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT)),
            BrainDirEffect::Explore(PathBuf::from("/brain/projects/plan.md"))
```

In `src/tui/state/shell.rs`, replace:

```rust
        assert_eq!(
            state.handle_search_input(KeyCode::Enter, false, true),
            BrainDirEffect::None
```

with:

```rust
        assert_eq!(
            state.handle_search_input(&KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT)),
            BrainDirEffect::None
```

In `src/tui/state/shell.rs`, replace:

```rust
            state.handle_search_input(KeyCode::Enter, false, false),
```

with:

```rust
            state.handle_search_input(&KeyCode::Enter.into()),
```

In `src/tui/state/shell.rs`, replace:

```rust
            state.handle_search_input(KeyCode::Enter, true, false),
```

with:

```rust
            state.handle_search_input(&KeyEvent::new(KeyCode::Enter, KeyModifiers::CONTROL)),
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
        self.tree.explore(self.search.entries(), target);
```

with:

```rust
        self.tree.explore(&self.search.entries(), target);
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
        crate::tree::root::covers(self.search.entries(), self.tree.brain_root(), target)
```

with:

```rust
        crate::tree::root::covers(&self.search.entries(), self.tree.brain_root(), target)
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
        let root = crate::tree::root::scope_root(self.search.entries(), self.tree.brain_root());
```

with:

```rust
        let root = crate::tree::root::scope_root(&self.search.entries(), self.tree.brain_root());
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
            self.tree.rebuild(self.search.entries(), &root);
        } else {
            self.tree.reroot(self.search.entries(), &root);
```

with:

```rust
            self.tree.rebuild(&self.search.entries(), &root);
        } else {
            self.tree.reroot(&self.search.entries(), &root);
```

In `src/tui/overlay/mod.rs`, replace:

```rust
    EntryTargetPicker(EntryTargetPicker),
```

with:

```rust
    EntryTargetPicker(Box<EntryTargetPicker>),
```

In `src/tui/overlay/mod.rs`, replace:

```rust
                Overlay::EntryTargetPicker(EntryTargetPicker::new(
                    EntryCommand::Delete,
                    crate::picker::App::new(&[], ""),
                )),
```

with:

```rust
                Overlay::EntryTargetPicker(Box::new(EntryTargetPicker::new(
                    EntryCommand::Delete,
                    crate::picker::App::new(&[], ""),
                ))),
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    match picker.handle_key(*k) {
```

with:

```rust
    match picker.handle_key(k) {
```

In `src/tui/event_loop/run.rs`, replace:

```rust
use crate::tui::search_view::{apply_brain_dir_effect, handle_search_view_key};
```

with:

```rust
use crate::tui::search_view::apply_brain_dir_effect;
```

In `src/tui/event_loop/run.rs`, replace:

```rust
                BrainDirView::Search => handle_search_view_key(&mut app.shell, k, ctrl, alt),
```

with:

```rust
                BrainDirView::Search => app.shell.handle_search_input(k),
```

In `src/tui/event_loop/paste.rs`, delete:

```rust
use crate::tui::search_view::{apply_brain_dir_effect, handle_search_view_key};
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
    /// The filter of the command palette or of the task picker.
    PaletteFilter,
```

with:

```rust
    /// The filter of the command palette, of the task picker or of the entry
    /// picker.
    PickerFilter,
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        Some(TextTarget::PaletteFilter) => paste_into_filter(app, text),
```

with:

```rust
        Some(TextTarget::PickerFilter) => paste_into_filter(app, text),
        Some(TextTarget::BrainSearch) => app.shell.paste_into_search(text),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        ModalInput::CommandPalette | ModalInput::TaskTargetPicker => {
            Some(TextTarget::PaletteFilter)
        }
        ModalInput::EntryTargetPicker
        | ModalInput::CaptureNote
```

with:

```rust
        ModalInput::CommandPalette
        | ModalInput::TaskTargetPicker
        | ModalInput::EntryTargetPicker => Some(TextTarget::PickerFilter),
        ModalInput::CaptureNote
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
/// Puts `text` into the filter of the open palette. Text chooses no row.
```

with:

```rust
/// Puts `text` into the filter of the open palette or picker. Text chooses no row.
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        }
        _ => {}
```

with:

```rust
        }
        Some(Overlay::EntryTargetPicker(picker)) => picker.picker_mut().handle_paste(text),
        _ => {}
```

In `src/tui/event_loop/paste.rs`, delete:

```rust
            TextTarget::BrainSearch => {
                let effect = handle_search_view_key(&mut app.shell, &key, false, false);
                apply_brain_dir_effect(app, effect);
            }
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
            | TextTarget::PaletteFilter
```

with:

```rust
            | TextTarget::PickerFilter
            | TextTarget::BrainSearch
```

In `src/tui/app_actions/targets.rs`, replace:

```rust
        let _ = self
            .overlay
            .open(Overlay::EntryTargetPicker(EntryTargetPicker::new(
                command,
                crate::picker::App::new(&entries, ""),
            )));
```

with:

```rust
        let picker = EntryTargetPicker::new(command, crate::picker::App::new(&entries, ""));
        let _ = self
            .overlay
            .open(Overlay::EntryTargetPicker(Box::new(picker)));
```

In `src/tui/palette/target.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use avandar_tui_kit::widgets::pick::FuzzyOutcome;
use crossterm::event::{KeyCode, KeyEvent};
```

In `src/tui/palette/target.rs`, replace:

```rust
    /// Route a keystroke. The bindings mirror the brain-directory view so the
    /// picker feels the same wherever it is raised.
    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> EntryPickerStep {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Esc => return EntryPickerStep::Cancel,
            KeyCode::Char('c') if ctrl => return EntryPickerStep::Cancel,
            KeyCode::Enter => {
                return self
                    .picker
                    .selected_path()
                    .map_or(EntryPickerStep::Continue, EntryPickerStep::Confirm);
            }
            KeyCode::Up => self.picker.move_up(),
            KeyCode::Down => self.picker.move_down(),
            KeyCode::Char('k' | 'K' | 'p' | 'P') if ctrl => self.picker.move_up(),
            KeyCode::Char('j' | 'J' | 'n' | 'N') if ctrl => self.picker.move_down(),
            KeyCode::PageUp => self.picker.page_up(),
            KeyCode::PageDown => self.picker.page_down(),
            KeyCode::Home => self.picker.jump_first(),
            KeyCode::End => self.picker.jump_last(),
            KeyCode::Backspace => self.picker.pop_query(),
            KeyCode::Char('u' | 'U') if ctrl => self.picker.clear_query(),
            KeyCode::Char('w' | 'W') if ctrl => self.picker.delete_word(),
            KeyCode::Char(character) if !ctrl && !alt => self.picker.push_query(character),
            _ => {}
        }
        EntryPickerStep::Continue
```

with:

```rust
    /// Enter chooses with any modifier. The rest is the search's own.
    pub(crate) fn handle_key(&mut self, key: &KeyEvent) -> EntryPickerStep {
        if key.code == KeyCode::Enter {
            let path = self.picker.selected_path();
            return path.map_or(EntryPickerStep::Continue, EntryPickerStep::Confirm);
        }
        match self.picker.handle_key(key) {
            FuzzyOutcome::Cancelled => EntryPickerStep::Cancel,
            _ => EntryPickerStep::Continue,
        }
```

In `src/tui/palette/target.rs`, replace:

```rust
    use avandar_tui_kit::widgets::command::PaletteOutcome;
```

with:

```rust
    use avandar_tui_kit::widgets::command::PaletteOutcome;
    use crossterm::event::KeyModifiers;
```

In `src/tui/palette/target.rs`, replace:

```rust
            picker.handle_key(key(KeyCode::Char('a'))),
```

with:

```rust
            picker.handle_key(&key(KeyCode::Char('a'))),
```

In `src/tui/palette/target.rs`, replace:

```rust
            picker.handle_key(key(KeyCode::Esc)),
```

with:

```rust
            picker.handle_key(&key(KeyCode::Esc)),
```

In `src/tui/draw/mod.rs`, replace:

```rust
            BrainDirView::Search => app.shell.render_search(f, main_area),
```

with:

```rust
            BrainDirView::Search => {
                let has_keyboard = app.shell.focus() == Panel::Tasks && !app.overlay.is_open();
                app.shell.render_search(f, main_area, has_keyboard);
            }
```

In `src/tui/draw/palette.rs`, replace:

```rust

use crate::tui::palette::EntryTargetPicker;
```

with:

```rust

use crate::tasks::shortcuts::entry_picker_footer_line;
use crate::tui::palette::EntryTargetPicker;
```

In `src/tui/draw/palette.rs`, replace:

```rust
    crate::picker::draw_into(f, theme, state.picker_mut(), inner);
```

with:

```rust
    let footer = entry_picker_footer_line(theme, inner.width);
    let cursor = crate::picker::draw_into(f, theme, state.picker_mut(), footer, inner);
    if let Some(cursor) = cursor {
        f.set_cursor_position(cursor);
    }
```

- [ ] **Step 6: Say it in the table of keys**

In `src/tasks/shortcuts.rs`, replace:

```rust
        directory::ENTRIES,
```

with:

```rust
        directory::ENTRIES,
        directory::SEARCH,
```

In `src/tasks/shortcuts.rs`, replace:

```rust
static SEARCH_KEYS: ShortcutTable<Command> = ShortcutTable::new(directory::SEARCH_FOOTER);
```

with:

```rust
static SEARCH_KEYS: ShortcutTable<Command> = ShortcutTable::new(directory::SEARCH_FOOTER);

/// The keys in the window that asks for an entry.
static ENTRY_PICKER_KEYS: ShortcutTable<Command> =
    ShortcutTable::new(directory::ENTRY_PICKER_FOOTER);
```

In `src/tasks/shortcuts.rs`, replace:

```rust

/// The footer of the tree of the brain directory.
```

with:

```rust

/// The last row of the window that asks for an entry.
pub(crate) fn entry_picker_footer_line(theme: &Theme, width: u16) -> Line<'static> {
    hints_line(&ENTRY_PICKER_KEYS, theme, width)
}

/// The footer of the tree of the brain directory.
```

In `src/tasks/shortcuts/row.rs`, replace:

```rust

pub(super) const UP: KeyChord = KeyChord::plain(KeyCode::Up);
```

with:

```rust

pub(super) const PAGE_DOWN: KeyChord = KeyChord::plain(KeyCode::PageDown);
pub(super) const PAGE_UP: KeyChord = KeyChord::plain(KeyCode::PageUp);
pub(super) const UP: KeyChord = KeyChord::plain(KeyCode::Up);
```

In `src/tasks/shortcuts/directory.rs`, replace:

```rust
    CTRL_ENTER, Commands, DOWN, EDITS, ENTER, ESCAPE, LEFT, LISTS, MOVES, RIGHT, Row, UP, hint,
    key, row, with_text,
```

with:

```rust
    CTRL_ENTER, Commands, DOWN, EDITS, ENTER, ESCAPE, LEFT, LISTS, MOVES, PAGE_DOWN, PAGE_UP,
    RIGHT, Row, UP, hint, key, row, with_text,
```

In `src/tasks/shortcuts/directory.rs`, replace:

```rust
const BRAIN_DIRECTORY: &str = "Brain directory";
```

with:

```rust
const BRAIN_DIRECTORY: &str = "Brain directory";
const DIRECTORY_SEARCH: &str = "Directory search";
```

In `src/tasks/shortcuts/directory.rs`, replace:

```rust
const ALT_ENTER: KeyChord = KeyChord::new(KeyCode::Enter, KeyModifiers::ALT);
```

with:

```rust
const ALT_ENTER: KeyChord = KeyChord::new(KeyCode::Enter, KeyModifiers::ALT);
const CTRL_HOME: KeyChord = KeyChord::new(KeyCode::Home, KeyModifiers::CONTROL);
const CTRL_END: KeyChord = KeyChord::new(KeyCode::End, KeyModifiers::CONTROL);
const CHOOSES: Commands = NoCommand("it answers the command that asked");
```

In `src/tasks/shortcuts/directory.rs`, replace:

```rust
        Runs(&[Global(Action::RefreshBrainDirectory)]),
```

with:

```rust
        Runs(&[Global(Action::RefreshBrainDirectory)]),
    ),
];

/// In the search only. Every other key edits the query.
pub(super) const SEARCH: &[Row] = &[
    row(
        DIRECTORY_SEARCH,
        &[KeyChord::ctrl('j'), DOWN],
        "next",
        "Next result",
        MOVES,
    ),
    row(
        DIRECTORY_SEARCH,
        &[KeyChord::ctrl('k'), UP],
        "previous",
        "Previous result",
        MOVES,
    ),
    row(
        DIRECTORY_SEARCH,
        &[PAGE_DOWN],
        "page down",
        "Down by the results on the screen",
        MOVES,
    ),
    row(
        DIRECTORY_SEARCH,
        &[PAGE_UP],
        "page up",
        "Up by the results on the screen",
        MOVES,
    ),
    row(
        DIRECTORY_SEARCH,
        &[CTRL_HOME],
        "first",
        "First result. Home alone goes to the start of the query",
        MOVES,
    ),
    row(
        DIRECTORY_SEARCH,
        &[CTRL_END],
        "last",
        "Last result. End alone goes to the end of the query",
        MOVES,
    ),
    row(
        DIRECTORY_SEARCH,
        &[KeyChord::ctrl('u')],
        "delete to start",
        "Delete the query up to the cursor",
        EDITS,
```

In `src/tasks/shortcuts/directory.rs`, replace:

```rust

/// The footer of the tree. The arrows do the same as the letters.
```

with:

```rust

/// The last row of the window that asks for an entry.
pub(super) const ENTRY_PICKER_FOOTER: &[Row] = &[
    with_text("type", hint(&[], "to filter", EDITS)),
    hint(&[UP, DOWN], "move", MOVES),
    hint(&[ENTER], "choose", CHOOSES),
    hint(&[ESCAPE], "close", EDITS),
];

/// The footer of the tree. The arrows do the same as the letters.
```

In `src/tasks/shortcuts/tasks.rs`, replace:

```rust
    CTRL_ENTER, DOWN, EDITS, ENTER, ESCAPE, GOES_ROUND, LEFT, LISTS, MOVES, RIGHT, Row, UP, hint,
    in_footer, key, row, with_text,
```

with:

```rust
    CTRL_ENTER, DOWN, EDITS, ENTER, ESCAPE, GOES_ROUND, LEFT, LISTS, MOVES, PAGE_DOWN, PAGE_UP,
    RIGHT, Row, UP, hint, in_footer, key, row, with_text,
```

In `src/tasks/shortcuts/tasks.rs`, delete:

```rust
const PAGE_UP: KeyChord = KeyChord::plain(KeyCode::PageUp);
const PAGE_DOWN: KeyChord = KeyChord::plain(KeyCode::PageDown);
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let has_alt = key.modifiers.contains(KeyModifiers::ALT);
    command_of(&shell.handle_search_input(key.code, has_ctrl, has_alt))
```

with:

```rust
    command_of(&shell.handle_search_input(key))
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
    assert_eq!(problems(directory::ENTRIES, run_in_search), [""; 0]);
```

with:

```rust
    assert_eq!(problems(directory::ENTRIES, run_in_search), [""; 0]);
    assert_eq!(problems(directory::SEARCH, run_in_search), [""; 0]);
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
            "previous",
            "expand",
```

with:

```rust
            "previous",
            "page down",
            "page up",
            "first",
            "last",
            "delete to start",
            "next",
            "previous",
            "expand",
```

In `src/tui/app_brain/tests/colors.rs`, replace:

```rust
    app.shell
        .handle_search_input(KeyCode::Char('p'), false, false);
```

with:

```rust
    app.shell.handle_search_input(&KeyCode::Char('p').into());
```

- [ ] **Step 7: Watch them pass**

```sh
cargo test --profile fast-test --lib -- tests::search picker shortcuts search_view tests::colors tests::hints palette paste
```

Expected: PASS.

- [ ] **Step 8: Bring the docs along**

In `docs/README.md`, replace:

```markdown
3. **[data-model.md](data-model.md)** — `Bucket`, `Entry`, the
   `HaystackBuf` normalization, the picker's match/row model.
```

with:

```markdown
3. **[data-model.md](data-model.md)**: `Bucket`, `Entry`, and what the search
   finds.
```

In `docs/README.md`, replace:

```markdown
  picker/        — ratatui fuzzy picker (matching, grouping, navigation)
  render/        — pure functions → styled ratatui Lines (picker UI)
```

with:

```markdown
  picker/        : the search over the brain directory, on the toolkit's picker
  render/        : the theme, and the styles of the tree's rows
```

In `docs/README.md`, replace:

```markdown
| How does `ann-afloat` match the query `afloat`? | data-model.md → "HaystackBuf" |
```

with:

```markdown
| How does `ann-afloat` match the query `afloat`? | data-model.md → "What the search finds" |
```

In `docs/architecture.md`, replace:

```markdown
The task and brain-search views share the pure picker logic (`picker::App` matching /
navigation, rendered via `picker::draw_into`) and the one command palette. The search panel lives in a bordered half of the shell alongside
```

with:

```markdown
The task and brain-search views share the one command palette. The search panel lives in a bordered half of the shell alongside
```

In `docs/architecture.md`, replace:

```markdown
The ratatui fuzzy picker. The `App` type lives in `picker/mod.rs` (so every
submodule reaches its private fields); the impl is split into `haystack`
(match preprocessing), `filter` (constructors + `refilter` + grouping), `nav`
(query edits + cursor + scroll), `selection` (highlighted-entry accessors +
shell-owned palette/confirmation construction data), and `view` (`draw_into`). `App` **owns** its entries (so the persistent
shell can `set_entries` to rescope a bucket in place), precomputed
`HaystackBuf`s, the query, the current matches, and the interleaved
header/match `display_rows`. `refilter()` runs nucleo substring matching,
sorts matches by bucket then score then walk order, and rebuilds the
section-grouped rows. Navigation (`move_up`/`down`, `page_*`,
`ensure_visible`) keeps the cursor and its section header on screen.
Rendering is delegated to `render.rs` and exposed as `draw_into(f, app,
area)` so `tui`'s embedded search panel paints it. It owns no modal state:
```

with:

```markdown
The search over the entries of the brain directory. `picker::App` is the
toolkit's `FuzzyState` with brain's entries as its items: the toolkit matches,
groups by bucket, keeps the highlight on the screen, edits the query and draws.
brain adds the entries (`set_entries` for another scope, `reload_entries` for a
refresh that keeps the query), the words for an empty list, and its own row of
keys, which `draw_into` puts below. It owns no modal state:
```

In `docs/architecture.md`, replace:

```markdown
key-by-key by the search view (`tui/search_view.rs`): `Enter` opens the
```

with:

```markdown
key-by-key: `ShellState::handle_search_input` runs what brain binds and hands
every other key to the picker. `Enter` opens the
```

In `docs/architecture.md`, replace:

```markdown
the path and `drop_path`s the entry (`reload_entries` keeps the query), and
the picker stays open.
```

with:

```markdown
the path and the entries are read again (`reload_entries` keeps the query and
the highlight), and the picker stays open.
```

In `docs/architecture.md`, replace:

```markdown
Pure functions that build styled ratatui `Line`s for the picker (header,
input, separator, section header, entry with coalesced highlight spans,
empty state, footer). Each takes the theme first. No state,
no IO — every function maps inputs to a `Line`, which is why they're
cheap to unit test. The tree sub-view's two row styles live here as bare
```

with:

```markdown
Pure functions for the directory tree: its header and rule as styled ratatui
`Line`s. Each takes the theme first, and none has state or reads anything. The
tree sub-view's two row styles live here as bare
```

In `docs/architecture.md`, replace:

```markdown
picker nav, in-place open, and the search-specific variants of the shell
```

with:

```markdown
in-place open, and the search-specific variants of the shell
```

In `docs/architecture.md`, replace:

```markdown
  Resources → Archive). The picker's `sort_by` and `build_display_rows`
  rely on the derived `Ord`.
```

with:

```markdown
  Resources → Archive). `picker::to_items` sorts by the derived `Ord`, and the
  toolkit's picker shows groups in the order of their first item.
```

In `docs/architecture.md`, replace:

```markdown
Beyond the picker's core (clap, ratatui, crossterm, nucleo, walkdir,
```

with:

```markdown
Beyond the core (clap, ratatui, crossterm, the toolkit, walkdir,
```

In `docs/data-model.md`, replace:

````markdown
## Picker match model (`picker/`)

### `HaystackBuf` — slug-aware matching

Each entry's `display` is preprocessed once into a `HaystackBuf`:

- `normalized`: the display string with slug separators (`-`, `_`, `.`)
  removed. nucleo matches against this, so a query word like `afloat`
  finds the slug `ann-afloat` without the dash breaking the contiguous
  run. `ann-afloat` → `annafloat`.
- `normalized_char_to_display_byte`: for each char in `normalized`, the
  byte offset of that same char in the original `display`. Built at
  startup so the highlight indices nucleo returns (char positions over a
  `Utf32Str`) translate cheaply to display byte offsets at render time.

`char_positions_to_byte_positions` does that translation; the resulting
`BTreeSet<usize>` of display byte offsets is what `render::entry_line`
colors.

### `Match` and `DisplayRow`

```rust
struct Match { entry_idx, bucket, score, highlight_bytes }
enum DisplayRow { Header(Bucket, count), Match(usize) }
```

`refilter()`:

1. If the query is empty, every entry becomes a zero-score match.
   Otherwise nucleo scores each haystack with a smart-case, substring
   `Pattern`; non-matches are dropped.
2. Matches are sorted by **bucket** (P → A → R → Archive), then **score**
   (descending), then **walk order** (`entry_idx`) as a stable tiebreak.
3. `build_display_rows` walks the sorted matches and inserts one
   `Header(bucket, n)` before each contiguous run of a bucket's matches,
   producing the interleaved render list. Selection only ever lands on
   `Match` rows; the cursor (`selected`) indexes into `matches`, and
   `ensure_visible` keeps the section header directly above the selected
   match on screen.
````

with:

```markdown
## What the search finds (`picker/`)

Each entry is one item of the toolkit's `FuzzyState`: its `display` is the text
that is matched, and its bucket's label is the group. The toolkit asks for every
word of the query as one run of characters, without regard to case unless the
query has a capital, and skips `-`, `_` and `.` in the text, so `afloat` and
`annafloat` both find `ann-afloat`. What it marks are bytes of the text as it is
shown.

Matches are in the order of the buckets, then of their score, then of the walk.
A heading with the number of matches is above each bucket's own. The highlight
only ever lands on an entry.
```

In `docs/decisions.md`, replace:

```markdown
## Why slug separators are stripped before fuzzy matching

Brain slugs look like `ann-afloat`, `2024_q3_review`, `rust.borrow`. With
nucleo's substring atoms, a query word like `afloat` wouldn't match
`ann-afloat` because the dash breaks the contiguous run. We normalize each
display string by dropping `-`, `_`, `.` and match against that, then map
the highlight indices back to the original bytes. Net effect: `afloat`,
`annafloat`, and `ann afloat` all find `ann-afloat`, and the highlight
still lands on the right characters. See [data-model.md](data-model.md).
```

with:

```markdown
## Why slug separators do not count in the search

Brain slugs look like `ann-afloat`, `2024_q3_review`, `rust.borrow`. A word of
the query has to be in the name as one run of characters, so a dash would keep
`annafloat` from finding `ann-afloat`. The toolkit's matcher skips `-`, `_` and
`.` in a name, and marks the right characters of the name as it is shown. The
rule is the reason brain's search uses that matcher. See
[data-model.md](data-model.md).
```

In `docs/features.md`, replace:

```markdown
- **Highlights**: matched characters are colored; the highlight offsets
  are mapped back from the normalized string to the original display
  bytes so they line up exactly.
```

with:

```markdown
- **Highlights**: matched characters are bold in the accent color, on the
  highlighted row too.
- **The query is a text field**: the cursor of the terminal is in it, and `←`,
  `→`, `Home` and `End` move there. `Ctrl+Home` and `Ctrl+End` go to the first
  and the last result, and `PgUp` and `PgDn` move by as many rows as the list
  shows.
```

In `docs/integrations.md`, replace:

```markdown
- **Refresh after.** The search view re-walks its scope (`App::refresh`) and
  drops the trashed path (`picker::App::drop_path`), so the entry disappears
  from the list.
```

with:

```markdown
- **Refresh after.** The entries are read again (`App::search_refresh`), so the
  trashed one disappears from the list. The query stays.
```

In `docs/keybindings.md`, replace:

```markdown
| printable char | Append to the query and refilter |
| `Backspace` / `Ctrl+U` / `Ctrl+W` | Delete char / clear / delete word |
| `↑` / `↓` (`Ctrl+K` / `Ctrl+J`) | Move selection |
| `PgUp` / `PgDn` / `Home` / `End` | Page / jump |
```

with:

```markdown
| printable char | Add to the query where its cursor is. Digits are text too |
| `←` / `→` / `Home` / `End` | Move the cursor of the query |
| `Backspace` / `Ctrl+W` / `Ctrl+U` | Delete the character, the word, or everything before the cursor |
| `↑` / `↓` (`Ctrl+K` / `Ctrl+J`) | Move selection |
| `PgUp` / `PgDn` | Up / down by as many rows as the list shows |
| `Ctrl+Home` / `Ctrl+End` | First / last result |
```

In `docs/keybindings.md`, replace:

```markdown
  to filter, `↑`/`↓` or `Ctrl+K`/`Ctrl+J` to move, `Enter` to run the pending
  command on the chosen path, `Esc` to abandon. A chosen entry that can't
```

with:

```markdown
  to filter, `↑`/`↓`, `Ctrl+K`/`Ctrl+J` or `Ctrl+P`/`Ctrl+N` to move, `Enter`
  to run the pending command on the chosen path, `Esc` to abandon. The row below
  the list names these keys. A chosen entry that can't
```

In `docs/testing.md`, replace:

```markdown
- **The fuzzy picker's brains.** `HaystackBuf` slug normalization and the
  char→byte highlight map, `char_positions_to_byte_positions`, `refilter`
  (empty query keeps all; substring across stripped slugs; no-hit yields
  no matches; highlight bytes recorded), section grouping in
  `build_display_rows`, and navigation clamping (`move_*`, `page_*`,
  `selected_path`).
```

with:

```markdown
- **The search over the brain directory** (`tui/app_brain/tests/search.rs`). In
  the whole app: a query changed at its start and in the middle, what `Ctrl+U`
  keeps, both ends of the list, pages at several heights, a list with nothing in
  it, a refresh, and the keys named below the window that asks for an entry. How
  names are matched is tested in the toolkit.
```

In `docs/testing.md`, replace:

```markdown
- **The picker's confirm wiring** (`picker/selection.rs`). `open_confirm` /
  `open_delete_confirm` raise the PDF modal on a `.md` selection (no-op
  otherwise) and the Delete modal on any selection; confirming converts a PDF
  in place or trashes and `drop_path`s the entry (the shell stays open), and
  `reload_entries` / `drop_path` keep the query while updating the list.
```

with:

```markdown
- **What the highlighted entry is** (`picker/selection.rs`). Its directory below
  the brain root, and whether it is a markdown file.
```

In `docs/testing.md`, replace:

```markdown
- **Render helpers.** That `entry_line` preserves the full text, coalesces
  a highlighted run into one correctly-colored span, and paints the
  selection background; that headers/empty-states carry the right text.
```

with:

```markdown
- **The rows of the directory tree** (`render/mod.rs`). Every kind of file has
  its own color, a hidden one is dimmed, and the row of the cursor stands out
  from itself.
```

In `docs/testing.md`, replace:

```markdown
cargo test --profile fast-test picker::
```

with:

```markdown
cargo test --profile fast-test search::
```

- [ ] **Step 9: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs
git commit -m "feat: search the brain directory with the toolkit's picker (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: The task list and its filter

**Files:** Create `src/tui/app_brain/tests/task_filter.rs`,
`src/tui/app_brain/tests/task_pages.rs`. Delete
`src/tui/state/tasks/interaction/tests.rs`, `src/tui/tests/keymap_support.rs` and
five files in `src/tui/tests/keymap_sections/`. Change `src/tui/state/tasks.rs`,
`src/tui/state/tasks/`, `src/tasks/render/`, `src/tui/draw/tasks_panel.rs`,
`src/tui/keymap.rs`, `src/tui/keymap/tasks.rs`, `src/tui/handlers/`,
`src/tui/event_loop/`, `src/tui/app_brain/launch.rs`, 7 test files, one guard, 3
files in `docs/`.

- [ ] **Step 1: Write the failing tests**

They run the app. `paging_down_the_tasks_passes_no_row_unseen` reads every
screen on the way down and misses no row of any task.

Create `src/tui/app_brain/tests/task_filter.rs`:

```rust
//! The filter of the task list, in the whole app.

use crossterm::event::KeyModifiers;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::colors::app;
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::tasks::task::{Task, test_task};
use crate::tasks::view::View;

fn named_task(id: &str, name: &str) -> Task {
    let mut task = test_task(id, "not_started");
    name.clone_into(&mut task.name);
    task
}

/// The app with three tasks and the filter open.
fn app_with_filter(temporary: &tempfile::TempDir) -> App {
    let mut app = app(temporary);
    let tasks = vec![
        named_task("T1", "alpha"),
        named_task("T2", "bravo"),
        named_task("T3", "bravado"),
    ];
    app.tasks.replace_rows(tasks, Vec::new());
    app.tasks.set_view(View::All);
    type_keys(&mut app, "/");
    app
}

fn type_keys(app: &mut App, keys: &str) {
    for character in keys.chars() {
        press(app, KeyCode::Char(character), KeyModifiers::NONE);
    }
}

fn highlighted_task(app: &App) -> Option<String> {
    app.tasks.selected_identity().map(|(id, _)| id)
}

/// The rows of a frame, and the column of the cursor when it has one.
fn draw(app: &mut App, width: u16) -> (Vec<String>, Option<u16>) {
    let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, app))
        .unwrap();
    let backend = terminal.backend();
    let column = backend
        .cursor_visible()
        .then(|| backend.cursor_position().x);
    (rows(backend.buffer()), column)
}

#[test]
fn a_filter_can_be_changed_where_its_cursor_is() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_filter(&temporary);
    type_keys(&mut app, "brado");
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    type_keys(&mut app, "va");

    assert_eq!(app.tasks.query_text(), "bravado");
    assert_eq!(highlighted_task(&app).as_deref(), Some("T3"));
    let (rows, column) = draw(&mut app, 100);
    assert_eq!(rows[22].trim_end(), " / bravado   1 of 3 matches");
    assert_eq!(column, Some(3 + 5));
}

#[test]
fn ctrl_u_deletes_up_to_the_cursor_and_never_leaves_the_filter() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_filter(&temporary);
    type_keys(&mut app, "xxbravo");
    for _ in 0..5 {
        press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    }
    press(&mut app, KeyCode::Char('u'), KeyModifiers::CONTROL);
    assert_eq!(app.tasks.query_text(), "bravo");

    press(&mut app, KeyCode::Char('u'), KeyModifiers::CONTROL);
    assert_eq!(app.tasks.query_text(), "bravo");
    assert!(app.tasks.is_searching());
    for _ in 0..5 {
        press(&mut app, KeyCode::Delete, KeyModifiers::NONE);
    }
    press(&mut app, KeyCode::Char('u'), KeyModifiers::CONTROL);
    assert_eq!(app.tasks.query_text(), "");
    assert!(app.tasks.is_searching());
}

#[test]
fn escape_and_ctrl_c_drop_the_filter_and_backspace_leaves_an_empty_one() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_filter(&temporary);
    let is_filtered = |app: &App| app.tasks.is_searching() || !app.tasks.query_text().is_empty();
    for (code, modifiers) in [
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Char('c'), KeyModifiers::CONTROL),
    ] {
        type_keys(&mut app, "alp");
        assert!(!press(&mut app, code, modifiers));
        assert!(!is_filtered(&app), "{code:?}");
        type_keys(&mut app, "/");
    }

    type_keys(&mut app, "a");
    press(&mut app, KeyCode::Backspace, KeyModifiers::NONE);
    assert!(app.tasks.is_searching(), "it deletes first");
    press(&mut app, KeyCode::Backspace, KeyModifiers::NONE);
    assert!(!is_filtered(&app));
}

#[test]
fn home_and_end_stay_with_the_list() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_filter(&temporary);
    press(&mut app, KeyCode::End, KeyModifiers::NONE);
    assert_eq!(highlighted_task(&app).as_deref(), Some("T3"));
    press(&mut app, KeyCode::Home, KeyModifiers::NONE);
    assert_eq!(highlighted_task(&app).as_deref(), Some("T1"));
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    press(&mut app, KeyCode::Char('j'), KeyModifiers::CONTROL);
    assert_eq!(highlighted_task(&app).as_deref(), Some("T3"));
    assert_eq!(app.tasks.query_text(), "");
}

#[test]
fn a_chord_of_the_list_works_while_a_filter_is_typed() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_filter(&temporary);
    type_keys(&mut app, "alpha");
    press(&mut app, KeyCode::Char('d'), KeyModifiers::CONTROL);
    assert!(app.overlay.is_open(), "Ctrl+D asks before it completes");
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    press(&mut app, KeyCode::Enter, KeyModifiers::CONTROL);
    assert!(app.overlay.is_open(), "Ctrl+Enter opens the actions");
    assert_eq!(app.tasks.query_text(), "alpha");
}

#[test]
fn a_long_filter_scrolls_and_the_count_stays() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_filter(&temporary);
    type_keys(&mut app, "a filter that is wider than the terminal is");

    let (rows, column) = draw(&mut app, 40);
    assert!(rows[22].contains("terminal is"), "{:?}", rows[22]);
    assert!(rows[22].contains("0 of 3 matches"), "{:?}", rows[22]);
    assert!(column.unwrap() < 40 - 14);
}
```

Create `src/tui/app_brain/tests/task_pages.rs`:

```rust
//! How the list of tasks is read by pages and by rows when its tasks take more
//! and fewer rows.

use crossterm::event::KeyModifiers;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::colors::app;
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::tasks::task::{Task, test_task};
use crate::tasks::view::View;

const HEIGHT: u16 = 24;

/// A task whose notes are the lines `T01-00`, `T01-01` and so on.
fn task_with_notes(number: usize, num_lines: usize) -> Task {
    let mut task = test_task(&format!("T{number:02}"), "not_started");
    let lines = (0..num_lines).map(|line| format!("T{number:02}-{line:02}"));
    task.notes = lines.collect::<Vec<_>>().join("\n");
    task
}

/// The app with a task for each of `num_lines`, whose notes have that many
/// lines and are shown whole.
fn app_with_notes(temporary: &tempfile::TempDir, num_lines: &[usize]) -> App {
    let mut app = app(temporary);
    let tasks = (1..).zip(num_lines);
    let tasks = tasks
        .map(|(number, num_lines)| task_with_notes(number, *num_lines))
        .collect();
    app.tasks.replace_rows(tasks, Vec::new());
    app.tasks.set_view(View::All);
    for number in 1..=num_lines.len() {
        app.tasks.toggle_notes_for(&format!("T{number:02}"));
    }
    app
}

fn draw(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, HEIGHT)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, app))
        .unwrap();
    rows(terminal.backend().buffer()).join("\n")
}

fn highlighted_task(app: &App) -> String {
    app.tasks.selected_identity().unwrap().0
}

/// Presses `code` until nothing moves, and returns the notes' lines that were
/// on no screen on the way.
fn lines_never_shown(app: &mut App, num_lines: &[usize], code: KeyCode) -> Vec<String> {
    let mut screen = draw(app);
    let mut seen = screen.clone();
    loop {
        press(app, code, KeyModifiers::NONE);
        let next_screen = draw(app);
        if next_screen == screen {
            break;
        }
        screen = next_screen;
        seen.push_str(&screen);
    }
    let all = (1..).zip(num_lines).flat_map(|(number, num_lines)| {
        (0..*num_lines).map(move |line| format!("T{number:02}-{line:02}"))
    });
    all.filter(|line| !seen.contains(line)).collect()
}

/// The fifth is taller than the list.
const HEIGHTS: [usize; 12] = [1, 14, 2, 9, 30, 1, 1, 12, 16, 3, 7, 1];

#[test]
fn paging_down_the_tasks_passes_no_row_unseen() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary, &HEIGHTS);

    let unseen = lines_never_shown(&mut app, &HEIGHTS, KeyCode::PageDown);
    assert_eq!(unseen, [""; 0]);
    assert_eq!(highlighted_task(&app), "T12");
    for _ in 0..HEIGHTS.len() {
        press(&mut app, KeyCode::PageUp, KeyModifiers::NONE);
    }
    assert_eq!(highlighted_task(&app), "T01");
}

#[test]
fn a_task_taller_than_the_list_is_read_to_its_end_before_the_next() {
    let temporary = tempfile::tempdir().unwrap();
    let num_lines = [2, 40, 1];
    let mut app = app_with_notes(&temporary, &num_lines);

    let unseen = lines_never_shown(&mut app, &num_lines, KeyCode::Down);
    assert_eq!(unseen, [""; 0]);
    assert_eq!(highlighted_task(&app), "T03");
}

#[test]
fn a_page_of_short_tasks_is_the_rows_of_the_list() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let tasks = (1..=40).map(|number| test_task(&format!("T{number:02}"), "not_started"));
    app.tasks.replace_rows(tasks.collect(), Vec::new());
    app.tasks.set_view(View::All);
    draw(&mut app);

    // Twenty rows, and a task takes four with the blank one after it.
    press(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
    assert_eq!(highlighted_task(&app), "T06");
    press(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
    assert_eq!(highlighted_task(&app), "T08");
    press(&mut app, KeyCode::Char('d'), KeyModifiers::ALT);
    assert_eq!(highlighted_task(&app), "T10");
    press(&mut app, KeyCode::PageUp, KeyModifiers::NONE);
    assert_eq!(highlighted_task(&app), "T05");
}

#[test]
fn the_highlighted_task_stays_on_the_screen_when_it_gets_smaller() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_notes(&temporary, &HEIGHTS);
    press(&mut app, KeyCode::End, KeyModifiers::NONE);
    for (width, height) in [(80, 24), (40, 12), (24, 9)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| crate::tui::draw::draw(frame, &mut app))
            .unwrap();
        let screen = rows(terminal.backend().buffer()).join("\n");
        assert!(screen.contains("T12"), "{width}x{height}\n{screen}");
    }
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod sync_support;
```

with:

```rust
mod sync_support;
mod task_filter;
mod task_pages;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib -- tests::task_filter tests::task_pages
```

Expected: FAIL, 5 of 10: `a_filter_can_be_changed_where_its_cursor_is`,
`ctrl_u_deletes_up_to_the_cursor_and_never_leaves_the_filter`,
`a_long_filter_scrolls_and_the_count_stays`,
`paging_down_the_tasks_passes_no_row_unseen` and
`a_task_taller_than_the_list_is_read_to_its_end_before_the_next`.

- [ ] **Step 3: Keep the list and the filter in the state**

In `src/tui/state/tasks.rs`, replace:

```rust
use std::ops::Range;

use avandar_tui_kit::widgets::command::VimGrammar;
use avandar_tui_kit::widgets::style::{Theme, line_to_portable};
```

with:

```rust

use avandar_tui_kit::widgets::command::VimGrammar;
use avandar_tui_kit::widgets::pick::{BlockItem, BlockListState, FilterState};
use avandar_tui_kit::widgets::style::Theme;
```

In `src/tui/state/tasks.rs`, replace:

```rust
use crate::tasks::render::{build_body_lines_with_ranges, header_lines, no_matches_lines};
```

with:

```rust
use crate::tasks::render::{create_task_items, header_lines, no_matches_lines};
```

In `src/tui/state/tasks.rs`, replace:

```rust
pub(crate) use links::TaskLinksPlan;
```

with:

```rust
pub(crate) use links::TaskLinksPlan;

/// The width the rows are wrapped to until the list was drawn once.
const WIDTH_BEFORE_DRAWING: u16 = 80;
```

In `src/tui/state/tasks.rs`, replace:

```rust
    query: String,
    in_search: bool,
```

with:

```rust
    filter: FilterState,
```

In `src/tui/state/tasks.rs`, replace:

```rust
    task_line_ranges: Vec<Range<usize>>,
    selected_task: Option<usize>,
    /// Keeps a count until the movement it belongs to.
    movement: VimGrammar,
    body_lines: Vec<Line<'static>>,
    visual_row_offsets: Vec<u16>,
    scroll: u16,
    last_inner_height: u16,
    last_content_rows: u16,
```

with:

```rust
    /// Keeps a count until the movement it belongs to.
    movement: VimGrammar,
    /// The items of `list` before their lines are wrapped.
    body: Vec<BlockItem>,
    /// The highlighted task, and which rows are on the screen.
    list: BlockListState,
    /// The cells a row of `list` has.
    list_width: u16,
```

In `src/tui/state/tasks.rs`, delete:

```rust
        let query = initial_search.unwrap_or_default();
        let in_search = !query.is_empty();
```

In `src/tui/state/tasks.rs`, replace:

```rust
            query,
            in_search,
```

with:

```rust
            filter: create_filter(initial_search.as_deref()),
```

In `src/tui/state/tasks.rs`, replace:

```rust
            task_line_ranges: Vec::new(),
            selected_task: None,
            movement: create_task_movement(),
            body_lines: Vec::new(),
            visual_row_offsets: vec![0],
            scroll: 0,
            last_inner_height: 1,
            last_content_rows: 1,
```

with:

```rust
            movement: create_task_movement(),
            body: Vec::new(),
            list: BlockListState::default(),
            list_width: WIDTH_BEFORE_DRAWING,
```

In `src/tui/state/tasks.rs`, replace:

```rust
        self.selected_task
            .and_then(|index| self.visible_tasks.get(index))
```

with:

```rust
        self.visible_tasks.get(self.highlighted_position()?)
```

In `src/tui/state/tasks.rs`, replace:

```rust
        &self.query
```

with:

```rust
        self.filter.query()
```

In `src/tui/state/tasks.rs`, replace:

```rust
        self.in_search
    }

    pub(crate) fn enter_search(&mut self) {
        self.in_search = true;
    }

    pub(crate) fn leave_search(&mut self) {
        self.in_search = false;
    }

    pub(crate) fn query_is_empty(&self) -> bool {
        self.query.is_empty()
```

with:

```rust
        self.filter.is_typing()
    }

    pub(crate) const fn enter_search(&mut self) {
        self.filter.start();
```

In `src/tui/state/tasks.rs`, replace:

```rust
        !self.query.is_empty() || self.assignment_filter.is_some()
```

with:

```rust
        !self.filter.query().is_empty() || self.assignment_filter.is_some()
```

In `src/tui/state/tasks.rs`, replace:

```rust
        self.query.clear();
        self.in_search = false;
```

with:

```rust
        self.filter.clear();
```

In `src/tui/state/tasks.rs`, replace:

```rust
        self.selected_task = Some(0);
```

with:

```rust
        self.list.scroll_to_start();
```

In `src/tui/state/tasks.rs`, replace:

```rust
    fn rebuild_body(&mut self) {
        let prior_id = self.selected_task().map(|task| task.id.clone());
        let prior_index = self.selected_task;
        let prior_scroll = self.scroll;
        let visible = filter_tasks(
            &self.base_tasks,
            &self.query,
            self.assignment_filter.as_ref(),
            &self.matcher,
        )
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();

        if visible.is_empty() && self.has_active_filter() {
            let description = self.assignment_filter.as_ref().map_or_else(
                || self.query.clone(),
                |user_id| {
                    if self.query.is_empty() {
                        format!("assigned to {user_id}")
                    } else {
                        format!("{} assigned to {user_id}", self.query)
                    }
                },
            );
            self.body_lines = no_matches_lines(&self.row_theme, &description);
            self.task_line_ranges.clear();
            self.visible_tasks.clear();
            self.selected_task = None;
            self.scroll = 0;
            return;
        }

        let full_notes = self.full_notes;
        let expanded_notes = &self.expanded_notes;
        let (lines, ranges) = build_body_lines_with_ranges(
            &self.row_theme,
            &visible,
            self.today,
            self.assignment.mode().show_in_detail,
            &self.tag_styles,
            |task| full_notes || expanded_notes.contains(&task.id),
        );
        self.body_lines = lines.iter().map(line_to_portable).collect();
        self.task_line_ranges = ranges;
        self.visible_tasks = visible;
        self.selected_task = if self.visible_tasks.is_empty() {
            None
        } else {
            let reconciled = prior_id.as_deref().and_then(|id| {
                self.visible_tasks
                    .iter()
                    .position(|task| task.id == id)
            });
            Some(
                reconciled.unwrap_or_else(|| {
                    prior_index
                        .unwrap_or(0)
                        .min(self.visible_tasks.len() - 1)
                }),
            )
        };
        let max_scroll = self
            .body_lines
            .len()
            .saturating_sub(usize::from(self.last_inner_height));
        self.scroll = prior_scroll.min(u16::try_from(max_scroll).unwrap_or(u16::MAX));
        self.ensure_selected_visible();
    }
```

with:

```rust
    /// Shows the tasks the filters leave. The highlighted one stays while it is
    /// among them, and otherwise the highlight keeps its place in the list.
    fn rebuild_body(&mut self) {
        let highlighted = self.selected_task().map(|task| task.id.clone());
        let assigned_to = self.assignment_filter.as_ref();
        let query = self.filter.query();
        let visible = filter_tasks(&self.base_tasks, query, assigned_to, &self.matcher);
        self.visible_tasks = visible.into_iter().cloned().collect();
        self.body = if self.visible_tasks.is_empty() && self.has_active_filter() {
            vec![BlockItem {
                lines: no_matches_lines(&self.row_theme, &self.describe_filters()),
                is_selectable: false,
            }]
        } else {
            create_task_items(
                &self.row_theme,
                &self.visible_tasks,
                self.today,
                self.assignment.mode().show_in_detail,
                &self.tag_styles,
                |task| self.full_notes || self.expanded_notes.contains(&task.id),
            )
        };
        self.wrap_body();
        let mut tasks = self.visible_tasks.iter();
        let position = highlighted.and_then(|id| tasks.position(|task| task.id == id));
        if let Some(position) = position {
            self.highlight_task(position);
        }
    }

    fn describe_filters(&self) -> String {
        let query = self.filter.query();
        match &self.assignment_filter {
            None => query.to_owned(),
            Some(user_id) if query.is_empty() => format!("assigned to {user_id}"),
            Some(user_id) => format!("{query} assigned to {user_id}"),
        }
    }
}

/// The filter a view opens with. One given on the command line can be changed at
/// once.
fn create_filter(initial_search: Option<&str>) -> FilterState {
    let mut filter = FilterState::new();
    if let Some(query) = initial_search.filter(|query| !query.is_empty()) {
        filter.start();
        let _ = filter.handle_paste(query);
    }
    filter
```

In `src/tui/state/tasks/interaction.rs`, replace:

```rust
use std::ops::Range;

use avandar_tui_kit::widgets::command::{KeyChord, Motion, VimOutcome};
use crossterm::event::KeyEvent;
use ratatui::layout::Rect;
```

with:

```rust
use avandar_tui_kit::widgets::command::{KeyChord, Motion, VimOutcome};
use avandar_tui_kit::widgets::pick::{BlockItem, FilterOutcome};
use avandar_tui_kit::widgets::style::{Theme, wrap_line};
use crossterm::event::KeyEvent;
use ratatui::widgets::Widget;
```

In `src/tui/state/tasks/interaction.rs`, replace:

```rust
    #[cfg(test)]
    pub(crate) const fn scroll_offset(&self) -> u16 {
        self.scroll
    }

    pub(crate) const fn max_scroll(&self) -> u16 {
        self.last_content_rows
            .saturating_sub(self.last_inner_height)
    }

    pub(crate) fn append_query(&mut self, character: char) {
        self.query.push(character);
        self.rebuild_body();
    }

    pub(crate) fn clear_query(&mut self) {
        if !self.query.is_empty() {
            self.query.clear();
            self.rebuild_body();
        }
    }

    pub(crate) fn pop_query(&mut self) {
        if self.query.pop().is_some() {
            self.rebuild_body();
```

with:

```rust
    /// Types into the filter, or moves the highlight with a key that does so
    /// while the filter stays open.
    pub(crate) fn type_into_filter(&mut self, key: &KeyEvent) {
        let outcome = self.filter.handle_key(key);
        self.follow_filter(outcome);
    }

    pub(crate) fn paste_into_filter(&mut self, text: &str) {
        let outcome = self.filter.handle_paste(text);
        self.follow_filter(outcome);
    }

    fn follow_filter(&mut self, outcome: FilterOutcome) {
        match outcome {
            FilterOutcome::Edited | FilterOutcome::Dropped => self.rebuild_body(),
            FilterOutcome::Moved(motion) => self.move_highlight(motion),
            _ => {}
```

In `src/tui/state/tasks/interaction.rs`, replace:

```rust
        self.query.clear();
```

with:

```rust
        self.filter.clear();
```

In `src/tui/state/tasks/interaction.rs`, delete:

```rust
    pub(crate) fn select_next(&mut self, amount: usize) {
        let Some(selected) = self.selected_task else {
            return;
        };
        if self.visible_tasks.is_empty() {
            return;
        }
        self.set_selected(
            selected
                .saturating_add(amount)
                .min(self.visible_tasks.len() - 1),
        );
    }

    pub(crate) fn select_prev(&mut self, amount: usize) {
        let Some(selected) = self.selected_task else {
            return;
        };
        self.set_selected(selected.saturating_sub(amount));
    }

    pub(crate) fn select_first(&mut self) {
        self.set_selected(0);
    }

    pub(crate) fn select_last(&mut self) {
        if !self.visible_tasks.is_empty() {
            self.set_selected(self.visible_tasks.len() - 1);
        }
    }

    pub(crate) fn tasks_per_page(&self) -> usize {
        (usize::from(self.last_inner_height.max(1)) / 4).max(1)
    }

```

In `src/tui/state/tasks/interaction.rs`, replace:

```rust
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
```

with:

```rust
    /// Moves by tasks, and by rows inside a task that is taller than the list. A
    /// number past the last task goes to the last.
    pub(crate) fn move_highlight(&mut self, motion: Motion) {
        if let Motion::Numbered(number) = motion {
            let position = usize::from(number).saturating_sub(1);
            self.highlight_task(position.min(self.visible_tasks.len().saturating_sub(1)));
        } else {
            let _ = self.list.apply(motion);
```

In `src/tui/state/tasks/interaction.rs`, replace:

```rust
    pub(crate) fn update_body_layout(&mut self, inner_height: u16, heights: &[u16]) {
        self.last_inner_height = inner_height;
        self.visual_row_offsets = visual_row_offsets(heights);
        self.last_content_rows = self.visual_row_offsets.last().copied().unwrap_or(0);
        self.ensure_selected_visible();
        self.clamp_scroll();
    }

    pub(crate) fn selection_band_rect(&self, content_area: Rect) -> Option<Rect> {
        let selected = self.selected_task?;
        let range = self.task_line_ranges.get(selected)?;
        let visible = visual_range(&self.visual_row_offsets, range.clone());
        let bottom = self.scroll.saturating_add(content_area.height);
        if visible.end <= self.scroll || visible.start >= bottom {
            return None;
        }
        let visible_start = visible.start.max(self.scroll);
        let visible_end = visible.end.min(bottom);
        let height = visible_end.saturating_sub(visible_start);
        (height > 0).then_some(Rect {
            x: content_area.x,
            y: content_area.y + (visible_start - self.scroll),
            width: content_area.width,
            height,
        })
    }

    fn set_selected(&mut self, index: usize) {
        if self.visible_tasks.is_empty() {
            self.selected_task = None;
            return;
        }
        let selected = index.min(self.visible_tasks.len() - 1);
        if Some(selected) != self.selected_task {
            self.selected_task = Some(selected);
            self.ensure_selected_visible();
        }
    }

    pub(super) fn ensure_selected_visible(&mut self) {
        let Some(selected) = self.selected_task else {
            return;
        };
        let Some(range) = self.task_line_ranges.get(selected) else {
            return;
        };
        let visible = visual_range(&self.visual_row_offsets, range.clone());
        let inner_height = self.last_inner_height.max(1);
        if visible.start < self.scroll {
            self.scroll = visible.start;
        } else if visible.end > self.scroll.saturating_add(inner_height) {
            self.scroll = visible.end.saturating_sub(inner_height);
        }
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.min(self.max_scroll());
    }
}

fn visual_row_offsets(heights: &[u16]) -> Vec<u16> {
    let mut total = 0_u16;
    let mut offsets = Vec::with_capacity(heights.len() + 1);
    offsets.push(0);
    for height in heights {
        total = total.saturating_add(*height);
        offsets.push(total);
    }
    offsets
}

fn visual_range(offsets: &[u16], logical: Range<usize>) -> Range<u16> {
    if offsets.is_empty() {
        return 0..0;
    }
    let last = offsets.len() - 1;
    offsets[logical.start.min(last)]..offsets[logical.end.min(last)]
}

#[cfg(test)]
mod tests;
```

with:

```rust
    /// The list of tasks for an area as wide as `width`.
    pub(crate) fn create_list_widget<'a>(
        &'a mut self,
        width: u16,
        theme: &'a Theme,
    ) -> impl Widget + 'a {
        if width != self.list_width {
            self.list_width = width;
            self.wrap_body();
        }
        self.list.to_widget_mut(theme)
    }

    /// Wraps every row to the width of the list. The highlight stays.
    pub(super) fn wrap_body(&mut self) {
        let width = self.list_width.max(1);
        let items = self.body.iter().map(|item| BlockItem {
            lines: item
                .lines
                .iter()
                .flat_map(|line| wrap_line(line, width))
                .collect(),
            is_selectable: item.is_selectable,
        });
        self.list.replace_items(items.collect());
    }

    /// The highlighted task among the visible ones.
    pub(super) fn highlighted_position(&self) -> Option<usize> {
        // Each task has a blank row before it, which is an item too.
        Some(self.list.highlighted_row()? / 2)
    }

    /// Highlights a visible task. The one that is highlighted already stays
    /// scrolled as it is.
    pub(super) fn highlight_task(&mut self, position: usize) {
        if self.highlighted_position() != Some(position) {
            self.list.highlight_row(2 * position + 1);
        }
    }
}
```

Delete `src/tui/state/tasks/interaction/tests.rs`.

In `src/tui/state/tasks/mutation.rs`, replace:

```rust
            self.selected_task = Some(index);
            self.ensure_selected_visible();
```

with:

```rust
            self.highlight_task(index);
```

In `src/tui/state/tasks/panel.rs`, replace:

```rust
use ratatui::text::Line;
```

with:

```rust
use avandar_tui_kit::widgets::pick::FilterState;
use ratatui::text::Line;
```

In `src/tui/state/tasks/panel.rs`, replace:

```rust
    pub(crate) fn shows_search(&self) -> bool {
        self.state.in_search || !self.state.query.is_empty()
    }

    pub(crate) const fn is_searching(&self) -> bool {
        self.state.in_search
    }

    pub(crate) fn query(&self) -> &'a str {
        &self.state.query
```

with:

```rust
    /// The filter by text, when it is being typed or was kept.
    pub(crate) fn text_filter(&self) -> Option<&'a FilterState> {
        let filter = &self.state.filter;
        (filter.is_typing() || !filter.query().is_empty()).then_some(filter)
```

In `src/tui/state/tasks/panel.rs`, replace:

```rust
    pub(crate) fn content(&self) -> impl ExactSizeIterator<Item = &'a Line<'static>> {
        self.state.body_lines.iter()
    }

    pub(crate) const fn scroll(&self) -> u16 {
        self.state.scroll
    }

    pub(crate) const fn max_scroll(&self) -> u16 {
        self.state.max_scroll()
```

with:

```rust
    /// The first row of the list on the screen, and the last that can be first.
    pub(crate) fn scroll_position(&self) -> (usize, usize) {
        let list = &self.state.list;
        let end = list
            .num_rows()
            .saturating_sub(usize::from(list.page_rows()));
        (list.first_row(), end)
```

In `src/tui/state/tasks/tests.rs`, replace:

```rust
use chrono::NaiveDate;
use clap::Parser;
```

with:

```rust
use avandar_tui_kit::widgets::command::Motion;
use chrono::NaiveDate;
use clap::Parser;
use ratatui::layout::Size;
```

In `src/tui/state/tasks/tests.rs`, replace:

```rust
    state.append_query('b');
```

with:

```rust
    state.enter_search();
    state.paste_into_filter("b");
```

In `src/tui/state/tasks/tests.rs`, replace:

```rust
    state.clear_query();
```

with:

```rust
    state.clear_active_filters();
```

In `src/tui/state/tasks/tests.rs`, replace:

```rust
fn notes_body_layout_and_scrolling_remain_one_pure_state_transition() {
    let mut state = state();
    let collapsed_lines = state.panel_model().content().len();
```

with:

```rust
fn expanded_notes_take_rows_and_the_highlighted_task_is_in_view() {
    let mut state = state();
    let num_collapsed_rows = state.list.num_rows();
```

In `src/tui/state/tasks/tests.rs`, replace:

```rust
    assert!(state.panel_model().content().len() > collapsed_lines);

    state.select_next(1);
    let line_heights = vec![1; state.panel_model().content().len()];
    state.update_body_layout(1, &line_heights);

    assert_eq!(
        state.selected_task().map(|task| task.id.as_str()),
        Some("T2")
    );
    assert!(state.scroll_offset() > 0);
    assert!(state.max_scroll() >= state.scroll_offset());
```

with:

```rust
    assert!(state.list.num_rows() > num_collapsed_rows);

    state.list.record_size(Size::new(80, 3));
    state.move_highlight(Motion::End);
    state.list.record_size(Size::new(80, 3));
    assert_eq!(state.selected_task().unwrap().id, "T2");
    assert!(state.panel_model().scroll_position().0 > 0);
```

In `src/tui/state/tasks/tests.rs`, replace:

```rust
    assert!(
        state
            .panel_model()
            .content()
            .any(|line| line.to_string().contains("Beta follow-up"))
    );
```

with:

```rust
    assert!(state.visible_tasks.iter().any(|task| task.id == "T2"));
```

In `src/tui/state/tasks/tests.rs`, delete:

```rust
fn panel_model_streams_render_content_without_exposing_the_owned_collection() {
    let state = state();
    let panel = state.panel_model();

    let content = panel.content().map(ToString::to_string).collect::<Vec<_>>();
    assert!(content.iter().any(|line| line.contains("Alpha plan")));
    assert_eq!(panel.visible_count(), 2);
}

#[test]
```

In `src/tui/state/tasks/tests.rs`, replace:

```rust
    );
    state.select_next(1);
```

with:

```rust
    );
    state.move_highlight(Motion::Down(1));
```

In `src/tui/app_brain/launch.rs`, replace:

```rust
//! Main-panel controller construction, session authorization, and semantic turns.
```

with:

```rust
//! Main-panel controller construction, session authorization, and semantic turns.

use avandar_tui_kit::widgets::command::Motion;
```

In `src/tui/app_brain/launch.rs`, replace:

```rust
                    let step = (self.tasks.tasks_per_page() / 2).max(1);
                    if up {
                        self.tasks.select_prev(step);
                    } else {
                        self.tasks.select_next(step);
                    }
```

with:

```rust
                    self.tasks.move_highlight(if up {
                        Motion::HalfPageUp(1)
                    } else {
                        Motion::HalfPageDown(1)
                    });
```

- [ ] **Step 4: Draw them**

A task gives its rows, and the list decides which are on the screen.

In `src/tasks/render/card.rs`, replace:

```rust
//! [`build_body_lines_with_ranges`] stitches a list of cards into the body
//! plus the per-task line ranges the tasks shell highlights.

use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
//! [`create_task_items`] makes the items of the list from them.

use avandar_tui_kit::widgets::pick::BlockItem;
use avandar_tui_kit::widgets::style::{Role, Theme, line_to_portable};
```

In `src/tasks/render/card.rs`, replace:

```rust
    // duplicate of the header marker).
    lines.push(Line::from(""));
```

with:

```rust
    // duplicate of the header marker).
```

In `src/tasks/render/card.rs`, replace:

```rust
/// Body lines + the line-range each task occupies (excluding the trailing
/// blank separator).
///
/// The tasks shell uses the ranges for task-level selection highlighting and
/// scroll-into-view. Returns `(lines, empty)` when there are no tasks and the
/// caller already supplied an empty-state body.
#[must_use]
pub fn build_body_lines_with_ranges(
```

with:

```rust
/// The items of the list of tasks, each line as long as it is: every task, with
/// a blank row before it and one after the last. Only a task can be highlighted.
#[must_use]
pub fn create_task_items(
```

In `src/tasks/render/card.rs`, replace:

```rust
) -> (Vec<Line<'static>>, Vec<std::ops::Range<usize>>) {
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(tasks.len() * 5 + 1);
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::with_capacity(tasks.len());
    lines.push(Line::from(""));
    for task in tasks {
        let start = lines.len();
        let task_l = task_lines(
```

with:

```rust
) -> Vec<BlockItem> {
    let blank_row = || BlockItem {
        lines: vec![Line::default()],
        is_selectable: false,
    };
    let mut items = vec![blank_row()];
    for task in tasks {
        let has_all_notes = is_expanded(task);
        let lines = task_lines(
```

In `src/tasks/render/card.rs`, replace:

```rust
            is_expanded(task),
```

with:

```rust
            has_all_notes,
```

In `src/tasks/render/card.rs`, replace:

```rust
        let task_count = task_l.len();
        lines.extend(task_l);
        // Each task ends with a blank separator we want to exclude from the
        // highlight band — only the content rows light up.
        ranges.push(start..start + task_count.saturating_sub(1));
    }
    (lines, ranges)
```

with:

```rust
        items.push(BlockItem {
            lines: lines.iter().map(line_to_portable).collect(),
            is_selectable: true,
        });
        items.push(blank_row());
    }
    items
```

In `src/tasks/render/chrome.rs`, delete:

```rust
/// The live search input line shown above the footer.
///
/// Shown while search mode is active (or while a filter is set). The terminal
/// cursor is positioned over the trailing space externally via
/// `Frame::set_cursor_position`.
#[must_use]
pub fn search_bar_line(theme: &Theme, query: &str, matches: usize, total: usize) -> Line<'static> {
    Line::from(vec![
        Span::raw(" "),
        Span::styled("/", theme.style(Role::Heading)),
        Span::raw(" "),
        Span::styled(
            query.to_owned(),
            theme.style(Role::Value).add_modifier(Modifier::BOLD),
        ),
        Span::raw("   "),
        very_dim(theme, format!("{matches} of {total} matches")),
    ])
}

```

In `src/tasks/render/mod.rs`, replace:

```rust
pub use card::build_body_lines_with_ranges;
pub(crate) use chrome::{header_lines, no_matches_lines, search_bar_line};
```

with:

```rust
pub use card::create_task_items;
pub(crate) use chrome::{header_lines, no_matches_lines};
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
//! Rendering the tasks main-view panel: header, bordered body with the
//! wrapped task list, selection-highlight band + fg-brighten pass, scrollbar,
//! the `/` search bar, and the footer (flash / search hint / compact bar).

```

with:

```rust
//! The view of the tasks: its header, the list with its scrollbar, the filter by
//! text, and the last row with a message or the keys.

use avandar_tui_kit::widgets::pick::FilterState;
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    layout::{Constraint, Direction, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap},
```

with:

```rust
    layout::{Constraint, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
```

In `src/tui/draw/tasks_panel.rs`, delete:

```rust
use crate::tasks::render::search_bar_line;
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    let (mut header, show_search, panel_lines) = {
        let panel = tasks.panel_model();
        (
            tasks_header_lines(
                theme,
                panel.title(),
                panel.assignment_users(),
                panel.assignment_filter(),
            ),
            panel.shows_search(),
            panel.content().cloned().collect::<Vec<_>>(),
        )
    };
    let header_h = tasks_header_height(header.len());
    let search_h: u16 = u16::from(show_search);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_h),
            Constraint::Min(1),
            Constraint::Length(search_h),
            Constraint::Length(1),
        ])
        .split(area);

    // Header. When the brain panel is open and has focus, fade the whole
    // title line (TASKS · view title · count) so the dim title + dim top
    // border together signal "tasks is not the active panel" — Alt+H
    // restores both to color. Mirrors the brain panel title, which grays
    // when it loses focus.
```

with:

```rust
    let panel = tasks.panel_model();
    let header = tasks_header_lines(
        theme,
        panel.title(),
        panel.assignment_users(),
        panel.assignment_filter(),
    );
    let has_filter = panel.text_filter().is_some();
    let [header_area, list_area, filter_area, status_area] = Layout::vertical([
        Constraint::Length(tasks_header_height(header.len())),
        Constraint::Min(1),
        Constraint::Length(u16::from(has_filter)),
        Constraint::Length(1),
    ])
    .areas(area);

    draw_header(f, theme, header, context, header_area);
    draw_list(f, theme, tasks, context, list_area);
    let panel = tasks.panel_model();
    if let Some(filter) = panel.text_filter() {
        let count = (panel.visible_count(), panel.unfiltered_count());
        draw_filter(f, theme, filter, count, context.focused, filter_area);
    }

    let hint = if tasks.is_searching() {
        filter_footer_line(theme, status_area.width)
    } else {
        tasks_footer_line(
            theme,
            status_area.width,
            tasks.panel_model().pending_count(),
        )
    };
    let status = create_status_line(
        theme,
        context.flash,
        context.sync_status,
        context.persistent_warning,
        hint,
    );
    f.render_widget(status.to_widget(theme), status_area);
}

/// Draws the title. While the agent beside it has the keyboard the title is
/// faint, like the title of an agent's panel without it.
fn draw_header(
    f: &mut Frame,
    theme: &Theme,
    mut header: Vec<Line<'static>>,
    context: &TasksPanelContext<'_>,
    area: Rect,
) {
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    f.render_widget(Paragraph::new(header), chunks[0]);

    // Body block. When the right panel is visible AND tasks has focus,
    // we color the top hairline purple so the user can tell where
    // input is going — mirrors the cyan / green top border on the
    // brain panel. With no split there's no ambiguity, so we keep the
    // unobtrusive dim hairline.
    let border = if context.split_pane_open && context.focused {
        // Lifted, so the focused tasks border pops as much as the brain
        // panel's.
```

with:

```rust
    f.render_widget(Paragraph::new(header), area);
}

/// Draws the tasks below a line that stands out while they have the keyboard and
/// an agent is beside them. Without one there is nothing to tell apart.
fn draw_list(
    f: &mut Frame,
    theme: &Theme,
    tasks: &mut TasksState,
    context: &TasksPanelContext<'_>,
    area: Rect,
) {
    let border = if context.split_pane_open && context.focused {
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    let body_area = chunks[1];
    let block = Block::default().borders(Borders::TOP).border_style(border);
    let inner = block.inner(body_area);
    f.render_widget(block, body_area);

    // Reserve 1 column for the scrollbar.
    let content_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width.saturating_sub(1),
        height: inner.height,
    };
    // Measure how each logical line wraps at the current content width and
    // build the logical→visual row table. The body Paragraph wraps each
    // line independently (newlines reset wrapping), so per-line `line_count`
    // matches the rows it ultimately paints. Recomputed every frame because
    // the width changes whenever the brain panel splits the screen.
    let wrap_width = content_area.width.max(1);
    let heights: Vec<u16> = panel_lines
        .iter()
        .map(|line| {
            let measured = Paragraph::new(line.clone())
                .wrap(Wrap { trim: false })
                .line_count(wrap_width);
            u16::try_from(measured).unwrap_or(u16::MAX).max(1)
        })
        .collect();
    tasks.update_body_layout(content_area.height, &heights);

    // Paint the selection-highlight band BEFORE rendering the body so the
    // body's spans (no `bg` set) layer on top of it. `Cell::set_style`
    // patches rather than overwrites, so the bg survives where the
    // spans don't override it.
    let band = tasks.selection_band_rect(content_area);
    if let Some(band) = band {
        f.render_widget(Block::default().style(theme.style(Role::Selected)), band);
    }

    let panel = tasks.panel_model();
    let body = Paragraph::new(panel_lines)
        .wrap(Wrap { trim: false })
        .scroll((panel.scroll(), 0));
    f.render_widget(body, content_area);

    // Second pass: brighten the fg of every cell inside the selection band
    // so the text on the highlighted row reads warmer than its neighbors.
    // Done AFTER body render so we mutate the final span colors directly.
    if let Some(band) = band {
        brighten_band_text(f, theme, band);
    }

    // Scrollbar
    let max_offset = usize::from(panel.max_scroll());
    let mut scroll_state = ScrollbarState::new(max_offset).position(usize::from(panel.scroll()));
    let scrollbar =
        Scrollbar::new(ScrollbarOrientation::VerticalRight).style(theme.style(Role::Faint));
    let scrollbar_area = Rect {
        x: body_area.x,
        y: body_area.y + 1,
        width: body_area.width,
        height: body_area.height.saturating_sub(1),
    };
    f.render_stateful_widget(scrollbar, scrollbar_area, &mut scroll_state);

    // Search bar (only when search-mode active or filter is set).
    if search_h > 0 {
        let bar_area = chunks[2];
        let bar = search_bar_line(
            theme,
            panel.query(),
            panel.visible_count(),
            panel.unfiltered_count(),
        );
        f.render_widget(Paragraph::new(bar), bar_area);

        // Only show the tasks-panel cursor when the tasks panel has focus;
        // when the brain panel is focused, the cursor belongs over there.
        if panel.is_searching() && context.focused {
            // Cursor goes after " / " (3 cols) + the query glyphs.
            let prefix: u16 = 3;
            let query_width = u16::try_from(cell_width(panel.query())).unwrap_or(u16::MAX);
            let max_x = bar_area.x + bar_area.width.saturating_sub(1);
            let cx = bar_area
                .x
                .saturating_add(prefix)
                .saturating_add(query_width)
                .min(max_x);
            f.set_cursor_position((cx, bar_area.y));
        }
    }

    let hint = if panel.is_searching() {
        filter_footer_line(theme, chunks[3].width)
    } else {
        tasks_footer_line(theme, chunks[3].width, panel.pending_count())
    };
    let status = create_status_line(
        theme,
        context.flash,
        context.sync_status,
        context.persistent_warning,
        hint,
    );
    f.render_widget(status.to_widget(theme), chunks[3]);
}

/// Move the text in `band` away from the background, cell by cell. Called
/// after the body Paragraph has written its span colors, so that every cell
/// keeps the hue it ended up with.
fn brighten_band_text(f: &mut Frame, theme: &Theme, band: Rect) {
    let buf = f.buffer_mut();
    for y in band.y..band.y.saturating_add(band.height) {
        for x in band.x..band.x.saturating_add(band.width) {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_fg(lifted_color(theme, cell.fg));
            }
        }
```

with:

```rust
    let block = Block::default().borders(Borders::TOP).border_style(border);
    let inner = block.inner(area);
    f.render_widget(block, area);

    // The last column is the scrollbar's.
    let [rows, _] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
    f.render_widget(tasks.create_list_widget(rows.width, theme), rows);
    lift_highlighted_text(f, theme, rows);

    let (first_row, last_first_row) = tasks.panel_model().scroll_position();
    let mut scrollbar_state = ScrollbarState::new(last_first_row).position(first_row);
    let scrollbar =
        Scrollbar::new(ScrollbarOrientation::VerticalRight).style(theme.style(Role::Faint));
    f.render_stateful_widget(scrollbar, inner, &mut scrollbar_state);
}

/// Moves the text on the band away from the background, cell by cell, so that
/// the highlighted task reads warmer than its neighbors and every word keeps its
/// hue.
fn lift_highlighted_text(f: &mut Frame, theme: &Theme, area: Rect) {
    let Some(band) = theme.style(Role::Selected).bg else {
        return;
    };
    let buffer = f.buffer_mut();
    for position in area.intersection(buffer.area).positions() {
        let cell = &mut buffer[position];
        if cell.bg == band {
            cell.set_fg(lifted_color(theme, cell.fg));
        }
    }
}

/// Draws the filter by text, and after it how many tasks it leaves of how many.
/// A long filter scrolls, so that both can be read.
fn draw_filter(
    f: &mut Frame,
    theme: &Theme,
    filter: &FilterState,
    (num_visible, num_tasks): (usize, usize),
    has_keyboard: bool,
    area: Rect,
) {
    const PROMPT: &str = " / ";
    let count = format!("   {num_visible} of {num_tasks} matches ");
    let count_width = u16::try_from(cell_width(&count)).unwrap_or(u16::MAX);
    let field = Rect {
        width: area.width.saturating_sub(count_width),
        ..area
    };
    let mut line = filter.to_line(PROMPT, field.width, theme);
    line.push_span(Span::styled(count, theme.style(Role::Faint)));
    f.render_widget(line, area);
    if let Some(cursor) = filter.cursor_position(PROMPT, field)
        && has_keyboard
    {
        f.set_cursor_position(cursor);
```

- [ ] **Step 5: Give them keys and pastes**

In `src/tui/keymap.rs`, replace:

```rust
pub(crate) use tasks::{TaskKey, create_task_movement, find_task_key};
```

with:

```rust
pub(crate) use tasks::{TaskKey, create_task_movement, find_task_key, find_task_key_in_filter};
```

In `src/tui/keymap.rs`, delete:

```rust
/// In search mode, a Ctrl-modified chord isn't text input — it's a
/// shortcut. Forward it to the normal-mode handler so users can fire
/// task-specific actions (e.g. Ctrl+D → mark complete, Ctrl+Enter → open
/// the task actions modal) without first exiting `/`. Ctrl+Enter matters
/// here because bare Enter exits search instead of opening actions. The
/// palette chord (Ctrl+P) is intercepted upstream in the
/// event loop, so it opens regardless. The two exceptions kept here are
/// Ctrl+C (quit) and Ctrl+U (clear query), which retain their
/// readline-style search-specific bindings.
pub(crate) fn search_delegates_ctrl_chord(code: KeyCode, ctrl: bool) -> bool {
    ctrl && !matches!(code, KeyCode::Char('c' | 'u'))
}

/// In search mode, the chords that abandon the active filter: leave `/`
/// and clear the query. Esc has always done this; Ctrl+C now does too. It
/// used to quit the whole shell, which surprised users who hit it to back
/// out of a search rather than exit the app.
pub(crate) fn search_key_abandons_filter(code: KeyCode, ctrl: bool) -> bool {
    matches!(code, KeyCode::Esc) || (ctrl && matches!(code, KeyCode::Char('c')))
}

/// In search mode, the query-editing chords that double as an exit when
/// there's nothing left to edit: pressing them on an empty query leaves `/`
/// instead of being a no-op. Backspace has always done this; Ctrl+U now
/// mirrors it so a second Ctrl+U (after clearing) backs out of search.
pub(crate) fn search_edit_key_exits_when_empty(code: KeyCode, ctrl: bool) -> bool {
    matches!(code, KeyCode::Backspace) || (ctrl && matches!(code, KeyCode::Char('u')))
}

```

In `src/tui/keymap/tasks.rs`, replace:

```rust

/// The movements in the list, with vim's counts in front of them. A single `g`
```

with:

```rust

/// What `key` does in the list while a filter is typed. A chord with Ctrl keeps
/// its use there, except Ctrl+C, which closes the filter.
pub(crate) fn find_task_key_in_filter(key: &KeyEvent) -> Option<TaskKey> {
    let is_chord = key.modifiers.contains(KeyModifiers::CONTROL);
    let is_for_list = is_chord && !KeyChord::ctrl('c').matches(key);
    is_for_list.then(|| find_task_key(key)).flatten()
}

/// The movements in the list, with vim's counts in front of them. A single `g`
```

In `src/tui/handlers/input.rs`, replace:

```rust

use crossterm::event::{KeyCode, KeyEvent};
```

with:

```rust

use avandar_tui_kit::widgets::command::Motion;
use crossterm::event::{KeyCode, KeyEvent};
```

In `src/tui/handlers/input.rs`, replace:

```rust
/// Number of tasks a single wheel notch moves the selection in the tasks
/// panel, and the rows it scrolls the brain panel's history. Kept modest so
/// trackpad inertia (many events) stays controllable.
const WHEEL_TASKS: usize = 1;
```

with:

```rust
/// Number of steps a single wheel notch moves the selection in the tasks
/// panel, and the rows it scrolls the brain panel's history. Kept modest so
/// trackpad inertia (many events) stays controllable.
const WHEEL_TASKS: u16 = 1;
```

In `src/tui/handlers/input.rs`, replace:

```rust
                if up {
                    app.tasks.select_prev(WHEEL_TASKS);
                } else {
                    app.tasks.select_next(WHEEL_TASKS);
                }
```

with:

```rust
                app.tasks.move_highlight(if up {
                    Motion::Up(WHEEL_TASKS)
                } else {
                    Motion::Down(WHEEL_TASKS)
                });
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent};
```

with:

```rust
use crossterm::event::KeyEvent;
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
use crate::tui::keymap::{
    TaskKey, find_task_key, search_delegates_ctrl_chord, search_edit_key_exits_when_empty,
    search_key_abandons_filter,
};
```

with:

```rust
use crate::tui::keymap::{TaskKey, find_task_key, find_task_key_in_filter};
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
pub(crate) fn handle_search_key(
    tasks: &mut TasksState,
    code: KeyCode,
    ctrl: bool,
) -> TaskSearchEffect {
    if search_delegates_ctrl_chord(code, ctrl) {
        return TaskSearchEffect::DelegateNormal;
    }
    // Esc and Ctrl+C both back out of `/`: leave search mode and drop the
    // filter. Ctrl+C used to quit the whole shell here — it now mirrors Esc.
    if search_key_abandons_filter(code, ctrl) {
        tasks.leave_search();
        tasks.clear_query();
        return TaskSearchEffect::None;
    }
    // Backspace and Ctrl+U edit the query, but on an empty query they back
    // out of search instead (a second Ctrl+U after clearing leaves `/`).
    if search_edit_key_exits_when_empty(code, ctrl) && tasks.query_is_empty() {
        tasks.leave_search();
        return TaskSearchEffect::None;
    }
    match code {
        KeyCode::Enter => tasks.leave_search(),
        KeyCode::Backspace => tasks.pop_query(),
        KeyCode::Char('u') if ctrl => tasks.clear_query(),
        KeyCode::Char(c) if !ctrl => tasks.append_query(c),

        // Arrow keys move the selection (j / k are typed into the query
        // since this is text input). Useful when narrowing the list and
        // picking a result for a palette action.
        KeyCode::Down => tasks.select_next(1),
        KeyCode::Up => tasks.select_prev(1),
        KeyCode::PageDown => tasks.select_next(tasks.tasks_per_page().max(1)),
        KeyCode::PageUp => tasks.select_prev(tasks.tasks_per_page().max(1)),
        KeyCode::Home => tasks.select_first(),
        KeyCode::End => tasks.select_last(),

        _ => {}
    }
```

with:

```rust
/// Types into the filter, unless `key` is a chord of the list.
pub(crate) fn handle_search_key(tasks: &mut TasksState, key: &KeyEvent) -> TaskSearchEffect {
    if find_task_key_in_filter(key).is_some() {
        return TaskSearchEffect::DelegateNormal;
    }
    tasks.type_into_filter(key);
```

In `src/tui/event_loop/run.rs`, replace:

```rust
                || handle_search_key(&mut app.tasks, k.code, ctrl)
                    == TaskSearchEffect::DelegateNormal
```

with:

```rust
                || handle_search_key(&mut app.tasks, k) == TaskSearchEffect::DelegateNormal
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
use crate::tui::handlers::{
    AgentInput, handle_brain_input, handle_search_key, handle_session_tab_input,
};
```

with:

```rust
use crate::tui::handlers::{AgentInput, handle_brain_input, handle_session_tab_input};
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        Some(input) => type_text(app, input, text),
```

with:

```rust
        Some(TextTarget::TaskSearch) => app.tasks.paste_into_filter(text),
        Some(TextTarget::Modal(has_lines)) => type_text(app, has_lines, text),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
/// Types `text` into an input of brain's own, past every shortcut.
fn type_text(app: &mut App, input: TextTarget, text: &str) {
    for key in text_to_keys(text, input == TextTarget::Modal(true)) {
        match input {
            TextTarget::TaskSearch => {
                let _ = handle_search_key(&mut app.tasks, key.code, false);
            }
            TextTarget::Modal(_)
            | TextTarget::PickerFilter
            | TextTarget::BrainSearch
            | TextTarget::MainAgent
            | TextTarget::SessionAgent => {
                route_modal_key(app, &key, false);
            }
        }
```

with:

```rust
/// Types `text` into the input of the open modal, past every shortcut.
fn type_text(app: &mut App, has_lines: bool, text: &str) {
    for key in text_to_keys(text, has_lines) {
        route_modal_key(app, &key, false);
```

- [ ] **Step 6: Follow in the tests**

The deleted files called a filter that only the tests had. The new tests press
the same keys in the app.

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
    search_delegates_ctrl_chord,
```

with:

```rust
    find_task_key_in_filter,
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    search_delegates_ctrl_chord(key.code, has_ctrl)
        .then(|| run_in_tasks(key))
        .flatten()
```

with:

```rust
    find_task_key_in_filter(key).and_then(|_| run_in_tasks(key))
```

In `src/tui/app_brain/tests/colors.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust

use avandar_tui_kit::widgets::command::Motion;
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/app_brain/tests/colors.rs`, replace:

```rust
    app.tasks.select_last();
```

with:

```rust
    app.tasks.move_highlight(Motion::End);
```

In `src/tui/app_brain/tests/motions.rs`, replace:

```rust
    let half_page = (app.tasks.tasks_per_page() / 2).max(1);

    type_keys(&mut app, "3d");
    assert_eq!(highlighted_task(&app), format!("T{:02}", 1 + 3 * half_page));
    type_keys(&mut app, "2u");
    assert_eq!(highlighted_task(&app), format!("T{:02}", 1 + half_page));
```

with:

```rust

    // Twenty rows, and a task takes four with the blank one after it.
    type_keys(&mut app, "3d");
    assert_eq!(highlighted_task(&app), "T08");
    type_keys(&mut app, "2u");
    assert_eq!(highlighted_task(&app), "T03");
    type_keys(&mut app, "2");
    press(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
    assert_eq!(highlighted_task(&app), "T13");
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
```

with:

```rust

use avandar_tui_kit::widgets::command::Motion;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    app.tasks.select_next(1);
```

with:

```rust
    app.tasks.move_highlight(Motion::Down(1));
```

In `src/tui/app_brain/tests/width.rs`, replace:

```rust
    "日本"
        .chars()
        .for_each(|character| app.tasks.append_query(character));
```

with:

```rust
    app.tasks.paste_into_filter("日本");
```

In `src/tui/tests/keymap.rs`, replace:

```rust
include!("keymap_support.rs");

include!("keymap_sections/search_command_delegation.rs");
include!("keymap_sections/search_exit_controls.rs");
include!("keymap_sections/search_input.rs");
include!("keymap_sections/empty_search.rs");
include!("keymap_sections/task_removal_confirmation.rs");
```

with:

```rust
//! What confirms that a task is removed.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::tui::keymap::confirms_task_removal;

#[test]
fn delete_confirmation_requires_a_plain_d_press() {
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

Delete `src/tui/tests/keymap_sections/empty_search.rs`.

Delete `src/tui/tests/keymap_sections/search_command_delegation.rs`.

Delete `src/tui/tests/keymap_sections/search_exit_controls.rs`.

Delete `src/tui/tests/keymap_sections/search_input.rs`.

Delete `src/tui/tests/keymap_sections/task_removal_confirmation.rs`.

Delete `src/tui/tests/keymap_support.rs`.

In `tests/tui_state_aggregates_architecture/encapsulation.rs`, replace:

```rust
        compact_signature(function_signature(&task_state_source, "content")),
        "fncontent(&self)->implExactSizeIterator<Item=&'aLine<'static>>"
```

with:

```rust
        compact_signature(function_signature(&task_state_source, "text_filter")),
        "fntext_filter(&self)->Option<&'aFilterState>"
```

In `tests/tui_state_aggregates_architecture/encapsulation.rs`, replace:

```rust
        "body_lines",
```

with:

```rust
        "body",
        "list",
```

In `tests/tui_state_aggregates_architecture/encapsulation.rs`, replace:

```rust
        "fnhandle_search_key(tasks:&mutTasksState,code:KeyCode,ctrl:bool)->TaskSearchEffect"
```

with:

```rust
        "fnhandle_search_key(tasks:&mutTasksState,key:&KeyEvent)->TaskSearchEffect"
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, delete:

```rust
    "append_query",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, delete:

```rust
    "clear_query",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "leave_search",
    "links_plan_for",
    "max_scroll",
```

with:

```rust
    "links_plan_for",
    "move_highlight",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "pop_query",
    "query_is_empty",
    "query_text",
    "replace_rows",
    "scroll_offset",
    "select_first",
    "select_last",
    "select_next",
    "select_prev",
```

with:

```rust
    "paste_into_filter",
    "query_text",
    "replace_rows",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, delete:

```rust
    "selection_band_rect",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "tasks_per_page",
    "toggle_notes",
    "toggle_notes_for",
    "update_body_layout",
```

with:

```rust
    "create_list_widget",
    "toggle_notes",
    "toggle_notes_for",
    "type_into_filter",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "query",
    "in_search",
```

with:

```rust
    "filter",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "task_line_ranges",
    "selected_task",
    "movement",
    "body_lines",
    "visual_row_offsets",
    "scroll",
    "last_inner_height",
    "last_content_rows",
```

with:

```rust
    "movement",
    "body",
    "list",
    "list_width",
```

- [ ] **Step 7: Watch them pass**

```sh
cargo test --profile fast-test --lib -- tests::task_filter tests::task_pages tests::motions tests::colors tests::width panel_geometry state::tasks keymap shortcuts tasks::render paste
cargo test --profile fast-test --test tui_state_aggregates_architecture
```

Expected: PASS.

- [ ] **Step 8: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
  the grammar and applies its motions.
```

with:

```markdown
  the grammar and applies its motions. `find_task_key_in_filter` says which
  chords keep their use while a filter is typed.
```

In `docs/architecture.md`, replace:

```markdown
filtering, selection, notes expansion, rendered body lines, and viewport
layout. `ShellState` owns the active main view, panel focus and side, the brain
```

with:

```markdown
filtering, selection, and notes expansion. The filter's text and cursor are the
toolkit's `FilterState`. The rendered body is a list of items for the toolkit's
`BlockListState`, which knows the highlighted task and the first row on the
screen: a task is one item of as many rows as it takes at the panel's width.
`ShellState` owns the active main view, panel focus and side, the brain
```

In `docs/keybindings.md`, replace:

```markdown
| `d` / `u` (`Ctrl+U`) | Half-page down / up. With a count that many half-pages |
| `PgDn` / `PgUp` | Full page down / up. With a count that many pages |
```

with:

```markdown
| `d` / `u` (`Ctrl+U`) | Down / up by half of the rows the list shows. With a count that many times |
| `PgDn` / `PgUp` | Down / up by the rows the list shows. With a count that many times. A task taller than the list is read to its end before the next one |
```

In `docs/keybindings.md`, replace:

```markdown
| Key | Action |
| --- | --- |
| printable char | Append to the query |
| `Backspace` | Delete (empty query → exit search) |
| `Ctrl+U` | Clear the query (empty query → exit search) |
```

with:

```markdown
The filter is a text field with the terminal's cursor in it. `/` with a filter
that was kept goes on at its end.

| Key | Action |
| --- | --- |
| printable char, paste | Goes in at the cursor |
| `←` / `→` | Move the cursor in the text |
| `Backspace` / `Ctrl+W` | Delete the character / the word before the cursor (`Backspace` in an empty filter → exit search) |
| `Ctrl+U` | Delete everything before the cursor. In an empty filter it does nothing |
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | Move in the list |
```

In `docs/testing.md`, replace:

```markdown
  out of shell output (a function-wrapper body, ignoring terminal noise).
```

with:

```markdown
  out of shell output (a function-wrapper body, ignoring terminal noise).
- **The filter and the pages of the list of tasks**
  (`tui/app_brain/tests/task_filter.rs` and `task_pages.rs`). In the whole app: a
  filter changed in the middle and longer than the panel, what `Ctrl+U` and
  `Backspace` do in an empty one, chords that keep their use, and pages counted
  in rows: none passes a row unseen, and a task taller than the panel is read to
  its end.
```

In `docs/testing.md`, replace:

```markdown
  logical-day rematerialization, selection, notes expansion, body rebuilding,
  wrapped-row layout, and scroll
  clamping. Standalone `ShellState` tests cover construction, main-view and
```

with:

```markdown
  logical-day rematerialization, selection, notes expansion, and body
  rebuilding. Standalone `ShellState` tests cover construction, main-view and
```

- [ ] **Step 9: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src tests docs
git commit -m "feat: page the tasks by what the screen shows (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: The short lists

**Files:** Create `src/tui/keymap/lists.rs`, `src/tui/short_lists.rs`,
`src/tui/log_lists.rs`, `src/tui/draw/short_lists.rs`,
`src/tui/handlers/short_lists.rs`, `src/tui/app_brain/tests/short_lists.rs`,
`src/tui/app_brain/tests/log_search.rs`. Delete `src/tui/draw_assignee.rs`,
`src/tui/draw_modals/session_close.rs`, `src/tui/draw_modals/session_rename.rs`.
Change `src/tui/modal_state.rs`, `src/tui/modals.rs`, `src/tui/overlay/mod.rs`,
`src/tui/handlers/`, `src/tui/draw/`, `src/tui/draw_modals/`,
`src/tui/event_loop/`, `src/tui/app_actions/`, 4 test files, 4 files in `docs/`.

- [ ] **Step 1: Write the failing tests**

Create `src/tui/app_brain/tests/short_lists.rs`:

```rust
//! The windows with a short list: links, assignees, sessions and log files.

use avandar_tui_kit::widgets::style::Role;
use crossterm::event::{Event, KeyEvent, KeyEventKind, KeyModifiers};

use super::colors::{app, cell_of, frame};
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::logging::{ProcessRole, SessionLogFile};
use crate::manual_session::ManualSessionName;
use crate::render::theme::create_dark_theme;
use crate::tasks::task::AssignmentUser;
use crate::tui::action::GlobalAction;
use crate::tui::event_loop::update_application;
use crate::tui::modal_state::{AssigneeFilterState, FlashKind, LogCopyStatus, LogPathModalState};
use crate::tui::overlay::Overlay;
use crate::users::UserId;

fn type_keys(app: &mut App, keys: &str) {
    for character in keys.chars() {
        press(app, KeyCode::Char(character), KeyModifiers::NONE);
    }
}

/// What the highlighted row of the open window says, after the marker.
fn highlighted(app: &mut App) -> String {
    let rows = rows(&frame(app));
    let row = rows.iter().find_map(|row| row.split_once("› "));
    let text = row.and_then(|(_, text)| text.split("│").next());
    text.unwrap_or_default().trim_end().to_owned()
}

fn is_open(app: &App) -> bool {
    app.overlay.is_open()
}

/// The app with `T1` highlighted, which has `num_links` links, and its links
/// shown.
fn app_with_links(temporary: &tempfile::TempDir, num_links: usize) -> App {
    let mut app = app(temporary);
    let mut task = crate::tasks::task::test_task("T1", "in_progress");
    let links: Vec<String> = (1..=num_links).map(link).collect();
    task.notes = links.join(" ");
    app.tasks.replace_rows(vec![task], Vec::new());
    press(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(matches!(app.overlay.modal(), Some(Overlay::LinkPicker(_))));
    app
}

fn link(number: usize) -> String {
    format!("https://example.com/{number}")
}

fn opened(app: &App) -> Option<&str> {
    match app.status.flash() {
        Some(FlashKind::Info(text)) => text.strip_prefix("✓ opened "),
        _ => None,
    }
}

#[test]
fn letters_end_keys_and_page_keys_move_in_a_short_list() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_links(&temporary, 40);
    let numbers_after: Vec<(KeyCode, usize)> = vec![
        (KeyCode::Char('j'), 2),
        (KeyCode::Down, 3),
        (KeyCode::Char('k'), 2),
        (KeyCode::Up, 1),
        (KeyCode::Char('G'), 40),
        (KeyCode::Char('g'), 1),
        (KeyCode::End, 40),
        (KeyCode::Home, 1),
    ];
    for (key, number) in numbers_after {
        press(&mut app, key, KeyModifiers::NONE);
        let row = highlighted(&mut app);
        assert!(row.ends_with(&link(number)), "after {key:?}: {row}");
    }
    let shown = rows(&frame(&mut app));
    let num_shown = shown
        .iter()
        .filter(|row| row.contains("example.com"))
        .count();
    press(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
    let row = highlighted(&mut app);
    assert!(row.ends_with(&link(num_shown + 1)), "a page: {row}");
    press(&mut app, KeyCode::PageUp, KeyModifiers::NONE);
    press(&mut app, KeyCode::Char('j'), KeyModifiers::CONTROL);
    assert!(highlighted(&mut app).ends_with(&link(2)));
    assert!(is_open(&app));
}

#[test]
fn only_enter_and_a_digit_open_a_link_and_only_esc_and_ctrl_c_close() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_links(&temporary, 3);
    type_keys(&mut app, " ldha");
    for key in [KeyCode::Right, KeyCode::Left, KeyCode::Backspace] {
        press(&mut app, key, KeyModifiers::NONE);
    }
    type_keys(&mut app, "40");
    assert!(is_open(&app));
    assert_eq!(opened(&app), None);
    assert!(highlighted(&mut app).ends_with(&link(1)));

    // A held key is no second answer.
    let mut held = KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE);
    held.kind = KeyEventKind::Repeat;
    update_application(&mut app, &Event::Key(held));
    assert!(is_open(&app));

    type_keys(&mut app, "2");
    assert_eq!(opened(&app), Some(link(2).as_str()));
    assert!(!is_open(&app));

    press(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(!is_open(&app));
}

#[test]
fn a_link_that_is_cut_on_the_screen_opens_whole() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let long = format!("https://example.com/{}", "long/".repeat(30));
    let mut task = crate::tasks::task::test_task("T1", "in_progress");
    task.notes = format!("{long} {}", link(2));
    app.tasks.replace_rows(vec![task], Vec::new());
    press(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);

    let row = highlighted(&mut app);
    assert!(row.starts_with("1. https://example.com/long/"), "{row}");
    assert!(row.ends_with('…'), "{row}");
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(opened(&app), Some(long.as_str()));
}

#[test]
fn a_digit_applies_an_assignee_and_a_number_past_the_end_nothing() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let alex = UserId::parse("alex").unwrap();
    let users = [AssignmentUser {
        id: alex.clone(),
        name: "Alex".to_owned(),
    }];
    let open = |app: &mut App| {
        let state = AssigneeFilterState::new(&users, app.tasks.assignment_snapshot().filter);
        drop(app.overlay.open(Overlay::AssigneeFilter(state)));
    };

    open(&mut app);
    type_keys(&mut app, "3 d");
    assert!(is_open(&app));
    type_keys(&mut app, "2");
    assert!(!is_open(&app));
    assert_eq!(app.tasks.assignment_snapshot().filter, Some(&alex));

    // It opens at the one that is set.
    open(&mut app);
    assert_eq!(highlighted(&mut app), "2. Alex (alex)");
    type_keys(&mut app, "k");
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.tasks.assignment_snapshot().filter, None);
}

fn app_with_sessions(temporary: &tempfile::TempDir) -> App {
    let mut app = app(temporary);
    for title in ["Atlas", "Beacon"] {
        app.brain
            .replace_manual_transport(TransportRecording::default().transport());
        app.start_manual_session(ManualSessionName::parse(title, &[]).unwrap());
    }
    app
}

#[test]
fn a_digit_closes_and_renames_no_session() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_sessions(&temporary);
    app.execute_global_action(GlobalAction::CloseSession);
    assert_eq!(highlighted(&mut app), "2. Beacon", "the active one");
    type_keys(&mut app, "1 d");
    assert!(is_open(&app));
    assert_eq!(highlighted(&mut app), "2. Beacon");
    assert_eq!(app.brain.tab_titles(), ["Atlas", "Beacon"]);

    type_keys(&mut app, "g");
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(app.brain.tab_titles(), ["Beacon"]);

    app.execute_global_action(GlobalAction::RenameSession);
    type_keys(&mut app, "1");
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::SessionRenamePicker(_))
    ));
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::ManualSessionRename(_))
    ));
}

/// The app with these files of this run on the screen. The first is current.
fn app_with_log_files(temporary: &tempfile::TempDir, names: &[&str]) -> App {
    let mut app = app(temporary);
    let started_at = chrono::Local::now();
    let files = names
        .iter()
        .map(|name| SessionLogFile {
            path: PathBuf::from("/logs").join(name),
            role: ProcessRole::Tui,
            workspace: "brain".to_owned(),
            started_at,
            ended_at: None,
            is_current: *name == names[0],
        })
        .collect();
    let status = LogCopyStatus::Copied {
        detail: "a test".to_owned(),
    };
    let state = LogPathModalState::new(files, status);
    drop(app.overlay.open(Overlay::LogPath(state)));
    app
}

#[test]
fn a_digit_only_highlights_a_log_file_and_both_its_rows_have_the_band() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_log_files(&temporary, &["one.log", "two.log", "three.log"]);
    type_keys(&mut app, "3 d9");
    assert!(is_open(&app));
    assert!(highlighted(&mut app).starts_with("3. "));

    app.set_theme(create_dark_theme());
    let buffer = frame(&mut app);
    let band = app.shell.theme().style(Role::Selected).bg.unwrap();
    assert_eq!(cell_of(&buffer, "3. ").bg, band);
    assert_eq!(cell_of(&buffer, "/logs/three.log").bg, band);
    assert_ne!(cell_of(&buffer, "/logs/two.log").bg, band);

    press(&mut app, KeyCode::PageUp, KeyModifiers::NONE);
    assert!(highlighted(&mut app).starts_with("1. "));
    type_keys(&mut app, "q");
    assert!(!is_open(&app));
}

#[test]
fn a_single_log_file_is_a_highlighted_row_and_none_leave_an_empty_list() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_log_files(&temporary, &["one.log"]);
    app.set_theme(create_dark_theme());
    assert!(highlighted(&mut app).starts_with("1. "));
    let band = app.shell.theme().style(Role::Selected).bg.unwrap();
    assert_eq!(cell_of(&frame(&mut app), "/logs/one.log").bg, band);

    let mut empty = app_with_log_files(&tempfile::tempdir().unwrap(), &[]);
    assert_eq!(highlighted(&mut empty), "");
    type_keys(&mut empty, "cov1");
    assert!(is_open(&empty), "there is nothing to act on");
}
```

Create `src/tui/app_brain/tests/log_search.rs`:

```rust
//! The search over the log files, in the whole app.

use crossterm::event::KeyModifiers;

use super::colors::{app, frame};
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::logging::ProcessRole;
use crate::logging::index::LogFileEntry;
use crate::tui::modal_state::LogSearchState;
use crate::tui::overlay::Overlay;

/// The app with `num_logs` files in the search, `run-00.log` first. Every
/// second one is of the server, and the first is of today.
fn app_with_logs(temporary: &tempfile::TempDir, num_logs: usize) -> App {
    let mut app = app(temporary);
    let now = chrono::Local::now();
    let entries = (0..num_logs)
        .map(|number| {
            let days = chrono::Days::new(u64::try_from(number).unwrap() * 2);
            let started_at = now.checked_sub_days(days).unwrap();
            LogFileEntry {
                path: PathBuf::from(format!("/logs/run-{number:02}.log")),
                date: started_at.date_naive(),
                started_at,
                ended_at: Some(started_at),
                active: false,
                role: if number % 2 == 0 {
                    ProcessRole::Tui
                } else {
                    ProcessRole::Server
                },
                workspace: "brain".to_owned(),
                pid: None,
                size_bytes: 2048,
            }
        })
        .collect();
    let state = LogSearchState::new(entries);
    drop(app.overlay.open(Overlay::LogSearch(state)));
    app
}

fn type_keys(app: &mut App, keys: &str) {
    for character in keys.chars() {
        press(app, KeyCode::Char(character), KeyModifiers::NONE);
    }
}

fn search(app: &App) -> &LogSearchState {
    match app.overlay.modal() {
        Some(Overlay::LogSearch(state)) => state,
        _ => panic!("the search is closed"),
    }
}

/// The number in the name of the highlighted file.
fn highlighted(app: &App) -> usize {
    let path = search(app).selected_path().expect("a highlighted file");
    let name = path.file_stem().unwrap().to_string_lossy();
    name.trim_start_matches("run-").parse().unwrap()
}

#[test]
fn the_query_can_be_changed_in_the_middle_and_takes_digits() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_logs(&temporary, 20);
    type_keys(&mut app, "rn-1");
    for _ in 0..3 {
        press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    }
    type_keys(&mut app, "u");
    assert_eq!(search(&app).query(), "run-1");
    assert_eq!(highlighted(&app), 10);

    // What is behind the cursor stays.
    press(&mut app, KeyCode::Char('u'), KeyModifiers::CONTROL);
    assert_eq!(search(&app).query(), "n-1");
}

#[test]
fn an_empty_query_stays_open_and_a_changed_one_starts_at_the_first_file() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_logs(&temporary, 20);
    press(&mut app, KeyCode::Backspace, KeyModifiers::NONE);
    press(&mut app, KeyCode::Char('u'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::End, KeyModifiers::NONE);
    assert_eq!(highlighted(&app), 19);
    type_keys(&mut app, "server");
    assert_eq!(highlighted(&app), 1);
    press(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL);
    type_keys(&mut app, "today");
    assert_eq!(highlighted(&app), 0);
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    assert_eq!(highlighted(&app), 0, "the only one of today");
}

#[test]
fn a_page_is_the_files_on_the_screen() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_logs(&temporary, 40);
    let shown = rows(&frame(&mut app));
    let num_shown = shown.iter().filter(|row| row.contains("2.0")).count();
    assert!(num_shown > 10, "{shown:#?}");
    press(&mut app, KeyCode::PageDown, KeyModifiers::NONE);
    assert_eq!(highlighted(&app), num_shown);

    let shown = rows(&frame(&mut app)).join("\n");
    let path = format!("/logs/run-{num_shown:02}.log");
    assert!(shown.contains(&path), "the path is below the list: {shown}");
    press(&mut app, KeyCode::Home, KeyModifiers::NONE);
    assert_eq!(highlighted(&app), 0);
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod lifecycle;
```

with:

```rust
mod lifecycle;
mod log_search;
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod share;
```

with:

```rust
mod share;
mod short_lists;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib -- tests::short_lists tests::log_search
```

Expected: FAIL, all 10.

- [ ] **Step 3: Say which keys work in a short list**

Create `src/tui/keymap/lists.rs`:

```rust
//! The keys of a window with a short list.

use avandar_tui_kit::widgets::command::{KeyChord, Motion, MotionTable};
use crossterm::event::KeyCode;

/// The keys that move, and Enter, which chooses. No other key answers and none
/// goes back: a stray letter must not open a link or close a session.
pub(crate) fn create_list_keys() -> MotionTable<Motion> {
    let moves = [
        (KeyCode::Up, 'k', Motion::Up(1)),
        (KeyCode::Down, 'j', Motion::Down(1)),
        (KeyCode::Home, 'g', Motion::Start),
        (KeyCode::End, 'G', Motion::End),
    ];
    let chords = moves.into_iter().flat_map(|(code, letter, motion)| {
        [KeyChord::plain(code), KeyChord::character(letter)].map(|chord| (chord, motion))
    });
    let others = [
        (KeyChord::ctrl('k'), Motion::Up(1)),
        (KeyChord::ctrl('j'), Motion::Down(1)),
        (KeyChord::plain(KeyCode::PageUp), Motion::PageUp(1)),
        (KeyChord::plain(KeyCode::PageDown), Motion::PageDown(1)),
        (KeyChord::plain(KeyCode::Enter), Motion::Open),
    ];
    with_answers_once(MotionTable::new(chords.chain(others)))
}

/// The same, and the digits 1 to 9 for the rows with these numbers.
pub(crate) fn create_numbered_list_keys() -> MotionTable<Motion> {
    let digits = ('1'..='9')
        .zip(1..)
        .map(|(digit, number)| (KeyChord::character(digit), Motion::Numbered(number)));
    with_answers_once(create_list_keys().with_bindings(digits))
}

/// A held key moves again and again, and answers once.
fn with_answers_once(keys: MotionTable<Motion>) -> MotionTable<Motion> {
    keys.with_press_only(|motion| matches!(motion, Motion::Open | Motion::Numbered(_)))
}
```

In `src/tui/keymap.rs`, replace:

```rust
//! of tasks. The helpers here are for one view or one dialog.

```

with:

```rust
//! of tasks, and [`lists`] those of a window with a short list. The helpers
//! here are for one view or one dialog.

mod lists;
```

In `src/tui/keymap.rs`, replace:

```rust

pub(crate) use shell::{KeyContext, KeyOwner, ShellKey, find_key_owner, find_shell_key};
```

with:

```rust

pub(crate) use lists::{create_list_keys, create_numbered_list_keys};
pub(crate) use shell::{KeyContext, KeyOwner, ShellKey, find_key_owner, find_shell_key};
```

- [ ] **Step 4: Make their rows and states**

The links and the assignees have numbers that answer. A session keeps the number
of its tab and a file has two rows, so these are block lists.

Create `src/tui/short_lists.rs`:

```rust
//! The windows with a short list of links, assignees or sessions: their rows,
//! and what a key does in them.
//!
//! The look and the movements are the toolkit's, as in the command palette. What
//! answers is brain's: see [`create_list_keys`].

use avandar_tui_kit::widgets::command::{ListSettings, Motion, MotionTable};
use avandar_tui_kit::widgets::pick::{BlockItem, BlockListState, QuickPickRow, QuickPickState};
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

use super::keymap::{create_list_keys, create_numbered_list_keys};
use super::links::Link;
use super::modal_state::{
    AssigneeFilterState, LinkPickerState, SessionClosePickerState, SessionRenamePickerState,
};
use super::model::SessionTabId;
use super::state::{CloseTarget, SessionCloseEntry, SessionRenameEntry};
use crate::tasks::task::AssignmentUser;
use crate::users::UserId;

impl LinkPickerState {
    pub(crate) fn new(task_id: String, links: Vec<Link>) -> Self {
        let num_rows = links.len();
        let rows = links.into_iter().map(|link| {
            let label = if link.label == link.url {
                link.label
            } else {
                format!("{}  {}", link.label, link.url)
            };
            to_row(link.url, label)
        });
        let hint = "↑↓ navigate  1-9 or Enter open  Esc close";
        let settings = create_settings(create_numbered_list_keys(), hint).with_numbers(true);
        let list = QuickPickState::new("Which link do you want to open?", rows.collect());
        Self {
            task_id,
            num_rows,
            list: list.with_settings(settings),
        }
    }

    pub(crate) fn title(&self) -> String {
        format!("Open link · {}", self.task_id)
    }
}

impl AssigneeFilterState {
    /// Opens at `current`, and at everybody when nobody is chosen.
    pub(crate) fn new(users: &[AssignmentUser], current: Option<&UserId>) -> Self {
        let everybody = to_row(None, "All assignees".to_owned());
        let members = users.iter().map(|user| {
            let label = format!("{} ({})", user.name, user.id);
            to_row(Some(user.id.clone()), label)
        });
        let rows: Vec<_> = std::iter::once(everybody).chain(members).collect();
        let num_rows = rows.len();
        let hint = "↑↓ navigate  1-9 or Enter apply  Esc close";
        let settings = create_settings(create_numbered_list_keys(), hint).with_numbers(true);
        let list = QuickPickState::new("Choose a portable workspace member", rows);
        let mut list = list.with_settings(settings);
        if let Some(row) = users.iter().position(|user| Some(&user.id) == current) {
            list.highlight_row(row + 1);
        }
        Self { num_rows, list }
    }
}

impl SessionRenamePickerState {
    pub(crate) fn new(rows: Vec<SessionRenameEntry>) -> Self {
        let hint = "↑↓ navigate  Enter rename  Esc cancel";
        let settings = create_settings(create_list_keys(), hint).with_numbers(true);
        let list = create_block_list(rows.len(), settings);
        Self { rows, list }
    }

    /// The session that can be renamed and is highlighted, with its name.
    pub(crate) fn selected_session(&self) -> Option<(SessionTabId, &str)> {
        let row = self.rows.get(self.list.highlighted_row()?)?;
        let id = row.id.filter(|_| row.renameable)?;
        Some((id, &row.title))
    }

    pub(super) fn create_items(&self, theme: &Theme) -> Vec<BlockItem> {
        let to_line = |row: &SessionRenameEntry| {
            if row.renameable {
                return Line::styled(row.title.clone(), theme.style(Role::Value));
            }
            let struck = theme.style(Role::Muted).add_modifier(Modifier::CROSSED_OUT);
            Line::from(vec![
                Span::styled(row.title.clone(), struck),
                Span::styled("  [not renameable]", theme.style(Role::Warning)),
            ])
        };
        let lines = self.rows.iter().map(to_line);
        lines.map(|line| to_item(vec![line])).collect()
    }
}

impl SessionClosePickerState {
    /// Opens at the session on the screen.
    pub(crate) fn new(rows: Vec<SessionCloseEntry>, active: Option<CloseTarget>) -> Self {
        let hint = "↑↓ navigate  Enter close  Esc cancel";
        let settings = create_settings(create_list_keys(), hint);
        let mut list = create_block_list(rows.len(), settings);
        if let Some(row) = rows
            .iter()
            .position(|row| Some(&row.target) == active.as_ref())
        {
            list.highlight_row(row);
        }
        Self { rows, list }
    }

    /// The session Enter closes.
    pub(crate) fn selected_target(&self) -> Option<CloseTarget> {
        let row = self.list.highlighted_row()?;
        self.rows.get(row).map(|row| row.target)
    }

    /// The rows for the list. A session has the number it has in the panel, and
    /// one that still waits for its place has none.
    pub(super) fn create_items(&self, theme: &Theme) -> Vec<BlockItem> {
        let to_line = |row: &SessionCloseEntry| {
            let number = row
                .slot
                .map_or_else(String::new, |slot| format!("{slot}. "));
            let title = format!("{number}{}", row.title);
            let mut spans = vec![Span::styled(title, theme.style(Role::Value))];
            if let Some(warning) = row.warning {
                let warning = format!("  {warning}");
                spans.push(Span::styled(warning, theme.style(Role::Warning)));
            }
            Line::from(spans)
        };
        let lines = self.rows.iter().map(to_line);
        lines.map(|line| to_item(vec![line])).collect()
    }
}

/// A list of `num_items` whose text is not in it yet. Drawing puts it in, which
/// knows the theme and the width.
pub(super) fn create_block_list(num_items: usize, settings: ListSettings) -> BlockListState {
    BlockListState::new(create_blank_items(num_items)).with_settings(settings)
}

pub(super) fn create_blank_items(num_items: usize) -> Vec<BlockItem> {
    vec![to_item(vec![Line::default()]); num_items]
}

/// Rows that are highlighted together.
pub(super) const fn to_item(lines: Vec<Line<'static>>) -> BlockItem {
    BlockItem {
        lines,
        is_selectable: true,
    }
}

pub(super) fn create_settings(keys: MotionTable<Motion>, hint: &str) -> ListSettings {
    ListSettings::new(keys).with_hint(hint)
}

const fn to_row<V>(value: V, label: String) -> QuickPickRow<V> {
    QuickPickRow {
        value,
        label,
        refusal: None,
    }
}
```

Create `src/tui/log_lists.rs`:

```rust
//! The two windows with log files: those of this run, and the search over all of
//! them. How a file is found is `logging::index`'s.

use std::path::Path;

use avandar_tui_kit::widgets::command::ListSettings;
use avandar_tui_kit::widgets::pick::{FilterOutcome, FilterState};
use crossterm::event::KeyEvent;

use super::keymap::{create_list_keys, create_numbered_list_keys};
use super::modal_state::{LogCopyStatus, LogPathModalState, LogSearchState};
use super::short_lists::{create_blank_items, create_block_list, create_settings};
use crate::logging::SessionLogFile;
use crate::logging::index::{LogFileEntry, matches_query};

impl LogPathModalState {
    pub(crate) fn new(mut files: Vec<SessionLogFile>, copy_status: LogCopyStatus) -> Self {
        files.sort_by(|left, right| {
            right
                .is_current
                .cmp(&left.is_current)
                .then_with(|| right.started_at.cmp(&left.started_at))
        });
        let hint = "↑↓ navigate  Enter or c copy  o open  v view  Esc close";
        let settings = create_settings(create_numbered_list_keys(), hint).with_numbers(true);
        let list = create_block_list(files.len(), settings);
        Self {
            files,
            list,
            copy_status,
            feedback: None,
        }
    }

    pub(crate) fn selected_path(&self) -> Option<&Path> {
        let file = self.files.get(self.list.highlighted_row()?)?;
        Some(&file.path)
    }
}

impl LogSearchState {
    pub(crate) fn new(entries: Vec<LogFileEntry>) -> Self {
        let list = create_block_list(0, ListSettings::new(create_list_keys()));
        let mut filter = FilterState::new();
        filter.start();
        let mut state = Self {
            filter,
            entries,
            shown: Vec::new(),
            list,
            feedback: None,
        };
        state.apply_filter();
        state
    }

    pub(crate) fn query(&self) -> &str {
        self.filter.query()
    }

    /// The files the filter keeps.
    pub(crate) fn shown_entries(&self) -> impl Iterator<Item = &LogFileEntry> {
        self.shown.iter().map(|entry| &self.entries[*entry])
    }

    pub(crate) fn selected_path(&self) -> Option<&Path> {
        let entry = *self.shown.get(self.list.highlighted_row()?)?;
        Some(&self.entries[entry].path)
    }

    /// Types into the filter, or moves in the list.
    pub(crate) fn handle_key(&mut self, key: &KeyEvent) {
        match self.filter.handle_key(key) {
            FilterOutcome::Edited => self.apply_filter(),
            FilterOutcome::Moved(motion) => drop(self.list.apply(motion)),
            // Backspace in an empty filter does not leave this one.
            FilterOutcome::Dropped => self.filter.start(),
            _ => {}
        }
    }

    pub(crate) fn handle_paste(&mut self, text: &str) {
        if self.filter.handle_paste(text) == FilterOutcome::Edited {
            self.apply_filter();
        }
    }

    /// Lists what the filter keeps, and highlights the first of it.
    fn apply_filter(&mut self) {
        let words: Vec<String> = self.query().split_whitespace().map(str::to_owned).collect();
        let today = chrono::Local::now().date_naive();
        let entries = self.entries.iter().enumerate();
        self.shown = entries
            .filter(|(_, entry)| matches_query(entry, &words, today))
            .map(|(position, _)| position)
            .collect();
        self.list
            .replace_items(create_blank_items(self.shown.len()));
        self.list.scroll_to_start();
        self.feedback = None;
    }
}
```

In `src/tui/mod.rs`, delete:

```rust
mod draw_assignee;
```

In `src/tui/mod.rs`, replace:

```rust
pub(crate) mod links;
```

with:

```rust
pub(crate) mod links;
mod log_lists;
```

In `src/tui/mod.rs`, replace:

```rust
mod shell;
```

with:

```rust
mod shell;
mod short_lists;
```

In `src/tui/modal_state.rs`, replace:

```rust
//! the brain-input composer, the transient flash line, the help scroller, and
//! the link picker. The `App` shell state itself lives in the `tui` root.
```

with:

```rust
//! the brain-input composer, the transient flash line, and the windows with a
//! short list. The `App` shell state itself lives in the `tui` root.
```

In `src/tui/modal_state.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::Role;
```

with:

```rust

use avandar_tui_kit::widgets::pick::{BlockListState, FilterState, QuickPickState};
use avandar_tui_kit::widgets::style::Role;
```

In `src/tui/modal_state.rs`, replace:

```rust
use crate::tasks::task::AssignmentUser;
use crate::tui::links::Link;
```

with:

```rust
use crate::tui::state::{SessionCloseEntry, SessionRenameEntry};
use crate::users::UserId;
```

In `src/tui/modal_state.rs`, replace:

```rust
pub(crate) struct SessionRenamePickerState {
    pub(super) rows: Vec<crate::tui::state::SessionRenameEntry>,
    pub(super) selected: usize,
}

pub(crate) struct SessionClosePickerState {
    pub(super) rows: Vec<crate::tui::state::SessionCloseEntry>,
    pub(super) selected: usize,
```

with:

```rust
/// Every session. Only one a person started has a name of its own to change.
pub(crate) struct SessionRenamePickerState {
    pub(super) rows: Vec<SessionRenameEntry>,
    pub(crate) list: BlockListState,
}

/// The sessions that can be closed, with the number each has in the panel.
pub(crate) struct SessionClosePickerState {
    pub(super) rows: Vec<SessionCloseEntry>,
    pub(crate) list: BlockListState,
```

In `src/tui/modal_state.rs`, replace:

```rust
/// State for the link-picker modal. Opened by the Ctrl+O "open" action (or
/// the "open link" palette command) when an entry resolves to more than
/// one openable link — the Linear issue plus one or more URLs in its notes.
/// A single link bypasses the modal and opens directly. Bound to the task's
/// id at open time so later navigation can't change what it operates on.
pub(crate) struct LinkPickerState {
    /// The task whose links these are; shown in the modal title.
    pub(super) task_id: String,
    /// Openable links, Linear first (see `task_links`). Always ≥ 2 when the
    /// modal is shown.
    pub(super) links: Vec<Link>,
    /// Highlighted row.
    pub(super) selected: usize,
}

/// State for the shared-workspace assignee filter picker. The first row is
/// always "All assignees"; portable workspace members follow in registry
/// order.
pub(crate) struct AssigneeFilterState {
    pub(super) users: Vec<AssignmentUser>,
    pub(super) selected: usize,
```

with:

```rust
/// The links of one task, when it has more than one: the Linear issue first,
/// then the URLs in its notes. A single link opens without this window. The task
/// is the one it was opened for, whatever is highlighted later.
pub(crate) struct LinkPickerState {
    pub(super) task_id: String,
    pub(super) num_rows: usize,
    /// A row's value is its URL.
    pub(crate) list: QuickPickState<String>,
}

/// Who the tasks can be filtered by: everybody first, then the members of the
/// workspace in the order of its registry.
pub(crate) struct AssigneeFilterState {
    pub(super) num_rows: usize,
    pub(crate) list: QuickPickState<Option<UserId>>,
```

In `src/tui/modal_state.rs`, replace:

```rust
/// State for the Copy-current-log-path modal: every file this session owns,
/// with the file still being written selected by default.
pub(crate) struct LogPathModalState {
    pub(crate) files: Vec<SessionLogFile>,
    pub(crate) selected: usize,
```

with:

```rust
/// The log files of this run, the one being written first.
pub(crate) struct LogPathModalState {
    pub(super) files: Vec<SessionLogFile>,
    pub(crate) list: BlockListState,
```

In `src/tui/modal_state.rs`, replace:

```rust
impl LogPathModalState {
    pub(crate) fn new(mut files: Vec<SessionLogFile>, copy_status: LogCopyStatus) -> Self {
        files.sort_by(|left, right| {
            right
                .is_current
                .cmp(&left.is_current)
                .then_with(|| right.started_at.cmp(&left.started_at))
        });
        let selected = files.iter().position(|file| file.is_current).unwrap_or(0);
        Self {
            files,
            selected,
            copy_status,
            feedback: None,
        }
    }

    pub(crate) fn files(&self) -> &[SessionLogFile] {
        &self.files
    }

    pub(crate) const fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) const fn copy_status(&self) -> &LogCopyStatus {
        &self.copy_status
    }

    pub(crate) fn feedback(&self) -> Option<&str> {
        self.feedback.as_deref()
    }

    pub(crate) fn selected_file(&self) -> Option<&SessionLogFile> {
        self.files.get(self.selected)
    }

    pub(crate) fn selected_path(&self) -> Option<&Path> {
        self.selected_file().map(|file| file.path.as_path())
    }

    pub(crate) const fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub(crate) fn move_down(&mut self) {
        self.selected = (self.selected + 1).min(self.files.len().saturating_sub(1));
    }

    pub(crate) const fn jump_first(&mut self) {
        self.selected = 0;
    }

    pub(crate) fn jump_last(&mut self) {
        self.selected = self.files.len().saturating_sub(1);
    }

    /// Jump straight to the 1-based row `row_number`, when it exists.
    pub(crate) fn select_number(&mut self, row_number: usize) -> bool {
        if row_number >= 1 && row_number <= self.files.len() {
            self.selected = row_number - 1;
            true
        } else {
            false
        }
    }
}

/// State for the Search-brain-logs modal: every discovered log file behind a
/// live multi-word filter.
pub(crate) struct LogSearchState {
    pub(crate) query: String,
    pub(crate) entries: Vec<LogFileEntry>,
    pub(crate) selected: usize,
    pub(crate) feedback: Option<String>,
}

impl LogSearchState {
    pub(crate) fn new(entries: Vec<LogFileEntry>) -> Self {
        Self {
            query: String::new(),
            entries,
            selected: 0,
            feedback: None,
        }
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    pub(crate) fn entries(&self) -> &[LogFileEntry] {
        &self.entries
    }

    /// The entries the current query keeps, in discovery order.
    pub(crate) fn filtered_entries(&self) -> Vec<&LogFileEntry> {
        let words: Vec<String> = self.query.split_whitespace().map(str::to_owned).collect();
        let today = chrono::Local::now().date_naive();
        self.entries
            .iter()
            .filter(|entry| crate::logging::index::matches_query(entry, &words, today))
            .collect()
    }

    pub(crate) const fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn selected_entry(&self) -> Option<&LogFileEntry> {
        self.filtered_entries().into_iter().nth(self.selected)
    }

    pub(crate) fn selected_path(&self) -> Option<&Path> {
        self.selected_entry().map(|entry| entry.path.as_path())
    }

    pub(crate) fn feedback(&self) -> Option<&str> {
        self.feedback.as_deref()
    }

    pub(crate) fn push_char(&mut self, character: char) {
        self.query.push(character);
        self.selected = 0;
        self.feedback = None;
    }

    pub(crate) fn pop_char(&mut self) {
        self.query.pop();
        self.selected = 0;
        self.feedback = None;
    }

    pub(crate) fn clear_query(&mut self) {
        self.query.clear();
        self.selected = 0;
        self.feedback = None;
    }

    /// Delete the last word, like readline's `Ctrl+W`.
    pub(crate) fn delete_word(&mut self) {
        while self.query.chars().last().is_some_and(char::is_whitespace) {
            self.query.pop();
        }
        while self
            .query
            .chars()
            .last()
            .is_some_and(|character| !character.is_whitespace())
        {
            self.query.pop();
        }
        self.selected = 0;
        self.feedback = None;
    }

    pub(crate) const fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub(crate) fn move_down(&mut self) {
        let last = self.filtered_entries().len().saturating_sub(1);
        self.selected = (self.selected + 1).min(last);
    }

    pub(crate) const fn page_up(&mut self) {
        self.selected = self.selected.saturating_sub(10);
    }

    pub(crate) fn page_down(&mut self) {
        let last = self.filtered_entries().len().saturating_sub(1);
        self.selected = (self.selected + 10).min(last);
    }
}
```

with:

```rust
/// Every log file that was found, behind a filter that is always being typed.
pub(crate) struct LogSearchState {
    pub(super) filter: FilterState,
    pub(super) entries: Vec<LogFileEntry>,
    /// The entries the filter keeps, in the order they were found.
    pub(super) shown: Vec<usize>,
    pub(crate) list: BlockListState,
    pub(crate) feedback: Option<String>,
}
```

In `src/tui/modals.rs`, replace:

```rust
use crate::tasks::task::AssignmentUser;
use crate::tui::links::Link;
use crate::tui::modal_state::{
    AssigneeFilterState, BrainInputState, CaptureNoteState, ConfirmChoice, ConfirmIntent,
    ConfirmKind, ConfirmState, LinkPickerState, ManualSessionRenameState, SessionClosePickerState,
    SessionRenamePickerState,
};
use crate::users::UserId;
```

with:

```rust
use crate::tui::modal_state::{
    BrainInputState, CaptureNoteState, ConfirmChoice, ConfirmIntent, ConfirmKind, ConfirmState,
    ManualSessionRenameState,
};
```

In `src/tui/modals.rs`, delete:

```rust
    }
}

impl SessionRenamePickerState {
    pub(crate) const fn new(rows: Vec<crate::tui::state::SessionRenameEntry>) -> Self {
        Self { rows, selected: 0 }
    }

    pub(crate) fn rows(&self) -> &[crate::tui::state::SessionRenameEntry] {
        &self.rows
    }

    pub(crate) const fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub(crate) fn move_down(&mut self) {
        self.selected = (self.selected + 1).min(self.rows.len().saturating_sub(1));
    }
}

impl SessionClosePickerState {
    pub(crate) fn new(
        rows: Vec<crate::tui::state::SessionCloseEntry>,
        active: Option<crate::tui::state::CloseTarget>,
    ) -> Self {
        let selected = active
            .and_then(|target| rows.iter().position(|row| row.target == target))
            .unwrap_or(0);
        Self { rows, selected }
    }

    pub(crate) fn rows(&self) -> &[crate::tui::state::SessionCloseEntry] {
        &self.rows
    }

    pub(crate) const fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub(crate) fn move_down(&mut self) {
        self.selected = (self.selected + 1).min(self.rows.len().saturating_sub(1));
```

In `src/tui/modals.rs`, delete:

```rust

impl LinkPickerState {
    /// Build a picker over `links` for `task_id`. Callers only open the
    /// modal when there are ≥ 2 links; the selection starts on the first
    /// (the Linear issue, when present).
    pub(crate) fn new(task_id: String, links: Vec<Link>) -> Self {
        Self {
            task_id,
            links,
            selected: 0,
        }
    }

    pub(crate) fn title(&self) -> String {
        format!("Open link · {}", self.task_id)
    }

    pub(crate) fn links(&self) -> &[Link] {
        &self.links
    }

    pub(crate) const fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) const fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub(crate) fn move_down(&mut self) {
        if self.selected + 1 < self.links.len() {
            self.selected += 1;
        }
    }

    /// Jump straight to the 1-based row `n` (the digit the user typed), if it
    /// exists. Returns whether the jump landed on a real row.
    pub(crate) fn select_number(&mut self, n: usize) -> bool {
        if n >= 1 && n <= self.links.len() {
            self.selected = n - 1;
            true
        } else {
            false
        }
    }

    /// The URL of the highlighted row.
    pub(crate) fn selected_url(&self) -> Option<&str> {
        self.links.get(self.selected).map(|l| l.url.as_str())
    }
}

impl AssigneeFilterState {
    pub(crate) fn new(users: &[AssignmentUser], current: Option<&UserId>) -> Self {
        let selected = current
            .and_then(|current| users.iter().position(|user| &user.id == current))
            .map_or(0, |index| index + 1);
        Self {
            users: users.to_vec(),
            selected,
        }
    }

    pub(crate) fn rows(&self) -> Vec<String> {
        std::iter::once("All assignees".to_owned())
            .chain(
                self.users
                    .iter()
                    .map(|user| format!("{} ({})", user.name, user.id)),
            )
            .collect()
    }

    pub(crate) const fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) const fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub(crate) fn move_down(&mut self) {
        if self.selected < self.users.len() {
            self.selected += 1;
        }
    }

    pub(crate) fn select_number(&mut self, n: usize) -> bool {
        let row_count = self.users.len() + 1;
        if n >= 1 && n <= row_count {
            self.selected = n - 1;
            true
        } else {
            false
        }
    }

    pub(crate) fn selected_user(&self) -> Option<UserId> {
        self.selected
            .checked_sub(1)
            .and_then(|index| self.users.get(index))
            .map(|user| user.id.clone())
    }
}
```

In `src/tui/overlay/mod.rs`, delete:

```rust
    /// The link-picker's highlighted URL, when a link picker is what's open.
    pub(crate) fn picked_link_url(&self) -> Option<&str> {
        match self {
            Self::LinkPicker(picker) => picker.selected_url(),
            _ => None,
        }
    }

```

- [ ] **Step 5: Draw them**

Create `src/tui/draw/short_lists.rs`:

```rust
//! The windows with a short list of links, assignees or sessions.

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::pick::{BlockListState, QuickPickState};
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Size};
use ratatui::text::Line;

use super::palette::draw_window;
use crate::tui::modal_state::{
    AssigneeFilterState, LinkPickerState, SessionClosePickerState, SessionRenamePickerState,
};

/// The frame, the question and the row of keys.
const NUM_ROWS_AROUND: usize = 4;

pub(super) fn draw_link_picker(
    f: &mut Frame,
    theme: &Theme,
    state: &mut LinkPickerState,
    area: Rect,
) {
    let window = place_window(area, 72, state.num_rows);
    draw_list(f, theme, &state.title(), &mut state.list, window);
}

pub(super) fn draw_assignee_filter(
    f: &mut Frame,
    theme: &Theme,
    state: &mut AssigneeFilterState,
    area: Rect,
) {
    let window = place_window(area, 62, state.num_rows);
    draw_list(f, theme, "Filter by assignee", &mut state.list, window);
}

pub(super) fn draw_session_rename_picker(
    f: &mut Frame,
    theme: &Theme,
    state: &mut SessionRenamePickerState,
    area: Rect,
) {
    let window = place_window(area, 70, state.rows.len());
    let inner = draw_window(f, theme, "Rename session", window);
    state.list.replace_items(state.create_items(theme));
    draw_sessions(
        f,
        theme,
        "Select a session to rename",
        &mut state.list,
        inner,
    );
}

pub(super) fn draw_session_close_picker(
    f: &mut Frame,
    theme: &Theme,
    state: &mut SessionClosePickerState,
    area: Rect,
) {
    let window = place_window(area, 92, state.rows.len());
    let inner = draw_window(f, theme, "Close a brain session", window);
    state.list.replace_items(state.create_items(theme));
    draw_sessions(
        f,
        theme,
        "Select a session to close",
        &mut state.list,
        inner,
    );
}

/// The question, as a quick-pick shows it, and the sessions below it.
fn draw_sessions(
    f: &mut Frame,
    theme: &Theme,
    question: &str,
    list: &mut BlockListState,
    area: Rect,
) {
    let [first_row, rest] = Layout::vertical([Constraint::Max(1), Constraint::Min(0)]).areas(area);
    f.render_widget(
        Line::styled(question, theme.style(Role::Heading)),
        first_row,
    );
    f.render_widget(list.to_widget_mut(theme), rest);
}

fn draw_list<V: Clone>(
    f: &mut Frame,
    theme: &Theme,
    title: &str,
    list: &mut QuickPickState<V>,
    window: Rect,
) {
    let inner = draw_window(f, theme, title, window);
    f.render_widget(list.to_widget_mut(theme), inner);
}

/// A window in the middle of `area`, as high as its rows need.
fn place_window(area: Rect, width: u16, num_rows: usize) -> Rect {
    let height = u16::try_from(num_rows + NUM_ROWS_AROUND).unwrap_or(u16::MAX);
    centered_rect(area, Size::new(width, height))
}
```

In `src/tui/draw/mod.rs`, replace:

```rust
//!   - `palette`: the command palette and the pickers for a command's target
```

with:

```rust
//!   - `palette`: the command palette and the pickers for a command's target
//!   - `short_lists`: links, assignees and sessions to choose from
```

In `src/tui/draw/mod.rs`, replace:

```rust
mod palette;
```

with:

```rust
mod palette;
mod short_lists;
```

In `src/tui/draw/mod.rs`, replace:

```rust
use crate::tui::draw::palette::{draw_entry_target_picker, draw_palette};
use crate::tui::draw::tasks_panel::{TasksPanelContext, draw_tasks};
use crate::tui::draw_assignee::draw_assignee_filter;
use crate::tui::draw_modals::{
    draw_brain_input, draw_capture_note, draw_confirm, draw_link_picker, draw_log_path,
    draw_log_search, draw_manual_session_rename, draw_session_close_picker,
    draw_session_rename_picker,
```

with:

```rust
pub(crate) use crate::tui::draw::palette::draw_window;
use crate::tui::draw::palette::{draw_entry_target_picker, draw_palette};
use crate::tui::draw::short_lists::{
    draw_assignee_filter, draw_link_picker, draw_session_close_picker, draw_session_rename_picker,
};
use crate::tui::draw::tasks_panel::{TasksPanelContext, draw_tasks};
use crate::tui::draw_modals::{
    draw_brain_input, draw_capture_note, draw_confirm, draw_log_path, draw_log_search,
    draw_manual_session_rename,
```

In `src/tui/draw/palette.rs`, replace:

```rust
pub(super) fn draw_window(f: &mut Frame, theme: &Theme, title: &str, window: Rect) -> Rect {
```

with:

```rust
pub(crate) fn draw_window(f: &mut Frame, theme: &Theme, title: &str, window: Rect) -> Rect {
```

Delete `src/tui/draw_assignee.rs`.

In `src/tui/draw_modals.rs`, delete:

```rust
mod session_close;
mod session_rename;
```

In `src/tui/draw_modals.rs`, delete:

```rust
pub(crate) use session_close::draw_session_close_picker;
pub(crate) use session_rename::draw_session_rename_picker;
```

In `src/tui/draw_modals.rs`, replace:

```rust
use crate::tui::modal_state::{BrainInputState, ConfirmChoice, ConfirmState, LinkPickerState};
```

with:

```rust
use crate::tui::modal_state::{BrainInputState, ConfirmChoice, ConfirmState};
```

In `src/tui/draw_modals.rs`, delete:

```rust
}

pub(crate) fn draw_link_picker(f: &mut Frame, theme: &Theme, state: &LinkPickerState, area: Rect) {
    let links = state.links();
    // border(2) + title row is in the border + list + footer(1) + a spacer.
    let list_h = u16::try_from(links.len()).unwrap_or(u16::MAX);
    let height = list_h.saturating_add(4).max(7).min(area.height);
    let modal = centered_rect(area, Size::new(72.min(area.width), height));
    f.render_widget(Clear, modal);

    let accent = theme.style(Role::Accent);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(state.title(), accent.add_modifier(Modifier::BOLD)),
            Span::raw(" "),
        ]));
    let inner = block.inner(modal);
    f.render_widget(block, modal);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // prompt
            Constraint::Length(1), // separator
            Constraint::Min(1),    // list
            Constraint::Length(1), // footer
        ])
        .split(inner);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(" "),
            Span::styled("Which link do you want to open?", theme.style(Role::Value)),
        ])),
        chunks[0],
    );

    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "─".repeat(usize::from(chunks[1].width)),
            theme.style(Role::Faint),
        ))),
        chunks[1],
    );

    let active = theme.style(Role::Warning).add_modifier(Modifier::BOLD);
    let inactive = theme.style(Role::Value);
    let dim = theme.style(Role::Muted);
    let url_budget = usize::from(chunks[2].width).saturating_sub(20).max(16);
    let rows: Vec<Line> = links
        .iter()
        .enumerate()
        .map(|(i, link)| {
            let (prefix, label_style) = if i == state.selected() {
                (" ▎ ", active)
            } else {
                ("   ", inactive)
            };
            let mut spans = vec![
                Span::styled(prefix, label_style),
                Span::styled(format!("{}. ", i + 1), label_style),
                Span::styled(link.label.clone(), label_style),
            ];
            // For the Linear row the label is "Linear AVA-123"; surface the
            // URL dimmed alongside it. Notes rows already are the URL.
            if link.label != link.url {
                spans.push(Span::styled(
                    format!(
                        "  {}",
                        crate::tasks::render::truncate(&link.url, url_budget)
                    ),
                    dim,
                ));
            }
            Line::from(spans)
        })
        .collect();
    f.render_widget(Paragraph::new(rows), chunks[2]);

    let key_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let footer = Paragraph::new(Line::from(vec![
        Span::raw(" "),
        Span::styled("↑↓", key_style),
        Span::styled(" navigate  ", dim),
        Span::styled("#", key_style),
        Span::styled(" open  ", dim),
        Span::styled("Enter", key_style),
        Span::styled(" open  ", dim),
        Span::styled("Esc", key_style),
        Span::styled(" close", dim),
    ]));
    f.render_widget(footer, chunks[3]);
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, wrap_line};
```

with:

```rust
use avandar_tui_kit::widgets::pick::BlockItem;
use avandar_tui_kit::widgets::style::{Role, Theme, wrap_line};
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
```

with:

```rust
    text::Line,
    widgets::Paragraph,
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
use crate::tui::modal_state::{LogCopyStatus, LogPathModalState};
```

with:

```rust
use crate::tui::draw::draw_window;
use crate::tui::modal_state::{LogCopyStatus, LogPathModalState};
use crate::tui::short_lists::to_item;
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
const FOOTER: &str = " Enter/c: copy  o: open  v: view  Esc: close";
```

with:

```rust
/// The widest that is always there: the row of keys.
const MIN_LINE_WIDTH: usize = 55;
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
struct Row {
    text: String,
    style: Style,
}

fn body_rows(theme: &Theme, state: &LogPathModalState, today: NaiveDate) -> Vec<Row> {
    let status_style = match state.copy_status() {
        LogCopyStatus::Copied { .. } => theme.style(Role::Success),
        LogCopyStatus::Failed { .. } => theme.style(Role::Error),
    };
    let mut rows = vec![Row {
        text: format!(" {}", state.copy_status().line()),
        style: status_style,
    }];
    if let Some(feedback) = state.feedback() {
        rows.push(Row {
            text: format!(" {feedback}"),
            style: theme.style(Role::Value),
        });
    }
    rows.push(Row {
        text: String::new(),
        style: Style::default(),
    });
    if state.files().is_empty() {
        rows.push(Row {
            text: " No log file is available for this Brain run yet.".to_owned(),
            style: theme.style(Role::Muted),
        });
        return rows;
    }
    if state.files().len() == 1 {
        let file = &state.files()[0];
        rows.push(Row {
            text: format!(" {}", meta_line(file, today)),
            style: theme.style(Role::Muted),
        });
        rows.push(Row {
            text: format!(" {}", file.path.display()),
            style: theme.style(Role::Value).add_modifier(Modifier::BOLD),
        });
        return rows;
    }
    for (index, file) in state.files().iter().enumerate() {
        let selected = index == state.selected();
        let marker = if selected { " \u{258e} " } else { "   " };
        let badge = if file.is_current { " [current]" } else { "" };
        let header_style = if selected {
            theme.style(Role::Warning).add_modifier(Modifier::BOLD)
        } else {
            theme.style(Role::Value)
        };
        rows.push(Row {
            text: format!("{marker}{}. {}{badge}", index + 1, meta_line(file, today)),
            style: header_style,
        });
        rows.push(Row {
            text: format!("    {}", file.path.display()),
            style: if selected {
                theme.style(Role::Value)
            } else {
                theme.style(Role::Muted)
            },
        });
    }
    rows
}

pub(crate) fn draw_log_path(f: &mut Frame, theme: &Theme, state: &LogPathModalState, area: Rect) {
    let today = chrono::Local::now().date_naive();
    let rows = body_rows(theme, state, today);
    let longest = rows
        .iter()
        .map(|row| cell_width(&row.text))
        .chain(std::iter::once(cell_width(FOOTER)))
        .max()
        .unwrap_or(0);
    let modal_width = log_path_modal_width(area.width, longest).min(area.width);
    let inner_width = modal_width.saturating_sub(2).max(1);
    let lines: Vec<Line> = rows
        .into_iter()
        .map(|row| Line::from(Span::styled(row.text, row.style)))
        .flat_map(|line| wrap_line(&line, inner_width))
        .collect();
    // Two borders, the body, and the footer line.
    let modal_height = u16::try_from(lines.len().saturating_add(3))
        .unwrap_or(u16::MAX)
        .min(area.height)
        .max(1);
    let modal = centered_rect(area, Size::new(modal_width, modal_height));
    f.render_widget(Clear, modal);

    let accent = theme.style(Role::Accent);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .title(Line::from(Span::styled(
            " Current log path ",
            accent.add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(modal);
    f.render_widget(block, modal);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let chunks = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(inner);
    // Keep the highlighted file visible when the list outgrows the modal:
    // status + spacer rows, then two rows per file in multi-file mode.
    let visible = usize::from(chunks[0].height).max(1);
    let selected_row = if state.files().len() > 1 {
        let header_rows = if state.feedback().is_some() { 3 } else { 2 };
        header_rows + state.selected().saturating_mul(2)
    } else {
        0
    };
    let scroll = if selected_row >= visible {
        u16::try_from(selected_row + 1 - visible).unwrap_or(u16::MAX)
    } else {
        0
    };
    f.render_widget(Paragraph::new(lines).scroll((scroll, 0)), chunks[0]);
    f.render_widget(
        Paragraph::new(FOOTER).style(theme.style(Role::Muted)),
        chunks[1],
    );
```

with:

```rust
/// What became of the last copy, and of the last file that was opened.
fn status_lines(theme: &Theme, state: &LogPathModalState) -> Vec<Line<'static>> {
    let status_role = match state.copy_status {
        LogCopyStatus::Copied { .. } => Role::Success,
        LogCopyStatus::Failed { .. } => Role::Error,
    };
    let mut lines = vec![Line::styled(
        state.copy_status.line(),
        theme.style(status_role),
    )];
    if let Some(feedback) = &state.feedback {
        lines.push(Line::styled(feedback.clone(), theme.style(Role::Value)));
    }
    if state.files.is_empty() {
        lines.push(Line::default());
        let message = "No log file is available for this Brain run yet.";
        lines.push(Line::styled(message, theme.style(Role::Muted)));
    }
    lines
}

/// Two rows for every file: when and by whom it is written, and its whole path.
fn file_lines(theme: &Theme, file: &SessionLogFile, today: NaiveDate) -> [Line<'static>; 2] {
    let badge = if file.is_current { " [current]" } else { "" };
    let about = format!("{}{badge}", meta_line(file, today));
    [
        Line::styled(about, theme.style(Role::Value)),
        Line::styled(file.path.display().to_string(), theme.style(Role::Muted)),
    ]
}

/// The cells before the text of a row: the marker, and the number of the file.
fn row_start_width(num_files: usize) -> usize {
    "› . ".chars().count() + num_files.to_string().len()
}

pub(crate) fn draw_log_path(
    f: &mut Frame,
    theme: &Theme,
    state: &mut LogPathModalState,
    area: Rect,
) {
    let today = chrono::Local::now().date_naive();
    let status = status_lines(theme, state);
    let files: Vec<_> = state
        .files
        .iter()
        .map(|file| file_lines(theme, file, today))
        .collect();
    let start = row_start_width(files.len());
    let file_widths = files.iter().flatten().map(|line| start + line.width());
    let longest = status
        .iter()
        .map(Line::width)
        .chain(file_widths)
        .max()
        .map_or(MIN_LINE_WIDTH, |width| width.max(MIN_LINE_WIDTH));
    let width = log_path_modal_width(area.width, longest);
    let text_width = width.saturating_sub(2);
    let item_width = text_width.saturating_sub(u16::try_from(start).unwrap_or(u16::MAX));
    let to_file_item = |lines: [Line<'static>; 2]| -> BlockItem {
        let wrapped = lines
            .iter()
            .flat_map(|line| wrap_line(line, item_width.max(1)));
        to_item(wrapped.collect())
    };
    state
        .list
        .replace_items(files.into_iter().map(to_file_item).collect());
    let status: Vec<Line> = status
        .iter()
        .flat_map(|line| wrap_line(line, text_width.max(1)))
        .collect();

    // The frame, a blank row above the files, and the row of keys.
    let height = status.len() + state.list.num_rows() + 4;
    let size = Size::new(width, u16::try_from(height).unwrap_or(u16::MAX));
    let inner = draw_window(f, theme, "Current log path", centered_rect(area, size));
    let status_height = u16::try_from(status.len() + 1).unwrap_or(u16::MAX);
    let rows = [Constraint::Max(status_height), Constraint::Min(2)];
    let [status_area, list_area] = Layout::vertical(rows).areas(inner);
    f.render_widget(Paragraph::new(status), status_area);
    f.render_widget(state.list.to_widget_mut(theme), list_area);
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect, Size},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
```

with:

```rust
use avandar_tui_kit::widgets::layout::inset_rect;
use avandar_tui_kit::widgets::pick::BlockItem;
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    text::Line,
    widgets::Paragraph,
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
use crate::tui::modal_state::LogSearchState;

const FOOTER: &str = " Enter: view  ^O: open in editor  ^Y: copy path  Esc: close";
```

with:

```rust
use crate::tui::draw::draw_window;
use crate::tui::modal_state::LogSearchState;
use crate::tui::short_lists::to_item;

const PROMPT: &str = "> ";
const KEYS: &str = "↑↓ navigate  Enter view  Ctrl+O open in editor  Ctrl+Y copy path  Esc close";
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
pub(crate) fn draw_log_search(f: &mut Frame, theme: &Theme, state: &LogSearchState, area: Rect) {
    let modal_width = if area.width <= 4 {
        area.width
    } else {
        area.width.saturating_sub(4)
    }
    .max(1);
    let modal_height = if area.height <= 2 {
        area.height
    } else {
        area.height.saturating_sub(2)
    }
    .max(1);
    let modal = centered_rect(area, Size::new(modal_width, modal_height));
    f.render_widget(Clear, modal);

    let accent = theme.style(Role::Accent);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .title(Line::from(Span::styled(
            " Search brain logs ",
            accent.add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(modal);
    f.render_widget(block, modal);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let chunks = Layout::vertical([
        Constraint::Length(1), // query
        Constraint::Length(1), // separator
        Constraint::Min(1),    // results
        Constraint::Length(1), // highlighted path preview
        Constraint::Length(1), // feedback
        Constraint::Length(1), // footer
    ])
    .split(inner);

    let query_line = Line::from(vec![
        Span::styled(" > ", accent.add_modifier(Modifier::BOLD)),
        Span::styled(state.query().to_owned(), theme.style(Role::Value)),
    ]);
    f.render_widget(Paragraph::new(query_line), chunks[0]);
    if chunks[0].width > 3 {
        let cursor = u16::try_from(cell_width(state.query()))
            .unwrap_or(u16::MAX)
            .min(chunks[0].width.saturating_sub(4));
        f.set_cursor_position((
            chunks[0].x.saturating_add(3).saturating_add(cursor),
            chunks[0].y,
        ));
    }

    f.render_widget(
        Paragraph::new("\u{2500}".repeat(usize::from(chunks[1].width)))
            .style(theme.style(Role::Faint)),
        chunks[1],
    );

    let filtered = state.filtered_entries();
    let selected = state.selected().min(filtered.len().saturating_sub(1));
    let visible = usize::from(chunks[2].height).max(1);
    let start = if selected >= visible {
        selected + 1 - visible
    } else {
        0
    };
    let active_style = theme.style(Role::Warning).add_modifier(Modifier::BOLD);
    let inactive_style = theme.style(Role::Value);
    let lines: Vec<Line> = if filtered.is_empty() {
        vec![Line::from(Span::styled(
            if state.entries().is_empty() {
                " No log files found."
            } else {
                " No logs match the filter."
            },
            theme.style(Role::Muted),
        ))]
    } else {
        filtered
            .iter()
            .skip(start)
            .take(visible)
            .enumerate()
            .map(|(offset, entry)| {
                let is_selected = start + offset == selected;
                let marker = if is_selected { " \u{258e} " } else { "   " };
                let style = if is_selected {
                    active_style
                } else {
                    inactive_style
                };
                Line::from(vec![
                    Span::styled(marker, style),
                    Span::styled(row_text(entry), style),
                ])
            })
            .collect()
    };
    f.render_widget(Paragraph::new(lines), chunks[2]);

    let preview = state
        .selected_path()
        .map_or_else(String::new, |path| format!(" {}", path.display()));
    f.render_widget(
        Paragraph::new(preview).style(theme.style(Role::Muted)),
        chunks[3],
    );
    if let Some(feedback) = state.feedback() {
        f.render_widget(
            Paragraph::new(format!(" {feedback}")).style(theme.style(Role::Value)),
            chunks[4],
        );
    }
    f.render_widget(
        Paragraph::new(FOOTER).style(theme.style(Role::Muted)),
        chunks[5],
    );
```

with:

```rust
pub(crate) fn draw_log_search(
    f: &mut Frame,
    theme: &Theme,
    state: &mut LogSearchState,
    area: Rect,
) {
    let window = inset_rect(area, 2, 1);
    let inner = draw_window(f, theme, "Search brain logs", window);
    let [query, rule, list, path, feedback, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    f.render_widget(state.filter.to_line(PROMPT, query.width, theme), query);
    if let Some(cursor) = state.filter.cursor_position(PROMPT, query) {
        f.set_cursor_position(cursor);
    }
    let line = "─".repeat(usize::from(rule.width));
    f.render_widget(Line::styled(line, theme.style(Role::Faint)), rule);
    draw_entries(f, theme, state, list);
    if let Some(shown) = state.selected_path() {
        let shown = shown.display().to_string();
        f.render_widget(Line::styled(shown, theme.style(Role::Muted)), path);
    }
    if let Some(text) = &state.feedback {
        let text = Line::styled(text.clone(), theme.style(Role::Value));
        f.render_widget(text, feedback);
    }
    f.render_widget(Line::styled(KEYS, theme.style(Role::Muted)), keys);
}

fn draw_entries(f: &mut Frame, theme: &Theme, state: &mut LogSearchState, area: Rect) {
    let value = theme.style(Role::Value);
    let items: Vec<BlockItem> = state
        .shown_entries()
        .map(|entry| to_item(vec![Line::styled(row_text(entry), value)]))
        .collect();
    let is_empty = items.is_empty();
    state.list.replace_items(items);
    f.render_widget(state.list.to_widget_mut(theme), area);
    if is_empty {
        let message = if state.entries.is_empty() {
            "No log files found."
        } else {
            "No logs match the filter."
        };
        let message = Paragraph::new(message).style(theme.style(Role::Muted));
        f.render_widget(message, area);
    }
```

Delete `src/tui/draw_modals/session_close.rs`.

Delete `src/tui/draw_modals/session_rename.rs`.

- [ ] **Step 6: Answer their keys**

Create `src/tui/handlers/short_lists.rs`:

```rust
//! The keys of the windows with a short list of links, assignees or sessions.

use avandar_tui_kit::widgets::command::KeyChord;
use avandar_tui_kit::widgets::pick::{BlockListOutcome, QuickPickOutcome};
use crossterm::event::{KeyCode, KeyEvent};

use crate::tui::App;
use crate::tui::modal_state::ManualSessionRenameState;
use crate::tui::overlay::Overlay;

pub(crate) fn handle_link_picker_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::LinkPicker(picker)) = app.overlay.modal_mut() else {
        return;
    };
    match picker.list.handle_key(key) {
        QuickPickOutcome::Chosen { value: url, .. } => {
            app.overlay.close();
            app.open_link(&url);
        }
        QuickPickOutcome::Cancelled => drop(app.overlay.close()),
        _ => {}
    }
}

pub(crate) fn handle_assignee_filter_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::AssigneeFilter(picker)) = app.overlay.modal_mut() else {
        return;
    };
    match picker.list.handle_key(key) {
        QuickPickOutcome::Chosen { value: user, .. } => {
            app.overlay.close();
            app.tasks.set_assignment_filter(user);
        }
        QuickPickOutcome::Cancelled => drop(app.overlay.close()),
        _ => {}
    }
}

pub(crate) fn handle_session_rename_picker_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::SessionRenamePicker(picker)) = app.overlay.modal_mut() else {
        return;
    };
    if is_closing(key) {
        app.overlay.close();
        return;
    }
    if matches!(picker.list.handle_key(key), BlockListOutcome::Chosen(_))
        && let Some((id, title)) = picker.selected_session()
    {
        let state = ManualSessionRenameState::rename(id, title);
        app.overlay.replace(Overlay::ManualSessionRename(state));
    }
}

pub(crate) fn handle_session_close_picker_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::SessionClosePicker(picker)) = app.overlay.modal_mut() else {
        return;
    };
    if is_closing(key) {
        app.overlay.close();
        return;
    }
    if matches!(picker.list.handle_key(key), BlockListOutcome::Chosen(_))
        && let Some(target) = picker.selected_target()
    {
        app.overlay.close();
        app.close_session_target(target);
    }
}

/// Esc and Ctrl+C close a window, whatever is in it.
pub(super) fn is_closing(key: &KeyEvent) -> bool {
    [KeyChord::plain(KeyCode::Esc), KeyChord::ctrl('c')]
        .iter()
        .any(|chord| chord.matches(key))
}
```

In `src/tui/handlers/mod.rs`, replace:

```rust
//!   - `overlay`    — the captive modal handlers
```

with:

```rust
//!   - `overlay`    — the captive modal handlers
//!   - `short_lists`: links, assignees and sessions to choose from
```

In `src/tui/handlers/mod.rs`, replace:

```rust
mod overlay;
```

with:

```rust
mod overlay;
mod short_lists;
```

In `src/tui/handlers/mod.rs`, replace:

```rust
    handle_assignee_filter_key, handle_brain_input_key, handle_confirm_key,
    handle_entry_target_picker_key, handle_help_key, handle_link_picker_key,
    handle_manual_session_rename_key, handle_palette_key, handle_session_close_picker_key,
    handle_session_rename_picker_key, handle_sync_log_key, handle_task_target_picker_key,
```

with:

```rust
    handle_brain_input_key, handle_confirm_key, handle_entry_target_picker_key, handle_help_key,
    handle_manual_session_rename_key, handle_palette_key, handle_sync_log_key,
    handle_task_target_picker_key,
};
pub(crate) use short_lists::{
    handle_assignee_filter_key, handle_link_picker_key, handle_session_close_picker_key,
    handle_session_rename_picker_key,
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    ConfirmChoice, ConfirmKind, ConfirmState, ManualSessionRenameState, SessionClosePickerState,
    SessionRenamePickerState,
```

with:

```rust
    ConfirmChoice, ConfirmKind, ConfirmState, SessionClosePickerState, SessionRenamePickerState,
```

In `src/tui/handlers/overlay.rs`, delete:

```rust
    }
}

pub(crate) fn handle_session_close_picker_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let Some(Overlay::SessionClosePicker(state)) = app.overlay.modal_mut() else {
        return;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            app.overlay.close();
        }
        KeyCode::Up => state.move_up(),
        KeyCode::Down => state.move_down(),
        KeyCode::Char('k' | 'K') if ctrl => state.move_up(),
        KeyCode::Char('j' | 'J') if ctrl => state.move_down(),
        KeyCode::Enter => {
            let selected = state.rows().get(state.selected()).cloned();
            if let Some(row) = selected {
                app.overlay.close();
                app.close_session_target(row.target);
            }
        }
        _ => {}
    }
}

pub(crate) fn handle_session_rename_picker_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let Some(Overlay::SessionRenamePicker(state)) = app.overlay.modal_mut() else {
        return;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            app.overlay.close();
        }
        KeyCode::Up => state.move_up(),
        KeyCode::Down => state.move_down(),
        KeyCode::Char('k' | 'K') if ctrl => state.move_up(),
        KeyCode::Char('j' | 'J') if ctrl => state.move_down(),
        KeyCode::Enter => {
            let selected = state.rows().get(state.selected()).cloned();
            if let Some(row) = selected
                && row.renameable
                && let Some(id) = row.id
            {
                app.overlay.replace(Overlay::ManualSessionRename(
                    ManualSessionRenameState::rename(id, &row.title),
                ));
            }
        }
        _ => {}
```

In `src/tui/handlers/overlay.rs`, delete:

```rust
/// Handle a keystroke for the link-picker modal. ↑/↓ (and Ctrl+J / Ctrl+K)
/// move the selection; a digit jumps to and opens that numbered row; Enter
/// opens the highlighted link; Esc / Ctrl+C dismiss. Other keys are
/// swallowed — the modal is captive until resolved.
pub(crate) fn handle_link_picker_key(app: &mut App, k: &crossterm::event::KeyEvent, ctrl: bool) {
    let Some(Overlay::LinkPicker(picker)) = app.overlay.modal_mut() else {
        return;
    };
    match k.code {
        KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c') if ctrl => {
            app.overlay.close();
        }
        KeyCode::Up => picker.move_up(),
        KeyCode::Down => picker.move_down(),
        KeyCode::Char('k' | 'K') if ctrl => picker.move_up(),
        KeyCode::Char('j' | 'J') if ctrl => picker.move_down(),
        // A bare digit is a direct jump-and-open on that numbered row,
        // mirroring the brain menu's numbered selection.
        KeyCode::Char(c) if !ctrl && c.is_ascii_digit() => {
            if let Some(n) = c.to_digit(10)
                && picker.select_number(n as usize)
            {
                app.open_selected_link();
            }
        }
        KeyCode::Enter => app.open_selected_link(),
        _ => {}
    }
}

/// Handle the shared-workspace assignee filter. The numbered rows mirror the
/// link picker, but choosing a row changes the in-process task filter instead
/// of opening a URL.
pub(crate) fn handle_assignee_filter_key(
    app: &mut App,
    k: &crossterm::event::KeyEvent,
    ctrl: bool,
) {
    let Some(Overlay::AssigneeFilter(picker)) = app.overlay.modal_mut() else {
        return;
    };
    let apply = match k.code {
        KeyCode::Esc => {
            app.overlay.close();
            return;
        }
        KeyCode::Char('c') if ctrl => {
            app.overlay.close();
            return;
        }
        KeyCode::Up => {
            picker.move_up();
            false
        }
        KeyCode::Down => {
            picker.move_down();
            false
        }
        KeyCode::Char('k' | 'K') if ctrl => {
            picker.move_up();
            false
        }
        KeyCode::Char('j' | 'J') if ctrl => {
            picker.move_down();
            false
        }
        KeyCode::Char(c) if !ctrl && c.is_ascii_digit() => c
            .to_digit(10)
            .is_some_and(|number| picker.select_number(number as usize)),
        KeyCode::Enter => true,
        _ => false,
    };
    if apply {
        let selected = picker.selected_user();
        app.overlay.close();
        app.tasks.set_assignment_filter(selected);
    }
}

```

In `src/tui/handlers/log_path.rs`, replace:

```rust
//! Captive keys for the Copy-current-log-path modal.

use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyModifiers};

use crate::tui::App;
use crate::tui::logs_view::{LogKind, LogsView};
```

with:

```rust
//! The keys of the window with the log files of this run.

use std::path::Path;

use avandar_tui_kit::widgets::pick::BlockListOutcome;
use crossterm::event::{KeyCode, KeyEvent};

use super::short_lists::is_closing;
use crate::tui::App;
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
enum After {
    Copy(PathBuf),
    Open(PathBuf),
    View(PathBuf),
}

pub(crate) fn handle_log_path_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let plain = !key
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER);
    let after = {
        let Some(Overlay::LogPath(state)) = app.overlay.modal_mut() else {
            return;
        };
        match key.code {
            KeyCode::Esc => {
                app.overlay.close();
                return;
            }
            KeyCode::Char('c' | 'C') if ctrl => {
                app.overlay.close();
                return;
            }
            KeyCode::Char('q') if plain => {
                app.overlay.close();
                return;
            }
            KeyCode::Char('j') if plain => {
                state.move_down();
                None
            }
            KeyCode::Down => {
                state.move_down();
                None
            }
            KeyCode::Char('k') if plain => {
                state.move_up();
                None
            }
            KeyCode::Up => {
                state.move_up();
                None
            }
            KeyCode::Char('g') if plain => {
                state.jump_first();
                None
            }
            KeyCode::Char('G') if plain => {
                state.jump_last();
                None
            }
            KeyCode::Char(digit @ '1'..='9') if plain => {
                if let Some(number) = digit.to_digit(10) {
                    state.select_number(number as usize);
                }
                None
            }
            KeyCode::Enter => state
                .selected_path()
                .map(|path| After::Copy(path.to_path_buf())),
            KeyCode::Char('c') if plain => state
                .selected_path()
                .map(|path| After::Copy(path.to_path_buf())),
            KeyCode::Char('o') if plain => state
                .selected_path()
                .map(|path| After::Open(path.to_path_buf())),
            KeyCode::Char('v') if plain => state
                .selected_path()
                .map(|path| After::View(path.to_path_buf())),
            _ => None,
        }
    };
    match after {
        Some(After::Copy(path)) => {
            let status = LogCopyStatus::for_path(&path);
            if let Some(Overlay::LogPath(state)) = app.overlay.modal_mut() {
                state.copy_status = status;
                state.feedback = None;
            }
        }
        Some(After::Open(path)) => {
            let feedback = match crate::open_target::open_text_file(&path) {
                Ok(()) => "Opened in text editor".to_owned(),
                Err(error) => format!("Could not open in text editor: {error:#}"),
            };
            if let Some(Overlay::LogPath(state)) = app.overlay.modal_mut() {
                state.feedback = Some(feedback);
            }
        }
        Some(After::View(path)) => {
            app.overlay.close();
            app.shell
                .show_logs(LogsView::load_file(LogKind::Brain, &path));
            app.shell.focus_tasks();
        }
        None => {}
```

with:

```rust
/// Enter copies the path of the highlighted file, and so does `c`.
pub(crate) fn handle_log_path_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::LogPath(state)) = app.overlay.modal_mut() else {
        return;
    };
    if is_closing(key) || *key == KeyCode::Char('q').into() {
        app.overlay.close();
        return;
    }
    let command = match state.list.handle_key(key) {
        BlockListOutcome::Chosen(_) => 'c',
        BlockListOutcome::Ignored if key.modifiers.is_empty() => {
            key.code.as_char().unwrap_or_default()
        }
        _ => return,
    };
    let Some(path) = state.selected_path().map(ToOwned::to_owned) else {
        return;
    };
    match command {
        'c' => {
            state.copy_status = LogCopyStatus::for_path(&path);
            state.feedback = None;
        }
        'o' => state.feedback = Some(open_in_editor(&path)),
        'v' => app.show_log_file(&path),
        _ => {}
    }
}

/// Opens a file in the text editor, and says what came of it.
pub(super) fn open_in_editor(path: &Path) -> String {
    match crate::open_target::open_text_file(path) {
        Ok(()) => "Opened in text editor".to_owned(),
        Err(error) => format!("Could not open in text editor: {error:#}"),
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
//! Captive keys for the Search-brain-logs modal. Plain letters always edit
//! the filter; commands live on Enter and Ctrl/Alt chords only.

use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyModifiers};

use crate::tui::App;
use crate::tui::logs_view::{LogKind, LogsView};
```

with:

```rust
//! The keys of the search over the log files. Letters always edit the filter:
//! commands are on Enter and on chords.

use avandar_tui_kit::widgets::command::KeyChord;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::log_path::open_in_editor;
use super::short_lists::is_closing;
use crate::tui::App;
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
enum After {
    Copy(PathBuf),
    Open(PathBuf),
    View(PathBuf),
}

pub(crate) fn handle_log_search_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    let after = {
        let Some(Overlay::LogSearch(state)) = app.overlay.modal_mut() else {
            return;
        };
        match key.code {
            KeyCode::Esc => {
                app.overlay.close();
                return;
            }
            KeyCode::Char('c' | 'C') if ctrl => {
                app.overlay.close();
                return;
            }
            KeyCode::Enter => state
                .selected_path()
                .map(|path| After::View(path.to_path_buf())),
            KeyCode::Char('o' | 'O') if ctrl => state
                .selected_path()
                .map(|path| After::Open(path.to_path_buf())),
            KeyCode::Char('y' | 'Y') if ctrl => state
                .selected_path()
                .map(|path| After::Copy(path.to_path_buf())),
            KeyCode::Char('c' | 'C') if alt => state
                .selected_path()
                .map(|path| After::Copy(path.to_path_buf())),
            KeyCode::Up => {
                state.move_up();
                None
            }
            KeyCode::Char('k' | 'K' | 'p' | 'P') if ctrl => {
                state.move_up();
                None
            }
            KeyCode::Down => {
                state.move_down();
                None
            }
            KeyCode::Char('j' | 'J' | 'n' | 'N') if ctrl => {
                state.move_down();
                None
            }
            KeyCode::PageUp => {
                state.page_up();
                None
            }
            KeyCode::PageDown => {
                state.page_down();
                None
            }
            KeyCode::Char('u' | 'U') if ctrl => {
                state.clear_query();
                None
            }
            KeyCode::Char('w' | 'W') if ctrl => {
                state.delete_word();
                None
            }
            KeyCode::Backspace => {
                state.pop_char();
                None
            }
            KeyCode::Char(character)
                if !key.modifiers.intersects(
                    KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                ) && !character.is_control() =>
            {
                state.push_char(character);
                None
            }
            _ => None,
        }
    };
    match after {
        Some(After::Copy(path)) => {
            let feedback = LogCopyStatus::for_path(&path).line();
            if let Some(Overlay::LogSearch(state)) = app.overlay.modal_mut() {
                state.feedback = Some(feedback);
            }
        }
        Some(After::Open(path)) => {
            let feedback = match crate::open_target::open_text_file(&path) {
                Ok(()) => "Opened in text editor".to_owned(),
                Err(error) => format!("Could not open in text editor: {error:#}"),
            };
            if let Some(Overlay::LogSearch(state)) = app.overlay.modal_mut() {
                state.feedback = Some(feedback);
            }
        }
        Some(After::View(path)) => {
            app.overlay.close();
            app.shell
                .show_logs(LogsView::load_file(LogKind::Brain, &path));
            app.shell.focus_tasks();
        }
        None => {}
```

with:

```rust
const ALT_C: KeyChord = KeyChord::new(KeyCode::Char('c'), KeyModifiers::ALT);

pub(crate) fn handle_log_search_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::LogSearch(state)) = app.overlay.modal_mut() else {
        return;
    };
    if is_closing(key) {
        app.overlay.close();
        return;
    }
    let views = key.code == KeyCode::Enter;
    let opens = KeyChord::ctrl('o').matches(key);
    let copies = KeyChord::ctrl('y').matches(key) || ALT_C.matches(key);
    if !(views || opens || copies) {
        state.handle_key(key);
        return;
    }
    let Some(path) = state.selected_path().map(ToOwned::to_owned) else {
        return;
    };
    if views {
        app.show_log_file(&path);
    } else if opens {
        state.feedback = Some(open_in_editor(&path));
    } else {
        state.feedback = Some(LogCopyStatus::for_path(&path).line());
```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
        ModalInput::LinkPicker => handle_link_picker_key(app, k, ctrl),
        ModalInput::AssigneeFilter => handle_assignee_filter_key(app, k, ctrl),
```

with:

```rust
        ModalInput::LinkPicker => handle_link_picker_key(app, k),
        ModalInput::AssigneeFilter => handle_assignee_filter_key(app, k),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
    /// The filter of the command palette, of the task picker or of the entry
    /// picker.
```

with:

```rust
    /// The filter of the command palette, of the task picker, of the entry picker
    /// or of the search over the log files.
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        | ModalInput::EntryTargetPicker => Some(TextTarget::PickerFilter),
        ModalInput::CaptureNote
        | ModalInput::Share
        | ModalInput::ManualSessionRename
        | ModalInput::LogSearch => Some(TextTarget::Modal(false)),
```

with:

```rust
        | ModalInput::EntryTargetPicker
        | ModalInput::LogSearch => Some(TextTarget::PickerFilter),
        ModalInput::CaptureNote | ModalInput::Share | ModalInput::ManualSessionRename => {
            Some(TextTarget::Modal(false))
        }
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        Some(Overlay::EntryTargetPicker(picker)) => picker.picker_mut().handle_paste(text),
```

with:

```rust
        Some(Overlay::EntryTargetPicker(picker)) => picker.picker_mut().handle_paste(text),
        Some(Overlay::LogSearch(state)) => state.handle_paste(text),
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
            TaskLinksPlan::Open { url } => {
                let flash = self.open_url(&url);
                self.status.set_flash(flash);
            }
```

with:

```rust
            TaskLinksPlan::Open { url } => self.open_link(&url),
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
    /// Open the link-picker's highlighted URL and close the modal. No-op
    /// when no picker is open or it somehow has no selection.
    pub(crate) fn open_selected_link(&mut self) {
        let Some(url) = self
            .overlay
            .modal()
            .and_then(Overlay::picked_link_url)
            .map(str::to_owned)
        else {
            return;
        };
        let flash = self.open_url(&url);
        self.status.set_flash(flash);
        self.overlay.close();
```

with:

```rust
    pub(crate) fn open_link(&mut self, url: &str) {
        let flash = self.open_url(url);
        self.status.set_flash(flash);
```

In `src/tui/app_actions/logs.rs`, replace:

```rust
use crate::logging::{ProcessRole, SessionLogFile};
```

with:

```rust
use crate::logging::{ProcessRole, SessionLogFile};
use crate::tui::logs_view::{LogKind, LogsView};
```

In `src/tui/app_actions/logs.rs`, replace:

```rust

    fn session_log_files(&self) -> Vec<SessionLogFile> {
```

with:

```rust

    /// Closes the open window and shows one log file in the logs view.
    pub(crate) fn show_log_file(&mut self, path: &Path) {
        self.overlay.close();
        self.shell
            .show_logs(LogsView::load_file(LogKind::Brain, path));
        self.shell.focus_tasks();
    }

    fn session_log_files(&self) -> Vec<SessionLogFile> {
```

- [ ] **Step 7: Follow in the tests**

In `src/tui/tests/assignment.rs`, delete:

```rust
use crate::tui::modal_state::AssigneeFilterState;
```

In `src/tui/tests/assignment.rs`, delete:

```rust
}

#[test]
fn assignee_filter_picker_exposes_all_members_and_the_clear_choice() {
    let wife = UserId::parse("wife").expect("valid user id");
    let mut picker =
        AssigneeFilterState::new(&[user("pablo", "Pablo"), user("wife", "Wife")], Some(&wife));

    assert_eq!(
        picker.rows(),
        ["All assignees", "Pablo (pablo)", "Wife (wife)"]
    );
    assert_eq!(picker.selected(), 2);
    assert_eq!(picker.selected_user(), Some(wife));

    picker.move_up();
    picker.move_up();
    assert_eq!(picker.selected(), 0);
    assert_eq!(picker.selected_user(), None);
    picker.move_down();
    assert_eq!(
        picker.selected_user(),
        Some(UserId::parse("pablo").expect("valid user id"))
    );
}

#[test]
fn assignee_filter_picker_number_selection_is_one_based_and_bounded() {
    let mut picker = AssigneeFilterState::new(&[user("pablo", "Pablo")], None);

    assert!(picker.select_number(2));
    assert_eq!(
        picker.selected_user(),
        Some(UserId::parse("pablo").expect("valid user id"))
    );
    assert!(!picker.select_number(3));
    assert_eq!(picker.selected(), 1);
```

In `src/tui/tests/links.rs`, replace:

```rust
//! Tests for link extraction/classification and the link-picker modal.

use crate::tui::links::{Link, extract_urls};
use crate::tui::modal_state::{FlashKind, LinkPickerState};
```

with:

```rust
//! Tests for finding links and opening them.

use crate::tui::links::extract_urls;
use crate::tui::modal_state::FlashKind;
```

In `src/tui/tests/links.rs`, delete:

```rust

// --- LinkPickerState ---

fn picker_with(n: usize) -> LinkPickerState {
    let links = (0..n)
        .map(|i| Link {
            label: format!("L{i}"),
            url: format!("https://e{i}.com"),
        })
        .collect();
    LinkPickerState::new("T1".to_owned(), links)
}

#[test]
fn link_picker_navigation_clamps_at_both_ends() {
    let mut p = picker_with(3);
    assert_eq!(p.selected(), 0);
    p.move_up(); // clamped at top
    assert_eq!(p.selected(), 0);
    p.move_down();
    p.move_down();
    p.move_down(); // clamped at bottom (2)
    assert_eq!(p.selected(), 2);
    assert_eq!(p.selected_url(), Some("https://e2.com"));
}

#[test]
fn link_picker_select_number_jumps_one_based_and_rejects_out_of_range() {
    let mut p = picker_with(3);
    assert!(p.select_number(2));
    assert_eq!(p.selected(), 1);
    assert!(!p.select_number(0)); // no zero row
    assert!(!p.select_number(4)); // past the end
    assert_eq!(p.selected(), 1); // unchanged by the rejects
}
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
fn the_log_path_state_selects_the_current_file_and_moves() {
    let mut state = LogPathModalState::new(
```

with:

```rust
fn the_file_being_written_is_the_first_one() {
    let state = LogPathModalState::new(
```

In `src/tui/tests/log_modals.rs`, delete:

```rust
    assert_eq!(state.selected(), 0, "the current file sorts to the top row");
```

In `src/tui/tests/log_modals.rs`, delete:

```rust
    state.move_down();
    assert_eq!(state.selected(), 1);
    state.move_down();
    assert_eq!(state.selected(), 2);
    state.move_down();
    assert_eq!(state.selected(), 2, "selection clamps at the last row");
    state.move_up();
    assert_eq!(state.selected(), 1);
    assert!(state.select_number(1));
    assert_eq!(state.selected(), 0);
    assert!(!state.select_number(9));
    state.jump_last();
    assert_eq!(state.selected(), 2);
    state.jump_first();
    assert_eq!(state.selected(), 0);
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let state = LogPathModalState::new(
        vec![session_file(path, ProcessRole::Tui, true)],
```

with:

```rust
    let mut state = LogPathModalState::new(
        vec![session_file(path, ProcessRole::Tui, true)],
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let screen = screen_text(140, 16, |frame| {
        draw_log_path(frame, &create_dark_theme(), &state, frame.area());
```

with:

```rust
    let screen = screen_text(140, 16, |frame| {
        draw_log_path(frame, &create_dark_theme(), &mut state, frame.area());
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    assert!(screen.contains("Enter/c: copy"), "{screen}");
    assert!(screen.contains("Esc: close"), "{screen}");

    let failed = LogPathModalState::new(
```

with:

```rust
    assert!(screen.contains("Enter or c copy"), "{screen}");
    assert!(screen.contains("Esc close"), "{screen}");

    let mut failed = LogPathModalState::new(
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        draw_log_path(frame, &create_dark_theme(), &failed, frame.area());
```

with:

```rust
        draw_log_path(frame, &create_dark_theme(), &mut failed, frame.area());
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
fn a_multi_file_modal_badges_the_current_file() {
    let state = LogPathModalState::new(
```

with:

```rust
fn a_multi_file_modal_badges_the_current_file() {
    let mut state = LogPathModalState::new(
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let screen = screen_text(120, 18, |frame| {
        draw_log_path(frame, &create_dark_theme(), &state, frame.area());
```

with:

```rust
    let screen = screen_text(120, 18, |frame| {
        draw_log_path(frame, &create_dark_theme(), &mut state, frame.area());
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let mut state = LogSearchState::new(vec![today_entry, server_entry]);
    assert_eq!(state.filtered_entries().len(), 2);

    // Plain letters edit the filter; they never act as commands.
    for character in "server".chars() {
        state.push_char(character);
    }
    assert_eq!(state.query(), "server");
    let filtered = state.filtered_entries();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].role, ProcessRole::Server);

    state.clear_query();
    assert_eq!(state.filtered_entries().len(), 2);
    for character in "family".chars() {
        state.push_char(character);
    }
    assert_eq!(state.filtered_entries()[0].workspace, "family");

    state.clear_query();
    for character in "2026-12-06".chars() {
        state.push_char(character);
    }
    assert_eq!(state.filtered_entries().len(), 1);
    assert!(state.filtered_entries()[0].active);

    state.clear_query();
    state.move_down();
    assert_eq!(state.selected(), 1);
    assert_eq!(
        state.selected_entry().map(|entry| entry.role),
        Some(ProcessRole::Server)
    );
    state.pop_char();
    assert_eq!(state.query(), "");
```

with:

```rust
    let entries = vec![today_entry, server_entry];
    let find = |query: &str| -> Vec<String> {
        let mut state = LogSearchState::new(entries.clone());
        state.handle_paste(query);
        state
            .shown_entries()
            .map(|entry| entry.workspace.clone())
            .collect()
    };

    assert_eq!(find(""), ["brain", "family"]);
    assert_eq!(find("server"), ["family"]);
    assert_eq!(find("family"), ["family"]);
    assert_eq!(find("2026-12-06"), ["brain"]);
    assert_eq!(find("p99"), ["family"]);
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let state = LogSearchState::new(vec![log_entry(
```

with:

```rust
    let mut state = LogSearchState::new(vec![log_entry(
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        draw_log_search(frame, &create_dark_theme(), &state, frame.area());
```

with:

```rust
        draw_log_search(frame, &create_dark_theme(), &mut state, frame.area());
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    assert!(screen.contains("Enter: view"), "{screen}");
    assert!(screen.contains("^Y: copy path"), "{screen}");
```

with:

```rust
    assert!(screen.contains("Enter view"), "{screen}");
    assert!(screen.contains("Ctrl+Y copy path"), "{screen}");
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    "日本"
        .chars()
        .for_each(|character| state.push_char(character));
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 20)).unwrap();
    terminal
        .draw(|frame| draw_log_search(frame, &create_dark_theme(), &state, frame.area()))
        .unwrap();
    // The modal's margin and border, the " > " prompt, then four cells.
    let cursor = terminal.get_cursor_position().unwrap();
    assert_eq!(cursor.x, 2 + 1 + 3 + 4);
```

with:

```rust
    state.handle_paste("日本");
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 20)).unwrap();
    terminal
        .draw(|frame| draw_log_search(frame, &create_dark_theme(), &mut state, frame.area()))
        .unwrap();
    // The modal's margin and border, the "> " prompt, then four cells.
    let cursor = terminal.get_cursor_position().unwrap();
    assert_eq!(cursor.x, 2 + 1 + 2 + 4);
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let path = format!("/logs/{}.log", "日本語".repeat(8));
    let state = LogPathModalState::new(
```

with:

```rust
    let path = format!("/logs/{}.log", "日本語".repeat(8));
    let mut state = LogPathModalState::new(
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        .draw(|frame| draw_log_path(frame, &create_dark_theme(), &state, frame.area()))
```

with:

```rust
        .draw(|frame| draw_log_path(frame, &create_dark_theme(), &mut state, frame.area()))
```

- [ ] **Step 8: Watch them pass**

```sh
cargo test --profile fast-test --lib -- tests::short_lists tests::log_search assignment links log_modals overlay session_close session_rename paste
cargo test --profile fast-test --test tui_overlay_architecture --test tui_dependencies_architecture --test tui_construction_boundary
```

Expected: PASS.

- [ ] **Step 9: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
  chords keep their use while a filter is typed.
```

with:

```markdown
  chords keep their use while a filter is typed.
- `lists.rs` has the keys of a window with a short list. They are fewer than the
  toolkit's own: no stray letter answers or closes.
```

In `docs/architecture.md`, replace:

```markdown
`app_*`, `shell`) are the tasks view's. The assignee picker has its own
`draw_assignee` module so the shared-workspace overlay stays separate from the
general confirm, link, and brain-input modal renderer.
```

with:

```markdown
`app_*`, `shell`) are the tasks view's. The windows with a short list are in
three files of one name: `short_lists.rs` makes the rows, `handlers/short_lists.rs`
runs what a key chooses, and `draw/short_lists.rs` draws. Links and assignees are
the toolkit's `QuickPickState`. The sessions are a `BlockListState`, because a
warning beside a title keeps its color. `log_lists.rs` does the same for the
files of a run, two rows each, and for the search over all logs, which puts a
`FilterState` above its list and keeps brain's own matching of dates and roles.
```

In `docs/architecture.md`, replace:

```markdown
rounded, cyan-accent renderers live under `draw_modals/`.
```

with:

```markdown
picker's keys and rows are those of every short list, and the renderer of the
rename input is under `draw_modals/`.
```

In `docs/glossary.md`, replace:

```markdown
| **link picker** | The numbered list of a task's openable links (`Ctrl+O`). | `LinkPickerState` |
```

with:

```markdown
| **link picker** | The numbered list of a task's openable links (`Ctrl+O`). | `LinkPickerState`; `src/tui/short_lists.rs` |
```

In `docs/keybindings.md`, replace:

```markdown
The Rename and Close pickers accept Up/Down and `Ctrl+K`/`Ctrl+J` navigation.
```

with:

```markdown
The Rename and Close pickers move like every short list (see "Overlay modals").
A digit does nothing in them: closing by a number would end a session by accident.
```

In `docs/keybindings.md`, replace:

```markdown
- **Link picker** (`Ctrl+O`, ≥ 2 links) — numbered; digit opens, `Enter` opens highlighted.
- **Assignee filter** (shared-workspace palette row): numbered portable
  members plus **All assignees**; digit or `Enter` applies, `Esc` closes. The
```

with:

```markdown
- **Short lists** (links, assignees, sessions to close or rename, the files of
  **Copy current log path**): `↑`/`↓`, `j`/`k` and `Ctrl+J`/`Ctrl+K` move,
  `PgUp`/`PgDn` move by the rows shown, `Home`/`g` and `End`/`G` go to the first
  and the last row. Only `Enter`, and a digit where a list below says so, answers.
  Only `Esc` and `Ctrl+C` close. Space, `→`, `l` and `d` do not answer, and `←`,
  `h`, `a` and `Backspace` do not close.
- **Link picker** (`Ctrl+O`, ≥ 2 links): `1` to `9` open that link at once.
- **Assignee filter** (shared-workspace palette row): portable members plus
  **All assignees**; `1` to `9` apply that row at once. The
```

In `docs/keybindings.md`, replace:

```markdown
| `j` / `↓` | Select the next session file (multi-file list) |
| `k` / `↑` | Select the previous session file |
| `g` / `G` | Select the first / last session file |
| `1` to `9` | Select session file by number |
```

with:

```markdown
| `j` / `↓`, `k` / `↑` | Highlight the next / previous session file |
| `g` / `Home`, `G` / `End` | Highlight the first / last session file |
| `PgUp` / `PgDn` | Move by the rows shown |
| `1` to `9` | Highlight the session file with that number |
```

In `docs/keybindings.md`, replace:

```markdown
| Characters, `Backspace` | Edit the filter query |
| `Ctrl-U` | Clear the filter query |
| `Ctrl-W` | Delete the previous filter word |
| `↑` / `↓`, `Ctrl-K` / `Ctrl-J`, `Ctrl-P` / `Ctrl-N` | Move the selection up / down |
| `PgUp` / `PgDn` | Move the selection by a page |
```

with:

```markdown
| Characters, a paste | Go in at the cursor |
| `←` / `→` | Move the cursor in the query |
| `Backspace` / `Ctrl-W` / `Ctrl-U` | Delete the character, the word, or everything before the cursor. In an empty query they do nothing |
| `↑` / `↓`, `Ctrl-K` / `Ctrl-J`, `Ctrl-P` / `Ctrl-N` | Move the highlight up / down |
| `PgUp` / `PgDn` | Move by the rows shown |
| `Home` / `End` | Highlight the first / last file |
```

In `docs/testing.md`, replace:

```markdown
  its end.
```

with:

```markdown
  its end.
- **The windows with a short list** (`tui/app_brain/tests/short_lists.rs` and
  `log_search.rs`). In the whole app: which keys move, which answer, and that no
  stray letter or digit opens a link, closes a session or leaves a window. A
  query over the logs changed in the middle, and `today` in it.
```

- [ ] **Step 10: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs
git commit -m "refactor: show the short lists with the toolkit (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: The first-run checklist

**Files:** Create `src/personalization/checklist/tests.rs`. Change
`src/personalization/checklist/mod.rs`, `src/personalization/checklist/run.rs`,
`src/personalization/checklist/run/tests.rs`, 3 files in `docs/`.

- [ ] **Step 1: Write the failing tests**

The new file replaces the tests at the end of `mod.rs`. The two new tests in
`run/tests.rs` run the checklist in a terminal of their own.

In `src/personalization/checklist/mod.rs`, replace:

```rust
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::empty())
    }

    fn ident(s: &str) -> Option<String> {
        let t = s.trim().to_lowercase();
        (!t.is_empty()).then_some(t)
    }

    fn sample() -> Checklist {
        Checklist::new(
            "Namespaces",
            &["work".to_owned(), "personal".to_owned(), "pole".to_owned()],
            ident,
        )
    }

    #[test]
    fn starts_all_checked_in_order() {
        let c = sample();
        assert!(c.items.iter().all(|i| i.checked));
        assert_eq!(c.result(), ["work", "personal", "pole"]);
    }

    #[test]
    fn space_toggles_the_row_under_the_cursor() {
        let mut c = sample();
        assert_eq!(c.handle_key(key(KeyCode::Char(' '))), Outcome::Continue);
        // "work" (cursor 0) is now unchecked.
        assert_eq!(c.result(), ["personal", "pole"]);
        c.handle_key(key(KeyCode::Char(' '))); // toggle back on
        assert_eq!(c.result(), ["work", "personal", "pole"]);
    }

    #[test]
    fn cursor_moves_and_clamps() {
        let mut c = sample();
        c.handle_key(key(KeyCode::Up)); // clamps at 0
        assert_eq!(c.cursor, 0);
        c.handle_key(key(KeyCode::Down));
        c.handle_key(key(KeyCode::Down));
        c.handle_key(key(KeyCode::Down)); // clamps at last
        assert_eq!(c.cursor, 2);
        // Toggle the last row off.
        c.handle_key(key(KeyCode::Char(' ')));
        assert_eq!(c.result(), ["work", "personal"]);
    }

    #[test]
    fn create_new_parses_tolerantly_dedupes_and_appends_checked() {
        let mut c = sample();
        c.handle_key(key(KeyCode::Char('a')));
        assert!(c.create_buffer().is_some());
        for ch in "avandar,, work; side project".chars() {
            c.handle_key(key(KeyCode::Char(ch)));
        }
        assert_eq!(c.create_buffer(), Some("avandar,, work; side project"));
        c.handle_key(key(KeyCode::Enter));
        assert!(c.create_buffer().is_none());
        // "work" already existed (no dup); "avandar", "side", "project" added.
        assert_eq!(
            c.result(),
            ["work", "personal", "pole", "avandar", "side", "project"]
        );
    }

    #[test]
    fn create_escape_discards_the_buffer() {
        let mut c = sample();
        c.handle_key(key(KeyCode::Char('a')));
        c.handle_key(key(KeyCode::Char('x')));
        c.handle_key(key(KeyCode::Esc));
        assert!(c.create_buffer().is_none());
        assert_eq!(c.result(), ["work", "personal", "pole"]); // unchanged
    }

    #[test]
    fn backspace_edits_the_create_buffer() {
        let mut c = sample();
        c.handle_key(key(KeyCode::Char('a')));
        for ch in "abz".chars() {
            c.handle_key(key(KeyCode::Char(ch)));
        }
        c.handle_key(key(KeyCode::Backspace));
        assert_eq!(c.create_buffer(), Some("ab"));
    }

    #[test]
    fn enter_confirms_and_esc_cancels_in_browse() {
        let mut c = sample();
        assert_eq!(c.handle_key(key(KeyCode::Enter)), Outcome::Confirm);
        assert_eq!(c.handle_key(key(KeyCode::Esc)), Outcome::Cancel);
    }

    #[test]
    fn ctrl_c_cancels() {
        let mut c = sample();
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(c.handle_key(ctrl_c), Outcome::Cancel);
    }
}
```

with:

```rust
mod tests;
```

Create `src/personalization/checklist/tests.rs`:

```rust
use super::{Checklist, Outcome};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(checklist: &mut Checklist, code: KeyCode) -> Outcome {
    checklist.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn press_ctrl(checklist: &mut Checklist, letter: char) -> Outcome {
    checklist.handle_key(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL))
}

fn type_keys(checklist: &mut Checklist, keys: &str) {
    for character in keys.chars() {
        press(checklist, KeyCode::Char(character));
    }
}

/// A checklist with `work`, `personal` and `pole`, which keeps items in lower
/// case.
fn create_checklist() -> Checklist {
    let items = ["work", "personal", "pole"].map(str::to_owned);
    Checklist::new("Namespaces", &items, |item| Some(item.to_lowercase()))
}

#[test]
fn every_row_is_checked_at_first_and_space_changes_the_highlighted_one() {
    let mut checklist = create_checklist();
    assert_eq!(checklist.result(), ["work", "personal", "pole"]);
    type_keys(&mut checklist, " ");
    assert_eq!(checklist.result(), ["personal", "pole"]);
    type_keys(&mut checklist, " ");
    assert_eq!(checklist.result(), ["work", "personal", "pole"]);
}

#[test]
fn the_highlight_stops_at_the_ends_and_goes_to_them_at_once() {
    let mut checklist = create_checklist();
    press(&mut checklist, KeyCode::Up);
    type_keys(&mut checklist, "jjjj ");
    assert_eq!(checklist.result(), ["work", "personal"]);
    type_keys(&mut checklist, " g G ");
    assert_eq!(checklist.result(), ["personal"]);
    press(&mut checklist, KeyCode::Home);
    type_keys(&mut checklist, " ");
    assert_eq!(checklist.result(), ["work", "personal"]);
}

#[test]
fn new_items_are_split_and_a_double_changes_nothing() {
    let mut checklist = create_checklist();
    type_keys(&mut checklist, " a");
    type_keys(&mut checklist, "Avandar,, work; side project side");
    assert_eq!(press(&mut checklist, KeyCode::Enter), Outcome::Continue);
    // `work` is there already, and stays unchecked.
    let expected = ["personal", "pole", "avandar", "side", "project"];
    assert_eq!(checklist.result(), expected);
}

#[test]
fn new_items_can_be_changed_where_the_cursor_is() {
    let mut checklist = create_checklist();
    type_keys(&mut checklist, "agm");
    press(&mut checklist, KeyCode::Left);
    type_keys(&mut checklist, "y");
    press(&mut checklist, KeyCode::Enter);
    assert_eq!(checklist.result(), ["work", "personal", "pole", "gym"]);
}

#[test]
fn ctrl_c_closes_the_line_first_and_then_the_checklist() {
    let mut checklist = create_checklist();
    type_keys(&mut checklist, "agym");
    assert_eq!(press_ctrl(&mut checklist, 'c'), Outcome::Continue);
    assert_eq!(checklist.result(), ["work", "personal", "pole"]);
    // The line is closed: a letter is a key again, not text.
    type_keys(&mut checklist, " ");
    assert_eq!(checklist.result(), ["personal", "pole"]);
    assert_eq!(press_ctrl(&mut checklist, 'c'), Outcome::Cancel);
}

#[test]
fn esc_closes_the_line_and_backspace_in_an_empty_one_does_not() {
    let mut checklist = create_checklist();
    type_keys(&mut checklist, "ax");
    press(&mut checklist, KeyCode::Backspace);
    press(&mut checklist, KeyCode::Backspace);
    type_keys(&mut checklist, "q");
    assert_eq!(press(&mut checklist, KeyCode::Esc), Outcome::Continue);
    assert_eq!(checklist.result(), ["work", "personal", "pole"]);
    assert_eq!(press(&mut checklist, KeyCode::Esc), Outcome::Cancel);
}

#[test]
fn only_enter_confirms_and_no_other_letter_leaves() {
    let mut checklist = create_checklist();
    for letter in "hld".chars() {
        let outcome = press(&mut checklist, KeyCode::Char(letter));
        assert_eq!(outcome, Outcome::Continue, "{letter}");
    }
    for code in [KeyCode::Left, KeyCode::Right, KeyCode::Backspace] {
        assert_eq!(press(&mut checklist, code), Outcome::Continue, "{code:?}");
    }
    assert_eq!(press(&mut checklist, KeyCode::Enter), Outcome::Confirm);
    let quit = press(&mut checklist, KeyCode::Char('q'));
    assert_eq!(quit, Outcome::Cancel);
}
```

In `src/personalization/checklist/run/tests.rs`, replace:

```rust
#[test]
fn without_a_terminal_nothing_is_drawn_and_nothing_is_chosen() {
```

with:

```rust
#[test]
fn the_line_for_new_items_is_at_the_top_and_nothing_has_a_frame() {
    if choose_in_the_child() {
        return;
    }

    let run = run_test_on_a_terminal(
        "personalization::checklist::run::tests::the_line_for_new_items_is_at_the_top_and_nothing_has_a_frame",
        CHILD,
        &ChildTerminal::WithKeys(b"ax\x03\r\r"),
    );

    assert!(run.is_success);
    // The cursor stands behind the letter in the second row.
    assert!(run.output.contains("\x1b[2;7H"), "{:?}", run.output);
    assert!(!run.output.contains("┌"));
    assert!(run.output.contains(r#"chosen: Some(["alpha", "beta"])"#));
}

#[test]
fn pasted_items_become_rows() {
    if choose_in_the_child() {
        return;
    }

    let run = run_test_on_a_terminal(
        "personalization::checklist::run::tests::pasted_items_become_rows",
        CHILD,
        &ChildTerminal::WithKeys(b"a\x1b[200~gym\nshop\x1b[201~\r\r"),
    );

    assert!(run.is_success);
    let choice = r#"chosen: Some(["alpha", "beta", "gym", "shop"])"#;
    assert!(run.output.contains(choice), "{:?}", run.output);
}

#[test]
fn without_a_terminal_nothing_is_drawn_and_nothing_is_chosen() {
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib checklist
```

Expected: FAIL, 5 tests:
`the_highlight_stops_at_the_ends_and_goes_to_them_at_once`,
`new_items_can_be_changed_where_the_cursor_is`,
`ctrl_c_closes_the_line_first_and_then_the_checklist`,
`the_line_for_new_items_is_at_the_top_and_nothing_has_a_frame` and
`pasted_items_become_rows`.

- [ ] **Step 3: Keep the rows in the toolkit's list**

`handle_key` asks the line for new items first, while it is open.

In `src/personalization/checklist/mod.rs`, replace:

```rust
//! An interactive toggle-checklist for choosing a set of items (namespaces,
//! task tags) during onboarding and `brain config set`.
//!
//! Everything here is a **pure state machine** (`Checklist` + `handle_key`),
//! tested by feeding synthetic key events and asserting state — the same
//! pure/impure split the menu uses. The raw-mode `/dev/tty` rendering lives in
//! [`run`], a thin shell.
//!
//! Items start all-checked (the "default to all selected" rule). Space toggles
//! the row under the cursor; `a` opens a free-text line to *create new* items,
//! parsed tolerantly (commas/semicolons/whitespace, per-item normalize, dedupe);
//! Enter confirms; Esc cancels.
```

with:

```rust
//! A checklist for choosing a set of items (namespaces, task tags) during
//! onboarding and in `brain config set`.
//!
//! The rows, the highlight and the keys are the toolkit's `ChecklistState`. brain
//! has the line for new items above them: it splits what was typed at commas,
//! semicolons and spaces, brings each item into its stored form, and leaves out
//! what is there already. [`Checklist`] decides everything without a terminal;
//! [`run`] draws it on one.
//!
//! Every item is checked at first. Space changes the highlighted one, `a` opens
//! the line, Enter saves, and Esc, `q` and Ctrl+C cancel. In the line, Esc and
//! Ctrl+C close only the line.
```

In `src/personalization/checklist/mod.rs`, replace:

```rust
use std::collections::BTreeSet;

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use anyhow::Result;
use avandar_tui_kit::widgets::command::{KeyChord, ListSettings};
use avandar_tui_kit::widgets::pick::{
    ChecklistOutcome, ChecklistRow, ChecklistState, FilterOutcome, FilterState,
};
use crossterm::event::{KeyCode, KeyEvent};

use crate::tui::keymap::create_list_keys;
```

In `src/personalization/checklist/mod.rs`, delete:

```rust
/// One row: a label and whether it's selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Mode {
    Browse,
    /// Typing new items into a free-text buffer.
    Create(String),
}

```

In `src/personalization/checklist/mod.rs`, replace:

```rust
    /// Stay in the widget.
    Continue,
    /// The user accepted the current selection (Enter in browse mode).
    Confirm,
    /// The user aborted (Esc/q/Ctrl-C in browse mode).
```

with:

```rust
    /// Stay in the checklist.
    Continue,
    /// Enter: what is checked is the answer.
    Confirm,
    /// Nothing changes.
```

In `src/personalization/checklist/mod.rs`, replace:

```rust
/// The checklist state: the rows, the cursor, the input mode, and the
/// per-item normalizer used when creating new entries.
pub struct Checklist {
    pub title: String,
    pub items: Vec<Item>,
    pub cursor: usize,
    mode: Mode,
```

with:

```rust
/// The rows, and the line for new ones.
pub struct Checklist {
    title: String,
    list: ChecklistState<String>,
    /// It is being typed into while it is open.
    new_items: FilterState,
```

In `src/personalization/checklist/mod.rs`, replace:

```rust
    /// checked. `normalize` canonicalizes tokens typed via *create new*.
```

with:

```rust
    /// checked. `normalize` gives a typed item its stored form, or refuses it.
```

In `src/personalization/checklist/mod.rs`, replace:

```rust
        let items = initial
            .iter()
            .map(|l| Item {
                label: l.clone(),
                checked: true,
            })
            .collect();
        Self {
            title: title.into(),
            items,
            cursor: 0,
            mode: Mode::Browse,
```

with:

```rust
        let rows = initial.iter().cloned().map(create_row).collect();
        // The title row of the list is empty: the line for new items goes there.
        let list = ChecklistState::new("", rows);
        Self {
            title: title.into(),
            list: list.with_settings(ListSettings::new(create_list_keys())),
            new_items: FilterState::new(),
```

In `src/personalization/checklist/mod.rs`, replace:

```rust
    /// The current *create new* buffer, if creating.
    #[must_use]
    pub fn create_buffer(&self) -> Option<&str> {
        match &self.mode {
            Mode::Create(s) => Some(s),
            Mode::Browse => None,
        }
    }

    /// The selected labels, in row order.
    #[must_use]
    pub fn result(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|i| i.checked)
            .map(|i| i.label.clone())
            .collect()
    }

    /// Advance the state machine by one key. Returns whether to continue,
    /// confirm, or cancel.
    pub fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        match &self.mode {
            Mode::Browse => self.handle_browse(key),
            Mode::Create(_) => {
                self.handle_create(key);
                Outcome::Continue
            }
        }
    }

    fn handle_browse(&mut self, key: KeyEvent) -> Outcome {
        let ctrl_c =
            key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            _ if ctrl_c => Outcome::Cancel,
            KeyCode::Up | KeyCode::Char('k') => {
                self.cursor = self.cursor.saturating_sub(1);
                Outcome::Continue
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if !self.items.is_empty() {
                    self.cursor = (self.cursor + 1).min(self.items.len() - 1);
                }
                Outcome::Continue
            }
            KeyCode::Char(' ') => {
                if let Some(it) = self.items.get_mut(self.cursor) {
                    it.checked = !it.checked;
                }
                Outcome::Continue
            }
            KeyCode::Char('a') => {
                self.mode = Mode::Create(String::new());
                Outcome::Continue
            }
            KeyCode::Enter => Outcome::Confirm,
            KeyCode::Esc | KeyCode::Char('q') => Outcome::Cancel,
```

with:

```rust
    /// The checked items, in row order.
    #[must_use]
    pub fn result(&self) -> Vec<String> {
        let checked = self.list.rows().iter().filter(|row| row.is_checked);
        checked.map(|row| row.value.clone()).collect()
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        if self.new_items.is_typing() {
            self.type_new_items(&key);
            return Outcome::Continue;
        }
        if KeyChord::character('a').matches(&key) {
            self.new_items.start();
            return Outcome::Continue;
        }
        match self.list.handle_key(&key) {
            ChecklistOutcome::Confirmed(_) => Outcome::Confirm,
            ChecklistOutcome::Cancelled => Outcome::Cancel,
```

In `src/personalization/checklist/mod.rs`, replace:

```rust
    fn handle_create(&mut self, key: KeyEvent) {
        // Take ownership of the buffer to satisfy the borrow checker.
        let Mode::Create(mut buf) = std::mem::replace(&mut self.mode, Mode::Browse) else {
            return;
        };
        match key.code {
            KeyCode::Enter => {
                self.commit_created(&buf);
                self.mode = Mode::Browse;
            }
            KeyCode::Esc => {
                self.mode = Mode::Browse; // discard
            }
            KeyCode::Backspace => {
                buf.pop();
                self.mode = Mode::Create(buf);
            }
            KeyCode::Char(c) => {
                buf.push(c);
                self.mode = Mode::Create(buf);
            }
            _ => {
                self.mode = Mode::Create(buf);
            }
```

with:

```rust
    /// Text goes into the line for new items, when it is open.
    pub fn handle_paste(&mut self, text: &str) {
        let _ = self.new_items.handle_paste(text);
    }

    fn type_new_items(&mut self, key: &KeyEvent) {
        let is_empty = self.new_items.query().is_empty();
        if key.code == KeyCode::Backspace && is_empty {
            return;
        }
        match self.new_items.handle_key(key) {
            FilterOutcome::Moved(motion) => drop(self.list.apply(motion)),
            FilterOutcome::Kept => {
                self.add_new_items();
                self.new_items.clear();
            }
            _ => {}
```

In `src/personalization/checklist/mod.rs`, replace:

```rust
    /// Parse the create buffer and append new, deduped, normalized items
    /// (checked). Existing labels are left untouched (no duplicates).
    fn commit_created(&mut self, buf: &str) {
        let existing: BTreeSet<String> = self.items.iter().map(|i| i.label.clone()).collect();
        let mut added: BTreeSet<String> = BTreeSet::new();
        for raw in buf.split([',', ';', ' ', '\t', '\n', '\r']) {
            if raw.is_empty() {
                continue;
            }
            if let Some(item) = (self.normalize)(raw)
                && !existing.contains(&item)
                && added.insert(item.clone())
            {
                self.items.push(Item {
                    label: item,
                    checked: true,
                });
```

with:

```rust
    /// Adds what was typed, checked. An item that is there already stays as it
    /// is.
    fn add_new_items(&mut self) {
        let is_separator = |character: char| matches!(character, ',' | ';' | ' ' | '\t');
        let typed = self.new_items.query().split(is_separator);
        let items: Vec<String> = typed
            .filter(|item| !item.is_empty())
            .filter_map(self.normalize)
            .collect();
        for item in items {
            if !self.list.rows().iter().any(|row| row.value == item) {
                self.list.add_row(create_row(item));
```

In `src/personalization/checklist/mod.rs`, replace:

```rust

#[cfg(test)]
```

with:

```rust

fn create_row(item: String) -> ChecklistRow<String> {
    ChecklistRow {
        label: item.clone(),
        value: item,
        is_checked: true,
    }
}

#[cfg(test)]
```

- [ ] **Step 4: Draw it without frames, and take a paste**

The toolkit's list can show such a line itself, below its rows. brain keeps the
line above them, so it does not move when an item is added.

In `src/personalization/checklist/run.rs`, replace:

```rust
use avandar_tui_kit::term::guard::{TerminalSettings, TerminalStep};
use crossterm::event::{Event, KeyEventKind};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};
```

with:

```rust
use avandar_tui_kit::term::guard::TerminalSettings;
use avandar_tui_kit::widgets::style::{Role, Theme};
use crossterm::event::{Event, KeyEventKind};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
```

In `src/personalization/checklist/run.rs`, replace:

```rust
/// Run the checklist interactively. `Ok(Some(selection))` on confirm,
/// `Ok(None)` on cancel or when no terminal is available.
pub fn run_checklist(mut cl: Checklist) -> Result<Option<Vec<String>>> {
    let settings = TerminalSettings::full_screen().without_step(TerminalStep::Paste);
    let Some(mut screen) = FullScreen::open(&settings)? else {
        return Ok(None); // headless: no interactive selection possible
    };
    run_loop(&mut screen, &mut cl)
}

fn run_loop(screen: &mut FullScreen, cl: &mut Checklist) -> Result<Option<Vec<String>>> {
    loop {
        screen.terminal.draw(|f| draw(f, cl))?;
        if let Some(Event::Key(key)) = screen.next_event(REDRAW_EVERY)? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match cl.handle_key(key) {
                Outcome::Continue => {}
                Outcome::Confirm => return Ok(Some(cl.result())),
                Outcome::Cancel => return Ok(None),
            }
```

with:

```rust
const PROMPT: &str = "New: ";
const LIST_KEYS: &str = "↑↓ navigate  Space check  a add new  Enter save  Esc or q cancel";
const LINE_KEYS: &str = "Enter add  Esc discard  A comma, semicolon or space ends an item";

/// Run the checklist interactively. `Ok(Some(selection))` on confirm,
/// `Ok(None)` on cancel or when no terminal is available.
pub fn run_checklist(mut checklist: Checklist) -> Result<Option<Vec<String>>> {
    let Some(mut screen) = FullScreen::open(&TerminalSettings::full_screen())? else {
        return Ok(None); // headless: no interactive selection possible
    };
    run_loop(&mut screen, &mut checklist)
}

fn run_loop(screen: &mut FullScreen, checklist: &mut Checklist) -> Result<Option<Vec<String>>> {
    loop {
        let theme = screen.theme;
        screen.terminal.draw(|f| draw(f, &theme, checklist))?;
        let key = match screen.next_event(REDRAW_EVERY)? {
            Some(Event::Key(key)) if key.kind == KeyEventKind::Press => key,
            Some(Event::Paste(text)) => {
                checklist.handle_paste(&text);
                continue;
            }
            _ => continue,
        };
        match checklist.handle_key(key) {
            Outcome::Continue => {}
            Outcome::Confirm => return Ok(Some(checklist.result())),
            Outcome::Cancel => return Ok(None),
```

In `src/personalization/checklist/run.rs`, replace:

```rust
fn draw(f: &mut ratatui::Frame, cl: &Checklist) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(4)])
        .split(f.area());

    let rows: Vec<ListItem> = cl
        .items
        .iter()
        .map(|it| {
            let mark = if it.checked { "[x]" } else { "[ ]" };
            ListItem::new(Line::from(format!("{mark} {}", it.label)))
        })
        .collect();
    let list = List::new(rows)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!(" {} ", cl.title)),
        )
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED))
        .highlight_symbol("› ");
    let mut state = ListState::default();
    state.select(Some(cl.cursor));
    f.render_stateful_widget(list, chunks[0], &mut state);

    let footer = cl.create_buffer().map_or_else(
        || {
            vec![
                Line::from("↑/↓ move   space toggle   a add new"),
                Line::from("enter save   esc/q cancel"),
            ]
        },
        |buf| {
            vec![
                Line::from("Create new (comma/semicolon separated):"),
                Line::from(Span::styled(
                    format!("  {buf}▏"),
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from("enter add · esc discard"),
            ]
        },
    );
    f.render_widget(
        Paragraph::new(footer).block(Block::default().borders(Borders::ALL)),
        chunks[1],
    );
```

with:

```rust
/// The title, the line for new items, the rows, and the keys.
fn draw(f: &mut Frame, theme: &Theme, checklist: &mut Checklist) {
    let rows = [Constraint::Max(1), Constraint::Min(2), Constraint::Max(1)];
    let [title, list, keys] = Layout::vertical(rows).areas(f.area());
    let heading = theme.style(Role::Heading);
    f.render_widget(Line::styled(checklist.title.as_str(), heading), title);
    f.render_widget(checklist.list.to_widget_mut(theme), list);

    // The first row of the list is its title, which is empty.
    let line = Rect {
        height: list.height.min(1),
        ..list
    };
    let new_items = &checklist.new_items;
    if let Some(cursor) = new_items.cursor_position(PROMPT, line) {
        f.render_widget(new_items.to_line(PROMPT, line.width, theme), line);
        f.set_cursor_position(cursor);
    }
    let words = if new_items.is_typing() {
        LINE_KEYS
    } else {
        LIST_KEYS
    };
    f.render_widget(Line::styled(words, theme.style(Role::Muted)), keys);
```

- [ ] **Step 5: Watch them pass**

```sh
cargo test --profile fast-test --lib checklist
```

Expected: PASS.

- [ ] **Step 6: Bring the docs along**

In `docs/config.md`, replace:

```markdown
every item pre-checked; space toggles, `a` adds new comma/semicolon-separated
items (tolerantly parsed), Enter saves. With no terminal, the checklist is skipped
```

with:

```markdown
every item pre-checked. `↑`/`↓`, `j`/`k`, `Home`/`End`, `g`/`G` and the page keys
move, Space checks and unchecks, Enter saves, and Esc, `q` and `Ctrl+C` cancel.
`a` opens a line for new items at the top, where a comma, a semicolon or a space
ends an item. It is a text field with a cursor and takes a paste. There Enter
adds, and Esc and `Ctrl+C` close only the line. With no terminal, the checklist is skipped
```

In `docs/data-model.md`, replace:

```markdown
choosing a set (namespaces, tags): a pure state machine (`Checklist` +
`handle_key`, unit-tested) rendered by a thin `/dev/tty` ratatui shell (`run`).
All rows start checked; space toggles, `a` opens a tolerant "create new" line
(commas/semicolons/whitespace, per-item normalize + dedupe), Enter confirms, Esc
cancels. Onboarding runs it for namespaces then tags; `brain config set
```

with:

```markdown
choosing a set (namespaces, tags): the toolkit's checklist for the rows, and
brain's own line for new items above them (`Checklist`, unit-tested), on a thin
`/dev/tty` shell (`run`). All rows start checked. A new item is split off at
commas, semicolons and spaces, normalized, and left out when it is there already.
The keys are in [config.md](config.md). Onboarding runs it for namespaces then tags; `brain config set
```

In `docs/testing.md`, replace:

```markdown
  query over the logs changed in the middle, and `today` in it.
```

with:

```markdown
  query over the logs changed in the middle, and `today` in it.
- **The checklist of `brain config set`**
  (`personalization/checklist/tests.rs` and `run/tests.rs`). How new items are
  split, that a double changes nothing, that `Ctrl+C` closes the line before the
  checklist, and that no stray letter leaves it. On a real terminal: where the
  line is, and a paste.
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs
git commit -m "feat: let the first-run checklist take a paste (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
git diff --diff-filter=D --name-only --no-renames origin/main... | wc -l
rg -n 'nucleo' Cargo.toml src
rg -n '▎' src/tui --glob '!**/tests/**'
rg -n 'fn picked_link_url|mod (draw_assignee|haystack|nav)\b' src
```

Expected: `14`, and nothing from the three searches.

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-pickers-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-pickers-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Needs a person: look at it once**

This holds nothing back. Someone opens brain on a workspace of their own in a
terminal 100 columns wide, with `target/release/brain -w <workspace>`, and

- opens the search over the brain directory, types two words, goes back with Left
  and changes the first;
- pages through the tasks with `PgDn` to the end and back;
- opens the links of a task that has several, and the list of assignees.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: four commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means every list a person picks from moves, pages and filters the same
way, and `m13-brain-tree` can do the same for the brain directory's tree.
