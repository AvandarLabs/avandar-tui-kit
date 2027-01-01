# `m7-pty-render` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** An app draws a pane in its own frame with the real cursor in the right
place, selects and copies text in it, and hands the mouse to a child that asked
for it. A joined family never moves the text beside it, and is copied as it was
printed.

**Architecture:** `PaneView` draws the emulator's cells itself, each in the
column the child put it in. `PaneSurface` wraps `ratatui_mouse::Vt100Surface`
and changes two answers, so that a character over several cells is one. Both
read the screen under its lock, and copies never come from what was drawn.

**Tech Stack:** Rust 1.88, edition 2024, ratatui 0.30, vt100 0.16, ratatui-mouse.
The labs: Node 22 and Python 3.10 or later.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M7](../specs/roadmap.md#m7-avandar-tui-pty) and the pty
spec: [drawing](../specs/avandar-tui-pty.md#drawing),
[mouse and copying](../specs/avandar-tui-pty.md#mouse-and-copying),
[characters that take several cells](../specs/avandar-tui-pty.md#characters-that-take-several-cells),
[example programs](../specs/avandar-tui-pty.md#example-programs),
[test plan](../specs/avandar-tui-pty.md#test-plan),
[Windows proofs](../specs/avandar-tui-pty.md#windows-proofs).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks), including the lab setup and Python check.

This slice needs `m7-pty-pane` and `m4-style`. These commands show that both have
landed:

```sh
test ! -e docs/plans/m7-pty-pane.md || exit 1
test ! -e docs/plans/m4-style.md || exit 1
ls crates/avandar-tui-pty/examples/pane_lab.rs                  # the file
git grep -nE 'pub fn (text_to_portable|wrap_line)\(' -- crates/avandar-tui-widgets/src/style    # two lines
```

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The umbrella's feature `mouse` is `["dep:ratatui-mouse", "avandar-tui-term?/mouse"]` | `grep -n '^mouse = ' crates/avandar-tui-kit/Cargo.toml` | Keep what it has, and add `"avandar-tui-pty?/mouse"` at the end |
| `avandar-tui-term` is a row of `[workspace.dependencies]` and `avandar-tui-pty` is none | `grep -n '^avandar-tui-term\|^avandar-tui-pty' Cargo.toml` prints one line | Add the row of Task 5 beside the other crates of the toolkit, with their version |
| `avandar-tui-term` has the feature `mouse`, and with it `TerminalStep::Mouse` | `grep -n '^mouse' crates/avandar-tui-term/Cargo.toml; grep -n '^    Mouse,' crates/avandar-tui-term/src/guard/settings.rs` prints two lines | Only `run` in `crates/avandar-tui-pty/examples/pane_lab/session.rs` uses it. Turn the mouse on there with `ratatui_mouse::enable_mouse_reporting` behind the guard, and off before `restore`. |
| `avandar_tui_widgets::style` has `cell_width`, `text_to_portable(&str) -> Cow<'_, str>` and `wrap_line(&Line, u16)` | `grep -n '^pub use' crates/avandar-tui-widgets/src/style/mod.rs` | Only `render.rs`, `render/cells.rs` and the lab call them. Adapt them there. |
| `pane_lab` is as `m7-pty-pane` left it, and `m8-agent-control` has not changed it | `grep -c 'PANE_LAB_CHILD_LOG' crates/avandar-tui-pty/examples/pane_lab/app.rs` prints 0 | Its lines stay. None of the edits of Task 4 touches them. |
| `docs/terminals.md` has the section "A child in a pane" with the rows P1 to P11 | `grep -n '^### A child in a pane' docs/terminals.md` prints one line | Add the rows of Task 6 to the table that has the others |

## Interfaces

### Consumes

```rust
// this crate, from m7-pty-encoding and m7-pty-pane
pub struct Pane {
    screen: SharedScreen,             // lock() gives a ScreenState with the Emulator
    // ...
}
impl Pane { /* status, with_screen, write, scroll_by, size, modes, resize */ }
pub(crate) struct ScreenView<'a>;     // over vt100::Screen, implements PaneScreen
pub(crate) fn find_clusters(rows: &[CellRow<'_>]) -> Vec<Cluster>;
pub(crate) fn does_row_continue(row: &CellRow<'_>, next_row: &CellRow<'_>) -> bool;

// avandar_tui_widgets::style
pub fn text_to_portable(text: &str) -> Cow<'_, str>;
pub fn cell_width(text: &str) -> usize;
pub fn wrap_line(line: &Line<'_>, width: u16) -> Vec<Line<'static>>;

// ratatui_mouse
pub trait SelectableSurface { /* origin, line_bounds, character_at, word_at, line_at, text, scroll_by, pane_request */ }
impl<'a> Vt100Surface<'a> {
    pub fn new(screen: &'a mut ::vt100::Screen) -> Self;
}
impl PaneMouseRequest {
    pub fn from_screen(screen: &::vt100::Screen) -> Self;
}
```

### Produces

Every item is re-exported from the crate root, `PaneSurface` behind `mouse`.
`#[must_use]` attributes and docs are left out here.

```rust
#[derive(Clone)]
pub struct PaneView<'a> { /* private */ }

impl fmt::Debug for PaneView<'_> { /* ... */ }

impl<'a> PaneView<'a> {
    pub const fn new(pane: &'a Pane) -> Self;

    pub const fn focused(self, is_focused: bool) -> Self;
    pub fn dormant_text(self, text: impl Into<Text<'a>>) -> Self;
    pub fn ended_text(self, text: impl Into<Text<'a>>) -> Self;
}

impl StatefulWidget for PaneView<'_> {
    type State = PaneViewState;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneViewState { /* private */ }

impl PaneViewState {
    pub const fn cursor(&self) -> Option<Position>;
}
```

Behind `mouse`:

```rust
pub struct PaneSurface<'a> { /* private */ }

impl Pane {
    pub fn surface(&mut self) -> PaneSurface<'_>;
}

impl PaneSurface<'_> {
    pub const fn selection_only(self) -> Self;
}

impl SelectableSurface for PaneSurface<'_> { /* over Vt100Surface */ }
```

The umbrella has the feature `pty`, which is `avandar_tui_kit::pty`. With
`mouse` on as well, the surface is there.

## Files

Under `crates/avandar-tui-pty/` unless the row says otherwise. A module with
longer tests has them in `<module>/tests.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml` | Change | The feature `mouse`, what the lab needs, and the crate becomes publishable |
| `src/screen/{clusters,scanner,emulator}.rs` and their tests, `src/screen/view.rs` | Change | Height-only resize, shared grapheme boundaries, line drawing and repeat |
| `docs/specs/avandar-tui-pty.md` | Change | After the pane slice, align the resize, copying, emulator limits and test rows with Tasks 0 and 4a |
| `src/surface.rs` | Create | `PaneSurface`, `Pane::surface` |
| `src/surface/rows.rs` | Create | Copies of the rows around a point, read one by one |
| `src/render.rs` | Create | `PaneView`, `PaneViewState` |
| `src/render/cells.rs` | Create | The cells of a screen in a buffer |
| `src/lib.rs`, `README.md` | Change | The new exports and the first page |
| `src/pane.rs`, `src/pane/view.rs`, `src/status.rs`, `src/screen.rs`, `src/screen/view.rs`, `src/screen/emulator.rs` | Change | What drawing and the surface need of the screen, inside the crate |
| `tests/surface.rs` | Create | Proofs 6 and 7: the mouse and copies with a real child |
| `tests/drawing.rs` | Create | The view with a real child |
| `tests/support/pane.rs` | Change | A child that prints a text |
| `examples/pane_lab.rs`, `examples/pane_lab/{app,args,draw,records}.rs` | Change | The lab draws with `PaneView` and has the new commands |
| `examples/pane_lab/session.rs` | Create | The lab's own terminal and its loop |
| `examples/pane_lab/pointer.rs` | Create | The mouse of the lab, and its copies |
| `examples/pane_lab/measure.rs` | Create | Asks the terminal where the cursor and the drawn marks are |
| `rig/xterm/src/labs/pane_lab.mjs`, `rig/xterm/src/labs/pane_lab/{session,writes}.mjs` | Change | The rows of P14 to P19, and one step they share |
| `rig/xterm/src/labs/pane_lab/printed.mjs` | Create | What a child prints and what must become of it, also for Orca |
| `rig/xterm/src/labs/pane_lab/drawing.mjs`, `rig/xterm/src/labs/pane_lab/pointer.mjs` | Create | P14, P15, P18 and P19, and P16 and P17 |
| `rig/orca/labs/pane_lab.mjs`, `rig/orca/labs/pane_lab/scenarios.mjs` | Change | The rows of P14, P15 and P18 |
| `rig/orca/labs/pane_lab/drawing.mjs` | Create | Those three in Orca |
| `rig/iterm2/driver/labs/pane_lab.py` | Change | The rows of P14 to P19 |
| `rig/iterm2/driver/labs/pane_scenarios/*.py` | Create | Those six in iTerm2 |
| `rig/xterm/test/unit/pane_lab_printed.test.mjs`, `rig/orca/test/pane_lab_drawing.test.mjs`, `rig/iterm2/tests/test_pane_scenarios_unit.py` | Create | The checks of the scenarios themselves |
| Root `Cargo.toml`, root `README.md`, `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/src/lib.rs` | Change | The crate joins the umbrella |
| `crates/avandar-tui-kit/tests/pty.rs` | Create | The umbrella's `pty`, alone and with `mouse` |
| `docs/pty.md`, `docs/architecture.md`, `docs/mouse.md`, `docs/terminals.md`, `docs/milestones.md` | Change | Drawing, copying, and what was measured |

## Rules for this slice

- **The Windows proofs need a surface.** After Task 0, Task 1 builds it and
  Task 2 pushes and reads CI. No later task starts before proofs 6 and 7 have
  passed. The other routes are Tasks 7 and 8, behind the last task. Each is done
  only when Task 2 sends you there.
- **The branch stays clean for clippy at each commit.** CI's Windows job runs
  clippy before the tests, so a warning would hide the proofs.
- **No library draws the cells.** One that draws an emulator's screen puts each
  cell's text into the buffer as it is, and the rewrite of characters over
  several cells would have to go over all of them again.
- **A copy never comes from the buffer**, and a drawing never changes the pane.
- **One lock at a time.** A `PaneSurface` holds the screen's lock for as long as
  it lives. No test and no part of the lab keeps one across a call of the pane.
- Tests with real children need the example, so run `cargo test -p avandar-tui-pty`
  as the steps say, and not `--lib` alone.

---

### Task 0: Preserve line boundaries before creating a surface

**Files:** Under `crates/avandar-tui-pty/src/screen/` change `emulator.rs`,
`emulator/tests/edges.rs`, `clusters.rs` and `clusters/tests.rs`.
Update the resize and copying rules in `docs/specs/avandar-tui-pty.md`
and `docs/pty.md`. Keep the current child, history and cursor guarantees.

- [ ] Record `cargo test --locked -p avandar-tui-pty -- --list` and the
  passing baseline before changing it. Use the list per platform.
- [ ] **ATK-45.** In `emulator/tests/edges.rs` use the existing `emulator`
  and `wrapped_rows` helpers. Exercise the main and alternate grids, both
  visible and hidden at resize. Include a pending write, the empty gap
  left by a wide character and a cluster spanning a real wrap.

```rust
#[test]
fn height_changes_keep_wraps_and_pending_columns() {
    for (enter, hide, show) in [
        ("", "", ""),
        ("", "\x1b[?47h", "\x1b[?47l"),
        ("\x1b[?47h", "", ""),
        ("\x1b[?47h", "\x1b[?47l", "\x1b[?47h"),
    ] {
        for height in [3, 5] {
            for (before, after, expected) in [
                ("abcd", "e", "abcd\ne"),
                ("ab中", "e", "ab中\ne"),
                ("abc中", "e", "abc\n中e"),
                ("ab👍🏽x", "", "ab👍\n🏽x"),
            ] {
                let mut pane = emulator(4, 4);
                pane.feed(format!("{enter}{before}{hide}").as_bytes());
                assert!(pane.resize(Size::new(4, height)));
                pane.feed(format!("{show}{after}").as_bytes());
                assert_eq!(pane.live_text(), expected);
                assert_eq!(wrapped_rows(&pane), [0]);
                assert!(pane.resize(Size::new(6, height)));
                assert!(wrapped_rows(&pane).is_empty());
            }
        }
    }
}
```

- [ ] Run `cargo test -p avandar-tui-pty --lib height_changes_keep_wraps`.
  Require lost text or a lost wrap first. Also compare `find_clusters` for
  the thumb and modifier before and after both height changes.
- [ ] Keep the width-change path. On an equal-width resize preserve the
  wrap state of retained rows and each grid's pending cursor at column
  `width`. Use the existing temporary decoder in `Emulator::resize` to
  visit both live grids, including on growth. After `keep_cursor_row`
  and before `set_size`, record retained wrap boundaries, edge cells
  including fillers, styles and the raw cursor, separately per grid.
  Restore only affected boundaries after sizing. A write through a
  pending edge recreates a wrap. Redraw the original edge and the first
  whole glyph on the following row in their own styles. Restore a pending
  cursor last by ending the write at the edge. Leave history, scrolled
  position, saved cursor, modes, partial sequences and untouched cells
  intact. Never infer a wrap solely from a full row. Check an explicit
  CRLF after a full row, a blank next cell and both hidden-grid paths.
  Require `ScreenView::is_row_wrapped` and `vt100::Screen::row_wrapped`
  to agree, since the surface reads the latter. A width change drops the
  flags and does no reflow. Rerun the filter and the emulator tests.
- [ ] **ATK-47.** In `clusters/tests.rs` insert this guard beside the
  split-family and printed-space tests. Use four columns so the joiner
  is at the edge.

```rust
#[test]
fn unmarked_breaks_need_a_joined_picture() {
    for (left, right, expected) in [
        ("ab👨\u{200d}", "─", false),
        ("abcक\u{94d}\u{200d}", "👩", false),
        ("ab👨\u{200d}", "👩", true),
        ("ab👨\u{200d}", "z", false),
        ("a👨\u{200d} ", "👩", false),
    ] {
        let mut pane = Emulator::new(Size::new(4, 4), 0);
        pane.feed(format!("{left}\r\n{right}").as_bytes());
        let view = pane.view();
        let [first, second] = [0, 1].map(|index| create_cell_row(&view, index, 4));
        assert!(!first.is_wrapped);
        assert_eq!(does_row_continue(&first, &second), expected, "{left} / {right}");
    }
}
```

- [ ] Run `cargo test -p avandar-tui-pty --lib unmarked_breaks_need_a_joined_picture`.
  Require the false continuation to fail. In `clusters.rs` use one
  boundary check for both readers. Keep `is_emoji` as a preliminary
  filter for an unmarked join, then segment the two boundary texts.
  An explicit wrap continues the line even between separate characters.

```rust
pub fn does_row_continue(row: &CellRow<'_>, next_row: &CellRow<'_>) -> bool {
    row.is_wrapped || is_character_split(row, next_row)
}

/// Whether one grapheme spans this boundary, ignoring one empty edge gap.
pub fn is_character_split(row: &CellRow<'_>, next_row: &CellRow<'_>) -> bool {
    let mut cells = row.cells.iter().rev().filter(|cell| cell.columns > 0);
    let last = cells.by_ref().take(2).find(|cell| !cell.text.is_empty());
    let (Some(last), Some(first)) = (last, next_row.cells.first()) else {
        return false;
    };
    if first.text.is_empty() {
        return false;
    }
    if !row.is_wrapped && !(last.text.ends_with(JOINER)
        && first.text.chars().next().is_some_and(is_emoji)) {
        return false;
    }
    format!("{}{}", last.text, first.text).graphemes(true).count() == 1
}
```

- [ ] Verify `cargo test -p avandar-tui-pty --lib screen::`. Require
  both new tests, the one-gap family, the printed space and the existing
  explicit-wrap tests. In both documents describe the equal-width rule
  and the shared grapheme test. In Task 1 check copies of the same four
  CRLF examples and of the resized rows with `mouse` enabled. Task 3
  must show those same cells. ATK-46, ATK-48, ATK-49, ATK-51 and ATK-52 stay
  separate tracker items.

```sh
git add crates/avandar-tui-pty/src/screen docs/pty.md docs/specs/avandar-tui-pty.md
git commit -m "fix(pty): keep wrapped rows and respect hard breaks"
```

### Task 1: `PaneSurface`

**Files:**

- Create: `crates/avandar-tui-pty/src/surface.rs`, `crates/avandar-tui-pty/src/surface/rows.rs`, `crates/avandar-tui-pty/src/surface/tests.rs`
- Change: `crates/avandar-tui-pty/Cargo.toml`, `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/pane.rs`, `crates/avandar-tui-pty/src/pane/view.rs`, `crates/avandar-tui-pty/src/screen.rs`, `crates/avandar-tui-pty/src/screen/view.rs`, `crates/avandar-tui-pty/src/screen/emulator.rs`, `crates/avandar-tui-pty/src/status.rs`

- [ ] **Step 1: Write the failing tests**

C1 to C12 of the spec, and what else a surface must keep: rows of the history,
blanks inside a line, flags over several rows, and a row that a console broke
behind a joiner without marking it. They have no child. The output goes to the
screen directly.

In `crates/avandar-tui-pty/Cargo.toml`, replace:

```toml
default = []
```

with:

```toml
default = []
mouse = ["dep:ratatui-mouse"]
```

In `crates/avandar-tui-pty/Cargo.toml`, replace:

```toml
ratatui.workspace = true
```

with:

```toml
ratatui.workspace = true
ratatui-mouse = { workspace = true, features = ["vt100"], optional = true }
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod supervise;
```

with:

```rust
mod supervise;
#[cfg(feature = "mouse")]
mod surface;
```

Create `crates/avandar-tui-pty/src/surface.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/surface/tests.rs`:

```rust
use ratatui::layout::Size;
use ratatui_mouse::MouseTracking;

use super::*;
use crate::PaneSettings;

const FAMILY: &str = "👨\u{200d}👩\u{200d}👧";

/// A pane of `columns` by 4 with `output` on its screen. Without a child, so
/// the output is given to the screen directly.
fn create_pane(columns: u16, output: &str) -> Pane {
    let pane = Pane::new(PaneSettings {
        size: Size::new(columns, 4),
        ..PaneSettings::default()
    });
    pane.lock_screen().emulator.feed(output.as_bytes());
    pane
}

const fn point(line: i64, column: u32) -> ContentPoint {
    ContentPoint { line, column }
}

fn whole_lines(first: i64, last: i64) -> ContentRange {
    ContentRange::new(point(first, 0), point(last, u32::MAX))
}

fn copy(pane: &mut Pane, range: ContentRange) -> String {
    pane.surface().text(range)
}

/// What a copy of the cell at `at` gives, after a click there.
fn copy_character(pane: &mut Pane, at: ContentPoint) -> String {
    let range = pane.surface().character_at(at);
    copy(pane, range)
}

#[test]
fn c1_a_family_in_a_row_is_copied_as_printed() {
    let printed = format!("a{FAMILY}b");
    let mut pane = create_pane(12, &printed);

    assert_eq!(copy(&mut pane, whole_lines(0, 0)), printed);
}

#[test]
fn a_copy_reads_the_replacement_and_the_next_column() {
    let mut pane = create_pane(8, "");
    pane.lock_screen().emulator.feed(b"a\xffb");
    assert_eq!(copy(&mut pane, whole_lines(0, 0)), "a\u{fffd}b");
    assert_eq!(copy_character(&mut pane, point(0, 1)), "\u{fffd}");
    assert_eq!(copy_character(&mut pane, point(0, 2)), "b");
}

#[test]
fn c2_each_cell_of_a_family_is_the_whole_family() {
    let mut pane = create_pane(12, &format!("a{FAMILY}b"));

    for column in 1..=6 {
        let range = pane.surface().character_at(point(0, column));
        assert_eq!(range, ContentRange::new(point(0, 1), point(0, 6)));
        assert_eq!(copy(&mut pane, range), FAMILY, "column {column}");
    }
    assert_eq!(copy_character(&mut pane, point(0, 0)), "a");
    assert_eq!(copy_character(&mut pane, point(0, 7)), "b");
}

#[test]
fn c3_a_range_that_starts_inside_a_family_has_all_of_it() {
    let mut pane = create_pane(12, &format!("a{FAMILY}b"));

    let from_the_girl = ContentRange::new(point(0, 5), point(0, 7));

    assert_eq!(copy(&mut pane, from_the_girl), format!("{FAMILY}b"));
}

#[test]
fn c4_and_c5_a_family_over_two_rows_is_one() {
    let printed = format!("abc{FAMILY}b");
    let mut pane = create_pane(6, &printed);

    assert_eq!(copy(&mut pane, whole_lines(0, 1)), printed);
    // The man, the column nothing fits in, and the first cell of the next row.
    for at in [point(0, 3), point(0, 5), point(1, 0)] {
        assert_eq!(copy_character(&mut pane, at), FAMILY, "{at:?}");
    }
}

#[test]
fn c6_a_family_behind_a_break_starts_no_line() {
    let printed = format!("abcde{FAMILY}z");
    let mut pane = create_pane(6, &printed);

    assert_eq!(copy(&mut pane, whole_lines(0, 2)), printed);
}

#[test]
fn c7_and_c8_only_a_printed_break_is_a_line_break() {
    let mut wrapped = create_pane(6, "abc中文字z");
    assert_eq!(copy(&mut wrapped, whole_lines(0, 1)), "abc中文字z");

    let mut broken = create_pane(6, "abcde\r\n中z");
    assert_eq!(copy(&mut broken, whole_lines(0, 1)), "abcde\n中z");
}

#[test]
fn c9_colors_do_not_cut_a_character() {
    let output = "a\x1b[31m👨\u{200d}\x1b[32m👩\u{200d}\x1b[33m👧\x1b[0mb";
    let mut pane = create_pane(12, output);

    let copied = copy(&mut pane, whole_lines(0, 0));

    assert_eq!(copied, format!("a{FAMILY}b"));
}

#[test]
fn c10_the_first_of_two_families_is_one_family() {
    let mut pane = create_pane(14, &format!("{FAMILY}{FAMILY}"));

    let range = pane.surface().character_at(point(0, 0));

    assert_eq!(range, ContentRange::new(point(0, 0), point(0, 5)));
    assert_eq!(copy_character(&mut pane, point(0, 0)), FAMILY);
}

#[test]
fn c11_other_long_characters_come_back_as_printed() {
    let printed = [
        "👩\u{200d}💻x",
        "🏳\u{fe0f}\u{200d}🌈x",
        "👍🏽x",
        "🇺🇸x",
        "क\u{94d}\u{200d}षx",
    ];

    for text in printed {
        let mut pane = create_pane(12, text);
        assert_eq!(copy(&mut pane, whole_lines(0, 0)), text);
    }
}

#[test]
fn c12_rows_of_the_history_are_copied_the_same_way() {
    let printed = format!("abc{FAMILY}b");
    let mut pane = create_pane(6, &printed);
    let more_lines = "\r\nline".repeat(10);
    pane.lock_screen().emulator.feed(more_lines.as_bytes());

    pane.scroll_to_start();

    assert_eq!(copy(&mut pane, whole_lines(0, 1)), printed);
    assert_eq!(pane.surface().origin(), point(0, 0));
}

#[test]
fn a_row_the_console_broke_goes_on_behind_a_joiner() {
    let mut pane = create_pane(6, "abc👨\u{200d}\r\n👩\u{200d}👧b");

    let copied = copy(&mut pane, whole_lines(0, 1));

    assert_eq!(copied, format!("abc{FAMILY}b"));
}

#[test]
fn flags_over_several_rows_keep_their_pairs() {
    let printed = "x🇺🇸🇨🇦🇯🇵🇧🇷";
    let mut pane = create_pane(4, printed);

    assert_eq!(copy(&mut pane, whole_lines(0, 2)), printed);
    let flags = [
        (point(0, 1), "🇺🇸"),
        (point(0, 3), "🇨🇦"),
        (point(1, 0), "🇨🇦"),
        (point(1, 1), "🇯🇵"),
        (point(1, 3), "🇧🇷"),
        (point(2, 0), "🇧🇷"),
    ];
    for (at, flag) in flags {
        assert_eq!(copy_character(&mut pane, at), flag, "{at:?}");
    }
}

#[test]
fn blanks_are_kept_inside_a_line_and_dropped_at_its_end() {
    let mut pane = create_pane(8, "\x1b[3Cab  \r\n\r\nc\r\n");

    assert_eq!(copy(&mut pane, whole_lines(0, 3)), "   ab\n\nc");
    assert_eq!(copy(&mut pane, whole_lines(-5, 99)), "   ab\n\nc");
    assert_eq!(copy(&mut pane, whole_lines(7, 9)), "");
}

#[test]
fn scrolling_moves_the_origin() {
    let mut pane = create_pane(6, &"line\r\n".repeat(10));
    let mut surface = pane.surface();
    let bounds = surface.line_bounds();
    let last_origin = surface.origin();
    assert_eq!(*bounds.end(), last_origin.line + 3);

    assert_eq!(surface.scroll_by(-2), -2);

    assert_eq!(surface.origin(), point(last_origin.line - 2, 0));
    assert_eq!(surface.line_bounds(), bounds);
    drop(surface);
    assert_eq!(pane.with_screen(|screen| screen.rows_above_end()), 2);
}

#[test]
fn only_a_child_that_may_run_gets_the_mouse() {
    let mut pane = create_pane(6, "\x1b[?1002h\x1b[?1006h");
    // No child has run in this pane.
    assert_eq!(pane.surface().pane_request(), None);

    let with_a_child = |pane: &Pane, can_forward| {
        let surface = PaneSurface::new(pane.lock_screen(), true);
        let surface = if can_forward {
            surface
        } else {
            surface.selection_only()
        };
        surface.pane_request().map(|request| request.tracking)
    };
    assert_eq!(with_a_child(&pane, true), Some(MouseTracking::ButtonMotion));
    assert_eq!(with_a_child(&pane, false), None);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty --all-features --lib`

Expected: FAIL to compile, among others with
``cannot find type `Pane` in this scope`` in `src/surface/tests.rs`.

- [ ] **Step 3: Write the surface**

A character over several cells can also lie on several rows. So
`rows_around` reads the rows above and below a point for as long as the last
text of one and the first of the next are a single grapheme cluster, and
`find_clusters` finds the character in them. `text` widens its range by the
characters at both ends, and joins two rows when the emulator says that the first
goes on.

`PaneStatus::Unknown` counts as a child that may still run: `may_run` says so in
one place, for the mouse now and for the cursor in Task 3.

In `crates/avandar-tui-pty/src/surface.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! A pane as something the mouse can select in.

mod rows;

use std::{collections::VecDeque, ops::RangeInclusive, sync::MutexGuard};

use ratatui_mouse::{
    ContentPoint, ContentRange, PaneMouseRequest, SelectableSurface, Vt100Surface, WordCharacters,
};

use crate::{
    Pane,
    pane::ScreenState,
    screen::clusters::{CellRow, Cluster, does_row_continue, find_clusters},
};
use rows::{ContentRow, is_character_split};

/// A pane as something the mouse can select in.
///
/// Holds the screen while it exists: make one for each controller call, and
/// drop it before the next use of the pane.
///
/// Copied text comes from the screen, not from what was drawn. A character that
/// lies in several cells, a joined family for example, is selected and copied
/// whole, also when its row breaks inside it.
///
/// ```
/// use std::time::Instant;
///
/// use avandar_tui_pty::{Pane, PaneSurface, PaneWrite, PtyError};
/// use crossterm::event::Event;
/// use ratatui_mouse::{HitAreas, MouseController, MouseOutcome, SelectableSurface, SurfaceSet};
///
/// /// The surfaces of an app whose only target is its pane.
/// struct OnePane<'a>(PaneSurface<'a>);
///
/// impl SurfaceSet<()> for OnePane<'_> {
///     fn surface_mut(&mut self, _: &()) -> Option<&mut dyn SelectableSurface> {
///         Some(&mut self.0)
///     }
/// }
///
/// /// Returns text for the clipboard, once something was selected.
/// fn handle_mouse(
///     event: &Event,
///     pane: &mut Pane,
///     areas: &HitAreas<()>,
///     controller: &mut MouseController<()>,
/// ) -> Result<Option<String>, PtyError> {
///     let mut surfaces = OnePane(pane.surface());
///     let report = controller.handle_event(event, Instant::now(), areas, &mut surfaces);
///     // The screen is free again, and the pane can be used.
///     drop(surfaces);
///     match report.outcome {
///         MouseOutcome::Copy { text, .. } => Ok(Some(text)),
///         MouseOutcome::Forward { bytes, .. } => {
///             pane.write(&[PaneWrite::new(bytes)])?;
///             Ok(None)
///         }
///         _ => Ok(None),
///     }
/// }
/// ```
pub struct PaneSurface<'a> {
    screen: MutexGuard<'a, ScreenState>,
    origin: ContentPoint,
    line_bounds: RangeInclusive<i64>,
    /// Whether the mouse may be for the child.
    can_forward: bool,
}

impl Pane {
    /// The surface for this pane, drawn at its current scroll position.
    ///
    /// After [`Pane::spawn`], call `MouseController::forget_target` for this
    /// pane: a gesture meant for the old child must not reach the new one.
    ///
    /// ```
    /// use avandar_tui_pty::{Pane, PaneSettings};
    /// use ratatui_mouse::{ContentPoint, ContentRange, SelectableSurface as _};
    ///
    /// let mut pane = Pane::new(PaneSettings::default());
    /// pane.write_to_screen(&"one word".into());
    ///
    /// let mut surface = pane.surface();
    /// let word = ContentRange::new(
    ///     ContentPoint { line: 0, column: 4 },
    ///     ContentPoint { line: 0, column: 7 },
    /// );
    /// assert_eq!(surface.text(word), "word");
    /// ```
    #[must_use]
    pub fn surface(&mut self) -> PaneSurface<'_> {
        let can_forward = self.may_child_run();
        PaneSurface::new(self.lock_screen(), can_forward)
    }
}

impl<'a> PaneSurface<'a> {
    fn new(mut screen: MutexGuard<'a, ScreenState>, can_forward: bool) -> Self {
        let cells = Vt100Surface::new(screen.emulator.screen_mut());
        let (origin, line_bounds) = (cells.origin(), cells.line_bounds());
        Self {
            screen,
            origin,
            line_bounds,
            can_forward,
        }
    }

    /// The same surface for a pane whose child never gets the mouse, whatever
    /// it asks for.
    #[must_use]
    pub const fn selection_only(mut self) -> Self {
        self.can_forward = false;
        self
    }

    /// The surface that counts every cell by itself.
    fn cells(&mut self) -> Vt100Surface<'_> {
        Vt100Surface::new(self.screen.emulator.screen_mut())
    }

    fn row(&mut self, line: i64) -> Option<ContentRow> {
        ContentRow::read(self.screen.emulator.screen_mut(), line)
    }

    /// The rows that hold the characters of `line`, and the line of the first.
    fn rows_around(&mut self, line: i64) -> Option<(i64, VecDeque<ContentRow>)> {
        let mut rows = VecDeque::from([self.row(line)?]);
        let mut first_line = line;
        while let Some(row) = self.row(first_line - 1)
            && is_character_split(&row, &rows[0])
        {
            rows.push_front(row);
            first_line -= 1;
        }
        let mut last_line = line;
        while let Some(row) = self.row(last_line + 1)
            && is_character_split(&rows[rows.len() - 1], &row)
        {
            rows.push_back(row);
            last_line += 1;
        }
        Some((first_line, rows))
    }

    /// The character at `point` when it lies in more than one cell.
    fn long_character_at(&mut self, point: ContentPoint) -> Option<ContentRange> {
        let (first_line, rows) = self.rows_around(point.line)?;
        let rows: Vec<CellRow<'_>> = rows.iter().map(ContentRow::to_cell_row).collect();
        find_clusters(&rows)
            .iter()
            .filter_map(|cluster| to_content_range(cluster, first_line))
            .find(|range| range.contains(point))
    }
}

impl SelectableSurface for PaneSurface<'_> {
    fn origin(&self) -> ContentPoint {
        self.origin
    }

    fn line_bounds(&self) -> RangeInclusive<i64> {
        self.line_bounds.clone()
    }

    fn character_at(&mut self, point: ContentPoint) -> ContentRange {
        self.long_character_at(point)
            .unwrap_or_else(|| self.cells().character_at(point))
    }

    fn word_at(
        &mut self,
        point: ContentPoint,
        word_characters: &WordCharacters,
    ) -> Option<ContentRange> {
        self.cells().word_at(point, word_characters)
    }

    fn line_at(&mut self, line: i64) -> ContentRange {
        self.cells().line_at(line)
    }

    fn text(&mut self, range: ContentRange) -> String {
        let range = range
            .union(self.character_at(range.start))
            .union(self.character_at(range.end));
        let first_line = range.start.line.max(*self.line_bounds.start());
        let last_line = range.end.line.min(*self.line_bounds.end());
        let mut text = String::new();
        let mut row = self.row(first_line);
        for line in first_line..=last_line {
            let Some(current_row) = row else { break };
            let next_row = self.row(line + 1);
            let does_continue = next_row.as_ref().is_some_and(|next_row| {
                does_row_continue(&current_row.to_cell_row(), &next_row.to_cell_row())
            });
            current_row.append_text(&mut text, range, line, does_continue);
            if line == last_line || !does_continue {
                end_line(&mut text);
            }
            row = next_row;
        }
        text.truncate(text.trim_end_matches('\n').len());
        text
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        let mut cells = self.cells();
        let num_moved = cells.scroll_by(rows);
        self.origin = cells.origin();
        num_moved
    }

    fn pane_request(&self) -> Option<PaneMouseRequest> {
        self.can_forward
            .then(|| PaneMouseRequest::from_screen(self.screen.emulator.screen()))
    }
}

/// Ends a line of copied text, without the blanks it ends in.
fn end_line(text: &mut String) {
    let is_blank = |character: char| character != '\n' && character.is_whitespace();
    text.truncate(text.trim_end_matches(is_blank).len());
    text.push('\n');
}

/// All cells of `cluster`, whose rows count from `first_line`.
fn to_content_range(cluster: &Cluster, first_line: i64) -> Option<ContentRange> {
    let (first, last) = (cluster.places.first()?, cluster.places.last()?);
    let to_line = |row: usize| Some(first_line + i64::try_from(row).ok()?);
    Some(ContentRange::new(
        ContentPoint {
            line: to_line(first.row)?,
            column: u32::from(first.column),
        },
        ContentPoint {
            line: to_line(last.row)?,
            column: u32::from(last.column + last.columns - 1),
        },
    ))
}

#[cfg(test)]
```

Create `crates/avandar-tui-pty/src/surface/rows.rs`:

```rust
//! Rows of the screen and its history, by their line in the content.

use ratatui_mouse::{ContentPoint, ContentRange};

use crate::screen::{
    clusters::{self, CellRow},
    view::to_pane_cell,
};

/// A copy of one row, since only the rows in view can be borrowed.
pub struct ContentRow {
    cells: Vec<vt100::Cell>,
    is_wrapped: bool,
}

impl ContentRow {
    /// The row at `line`, where line 0 is the oldest row kept. `None` when
    /// there is no such line. Leaves the view where it is.
    pub fn read(screen: &mut vt100::Screen, line: i64) -> Option<Self> {
        let line = usize::try_from(line).ok()?;
        let (num_rows, num_columns) = screen.size();
        let offset = screen.scrollback();
        screen.set_scrollback(usize::MAX);
        let num_history_rows = screen.scrollback();
        screen.set_scrollback(num_history_rows.saturating_sub(line));
        let row = u16::try_from(line.saturating_sub(num_history_rows))
            .ok()
            .filter(|row| *row < num_rows);
        let content_row = row.map(|row| Self {
            cells: (0..num_columns)
                .filter_map(|column| screen.cell(row, column).cloned())
                .collect(),
            is_wrapped: screen.row_wrapped(row),
        });
        screen.set_scrollback(offset);
        content_row
    }

    pub fn to_cell_row(&self) -> CellRow<'_> {
        CellRow {
            cells: self.cells.iter().map(to_pane_cell).collect(),
            is_wrapped: self.is_wrapped,
        }
    }

    /// Adds the characters of this row, which is at `line`, that `range`
    /// touches. In a row that goes on in the next one, an empty last column is
    /// where a wide character did not fit, and no text.
    pub fn append_text(
        &self,
        text: &mut String,
        range: ContentRange,
        line: i64,
        does_continue: bool,
    ) {
        for (index, cell) in self.cells.iter().map(to_pane_cell).enumerate() {
            let is_gap = does_continue && index + 1 == self.cells.len() && cell.text.is_empty();
            if cell.columns == 0 || is_gap {
                continue;
            }
            let first_column = u32::try_from(index).unwrap_or(u32::MAX);
            let last_column = first_column + u32::from(cell.columns) - 1;
            let is_touched = (first_column..=last_column)
                .any(|column| range.contains(ContentPoint { line, column }));
            if is_touched {
                text.push_str(if cell.text.is_empty() { " " } else { cell.text });
            }
        }
    }
}

/// Ask the same boundary question as the screen reader.
pub fn is_character_split(row: &ContentRow, next_row: &ContentRow) -> bool {
    clusters::is_character_split(&row.to_cell_row(), &next_row.to_cell_row())
}
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use supervise::{PaneEnding, PaneSupervisor, SupervisorSettings};
```

with:

```rust
pub use supervise::{PaneEnding, PaneSupervisor, SupervisorSettings};
#[cfg(feature = "mouse")]
pub use surface::PaneSurface;
```

In `crates/avandar-tui-pty/src/status.rs`, replace:

```rust
    Lost,
```

with:

```rust
    Lost,
}

impl PaneStatus {
    /// Whether it has not surely ended.
    pub(crate) const fn may_run(&self) -> bool {
        matches!(self, Self::Running | Self::Unknown)
    }
```

In `crates/avandar-tui-pty/src/screen.rs`, replace:

```rust
#[cfg_attr(not(test), expect(dead_code, reason = "the view uses it"))]
```

with:

```rust
#[cfg_attr(
    not(any(test, feature = "mouse")),
    expect(dead_code, reason = "the view uses it")
)]
```

In `crates/avandar-tui-pty/src/screen.rs`, replace:

```rust
mod view;
```

with:

```rust
pub mod view;
```

In `crates/avandar-tui-pty/src/screen/emulator.rs`, replace:

```rust
        ScreenView::new(self.parser.screen())
