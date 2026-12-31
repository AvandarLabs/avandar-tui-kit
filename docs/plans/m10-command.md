# `m10-command` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give an app its commands and its keys as two tables, and make the
command palette, the footer, the help window and one parity test from them.

**Architecture:** The catalog and the shortcut table are `const` data. The
palette and the help window are states that take keys or motions and draw
themselves, and both use the tables of `command::motion` and the scroll rule of
`layout`. The parity check presses each chord on the app's own dispatch, so a
footer cannot name a key that does something else.

**Tech Stack:** Rust 1.88, `ratatui` 0.30 without default features, `crossterm`
0.29, `unicode-segmentation` 1.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M10](../specs/roadmap.md#m10-widgets-layout-and-command), and
of the widgets spec:
[the command catalog](../specs/avandar-tui-widgets.md#the-command-catalog),
[the command palette](../specs/avandar-tui-widgets.md#the-command-palette),
[shortcuts](../specs/avandar-tui-widgets.md#shortcuts),
[parity checks](../specs/avandar-tui-widgets.md#parity-checks),
[what `Debug` shows](../specs/avandar-tui-widgets.md#what-debug-shows) and
[the slices of M10](../specs/avandar-tui-widgets.md#slices-of-m10).

---

## Before you start

This slice needs `m10-keys`. These show that it has landed:

```sh
grep -n 'pub use' crates/avandar-tui-widgets/src/command/mod.rs
cargo test -p avandar-tui-widgets --lib command
```

Expected: the re-exports of `keys`, `motion` and `vim`, and 33 tests that pass.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `command::motion` has `KeyChord`, `Motion`, `MotionTable` and `ListSettings`, and a chord's fields are visible in `motion/chord.rs` only | `grep -n 'pub(super)\|pub struct' crates/avandar-tui-widgets/src/command/motion/chord.rs` | Put `KeyChord::to_key` of Task 4 where the fields are visible |
| `input::LineEditor` has `text`, `handle_key`, `handle_paste` and `view` | `grep -n 'pub fn\|pub const fn' crates/avandar-tui-widgets/src/input/line.rs` | Stop and report: the palette's field is that editor |
| `layout::scroll` has `first_row_to_show(first_row, row, visible_rows, num_rows) -> usize` and `scroll_offset_by(offset, rows, visible_rows, num_rows) -> (usize, i32)` | `grep -n -A6 'pub fn' crates/avandar-tui-widgets/src/layout/scroll.rs` | Change the one call in `palette.rs` and the one in `shortcuts/help.rs` |
| The private module `draw` has `LinesWidget`, made of a function from a size to lines, and `count_cells(&[Span])` | `grep -n 'pub ' crates/avandar-tui-widgets/src/draw.rs` | Change `to_widget_mut` in `palette.rs` and `shortcuts/help.rs`, and the two calls of `count_cells` |
| `tests/support/drawing.rs` has `for_each_theme_and_size` and `assert_draws_lines`, `tests/settings.rs` has a test per settings type, and `tests/redacted_debug.rs` lists its cases in `debug_texts()` | `grep -n 'fn \|const ' crates/avandar-tui-widgets/tests/support/drawing.rs crates/avandar-tui-widgets/tests/settings.rs crates/avandar-tui-widgets/tests/redacted_debug.rs` | Add the new cases the way those files have theirs |

## Interfaces

### Consumes

- `command::keys::is_press`, `command::motion::{KeyChord, ListSettings, Motion,
  MotionTable}` and `input::{LineEditor, LineOutcome}` from `m10-keys`.
- `layout::scroll::{first_row_to_show, scroll_offset_by}` and the private
  `draw::{LinesWidget, count_cells}` from `m10-layout`.
- `style::{fit, theme, width, wrap}` from `m4-style`.

### Produces

`command` re-exports all of it.

```rust
// command::catalog
/// One command an app offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogEntry<C, R = ()> {
    /// The app's command, usually a variant of an enum it matches in full.
    pub command: C,
    /// What it is called when nothing is known about its target.
    pub label: &'static str,
    /// What must exist before it can run. `None` for nothing.
    pub requirement: Option<R>,
}

/// Every command an app has, in the order a palette lists them.
#[derive(Debug, Clone, Copy)]
pub struct Catalog<C: 'static, R: 'static = ()> { /* private */ }

impl<C: Clone + PartialEq, R> Catalog<C, R> {
    pub const fn new(entries: &'static [CatalogEntry<C, R>]) -> Self;
    pub const fn entries(&self) -> &'static [CatalogEntry<C, R>];
    pub fn entry_for(&self, command: &C) -> Option<&'static CatalogEntry<C, R>>;
    /// Rows for a palette. `to_label` words each row for the moment the
    /// palette opens, and leaves a command out with `None`.
    pub fn to_palette_rows(
        &self,
        shortcuts: &ShortcutTable<C>,
        to_label: impl FnMut(&CatalogEntry<C, R>) -> Option<String>,
    ) -> Vec<PaletteRow<C>>;
}
```

```rust
// command::palette
/// One command to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteRow<A> {
    pub action: A,
    pub label: String,
    /// The keys that run it without the palette.
    pub shortcut: Option<String>,
}
impl<A> PaletteRow<A> {
    pub fn new(action: A, label: impl Into<String>) -> Self;
    pub fn with_shortcut(self, shortcut: impl Into<String>) -> Self;
}

#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct PaletteSettings {
    /// What the commands act on, under the title. Default: none.
    pub subtitle: Option<String>,
    /// Shown when the filter leaves nothing. Default: `nothing matches`.
    pub no_match: String,
    /// Default: the palette's row of the table of list settings.
    pub list: ListSettings,
}
impl Default for PaletteSettings;
impl PaletteSettings {
    pub fn with_subtitle(self, subtitle: impl Into<String>) -> Self;
    pub fn with_no_match(self, no_match: impl Into<String>) -> Self;
    pub fn with_list(self, list: ListSettings) -> Self;
}

/// A filter field above numbered commands. Also the shape of every short
/// "choose one of these" list an app filters by typing.
#[derive(Clone)]
pub struct PaletteState<A> { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteOutcome<A> {
    Ignored,
    Consumed,
    /// Enter on a row.
    Chosen(A),
    /// Esc or Ctrl+C.
    Cancelled,
}

impl<A: Clone> PaletteState<A> {
    pub fn new(title: impl Into<String>, rows: Vec<PaletteRow<A>>) -> Self;
    pub fn with_settings(self, settings: PaletteSettings) -> Self;

    pub fn title(&self) -> &str;
    pub fn query(&self) -> &str;
    pub fn rows(&self) -> &[PaletteRow<A>];
    /// The rows the filter keeps.
    pub fn visible_rows(&self) -> impl Iterator<Item = usize> + '_;
    /// `None` when the filter keeps no row.
    pub fn highlighted_row(&self) -> Option<usize>;
    pub fn highlight_row(&mut self, row: usize) -> bool;

    pub fn handle_key(&mut self, key: &KeyEvent) -> PaletteOutcome<A>;
    pub fn handle_paste(&mut self, text: &str) -> PaletteOutcome<A>;
    pub fn apply(&mut self, motion: Motion) -> PaletteOutcome<A>;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn record_size(&mut self, size: Size);

    /// The size that shows everything, no larger than fits in `available`.
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}

/// Whether `text` holds every word of `query`, in any order and any case.
pub fn has_every_word(text: &str, query: &str) -> bool;
```

```rust
// command::shortcuts
/// How a row names its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutKeys {
    /// The chords themselves, joined with `/`. The parity check can press
    /// them.
    Chords(&'static [KeyChord]),
    /// Words, for a range (`1-9`) or a grammar (`[count]j`).
    Text(&'static str),
}

/// What a row runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutCommands<C: 'static> {
    /// These commands, by what is focused.
    Runs(&'static [C]),
    /// No command of the catalog, and why.
    None(&'static str),
}

/// One row of an app's keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut<C: 'static> {
    pub keys: ShortcutKeys,
    /// One or two words, for the footer.
    pub label: &'static str,
    /// A sentence, for the help window.
    pub description: &'static str,
    /// The heading it is listed under.
    pub group: &'static str,
    pub is_in_footer: bool,
    pub commands: ShortcutCommands<C>,
}

/// Every shortcut of an app, once.
#[derive(Debug, Clone, Copy)]
pub struct ShortcutTable<C: 'static> { /* private */ }

impl<C: Clone + PartialEq> ShortcutTable<C> {
    pub const fn new(rows: &'static [Shortcut<C>]) -> Self;
    pub const fn rows(&self) -> &'static [Shortcut<C>];
    /// The first keys that run `command`, as text.
    pub fn keys_for(&self, command: &C) -> Option<String>;
    /// Rows by group, groups in the order they first appear.
    pub fn groups(&self) -> Vec<(&'static str, Vec<&'static Shortcut<C>>)>;
    /// One row of keys and labels. `pinned` keeps its place at the right end,
    /// and shortcuts that do not fit whole are left out.
    pub fn footer_line(&self, width: u16, pinned: &Line<'_>, theme: &Theme) -> Line<'static>;
    /// The rows of the help window.
    pub fn help_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

/// A window over long content: a help table, or any lines.
#[derive(Debug, Clone)]
pub struct HelpState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpOutcome {
    Ignored,
    Consumed,
    /// Esc, Ctrl+C or one of the app's own closing chords.
    Closed,
}

impl HelpState {
    pub fn from_shortcuts<C: Clone + PartialEq>(table: &ShortcutTable<C>) -> Self;
    /// Any lines. They are wrapped to the window.
    pub fn from_lines(lines: Vec<Line<'static>>) -> Self;
    /// Chords that close it besides Esc and Ctrl+C, the one that opened it
    /// for instance.
    pub fn with_closing_chords(self, chords: Vec<KeyChord>) -> Self;
    pub fn handle_key(&mut self, key: &KeyEvent) -> HelpOutcome;
    pub fn apply(&mut self, motion: Motion) -> HelpOutcome;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn record_size(&mut self, size: Size);
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

```rust
// command::shortcuts::parity
/// Something the catalog and the shortcuts disagree on.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParityProblem<C> {
    /// A shortcut runs a command no palette lists.
    NotInCatalog { keys: String, command: C },
    /// The catalog lists a command twice.
    RepeatedCommand(C),
    /// Two commands have this label.
    RepeatedLabel(&'static str),
    /// A label is empty, starts with a small letter or ends with a period.
    MalformedLabel(&'static str),
    /// Two rows name the same chord for the same group.
    RepeatedChord(KeyChord),
    /// Pressing the chord does not run what the row says.
    WrongKeys { chord: KeyChord, listed: Vec<C>, runs: Option<C> },
}
impl<C: Debug> Display for ParityProblem<C>;

/// Everything wrong, or nothing. `command_for` is the app's own dispatch: the
/// command a chord runs.
pub fn find_parity_problems<C: Clone + PartialEq, R>(
    catalog: &Catalog<C, R>,
    shortcuts: &ShortcutTable<C>,
    command_for: impl Fn(&KeyEvent) -> Option<C>,
) -> Vec<ParityProblem<C>>;
```

## Files

`src/` and `tests/` are those of `crates/avandar-tui-widgets/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/command/mod.rs` | Change | The new modules and their re-exports |
| `src/command/catalog.rs` | Create | `CatalogEntry`, `Catalog` |
| `src/command/palette.rs` | Create | `PaletteRow`, `PaletteState`, `PaletteOutcome`, `has_every_word` |
| `src/command/palette/settings.rs` | Create | `PaletteSettings` |
| `src/command/palette/layout.rs` | Create | How many rows each piece gets, and the size the palette asks for |
| `src/command/palette/view.rs` | Create | Its rows and its widget |
| `src/command/row.rs` | Create | Private: how far a motion goes in rows, and the look of a selected row |
| `src/command/shortcuts.rs` | Create | `Shortcut`, `ShortcutTable`, the footer |
| `src/command/shortcuts/parity.rs` | Create | `ParityProblem`, `find_parity_problems` |
| `src/command/shortcuts/help.rs`, `help/entry.rs` | Create | `HelpState`, and the rows of a help table at a width |
| `src/command/motion/chord.rs` | Change | `KeyChord::to_key`, for the crate only |
| `src/command/**/tests.rs` | Create | Unit tests beside each module |
| `tests/command.rs` | Create | Every part that draws, at every size and in every theme |
| `tests/settings.rs`, `tests/redacted_debug.rs` | Change | A case each for the palette |
| `src/lib.rs`, `README.md`, `docs/widgets.md`, `docs/architecture.md` | Change | The docs |

## Rules for this slice

- It runs layers 1 and 2. It reads no key that `m10-keys` did not press in every
  terminal, and draws no glyph that `m4-style` did not measure.
- No part draws a border, a background or a title. That is the app's panel.
- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply. A test module lives beside its file, in `{file}/tests.rs`.

## Tasks

### Task 1: The shortcut table and the footer

**Files:**

- Create: `src/command/shortcuts.rs`, `src/command/shortcuts/tests.rs` in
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
pub mod shortcuts;
```

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
```

with:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
pub use shortcuts::{Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable};
```

Create `crates/avandar-tui-widgets/src/command/shortcuts/tests.rs`:

```rust
//! What a footer shows, and what a table answers.

use ratatui::text::{Line, Span};

use super::{Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable};
use crate::command::motion::KeyChord;
use crate::style::theme::{Palette, Role, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Move,
    Open,
    Quit,
}

const MOVE: Shortcut<Command> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::character('j'), KeyChord::character('k')]),
    label: "move",
    description: "Move the highlight down or up.",
    group: "Lists",
    is_in_footer: true,
    commands: ShortcutCommands::Runs(&[Command::Move]),
};
const OPEN: Shortcut<Command> = Shortcut {
    keys: ShortcutKeys::Text("1-9"),
    label: "open",
    description: "Open the row with that number.",
    commands: ShortcutCommands::Runs(&[Command::Open]),
    ..MOVE
};
const QUIT: Shortcut<Command> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::ctrl('q')]),
    label: "quit",
    description: "Leave the app.",
    group: "Everywhere",
    commands: ShortcutCommands::Runs(&[Command::Quit]),
    ..MOVE
};
const ALSO_QUIT: Shortcut<Command> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::character('q')]),
    group: "Lists",
    is_in_footer: false,
    ..QUIT
};
const TABLE: ShortcutTable<Command> = ShortcutTable::new(&[MOVE, QUIT, OPEN, ALSO_QUIT]);
const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn footer(width: u16, pinned: &str) -> String {
    let pinned = Line::raw(pinned.to_owned());
    TABLE.footer_line(width, &pinned, &PLAIN).to_string()
}

#[test]
fn keys_are_those_of_the_first_row_that_runs_the_command() {
    assert_eq!(TABLE.keys_for(&Command::Move).as_deref(), Some("j/k"));
    assert_eq!(TABLE.keys_for(&Command::Open).as_deref(), Some("1-9"));
    assert_eq!(TABLE.keys_for(&Command::Quit).as_deref(), Some("Ctrl+Q"));
    let empty: ShortcutTable<Command> = ShortcutTable::new(&[]);
    assert_eq!(empty.keys_for(&Command::Quit), None);
}

#[test]
fn groups_come_in_the_order_they_first_appear() {
    let groups: Vec<(&str, Vec<&str>)> = TABLE
        .groups()
        .into_iter()
        .map(|(name, rows)| (name, rows.iter().map(|row| row.label).collect()))
        .collect();
    let expected = [
        ("Lists", vec!["move", "open", "quit"]),
        ("Everywhere", vec!["quit"]),
    ];
    assert_eq!(groups, expected);
}

#[test]
fn the_footer_leaves_out_what_does_not_fit_and_keeps_the_pinned_part() {
    let full = "j/k move  Ctrl+Q quit  1-9 open";
    assert_eq!(footer(31, ""), full);
    assert_eq!(footer(30, ""), "j/k move  Ctrl+Q quit");
    assert_eq!(footer(40, "? help"), format!("{full}   ? help"));
    assert_eq!(
        footer(38, "? help"),
        "j/k move  Ctrl+Q quit           ? help"
    );
    assert_eq!(footer(15, "? help"), "         ? help");
    assert_eq!(footer(4, "? help"), "? h…");
    assert_eq!(footer(0, "? help"), "");
}

#[test]
fn footer_keys_stand_out_from_their_labels() {
    let theme = Theme::from_palette(Palette::Dark);
    let line = TABLE.footer_line(12, &Line::default(), &theme);
    let expected = [
        Span::styled("j/k", theme.style(Role::Accent)),
        Span::styled(" move", theme.style(Role::Muted)),
    ];
    assert_eq!(line.spans, expected);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: FAIL with ``error[E0583]: file not found for module `shortcuts` ``.

- [ ] **Step 3: Write the table**

The footer stops at the first shortcut that does not fit. A shorter one further
on would otherwise jump forward when the window gets narrower.

Create `crates/avandar-tui-widgets/src/command/shortcuts.rs`:

```rust
//! An app's keyboard as one table, from which its footer, its help window and
//! its tests are made.

use ratatui::text::{Line, Span};

use super::motion::KeyChord;
use crate::draw::count_cells;
use crate::style::fit::{join_to_width, truncate_line};
use crate::style::theme::{Role, Theme};
use crate::style::width::{cell_width, text_to_portable};

/// The cells between two shortcuts of the footer.
const FOOTER_GAP: usize = 2;

/// How a row names its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutKeys {
    /// The chords themselves, joined with `/`. The parity check can press
    /// them.
    Chords(&'static [KeyChord]),
    /// Words, for a range (`1-9`) or a grammar (`[count]j`).
    Text(&'static str),
}

/// What a row runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutCommands<C: 'static> {
    /// These commands, by what is focused.
    Runs(&'static [C]),
    /// No command of the catalog, and why.
    None(&'static str),
}

/// One row of an app's keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut<C: 'static> {
    /// What to press.
    pub keys: ShortcutKeys,
    /// One or two words, for the footer.
    pub label: &'static str,
    /// A sentence, for the help window.
    pub description: &'static str,
    /// The heading it is listed under.
    pub group: &'static str,
    /// Whether the footer names it when there is room.
    pub is_in_footer: bool,
    /// What it does, for the parity check.
    pub commands: ShortcutCommands<C>,
}

impl<C> Shortcut<C> {
    /// The keys as text.
    fn keys_text(&self) -> String {
        match self.keys {
            ShortcutKeys::Chords(chords) => chords
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("/"),
            ShortcutKeys::Text(text) => text.to_owned(),
        }
    }

    /// The commands of the catalog it runs.
    const fn listed_commands(&self) -> &'static [C] {
        match self.commands {
            ShortcutCommands::Runs(commands) => commands,
            ShortcutCommands::None(_) => &[],
        }
    }
}

/// Every shortcut of an app, once.
#[derive(Debug, Clone, Copy)]
pub struct ShortcutTable<C: 'static> {
    rows: &'static [Shortcut<C>],
}

impl<C: Clone + PartialEq> ShortcutTable<C> {
    /// The table with these rows.
    #[must_use]
    pub const fn new(rows: &'static [Shortcut<C>]) -> Self {
        Self { rows }
    }

    /// The rows, in order.
    #[must_use]
    pub const fn rows(&self) -> &'static [Shortcut<C>] {
        self.rows
    }

    /// The first keys that run `command`, as text.
    #[must_use]
    pub fn keys_for(&self, command: &C) -> Option<String> {
        self.rows
            .iter()
            .find(|row| row.listed_commands().contains(command))
            .map(Shortcut::keys_text)
    }

    /// Rows by group, groups in the order they first appear.
    #[must_use]
    pub fn groups(&self) -> Vec<(&'static str, Vec<&'static Shortcut<C>>)> {
        let mut groups: Vec<(&'static str, Vec<&'static Shortcut<C>>)> = Vec::new();
        for row in self.rows {
            match groups.iter_mut().find(|(name, _)| *name == row.group) {
                Some((_, members)) => members.push(row),
                None => groups.push((row.group, vec![row])),
            }
        }
        groups
    }

    /// One row of keys and labels. `pinned` keeps its place at the right end,
    /// and shortcuts that do not fit whole are left out: from the first one
    /// that does not fit, so put the ones people need most first.
    #[must_use]
    pub fn footer_line(&self, width: u16, pinned: &Line<'_>, theme: &Theme) -> Line<'static> {
        let pinned = truncate_line(pinned, usize::from(width));
        let pinned_width = count_cells(&pinned.spans);
        let gap = if pinned_width == 0 { 0 } else { FOOTER_GAP };
        let room = usize::from(width).saturating_sub(pinned_width + gap);
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut used = 0;
        for row in self.rows.iter().filter(|row| row.is_in_footer) {
            let keys = text_to_portable(&row.keys_text()).into_owned();
            let label = text_to_portable(row.label);
            let separator = if used == 0 { 0 } else { FOOTER_GAP };
            used += separator + cell_width(&keys) + 1 + cell_width(&label);
            if used > room {
                break;
            }
            spans.push(Span::raw(" ".repeat(separator)));
            spans.push(Span::styled(keys, theme.style(Role::Accent)));
            spans.push(Span::styled(format!(" {label}"), theme.style(Role::Muted)));
        }
        join_to_width(&Line::from(spans), &pinned, width)
    }
}

#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: PASS, 37 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): describe an app's keys in one table"
```

### Task 2: The palette

**Files:**

- Create: `src/command/palette.rs`, `src/command/palette/{layout,settings,tests,view}.rs`,
  `src/command/row.rs`, `tests/command.rs` in `crates/avandar-tui-widgets/`
- Modify: `src/command/mod.rs`, `tests/settings.rs`, `tests/redacted_debug.rs`

- [ ] **Step 1: Write the failing tests**

`tests/command.rs` draws the palette at every size, in every palette of colors
and in the look of an invented app that changes two roles.

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
pub mod motion;
```

with:

```rust
pub mod motion;
pub mod palette;
mod row;
```

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
```

with:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
pub use palette::{PaletteOutcome, PaletteRow, PaletteSettings, PaletteState, has_every_word};
```

Create `crates/avandar-tui-widgets/src/command/palette/tests.rs`:

```rust
//! Filtering, moving, choosing, and the rows on the screen.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

use super::{PaletteOutcome, PaletteRow, PaletteSettings, PaletteState, has_every_word};
use crate::command::motion::{ListSettings, Motion, MotionTable};
use crate::style::theme::{Palette, Role, Theme};

const NONE: KeyModifiers = KeyModifiers::NONE;
const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, NONE)
}

fn ctrl(character: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
}

fn of_kind(key: KeyEvent, kind: KeyEventKind) -> KeyEvent {
    KeyEvent { kind, ..key }
}

/// A palette whose actions are the positions of its rows.
fn palette_of(labels: &[&str]) -> PaletteState<usize> {
    let rows = labels.iter().enumerate();
    let rows = rows.map(|(action, label)| PaletteRow::new(action, *label));
    PaletteState::new("Commands", rows.collect())
}

fn numbered_palette(num_rows: usize) -> PaletteState<usize> {
    let rows = (0..num_rows).map(|row| PaletteRow::new(row, format!("Command {row}")));
    PaletteState::new("Commands", rows.collect())
}

fn type_text(palette: &mut PaletteState<usize>, text: &str) {
    for character in text.chars() {
        let outcome = palette.handle_key(&key(KeyCode::Char(character)));
        assert_eq!(outcome, PaletteOutcome::Consumed);
    }
}

fn texts(palette: &PaletteState<usize>, width: u16, height: u16) -> Vec<String> {
    let lines = palette.to_lines(Size::new(width, height), &PLAIN);
    lines.iter().map(Line::to_string).collect()
}

fn visible(palette: &PaletteState<usize>) -> Vec<usize> {
    palette.visible_rows().collect()
}

#[test]
fn a_filter_matches_words_in_any_order_and_case() {
    assert!(has_every_word("New agent pane", "PANE new"));
    assert!(has_every_word("New agent pane", "  "));
    assert!(!has_every_word("New agent pane", "pane close"));
}

#[test]
fn typing_filters_and_highlights_the_first_row_left() {
    let mut palette = palette_of(&["New agent pane", "Close pane", "New tab", "Quit"]);
    assert!(palette.highlight_row(3));
    type_text(&mut palette, "pane new");
    assert_eq!(palette.query(), "pane new");
    assert_eq!(visible(&palette), [0]);
    assert_eq!(palette.highlighted_row(), Some(0));
    assert_eq!(palette.handle_key(&ctrl('w')), PaletteOutcome::Consumed);
    assert_eq!(visible(&palette), [0, 1]);
    assert_eq!(palette.handle_key(&ctrl('u')), PaletteOutcome::Consumed);
    assert_eq!(visible(&palette).len(), 4);
}

#[test]
fn a_number_finds_its_row_and_rows_keep_their_numbers() {
    let mut palette = palette_of(&["Same"; 14]);
    assert_eq!(palette.handle_paste("12"), PaletteOutcome::Consumed);
    assert_eq!(visible(&palette), [11]);
    assert_eq!(texts(&palette, 24, 3)[2], "› 12. Same              ");
}

#[test]
fn motions_come_before_editing_and_go_round() {
    let mut palette = palette_of(&["One", "Two", "Three"]);
    // Ctrl+K moves here. In a field of its own it would delete.
    assert_eq!(palette.handle_key(&ctrl('k')), PaletteOutcome::Consumed);
    assert_eq!(palette.highlighted_row(), Some(2));
    assert_eq!(palette.handle_key(&ctrl('j')), PaletteOutcome::Consumed);
    assert_eq!(palette.highlighted_row(), Some(0));
    assert_eq!(palette.apply(Motion::Down(5)), PaletteOutcome::Consumed);
    assert_eq!(palette.highlighted_row(), Some(2));
    assert_eq!(palette.scroll_by(4), 0);
    assert_eq!(palette.scroll_by(-9), -2);
}

#[test]
fn enter_chooses_once_and_only_a_row_that_is_left() {
    let mut palette = palette_of(&["One", "Two"]);
    let enter = key(KeyCode::Enter);
    let held = of_kind(enter, KeyEventKind::Repeat);
    assert_eq!(palette.handle_key(&held), PaletteOutcome::Consumed);
    assert_eq!(palette.handle_key(&enter), PaletteOutcome::Chosen(0));
    type_text(&mut palette, "x");
    assert_eq!(palette.highlighted_row(), None);
    assert_eq!(palette.handle_key(&enter), PaletteOutcome::Consumed);
    assert_eq!(palette.query(), "x");
    let backspace = palette.handle_key(&key(KeyCode::Backspace));
    assert_eq!(backspace, PaletteOutcome::Consumed);
    assert_eq!(palette.handle_key(&enter), PaletteOutcome::Chosen(0));
}

#[test]
fn a_table_without_press_only_rows_still_chooses_once() {
    let keys = MotionTable::typing().with_press_only(|_| false);
    let settings = PaletteSettings::default().with_list(ListSettings::new(keys));
    let mut palette = palette_of(&["One"]).with_settings(settings);
    let held = of_kind(key(KeyCode::Enter), KeyEventKind::Repeat);
    assert_eq!(palette.handle_key(&held), PaletteOutcome::Consumed);
}

#[test]
fn escape_and_ctrl_c_cancel_on_a_press() {
    for closing_key in [key(KeyCode::Esc), ctrl('c')] {
        let mut palette = palette_of(&["One"]);
        let held = of_kind(closing_key, KeyEventKind::Repeat);
        let released = of_kind(closing_key, KeyEventKind::Release);
        assert_eq!(palette.handle_key(&held), PaletteOutcome::Consumed);
        assert_eq!(palette.handle_key(&released), PaletteOutcome::Ignored);
        assert_eq!(palette.handle_key(&closing_key), PaletteOutcome::Cancelled);
    }
}

#[test]
fn numbers_and_back_come_from_a_table_that_has_them() {
    let list = ListSettings::new(MotionTable::one_handed());
    let settings = PaletteSettings::default().with_list(list);
    let mut palette = numbered_palette(12).with_settings(settings);
    let third = palette.handle_key(&key(KeyCode::Char('3')));
    assert_eq!(third, PaletteOutcome::Consumed);
    assert_eq!(palette.highlighted_row(), Some(2));
    assert_eq!(
        palette.apply(Motion::Numbered(99)),
        PaletteOutcome::Consumed
    );
    assert_eq!(palette.highlighted_row(), Some(2));
    assert_eq!(palette.apply(Motion::Left(1)), PaletteOutcome::Ignored);
    // Without wrapping the ends hold.
    assert_eq!(palette.apply(Motion::Up(9)), PaletteOutcome::Consumed);
    assert_eq!(palette.highlighted_row(), Some(0));
    assert_eq!(palette.apply(Motion::Back), PaletteOutcome::Cancelled);
}

#[test]
fn a_page_is_the_rows_of_the_last_draw() {
    let mut palette = numbered_palette(40);
    assert_eq!(palette.page_rows(), 10);
    assert_eq!(palette.apply(Motion::PageDown(1)), PaletteOutcome::Consumed);
    assert_eq!(palette.highlighted_row(), Some(10));
    // A field, a blank row and the position leave five of eight rows.
    palette.record_size(Size::new(30, 8));
    assert_eq!(palette.page_rows(), 5);
    assert_eq!(palette.apply(Motion::PageDown(2)), PaletteOutcome::Consumed);
    assert_eq!(palette.highlighted_row(), Some(20));
    assert_eq!(
        palette.apply(Motion::HalfPageUp(1)),
        PaletteOutcome::Consumed
    );
    assert_eq!(palette.highlighted_row(), Some(18));
    palette.record_size(Size::new(30, 1));
    assert_eq!(palette.page_rows(), 0);
    assert_eq!(palette.apply(Motion::PageUp(1)), PaletteOutcome::Consumed);
    assert_eq!(palette.highlighted_row(), Some(17));
}

#[test]
fn the_rows_read_like_a_table() {
    let rows = vec![
        PaletteRow::new(0, "New agent pane").with_shortcut("Alt+N"),
        PaletteRow::new(1, "Quit"),
    ];
    let list = PaletteSettings::default().list.with_hint("Enter runs it");
    let settings = PaletteSettings::default()
        .with_subtitle("in this tab")
        .with_list(list);
    let mut palette = PaletteState::new("Commands", rows).with_settings(settings);
    let expected = [
        "in this tab",
        "> ",
        "",
        "› 1. New agent pane      Alt+N",
        "  2. Quit",
        "",
        "Enter runs it",
    ];
    assert_eq!(texts(&palette, 30, 7), expected);
    // The label is cut before the shortcut is.
    assert_eq!(texts(&palette, 20, 7)[3], "› 1. New agen… Alt+N");
    type_text(&mut palette, "none");
    assert_eq!(texts(&palette, 30, 5)[3], "nothing matches");
}

#[test]
fn a_position_is_shown_when_rows_do_not_fit() {
    let mut palette = numbered_palette(12);
    palette.scroll_to_end();
    let shown = texts(&palette, 20, 6);
    assert_eq!(shown[2], "  10. Command 9");
    assert_eq!(shown[4], "› 12. Command 11    ");
    assert_eq!(shown[5], "12/12");
    // With one row for a command there is none for the position.
    assert_eq!(texts(&palette, 20, 2)[1], "› 12. Command 11    ");
}

#[test]
fn the_highlighted_row_is_marked_and_filled_to_the_edge() {
    let theme = Theme::from_palette(Palette::Dark);
    let palette = palette_of(&["One", "Two"]);
    let lines = palette.to_lines(Size::new(20, 4), &theme);
    let highlighted = &lines[2];
    let selected = theme.selected_over(ratatui::style::Style::new());
    assert_eq!(highlighted.to_string().len(), "› 1. One".len() + 12);
    assert_eq!(highlighted.spans.last().unwrap().style, selected);
    let marker = theme.selected_over(theme.style(Role::Accent));
    assert_eq!(highlighted.spans[0].style, marker);
}

#[test]
fn drawing_scrolls_no_more_than_it_must_and_changes_nothing_else() {
    let mut palette = numbered_palette(40);
    let size = Size::new(30, 8);
    assert!(palette.highlight_row(20));
    palette.record_size(size);
    let first_draw = palette.to_lines(size, &PLAIN);
    palette.record_size(size);
    assert_eq!(palette.to_lines(size, &PLAIN), first_draw);
    // One row up: the same rows stay on the screen.
    assert_eq!(palette.scroll_by(-1), -1);
    let second_draw = palette.to_lines(size, &PLAIN);
    assert_eq!(second_draw[2].to_string(), first_draw[2].to_string());
    // Room for everything: no blank rows after the last command.
    palette.record_size(Size::new(30, 60));
    assert_eq!(texts(&palette, 30, 60)[2], "   1. Command 0");
}

#[test]
fn the_window_is_as_large_as_its_rows_within_limits() {
    let screen = Size::new(120, 50);
    // Rows, the field, a blank row and the border.
    assert_eq!(numbered_palette(4).wanted_size(screen), Size::new(55, 8));
    assert_eq!(numbered_palette(0).wanted_size(screen).height, 5);
    assert_eq!(numbered_palette(90).wanted_size(screen).height, 30);
    // Three fifths of 16 rows are 9, and 12 fit.
    let short = Size::new(40, 16);
    assert_eq!(numbered_palette(90).wanted_size(short), Size::new(40, 12));
    let low = Size::new(40, 7);
    assert_eq!(numbered_palette(90).wanted_size(low), Size::new(40, 7));
    // Marker 2, number 3, label 60, gap 2, shortcut 5, gutter 3, border 2.
    let row = PaletteRow::new(0, "x".repeat(60)).with_shortcut("Alt+N");
    let wide = PaletteState::new("Commands", vec![row]);
    assert_eq!(wide.wanted_size(screen).width, 77);
}

#[test]
fn the_window_keeps_its_size_while_someone_types() {
    let mut palette = numbered_palette(20);
    let screen = Size::new(120, 50);
    let before = palette.wanted_size(screen);
    type_text(&mut palette, "12");
    assert_eq!(palette.wanted_size(screen), before);
}

#[test]
fn the_cursor_is_in_the_field() {
    let settings = PaletteSettings::default().with_subtitle("in this tab");
    let mut palette = numbered_palette(3).with_settings(settings);
    type_text(&mut palette, "日本");
    let area = Rect::new(5, 2, 30, 8);
    assert_eq!(palette.cursor_position(area), Some(Position::new(11, 3)));
    // Without the subtitle's row the field is the first.
    let low = Rect::new(5, 2, 30, 2);
    assert_eq!(palette.cursor_position(low), Some(Position::new(11, 2)));
    assert_eq!(palette.cursor_position(Rect::new(5, 2, 2, 8)), None);
    assert_eq!(palette.cursor_position(Rect::new(5, 2, 30, 0)), None);
    type_text(&mut palette, "abcdefghijklmnopqrstuvwxyz0123456789");
    assert_eq!(palette.cursor_position(area), Some(Position::new(34, 3)));
}

#[test]
fn an_empty_palette_can_be_used() {
    let mut palette = palette_of(&[]);
    for motion in [
        Motion::Up(3),
        Motion::PageDown(9),
        Motion::End,
        Motion::Open,
    ] {
        assert_eq!(palette.apply(motion), PaletteOutcome::Consumed);
    }
    assert_eq!(palette.highlighted_row(), None);
    assert!(!palette.highlight_row(0));
    assert_eq!(texts(&palette, 20, 3)[2], "nothing matches");
}
```

Create `crates/avandar-tui-widgets/tests/command.rs`:

```rust
//! Every part of `command` that draws: its widget draws its lines and nothing
//! else, at every size, in every palette and with an app's own look.

mod support {
    pub mod drawing;
    pub mod themes;
}

use avandar_tui_widgets::Role;
use avandar_tui_widgets::command::{Motion, PaletteRow, PaletteState};
use ratatui::layout::Size;
use ratatui::style::Style;
use ratatui::text::Line;

use support::drawing::{assert_draws_lines, for_each_theme_and_size};

/// Wide, combining, joined and invisible text, and a line break.
const TEXTS: [&str; 4] = [
    "Plain words that go on",
    "\u{6F22}\u{5B57} cafe\u{301}",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} family",
    "tab\tand\nbreak \u{2764}\u{FE0F}\u{200B}",
];

/// The look of the first piece of `line` that contains `text`.
fn style_of(line: &Line<'_>, text: &str) -> Style {
    let span = line.iter().find(|span| span.content.contains(text));
    line.style.patch(span.expect("the text is drawn").style)
}

#[test]
fn a_palette_draws_its_rows() {
    let rows = TEXTS.map(|text| PaletteRow::new((), text).with_shortcut(TEXTS[1]));
    let mut palette = PaletteState::new("Commands", rows.to_vec());
    for_each_theme_and_size(|theme, size| {
        let _ = palette.apply(Motion::Down(1));
        let lines = palette.to_lines(size, theme);
        assert_eq!(lines.len(), usize::from(size.height));
        assert_draws_lines(palette.to_widget_mut(theme), &lines, size);
        // What the draw remembers changes nothing in a second one.
        assert_draws_lines(palette.to_widget_mut(theme), &lines, size);
    });
}

#[test]
fn a_palette_row_has_the_looks_of_its_theme() {
    let rows = vec![PaletteRow::new((), "New page").with_shortcut("Ctrl+N")];
    let palette = PaletteState::new("Commands", rows);
    for_each_theme_and_size(|theme, size| {
        if size == Size::new(40, 12) {
            let lines = palette.to_lines(size, theme);
            let label = theme.selected_over(Style::new());
            assert_eq!(style_of(&lines[2], "New page"), label);
            let shortcut = theme.selected_over(theme.style(Role::Muted));
            assert_eq!(style_of(&lines[2], "Ctrl+N"), shortcut);
        }
    });
}
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
use avandar_tui_widgets::command::{KeyChord, ListSettings, Motion, MotionTable};
```

with:

```rust
use avandar_tui_widgets::command::{KeyChord, ListSettings, Motion, MotionTable, PaletteSettings};
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
    assert_eq!(editor.text(), "abc");
}
```

with:

```rust
    assert_eq!(editor.text(), "abc");
}

#[test]
fn palette_settings() {
    let defaults = PaletteSettings::default();
    assert_eq!(defaults.subtitle, None);
    assert_eq!(defaults.no_match, "nothing matches");
    assert_eq!(defaults.list.marker, "› ");
    assert!(defaults.list.is_numbered && defaults.list.should_wrap);
    assert_eq!(defaults.list.keys.chords_for(&Motion::Down(1)).count(), 3);

    let settings = defaults
        .with_subtitle("notes.md")
        .with_no_match("no such command")
        .with_list(ListSettings::new(MotionTable::one_handed()));
    assert_eq!(settings.subtitle.as_deref(), Some("notes.md"));
    assert_eq!(settings.no_match, "no such command");
    assert!(!settings.list.is_numbered);
}
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust

use avandar_tui_widgets::input::LineEditor;
```

with:

```rust

use avandar_tui_widgets::command::{PaletteRow, PaletteState};
use avandar_tui_widgets::input::LineEditor;
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
    let view = editor.view(80, None);
```

with:

```rust
    let view = editor.view(80, None);
    let mut palette = PaletteState::new(MARKER, vec![PaletteRow::new((), MARKER)]);
    let _ = palette.handle_paste(MARKER);
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
        ("LineView", format_both(&view)),
```

with:

```rust
        ("LineView", format_both(&view)),
        ("PaletteState", format_both(&palette)),
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: FAIL with `error[E0583]: file not found for module` for `palette` and
`row`.

- [ ] **Step 3: Write what lists share**

Create `crates/avandar-tui-widgets/src/command/row.rs`:

```rust
//! What lists share: how far a motion moves, and the look of a selected row.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::motion::Motion;
use crate::draw::count_cells;
use crate::style::fit::truncate_line;
use crate::style::theme::Theme;

/// How many rows `motion` moves in a list that shows `page_rows` of them.
/// `None` when it is not a movement by rows. A page is never less than a row.
pub fn motion_to_rows(motion: Motion, page_rows: u16) -> Option<i32> {
    let page = i32::from(page_rows.max(1));
    let half_page = (page / 2).max(1);
    let (rows, times) = match motion {
        Motion::Up(rows) => (-1, rows),
        Motion::Down(rows) => (1, rows),
        Motion::HalfPageUp(times) => (-half_page, times),
        Motion::HalfPageDown(times) => (half_page, times),
        Motion::PageUp(times) => (-page, times),
        Motion::PageDown(times) => (page, times),
        Motion::Start => (-i32::MAX, 1),
        Motion::End => (i32::MAX, 1),
        _ => return None,
    };
    Some(rows.saturating_mul(i32::from(times)))
}

/// `line` over the band of a selected row, which reaches to the full `width`.
pub fn fill_selected_row(line: Line<'static>, width: u16, theme: &Theme) -> Line<'static> {
    let gap = usize::from(width).saturating_sub(count_cells(&line.spans));
    let mut spans = line.spans;
    spans.push(Span::raw(" ".repeat(gap)));
    for span in &mut spans {
        span.style = theme.selected_over(line.style.patch(span.style));
    }
    // This also joins neighbors that look the same now.
    truncate_line(&Line::from(spans).style(Style::new()), usize::from(width))
}
```

- [ ] **Step 4: Write the palette**

`visible` holds the rows the filter keeps, and the highlight is a position in it.
A row's own number is its place in `rows` and never changes. What is drawn
depends on the state and the size alone: the widget records the size first, so a
page is as long as what is on the screen.

Create `crates/avandar-tui-widgets/src/command/palette.rs`:

```rust
//! The command palette: a filter field above numbered commands.

mod layout;
mod settings;
mod view;

use std::fmt::{self, Debug, Formatter};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

use super::keys::is_press;
use super::motion::{KeyChord, Motion};
use super::row::motion_to_rows;
use crate::draw::LinesWidget;
use crate::input::{LineEditor, LineOutcome};
use crate::layout::scroll::{first_row_to_show, scroll_offset_by};
use crate::style::theme::Theme;
use layout::PaletteRows;

pub use settings::PaletteSettings;

/// The rows a page has before the first draw.
const DEFAULT_PAGE_ROWS: u16 = 10;

const ESCAPE: KeyChord = KeyChord::plain(KeyCode::Esc);
const CTRL_C: KeyChord = KeyChord::ctrl('c');

/// One command to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteRow<A> {
    /// What [`PaletteOutcome::Chosen`] returns.
    pub action: A,
    /// What the row says.
    pub label: String,
    /// The keys that run it without the palette.
    pub shortcut: Option<String>,
}

impl<A> PaletteRow<A> {
    /// A row without a shortcut.
    pub fn new(action: A, label: impl Into<String>) -> Self {
        Self {
            action,
            label: label.into(),
            shortcut: None,
        }
    }

    /// The row with the keys that run it.
    #[must_use]
    pub fn with_shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }
}

/// A filter field above numbered commands. Also the shape of every short
/// "choose one of these" list an app filters by typing.
#[derive(Clone)]
pub struct PaletteState<A> {
    title: String,
    rows: Vec<PaletteRow<A>>,
    settings: PaletteSettings,
    field: LineEditor,
    /// The rows the filter keeps, in order.
    visible: Vec<usize>,
    /// A position in `visible`.
    highlighted: usize,
    /// The position in `visible` of the first row on the screen.
    first_shown: usize,
    page_rows: u16,
}

/// What a key, a paste or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteOutcome<A> {
    /// Nothing the palette has a use for.
    Ignored,
    /// The palette took it. It may need drawing again.
    Consumed,
    /// Enter on a row.
    Chosen(A),
    /// Esc or Ctrl+C.
    Cancelled,
}

impl<A: Clone> PaletteState<A> {
    /// A palette with an empty filter and its first row highlighted.
    pub fn new(title: impl Into<String>, rows: Vec<PaletteRow<A>>) -> Self {
        Self {
            title: title.into(),
            visible: (0..rows.len()).collect(),
            rows,
            settings: PaletteSettings::default(),
            field: LineEditor::new(),
            highlighted: 0,
            first_shown: 0,
            page_rows: DEFAULT_PAGE_ROWS,
        }
    }

    /// The palette with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: PaletteSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The title, for the panel the app draws around the palette.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What was typed into the filter.
    #[must_use]
    pub fn query(&self) -> &str {
        self.field.text()
    }

    /// Every row, whether or not the filter keeps it.
    #[must_use]
    pub fn rows(&self) -> &[PaletteRow<A>] {
        &self.rows
    }

    /// The rows the filter keeps.
    pub fn visible_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.visible.iter().copied()
    }

    /// `None` when the filter keeps no row.
    #[must_use]
    pub fn highlighted_row(&self) -> Option<usize> {
        self.visible.get(self.highlighted).copied()
    }

    /// `false` when there is no such row or the filter does not keep it.
    pub fn highlight_row(&mut self, row: usize) -> bool {
        let position = self.visible.iter().position(|kept| *kept == row);
        if let Some(position) = position {
            self.highlighted = position;
        }
        position.is_some()
    }

    /// Reads one key: first as a motion, then as an edit of the filter, then
    /// as Esc or Ctrl+C.
    pub fn handle_key(&mut self, key: &KeyEvent) -> PaletteOutcome<A> {
        if key.kind == KeyEventKind::Release {
            return PaletteOutcome::Ignored;
        }
        let keys = &self.settings.list.keys;
        if keys.is_repeat_to_drop(key) {
            return PaletteOutcome::Consumed;
        }
        if let Some(motion) = keys.motion_for(key).copied() {
            if motion == Motion::Open && !is_press(key) {
                return PaletteOutcome::Consumed;
            }
            match self.apply(motion) {
                PaletteOutcome::Ignored => {}
                outcome => return outcome,
            }
        }
        match self.field.handle_key(key) {
            LineOutcome::Ignored => outcome_of_closing_key(key),
            outcome => self.finish_edit(outcome),
        }
    }

    /// Pastes into the filter.
    pub fn handle_paste(&mut self, text: &str) -> PaletteOutcome<A> {
        let outcome = self.field.handle_paste(text);
        self.finish_edit(outcome)
    }

    /// Does what a motion says. `Numbered` highlights the row with that number
    /// if the filter keeps it.
    pub fn apply(&mut self, motion: Motion) -> PaletteOutcome<A> {
        match motion {
            Motion::Up(rows) => self.step(-i32::from(rows)),
            Motion::Down(rows) => self.step(i32::from(rows)),
            Motion::Numbered(number) => {
                if let Some(row) = usize::from(number).checked_sub(1) {
                    self.highlight_row(row);
                }
            }
            Motion::Open => return self.choose(),
            Motion::Back => return PaletteOutcome::Cancelled,
            _ => match motion_to_rows(motion, self.page_rows) {
                Some(rows) => drop(self.scroll_by(rows)),
                None => return PaletteOutcome::Ignored,
            },
        }
        PaletteOutcome::Consumed
    }

    /// Moves the highlight, stopping at the ends. Returns how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let (highlighted, moved) = scroll_offset_by(self.highlighted, rows, 1, self.visible.len());
        self.highlighted = highlighted;
        moved
    }

    /// Highlights the first row the filter keeps.
    pub const fn scroll_to_start(&mut self) {
        self.highlighted = 0;
    }

    /// Highlights the last row the filter keeps.
    pub const fn scroll_to_end(&mut self) {
        self.highlighted = self.visible.len().saturating_sub(1);
    }

    /// The commands that were on the screen at the last draw. Ten before it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.page_rows
    }

    /// The size of the area inside the panel, for an app that draws without a
    /// frame. The widget calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let rows = self.split_rows(size);
        self.first_shown = self.first_shown_with(rows.list);
        self.page_rows = rows.list;
    }

    /// The size that shows everything with the border of a panel around it, no
    /// larger than fits in `available`.
    ///
    /// It is that of every row, whatever the filter keeps, so the window stays
    /// the same while someone types. It is at most three fifths of the height,
    /// or 12 rows where that is less.
    #[must_use]
    pub fn wanted_size(&self, available: Size) -> Size {
        layout::wanted_size(&self.rows, &self.settings, available)
    }

    /// The cell for the terminal's cursor when the palette is drawn in `area`.
    /// `None` when the field has no cell there.
    #[must_use]
    pub fn cursor_position(&self, area: Rect) -> Option<Position> {
        let rows = self.split_rows(area.as_size());
        let field_width = area.width.checked_sub(view::PROMPT_WIDTH)?;
        if field_width == 0 || !rows.has_field {
            return None;
        }
        let column = self.field.view(field_width, None).cursor_column;
        Some(Position::new(
            area.x + view::PROMPT_WIDTH + column,
            area.y + u16::from(rows.has_subtitle),
        ))
    }

    /// The rows of the palette, for the area inside the panel.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        view::to_lines(self, size, theme)
    }

    /// The palette as a widget, for the area inside the panel.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |size: Size| {
            self.record_size(size);
            self.to_lines(size, theme)
        })
    }

    fn split_rows(&self, size: Size) -> PaletteRows {
        layout::split_rows(size.height, &self.settings, self.visible.len())
    }

    /// The first row to show when `num_rows` of them fit.
    fn first_shown_with(&self, num_rows: u16) -> usize {
        if num_rows == 0 {
            return self.first_shown;
        }
        first_row_to_show(
            self.first_shown,
            self.highlighted,
            usize::from(num_rows),
            self.visible.len(),
        )
    }

    /// Moves by single rows, past an end if the settings say so.
    fn step(&mut self, rows: i32) {
        let num_rows = self.visible.len();
        if !self.settings.list.should_wrap || num_rows == 0 {
            self.scroll_by(rows);
            return;
        }
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX) % num_rows;
        let forward = if rows < 0 {
            num_rows - distance
        } else {
            distance
        };
        self.highlighted = (self.highlighted + forward) % num_rows;
    }

    /// With no row left the palette stays open, so that a mistyped letter can
    /// be taken back.
    fn choose(&self) -> PaletteOutcome<A> {
        self.highlighted_row()
            .map_or(PaletteOutcome::Consumed, |row| {
                PaletteOutcome::Chosen(self.rows[row].action.clone())
            })
    }

    /// Filters again after an edit and highlights the first row that is left.
    fn finish_edit(&mut self, outcome: LineOutcome) -> PaletteOutcome<A> {
        if outcome == LineOutcome::Edited {
            let query = self.field.text();
            let is_kept = |row: usize| {
                let text = format!("{}. {}", row + 1, self.rows[row].label);
                has_every_word(&text, query)
            };
            self.visible = (0..self.rows.len()).filter(|row| is_kept(*row)).collect();
            self.highlighted = 0;
            self.first_shown = 0;
        }
        PaletteOutcome::Consumed
    }
}

