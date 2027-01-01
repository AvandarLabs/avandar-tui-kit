# `m10-layout` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the `layout` family to `avandar-tui-widgets`: rectangles,
scrolling rules, splits, tabs, one modal at a time, frames and panels, a status
line and a banner.

**Architecture:** Placement is pure functions from a rectangle to rectangles.
Each part with state is a value the app owns, changed by methods and not by
keys. What draws makes its lines first, and one private widget puts lines into a
buffer, so a part's lines and its widget cannot differ.

**Tech Stack:** Rust 1.88, `ratatui` 0.30 without default features,
`unicode-segmentation` 1. No new dependency.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M10](../specs/roadmap.md#m10-widgets-layout-and-command),
and of the widgets spec: [modules](../specs/avandar-tui-widgets.md#modules),
[rules for every part](../specs/avandar-tui-widgets.md#rules-for-every-part),
[rectangles and scrolling](../specs/avandar-tui-widgets.md#rectangles-and-scrolling),
[splits](../specs/avandar-tui-widgets.md#splits),
[tabs](../specs/avandar-tui-widgets.md#tabs),
[modals](../specs/avandar-tui-widgets.md#modals),
[frame](../specs/avandar-tui-widgets.md#frame),
[status](../specs/avandar-tui-widgets.md#status) and the
[test plan](../specs/avandar-tui-widgets.md#test-plan).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks) on the prepared base.
This slice needs `m4-style`. It has landed when this passes:

```sh
cargo test --locked -p avandar-tui-widgets
```

Require all tests green. Record the actual baseline. The landed style
crate has 67 unit tests, 9 integration tests and 10 doc tests. If
`m4-style-corrections` has landed too, include those additional tests
throughout. The counts below are minima based on the landed 67 and
include the new three-cell rendering test from Task 4 on. This slice
owns corpus visibility and the layout chapter. Keep the style guide and
portable-text paragraph intact.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `style` has `cell_width`, `line_to_portable`, `WidthLimit`, `truncate_to_width`, `truncate_line`, `join_to_width`, `wrap_line`, `wrapped_height`, `find_unmeasured_glyph`, `Theme`, `Role`, `Palette` | `grep -n 'pub use' -A 3 crates/avandar-tui-widgets/src/style/mod.rs` | Change the `use` lines when a path moved. Stop and report when a signature changed: other slices share it. |
| `WidgetsError::TabIdsExhausted` exists | `grep -n TabIdsExhausted crates/avandar-tui-widgets/src/error.rs` | Add the variant and its sentence there |
| The unit tests share texts in `src/style/corpus.rs`, a private module that only exists in tests | `grep -n -B 1 'mod corpus' crates/avandar-tui-widgets/src/style/mod.rs` | Give the strip's test a list of its own |
| `tests/support/themes.rs` has `ANSWERS` and `create_app_theme`, and only `tests/app_theme.rs` uses `tests/support/mod.rs` | `grep -rn 'mod support' crates/avandar-tui-widgets/tests` prints one line | Give every test that prints one the inline module of Task 4 |
| `docs/widgets.md` ends with the chapter about `style` | `grep -n '^## ' docs/widgets.md` | Append the two chapters after the last one |

## Interfaces

### Consumes

From `avandar_tui_widgets::style`: the items of the first row above. From
ratatui: `layout::{Direction, Rect, Size}`, `text::{Line, Span}`,
`widgets::{Block, BorderType, Widget}`.

### Produces

`avandar_tui_widgets::layout` re-exports every item.

```rust
// layout::rect
pub fn centered_rect(area: Rect, size: Size) -> Rect;
pub fn inset_rect(area: Rect, horizontal: u16, vertical: u16) -> Rect;

// layout::scroll
pub fn first_row_to_show(first_row: usize, row: usize, visible_rows: usize, num_rows: usize) -> usize;
pub fn scroll_offset_by(offset: usize, rows: i32, visible_rows: usize, num_rows: usize) -> (usize, i32);

// layout::split
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitPane { Primary, Secondary }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitSide { Start, End }
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitSettings {
    pub direction: Direction,
    pub primary_percent: u16,
    pub gutter: u16,
    pub primary_side: SplitSide,
}
impl Default for SplitSettings;
impl SplitSettings {
    pub const fn with_direction(self, direction: Direction) -> Self;
    pub const fn with_primary_percent(self, primary_percent: u16) -> Self;
    pub const fn with_gutter(self, gutter: u16) -> Self;
    pub const fn with_primary_side(self, primary_side: SplitSide) -> Self;
}
#[derive(Debug, Clone)]
pub struct SplitState { /* private */ }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitAreas { pub primary: Rect, pub secondary: Rect }
impl SplitState {
    pub const fn new(settings: SplitSettings) -> Self;
    pub fn areas(&self, area: Rect) -> SplitAreas;
    pub const fn focused_pane(&self) -> SplitPane;
    pub fn pane_on(&self, side: SplitSide) -> SplitPane;
    pub fn focus(&mut self, pane: SplitPane) -> bool;
    pub fn focus_side(&mut self, side: SplitSide) -> bool;
    pub const fn swap_sides(&mut self);
}

// layout::tabs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(/* private */);
#[derive(Debug, Default)]
pub struct TabIds { /* private */ }
impl TabIds {
    pub const fn new() -> Self;
    pub fn issue(&mut self) -> Result<TabId, WidgetsError>;
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab<I> { pub id: I, pub label: String, pub is_permanent: bool }
impl<I> Tab<I> {
    pub fn new(id: I, label: impl Into<String>) -> Self;
    pub fn permanent(id: I, label: impl Into<String>) -> Self;
}
#[derive(Debug, Clone)]
pub struct TabsState<I> { /* private */ }
impl<I: Clone + Eq> TabsState<I> {
    pub fn new(first_tab: Tab<I>) -> Self;
    pub fn with_settings(self, settings: TabStripSettings) -> Self;
    pub fn tabs(&self) -> &[Tab<I>];
    pub fn active_id(&self) -> &I;
    pub const fn active_index(&self) -> usize;
    pub fn insert(&mut self, tab: Tab<I>) -> bool;
    pub fn close(&mut self, id: &I) -> Option<Tab<I>>;
    pub fn rename(&mut self, id: &I, label: impl Into<String>) -> bool;
    pub fn replace_tabs(&mut self, tabs: Vec<Tab<I>>) -> bool;
    pub fn select(&mut self, id: &I) -> bool;
    pub fn select_number(&mut self, number: usize) -> bool;
    pub fn cycle(&mut self, steps: i32) -> bool;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStripSettings { pub is_numbered: bool, pub separator: String, pub prefix: Option<String> }
impl Default for TabStripSettings;
impl TabStripSettings {
    pub const fn with_numbers(self, is_numbered: bool) -> Self;
    pub fn with_separator(self, separator: impl Into<String>) -> Self;
    pub fn with_prefix(self, prefix: impl Into<String>) -> Self;
}

// layout::modal
#[derive(Debug, Clone)]
pub struct ModalHost<M> { /* private */ }
impl<M> ModalHost<M> {
    pub const fn new() -> Self;
    pub const fn is_open(&self) -> bool;
    pub const fn modal(&self) -> Option<&M>;
    pub const fn modal_mut(&mut self) -> Option<&mut M>;
    pub fn open(&mut self, modal: M) -> Result<(), M>;
    pub const fn replace(&mut self, modal: M) -> Option<M>;
    pub const fn close(&mut self) -> Option<M>;
}
impl<M> Default for ModalHost<M>;

// layout::frame
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameAreas { pub header: Rect, pub body: Rect, pub footer: Rect }
pub fn split_frame(area: Rect, header_rows: u16, footer_rows: u16, min_body_rows: u16) -> FrameAreas;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerAreas { pub main: Rect, pub drawer: Rect }
pub fn split_drawer(area: Rect, wanted_rows: u16, min_main_rows: u16) -> DrawerAreas;
pub const fn split_columns(area: Rect, min_width: u16, gutter: u16) -> (Rect, Option<Rect>);
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel { /* private */ }
impl Panel {
    pub fn new(title: impl Into<String>) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
    pub const fn with_focus(self, is_focused: bool) -> Self;
    pub fn to_block(&self, width: u16, theme: &Theme) -> Block<'static>;
}

// layout::status
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusTier { Flash, Background, Warning, Hint }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashEnd { NextKey, At(Instant) }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusOutcome { Ignored, Expired }
#[derive(Debug, Clone, Default)]
pub struct StatusLine { /* private */ }
impl StatusLine {
    pub fn new() -> Self;
    pub fn flash(&mut self, message: Line<'static>, end: FlashEnd);
    pub fn set_background(&mut self, message: Option<Line<'static>>);
    pub fn set_warning(&mut self, message: Option<Line<'static>>);
    pub fn set_hint(&mut self, message: Option<Line<'static>>);
    pub fn set_pinned(&mut self, message: Option<Line<'static>>);
    pub fn visible_tier(&self) -> Option<StatusTier>;
    pub fn clear_on_key(&mut self) -> StatusOutcome;
    pub const fn next_deadline(&self) -> Option<Instant>;
    pub fn tick(&mut self, now: Instant) -> StatusOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}

// layout::banner
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner { /* private */ }
impl Banner {
    pub fn new(role: Role, label: impl Into<String>, message: impl Into<String>) -> Self;
    pub fn num_rows(&self, width: u16) -> u16;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}
```

A few functions are `const fn` where the spec does not show it, because the
lint `missing_const_for_fn` asks for it. No caller sees a difference.

Inside the crate, for every later part:

```rust
// draw (private)
pub struct LinesWidget<F>(pub F); // Widget when F: FnOnce(Size) -> Vec<Line<'static>>
pub fn push_text(spans: &mut Vec<Span<'static>>, text: &str, style: Style);
pub fn count_cells(spans: &[Span<'_>]) -> usize;
// style::corpus, in tests only
pub const CLUSTERS: &[&str];
pub const LINES: &[&str];
```

For the integration tests of every later family, in
`crates/avandar-tui-widgets/tests/`:

| File | What it gives |
| --- | --- |
| `support/drawing.rs` | `for_each_theme_and_size(check)` and `assert_draws_lines(widget, &lines, size)` |
| `settings.rs` | One test per settings type. A slice that adds a type adds its test. |

## Files

All paths but the last three are in `crates/avandar-tui-widgets/`. Each source
file has its unit tests in `{file}/tests.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/lib.rs` | Change | The module `layout`, and the private `draw` |
| `src/layout/mod.rs` | Create | The module list and the re-exports |
| `src/layout/rect.rs`, `scroll.rs` | Create | Centered and inset rectangles, the two scrolling rules |
| `src/layout/split.rs` | Create | Two panes, their sides and the focus |
| `src/layout/modal.rs` | Create | The one open modal |
| `src/layout/frame.rs` | Create | Header, body and footer, a drawer, two columns, a panel's border |
| `src/draw.rs` | Create | From lines to a buffer |
| `src/layout/tabs.rs`, `tabs/strip.rs` | Create | Ids and tabs, and the row they are drawn on |
| `src/layout/status.rs`, `banner.rs` | Create | The status line and the banner |
| `src/style/mod.rs` | Change | The texts of the unit tests are visible to the other families |
| `tests/settings.rs` | Create | Settings types built from another crate |
| `tests/layout.rs`, `tests/support/drawing.rs` | Create | A widget draws its lines and nothing else |
| `tests/support/mod.rs`, `tests/app_theme.rs` | Delete, change | Each test names the shared files it uses |
| `README.md` | Change | The parts of a screen, with a compiled example |
| `docs/widgets.md` | Change | Two chapters: parts that draw, and layout |
| `docs/architecture.md`, `README.md` | Change | The families of the crate, and its row in the table |

## Rules for this slice

- Nothing here reads a key or the clock. A key is the app's, and time comes in
  as `now`.
- The crate's manifest does not change.
- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply.

## Tasks

### Task 1: Rectangles and scrolling

**Files:**

- Create: `src/layout/mod.rs`, `src/layout/rect.rs`, `src/layout/scroll.rs`,
  `src/layout/rect/tests.rs`, `src/layout/scroll/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/lib.rs`, before:

```rust
pub mod style;
```

add:

```rust
pub mod layout;
```

Create `crates/avandar-tui-widgets/src/layout/mod.rs`:

```rust
//! Where things go on the screen: rectangles, splits, tabs, modals, a frame
//! and its status line.
//!
//! Nothing here reads a key. The app decides which key focuses a pane or
//! closes a tab, and calls the method.

pub mod rect;
pub mod scroll;

pub use rect::{centered_rect, inset_rect};
pub use scroll::{first_row_to_show, scroll_offset_by};
```

Create `crates/avandar-tui-widgets/src/layout/rect/tests.rs`:

```rust
//! Tests for centered and inset rectangles.

use super::*;

/// Every size up to 9 by 9, away from the corner of the screen.
fn all_areas() -> impl Iterator<Item = Rect> {
    (0..=9).flat_map(|width| (0..=9).map(move |height| Rect::new(3, 5, width, height)))
}

#[test]
fn an_odd_cell_left_over_goes_to_the_right_and_the_bottom() {
    let area = Rect::new(10, 20, 9, 6);
    let centered = centered_rect(area, Size::new(4, 3));
    assert_eq!(centered, Rect::new(12, 21, 4, 3));
}

#[test]
fn a_centered_rectangle_never_leaves_its_area() {
    let area = Rect::new(10, 20, 9, 6);
    assert_eq!(centered_rect(area, Size::new(40, 40)), area);
    assert_eq!(
        centered_rect(area, Size::new(40, 2)),
        Rect::new(10, 22, 9, 2)
    );
    for area in all_areas() {
        for wanted in all_areas() {
            let centered = centered_rect(area, wanted.as_size());
            assert_eq!(centered.intersection(area), centered);
            assert_eq!(centered.width, wanted.width.min(area.width));
            assert_eq!(centered.height, wanted.height.min(area.height));
        }
    }
}

#[test]
fn an_inset_rectangle_loses_the_same_at_both_ends() {
    let area = Rect::new(10, 20, 9, 6);
    assert_eq!(inset_rect(area, 2, 1), Rect::new(12, 21, 5, 4));
    assert_eq!(inset_rect(area, 0, 0), area);
}

#[test]
fn an_inset_that_leaves_nothing_is_empty_in_the_middle() {
    let area = Rect::new(10, 20, 9, 6);
    let middle = Rect::new(14, 23, 0, 0);
    for (horizontal, vertical) in [(5, 0), (0, 3), (5, 3), (u16::MAX, u16::MAX)] {
        assert_eq!(inset_rect(area, horizontal, vertical), middle);
    }
    for area in all_areas() {
        for inset in 0..6 {
            let inner = inset_rect(area, inset, inset);
            assert!(inner.x >= area.x && inner.right() <= area.right());
            assert!(inner.y >= area.y && inner.bottom() <= area.bottom());
        }
    }
}
```

Create `crates/avandar-tui-widgets/src/layout/scroll/tests.rs`:

```rust
//! Tests for keeping a row in view, and for scrolling a body.

use super::*;

#[test]
fn a_row_on_screen_moves_nothing() {
    for row in 3..8 {
        assert_eq!(first_row_to_show(3, row, 5, 20), 3);
    }
}

#[test]
fn a_row_off_screen_is_reached_by_the_shortest_way() {
    assert_eq!(first_row_to_show(3, 8, 5, 20), 4);
    assert_eq!(first_row_to_show(3, 2, 5, 20), 2);
    assert_eq!(first_row_to_show(3, 19, 5, 20), 15);
    assert_eq!(first_row_to_show(3, 0, 5, 20), 0);
}

#[test]
fn every_row_is_on_screen_and_no_row_is_blank() {
    for num_rows in 0..9 {
        for visible_rows in 1..9 {
            for row in 0..12 {
                for old_first_row in 0..12 {
                    let first_row = first_row_to_show(old_first_row, row, visible_rows, num_rows);
                    let last_row = row.min(num_rows.saturating_sub(1));
                    assert!(first_row <= last_row, "{first_row} hides {last_row}");
                    assert!(last_row < first_row + visible_rows);
                    assert!(first_row + visible_rows <= num_rows.max(visible_rows));
                    let again = first_row_to_show(first_row, row, visible_rows, num_rows);
                    assert_eq!(again, first_row);
                }
            }
        }
    }
}

#[test]
fn without_room_the_first_row_is_kept() {
    assert_eq!(first_row_to_show(7, 2, 0, 20), 7);
}

#[test]
fn a_body_stops_at_both_ends_and_says_how_far_it_moved() {
    assert_eq!(scroll_offset_by(4, 3, 5, 20), (7, 3));
    assert_eq!(scroll_offset_by(4, -3, 5, 20), (1, -3));
    assert_eq!(scroll_offset_by(4, -9, 5, 20), (0, -4));
    assert_eq!(scroll_offset_by(4, i32::MAX, 5, 20), (15, 11));
    assert_eq!(scroll_offset_by(4, i32::MIN, 5, 20), (0, -4));
    assert_eq!(scroll_offset_by(4, 0, 5, 20), (4, 0));
}

#[test]
fn a_body_that_fits_does_not_scroll() {
    assert_eq!(scroll_offset_by(0, 1, 5, 5), (0, 0));
    assert_eq!(scroll_offset_by(0, 1, 5, 0), (0, 0));
    assert_eq!(scroll_offset_by(0, 9, 0, 3), (2, 2));
}

#[test]
fn an_offset_past_the_last_page_counts_from_that_page() {
    assert_eq!(scroll_offset_by(usize::MAX, 1, 5, 20), (15, 0));
    assert_eq!(scroll_offset_by(90, -2, 5, 20), (13, -2));
}

#[test]
fn a_text_of_any_length_is_counted_without_overflow() {
    let (offset, moved_rows) = scroll_offset_by(0, i32::MAX, 1, usize::MAX);
    assert_eq!(offset, i32::MAX as usize);
    assert_eq!(moved_rows, i32::MAX);
    assert_eq!(
        first_row_to_show(0, usize::MAX, 1, usize::MAX),
        usize::MAX - 1
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with `error[E0583]: file not found for module` for `rect` and
`scroll`.

- [ ] **Step 3: Write the two modules**

Create `crates/avandar-tui-widgets/src/layout/rect.rs`:

```rust
//! Rectangles inside rectangles.

use ratatui::layout::{Rect, Size};

#[cfg(test)]
mod tests;

/// A rectangle of `size` in the middle of `area`, no larger than `area`. An
/// odd cell left over goes to the right and the bottom.
///
/// ```
/// use avandar_tui_widgets::layout::centered_rect;
/// use ratatui::layout::{Rect, Size};
///
/// let screen = Rect::new(0, 0, 80, 24);
/// assert_eq!(centered_rect(screen, Size::new(40, 9)), Rect::new(20, 7, 40, 9));
/// ```
#[must_use]
pub fn centered_rect(area: Rect, size: Size) -> Rect {
    let width = size.width.min(area.width);
    let height = size.height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

/// `area` without `horizontal` cells at each side and `vertical` rows at each
/// end. Empty, at the middle of `area`, when nothing is left.
#[must_use]
pub fn inset_rect(area: Rect, horizontal: u16, vertical: u16) -> Rect {
    let width = area.width.saturating_sub(horizontal.saturating_mul(2));
    let height = area.height.saturating_sub(vertical.saturating_mul(2));
    if width == 0 || height == 0 {
        return centered_rect(area, Size::ZERO);
    }
    Rect {
        x: area.x + horizontal,
        y: area.y + vertical,
        width,
        height,
    }
}
```

Create `crates/avandar-tui-widgets/src/layout/scroll.rs`:

```rust
//! The two rules every list and every scrolling body follows.

#[cfg(test)]
mod tests;

/// The first row to show so that `row` is on screen, moving as little as
/// possible from `first_row` and leaving no blank rows after the last one.
///
/// Without room for a row there is nothing to move, and `first_row` stays for
/// the next size.
///
/// ```
/// use avandar_tui_widgets::layout::first_row_to_show;
///
/// // Rows 0 to 4 are on screen, and the highlight moves to row 6 of 20.
/// assert_eq!(first_row_to_show(0, 6, 5, 20), 2);
/// ```
#[must_use]
pub fn first_row_to_show(
    first_row: usize,
    row: usize,
    visible_rows: usize,
    num_rows: usize,
) -> usize {
    if visible_rows == 0 {
        return first_row;
    }
    let row = row.min(num_rows.saturating_sub(1));
    let first_with_row = (row + 1).saturating_sub(visible_rows);
    first_row
        .clamp(first_with_row, row)
        .min(num_rows.saturating_sub(visible_rows))
}

/// `offset` moved by `rows` and kept between 0 and the last full page. The
/// second value is how far it moved.
///
/// An `offset` past the last full page, which a shorter text or a taller
/// window leaves behind, counts from that page.
///
/// ```
/// use avandar_tui_widgets::layout::scroll_offset_by;
///
/// // 20 rows in a window of 5: the last full page starts at row 15.
/// assert_eq!(scroll_offset_by(12, 10, 5, 20), (15, 3));
/// assert_eq!(scroll_offset_by(15, 1, 5, 20), (15, 0));
/// ```
#[must_use]
pub fn scroll_offset_by(
    offset: usize,
    rows: i32,
    visible_rows: usize,
    num_rows: usize,
) -> (usize, i32) {
    let last_page = num_rows.saturating_sub(visible_rows.max(1));
    let start = offset.min(last_page);
    let wanted_rows = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
    let end = if rows < 0 {
        start.saturating_sub(wanted_rows)
    } else {
        start.saturating_add(wanted_rows).min(last_page)
    };
    let moved_rows = i32::try_from(end.abs_diff(start)).unwrap_or(i32::MAX);
    (end, moved_rows * rows.signum())
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, at least 79 unit tests and 13 doc tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add rectangles and the scrolling rules"
```

### Task 2: Splits

**Files:**

- Create: `src/layout/split.rs`, `src/layout/split/tests.rs`,
  `tests/settings.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/layout/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust
pub mod scroll;
```

with:

```rust
pub mod scroll;
pub mod split;
```

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust
pub use scroll::{first_row_to_show, scroll_offset_by};
```

with:

```rust
pub use scroll::{first_row_to_show, scroll_offset_by};
pub use split::{SplitAreas, SplitPane, SplitSettings, SplitSide, SplitState};
```

Create `crates/avandar-tui-widgets/src/layout/split/tests.rs`:

```rust
//! Tests for dividing an area, and for the focus.

use super::*;

const AREA: Rect = Rect::new(4, 2, 100, 30);

fn divide(settings: SplitSettings) -> (Rect, Rect) {
    let areas = SplitState::new(settings).areas(AREA);
    (areas.primary, areas.secondary)
}

#[test]
fn panes_are_side_by_side_and_equal_by_default() {
    let (primary, secondary) = divide(SplitSettings::default());
    assert_eq!(primary, Rect::new(4, 2, 50, 30));
    assert_eq!(secondary, Rect::new(54, 2, 50, 30));
}

#[test]
fn every_setting_moves_the_border() {
    let settings = SplitSettings::default()
        .with_primary_percent(30)
        .with_gutter(1)
        .with_primary_side(SplitSide::End);
    let (primary, secondary) = divide(settings.clone());
    assert_eq!(primary, Rect::new(74, 2, 30, 30));
    assert_eq!(secondary, Rect::new(4, 2, 69, 30));

    let (primary, secondary) = divide(settings.with_direction(Direction::Vertical));
    assert_eq!(primary, Rect::new(4, 23, 100, 9));
    assert_eq!(secondary, Rect::new(4, 2, 100, 20));
}

#[test]
fn a_share_is_kept_between_1_and_99() {
    for (percent, kept_percent) in [(0, 1), (1, 1), (99, 99), (100, 99), (u16::MAX, 99)] {
        let settings = SplitSettings::default().with_primary_percent(percent);
        assert_eq!(settings.primary_percent, kept_percent);
    }
    // The field is public, so a value may come in without the method.
    let settings = SplitSettings {
        primary_percent: 0,
        ..SplitSettings::default()
    };
    assert_eq!(divide(settings).0.width, 1);
}

#[test]
fn both_panes_are_there_for_as_long_as_the_area_has_two_cells() {
    for width in 0..12 {
        for gutter in 0..5 {
            for percent in [1, 50, 99] {
                let settings = SplitSettings::default()
                    .with_primary_percent(percent)
                    .with_gutter(gutter);
                let area = Rect::new(7, 0, width, 3);
                let areas = SplitState::new(settings).areas(area);
                assert_eq!(areas.primary.left(), area.left());
                assert_eq!(areas.secondary.right(), area.right());
                assert!(areas.primary.right() <= areas.secondary.left());
                assert_eq!(areas.primary.width > 0, width > 0);
                assert_eq!(areas.secondary.width > 0, width > 1);
            }
        }
    }
}

#[test]
fn the_focus_says_whether_it_moved() {
    let mut split = SplitState::new(SplitSettings::default());
    assert_eq!(split.focused_pane(), SplitPane::Primary);
    assert!(!split.focus(SplitPane::Primary));
    assert!(split.focus(SplitPane::Secondary));
    assert!(!split.focus_side(SplitSide::End));
    assert!(split.focus_side(SplitSide::Start));
    assert_eq!(split.focused_pane(), SplitPane::Primary);
}

#[test]
fn a_swap_moves_the_panes_and_not_the_focus() {
    let mut split = SplitState::new(SplitSettings::default().with_primary_percent(20));
    split.swap_sides();
    assert_eq!(split.focused_pane(), SplitPane::Primary);
    assert_eq!(split.pane_on(SplitSide::Start), SplitPane::Secondary);
    assert_eq!(split.pane_on(SplitSide::End), SplitPane::Primary);
    assert_eq!(split.areas(AREA).primary, Rect::new(84, 2, 20, 30));
    assert!(!split.focus_side(SplitSide::End));
    assert!(split.focus_side(SplitSide::Start));
    assert_eq!(split.focused_pane(), SplitPane::Secondary);
    split.swap_sides();
    assert_eq!(split.areas(AREA).primary, Rect::new(4, 2, 20, 30));
}
```

Create `crates/avandar-tui-widgets/tests/settings.rs`:

```rust
//! Every settings type can be made and read from another crate, which cannot
//! write one as a literal.
//!
//! A slice that adds such a type adds a test.

use avandar_tui_widgets::layout::{SplitSettings, SplitSide};
use ratatui::layout::Direction;

#[test]
fn split_settings() {
    let defaults = SplitSettings::default();
    assert_eq!(defaults.direction, Direction::Horizontal);
    assert_eq!(defaults.primary_percent, 50);
    assert_eq!(defaults.gutter, 0);
    assert_eq!(defaults.primary_side, SplitSide::Start);

    let settings = defaults
        .with_direction(Direction::Vertical)
        .with_primary_percent(30)
        .with_gutter(1)
        .with_primary_side(SplitSide::End);
    assert_eq!(settings.direction, Direction::Vertical);
    assert_eq!(settings.primary_percent, 30);
    assert_eq!(settings.gutter, 1);
    assert_eq!(settings.primary_side, SplitSide::End);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with ``error[E0583]: file not found for module `split` ``.

- [ ] **Step 3: Write the module**

In a very small area the gutter goes first, so that both panes keep a cell for
as long as there are two.

Create `crates/avandar-tui-widgets/src/layout/split.rs`:

```rust
//! Two panes beside or above each other, one of them with the focus.

use ratatui::layout::{Direction, Rect};

#[cfg(test)]
mod tests;

/// The two panes of a split, whichever side each is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitPane {
    /// The pane that has the focus at the start.
    Primary,
    /// The other one.
    Secondary,
}

/// A side of the screen: left or top, right or bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitSide {
    /// Left or top.
    Start,
    /// Right or bottom.
    End,
}

impl SplitSide {
    const fn opposite(self) -> Self {
        match self {
            Self::Start => Self::End,
            Self::End => Self::Start,
        }
    }
}

/// How a split divides its area.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitSettings {
    /// Whether the panes are side by side or stacked. Default: side by side.
    pub direction: Direction,
    /// The primary pane's share, 1 to 99. Default: 50.
    pub primary_percent: u16,
    /// Cells between the panes. Default: 0.
    pub gutter: u16,
    /// The side the primary pane starts on. Default: `Start`.
    pub primary_side: SplitSide,
}

impl Default for SplitSettings {
    fn default() -> Self {
        Self {
            direction: Direction::Horizontal,
            primary_percent: 50,
            gutter: 0,
            primary_side: SplitSide::Start,
        }
    }
}

impl SplitSettings {
    /// Side by side with `Horizontal`, stacked with `Vertical`.
    #[must_use]
    pub const fn with_direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    /// Kept between 1 and 99.
    #[must_use]
    pub const fn with_primary_percent(mut self, primary_percent: u16) -> Self {
        self.primary_percent = keep_percent(primary_percent);
        self
    }

    /// Cells between the panes.
    #[must_use]
    pub const fn with_gutter(mut self, gutter: u16) -> Self {
        self.gutter = gutter;
        self
    }

    /// The side the primary pane starts on.
    #[must_use]
    pub const fn with_primary_side(mut self, primary_side: SplitSide) -> Self {
        self.primary_side = primary_side;
        self
    }
}

const fn keep_percent(percent: u16) -> u16 {
    match percent {
        0 => 1,
        1..=99 => percent,
        _ => 99,
    }
}

/// Where the two panes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitAreas {
    /// The primary pane.
    pub primary: Rect,
    /// The secondary pane.
    pub secondary: Rect,
}

/// Two panes, which one has the focus, and which side each is on.
#[derive(Debug, Clone)]
pub struct SplitState {
    settings: SplitSettings,
    primary_side: SplitSide,
    focused_pane: SplitPane,
}

impl SplitState {
    /// The primary pane has the focus.
    #[must_use]
    pub const fn new(settings: SplitSettings) -> Self {
        Self {
            primary_side: settings.primary_side,
            settings,
            focused_pane: SplitPane::Primary,
        }
    }

    /// The panes inside `area`.
    ///
    /// Each pane keeps one cell for as long as there are two, before the
    /// gutter gets any. A single cell is the primary pane's.
    #[must_use]
    pub fn areas(&self, area: Rect) -> SplitAreas {
        let is_horizontal = self.settings.direction == Direction::Horizontal;
        let length = if is_horizontal {
            area.width
        } else {
            area.height
        };
        let (primary_length, gutter) = divide_length(
            length,
            self.settings.gutter,
            keep_percent(self.settings.primary_percent),
        );
        let secondary_length = length - gutter - primary_length;
        let (primary_start, secondary_start) = match self.primary_side {
            SplitSide::Start => (0, primary_length + gutter),
            SplitSide::End => (secondary_length + gutter, 0),
        };
        let cut = |start: u16, length: u16| {
            if is_horizontal {
                Rect::new(area.x + start, area.y, length, area.height)
            } else {
                Rect::new(area.x, area.y + start, area.width, length)
            }
        };
        SplitAreas {
            primary: cut(primary_start, primary_length),
            secondary: cut(secondary_start, secondary_length),
        }
    }

    /// The pane that has the focus.
    #[must_use]
    pub const fn focused_pane(&self) -> SplitPane {
        self.focused_pane
    }

    /// The pane on that side of the screen now.
    #[must_use]
    pub fn pane_on(&self, side: SplitSide) -> SplitPane {
        if side == self.primary_side {
            SplitPane::Primary
        } else {
            SplitPane::Secondary
        }
    }

    /// Give `pane` the focus. Returns whether the focus moved.
    pub fn focus(&mut self, pane: SplitPane) -> bool {
        let has_moved = pane != self.focused_pane;
        self.focused_pane = pane;
        has_moved
    }

    /// Focus the pane on that side of the screen, after any swap. Returns
    /// whether the focus moved, so an app can hand the key on when it did not.
    pub fn focus_side(&mut self, side: SplitSide) -> bool {
        self.focus(self.pane_on(side))
    }

    /// Exchange the sides. The focus stays with its pane.
    pub const fn swap_sides(&mut self) {
        self.primary_side = self.primary_side.opposite();
    }
}

/// The cells of the primary pane and of the gutter in `length` cells.
fn divide_length(length: u16, gutter: u16, primary_percent: u16) -> (u16, u16) {
    let gutter = gutter.min(length.saturating_sub(2));
    let panes = length - gutter;
    if panes < 2 {
        return (panes, gutter);
    }
    let share = (u32::from(panes) * u32::from(primary_percent) + 50) / 100;
    let share = u16::try_from(share).unwrap_or(panes);
    (share.clamp(1, panes - 1), gutter)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, at least 85 unit tests and 1 in `settings`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add split panes with a focus"
```

### Task 3: Modals and frames

**Files:**

- Create: `src/layout/modal.rs`, `src/layout/frame.rs`,
  `src/layout/modal/tests.rs`, `src/layout/frame/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/layout/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust

pub mod rect;
```

with:

```rust

pub mod frame;
pub mod modal;
pub mod rect;
```

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust

pub use rect::{centered_rect, inset_rect};
```

with:

```rust

pub use frame::{DrawerAreas, FrameAreas, Panel, split_columns, split_drawer, split_frame};
pub use modal::ModalHost;
pub use rect::{centered_rect, inset_rect};
```

Create `crates/avandar-tui-widgets/src/layout/modal/tests.rs`:

```rust
//! Tests for the one open modal.

use super::*;

#[test]
fn a_second_modal_is_given_back_and_the_first_stays() {
    let mut host = ModalHost::default();
    assert!(!host.is_open());
    assert_eq!(host.open("help"), Ok(()));
    assert_eq!(host.open("rename"), Err("rename"));
    assert_eq!(host.modal(), Some(&"help"));
}

#[test]
fn replacing_returns_what_was_open() {
    let mut host = ModalHost::new();
    assert_eq!(host.replace("help"), None);
    assert_eq!(host.replace("rename"), Some("help"));
    assert_eq!(host.close(), Some("rename"));
    assert_eq!(host.close(), None);
}

#[test]
fn an_open_modal_can_be_changed_and_put_back() {
    let mut host = ModalHost::new();
    host.replace(vec![1]);
    host.modal_mut().expect("it is open").push(2);
    let mut taken = host.close().expect("it is open");
    assert!(host.modal_mut().is_none());
    taken.push(3);
    host.replace(taken);
    assert_eq!(host.modal(), Some(&vec![1, 2, 3]));
}
```

Create `crates/avandar-tui-widgets/src/layout/frame/tests.rs`:

```rust
//! Tests for the parts of a frame, and for the border of a panel.

use ratatui::buffer::{Buffer, Cell};
use ratatui::style::Modifier;
use ratatui::widgets::Widget;

use super::*;
use crate::style::Palette;
use crate::style::glyph::find_unmeasured_glyph;

const fn rows(height: u16) -> Rect {
    Rect::new(3, 5, 20, height)
}

fn frame_heights(height: u16) -> (u16, u16, u16) {
    let areas = split_frame(rows(height), 2, 1, 3);
    (areas.header.height, areas.body.height, areas.footer.height)
}

#[test]
fn a_short_frame_gives_up_the_footer_then_the_header_then_the_body() {
    assert_eq!(frame_heights(10), (2, 7, 1));
    assert_eq!(frame_heights(6), (2, 3, 1));
    assert_eq!(frame_heights(5), (2, 3, 0));
    assert_eq!(frame_heights(4), (1, 3, 0));
    assert_eq!(frame_heights(3), (0, 3, 0));
    assert_eq!(frame_heights(1), (0, 1, 0));
    assert_eq!(frame_heights(0), (0, 0, 0));
}

#[test]
fn the_parts_of_a_frame_follow_each_other() {
    for height in 0..12 {
        for min_body_rows in 0..6 {
            let area = rows(height);
            let areas = split_frame(area, 2, 3, min_body_rows);
            assert_eq!(areas.header.top(), area.top());
            assert_eq!(areas.header.bottom(), areas.body.top());
            assert_eq!(areas.body.bottom(), areas.footer.top());
            assert_eq!(areas.footer.bottom(), area.bottom());
        }
    }
}

#[test]
fn a_drawer_is_as_tall_as_it_wants_while_there_are_rows_to_give() {
    let drawer_heights: Vec<u16> = (0..=8)
        .map(|height| split_drawer(rows(height), 4, 3).drawer.height)
        .collect();
    assert_eq!(drawer_heights, [0, 0, 0, 0, 1, 2, 3, 4, 4]);

    let areas = split_drawer(rows(8), 4, 3);
    assert_eq!(areas.main, Rect::new(3, 5, 20, 4));
    assert_eq!(areas.drawer, Rect::new(3, 9, 20, 4));
}

#[test]
fn columns_are_equal_and_end_at_the_edge() {
    let area = Rect::new(3, 5, 81, 4);
    let (left, right) = split_columns(area, 80, 2);
    assert_eq!(left, Rect::new(3, 5, 39, 4));
    assert_eq!(right, Some(Rect::new(45, 5, 39, 4)));
}

#[test]
fn an_area_too_narrow_for_two_columns_is_one() {
    let area = Rect::new(3, 5, 79, 4);
    assert_eq!(split_columns(area, 80, 2), (area, None));
    for width in 0..4 {
        let area = Rect::new(3, 5, width, 4);
        assert_eq!(split_columns(area, 0, 2), (area, None));
    }
}

fn draw_panel(panel: &Panel, width: u16, theme: &Theme) -> Buffer {
    let area = Rect::new(0, 0, width, 3);
    let mut buffer = Buffer::empty(area);
    panel.to_block(width, theme).render(area, &mut buffer);
    buffer
}

fn drawn_rows(buffer: &Buffer) -> Vec<String> {
    let width = usize::from(buffer.area.width);
    let symbols: Vec<&str> = buffer.content().iter().map(Cell::symbol).collect();
    symbols.chunks(width).map(<[&str]>::concat).collect()
}

#[test]
fn the_focus_changes_the_weight_of_the_border_and_not_only_its_color() {
    let theme = Theme::from_palette(Palette::NoColor);
    let panel = Panel::new("Menu").with_hint("Alt+Left");
    assert_eq!(
        drawn_rows(&draw_panel(&panel, 14, &theme)),
        ["┌ Menu ──────┐", "│            │", "└ Alt+Left ──┘"]
    );
    assert_eq!(
        drawn_rows(&draw_panel(&panel.with_focus(true), 14, &theme)),
        ["┏ Menu ━━━━━━┓", "┃            ┃", "┗ Alt+Left ━━┛"]
    );
}

#[test]
fn title_and_hint_are_cut_to_the_border() {
    let theme = Theme::from_palette(Palette::NoColor);
    let panel = Panel::new("\u{6F22}\u{5B57}\u{1F44D}\u{1F3FD} long").with_hint("");
    let top_row = |width| drawn_rows(&draw_panel(&panel, width, &theme))[0].clone();
    // The second cell of a wide character is a cell without text of its own.
    assert_eq!(top_row(9).replace(' ', ""), "┌\u{6F22}\u{5B57}…┐");
    assert_eq!(top_row(5), "┌ … ┐");
    assert_eq!(top_row(4), "┌──┐");
    assert_eq!(top_row(2), "┌┐");
}

#[test]
fn the_border_does_not_shine_through_the_title() {
    let theme = Theme::from_palette(Palette::Unknown)
        .with_role(Role::Muted, Style::new().fg(Color::Blue).dim())
        .with_role(Role::Heading, Style::new().bold());
    let buffer = draw_panel(&Panel::new("Menu"), 14, &theme);
    let title = &buffer[(2, 0)];
    assert_eq!((title.fg, title.modifier), (Color::Reset, Modifier::BOLD));
    let border = &buffer[(12, 0)];
    assert_eq!((border.fg, border.modifier), (Color::Blue, Modifier::DIM));
}

#[test]
fn borders_are_drawn_with_measured_glyphs() {
    let theme = Theme::from_palette(Palette::NoColor);
    for is_focused in [false, true] {
        let panel = Panel::new("a long title").with_focus(is_focused);
        for row in drawn_rows(&draw_panel(&panel, 8, &theme)) {
            assert_eq!(find_unmeasured_glyph(&row), None, "{row}");
        }
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with `error[E0583]: file not found for module` for `frame` and
`modal`.

- [ ] **Step 3: Write the two modules**

ratatui draws the title of a block over its border and keeps what the title's
style does not set. `create_border_text` clears it, so a dim border does not dim
the title.

Create `crates/avandar-tui-widgets/src/layout/modal.rs`:

```rust
//! One place for the window that is on top.

#[cfg(test)]
mod tests;

/// At most one modal, owned by one field of the app.
///
/// `M` is the app's enum of modals.
///
/// ```
/// use avandar_tui_widgets::layout::ModalHost;
///
/// enum Modal {
///     Help,
///     Rename(String),
/// }
///
/// let mut host = ModalHost::new();
/// assert!(host.open(Modal::Rename("notes".to_owned())).is_ok());
/// // Nothing is lost when a second one asks to open.
/// assert!(host.open(Modal::Help).is_err());
/// assert!(matches!(host.close(), Some(Modal::Rename(name)) if name == "notes"));
/// assert!(!host.is_open());
/// ```
#[derive(Debug, Clone)]
pub struct ModalHost<M> {
    modal: Option<M>,
}

impl<M> ModalHost<M> {
    /// A host with nothing open.
    #[must_use]
    pub const fn new() -> Self {
        Self { modal: None }
    }

    /// Whether a modal is open, and so takes every key.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.modal.is_some()
    }

    /// The open modal.
    #[must_use]
    pub const fn modal(&self) -> Option<&M> {
        self.modal.as_ref()
    }

    /// The open modal, to hand it a key.
    #[must_use]
    pub const fn modal_mut(&mut self) -> Option<&mut M> {
        self.modal.as_mut()
    }

    /// Open `modal` when nothing is open.
    ///
    /// # Errors
    ///
    /// Gives `modal` back when another one is open.
    pub fn open(&mut self, modal: M) -> Result<(), M> {
        if self.is_open() {
            return Err(modal);
        }
        self.modal = Some(modal);
        Ok(())
    }

    /// Open `modal` whatever is open, and return what was.
    pub const fn replace(&mut self, modal: M) -> Option<M> {
        self.modal.replace(modal)
    }

    /// Close and return what was open. The app may act on it with its whole
    /// state in hand and [`replace`](Self::replace) it afterwards.
    pub const fn close(&mut self) -> Option<M> {
        self.modal.take()
    }
}

impl<M> Default for ModalHost<M> {
    fn default() -> Self {
        Self::new()
    }
}
```

Create `crates/avandar-tui-widgets/src/layout/frame.rs`:

```rust
//! The parts of a screen, from a header to a footer, and the border of a
//! panel.

use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, BorderType};

use crate::style::fit::truncate_to_width;
use crate::style::theme::{Role, Theme};

#[cfg(test)]
mod tests;

/// Where the parts of a frame are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameAreas {
    /// The rows at the top.
    pub header: Rect,
    /// What is left between the two.
    pub body: Rect,
    /// The rows at the bottom.
    pub footer: Rect,
}

/// Header, body and footer from top to bottom. When the area is too short,
/// the footer gives up its rows first, then the header, so the body keeps
/// `min_body_rows` for as long as it can.
#[must_use]
pub fn split_frame(
    area: Rect,
    header_rows: u16,
    footer_rows: u16,
    min_body_rows: u16,
) -> FrameAreas {
    let spare_rows = area.height.saturating_sub(min_body_rows);
    let header_rows = header_rows.min(spare_rows);
    let footer_rows = footer_rows.min(spare_rows - header_rows);
    let (header, rest) = cut_rows(area, header_rows);
    let (body, footer) = cut_rows(rest, rest.height - footer_rows);
    FrameAreas {
        header,
        body,
        footer,
    }
}

/// Where a drawer and what is above it are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerAreas {
    /// What is above the drawer.
    pub main: Rect,
    /// The drawer. Empty when it wants no rows or there are none to give.
    pub drawer: Rect,
}

/// A drawer at the bottom, as tall as its content wants, that never leaves
/// `main` fewer than `min_main_rows` while there are rows to give.
#[must_use]
pub fn split_drawer(area: Rect, wanted_rows: u16, min_main_rows: u16) -> DrawerAreas {
    let drawer_rows = wanted_rows.min(area.height.saturating_sub(min_main_rows));
    let (main, drawer) = cut_rows(area, area.height - drawer_rows);
    DrawerAreas { main, drawer }
}

/// The first `num_rows` rows of `area`, and the rest.
const fn cut_rows(area: Rect, num_rows: u16) -> (Rect, Rect) {
    let top = Rect {
        height: num_rows,
        ..area
    };
    let bottom = Rect {
        y: area.y + num_rows,
        height: area.height - num_rows,
        ..area
    };
    (top, bottom)
}

/// Two equal columns with a gutter, or the whole area and `None` when it is
/// narrower than `min_width`.
///
/// An odd cell left over widens the gutter, so the right column ends at the
/// edge. An area with no room for two columns stays whole at any `min_width`.
#[must_use]
pub const fn split_columns(area: Rect, min_width: u16, gutter: u16) -> (Rect, Option<Rect>) {
    let width = area.width.saturating_sub(gutter) / 2;
    if area.width < min_width || width == 0 {
        return (area, None);
    }
    let left = Rect { width, ..area };
    let right = Rect {
        x: area.right() - width,
        ..left
    };
    (left, Some(right))
}

/// A panel's border: heavy and `Accent` with the focus, light and `Muted`
/// without, so the difference does not depend on color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    title: String,
    hint: Option<String>,
    is_focused: bool,
}

impl Panel {
    /// A panel without the focus. An empty title draws none.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            hint: None,
            is_focused: false,
        }
    }

    /// Shown at the bottom of the border.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Whether the panel has the focus.
    #[must_use]
    pub const fn with_focus(mut self, is_focused: bool) -> Self {
        self.is_focused = is_focused;
        self
    }

    /// The block, for `Block::inner` and for drawing. Title and hint are cut
    /// to `width`.
    ///
    /// ```
    /// use avandar_tui_widgets::Theme;
    /// use avandar_tui_widgets::layout::Panel;
    /// use ratatui::layout::Rect;
    ///
    /// let theme = Theme::from_background(None, false);
    /// let area = Rect::new(0, 0, 40, 10);
    /// let block = Panel::new("Reports")
    ///     .with_focus(true)
    ///     .to_block(area.width, &theme);
    /// assert_eq!(block.inner(area), Rect::new(1, 1, 38, 8));
    /// ```
    #[must_use]
    pub fn to_block(&self, width: u16, theme: &Theme) -> Block<'static> {
        let (border_type, role) = if self.is_focused {
            (BorderType::Thick, Role::Accent)
        } else {
            (BorderType::Plain, Role::Muted)
        };
        let border_style = theme.style(role);
        let to_title = |text: &str, role: Role| {
            create_border_text(text, width, border_style, theme.style(role))
        };
        let mut block = Block::bordered()
            .border_type(border_type)
            .border_style(border_style);
        if let Some(title) = to_title(&self.title, Role::Heading) {
            block = block.title_top(title);
        }
        let hint = self.hint.as_deref().unwrap_or_default();
        if let Some(hint) = to_title(hint, Role::Muted) {
            block = block.title_bottom(hint);
        }
        block
    }
}

/// `text` between two spaces, for a border `width` cells wide, or `None` when
/// no cell of it fits.
fn create_border_text(
    text: &str,
    width: u16,
    border_style: Style,
    style: Style,
) -> Option<Span<'static>> {
    // Two corners and the two spaces.
    let text = truncate_to_width(text, usize::from(width.saturating_sub(4)));
    // ratatui draws the text over the border, which would shine through.
    let clean = Style::new()
        .fg(Color::Reset)
        .remove_modifier(border_style.add_modifier);
    (!text.is_empty()).then(|| Span::styled(format!(" {text} "), clean.patch(style)))
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, at least 97 unit tests and 15 doc tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add the modal host, frames and panels"
```

### Task 4: Tabs

The first part that draws. It brings the private `draw` module and the test
every later part is held to.

**Files:**

- Create: `src/draw.rs`, `src/draw/tests.rs`, `src/layout/tabs.rs`,
  `src/layout/tabs/strip.rs`, `src/layout/tabs/tests.rs`,
  `src/layout/tabs/strip/tests.rs`, `tests/layout.rs`,
  `tests/support/drawing.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `src/lib.rs`, `src/layout/mod.rs`, `src/style/mod.rs`,
  `tests/settings.rs`, `tests/app_theme.rs`
- Delete: `tests/support/mod.rs`

- [ ] **Step 1: Write the failing tests**

An integration test is a crate of its own, and warns about a shared function it
does not use. So each one names the files of `tests/support/` it needs, and
`mod.rs` goes.

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust

mod error;
```

with:

```rust

mod draw;
mod error;
```

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust
pub mod split;
```

with:

```rust
pub mod split;
pub mod tabs;
```

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust
pub use split::{SplitAreas, SplitPane, SplitSettings, SplitSide, SplitState};
```

with:

```rust
pub use split::{SplitAreas, SplitPane, SplitSettings, SplitSide, SplitState};
pub use tabs::{Tab, TabId, TabIds, TabStripSettings, TabsState};
```

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
mod corpus;
```

with:

```rust
pub(crate) mod corpus;
```

Use the three-cell check below as an independent regression. A whole
span containing U+0644 U+0627 can measure one cell while its graphemes
occupy two. A comparison with `Line::render` or `Text::render` alone
can hide an overwritten second cell. Run the focused test with the
original `line.render(row, buffer)` first. Expect X in column 1. Then
use `Buffer::set_line`, which advances by the cells actually written.
Keep the existing broad comparisons for ordinary rows.

Run `cargo test -p avandar-tui-widgets --lib layout_cells_follow_graphemes`
before and after changing `LinesWidget` in Step 3. Check actual cells in
this layer. The source offset checks belong to the wrapper and document.

Create `crates/avandar-tui-widgets/src/draw/tests.rs`:

```rust
//! Tests for drawing lines and joining spans.

use ratatui::style::Stylize;

use super::*;

#[test]
fn layout_cells_follow_graphemes() {
    use ratatui::style::Color;
    for line in [
        Line::from(vec!["\u{0644}\u{0627}".red(), "X".blue()]),
        Line::from(vec!["\u{0644}".red(), "\u{0627}".red(), "X".blue()]),
    ] {
        let area = Rect::new(0, 0, 3, 1);
        let mut buffer = Buffer::empty(area);
        LinesWidget(|_| vec![line]).render(area, &mut buffer);
        for (column, symbol) in [(0, "\u{0644}"), (1, "\u{0627}"), (2, "X")] {
            assert_eq!(buffer[(column, 0)].symbol(), symbol);
            let expected = if column == 2 { Color::Blue } else { Color::Red };
            assert_eq!(buffer[(column, 0)].fg, expected);
        }
    }
}

#[test]
fn a_widget_draws_one_line_per_row_and_stops_at_its_area() {
    let mut buffer = Buffer::filled(Rect::new(0, 0, 4, 3), ratatui::buffer::Cell::new("."));
    let widget = LinesWidget(|size: Size| {
        assert_eq!(size, Size::new(2, 2));
        vec![Line::from("ab"), Line::from("cd"), Line::from("ef")]
    });
    widget.render(Rect::new(1, 1, 2, 2), &mut buffer);
    assert_eq!(buffer, Buffer::with_lines(["....", ".ab.", ".cd."]));
}

#[test]
fn an_area_outside_the_buffer_draws_what_fits() {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 1));
    let widget = LinesWidget(|size: Size| vec![Line::from("x".repeat(size.width.into())); 9]);
    widget.render(Rect::new(1, 0, 50, 50), &mut buffer);
    assert_eq!(buffer, Buffer::with_lines([" x"]));
}

#[test]
fn neighbors_with_equal_styles_are_one_span() {
    let mut spans = Vec::new();
    for (text, style) in [
        ("a", Style::new().bold()),
        ("", Style::new().red()),
        ("b", Style::new().bold()),
        ("c", Style::new()),
    ] {
        push_text(&mut spans, text, style);
    }
    assert_eq!(spans, ["ab".bold(), "c".into()]);
}
```

Create `crates/avandar-tui-widgets/src/layout/tabs/tests.rs`:

```rust
//! Tests for ids, and for adding, closing and selecting tabs.

use std::collections::HashSet;

use super::*;

/// Tabs with the ids 0 to `num_tabs` - 1, the first one active.
fn create_tabs(num_tabs: u8) -> TabsState<u8> {
    let mut tabs = TabsState::new(Tab::new(0, "tab 0"));
    for id in 1..num_tabs {
        assert!(tabs.insert(Tab::new(id, format!("tab {id}"))));
    }
    tabs
}

fn ids(tabs: &TabsState<u8>) -> Vec<u8> {
    tabs.tabs().iter().map(|tab| tab.id).collect()
}

#[test]
fn ids_never_repeat_and_run_out_with_an_error() {
    let mut source = TabIds::new();
    let issued: Vec<TabId> = (0..100)
        .map(|_| source.issue().expect("ids left"))
        .collect();
    assert_eq!(issued.iter().collect::<HashSet<_>>().len(), 100);

    let mut source = TabIds {
        num_issued: u64::MAX - 1,
    };
    assert_eq!(source.issue().expect("the last id"), TabId(u64::MAX - 1));
    for _ in 0..3 {
        assert!(matches!(source.issue(), Err(WidgetsError::TabIdsExhausted)));
    }
}

#[test]
fn a_new_tab_goes_last_and_does_not_take_the_focus() {
    let mut tabs = create_tabs(2);
    assert!(tabs.insert(Tab::new(7, "seven")));
    assert_eq!(ids(&tabs), [0, 1, 7]);
    assert_eq!((tabs.active_id(), tabs.active_index()), (&0, 0));
    assert!(!tabs.insert(Tab::new(7, "again")));
    assert_eq!(tabs.tabs()[2].label, "seven");
}

#[test]
fn closing_the_active_tab_selects_the_one_before_it() {
    for (closed, active_id, active_index) in [(0, 1, 0), (1, 0, 0), (3, 2, 2)] {
        let mut tabs = create_tabs(4);
        tabs.select(&closed);
        assert_eq!(tabs.close(&closed).map(|tab| tab.id), Some(closed));
        assert_eq!(tabs.active_id(), &active_id);
        assert_eq!(tabs.active_index(), active_index);
    }
}

#[test]
fn closing_another_tab_keeps_the_active_one() {
    for closed in [0, 1, 3] {
        let mut tabs = create_tabs(4);
        tabs.select(&2);
        assert!(tabs.close(&closed).is_some());
        assert_eq!(tabs.active_id(), &2);
    }
}

#[test]
fn some_tabs_cannot_be_closed() {
    let mut tabs = TabsState::new(Tab::permanent(0, "Main"));
    tabs.insert(Tab::new(1, "notes"));
    assert_eq!(tabs.close(&0), None);
    assert_eq!(tabs.close(&9), None);
    assert!(tabs.close(&1).is_some());

    let mut only_tab = create_tabs(1);
    assert_eq!(only_tab.close(&0), None);
    assert_eq!(ids(&only_tab), [0]);
}

#[test]
fn a_tab_is_renamed_by_its_id() {
    let mut tabs = create_tabs(2);
    assert!(tabs.rename(&1, "notes"));
    assert!(!tabs.rename(&9, "nothing"));
    assert_eq!(tabs.tabs()[1].label, "notes");
}

#[test]
fn another_set_keeps_the_active_tab_when_it_can() {
    let mut tabs = create_tabs(3);
    tabs.select(&2);
    assert!(tabs.replace_tabs(vec![Tab::new(2, "two"), Tab::new(5, "five")]));
    assert_eq!((tabs.active_id(), tabs.active_index()), (&2, 0));
    assert!(tabs.replace_tabs(vec![Tab::new(8, "eight"), Tab::new(9, "nine")]));
    assert_eq!(tabs.active_id(), &8);

    assert!(!tabs.replace_tabs(Vec::new()));
    assert!(!tabs.replace_tabs(vec![Tab::new(1, "a"), Tab::new(1, "b")]));
    assert_eq!(ids(&tabs), [8, 9]);
}

#[test]
fn selecting_says_whether_the_active_tab_changed() {
    let mut tabs = create_tabs(3);
    assert!(tabs.select(&1));
    assert!(!tabs.select(&1));
    assert!(!tabs.select(&9));
    assert!(tabs.select_number(3));
    assert!(!tabs.select_number(3));
    assert!(!tabs.select_number(0));
    assert!(!tabs.select_number(4));
    assert_eq!(tabs.active_index(), 2);
}

#[test]
fn moving_by_tabs_wraps_at_both_ends() {
    for (steps, active_index) in [
        (1, 2),
        (2, 0),
        (-1, 0),
        (-2, 2),
        (-31, 0),
        (i32::MAX, 2),
        (i32::MIN, 2),
    ] {
        let mut tabs = create_tabs(3);
        tabs.select(&1);
        assert!(tabs.cycle(steps));
        assert_eq!(tabs.active_index(), active_index, "{steps}");
    }
    assert!(!create_tabs(3).cycle(6));
    assert!(!create_tabs(1).cycle(1));
}
```

Create `crates/avandar-tui-widgets/src/layout/tabs/strip/tests.rs`:

```rust
//! Tests for the row of tabs, and for what is shown of a wide one.

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::*;
use crate::layout::tabs::TabsState;
use crate::style::corpus::CLUSTERS;
use crate::style::glyph::find_unmeasured_glyph;
use crate::style::theme::Palette;
use crate::style::width::WidthLimit;

const THEME: Theme = Theme::from_palette(Palette::NoColor);

/// ` 1 Main  2 notes  3 reports  4 mail `, with this tab active.
fn create_tabs(active_index: usize) -> TabsState<usize> {
    let mut tabs = TabsState::new(Tab::new(0, "Main"));
    for (index, label) in ["notes", "reports", "mail"].into_iter().enumerate() {
        tabs.insert(Tab::new(index + 1, label));
    }
    tabs.select(&active_index);
    tabs
}

fn row(tabs: &TabsState<usize>, width: u16) -> String {
    let lines = tabs.to_lines(WidthLimit::Cells(width), &THEME);
    assert_eq!(lines.len(), 1);
    lines[0].to_string()
}

fn draw(tabs: &mut TabsState<usize>, width: u16) -> String {
    let area = Rect::new(0, 0, width, 1);
    let mut buffer = Buffer::empty(area);
    tabs.to_widget_mut(&THEME).render(area, &mut buffer);
    buffer.content().iter().map(Cell::symbol).collect()
}

#[test]
fn a_strip_that_fits_is_shown_whole() {
    let whole = " 1 Main  2 notes  3 reports  4 mail ";
    assert_eq!(row(&create_tabs(0), 36), whole);
    assert_eq!(row(&create_tabs(3), 80), whole);
    assert_eq!(
        create_tabs(0).to_lines(WidthLimit::Cells(0), &THEME).len(),
        0
    );
}

#[test]
fn a_prefix_and_a_separator_make_a_row_of_views() {
    let mut views = TabsState::new(Tab::new(0, "list"));
    views.insert(Tab::new(1, "board"));
    let views = views.with_settings(
        TabStripSettings::default()
            .with_numbers(false)
            .with_separator(" · ")
            .with_prefix("view"),
    );
    assert_eq!(row(&views, 40), "view · list · board");
}

#[test]
fn the_active_label_stands_out_and_the_rest_is_muted() {
    let theme = Theme::from_palette(Palette::Dark);
    let muted = theme.style(Role::Muted);
    let active = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let lines = create_tabs(1).to_lines(WidthLimit::Cells(80), &theme);
    assert_eq!(
        lines[0].spans,
        [
            Span::styled(" 1 Main  2 ", muted),
            Span::styled("notes", active),
            Span::styled("  3 reports  4 mail ", muted),
        ]
    );
}

#[test]
fn a_strip_one_cell_too_narrow_is_marked_at_the_cut_end() {
    assert_eq!(
        row(&create_tabs(0), 35),
        " 1 Main  2 notes  3 reports  4 mai…"
    );
    assert_eq!(
        row(&create_tabs(3), 35),
        "… Main  2 notes  3 reports  4 mail "
    );
}

#[test]
fn the_active_tab_is_whole_between_two_cut_ends() {
    assert_eq!(row(&create_tabs(0), 12), " 1 Main  2 …");
    assert_eq!(row(&create_tabs(1), 12), "…n  2 notes…");
    assert_eq!(row(&create_tabs(3), 8), "…4 mail ");
}

#[test]
fn an_active_tab_that_does_not_fit_is_shown_from_its_start() {
    assert_eq!(row(&create_tabs(2), 6), "…3 re…");
    assert_eq!(row(&create_tabs(1), 3), "…2…");
    assert_eq!(row(&create_tabs(1), 2), "……");
    assert_eq!(row(&create_tabs(1), 1), "…");
    assert_eq!(row(&create_tabs(0), 1), "…");
}

#[test]
fn a_wide_character_at_a_cut_end_leaves_a_space() {
    let mut tabs = create_tabs(0);
    tabs.rename(&0, "\u{6F22}\u{5B57}\u{6F22}\u{5B57}");
    tabs.rename(&1, "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} team");
    assert_eq!(row(&tabs, 7), " 1 \u{6F22} …");
    assert_eq!(row(&tabs, 8), " 1 \u{6F22}\u{5B57}…");
    tabs.select(&1);
    assert_eq!(row(&tabs, 13), "…  2 \u{1F468} team…");
    assert_eq!(row(&tabs, 14), "…   2 \u{1F468} team…");
}

#[test]
fn any_label_at_any_width_keeps_the_row_in_its_width() {
    for label in CLUSTERS {
        let mut tabs = create_tabs(0);
        for id in 0..4 {
            tabs.rename(&id, format!("{label}{label}x{label}"));
        }
        for width in 1..40 {
            for active_index in [0, 3, 1, 2] {
                tabs.select(&active_index);
                draw(&mut tabs, width);
                let row = row(&tabs, width);
                assert!(cell_width(&row) <= width.into(), "{row}");
            }
        }
    }
}

#[test]
fn without_a_width_the_labels_are_as_they_were_given() {
    let mut tabs = create_tabs(0);
    let label = "\u{2764}\u{FE0F}\u{200B}\t\u{1F468}\u{200D}\u{1F469}";
    tabs.rename(&1, label);
    let lines = tabs.to_lines(WidthLimit::Natural, &THEME);
    assert_eq!(
        lines[0].to_string(),
        format!(" 1 Main  2 {label}  3 reports  4 mail ")
    );
}

#[test]
fn moving_between_visible_tabs_does_not_shift_the_strip() {
    let mut tabs = create_tabs(0);
    let first = draw(&mut tabs, 20);
    tabs.select(&1);
    assert_eq!(draw(&mut tabs, 20), first);
    tabs.select(&3);
    let last = draw(&mut tabs, 20);
    assert_ne!(last, first);
    tabs.select(&2);
    assert_eq!(draw(&mut tabs, 20), last);
}

#[test]
fn a_wider_row_leaves_no_blank_at_the_end() {
    let mut tabs = create_tabs(3);
    draw(&mut tabs, 8);
    assert!(draw(&mut tabs, 30).ends_with("4 mail "));
    assert!(draw(&mut tabs, 36).starts_with(" 1 Main"));
}

#[test]
fn the_mark_is_a_measured_glyph() {
    assert_eq!(find_unmeasured_glyph(CUT_MARK), None);
}
```

Create `crates/avandar-tui-widgets/tests/support/drawing.rs`:

```rust
//! What every part that draws lines is held to.

use avandar_tui_widgets::{Palette, Theme};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::themes::{ANSWERS, create_app_theme};

/// Calls `check` for every size from 0 by 0 to 40 by 12, and for a few sizes
/// with every theme.
pub fn for_each_theme_and_size(mut check: impl FnMut(&Theme, Size)) {
    let themes = create_themes();
    for width in 0..=40 {
        for height in 0..=12 {
            check(&themes[0], Size::new(width, height));
        }
    }
    for theme in &themes {
        for (width, height) in [(0, 0), (1, 1), (7, 9), (23, 2), (40, 12)] {
            check(theme, Size::new(width, height));
        }
    }
}

/// The plain theme of every palette, and the ones of an app with a look of its
/// own.
fn create_themes() -> Vec<Theme> {
    let plain = [
        Palette::Dark,
        Palette::Light,
        Palette::Unknown,
        Palette::NoColor,
    ];
    let app_themes = ANSWERS
        .map(|(background, is_color_disabled, _)| create_app_theme(background, is_color_disabled));
    let plain = plain.map(Theme::from_palette);
    plain.into_iter().chain(app_themes).collect()
}

/// Checks that no line is wider than `size`, and that `widget` draws the first
/// rows of `lines`, cell by cell, and touches nothing outside its area.
pub fn assert_draws_lines(widget: impl Widget, lines: &[Line<'_>], size: Size) {
    let area = Rect::new(2, 1, size.width, size.height);
    let screen = Rect::new(0, 0, size.width + 4, size.height + 2);
    let mut expected = Buffer::filled(screen, Cell::new("~"));
    for (row, line) in area.rows().zip(lines) {
        let room = Rect::new(0, 0, size.width + 9, 1);
        let mut wide = Buffer::filled(room, Cell::new("~"));
        line.render(room, &mut wide);
        let outside = &wide.content()[usize::from(size.width)..];
        assert!(
            outside.iter().all(|cell| cell.symbol() == "~"),
            "{line:?} is wider than {size}"
        );
        line.render(row, &mut expected);
    }
    let mut drawn = Buffer::filled(screen, Cell::new("~"));
    widget.render(area, &mut drawn);
    assert_eq!(drawn, expected);
}
```

Create `crates/avandar-tui-widgets/tests/layout.rs`:

```rust
//! Every part of `layout` that draws: its widget draws its lines and nothing
//! else, at every size, in every palette and with an app's own look.

mod support {
    pub mod drawing;
    pub mod themes;
}

use avandar_tui_widgets::layout::{Tab, TabStripSettings, TabsState};
use avandar_tui_widgets::style::WidthLimit;
use support::drawing::{assert_draws_lines, for_each_theme_and_size};

/// Wide, combining, joined and invisible text, and a line break.
const TEXTS: [&str; 4] = [
    "",
    "plain words that go on",
    "\u{6F22}\u{5B57} cafe\u{301} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "tab\tand\nbreak \u{2764}\u{FE0F}\u{200B}",
];

#[test]
fn a_tab_strip_draws_its_row() {
    let mut tabs = TabsState::new(Tab::permanent(0, TEXTS[0]));
    for (id, text) in TEXTS.into_iter().enumerate().skip(1) {
        tabs.insert(Tab::new(id, text));
    }
    let settings = TabStripSettings::default().with_prefix("\u{5B57}\u{200B}");
    for mut tabs in [tabs.clone(), tabs.with_settings(settings)] {
        for_each_theme_and_size(|theme, size| {
            tabs.cycle(1);
            let lines = tabs.to_lines(WidthLimit::Cells(size.width), theme);
            assert_eq!(lines.len(), usize::from(size.width.min(1)));
            assert_draws_lines(tabs.to_widget_mut(theme), &lines, size);
            // What the draw remembers changes nothing in a second one.
            assert_draws_lines(tabs.to_widget_mut(theme), &lines, size);
        });
    }
}
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
use avandar_tui_widgets::layout::{SplitSettings, SplitSide};
```

with:

```rust
use avandar_tui_widgets::layout::{SplitSettings, SplitSide, TabStripSettings};
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
}
```

with:

```rust
}

#[test]
fn tab_strip_settings() {
    let defaults = TabStripSettings::default();
    assert!(defaults.is_numbered);
    assert_eq!(defaults.separator, "  ");
    assert_eq!(defaults.prefix, None);

    let settings = defaults
        .with_numbers(false)
        .with_separator(" · ")
        .with_prefix("view");
    assert!(!settings.is_numbered);
    assert_eq!(settings.separator, " · ");
    assert_eq!(settings.prefix.as_deref(), Some("view"));
}
```

In `crates/avandar-tui-widgets/tests/app_theme.rs`, replace:

```rust
mod support;
```

with:

```rust
mod support {
    pub mod themes;
}
```

Delete `crates/avandar-tui-widgets/tests/support/mod.rs`.

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with `error[E0583]: file not found for module` for `draw` and
`tabs`.

- [ ] **Step 3: Write the drawing module and the tabs**

`first_cell` is the one thing a draw records. A strip wider than its row then
moves only when it has to.

Create `crates/avandar-tui-widgets/src/draw.rs`:

```rust
//! From a part's lines to a buffer, and the few steps every part shares on the
//! way.

use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::style::width::cell_width;

#[cfg(test)]
mod tests;

/// A widget that makes its lines once it knows its size, and draws those lines
/// and nothing else.
pub struct LinesWidget<F>(pub F);

impl<F> Widget for LinesWidget<F>
where
    F: FnOnce(Size) -> Vec<Line<'static>>,
{
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area);
        for (row, line) in area.rows().zip((self.0)(area.as_size())) {
            if row.width > 0 && !line.spans.is_empty() {
                buffer.set_style(row, line.style);
                buffer.set_line(row.x, row.y, &line, row.width);
            }
        }
    }
}

/// Adds `text` to the end of `spans`. Neighbors with equal styles are one span.
pub fn push_text(spans: &mut Vec<Span<'static>>, text: &str, style: Style) {
    match spans.last_mut() {
        _ if text.is_empty() => {}
        Some(last) if last.style == style => last.content.to_mut().push_str(text),
        _ => spans.push(Span::styled(text.to_owned(), style)),
    }
}

/// The cells `spans` take together.
pub fn count_cells(spans: &[Span<'_>]) -> usize {
    spans.iter().map(|span| cell_width(&span.content)).sum()
}
```

Create `crates/avandar-tui-widgets/src/layout/tabs.rs`:

```rust
//! Tabs with ids that never repeat, and the one row they are drawn on.

use ratatui::layout::Size;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::draw::LinesWidget;
use crate::error::WidgetsError;
use crate::style::theme::Theme;
use crate::style::width::WidthLimit;

mod strip;
#[cfg(test)]
mod tests;

use strip::TabStrip;

/// An id for a tab, given out once and never again.
///
/// An event that arrives late for a closed tab finds no tab with its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(u64);

/// Gives out tab ids.
#[derive(Debug, Default)]
pub struct TabIds {
    num_issued: u64,
}

impl TabIds {
    /// A source that has given out none.
    #[must_use]
    pub const fn new() -> Self {
        Self { num_issued: 0 }
    }

    /// An id no tab has had.
    ///
    /// # Errors
    ///
    /// `TabIdsExhausted` after the last one. No id is ever used twice.
    pub fn issue(&mut self) -> Result<TabId, WidgetsError> {
        let id = TabId(self.num_issued);
        self.num_issued = self
            .num_issued
            .checked_add(1)
            .ok_or(WidgetsError::TabIdsExhausted)?;
        Ok(id)
    }
}

/// One tab. `I` is the app's id: [`TabId`], an enum of views, or a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab<I> {
    /// What the app calls it.
    pub id: I,
    /// What the strip shows.
    pub label: String,
    /// A permanent tab cannot be closed.
    pub is_permanent: bool,
}

impl<I> Tab<I> {
    /// A tab that can be closed.
    pub fn new(id: I, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            is_permanent: false,
        }
    }

    /// A tab that cannot be closed.
    pub fn permanent(id: I, label: impl Into<String>) -> Self {
        Self {
            is_permanent: true,
            ..Self::new(id, label)
        }
    }
}

/// How the strip looks.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStripSettings {
    /// Whether labels are numbered from 1. Default: yes.
    pub is_numbered: bool,
    /// Between tabs. Default: two spaces.
    pub separator: String,
    /// Before the first tab, muted. Default: none.
    pub prefix: Option<String>,
}

impl Default for TabStripSettings {
    fn default() -> Self {
        Self {
            is_numbered: true,
            separator: "  ".to_owned(),
            prefix: None,
        }
    }
}

impl TabStripSettings {
    /// Whether labels are numbered from 1.
    #[must_use]
    pub const fn with_numbers(mut self, is_numbered: bool) -> Self {
        self.is_numbered = is_numbered;
        self
    }

    /// The text between two tabs, and between the prefix and the first one.
    #[must_use]
    pub fn with_separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = separator.into();
        self
    }

    /// The text before the first tab.
    #[must_use]
    pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }
}

/// Tabs in the order they were added, one of them active.
///
/// ```
/// use avandar_tui_widgets::layout::{Tab, TabsState};
///
/// let mut tabs = TabsState::new(Tab::permanent("main", "Main"));
/// tabs.insert(Tab::new("notes", "notes"));
/// // Opening a tab does not select it.
/// assert_eq!(tabs.active_id(), &"main");
/// assert!(tabs.select_number(2));
/// assert_eq!(tabs.active_id(), &"notes");
/// ```
#[derive(Debug, Clone)]
pub struct TabsState<I> {
    /// Never empty, and no id is there twice.
    tabs: Vec<Tab<I>>,
    active_index: usize,
    settings: TabStripSettings,
    /// The first cell of the strip on screen, as the last draw left it.
    first_cell: usize,
}

impl<I: Clone + Eq> TabsState<I> {
    /// The first tab is active. There is always at least one tab.
    #[must_use]
    pub fn new(first_tab: Tab<I>) -> Self {
        Self {
            tabs: vec![first_tab],
            active_index: 0,
            settings: TabStripSettings::default(),
            first_cell: 0,
        }
    }

    /// The same tabs with another look.
    #[must_use]
    pub fn with_settings(mut self, settings: TabStripSettings) -> Self {
        self.settings = settings;
        self
    }

    /// Every tab, in order.
    #[must_use]
    pub fn tabs(&self) -> &[Tab<I>] {
        &self.tabs
    }

    /// The id of the active tab.
    #[must_use]
    pub fn active_id(&self) -> &I {
        &self.tabs[self.active_index].id
    }

    /// The position of the active tab, from zero.
    #[must_use]
    pub const fn active_index(&self) -> usize {
        self.active_index
    }

    /// Add a tab at the end without selecting it. `false`, and nothing
    /// changes, when the id is already there.
    pub fn insert(&mut self, tab: Tab<I>) -> bool {
        let is_new = self.find_index(&tab.id).is_none();
        if is_new {
            self.tabs.push(tab);
        }
        is_new
    }

    /// Close a tab. The one before it becomes active when it was the active
    /// one, or the one after it when it was the first. `None` for an unknown
    /// id, a permanent tab, or the only tab.
    pub fn close(&mut self, id: &I) -> Option<Tab<I>> {
        let index = self.find_index(id)?;
        if self.tabs[index].is_permanent || self.tabs.len() == 1 {
            return None;
        }
        if index <= self.active_index {
            self.active_index = self.active_index.saturating_sub(1);
        }
        Some(self.tabs.remove(index))
    }

    /// Give a tab another label. `false` for an unknown id.
    pub fn rename(&mut self, id: &I, label: impl Into<String>) -> bool {
        let Some(index) = self.find_index(id) else {
            return false;
        };
        self.tabs[index].label = label.into();
        true
    }

    /// Show another set, for tabs that depend on what is open. The active tab
    /// stays active when its id is still there, otherwise the first one is.
    /// `false`, and nothing changes, when `tabs` is empty or repeats an id.
    pub fn replace_tabs(&mut self, tabs: Vec<Tab<I>>) -> bool {
        let is_repeated = |(index, tab): (usize, &Tab<I>)| {
            tabs[..index].iter().any(|earlier| earlier.id == tab.id)
        };
        if tabs.is_empty() || tabs.iter().enumerate().any(is_repeated) {
            return false;
        }
        let active_id = self.active_id();
        self.active_index = tabs
            .iter()
            .position(|tab| tab.id == *active_id)
            .unwrap_or_default();
        self.tabs = tabs;
        true
    }

    /// Make a tab active. Returns whether the active tab changed.
    pub fn select(&mut self, id: &I) -> bool {
        self.find_index(id)
            .is_some_and(|index| self.select_index(index))
    }

    /// Select the tab with this number, from 1. Returns whether the active tab
    /// changed.
    pub fn select_number(&mut self, number: usize) -> bool {
        number
            .checked_sub(1)
            .is_some_and(|index| self.select_index(index))
    }

    /// Move by this many tabs, wrapping. Returns whether the active tab
    /// changed.
    pub fn cycle(&mut self, steps: i32) -> bool {
        let num_tabs = self.tabs.len();
        let distance = usize::try_from(steps.unsigned_abs()).unwrap_or(usize::MAX) % num_tabs;
        let forward = if steps < 0 {
            num_tabs - distance
        } else {
            distance
        };
        self.select_index((self.active_index + forward) % num_tabs)
    }

    /// One row, or none when `width` is 0.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        match width {
            WidthLimit::Natural => vec![strip::create_natural_line(
                &self.tabs,
                self.active_index,
                &self.settings,
                theme,
            )],
            WidthLimit::Cells(0) => Vec::new(),
            WidthLimit::Cells(width) => {
                let strip = self.create_strip(theme);
                let width = usize::from(width);
                let first_cell = strip.first_cell_to_show(self.first_cell, width);
                vec![strip.to_line(first_cell, width, theme)]
            }
        }
    }

    /// A widget that draws the strip on the first row of its area.
    ///
    /// It remembers which part of a strip wider than its row was on screen, so
    /// moving between tabs that are both visible does not shift the strip.
    #[must_use]
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |size: Size| {
            if size.width > 0 {
                let strip = self.create_strip(theme);
                self.first_cell = strip.first_cell_to_show(self.first_cell, size.width.into());
            }
            self.to_lines(WidthLimit::Cells(size.width), theme)
        })
    }

    fn create_strip(&self, theme: &Theme) -> TabStrip {
        TabStrip::new(&self.tabs, self.active_index, &self.settings, theme)
    }

    fn find_index(&self, id: &I) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == *id)
    }

    const fn select_index(&mut self, index: usize) -> bool {
        let has_changed = index != self.active_index && index < self.tabs.len();
        if has_changed {
            self.active_index = index;
        }
        has_changed
    }
}
```

Create `crates/avandar-tui-widgets/src/layout/tabs/strip.rs`:

```rust
//! The row of tabs, and which part of it is shown when it is wider than the
//! screen.