```

with:

```rust
        ScreenView::new(self.parser.screen())
    }

    /// The emulator's own screen, for the surface, which moves the view and
    /// changes nothing else.
    #[cfg(feature = "mouse")]
    pub fn screen_mut(&mut self) -> &mut vt100::Screen {
        self.parser.screen_mut()
    }

    /// The same, to read what the child asked for.
    #[cfg(feature = "mouse")]
    pub fn screen(&self) -> &vt100::Screen {
        self.parser.screen()
```

In `crates/avandar-tui-pty/src/screen/view.rs`, replace:

```rust
        let cell = self.screen.cell(row, column)?;
        let columns = if cell.is_wide_continuation() {
            0
        } else if cell.is_wide() {
            2
        } else {
            1
        };
        let text = to_visible_text(cell.contents());
        Some(PaneCell::new(text, to_cell_style(cell), columns))
```

with:

```rust
        self.screen.cell(row, column).map(to_pane_cell)
```

In `crates/avandar-tui-pty/src/screen/view.rs`, replace:

```rust

fn to_cell_style(cell: &vt100::Cell) -> Style {
```

with:

```rust

/// One cell as a reader sees it, with replacements restored and fillers hidden.
pub fn to_pane_cell(cell: &vt100::Cell) -> PaneCell<'_> {
    let columns = if cell.is_wide_continuation() {
        0
    } else if cell.is_wide() {
        2
    } else {
        1
    };
    let text = to_visible_text(cell.contents());
    PaneCell::new(text, to_cell_style(cell), columns)
}

fn to_cell_style(cell: &vt100::Cell) -> Style {
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
pub use settings::PaneSettings;
```

with:

```rust
pub use settings::PaneSettings;
#[cfg(feature = "mouse")]
pub use shared::ScreenState;
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
use shared::{ScreenState, SharedQueue, SharedScreen};
```

with:

```rust
#[cfg(not(feature = "mouse"))]
use shared::ScreenState;
use shared::{SharedQueue, SharedScreen};
```

In `crates/avandar-tui-pty/src/pane/view.rs`, replace:

```rust
use crate::{PaneColors, PaneModes, PaneStatus, PtyError, screen::PaneScreen};
```

with:

```rust
use crate::{PaneColors, PaneModes, PtyError, screen::PaneScreen};
```

In `crates/avandar-tui-pty/src/pane/view.rs`, replace:

```rust
        read(&self.screen.lock().emulator.view())
```

with:

```rust
        read(&self.screen.lock().emulator.view())
    }

    /// The screen for as long as the caller keeps it.
    #[cfg(feature = "mouse")]
    pub(crate) fn lock_screen(&self) -> std::sync::MutexGuard<'_, super::ScreenState> {
        self.screen.lock()
    }

    /// Whether there is a child that has not surely ended.
    pub(crate) fn may_child_run(&self) -> bool {
        self.status().is_some_and(|status| status.may_run())
```

In `crates/avandar-tui-pty/src/pane/view.rs`, replace:

```rust
        match self.status() {
            Some(PaneStatus::Running | PaneStatus::Unknown) => self.screen.lock().emulator.modes(),
            _ => PaneModes::default(),
```

with:

```rust
        if self.may_child_run() {
            self.screen.lock().emulator.modes()
        } else {
            PaneModes::default()
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty --all-features`

Expected: the baseline and Task 0 pass with the new surface tests,
including the resized rows and hard breaks. Compare the actual names on
each platform. `tests/unix.rs` and the process-list checks differ by OS.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-pty
git commit -m "feat(pty): select and copy text in a pane"
```

### Task 2: The Windows proofs

**Files:**

- Create: `crates/avandar-tui-pty/tests/surface.rs`
- Change: `crates/avandar-tui-pty/tests/support/pane.rs`

- [ ] **Step 1: Write proofs 6 and 7**

A real child asks for the mouse and logs what it gets, and a real child prints
families in panes of 12 and 6 columns. On Windows the console is in between, in
both directions. On the other platforms the same tests show that a pane and its
child agree. Task 1 built what they need, so they pass here at once: the red that
matters is the one the console may give.

In `crates/avandar-tui-pty/tests/support/pane.rs`, replace:

```rust

    pub fn wait_for_exit(&self) -> PaneExit {
```

with:

```rust

    /// Starts an `echo_input` that prints `output` first.
    pub fn start_printing(&mut self, output: &str) -> EchoLog {
        let source = self.directory.join("text");
        std::fs::write(&source, output).expect("a file");
        self.start("child", &["--print", source.to_str().expect("plain text")])
    }

    pub fn wait_for_exit(&self) -> PaneExit {
```

Create `crates/avandar-tui-pty/tests/surface.rs`:

```rust
//! The mouse in a pane with a real child: what a copy gives, and what the child
//! gets. On Windows the console is in between, in both directions.
#![cfg(feature = "mouse")]

mod support;
#[path = "support/pane.rs"]
mod test_pane;

use std::time::Instant;

use avandar_tui_pty::{Pane, PaneSettings, PaneSurface, PaneWrite};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::{Rect, Size};
use ratatui_mouse::{
    ContentPoint, ContentRange, HitAreas, MouseController, MouseOutcome, MouseSettings,
    MouseTracking, SelectableSurface, SurfaceSet,
};
use support::{echo_log::EchoLog, wait_for};
use test_pane::TestPane;

/// Where the pane is on the app's screen.
const AREA: Rect = Rect::new(10, 5, 20, 6);

/// The one pane, whatever the target.
struct OneSurface<'a>(PaneSurface<'a>);

impl SurfaceSet<()> for OneSurface<'_> {
    fn surface_mut(&mut self, _target: &()) -> Option<&mut dyn SelectableSurface> {
        Some(&mut self.0)
    }
}

/// An app with one pane and a mouse.
struct TestApp {
    test: TestPane,
    log: EchoLog,
    controller: MouseController<()>,
    areas: HitAreas<()>,
}

impl TestApp {
    fn new(options: &[&str]) -> Self {
        let mut settings = PaneSettings::default();
        settings.size = Size::new(AREA.width, AREA.height);
        let mut test = TestPane::new(settings);
        let log = test.start("child", options);
        let mut areas = HitAreas::new();
        areas.push(AREA, ());
        Self {
            test,
            log,
            controller: MouseController::new(MouseSettings::default()),
            areas,
        }
    }

    /// Hands a mouse event at a cell of the pane to the controller, and what
    /// it forwards to the child.
    fn point(&mut self, kind: MouseEventKind, column: u16, row: u16) -> MouseOutcome<()> {
        let event = Event::Mouse(MouseEvent {
            kind,
            column: AREA.x + column,
            row: AREA.y + row,
            modifiers: KeyModifiers::NONE,
        });
        let mut surfaces = OneSurface(self.test.pane.surface());
        let report =
            self.controller
                .handle_event(&event, Instant::now(), &self.areas, &mut surfaces);
        drop(surfaces);
        if let MouseOutcome::Forward { bytes, .. } = &report.outcome {
            let write = PaneWrite::new(bytes.clone());
            self.test.pane.write(&[write]).expect("a child");
        }
        report.outcome
    }
}

fn wait_for_tracking(pane: &mut Pane, tracking: MouseTracking) {
    wait_for("the child's request", || {
        let request = pane.surface().pane_request();
        request
            .is_some_and(|request| request.tracking == tracking)
            .then_some(())
    });
}

/// Every line of the pane, copied.
fn copy_all(pane: &mut Pane) -> String {
    let mut surface = pane.surface();
    let last_line = *surface.line_bounds().end();
    let start = ContentPoint { line: 0, column: 0 };
    let end = ContentPoint {
        line: last_line,
        column: u32::MAX,
    };
    surface.text(ContentRange::new(start, end))
}

/// Prints `output` in a pane of `columns` and copies all of it once it is there.
fn copy_printed(columns: u16, output: &str) -> String {
    let mut settings = PaneSettings::default();
    settings.size = Size::new(columns, 6);
    let mut test = TestPane::new(settings);
    test.start_printing(&format!("{output}\r\nend"));
    test.wait_for_text("end");
    copy_all(&mut test.pane)
}

#[test]
fn a_family_comes_back_from_a_child_as_it_printed_it() {
    let family = "👨\u{200d}👩\u{200d}👧";
    let cases = [
        ("C1, in a row", 12, format!("a{family}b")),
        ("C4, broken inside", 6, format!("abc{family}b")),
        ("C6, broken before", 6, format!("abcde{family}z")),
    ];

    let copied: Vec<String> = cases
        .iter()
        .map(|(_, columns, printed)| copy_printed(*columns, printed))
        .collect();

    for ((name, _, printed), copied) in cases.iter().zip(copied) {
        assert_eq!(copied, format!("{printed}\nend"), "{name}");
    }
}

#[test]
fn a_child_that_asked_gets_the_mouse_at_its_own_cells() {
    use crossterm::event::MouseButton::Left;

    let mut app = TestApp::new(&["--modes", "mouse"]);
    wait_for_tracking(&mut app.test.pane, MouseTracking::ButtonMotion);

    for (kind, column, row) in [
        (MouseEventKind::Down(Left), 0, 0),
        (MouseEventKind::Up(Left), 0, 0),
        (MouseEventKind::Down(Left), 2, 1),
        (MouseEventKind::Drag(Left), 6, 3),
        (MouseEventKind::Up(Left), 6, 3),
        (MouseEventKind::ScrollDown, 19, 5),
    ] {
        let outcome = app.point(kind, column, row);
        let is_forwarded = matches!(outcome, MouseOutcome::Forward { .. });
        assert!(is_forwarded, "{kind:?}: {outcome:?}");
    }

    let press_and_release = "\x1b[<0;1;1M\x1b[<0;1;1m";
    let drag = "\x1b[<0;3;2M\x1b[<32;7;4M\x1b[<0;7;4m";
    let wheel = "\x1b[<65;20;6M";
    app.log
        .wait_for_input(&[press_and_release, drag, wheel].concat());
}

#[test]
fn a_drag_selects_when_the_child_did_not_ask() {
    use crossterm::event::MouseButton::Left;

    let mut app = TestApp::new(&["--modes", "application-cursor"]);
    app.test.pane.write_to_screen(&"one two three".into());

    let row = app.test.pane.with_screen(|screen| {
        let position = screen
            .text()
            .lines()
            .position(|line| line == "one two three");
        u16::try_from(position.expect("the text")).expect("a row")
    });
    app.point(MouseEventKind::Down(Left), 4, row);
    app.point(MouseEventKind::Drag(Left), 6, row);
    let outcome = app.point(MouseEventKind::Up(Left), 6, row);

    assert!(
        matches!(&outcome, MouseOutcome::Copy { text, .. } if text == "two"),
        "{outcome:?}"
    );
    // A key arrives, and nothing from the mouse before it.
    let key = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE);
    app.test.pane.write_key(&key).expect("a child");
    app.log.wait_for_input("k");
}

#[test]
fn arrow_keys_arrive_as_arrows_in_both_modes() {
    let up = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);

    let mut normal = TestApp::new(&["--modes", "bracketed-paste"]);
    normal.test.pane.write_key(&up).expect("a child");
    normal.log.wait_for_input("\x1b[A");

    let mut application = TestApp::new(&["--modes", "application-cursor"]);
    // A console may keep the request to itself, and make either form of it.
    if cfg!(not(windows)) {
        wait_for("the mode", || {
            let modes = application.test.pane.modes();
            modes.is_application_cursor.then_some(())
        });
    }
    application.test.pane.write_key(&up).expect("a child");
    let input = wait_for("the arrow", || {
        Some(application.log.input()).filter(|input| input.len() >= 3)
    });
    let is_arrow = input == "\x1bOA" || cfg!(windows) && input == "\x1b[A";
    assert!(is_arrow, "{input:?}");
}
```

- [ ] **Step 2: Run them here, and check them for Windows**

Run:

```sh
cargo test -p avandar-tui-pty --all-features --test surface
rustup target add x86_64-pc-windows-msvc
cargo clippy -p avandar-tui-pty --all-targets --all-features --target x86_64-pc-windows-msvc -- -D warnings
```

Expected: PASS, 4 tests, and clippy finds nothing.

- [ ] **Step 3: Commit, push and run them on Windows**

```sh
git add crates/avandar-tui-pty/tests
git commit -m "test(pty): prove the mouse and copies through the console"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
gh run view "$run" --log | grep '^Windows' | grep -E 'a_family_comes_back|gets_the_mouse|a_drag_selects|arrow_keys_arrive|C[146], '
```

- [ ] **Step 4: Read what CI shows**

The Windows job must have all four tests with `ok`.

| Proof | Test | If it fails |
| --- | --- | --- |
| 6, modes: the mouse | `a_child_that_asked_gets_the_mouse_at_its_own_cells` | Do Task 7, then this task again from Step 2 |
| 6, modes: arrow keys | `arrow_keys_arrive_as_arrows_in_both_modes` | The message shows what the child read. The pane sent the right bytes, or P2 would fail too, so stop there: write that input into the pty spec's row for proof 6 and have the route decided. |
| 7, copying | `a_family_comes_back_from_a_child_as_it_printed_it` | Read the list below |
| Neither | `a_drag_selects_when_the_child_did_not_ask` | It is no proof of the console but of this crate. Find the fault and fix it. |

The message of proof 7 names the case and has both texts.

- **C6 has a space before the family** (`abcde 👨`): the console filled the
  column that nothing fits in, as its published source says. Do Task 8, then this
  task again from Step 2.
- **C6 or C4 has a line break** before or inside the family: the console broke
  the row itself and the rule for joiners in `does_row_continue` did not see it.
- **C1 differs**: the console changed the characters themselves.

For the last two there is no other route. The requirement is then held for
Windows: the slice stops there, the spec's row and the table of `docs/terminals.md`
say openly what a copy gives, and nothing claims more.

### Task 3: `PaneView`

**Files:**

- Create: `crates/avandar-tui-pty/src/render.rs`, `crates/avandar-tui-pty/src/render/cells.rs`, `crates/avandar-tui-pty/src/render/tests.rs`, `crates/avandar-tui-pty/src/render/cells/tests.rs`, `crates/avandar-tui-pty/tests/drawing.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/screen.rs`, `crates/avandar-tui-pty/src/screen/view.rs`, `crates/avandar-tui-pty/src/pane/view.rs`, `crates/avandar-tui-pty/src/surface.rs`, `crates/avandar-tui-pty/README.md`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod queries;
```

with:

```rust
mod queries;
mod render;
```

Create `crates/avandar-tui-pty/src/render.rs`:

```rust
mod cells;
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/render/tests.rs`:

```rust
use ratatui::{
    Terminal,
    backend::TestBackend,
    layout::Size,
    style::{Style, Stylize as _},
};

use super::*;
use crate::{PaneExit, PaneSettings};

fn create_pane(width: u16, height: u16) -> Pane {
    Pane::new(PaneSettings {
        size: Size::new(width, height),
        ..PaneSettings::default()
    })
}

/// What `create_view` draws in an area of `size`, and where its cursor goes.
fn draw<'a>(
    size: (u16, u16),
    create_view: impl FnOnce() -> PaneView<'a>,
) -> (Buffer, Option<Position>) {
    let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).expect("a buffer");
    let mut state = PaneViewState::default();
    let view = create_view();
    terminal
        .draw(|frame| frame.render_stateful_widget(view, frame.area(), &mut state))
        .expect("a buffer never fails");
    (terminal.backend().buffer().clone(), state.cursor())
}

#[test]
fn a_pane_without_a_child_shows_the_apps_text() {
    let pane = create_pane(12, 3);

    let (buffer, cursor) = draw((12, 3), || {
        PaneView::new(&pane)
            .focused(true)
            .dormant_text(Line::from("Press Enter to start".bold()))
            .ended_text("ended")
    });

    let mut expected = Buffer::with_lines(["Press Enter ", "to start", ""]);
    for (row, width) in [(0, 11), (1, 8)] {
        expected.set_style(Rect::new(0, row, width, 1), Style::new().bold());
    }
    assert_eq!(buffer, expected);
    assert_eq!(cursor, None);
}

#[test]
fn without_a_placeholder_the_screen_is_drawn() {
    let mut pane = create_pane(12, 3);
    pane.write_to_screen(&"app text".into());

    let (buffer, cursor) = draw((12, 3), || PaneView::new(&pane).focused(true));

    assert_eq!(buffer, Buffer::with_lines(["app text    ", "", ""]));
    assert_eq!(cursor, None);
}

#[test]
fn each_status_has_its_text() {
    let pane = create_pane(12, 3);
    let view = PaneView::new(&pane)
        .dormant_text("dormant")
        .ended_text("ended");
    let exit = PaneExit {
        code: Some(0),
        signal: None,
    };
    let shown = |status: Option<PaneStatus>| {
        view.placeholder(status.as_ref())
            .map(ToString::to_string)
            .unwrap_or_default()
    };

    assert_eq!(shown(None), "dormant");
    assert_eq!(shown(Some(PaneStatus::Running)), "");
    assert_eq!(shown(Some(PaneStatus::Unknown)), "");
    assert_eq!(shown(Some(PaneStatus::Exited(exit))), "ended");
    assert_eq!(shown(Some(PaneStatus::Lost)), "ended");
}

#[test]
fn a_cursor_outside_the_area_is_none() {
    let area = Rect::new(5, 2, 4, 3);
    let place = |x, y, first_row| to_buffer_position(Position::new(x, y), first_row, area);

    assert_eq!(place(0, 0, 0), Some(Position::new(5, 2)));
    assert_eq!(place(3, 2, 0), Some(Position::new(8, 4)));
    assert_eq!(place(4, 0, 0), None);
    assert_eq!(place(0, 3, 0), None);
    assert_eq!(place(0, 1, 1), Some(Position::new(5, 2)));
    assert_eq!(place(0, 0, 1), None);
}

#[test]
fn an_area_of_one_row_shows_the_row_with_the_cursor() {
    let mut pane = create_pane(8, 1);
    pane.write_to_screen(&"first".into());
    let area = Rect::new(0, 0, 8, 1);

    let row = pane.with_view(|view| first_drawn_row(view, area));
    assert_eq!((pane.size().height, row), (2, 1));

    let whole = Rect::new(0, 0, 8, 2);
    assert_eq!(pane.with_view(|view| first_drawn_row(view, whole)), 0);
}

#[test]
fn debug_shows_a_view_without_any_text() {
    let mut pane = create_pane(20, 3);
    pane.write_to_screen(&"zebra-marker".into());
    let view = PaneView::new(&pane)
        .focused(true)
        .dormant_text("zebra-marker")
        .ended_text("zebra-marker");

    let shown = format!("{view:?} {view:#?}");

    assert!(!shown.contains("zebra-marker"), "{shown}");
    assert!(shown.contains("is_focused: true"), "{shown}");
}
```

Create `crates/avandar-tui-pty/src/render/cells.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/render/cells/tests.rs`:

```rust
use ratatui::{
    layout::Size,
    style::{Color, Style, Stylize as _},
};

use super::*;
use crate::screen::emulator::Emulator;

const FAMILY: &str = "👨\u{200d}👩\u{200d}👧";

/// What a screen of `size` looks like in a buffer of its own size.
fn draw_output(size: (u16, u16), output: &str) -> Buffer {
    draw_in(size, output, Rect::new(0, 0, size.0, size.1))
}

/// The same in `area` of a buffer that ends where the area ends.
fn draw_in((width, height): (u16, u16), output: &str, area: Rect) -> Buffer {
    let mut emulator = Emulator::new(Size::new(width, height), 0);
    emulator.feed(output.as_bytes());
    let mut buffer = Buffer::empty(Rect::new(0, 0, area.right(), area.bottom()));
    draw(&emulator.view(), 0, area, &mut buffer);
    buffer
}

/// The text of the first row, without styles.
fn first_row(buffer: &Buffer) -> String {
    let columns = buffer.area.width;
    (0..columns)
        .map(|column| buffer[(column, 0)].symbol())
        .collect()
}

#[test]
fn every_neighbor_of_a_long_character_stays_in_its_column() {
    let cases = [
        // The first person, and blanks in the cells of the others.
        (FAMILY, "a👨     b"),
        ("👩\u{200d}💻", "a👩   b"),
        ("👍🏽", "a👍   b"),
        ("🏳\u{fe0f}\u{200d}🌈", "a🏳  b"),
        ("❤\u{fe0f}", "a❤b"),
        ("中", "a中 b"),
        ("\u{fffd}", "a\u{fffd}b"),
        ("\u{17d8}", "a\u{fffd}b"),
        ("e\u{301}", "aéb"),
        ("ｶ\u{ff9e}", "aｶ b"),
        // These are the same everywhere, so each cell keeps its part.
        ("🇺🇸", "a🇺🇸b"),
        ("क\u{94d}\u{200d}ष", "aक\u{94d}\u{200d}षb"),
    ];

    for (character, expected) in cases {
        let buffer = draw_output((10, 2), &format!("a{character}b"));

        let row = first_row(&buffer);
        assert_eq!(row.trim_end(), expected, "{character}");
    }
}

#[test]
fn the_cells_of_a_family_keep_their_own_background() {
    let output = "\x1b[41m👨\u{200d}\x1b[42m👩\u{200d}\x1b[43m👧\x1b[0mb";

    let buffer = draw_output((8, 2), output);

    let backgrounds: Vec<Color> = (0..7).map(|column| buffer[(column, 0)].bg).collect();
    let [red, green, yellow] = [1, 2, 3].map(Color::Indexed);
    assert_eq!(
        backgrounds,
        [red, red, green, green, yellow, yellow, Color::Reset]
    );
    assert_eq!(first_row(&buffer).trim_end(), "👨     b");
}

#[test]
fn a_family_stays_one_where_its_row_breaks() {
    // In five columns the woman does not fit behind the man.
    let buffer = draw_output((5, 3), &format!("ab{FAMILY}z"));

    let expected = Buffer::with_lines(["ab👨 ", "    z", ""]);
    assert_eq!(buffer, expected);
}

#[test]
fn a_small_area_shows_the_top_left_part() {
    let output = "abcdef\r\nghijkl\r\nmnopqr";

    let buffer = draw_in((6, 3), output, Rect::new(1, 1, 3, 2));

    assert_eq!(buffer, Buffer::with_lines(["    ", " abc", " ghi"]));
}

#[test]
fn a_large_area_is_left_alone_beside_the_screen() {
    let mut emulator = Emulator::new(Size::new(2, 2), 0);
    emulator.feed(b"ab\r\ncd");
    let area = Rect::new(0, 0, 4, 3);
    let mut buffer = Buffer::with_lines(["....", "....", "...."]);

    draw(&emulator.view(), 0, area, &mut buffer);

    assert_eq!(buffer, Buffer::with_lines(["ab..", "cd..", "...."]));
}

#[test]
fn a_wide_character_cut_by_the_edge_is_a_space() {
    let buffer = draw_in((4, 2), "a\x1b[31m中b", Rect::new(0, 0, 2, 1));

    let mut expected = Buffer::with_lines(["a "]);
    expected[(1, 0)].set_fg(Color::Indexed(1));
    assert_eq!(buffer, expected);
}

#[test]
fn colors_are_the_childs_whatever_was_there_before() {
    let mut emulator = Emulator::new(Size::new(4, 2), 0);
    emulator.feed(b"\x1b[1;38;2;1;2;3mx\x1b[0my\x1b[7mz");
    let area = Rect::new(0, 0, 4, 1);
    let mut buffer = Buffer::with_lines(["????".blue().on_red().italic()]);

    draw(&emulator.view(), 0, area, &mut buffer);

    let mut expected = Buffer::with_lines(["xyz "]);
    expected[(0, 0)].set_style(Style::new().fg(Color::Rgb(1, 2, 3)).bold());
    expected[(2, 0)].set_style(Style::new().reversed());
    assert_eq!(buffer, expected);
}
```

Create `crates/avandar-tui-pty/tests/drawing.rs`:

```rust
//! A pane with a real child in a buffer.

mod support;
#[path = "support/pane.rs"]
mod test_pane;

use avandar_tui_pty::{PaneSettings, PaneView, PaneViewState, PaneWrite};
use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect, Size},
    widgets::StatefulWidget as _,
};
use support::wait_for;
use test_pane::TestPane;