/// Counts and the highlight, never the query.
impl<A> Debug for PaletteState<A> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let num_clusters = self.field.text().graphemes(true).count();
        formatter
            .debug_struct("PaletteState")
            .field("num_query_clusters", &num_clusters)
            .field("num_rows", &self.rows.len())
            .field("num_visible_rows", &self.visible.len())
            .field("highlighted_row", &self.visible.get(self.highlighted))
            .finish_non_exhaustive()
    }
}

/// Whether `text` holds every word of `query`, in any order and any case.
///
/// ```
/// use avandar_tui_widgets::command::has_every_word;
///
/// assert!(has_every_word("New agent pane", "pane new"));
/// assert!(!has_every_word("New agent pane", "pane old"));
/// ```
#[must_use]
pub fn has_every_word(text: &str, query: &str) -> bool {
    let text = text.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

/// A held Esc closes one window and not the one below it as well.
fn outcome_of_closing_key<A>(key: &KeyEvent) -> PaletteOutcome<A> {
    if !ESCAPE.matches(key) && !CTRL_C.matches(key) {
        PaletteOutcome::Ignored
    } else if is_press(key) {
        PaletteOutcome::Cancelled
    } else {
        PaletteOutcome::Consumed
    }
}

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-widgets/src/command/palette/settings.rs`:

```rust
//! What an app may change about a palette.

use crate::command::motion::{ListSettings, MotionTable};

/// How a palette looks and which keys move it.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct PaletteSettings {
    /// What the commands act on, under the title. Default: none.
    pub subtitle: Option<String>,
    /// Shown when the filter leaves nothing. Default: `nothing matches`.
    pub no_match: String,
    /// Default: `MotionTable::typing()`, numbered rows, moving past an end goes
    /// to the other one.
    pub list: ListSettings,
}