use std::ops::Range;

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::{Tab, TabStripSettings};
use crate::draw::{count_cells, push_text};
use crate::style::theme::{Role, Theme};
use crate::style::width::{cell_width, line_to_portable};

#[cfg(test)]
mod tests;

/// Stands for what is cut off at an end.
pub(super) const CUT_MARK: &str = "…";

/// The strip in the app's own text, for output that is not a screen.
pub(super) fn create_natural_line<I>(
    tabs: &[Tab<I>],
    active_index: usize,
    settings: &TabStripSettings,
    theme: &Theme,
) -> Line<'static> {
    build_spans(tabs, active_index, settings, theme).0.into()
}

/// The whole strip in portable text.
pub(super) struct TabStrip {
    line: Line<'static>,
    num_cells: usize,
    /// The cells of the active tab, with its number.
    active_cells: Range<usize>,
}

impl TabStrip {
    pub(super) fn new<I>(
        tabs: &[Tab<I>],
        active_index: usize,
        settings: &TabStripSettings,
        theme: &Theme,
    ) -> Self {
        let (spans, active_cells) = build_spans(tabs, active_index, settings, theme);
        let line = line_to_portable(&spans.into());
        Self {
            num_cells: count_cells(&line.spans),
            line,
            active_cells,
        }
    }