const AREA: Rect = Rect::new(1, 1, 10, 3);

/// A pane as large as [`AREA`] whose child has printed `output`.
fn create_pane(output: &str) -> TestPane {
    let mut settings = PaneSettings::default();
    settings.size = Size::new(AREA.width, AREA.height);
    let mut test = TestPane::new(settings);
    test.start_printing(output);
    test
}

/// The buffer around [`AREA`] and the place of the cursor.
fn draw(view: PaneView<'_>) -> (Buffer, Option<Position>) {
    let mut buffer = Buffer::empty(Rect::new(0, 0, AREA.right() + 1, AREA.bottom() + 1));
    let mut state = PaneViewState::default();
    view.render(AREA, &mut buffer, &mut state);
    (buffer, state.cursor())
}

#[test]
fn a_focused_pane_has_the_childs_cursor() {
    let test = create_pane("one\r\ntwo");
    test.wait_for_text("two");

    let (buffer, cursor) = draw(PaneView::new(&test.pane).focused(true));
    let expected = Buffer::with_lines(["            ", " one", " two", "", ""]);
    assert_eq!(buffer, expected);
    assert_eq!(cursor, Some(Position::new(4, 2)));

    let (_, cursor) = draw(PaneView::new(&test.pane));
    assert_eq!(cursor, None);
}

#[test]
fn a_cursor_that_is_hidden_or_scrolled_away_is_none() {
    let mut test = create_pane("1\r\n2\r\n3\r\n4\r\n5\r\n\x1b[?25l6");
    test.wait_for_text("6");
    let find_cursor = |test: &TestPane| draw(PaneView::new(&test.pane).focused(true)).1;
    assert_eq!(find_cursor(&test), None);

    let mut test_shown = create_pane("1\r\n2\r\n3\r\n4\r\n5\r\n6");
    test_shown.wait_for_text("6");
    assert_eq!(find_cursor(&test_shown), Some(Position::new(2, 3)));
    test_shown.pane.scroll_by(-1);
    assert_eq!(find_cursor(&test_shown), None);

    test.pane.shutdown().expect("an end");
}

#[test]
fn an_ended_pane_keeps_its_screen_or_shows_the_apps_text() {
    let mut test = create_pane("last words");
    test.wait_for_text("last words");
    test.pane.shutdown().expect("an end");

    let (buffer, cursor) = draw(PaneView::new(&test.pane).focused(true).dormant_text("no"));
    let expected = Buffer::with_lines(["            ", " last words", "", "", ""]);
    assert_eq!(buffer, expected);
    assert_eq!(cursor, None);

    let (buffer, cursor) = draw(PaneView::new(&test.pane).focused(true).ended_text("gone"));
    let expected = Buffer::with_lines(["            ", " gone", "", "", ""]);
    assert_eq!(buffer, expected);
    assert_eq!(cursor, None);
}

#[test]
fn typing_returns_a_scrolled_pane_to_its_child() {
    let mut test = create_pane("1\r\n2\r\n3\r\n4\r\n5\r\n6");
    test.wait_for_text("6");
    test.pane.scroll_by(-2);
    let first_row = |test: &TestPane| {
        draw(PaneView::new(&test.pane)).0[(1, 1)]
            .symbol()
            .to_owned()
    };
    assert_eq!(first_row(&test), "2");

    test.pane.write(&[PaneWrite::new("k")]).expect("a child");
    wait_for("the child's answer", || {
        test.pane.live_text().contains("6b").then_some(())
    });
    assert_eq!(first_row(&test), "2", "an app's write moves nothing");

    test.pane.write_paste("k").expect("a child");
    assert_ne!(first_row(&test), "2");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty --all-features`

Expected: FAIL to compile, among others with
``cannot find type `Buffer` in this scope`` and ``cannot find type `Rect` in this scope``.

- [ ] **Step 3: Write the view**

Each buffer cell is reset first and then gets the child's style, so a default
color is the terminal's own and never what the app had there. A cluster that
`text_to_portable` changes shows its first character in the first cell. All its
other cells are blank, in their own style.

An area of one row shows the row with the cursor. The emulator cannot scroll a
single row, so no pane is less than two rows high.

In `crates/avandar-tui-pty/src/render.rs`, replace:

```rust
mod cells;
```

with:

```rust
//! Drawing a pane.

mod cells;

use std::fmt;

use avandar_tui_widgets::style::wrap_line;
use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    text::{Line, Text},
    widgets::{StatefulWidget, Widget},
};

use crate::{
    Pane, PaneStatus,
    screen::{PaneScreen as _, view::ScreenView},
};

/// Draws a pane's screen. The state receives where the cursor goes.
///
/// Every cell stays in the column the child put it in, in the child's own
/// colors. A character that terminals disagree on, a joined family for example,
/// is drawn as its first part, and its other cells stay blank.
///
/// Drawing changes no size: call [`Pane::resize`] with the area first. An area
/// smaller than the screen shows its top left part. One row alone shows the row
/// with the cursor, because no pane is less than two rows high.
///
/// ```
/// use avandar_tui_pty::{Pane, PaneSettings, PaneView, PaneViewState};
/// use ratatui::{buffer::Buffer, layout::Rect, widgets::StatefulWidget as _};
///
/// let pane = Pane::new(PaneSettings::default());
/// let area = Rect::new(0, 0, 20, 2);
/// let mut buffer = Buffer::empty(area);
/// let mut state = PaneViewState::default();
///
/// PaneView::new(&pane)
///     .focused(true)
///     .dormant_text("Press Enter to start")
///     .render(area, &mut buffer, &mut state);
///
/// assert_eq!(buffer, Buffer::with_lines(["Press Enter to start", ""]));
/// // Without a child there is no cursor.
/// assert_eq!(state.cursor(), None);
/// ```
#[derive(Clone)]
pub struct PaneView<'a> {
    pane: &'a Pane,
    is_focused: bool,
    dormant_text: Option<Text<'a>>,
    ended_text: Option<Text<'a>>,
}

/// Shows the pane and whether it is focused, without any text.
impl fmt::Debug for PaneView<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PaneView")
            .field("pane", self.pane)
            .field("is_focused", &self.is_focused)
            .finish_non_exhaustive()
    }
}

impl<'a> PaneView<'a> {
    /// A view of `pane` without the keyboard and without placeholders.
    #[must_use]
    pub const fn new(pane: &'a Pane) -> Self {
        Self {
            pane,
            is_focused: false,
            dormant_text: None,
            ended_text: None,
        }
    }