impl Default for PaletteSettings {
    fn default() -> Self {
        Self {
            subtitle: None,
            no_match: "nothing matches".to_owned(),
            list: ListSettings::new(MotionTable::typing())
                .with_numbers(true)
                .with_wrapping(true),
        }
    }
}

impl PaletteSettings {
    /// What the commands act on.
    #[must_use]
    pub fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Other words for a filter that leaves nothing.
    #[must_use]
    pub fn with_no_match(mut self, no_match: impl Into<String>) -> Self {
        self.no_match = no_match.into();
        self
    }

    /// Other keys, another marker, a hint.
    #[must_use]
    pub fn with_list(mut self, list: ListSettings) -> Self {
        self.list = list;
        self
    }
}
```

Create `crates/avandar-tui-widgets/src/command/palette/layout.rs`:

```rust
//! How many rows each piece of a palette gets, and how large it wants to be.

use ratatui::layout::Size;

use super::{PaletteRow, PaletteSettings};
use crate::style::width::{cell_width, text_to_portable};

/// Cells kept free beside the widest row.
const GUTTER: usize = 3;
/// The narrowest window with room to spare, border included.
const MIN_WIDTH: usize = 55;
/// The rows a tall list may always have, border included.
const MIN_CAPPED_HEIGHT: u16 = 12;
/// The cells between a label and its shortcut.
const SHORTCUT_GAP: usize = 2;
/// A border at both ends.
const BORDER: usize = 2;