    /// The first cell to show in `width` cells so that the active tab is
    /// whole, moving as little as possible from `first_cell`. An active tab
    /// that does not fit is shown from its start.
    pub(super) fn first_cell_to_show(&self, first_cell: usize, width: usize) -> usize {
        // A cut end gives one cell to its mark.
        let earliest = (self.active_cells.end + 1).saturating_sub(width);
        let latest = self.active_cells.start.saturating_sub(1);
        first_cell
            .max(earliest)
            .min(latest)
            .min(self.num_cells.saturating_sub(width))
    }

    /// The row from `first_cell` on, no wider than `width`, with a mark at
    /// each cut end.
    pub(super) fn to_line(&self, first_cell: usize, width: usize, theme: &Theme) -> Line<'static> {
        let end_cell = (first_cell + width).min(self.num_cells);
        let is_start_cut = first_cell > 0;
        // One cell has room for one mark.
        let is_end_cut = end_cell < self.num_cells && !(is_start_cut && width == 1);
        let mark_style = theme.style(Role::Muted);
        let mut spans = Vec::new();
        if is_start_cut {
            push_text(&mut spans, CUT_MARK, mark_style);
        }
        let shown_cells =
            first_cell + usize::from(is_start_cut)..end_cell - usize::from(is_end_cut);
        push_cells(&mut spans, &self.line, &shown_cells);
        if is_end_cut {
            push_text(&mut spans, CUT_MARK, mark_style);
        }
        spans.into()
    }
}