    /// Whether the pane has the keyboard. Default: `false`. Only a focused
    /// pane with a running child gets a cursor.
    #[must_use]
    pub const fn focused(mut self, is_focused: bool) -> Self {
        self.is_focused = is_focused;
        self
    }

    /// Drawn instead of the screen before the first child.
    #[must_use]
    pub fn dormant_text(mut self, text: impl Into<Text<'a>>) -> Self {
        self.dormant_text = Some(text.into());
        self
    }

    /// Drawn instead of the screen once the child has ended. Without it, the
    /// last screen stays.
    #[must_use]
    pub fn ended_text(mut self, text: impl Into<Text<'a>>) -> Self {
        self.ended_text = Some(text.into());
        self
    }

    /// The app's text for `status`. None while a child may still run.
    const fn placeholder(&self, status: Option<&PaneStatus>) -> Option<&Text<'a>> {
        match status {
            None => self.dormant_text.as_ref(),
            Some(PaneStatus::Exited(_) | PaneStatus::Lost) => self.ended_text.as_ref(),
            Some(PaneStatus::Running | PaneStatus::Unknown) => None,
        }
    }
}

impl StatefulWidget for PaneView<'_> {
    type State = PaneViewState;

    fn render(self, area: Rect, buffer: &mut Buffer, state: &mut Self::State) {
        *state = PaneViewState::default();
        let area = area.intersection(buffer.area);
        let status = self.pane.status();
        if let Some(text) = self.placeholder(status.as_ref()) {
            draw_text(text, area, buffer);
            return;
        }
        let has_cursor = self.is_focused && status.is_some_and(|status| status.may_run());
        self.pane.with_view(|view| {
            let first_row = first_drawn_row(view, area);
            cells::draw(view, first_row, area, buffer);
            if has_cursor {
                state.cursor = view
                    .cursor()
                    .and_then(|cursor| to_buffer_position(cursor, first_row, area));
            }
        });
    }
}

/// What the last drawing produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneViewState {
    cursor: Option<Position>,
}

impl PaneViewState {
    /// Where the app puts the real cursor, with `Frame::set_cursor_position`.
    /// `None` when there should be none.
    #[must_use]
    pub const fn cursor(&self) -> Option<Position> {
        self.cursor
    }
}

fn draw_text(text: &Text<'_>, area: Rect, buffer: &mut Buffer) {
    let lines: Vec<Line<'static>> = text
        .lines
        .iter()
        .flat_map(|line| wrap_line(line, area.width))
        .collect();
    let mut wrapped = Text::from(lines).style(text.style);
    wrapped.alignment = text.alignment;
    wrapped.render(area, buffer);
}

/// No screen is less than two rows high, so an area of one row shows the row
/// that matters.
fn first_drawn_row(view: &ScreenView<'_>, area: Rect) -> u16 {
    if area.height == 1 {
        view.cursor_row().unwrap_or(0)
    } else {
        0
    }
}

/// `None` when the cursor is outside `area`.
fn to_buffer_position(cursor: Position, first_row: u16, area: Rect) -> Option<Position> {
    let row = cursor.y.checked_sub(first_row)?;
    let is_inside = row < area.height && cursor.x < area.width;
    is_inside.then(|| Position::new(area.x + cursor.x, area.y + row))
}

```

In `crates/avandar-tui-pty/src/render/cells.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! A child's cells in the app's buffer.
//!
//! Every cell stays in its column. Its text is replaced where terminals would
//! give it other cells than the emulator did.

use std::{borrow::Cow, collections::HashMap};

use avandar_tui_widgets::style::{cell_width, text_to_portable};
use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
};

use crate::screen::{
    PaneCell, PaneScreen,
    clusters::{CellRow, Cluster, find_clusters},
};

const BLANK: &str = " ";

/// What is drawn in a cell, by its row and column.
type Replacements<'a> = HashMap<(usize, u16), Cow<'a, str>>;

/// Draws the part of `screen` that fits `area`, from `first_row` on.
pub fn draw(screen: &impl PaneScreen, first_row: u16, area: Rect, buffer: &mut Buffer) {
    let size = screen.size();
    let rows: Vec<CellRow<'_>> = (0..size.height).map(|row| read_row(screen, row)).collect();
    let clusters = find_clusters(&rows);
    let replacements = replace_clusters(&clusters, &rows);
    let drawn_rows = (area.y..area.bottom()).zip((0..).zip(&rows).skip(usize::from(first_row)));
    for (y, (row, cells)) in drawn_rows {
        for (column, cell) in (0..area.width).zip(&cells.cells) {
            if cell.columns == 0 {
                continue;
            }
            let text = replacements.get(&(row, column)).map_or_else(
                || text_to_portable(cell.text),
                |text| Cow::Borrowed(&**text),
            );
            let place = Rect {
                x: area.x + column,
                y,
                width: cell.columns.min(area.width - column),
                height: 1,
            };
            draw_cell(cell, &text, place, buffer);
        }
    }
}

pub fn read_row(screen: &impl PaneScreen, row: u16) -> CellRow<'_> {
    CellRow {
        cells: (0..screen.size().width)
            .filter_map(|column| screen.cell(column, row))
            .collect(),
        is_wrapped: screen.is_row_wrapped(row),
    }
}

/// The text of every cell that is part of a longer character. Such a character
/// stays as it is, cell by cell, or its first cell shows what terminals agree
/// on and the others are blank.
fn replace_clusters<'a>(clusters: &'a [Cluster], rows: &'a [CellRow<'a>]) -> Replacements<'a> {
    let mut replacements = HashMap::new();
    for cluster in clusters {
        let portable = text_to_portable(&cluster.text);
        let is_unchanged = portable == cluster.text;
        for (index, place) in cluster.places.iter().enumerate() {
            let text = if is_unchanged {
                Cow::Borrowed(rows[place.row].cells[usize::from(place.column)].text)
            } else if index == 0 {
                portable.clone()
            } else {
                Cow::Borrowed(BLANK)
            };
            replacements.insert((place.row, place.column), text);
        }
    }
    replacements
}

/// Draws `text` in the cells of `place`, or blanks when it does not fit them.
fn draw_cell(cell: &PaneCell<'_>, text: &str, place: Rect, buffer: &mut Buffer) {
    let is_cut = place.width < cell.columns;
    let does_fit = !is_cut && !text.is_empty() && cell_width(text) <= usize::from(cell.columns);
    for x in place.x..place.right() {
        let target = &mut buffer[Position::new(x, place.y)];
        target.reset();
        target.set_style(cell.style);
    }
    if does_fit {
        buffer[place.as_position()].set_symbol(text);
    }
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
//! input, and reads its screen whenever it draws. Nothing here draws by itself,
//! and only the end of a child is waited for: up to its budget in
```

with:

```rust
//! input, and draws it with a [`PaneView`] whenever it draws. Nothing here draws
//! by itself, and only the end of a child is waited for: up to its budget in
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
//! let rows = pane.with_screen(|screen| screen.text());
//! pane.shutdown()?;
//! # drop(rows);
```

with:

```rust
//! let screen = pane.live_text();
//! pane.shutdown()?;
//! # drop(screen);
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
//! | Run a child in a pane | [`Pane`], [`PaneCommand`], [`PaneSettings`] |
```

with:

```rust
//! | Run a child in a pane | [`Pane`], [`PaneCommand`], [`PaneSettings`] |
//! | Draw it, and find the place of the cursor | [`PaneView`] |
//! | Select and copy in it, and send it the mouse | `PaneSurface`, behind the feature `mouse` |
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use queries::PaneColors;
```

with:

```rust
pub use queries::PaneColors;
pub use render::{PaneView, PaneViewState};
```

In `crates/avandar-tui-pty/src/screen.rs`, delete:

```rust
#[cfg_attr(
    not(any(test, feature = "mouse")),
    expect(dead_code, reason = "the view uses it")
)]
```

In `crates/avandar-tui-pty/src/screen/view.rs`, replace:

```rust
        Self { screen }