/// The rows inside the panel, from the top: subtitle, field, blank, list,
/// position, hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteRows {
    pub has_subtitle: bool,
    pub has_field: bool,
    pub has_blank: bool,
    /// Rows for commands.
    pub list: u16,
    pub has_position: bool,
    pub has_hint: bool,
}

/// Shares `height` rows. The field comes first, then one command, and only
/// then the rows around them.
pub fn split_rows(height: u16, settings: &PaletteSettings, num_visible: usize) -> PaletteRows {
    let mut rows_left = height;
    let mut take_row = |is_wanted: bool| {
        let is_given = is_wanted && rows_left > 0;
        rows_left -= u16::from(is_given);
        is_given
    };
    let has_field = take_row(true);
    let has_first_row = take_row(true);
    let has_subtitle = take_row(settings.subtitle.is_some());
    let has_blank = take_row(true);
    let has_hint = take_row(settings.list.hint.is_some());
    let list = rows_left + u16::from(has_first_row);
    let has_position = list > 1 && num_visible > usize::from(list);
    PaletteRows {
        has_subtitle,
        has_field,
        has_blank,
        list: list - u16::from(has_position),
        has_position,
        has_hint,
    }
}

/// The size of a panel around the whole palette, kept inside `available`.
pub fn wanted_size<A>(rows: &[PaletteRow<A>], settings: &PaletteSettings, available: Size) -> Size {
    let widest = rows
        .iter()
        .map(|row| row_width(row, settings, rows.len()))
        .max()
        .unwrap_or(0);
    let width = (widest + GUTTER + BORDER).max(MIN_WIDTH);
    let num_around = 2
        + BORDER
        + usize::from(settings.subtitle.is_some())
        + usize::from(settings.list.hint.is_some());
    let height = rows.len().max(1) + num_around;
    let three_fifths = u32::from(available.height) * 3 / 5;
    let three_fifths = u16::try_from(three_fifths).unwrap_or(u16::MAX);
    let tallest = three_fifths.max(MIN_CAPPED_HEIGHT).min(available.height);
    Size::new(
        u16::try_from(width)
            .unwrap_or(u16::MAX)
            .min(available.width),
        u16::try_from(height).unwrap_or(u16::MAX).min(tallest),
    )
}

/// The digits of the largest number.
pub fn number_width(num_rows: usize) -> usize {
    num_rows.to_string().len()
}

fn row_width<A>(row: &PaletteRow<A>, settings: &PaletteSettings, num_rows: usize) -> usize {
    let number = if settings.list.is_numbered {
        number_width(num_rows) + ". ".len()
    } else {
        0
    };
    let shortcut = row.shortcut.as_deref().map_or(0, |shortcut| {
        SHORTCUT_GAP + cell_width(&text_to_portable(shortcut))
    });
    cell_width(settings.list.marker) + number + cell_width(&text_to_portable(&row.label)) + shortcut
}
```

Create `crates/avandar-tui-widgets/src/command/palette/view.rs`:

```rust
//! The rows of a palette.

use ratatui::layout::Size;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::PaletteState;
use super::layout::number_width;
use crate::command::row::fill_selected_row;
use crate::style::fit::{join_to_width, truncate_line};
use crate::style::theme::{Role, Theme};
use crate::style::width::cell_width;

/// Before the text of the field.
pub const PROMPT: &str = "> ";
/// The cells of [`PROMPT`].
pub const PROMPT_WIDTH: u16 = 2;