/// The pieces of the strip, and the cells the active tab takes once they are
/// portable.
fn build_spans<I>(
    tabs: &[Tab<I>],
    active_index: usize,
    settings: &TabStripSettings,
    theme: &Theme,
) -> (Vec<Span<'static>>, Range<usize>) {
    let muted = theme.style(Role::Muted);
    let active = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    // A strip with a prefix is part of a sentence, and one without stands
    // alone, a space away from both edges.
    let edge = if settings.prefix.is_some() { "" } else { " " };
    let mut spans = Vec::new();
    let mut active_cells = 0..0;
    push_text(&mut spans, edge, muted);
    if let Some(prefix) = &settings.prefix {
        push_text(&mut spans, prefix, muted);
        push_text(&mut spans, &settings.separator, muted);
    }
    for (index, tab) in tabs.iter().enumerate() {
        if index > 0 {
            push_text(&mut spans, &settings.separator, muted);
        }
        let start = count_portable_cells(&spans);
        if settings.is_numbered {
            push_text(&mut spans, &format!("{} ", index + 1), muted);
        }
        let is_active = index == active_index;
        push_text(
            &mut spans,
            &tab.label,
            if is_active { active } else { muted },
        );
        if is_active {
            active_cells = start..count_portable_cells(&spans);
        }
    }
    push_text(&mut spans, edge, muted);
    (spans, active_cells)
}

