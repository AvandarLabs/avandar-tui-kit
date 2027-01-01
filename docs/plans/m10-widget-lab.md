# `m10-widget-lab` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let an app click the tabs and the palette and turn the wheel over
them, prove it with a real pointer in every configuration, and make the
umbrella's `mouse` feature reach the widgets and the documents.

**Architecture:** A part that is drawn remembers where it drew each of its
things. Behind the feature `mouse` it adds those areas to the `HitAreas` of
`ratatui-mouse`, as targets the app turns into its own. No part handles a mouse
event: the app gives the event to a `MouseController` and calls the part's
method. `widget_lab` is such an app, and logs its areas so that a harness can
point at them.

**Tech Stack:** Rust 1.88, `ratatui` 0.30, `crossterm` 0.29, and
`ratatui-mouse` behind `mouse`. The laboratory also uses `avandar-tui-term` with
its feature `mouse`, and `serde_json` 1.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M10](../specs/roadmap.md#m10-widgets-layout-and-command) and
its [pending proofs](../specs/roadmap.md#pending-proofs), of the widgets spec
[mouse areas](../specs/avandar-tui-widgets.md#mouse-areas),
[drawing](../specs/avandar-tui-widgets.md#drawing),
[the slices of M10](../specs/avandar-tui-widgets.md#slices-of-m10) and
[`widget_lab`](../specs/avandar-tui-widgets.md#widget_lab), and of the document
spec [selecting text](../specs/avandar-tui-document.md#selecting-text).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks), including the lab setup and Python check.

This slice needs `m10-command`, `m8-agent-control` and `m9a-document-open`.
These show that they have landed:

```sh
ls docs/plans | grep -E 'm10-command|m8-agent-control|m9a-document-open'
grep -n '^document\|^markdown\|^mouse' crates/avandar-tui-kit/Cargo.toml
cargo test -p avandar-tui-widgets --lib command
```

Expected: the first prints nothing, because a finished slice deletes its plan.
The second prints three features. The third passes with 75 tests.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The private `draw::LinesWidget` holds a function from a `Size` to lines, and five parts use it: `banner`, `status`, `tabs`, the palette and the help window | `grep -rn 'LinesWidget(' crates/avandar-tui-widgets/src` | Task 1 gives the function a `Rect`. Change every other use the same way |
| `layout/tabs/strip.rs` uses `create_spans`, imports `count_portable_cells` from `crate::draw` and documents `TabStrip::new` | `grep -nE 'create_spans\|count_portable_cells\|The whole strip' crates/avandar-tui-widgets/src/layout/tabs/strip.rs` | Preserve the helper, shared width calculation and constructor docs. Check any changes in the portable line conversion before adding source ranges. |
| `ratatui_mouse::HitAreas` has `new`, `clear`, `push`, `target_at` and `iter`, and drops an area without cells | `grep -n 'pub fn\|pub const fn' crates/ratatui-mouse/src/hit.rs` | Stop and report |
| `DocumentState::to_surface_mut` and `DocumentSurface` are behind `mouse` in the document crate | `grep -rn 'fn to_surface_mut' crates/avandar-tui-document/src` | Stop and report: copying through anything else would copy borders |
| The guard takes a mouse step: `TerminalSettings::full_screen().with_step(TerminalStep::Mouse)`, behind the feature `mouse` of `avandar-tui-term` | `grep -rn 'fn with_step\|Mouse' crates/avandar-tui-term/src/guard.rs` | Follow what `examples/term_lab.rs` of that crate does |

## Interfaces

### Consumes

- `layout::TabsState`, `command::PaletteState` and the private
  `draw::LinesWidget`.
- `ratatui_mouse::{HitAreas, MouseController, MouseOutcome, MouseSettings,
  NoSurfaces, SelectableSurface, SurfaceSet}`.
- `avandar_tui_document::{DocumentState, DocumentSurface}`, by the umbrella's
  test.
- For the laboratory: `layout::{Panel, split_columns}`, and the guard's mouse
  step.

### Produces

Behind the feature `mouse` of `avandar-tui-widgets`:

```rust
// layout::tabs, re-exported from layout
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabsTarget<I> { Tab(I) }

impl<I: Clone + Eq> TabsState<I> {
    /// Adds the areas of the last draw, bottom first.
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut HitAreas<T>,
        to_target: impl FnMut(TabsTarget<I>) -> T,
    );
}

// command::palette, re-exported from command
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteTarget { Row(usize) }

impl<A: Clone> PaletteState<A> {
    /// Adds the areas of the last draw, bottom first.
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut HitAreas<T>,
        to_target: impl FnMut(PaletteTarget) -> T,
    );
}
```

For every later part of the crate that has areas, private to it:

```rust
// draw
pub struct LinesWidget<F>(pub F); // F: FnOnce(Rect) -> Vec<Line<'static>>

pub struct DrawnAreas<I> { /* private */ }

impl<I> DrawnAreas<I> {
    pub const fn new() -> Self;
    pub fn replace(&mut self, areas: impl IntoIterator<Item = (Rect, I)>);
}

#[cfg(feature = "mouse")]
impl<I: Clone> DrawnAreas<I> {
    pub fn register<T>(&self, hit_areas: &mut HitAreas<T>, to_target: impl FnMut(I) -> T);
}
```

In the umbrella, `mouse` also turns on `avandar-tui-widgets?/mouse` and
`avandar-tui-document?/mouse`.

## Files

`src/` and `examples/` are those of `crates/avandar-tui-widgets/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `crates/avandar-tui-widgets/Cargo.toml`, `Cargo.lock` | Change | The feature `mouse`, the laboratory's features |
| `src/draw.rs`, `src/draw/tests.rs` | Change | A widget learns its area, not only its size |
| `src/draw/areas.rs` | Create | `DrawnAreas`: where a part drew its things |
| `src/layout/tabs.rs`, `src/layout/tabs/strip.rs`, `src/layout/mod.rs` | Change | Where each tab is |
| `src/style/portable.rs`, `src/style/width.rs` | Change | Internal mapping from the bytes of a whole line to drawn cells |
| `src/layout/tabs/target.rs`, `target/tests.rs` | Create | `TabsTarget` and the registration |
| `src/command/palette.rs`, `palette/layout.rs`, `src/command/mod.rs` | Change | Where each command is |
| `src/command/palette/target.rs`, `target/tests.rs` | Create | `PaletteTarget` and the registration |
| `src/layout/banner.rs`, `src/layout/status.rs`, `src/command/shortcuts/help.rs` | Change | The new argument of `LinesWidget` |
| `crates/avandar-tui-kit/Cargo.toml` | Change | What `mouse` turns on |
| `crates/avandar-tui-kit/tests/mouse_widgets.rs`, `mouse_document.rs` | Create | The glue, one file for each block |
| `examples/widget_lab.rs`, `examples/widget_lab/{app,args,draw,records}.rs` | Change | The mouse, and the areas in the log |
| `examples/widget_lab/parts.rs` | Create | The four parts and what keys and clicks do to them |
| `rig/xterm/src/labs/widget_lab/{pointer,pointer_steps}.mjs` | Create | Clicks and the wheel, and what they must do |
| `rig/xterm/src/labs/widget_lab.mjs`, `widget_lab/{exits,steps}.mjs` | Change | The two scenarios and what they share |
| `rig/orca/labs/widget_lab.mjs`, `widget_lab/{key_bytes,scenarios}.mjs`, `rig/orca/test/widget_lab.test.mjs` | Change | Layer 5 |
| `rig/iterm2/driver/labs/widget_scenarios/pointer.py` | Create | Layer 6 |
| `rig/iterm2/driver/labs/widget_lab.py`, `widget_scenarios/session.py`, `rig/iterm2/tests/test_widget_scenarios_unit.py` | Change | Layer 6 |
| `docs/widgets.md`, `docs/architecture.md`, `docs/terminals.md`, `crates/avandar-tui-widgets/README.md`, `src/lib.rs` | Change | The chapter, the dependency, what was measured |

## Rules for this slice

- No widget is added, and no part gets a method that takes a mouse event.
- Every later part with areas uses `DrawnAreas` and has its target in a file of
  its own. Keep both as small as they are here.
- The umbrella's glue is written `crate?/feature`: `mouse` alone must not
  compile the widgets or the documents.
- `docs/terminals.md` is edited by one slice at a time. Rebase before Task 6.
- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply.

## Tasks

### Task 1: Where the tabs are

**Files:**

- Create: `src/draw/areas.rs`, `src/layout/tabs/target.rs`,
  `src/layout/tabs/target/tests.rs` in `crates/avandar-tui-widgets/`
- Modify: `Cargo.toml`, `src/draw.rs`, `src/draw/tests.rs`,
  `src/layout/{banner,mod,status,tabs}.rs`, `src/layout/tabs/strip.rs`,
  `src/style/portable.rs`, `src/style/width.rs`,
  `src/command/palette.rs`, `src/command/shortcuts/help.rs` in
  `crates/avandar-tui-widgets/`; `Cargo.lock`

- [ ] **Step 1: Write the failing tests**

They draw a strip whose labels share no character, at every width, and compare
the target of each cell with the character in it.

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
default = []
```

with:

```toml
default = []
# Areas for the mouse: `register_hit_areas` on every part that has some.
mouse = ["dep:ratatui-mouse"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
unicode-segmentation.workspace = true
```

with:

```toml
unicode-segmentation.workspace = true
ratatui-mouse = { workspace = true, optional = true }
```

In `crates/avandar-tui-widgets/src/layout/mod.rs`, replace:

```rust
pub use status::{FlashEnd, StatusLine, StatusOutcome, StatusTier};
```

with:

```rust
pub use status::{FlashEnd, StatusLine, StatusOutcome, StatusTier};
#[cfg(feature = "mouse")]
pub use tabs::TabsTarget;
```

In `crates/avandar-tui-widgets/src/layout/tabs.rs`, replace:

```rust
mod strip;
```

with:

```rust
mod strip;
#[cfg(feature = "mouse")]
mod target;
```

In `crates/avandar-tui-widgets/src/layout/tabs.rs`, replace:

```rust
use strip::TabStrip;
```

with:

```rust
use strip::TabStrip;
#[cfg(feature = "mouse")]
pub use target::TabsTarget;
```

In `crates/avandar-tui-widgets/src/draw/tests.rs`, replace:

```rust
    let widget = LinesWidget(|size: Size| {
        assert_eq!(size, Size::new(2, 2));
```

with:

```rust
    let widget = LinesWidget(|area: Rect| {
        assert_eq!(area, Rect::new(1, 1, 2, 2));
```

In `crates/avandar-tui-widgets/src/draw/tests.rs`, replace:

```rust
    let widget = LinesWidget(|size: Size| vec![Line::from("x".repeat(size.width.into())); 9]);
```

with:

```rust
    let widget = LinesWidget(|area: Rect| vec![Line::from("x".repeat(area.width.into())); 9]);
```

Create `crates/avandar-tui-widgets/src/layout/tabs/target/tests.rs`:

```rust
//! Tests for where the tabs are, against the cells a draw leaves.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::Widget;

use super::*;
use crate::layout::tabs::{Tab, TabStripSettings};
use crate::style::theme::{Palette, Theme};

/// Four tabs whose labels share no character.
const LABELS: [&str; 4] = ["aaaa", "bb", "家家", "ccccc"];

fn create_tabs(active_index: usize) -> TabsState<usize> {
    let mut tabs = TabsState::new(Tab::new(0, LABELS[0]));
    for (index, label) in LABELS.into_iter().enumerate().skip(1) {
        tabs.insert(Tab::new(index, label));
    }
    tabs.select(&active_index);
    tabs
}

fn draw(tabs: &mut TabsState<usize>, area: Rect) -> (Buffer, HitAreas<TabsTarget<usize>>) {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 50, 4));
    tabs.to_widget_mut(&Theme::from_palette(Palette::NoColor))
        .render(area, &mut buffer);
    let mut hit_areas = HitAreas::new();
    tabs.register_hit_areas(&mut hit_areas, |target| target);
    (buffer, hit_areas)
}

/// The tab a character of the strip belongs to.
fn tab_of(symbol: &str) -> Option<usize> {
    let number = symbol.parse::<usize>().ok().map(|number| number - 1);
    number.or_else(|| {
        LABELS
            .iter()
            .position(|label| !symbol.trim().is_empty() && label.contains(symbol))
    })
}

#[test]
fn every_character_of_a_tab_has_its_target_at_every_width() {
    for active_index in 0..LABELS.len() {
        let mut tabs = create_tabs(active_index);
        for width in (1..=40).chain((1..40).rev()) {
            let (buffer, hit_areas) = draw(&mut tabs, Rect::new(3, 2, width, 2));
            for position in buffer.area.positions() {
                let tab = tab_of(buffer[position].symbol());
                let target = hit_areas.target_at(position).cloned();
                if buffer[position].symbol() != " " {
                    let context = format!("{active_index} {width} {position}");
                    assert_eq!(target, tab.map(TabsTarget::Tab), "{context}");
                }
            }
        }
    }
}

#[test]
fn a_tab_has_its_number_and_the_separator_belongs_to_none() {
    let mut tabs = create_tabs(0).with_settings(TabStripSettings::default().with_prefix("Go to"));
    let (_, hit_areas) = draw(&mut tabs, Rect::new(0, 0, 50, 1));
    let areas: Vec<_> = hit_areas
        .iter()
        .map(|(area, target)| (area.x, area.width, target.clone()))
        .collect();
    let tab = |start, width, id| (start, width, TabsTarget::Tab(id));
    // `Go to  1 aaaa  2 bb  3 家家  4 ccccc`
    let expected = [tab(7, 6, 0), tab(15, 4, 1), tab(21, 6, 2), tab(29, 7, 3)];
    assert_eq!(areas, expected);
}

#[test]
fn a_cluster_across_labels_does_not_shift_the_next_target() {
    let settings = TabStripSettings::default().with_numbers(false).with_separator("");
    let mut tabs = TabsState::new(Tab::new(0, "abc👨\u{200D}")).with_settings(settings);
    tabs.insert(Tab::new(1, "👩def"));
    tabs.insert(Tab::new(2, "G"));
    for initial in [0, 1] {
        tabs.select(&initial);
        if initial == 1 {
            let _ = draw(&mut tabs, Rect::new(3, 2, 5, 1));
        }
        let (buffer, areas) = draw(&mut tabs, Rect::new(3, 2, 20, 1));
        let position = Position::new(3 + 9, 2);
        assert_eq!(buffer[position].symbol(), "G");
        let Some(TabsTarget::Tab(id)) = areas.target_at(position) else {
            panic!("the displayed G must be clickable");
        };
        assert!(tabs.select(id));
        assert_eq!(tabs.active_id(), &2);
    }
}

#[test]
fn a_click_selects_the_tab_under_it() {
    let mut tabs = create_tabs(0);
    let (_, hit_areas) = draw(&mut tabs, Rect::new(0, 0, 50, 1));
    let Some(TabsTarget::Tab(id)) = hit_areas.target_at(Position::new(10, 0)) else {
        panic!("a tab is drawn there");
    };
    assert!(tabs.select(id));
    assert_eq!(tabs.active_id(), &1);
}

#[test]
fn only_a_draw_changes_the_areas() {
    let mut tabs = create_tabs(0);
    let mut hit_areas = HitAreas::new();
    tabs.register_hit_areas(&mut hit_areas, |target| target);
    assert!(hit_areas.is_empty(), "nothing was drawn yet");

    let (_, drawn) = draw(&mut tabs, Rect::new(0, 0, 50, 1));
    tabs.rename(&0, "another label");
    tabs.register_hit_areas(&mut hit_areas, |target| target);
    assert!(hit_areas.iter().eq(drawn.iter()));

    for area in [
        Rect::new(0, 0, 0, 1),
        Rect::new(0, 0, 50, 0),
        Rect::new(60, 0, 9, 1),
    ] {
        assert!(draw(&mut tabs, area).1.is_empty(), "{area}");
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --features mouse --lib target`

Expected: FAIL with ``error[E0583]: file not found for module `target` ``.

- [ ] **Step 3: Give a part its area, and the strip the cells of every tab**

A widget knew its size and not its place, so `LinesWidget` now hands the part
its area. The areas are recorded with and without the feature, which keeps one
version of every draw.

In `crates/avandar-tui-widgets/src/draw.rs`, replace:

```rust
use ratatui::layout::{Rect, Size};
```

with:

```rust
use ratatui::layout::Rect;
```

In `crates/avandar-tui-widgets/src/draw.rs`, replace:

```rust

#[cfg(test)]
```

with:

```rust

mod areas;
#[cfg(test)]
```

In `crates/avandar-tui-widgets/src/draw.rs`, replace:

```rust
/// A widget that makes its lines once it knows its size, and draws those lines
/// and nothing else.
```

with:

```rust
pub use areas::DrawnAreas;

/// A widget that makes its lines once it knows its area on the screen, and
/// draws those lines and nothing else.
```

In `crates/avandar-tui-widgets/src/draw.rs`, replace:

```rust
    F: FnOnce(Size) -> Vec<Line<'static>>,
```

with:

```rust
    F: FnOnce(Rect) -> Vec<Line<'static>>,
```

In `crates/avandar-tui-widgets/src/draw.rs`, replace:

```rust
        for (row, line) in area.rows().zip((self.0)(area.as_size())) {
```

with:

```rust
        for (row, line) in area.rows().zip((self.0)(area)) {
```

Create `crates/avandar-tui-widgets/src/draw/areas.rs`:

```rust
//! Where the things a part drew are on the screen, for its mouse areas.

use ratatui::layout::Rect;
#[cfg(feature = "mouse")]
use ratatui_mouse::HitAreas;

/// The areas of a part's last draw, bottom first, each with what is there.
#[derive(Debug, Clone)]
pub struct DrawnAreas<I> {
    areas: Vec<(Rect, I)>,
}

impl<I> DrawnAreas<I> {
    /// Before the first draw there are none.
    pub const fn new() -> Self {
        Self { areas: Vec::new() }
    }

    /// Takes the areas of a new draw in place of the ones before.
    pub fn replace(&mut self, areas: impl IntoIterator<Item = (Rect, I)>) {
        self.areas.clear();
        self.areas.extend(areas);
    }
}

#[cfg(feature = "mouse")]
impl<I: Clone> DrawnAreas<I> {
    /// Adds each area to `hit_areas`, as the app's own target.
    pub fn register<T>(&self, hit_areas: &mut HitAreas<T>, mut to_target: impl FnMut(I) -> T) {
        for (area, id) in &self.areas {
            hit_areas.push(*area, to_target(id.clone()));
        }
    }
}
```

Use one portable conversion for drawing and target positions. A cluster
can cover multiple labels or a separator. Its cells belong to the source
of its style, even when the first bytes of the line draw nothing. Widths
of separately converted labels cannot locate later tabs.

In `crates/avandar-tui-widgets/src/style/portable.rs`, replace:

```rust
    style_offset: usize,
```

with:

```rust
    pub(super) style_offset: usize,
```

In `crates/avandar-tui-widgets/src/style/width.rs` import `std::ops::Range`
and add this private helper alongside `line_to_portable`. Its caller supplies
non-overlapping byte ranges in order, allowing one pass over the clusters.

```rust
/// A portable line and the cells drawn for each ordered source range.
pub(crate) fn line_to_portable_with_ranges(
    line: &Line<'_>,
    ranges: &[Range<usize>],
) -> (Line<'static>, Vec<Range<usize>>) {
    let joined = JoinedLine::from_line(line);
    let clusters = joined.clusters(usize::MAX);
    let portable = create_line_like(line, joined.to_spans(&clusters));
    let mut remaining = clusters.iter().peekable();
    let mut cell = 0;
    let mut cell_at = |offset: usize| {
        while let Some(cluster) = remaining.next_if(|cluster| cluster.style_offset < offset) {
            cell += cluster.width;
        }
        cell
    };
    let cells = ranges
        .iter()
        .map(|range| cell_at(range.start)..cell_at(range.end))
        .collect();
    (portable, cells)
}
```

Replace all of `crates/avandar-tui-widgets/src/layout/tabs/strip.rs` with:

```rust
//! The row of tabs, and which part of it is shown when it is wider than the
//! screen.

use std::ops::Range;

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::{Tab, TabStripSettings};
use crate::draw::{count_cells, count_portable_cells, push_text};
use crate::style::theme::{Role, Theme};
use crate::style::width::{cell_width, line_to_portable_with_ranges};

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
    create_spans(tabs, active_index, settings, theme).0.into()
}

/// The whole strip in portable text.
pub(super) struct TabStrip {
    line: Line<'static>,
    num_cells: usize,
    /// The cells of every tab, including its number.
    tab_cells: Vec<Range<usize>>,
    active_index: usize,
}

impl TabStrip {
    /// The whole strip of these tabs, keeping the cells of each and the active index.
    pub(super) fn new<I>(
        tabs: &[Tab<I>],
        active_index: usize,
        settings: &TabStripSettings,
        theme: &Theme,
    ) -> Self {
        let (spans, ranges) = create_spans(tabs, active_index, settings, theme);
        let natural = Line::from(spans);
        let (line, tab_cells) = line_to_portable_with_ranges(&natural, &ranges);
        let num_cells = count_cells(&line.spans);
        debug_assert_eq!(num_cells, count_portable_cells(&natural.spans));
        Self { num_cells, line, tab_cells, active_index }
    }

    /// The first cell to show in `width` cells so that the active tab is
    /// whole, moving as little as possible from `first_cell`. An active tab
    /// that does not fit is shown from its start.
    pub(super) fn first_cell_to_show(&self, first_cell: usize, width: usize) -> usize {
        let active_cells = &self.tab_cells[self.active_index];
        // A cut end gives one cell to its mark.
        let earliest_first_cell = (active_cells.end + 1).saturating_sub(width);
        let latest_first_cell = active_cells.start.saturating_sub(1);
        first_cell
            .max(earliest_first_cell)
            .min(latest_first_cell)
            .min(self.num_cells.saturating_sub(width))
    }

    /// The row from `first_cell` on, no wider than `width`, with a mark at
    /// each cut end.
    pub(super) fn to_line(&self, first_cell: usize, width: usize, theme: &Theme) -> Line<'static> {
        let shown = self.shown_part(first_cell, width);
        let mark_style = theme.style(Role::Muted);
        let mut spans = Vec::new();
        if shown.is_start_cut {
            push_text(&mut spans, CUT_MARK, mark_style);
        }
        push_cells(&mut spans, &self.line, &shown.cells);
        if shown.is_end_cut {
            push_text(&mut spans, CUT_MARK, mark_style);
        }
        spans.into()
    }

    /// Each tab with a cell on the screen, and where that is when the row from
    /// `first_cell` on is drawn at the top of `area`. The marks belong to none.
    pub(super) fn tab_areas(
        &self,
        first_cell: usize,
        area: Rect,
    ) -> impl Iterator<Item = (usize, Rect)> {
        let shown = self.shown_part(first_cell, area.width.into()).cells;
        let to_column = move |cell: usize| {
            let column = cell.clamp(shown.start, shown.end) - first_cell;
            area.x + u16::try_from(column).unwrap_or(area.width)
        };
        self.tab_cells
            .iter()
            .enumerate()
            .map(move |(index, cells)| {
                let start = to_column(cells.start);
                let width = to_column(cells.end) - start;
                let height = area.height.min(1);
                (index, Rect::new(start, area.y, width, height))
            })
            .filter(|(_, area)| !area.is_empty())
    }

    /// What `width` cells show from `first_cell` on. `width` is not 0.
    fn shown_part(&self, first_cell: usize, width: usize) -> ShownPart {
        let end_cell = (first_cell + width).min(self.num_cells);
        let is_start_cut = first_cell > 0;
        // One cell has room for one mark.
        let is_end_cut = end_cell < self.num_cells && !(is_start_cut && width == 1);
        ShownPart {
            is_start_cut,
            is_end_cut,
            cells: first_cell + usize::from(is_start_cut)..end_cell - usize::from(is_end_cut),
        }
    }
}

/// The cells between the marks, and which ends have one.
struct ShownPart {
    is_start_cut: bool,
    is_end_cut: bool,
    cells: Range<usize>,
}

/// Spans and ordered byte ranges in their concatenated text, including numbers.
fn create_spans<I>(
    tabs: &[Tab<I>],
    active_index: usize,
    settings: &TabStripSettings,
    theme: &Theme,
) -> (Vec<Span<'static>>, Vec<Range<usize>>) {
    let muted_style = theme.style(Role::Muted);
    let active_style = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    // A strip with a prefix is part of a sentence, and one without stands
    // alone, a space away from both edges.
    let edge = if settings.prefix.is_some() { "" } else { " " };
    let mut spans = Vec::new();
    let mut ranges = Vec::with_capacity(tabs.len());
    push_text(&mut spans, edge, muted_style);
    if let Some(prefix) = &settings.prefix {
        push_text(&mut spans, prefix, muted_style);
        push_text(&mut spans, &settings.separator, muted_style);
    }
    let mut offset: usize = spans.iter().map(|span| span.content.len()).sum();
    for (index, tab) in tabs.iter().enumerate() {
        if index > 0 {
            push_text(&mut spans, &settings.separator, muted_style);
            offset += settings.separator.len();
        }
        let start = offset;
        let is_active = index == active_index;
        if settings.is_numbered {
            let number = format!("{} ", index + 1);
            push_text(&mut spans, &number, muted_style);
            offset += number.len();
        }
        push_text(
            &mut spans,
            &tab.label,
            if is_active { active_style } else { muted_style },
        );
        offset += tab.label.len();
        ranges.push(start..offset);
    }
    push_text(&mut spans, edge, muted_style);
    (spans, ranges)
}

/// Adds the clusters of `line` that lie in `cells`. A wide one that lies half
/// outside leaves a space.
fn push_cells(spans: &mut Vec<Span<'static>>, line: &Line<'static>, cells: &Range<usize>) {
    let mut start_cell = 0;
    for span in &line.spans {
        for cluster in span.content.graphemes(true) {
            let end_cell = start_cell + cell_width(cluster);
            let num_shown = end_cell
                .min(cells.end)
                .saturating_sub(start_cell.max(cells.start));
            if num_shown == end_cell - start_cell {
                push_text(spans, cluster, span.style);
            } else {
                push_text(spans, &" ".repeat(num_shown), Style::new());
            }
            start_cell = end_cell;
        }
    }
}
```

In `crates/avandar-tui-widgets/src/layout/tabs.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::layout::Rect;
```

In `crates/avandar-tui-widgets/src/layout/tabs.rs`, replace:

```rust
use crate::draw::LinesWidget;
```

with:

```rust
use crate::draw::{DrawnAreas, LinesWidget};
```

In `crates/avandar-tui-widgets/src/layout/tabs.rs`, replace:

```rust
    first_cell: usize,
```

with:

```rust
    first_cell: usize,
    drawn_tabs: DrawnAreas<I>,
```

In `crates/avandar-tui-widgets/src/layout/tabs.rs`, replace:

```rust
            first_cell: 0,
```

with:

```rust
            first_cell: 0,
            drawn_tabs: DrawnAreas::new(),
```

In `crates/avandar-tui-widgets/src/layout/tabs.rs`, replace:

```rust
        LinesWidget(move |size: Size| {
            if size.width > 0 && size.height > 0 {
                let strip = self.create_strip(theme);
                self.first_cell = strip.first_cell_to_show(self.first_cell, size.width.into());
            }
            self.to_lines(WidthLimit::Cells(size.width), theme)
        })
```

with:

```rust
        LinesWidget(move |area: Rect| {
            self.record_area(area, theme);
            self.to_lines(WidthLimit::Cells(area.width), theme)
        })
    }

    /// Remembers which part of the strip is drawn, and where each tab is.
    fn record_area(&mut self, area: Rect, theme: &Theme) {
        if area.is_empty() {
            self.drawn_tabs.replace([]);
            return;
        }
        let strip = self.create_strip(theme);
        self.first_cell = strip.first_cell_to_show(self.first_cell, area.width.into());
        let areas = strip.tab_areas(self.first_cell, area);
        self.drawn_tabs
            .replace(areas.map(|(index, area)| (area, self.tabs[index].id.clone())));
```

Create `crates/avandar-tui-widgets/src/layout/tabs/target.rs`:

```rust
//! Where the tabs are, for an app that takes clicks.

use ratatui_mouse::HitAreas;

use super::TabsState;

#[cfg(test)]
mod tests;

/// What is under the pointer in a strip of tabs.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabsTarget<I> {
    /// A tab, with its number. A click calls [`TabsState::select`].
    Tab(I),
}

impl<I: Clone + Eq> TabsState<I> {
    /// Adds the areas of the last draw, bottom first.
    ///
    /// There are none before the first draw. A strip that was not drawn this
    /// frame must not be registered, which only the app knows.
    ///
    /// ```
    /// use avandar_tui_widgets::Theme;
    /// use avandar_tui_widgets::layout::{Tab, TabsState, TabsTarget};
    /// use ratatui::{buffer::Buffer, layout::Position, layout::Rect, widgets::Widget};
    /// use ratatui_mouse::HitAreas;
    ///
    /// let mut tabs = TabsState::new(Tab::permanent("main", "Main"));
    /// tabs.insert(Tab::new("notes", "notes"));
    /// // ` 1 Main  2 notes`
    /// let row = Rect::new(0, 0, 20, 1);
    /// let theme = Theme::from_background(None, false);
    /// tabs.to_widget_mut(&theme).render(row, &mut Buffer::empty(row));
    ///
    /// let mut hit_areas = HitAreas::new();
    /// tabs.register_hit_areas(&mut hit_areas, |target| target);
    /// if let Some(TabsTarget::Tab(id)) = hit_areas.target_at(Position::new(12, 0)) {
    ///     tabs.select(id);
    /// }
    /// assert_eq!(tabs.active_id(), &"notes");
    /// ```
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut HitAreas<T>,
        mut to_target: impl FnMut(TabsTarget<I>) -> T,
    ) {
        self.drawn_tabs
            .register(hit_areas, |id| to_target(TabsTarget::Tab(id)));
    }
}
```

The other parts only read the size from the area:

In `crates/avandar-tui-widgets/src/layout/banner.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::layout::Rect;
```

In `crates/avandar-tui-widgets/src/layout/banner.rs`, replace:

```rust
        LinesWidget(move |size: Size| self.to_lines(WidthLimit::Cells(size.width), theme))
```

with:

```rust
        LinesWidget(move |area: Rect| self.to_lines(WidthLimit::Cells(area.width), theme))
```

In `crates/avandar-tui-widgets/src/layout/status.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::layout::Rect;
```

In `crates/avandar-tui-widgets/src/layout/status.rs`, replace:

```rust
        LinesWidget(move |size: Size| self.to_lines(WidthLimit::Cells(size.width), theme))
```

with:

```rust
        LinesWidget(move |area: Rect| self.to_lines(WidthLimit::Cells(area.width), theme))
```

In `crates/avandar-tui-widgets/src/command/palette.rs`, replace:

```rust
        LinesWidget(move |size: Size| {
```

with:

```rust
        LinesWidget(move |area: Rect| {
            let size = area.as_size();
```

In `crates/avandar-tui-widgets/src/command/shortcuts/help.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::layout::{Rect, Size};
```

In `crates/avandar-tui-widgets/src/command/shortcuts/help.rs`, replace:

```rust
        LinesWidget(move |size: Size| {
            self.record_size(size);
            self.to_lines(size, theme)
```

with:

```rust
        LinesWidget(move |area: Rect| {
            self.record_size(area.as_size());
            self.to_lines(area.as_size(), theme)
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --features mouse --lib target`

Expected: PASS, 5 tests. In particular, the third tab responds at local
column 9 both at width 20 and after shrinking to 5 and expanding to 20.
Run `grep -rnE 'fn (build_spans|count_portable_cells)' crates/avandar-tui-widgets/src`.
Expect only the definition in `draw.rs`.

Run: `cargo test -p avandar-tui-widgets --lib`

Expected: PASS: without the feature nothing has changed.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-widgets
git commit -m "feat(widgets): tell the mouse where the tabs are"
```

### Task 2: Where the commands are

**Files:**

- Create: `src/command/palette/target.rs`, `src/command/palette/target/tests.rs`
  in `crates/avandar-tui-widgets/`
- Modify: `src/command/mod.rs`, `src/command/palette.rs`,
  `src/command/palette/layout.rs` in `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
```

with:

```rust
pub use motion::{KeyChord, ListSettings, Motion, MotionTable};
#[cfg(feature = "mouse")]
pub use palette::PaletteTarget;
```

In `crates/avandar-tui-widgets/src/command/palette.rs`, replace:

```rust
mod settings;
```

with:

```rust
mod settings;
#[cfg(feature = "mouse")]
mod target;
```

In `crates/avandar-tui-widgets/src/command/palette.rs`, replace:

```rust
pub use settings::PaletteSettings;
```

with:

```rust
pub use settings::PaletteSettings;
#[cfg(feature = "mouse")]
pub use target::PaletteTarget;
```

Create `crates/avandar-tui-widgets/src/command/palette/target/tests.rs`:

```rust
//! Tests for where the commands are, against the cells a draw leaves.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect, Size};
use ratatui::widgets::Widget;

use super::*;
use crate::command::{Motion, PaletteOutcome, PaletteRow, PaletteSettings};
use crate::style::theme::{Palette, Theme};

/// Twelve commands, `row00` to `row11`.
fn create_palette() -> PaletteState<usize> {
    let rows = (0..12)
        .map(|row| PaletteRow::new(row, format!("row{row:02}")))
        .collect();
    let mut settings = PaletteSettings::default().with_subtitle("subtitle");
    settings.list = settings.list.with_hint("hint");
    PaletteState::new("Commands", rows).with_settings(settings)
}

fn draw(palette: &mut PaletteState<usize>, area: Rect) -> (Buffer, HitAreas<PaletteTarget>) {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 30, 20));
    palette
        .to_widget_mut(&Theme::from_palette(Palette::NoColor))
        .render(area, &mut buffer);
    let mut hit_areas = HitAreas::new();
    palette.register_hit_areas(&mut hit_areas, |target| target);
    (buffer, hit_areas)
}

/// The command a row of the buffer shows.
fn command_on(buffer: &Buffer, y: u16) -> Option<usize> {
    let text: String = (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect();
    let (_, number) = text.split_once("row")?;
    number[..2].parse().ok()
}

/// Every cell of a command's row leads to it, and no other cell to any.
fn assert_rows_match(palette: &mut PaletteState<usize>, area: Rect) {
    let (buffer, hit_areas) = draw(palette, area);
    for position in buffer.area.positions() {
        let command = command_on(&buffer, position.y).filter(|_| area.contains(position));
        let target = hit_areas.target_at(position).cloned();
        assert_eq!(target, command.map(PaletteTarget::Row), "{area} {position}");
    }
}

#[test]
fn every_row_on_the_screen_has_its_target_at_every_height() {
    let mut palette = create_palette();
    for row in [0, 5, 11] {
        palette.highlight_row(row);
        for height in 0..=20 {
            assert_rows_match(&mut palette, Rect::new(4, 1, 20, height));
        }
    }
}

#[test]
fn a_filter_keeps_the_numbers_of_the_rows() {
    let mut palette = create_palette();
    let _ = palette.handle_paste("row1");
    assert_eq!(palette.visible_rows().collect::<Vec<_>>(), [10, 11]);
    assert_rows_match(&mut palette, Rect::new(0, 0, 30, 12));
    let _ = palette.handle_paste("nothing");
    assert!(draw(&mut palette, Rect::new(0, 0, 30, 12)).1.is_empty());
}

#[test]
fn a_click_highlights_a_row_and_an_app_may_choose_it() {
    let mut palette = create_palette();
    let (_, hit_areas) = draw(&mut palette, Rect::new(0, 0, 30, 20));
    let Some(PaletteTarget::Row(row)) = hit_areas.target_at(Position::new(9, 7)) else {
        panic!("a command is drawn there");
    };
    assert!(palette.highlight_row(*row));
    assert_eq!(palette.highlighted_row(), Some(4));
    assert_eq!(palette.apply(Motion::Open), PaletteOutcome::Chosen(4));
}

#[test]
fn lines_without_a_place_on_the_screen_have_no_areas() {
    let mut palette = create_palette();
    let mut hit_areas = HitAreas::new();
    palette.register_hit_areas(&mut hit_areas, |target| target);
    assert!(hit_areas.is_empty(), "nothing was drawn yet");

    assert!(!draw(&mut palette, Rect::new(0, 0, 30, 20)).1.is_empty());
    palette.record_size(Size::new(30, 20));
    palette.register_hit_areas(&mut hit_areas, |target| target);
    assert!(hit_areas.is_empty(), "no draw since the size was given");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --features mouse --lib target`

Expected: FAIL with ``error[E0583]: file not found for module `target` ``.

- [ ] **Step 3: Record the rows of the list**

A size without a place, given to `record_size`, clears them: lines an app prints
cannot be clicked.

In `crates/avandar-tui-widgets/src/command/palette/layout.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::layout::{Rect, Size};
```

In `crates/avandar-tui-widgets/src/command/palette/layout.rs`, replace:

```rust
    pub has_hint: bool,
```

with:

```rust
    pub has_hint: bool,
}

impl PaletteRows {
    /// The rows of the commands when the palette is drawn in `area`.
    pub fn list_area(self, area: Rect) -> Rect {
        let num_above =
            u16::from(self.has_subtitle) + u16::from(self.has_field) + u16::from(self.has_blank);
        Rect {
            y: area.y + num_above,
            height: self.list,
            ..area
        }
    }
```

In `crates/avandar-tui-widgets/src/command/palette.rs`, replace:

```rust
use crate::draw::LinesWidget;
```

with:

```rust
use crate::draw::{DrawnAreas, LinesWidget};
```

In `crates/avandar-tui-widgets/src/command/palette.rs`, replace:

```rust
    page_rows: u16,
```

with:

```rust
    page_rows: u16,
    drawn_rows: DrawnAreas<usize>,
```

In `crates/avandar-tui-widgets/src/command/palette.rs`, replace:

```rust
            page_rows: DEFAULT_PAGE_ROWS,
```

with:

```rust
            page_rows: DEFAULT_PAGE_ROWS,
            drawn_rows: DrawnAreas::new(),
```

In `crates/avandar-tui-widgets/src/command/palette.rs`, replace:

```rust
        self.page_rows = rows.list;
```

with:

```rust
        self.page_rows = rows.list;
        self.drawn_rows.replace([]);
```

In `crates/avandar-tui-widgets/src/command/palette.rs`, replace:

```rust
            self.record_size(size);
```

with:

```rust
            self.record_size(size);
            let list = self.split_rows(size).list_area(area);
            let shown = self.visible.iter().skip(self.first_shown).copied();
            self.drawn_rows.replace(list.rows().zip(shown));
```

Create `crates/avandar-tui-widgets/src/command/palette/target.rs`:

```rust
//! Where the commands are, for an app that takes clicks.

use ratatui_mouse::HitAreas;

use super::PaletteState;

#[cfg(test)]
mod tests;

/// What is under the pointer in a palette.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteTarget {
    /// The row of a command, in [`PaletteState::rows`]. A click calls
    /// [`PaletteState::highlight_row`].
    Row(usize),
}

impl<A: Clone> PaletteState<A> {
    /// Adds the areas of the last draw, bottom first.
    ///
    /// There are none before the first draw, or after
    /// [`record_size`](Self::record_size). A palette that was not drawn this
    /// frame must not be registered, which only the app knows.
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut HitAreas<T>,
        mut to_target: impl FnMut(PaletteTarget) -> T,
    ) {
        self.drawn_rows
            .register(hit_areas, |row| to_target(PaletteTarget::Row(row)));
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --features mouse --lib target`

Expected: PASS, 9 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): tell the mouse where the commands are"
```

### Task 3: The umbrella's glue

**Files:**

- Create: `tests/mouse_document.rs`, `tests/mouse_widgets.rs` in
  `crates/avandar-tui-kit/`
- Modify: `crates/avandar-tui-kit/Cargo.toml`, `Cargo.lock`

- [ ] **Step 1: Write the failing tests**

A workspace build turns every feature on and would hide missing glue, so these
run with the umbrella's own features. The one for documents drags over a table
from border to border.

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
crossterm.workspace = true
```

with:

```toml
crossterm.workspace = true
ratatui.workspace = true
```

Create `crates/avandar-tui-kit/tests/mouse_document.rs`:

```rust
//! With `mouse` and `document` both on, a selection is copied from the
//! document's own text, not from the cells that show it.
#![cfg(all(feature = "mouse", feature = "markdown", feature = "widgets"))]

use std::time::Instant;

use avandar_tui_kit::document::{
    Document, DocumentSettings, DocumentState, DocumentSurface, MarkdownSettings,
};
use avandar_tui_kit::mouse::{
    HitAreas, MouseController, MouseOutcome, MouseSettings, SelectableSurface, SurfaceSet,
};
use avandar_tui_kit::widgets::{Palette, Theme};
use crossterm::event::{Event, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

const TABLE: &str = "| File | Status |\n| --- | --- |\n| a.rs | done |\n";

/// An app whose whole screen is one document.
struct OneDocument<'a>(DocumentSurface<'a>);

impl SurfaceSet<()> for OneDocument<'_> {
    fn surface_mut(&mut self, (): &()) -> Option<&mut dyn SelectableSurface> {
        Some(&mut self.0)
    }
}

/// Draws a table and drags from one cell of the screen to another.
fn copy_by_dragging(from: (u16, u16), to: (u16, u16)) -> MouseOutcome<()> {
    let area = Rect::new(0, 0, 30, 6);
    let document = Document::from_markdown(TABLE, MarkdownSettings::default());
    let mut state = DocumentState::new(document, DocumentSettings::default());
    state
        .to_widget_mut(&Theme::from_palette(Palette::NoColor))
        .render(area, &mut Buffer::empty(area));

    let mut hit_areas = HitAreas::new();
    hit_areas.push(area, ());
    let mut surfaces = OneDocument(state.to_surface_mut());
    let mut controller = MouseController::new(MouseSettings::default());
    let mut handle = |kind, (column, row)| {
        let mouse = MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        };
        controller
            .handle_event(
                &Event::Mouse(mouse),
                Instant::now(),
                &hit_areas,
                &mut surfaces,
            )
            .outcome
    };
    let _ = handle(MouseEventKind::Down(MouseButton::Left), from);
    let _ = handle(MouseEventKind::Drag(MouseButton::Left), to);
    handle(MouseEventKind::Up(MouseButton::Left), to)
}

#[test]
fn a_table_is_copied_as_its_cells_with_tabs_between_them() {
    let copied = "File\tStatus\na.rs\tdone".to_owned();
    let expected = MouseOutcome::Copy {
        target: (),
        text: copied,
    };
    assert_eq!(copy_by_dragging((0, 0), (29, 4)), expected);
}

#[test]
fn a_border_alone_copies_nothing() {
    let outcome = copy_by_dragging((0, 0), (16, 0));
    assert!(!matches!(outcome, MouseOutcome::Copy { .. }), "{outcome:?}");
}
```

Create `crates/avandar-tui-kit/tests/mouse_widgets.rs`:

```rust
//! With `mouse` and `widgets` both on, the parts say where they can be clicked.
#![cfg(all(feature = "mouse", feature = "widgets"))]

use avandar_tui_kit::mouse::HitAreas;
use avandar_tui_kit::widgets::command::{PaletteRow, PaletteState, PaletteTarget};
use avandar_tui_kit::widgets::layout::{Tab, TabsState, TabsTarget};
use avandar_tui_kit::widgets::{Palette, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::Widget;

/// What an app with both parts points at.
#[derive(Debug, PartialEq)]
enum Target {
    Tabs(TabsTarget<char>),
    Palette(PaletteTarget),
}

#[test]
fn both_parts_register_their_areas_with_the_mouse_crate() {
    let theme = Theme::from_palette(Palette::NoColor);
    let mut buffer = Buffer::empty(Rect::new(0, 0, 20, 5));
    let mut tabs = TabsState::new(Tab::new('a', "alpha"));
    tabs.insert(Tab::new('b', "beta"));
    let mut palette = PaletteState::new("Commands", vec![PaletteRow::new((), "Run")]);
    tabs.to_widget_mut(&theme)
        .render(Rect::new(0, 0, 20, 1), &mut buffer);
    palette
        .to_widget_mut(&theme)
        .render(Rect::new(0, 1, 20, 4), &mut buffer);

    let mut hit_areas = HitAreas::new();
    tabs.register_hit_areas(&mut hit_areas, Target::Tabs);
    palette.register_hit_areas(&mut hit_areas, Target::Palette);
    let target_at = |x, y| hit_areas.target_at(Position::new(x, y));
    assert_eq!(target_at(12, 0), Some(&Target::Tabs(TabsTarget::Tab('b'))));
    assert_eq!(target_at(0, 1), None, "the field is no command");
    assert_eq!(
        target_at(5, 3),
        Some(&Target::Palette(PaletteTarget::Row(0)))
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-kit --features mouse,markdown,widgets --test mouse_widgets --test mouse_document`

Expected: FAIL with ``no method named `register_hit_areas` `` and ``no method
named `to_surface_mut` ``.

- [ ] **Step 3: Turn the two features on with `mouse`**

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
mouse = ["dep:ratatui-mouse", "avandar-tui-term?/mouse", "avandar-tui-pty?/mouse"]
```

with:

```toml
mouse = [
    "dep:ratatui-mouse",
    # Glue: each adds to a block that is on, and turns none on.
    "avandar-tui-document?/mouse",
    "avandar-tui-pty?/mouse",
    "avandar-tui-term?/mouse",
    "avandar-tui-widgets?/mouse",
]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-kit --features mouse,markdown,widgets --test mouse_widgets --test mouse_document`

Expected: PASS, 1 test in `mouse_widgets` and 2 in `mouse_document`.

Run: `cargo tree -p avandar-tui-kit --features mouse --edges normal --depth 1`

Expected: `ratatui-mouse` and no crate named `avandar-tui-`. The feature adds to
a block that is on and turns none on.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-kit
git commit -m "feat(kit): let the mouse reach widgets and documents"
```

### Task 4: Clicks in xterm.js and tmux

The proof this slice owes: a click and the wheel reach the right thing in a real
terminal.

**Files:**

- Create: `rig/xterm/src/labs/widget_lab/{pointer,pointer_steps}.mjs`;
  `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`
- Modify: `rig/xterm/src/labs/widget_lab.mjs`,
  `rig/xterm/src/labs/widget_lab/{exits,steps}.mjs`;
  `examples/widget_lab.rs`, `examples/widget_lab/{app,args,draw,records}.rs` and
  `Cargo.toml` in `crates/avandar-tui-widgets/`; `Cargo.lock`

- [ ] **Step 1: Write the failing scenarios**

`clicks` takes the areas from the laboratory's log and first checks that the
terminal shows each label there. One label is wide, and a tab after it is
clicked, so a cell counted differently shows. `pointer_steps.mjs` has what the
steps must do, and the Orca driver uses it too.

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
/** The widget laboratory: keys, chords and pastes as the parts that read them see them. */
```

with:

```js
/** The widget laboratory: keys, pastes and clicks as the parts that take them see them. */
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
} from './widget_lab/keys.mjs';
```

with:

```js
} from './widget_lab/keys.mjs';
import { runClicksScenario, runPartsScenario } from './widget_lab/pointer.mjs';
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
  features: [],
  summary: 'Chords, Alt keys, line editing and pastes',
```

with:

```js
  features: ['mouse'],
  summary: 'Chords, Alt keys, line editing, pastes, tabs, a palette and clicks',
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
    },
  },
```

with:

```js
    },
    parts: {
      ...EVERYWHERE,
      summary: 'Keys select a tab and choose a command',
      run: runPartsScenario,
    },
    clicks: {
      ...EVERYWHERE,
      summary: 'A click and the wheel reach the tab or the command under the pointer',
      run: runClicksScenario,
    },
  },
```

Create `rig/xterm/src/labs/widget_lab/pointer_steps.mjs`:

```js
/** What clicks and the wheel must do, for the drivers that point at the laboratory. */

import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';

export const TAB_LABELS = Object.freeze({
  'Tabs(Tab("main"))': '1 Main',
  'Tabs(Tab("notes"))': '2 Notes',
  'Tabs(Tab("wide"))': '3 日本',
  'Tabs(Tab("last"))': '4 Last',
});

const tabs = (didChange, active) => ({ part: 'tabs', did_change: didChange, active });
const palette = (outcome, highlighted) => ({ part: 'palette', outcome, query: '', highlighted });

/**
 * Each step points at a target, `start` and `end` being the first and last cell
 * of its area and `after` the cell beyond it. The wheel moves three commands.
 */
export const POINTER_STEPS = Object.freeze([
  { target: 'Tabs(Tab("notes"))', cell: 'start', action: 'click', answer: tabs(true, 1) },
  { target: 'Tabs(Tab("last"))', cell: 'end', action: 'click', answer: tabs(true, 3) },
  { target: 'Tabs(Tab("wide"))', cell: 'end', action: 'click', answer: tabs(true, 2) },
  { target: 'Tabs(Tab("wide"))', cell: 'start', action: 'click', answer: tabs(false, 2) },
  { target: 'Tabs(Tab("main"))', cell: 'after', action: 'click', answer: null },
  { target: 'PaletteRow(Row(2))', cell: 'start', action: 'click', answer: palette('Clicked', 2) },
  { target: 'PaletteRow(Row(0))', cell: 'end', action: 'wheel-down', answer: palette('Scrolled(3)', 5) },
  { target: 'Palette', cell: 'start', action: 'wheel-down', answer: palette('Scrolled(3)', 8) },
  { target: 'Palette', cell: 'start', action: 'wheel-up', answer: palette('Scrolled(-3)', 5) },
]);

/** The event that ends each action. */
export const LAST_EVENTS = Object.freeze({
  click: 'Up(Left)', 'wheel-down': 'ScrollDown', 'wheel-up': 'ScrollUp',
});

/** The areas the laboratory logged last. */
export function findAreas(records) {
  return records.findLast((record) => record.areas !== undefined).areas;
}

/** The cell of `areas` that a step points at. */
export function findCell(areas, target, cell) {
  const area = areas.find((candidate) => candidate.target === target);
  assert.ok(area, `${target} is not on the screen`);
  const column = { start: area.x, end: area.x + area.width - 1, after: area.x + area.width }[cell];
  return { column, row: area.y };
}

/** Checks what one step logged. */
export function assertAnswer(records, { target, cell, action, answer }) {
  const change = records.find((record) => record.part !== undefined) ?? null;
  assert.deepEqual(change, answer, `${action} at the ${cell} of ${target}: ${JSON.stringify(records)}`);
}

/** The first command on the screen once the list has scrolled. */
export function findFirstCommand(areas) {
  const { target } = areas.find((area) => area.target.startsWith('PaletteRow('));
  const row = Number(/\d+/.exec(target)[0]);
  assert.ok(row > 0, 'the list must have scrolled');
  return { target, row };
}

/** The text of `rows` in an area. A wide character takes two cells. */
export function readAreaText(rows, { x, y, width }) {
  const cells = [...(rows[y] ?? '')].flatMap((character) => (
    /[\u3000-\u9fff]/u.test(character) ? [character, ''] : [character]
  ));
  return cells.slice(x, x + width).join('');
}

/** Checks that each area holds what its target is called. */
function assertAreasShowTheirTargets(areas, rows) {
  for (const area of areas) {
    const row = /^PaletteRow\(Row\((\d+)\)\)$/.exec(area.target)?.[1];
    const label = row === undefined
      ? TAB_LABELS[area.target]
      : `Command ${String(Number(row) + 1).padStart(2, '0')}`;
    if (label !== undefined) {
      const text = readAreaText(rows, area);
      assert.ok(text.includes(label), `${area.target} is drawn as '${text}'`);
    }
  }
}

/** Waits until the terminal shows in each area what its target is called. */
export async function waitForAreasOnScreen(areas, readRows, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  for (;;) {
    const rows = await readRows();
    try {
      return assertAreasShowTheirTargets(areas, rows);
    } catch (error) {
      if (Date.now() > deadline) throw error;
    }
    await delay(50);
  }
}
```

Create `rig/xterm/src/labs/widget_lab/pointer.mjs`:

```js
/** Clicks, the wheel, and the two parts they act on. */

import assert from 'node:assert/strict';

import { clickCell, wheelAtCell } from '../../cell_coords.mjs';
import { readCompleteJsonLines } from '../../ready_waiter.mjs';
import { readScreenRows } from '../support/screen_rows.mjs';
import {
  assertAnswer, findAreas, findCell, findFirstCommand, LAST_EVENTS, POINTER_STEPS, waitForAreasOnScreen,
} from './pointer_steps.mjs';
import { moveFocus, runAwaitedStep, typeText, withWidgetLab } from './steps.mjs';

// xterm.js sends one report for a turn of 100 pixels.
const WHEEL_PIXELS = Object.freeze({ 'wheel-down': 100, 'wheel-up': -100 });

/** Points at one cell and returns what that caused. */
async function runPointerStep(context, terminalState, { target, cell, action }) {
  const { column, row } = findCell(findAreas(readCompleteJsonLines(context.logPath)), target, cell);
  const { page } = context.bridge;
  const performAction = () => (action === 'click'
    ? clickCell(page, terminalState, column, row)
    : wheelAtCell(page, terminalState, column, row, 0, WHEEL_PIXELS[action]));
  const isLastEvent = (record) => record.kind === LAST_EVENTS[action];
  return runAwaitedStep(context, performAction, isLastEvent, `${action} at ${target}`);
}

/** Every area is where its target is drawn, and a click or a turn there acts on it. */
export function runClicksScenario(runtime) {
  return withWidgetLab(runtime, 'clicks', async (context) => {
    const terminalState = await context.bridge.getTerminalState(context.timeoutMs);
    const readAreas = async () => {
      const areas = findAreas(readCompleteJsonLines(context.logPath));
      await waitForAreasOnScreen(areas, () => readScreenRows(context), context.timeoutMs);
      return areas;
    };
    await readAreas();
    for (const step of POINTER_STEPS) {
      assertAnswer(await runPointerStep(context, terminalState, step), step);
    }
    const wheel = { target: 'Palette', cell: 'start', action: 'wheel-down' };
    for (let numTurns = 0; numTurns < 10; numTurns += 1) await runPointerStep(context, terminalState, wheel);
    const { target, row } = findFirstCommand(await readAreas());
    const records = await runPointerStep(context, terminalState, { target, cell: 'start', action: 'click' });
    assert.equal(records.find((record) => record.part === 'palette')?.highlighted, row);
    return { numSteps: POINTER_STEPS.length, firstCommandAfterScrolling: row };
  });
}

/** The tabs and the palette with keys alone. */
export function runPartsScenario(runtime) {
  return withWidgetLab(runtime, 'parts', async (context) => {
    await moveFocus(context, 'list');
    await moveFocus(context, 'tabs');
    // Inside tmux, Escape and the F2 of the fence arrive as Esc, O and Q when they come together.
    const expectPart = async (key, answer) => {
      const records = await runAwaitedStep(
        context, () => context.bridge.page.keyboard.press(key), (record) => record.part !== undefined, key,
      );
      assert.deepEqual(records.find((record) => record.part !== undefined), answer, key);
    };
    await expectPart('ArrowRight', { part: 'tabs', did_change: true, active: 1 });
    await expectPart('ArrowLeft', { part: 'tabs', did_change: true, active: 0 });
    await expectPart('ArrowLeft', { part: 'tabs', did_change: true, active: 3 });
    await expectPart('2', { part: 'tabs', did_change: true, active: 1 });
    await moveFocus(context, 'palette');
    await typeText(context, 'and 5');
    const palette = (outcome, highlighted, query = 'and 5') => (
      { part: 'palette', outcome, query, highlighted });
    await expectPart('ArrowDown', palette('Consumed', 14));
    await expectPart('Enter', palette('Chosen(15)', 14));
    await expectPart('Backspace', palette('Consumed', 0, 'and '));
    await expectPart('Escape', palette('Cancelled', 0, 'and '));
    return { passed: true };
  });
}
```

In `rig/xterm/src/labs/widget_lab/steps.mjs`, replace:

```js
/** Pastes `text` and waits for `isArrived` before the fence, which is typed. */
export function pasteText(context, text, isArrived) {
  return runFencedStep(context, async () => {
    const numRecords = readCompleteJsonLines(context.logPath).length;
    await context.bridge.pasteText(text);
```

with:

```js
/**
 * Runs `performAction` and waits until its records satisfy `isArrived` before
 * the fence, for an action that does not come through the keyboard.
 */
function runArrivedStep(context, performAction, isArrived, label) {
  return runFencedStep(context, async () => {
    const numRecords = readCompleteJsonLines(context.logPath).length;
    await performAction();
```

In `rig/xterm/src/labs/widget_lab/steps.mjs`, replace:

```js
      'the paste',
    );
  }, 'a paste');
```

with:

```js
      label,
    );
  }, label);
}

/** Pastes `text` and waits for `isArrived` before the fence, which is typed. */
export function pasteText(context, text, isArrived) {
  return runArrivedStep(context, () => context.bridge.pasteText(text), isArrived, 'a paste');
}

/** Runs `performAction` and waits for a record that `isLastRecord` accepts. */
export function runAwaitedStep(context, performAction, isLastRecord, label) {
  return runArrivedStep(context, performAction, (records) => records.some(isLastRecord), label);
```

In `rig/xterm/src/labs/widget_lab/exits.mjs`, replace:

```js
    await waitForProbeReady(context.logPath, context.timeoutMs, context.session.exitPromise);
```

with:

```js
    await waitForProbeReady(context.logPath, context.timeoutMs, context.session.exitPromise);
    const stateBeforeExit = await context.bridge.getTerminalState(context.timeoutMs);
    assert.notEqual(stateBeforeExit.mouseTrackingMode, 'none', 'the laboratory must ask for the mouse');
```

- [ ] **Step 2: Run them**

Run: `just xterm widget_lab`

Expected: FAIL with `the laboratory must ask for the mouse`.

- [ ] **Step 3: Give the laboratory tabs, a palette and the mouse**

`app.rs` keeps the tables and the events, and the parts move to a file of their
own.

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
avandar-tui-term.workspace = true
```

with:

```toml
avandar-tui-term = { workspace = true, features = ["mouse"] }
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml

[lints]
```

with:

```toml

[[example]]
name = "widget_lab"
required-features = ["mouse"]

[lints]
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
//! A laboratory for the parts that read keys. It logs every event it gets and
//! what the crate makes of it, so a harness can press real keys and check.
```

with:

```rust
//! A laboratory for the parts that take keys and clicks. It logs every event it
//! gets and what the crate makes of it, so a harness can press real keys, click
//! real cells and check.
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
mod log;
```

with:

```rust
mod log;
#[path = "widget_lab/parts.rs"]
mod parts;
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
```

with:

```rust
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
    let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen())?;
```

with:

```rust
    let settings = TerminalSettings::full_screen().with_step(TerminalStep::Mouse);
    let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &settings)?;
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
    terminal.draw(|frame| draw::draw(frame, &app))?;
    log.write_all(&app.describe_tables())?;
```

with:

```rust
    terminal.draw(|frame| draw::draw(frame, &mut app))?;
    log.write_all(&app.describe_tables())?;
    log.write_all(app.describe_new_areas().as_slice())?;
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
        terminal.draw(|frame| draw::draw(frame, &app))?;
```

with:

```rust
        terminal.draw(|frame| draw::draw(frame, &mut app))?;
        log.write_all(app.describe_new_areas().as_slice())?;
```

Create `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`:

```rust
//! The parts on the screen, and what a key, a paste or the mouse does to them.

use avandar_tui_widgets::command::{
    KeyChord, Motion, MotionTable, PaletteRow, PaletteState, PaletteTarget,
};
use avandar_tui_widgets::input::LineEditor;
use avandar_tui_widgets::layout::{Tab, TabsState, TabsTarget};
use crossterm::event::{KeyCode, KeyEvent};
use serde_json::{Value, json};

const PREVIOUS_TAB: KeyChord = KeyChord::plain(KeyCode::Left);
const NEXT_TAB: KeyChord = KeyChord::plain(KeyCode::Right);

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

/// A wide label comes before the last tab, so a click on that one lands only
/// where the terminal and the crate count the same cells.
const TABS: [(&str, &str); 4] = [
    ("main", "Main"),
    ("notes", "Notes"),
    ("wide", "日本"),
    ("last", "Last"),
];

/// More commands than any window has rows.
const NUM_COMMANDS: usize = 60;

/// The part that gets the keys.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Field,
    List,
    Tabs,
    Palette,
}

/// What the mouse can point at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Tabs(TabsTarget<&'static str>),
    /// The palette around its rows.
    Palette,
    PaletteRow(PaletteTarget),
}

/// Everything on the screen.
pub struct Parts {
    pub focus: Focus,
    pub field: LineEditor,
    pub motions: Vec<Motion>,
    pub highlighted: usize,
    pub tabs: TabsState<&'static str>,
    pub palette: PaletteState<usize>,
}

impl Parts {
    pub fn new() -> Self {
        let [(first_id, first_label), other_tabs @ ..] = TABS;
        let mut tabs = TabsState::new(Tab::permanent(first_id, first_label));
        for (id, label) in other_tabs {
            tabs.insert(Tab::new(id, label));
        }
        let commands = (1..=NUM_COMMANDS)
            .map(|number| PaletteRow::new(number, format!("Command {number:02}")))
            .collect();
        Self {
            focus: Focus::Field,
            field: LineEditor::new(),
            motions: PLAIN_MOTIONS
                .into_iter()
                .chain((1..=9).map(Motion::Numbered))
                .collect(),
            highlighted: 0,
            tabs,
            palette: PaletteState::new("Commands", commands),
        }
    }

    /// Gives the keys to the next part.
    pub fn focus_next(&mut self) -> Value {
        let (focus, name) = match self.focus {
            Focus::Field => (Focus::List, "list"),
            Focus::List => (Focus::Tabs, "tabs"),
            Focus::Tabs => (Focus::Palette, "palette"),
            Focus::Palette => (Focus::Field, "line"),
        };
        self.focus = focus;
        json!({"focus": name})
    }

    /// Gives `key` to the focused part. `table` is for the two without keys
    /// of their own.
    pub fn handle_key(&mut self, key: &KeyEvent, table: &MotionTable<Motion>) -> Value {
        let motion = table.motion_for(key).copied();
        match self.focus {
            Focus::Field => {
                let outcome = self.field.handle_key(key);
                self.record_line(&format!("{outcome:?}"))
            }
            Focus::List => self.move_list(motion),
            Focus::Tabs => {
                let did_change = match motion {
                    _ if PREVIOUS_TAB.matches(key) => self.tabs.cycle(-1),
                    _ if NEXT_TAB.matches(key) => self.tabs.cycle(1),
                    Some(Motion::Numbered(number)) => self.tabs.select_number(number.into()),
                    _ => false,
                };
                self.record_tabs(did_change)
            }
            Focus::Palette => {
                let outcome = self.palette.handle_key(key);
                self.record_palette(&format!("{outcome:?}"))
            }
        }
    }

    /// Pastes into the focused part, if it has a field.
    pub fn handle_paste(&mut self, text: &str) -> Option<Value> {
        match self.focus {
            Focus::Field => {
                let outcome = self.field.handle_paste(text);
                Some(self.record_line(&format!("{outcome:?}")))
            }
            Focus::Palette => {
                let outcome = self.palette.handle_paste(text);
                Some(self.record_palette(&format!("{outcome:?}")))
            }
            Focus::List | Focus::Tabs => None,
        }
    }

    /// Does what a click on `target` asks for.
    pub fn click(&mut self, target: &Target) -> Option<Value> {
        match target {
            Target::Tabs(TabsTarget::Tab(id)) => {
                let did_change = self.tabs.select(id);
                Some(self.record_tabs(did_change))
            }
            Target::PaletteRow(PaletteTarget::Row(row)) => {
                self.palette.highlight_row(*row);
                Some(self.record_palette("Clicked"))
            }
            _ => None,
        }
    }

    /// Turns the wheel by `rows` over `target`.
    pub fn scroll(&mut self, target: &Target, rows: i32) -> Option<Value> {
        if matches!(target, Target::Tabs(_)) {
            return None;
        }
        let moved_rows = self.palette.scroll_by(rows);
        Some(self.record_palette(&format!("Scrolled({moved_rows})")))
    }

    fn move_list(&mut self, motion: Option<Motion>) -> Value {
        let previous = self.highlighted;
        let last = self.motions.len() - 1;
        self.highlighted = match motion {
            Some(Motion::Up(rows)) => previous.saturating_sub(usize::from(rows)),
            Some(Motion::Down(rows)) => last.min(previous + usize::from(rows)),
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

    fn record_line(&self, outcome: &str) -> Value {
        json!({
            "part": "line",
            "outcome": outcome,
            "text": self.field.text(),
            "cursor": self.field.cursor(),
        })
    }

    fn record_tabs(&self, did_change: bool) -> Value {
        json!({
            "part": "tabs",
            "did_change": did_change,
            "active": self.tabs.active_index(),
        })
    }

    fn record_palette(&self, outcome: &str) -> Value {
        json!({
            "part": "palette",
            "outcome": outcome,
            "query": self.palette.query(),
            "highlighted": self.palette.highlighted_row(),
        })
    }
}
```

Replace all of `crates/avandar-tui-widgets/examples/widget_lab/app.rs` with:

```rust
//! The laboratory's state: its parts, every table, and what each event means.

use std::time::Instant;

use avandar_tui_widgets::command::{
    KeyChord, Motion, MotionTable, VimGrammar, VimOutcome, decode_alt_key, is_press,
};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui_mouse::{HitAreas, MouseController, MouseOutcome, MouseSettings, NoSurfaces};
use serde_json::{Map, Value, json};

use crate::parts::{Parts, Target};
use crate::records::{record_from_event, records_from_areas};

const QUIT: KeyChord = KeyChord::ctrl('q');
const PANIC: KeyChord = KeyChord::ctrl('x');
const FOCUS: KeyChord = KeyChord::plain(KeyCode::Tab);
const FENCE: KeyChord = KeyChord::plain(KeyCode::F(2));

/// What the loop does after an event.
pub enum Step {
    Continue(Vec<Value>),
    Quit,
    Panic,
}

/// Everything the laboratory holds.
pub struct App {
    pub parts: Parts,
    /// Where the last frame drew what can be clicked.
    pub hit_areas: HitAreas<Target>,
    mouse: MouseController<Target>,
    logged_areas: Value,
    tables: [(&'static str, MotionTable<Motion>); 3],
    grammar: VimGrammar,
    num_fences: u32,
}

impl App {
    pub fn new() -> Self {
        Self {
            parts: Parts::new(),
            hit_areas: HitAreas::new(),
            mouse: MouseController::new(MouseSettings::default()),
            logged_areas: Value::Null,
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
                .parts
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

    /// The areas of the last frame, when they are not the ones of the frame
    /// before, for a harness to point at.
    pub fn describe_new_areas(&mut self) -> Option<Value> {
        let areas = records_from_areas(&self.hit_areas);
        if areas == self.logged_areas {
            return None;
        }
        self.logged_areas = areas.clone();
        Some(json!({"areas": areas}))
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
            records.push(if FOCUS.matches(key) {
                self.parts.focus_next()
            } else {
                self.parts.handle_key(key, &self.tables[1].1)
            });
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

    /// A paste goes to the focused part, and the mouse to what is under it.
    fn handle_other(&mut self, event: &Event) -> Vec<Value> {
        let change = match event {
            Event::Paste(text) => self.parts.handle_paste(text),
            _ => self.handle_mouse(event),
        };
        record_from_event(event).into_iter().chain(change).collect()
    }

    fn handle_mouse(&mut self, event: &Event) -> Option<Value> {
        let now = Instant::now();
        let report = self
            .mouse
            .handle_event(event, now, &self.hit_areas, &mut NoSurfaces);
        match report.outcome {
            MouseOutcome::Clicked { target, .. } => self.parts.click(&target),
            MouseOutcome::Wheel { target, rows, .. } => self.parts.scroll(&target, rows),
            _ => None,
        }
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

Replace all of `crates/avandar-tui-widgets/examples/widget_lab/draw.rs` with:

```rust
//! Draws the parts, and notes where the mouse can reach them.

use avandar_tui_widgets::layout::scroll::first_row_to_show;
use avandar_tui_widgets::layout::{Panel, split_columns};
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::text::{Line, Span};
use ratatui_mouse::HitAreas;

use crate::app::App;
use crate::parts::{Focus, Parts, Target};

const KEYS: &str = "Tab focus  F2 fence  Ctrl+Q quit  Ctrl+X panic";
const FIELD_LABEL: &str = "Field: ";

/// The narrowest window with room for the palette beside the list.
const MIN_COLUMNS_WIDTH: u16 = 60;
const GUTTER: u16 = 2;

/// Draws one frame.
pub fn draw(frame: &mut Frame<'_>, app: &mut App) {
    let theme = Theme::from_palette(Palette::NoColor);
    let [keys_row, field_row, tabs_row, body] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(frame.area());
    let (list_area, palette_area) = split_columns(body, MIN_COLUMNS_WIDTH, GUTTER);
    let App {
        parts, hit_areas, ..
    } = app;
    hit_areas.clear();
    frame.render_widget(Line::styled(KEYS, theme.style(Role::Muted)), keys_row);
    draw_field(frame, parts, field_row, &theme);
    draw_tabs(frame, parts, hit_areas, tabs_row, &theme);
    draw_list(frame, parts, list_area, &theme);
    if let Some(palette_area) = palette_area {
        draw_palette(frame, parts, hit_areas, palette_area, &theme);
    }
}

fn draw_field(frame: &mut Frame<'_>, parts: &Parts, row: Rect, theme: &Theme) {
    let [label_area, text_area] =
        Layout::horizontal([Constraint::Length(7), Constraint::Min(0)]).areas(row);
    let label_role = if parts.focus == Focus::Field {
        Role::Heading
    } else {
        Role::Muted
    };
    frame.render_widget(
        Line::styled(FIELD_LABEL, theme.style(label_role)),
        label_area,
    );
    let view = parts.field.view(text_area.width, None);
    frame.render_widget(Line::from(view.text), text_area);
    if parts.focus == Focus::Field {
        frame.set_cursor_position(Position::new(text_area.x + view.cursor_column, text_area.y));
    }
}

fn draw_tabs(
    frame: &mut Frame<'_>,
    parts: &mut Parts,
    hit_areas: &mut HitAreas<Target>,
    row: Rect,
    theme: &Theme,
) {
    frame.render_widget(parts.tabs.to_widget_mut(theme), row);
    parts.tabs.register_hit_areas(hit_areas, Target::Tabs);
}

fn draw_list(frame: &mut Frame<'_>, parts: &Parts, area: Rect, theme: &Theme) {
    let num_rows = parts.motions.len();
    let first_row = first_row_to_show(0, parts.highlighted, usize::from(area.height), num_rows);
    let rows = parts.motions.iter().enumerate().skip(first_row);
    for ((index, motion), row_area) in rows.zip(area.rows()) {
        let is_highlighted = index == parts.highlighted && parts.focus == Focus::List;
        let line = if is_highlighted {
            let style = theme.selected_over(ratatui::style::Style::new());
            Line::from(Span::styled(format!("> {motion:?}"), style))
        } else {
            Line::from(format!("  {motion:?}"))
        };
        frame.render_widget(line, row_area);
    }
}

/// The palette's own area is below its rows, so the wheel turns over both.
fn draw_palette(
    frame: &mut Frame<'_>,
    parts: &mut Parts,
    hit_areas: &mut HitAreas<Target>,
    area: Rect,
    theme: &Theme,
) {
    let is_focused = parts.focus == Focus::Palette;
    let panel = Panel::new(parts.palette.title())
        .with_focus(is_focused)
        .to_block(area.width, theme);
    let inside = panel.inner(area);
    frame.render_widget(panel, area);
    frame.render_widget(parts.palette.to_widget_mut(theme), inside);
    hit_areas.push(area, Target::Palette);
    parts
        .palette
        .register_hit_areas(hit_areas, Target::PaletteRow);
    if let Some(cursor) = parts.palette.cursor_position(inside).filter(|_| is_focused) {
        frame.set_cursor_position(cursor);
    }
}
```

In `crates/avandar-tui-widgets/examples/widget_lab/records.rs`, replace:

```rust
use crossterm::event::{Event, KeyEvent, KeyModifiers};
use serde_json::{Value, json};
```

with:

```rust
use crossterm::event::{Event, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui_mouse::HitAreas;
use serde_json::{Value, json};

use crate::parts::Target;
```

In `crates/avandar-tui-widgets/examples/widget_lab/records.rs`, replace:

```rust
        Event::Paste(text) => Some(json!({"event": "paste", "text": text})),
```

with:

```rust
        Event::Paste(text) => Some(json!({"event": "paste", "text": text})),
        // Windows reports the pointer without a button too.
        Event::Mouse(mouse) if mouse.kind != MouseEventKind::Moved => {
            Some(record_from_mouse(*mouse))
        }
```

In `crates/avandar-tui-widgets/examples/widget_lab/records.rs`, replace:

```rust
    })
```

with:

```rust
    })
}

fn record_from_mouse(mouse: MouseEvent) -> Value {
    json!({
        "event": "mouse",
        "kind": format!("{:?}", mouse.kind),
        "column": mouse.column,
        "row": mouse.row,
        "modifiers": modifiers_to_names(mouse.modifiers),
    })
}

/// Each area with its target, bottom first.
pub fn records_from_areas(hit_areas: &HitAreas<Target>) -> Value {
    hit_areas
        .iter()
        .map(|(area, target)| {
            json!({
                "target": format!("{target:?}"),
                "x": area.x,
                "y": area.y,
                "width": area.width,
                "height": area.height,
            })
        })
        .collect()
```

In `crates/avandar-tui-widgets/examples/widget_lab/args.rs`, replace:

```rust
Show the parts that read keys, and log what they make of every event.
```

with:

```rust
Show the parts that take keys and clicks, and log what they make of each.
```

In `crates/avandar-tui-widgets/examples/widget_lab/args.rs`, replace:

```rust
quits, Ctrl+X panics. Every other key goes to the focused part.
```

with:

```rust
quits, Ctrl+X panics. Every other key goes to the focused part.

Mouse: a click selects a tab or a command, and the wheel moves through the
commands.
```

- [ ] **Step 4: Run them again**

```sh
just xterm widget_lab
just xterm-tmux stock widget_lab
just xterm-tmux full widget_lab
```

Expected: PASS, three times, for the scenarios of `m10-keys` and for `parts` and
`clicks`. The report of `clicks` has `numSteps` 9.

If a step of `clicks` fails, its message has the event that arrived with its
cell:

- **The cell is not the one that was clicked.** The terminal and the crate count
  a label differently. Take the characters between the start of the row and the
  click, find the one that `docs/terminals.md` does not list as measured, and
  correct the crate's width of it. Do not move the click.
- **The cell is right and the target is not.** The area is wrong: the test of
  Task 1 or 2 has a gap. Add the case there first.
- **No event arrived.** Compare with `just xterm mouse_lab x1`, which proves the
  same setup without this crate.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-widgets rig/xterm
git commit -m "test(widgets): click tabs and commands in a real terminal"
```

### Task 5: Clicks in Orca and iTerm2

**Files:**

- Create: `rig/iterm2/driver/labs/widget_scenarios/pointer.py`
- Modify: `rig/orca/labs/widget_lab.mjs`,
  `rig/orca/labs/widget_lab/{key_bytes,scenarios}.mjs`,
  `rig/orca/test/widget_lab.test.mjs`, `rig/iterm2/driver/labs/widget_lab.py`,
  `rig/iterm2/driver/labs/widget_scenarios/session.py`,
  `rig/iterm2/tests/test_widget_scenarios_unit.py`

- [ ] **Step 1: Write the failing tests for Orca**

Nothing can move a pointer in Orca from outside. The driver sends the bytes
xterm.js makes of a click, at the cell where Orca shows the target.

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js
import { chordToBytes, textToPasteBytes } from '../labs/widget_lab/key_bytes.mjs';
import { runArrivalsScenario, runMotionsScenario } from '../labs/widget_lab/scenarios.mjs';

const FENCE = chordToBytes('F2');
```

with:

```js
import { chordToBytes, pointerToBytes, textToPasteBytes } from '../labs/widget_lab/key_bytes.mjs';
import { runArrivalsScenario, runClicksScenario, runMotionsScenario } from '../labs/widget_lab/scenarios.mjs';

const FENCE = chordToBytes('F2');

const AREAS = [
  { target: 'Tabs(Tab("main"))', x: 3, y: 0, width: 6, height: 1 },
  { target: 'Tabs(Tab("notes"))', x: 11, y: 0, width: 7, height: 1 },
];
```

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js
      for (const table of ['typing', 'one_handed', 'vim']) record({ table, chords: { 'Ctrl+J': 'Down(1)' } });
```

with:

```js
      for (const table of ['typing', 'one_handed', 'vim']) record({ table, chords: { 'Ctrl+J': 'Down(1)' } });
      record({ areas: AREAS });
```

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js
      return record({ fence: 1 });
```

with:

```js
      return record({ fence: 1 });
    },
    async readRows() {
      return ['   1 Main  2 Notes'];
```

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js
  await assert.rejects(runArrivalsScenario(createRuntime(answerEnterOnly)), /Alt\+Enter: /);
});
```

with:

```js
  await assert.rejects(runArrivalsScenario(createRuntime(answerEnterOnly)), /Alt\+Enter: /);
});

test('a click is sent to the cell its target is drawn at', async () => {
  assert.equal(pointerToBytes('click', { column: 11, row: 0 }), '\x1b[<0;12;1M\x1b[<0;12;1m');
  assert.equal(pointerToBytes('wheel-down', { column: 0, row: 4 }), '\x1b[<65;1;5M');
  const sent = [];
  const answerAnotherTab = (bytes) => {
    sent.push(bytes);
    return [{ part: 'tabs', did_change: true, active: 0 }];
  };
  await assert.rejects(runClicksScenario(createRuntime(answerAnotherTab)), /click at the start of Tabs\(Tab\("notes"\)\)/);
  assert.deepEqual(sent, ['\x1b[<0;12;1M\x1b[<0;12;1m']);
});
```

- [ ] **Step 2: Run them**

Run: `node --test "rig/orca/test/*.test.mjs"`

Expected: FAIL with ``does not provide an export named 'pointerToBytes'``.

- [ ] **Step 3: Write the Orca scenario**

In `rig/orca/labs/widget_lab.mjs`, replace:

```js
/** The widget laboratory in live Orca, driven by keys and pastes as Orca sends them. */

import { runArrivalsScenario, runMotionsScenario, runPasteScenario } from './widget_lab/scenarios.mjs';
```

with:

```js
/** The widget laboratory in live Orca, driven by keys, pastes and clicks as Orca sends them. */

import {
  runArrivalsScenario, runClicksScenario, runMotionsScenario, runPasteScenario,
} from './widget_lab/scenarios.mjs';
```

In `rig/orca/labs/widget_lab.mjs`, replace:

```js
  summary: 'Chords, line editing and pastes',
```

with:

```js
  summary: 'Chords, line editing, pastes and clicks',
```

In `rig/orca/labs/widget_lab.mjs`, replace:

```js
    paste: { ...EVERYWHERE, summary: 'A paste of two lines is one edit', run: runPasteScenario },
```

with:

```js
    paste: { ...EVERYWHERE, summary: 'A paste of two lines is one edit', run: runPasteScenario },
    clicks: {
      ...EVERYWHERE,
      summary: 'A click and the wheel reach the tab or the command under the pointer',
      run: runClicksScenario,
    },
```

In `rig/orca/labs/widget_lab/key_bytes.mjs`, replace:

```js

/** `text` as a terminal sends it when the program asked for bracketed pastes. */
```

with:

```js

const MOUSE_BUTTONS = Object.freeze({ click: 0, 'wheel-up': 64, 'wheel-down': 65 });

/** A click or one turn of the wheel at a cell, counted from 0, as mode 1006 reports it. */
export function pointerToBytes(action, { column, row }) {
  const press = `${ESCAPE}[<${MOUSE_BUTTONS[action]};${column + 1};${row + 1}M`;
  return action === 'click' ? `${press}${press.slice(0, -1)}m` : press;
}

/** `text` as a terminal sends it when the program asked for bracketed pastes. */
```

In `rig/orca/labs/widget_lab/scenarios.mjs`, replace:

```js
import { withOrcaSession } from '../support/terminal_session.mjs';
import { chordToBytes, textToPasteBytes } from './key_bytes.mjs';
```

with:

```js
import {
  assertAnswer, findAreas, findCell, POINTER_STEPS, waitForAreasOnScreen,
} from '../../../xterm/src/labs/widget_lab/pointer_steps.mjs';
import { withOrcaSession } from '../support/terminal_session.mjs';
import { chordToBytes, pointerToBytes, textToPasteBytes } from './key_bytes.mjs';
```

In `rig/orca/labs/widget_lab/scenarios.mjs`, replace:

```js
    return { records };
  });
}
```

with:

```js
    return { records };
  });
}

/** Every area is where its target is drawn, and a click or a turn there acts on it. */
export function runClicksScenario(runtime) {
  return withWidgetLab(runtime, 'clicks', async (session) => {
    const areas = findAreas(session.readRecords());
    await waitForAreasOnScreen(areas, () => session.getScreenRows(), runtime.timeoutMs);
    for (const step of POINTER_STEPS) {
      const cell = findCell(findAreas(session.readRecords()), step.target, step.cell);
      assertAnswer(await runFencedStep(session, pointerToBytes(step.action, cell)), step);
    }
    return { numSteps: POINTER_STEPS.length };
  });
}
```

- [ ] **Step 4: Run them again**

Run: `node --test "rig/orca/test/*.test.mjs"`

Expected: PASS. `widget_lab.test.mjs` has 4 tests.

- [ ] **Step 5: Commit**

```sh
git add rig/orca
git commit -m "test(rig): click the widget laboratory in Orca"
```

- [ ] **Step 6: Write the failing tests for iTerm2**

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python
from driver.labs.widget_scenarios import keys, option_keys  # noqa: E402
from driver.labs.widget_scenarios.session import Record, WidgetLab, chord_to_tokens  # noqa: E402
from driver.vnc_input import ModifierMap  # noqa: E402
```

with:

```python
from driver.labs.widget_scenarios import keys, option_keys, pointer  # noqa: E402
from driver.labs.widget_scenarios.session import Record, WidgetLab, chord_to_tokens  # noqa: E402
from driver.vnc_input import ModifierMap, WindowGeometry  # noqa: E402
```

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python
FENCE = ("key", "f2")
```

with:

```python
FENCE = ("key", "f2")
# Cells of 10 by 20 points on a screen with one pixel per point.
GEOMETRY = WindowGeometry(0, 0, 1000, 601, 100, 30, 10, 20, backing_scale=1)
```

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python
    module: ModuleType, scenario_name: str, answer_tokens: AnswerTokens
```

with:

```python
    module: ModuleType, scenario_name: str, answer_tokens: AnswerTokens,
    ready_records: Sequence[Record] = (),
```

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python
        lab = WidgetLab(context, mock.Mock(run_tokens=run_tokens), session, MODIFIERS, [])
```

with:

```python
        lab = WidgetLab(context, mock.Mock(run_tokens=run_tokens), session, MODIFIERS, list(ready_records), GEOMETRY)
```

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python

if __name__ == "__main__":
```

with:

```python

class PointerTests(unittest.TestCase):
    AREA = {"target": 'Tabs(Tab("notes"))', "x": 9, "y": 3, "width": 7, "height": 1}

    def test_a_cell_of_an_area_is_found_in_the_newest_record(self) -> None:
        records = [{"areas": []}, {"areas": [self.AREA]}, {"fence": 1}]
        for cell, column in (("start", 9), ("end", 15), ("after", 16)):
            self.assertEqual(pointer.find_cell(records, self.AREA["target"], cell), (column, 3))
        with self.assertRaisesRegex(DriverRuntimeError, "Palette is not on the screen"):
            pointer.find_cell(records, "Palette", "start")

    def test_a_click_on_the_wrong_tab_is_refused(self) -> None:
        def answer(tokens: tuple[str, ...]) -> list[Record]:
            if "click" not in tokens:
                return []
            self.assertEqual(tokens, ("move", "100", "70", "click", "1"))
            change = {"part": "tabs", "did_change": True, "active": 0}
            return [{"event": "mouse", "kind": "Up(Left)"}, change]

        with (
            mock.patch.object(pointer, "set_guest_natural_scrolling") as set_natural,
            self.assertRaisesRegex(DriverRuntimeError, r"click at the start of .* gave .*'active': 0"),
        ):
            run_with_fake_lab(pointer, "run_clicks_scenario", answer, [{"areas": [self.AREA]}])
        self.assertEqual(set_natural.call_count, 2, "the preference is put back after a failure")


if __name__ == "__main__":
```

- [ ] **Step 7: Run them**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expected: FAIL with `cannot import name 'pointer'`.

- [ ] **Step 8: Write the iTerm2 scenario**

macOS keeps no order between a click and a key, so each step waits for the last
event of its action before it presses F2.

In `rig/iterm2/driver/labs/widget_scenarios/session.py`, replace:

```python
from collections.abc import Iterator, Sequence
```

with:

```python
from collections.abc import Callable, Iterator, Sequence
```

In `rig/iterm2/driver/labs/widget_scenarios/session.py`, replace:

```python
from driver.vnc_input import ModifierMap, build_chord_tokens
```

with:

```python
from driver.vnc_input import ModifierMap, WindowGeometry, build_chord_tokens
```

In `rig/iterm2/driver/labs/widget_scenarios/session.py`, replace:

```python
    ready_records: list[Record]
```

with:

```python
    ready_records: list[Record]
    geometry: WindowGeometry
```

In `rig/iterm2/driver/labs/widget_scenarios/session.py`, replace:

```python
    def run_until_logged(self, tokens: Sequence[str], label: str) -> list[Record]:
        """Presses keys and waits for a record before it presses F2, then does the same."""
```

with:

```python
    def run_until_logged(
        self, tokens: Sequence[str], label: str,
        is_last_record: Callable[[Record], bool] = lambda record: True,
    ) -> list[Record]:
        """Waits for a record that `is_last_record` accepts before it presses F2, then does the same."""
```

In `rig/iterm2/driver/labs/widget_scenarios/session.py`, replace:

```python
            lambda: len(self.read_records()) > num_records or None, self.context.timeout_seconds,
```

with:

```python
            lambda: any(map(is_last_record, self.read_records()[num_records:])) or None,
            self.context.timeout_seconds,
```

In `rig/iterm2/driver/labs/widget_scenarios/session.py`, replace:

```python
            yield WidgetLab(context, vnc, session, modifiers, ready_records)
```

with:

```python
            yield WidgetLab(context, vnc, session, modifiers, ready_records, geometry)
```

Create `rig/iterm2/driver/labs/widget_scenarios/pointer.py`:

```python
"""Clicks and the wheel over the laboratory's tabs and commands."""

from __future__ import annotations

from collections.abc import Sequence

from driver.iterm_window.guest_defaults import set_guest_natural_scrolling
from driver.labs.widget_scenarios.session import Record, WidgetLab, open_widget_lab, require
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import cell_center_to_vnc_pixels


def _tabs(did_change: bool, active: int) -> Record:
    return {"part": "tabs", "did_change": did_change, "active": active}


def _palette(outcome: str, highlighted: int) -> Record:
    return {"part": "palette", "outcome": outcome, "query": "", "highlighted": highlighted}


# Target, cell of its area, action, and what the part answers. "after" is the cell beyond.
POINTER_STEPS = (
    ('Tabs(Tab("notes"))', "start", "click", _tabs(True, 1)),
    ('Tabs(Tab("last"))', "end", "click", _tabs(True, 3)),
    ('Tabs(Tab("wide"))', "end", "click", _tabs(True, 2)),
    ('Tabs(Tab("wide"))', "start", "click", _tabs(False, 2)),
    ('Tabs(Tab("main"))', "after", "click", None),
    ("PaletteRow(Row(2))", "start", "click", _palette("Clicked", 2)),
    ("PaletteRow(Row(0))", "end", "wheel-down", _palette("Scrolled(3)", 5)),
    ("Palette", "start", "wheel-down", _palette("Scrolled(3)", 8)),
    ("Palette", "start", "wheel-up", _palette("Scrolled(-3)", 5)),
)

# The VNC button of each action, and the event that ends it.
BUTTONS = {"click": "1", "wheel-up": "4", "wheel-down": "5"}
LAST_EVENTS = {"click": "Up(Left)", "wheel-up": "ScrollUp", "wheel-down": "ScrollDown"}


def find_cell(records: Sequence[Record], target: str, cell: str) -> tuple[int, int]:
    """Returns the column and row of one cell of the area the laboratory logged last."""
    areas = next((record["areas"] for record in reversed(records) if "areas" in record), [])
    area = next((area for area in areas if area["target"] == target), None)
    require(area is not None, f"{target} is not on the screen: {areas}.")
    offset = {"start": 0, "end": area["width"] - 1, "after": area["width"]}[cell]
    return area["x"] + offset, area["y"]


def point_at(lab: WidgetLab, target: str, cell: str, action: str) -> list[Record]:
    """Clicks or turns the wheel at one cell and returns what that caused."""
    column, row = find_cell([*lab.ready_records, *lab.read_records()], target, cell)
    x_px, y_px = cell_center_to_vnc_pixels(lab.geometry, column, row)
    tokens = ["move", str(x_px), str(y_px), "click", BUTTONS[action]]
    return lab.run_until_logged(
        tokens, f"{action} at {target}", lambda record: record.get("kind") == LAST_EVENTS[action]
    )


def run_clicks_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """A click and the wheel reach the tab or the command under the pointer."""
    # With natural scrolling macOS turns the wheel around before iTerm2 sees it.
    set_guest_natural_scrolling(context.vm, False)
    try:
        with open_widget_lab(context, "clicks") as lab:
            for target, cell, action, expected in POINTER_STEPS:
                records = point_at(lab, target, cell, action)
                change = next((record for record in records if "part" in record), None)
                message = f"{action} at the {cell} of {target} gave {change}, not {expected}: {records}."
                require(change == expected, message)
    finally:
        set_guest_natural_scrolling(context.vm, context.is_initial_natural_scrolling)
    return {"scenario": "clicks", "numSteps": len(POINTER_STEPS), "passed": True}
```

In `rig/iterm2/driver/labs/widget_lab.py`, replace:

```python
"""The widget laboratory in iTerm2, driven through a real keyboard and pasteboard."""
```

with:

```python
"""The widget laboratory in iTerm2, driven through a real keyboard, pointer and pasteboard."""
```

In `rig/iterm2/driver/labs/widget_lab.py`, replace:

```python
)
from driver.labs.widget_scenarios.session import run_panic_scenario, run_quit_scenario
```

with:

```python
)
from driver.labs.widget_scenarios.pointer import run_clicks_scenario
from driver.labs.widget_scenarios.session import run_panic_scenario, run_quit_scenario
```

In `rig/iterm2/driver/labs/widget_lab.py`, replace:

```python
    "paste": run_paste_scenario,
```

with:

```python
    "paste": run_paste_scenario,
    "clicks": run_clicks_scenario,
```

- [ ] **Step 9: Run them again**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expected: PASS. `test_widget_scenarios_unit.py` has 7 tests.

- [ ] **Step 10: Commit**

```sh
git add rig/iterm2
git commit -m "test(rig): click the widget laboratory in iTerm2"
```

### Task 6: Finish

**Files:**

- Modify: `crates/avandar-tui-widgets/README.md`,
  `crates/avandar-tui-widgets/src/lib.rs`, `docs/widgets.md`,
  `docs/architecture.md`, `docs/terminals.md`
- Delete: `docs/plans/m10-widget-lab.md`

- [ ] **Step 1: Write the docs**

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
`avandar_tui_kit::widgets`, behind its `widgets` feature.
```

with:

```markdown
`avandar_tui_kit::widgets`, behind its `widgets` feature.

The `mouse` feature adds
[ratatui-mouse](https://github.com/AvandarLabs/avandar-tui-kit/tree/main/crates/ratatui-mouse)
and `register_hit_areas` on the tabs and the palette: where each tab and each
command is on the screen. The umbrella turns it on when both its `mouse` and its
`widgets` are on.
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! footer, its help window and its tests are made from.
```

with:

```rust
//! footer, its help window and its tests are made from.
//!
//! With the `mouse` feature, the tabs and the palette say where each of their
//! rows and labels is on the screen.
```

The guide:

Append to `docs/widgets.md`:

````markdown
## The mouse

A part handles no mouse event. With the `mouse` feature it says where its things
are, and the app decides what a click there does.

```rust
hit_areas.clear();
frame.render_widget(tabs.to_widget_mut(&theme), tab_row);
tabs.register_hit_areas(&mut hit_areas, Target::Tab);
if let Some(area) = palette_area {
    frame.render_widget(palette.to_widget_mut(&theme), area);
    hit_areas.push(area, Target::Palette);
    palette.register_hit_areas(&mut hit_areas, Target::PaletteRow);
}
```

`HitAreas` and the controller that turns events into clicks are in
[`ratatui-mouse`](mouse.md). The last function turns the part's target into the
app's own.

| Part | Target | What a click calls |
| --- | --- | --- |
| `TabsState` | `TabsTarget::Tab(id)` | `select(&id)` |
| `PaletteState` | `PaletteTarget::Row(row)` | `highlight_row(row)`, and `apply(Motion::Open)` when a click is to choose |

- The areas are those of the last draw. A palette that is closed now still has
  its old ones, so an app registers only what it drew in this frame.
- They are added bottom first. An app that wants the wheel to turn anywhere over
  a palette adds the whole area before the rows, as above, and calls `scroll_by`.
- A tab's area has its number and no separator. Of a tab that is cut, it is the
  part on the screen.
- `record_size` leaves no areas: lines an app prints have no place on a screen.
- Every action a click has is on the keyboard too.

`examples/widget_lab.rs` is a small app built this way.
````

The architecture page:

In `docs/architecture.md`, replace:

```markdown

The umbrella has the crate as `widgets`.
```

with:

```markdown

A part that is clicked also remembers where it drew each of its things, in
`draw/areas.rs`. It does so with and without the `mouse` feature, and only the
feature can hand them out, so no other file has two versions of a draw.

The umbrella has the crate as `widgets`.
```

In `docs/architecture.md`, replace:

```markdown
| `unicode-segmentation` | Grapheme clusters, the unit of measuring, wrapping and editing. |
```

with:

```markdown
| `unicode-segmentation` | Grapheme clusters, the unit of measuring, wrapping and editing. |
| `ratatui-mouse` | `HitAreas`, behind the feature `mouse`. The tabs and the palette add where their labels and rows are. |
```

What the laboratory met in tmux on the way:

In `docs/terminals.md`, replace:

```markdown
| Cell size in pixels (`CSI 16 t`) | Answered in `tmux 3.8`; unanswered in `tmux 3.3a` | Answered in `tmux 3.8`; unanswered in `tmux 3.3a` |
```

with:

```markdown
| Cell size in pixels (`CSI 16 t`) | Answered in `tmux 3.8`; unanswered in `tmux 3.3a` | Answered in `tmux 3.8`; unanswered in `tmux 3.3a` |
| Esc and a function key sent together | The function key falls apart: Esc and F2 in one write arrive as `Esc`, `O` and `Q` in `3.8` and `3.3a`. A harness waits for the answer to Esc before it presses the next key. | Same |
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

Expected: no warning and no failure. Fix what they report, then run all of them
again.

- [ ] **Step 3: Run the terminal layers**

Every scenario again, those of `m10-keys` too: the laboratory now has other parts
on the screen and the mouse on.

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

Expected: PASS for `motions`, `arrivals`, `paste` and `clicks`.

Layer 6, on the machine that has the virtual machine:

```sh
just iterm2 widget_lab
just iterm2 widget_lab --tmux stock
just iterm2 widget_lab --tmux full
just iterm2 widget_lab --tmux cc-stock
just iterm2 widget_lab --tmux cc-full
```

Expected: PASS for all nine scenarios. `docs/terminals.md` has clicks and the
wheel as measured in the two `cc` modes. If `clicks` alone fails there because no
event arrives, run `just iterm2 capability_probe interactive --tmux cc-stock`:

- **It passes.** The mistake is in the scenario. Fix it and run it again.
- **It finds no click either.** Add `TMUX_MODES = {"clicks": (None, "stock",
  "full")}` to `rig/iterm2/driver/labs/widget_lab.py`, and correct the row on
  `tmux -CC` in `docs/terminals.md`.

Layer 7 is CI, in Step 5. It runs `all` of this laboratory on the three
platforms, alone and in both tmux configurations where there is tmux. Windows
also reports the pointer when no button is down, which the laboratory leaves out
of its log.

- [ ] **Step 4: Delete this plan and commit**

```sh
git rm docs/plans/m10-widget-lab.md
git add docs crates/avandar-tui-widgets
git commit -m "docs(widgets): describe the mouse areas"
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.