/// Exactly `size.height` lines, none wider than `size.width`.
pub fn to_lines<A: Clone>(
    palette: &PaletteState<A>,
    size: Size,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let rows = palette.split_rows(size);
    let list = &palette.settings.list;
    let muted = |text: &str| Line::styled(text.to_owned(), theme.style(Role::Muted));
    let subtitle = palette.settings.subtitle.as_deref().map(muted);
    let hint = list.hint.as_deref().map(muted);
    let position = format!("{}/{}", palette.highlighted + 1, palette.visible.len());

    let mut lines = Vec::with_capacity(usize::from(size.height));
    lines.extend(subtitle.filter(|_| rows.has_subtitle));
    lines.extend(
        rows.has_field
            .then(|| field_line(palette, size.width, theme)),
    );
    lines.extend(rows.has_blank.then(Line::default));
    lines.extend(list_lines(palette, rows.list, size.width, theme));
    lines.extend(rows.has_position.then(|| muted(&position)));
    lines.extend(hint.filter(|_| rows.has_hint));
    lines
        .iter()
        .map(|line| truncate_line(line, usize::from(size.width)))
        .collect()
}

fn field_line<A: Clone>(palette: &PaletteState<A>, width: u16, theme: &Theme) -> Line<'static> {
    let view = palette.field.view(width.saturating_sub(PROMPT_WIDTH), None);
    Line::from(vec![
        Span::styled(PROMPT, theme.style(Role::Accent)),
        Span::raw(view.text),
    ])
}

/// The commands on the screen, and blank rows after the last one.
fn list_lines<A: Clone>(
    palette: &PaletteState<A>,
    num_rows: u16,
    width: u16,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let first = palette.first_shown_with(num_rows);
    let num_rows = usize::from(num_rows);
    let mut lines: Vec<Line<'static>> = (first..palette.visible.len())
        .take(num_rows)
        .map(|position| row_line(palette, position, width, theme))
        .collect();
    if lines.is_empty() && num_rows > 0 {
        let no_match = palette.settings.no_match.clone();
        lines.push(Line::styled(no_match, theme.style(Role::Muted)));
    }
    lines.resize(num_rows, Line::default());
    lines
}

/// Marker, number, label, and the shortcut against the right edge.
fn row_line<A: Clone>(
    palette: &PaletteState<A>,
    position: usize,
    width: u16,
    theme: &Theme,
) -> Line<'static> {
    let list = &palette.settings.list;
    let row = palette.visible[position];
    let command = &palette.rows[row];
    let muted = theme.style(Role::Muted);
    let is_highlighted = position == palette.highlighted;
    let marker = if is_highlighted {
        Span::styled(list.marker, theme.style(Role::Accent))
    } else {
        Span::raw(" ".repeat(cell_width(list.marker)))
    };
    let number = if list.is_numbered {
        let digits = number_width(palette.rows.len());
        Span::styled(format!("{:>digits$}. ", row + 1), muted)
    } else {
        Span::raw("")
    };
    let label = Span::styled(command.label.clone(), Style::new());
    let left = Line::from(vec![marker, number, label]);
    let shortcut = Line::styled(command.shortcut.clone().unwrap_or_default(), muted);
    let line = join_to_width(&left, &shortcut, width);
    if is_highlighted {
        fill_selected_row(line, width, theme)
    } else {
        line
    }
}
```

- [ ] **Step 5: Run the tests again**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: PASS, 54 tests.

Run: `cargo test -p avandar-tui-widgets --test command --test settings --test redacted_debug`

Expected: PASS, 2 tests in `command`, 3 in `redacted_debug` and 5 in `settings`.

- [ ] **Step 6: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): choose a command by typing"
```

### Task 3: The catalog

**Files:**

- Create: `src/command/catalog.rs`, `src/command/catalog/tests.rs` in
  `crates/avandar-tui-widgets/`
- Modify: `src/command/mod.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-widgets/src/command/catalog/tests.rs`:

```rust
//! Entries by command, and rows worded by the app.

use super::{Catalog, CatalogEntry};
use crate::command::motion::KeyChord;
use crate::command::shortcuts::{Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Open,
    Archive,
    Quit,
}

/// What must be chosen before a command can run.
#[derive(Debug, PartialEq, Eq)]
struct NeedsTask;

const CATALOG: Catalog<Command, NeedsTask> = Catalog::new(&[
    CatalogEntry {
        command: Command::Open,
        label: "Open the task",
        requirement: Some(NeedsTask),
    },
    CatalogEntry {
        command: Command::Archive,
        label: "Archive the task",
        requirement: Some(NeedsTask),
    },
    CatalogEntry {
        command: Command::Quit,
        label: "Quit",
        requirement: None,
    },
]);

const SHORTCUTS: ShortcutTable<Command> = ShortcutTable::new(&[Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::character('q'), KeyChord::ctrl('q')]),
    label: "quit",
    description: "Leave the app.",
    group: "Everywhere",
    is_in_footer: true,
    commands: ShortcutCommands::Runs(&[Command::Quit]),
}]);

#[test]
fn an_entry_is_found_by_its_command() {
    assert_eq!(CATALOG.entries().len(), 3);
    let entry = CATALOG.entry_for(&Command::Archive).unwrap();
    assert_eq!(entry.label, "Archive the task");
    assert_eq!(entry.requirement, Some(NeedsTask));
}

#[test]
fn palette_rows_are_worded_by_the_app_and_name_the_shortcut() {
    let rows = CATALOG.to_palette_rows(&SHORTCUTS, |entry| match entry.command {
        Command::Archive => None,
        Command::Open => Some("Open \"Buy milk\"".to_owned()),
        Command::Quit => Some(entry.label.to_owned()),
    });
    let rows: Vec<_> = rows
        .iter()
        .map(|row| (row.action, row.label.as_str(), row.shortcut.as_deref()))
        .collect();
    let expected = [
        (Command::Open, "Open \"Buy milk\"", None),
        (Command::Quit, "Quit", Some("q/Ctrl+Q")),
    ];
    assert_eq!(rows, expected);
}
```

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust

pub mod keys;
```

with:

```rust

pub mod catalog;
pub mod keys;
```

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust

pub use keys::{
```

with:

```rust

pub use catalog::{Catalog, CatalogEntry};
pub use keys::{
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: FAIL with ``error[E0583]: file not found for module `catalog` ``.

- [ ] **Step 3: Write the catalog**

Create `crates/avandar-tui-widgets/src/command/catalog.rs`:

```rust
//! Every command an app offers, in one table its palette, its shortcuts and
//! its tests read.

use super::palette::PaletteRow;
use super::shortcuts::ShortcutTable;

/// One command an app offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogEntry<C, R = ()> {
    /// The app's command, usually a variant of an enum it matches in full.
    pub command: C,
    /// What it is called when nothing is known about its target.
    pub label: &'static str,
    /// What must exist before it can run. `None` for nothing.
    pub requirement: Option<R>,
}

/// Every command an app has, in the order a palette lists them.
#[derive(Debug, Clone, Copy)]
pub struct Catalog<C: 'static, R: 'static = ()> {
    entries: &'static [CatalogEntry<C, R>],
}

impl<C: Clone + PartialEq, R> Catalog<C, R> {
    /// The catalog with these entries.
    #[must_use]
    pub const fn new(entries: &'static [CatalogEntry<C, R>]) -> Self {
        Self { entries }
    }

    /// The entries, in order.
    #[must_use]
    pub const fn entries(&self) -> &'static [CatalogEntry<C, R>] {
        self.entries
    }

    /// The entry of `command`.
    #[must_use]
    pub fn entry_for(&self, command: &C) -> Option<&'static CatalogEntry<C, R>> {
        self.entries.iter().find(|entry| entry.command == *command)
    }

    /// Rows for a palette. `to_label` words each row for the moment the
    /// palette opens, and leaves a command out with `None`.
    pub fn to_palette_rows(
        &self,
        shortcuts: &ShortcutTable<C>,
        mut to_label: impl FnMut(&CatalogEntry<C, R>) -> Option<String>,
    ) -> Vec<PaletteRow<C>> {
        self.entries
            .iter()
            .filter_map(|entry| {
                let row = PaletteRow::new(entry.command.clone(), to_label(entry)?);
                Some(PaletteRow {
                    shortcut: shortcuts.keys_for(&entry.command),
                    ..row
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: PASS, 56 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): list an app's commands once"
```

### Task 4: The parity check

**Files:**

- Create: `src/command/shortcuts/parity.rs`,
  `src/command/shortcuts/parity/tests.rs` in `crates/avandar-tui-widgets/`
- Modify: `src/command/mod.rs`, `src/command/motion/chord.rs`,
  `src/command/shortcuts.rs`

- [ ] **Step 1: Write the failing tests**

Each test takes an app that agrees with itself and breaks one thing.

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
pub use shortcuts::{Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable};
```

with:

```rust
pub use shortcuts::{
    ParityProblem, Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable, find_parity_problems,
};
```

In `crates/avandar-tui-widgets/src/command/shortcuts.rs`, replace:

```rust
use ratatui::text::{Line, Span};
```

with:

```rust
mod parity;

use ratatui::text::{Line, Span};

pub use parity::{ParityProblem, find_parity_problems};
```

Create `crates/avandar-tui-widgets/src/command/shortcuts/parity/tests.rs`:

```rust
//! Each kind of problem, from an app built to have it.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{ParityProblem, find_parity_problems};
use crate::command::catalog::{Catalog, CatalogEntry};
use crate::command::motion::KeyChord;
use crate::command::shortcuts::{Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Open,
    Preview,
    Quit,
}

const OPEN: CatalogEntry<Command> = CatalogEntry {
    command: Command::Open,
    label: "Open the task",
    requirement: None,
};
const PREVIEW: CatalogEntry<Command> = CatalogEntry {
    command: Command::Preview,
    label: "Preview the file",
    requirement: None,
};
const QUIT: CatalogEntry<Command> = CatalogEntry {
    command: Command::Quit,
    label: "Quit",
    requirement: None,
};
const CATALOG: Catalog<Command> = Catalog::new(&[OPEN, PREVIEW, QUIT]);

const ENTER: Shortcut<Command> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::plain(KeyCode::Enter), KeyChord::character('O')]),
    label: "open",
    description: "Open what is highlighted.",
    group: "Lists",
    is_in_footer: true,
    // Enter previews when the files have the focus.
    commands: ShortcutCommands::Runs(&[Command::Open, Command::Preview]),
};
const CTRL_Q: Shortcut<Command> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::ctrl('q')]),
    commands: ShortcutCommands::Runs(&[Command::Quit]),
    ..ENTER
};
const HELP: Shortcut<Command> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::plain(KeyCode::BackTab)]),
    commands: ShortcutCommands::None("it only moves the focus"),
    ..ENTER
};

/// The keys the app binds, as it reads them from a terminal.
fn command_for(key: &KeyEvent) -> Option<Command> {
    match (key.code, key.modifiers) {
        (KeyCode::Enter, _) => Some(Command::Preview),
        (KeyCode::Char('O'), KeyModifiers::SHIFT) => Some(Command::Open),
        (KeyCode::Char('q'), KeyModifiers::CONTROL) => Some(Command::Quit),
        _ => None,
    }
}

fn problems_of(
    catalog: &Catalog<Command>,
    rows: &'static [Shortcut<Command>],
) -> Vec<ParityProblem<Command>> {
    find_parity_problems(catalog, &ShortcutTable::new(rows), command_for)
}

#[test]
fn an_app_that_agrees_with_itself_has_no_problems() {
    assert_eq!(problems_of(&CATALOG, &[ENTER, CTRL_Q, HELP]), []);
}

#[test]
fn a_shortcut_for_a_command_no_palette_lists_is_a_problem() {
    let problems = problems_of(&Catalog::new(&[OPEN, PREVIEW]), &[CTRL_Q]);
    let expected = ParityProblem::NotInCatalog {
        keys: "Ctrl+Q".to_owned(),
        command: Command::Quit,
    };
    assert_eq!(problems, [expected]);
}

#[test]
fn a_catalog_repeats_no_command_and_no_label() {
    const SAME_COMMAND: CatalogEntry<Command> = CatalogEntry {
        label: "Leave",
        ..QUIT
    };
    const SAME_LABEL: CatalogEntry<Command> = CatalogEntry {
        label: "Quit",
        ..PREVIEW
    };
    let problems = problems_of(&Catalog::new(&[QUIT, SAME_COMMAND, SAME_LABEL]), &[]);
    let expected = [
        ParityProblem::RepeatedCommand(Command::Quit),
        ParityProblem::RepeatedLabel("Quit"),
    ];
    assert_eq!(problems, expected);
}

#[test]
fn labels_are_written_like_titles() {
    const fn labeled(label: &'static str, entry: CatalogEntry<Command>) -> CatalogEntry<Command> {
        CatalogEntry { label, ..entry }
    }
    const ENTRIES: &[CatalogEntry<Command>] = &[
        labeled("", OPEN),
        labeled("open it", PREVIEW),
        labeled("Quit.", QUIT),
    ];
    let expected = ["", "open it", "Quit."].map(ParityProblem::MalformedLabel);
    assert_eq!(problems_of(&Catalog::new(ENTRIES), &[]), expected);
}

#[test]
fn a_chord_is_named_once_in_a_group() {
    const IN_ANOTHER_GROUP: Shortcut<Command> = Shortcut {
        group: "Everywhere",
        ..CTRL_Q
    };
    assert_eq!(problems_of(&CATALOG, &[CTRL_Q, IN_ANOTHER_GROUP]), []);
    let problems = problems_of(&CATALOG, &[CTRL_Q, CTRL_Q]);
    let expected = ParityProblem::RepeatedChord(KeyChord::ctrl('q'));
    assert_eq!(problems, [expected]);
}

#[test]
fn a_key_that_runs_something_else_is_a_problem() {
    const WRONG: Shortcut<Command> = Shortcut {
        commands: ShortcutCommands::Runs(&[Command::Open]),
        ..CTRL_Q
    };
    const UNBOUND: Shortcut<Command> = Shortcut {
        keys: ShortcutKeys::Chords(&[KeyChord::alt('H')]),
        ..CTRL_Q
    };
    const NOT_NOTHING: Shortcut<Command> = Shortcut {
        commands: ShortcutCommands::None("it scrolls"),
        ..CTRL_Q
    };
    let problems = problems_of(&CATALOG, &[WRONG, UNBOUND]);
    let expected = [
        (KeyChord::ctrl('q'), Command::Open, Some(Command::Quit)),
        (KeyChord::alt('H'), Command::Quit, None),
    ];
    let expected = expected.map(|(chord, listed, runs)| ParityProblem::WrongKeys {
        chord,
        listed: vec![listed],
        runs,
    });
    assert_eq!(problems, expected);
    assert_eq!(problems_of(&CATALOG, &[NOT_NOTHING]).len(), 1);
}

#[test]
fn words_are_not_pressed() {
    const RANGE: Shortcut<Command> = Shortcut {
        keys: ShortcutKeys::Text("1-9"),
        ..ENTER
    };
    assert_eq!(problems_of(&CATALOG, &[RANGE]), []);
}

#[test]
fn every_problem_is_one_sentence() {
    let chord = KeyChord::ctrl('q');
    let wrong_keys = |runs| ParityProblem::WrongKeys {
        chord,
        listed: vec![Command::Open],
        runs,
    };
    let not_in_catalog = ParityProblem::NotInCatalog {
        keys: "q".to_owned(),
        command: Command::Quit,
    };
    let sentences = [
        (
            not_in_catalog,
            "q runs Quit, which the catalog does not list",
        ),
        (
            ParityProblem::RepeatedCommand(Command::Quit),
            "the catalog lists Quit twice",
        ),
        (
            ParityProblem::RepeatedLabel("Quit"),
            "two commands are called \"Quit\"",
        ),
        (
            ParityProblem::MalformedLabel("quit"),
            "the label \"quit\" is empty, starts with a small letter or ends with a period",
        ),
        (
            ParityProblem::RepeatedChord(chord),
            "two rows of one group name Ctrl+Q",
        ),
        (
            wrong_keys(Some(Command::Quit)),
            "Ctrl+Q is listed for [Open] and runs Quit",
        ),
        (
            wrong_keys(None),
            "Ctrl+Q is listed for [Open] and runs nothing",
        ),
    ];
    for (problem, sentence) in sentences {
        assert_eq!(problem.to_string(), sentence);
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: FAIL with ``error[E0583]: file not found for module `parity` ``.

- [ ] **Step 3: Write the check**

A chord becomes a key press the way a terminal reports it: a capital letter with
the Shift bit, Shift and Tab as `BackTab`.

In `crates/avandar-tui-widgets/src/command/motion/chord.rs`, replace:

```rust
        self == pressed || is_same_byte || is_line_feed
    }
}
```

with:

```rust
        self == pressed || is_same_byte || is_line_feed
    }

    /// The key press a terminal reports for this chord.
    pub(in crate::command) const fn to_key(self) -> KeyEvent {
        let shift = KeyModifiers::SHIFT;
        match self.code {
            KeyCode::Tab if self.modifiers.contains(shift) => {
                KeyEvent::new(KeyCode::BackTab, self.modifiers)
            }
            KeyCode::Char(character) if character.is_ascii_uppercase() => {
                KeyEvent::new(self.code, self.modifiers.union(shift))
            }
            _ => KeyEvent::new(self.code, self.modifiers),
        }
    }
}
```

Create `crates/avandar-tui-widgets/src/command/shortcuts/parity.rs`:

```rust
//! Whether an app's catalog, its shortcuts and what its keys do agree.