fn count_portable_cells(spans: &[Span<'static>]) -> usize {
    count_cells(&line_to_portable(&spans.to_vec().into()).spans)
}

/// Adds the clusters of `line` that lie in `cells`. A wide one that lies half
/// outside leaves a space.
fn push_cells(spans: &mut Vec<Span<'static>>, line: &Line<'static>, cells: &Range<usize>) {
    let mut start = 0;
    for span in &line.spans {
        for cluster in span.content.graphemes(true) {
            let end = start + cell_width(cluster);
            let num_shown = end.min(cells.end).saturating_sub(start.max(cells.start));
            if num_shown == end - start {
                push_text(spans, cluster, span.style);
            } else {
                push_text(spans, &" ".repeat(num_shown), Style::new());
            }
            start = end;
        }
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, at least 122 unit tests, 1 in `layout`, 2 in `settings` and 16 doc tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add tabs and the row they are drawn on"
```

### Task 5: Status line and banner

**Files:**

- Create: `src/layout/status.rs`, `src/layout/banner.rs`,
  `src/layout/status/tests.rs`, `src/layout/banner/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `src/layout/mod.rs`, `tests/layout.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust

pub mod frame;
```

with:

```rust

pub mod banner;
pub mod frame;
```

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust
pub mod tabs;

```

with:

```rust
pub mod status;
pub mod tabs;

pub use banner::Banner;
```

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust
pub use split::{SplitAreas, SplitPane, SplitSettings, SplitSide, SplitState};
```

with:

```rust
pub use split::{SplitAreas, SplitPane, SplitSettings, SplitSide, SplitState};
pub use status::{FlashEnd, StatusLine, StatusOutcome, StatusTier};
```

Create `crates/avandar-tui-widgets/src/layout/status/tests.rs`:

```rust
//! Tests for which message is shown, for how long, and beside what.

use std::time::Duration;

use ratatui::style::{Color, Stylize};

use super::*;
use crate::style::theme::Palette;

const THEME: Theme = Theme::from_palette(Palette::Dark);

fn line(status: &StatusLine, width: u16) -> Line<'static> {
    let mut lines = status.to_lines(WidthLimit::Cells(width), &THEME);
    assert_eq!(lines.len(), 1);
    lines.remove(0)
}

fn row(status: &StatusLine, width: u16) -> String {
    line(status, width).to_string()
}

/// A status line with a message in every tier but the flash.
fn create_busy_status() -> StatusLine {
    let mut status = StatusLine::new();
    status.set_hint(Some("Enter opens".into()));
    status.set_warning(Some("offline".into()));
    status.set_background(Some("reading".into()));
    status
}

#[test]
fn the_strongest_message_is_shown_in_the_style_of_its_tier() {
    let mut status = create_busy_status();
    status.flash("saved".into(), FlashEnd::NextKey);
    let expected = [
        (StatusTier::Flash, "saved", Role::Value),
        (StatusTier::Background, "reading", Role::Info),
        (StatusTier::Warning, "offline", Role::Warning),
        (StatusTier::Hint, "Enter opens", Role::Muted),
    ];
    for (tier, text, role) in expected {
        assert_eq!(status.visible_tier(), Some(tier));
        assert_eq!(line(&status, 40).style, THEME.style(role));
        assert_eq!(row(&status, 40), text);
        match tier {
            StatusTier::Flash => assert_eq!(status.clear_on_key(), StatusOutcome::Expired),
            StatusTier::Background => status.set_background(None),
            StatusTier::Warning => status.set_warning(None),
            StatusTier::Hint => status.set_hint(None),
        }
    }
    assert_eq!(status.visible_tier(), None);
    assert_eq!(row(&status, 40), "");
}

#[test]
fn a_message_with_a_style_keeps_it() {
    let mut status = StatusLine::new();
    let message = Line::from(vec!["3".bold(), " lines".into()]).green();
    status.set_hint(Some(message.clone()));
    assert_eq!(line(&status, 40), message);
}

#[test]
fn a_flash_until_the_next_key_has_no_deadline() {
    let now = Instant::now();
    let mut status = StatusLine::new();
    assert_eq!(status.clear_on_key(), StatusOutcome::Ignored);
    status.flash("saved".into(), FlashEnd::NextKey);
    assert_eq!(status.next_deadline(), None);
    assert_eq!(status.tick(now), StatusOutcome::Ignored);
    assert_eq!(status.clear_on_key(), StatusOutcome::Expired);
    assert_eq!(status.clear_on_key(), StatusOutcome::Ignored);
}

#[test]
fn a_flash_until_a_moment_stays_whatever_is_pressed() {
    let now = Instant::now();
    let deadline = now + Duration::from_secs(3);
    let mut status = StatusLine::new();
    assert_eq!(status.next_deadline(), None);
    status.flash("saved".into(), FlashEnd::At(deadline));
    assert_eq!(status.next_deadline(), Some(deadline));
    assert_eq!(status.clear_on_key(), StatusOutcome::Ignored);
    assert_eq!(status.tick(now), StatusOutcome::Ignored);
    assert_eq!(status.visible_tier(), Some(StatusTier::Flash));
    assert_eq!(status.tick(deadline), StatusOutcome::Expired);
    assert_eq!(status.next_deadline(), None);
    assert_eq!(status.tick(deadline), StatusOutcome::Ignored);
}

#[test]
fn a_new_flash_replaces_the_old_one_and_its_end() {
    let now = Instant::now();
    let mut status = StatusLine::new();
    status.flash("one".into(), FlashEnd::At(now));
    status.flash("two".into(), FlashEnd::NextKey);
    assert_eq!(status.tick(now), StatusOutcome::Ignored);
    assert_eq!(row(&status, 40), "two");
}

#[test]
fn the_pinned_text_is_at_the_right_edge_of_any_message() {
    let mut status = create_busy_status();
    status.set_pinned(Some("F1 all".into()));
    assert_eq!(row(&status, 20), "reading       F1 all");
    assert_eq!(row(&status, 14), "reading F1 all");
    assert_eq!(row(&status, 13), "readi… F1 all");
    assert_eq!(row(&status, 8), "… F1 all");
    let spans = line(&status, 20).spans;
    assert_eq!(spans[0].style, THEME.style(Role::Info));
    assert_eq!(
        spans.last().map(|span| span.style.fg),
        Some(Some(Color::DarkGray))
    );
}

#[test]
fn the_pinned_text_is_the_last_to_go() {
    let mut status = create_busy_status();
    status.set_pinned(Some("F1 all".into()));
    assert_eq!(row(&status, 7), "F1 all");
    assert_eq!(row(&status, 5), "F1 a…");
    assert_eq!(row(&status, 1), "…");
    assert_eq!(status.to_lines(WidthLimit::Cells(0), &THEME).len(), 0);

    let mut only_pinned = StatusLine::new();
    only_pinned.set_pinned(Some("F1 all".into()));
    assert_eq!(row(&only_pinned, 8), "  F1 all");
    assert_eq!(row(&only_pinned, 6), "F1 all");
    assert_eq!(row(&only_pinned, 4), "F1 …");
}

#[test]
fn without_a_width_every_text_is_as_it_was_given() {
    let message = "\u{2764}\u{FE0F}\u{200B}\tone";
    let mut status = StatusLine::new();
    let natural = |status: &StatusLine| status.to_lines(WidthLimit::Natural, &THEME)[0].to_string();
    status.set_hint(Some(message.into()));
    assert_eq!(natural(&status), message);
    status.set_pinned(Some("\u{1F468}\u{200D}\u{1F469}".into()));
    assert_eq!(
        natural(&status),
        format!("{message}  \u{1F468}\u{200D}\u{1F469}")
    );
    status.set_hint(None);
    assert_eq!(natural(&status), "\u{1F468}\u{200D}\u{1F469}");
}
```

Create `crates/avandar-tui-widgets/src/layout/banner/tests.rs`:

```rust
//! Tests for the rows of a banner.

use super::*;

const THEME: Theme = Theme::from_palette(Palette::Dark);

fn rows(banner: &Banner, width: u16) -> Vec<String> {
    let lines = banner.to_lines(WidthLimit::Cells(width), &THEME);
    assert_eq!(lines.len(), usize::from(banner.num_rows(width)));
    lines.iter().map(Line::to_string).collect()
}

#[test]
fn a_banner_takes_as_many_rows_as_its_text_needs() {
    let banner = Banner::new(Role::Error, "error", "the file could not be saved");
    assert_eq!(rows(&banner, 40), ["error: the file could not be saved"]);
    assert_eq!(
        rows(&banner, 16),
        ["error: the file", "could not be", "saved"]
    );
    assert_eq!(rows(&banner, 0), [""; 0]);
}

#[test]
fn every_line_of_the_message_starts_a_row() {
    let banner = Banner::new(Role::Warning, "warning", "one two\n\nthree\n");
    assert_eq!(rows(&banner, 12), ["warning: one", "two", "", "three"]);
}

#[test]
fn only_the_label_is_in_the_role() {
    let banner = Banner::new(Role::Error, "error", "no space left");
    let spans = &banner.to_lines(WidthLimit::Cells(40), &THEME)[0].spans;
    let styles: Vec<_> = spans.iter().map(|span| span.style).collect();
    assert_eq!(styles, [THEME.style(Role::Error), THEME.style(Role::Value)]);
    assert_eq!(spans[0].content, "error: ");
}

#[test]
fn a_banner_may_have_no_label_and_no_message() {
    assert_eq!(rows(&Banner::new(Role::Info, "", "ready"), 9), ["ready"]);
    assert_eq!(rows(&Banner::new(Role::Info, "note", ""), 9), ["note: "]);
    assert_eq!(rows(&Banner::new(Role::Info, "", ""), 9), [""]);
}

#[test]
fn without_a_width_the_message_is_as_it_was_given() {
    let message = "a\u{200B}b\r\n\t\u{2764}\u{FE0F} a line that is long enough to wrap";
    let banner = Banner::new(Role::Info, "note", message);
    let lines = banner.to_lines(WidthLimit::Natural, &THEME);
    let text: Vec<String> = lines.iter().map(Line::to_string).collect();
    assert_eq!(text.join("\n"), format!("note: {message}"));
}
```

In `crates/avandar-tui-widgets/tests/layout.rs`, replace:

```rust
use avandar_tui_widgets::layout::{Tab, TabStripSettings, TabsState};
use avandar_tui_widgets::style::WidthLimit;
```

with:

```rust
use avandar_tui_widgets::layout::{Banner, FlashEnd, StatusLine, Tab, TabStripSettings, TabsState};
use avandar_tui_widgets::style::WidthLimit;
use avandar_tui_widgets::{Role, Theme};
use ratatui::layout::Size;
use ratatui::style::Stylize;
use ratatui::text::Line;

```

In `crates/avandar-tui-widgets/tests/layout.rs`, replace:

```rust
    }
}
```

with:

```rust
    }
}

#[test]
fn a_status_line_draws_its_row() {
    for message in TEXTS {
        for pinned in [None, Some(TEXTS[2])] {
            let mut status = StatusLine::new();
            status.set_hint(Some(Line::from(message).italic()));
            status.set_pinned(pinned.map(Line::from));
            for_each_theme_and_size(|theme, size| {
                let lines = status.to_lines(WidthLimit::Cells(size.width), theme);
                assert_eq!(lines.len(), usize::from(size.width.min(1)));
                assert_draws_lines(status.to_widget(theme), &lines, size);
            });
        }
        let mut status = StatusLine::new();
        status.flash(message.into(), FlashEnd::NextKey);
        let theme = Theme::from_background(None, false);
        let lines = status.to_lines(WidthLimit::Cells(9), &theme);
        assert_draws_lines(status.to_widget(&theme), &lines, Size::new(9, 1));
    }
}

#[test]
fn a_banner_draws_its_rows() {
    for message in TEXTS {
        let banner = Banner::new(Role::Error, TEXTS[2], message);
        for_each_theme_and_size(|theme, size| {
            let lines = banner.to_lines(WidthLimit::Cells(size.width), theme);
            assert_eq!(lines.len(), usize::from(banner.num_rows(size.width)));
            assert_draws_lines(banner.to_widget(theme), &lines, size);
        });
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with `error[E0583]: file not found for module` for `banner` and
`status`.

- [ ] **Step 3: Write the two modules**

`join_to_width` leaves the right text out when there is no room for both. The
pinned text of a status line must stay, so there the message goes instead.

Create `crates/avandar-tui-widgets/src/layout/status.rs`:

```rust
//! One row that says the most important thing there is to say.

use std::time::Instant;

use ratatui::layout::Size;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::draw::{LinesWidget, count_cells, push_text};
use crate::style::fit::{join_to_width, truncate_line};
use crate::style::theme::{Role, Theme};
use crate::style::width::{WidthLimit, line_to_portable};

#[cfg(test)]
mod tests;

/// Between a message and the pinned text where nothing sets a width.
const NATURAL_GAP: &str = "  ";

/// Which message a status line shows, strongest first.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusTier {
    /// An answer to something the person just did.
    Flash,
    /// Something running.
    Background,
    /// Something wrong that stays wrong.
    Warning,
    /// What keys do.
    Hint,
}

impl StatusTier {
    const fn role(self) -> Role {
        match self {
            Self::Flash => Role::Value,
            Self::Background => Role::Info,
            Self::Warning => Role::Warning,
            Self::Hint => Role::Muted,
        }
    }
}

/// How long a flash stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashEnd {
    /// Until the next key press.
    NextKey,
    /// Until this moment, whatever is pressed.
    At(Instant),
}

/// What a key press or a tick did to a status line.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusOutcome {
    /// Nothing changed.
    Ignored,
    /// A flash ended. Draw again.
    Expired,
}