```

with:

```rust
        Self { screen }
    }

    /// The row with the cursor, also when the child hid it. `None` when it is
    /// scrolled out of view.
    pub fn cursor_row(&self) -> Option<u16> {
        let (row, _) = self.screen.cursor_position();
        let row = u16::try_from(usize::from(row) + self.screen.scrollback()).ok()?;
        (row < self.size().height).then_some(row)
```

In `crates/avandar-tui-pty/src/screen/view.rs`, replace:

```rust
        let size = self.size();
        let (row, column) = self.screen.cursor_position();
        let row = u16::try_from(usize::from(row) + self.screen.scrollback()).ok()?;
        // After the last column is written the cursor waits beyond it.
        let column = column.min(size.width.saturating_sub(1));
        (row < size.height).then_some(Position::new(column, row))
```

with:

```rust
        let (_, column) = self.screen.cursor_position();
        // After the last column is written the cursor waits beyond it.
        let column = column.min(self.size().width.saturating_sub(1));
        Some(Position::new(column, self.cursor_row()?))
```

In `crates/avandar-tui-pty/src/pane/view.rs`, replace:

```rust
use crate::{PaneColors, PaneModes, PtyError, screen::PaneScreen};
```

with:

```rust
use crate::{
    PaneColors, PaneModes, PtyError,
    screen::{PaneScreen, view::ScreenView},
};
```

In `crates/avandar-tui-pty/src/pane/view.rs`, replace:

```rust
    pub fn with_screen<R>(&self, read: impl FnOnce(&dyn PaneScreen) -> R) -> R {
```

with:

```rust
    pub fn with_screen<R>(&self, read: impl FnOnce(&dyn PaneScreen) -> R) -> R {
        self.with_view(|view| read(view))
    }

    /// The same for the crate's own drawing, which needs more than other
    /// readers.
    pub(crate) fn with_view<R>(&self, read: impl FnOnce(&ScreenView<'_>) -> R) -> R {
```

In `crates/avandar-tui-pty/src/surface.rs`, replace:

```rust
    /// pane: a gesture meant for the old child must not reach the new one.
```

with:

```rust
    /// pane: a gesture meant for the old child must not reach the new one.
    ///
    /// The surface counts rows from the top of the screen. A pane drawn in an
    /// area of one row may show another row there: see [`PaneView`].
    ///
    /// [`PaneView`]: crate::PaneView
```

The first page of the crate gets both parts:

In `crates/avandar-tui-pty/README.md`, replace:

````markdown
It is not published yet.

```rust,no_run
use std::time::Duration;

use avandar_tui_pty::{Pane, PaneCommand, PaneSettings, PaneStatus};
use crossterm::event::{self, Event};
use ratatui::layout::Size;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut pane = Pane::new(PaneSettings::default());
    pane.spawn(&PaneCommand::new("htop"))?;
    while pane.status() == Some(PaneStatus::Running) {
        // Your app draws the rows in the place it has for them.
        let rows = pane.with_screen(|screen| screen.text());
        println!("{rows}");
````

with:

````markdown
There are no default features. Rust 1.88, ratatui 0.30 and crossterm 0.29 are
required. The `avandar-tui-kit` umbrella has this crate as
`avandar_tui_kit::pty`, behind its `pty` feature.

```rust,no_run
use std::{error::Error, time::Duration};

use avandar_tui_pty::{Pane, PaneCommand, PaneSettings, PaneStatus, PaneView, PaneViewState};
use crossterm::event::{self, Event};
use ratatui::{DefaultTerminal, layout::Size};

fn main() -> Result<(), Box<dyn Error>> {
    ratatui::run(show_htop)
}

fn show_htop(terminal: &mut DefaultTerminal) -> Result<(), Box<dyn Error>> {
    let mut pane = Pane::new(PaneSettings::default());
    pane.resize(terminal.size()?)?;
    pane.spawn(&PaneCommand::new("htop"))?;
    while pane.status() == Some(PaneStatus::Running) {
        terminal.draw(|frame| {
            let mut state = PaneViewState::default();
            let view = PaneView::new(&pane).focused(true);
            frame.render_stateful_widget(view, frame.area(), &mut state);
            if let Some(cursor) = state.cursor() {
                frame.set_cursor_position(cursor);
            }
        })?;
````

In `crates/avandar-tui-pty/README.md`, replace:

```markdown
| Run a child in a pane | `Pane`, `PaneCommand`, `PaneSettings` |
```

with:

```markdown
| Run a child in a pane | `Pane`, `PaneCommand`, `PaneSettings` |
| Draw it, and find the place of the cursor | `PaneView` |
| Select and copy in it, and send it the mouse | `PaneSurface`, with the feature `mouse` |
```

In `crates/avandar-tui-pty/README.md`, replace:

```markdown
| Decide what follows when a child ends | `PaneSupervisor` |
```

with:

```markdown
| Decide what follows when a child ends | `PaneSupervisor` |

## Characters over several cells

A child counts the cells of a character for itself, and a joined emoji such as a
family may be 2, 6 or 8 of them. So a pane never moves a cell. It draws such a
character as its first part, which every terminal gives the same cells, and
leaves its other cells blank. A copy gives back what the child printed.

## The mouse

With the feature `mouse`, `Pane::surface` is what
[`ratatui-mouse`](https://crates.io/crates/ratatui-mouse) needs to select and
copy in a pane, history included. A child that asked for the mouse gets it
instead, unless the app says `selection_only`. The docs of `PaneSurface` show the
whole exchange.

## Without a child
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty --all-features`

Expected: every prior test plus the view and drawing tests passes. Save
the names and counts per platform for the final run.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty
git commit -m "feat(pty): draw a pane"
```

### Task 4: The scenarios P14 to P19

**Files:**

- Create: `crates/avandar-tui-pty/examples/pane_lab/session.rs`, `crates/avandar-tui-pty/examples/pane_lab/pointer.rs`, `crates/avandar-tui-pty/examples/pane_lab/measure.rs`, `rig/xterm/src/labs/pane_lab/printed.mjs`, `rig/xterm/src/labs/pane_lab/drawing.mjs`, `rig/xterm/src/labs/pane_lab/pointer.mjs`, `rig/orca/labs/pane_lab/drawing.mjs`, `rig/iterm2/driver/labs/pane_scenarios/__init__.py`, `rig/iterm2/driver/labs/pane_scenarios/steps.py`, `rig/iterm2/driver/labs/pane_scenarios/drawing.py`, `rig/iterm2/driver/labs/pane_scenarios/pointer.py`, `rig/xterm/test/unit/pane_lab_printed.test.mjs`, `rig/orca/test/pane_lab_drawing.test.mjs`, `rig/iterm2/tests/test_pane_scenarios_unit.py`
- Change: `crates/avandar-tui-pty/Cargo.toml`, `crates/avandar-tui-pty/examples/pane_lab.rs`, `crates/avandar-tui-pty/examples/pane_lab/app.rs`, `crates/avandar-tui-pty/examples/pane_lab/args.rs`, `crates/avandar-tui-pty/examples/pane_lab/draw.rs`, `crates/avandar-tui-pty/examples/pane_lab/records.rs`, `rig/xterm/src/labs/pane_lab.mjs`, `rig/xterm/src/labs/pane_lab/session.mjs`, `rig/xterm/src/labs/pane_lab/writes.mjs`, `rig/orca/labs/pane_lab.mjs`, `rig/orca/labs/pane_lab/scenarios.mjs`, `rig/iterm2/driver/labs/pane_lab.py`

- [ ] **Step 1: Write the failing tests of the scenarios**

A scenario that cannot fail proves nothing. These tests give each check a mark in
another column, a whole family, a cursor that stays, a copy with a break in it and
a gesture at the wrong cell, and expect it to say so.

Create `rig/xterm/test/unit/pane_lab_printed.test.mjs`:

```js
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import test from 'node:test';

import {
  CHARACTERS, checkCopiedLines, checkCursor, checkMarks, checkNoCursor, createFamilyLines, createMarkedText,
  createNumberedText, withPrintedFile,
} from '../../src/labs/pane_lab/printed.mjs';

const FAMILY = '👨\u200d👩\u200d👧';

/** What the lab logs when every character takes `columns` cells and shows as it should. */
function createMeasured(change = (row) => row) {
  const rows = CHARACTERS.map(([, shown]) => ({ text: `|${shown}|`, drawn_columns: [0, 7], found_columns: [0, 7] }));
  return { rows: rows.map(change) };
}

test('marks pass where they were drawn, and fail in another column', () => {
  checkMarks(createMeasured());
  const moveSecondMark = (row, index) => (index === 1 ? { ...row, found_columns: [0, 9] } : row);
  assert.throws(() => checkMarks(createMeasured(moveSecondMark)), /marks around 👩/);
  assert.throws(() => checkMarks({ rows: createMeasured().rows.slice(1) }), /one row for each/);
});

test('a family that shows whole fails, also behind a console', () => {
  const showWhole = (row) => ({ ...row, text: row.text.replace('👨    ', FAMILY) });
  assert.throws(() => checkMarks(createMeasured(showWhole)), /Expected values to be strictly equal/);
  const showBlank = (row) => ({ ...row, text: row.text.replace('👨', '  ') });
  const consoleRows = { rows: createMeasured(showBlank).rows.slice(0, -1) };
  assert.throws(() => checkMarks(consoleRows, { hasConsole: true }), /shows 👨/);
});

test('each character is printed whole between its marks', () => {
  assert.equal(createMarkedText().split('\r\n')[0], `|${FAMILY}|`);
  assert.equal(createMarkedText({ hasConsole: true }).split('\r\n').length, CHARACTERS.length - 1);
});

test('the cursor must be behind the last line, or nowhere', () => {
  assert.equal(createNumberedText(3), 'line 1\r\nline 2\r\n  here');
  checkCursor({ wanted_cursor: [6, 3], found_cursor: [6, 3] }, 2);
  assert.throws(() => checkCursor({ wanted_cursor: [6, 3], found_cursor: [0, 9] }, 2), /where the terminal has/);
  assert.throws(() => checkCursor({ wanted_cursor: null, found_cursor: [6, 3] }, 2), /where the pane wants/);
  checkNoCursor({ wanted_cursor: null }, 'here');
  assert.throws(() => checkNoCursor({ wanted_cursor: [6, 3] }, 'without the focus'), /without the focus/);
});

test('a copied family must be whole and on one line', () => {
  const lines = createFamilyLines(10);
  assert.deepEqual(lines, [`a${FAMILY}b`, `${'c'.repeat(7)}${FAMILY}d`, `${'e'.repeat(9)}${FAMILY}f`]);
  checkCopiedLines(`first\n${lines.join('\n')}\nlast`, lines);
  for (const broken of [lines[1].replace('\u200d', '\u200d\n'), lines[1].replace('👨', ' 👨'), '']) {
    assert.throws(() => checkCopiedLines([lines[0], broken, lines[2]].join('\n'), lines), /is not a line/);
  }
});

test('the printed file can change and is gone afterwards', async () => {
  let printedPath = null;
  await withPrintedFile(async (printed) => {
    printedPath = printed.path;
    printed.write('first');
    printed.write('second');
    assert.equal(readFileSync(printed.path, 'utf8'), 'second');
  });
  assert.equal(existsSync(printedPath), false);
});
```

Create `rig/orca/test/pane_lab_drawing.test.mjs`:

```js
import assert from 'node:assert/strict';
import { appendFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { readCommandPaths } from './command_paths.mjs';

import { CHARACTERS } from '../../xterm/src/labs/pane_lab/printed.mjs';
import lab from '../labs/pane_lab.mjs';

const COLUMNS = 80;
const ROWS = 24;
const PAGE_UP = '\x1b[5~';
const END = '\x1b[F';

/** A terminal that behaves like the laboratory, with one difference a test may ask for. */
function createFakeDriver({ markOffset = 0, shouldKeepCursor = false, familyEnd = '👧' } = {}) {
  let paths = null;
  let isFocused = true;
  let isScrolled = false;
  const record = (value, suffix = '') => appendFileSync(`${paths.logPath}${suffix}`, `${JSON.stringify(value)}\n`);
  const readPrinted = () => readFileSync(paths.printedPath, 'utf8');
  const recordTerminal = () => {
    const isShown = shouldKeepCursor || (isFocused && !isScrolled && !readPrinted().includes('\x1b[?25l'));
    const drawn = [0, 7];
    return record({
      kind: 'terminal', wanted_cursor: isShown ? [6, ROWS] : null, found_cursor: [6, ROWS],
      rows: CHARACTERS.map(([, shown]) => ({
        text: `|${shown}|`, drawn_columns: drawn, found_columns: drawn.map((column) => column + markOffset),
      })),
    });
  };
  const recordScroll = (isNowScrolled) => {
    isScrolled = isNowScrolled;
    record({ kind: 'scroll', rows_above_end: isScrolled ? ROWS - 1 : 0 });
  };
  const recordCopy = () => record({
    kind: 'copy', text: readPrinted().replaceAll('\r\n', '\n').replace('\x1b[?25l', '').replaceAll('👧', familyEnd),
  });
  const quit = () => {
    record({ kind: 'shutdown' });
    writeFileSync(paths.exitPath, '0');
  };
  const commands = {
    p: recordTerminal, c: recordCopy, f: () => { isFocused = !isFocused; }, r: () => {}, q: quit,
    [PAGE_UP]: () => recordScroll(true), [END]: () => recordScroll(false),
  };
  return {
    async create(command) {
      const printedPath = command.match(/'--print' '([^']+)'/)[1];
      paths = { ...readCommandPaths(command), printedPath };
      record({ kind: 'ready' });
      record({ kind: 'size', columns: COLUMNS, rows: ROWS }, '.child-1');
      record({ kind: 'ready' }, '.child-1');
      writeFileSync(`${paths.logPath}.ready`, 'ready');
      return 'term_test';
    },
    send: async (handle, text) => commands[text.replace('\x1d', '')](),
    async waitExit() {},
    async close() {},
  };
}

function run(scenarioName, behavior) {
  return lab.scenarios[scenarioName].run({
    program: 'pane_lab', binaryPath: '/bin/pane_lab', programArgs: [], tmuxMode: null, timeoutMs: 20_000,
    // A terminal of its own for each session.
    get driver() { return createFakeDriver(behavior); },
  });
}

// A failed run keeps its log, so each test has a temporary directory of its own.
const outerRoot = process.env.TMPDIR;
test.beforeEach(() => { process.env.TMPDIR = mkdtempSync(path.join(outerRoot ?? tmpdir(), 'orca-pane-test-')); });
test.afterEach(() => {
  rmSync(process.env.TMPDIR, { recursive: true, force: true });
  if (outerRoot === undefined) delete process.env.TMPDIR; else process.env.TMPDIR = outerRoot;
});

test('marks must be in the columns they were drawn in', async () => {
  await run('p14');
  await assert.rejects(run('p14', { markOffset: 1 }), /the columns of the marks around/);
});

test('the cursor must go away without the focus and in the rows above', async () => {
  await run('p15');
  await assert.rejects(run('p15', { shouldKeepCursor: true }), /no cursor without the focus/);
});

test('a family must be copied whole', async () => {
  await run('p18');
  await assert.rejects(run('p18', { familyEnd: '\n👧' }), /is not a line of/);
});
```

Use the runner's `readCommandPaths` for both files. After the fixture
passes, run `node --test "rig/orca/test/*.test.mjs"`. Require the whole
suite to pass and check that this fake has no direct or computed matcher
for the log or exit path. Keep the runner's quoted-directory test.

Create `rig/iterm2/tests/test_pane_scenarios_unit.py`:

```python
"""The checks of what the pane laboratory draws, copies and forwards."""

from __future__ import annotations

from collections.abc import Callable, Sequence
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs import pane_lab  # noqa: E402
from driver.labs.pane_scenarios import drawing, pointer, steps  # noqa: E402

CLICK = b"\x1b[<0;5;3M\x1b[<0;5;3m"
DRAG = b"\x1b[<0;3;2M\x1b[<32;5;3M\x1b[<32;7;4M\x1b[<0;7;4m"
WHEEL = b"\x1b[<65;11;6M"


class _AnsweringLab:
    """Answers every command with the next of `answers`, behind the records from before."""

    def __init__(self, answers: Sequence[steps.Record]) -> None:
        self._answers = list(answers)
        self._records: list[steps.Record] = [{"kind": "copy", "text": "from before"}]

    def lab_records(self) -> list[steps.Record]:
        return self._records

    def send_key(self, tokens: Sequence[str]) -> None:
        self._records.append(self._answers.pop(0))

    def wait_for(self, condition: Callable[[], object], description: str) -> object:
        while not (found := condition()):
            if not self._answers:
                raise DriverRuntimeError(description, "")
        return found


class PaneScenarioTests(unittest.TestCase):
    def assert_fails(self, check: Callable[..., object], *arguments: object) -> None:
        with self.assertRaises(DriverRuntimeError):
            check(*arguments)

    def test_an_answer_is_newer_than_the_command(self) -> None:
        lab = _AnsweringLab([{"kind": "copy", "text": "first"}, {"kind": "copy", "text": "last"}])
        self.assertEqual(steps.ask(lab, "c", "copy")["text"], "first")
        self.assertEqual(steps.wait_for_copy(lab, lambda text: text == "last", "the last"), "last")

    def test_marks_must_be_where_they_were_drawn(self) -> None:
        rows = [
            {"text": f"|{shown}|", "drawn_columns": [0, 7], "found_columns": [0, 7]}
            for _, shown in drawing.CHARACTERS
        ]
        drawing.check_marks({"rows": rows})
        self.assert_fails(drawing.check_marks, {"rows": [{**rows[0], "found_columns": [0, 9]}, *rows[1:]]})
        self.assert_fails(drawing.check_marks, {"rows": [{**rows[0], "text": f"|{drawing.FAMILY}|"}, *rows[1:]]})
        self.assert_fails(drawing.check_marks, {"rows": rows[1:]})

    def test_the_cursor_must_be_the_childs_or_none(self) -> None:
        drawing.check_cursor({"wanted_cursor": [6, 3], "found_cursor": [6, 3]}, 2)
        self.assert_fails(drawing.check_cursor, {"wanted_cursor": [6, 3], "found_cursor": [0, 0]}, 2)
        self.assert_fails(drawing.check_cursor, {"wanted_cursor": None, "found_cursor": [6, 3]}, 2)
        drawing.check_no_cursor({"wanted_cursor": None})
        self.assert_fails(drawing.check_no_cursor, {"wanted_cursor": [6, 3]})

    def test_a_copied_family_must_be_whole(self) -> None:
        lines = drawing.create_family_lines(10)
        drawing.check_copied_lines("\n".join(lines), lines)
        self.assert_fails(drawing.check_copied_lines, "\n".join(lines).replace("👩", "\n👩"), lines)

    def test_the_child_must_get_each_gesture_at_its_own_cells(self) -> None:
        pointer.check_reports(pointer.parse_reports(CLICK + DRAG + WHEEL * 3))
        for received in (
            DRAG + WHEEL,
            CLICK + DRAG,
            CLICK + DRAG.replace(b"\x1b[<32;5;3M\x1b[<32;7;4M", b"") + WHEEL,
            CLICK + DRAG + WHEEL.replace(b"11", b"12"),
            CLICK.replace(b";3", b";4") + DRAG + WHEEL,
        ):
            self.assert_fails(pointer.check_reports, pointer.parse_reports(received))
        self.assert_fails(pointer.parse_reports, CLICK + b"k")

    def test_every_scenario_says_what_it_shows(self) -> None:
        for name in ("p14", "p15", "p16", "p17", "p18", "p19"):
            self.assertTrue(str(pane_lab.SCENARIOS[name].__doc__).startswith(f"{name.upper()}: "))


if __name__ == "__main__":
    unittest.main()
```

- [ ] **Step 2: Run them**

Run:

```sh
node --test rig/xterm/test/unit/pane_lab_printed.test.mjs
node --test rig/orca/test/pane_lab_drawing.test.mjs
python3 -B -m unittest discover -s rig/iterm2/tests -p "test_pane_scenarios_unit.py"
```

Expected: FAIL three times. The first two do not find
`rig/xterm/src/labs/pane_lab/printed.mjs`, and the third has
``No module named 'driver.labs.pane_scenarios'``.

- [ ] **Step 3: Write the lab**

The lab draws with `PaneView` now, so its rows are what an app shows. Its status
line moves above the pane: a row of the pane is then another row of the screen,
and a gesture forwarded at the screen's own coordinates would fail P16.

The screens of Orca and iTerm2 cannot be read cell by cell. So the command `p`
prints each row with a mark (`|`) again and asks the terminal, with the
question every terminal answers, where the cursor is behind each mark. It logs
the answers beside the columns the pane drew the marks in, and does the same for
the cursor of the last frame. The command `f` takes the focus from the pane.

In `crates/avandar-tui-pty/Cargo.toml`, replace:

```toml
avandar-tui-term.workspace = true
```

with:

```toml
avandar-tui-term = { workspace = true, features = ["mouse"] }
```

In `crates/avandar-tui-pty/Cargo.toml`, replace:

```toml

[lints]
```

with:

```toml

[[example]]
name = "pane_lab"
required-features = ["mouse"]

[lints]
```

In `crates/avandar-tui-pty/examples/pane_lab.rs`, replace:

```rust
#[path = "pane_lab/records.rs"]
mod records;

use std::{env, error::Error, ffi::OsString, process::ExitCode, time::Duration};

use app::{App, Flow};
use args::{Args, Command};
use avandar_tui_term::{
    guard::{TerminalGuard, TerminalSettings},
    input::InputReader,
    panic::install_panic_hook,
    screen::{ScreenChoice, TerminalOutput},
};
use echo_input::json_log::JsonLog;
use ratatui::{Terminal, backend::CrosstermBackend, layout::Size};

/// How long the lab waits for a key before it looks at the pane again.
const INPUT_WAIT: Duration = Duration::from_millis(10);
```

with:

```rust
#[path = "pane_lab/measure.rs"]
mod measure;
#[path = "pane_lab/pointer.rs"]
mod pointer;
#[path = "pane_lab/records.rs"]
mod records;
#[path = "pane_lab/session.rs"]
mod session;

use std::{env, ffi::OsString, process::ExitCode};

use args::Command;
use ratatui::layout::Size;
```

In `crates/avandar-tui-pty/examples/pane_lab.rs`, replace:

```rust
        Ok(Command::Run(args)) => run(args),
```

with:

```rust
        Ok(Command::Run(args)) => session::run(args),
```

In `crates/avandar-tui-pty/examples/pane_lab.rs`, delete:

```rust
fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let log = JsonLog::create(Some(&args.log_path))?;
    install_panic_hook();
    let settings = TerminalSettings::full_screen();
    let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &settings)?;
    let output = TerminalOutput::open(ScreenChoice::Stdout)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(output))?;
    terminal.clear()?;
    let size = terminal.size()?;
    let mut app = App::new(args, log, draw::find_pane_size(size));
    app.start_child()?;
    let mut input = InputReader::new();
    loop {
        if app.take_news()? {
            terminal.draw(|frame| draw::draw(frame, &app))?;
        }
        if app.note_ready()? {
            continue;
        }
        if let Some(event) = input.next_event(INPUT_WAIT)?
            && app.handle_event(event)? == Flow::Exit
        {
            break;
        }
    }
    drop(app);
    guard.restore()?;
    Ok(())
}

```

Create `crates/avandar-tui-pty/examples/pane_lab/session.rs`:

```rust
//! The lab's own terminal, and the loop around it.

use std::{error::Error, io, time::Duration};

use avandar_tui_term::{
    guard::{TerminalGuard, TerminalSettings, TerminalStep},
    input::InputReader,
    panic::install_panic_hook,
    screen::{ScreenChoice, TerminalOutput},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use super::{
    app::{App, Flow},
    args::Args,
    draw,
    echo_input::json_log::JsonLog,
    measure::measure,
};

/// How long the lab waits for a key before it looks at the pane again.
const INPUT_WAIT: Duration = Duration::from_millis(10);

/// Runs the lab until it is told to end.
pub fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let log = JsonLog::create(Some(&args.log_path))?;
    install_panic_hook();
    let settings = TerminalSettings::full_screen().with_step(TerminalStep::Mouse);
    let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &settings)?;
    let output = TerminalOutput::open(ScreenChoice::Stdout)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(output))?;
    terminal.clear()?;
    let size = terminal.size()?;
    let mut app = App::new(args, log, draw::find_pane_size(size));
    app.start_child()?;
    let mut input = InputReader::new();
    loop {
        if app.take_news()? {
            terminal.draw(|frame| draw::draw(frame, &mut app))?;
        }
        if app.note_ready()? {
            continue;
        }
        let Some(event) = input.next_event(INPUT_WAIT)? else {
            continue;
        };
        match app.handle_event(event)? {
            Flow::Continue => {}
            Flow::Measure => measure_frame(&mut terminal, &mut app)?,
            Flow::Exit => break,
        }
    }
    drop(app);
    guard.restore()?;
    Ok(())
}

/// Draws, logs what the terminal made of it, and leaves an empty screen for the
/// next frame.
fn measure_frame(
    terminal: &mut Terminal<CrosstermBackend<TerminalOutput>>,
    app: &mut App,
) -> io::Result<()> {
    let frame = terminal
        .draw(|frame| draw::draw(frame, app))?
        .buffer
        .clone();
    let measured = measure(&frame, app.cursor, terminal.backend_mut())?;
    app.record(measured)?;
    terminal.clear()
}
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
    layout::Size,
```

with:

```rust
    layout::{Position, Size},
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
};
use serde_json::{Value, json};
```

with:

```rust
};
use ratatui_mouse::{MouseOutcome, MouseTracking};
use serde_json::{Value, json};
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
    echo_input::json_log::{JsonLog, bytes_to_hex},
```

with:

```rust
    echo_input::json_log::{JsonLog, bytes_to_hex},
    pointer::{Pointer, copy_visible_rows},
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
    Continue,
```

with:

```rust
    Continue,
    /// The terminal is to say what it made of the next frame.
    Measure,
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
    pub is_command_next: bool,
```

with:

```rust
    pub is_command_next: bool,
    /// Whether the pane has the keyboard, as far as drawing goes.
    pub is_focused: bool,
    pub pointer: Pointer,
    /// Where the last frame wanted the cursor.
    pub cursor: Option<Position>,
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
    modes: PaneModes,
```

with:

```rust
    modes: (PaneModes, Option<MouseTracking>),
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
            is_command_next: false,
```

with:

```rust
            is_command_next: false,
            is_focused: true,
            pointer: Pointer::new(),
            cursor: None,
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
                self.num_children += 1;
```

with:

```rust
                self.num_children += 1;
                self.pointer.forget_child();
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
        Ok(!std::mem::replace(&mut self.seen.is_drawn, true) || is_changed)
```

with:

```rust
        let is_scrolled = self.pointer.tick(&mut self.pane);
        let was_drawn = std::mem::replace(&mut self.seen.is_drawn, true);
        Ok(is_changed || is_scrolled || !was_drawn)
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
        let modes = self.pane.modes();
```

with:

```rust
        let modes = (self.pane.modes(), self.pointer.tracking(&mut self.pane));
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
        self.record(records::from_modes(modes))
```

with:

```rust
        self.record(records::from_modes(modes.0, modes.1))
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
        self.seen.is_drawn = false;
```

with:

```rust
        self.seen.is_drawn = false;
        self.follow_pointer(&event)?;
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
            _ => {}
        }
        Ok(Flow::Continue)
    }

    fn send_key(&mut self, key: &KeyEvent) -> io::Result<()> {
```

with:

```rust
            _ => {}
        }
        Ok(Flow::Continue)
    }

    /// Does what the mouse asks for. A key ends a selection.
    fn follow_pointer(&mut self, event: &Event) -> io::Result<()> {
        let report = self.pointer.handle_event(event, &mut self.pane);
        match report.outcome {
            MouseOutcome::Copy { text, .. } => {
                self.record(json!({"kind": "selection", "text": text}))
            }
            MouseOutcome::Forward { bytes, .. } => {
                self.record(json!({"kind": "forward", "hex": bytes_to_hex(&bytes)}))?;
                let result = self.pane.write(&[PaneWrite::new(bytes)]);
                self.note_result("mouse", result)
            }
            MouseOutcome::Wheel { rows, .. } => {
                self.pane.scroll_by(rows);
                self.note_scroll()
            }
            _ => Ok(()),
        }
    }

    fn note_scroll(&self) -> io::Result<()> {
        let rows_above_end = self.pane.with_screen(|screen| screen.rows_above_end());
        self.record(json!({"kind": "scroll", "rows_above_end": rows_above_end}))
    }

    fn send_key(&mut self, key: &KeyEvent) -> io::Result<()> {
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
                self.seen = Seen::default();
```

with:

```rust
                self.seen = Seen::default();
                self.pointer.forget_child();
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
            }
            _ => {}
        }
        Ok(Flow::Continue)
```

with:

```rust
            }
            KeyCode::Char('p') => return Ok(Flow::Measure),
            _ => self.run_view_command(key.code)?,
        }
        Ok(Flow::Continue)
    }

    /// The commands that leave the child alone.
    fn run_view_command(&mut self, code: KeyCode) -> io::Result<()> {
        let page_rows = i32::from(self.pane.page_rows());
        match code {
            KeyCode::Char('c') => {
                let text = copy_visible_rows(&mut self.pane);
                return self.record(json!({"kind": "copy", "text": text}));
            }
            KeyCode::Char('f') => {
                self.is_focused = !self.is_focused;
                return Ok(());
            }
            KeyCode::Char('m') => {
                self.pointer.is_selection_only = !self.pointer.is_selection_only;
                return Ok(());
            }
            KeyCode::PageUp => {
                self.pane.scroll_by(-page_rows);
            }
            KeyCode::PageDown => {
                self.pane.scroll_by(page_rows);
            }
            KeyCode::Home => self.pane.scroll_to_start(),
            KeyCode::End => self.pane.scroll_to_end(),
            _ => return Ok(()),
        }
        self.note_scroll()
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
    fn record(&self, record: Value) -> io::Result<()> {
```

with:

```rust
    /// Writes one line of the log.
    pub fn record(&self, record: Value) -> io::Result<()> {
```

In `crates/avandar-tui-pty/examples/pane_lab/args.rs`, replace:

```rust
  Ctrl+]  send Ctrl+] itself
```

with:

```rust
  c  copy all visible rows      m  keep the mouse from the child, or not
  f  take the focus away, or give it back
  p  print each row with a | again, and log where the terminal has its cursor
     and each |
  PageUp, PageDown, Home, End  scroll
  Ctrl+]  send Ctrl+] itself
A drag selects, or is for a child that asked for the mouse.
```

In `crates/avandar-tui-pty/examples/pane_lab/draw.rs`, replace:

```rust
//! The pane as plain rows, and the status line below it.

use avandar_tui_pty::PaneStatus;
```

with:

```rust
//! The status line, and the pane below it.

use avandar_tui_pty::{PaneStatus, PaneView, PaneViewState};
```

In `crates/avandar-tui-pty/examples/pane_lab/draw.rs`, replace:

```rust
    text::{Line, Text},
```

with:

```rust
    text::Line,
```

In `crates/avandar-tui-pty/examples/pane_lab/draw.rs`, replace:

```rust
/// Draws both.
pub fn draw(frame: &mut Frame, app: &App) {
    let [pane_area, status_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(frame.area());
    let text = app.pane.with_screen(|screen| screen.text());
    frame.render_widget(Text::from(text), pane_area);
    frame.render_widget(create_status_line(app).reversed(), status_area);
```

with:

```rust
/// Draws both. The status line is above the pane, so that a row of the pane is
/// another row of the screen.
pub fn draw(frame: &mut Frame, app: &mut App) {
    let [status_area, pane_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(frame.area());
    frame.render_widget(create_status_line(app).reversed(), status_area);
    let view = PaneView::new(&app.pane).focused(app.is_focused);
    let mut state = PaneViewState::default();
    frame.render_stateful_widget(view, pane_area, &mut state);
    app.pointer
        .highlight(&mut app.pane, pane_area, frame.buffer_mut());
    app.pointer.set_area(pane_area);
    app.cursor = state.cursor();
    if let Some(position) = app.cursor {
        frame.set_cursor_position(position);
    }
```

In `crates/avandar-tui-pty/examples/pane_lab/draw.rs`, replace:

```rust
        "q quit, r restart, s start, k end, d drop, w writes, t text, ! panic"
```

with:

```rust
        "q quit, r restart, s start, k end, d drop, w writes, t text, m mouse, c copy, f focus"
```

Create `crates/avandar-tui-pty/examples/pane_lab/measure.rs`:

```rust
//! What the terminal itself says about a frame, for terminals whose screen a
//! test cannot read.

use std::io::{self, Write};

use avandar_tui_widgets::style::cell_width;
use crossterm::{
    cursor::{self, MoveTo},
    queue,
    style::Print,
};
use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
};
use serde_json::{Value, json};

/// A child prints it beside a character whose cells a test wants to know.
const MARK: &str = "|";

/// The record of a frame: where the cursor should be and where it is, and the
/// same for every mark. The marks' rows are printed again, one after another, so
/// the whole screen has to be drawn afterwards.
pub fn measure(
    frame: &Buffer,
    wanted_cursor: Option<Position>,
    terminal: &mut impl Write,
) -> io::Result<Value> {
    let found_cursor = cursor::position()?;
    let mut rows = Vec::new();
    for row in frame.area.rows() {
        if let Some(measured) = measure_row(frame, row, terminal)? {
            rows.push(measured);
        }
    }
    Ok(json!({
        "kind": "terminal",
        "wanted_cursor": wanted_cursor.map(|position| [position.x, position.y]),
        "found_cursor": [found_cursor.0, found_cursor.1],
        "rows": rows,
    }))
}

/// The columns of the marks in one row, as drawn and as the terminal counts
/// them. `None` without a mark.
fn measure_row(frame: &Buffer, row: Rect, terminal: &mut impl Write) -> io::Result<Option<Value>> {
    let cells = list_characters(frame, row);
    if !cells.iter().any(|(_, character)| *character == MARK) {
        return Ok(None);
    }
    let text: String = cells.iter().map(|(_, character)| *character).collect();
    let (mut drawn, mut found) = (Vec::new(), Vec::new());
    queue!(terminal, MoveTo(row.x, row.y))?;
    for (column, character) in cells {
        queue!(terminal, Print(character))?;
        if character == MARK {
            terminal.flush()?;
            drawn.push(column);
            // The cursor is behind the mark.
            found.push(cursor::position()?.0.saturating_sub(1));
        }
    }
    let text = text.trim_end();
    Ok(Some(
        json!({"text": text, "drawn_columns": drawn, "found_columns": found}),
    ))
}

/// What is printed for a row: each character and its column, without the cells
/// a wide one covers.
fn list_characters(frame: &Buffer, row: Rect) -> Vec<(u16, &str)> {
    let mut characters = Vec::new();
    let mut column = row.x;
    while column < row.right() {
        let character = frame[(column, row.y)].symbol();
        characters.push((column, character));
        column += u16::try_from(cell_width(character)).unwrap_or(1).max(1);
    }
    characters
}
```

Create `crates/avandar-tui-pty/examples/pane_lab/pointer.rs`:

```rust
//! The mouse in the pane: what it selects, and what goes on to the child.

use std::time::Instant;

use avandar_tui_pty::{Pane, PaneSurface};
use crossterm::event::Event;
use ratatui::{buffer::Buffer, layout::Rect};
use ratatui_mouse::{
    ContentPoint, ContentRange, DEFAULT_HIGHLIGHT_STYLE, HighlightRects, HitAreas, MouseController,
    MouseReport, MouseSettings, MouseTracking, SelectableSurface, SurfaceSet,
};

/// The surfaces of a lab whose only target is its pane.
struct OnePane<'a>(PaneSurface<'a>);

impl SurfaceSet<()> for OnePane<'_> {
    fn surface_mut(&mut self, _target: &()) -> Option<&mut dyn SelectableSurface> {
        Some(&mut self.0)
    }
}

/// The mouse of the lab.
pub struct Pointer {
    controller: MouseController<()>,
    areas: HitAreas<()>,
    /// Whether the child never gets the mouse, whatever it asks for.
    pub is_selection_only: bool,
}

impl Pointer {
    pub fn new() -> Self {
        Self {
            controller: MouseController::new(MouseSettings::default()),
            areas: HitAreas::new(),
            is_selection_only: false,
        }
    }

    /// Where the pane was drawn.
    pub fn set_area(&mut self, area: Rect) {
        self.areas.clear();
        self.areas.push(area, ());
    }

    fn surfaces<'a>(&self, pane: &'a mut Pane) -> OnePane<'a> {
        let surface = pane.surface();
        OnePane(if self.is_selection_only {
            surface.selection_only()
        } else {
            surface
        })
    }

    pub fn handle_event(&mut self, event: &Event, pane: &mut Pane) -> MouseReport<()> {
        let mut surfaces = self.surfaces(pane);
        self.controller
            .handle_event(event, Instant::now(), &self.areas, &mut surfaces)
    }

    /// Scrolls while a drag is held at an edge. `true` when the lab has to draw.
    pub fn tick(&mut self, pane: &mut Pane) -> bool {
        let mut surfaces = self.surfaces(pane);
        self.controller
            .tick(Instant::now(), &self.areas, &mut surfaces)
            .is_redraw_due
    }

    /// What the child gets of the mouse. `None` when it gets nothing.
    pub fn tracking(&self, pane: &mut Pane) -> Option<MouseTracking> {
        let request = self.surfaces(pane).0.pane_request()?;
        (request.tracking != MouseTracking::Off).then_some(request.tracking)
    }

    /// Drops a gesture that was meant for the child before this one.
    pub fn forget_child(&mut self) {
        self.controller.forget_target(&());
    }

    /// Shows the selection in a drawn pane.
    pub fn highlight(&self, pane: &mut Pane, area: Rect, buffer: &mut Buffer) {
        if let Some(selection) = self.controller.selection() {
            HighlightRects::from_range(selection.range(), pane.surface().origin(), area)
                .render(buffer, DEFAULT_HIGHLIGHT_STYLE);
        }
    }
}

/// Copies every row the pane shows, whatever is selected.
pub fn copy_visible_rows(pane: &mut Pane) -> String {
    let num_rows = pane.size().height;
    let mut surface = pane.surface();
    let start = surface.origin();
    let end = ContentPoint {
        line: start.line + i64::from(num_rows) - 1,
        column: u32::MAX,
    };
    surface.text(ContentRange::new(start, end))
}
```

In `crates/avandar-tui-pty/examples/pane_lab/records.rs`, replace:

```rust
use crossterm::event::Event;
```

with:

```rust
use crossterm::event::Event;
use ratatui_mouse::MouseTracking;
```

In `crates/avandar-tui-pty/examples/pane_lab/records.rs`, replace:

```rust
pub fn from_modes(modes: PaneModes) -> Value {
```

with:

```rust
/// `tracking` is what the mouse does for it, and `None` when it selects.
pub fn from_modes(modes: PaneModes, tracking: Option<MouseTracking>) -> Value {
```

In `crates/avandar-tui-pty/examples/pane_lab/records.rs`, replace:

```rust
        "is_bracketed_paste": modes.is_bracketed_paste,
```

with:

```rust
        "is_bracketed_paste": modes.is_bracketed_paste,
        "mouse_tracking": tracking.map(|tracking| format!("{tracking:?}")),
```

In `crates/avandar-tui-pty/examples/pane_lab/records.rs`, replace:

```rust
        Event::Paste(text) => json!({"kind": "paste", "text": text}),
```

with:

```rust
        Event::Paste(text) => json!({"kind": "paste", "text": text}),
        Event::Mouse(mouse) => json!({
            "kind": "mouse",
            "mouse_kind": format!("{:?}", mouse.kind),
            "column": mouse.column,
            "row": mouse.row,
        }),
```

- [ ] **Step 4: Write the scenarios**

P18 needs lines that end in the right column of a window whose size only the
child knows. So the first child reports its size, the file it printed is written
again, and `r` starts a second one that prints it.

In `rig/xterm/src/labs/pane_lab.mjs`, replace:

```js

import {
```

with:

```js

import { runCopies, runCursor, runMarks, runScrolling } from './pane_lab/drawing.mjs';
import {
```

In `rig/xterm/src/labs/pane_lab.mjs`, replace:

```js
import { runDrop, runEnds, runLeftBehind, runRestart } from './pane_lab/life.mjs';
```

with:

```js
import { runDrop, runEnds, runLeftBehind, runRestart } from './pane_lab/life.mjs';
import { runForwarding, runSelecting } from './pane_lab/pointer.mjs';
```

In `rig/xterm/src/labs/pane_lab.mjs`, replace:

```js
  features: [],
  summary: 'A child in a pane: input, queries, sizes, writes and cleanup',
```

with:

```js
  features: ['mouse'],
  summary: 'A child in a pane: input, queries, sizes, drawing, the mouse and cleanup',
```

In `rig/xterm/src/labs/pane_lab.mjs`, replace:

```js
    p13: createScenario('Command scripts keep every argument', runScripts, { platforms: ['windows'] }),
```

with:

```js
    p13: createScenario('Command scripts keep every argument', runScripts, { platforms: ['windows'] }),
    p14: createScenario('Characters that terminals disagree on stay in their cells', runMarks, { tmux: EVERY_TMUX }),
    p15: createScenario('The cursor is where the child has it, or off', runCursor, { tmux: EVERY_TMUX }),
    p16: createScenario('The mouse for a child that asked', runForwarding, { tmux: EVERY_TMUX }),
    p17: createScenario('A drag selects', runSelecting, { tmux: EVERY_TMUX }),
    p18: createScenario('A family is copied as it was printed', runCopies, { tmux: EVERY_TMUX }),
    p19: createScenario('A scrolled view stays while output goes on', runScrolling, { tmux: EVERY_TMUX }),
```

In `rig/xterm/src/labs/pane_lab/session.mjs`, replace:

```js

  /** Waits until a row of the lab's screen satisfies `isMatch`, and returns all rows. */
```

with:

```js

  /** Gives the lab a command whose answer is a record of `kind`, and returns that record. */
  async ask(keyName, kind) {
    const findAnswers = (records) => records.filter((record) => record.kind === kind);
    const numAnswers = findAnswers(this.records()).length;
    await this.command(keyName);
    return this.waitForLab((records) => findAnswers(records)[numAnswers], `the '${kind}' record`);
  }

  /** Waits until a row of the lab's screen satisfies `isMatch`, and returns all rows. */
```

In `rig/xterm/src/labs/pane_lab/writes.mjs`, replace:

```js
async function withWritesFile(writes, run) {
```

with:

```js
export async function withWritesFile(writes, run) {
```

Create `rig/xterm/src/labs/pane_lab/printed.mjs`:

```js
/** What a child of the pane lab prints, and what must become of it, in every terminal. */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const FAMILY = '👨\u200d👩\u200d👧';

/** Characters whose cells terminals count differently, and what the pane shows in those cells. */
export const CHARACTERS = Object.freeze([
  [FAMILY, '👨    '],
  ['👩\u200d💻', '👩  '],
  ['👍🏽', '👍  '],
  ['中', '中'],
  // A letter and its accent are drawn as the one character they are.
  ['e\u0301', '\u00e9'],
  ['🇺🇸', '🇺🇸'],
]);

/** The console of Windows gives a flag more cells than others do, so it is left out there. */
const CONSOLE_CHARACTERS = Object.freeze(CHARACTERS.slice(0, -1));

function listCharacters(hasConsole) {
  return hasConsole ? CONSOLE_CHARACTERS : CHARACTERS;
}

/** Returns each character on a row of its own, between two marks. */
export function createMarkedText({ hasConsole = false } = {}) {
  return listCharacters(hasConsole).map(([character]) => `|${character}|`).join('\r\n');
}

/**
 * Checks the lab's record of what the terminal answered. Every mark must be in
 * the column the pane has it in. A console prints the characters again by its
 * own counting, so there only the first person of a family is known.
 */
export function checkMarks({ rows }, { hasConsole = false } = {}) {
  const characters = listCharacters(hasConsole);
  assert.equal(rows.length, characters.length, 'one row for each character');
  rows.forEach((row, index) => {
    const shown = characters[index][1];
    assert.equal(row.drawn_columns.length, 2, `both marks around ${shown}`);
    assert.deepEqual(row.found_columns, row.drawn_columns, `the columns of the marks around ${shown}`);
    if (hasConsole) assert.ok(row.text.startsWith(`|${shown.trimEnd()}`), `'${row.text}' shows ${shown}`);
    else assert.equal(row.text, `|${shown}|`);
  });
}

/** The cursor of the child, behind the last line it printed. */
export const CURSOR_COLUMN = 6;

/** Returns `count` numbered lines. The last one ends before the cursor. */
export function createNumberedText(count) {
  const lines = Array.from({ length: count - 1 }, (_, index) => `line ${index + 1}`);
  return [...lines, '  here'].join('\r\n');
}

/** Checks that the terminal's cursor is where the child has it: `row` counts from the pane's top. */
export function checkCursor(record, row) {
  // The status line is above the pane.
  assert.deepEqual(record.wanted_cursor, [CURSOR_COLUMN, row + 1], 'where the pane wants the cursor');
  assert.deepEqual(record.found_cursor, record.wanted_cursor, 'where the terminal has the cursor');
}

/** Checks that the pane wants no cursor. */
export function checkNoCursor(record, description) {
  assert.equal(record.wanted_cursor, null, `no cursor ${description}`);
}

/** Returns lines with a family in a row, broken inside it, and broken before it. */
export function createFamilyLines(columns) {
  return [`a${FAMILY}b`, `${'c'.repeat(columns - 3)}${FAMILY}d`, `${'e'.repeat(columns - 1)}${FAMILY}f`];
}

/** Checks that each line comes back as the child printed it. */
export function checkCopiedLines(copiedText, lines) {
  const copiedLines = copiedText.split('\n');
  for (const line of lines) {
    assert.ok(copiedLines.includes(line), `${JSON.stringify(line)} is not a line of ${JSON.stringify(copiedText)}`);
  }
}

/** Runs `run(printed)` with a file for `--print`, which `printed.write(text)` fills. */
export async function withPrintedFile(run) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'tuikit-print-'));
  const printed = { path: path.join(directory, 'printed.txt'), write: (text) => fs.writeFileSync(printed.path, text) };
  try {
    return await run(printed);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}
```

Create `rig/xterm/src/labs/pane_lab/drawing.mjs`:

```js
/** P14, P15, P18 and P19: what the pane shows, where its cursor is, and what a copy gives. */

import assert from 'node:assert/strict';

import { readScreenRows } from '../support/screen_rows.mjs';
import { toHex, joinHex } from './expected.mjs';
import {
  checkCopiedLines, checkCursor, checkMarks, checkNoCursor, createFamilyLines, createMarkedText, createNumberedText,
  withPrintedFile,
} from './printed.mjs';
import { IS_WINDOWS, withPaneLab } from './session.mjs';
import { withWritesFile } from './writes.mjs';

const PRINTED_LINES = 60;
const HIDDEN_CURSOR = '\x1b[?25l';

/** Runs the lab with a child that prints `text`, and waits until the lab has it. */
function withPrintingLab(runtime, { label, labArgs = [], childArgs = [] }, text, run) {
  return withPrintedFile((printed) => {
    printed.write(text);
    const options = ['--print', printed.path, ...childArgs];
    return withPaneLab(runtime, { label, labArgs, childArgs: options }, async (lab) => {
      await lab.waitForChildReady();
      return run(lab, printed);
    });
  });
}

/** Waits until a copy of the visible rows satisfies `isMatch`, and returns it. */
async function waitForCopy(lab, isMatch, description) {
  const deadline = Date.now() + lab.context.timeoutMs;
  for (;;) {
    const { text } = await lab.ask('c', 'copy');
    if (isMatch(text)) return text;
    assert.ok(Date.now() < deadline, `${description} never appeared in:\n${text}`);
  }
}

/** Waits until the terminal shows its cursor, or shows none. */
async function waitForCursor(lab, isShown) {
  const { bridge, timeoutMs } = lab.context;
  const deadline = Date.now() + timeoutMs;
  while ((await bridge.getTerminalState(timeoutMs)).isCursorHidden === isShown) {
    assert.ok(Date.now() < deadline, `the terminal must ${isShown ? 'show' : 'hide'} its cursor`);
  }
}

/** P14: every mark is in its column, and a family shows as its first person. */
export function runMarks(runtime) {
  const options = { hasConsole: IS_WINDOWS };
  return withPrintingLab(runtime, { label: 'p14' }, createMarkedText(options), async (lab) => {
    const lastRow = await lab.waitForRows((row) => /^\|.*\|$/.test(row), 'the marks');
    const measured = await lab.ask('p', 'terminal');
    checkMarks(measured, options);
    const rows = await lab.waitForRows((row) => row.startsWith('|👨'), 'the first person of the family');
    if (!IS_WINDOWS) assert.ok(rows.includes('|👨    |'), `the blanks behind the first person:\n${rows.join('\n')}`);
    return { measured, lastRow, shutdown: await lab.quit() };
  });
}

/** P15: the terminal's cursor is where the child has it, or off. */
export async function runCursor(runtime) {
  const shown = await withPrintingLab(runtime, { label: 'p15' }, createNumberedText(PRINTED_LINES), async (lab) => {
    await waitForCopy(lab, (text) => text.endsWith('  here'), 'the last line');
    const { rows } = await lab.waitForChild(
      (records) => records.find((record) => record.kind === 'size'), 'the size of the pane');
    const checkShown = async () => {
      checkCursor(await lab.ask('p', 'terminal'), rows - 1);
      await waitForCursor(lab, true);
    };
    const checkHidden = async (description) => {
      checkNoCursor(await lab.ask('p', 'terminal'), description);
      await waitForCursor(lab, false);
    };
    await checkShown();
    await lab.command('f');
    await checkHidden('without the focus');
    await lab.command('f');
    await checkShown();
    await lab.ask('PageUp', 'scroll');
    await checkHidden('in the rows above');
    await lab.ask('End', 'scroll');
    await checkShown();
    return { shutdown: await lab.quit() };
  });
  const text = createNumberedText(2) + HIDDEN_CURSOR;
  const hidden = await withPrintingLab(runtime, { label: 'p15-hidden' }, text, async (lab) => {
    await waitForCopy(lab, (copied) => copied.endsWith('  here'), 'the last line');
    checkNoCursor(await lab.ask('p', 'terminal'), 'when the child hides it');
    await waitForCursor(lab, false);
    return { shutdown: await lab.quit() };
  });
  return { scenario: 'p15', shown, hidden };
}

/** P18: a family is copied as it was printed, in a row and across two. */
export function runCopies(runtime) {
  return withPrintingLab(runtime, { label: 'p18' }, 'first', async (lab, printed) => {
    const { columns } = await lab.waitForChild(
      (records) => records.find((record) => record.kind === 'size'), 'the size of the pane');
    const lines = createFamilyLines(columns);
    printed.write([...lines, 'last'].join('\r\n'));
    await lab.command('r');
    await lab.waitForChildReady(2);
    const text = await waitForCopy(lab, (copied) => copied.endsWith('last'), 'the last line');
    checkCopiedLines(text, lines);
    return { lines, shutdown: await lab.quit() };
  });
}

/** P19: page keys move the view, output does not, and typing returns it. */
export function runScrolling(runtime) {
  const writes = Array.from({ length: 5 }, () => [100, 'x']);
  return withWritesFile(writes, (writesPath) => withPrintingLab(
    runtime,
    { label: 'p19', labArgs: ['--writes', writesPath], childArgs: ['--modes', 'bracketed-paste'] },
    createNumberedText(PRINTED_LINES),
    async (lab) => {
      await waitForCopy(lab, (text) => text.endsWith('  here'), 'the last line');
      const scrolled = await lab.ask('PageUp', 'scroll');
      assert.ok(scrolled.rows_above_end > 0, 'the page key must move the view');
      const { text: textBefore } = await lab.ask('c', 'copy');
      const isFirstRow = (row) => row.trimEnd() === textBefore.split('\n')[0];
      const rowsBefore = await lab.waitForRows(isFirstRow, 'the rows above');
      await lab.command('w');
      await lab.waitForLab((records) => records.find((record) => record.kind === 'result'), 'the end of the writes');
      const typed = toHex('x'.repeat(writes.length));
      await lab.waitForChild((records) => joinHex(records, 'read') === typed || null, 'every write');
      const { text: textAfter } = await lab.ask('c', 'copy');
      assert.equal(textAfter, textBefore, 'output must not move the view');
      assert.deepEqual((await readScreenRows(lab.context)).slice(1), rowsBefore.slice(1), 'the screen must stay as well');
      await lab.press('k');
      const liveText = await waitForCopy(lab, (text) => text.includes('read 6b'), 'the answer to the key');
      return { rowsAboveEnd: scrolled.rows_above_end, liveText, shutdown: await lab.quit() };
    },
  ));
}
```

Create `rig/xterm/src/labs/pane_lab/pointer.mjs`:

```js
/** P16 and P17: the mouse for a child that asked for it, and for one that did not. */

import assert from 'node:assert/strict';

import { clickCell, dragAcrossCells, wheelAtCell } from '../../cell_coords.mjs';
import { joinHex, toHex } from './expected.mjs';
import { withPaneLab } from './session.mjs';

// One notch: a smaller wheel movement is no report of xterm.js.
const WHEEL_NOTCH_PX = 100;

/** What the child gets, counted from 1 in the pane, for the gestures of P16. */
export const FORWARDED_BYTES = [
  '\x1b[<0;5;3M\x1b[<0;5;3m',
  '\x1b[<0;3;2M\x1b[<32;7;4M\x1b[<0;7;4m',
  '\x1b[<65;11;6M',
].join('');

/** The row of the screen that shows a row of the pane, below the status line. */
const toScreenRow = (row) => row + 1;

function waitForTracking(lab, tracking) {
  return lab.waitForLab((records) => {
    const latest = records.findLast((record) => record.kind === 'modes');
    return (latest?.mouse_tracking ?? null) === tracking || null;
  }, `${tracking ?? 'no'} mouse tracking for the child`);
}

function waitForBytes(lab, text) {
  const expectedHex = toHex(text);
  return lab.waitForChild((records) => joinHex(records, 'read') === expectedHex || null, `bytes ${expectedHex}`);
}

/** P16: a click, a drag and the wheel arrive at the child's own cells. */
export function runForwarding(runtime) {
  return withPaneLab(runtime, { label: 'p16', childArgs: ['--modes', 'mouse'] }, async (lab) => {
    await lab.waitForChildReady();
    await waitForTracking(lab, 'ButtonMotion');
    const { bridge, timeoutMs } = lab.context;
    const state = await bridge.getTerminalState(timeoutMs);
    await clickCell(bridge.page, state, 4, toScreenRow(2));
    await dragAcrossCells(
      bridge.page, state, { column: 2, row: toScreenRow(1) }, { column: 6, row: toScreenRow(3) }, { steps: 1 });
    await wheelAtCell(bridge.page, state, 10, toScreenRow(5), 0, WHEEL_NOTCH_PX);
    await waitForBytes(lab, FORWARDED_BYTES);
    return { shutdown: await lab.quit() };
  });
}

/** Drags over the last word of a line of the lab, and types a key behind it. */
async function selectAndType(lab) {
  await lab.command('t');
  const isLabLine = (row) => row.startsWith('a line of the lab');
  const screenRow = (await lab.waitForRows(isLabLine, 'the line of the lab')).findIndex(isLabLine);
  const { bridge, timeoutMs } = lab.context;
  const state = await bridge.getTerminalState(timeoutMs);
  await dragAcrossCells(
    bridge.page, state, { column: 2, row: screenRow }, { column: 5, row: screenRow }, { steps: 1 });
  const selection = await lab.waitForLab(
    (records) => records.find((record) => record.kind === 'selection'), 'a selection');
  assert.equal(selection.text, 'line');
  await lab.press('k');
  await waitForBytes(lab, 'k');
  assert.deepEqual(lab.records().filter((record) => record.kind === 'forward'), []);
}

/** P17: a drag selects when the child did not ask for the mouse, and when the lab keeps it. */
export async function runSelecting(runtime) {
  const unasked = await withPaneLab(
    runtime, { label: 'p17', childArgs: ['--modes', 'bracketed-paste'] }, async (lab) => {
      await lab.waitForChildReady();
      await selectAndType(lab);
      return { shutdown: await lab.quit() };
    });
  const kept = await withPaneLab(runtime, { label: 'p17-kept', childArgs: ['--modes', 'mouse'] }, async (lab) => {
    await lab.waitForChildReady();
    await waitForTracking(lab, 'ButtonMotion');
    await lab.command('m');
    await waitForTracking(lab, null);
    await selectAndType(lab);
    return { shutdown: await lab.quit() };
  });
  return { scenario: 'p17', unasked, kept };
}
```

In `rig/orca/labs/pane_lab.mjs`, replace:

```js

import { runEnds, runKeys, runMarkedPaste, runPasteAfterWait } from './pane_lab/scenarios.mjs';
```

with:

```js

import { runCopies, runCursor, runMarks } from './pane_lab/drawing.mjs';
import { runEnds, runKeys, runMarkedPaste, runPasteAfterWait } from './pane_lab/scenarios.mjs';
```

In `rig/orca/labs/pane_lab.mjs`, replace:

```js
  summary: 'Keys, pastes and cleanup of a child in a pane',
```

with:

```js
  summary: 'Keys, pastes, drawing and cleanup of a child in a pane',
```

In `rig/orca/labs/pane_lab.mjs`, replace:

```js
    p10: createScenario('Quitting and a panic leave nothing behind', runEnds),
```

with:

```js
    p10: createScenario('Quitting and a panic leave nothing behind', runEnds),
    p14: createScenario('Characters that terminals disagree on stay in their cells', runMarks),
    p15: createScenario('The cursor is where the child has it, or off', runCursor),
    p18: createScenario('A family is copied as it was printed', runCopies),
```

In `rig/orca/labs/pane_lab/scenarios.mjs`, replace:

```js
const COMMAND_KEY = '\x1d';
```

with:

```js
export const COMMAND_KEY = '\x1d';
```

In `rig/orca/labs/pane_lab/scenarios.mjs`, replace:

```js
function withPaneLab(runtime, { labArgs = [], childArgs = [] }, run) {
```

with:

```js
export function withPaneLab(runtime, { labArgs = [], childArgs = [] }, run) {
```

In `rig/orca/labs/pane_lab/scenarios.mjs`, replace:

```js
async function quit(session) {
```

with:

```js
/** Ends the child and the lab, and checks both. */
export async function quit(session) {
```

Create `rig/orca/labs/pane_lab/drawing.mjs`:

```js
/** P14, P15 and P18 of the pane lab in one unfocused Orca terminal each. */

import assert from 'node:assert/strict';

import {
  checkCopiedLines, checkCursor, checkMarks, checkNoCursor, createFamilyLines, createMarkedText, createNumberedText,
  withPrintedFile,
} from '../../../xterm/src/labs/pane_lab/printed.mjs';
import { COMMAND_KEY, quit, withPaneLab } from './scenarios.mjs';

const PRINTED_LINES = 60;
const HIDDEN_CURSOR = '\x1b[?25l';
const PAGE_UP = '\x1b[5~';
const END = '\x1b[F';

/** Runs the lab with a child that prints `text`. */
function withPrintingLab(runtime, text, run) {
  return withPrintedFile((printed) => {
    printed.write(text);
    return withPaneLab(runtime, { childArgs: ['--print', printed.path] }, async (session, waitForChild) => {
      const evidence = await run(session, waitForChild, printed);
      await quit(session);
      return evidence;
    });
  });
}

/** Gives the lab a command whose answer is a record of `kind`, and returns that record. */
async function ask(session, key, kind) {
  const findAnswers = (records) => records.filter((record) => record.kind === kind);
  const numAnswers = findAnswers(session.readRecords()).length;
  await session.send(`${COMMAND_KEY}${key}`);
  return session.waitForRecords((records) => findAnswers(records)[numAnswers], `the '${kind}' record`);
}

/** Waits until a copy of the visible rows ends in `ending`, and returns it. */
async function waitForCopy(session, timeoutMs, ending) {
  const deadline = Date.now() + timeoutMs;
  for (;;) {
    const { text } = await ask(session, 'c', 'copy');
    if (text.endsWith(ending)) return text;
    assert.ok(Date.now() < deadline, `'${ending}' never came last in:\n${text}`);
  }
}

function findSize(waitForChild) {
  return waitForChild((records) => records.find((record) => record.kind === 'size'), 'the size of the pane');
}

/** P14: every mark is in its column, and a family shows as its first person. */
export function runMarks(runtime) {
  return withPrintingLab(runtime, createMarkedText(), async (session) => {
    await waitForCopy(session, runtime.timeoutMs, '🇺🇸|');
    const measured = await ask(session, 'p', 'terminal');
    checkMarks(measured);
    return { scenario: 'p14', measured };
  });
}

/** P15: the terminal's cursor is where the child has it, and nowhere when it should be off. */
export async function runCursor(runtime) {
  await withPrintingLab(runtime, createNumberedText(PRINTED_LINES), async (session, waitForChild) => {
    await waitForCopy(session, runtime.timeoutMs, '  here');
    const { rows } = await findSize(waitForChild);
    checkCursor(await ask(session, 'p', 'terminal'), rows - 1);
    await session.send(`${COMMAND_KEY}f`);
    checkNoCursor(await ask(session, 'p', 'terminal'), 'without the focus');
    await session.send(`${COMMAND_KEY}f`);
    checkCursor(await ask(session, 'p', 'terminal'), rows - 1);
    await ask(session, PAGE_UP, 'scroll');
    checkNoCursor(await ask(session, 'p', 'terminal'), 'in the rows above');
    await ask(session, END, 'scroll');
    checkCursor(await ask(session, 'p', 'terminal'), rows - 1);
  });
  await withPrintingLab(runtime, createNumberedText(2) + HIDDEN_CURSOR, async (session) => {
    await waitForCopy(session, runtime.timeoutMs, '  here');
    checkNoCursor(await ask(session, 'p', 'terminal'), 'when the child hides it');
  });
  return { scenario: 'p15' };
}

/** P18: a family is copied as it was printed, in a row and across two. */
export function runCopies(runtime) {
  return withPrintingLab(runtime, 'first', async (session, waitForChild, printed) => {
    const { columns } = await findSize(waitForChild);
    const lines = createFamilyLines(columns);
    printed.write([...lines, 'last'].join('\r\n'));
    await session.send(`${COMMAND_KEY}r`);
    checkCopiedLines(await waitForCopy(session, runtime.timeoutMs, 'last'), lines);
    return { scenario: 'p18', lines };
  });
}
```

In `rig/iterm2/driver/labs/pane_lab.py`, replace:

```python
"""The pane laboratory in iTerm2: keys, pastes, sizes and cleanup of a child in a pane."""
```

with:

```python
"""The pane laboratory in iTerm2: input, sizes, drawing, the mouse and cleanup of a child in a pane."""
```

In `rig/iterm2/driver/labs/pane_lab.py`, before:

```python
from driver.labs.support.guest_connections import GuestConnections, open_guest_connections
```

add:

```python
from driver.labs.pane_scenarios import (
    create_view_scenarios,
)
```

In `rig/iterm2/driver/labs/pane_lab.py`, replace:

```python
    "p10": run_ends,
```

with:

```python
    "p10": run_ends,
    **create_view_scenarios(open_pane_lab),
```

Create `rig/iterm2/driver/labs/pane_scenarios/__init__.py`:

```python
"""P14 to P19 of the pane laboratory: what it draws, its cursor, the mouse and copies."""

from __future__ import annotations

from collections.abc import Callable
from functools import wraps

from driver.labs.pane_scenarios.drawing import run_copies, run_cursor, run_marks, run_scrolling
from driver.labs.pane_scenarios.pointer import run_forwarding, run_selecting
from driver.labs.pane_scenarios.steps import OpenLab
from driver.scenarios.runtime_context import ScenarioRuntimeContext

Scenario = Callable[[ScenarioRuntimeContext], dict[str, object]]


def create_view_scenarios(open_lab: OpenLab) -> dict[str, Scenario]:
    """Returns the scenarios by name, each opening the laboratory with `open_lab`."""

    def _bind(run: Callable[[ScenarioRuntimeContext, OpenLab], dict[str, object]]) -> Scenario:
        @wraps(run)
        def _run_bound(context: ScenarioRuntimeContext) -> dict[str, object]:
            return run(context, open_lab)

        return _run_bound

    return {
        "p14": _bind(run_marks),
        "p15": _bind(run_cursor),
        "p16": _bind(run_forwarding),
        "p17": _bind(run_selecting),
        "p18": _bind(run_copies),
        "p19": _bind(run_scrolling),
    }
```

Create `rig/iterm2/driver/labs/pane_scenarios/steps.py`:

```python
"""What the scenarios do with a running pane laboratory, and files for its child."""

from __future__ import annotations

from collections.abc import Callable, Sequence
from contextlib import AbstractContextManager
from typing import Protocol

from driver.cli_args import DriverRuntimeError
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.tart_vm import GUEST_SHARED_ROOT
from driver.vnc_input import WindowGeometry, build_chord_tokens

Record = dict[str, object]

COMMAND_KEY = build_chord_tokens("]", ("ctrl",))


class PaneLab(Protocol):
    """What these scenarios use of a running laboratory."""

    geometry: WindowGeometry

    def lab_records(self) -> list[Record]:
        """Every record of the laboratory."""

    def child_records(self) -> list[Record]:
        """Every record of its first child."""

    def wait_for(self, condition: Callable[[], object], description: str) -> object:
        """Waits until `condition` returns something."""

    def send_key(self, tokens: Sequence[str]) -> None:
        """Presses keys."""

    def quit(self) -> dict[str, object]:
        """Ends the laboratory."""


OpenLab = Callable[[ScenarioRuntimeContext, str, Sequence[str]], AbstractContextManager[PaneLab]]


def require(is_met: bool, message: str) -> None:
    """Raises a driver error with `message` when a requirement is not met."""
    if not is_met:
        raise DriverRuntimeError(message, "Read the logs that RIG_ITERM2_LOG_DIR keeps.")


def write_guest_file(context: ScenarioRuntimeContext, name: str, text: str) -> str:
    """Puts `text` where a program in the guest can read it, and returns its path there."""
    (context.vm.shared_dir / name).write_bytes(text.encode())
    return f"{GUEST_SHARED_ROOT}/{name}"


def select_records(records: Sequence[Record], kind: str) -> list[Record]:
    """Returns every record of `kind`."""
    return [record for record in records if record.get("kind") == kind]


def command(lab: PaneLab, key_name: str) -> None:
    """Gives the laboratory one of its own commands."""
    lab.send_key([*COMMAND_KEY, "key", key_name])


def ask(lab: PaneLab, key_name: str, kind: str) -> Record:
    """Gives a command whose answer is a record of `kind`, and returns that record."""
    num_answers = len(select_records(lab.lab_records(), kind))
    command(lab, key_name)

    def _find_answer() -> Record | None:
        answers = select_records(lab.lab_records(), kind)
        return answers[num_answers] if len(answers) > num_answers else None

    answer = lab.wait_for(_find_answer, f"the {kind!r} record")
    assert isinstance(answer, dict)
    return answer


def wait_for_copy(lab: PaneLab, is_match: Callable[[str], bool], description: str) -> str:
    """Copies the visible rows until they satisfy `is_match`, and returns them."""

    def _copy() -> str | None:
        text = str(ask(lab, "c", "copy")["text"])
        return text if is_match(text) else None

    return str(lab.wait_for(_copy, description))


def join_read_bytes(lab: PaneLab) -> bytes:
    """Joins the bytes that reached the child, in whatever pieces."""
    return bytes.fromhex("".join(str(record["hex"]) for record in select_records(lab.child_records(), "read")))
```

Create `rig/iterm2/driver/labs/pane_scenarios/drawing.py`:

```python
"""P14, P15, P18 and P19: what the pane shows, where its cursor is, and what a copy gives."""

from __future__ import annotations

from collections.abc import Sequence
import json

from driver.labs.pane_scenarios.steps import (
    OpenLab,
    PaneLab,
    Record,
    ask,
    command,
    join_read_bytes,
    require,
    select_records,
    wait_for_copy,
    write_guest_file,
)
from driver.scenarios.runtime_context import ScenarioRuntimeContext

FAMILY = "👨\u200d👩\u200d👧"
# What the child prints between two marks, and what the pane shows in those cells.
CHARACTERS = (
    (FAMILY, "👨    "),
    ("👩\u200d💻", "👩  "),
    ("👍🏽", "👍  "),
    ("中", "中"),
    ("e\u0301", "\u00e9"),
    ("🇺🇸", "🇺🇸"),
)
CURSOR_COLUMN = 6
PRINTED_LINES = 60
HIDDEN_CURSOR = "\x1b[?25l"
WRITTEN_KEYS = 5
WRITE_SETTLE_MS = 400


def create_numbered_text(count: int) -> str:
    """Returns numbered lines, and one that ends before the cursor."""
    return "\r\n".join([*(f"line {number}" for number in range(1, count)), "  here"])


def create_family_lines(columns: int) -> list[str]:
    """Returns lines with a family in a row, broken inside it, and broken before it."""
    return [f"a{FAMILY}b", f"{'c' * (columns - 3)}{FAMILY}d", f"{'e' * (columns - 1)}{FAMILY}f"]


def check_marks(record: Record) -> None:
    """Fails unless every mark is where the pane has it, between the characters it should show."""
    rows = record["rows"]
    assert isinstance(rows, list)
    texts = [row["text"] for row in rows]
    require(texts == [f"|{shown}|" for _, shown in CHARACTERS], f"The pane shows {texts}.")
    for row in rows:
        require(row["found_columns"] == row["drawn_columns"], f"A mark is in another column: {row}.")


def check_cursor(record: Record, row: int) -> None:
    """Fails unless the terminal has its cursor in `row` of the pane, where the child has it."""
    # The status line is above the pane.
    wanted = [CURSOR_COLUMN, row + 1]
    require(record["wanted_cursor"] == wanted, f"The pane wants another cursor than {wanted}: {record}.")
    require(record["found_cursor"] == wanted, f"The terminal has another cursor than {wanted}: {record}.")


def check_no_cursor(record: Record) -> None:
    """Fails when the pane wants a cursor."""
    require(record["wanted_cursor"] is None, f"The pane still wants a cursor: {record}.")


def check_copied_lines(text: str, lines: Sequence[str]) -> None:
    """Fails unless each line comes back as the child printed it."""
    copied_lines = text.split("\n")
    for line in lines:
        require(line in copied_lines, f"{line!r} is no line of {text!r}.")


def _find_size(lab: PaneLab) -> tuple[int, int]:
    size = lab.wait_for(lambda: next(iter(select_records(lab.child_records(), "size")), None), "the size of the pane")
    assert isinstance(size, dict)
    return int(size["columns"]), int(size["rows"])


def _wait_for_last_line(lab: PaneLab) -> None:
    wait_for_copy(lab, lambda text: text.endswith("  here"), "the last line")


def run_marks(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """P14: every mark is in its column, and a family shows as its first person"""
    text = "\r\n".join(f"|{character}|" for character, _ in CHARACTERS)
    printed_path = write_guest_file(context, "p14.printed", text)
    with open_lab(context, "p14", ["--", "--print", printed_path]) as lab:
        wait_for_copy(lab, lambda copied: copied.endswith("🇺🇸|"), "the last mark")
        measured = ask(lab, "p", "terminal")
        check_marks(measured)
        return {"scenario": "p14", "measured": measured, **lab.quit()}


def run_cursor(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """P15: the terminal's cursor is where the child has it, and nowhere when it should be off"""
    printed_path = write_guest_file(context, "p15.printed", create_numbered_text(PRINTED_LINES))
    with open_lab(context, "p15", ["--", "--print", printed_path]) as lab:
        _wait_for_last_line(lab)
        last_row = _find_size(lab)[1] - 1
        check_cursor(ask(lab, "p", "terminal"), last_row)
        command(lab, "f")
        check_no_cursor(ask(lab, "p", "terminal"))
        command(lab, "f")
        check_cursor(ask(lab, "p", "terminal"), last_row)
        ask(lab, "pgup", "scroll")
        check_no_cursor(ask(lab, "p", "terminal"))
        ask(lab, "end", "scroll")
        check_cursor(ask(lab, "p", "terminal"), last_row)
        shown_outcome = lab.quit()
    printed_path = write_guest_file(context, "p15_hidden.printed", create_numbered_text(2) + HIDDEN_CURSOR)
    with open_lab(context, "p15_hidden", ["--", "--print", printed_path]) as lab:
        _wait_for_last_line(lab)
        check_no_cursor(ask(lab, "p", "terminal"))
        return {"scenario": "p15", "shown": shown_outcome, "hidden": lab.quit()}


def run_copies(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """P18: a family is copied as it was printed, in a row and across two"""
    printed_path = write_guest_file(context, "p18.printed", "first")
    with open_lab(context, "p18", ["--", "--print", printed_path]) as lab:
        lines = create_family_lines(_find_size(lab)[0])
        write_guest_file(context, "p18.printed", "\r\n".join([*lines, "last"]))
        command(lab, "r")
        text = wait_for_copy(lab, lambda copied: copied.endswith("last"), "the last line")
        check_copied_lines(text, lines)
        return {"scenario": "p18", "lines": lines, **lab.quit()}


def run_scrolling(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """P19: page keys move the view, output does not, and typing returns it"""
    printed_path = write_guest_file(context, "p19.printed", create_numbered_text(PRINTED_LINES))
    write = json.dumps({"settle_ms": WRITE_SETTLE_MS, "hex": b"x".hex()})
    writes_path = write_guest_file(context, "p19.writes", f"{write}\n" * WRITTEN_KEYS)
    arguments = ["--writes", writes_path, "--", "--print", printed_path, "--modes", "bracketed-paste"]
    with open_lab(context, "p19", arguments) as lab:
        _wait_for_last_line(lab)
        scrolled = ask(lab, "pgup", "scroll")
        require(scrolled["rows_above_end"] != 0, "The page key did not move the view.")
        text_before = ask(lab, "c", "copy")["text"]
        command(lab, "w")
        lab.wait_for(lambda: join_read_bytes(lab) == b"x" * WRITTEN_KEYS, "every write")
        text_after = ask(lab, "c", "copy")["text"]
        require(text_after == text_before, f"Output moved the view: {text_after!r}.")
        lab.send_key(["key", "k"])
        wait_for_copy(lab, lambda text: "read 6b" in text, "the answer to the key")
        return {"scenario": "p19", "rowsAboveEnd": scrolled["rows_above_end"], **lab.quit()}
```

Create `rig/iterm2/driver/labs/pane_scenarios/pointer.py`:

```python
"""P16 and P17: the mouse for a child that asked for it, and for one that did not."""

from __future__ import annotations

from collections.abc import Sequence
import re

from driver.labs.pane_scenarios.steps import (
    OpenLab,
    PaneLab,
    command,
    join_read_bytes,
    require,
    select_records,
    wait_for_copy,
)
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import (
    build_click_tokens,
    build_drag_tokens,
    build_wheel_tokens,
    cell_center_to_vnc_pixels,
)

LAB_LINE = "a line of the lab"
MOUSE_REPORT = re.compile(rb"\x1b\[<(\d+);(\d+);(\d+)([Mm])")
CLICKED, DRAG_START, DRAG_END, WHEELED = (4, 2), (2, 1), (6, 3), (10, 5)
# macOS may turn the wheel around, so either direction is right.
WHEEL_BUTTONS = (64, 65)

# A button, a column and a row of the pane, and whether it went down.
MouseReport = tuple[int, tuple[int, int], bool]


def parse_reports(received: bytes) -> list[MouseReport]:
    """Returns the mouse reports `received` consists of. Anything between them is an error."""
    require(MOUSE_REPORT.sub(b"", received) == b"", f"The child got more than the mouse: {received!r}.")
    return [
        (int(button), (int(column) - 1, int(row) - 1), final == b"M")
        for button, column, row, final in MOUSE_REPORT.findall(received)
    ]


def check_reports(reports: Sequence[MouseReport]) -> None:
    """Fails unless the child got a click, a drag and the wheel, each at its own cells."""
    expected_start = [(0, CLICKED, True), (0, CLICKED, False), (0, DRAG_START, True)]
    require(list(reports[:3]) == expected_start, f"A click and a press came as {reports}.")
    release = reports.index((0, DRAG_END, False)) if (0, DRAG_END, False) in reports else 0
    moves, wheels = reports[3:release], reports[release + 1:]
    require(bool(moves) and all(button == 32 for button, _, _ in moves), f"The drag came as {reports}.")
    is_wheel = all(button in WHEEL_BUTTONS and cell == WHEELED for button, cell, _ in wheels)
    require(bool(wheels) and is_wheel, f"The wheel came as {reports}.")


def _to_pixels(lab: PaneLab, cell: tuple[int, int]) -> tuple[int, int]:
    # The status line is above the pane.
    return cell_center_to_vnc_pixels(lab.geometry, cell[0], cell[1] + 1)


def _wait_for_tracking(lab: PaneLab, tracking: str | None) -> None:
    def _is_current() -> bool:
        modes = select_records(lab.lab_records(), "modes")
        return (modes[-1]["mouse_tracking"] if modes else None) == tracking

    lab.wait_for(_is_current, f"{tracking} mouse tracking for the child")


def run_forwarding(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """P16: a click, a drag and the wheel arrive at the child's own cells"""
    with open_lab(context, "p16", ["--", "--modes", "mouse"]) as lab:
        _wait_for_tracking(lab, "ButtonMotion")
        lab.send_key(build_click_tokens(*_to_pixels(lab, CLICKED)))
        lab.send_key(build_drag_tokens(_to_pixels(lab, DRAG_START), _to_pixels(lab, DRAG_END)))
        lab.send_key(build_wheel_tokens(*_to_pixels(lab, WHEELED), "down"))
        lab.wait_for(lambda: re.search(rb"\x1b\[<6[45];", join_read_bytes(lab)), "the wheel in the child")
        reports = parse_reports(join_read_bytes(lab))
        check_reports(reports)
        return {"scenario": "p16", "reports": reports, **lab.quit()}


def _select_and_type(lab: PaneLab) -> dict[str, object]:
    command(lab, "t")
    text = wait_for_copy(lab, lambda copied: LAB_LINE in copied, "the line of the laboratory")
    row = text.split("\n").index(LAB_LINE)
    lab.send_key(build_drag_tokens(_to_pixels(lab, (2, row)), _to_pixels(lab, (5, row))))
    selections = lab.wait_for(lambda: select_records(lab.lab_records(), "selection"), "a selection")
    assert isinstance(selections, list)
    require(selections[0]["text"] == "line", f"The drag selected {selections[0]}.")
    lab.send_key(["key", "k"])
    lab.wait_for(lambda: join_read_bytes(lab).endswith(b"k"), "the key in the child")
    require(join_read_bytes(lab) == b"k", f"The child got {join_read_bytes(lab)!r}.")
    return lab.quit()


def run_selecting(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """P17: a drag selects when the child did not ask for the mouse, and when the laboratory keeps it"""
    with open_lab(context, "p17", ["--", "--modes", "bracketed-paste"]) as lab:
        unasked = _select_and_type(lab)
    with open_lab(context, "p17_kept", ["--", "--modes", "mouse"]) as lab:
        _wait_for_tracking(lab, "ButtonMotion")
        command(lab, "m")
        _wait_for_tracking(lab, None)
        kept = _select_and_type(lab)
    return {"scenario": "p17", "unasked": unasked, "kept": kept}
```

- [ ] **Step 5: Run them again**

Run the three commands of Step 2.

Expected: PASS, 6, 3 and 6 tests.

- [ ] **Step 6: Run the scenarios in xterm.js, alone and through tmux**

Run:

```sh
just xterm pane_lab
just xterm-tmux stock pane_lab
just xterm-tmux full pane_lab
```

Expected: each prints a report with `"ok": true` for P14 to P19, and for P1 to
P12 as before. Through tmux P5, P7 to P9, P11 and P12 are left out.

- [ ] **Step 7: Commit**

```sh
git add Cargo.lock crates/avandar-tui-pty rig/xterm rig/orca rig/iterm2
git commit -m "test(pty): draw, point and copy in pane_lab"
```

### Task 4a: Line drawing and repeat before packaging (ATK-44)

**Files:** `crates/avandar-tui-pty/src/screen/scanner.rs`, `emulator.rs`,
`scanner/tests.rs`, `emulator/tests/counts.rs`, `docs/pty.md` and
`docs/specs/avandar-tui-pty.md`. Keep `publish = false` until this passes.
This is also required before an early `m2-first-release`.

- [ ] In `emulator/tests/counts.rs` add the release guard below. Run
  `cargo test -p avandar-tui-pty --lib line_drawing_and_repeat_survive_every_split`
  and require the wrong border or missing letters to fail.

```rust
#[test]
fn line_drawing_and_repeat_survive_every_split() {
    for (input, text) in [
        ("\x1b(0lqqk\x1b(B", "┌──┐"),
        ("\x1b(0lq\x1b[25bk\x1b(B", "┌──────────────────────────┐"),
        ("a\x1b[15b", "aaaaaaaaaaaaaaaa"),
    ] {
        for cut in 0..=input.len() {
            let mut pane = emulator(32, 3);
            let (first, second) = input.as_bytes().split_at(cut);
            pane.feed(first);
            pane.feed(second);
            assert_eq!(pane.live_text(), text);
        }
    }
    let mut pane = emulator(4, 3);
    pane.feed(b"\x1b(0\x1b[31mq\x1b[2b");
    let view = pane.view();
    for column in 0..3 {
        let cell = view.cell(column, 0).unwrap();
        assert_eq!(cell.text, "─");
        assert_eq!(cell.style.fg, Some(Color::Indexed(1)));
    }
    pane.start_child();
    pane.feed(b"\x1b[bq");
    assert_eq!(pane.live_text().lines().last(), Some("q"));
}
```

- [ ] Track the character set and last printable character in the
  child's `OutputScanner`. For `ESC ( 0` map bytes 0x60 through 0x7e
  before feeding the emulator. `ESC ( B` selects ASCII. Keep split
  sequences until complete, and leave UTF-8, controls and query replies
  alone. Test every entry, ordinary ASCII after reset and a new child.
  Use a fresh scanner for app text. In `emulator.rs` bound repeat before
  doing any work, including for zero (one repetition) and the largest
  count. Use an ordinary counted piece carrying the decoded character so
  preceding bytes have already selected its current style.

```rust
const LINE_GRAPHICS: [char; 31] = [
    '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼',
    '⎺', '⎻', '─', '⎼', '⎽', '├', '┤', '┴', '┬', '│', '≤', '≥', 'π', '≠', '£', '·',
];

fn bounded_repeat(count: u16, size: Size) -> usize {
    usize::from(count.max(1)).min(usize::from(size.width) * usize::from(size.height))
}
```

- [ ] Handle `CSI Ps b` before the generic pass-through. With no
  previous character do nothing. Give a wide glyph the existing
  `write_wide` path. Feed `a\x1b[65535b` and `ESC ( 0 q CSI 65535 b`
  through the scanner at every split in the named test. Assert
  `bounded_repeat(65_535, Size::new(4, 3)) == 12` and compare with the bounded
  count on the same small screen. Count the operations directly.
  Run the named guard, `cargo test -p avandar-tui-pty --all-features`
  and the pane lab matrix again on the changed decoder. Require intact
  cells, copies and styles in the current, hidden and resized grids.
- [ ] In the spec and guide name line graphics, repeat, its bound and
  the reset. In the limits table of `docs/pty.md` add separate rows for
  `CSI Z` (backward tab), `CSI ? 7 l` (turn wrap off) and `CSI 3 J`
  (erase history). State their measured behavior. Only documentation
  is due for those three sequences.

```sh
git add crates/avandar-tui-pty/src/screen docs/pty.md docs/specs/avandar-tui-pty.md
git commit -m "feat(pty): draw line graphics and bound repeated cells"
```

### Task 5: The umbrella has terminal panes

**Files:**

- Create: `crates/avandar-tui-kit/tests/pty.rs`
- Change: `Cargo.toml`, `README.md`, `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/src/lib.rs`, `crates/avandar-tui-pty/Cargo.toml`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-kit/tests/pty.rs`:

```rust
//! The umbrella's `pty` feature has the terminal panes, and `mouse` reaches them.
#![cfg(feature = "pty")]

use avandar_tui_kit::pty::{Pane, PaneSettings};

#[test]
fn umbrella_pty_reexport_is_usable() {
    let mut pane = Pane::new(PaneSettings::default());

    pane.write_to_screen(&"a word".into());

    assert_eq!(pane.live_text(), "a word");
}

/// Fails to compile when `mouse` does not turn on the feature of the pty crate.
#[cfg(feature = "mouse")]
#[test]
fn with_mouse_a_pane_can_be_selected_in() {
    use avandar_tui_kit::mouse::{ContentPoint, ContentRange, SelectableSurface as _};

    let mut pane = Pane::new(PaneSettings::default());
    pane.write_to_screen(&"a word".into());

    let word = ContentRange::new(
        ContentPoint { line: 0, column: 2 },
        ContentPoint { line: 0, column: 5 },
    );
    assert_eq!(pane.surface().text(word), "word");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-kit --features pty,mouse --test pty`

Expected: FAIL with
`the package 'avandar-tui-kit' does not contain this feature: pty`.

- [ ] **Step 3: Add the feature**

The crate can be used from start to end now, so it is published with the others.

In `crates/avandar-tui-pty/Cargo.toml`, delete:

```toml
# Out of releases until a pane can be started, drawn and ended.
publish = false
```

In `Cargo.toml`, replace:

```toml
avandar-tui-term = { path = "crates/avandar-tui-term", version = "0.1.0" }
```

with:

```toml
avandar-tui-term = { path = "crates/avandar-tui-term", version = "0.1.0" }
avandar-tui-pty = { path = "crates/avandar-tui-pty", version = "0.1.0" }
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
mouse = ["dep:ratatui-mouse", "avandar-tui-term?/mouse"]
```

with:

```toml
mouse = ["dep:ratatui-mouse", "avandar-tui-term?/mouse", "avandar-tui-pty?/mouse"]
pty = ["dep:avandar-tui-pty"]
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
avandar-tui-term = { workspace = true, optional = true }
```

with:

```toml
avandar-tui-term = { workspace = true, optional = true }
avandar-tui-pty = { workspace = true, optional = true }
```

In `crates/avandar-tui-kit/src/lib.rs`, replace:

```rust

/// Borrowing the terminal and giving it back, input, the background color and
```

with:

```rust

/// Terminal panes: a child program in a pane, its keys, its screen and its end.
/// With `mouse`, text in a pane can be selected, and a child gets the mouse.
#[cfg(feature = "pty")]
pub use avandar_tui_pty as pty;

/// Borrowing the terminal and giving it back, input, the background color and
```

In `README.md`, replace:

```markdown
| [`avandar-tui-term`](crates/avandar-tui-term/README.md) | `term` | Borrowing the terminal and giving it back after an exit, an error or a panic, whole pastes, the background color, and the clipboard |
```

with:

```markdown
| [`avandar-tui-term`](crates/avandar-tui-term/README.md) | `term` | Borrowing the terminal and giving it back after an exit, an error or a panic, whole pastes, the background color, and the clipboard |
| [`avandar-tui-pty`](crates/avandar-tui-pty/README.md) | `pty` | A child program in a pane: its keys and pastes, its screen, selecting and copying in it, and an end that leaves no process behind |
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-kit --features pty,mouse --test pty`

Expected: PASS, 2 tests.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock Cargo.toml README.md crates/avandar-tui-kit crates/avandar-tui-pty/Cargo.toml
git commit -m "feat(kit): add terminal panes behind pty"
```

### Task 6: Finish

**Files:**

- Change: `docs/pty.md`, `docs/architecture.md`, `docs/mouse.md`, `docs/terminals.md`, `docs/milestones.md`
- Delete: `docs/plans/m7-pty-render.md`

- [ ] **Step 1: Write the docs**

In `docs/pty.md`, replace:

```markdown

## Ending a child
```

with:

```markdown

## Drawing

`PaneView` draws the screen into a ratatui buffer, cell by cell, and says where
the real cursor goes. The app draws it whenever it likes: a view changes nothing.

- **A cell never moves.** The child laid out its rows for the cells it counted,
  and other text stands beside every character. So a character is drawn as
  `text_to_portable` makes it, a space fills what is left of its cells, and spaces
  replace what would need more.
- **A long character is drawn as its first part.** A family is the first person,
  and the cells of the others are blank in their own background color. Flags and
  joined letters, which that rewrite leaves alone, are drawn cell by cell.
- **The child's colors are drawn as they are**, on a cell that was reset first.
  A default color is the terminal's, never what the app had there before.
- **There is one cursor.** The view draws none. Its state has the place for the
  terminal's own one, and only when the pane is focused, its child may still run,
  and the cursor is in view.
- **One row shows the row with the cursor.** No screen is less than two rows
  high, because the emulator cannot scroll a single one.
- **No library draws the cells.** One that draws an emulator's screen puts every
  cell's text into the buffer as it is. The rewrite would have to go over all of
  them again.

## Mouse and copying

With the feature `mouse`, `Pane::surface` is a pane as `ratatui-mouse` sees it.
It holds the screen's lock and the pane's only mutable borrow, so the compiler
keeps the pane and its output away while a gesture reads the screen.

It is a `Vt100Surface` with two answers of its own:

- `character_at` gives all cells of a character that lies in several, on two rows
  if it must. So a click on a blank cell of a family selects the family.
- `text` widens its range to whole characters, leaves fillers out, and joins rows
  that belong together. What is copied is what the child printed, never what was
  drawn.

The rows around a point are read one by one from the history, and only as many as
the character needs. The rule for that is in `surface/rows.rs`: the last text of
one row and the first of the next are a single grapheme cluster.

A child gets the mouse when it asked for it, may still run, and the app has not
said `selection_only`. What it gets is up to `ratatui-mouse`, which returns the
bytes, and the app writes them.

## Ending a child
```

In `docs/pty.md`, replace:

```markdown
cargo run -p avandar-tui-pty --example pane_lab
cargo run -p avandar-tui-pty --example pane_lab -- --inherit --child bash
```

with:

```markdown
cargo run -p avandar-tui-pty --features mouse --example pane_lab
cargo run -p avandar-tui-pty --features mouse --example pane_lab -- --inherit --child bash
```

In `docs/pty.md`, replace:

```markdown
  every order, also in those a real one shows once a year.
```

with:

```markdown
  every order, also in those a real one shows once a year.
- **Drawing and copying** are tested with text given to the emulator directly, so
  the same cells are drawn and copied on every platform.
```

In `docs/pty.md`, replace:

```markdown
- **In terminals**, the scenarios P1 to P13 of `pane_lab` send keys and pastes
  through the outer terminal, change its size, and end the lab in every way.
```

with:

```markdown
- **In terminals**, the scenarios P1 to P19 of `pane_lab` send keys, pastes and
  the mouse through the outer terminal, change its size, compare what it shows and
  copies with what the child printed, and end the lab in every way.
```

In `docs/architecture.md`, replace:

```markdown

It is not published and not in the umbrella until a pane can also be drawn.
```

with:

```markdown
| `ratatui-mouse` | The surface trait that `PaneSurface` implements, and the surface over an emulator that it wraps, behind feature `mouse`. |

`PaneView` draws a pane, and `PaneSurface`, behind the feature `mouse`, lets
`ratatui-mouse` select in it. The umbrella has the crate as `pty`, and its
`mouse` turns on the crate's own when both are on.
```

In `docs/mouse.md`, replace:

```markdown
off, so the adapter is always recognized as a terminal pane.
```

with:

```markdown
off, so the adapter is always recognized as a terminal pane.

For a child in a pane, use `PaneSurface` of [`avandar-tui-pty`](pty.md#mouse-and-copying)
instead. It wraps this one and keeps a character whole that lies in several cells.
```

In `docs/milestones.md`, replace:

```markdown
- `tui-term` 0.3, `portable-pty` 0.9, `rustix` 1 with `process` on Unix and
  `win32job` 2.1 on Windows in the root manifest. The umbrella's `pty` feature and its `mouse` with `pty` glue.
```

with:

```markdown
- `portable-pty` 0.9, `rustix` 1 with `process` on Unix and `win32job` 2.1 on
  Windows in the root manifest. The umbrella's `pty` feature and its `mouse` with
  `pty` glue.
```

In `docs/milestones.md`, delete:

```markdown
| `tui-term` 0.3 holds `vt100` at 0.16 | The workspace keeps one `vt100` version, and a `tui-term` upgrade waits for one that matches |
```

The Windows column of the next edit is what proofs 6 and 7 of Task 2 have shown.
If Task 7 or 8 was done, that task has the words for its row.

In `docs/terminals.md`, replace:

```markdown
What a child of `avandar-tui-pty` gets, measured with the scenarios P1 to P13 of
```

with:

```markdown
What a child of `avandar-tui-pty` gets, measured with the scenarios P1 to P19 of
```

In `docs/terminals.md`, replace:

```markdown
| Keys the terminal keeps | iTerm2 never sees Control with an arrow: macOS switches spaces with it. Orca is sent the bytes of each key, because its command line has no keys. | None of those tried |

In Orca, P1, P3, P4 and P10 run. In iTerm2, alone and through tmux with both
configurations, P1 to P4, P6 and P10.
```

with:

```markdown
| Characters whose cells terminals count differently (P14) | Every character beside them is in the column the child put it in. A family shows as its first person. | The same, in the columns of the console, which gives a joined family more cells than other terminals do. Flags are left out: the console counts them as four cells. |
| The cursor (P15) | The terminal's own one is where the child has it. It is off without the focus, above the live screen, and when the child hides it. | The same |
| The mouse for a child that asked (P16) | A click, a drag and the wheel arrive in the form it asked for, at its own cells | The console passes the request on, and the child gets the same bytes |
| A drag when the child did not ask, or the app keeps the mouse (P17) | Selects, and the child gets nothing | The same |
| Copying a family (P18) | What the child printed, also where its row breaks inside the family or before it | The same |
| Output under a scrolled view (P19) | The view stays. A key returns to the live screen. | The same |
| Keys the terminal keeps | iTerm2 never sees Control with an arrow: macOS switches spaces with it. Orca is sent the bytes of each key, because its command line has no keys. | None of those tried |

In Orca, P1, P3, P4, P10, P14, P15 and P18 run: its command line moves no pointer.
In iTerm2, alone and through tmux with both configurations, P1 to P4, P6, P10 and
P14 to P19. The screens of Orca and iTerm2 cannot be read cell by cell. So the lab
itself asks the terminal for the column of every mark it drew, and for the place
of the cursor.
```

- [ ] **Step 2: Run every mechanical check**

Run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
```

Expected: all succeed. `avandar-tui-pty` retains Tasks 0 through 4a, and
`check-features.sh` lists the crate alone, with `mouse` and in the umbrella. If
one fails, fix what it reports, then run all of them again.

- [ ] **Step 3: Run the terminal layers**

Layers 3 and 4, on this machine and in the Linux container:

```sh
just xterm pane_lab
just xterm-tmux stock pane_lab
just xterm-tmux full pane_lab
just linux ./rig/xterm/run.sh pane_lab
just linux ./rig/xterm/run-tmux.sh stock pane_lab
just linux ./rig/xterm/run-tmux.sh full pane_lab
```

Layer 5, in Orca, and layer 6, in the virtual machine with iTerm2:

```sh
just orca pane_lab
just iterm2 pane_lab
just iterm2 --tmux stock pane_lab
just iterm2 --tmux full pane_lab
```

Expected: P1 to P19 pass again, each in the terminals that `docs/terminals.md`
names for it, except P13, which is for Windows. Layer 7 is CI in Step 5, with P1
to P19. If a terminal does something else than the table in `docs/terminals.md`
says, the table is corrected and the scenario asserts what was measured.

- [ ] **Step 4: Delete this plan**

Run: `git rm docs/plans/m7-pty-render.md`

- [ ] **Step 5: Commit, push and read CI**

```sh
git add docs
git commit -m "docs(pty): describe drawing, the mouse and copies"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds, and the Windows job's report of `pane_lab` has P14
to P19 with `"ok": true`.

Landing completes `avandar-tui-pty`: dif, the brain's terminal pane and the
controller of `avandar-tui-agent` can use it, by path or through the umbrella.

---

## Only when a Windows proof fails

Each of these tasks belongs to one row of the table in Task 2. Skip them when
that table sends you to none. A task done from here is followed by Task 2 again,
from its Step 2, and by one line in the pty spec's table of proofs that names the
route taken.

### Task 7: Only if proof 6 fails: no mouse for a child on Windows

The console takes a gesture as escape sequences or not at all. Its own form for
injected input, which Task 12 of `m7-pty-pane` uses for pastes, covers keys and
no mouse. So there is no other way to hand a gesture on. A pane then
behaves on Windows as if no child ever asked: a drag selects, and the wheel
scrolls.

**Files:**

- Change: `crates/avandar-tui-pty/src/surface.rs`, `crates/avandar-tui-pty/tests/surface.rs`, and after Tasks 4 and 6 `rig/xterm/src/labs/pane_lab.mjs`, `rig/xterm/src/labs/pane_lab/pointer.mjs`, `docs/pty.md`, `docs/terminals.md`

- [ ] **Step 1: Take the mouse away on Windows**

In `crates/avandar-tui-pty/src/surface.rs`, after:

```rust
    /// pane: a gesture meant for the old child must not reach the new one.
```

add:

```rust
    ///
    /// On Windows a child never gets the mouse, whatever it asks for: the console
    /// between it and the pane does not pass the bytes on as they are.
```

In `crates/avandar-tui-pty/src/surface.rs`, replace:

```rust
        let can_forward = self.may_child_run();
```

with:

```rust
        let can_forward = !cfg!(windows) && self.may_child_run();
```

In `crates/avandar-tui-pty/tests/surface.rs`, replace:

```rust
    MouseTracking, SelectableSurface, SurfaceSet,
```

with:

```rust
    SelectableSurface, SurfaceSet,
```

In `crates/avandar-tui-pty/tests/surface.rs`, replace:

```rust
fn wait_for_tracking(pane: &mut Pane, tracking: MouseTracking) {
```

with:

```rust
#[cfg(not(windows))]
fn wait_for_tracking(pane: &mut Pane, tracking: ratatui_mouse::MouseTracking) {
```

In `crates/avandar-tui-pty/tests/surface.rs`, replace:

```rust
}

#[test]
fn a_child_that_asked_gets_the_mouse_at_its_own_cells() {
```

with:

```rust
}

#[cfg(not(windows))]
#[test]
fn a_child_that_asked_gets_the_mouse_at_its_own_cells() {
```

In `crates/avandar-tui-pty/tests/surface.rs`, replace:

```rust
fn a_child_that_asked_gets_the_mouse_at_its_own_cells() {
    use crossterm::event::MouseButton::Left;

```

with:

```rust
fn a_child_that_asked_gets_the_mouse_at_its_own_cells() {
    use crossterm::event::MouseButton::Left;
    use ratatui_mouse::MouseTracking;

```

Run: `cargo test -p avandar-tui-pty --all-features --test surface`

Expected: PASS, 4 tests here. The Windows job then has 3, without the one that
forwards.

- [ ] **Step 2: Commit, and go on with Task 2**

```sh
git add crates/avandar-tui-pty
git commit -m "fix(pty): keep the mouse from a child on Windows"
```

- [ ] **Step 3: Say so in the scenarios and the docs**

At the end of Step 4 of Task 4:

In `rig/xterm/src/labs/pane_lab.mjs`, replace:

```js
    p16: createScenario('The mouse for a child that asked', runForwarding, { tmux: EVERY_TMUX }),
```

with:

```js
    p16: createScenario('The mouse for a child that asked', runForwarding, {
      tmux: EVERY_TMUX, platforms: ['linux', 'macos'],
    }),
```

In `rig/xterm/src/labs/pane_lab/pointer.mjs`, replace:

```js
import { withPaneLab } from './session.mjs';
```

with:

```js
import { IS_WINDOWS, withPaneLab } from './session.mjs';
```

In `rig/xterm/src/labs/pane_lab/pointer.mjs`, replace:

```js
    await lab.waitForChildReady();
    await waitForTracking(lab, 'ButtonMotion');
    await lab.command('m');
```

with:

```js
    await lab.waitForChildReady();
    // On Windows no child gets the mouse, so there is nothing to take away.
    if (!IS_WINDOWS) await waitForTracking(lab, 'ButtonMotion');
    await lab.command('m');
```

At the end of Step 1 of Task 6:

In `docs/pty.md`, replace:

```markdown
bytes, and the app writes them.
```

with:

```markdown
bytes, and the app writes them. On Windows no child gets it: the console between
the pane and the child does not pass the bytes on as they are, so every gesture
selects or scrolls there.
```

In `docs/terminals.md`, replace:

```markdown
| The mouse for a child that asked (P16) | A click, a drag and the wheel arrive in the form it asked for, at its own cells | The console passes the request on, and the child gets the same bytes |
```

with:

```markdown
| The mouse for a child that asked (P16) | A click, a drag and the wheel arrive in the form it asked for, at its own cells | The child gets nothing, and the gesture selects or scrolls as for a child that never asked |
```

Both are part of the commits of those tasks.

### Task 8: Only if proof 7 fails with a space in C6

The console fills the column that a wide character left empty with a space. A
copy then has a blank the child never printed. The emulator already puts a filler
into such a column when it is empty. On Windows it now also replaces a single
space there, when the next thing is a wide character that wraps.

It costs something: a space that a child prints itself in the last column, right
before a wide character, is lost in a copy on Windows.

**Files:**

- Change: `crates/avandar-tui-pty/src/screen/emulator.rs`, `crates/avandar-tui-pty/src/surface/tests.rs`, and after Task 6 `docs/pty.md`

- [ ] **Step 1: Write the failing test**

In `crates/avandar-tui-pty/src/surface/tests.rs`, replace:

```rust
    assert_eq!(copy(&mut pane, whole_lines(0, 2)), printed);
}
```

with:

```rust
    assert_eq!(copy(&mut pane, whole_lines(0, 2)), printed);
}

#[test]
fn a_space_from_the_console_is_not_copied() {
    // What the console sends for C6: the empty column comes as a space.
    let output = format!("abcde {FAMILY}z");
    let copy_from = |has_console| {
        let mut pane = create_pane(6, "");
        pane.lock_screen().emulator.has_console = has_console;
        pane.lock_screen().emulator.feed(output.as_bytes());
        copy(&mut pane, whole_lines(0, 2))
    };

    assert_eq!(copy_from(true), format!("abcde{FAMILY}z"));
    // Where no console is in between, the child printed that space.
    assert_eq!(copy_from(false), output);
}
```

Run: `cargo test -p avandar-tui-pty --all-features surface::`

Expected: FAIL to compile, with ``no field `has_console` on type `Emulator` ``.

- [ ] **Step 2: Replace the space**

In `crates/avandar-tui-pty/src/screen/emulator.rs`, replace:

```rust

/// A question, and where the cursor was when it came.
```

with:

```rust

/// The console of Windows stands between a child and its pane. It fills the
/// column that a wide character left empty with a space, as if it were text.
const HAS_CONSOLE: bool = cfg!(windows);

/// A question, and where the cursor was when it came.
```

In `crates/avandar-tui-pty/src/screen/emulator.rs`, replace:

```rust
    scanner: OutputScanner,
```

with:

```rust
    scanner: OutputScanner,
    pub(crate) has_console: bool,
```

In `crates/avandar-tui-pty/src/screen/emulator.rs`, replace:

```rust
            scanner: OutputScanner::default(),
```

with:

```rust
            scanner: OutputScanner::default(),
            has_console: HAS_CONSOLE,
```

In `crates/avandar-tui-pty/src/screen/emulator.rs`, replace:

```rust
    /// would then break the line there.
    fn write_wide(&mut self, character: char) {
        if self.is_last_column_left_empty() {
```

with:

```rust
    /// would then break the line there. The space a console puts there would be
    /// copied as well.
    fn write_wide(&mut self, character: char) {
        if self.is_last_column_left_empty() {
            self.write_character(FILLER);
        } else if self.has_console && self.is_waiting_behind_a_space() {
            let width = self.size().width;
            self.parser.process(format!("\x1b[{width}G").as_bytes());
```

In `crates/avandar-tui-pty/src/screen/emulator.rs`, replace:

```rust
        let last_column = self.size().width - 1;
        let (row, column) = self.parser.screen().cursor_position();
        column == last_column
            && self.on_live_screen(|emulator| {
                emulator
                    .parser
                    .screen()
                    .cell(row, column)
                    .is_some_and(|cell| !cell.has_contents() && !cell.is_wide_continuation())
            })
```

with:

```rust
        let (_, column) = self.parser.screen().cursor_position();
        column == self.size().width - 1
            && self.is_last_cell(|cell| !cell.has_contents() && !cell.is_wide_continuation())
    }

    /// Whether the row is full, and its last column holds one space.
    fn is_waiting_behind_a_space(&mut self) -> bool {
        let (_, column) = self.parser.screen().cursor_position();
        column == self.size().width && self.is_last_cell(|cell| cell.contents() == " ")
    }

    /// Whether the last cell of the cursor's row is as `is_wanted` says.
    fn is_last_cell(&mut self, is_wanted: impl FnOnce(&vt100::Cell) -> bool) -> bool {
        let last_column = self.size().width - 1;
        self.on_live_screen(|emulator| {
            let screen = emulator.parser.screen();
            let (row, _) = screen.cursor_position();
            screen.cell(row, last_column).is_some_and(is_wanted)
        })
```

Run: `cargo test -p avandar-tui-pty --all-features surface::`

Expected: PASS, 17 tests.

- [ ] **Step 3: Commit, and go on with Task 2**

```sh
git add crates/avandar-tui-pty
git commit -m "fix(pty): leave the console's own space out of a copy"
```

- [ ] **Step 4: Say so in the docs**

At the end of Step 1 of Task 6, as part of its commit:

In `docs/pty.md`, replace:

```markdown
| Does not mark a row as wrapped when a wide character did not fit in its last column | The column gets a filler, U+10FFFE, that no reader of the screen ever sees |
```

with:

```markdown
| Does not mark a row as wrapped when a wide character did not fit in its last column | The column gets a filler, U+10FFFE, that no reader of the screen ever sees. On Windows it replaces the space the console puts there, so a space that a child itself prints right before such a break is lost in a copy. |
```