use std::fmt::{self, Debug, Display, Formatter};

use crossterm::event::KeyEvent;

use super::{Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable};
use crate::command::catalog::Catalog;
use crate::command::motion::KeyChord;

/// Something the catalog and the shortcuts disagree on.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParityProblem<C> {
    /// A shortcut runs a command no palette lists.
    NotInCatalog {
        /// The keys as the row names them.
        keys: String,
        /// What they run.
        command: C,
    },
    /// The catalog lists a command twice.
    RepeatedCommand(C),
    /// Two commands have this label.
    RepeatedLabel(&'static str),
    /// A label is empty, starts with a small letter or ends with a period.
    MalformedLabel(&'static str),
    /// Two rows name the same chord for the same group.
    RepeatedChord(KeyChord),
    /// Pressing the chord does not run what the row says.
    WrongKeys {
        /// The chord that was pressed.
        chord: KeyChord,
        /// What the row says it runs, by what is focused.
        listed: Vec<C>,
        /// What the app runs.
        runs: Option<C>,
    },
}

impl<C: Debug> Display for ParityProblem<C> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInCatalog { keys, command } => {
                write!(
                    formatter,
                    "{keys} runs {command:?}, which the catalog does not list"
                )
            }
            Self::RepeatedCommand(command) => {
                write!(formatter, "the catalog lists {command:?} twice")
            }
            Self::RepeatedLabel(label) => write!(formatter, "two commands are called \"{label}\""),
            Self::MalformedLabel(label) => write!(
                formatter,
                "the label \"{label}\" is empty, starts with a small letter or ends with a period"
            ),
            Self::RepeatedChord(chord) => {
                write!(formatter, "two rows of one group name {chord}")
            }
            Self::WrongKeys {
                chord,
                listed,
                runs: Some(command),
            } => write!(
                formatter,
                "{chord} is listed for {listed:?} and runs {command:?}"
            ),
            Self::WrongKeys {
                chord,
                listed,
                runs: None,
            } => write!(
                formatter,
                "{chord} is listed for {listed:?} and runs nothing"
            ),
        }
    }
}

/// Everything wrong, or nothing. `command_for` is the app's own dispatch: the
/// command a chord runs.
///
/// A row that runs one of several commands by what is focused is right when
/// `command_for` answers any of them. A row that runs no command of the
/// catalog is right when it answers `None`. Rows with [`ShortcutKeys::Text`]
/// are not pressed.
pub fn find_parity_problems<C: Clone + PartialEq, R>(
    catalog: &Catalog<C, R>,
    shortcuts: &ShortcutTable<C>,
    command_for: impl Fn(&KeyEvent) -> Option<C>,
) -> Vec<ParityProblem<C>> {
    let mut problems = catalog_problems(catalog);
    for (index, row) in shortcuts.rows().iter().enumerate() {
        problems.extend(commands_not_listed(row, catalog));
        problems.extend(repeated_chords(row, &shortcuts.rows()[..index]));
        problems.extend(wrong_keys(row, &command_for));
    }
    problems
}

fn catalog_problems<C: Clone + PartialEq, R>(catalog: &Catalog<C, R>) -> Vec<ParityProblem<C>> {
    let entries = catalog.entries();
    let mut problems = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let earlier = &entries[..index];
        if earlier.iter().any(|other| other.command == entry.command) {
            problems.push(ParityProblem::RepeatedCommand(entry.command.clone()));
        }
        if earlier.iter().any(|other| other.label == entry.label) {
            problems.push(ParityProblem::RepeatedLabel(entry.label));
        }
        if is_malformed(entry.label) {
            problems.push(ParityProblem::MalformedLabel(entry.label));
        }
    }
    problems
}

fn is_malformed(label: &str) -> bool {
    label.trim().is_empty() || label.starts_with(char::is_lowercase) || label.ends_with('.')
}

fn commands_not_listed<C: Clone + PartialEq, R>(
    row: &Shortcut<C>,
    catalog: &Catalog<C, R>,
) -> Vec<ParityProblem<C>> {
    row.listed_commands()
        .iter()
        .filter(|command| catalog.entry_for(command).is_none())
        .map(|command| ParityProblem::NotInCatalog {
            keys: row.keys_text(),
            command: command.clone(),
        })
        .collect()
}

const fn chords_of<C>(row: &Shortcut<C>) -> &'static [KeyChord] {
    match row.keys {
        ShortcutKeys::Chords(chords) => chords,
        ShortcutKeys::Text(_) => &[],
    }
}

/// The chords of `row` that a row before it names in the same group, or that
/// it names twice itself.
fn repeated_chords<C>(row: &Shortcut<C>, earlier: &[Shortcut<C>]) -> Vec<ParityProblem<C>> {
    let chords = chords_of(row);
    let is_repeated = |index: usize, chord: &KeyChord| {
        chords[..index].contains(chord)
            || earlier
                .iter()
                .any(|other| other.group == row.group && chords_of(other).contains(chord))
    };
    chords
        .iter()
        .enumerate()
        .filter(|(index, chord)| is_repeated(*index, chord))
        .map(|(_, chord)| ParityProblem::RepeatedChord(*chord))
        .collect()
}

/// Presses every chord of `row`.
fn wrong_keys<C: Clone + PartialEq>(
    row: &Shortcut<C>,
    command_for: impl Fn(&KeyEvent) -> Option<C>,
) -> Vec<ParityProblem<C>> {
    let listed = row.listed_commands();
    let runs_one = matches!(row.commands, ShortcutCommands::Runs(_));
    let is_right = |runs: &Option<C>| {
        runs.as_ref()
            .map_or(!runs_one, |command| listed.contains(command))
    };
    chords_of(row)
        .iter()
        .map(|chord| (*chord, command_for(&chord.to_key())))
        .filter(|(_, runs)| !is_right(runs))
        .map(|(chord, runs)| ParityProblem::WrongKeys {
            chord,
            listed: listed.to_vec(),
            runs,
        })
        .collect()
}

#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: PASS, 64 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): find where commands and keys disagree"
```

### Task 5: The help window

**Files:**

- Create: `src/command/shortcuts/help.rs`,
  `src/command/shortcuts/help/{entry,tests}.rs`,
  `src/command/shortcuts/help/entry/tests.rs` in `crates/avandar-tui-widgets/`
- Modify: `src/command/mod.rs`, `src/command/shortcuts.rs`, `tests/command.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
    ParityProblem, Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable, find_parity_problems,
```

with:

```rust
    HelpOutcome, HelpState, ParityProblem, Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable,
    find_parity_problems,
```

In `crates/avandar-tui-widgets/src/command/shortcuts.rs`, replace:

```rust

mod parity;
```

with:

```rust

mod help;
mod parity;
```

In `crates/avandar-tui-widgets/src/command/shortcuts.rs`, replace:

```rust

pub use parity::{ParityProblem, find_parity_problems};
```

with:

```rust

pub use help::{HelpOutcome, HelpState};
pub use parity::{ParityProblem, find_parity_problems};
```

Create `crates/avandar-tui-widgets/src/command/shortcuts/help/entry/tests.rs`:

```rust
//! The rows of a help table at every kind of width.

use ratatui::text::Line;

use crate::command::motion::KeyChord;
use crate::command::shortcuts::{Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable};
use crate::style::theme::{Palette, Theme};
use crate::style::width::WidthLimit;

const MOVE: Shortcut<()> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::character('j'), KeyChord::character('k')]),
    label: "move",
    description: "Move the highlight down or up.",
    group: "Lists",
    is_in_footer: true,
    commands: ShortcutCommands::Runs(&[()]),
};
const OPEN: Shortcut<()> = Shortcut {
    keys: ShortcutKeys::Text("1-9"),
    description: "Open the row with that number.",
    ..MOVE
};
const QUIT: Shortcut<()> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::ctrl('q')]),
    description: "Leave the app.",
    group: "Everywhere",
    ..MOVE
};
const ALSO_QUIT: Shortcut<()> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::character('q')]),
    group: "Lists",
    ..QUIT
};
const TABLE: ShortcutTable<()> = ShortcutTable::new(&[MOVE, QUIT, OPEN, ALSO_QUIT]);

fn help(width: WidthLimit) -> Vec<String> {
    let lines = TABLE.help_lines(width, &Theme::from_palette(Palette::NoColor));
    lines.iter().map(Line::to_string).collect()
}

#[test]
fn help_lists_keys_right_aligned_beside_wrapped_descriptions() {
    let expected = [
        "Lists",
        "   j/k  Move the highlight",
        "        down or up.",
        "   1-9  Open the row with",
        "        that number.",
        "     q  Leave the app.",
        "",
        "Everywhere",
        "Ctrl+Q  Leave the app.",
    ];
    assert_eq!(help(WidthLimit::Cells(26)), expected);
}

#[test]
fn help_for_a_pipe_wraps_nothing() {
    let expected = [
        "Lists",
        "   j/k  Move the highlight down or up.",
        "   1-9  Open the row with that number.",
        "     q  Leave the app.",
        "",
        "Everywhere",
        "Ctrl+Q  Leave the app.",
    ];
    assert_eq!(help(WidthLimit::Natural), expected);
}

#[test]
fn help_puts_descriptions_below_the_keys_when_it_is_narrow() {
    let expected = [
        "Lists",
        "j/k",
        "  Move the",
        "  highlight",
        "  down or",
        "  up.",
    ];
    assert_eq!(help(WidthLimit::Cells(12))[..6], expected);
    assert_eq!(help(WidthLimit::Cells(0)), Vec::<String>::new());
}
```

Create `crates/avandar-tui-widgets/src/command/shortcuts/help/tests.rs`:

```rust
//! Scrolling, closing, and the text that stays at the top.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;

use super::{HelpOutcome, HelpState};
use crate::command::motion::{KeyChord, Motion};
use crate::command::shortcuts::{Shortcut, ShortcutCommands, ShortcutKeys, ShortcutTable};
use crate::style::theme::{Palette, Theme};
use crate::style::width::WidthLimit;

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);
const OPEN: Shortcut<()> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::plain(KeyCode::Enter)]),
    label: "open",
    description: "Open what is highlighted, or ask for what is missing first.",
    group: "Lists",
    is_in_footer: true,
    commands: ShortcutCommands::Runs(&[()]),
};
const QUIT: Shortcut<()> = Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::ctrl('q')]),
    description: "Leave the app 日本語 now.",
    group: "Everywhere",
    ..OPEN
};
const TABLE: ShortcutTable<()> = ShortcutTable::new(&[OPEN, OPEN, QUIT]);

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

/// Lines `0` to `count - 1`, one short word each.
fn numbered_lines(count: usize) -> Vec<Line<'static>> {
    (0..count).map(|row| Line::raw(row.to_string())).collect()
}

fn first_text(help: &HelpState, size: Size) -> String {
    help.to_lines(size, &PLAIN)[0].to_string()
}

#[test]
fn keys_scroll_and_stop_at_both_ends() {
    let size = Size::new(20, 5);
    let mut help = HelpState::from_lines(numbered_lines(30));
    help.record_size(size);
    let steps = [
        (KeyCode::Down, "1"),
        (KeyCode::Char('j'), "2"),
        (KeyCode::Char('k'), "1"),
        (KeyCode::PageDown, "6"),
        (KeyCode::PageUp, "1"),
        (KeyCode::End, "25"),
        (KeyCode::Down, "25"),
        (KeyCode::Char('g'), "0"),
        (KeyCode::Up, "0"),
    ];
    for (code, top) in steps {
        assert_eq!(help.handle_key(&key(code)), HelpOutcome::Consumed);
        assert_eq!(first_text(&help, size), top, "{code:?}");
    }
}