/// One row that shows the strongest of up to four messages.
///
/// A message without a style of its own takes the one of its tier.
///
/// ```
/// use avandar_tui_widgets::layout::{FlashEnd, StatusLine, StatusOutcome, StatusTier};
///
/// let mut status = StatusLine::new();
/// status.set_hint(Some("Enter opens".into()));
/// status.flash("Copied 3 lines".into(), FlashEnd::NextKey);
/// assert_eq!(status.visible_tier(), Some(StatusTier::Flash));
///
/// // On every key press, before the key is handled.
/// assert_eq!(status.clear_on_key(), StatusOutcome::Expired);
/// assert_eq!(status.visible_tier(), Some(StatusTier::Hint));
/// ```
#[derive(Debug, Clone, Default)]
pub struct StatusLine {
    flash: Option<(Line<'static>, FlashEnd)>,
    background: Option<Line<'static>>,
    warning: Option<Line<'static>>,
    hint: Option<Line<'static>>,
    pinned: Option<Line<'static>>,
}

impl StatusLine {
    /// A line with nothing to say.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Show `message` above everything else until `end`. It replaces the flash
    /// before it.
    pub fn flash(&mut self, message: Line<'static>, end: FlashEnd) {
        self.flash = Some((message, end));
    }

    /// Say that something is running, or that it no longer is.
    pub fn set_background(&mut self, message: Option<Line<'static>>) {
        self.background = message;
    }

    /// Say that something is wrong, or that it no longer is.
    pub fn set_warning(&mut self, message: Option<Line<'static>>) {
        self.warning = message;
    }

    /// Say what keys do.
    pub fn set_hint(&mut self, message: Option<Line<'static>>) {
        self.hint = message;
    }

    /// Shown at the right end beside any message, for the one thing that must
    /// always be visible. In a row too narrow for both, it is shown alone.
    /// Without a style of its own it is `Muted`.
    pub fn set_pinned(&mut self, message: Option<Line<'static>>) {
        self.pinned = message;
    }

    /// The tier of the message on screen, or `None` when there is no message.
    #[must_use]
    pub fn visible_tier(&self) -> Option<StatusTier> {
        self.visible_message().map(|(tier, _)| tier)
    }

    fn visible_message(&self) -> Option<(StatusTier, &Line<'static>)> {
        let flash = self.flash.as_ref().map(|(message, _)| message);
        [
            (StatusTier::Flash, flash),
            (StatusTier::Background, self.background.as_ref()),
            (StatusTier::Warning, self.warning.as_ref()),
            (StatusTier::Hint, self.hint.as_ref()),
        ]
        .into_iter()
        .find_map(|(tier, message)| Some((tier, message?)))
    }

    /// Call on every key press, before the key is handled.
    pub fn clear_on_key(&mut self) -> StatusOutcome {
        self.end_flash_if(|end| end == FlashEnd::NextKey)
    }