#[test]
fn scrolling_ends_at_the_wrapped_height() {
    let mut help = HelpState::from_shortcuts(&TABLE);
    let size = Size::new(30, 4);
    help.record_size(size);
    help.scroll_to_end();
    let num_rows = TABLE.help_lines(WidthLimit::Cells(30), &PLAIN).len();
    assert!(num_rows > 7, "the descriptions must wrap");
    let last_page = help.to_lines(size, &PLAIN);
    let all_rows = TABLE.help_lines(WidthLimit::Cells(30), &PLAIN);
    assert_eq!(last_page, all_rows[num_rows - 4..]);
    assert_eq!(help.scroll_by(1), 0);
    assert_eq!(help.scroll_by(-2), -2);
    help.scroll_to_start();
    assert_eq!(first_text(&help, size), "Lists");
}

#[test]
fn a_page_is_ten_rows_before_the_first_draw() {
    let mut help = HelpState::from_lines(numbered_lines(30));
    assert_eq!(help.page_rows(), 10);
    assert_eq!(help.apply(Motion::PageDown(1)), HelpOutcome::Consumed);
    assert_eq!(help.apply(Motion::HalfPageDown(1)), HelpOutcome::Consumed);
    assert_eq!(first_text(&help, Size::new(20, 3)), "15");
    assert_eq!(
        help.apply(Motion::PageDown(u16::MAX)),
        HelpOutcome::Consumed
    );
    assert_eq!(first_text(&help, Size::new(20, 3)), "20");
}

#[test]
fn without_room_a_page_is_one_row() {
    let mut help = HelpState::from_lines(numbered_lines(30));
    help.record_size(Size::new(20, 0));
    assert_eq!(help.page_rows(), 0);
    assert_eq!(help.apply(Motion::PageDown(1)), HelpOutcome::Consumed);
    assert_eq!(first_text(&help, Size::new(20, 5)), "1");
}

#[test]
fn the_text_at_the_top_stays_when_the_width_changes() {
    let words = "one two three four five six seven eight nine ten";
    let mut help = HelpState::from_lines(vec![Line::raw(words), Line::raw(words)]);
    let narrow = Size::new(10, 2);
    help.record_size(narrow);
    assert_eq!(help.scroll_by(3), 3);
    assert_eq!(first_text(&help, narrow), "seven");
    let wide = Size::new(30, 2);
    help.record_size(wide);
    assert_eq!(first_text(&help, wide), "seven eight nine ten");
    help.record_size(narrow);
    assert_eq!(first_text(&help, narrow), "seven");
    // Room for everything: no blank rows after the last line.
    let tall = Size::new(60, 9);
    help.record_size(tall);
    assert_eq!(first_text(&help, tall), words);
}

#[test]
fn it_closes_on_a_press_of_a_closing_chord() {
    let question = KeyChord::character('?');
    let mut help = HelpState::from_shortcuts(&TABLE).with_closing_chords(vec![question]);
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for closing_key in [key(KeyCode::Char('?')), key(KeyCode::Esc), ctrl_c] {
        let of_kind = |kind| KeyEvent {
            kind,
            ..closing_key
        };
        let repeat = of_kind(KeyEventKind::Repeat);
        assert_eq!(help.handle_key(&repeat), HelpOutcome::Consumed);
        let release = of_kind(KeyEventKind::Release);
        assert_eq!(help.handle_key(&release), HelpOutcome::Ignored);
        assert_eq!(help.handle_key(&closing_key), HelpOutcome::Closed);
    }
}

#[test]
fn answers_and_unknown_keys_are_ignored() {
    let mut help = HelpState::from_shortcuts(&TABLE);
    for code in [KeyCode::Enter, KeyCode::Char('h'), KeyCode::Char('x')] {
        assert_eq!(help.handle_key(&key(code)), HelpOutcome::Ignored);
    }
    assert_eq!(help.apply(Motion::Numbered(2)), HelpOutcome::Ignored);
}

#[test]
fn the_wanted_size_shows_everything_that_fits() {
    let help = HelpState::from_shortcuts(&TABLE);
    let size = help.wanted_size(Size::new(200, 60));
    // Key 6, gap 2, description 59, border 2. Six rows and the border.
    assert_eq!(size, Size::new(69, 8));
    let low = help.wanted_size(Size::new(30, 60));
    let wrapped = TABLE.help_lines(WidthLimit::Cells(28), &PLAIN).len();
    assert_eq!(usize::from(low.height), wrapped + 2);
    assert_eq!(help.wanted_size(Size::new(30, 5)), Size::new(30, 5));
}
```

In `crates/avandar-tui-widgets/tests/command.rs`, replace:

```rust
use avandar_tui_widgets::Role;
use avandar_tui_widgets::command::{Motion, PaletteRow, PaletteState};
```

with:

```rust
use avandar_tui_widgets::command::{
    HelpState, KeyChord, Motion, PaletteRow, PaletteState, Shortcut, ShortcutCommands,
    ShortcutKeys, ShortcutTable,
};
use avandar_tui_widgets::style::WidthLimit;
use avandar_tui_widgets::{Role, Theme};
```

In `crates/avandar-tui-widgets/tests/command.rs`, replace:

```rust
];
```

with:

```rust
];

const SHORTCUTS: ShortcutTable<()> = ShortcutTable::new(&[
    Shortcut {
        keys: ShortcutKeys::Chords(&[KeyChord::ctrl('n'), KeyChord::alt('n')]),
        label: "new",
        description: TEXTS[0],
        group: "Pages",
        is_in_footer: true,
        commands: ShortcutCommands::Runs(&[()]),
    },
    Shortcut {
        keys: ShortcutKeys::Text(TEXTS[1]),
        label: TEXTS[2],
        description: TEXTS[3],
        group: TEXTS[1],
        is_in_footer: true,
        commands: ShortcutCommands::None("it has no command"),
    },
]);
```

In `crates/avandar-tui-widgets/tests/command.rs`, replace:

```rust
        }
    });
}
```

with:

```rust
        }
    });
}

#[test]
fn a_help_window_draws_its_rows() {
    let lines = TEXTS.map(Line::raw).to_vec();
    for mut help in [
        HelpState::from_shortcuts(&SHORTCUTS),
        HelpState::from_lines(lines),
    ] {
        for_each_theme_and_size(|theme, size| {
            help.scroll_by(1);
            let lines = help.to_lines(size, theme);
            assert_eq!(lines.len(), usize::from(size.height));
            assert_draws_lines(help.to_widget_mut(theme), &lines, size);
            assert_draws_lines(help.to_widget_mut(theme), &lines, size);
        });
    }
}

#[test]
fn a_footer_and_a_help_table_fit_their_width_and_follow_the_theme() {
    let pinned = Line::raw(TEXTS[2]);
    for_each_theme_and_size(|theme, size| {
        let width = size.width;
        let footer = SHORTCUTS.footer_line(width, &pinned, theme);
        assert_draws_lines(&footer, std::slice::from_ref(&footer), Size::new(width, 1));
        let lines = SHORTCUTS.help_lines(WidthLimit::Cells(width), theme);
        assert_looks(&lines, theme, width);
    });
}

fn assert_looks(lines: &[Line<'_>], theme: &Theme, width: u16) {
    assert_eq!(lines.is_empty(), width == 0);
    if width >= 20 {
        assert_eq!(style_of(&lines[0], "Pages"), theme.style(Role::Heading));
        assert_eq!(style_of(&lines[1], "Ctrl+N"), theme.style(Role::Accent));
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: FAIL with ``error[E0583]: file not found for module `help` ``.

- [ ] **Step 3: Write the window**

A row knows which entry it belongs to and how far into its text it starts. The
window remembers that place and not a row number, so a change of the width keeps
the same text at the top.

In `crates/avandar-tui-widgets/src/command/shortcuts.rs`, replace:

```rust
use crate::style::width::{cell_width, text_to_portable};
```

with:

```rust
use crate::style::width::{WidthLimit, cell_width, text_to_portable};
```

In `crates/avandar-tui-widgets/src/command/shortcuts.rs`, replace:

```rust
        join_to_width(&Line::from(spans), &pinned, width)
    }
}
```

with:

```rust
        join_to_width(&Line::from(spans), &pinned, width)
    }

    /// The rows of the help window.
    #[must_use]
    pub fn help_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        help::table_lines(self, width, theme)
    }
}
```

Create `crates/avandar-tui-widgets/src/command/shortcuts/help.rs`:

```rust
//! The help window: every shortcut by group, or any lines, scrolled.

mod entry;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::Size;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::ShortcutTable;
use crate::command::keys::is_press;
use crate::command::motion::{KeyChord, Motion, MotionTable};
use crate::command::row::motion_to_rows;
use crate::draw::LinesWidget;
use crate::layout::scroll::scroll_offset_by;
use crate::style::theme::{Palette, Theme};
use crate::style::width::WidthLimit;
use entry::{
    HelpEntry, HelpRow, RowStart, entries_from_shortcuts, natural_width, rows_from_entries,
};

/// The rows a page has before the first draw.
const DEFAULT_PAGE_ROWS: u16 = 10;
/// The cells and rows of a border around the window.
const BORDER: u16 = 2;

/// A window over long content: a help table, or any lines.
#[derive(Debug, Clone)]
pub struct HelpState {
    entries: Vec<HelpEntry>,
    closing_chords: Vec<KeyChord>,
    /// The size of the last draw.
    size: Option<Size>,
    /// Where each row of the last draw starts. One per entry before it.
    row_starts: Vec<RowStart>,
    /// The text the window starts with. It stays when the width changes.
    top: RowStart,
}

/// What a key or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpOutcome {
    /// Nothing the window has a use for.
    Ignored,
    /// The window took it. It may need drawing again.
    Consumed,
    /// Esc, Ctrl+C or one of the app's own closing chords.
    Closed,
}

impl HelpState {
    /// The shortcuts of an app, by group.
    #[must_use]
    pub fn from_shortcuts<C: Clone + PartialEq>(table: &ShortcutTable<C>) -> Self {
        Self::from_entries(entries_from_shortcuts(table))
    }

    /// Any lines. They are wrapped to the window.
    #[must_use]
    pub fn from_lines(lines: Vec<Line<'static>>) -> Self {
        Self::from_entries(lines.into_iter().map(HelpEntry::Text).collect())
    }

    fn from_entries(entries: Vec<HelpEntry>) -> Self {
        Self {
            row_starts: (0..entries.len()).map(RowStart::of_entry).collect(),
            entries,
            closing_chords: vec![KeyChord::plain(KeyCode::Esc), KeyChord::ctrl('c')],
            size: None,
            top: RowStart::of_entry(0),
        }
    }

    /// Chords that close it besides Esc and Ctrl+C, the one that opened it
    /// for instance.
    #[must_use]
    pub fn with_closing_chords(mut self, chords: Vec<KeyChord>) -> Self {
        self.closing_chords.extend(chords);
        self
    }

    /// Reads one key: the closing chords, then the movements of
    /// [`MotionTable::one_handed`].
    pub fn handle_key(&mut self, key: &KeyEvent) -> HelpOutcome {
        if key.kind == KeyEventKind::Release {
            return HelpOutcome::Ignored;
        }
        if self.closing_chords.iter().any(|chord| chord.matches(key)) {
            // The chord that opened the window may still be held.
            return if is_press(key) {
                HelpOutcome::Closed
            } else {
                HelpOutcome::Consumed
            };
        }
        MotionTable::one_handed()
            .motion_for(key)
            .map_or(HelpOutcome::Ignored, |motion| self.apply(*motion))
    }

    /// Scrolls. Motions that choose, go back or move sideways are `Ignored`.
    pub fn apply(&mut self, motion: Motion) -> HelpOutcome {
        let Some(rows) = motion_to_rows(motion, self.page_rows()) else {
            return HelpOutcome::Ignored;
        };
        self.scroll_by(rows);
        HelpOutcome::Consumed
    }

    /// Scrolls, stopping at the first row and at the last full page. Returns
    /// how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let page_rows = usize::from(self.page_rows().max(1));
        let first_row = self.first_row(&self.row_starts, page_rows);
        let (offset, moved) = scroll_offset_by(first_row, rows, page_rows, self.row_starts.len());
        if let Some(start) = self.row_starts.get(offset) {
            self.top = *start;
        }
        moved
    }

    /// Shows the first row.
    pub fn scroll_to_start(&mut self) {
        self.scroll_by(-i32::MAX);
    }

    /// Shows the last full page.
    pub fn scroll_to_end(&mut self) {
        self.scroll_by(i32::MAX);
    }

    /// The rows of the last draw. Ten before it.
    #[must_use]
    pub fn page_rows(&self) -> u16 {
        self.size.map_or(DEFAULT_PAGE_ROWS, |size| size.height)
    }

    /// The size of the area inside the panel, for an app that draws without a
    /// frame. The widget calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let has_same_width = self.size.is_some_and(|last| last.width == size.width);
        if !has_same_width {
            self.row_starts = self
                .rows_at(size.width, &Theme::from_palette(Palette::NoColor))
                .iter()
                .map(|row| row.start)
                .collect();
        }
        self.size = Some(size);
    }

    /// The size that shows everything with the border of a panel around it, no
    /// larger than fits in `available`.
    #[must_use]
    pub fn wanted_size(&self, available: Size) -> Size {
        let widest = u16::try_from(natural_width(&self.entries)).unwrap_or(u16::MAX);
        let width = widest.saturating_add(BORDER).min(available.width);
        let theme = Theme::from_palette(Palette::NoColor);
        let num_rows = self.rows_at(width.saturating_sub(BORDER), &theme).len();
        let height = u16::try_from(num_rows).unwrap_or(u16::MAX);
        Size::new(width, height.saturating_add(BORDER).min(available.height))
    }

    /// The rows of the window, for the area inside the panel.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let height = usize::from(size.height);
        let rows = self.rows_at(size.width, theme);
        let starts: Vec<RowStart> = rows.iter().map(|row| row.start).collect();
        let first_row = self.first_row(&starts, height);
        let mut lines: Vec<Line<'static>> = rows
            .into_iter()
            .skip(first_row)
            .take(height)
            .map(|row| row.line)
            .collect();
        lines.resize(height, Line::default());
        lines
    }

    /// The window as a widget, for the area inside the panel.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |size: Size| {
            self.record_size(size);
            self.to_lines(size, theme)
        })
    }

    fn rows_at(&self, width: u16, theme: &Theme) -> Vec<HelpRow> {
        rows_from_entries(&self.entries, WidthLimit::Cells(width), theme)
    }

    /// The row that holds the text at the top, or an earlier one when blank
    /// rows would follow the last.
    fn first_row(&self, starts: &[RowStart], num_shown: usize) -> usize {
        starts
            .partition_point(|start| *start <= self.top)
            .saturating_sub(1)
            .min(starts.len().saturating_sub(num_shown))
    }
}

/// The rows of the help window for `table`.
pub(super) fn table_lines<C: Clone + PartialEq>(
    table: &ShortcutTable<C>,
    width: WidthLimit,
    theme: &Theme,
) -> Vec<Line<'static>> {
    rows_from_entries(&entries_from_shortcuts(table), width, theme)
        .into_iter()
        .map(|row| row.line)
        .collect()
}

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-widgets/src/command/shortcuts/help/entry.rs`:

```rust
//! What a help window lists, and its rows at a width.

use std::iter::once;

use ratatui::text::{Line, Span};

use crate::command::shortcuts::ShortcutTable;
use crate::style::fit::{allocate_column_widths, truncate_to_width};
use crate::style::theme::{Role, Theme};
use crate::style::width::{WidthLimit, cell_width, text_to_portable};
use crate::style::wrap::wrap_line_to_rows;

/// The cells between a key and its description.
const KEY_GAP: u16 = 2;
/// Below this width a description goes under its keys, indented.
const MIN_SIDE_BY_SIDE_WIDTH: u16 = 20;

/// One piece of the content.
#[derive(Debug, Clone)]
pub enum HelpEntry {
    /// The name of a group.
    Heading(&'static str),
    /// Between two groups.
    Blank,
    Shortcut {
        keys: String,
        description: &'static str,
    },
    /// A line of the app.
    Text(Line<'static>),
}

/// Where a row starts in the content. In order, and never the same for two
/// rows, so the text at the top can be found again at another width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RowStart {
    entry: usize,
    /// 0 for the first row, else how far into the text the row starts.
    offset: usize,
}

impl RowStart {
    /// The first row of an entry.
    pub const fn of_entry(entry: usize) -> Self {
        Self { entry, offset: 0 }
    }
}

/// One drawn row.
pub struct HelpRow {
    pub start: RowStart,
    pub line: Line<'static>,
}

/// The groups of `table`, a heading above each and a blank row between them.
pub fn entries_from_shortcuts<C: Clone + PartialEq>(table: &ShortcutTable<C>) -> Vec<HelpEntry> {
    let mut entries = Vec::new();
    for (name, rows) in table.groups() {
        if !entries.is_empty() {
            entries.push(HelpEntry::Blank);
        }
        entries.push(HelpEntry::Heading(name));
        entries.extend(rows.into_iter().map(|row| HelpEntry::Shortcut {
            keys: row.keys_text(),
            description: row.description,
        }));
    }
    entries
}

/// The cells the content takes when nothing is wrapped.
pub fn natural_width(entries: &[HelpEntry]) -> usize {
    let key_width = widest_keys(entries);
    let width_of = |entry: &HelpEntry| match entry {
        HelpEntry::Blank => 0,
        HelpEntry::Heading(name) => portable_width(name),
        HelpEntry::Shortcut { description, .. } => {
            key_width + usize::from(KEY_GAP) + portable_width(description)
        }
        HelpEntry::Text(line) => portable_width(&line.to_string()),
    };
    entries.iter().map(width_of).max().unwrap_or(0)
}

/// Every row of `entries`. None at all when there are no cells.
pub fn rows_from_entries(entries: &[HelpEntry], limit: WidthLimit, theme: &Theme) -> Vec<HelpRow> {
    if limit == WidthLimit::Cells(0) {
        return Vec::new();
    }
    let columns = Columns::new(entries, limit);
    entries
        .iter()
        .enumerate()
        .flat_map(|(entry, content)| {
            let rows = entry_rows(content, limit, columns, theme);
            rows.into_iter().map(move |(offset, line)| HelpRow {
                start: RowStart { entry, offset },
                line,
            })
        })
        .collect()
}

/// Where keys and descriptions go.
#[derive(Clone, Copy)]
enum Columns {
    /// Keys right-aligned in the first column. The description is wrapped to
    /// the second one.
    SideBySide {
        key_width: usize,
        description: WidthLimit,
    },
    /// The description below its keys.
    Stacked { width: u16 },
}

impl Columns {
    fn new(entries: &[HelpEntry], limit: WidthLimit) -> Self {
        let WidthLimit::Cells(width) = limit else {
            let key_widths = entries.iter().map(|entry| match entry {
                HelpEntry::Shortcut { keys, .. } => cell_width(keys),
                _ => 0,
            });
            return Self::SideBySide {
                key_width: key_widths.max().unwrap_or(0),
                description: WidthLimit::Natural,
            };
        };
        if width < MIN_SIDE_BY_SIDE_WIDTH {
            return Self::Stacked { width };
        }
        let key_width = u16::try_from(widest_keys(entries)).unwrap_or(u16::MAX);
        let room = width - KEY_GAP;
        let key_width = allocate_column_widths(&[key_width, u16::MAX], room)[0];
        Self::SideBySide {
            key_width: usize::from(key_width),
            description: WidthLimit::Cells(room - key_width),
        }
    }
}

/// The rows of one entry, each with its [`RowStart::offset`].
fn entry_rows(
    entry: &HelpEntry,
    limit: WidthLimit,
    columns: Columns,
    theme: &Theme,
) -> Vec<(usize, Line<'static>)> {
    match entry {
        HelpEntry::Blank => vec![(0, Line::default())],
        HelpEntry::Heading(name) => {
            wrap_to_limit(&Line::styled(*name, theme.style(Role::Heading)), limit)
        }
        HelpEntry::Text(line) => wrap_to_limit(line, limit),
        HelpEntry::Shortcut { keys, description } => match columns {
            Columns::SideBySide {
                key_width,
                description: limit,
            } => side_by_side(keys, description, key_width, limit, theme),
            Columns::Stacked { width } => stacked(keys, description, width, theme),
        },
    }
}

fn side_by_side(
    keys: &str,
    description: &str,
    key_width: usize,
    limit: WidthLimit,
    theme: &Theme,
) -> Vec<(usize, Line<'static>)> {
    let keys = match limit {
        WidthLimit::Natural => keys.to_owned(),
        WidthLimit::Cells(_) => truncate_to_width(keys, key_width).into_owned(),
    };
    let padding = " ".repeat(key_width - cell_width(&keys));
    let gap = " ".repeat(usize::from(KEY_GAP));
    let indent = " ".repeat(key_width);
    let mut rows = wrap_to_limit(&Line::raw(description.to_owned()), limit).into_iter();
    let first_text = rows.next().map(|(_, line)| format!("{gap}{line}"));
    let first_row = Line::from(vec![
        Span::raw(padding),
        Span::styled(keys, theme.style(Role::Accent)),
        Span::raw(first_text.unwrap_or_default()),
    ]);
    let rows = rows.map(|(offset, line)| (1 + offset, Line::raw(format!("{indent}{gap}{line}"))));
    once((0, first_row)).chain(rows).collect()
}

fn stacked(
    keys: &str,
    description: &str,
    width: u16,
    theme: &Theme,
) -> Vec<(usize, Line<'static>)> {
    let keys = truncate_to_width(keys, usize::from(width)).into_owned();
    let keys = Line::from(Span::styled(keys, theme.style(Role::Accent)));
    let indent = KEY_GAP.min(width - 1);
    let limit = WidthLimit::Cells(width - indent);
    let indent = " ".repeat(usize::from(indent));
    let description = wrap_to_limit(&Line::raw(description.to_owned()), limit)
        .into_iter()
        .map(|(offset, line)| (1 + offset, Line::raw(format!("{indent}{line}"))));
    once((0, keys)).chain(description).collect()
}

/// The rows of `line` and where each starts in it. `Natural` is the line as it
/// was given.
fn wrap_to_limit(line: &Line<'static>, limit: WidthLimit) -> Vec<(usize, Line<'static>)> {
    match limit {
        WidthLimit::Natural => vec![(0, line.clone())],
        WidthLimit::Cells(width) => wrap_line_to_rows(line, width)
            .into_iter()
            .map(|row| (row.source_range().start, row.into_line()))
            .collect(),
    }
}

fn widest_keys(entries: &[HelpEntry]) -> usize {
    let widths = entries.iter().map(|entry| match entry {
        HelpEntry::Shortcut { keys, .. } => portable_width(keys),
        _ => 0,
    });
    widths.max().unwrap_or(0)
}

fn portable_width(text: &str) -> usize {
    cell_width(&text_to_portable(text))
}

#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --lib command`

Expected: PASS, 75 tests.

Run: `cargo test -p avandar-tui-widgets --test command`

Expected: PASS, 4 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): show an app's keys in a help window"
```

### Task 6: Finish

**Files:**

- Modify: `crates/avandar-tui-widgets/README.md`,
  `crates/avandar-tui-widgets/src/lib.rs`, `docs/widgets.md`,
  `docs/architecture.md`
- Delete: `docs/plans/m10-command.md`

- [ ] **Step 1: Write the docs**

The crate's page. The example is compiled and run as a doc test.

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
  them into motions, and vim's counts.
```

with:

```markdown
  them into motions, vim's counts, a command palette, and a footer and a help
  window from one table of shortcuts.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown

## License
```

with:

````markdown

## A palette, a footer and a help window from two tables

An app lists its commands once and its keys once. The palette names the key of
each command, the footer and the help window are drawn from the same rows, and
one test finds what does not agree.

```rust
use avandar_tui_widgets::command::{
    Catalog, CatalogEntry, KeyChord, PaletteOutcome, PaletteState, Shortcut, ShortcutCommands,
    ShortcutKeys, ShortcutTable, find_parity_problems,
};
use crossterm::event::{KeyCode, KeyEvent};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Command {
    NewPage,
    Quit,
}

const CATALOG: Catalog<Command> = Catalog::new(&[
    CatalogEntry { command: Command::NewPage, label: "New page", requirement: None },
    CatalogEntry { command: Command::Quit, label: "Quit", requirement: None },
]);
const SHORTCUTS: ShortcutTable<Command> = ShortcutTable::new(&[Shortcut {
    keys: ShortcutKeys::Chords(&[KeyChord::ctrl('q')]),
    label: "quit",
    description: "Leave the app.",
    group: "Everywhere",
    is_in_footer: true,
    commands: ShortcutCommands::Runs(&[Command::Quit]),
}]);

let rows = CATALOG.to_palette_rows(&SHORTCUTS, |entry| Some(entry.label.to_owned()));
let mut palette = PaletteState::new("Commands", rows);
for letter in "qui".chars() {
    let _ = palette.handle_key(&KeyEvent::from(KeyCode::Char(letter)));
}
let outcome = palette.handle_key(&KeyEvent::from(KeyCode::Enter));
assert_eq!(outcome, PaletteOutcome::Chosen(Command::Quit));

let command_for = |key: &KeyEvent| KeyChord::ctrl('q').matches(key).then_some(Command::Quit);
assert_eq!(find_parity_problems(&CATALOG, &SHORTCUTS, command_for), []);
```

## License
````

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! Alt keys and an app's key layers. [`input`] has a line of text being typed.
```

with:

```rust
//! Alt keys and an app's key layers. [`input`] has a line of text being typed.
//! `command` also has a palette, and an app's shortcuts as one table that its
//! footer, its help window and its tests are made from.
```

The guide:

Append to `docs/widgets.md`:

```markdown
## Commands

An app has two tables: a `Catalog` of its commands and a `ShortcutTable` of its
keys. Everything a person sees about either is made from them.

### The palette

`PaletteState` is a filter field above numbered commands. The app draws the
panel around it, and gives it keys and pastes while it is open.

- **Keys**: the table of its settings first, `typing()` by default, then the line
  editor, then Esc and Ctrl+C. So Ctrl+K moves up here, and Ctrl+U and Ctrl+W
  edit. A key that is a motion the palette has no use for reaches the field.
- **The filter** keeps rows that have every word typed, in any order and case.
  It also reads the number, and a row keeps the number it had at the start.
- **Enter with nothing left does nothing**, so a mistyped letter can be taken
  back. A held Enter or Esc acts once.
- **`wanted_size`** is the size of the panel, border included, for all rows. The
  window does not shrink while someone types.
- In a low window the field stays longest, then one command, then the subtitle,
  the blank row and the hint.
- `apply` takes a motion, for an app whose keys are motions already.

It also is the shape of any short list that is filtered by typing. The actions
are any type that can be cloned.

### Shortcuts

| Made from the table | How |
| --- | --- |
| The key of a palette row | `keys_for`: the first row that runs the command |
| The footer | `footer_line`: the rows marked for it, as many as fit, and one text that keeps its place at the right end. It stops at the first that does not fit, so the most important come first. |
| The help window | `HelpState::from_shortcuts`, or `help_lines` for a pipe |
| A test | `find_parity_problems` |

`HelpState` shows any lines, wrapped, with the motions of `one_handed()`. It
closes on Esc, Ctrl+C and the chords the app adds, on a press only: the chord
that opened it may still be held. When the width changes, the text at the top
stays at the top.

`find_parity_problems` presses every chord of the table on the app's own dispatch
and compares the command. It also finds commands the palette does not list,
labels and chords that are there twice, and labels that do not read as titles. An
app asserts in one test that the list is empty.
```

The architecture page:

In `docs/architecture.md`, replace:

```markdown
| `command` | Chords and motions, vim's counts, Alt keys, an app's key layers |
```

with:

```markdown
| `command` | Chords and motions, vim's counts, Alt keys, an app's key layers, the palette, shortcuts and help |
```

In `docs/architecture.md`, replace:

```markdown
in it. The terminal crate is a development dependency for that program only.
```

with:

```markdown
in it. The terminal crate is a development dependency for that program only.

The palette, the shortcuts and the help window are also in `command`. They share
`command/row.rs`: how far a motion goes in a list of rows, and the look of a
selected row. A list state remembers the size it was drawn at and nothing about
the terminal, so drawing it twice gives the same cells.
```

- [ ] **Step 2: Run every check**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
```

Expected: no warning and no failure. Fix what they report, then run all of them
again.

- [ ] **Step 3: Terminal layers**

None of its own: this slice adds no program, reads no new key and draws no new
glyph. `m10-widget-lab` draws the palette in every terminal and clicks it. CI
runs the scenarios of `m10-keys` again in Step 5.

- [ ] **Step 4: Delete this plan and commit**

```sh
git rm docs/plans/m10-command.md
git add docs crates/avandar-tui-widgets
git commit -m "docs(widgets): describe the palette, shortcuts and help"
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.