    /// When to call [`tick`](Self::tick) next.
    #[must_use]
    pub const fn next_deadline(&self) -> Option<Instant> {
        match self.flash {
            Some((_, FlashEnd::At(deadline))) => Some(deadline),
            _ => None,
        }
    }

    /// End a flash whose moment has come.
    pub fn tick(&mut self, now: Instant) -> StatusOutcome {
        self.end_flash_if(|end| matches!(end, FlashEnd::At(deadline) if deadline <= now))
    }

    fn end_flash_if(&mut self, has_ended: impl FnOnce(FlashEnd) -> bool) -> StatusOutcome {
        if self.flash.take_if(|(_, end)| has_ended(*end)).is_some() {
            StatusOutcome::Expired
        } else {
            StatusOutcome::Ignored
        }
    }

    /// One row, or none when `width` is 0.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let message = self
            .visible_message()
            .map_or_else(Line::default, |(tier, message)| {
                with_default_style(message, theme.style(tier.role()))
            });
        let pinned = self.pinned.as_ref().map_or_else(Line::default, |pinned| {
            with_default_style(pinned, theme.style(Role::Muted))
        });
        match width {
            WidthLimit::Natural => vec![join_natural(message, &pinned)],
            WidthLimit::Cells(0) => Vec::new(),
            WidthLimit::Cells(width) => vec![join_to_row(&message, &pinned, width)],
        }
    }

    /// A widget that draws the line on the first row of its area.
    #[must_use]
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |size: Size| self.to_lines(WidthLimit::Cells(size.width), theme))
    }
}

/// `line` in `style`, unless it has a style.
fn with_default_style(line: &Line<'static>, style: Style) -> Line<'static> {
    let mut line = line.clone();
    if line.style == Style::new() {
        line.style = style;
    }
    line
}

/// Both texts on a row of `width` cells. The pinned one goes last.
fn join_to_row(message: &Line<'static>, pinned: &Line<'static>, width: u16) -> Line<'static> {
    let width_in_cells = usize::from(width);
    let pinned_cells = count_portable_cells(pinned);
    // One cell of the message, and the space between the two.
    let message_cells = 2 * count_portable_cells(message).min(1);
    if pinned_cells > 0 && pinned_cells + message_cells > width_in_cells {
        return truncate_line(pinned, width_in_cells);
    }
    join_to_width(message, pinned, width)
}

fn count_portable_cells(line: &Line<'static>) -> usize {
    count_cells(&line_to_portable(line).spans)
}

/// Both texts as the app gave them.
fn join_natural(message: Line<'static>, pinned: &Line<'static>) -> Line<'static> {
    if pinned.spans.is_empty() {
        return message;
    }
    let mut spans: Vec<Span<'static>> = Vec::new();
    for (index, line) in [&message, pinned].into_iter().enumerate() {
        if index > 0 && !spans.is_empty() {
            push_text(&mut spans, NATURAL_GAP, Style::new());
        }
        for span in &line.spans {
            push_text(&mut spans, &span.content, line.style.patch(span.style));
        }
    }
    spans.into()
}
```

Create `crates/avandar-tui-widgets/src/layout/banner.rs`:

```rust
//! A message that stays, on as many rows as it needs.

use ratatui::layout::Size;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::draw::{LinesWidget, push_text};
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::WidthLimit;
use crate::style::wrap::{wrap_line, wrapped_height};

#[cfg(test)]
mod tests;

/// A message that stays until the app removes it, wrapped to as many rows as
/// it needs.
///
/// ```
/// use avandar_tui_widgets::Role;
/// use avandar_tui_widgets::layout::Banner;
///
/// let banner = Banner::new(Role::Error, "error", "the file could not be saved");
/// assert_eq!(banner.num_rows(20), 2);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    role: Role,
    label: String,
    message: String,
}

impl Banner {
    /// `label` names the kind in a word, `error` for one, so color is not
    /// needed to tell. It is drawn in `role`, and the message in `Value`.
    pub fn new(role: Role, label: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            role,
            label: label.into(),
            message: message.into(),
        }
    }

    /// For an app that sizes its layout from the text.
    #[must_use]
    pub fn num_rows(&self, width: u16) -> u16 {
        let theme = Theme::from_palette(Palette::NoColor);
        let num_rows = wrapped_height(&self.create_lines(&theme), width);
        u16::try_from(num_rows).unwrap_or(u16::MAX)
    }

    /// The label and the message, one or more lines per line of the message.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let lines = self.create_lines(theme);
        match width {
            WidthLimit::Natural => lines,
            WidthLimit::Cells(width) => lines
                .iter()
                .flat_map(|line| wrap_line(line, width))
                .collect(),
        }
    }

    /// A widget that draws the banner from the top of its area. What does not
    /// fit is not drawn: [`num_rows`](Self::num_rows) says how many rows it
    /// takes.
    #[must_use]
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |size: Size| self.to_lines(WidthLimit::Cells(size.width), theme))
    }

    /// A line for each line of the message, the first one after the label.
    fn create_lines(&self, theme: &Theme) -> Vec<Line<'static>> {
        let message = self.message.strip_suffix('\n').unwrap_or(&self.message);
        message
            .split('\n')
            .enumerate()
            .map(|(index, text)| {
                let mut spans = Vec::new();
                if index == 0 && !self.label.is_empty() {
                    let label = format!("{}: ", self.label);
                    push_text(&mut spans, &label, theme.style(self.role));
                }
                push_text(&mut spans, text, theme.style(Role::Value));
                spans.into()
            })
            .collect()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, at least 135 unit tests, 3 in `layout` and 18 doc tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add the status line and the banner"
```

### Task 6: Finish

**Files:**

- Modify: `crates/avandar-tui-widgets/src/lib.rs`,
  `crates/avandar-tui-widgets/README.md`, `README.md`, `docs/widgets.md`,
  `docs/architecture.md`
- Delete: `docs/plans/m10-layout.md`

- [ ] **Step 1: Write the docs**

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! wrapping and fitting that give the same rows in every terminal.
```

with:

```rust
//! wrapping and fitting that give the same rows in every terminal. [`layout`]
//! has what a screen is made of: rectangles, splits, tabs, modals and a status
//! line.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
Today it has one module, `style`: a theme of semantic roles, one way to measure
text, and wrapping, cutting and copying that give the same result in every
terminal. More parts are being added.
```

with:

```markdown
It has two modules so far:

- `style`: a theme of semantic roles, one way to measure text, and wrapping,
  cutting and copying that give the same result in every terminal.
- `layout`: split panes, tabs, one modal at a time, panel borders, a status line
  and a banner.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown

What each module has, and what is not covered, is in the
```

with:

````markdown

## The parts of a screen

Each part is a value your app owns. You decide which key does what, call its
methods, and draw it where you want it.

```rust
use avandar_tui_widgets::Theme;
use avandar_tui_widgets::layout::{SplitSettings, SplitState, Tab, TabsState, split_frame};
use ratatui::Frame;
use ratatui::layout::Rect;

struct App {
    theme: Theme,
    tabs: TabsState<&'static str>,
    split: SplitState,
}

fn draw(app: &mut App, frame: &mut Frame) {
    let areas = split_frame(frame.area(), 1, 1, 3);
    frame.render_widget(app.tabs.to_widget_mut(&app.theme), areas.header);
    let panes = app.split.areas(areas.body);
    draw_pane(frame, panes.primary);
    draw_pane(frame, panes.secondary);
}

fn draw_pane(_frame: &mut Frame, _area: Rect) {}

let mut app = App {
    theme: Theme::from_background(None, false),
    tabs: TabsState::new(Tab::permanent("main", "Main")),
    split: SplitState::new(SplitSettings::default().with_primary_percent(40)),
};
// Opening a tab does not take the focus from the one the person is in.
app.tabs.insert(Tab::new("notes", "notes"));
assert_eq!(app.tabs.active_id(), &"main");
```

What each module has, and what is not covered, is in the
````

In `README.md`, replace:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets` | A theme of semantic roles, and text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured) |
```

with:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets` | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals and a status line |
```

Run `grep -c 'except flags' README.md` and require exactly `1`.

Append to `docs/widgets.md`:

````markdown
## Parts that draw

`style` answers with lines and numbers. The parts of the other families draw
themselves, and all of them the same way:

- `to_lines(width, theme)` gives the rows. With `WidthLimit::Cells` none is
  wider than the width, and a width of 0 gives none. `WidthLimit::Natural` is
  the app's own text, for a pipe or a file.
- `to_widget(theme)` gives a ratatui widget that draws exactly those lines. It
  exists because ratatui's `render` has no place for a theme.
- `to_widget_mut(theme)` is the same for a part that remembers something about
  its last draw. A draw changes nothing else, so drawing twice gives the same
  cells.
- What a part stores and returns is the app's text. Only what goes into cells
  is made portable, a whole line at a time.
- Positions a part takes or returns start at zero. Numbers people read or type
  start at one.
- Nothing panics: not with an empty list, a size of zero or a position past the
  end.
- A settings type has `Default` and a `with_*` method per field, since another
  crate cannot write one as a literal.

`draw.rs` is the one place where lines meet a buffer. `tests/support/drawing.rs`
compares every widget with its lines, cell by cell, at every size from 0 by 0 to
40 by 12 and with every theme. A new part joins the integration test of its
family, and a new settings type joins `tests/settings.rs`.

## Layout

`layout` is where things go on the screen. It reads no key: the app decides
which key focuses a pane or closes a tab, and calls the method.

| Module | What it has |
| --- | --- |
| `rect` | `centered_rect` for a dialog, `inset_rect` |
| `scroll` | The two rules of every list and every scrolling text |
| `split` | `SplitState`: two panes, the focus, exchanged sides |
| `tabs` | `TabsState`, `TabIds`, and the row tabs are drawn on |
| `modal` | `ModalHost`: at most one window on top |
| `frame` | Header, body and footer, a drawer, two columns, `Panel` |
| `status` | `StatusLine`: the strongest of four messages, and a pinned text |
| `banner` | `Banner`: a message that stays, on as many rows as it needs |

### Keeping a row in view

`first_row_to_show` moves a list as little as possible for a row to be on
screen, and leaves no blank rows after the last one. `scroll_offset_by` moves a
text and says how far it went, so a wheel over a text that is at its end can be
handed on. Every list in this crate uses the first and every scrolling text the
second.

### What gives way in a small window

| Helper | In this order |
| --- | --- |
| `split_frame` | The footer, then the header, then the body |
| `split_drawer` | The drawer, then what is above it |
| `split_columns` | The second column, below the width the app names |
| `SplitState` | The gutter, then the secondary pane |

### Splits

The panes are primary and secondary, and the sides are start and end: left and
right, or top and bottom. `swap_sides` moves the panes and leaves the focus with
its pane. `focus_side` goes by what is on the screen now, and says whether the
focus moved, so an app can hand the key to the pane when it did not.

### Tabs

- The id is the app's: an enum of views, a name, or a `TabId`. A `TabId` is
  never given out twice, so an event that arrives late for a closed tab finds
  nothing.
- There is always one tab, and one of them is active. `insert` does not select
  the new one: opening a tab in the background never takes the focus.
- The active label is `Accent` and bold, and so stands out without color.
  Numbers and the other labels are `Muted`.
- A strip wider than its row shows the active tab whole and `…` at each cut
  end. It moves no further than it has to, so going to a tab that is already
  visible does not shift it.
- With a prefix, no numbers and another separator, the same strip is a row of
  views: `view · list · board`.

### Modals

One field of the app holds a `ModalHost` over the app's enum of modals. `open`
gives a modal back when another one is open, so none is lost or stacked by
accident. `close` returns what was open. The app then has its whole state in
hand, and puts the modal back with `replace` when it is not done.

### Panels

`Panel::to_block` gives a ratatui `Block`. The panel with the focus has a heavy
border and the others a light one, so the difference is there without color.

### Status line and banner

| Tier | For | Style |
| --- | --- | --- |
| `Flash` | An answer to something the person just did | `Value` |
| `Background` | Something running | `Info` |
| `Warning` | Something wrong that stays wrong | `Warning` |
| `Hint` | What keys do | `Muted` |

A flash ends with the next key or at a moment. The app calls `clear_on_key` on
every key press, before it handles the key, and `tick` when `next_deadline` has
come. Both say whether to draw again. The pinned text is at the right end beside
any message, and it is the last to go in a narrow window.

A `Banner` is for what must not go away by itself. It names its kind in a word,
and `num_rows` tells the app how tall to make its area.
````

In `docs/architecture.md`, replace:

```markdown
├── avandar-tui-widgets/ theme roles, text width, wrapping and fitting
```

with:

```markdown
├── avandar-tui-widgets/ theme, text width, splits, tabs, modals and the status line
```

In `docs/architecture.md`, replace:

```markdown
The [widgets building block](widgets.md) has one family so far. `style` is the
shared home of theme roles, cell width, wrapping, fitting and the list of
measured glyphs. The charts, document and pty crates are to depend on this
crate for `style` alone, so it imports nothing from the rest of the crate, and
```

with:

```markdown
The [widgets building block](widgets.md) is a crate of families of modules. A
family may import from the ones above it in this table and never from one below:

| Family | What it has |
| --- | --- |
| `style` | Theme roles, cell width, wrapping, fitting, the list of measured glyphs |
| `layout` | Rectangles, splits, tabs, modals, frames, the status line and the banner |

`draw.rs` is private and puts the lines of a part into a buffer. A part that
draws makes lines first, and its widget draws those lines and nothing else.

The charts, document and pty crates use this crate for `style` alone, so it imports nothing from the rest of the crate, and
```

- [ ] **Step 2: Run every check**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo +1.88.0 clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
```

Expected: no warning about this crate's code and no failure. CI's Linux job
lints with Rust 1.88, the other two with stable. The crate has at least 135 unit tests
and 19 doc tests. Fix what they report, then run all of them again.

- [ ] **Step 3: Know why no terminal layer runs**

This slice reads no key and writes only cells of a buffer, with glyphs `m4-style`
measured. Layers 3 to 7 have nothing new to prove. `m10-widget-lab` clicks the
tabs in every configuration.

- [ ] **Step 4: Delete this plan and commit**

```sh
git rm docs/plans/m10-layout.md
git add README.md docs crates/avandar-tui-widgets
git commit -m "docs(widgets): describe layout and the parts that draw"
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.
