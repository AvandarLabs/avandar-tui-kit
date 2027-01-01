# `m11-pick` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the `pick` family to `avandar-tui-widgets`: menus, menus from a
command definition, a selection prompt, a listing, a block list, an inline
filter, a quick-pick and a checklist.

**Architecture:** One private core knows how many lines each row takes, which
row is highlighted, and which lines are on the screen. Every list is that core
with data, answers and a look of its own, so moving, paging, scrolling and the
areas for the mouse are written once. A part draws lines, and its widget puts
those lines into a buffer.

**Tech Stack:** Rust 1.88, `ratatui` 0.30, `crossterm` 0.29,
`unicode-segmentation` 1, and `clap` 4 behind a new feature `clap`.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M11](../specs/roadmap.md#m11-widgets-pick-and-tree), and of
the widgets spec:
[rules for every part](../specs/avandar-tui-widgets.md#rules-for-every-part),
[what every list part has](../specs/avandar-tui-widgets.md#what-every-list-part-has),
[menus](../specs/avandar-tui-widgets.md#menus),
[the selection prompt](../specs/avandar-tui-widgets.md#the-selection-prompt),
[the listing](../specs/avandar-tui-widgets.md#the-listing),
[rows of different heights](../specs/avandar-tui-widgets.md#rows-of-different-heights),
[the inline filter](../specs/avandar-tui-widgets.md#the-inline-filter),
[quick-pick and checklist](../specs/avandar-tui-widgets.md#quick-pick-and-checklist)
and the [test plan](../specs/avandar-tui-widgets.md#test-plan).

---

## Before you start

This slice needs `m10-widget-lab` and `m4-style-corrections`. The selected
row uses the corrected band. Require the near-black and drawn-cluster
regressions to pass before starting. In the list drawing tests clear
the marker and draw the highlighted row on RGB(0,0,0) and RGB(6,6,6).
Check a cell of padding against the selected role and the adjacent
unselected row against the original background. Repeat with the marker
and keep the existing tests for disabled color.

```sh
test ! -e docs/plans/m4-style-corrections.md || exit 1
git grep -q 'fn drawn_flag_owns_one_range' -- crates/avandar-tui-widgets/src/style || exit 1
cargo test --locked -p avandar-tui-widgets --lib style:: || exit 1
cargo test -p avandar-tui-widgets --all-features
```

Expected: every test passes, at least 239 unit tests and 23 doc tests among them.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `command` has `KeyChord`, `ListSettings`, `Motion`, `MotionTable`, `is_press` and `has_every_word`, and `input` has `LineEditor` | `grep -n 'pub use' -A 4 crates/avandar-tui-widgets/src/command/mod.rs` | Change the `use` lines when a path moved. Stop and report when a signature changed: other slices share it. |
| `src/command/row.rs` is private to `command` and has `motion_to_rows` and `fill_selected_row` | `grep -n 'pub fn' crates/avandar-tui-widgets/src/command/row.rs` | Add the two functions of Task 1 where the look of a selected row is |
| `src/draw.rs` has `DrawnAreas` and a `LinesWidget` that is told its `Rect` | `grep -n 'DrawnAreas\|FnOnce(Rect)' crates/avandar-tui-widgets/src/draw.rs` | Give `LinesWidget` the area. The core needs it to know where a row is. |
| The feature `mouse` exists here, and the umbrella's `mouse` turns it on | `grep -n '/mouse"' crates/avandar-tui-kit/Cargo.toml` | Stop: `m10-widget-lab` has not landed |
| `tests/settings.rs`, `tests/redacted_debug.rs`, `tests/support/drawing.rs` and `tests/support/themes.rs` exist | `ls crates/avandar-tui-widgets/tests crates/avandar-tui-widgets/tests/support` | Stop: an earlier slice has not landed |
| `docs/widgets.md` has the chapter `The mouse` last | `grep -n '^## ' docs/widgets.md` | Put the new chapter after the one about commands |

## Interfaces

### Consumes

The items of the first three rows above, and from `style`: `Theme`, `Role`,
`Paint`, `WidthLimit`, `cell_width`, `text_to_portable`, `truncate_line`,
`wrap_line`, `wrapped_height`, `allocate_column_widths`.
`WidgetsError::CommandPathNotFound`. From `clap`: `Command`.

### Produces

`avandar_tui_widgets::pick` re-exports every item. Each of the six states has
the list set, and `ListingState` and `ChecklistState` have the typing set as
well. `Outcome` and `Target` are the types in a state's row of the table.

```rust
// The list set.
pub fn default_settings() -> ListSettings;
pub fn with_settings(self, settings: ListSettings) -> Self;
pub fn highlighted_row(&self) -> Option<usize>;
pub fn highlight_row(&mut self, row: usize) -> bool;
pub fn handle_key(&mut self, key: &KeyEvent) -> Outcome;
pub fn apply(&mut self, motion: Motion) -> Outcome;
pub fn scroll_by(&mut self, rows: i32) -> i32;
pub const fn scroll_to_start(&mut self);
pub fn scroll_to_end(&mut self);
pub const fn page_rows(&self) -> u16;
pub fn record_size(&mut self, size: Size);
pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
#[cfg(feature = "mouse")]
pub fn register_hit_areas<T>(&self, hit_areas: &mut HitAreas<T>, to_target: impl FnMut(Target) -> T);

// The typing set.
pub fn handle_paste(&mut self, text: &str) -> Outcome;
pub fn cursor_position(&self, area: Rect) -> Option<Position>;
```

| State | `Outcome` | `Target` |
| --- | --- | --- |
| `MenuState<I, A>` | `MenuOutcome<I, A>` | `MenuTarget::Row(usize)` |
| `SelectState<V>` | `SelectOutcome<V>` | `SelectTarget::Row(usize)` |
| `ListingState<K>` | `ListingOutcome<K>` | `ListingTarget::Row(usize)` |
| `BlockListState` | `BlockListOutcome` | `BlockListTarget::Item(usize)` |
| `QuickPickState<V>` | `QuickPickOutcome<V>` | `QuickPickTarget::Row(usize)` |
| `ChecklistState<V>` | `ChecklistOutcome<V>` | `ChecklistTarget::Row(usize)` |

```rust
// pick/menu/set.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuDestination<I, A> {
    Submenu(I),
    Action(A),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRow<I, A> {
    pub label: String,
    pub destination: MenuDestination<I, A>,
    pub note: Option<String>,
}
impl<I, A> MenuRow<I, A> {
    pub fn submenu(label: impl Into<String>, id: I) -> Self;
    pub fn action(label: impl Into<String>, action: A) -> Self;
    pub fn with_note(self, note: impl Into<String>) -> Self;
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu<I, A> {
    pub id: I,
    pub name: String,
    pub rows: Vec<MenuRow<I, A>>,
}
#[derive(Debug, Clone)]
pub struct MenuSet<I, A> { /* private */ }
impl<I: Clone + Eq, A: Clone> MenuSet<I, A> {
    pub const fn new(home: Menu<I, A>) -> Self;
    pub fn with_menu(self, menu: Menu<I, A>) -> Self;
    pub fn menu(&self, id: &I) -> Option<&Menu<I, A>>;
    pub fn missing_submenus(&self) -> Vec<I>;
}

// pick/menu.rs
#[derive(Debug, Clone)]
pub struct MenuState<I, A> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuOutcome<I, A> {
    Ignored,
    Consumed,
    Opened(I),
    Closed(I),
    Chosen(A),
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuTarget {
    Row(usize),
}
impl<I: Clone + Eq, A: Clone> MenuState<I, A> {
    pub fn new(menus: MenuSet<I, A>) -> Self;
    pub fn replace_menus(&mut self, menus: MenuSet<I, A>);
    pub fn open_menu(&self) -> &Menu<I, A>;
    pub fn breadcrumb(&self) -> Vec<&str>;
    pub fn path(&self) -> Vec<&I>;
    pub fn open(&mut self, id: &I) -> bool;
    pub fn close(&mut self) -> bool;
    pub fn go_home(&mut self);
}

// pick/clap_menu.rs
#[derive(Debug, Clone)]
pub struct ClapSubcommand<'a> {
    pub path: Vec<String>,
    pub command: &'a Command,
    pub has_subcommands: bool,
}
pub fn clap_subcommands<'a>(command: &'a Command, path: &[&str]) -> Result<Vec<ClapSubcommand<'a>>, WidgetsError>;
pub fn clap_leaf_paths(command: &Command) -> Vec<Vec<String>>;

// pick/select.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectRow<V> {
    pub value: V,
    pub label: String,
    pub detail: Option<String>,
}
impl<V> SelectRow<V> {
    pub fn new(value: V, label: impl Into<String>) -> Self;
    pub fn with_detail(self, detail: impl Into<String>) -> Self;
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Select<V> {
    pub header: String,
    pub rows: Vec<SelectRow<V>>,
}
impl<V> Select<V> {
    pub fn new(header: impl Into<String>, rows: Vec<SelectRow<V>>) -> Self;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}
#[derive(Debug, Clone)]
pub struct SelectState<V> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectOutcome<V> {
    Ignored,
    Consumed,
    Chosen {
        row: usize,
        value: V,
    },
    Cancelled,
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectTarget {
    Row(usize),
}
impl<V: Clone> SelectState<V> {
    pub fn new(select: Select<V>) -> Self;
    pub const fn select(&self) -> &Select<V>;
    pub fn num_lines(&self, width: u16) -> usize;
}

// pick/filter.rs
#[derive(Clone, Default)]
pub struct FilterState { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOutcome {
    Ignored,
    Consumed,
    Edited,
    Moved(Motion),
    Kept,
    Dropped,
}
impl FilterState {
    pub fn new() -> Self;
    pub const fn start(&mut self);
    pub fn clear(&mut self);
    pub const fn is_typing(&self) -> bool;
    pub fn query(&self) -> &str;
    pub fn handle_key(&mut self, key: &KeyEvent) -> FilterOutcome;
    pub fn handle_paste(&mut self, text: &str) -> FilterOutcome;
    pub fn to_line(&self, prefix: &str, width: u16, theme: &Theme) -> Line<'static>;
    pub fn cursor_position(&self, prefix: &str, area: Rect) -> Option<Position>;
}
impl Debug for FilterState;

// pick/listing/words.rs
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingWords {
    pub one: String,
    pub many: String,
    pub of: String,
    pub filter: String,
    pub no_match: String,
    pub empty: String,
}
impl Default for ListingWords;
impl ListingWords {
    pub fn with_one(self, one: impl Into<String>) -> Self;
    pub fn with_many(self, many: impl Into<String>) -> Self;
    pub fn with_of(self, of: impl Into<String>) -> Self;
    pub fn with_filter(self, filter: impl Into<String>) -> Self;
    pub fn with_no_match(self, no_match: impl Into<String>) -> Self;
    pub fn with_empty(self, empty: impl Into<String>) -> Self;
}

// pick/listing.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingColumn {
    pub header: String,
    pub paint: Paint,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingGroup {
    pub label: String,
    pub paint: Paint,
}
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListingAnswer {
    Chosen,
    Refused(String),
    Nothing,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingRow<K> {
    pub key: K,
    pub cells: Vec<String>,
    pub group: Option<ListingGroup>,
    pub note: Option<String>,
    pub paint: Option<Paint>,
    pub answer: ListingAnswer,
}
impl<K> ListingRow<K> {
    pub const fn new(key: K, cells: Vec<String>) -> Self;
}
#[derive(Clone, PartialEq, Eq)]
pub struct Listing<K> {
    pub title: String,
    pub columns: Vec<ListingColumn>,
    pub rows: Vec<ListingRow<K>>,
    pub query: String,
    pub words: ListingWords,
}
impl<K> Listing<K> {
    pub fn new(title: impl Into<String>, columns: Vec<ListingColumn>, rows: Vec<ListingRow<K>>) -> Self;
    pub fn matching_rows(&self) -> Vec<usize>;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}
impl<K> Debug for Listing<K>;

// pick/listing/state.rs
#[derive(Clone)]
pub struct ListingState<K> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListingOutcome<K> {
    Ignored,
    Consumed,
    Chosen(K),
    Cancelled,
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListingTarget {
    Row(usize),
}
impl<K: Clone + PartialEq> ListingState<K> {
    pub fn new(listing: Listing<K>) -> Self;
    pub const fn listing(&self) -> &Listing<K>;
    pub fn query(&self) -> &str;
    pub const fn is_searching(&self) -> bool;
    pub fn highlighted_key(&self) -> Option<&K>;
    pub fn replace_rows(&mut self, rows: Vec<ListingRow<K>>);
    pub fn refuse(&mut self, reason: impl Into<String>);
}
impl<K> Debug for ListingState<K>;

// pick/list.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockItem {
    pub lines: Vec<Line<'static>>,
    pub is_selectable: bool,
}
#[derive(Debug, Clone)]
pub struct BlockListState { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockListOutcome {
    Ignored,
    Consumed,
    Chosen(usize),
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockListTarget {
    Item(usize),
}
impl Default for BlockListState;
impl BlockListState {
    pub fn new(items: Vec<BlockItem>) -> Self;
    pub fn replace_items(&mut self, items: Vec<BlockItem>);
    pub fn num_rows(&self) -> usize;
    pub const fn first_row(&self) -> usize;
}

// pick/quick.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickPickRow<V> {
    pub value: V,
    pub label: String,
    pub refusal: Option<String>,
}
#[derive(Debug, Clone)]
pub struct QuickPickState<V> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickPickOutcome<V> {
    Ignored,
    Consumed,
    Chosen {
        row: usize,
        value: V,
    },
    Cancelled,
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickPickTarget {
    Row(usize),
}
impl<V: Clone> QuickPickState<V> {
    pub fn new(title: impl Into<String>, rows: Vec<QuickPickRow<V>>) -> Self;
}

// pick/checklist.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistRow<V> {
    pub value: V,
    pub label: String,
    pub is_checked: bool,
}
#[derive(Clone)]
pub struct ChecklistState<V> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum ChecklistOutcome<V> {
    Ignored,
    Consumed,
    Added(Vec<String>),
    Confirmed(Vec<V>),
    Cancelled,
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChecklistTarget {
    Row(usize),
}
impl<V: Clone + PartialEq> ChecklistState<V> {
    pub fn new(title: impl Into<String>, rows: Vec<ChecklistRow<V>>) -> Self;
    pub fn with_adding(self, prompt: impl Into<String>) -> Self;
    pub fn add_row(&mut self, row: ChecklistRow<V>) -> bool;
    pub fn rows(&self) -> &[ChecklistRow<V>];
}
impl<V> Debug for ChecklistState<V>;
impl<V> Debug for ChecklistOutcome<V>;
```

`avandar-tui-kit` gets the feature `clap`, which turns on `widgets` and the
crate's own `clap`.

Several functions are `const fn` where the spec does not show it, because the
lint `missing_const_for_fn` asks for it. No caller sees a difference.

Inside the crate, for the lists of later slices:

```rust
// command::row
pub fn row_start_spans(list: &ListSettings, row: usize, num_rows: usize, is_highlighted: bool, theme: &Theme) -> Vec<Span<'static>>;
pub fn row_start_width(list: &ListSettings, num_rows: usize) -> usize;

// pick::core
pub struct RowLines { pub lead: usize, pub start: usize, pub end: usize, pub tail: usize }
pub fn single_rows(num_rows: usize) -> Vec<RowLines>;
pub enum ListKey { Released, Held, Motion(Motion), Unbound }
pub struct ListCore { pub settings: ListSettings, pub is_showing_whole_rows: bool, /* private */ }
impl ListCore {
    pub const fn new(settings: ListSettings, rows: Vec<RowLines>) -> Self;
    pub const fn position(&self) -> Option<usize>;
    pub const fn set_position(&mut self, position: usize) -> bool;
    pub fn replace_rows(&mut self, rows: Vec<RowLines>);
    pub fn restart_with(&mut self, rows: Vec<RowLines>);
    pub const fn page_rows(&self) -> u16;
    pub const fn first_line(&self) -> usize;
    pub fn read_key(&self, key: &KeyEvent) -> ListKey;
    pub fn apply(&mut self, motion: Motion) -> bool;
    pub fn scroll_by(&mut self, steps: i32) -> i32;
    pub const fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn lines_shown(&self, height: u16) -> Range<usize>;
    pub fn record_height(&mut self, height: u16);
    pub fn record_draw(&mut self, area: Rect, to_app_row: impl Fn(usize) -> usize);
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(&self, hit_areas: &mut HitAreas<T>, to_target: impl FnMut(usize) -> T);
}
pub fn find_first_press(key: &KeyEvent, chords: &[KeyChord]) -> Option<bool>;
pub fn split_height<const N: usize>(height: u16, wanted: [bool; N]) -> ([bool; N], u16);

// pick::view
pub fn stack_lines(above: Vec<Line<'static>>, list: Vec<Line<'static>>, num_rows: u16, below: impl IntoIterator<Item = Line<'static>>, size: Size) -> Vec<Line<'static>>;
pub fn finish_row(line: Line<'static>, is_highlighted: bool, width: u16, theme: &Theme) -> Line<'static>;
pub fn put_at_edge(line: &Line<'_>, mark: &'static str, mark_width: u16, width: u16) -> Line<'static>;
pub fn last_row(reason: Option<&str>, hint: Option<&str>, theme: &Theme) -> Option<Line<'static>>;
```

## Files

All paths but the last six are in `crates/avandar-tui-widgets/`. Each file of
`src/pick/` has its unit tests in `{file}/tests.rs`, and the views are tested
through their part.

| File | Create or change | What it holds |
| --- | --- | --- |
| `src/command/row.rs` | Change | The start of a row, marker and number, for every list |
| `src/command/palette/layout.rs`, `view.rs` | Change | The palette takes that start from there |
| `src/lib.rs`, `src/pick/mod.rs` | Change, create | The family and its re-exports |
| `src/pick/core.rs` | Create | The highlighted row, the scroll position, the areas of a draw |
| `src/pick/view.rs` | Create | What the lists share when they draw |
| `src/pick/menu.rs`, `menu/set.rs`, `menu/view.rs` | Create | Menus that open other menus |
| `src/pick/clap_menu.rs` | Create | The subcommands of a `clap` definition |
| `src/pick/select.rs`, `select/view.rs` | Create | A question with numbered answers |
| `src/pick/filter.rs` | Create | A search field |
| `src/pick/listing.rs`, `listing/{words,body,table,title,view}.rs` | Create | A listing as data, and as lines |
| `src/pick/listing/state.rs` | Create | Someone looking through a listing |
| `src/pick/list.rs` | Create | Rows of any height |
| `src/pick/quick.rs`, `checklist.rs` | Create | A digit chooses at once, and rows to check |
| `tests/pick.rs` | Create | What every list promises, and clicks |
| `tests/settings.rs`, `tests/redacted_debug.rs` | Change | The new settings, and the types that hold typed text |
| `Cargo.toml`, `README.md` | Change | The feature `clap`, and an example |
| `Cargo.toml` (root), `crates/avandar-tui-kit/Cargo.toml` | Change | The dependency, and the umbrella's feature |
| `crates/avandar-tui-kit/tests/widgets.rs` | Change | The umbrella's `clap` works |
| `docs/widgets.md`, `docs/architecture.md`, `README.md` | Change | The guide, the family, the crate table |

## Rules for this slice

- Nothing here opens, closes or runs anything: a part answers, and the app acts.
- A position in a public signature is the app's own: a row of the data it gave,
  whatever a filter hides.
- What a person typed is in no `Debug`.
- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply.
- Private items of a task may be used only by the next one, so `cargo test` may
  warn about unused code before Task 11. After it nothing does.

## Tasks

### Task 1: The core of every list

**Files:**

- Create: `src/pick/mod.rs`, `src/pick/core.rs`, `src/pick/core/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `src/lib.rs`, `src/command/mod.rs`, `src/command/row.rs`,
  `src/command/palette/layout.rs`, `src/command/palette/view.rs`

- [ ] **Step 1: Take the start of a row out of the palette**

The palette draws a marker and a number, and so does every list of this slice.
This moves the code to `row.rs`, and the palette's tests hold it.

In `crates/avandar-tui-widgets/src/command/mod.rs`, replace:

```rust
mod row;
```

with:

```rust
pub(crate) mod row;
```

In `crates/avandar-tui-widgets/src/command/row.rs`, replace:

```rust
//! What lists share: how far a motion moves, and the look of a selected row.
```

with:

```rust
//! What lists share: how far a motion moves, what a row starts with, and the
//! look of a selected row.
```

In `crates/avandar-tui-widgets/src/command/row.rs`, replace:

```rust
use super::motion::Motion;
use crate::draw::count_cells;
use crate::style::fit::truncate_line;
use crate::style::theme::Theme;
```

with:

```rust
use super::motion::{ListSettings, Motion};
use crate::draw::count_cells;
use crate::style::fit::truncate_line;
use crate::style::theme::{Role, Theme};
use crate::style::width::{cell_width, text_to_portable};
```

In `crates/avandar-tui-widgets/src/command/row.rs`, replace:

```rust

/// `line` over the band of a selected row, which reaches to the full `width`.
```

with:

```rust

/// What a row starts with: the marker if it is highlighted and as many spaces
/// if not, then its number. `row` counts from zero, and numbers from one.
pub fn row_start_spans(
    list: &ListSettings,
    row: usize,
    num_rows: usize,
    is_highlighted: bool,
    theme: &Theme,
) -> Vec<Span<'static>> {
    let marker = text_to_portable(list.marker);
    let mut spans = vec![if is_highlighted {
        Span::styled(marker, theme.style(Role::Accent))
    } else {
        Span::raw(" ".repeat(cell_width(&marker)))
    }];
    if list.is_numbered {
        let num_digits = count_digits(num_rows);
        let number = format!("{:>num_digits$}. ", row + 1);
        spans.push(Span::styled(number, theme.style(Role::Muted)));
    }
    spans
}

/// The cells of [`row_start_spans`], the same for every row of a list.
pub fn row_start_width(list: &ListSettings, num_rows: usize) -> usize {
    let number = if list.is_numbered {
        count_digits(num_rows) + ". ".len()
    } else {
        0
    };
    cell_width(&text_to_portable(list.marker)) + number
}

fn count_digits(num_rows: usize) -> usize {
    num_rows.to_string().len()
}

/// `line` over the band of a selected row, which reaches to the full `width`.
```

In `crates/avandar-tui-widgets/src/command/palette/layout.rs`, replace:

```rust
use super::{PaletteRow, PaletteSettings};
```

with:

```rust
use super::{PaletteRow, PaletteSettings};
use crate::command::row::row_start_width;
```

In `crates/avandar-tui-widgets/src/command/palette/layout.rs`, replace:

```rust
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
```

with:

```rust
fn row_width<A>(row: &PaletteRow<A>, settings: &PaletteSettings, num_rows: usize) -> usize {
```

In `crates/avandar-tui-widgets/src/command/palette/layout.rs`, replace:

```rust
    cell_width(settings.list.marker) + number + cell_width(&text_to_portable(&row.label)) + shortcut
```

with:

```rust
    row_start_width(&settings.list, num_rows) + cell_width(&text_to_portable(&row.label)) + shortcut
```

In `crates/avandar-tui-widgets/src/command/palette/view.rs`, delete:

```rust
use ratatui::style::Style;
```

In `crates/avandar-tui-widgets/src/command/palette/view.rs`, replace:

```rust
use super::layout::number_width;
use crate::command::row::fill_selected_row;
use crate::style::fit::{join_to_width, truncate_line};
use crate::style::theme::{Role, Theme};
use crate::style::width::cell_width;
```

with:

```rust
use crate::command::row::{fill_selected_row, row_start_spans};
use crate::style::fit::{join_to_width, truncate_line};
use crate::style::theme::{Role, Theme};
```

In `crates/avandar-tui-widgets/src/command/palette/view.rs`, replace:

```rust
) -> Line<'static> {
    let list = &palette.settings.list;
```

with:

```rust
) -> Line<'static> {
```

In `crates/avandar-tui-widgets/src/command/palette/view.rs`, replace:

```rust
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
```

with:

```rust
    let list = &palette.settings.list;
    let mut left = row_start_spans(list, row, palette.rows.len(), is_highlighted, theme);
    left.push(Span::raw(command.label.clone()));
    let left = Line::from(left);
```

- [ ] **Step 2: Run the palette's tests**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, still at least 239 unit tests.

- [ ] **Step 3: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "refactor(widgets): share the start of a list row"
```

- [ ] **Step 4: Write the failing tests**

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
pub mod layout;
```

with:

```rust
pub mod layout;
pub mod pick;
```

Create `crates/avandar-tui-widgets/src/pick/mod.rs`:

```rust
//! Lists to choose from.

mod core;
```

Create `crates/avandar-tui-widgets/src/pick/core/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::{ListCore, ListKey, RowLines, find_first_press, single_rows, split_height};
use crate::command::motion::{KeyChord, ListSettings, Motion, MotionTable};

const ESCAPE: KeyChord = KeyChord::plain(KeyCode::Esc);

fn create_list(rows: Vec<RowLines>) -> ListCore {
    ListCore::new(ListSettings::new(MotionTable::one_handed()), rows)
}

/// Rows of these heights, one after the other.
fn create_rows(heights: &[usize]) -> Vec<RowLines> {
    let mut end = 0;
    let to_lines = |height: &usize| {
        let start = end;
        end += height;
        RowLines {
            lead: start,
            start,
            end,
            tail: end,
        }
    };
    heights.iter().map(to_lines).collect()
}

fn press(code: KeyCode, kind: KeyEventKind) -> KeyEvent {
    KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind)
}

#[test]
fn a_move_stops_at_the_ends_and_says_how_far_it_went() {
    let mut list = create_list(single_rows(5));
    assert_eq!(list.scroll_by(3), 3);
    assert_eq!(list.scroll_by(3), 1);
    assert_eq!(list.position(), Some(4));
    assert_eq!(list.scroll_by(i32::MIN), -4);
    assert_eq!(list.scroll_by(0), 0);
    assert!(!list.set_position(5));
    assert_eq!(list.position(), Some(0));
}

#[test]
fn a_list_without_rows_has_no_position_and_does_not_move() {
    let mut list = create_list(Vec::new());
    for motion in [Motion::Down(1), Motion::PageUp(1), Motion::End] {
        assert!(list.apply(motion));
    }
    assert_eq!(list.scroll_by(9), 0);
    assert_eq!(list.position(), None);
    assert_eq!(list.lines_shown(3), 0..3);
}

#[test]
fn only_single_steps_wrap() {
    let mut list = create_list(single_rows(3));
    list.settings.should_wrap = true;
    assert!(list.apply(Motion::Up(1)));
    assert_eq!(list.position(), Some(2));
    assert!(list.apply(Motion::Down(5)));
    assert_eq!(list.position(), Some(1));
    assert!(list.apply(Motion::PageDown(1)));
    assert!(list.apply(Motion::PageDown(1)));
    assert_eq!(list.position(), Some(2));
    assert_eq!(list.scroll_by(1), 0);
}

#[test]
fn a_page_is_the_lines_of_the_last_size() {
    let mut list = create_list(single_rows(100));
    assert!(list.apply(Motion::PageDown(1)));
    assert_eq!(list.position(), Some(10));
    list.record_height(4);
    assert!(list.apply(Motion::PageDown(2)));
    assert_eq!(list.position(), Some(18));
    assert!(list.apply(Motion::HalfPageUp(1)));
    assert_eq!(list.position(), Some(16));
    assert!(list.apply(Motion::PageDown(0)));
    assert_eq!(list.position(), Some(16));
    // Without room for a row a page still moves by one.
    list.record_height(0);
    assert!(list.apply(Motion::PageUp(1)));
    assert_eq!(list.position(), Some(15));
}

#[test]
fn a_page_counts_lines_and_not_rows() {
    let mut list = create_list(create_rows(&[1, 3, 3, 1, 9, 1]));
    list.record_height(5);
    assert!(list.apply(Motion::PageDown(1)));
    assert_eq!(list.position(), Some(2));
    // Row 3 starts five lines above row 4.
    assert!(list.set_position(4));
    assert!(list.apply(Motion::PageUp(1)));
    assert_eq!(list.position(), Some(2));
}

#[test]
fn a_row_taller_than_the_list_is_read_before_the_next_one() {
    let mut list = create_list(create_rows(&[1, 6, 1]));
    list.record_height(4);
    let mut seen = Vec::new();
    for _ in 0..4 {
        assert!(list.apply(Motion::Down(1)));
        seen.push((list.position(), list.lines_shown(4)));
    }
    let expected = [
        (Some(1), 1..5),
        (Some(1), 2..6),
        (Some(1), 3..7),
        (Some(2), 4..8),
    ];
    assert_eq!(seen, expected);

    list.scroll_to_start();
    assert_eq!(list.scroll_by(1), 1);
    assert!(list.apply(Motion::PageDown(1)));
    assert_eq!(list.lines_shown(4), 3..7);
    assert!(list.apply(Motion::PageUp(1)));
    assert_eq!((list.position(), list.lines_shown(4)), (Some(1), 1..5));
}

#[test]
fn the_end_of_a_tall_last_row_is_its_last_lines() {
    let mut list = create_list(create_rows(&[1, 6]));
    list.record_height(4);
    assert!(list.apply(Motion::End));
    assert_eq!(list.lines_shown(4), 3..7);
    assert_eq!(list.scroll_by(1), 0);
}

#[test]
fn the_highlighted_row_is_on_the_screen_after_every_motion_at_every_height() {
    let motions = [
        Motion::Down(1),
        Motion::Down(3),
        Motion::PageDown(1),
        Motion::Up(2),
        Motion::HalfPageDown(1),
        Motion::End,
        Motion::PageUp(1),
        Motion::Up(1),
        Motion::Start,
    ];
    let rows = create_rows(&[1, 2, 1, 3, 1, 1, 2, 1]);
    for height in 1..=14 {
        let mut list = create_list(rows.clone());
        for motion in motions {
            assert!(list.apply(motion));
            let shown = list.lines_shown(height);
            let row = rows[list.position().expect("there are rows")];
            assert!(
                shown.start <= row.start || row.end - row.start > usize::from(height),
                "{motion:?} at {height}: {shown:?} without the start of {row:?}"
            );
            assert!(shown.contains(&row.start) || shown.start < row.end);
            // Recording changes nothing that is shown.
            list.record_height(height);
            assert_eq!(list.lines_shown(height), shown);
        }
    }
}

#[test]
fn what_is_around_a_row_shows_when_there_is_room() {
    let heading_and_note = RowLines {
        lead: 4,
        start: 5,
        end: 6,
        tail: 7,
    };
    let mut rows = single_rows(4);
    rows.push(heading_and_note);
    let mut list = create_list(rows);
    assert!(list.set_position(4));
    assert_eq!(list.lines_shown(3), 4..7);
    assert_eq!(list.lines_shown(2), 4..6);
    assert_eq!(list.lines_shown(1), 5..6);
}

#[test]
fn whole_rows_leave_out_what_does_not_fit() {
    let mut list = create_list(create_rows(&[2, 2, 5, 1]));
    list.is_showing_whole_rows = true;
    assert_eq!(list.lines_shown(3), 0..2);
    assert!(list.set_position(1));
    assert_eq!(list.lines_shown(3), 2..4);
    // Taller than the space: its start.
    assert!(list.set_position(2));
    assert_eq!(list.lines_shown(3), 4..7);
    assert!(list.set_position(3));
    assert_eq!(list.lines_shown(3), 9..10);
}

#[test]
fn other_rows_keep_the_position_as_far_as_they_reach() {
    let mut list = create_list(single_rows(9));
    assert!(list.set_position(7));
    list.replace_rows(single_rows(8));
    assert_eq!(list.position(), Some(7));
    list.replace_rows(single_rows(3));
    assert_eq!(list.position(), Some(2));
    list.replace_rows(Vec::new());
    assert_eq!(list.position(), None);
    list.replace_rows(single_rows(3));
    assert_eq!(list.position(), Some(0));
}

#[test]
fn a_key_is_read_once_however_long_it_is_held() {
    let list = create_list(single_rows(2));
    let read = |code, kind| list.read_key(&press(code, kind));
    let enter = KeyCode::Enter;
    assert_eq!(read(enter, KeyEventKind::Release), ListKey::Released);
    assert_eq!(
        read(enter, KeyEventKind::Press),
        ListKey::Motion(Motion::Open)
    );
    assert_eq!(read(enter, KeyEventKind::Repeat), ListKey::Held);
    let down = ListKey::Motion(Motion::Down(1));
    assert_eq!(read(KeyCode::Down, KeyEventKind::Repeat), down);
    assert_eq!(read(KeyCode::Tab, KeyEventKind::Press), ListKey::Unbound);
}

#[test]
fn a_table_that_forgets_to_say_so_still_opens_once() {
    let mut list = create_list(single_rows(2));
    let enter = KeyChord::plain(KeyCode::Enter);
    list.settings.keys = MotionTable::new([(enter, Motion::Open)]);
    let held = press(KeyCode::Enter, KeyEventKind::Repeat);
    assert_eq!(list.read_key(&held), ListKey::Held);
}

#[test]
fn a_closing_key_counts_when_it_is_pressed() {
    let closes = |code, kind| find_first_press(&press(code, kind), &[ESCAPE]);
    assert_eq!(closes(KeyCode::Esc, KeyEventKind::Press), Some(true));
    assert_eq!(closes(KeyCode::Esc, KeyEventKind::Repeat), Some(false));
    assert_eq!(closes(KeyCode::Tab, KeyEventKind::Press), None);
}

#[test]
fn a_row_of_the_list_comes_before_everything_around_it() {
    let wanted = [true, false, true];
    assert_eq!(split_height(0, wanted), ([false, false, false], 0));
    assert_eq!(split_height(1, wanted), ([false, false, false], 1));
    assert_eq!(split_height(2, wanted), ([true, false, false], 1));
    assert_eq!(split_height(9, wanted), ([true, false, true], 7));
}

/// A row that starts a page away may be taller than the list. Showing it from
/// its start would pass the lines before it.
#[test]
fn a_page_down_passes_no_line_that_was_on_no_screen() {
    let heights = [4, 17, 5, 12, 33, 4, 19, 1];
    let mut list = create_list(create_rows(&heights));
    list.record_height(20);
    let mut num_seen = list.lines_shown(20).end;
    for _ in 0..20 {
        assert!(list.apply(Motion::PageDown(1)));
        list.record_height(20);
        let shown = list.lines_shown(20);
        assert!(shown.start <= num_seen, "{num_seen} {shown:?}");
        num_seen = num_seen.max(shown.end);
    }
    assert_eq!(list.position(), Some(heights.len() - 1));
}
```

- [ ] **Step 5: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `core` ``.

- [ ] **Step 6: Write the core**

A row says which of its lines have to be seen, `start` to `end`, and which are
shown with it when there is room, `lead` to `tail`. A heading above a row and a
note below it are the second kind. `lines_shown` moves the window as little as
these allow.

Create `crates/avandar-tui-widgets/src/pick/core.rs`:

```rust
//! What every list part is built on: which of its rows is highlighted, which
//! of its lines are on the screen, and how a key or a motion moves both.
//!
//! A part keeps its own data and says how many lines each of its rows takes. A
//! position here counts the rows that can be highlighted, in the order they
//! are shown, and the part turns it into a position in the app's data.

use std::ops::Range;

use crossterm::event::{KeyEvent, KeyEventKind};
use ratatui::layout::Rect;

use crate::command::keys::is_press;
use crate::command::motion::{KeyChord, ListSettings, Motion};
use crate::command::row::motion_to_rows;
use crate::draw::DrawnAreas;

#[cfg(test)]
mod tests;

/// The lines of a page before the first draw.
const DEFAULT_PAGE_ROWS: u16 = 10;

/// The lines a row that can be highlighted takes in its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowLines {
    /// The first line shown with the row when there is room, a heading above
    /// it for one.
    pub lead: usize,
    /// The first line of the row.
    pub start: usize,
    /// One past the last line someone has to see before moving on.
    pub end: usize,
    /// One past the last line shown with the row when there is room.
    pub tail: usize,
}

impl RowLines {
    /// A row of one line, with nothing around it.
    pub const fn single(line: usize) -> Self {
        Self {
            lead: line,
            start: line,
            end: line + 1,
            tail: line + 1,
        }
    }
}

/// `num_rows` rows of one line each.
pub fn single_rows(num_rows: usize) -> Vec<RowLines> {
    (0..num_rows).map(RowLines::single).collect()
}

/// What a list does with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKey {
    /// A release, which no part has a use for.
    Released,
    /// A repeat of a key that counts once.
    Held,
    /// The table of the list has it.
    Motion(Motion),
    /// The table does not have it.
    Unbound,
}

/// The rows of a list, which one is highlighted, and what was on the screen
/// at the last draw.
#[derive(Debug, Clone)]
pub struct ListCore {
    pub settings: ListSettings,
    /// Whether a row is shown whole or not at all.
    pub is_showing_whole_rows: bool,
    rows: Vec<RowLines>,
    /// A position in `rows`.
    position: usize,
    /// How far a row taller than the list is scrolled.
    offset: usize,
    /// The first line on the screen.
    first_line: usize,
    page_rows: u16,
    /// The app's position of each row on the screen.
    drawn_rows: DrawnAreas<usize>,
}

impl ListCore {
    pub const fn new(settings: ListSettings, rows: Vec<RowLines>) -> Self {
        Self {
            settings,
            is_showing_whole_rows: false,
            rows,
            position: 0,
            offset: 0,
            first_line: 0,
            page_rows: DEFAULT_PAGE_ROWS,
            drawn_rows: DrawnAreas::new(),
        }
    }

    /// `None` when there is no row to highlight.
    pub const fn position(&self) -> Option<usize> {
        if self.position < self.rows.len() {
            Some(self.position)
        } else {
            None
        }
    }

    /// Highlights a row. `false` when there is no such row.
    pub const fn set_position(&mut self, position: usize) -> bool {
        let is_there = position < self.rows.len();
        if is_there {
            self.position = position;
            self.offset = 0;
        }
        is_there
    }

    /// Other rows. The position stays as far as they reach.
    pub fn replace_rows(&mut self, rows: Vec<RowLines>) {
        self.rows = rows;
        self.position = self.position.min(self.rows.len().saturating_sub(1));
        self.offset = self.offset.min(self.last_offset());
    }

    /// Other rows, looked at from the first.
    pub fn restart_with(&mut self, rows: Vec<RowLines>) {
        self.rows = rows;
        self.position = 0;
        self.offset = 0;
        self.first_line = 0;
    }

    pub const fn page_rows(&self) -> u16 {
        self.page_rows
    }

    pub const fn first_line(&self) -> usize {
        self.first_line
    }

    /// What `key` is to this list.
    pub fn read_key(&self, key: &KeyEvent) -> ListKey {
        if key.kind == KeyEventKind::Release {
            return ListKey::Released;
        }
        if self.settings.keys.is_repeat_to_drop(key) {
            return ListKey::Held;
        }
        match self.settings.keys.motion_for(key) {
            // An app's own table may not say that Enter counts once.
            Some(Motion::Open) if !is_press(key) => ListKey::Held,
            Some(motion) => ListKey::Motion(*motion),
            None => ListKey::Unbound,
        }
    }

    /// Moves as `motion` says. `false` when it is not a movement by rows.
    pub fn apply(&mut self, motion: Motion) -> bool {
        match motion {
            Motion::Up(rows) => self.step_around(-i32::from(rows)),
            Motion::Down(rows) => self.step_around(i32::from(rows)),
            Motion::Start => self.scroll_to_start(),
            Motion::End => self.scroll_to_end(),
            _ => match motion_to_rows(motion, self.page_rows) {
                Some(lines) => self.page_by(lines),
                None => return false,
            },
        }
        true
    }

    /// Moves by steps, stopping at the ends. Returns how many it made. A step
    /// goes to the next row, or by a line inside a row taller than the list.
    pub fn scroll_by(&mut self, steps: i32) -> i32 {
        let mut num_steps = 0;
        while num_steps < steps.unsigned_abs() && self.step(steps < 0) {
            num_steps += 1;
        }
        i32::try_from(num_steps).unwrap_or(i32::MAX) * steps.signum()
    }

    pub const fn scroll_to_start(&mut self) {
        self.position = 0;
        self.offset = 0;
    }

    pub fn scroll_to_end(&mut self) {
        self.position = self.rows.len().saturating_sub(1);
        self.offset = self.last_offset();
    }

    /// The lines on the screen when `height` of them fit. The range may go on
    /// past the last line.
    pub fn lines_shown(&self, height: u16) -> Range<usize> {
        self.lines_shown_at(self.position, self.offset, height)
    }

    /// The same if the row at `position` were highlighted.
    fn lines_shown_at(&self, position: usize, offset: usize, height: u16) -> Range<usize> {
        let height = usize::from(height);
        let Some(row) = self.rows.get(position) else {
            return 0..height;
        };
        if height == 0 {
            return self.first_line..self.first_line;
        }
        let must_show = if row.tail - row.lead <= height {
            row.lead..row.tail
        } else if row.end - row.lead <= height {
            row.lead..row.lead + height
        } else if row.tail - row.start <= height {
            row.start..row.tail
        } else {
            let num_hidden = row.tail - row.start - height;
            let first = row.start + offset.min(num_hidden);
            first..first + height
        };
        let num_lines = self.rows.last().map_or(0, |row| row.tail);
        let first_with_end = must_show.end.saturating_sub(height);
        let first = self
            .first_line
            .clamp(first_with_end, must_show.start)
            .min(num_lines.saturating_sub(height));
        if self.is_showing_whole_rows {
            self.whole_rows_in(first..first + height)
        } else {
            first..first + height
        }
    }

    /// Records that `height` lines of the list are on the screen.
    pub fn record_height(&mut self, height: u16) {
        self.first_line = self.lines_shown(height).start;
        self.page_rows = height;
        self.drawn_rows.replace([]);
    }

    /// Records a draw of the list in `area`. `to_app_row` turns a position
    /// into the app's.
    pub fn record_draw(&mut self, area: Rect, to_app_row: impl Fn(usize) -> usize) {
        self.record_height(area.height);
        let shown = self.lines_shown(area.height);
        let first = self.rows.partition_point(|row| row.tail <= shown.start);
        // Both ends are at most the height of the area.
        let to_rows = |lines: usize| u16::try_from(lines).unwrap_or(area.height);
        let rows = self.rows.iter().enumerate().skip(first);
        let on_screen = rows.take_while(|(_, row)| row.start < shown.end);
        let areas = on_screen.map(|(position, row)| {
            let top = row.start.max(shown.start) - shown.start;
            let bottom = row.tail.min(shown.end) - shown.start;
            let row_area = Rect {
                y: area.y + to_rows(top),
                height: to_rows(bottom) - to_rows(top),
                ..area
            };
            (row_area, to_app_row(position))
        });
        self.drawn_rows.replace(areas);
    }

    /// One step up or down. `false` at the end.
    fn step(&mut self, is_up: bool) -> bool {
        if is_up && self.offset > 0 {
            self.offset -= 1;
        } else if !is_up && self.offset < self.last_offset() {
            self.offset += 1;
        } else if is_up {
            return self.position > 0 && self.set_position(self.position - 1);
        } else {
            return self.set_position(self.position + 1);
        }
        true
    }

    /// Steps that go on at the other end when the settings say so.
    fn step_around(&mut self, steps: i32) {
        for _ in 0..steps.unsigned_abs() {
            let is_up = steps < 0;
            if self.step(is_up) {
                continue;
            }
            if !self.settings.should_wrap {
                return;
            }
            if is_up {
                self.scroll_to_end();
            } else {
                self.scroll_to_start();
            }
        }
    }

    /// Moves to the row that many lines away, by one row at least. A row
    /// taller than the list is scrolled to its end first.
    fn page_by(&mut self, lines: i32) {
        if lines == 0 || self.rows.is_empty() {
            return;
        }
        let is_up = lines < 0;
        let distance = usize::try_from(lines.unsigned_abs()).unwrap_or(usize::MAX);
        let last_offset = self.last_offset();
        if is_up && self.offset > 0 {
            self.offset = self.offset.saturating_sub(distance);
            return;
        }
        if !is_up && self.offset < last_offset {
            self.offset = self.offset.saturating_add(distance).min(last_offset);
            return;
        }
        let line = self.rows[self.position].start + self.offset;
        let num_starting_before = |line| self.rows.partition_point(|row| row.start < line);
        let position = if is_up {
            let goal = line.saturating_sub(distance);
            num_starting_before(goal).min(self.position.saturating_sub(1))
        } else {
            let goal = line.saturating_add(distance);
            let last_reached = num_starting_before(goal.saturating_add(1)) - 1;
            let last_reached = last_reached.min(self.rows.len() - 1);
            self.last_row_without_a_gap(distance, last_reached)
        };
        if position != self.position {
            self.set_position(position);
        }
    }

    /// The last row up to `position` that can be shown without passing a line
    /// that was on no screen. A tall row is shown from its start, so going to
    /// it may move the list by more than `distance` lines. The next row always
    /// counts.
    fn last_row_without_a_gap(&self, distance: usize, position: usize) -> usize {
        let last_first_line = self
            .lines_shown(self.page_rows)
            .start
            .saturating_add(distance);
        let first_line_at = |row| self.lines_shown_at(row, 0, self.page_rows).start;
        let next_row = (self.position + 1).min(self.rows.len() - 1);
        (next_row..=position)
            .rev()
            .find(|row| first_line_at(*row) <= last_first_line)
            .unwrap_or(next_row)
    }

    /// The part of `lines` that holds whole rows. A row taller than all of it
    /// keeps its start.
    fn whole_rows_in(&self, lines: Range<usize>) -> Range<usize> {
        let first = self.rows.partition_point(|row| row.start < lines.start);
        let mut tails = self.rows[first..].iter().map(|row| row.tail);
        let start = self.rows[first].start;
        let end = tails.by_ref().take_while(|tail| *tail <= lines.end).last();
        start..end.unwrap_or(lines.end)
    }

    /// How far the highlighted row scrolls inside the list.
    fn last_offset(&self) -> usize {
        let height = usize::from(self.page_rows.max(1));
        self.rows
            .get(self.position)
            .map_or(0, |row| (row.end - row.start).saturating_sub(height))
    }
}

/// Whether `key` is one of `chords`, and then whether it is its first press.
/// A held key leaves one part, and not the one below it as well.
pub fn find_first_press(key: &KeyEvent, chords: &[KeyChord]) -> Option<bool> {
    let is_one_of_them = chords.iter().any(|chord| chord.matches(key));
    is_one_of_them.then(|| is_press(key))
}

/// Shares `height` rows between a list and the rows around it. The list gets
/// one row first, then each of the others that is wanted, in this order, and
/// the list takes the rest. Returns which of the others have a row, and the
/// rows of the list.
pub fn split_height<const N: usize>(height: u16, wanted: [bool; N]) -> ([bool; N], u16) {
    let mut list = height;
    let given = wanted.map(|is_wanted| {
        let is_given = is_wanted && list > 1;
        list -= u16::from(is_given);
        is_given
    });
    (given, list)
}
```

- [ ] **Step 7: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 254 unit tests.

- [ ] **Step 8: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add the core every list is built on"
```

### Task 2: Menus

**Files:**

- Create: `src/pick/view.rs`, `src/pick/menu.rs`, `src/pick/menu/set.rs`,
  `src/pick/menu/view.rs`, `src/pick/menu/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/pick/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
mod core;
```

with:

```rust
mod core;
pub mod menu;
mod view;

pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
```

Create `crates/avandar-tui-widgets/src/pick/menu/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

use super::{Menu, MenuOutcome, MenuRow, MenuSet, MenuState};
use crate::command::motion::Motion;
use crate::style::theme::{Palette, Theme};

type Id = &'static str;

fn create_menu(id: Id, rows: Vec<MenuRow<Id, u8>>) -> Menu<Id, u8> {
    Menu {
        id,
        name: id.to_uppercase(),
        rows,
    }
}

/// Home leads to `tools`, which leads to `paint` and back to home.
fn create_menus() -> MenuSet<Id, u8> {
    let home = vec![
        MenuRow::action("Start", 1),
        MenuRow::submenu("Tools", "tools"),
        MenuRow::action("Quit", 2).with_note("ends it"),
    ];
    let tools = vec![
        MenuRow::action("Hammer", 3),
        MenuRow::submenu("Paint", "paint"),
        MenuRow::submenu("Home", "home"),
    ];
    MenuSet::new(create_menu("home", home))
        .with_menu(create_menu("tools", tools))
        .with_menu(create_menu("paint", vec![MenuRow::action("Red", 4)]))
}

fn create_state() -> MenuState<Id, u8> {
    MenuState::new(create_menus())
}

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn to_texts(menu: &MenuState<Id, u8>, size: Size) -> Vec<String> {
    let lines = menu.to_lines(size, &Theme::from_palette(Palette::NoColor));
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn rows_show_their_number_their_note_and_where_they_lead() {
    let menu = create_state();
    let rows = [
        "▌ 1. Start          ",
        "  2. Tools         ›",
        "  3. Quit  ends it",
        "",
    ];
    assert_eq!(to_texts(&menu, Size::new(20, 4)), rows);
    // Every label is cut before the two cells of the mark.
    let rows = ["▌ 1. Sta…  ", "  2. Too… ›", "  3. Qui…"];
    assert_eq!(to_texts(&menu, Size::new(11, 3)), rows);
}

#[test]
fn a_mark_with_no_room_beside_it_is_left_out() {
    let menu = create_state();
    assert_eq!(to_texts(&menu, Size::new(2, 2)), ["▌…", " …"]);
    assert_eq!(to_texts(&menu, Size::new(0, 2)), ["", ""]);
}

#[test]
fn a_chosen_row_opens_its_menu_or_hands_out_its_action() {
    let mut menu = create_state();
    assert_eq!(
        menu.handle_key(&press(KeyCode::Enter)),
        MenuOutcome::Chosen(1)
    );
    assert_eq!(
        menu.handle_key(&press(KeyCode::Down)),
        MenuOutcome::Consumed
    );
    assert_eq!(menu.apply(Motion::Open), MenuOutcome::Opened("tools"));
    assert_eq!(menu.breadcrumb(), ["HOME", "TOOLS"]);
    assert_eq!(menu.path(), [&"home", &"tools"]);
    assert_eq!(menu.open_menu().name, "TOOLS");
    assert_eq!(
        menu.handle_key(&press(KeyCode::Left)),
        MenuOutcome::Closed("tools")
    );
    assert_eq!(menu.handle_key(&press(KeyCode::Left)), MenuOutcome::Ignored);
}

#[test]
fn every_menu_comes_back_to_its_row() {
    let mut menu = create_state();
    assert!(menu.highlight_row(1));
    assert!(menu.open(&"tools"));
    assert!(menu.highlight_row(1));
    assert!(menu.open(&"paint"));
    menu.go_home();
    assert_eq!(menu.path(), [&"home"]);
    assert_eq!(menu.highlighted_row(), Some(1));
    // From anywhere, and not only from the row that leads there.
    assert!(menu.highlight_row(0));
    assert!(menu.open(&"tools"));
    assert_eq!(menu.highlighted_row(), Some(1));
    assert!(menu.close());
    assert_eq!(menu.highlighted_row(), Some(0));
    assert!(!menu.close());
}

#[test]
fn a_row_that_leads_to_an_open_menu_goes_back_to_it() {
    let mut menu = create_state();
    assert!(menu.open(&"tools"));
    assert!(menu.open(&"paint"));
    assert!(menu.open(&"tools"));
    assert_eq!(menu.path(), [&"home", &"tools"]);
    assert!(menu.highlight_row(2));
    assert_eq!(menu.apply(Motion::Open), MenuOutcome::Opened("home"));
    assert_eq!(menu.path(), [&"home"]);
}

#[test]
fn a_number_highlights_and_does_not_choose() {
    let mut menu = create_state();
    let three = press(KeyCode::Char('3'));
    assert_eq!(menu.handle_key(&three), MenuOutcome::Consumed);
    assert_eq!(menu.highlighted_row(), Some(2));
    let nine = press(KeyCode::Char('9'));
    assert_eq!(menu.handle_key(&nine), MenuOutcome::Consumed);
    assert_eq!(menu.apply(Motion::Numbered(0)), MenuOutcome::Consumed);
    assert_eq!(menu.highlighted_row(), Some(2));
}

#[test]
fn keys_it_has_no_use_for_are_the_apps() {
    let mut menu = create_state();
    assert!(menu.open(&"tools"));
    for code in [KeyCode::Esc, KeyCode::Tab, KeyCode::Char('x')] {
        assert_eq!(menu.handle_key(&press(code)), MenuOutcome::Ignored);
    }
    assert_eq!(menu.apply(Motion::Right(1)), MenuOutcome::Ignored);
    let mut enter = press(KeyCode::Enter);
    enter.kind = KeyEventKind::Repeat;
    assert_eq!(menu.handle_key(&enter), MenuOutcome::Consumed);
    enter.kind = KeyEventKind::Release;
    assert_eq!(menu.handle_key(&enter), MenuOutcome::Ignored);
    assert_eq!(menu.path(), [&"home", &"tools"]);
}

#[test]
fn a_menu_without_rows_draws_none_and_opens_nothing() {
    let menus = create_menus().with_menu(create_menu("tools", Vec::new()));
    let mut menu = MenuState::new(menus);
    assert!(menu.open(&"tools"));
    assert_eq!(menu.apply(Motion::Open), MenuOutcome::Consumed);
    assert_eq!(menu.highlighted_row(), None);
    assert!(!menu.highlight_row(0));
    assert_eq!(to_texts(&menu, Size::new(9, 2)), ["", ""]);
}

#[test]
fn replaced_menus_stay_open_as_far_as_they_exist() {
    let mut menu = create_state();
    assert!(menu.highlight_row(2));
    assert!(menu.open(&"tools"));
    assert!(menu.highlight_row(2));
    assert!(menu.open(&"paint"));

    menu.replace_menus(create_menus());
    assert_eq!(menu.path(), [&"home", &"tools", &"paint"]);

    // Without `tools`, what was opened from it closes as well.
    let home = create_menu("home", vec![MenuRow::action("Start", 1)]);
    let paint = create_menu("paint", Vec::new());
    menu.replace_menus(MenuSet::new(home).with_menu(paint));
    assert_eq!(menu.path(), [&"home"]);
    assert_eq!(menu.highlighted_row(), Some(0));

    menu.replace_menus(MenuSet::new(create_menu("other", Vec::new())));
    assert_eq!(menu.path(), [&"other"]);
}

#[test]
fn a_row_to_a_menu_nobody_made_is_found_by_a_test() {
    assert_eq!(create_menus().missing_submenus(), Vec::<Id>::new());
    let lost = || MenuRow::submenu("Lost", "lost");
    let home = create_menu("home", vec![lost(), lost()]);
    let menus = MenuSet::new(home);
    assert_eq!(menus.missing_submenus(), ["lost"]);
    assert!(menus.menu(&"lost").is_none());

    let mut menu = MenuState::new(menus);
    assert_eq!(menu.apply(Motion::Open), MenuOutcome::Consumed);
    assert!(!menu.open(&"lost"));
    assert_eq!(menu.path(), [&"home"]);
}

#[test]
fn the_hint_is_the_last_row_when_a_row_fits_above_it() {
    let settings = MenuState::<Id, u8>::default_settings().with_hint("Enter opens");
    let mut menu = create_state().with_settings(settings);
    assert_eq!(to_texts(&menu, Size::new(12, 1)), ["▌ 1. Start  "]);
    let rows = ["▌ 1. Start  ", "  2. Tools ›", "Enter opens"];
    assert_eq!(to_texts(&menu, Size::new(12, 3)), rows);
    menu.record_size(Size::new(12, 3));
    assert_eq!(menu.page_rows(), 2);
    assert_eq!(menu.apply(Motion::PageDown(1)), MenuOutcome::Consumed);
    assert_eq!(menu.highlighted_row(), Some(2));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with `error[E0583]: file not found for module` for `menu` and
`view`.

- [ ] **Step 3: Write the menus**

Opening a menu that is on the way already goes back to it, so two menus that
lead to each other do not make an endless path.

Create `crates/avandar-tui-widgets/src/pick/view.rs`:

```rust
//! What the list parts share when they draw.

use ratatui::layout::Size;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::command::row::fill_selected_row;
use crate::draw::count_cells;
use crate::style::fit::truncate_line;
use crate::style::theme::{Role, Theme};

/// Exactly `size.height` lines, none wider than `size.width`: `above`, then
/// `list` with blank rows up to `num_rows`, then `below`.
pub fn stack_lines(
    above: Vec<Line<'static>>,
    list: Vec<Line<'static>>,
    num_rows: u16,
    below: impl IntoIterator<Item = Line<'static>>,
    size: Size,
) -> Vec<Line<'static>> {
    let num_above = above.len();
    let mut lines = above;
    lines.extend(list);
    lines.resize(num_above + usize::from(num_rows), Line::default());
    lines.extend(below);
    lines.resize(usize::from(size.height), Line::default());
    lines
        .iter()
        .map(|line| truncate_line(line, usize::from(size.width)))
        .collect()
}

/// A row of a list, cut to `width`, over the band if it is highlighted.
pub fn finish_row(
    line: Line<'static>,
    is_highlighted: bool,
    width: u16,
    theme: &Theme,
) -> Line<'static> {
    if is_highlighted {
        fill_selected_row(line, width, theme)
    } else {
        truncate_line(&line, usize::from(width))
    }
}

/// `line` with `mark` at the right edge. The room for a mark is kept in every
/// row, so that all of them are cut at the same column. Too narrow for both,
/// it is the line alone.
pub fn put_at_edge(
    line: &Line<'_>,
    mark: &'static str,
    mark_width: u16,
    width: u16,
) -> Line<'static> {
    let room = usize::from(width.saturating_sub(mark_width));
    if room == 0 {
        return truncate_line(line, usize::from(width));
    }
    let mut line = truncate_line(line, room);
    if !mark.is_empty() {
        let num_free = room - count_cells(&line.spans);
        line.push_span(Span::raw(" ".repeat(num_free)));
        line.push_span(Span::styled(mark, Style::new()));
    }
    line
}

/// The last row of a part: a reason someone has to see, or its hint.
pub fn last_row(reason: Option<&str>, hint: Option<&str>, theme: &Theme) -> Option<Line<'static>> {
    let reason = reason.map(|reason| (reason, Role::Warning));
    let (text, role) = reason.or_else(|| hint.map(|hint| (hint, Role::Muted)))?;
    Some(Line::styled(text.to_owned(), theme.style(role)))
}
```

Create `crates/avandar-tui-widgets/src/pick/menu/set.rs`:

```rust
//! The menus of an app as data.

/// Where a menu row leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuDestination<I, A> {
    /// Another menu.
    Submenu(I),
    /// Something for the app to do.
    Action(A),
}

/// One row of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRow<I, A> {
    /// What the row says.
    pub label: String,
    /// What Enter does on it.
    pub destination: MenuDestination<I, A>,
    /// Muted, after the label.
    pub note: Option<String>,
}

impl<I, A> MenuRow<I, A> {
    /// A row that opens another menu.
    pub fn submenu(label: impl Into<String>, id: I) -> Self {
        Self::new(label, MenuDestination::Submenu(id))
    }

    /// A row that hands `action` to the app.
    pub fn action(label: impl Into<String>, action: A) -> Self {
        Self::new(label, MenuDestination::Action(action))
    }

    /// The row with a note after its label.
    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    fn new(label: impl Into<String>, destination: MenuDestination<I, A>) -> Self {
        Self {
            label: label.into(),
            destination,
            note: None,
        }
    }
}

/// One menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu<I, A> {
    /// What rows and the app know it by.
    pub id: I,
    /// Its name in the breadcrumb.
    pub name: String,
    /// Its rows, from the top.
    pub rows: Vec<MenuRow<I, A>>,
}

/// Every menu of an app, one of them home.
#[derive(Debug, Clone)]
pub struct MenuSet<I, A> {
    home: Menu<I, A>,
    others: Vec<Menu<I, A>>,
}

impl<I: Clone + Eq, A: Clone> MenuSet<I, A> {
    /// A set with a home and nothing else.
    #[must_use]
    pub const fn new(home: Menu<I, A>) -> Self {
        Self {
            home,
            others: Vec::new(),
        }
    }

    /// Adds a menu, or replaces the one with the same id.
    #[must_use]
    pub fn with_menu(mut self, menu: Menu<I, A>) -> Self {
        if menu.id == self.home.id {
            self.home = menu;
        } else if let Some(known) = self.others.iter_mut().find(|known| known.id == menu.id) {
            *known = menu;
        } else {
            self.others.push(menu);
        }
        self
    }

    /// The menu with this id.
    #[must_use]
    pub fn menu(&self, id: &I) -> Option<&Menu<I, A>> {
        self.menus().find(|menu| menu.id == *id)
    }

    /// Ids a row leads to and no menu has. Empty in a correct app, which says
    /// so in a test.
    #[must_use]
    pub fn missing_submenus(&self) -> Vec<I> {
        let mut missing = Vec::new();
        for row in self.menus().flat_map(|menu| &menu.rows) {
            if let MenuDestination::Submenu(id) = &row.destination
                && self.menu(id).is_none()
                && !missing.contains(id)
            {
                missing.push(id.clone());
            }
        }
        missing
    }

    pub(super) const fn home(&self) -> &Menu<I, A> {
        &self.home
    }

    fn menus(&self) -> impl Iterator<Item = &Menu<I, A>> {
        std::iter::once(&self.home).chain(&self.others)
    }
}
```

Create `crates/avandar-tui-widgets/src/pick/menu.rs`:

```rust
//! Menus that open other menus, each remembering its highlighted row.

mod set;
mod view;

use crossterm::event::KeyEvent;
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::core::{ListCore, ListKey, single_rows, split_height};
use crate::command::motion::{ListSettings, Motion, MotionTable};
use crate::draw::LinesWidget;
use crate::style::theme::Theme;

pub use set::{Menu, MenuDestination, MenuRow, MenuSet};

#[cfg(test)]
mod tests;

/// The open menus, home first, each with its highlighted row.
#[derive(Debug, Clone)]
pub struct MenuState<I, A> {
    menus: MenuSet<I, A>,
    /// The open menus above home, the one on the screen last.
    path: Vec<I>,
    /// The list of the open menu.
    list: ListCore,
    /// Every other menu that has been open, with its list.
    remembered: Vec<(I, ListCore)>,
}

/// What a key or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuOutcome<I, A> {
    /// Nothing the menu has a use for. Also `Back` at home, so the app decides
    /// what leaving means.
    Ignored,
    /// The menu took it. It may need drawing again.
    Consumed,
    /// A submenu opened.
    Opened(I),
    /// The menu with this id closed and the one above it shows.
    Closed(I),
    /// Enter on a row with an action.
    Chosen(A),
}

impl<I: Clone + Eq, A: Clone> MenuState<I, A> {
    /// Home is open, with its first row highlighted.
    #[must_use]
    pub fn new(menus: MenuSet<I, A>) -> Self {
        let num_rows = menus.home().rows.len();
        Self {
            menus,
            path: Vec::new(),
            list: ListCore::new(Self::default_settings(), single_rows(num_rows)),
            remembered: Vec::new(),
        }
    }

    /// One-handed keys, the marker `▌ `, and numbers.
    #[must_use]
    pub fn default_settings() -> ListSettings {
        ListSettings::new(MotionTable::one_handed())
            .with_marker("▌ ")
            .with_numbers(true)
    }

    /// The menu with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: ListSettings) -> Self {
        self.list.settings = settings;
        self
    }

    /// Other rows for the same menus. Open menus stay open, and highlighted
    /// rows stay where they were, as far as the new rows reach. A menu that is
    /// gone closes, and so does every menu that was opened from it.
    pub fn replace_menus(&mut self, menus: MenuSet<I, A>) {
        self.remember_open_menu();
        let is_same_home = self.menus.home().id == menus.home().id;
        self.menus = menus;
        let num_left = if is_same_home {
            let is_there = |id: &&I| self.menus.menu(id).is_some();
            self.path.iter().take_while(is_there).count()
        } else {
            0
        };
        self.path.truncate(num_left);
        self.recall_open_menu();
    }

    /// The menu on the screen.
    #[must_use]
    pub fn open_menu(&self) -> &Menu<I, A> {
        self.path
            .last()
            .and_then(|id| self.menus.menu(id))
            .unwrap_or_else(|| self.menus.home())
    }

    /// The names from home to the open menu.
    #[must_use]
    pub fn breadcrumb(&self) -> Vec<&str> {
        self.open_menus().map(|menu| menu.name.as_str()).collect()
    }

    /// The ids from home to the open menu.
    #[must_use]
    pub fn path(&self) -> Vec<&I> {
        self.open_menus().map(|menu| &menu.id).collect()
    }

    /// Opens a menu above the one on the screen, or goes back to it if it is
    /// open already. `false` when there is no such menu.
    pub fn open(&mut self, id: &I) -> bool {
        if self.menus.menu(id).is_none() {
            return false;
        }
        self.remember_open_menu();
        if self.menus.home().id == *id {
            self.path.clear();
        } else if let Some(depth) = self.path.iter().position(|open| open == id) {
            self.path.truncate(depth + 1);
        } else {
            self.path.push(id.clone());
        }
        self.recall_open_menu();
        true
    }

    /// Goes back to the menu before this one. Whether a menu closed: home does
    /// not.
    pub fn close(&mut self) -> bool {
        if self.path.is_empty() {
            return false;
        }
        self.remember_open_menu();
        self.path.pop();
        self.recall_open_menu();
        true
    }

    /// Closes every menu but home.
    pub fn go_home(&mut self) {
        while self.close() {}
    }

    /// `None` when the open menu has no rows.
    #[must_use]
    pub const fn highlighted_row(&self) -> Option<usize> {
        self.list.position()
    }

    /// Highlights a row of the open menu. `false` when there is no such row.
    pub const fn highlight_row(&mut self, row: usize) -> bool {
        self.list.set_position(row)
    }

    /// Reads one key. Esc is the app's, which gives it to [`close`](Self::close)
    /// or to [`go_home`](Self::go_home).
    pub fn handle_key(&mut self, key: &KeyEvent) -> MenuOutcome<I, A> {
        match self.list.read_key(key) {
            ListKey::Released | ListKey::Unbound => MenuOutcome::Ignored,
            ListKey::Held => MenuOutcome::Consumed,
            ListKey::Motion(motion) => self.apply(motion),
        }
    }

    /// Does what a motion says.
    pub fn apply(&mut self, motion: Motion) -> MenuOutcome<I, A> {
        match motion {
            Motion::Numbered(number) => {
                if let Some(row) = usize::from(number).checked_sub(1) {
                    self.highlight_row(row);
                }
                MenuOutcome::Consumed
            }
            Motion::Open => self.choose(),
            Motion::Back => {
                let closing = self.path.last().cloned();
                self.close();
                closing.map_or(MenuOutcome::Ignored, MenuOutcome::Closed)
            }
            _ if self.list.apply(motion) => MenuOutcome::Consumed,
            _ => MenuOutcome::Ignored,
        }
    }

    /// Moves the highlight, stopping at the ends. Returns how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.list.scroll_by(rows)
    }

    /// Highlights the first row.
    pub const fn scroll_to_start(&mut self) {
        self.list.scroll_to_start();
    }

    /// Highlights the last row.
    pub fn scroll_to_end(&mut self) {
        self.list.scroll_to_end();
    }

    /// The rows there was room for at the last draw. Ten before it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.list.page_rows()
    }

    /// The size of the menu, for an app that draws without a frame. The widget
    /// calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let (_, num_rows) = self.split_rows(size);
        self.list.record_height(num_rows);
    }

    /// The rows of the open menu.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        view::to_lines(self, size, theme)
    }

    /// The open menu as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            let (_, height) = self.split_rows(area.as_size());
            self.list.record_draw(Rect { height, ..area }, |row| row);
            self.to_lines(area.as_size(), theme)
        })
    }

    /// Whether the hint has a row, and the rows of the list.
    fn split_rows(&self, size: Size) -> (bool, u16) {
        let ([has_hint], num_rows) = split_height(size.height, [self.list.settings.hint.is_some()]);
        (has_hint, num_rows)
    }

    fn open_menus(&self) -> impl Iterator<Item = &Menu<I, A>> {
        let above_home = self.path.iter().filter_map(|id| self.menus.menu(id));
        std::iter::once(self.menus.home()).chain(above_home)
    }

    /// A row that leads to a menu nobody made does nothing.
    /// [`MenuSet::missing_submenus`] finds them in a test.
    fn choose(&mut self) -> MenuOutcome<I, A> {
        let row = self.highlighted_row();
        let destination = row.map(|row| self.open_menu().rows[row].destination.clone());
        match destination {
            Some(MenuDestination::Action(action)) => MenuOutcome::Chosen(action),
            Some(MenuDestination::Submenu(id)) if self.open(&id) => MenuOutcome::Opened(id),
            _ => MenuOutcome::Consumed,
        }
    }

    fn remember_open_menu(&mut self) {
        let id = self.open_menu().id.clone();
        self.remembered.retain(|(known, _)| *known != id);
        self.remembered.push((id, self.list.clone()));
    }

    /// Makes the list that of the open menu, as it was when it was last on the
    /// screen.
    fn recall_open_menu(&mut self) {
        let menu = self.open_menu();
        let rows = single_rows(menu.rows.len());
        let known = self.remembered.iter().find(|(id, _)| *id == menu.id);
        let settings = self.list.settings.clone();
        let mut list = known.map_or_else(
            || ListCore::new(settings.clone(), Vec::new()),
            |(_, list)| list.clone(),
        );
        list.replace_rows(rows);
        // Every menu has the same settings and is drawn in the same place.
        list.settings = settings;
        list.record_height(self.list.page_rows());
        self.list = list;
    }
}
```

Create `crates/avandar-tui-widgets/src/pick/menu/view.rs`:

```rust
//! The rows of the open menu.

use ratatui::layout::Size;
use ratatui::text::{Line, Span};

use super::{MenuDestination, MenuState};
use crate::command::row::row_start_spans;
use crate::pick::view::{finish_row, last_row, put_at_edge, stack_lines};
use crate::style::theme::{Role, Theme};

/// At the right edge of a row that opens another menu.
const SUBMENU_MARK: &str = " ›";
/// The cells of [`SUBMENU_MARK`], kept free in every row.
const SUBMENU_MARK_WIDTH: u16 = 2;
/// Between a label and its note.
const NOTE_GAP: &str = "  ";

/// Exactly `size.height` lines, none wider than `size.width`.
pub fn to_lines<I: Clone + Eq, A: Clone>(
    menu: &MenuState<I, A>,
    size: Size,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let (has_hint, num_rows) = menu.split_rows(size);
    let list = menu
        .list
        .lines_shown(num_rows)
        .take_while(|row| *row < menu.open_menu().rows.len())
        .map(|row| row_line(menu, row, size.width, theme))
        .collect();
    let hint = menu.list.settings.hint.as_deref();
    let hint = last_row(None, hint, theme).filter(|_| has_hint);
    stack_lines(Vec::new(), list, num_rows, hint, size)
}

/// Marker, number, label and note, and the mark of a submenu at the edge.
fn row_line<I: Clone + Eq, A: Clone>(
    menu: &MenuState<I, A>,
    row: usize,
    width: u16,
    theme: &Theme,
) -> Line<'static> {
    let rows = &menu.open_menu().rows;
    let item = &rows[row];
    let settings = &menu.list.settings;
    let is_highlighted = menu.highlighted_row() == Some(row);
    let mut spans = row_start_spans(settings, row, rows.len(), is_highlighted, theme);
    spans.push(Span::raw(item.label.clone()));
    if let Some(note) = &item.note {
        let muted = theme.style(Role::Muted);
        spans.push(Span::styled(format!("{NOTE_GAP}{note}"), muted));
    }
    let mark = match item.destination {
        MenuDestination::Submenu(_) => SUBMENU_MARK,
        MenuDestination::Action(_) => "",
    };
    let line = put_at_edge(&Line::from(spans), mark, SUBMENU_MARK_WIDTH, width);
    finish_row(line, is_highlighted, width, theme)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 265 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add menus that open other menus"
```

### Task 3: Menus from a command definition

**Files:**

- Create: `src/pick/clap_menu.rs`, `src/pick/clap_menu/tests.rs`, both in
  `crates/avandar-tui-widgets/`
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/avandar-tui-kit/Cargo.toml`,
  `crates/avandar-tui-kit/tests/widgets.rs`,
  `crates/avandar-tui-widgets/Cargo.toml`,
  `crates/avandar-tui-widgets/src/pick/mod.rs`

- [ ] **Step 1: Write the failing tests, and add the feature**

In `Cargo.toml`, before:

```toml
# Grapheme boundaries for mouse selection over app-held text; already used by ratatui.
```

add:

```toml
# The command definitions menus are made from, behind the widgets crate's
# `clap` feature. `clap` does not build without `std`.
clap = { version = "4", default-features = false, features = ["std"] }
```

Append to `crates/avandar-tui-kit/tests/widgets.rs`:

```rust
#[cfg(feature = "clap")]
#[test]
fn umbrella_clap_turns_a_command_definition_into_a_menu() {
    use avandar_tui_kit::widgets::pick::clap_leaf_paths;

    let program = clap::Command::new("tea").subcommand(clap::Command::new("brew"));
    assert_eq!(clap_leaf_paths(&program), [["brew"]]);
}
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
widgets = ["dep:avandar-tui-widgets"]
```

with:

```toml
widgets = ["dep:avandar-tui-widgets"]
# A part of `widgets` that brings a dependency of its own.
clap = ["widgets", "avandar-tui-widgets/clap"]
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
[dev-dependencies]
```

with:

```toml
[dev-dependencies]
clap.workspace = true
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
mouse = ["dep:ratatui-mouse"]
```

with:

```toml
mouse = ["dep:ratatui-mouse"]
# Menus from the command definition of a `clap` program.
clap = ["dep:clap"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
ratatui-mouse = { workspace = true, optional = true }
```

with:

```toml
ratatui-mouse = { workspace = true, optional = true }
# Its `Command` is in public signatures.
clap = { workspace = true, optional = true }
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust

mod core;
```

with:

```rust

#[cfg(feature = "clap")]
pub mod clap_menu;
mod core;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust

pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
```

with:

```rust

#[cfg(feature = "clap")]
pub use clap_menu::{ClapSubcommand, clap_leaf_paths, clap_subcommands};
pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
```

Create `crates/avandar-tui-widgets/src/pick/clap_menu/tests.rs`:

```rust
use clap::Command;

use super::{clap_leaf_paths, clap_subcommands};
use crate::error::WidgetsError;

fn create_program() -> Command {
    let brew = Command::new("brew")
        .visible_alias("make")
        .alias("b")
        .subcommands([
            Command::new("green"),
            Command::new("test-kettle").hide(true),
            Command::new("black").about("Strong"),
        ]);
    let internal = Command::new("internal")
        .hide(true)
        .subcommand(Command::new("reset"));
    let old = Command::new("old").subcommand(Command::new("gone").hide(true));
    let program = Command::new("tea").subcommands([brew, internal, Command::new("rinse"), old]);
    let mut program = program.subcommand_required(true);
    // This adds the `help` command, as running the program does.
    program.build();
    program
}

fn list_paths(program: &Command, path: &[&str]) -> Vec<String> {
    let found = clap_subcommands(program, path).expect("the path exists");
    found.iter().map(|command| command.path.join(" ")).collect()
}

#[test]
fn a_menu_has_the_visible_commands_in_their_order() {
    let program = create_program();
    assert_eq!(list_paths(&program, &[]), ["brew", "rinse", "old"]);
    assert_eq!(
        list_paths(&program, &["brew"]),
        ["brew green", "brew black"]
    );
    assert_eq!(list_paths(&program, &["rinse"]), Vec::<String>::new());

    let commands = clap_subcommands(&program, &[]).expect("the program exists");
    let has_subcommands: Vec<bool> = commands
        .iter()
        .map(|command| command.has_subcommands)
        .collect();
    assert_eq!(has_subcommands, [true, false, false]);
    let kinds = clap_subcommands(&program, &["brew"]).expect("the path exists");
    let about = kinds[1].command.get_about().map(ToString::to_string);
    assert_eq!(about.as_deref(), Some("Strong"));
}

#[test]
fn an_alias_leads_to_the_command_and_its_name() {
    let program = create_program();
    for alias in ["make", "b"] {
        assert_eq!(list_paths(&program, &[alias]), ["brew green", "brew black"]);
    }
}

#[test]
fn a_path_nobody_defined_says_how_far_it_went() {
    let program = create_program();
    for (path, expected) in [(&["bake", "bread"][..], 0), (&["brew", "bread", "x"], 1)] {
        let error = clap_subcommands(&program, path).expect_err("there is no such command");
        assert!(
            matches!(error, WidgetsError::CommandPathNotFound { num_words_found }
                if num_words_found == expected)
        );
        assert!(!error.to_string().contains("bread"));
    }
}

#[test]
fn every_leaf_has_a_path() {
    let paths = clap_leaf_paths(&create_program());
    let paths: Vec<String> = paths.iter().map(|path| path.join(" ")).collect();
    assert_eq!(paths, ["brew green", "brew black", "rinse", "old"]);
    assert_eq!(
        clap_leaf_paths(&Command::new("tea")),
        Vec::<Vec<String>>::new()
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `clap_menu` ``.
`Cargo.lock` gets `clap`, `clap_builder`, `clap_lex` and `anstyle`.

- [ ] **Step 3: Write the module**

Create `crates/avandar-tui-widgets/src/pick/clap_menu.rs`:

```rust
//! Menus from the definition of a program's commands.
//!
//! An app maps each [`ClapSubcommand`] to a row with a label of its own, or to
//! none, and hands the path of a chosen row to its own runner. So a menu and a
//! typed command cannot drift apart.

use clap::Command;

use crate::error::WidgetsError;

#[cfg(test)]
mod tests;

/// The command `clap` adds by itself. A menu has a help window instead.
const HELP: &str = "help";

/// One subcommand of a `clap` definition.
#[derive(Debug, Clone)]
pub struct ClapSubcommand<'a> {
    /// The words from the program to here, the program's name left out.
    pub path: Vec<String>,
    /// The definition of this subcommand.
    pub command: &'a Command,
    /// Whether it has visible subcommands of its own.
    pub has_subcommands: bool,
}

/// The visible subcommands below `path`, in the order they were defined.
/// `help` and hidden ones are left out. Words of `path` may be aliases.
///
/// ```
/// use avandar_tui_widgets::pick::clap_subcommands;
/// use clap::Command;
///
/// let program = Command::new("tea").subcommand(
///     Command::new("brew").subcommands([Command::new("green"), Command::new("black")]),
/// );
/// let kinds = clap_subcommands(&program, &["brew"])?;
/// assert_eq!(kinds[1].path, ["brew", "black"]);
/// # Ok::<(), avandar_tui_widgets::WidgetsError>(())
/// ```
///
/// # Errors
///
/// [`WidgetsError::CommandPathNotFound`] when there is no such command.
pub fn clap_subcommands<'a>(
    command: &'a Command,
    path: &[&str],
) -> Result<Vec<ClapSubcommand<'a>>, WidgetsError> {
    let mut parent = command;
    let mut parent_path = Vec::new();
    for word in path {
        parent = parent
            .find_subcommand(word)
            .ok_or(WidgetsError::CommandPathNotFound {
                num_words_found: parent_path.len(),
            })?;
        parent_path.push(parent.get_name().to_owned());
    }
    let to_subcommand = |command: &'a Command| {
        let mut path = parent_path.clone();
        path.push(command.get_name().to_owned());
        ClapSubcommand {
            path,
            command,
            has_subcommands: visible_subcommands(command).next().is_some(),
        }
    };
    Ok(visible_subcommands(parent).map(to_subcommand).collect())
}

/// The path of every visible command without subcommands of its own, for a
/// test that a menu or a form covers each.
#[must_use]
pub fn clap_leaf_paths(command: &Command) -> Vec<Vec<String>> {
    let mut paths = Vec::new();
    add_leaf_paths(command, &[], &mut paths);
    paths
}

fn add_leaf_paths(command: &Command, path: &[String], paths: &mut Vec<Vec<String>>) {
    for subcommand in visible_subcommands(command) {
        let path = [path, &[subcommand.get_name().to_owned()]].concat();
        if visible_subcommands(subcommand).next().is_some() {
            add_leaf_paths(subcommand, &path, paths);
        } else {
            paths.push(path);
        }
    }
}

fn visible_subcommands(command: &Command) -> impl Iterator<Item = &Command> {
    command
        .get_subcommands()
        .filter(|subcommand| !subcommand.is_hide_set() && subcommand.get_name() != HELP)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets -p avandar-tui-kit --all-features`

Expected: PASS, at least 269 unit tests, and 2 in `widgets` of the umbrella.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-kit crates/avandar-tui-widgets
git commit -m "feat(widgets): list the subcommands of a clap definition"
```

### Task 4: The selection prompt

**Files:**

- Create: `src/pick/select.rs`, `src/pick/select/view.rs`,
  `src/pick/select/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/pick/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub mod menu;
```

with:

```rust
pub mod menu;
pub mod select;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
```

with:

```rust
pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
pub use select::{Select, SelectOutcome, SelectRow, SelectState};
```

Create `crates/avandar-tui-widgets/src/pick/select/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;

use super::{Select, SelectOutcome, SelectRow, SelectState};
use crate::command::motion::Motion;
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::WidthLimit;

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn create_select() -> Select<char> {
    let rows = vec![
        SelectRow::new('a', "Now"),
        SelectRow::new('b', "Later").with_detail("asks again tomorrow"),
        SelectRow::new('c', "Never"),
    ];
    Select::new("When to start?", rows)
}

fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, modifiers)
}

fn to_texts(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(ToString::to_string).collect()
}

fn draw(state: &SelectState<char>, width: u16, height: u16) -> Vec<String> {
    to_texts(&state.to_lines(Size::new(width, height), &PLAIN))
}

#[test]
fn an_answer_wraps_below_its_label() {
    let mut state = SelectState::new(create_select());
    assert!(state.highlight_row(1));
    let rows = [
        "When to start?",
        "  1. Now",
        "› 2. Later: asks ",
        "     again       ",
        "     tomorrow    ",
        "  3. Never",
        "",
    ];
    assert_eq!(draw(&state, 17, 7), rows);
    assert_eq!(state.num_lines(17), 6);
}

#[test]
fn an_answer_shows_whole_or_not_at_all() {
    let mut state = SelectState::new(create_select());
    let rows = ["When to start?", "› 1. Now         ", "", ""];
    assert_eq!(draw(&state, 17, 4), rows);
    assert!(state.highlight_row(1));
    let rows = [
        "When to start?",
        "› 2. Later: asks ",
        "     again       ",
        "     tomorrow    ",
    ];
    assert_eq!(draw(&state, 17, 4), rows);
    // Alone taller than the space: its start.
    assert_eq!(draw(&state, 17, 3), rows[..3]);
    assert!(state.highlight_row(2));
    let rows = ["When to start?", "› 3. Never       ", ""];
    assert_eq!(draw(&state, 17, 3), rows);
}

#[test]
fn the_highlighted_answer_comes_before_the_question_and_the_hint() {
    let settings = SelectState::<char>::default_settings().with_hint("Enter answers");
    let state = SelectState::new(create_select()).with_settings(settings);
    assert_eq!(draw(&state, 9, 1), ["› 1. Now "]);
    assert_eq!(draw(&state, 9, 2), ["When to", "› 1. Now "]);
    let rows = ["When to", "start?", "› 1. Now ", "Enter an…"];
    assert_eq!(draw(&state, 9, 4), rows);
    assert_eq!(state.num_lines(14), 1 + 1 + 4 + 1 + 1);
}

#[test]
fn a_page_moves_by_the_lines_on_the_screen() {
    let mut state = SelectState::new(create_select());
    state.record_size(Size::new(17, 5));
    assert_eq!(state.page_rows(), 4);
    assert_eq!(state.apply(Motion::PageDown(1)), SelectOutcome::Consumed);
    assert_eq!(state.highlighted_row(), Some(2));
    assert_eq!(state.apply(Motion::PageUp(1)), SelectOutcome::Consumed);
    assert_eq!(state.highlighted_row(), Some(0));
}

#[test]
fn a_tall_answer_is_passed_in_one_step() {
    let mut state = SelectState::new(create_select());
    state.record_size(Size::new(17, 2));
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.highlighted_row(), Some(1));
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.highlighted_row(), Some(2));
}

#[test]
fn enter_answers_and_a_number_only_highlights() {
    let mut state = SelectState::new(create_select());
    let three = press(KeyCode::Char('3'), KeyModifiers::NONE);
    assert_eq!(state.handle_key(&three), SelectOutcome::Consumed);
    let enter = press(KeyCode::Enter, KeyModifiers::NONE);
    let chosen = SelectOutcome::Chosen { row: 2, value: 'c' };
    assert_eq!(state.handle_key(&enter), chosen);
    let held = KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Repeat);
    assert_eq!(state.handle_key(&held), SelectOutcome::Consumed);
    assert_eq!(state.apply(Motion::Left(1)), SelectOutcome::Ignored);

    let mut empty = SelectState::<char>::new(Select::new("Nothing?", Vec::new()));
    assert_eq!(empty.handle_key(&enter), SelectOutcome::Consumed);
    assert_eq!(empty.highlighted_row(), None);
    assert_eq!(draw(&empty, 9, 2), ["Nothing?", ""]);
}

#[test]
fn four_keys_leave_and_none_of_them_when_held() {
    let mut state = SelectState::new(create_select());
    let keys = [
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Char('c'), KeyModifiers::CONTROL),
        (KeyCode::Char('d'), KeyModifiers::CONTROL),
    ];
    for (code, modifiers) in keys {
        let key = press(code, modifiers);
        assert_eq!(state.handle_key(&key), SelectOutcome::Cancelled);
        let held = KeyEvent::new_with_kind(code, modifiers, KeyEventKind::Repeat);
        assert_eq!(state.handle_key(&held), SelectOutcome::Consumed);
    }
    let left = press(KeyCode::Left, KeyModifiers::NONE);
    assert_eq!(state.handle_key(&left), SelectOutcome::Cancelled);
    let tab = press(KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(state.handle_key(&tab), SelectOutcome::Ignored);
}

#[test]
fn plain_lines_have_numbers_and_no_marker() {
    let family = "\u{1F468}\u{200D}\u{1F469}";
    let mut select = create_select();
    select.rows[0].label = format!("Now {family}");
    let rows = [
        "When to start?".to_owned(),
        format!("1. Now {family}"),
        "2. Later: asks again tomorrow".to_owned(),
        "3. Never".to_owned(),
    ];
    assert_eq!(
        to_texts(&select.to_lines(WidthLimit::Natural, &PLAIN)),
        rows
    );
    let rows = [
        "When to start?",
        "1. Now \u{1F468}",
        "2. Later: asks",
        "   again tomorrow",
        "3. Never",
    ];
    let lines = select.to_lines(WidthLimit::Cells(17), &PLAIN);
    assert_eq!(to_texts(&lines), rows);
    assert_eq!(select.to_lines(WidthLimit::Cells(0), &PLAIN), []);

    let theme = Theme::from_palette(Palette::Dark);
    let lines = select.to_lines(WidthLimit::Natural, &theme);
    assert_eq!(lines[0].style, theme.style(Role::Prompt));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `select` ``.

- [ ] **Step 3: Write the prompt**

Answers wrap, so their heights depend on the width. `record_size` measures them,
and `num_lines` tells a host how much room the whole prompt takes.

Create `crates/avandar-tui-widgets/src/pick/select.rs`:

```rust
//! A question with numbered answers.

mod view;

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::core::{ListCore, ListKey, find_first_press, single_rows, split_height};
use crate::command::motion::{KeyChord, ListSettings, Motion, MotionTable};
use crate::draw::LinesWidget;
use crate::style::theme::Theme;
use crate::style::width::WidthLimit;

#[cfg(test)]
mod tests;

const CLOSING_KEYS: [KeyChord; 3] = [
    KeyChord::plain(KeyCode::Esc),
    KeyChord::ctrl('c'),
    KeyChord::ctrl('d'),
];

/// One answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectRow<V> {
    /// What [`SelectOutcome::Chosen`] returns.
    pub value: V,
    /// What the row says.
    pub label: String,
    /// After the label and a colon.
    pub detail: Option<String>,
}

impl<V> SelectRow<V> {
    /// An answer without a detail.
    pub fn new(value: V, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            detail: None,
        }
    }

    /// The answer with more about it.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// A question and its numbered answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Select<V> {
    /// The question.
    pub header: String,
    /// The answers, from the top.
    pub rows: Vec<SelectRow<V>>,
}

impl<V> Select<V> {
    /// A question with these answers.
    pub fn new(header: impl Into<String>, rows: Vec<SelectRow<V>>) -> Self {
        Self {
            header: header.into(),
            rows,
        }
    }

    /// The question and every row, with no marker: for output nobody can
    /// answer in place.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        view::to_plain_lines(self, width, theme)
    }
}

/// A question someone is answering.
#[derive(Debug, Clone)]
pub struct SelectState<V> {
    select: Select<V>,
    list: ListCore,
}

/// What a key or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectOutcome<V> {
    /// Nothing the prompt has a use for.
    Ignored,
    /// The prompt took it. It may need drawing again.
    Consumed,
    /// Enter on an answer.
    Chosen {
        /// Its position in [`Select::rows`].
        row: usize,
        /// Its value.
        value: V,
    },
    /// `Back`, Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl<V: Clone> SelectState<V> {
    /// The first answer is highlighted.
    #[must_use]
    pub fn new(select: Select<V>) -> Self {
        let mut list = ListCore::new(Self::default_settings(), single_rows(select.rows.len()));
        list.is_showing_whole_rows = true;
        Self { select, list }
    }

    /// One-handed keys, the marker `› `, and numbers.
    #[must_use]
    pub fn default_settings() -> ListSettings {
        ListSettings::new(MotionTable::one_handed()).with_numbers(true)
    }

    /// The prompt with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: ListSettings) -> Self {
        self.list.settings = settings;
        self
    }

    /// The question and its answers.
    #[must_use]
    pub const fn select(&self) -> &Select<V> {
        &self.select
    }

    /// `None` when there is no answer to highlight.
    #[must_use]
    pub const fn highlighted_row(&self) -> Option<usize> {
        self.list.position()
    }

    /// Highlights an answer. `false` when there is no such answer.
    pub const fn highlight_row(&mut self, row: usize) -> bool {
        self.list.set_position(row)
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> SelectOutcome<V> {
        match self.list.read_key(key) {
            ListKey::Released => SelectOutcome::Ignored,
            ListKey::Held => SelectOutcome::Consumed,
            ListKey::Motion(motion) => self.apply(motion),
            ListKey::Unbound => match find_first_press(key, &CLOSING_KEYS) {
                Some(true) => SelectOutcome::Cancelled,
                Some(false) => SelectOutcome::Consumed,
                None => SelectOutcome::Ignored,
            },
        }
    }

    /// Does what a motion says.
    pub fn apply(&mut self, motion: Motion) -> SelectOutcome<V> {
        match motion {
            Motion::Numbered(number) => {
                if let Some(row) = usize::from(number).checked_sub(1) {
                    self.highlight_row(row);
                }
                SelectOutcome::Consumed
            }
            Motion::Open => self
                .highlighted_row()
                .map_or(SelectOutcome::Consumed, |row| SelectOutcome::Chosen {
                    row,
                    value: self.select.rows[row].value.clone(),
                }),
            Motion::Back => SelectOutcome::Cancelled,
            _ if self.list.apply(motion) => SelectOutcome::Consumed,
            _ => SelectOutcome::Ignored,
        }
    }

    /// Moves the highlight, stopping at the ends. Returns how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.list.scroll_by(rows)
    }

    /// Highlights the first answer.
    pub const fn scroll_to_start(&mut self) {
        self.list.scroll_to_start();
    }

    /// Highlights the last answer.
    pub fn scroll_to_end(&mut self) {
        self.list.scroll_to_end();
    }

    /// The lines there was room for below the question at the last draw. Ten
    /// before it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.list.page_rows()
    }

    /// Rows the whole prompt takes at this width, for a host that makes room
    /// below a shell prompt.
    #[must_use]
    pub fn num_lines(&self, width: u16) -> usize {
        let rows = view::measure_rows(self, width);
        view::num_header_lines(&self.select, width)
            + rows.last().map_or(0, |row| row.tail)
            + usize::from(self.list.settings.hint.is_some())
    }

    /// The size of the prompt, for an app that draws without a frame. The
    /// widget calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let layout = self.split_rows(size);
        self.list.replace_rows(view::measure_rows(self, size.width));
        self.list.record_height(layout.num_rows);
    }

    /// The question, and as many whole answers as fit below it.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        view::to_lines(self, size, theme)
    }

    /// The prompt as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            let layout = self.split_rows(area.as_size());
            self.list.replace_rows(view::measure_rows(self, area.width));
            self.list.record_draw(layout.list_area(area), |row| row);
            self.to_lines(area.as_size(), theme)
        })
    }

    fn split_rows(&self, size: Size) -> SelectLayout {
        let num_wanted = view::num_header_lines(&self.select, size.width);
        let num_free = size.height.saturating_sub(1);
        let num_header = u16::try_from(num_wanted).unwrap_or(u16::MAX).min(num_free);
        let below = size.height - num_header;
        let ([has_hint], num_rows) = split_height(below, [self.list.settings.hint.is_some()]);
        SelectLayout {
            num_header,
            num_rows,
            has_hint,
        }
    }
}

/// How a prompt shares its height: one answer first, then the question, then
/// the hint.
struct SelectLayout {
    num_header: u16,
    num_rows: u16,
    has_hint: bool,
}

impl SelectLayout {
    const fn list_area(&self, area: Rect) -> Rect {
        Rect {
            y: area.y + self.num_header,
            height: self.num_rows,
            ..area
        }
    }
}
```

Create `crates/avandar-tui-widgets/src/pick/select/view.rs`:

```rust
//! The rows of a selection prompt.

use ratatui::layout::Size;
use ratatui::text::{Line, Span};

use super::{Select, SelectRow, SelectState};
use crate::command::row::{row_start_spans, row_start_width};
use crate::pick::core::RowLines;
use crate::pick::view::{finish_row, last_row, stack_lines};
use crate::style::theme::{Role, Theme};
use crate::style::width::WidthLimit;
use crate::style::wrap::{wrap_line, wrapped_height};

/// After every number.
const NUMBER_END: &str = ". ";

/// Exactly `size.height` lines, none wider than `size.width`.
pub fn to_lines<V: Clone>(state: &SelectState<V>, size: Size, theme: &Theme) -> Vec<Line<'static>> {
    let layout = state.split_rows(size);
    let mut header = header_lines(&state.select, size.width, theme);
    header.truncate(usize::from(layout.num_header));
    let rows = measure_rows(state, size.width);
    let mut list = state.list.clone();
    list.replace_rows(rows.clone());
    let shown = list.lines_shown(layout.num_rows);
    let mut lines: Vec<Line<'static>> = (0..rows.len())
        .skip_while(|row| rows[*row].start < shown.start)
        .take_while(|row| rows[*row].start < shown.end)
        .flat_map(|row| row_lines(state, row, size.width, theme))
        .collect();
    lines.truncate(shown.len());
    let hint = last_row(None, state.list.settings.hint.as_deref(), theme);
    let hint = hint.filter(|_| layout.has_hint);
    stack_lines(header, lines, layout.num_rows, hint, size)
}

/// The question and every answer, with its number and no marker.
pub fn to_plain_lines<V>(
    select: &Select<V>,
    width: WidthLimit,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let prompt = theme.style(Role::Prompt);
    let num_digits = select.rows.len().to_string().len();
    let start_width = num_digits + NUMBER_END.len();
    let rows = select.rows.iter().enumerate().map(|(row, item)| {
        let number = format!("{:>num_digits$}{NUMBER_END}", row + 1);
        (Span::styled(number, theme.style(Role::Muted)), item)
    });
    match width {
        WidthLimit::Natural => {
            let header = Line::styled(select.header.clone(), prompt);
            let rows = rows.map(|(number, item)| Line::from(vec![number, row_text(item).into()]));
            std::iter::once(header).chain(rows).collect()
        }
        WidthLimit::Cells(width) => {
            let header = header_lines(select, width, theme);
            let rows =
                rows.flat_map(|(number, item)| wrap_row(&[number], start_width, item, width));
            header.into_iter().chain(rows).collect()
        }
    }
}

/// The rows of the question.
pub fn num_header_lines<V>(select: &Select<V>, width: u16) -> usize {
    wrapped_height(&[Line::raw(select.header.as_str())], width)
}

/// The question, wrapped.
fn header_lines<V>(select: &Select<V>, width: u16, theme: &Theme) -> Vec<Line<'static>> {
    let header = Span::styled(select.header.as_str(), theme.style(Role::Prompt));
    wrap_line(&Line::from(header), width)
}

/// The lines of each answer at `width`, one at least.
pub fn measure_rows<V>(state: &SelectState<V>, width: u16) -> Vec<RowLines> {
    let rows = &state.select.rows;
    let indent = indent_for(row_start_width(&state.list.settings, rows.len()), width);
    let mut end = 0;
    let to_lines = |item: &SelectRow<V>| {
        let start = end;
        end += wrapped_height(&[Line::from(row_text(item))], width - indent).max(1);
        RowLines {
            lead: start,
            start,
            end: start + 1,
            tail: end,
        }
    };
    rows.iter().map(to_lines).collect()
}

/// `{marker}{number}. {label}: {detail}`, over the band if it is highlighted.
fn row_lines<V: Clone>(
    state: &SelectState<V>,
    row: usize,
    width: u16,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let settings = &state.list.settings;
    let rows = &state.select.rows;
    let is_highlighted = state.highlighted_row() == Some(row);
    let start = row_start_spans(settings, row, rows.len(), is_highlighted, theme);
    let start_width = row_start_width(settings, rows.len());
    wrap_row(&start, start_width, &rows[row], width)
        .into_iter()
        .map(|line| finish_row(line, is_highlighted, width, theme))
        .collect()
}

/// An answer after `start`, its later rows below the start of its text.
fn wrap_row<V>(
    start: &[Span<'static>],
    start_width: usize,
    item: &SelectRow<V>,
    width: u16,
) -> Vec<Line<'static>> {
    let indent = indent_for(start_width, width);
    let blank = [Span::raw(" ".repeat(usize::from(indent)))];
    wrap_line(&Line::from(row_text(item)), width - indent)
        .into_iter()
        .enumerate()
        .map(|(row, line)| {
            let before = if row == 0 { start } else { &blank };
            before.iter().cloned().chain(line.spans).collect()
        })
        .collect()
}

/// The cells before the text, with one left for the text.
fn indent_for(start_width: usize, width: u16) -> u16 {
    let room = width.saturating_sub(1);
    u16::try_from(start_width).unwrap_or(u16::MAX).min(room)
}

fn row_text<V>(item: &SelectRow<V>) -> String {
    item.detail.as_ref().map_or_else(
        || item.label.clone(),
        |detail| format!("{}: {detail}", item.label),
    )
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 277 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a selection prompt"
```

### Task 5: The inline filter

**Files:**

- Create: `src/pick/filter.rs`, `src/pick/filter/tests.rs`, both in
  `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/pick/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
mod core;
```

with:

```rust
mod core;
pub mod filter;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use clap_menu::{ClapSubcommand, clap_leaf_paths, clap_subcommands};
```

with:

```rust
pub use clap_menu::{ClapSubcommand, clap_leaf_paths, clap_subcommands};
pub use filter::{FilterOutcome, FilterState};
```

Create `crates/avandar-tui-widgets/src/pick/filter/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect};

use super::{FilterOutcome, FilterState};
use crate::command::motion::Motion;
use crate::draw::count_cells;
use crate::style::theme::{Palette, Role, Theme};

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn hold(code: KeyCode) -> KeyEvent {
    KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Repeat)
}

fn ctrl(character: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
}

fn create_typing(query: &str) -> FilterState {
    let mut filter = FilterState::new();
    filter.start();
    let _ = filter.handle_paste(query);
    filter
}

#[test]
fn it_reads_keys_only_while_typing() {
    let mut filter = FilterState::new();
    let t = press(KeyCode::Char('t'));
    assert_eq!(filter.handle_key(&t), FilterOutcome::Ignored);
    assert_eq!(filter.handle_paste("tea"), FilterOutcome::Ignored);
    filter.start();
    assert_eq!(filter.handle_key(&t), FilterOutcome::Edited);
    assert_eq!(filter.handle_paste("ea"), FilterOutcome::Edited);
    assert_eq!((filter.query(), filter.is_typing()), ("tea", true));

    let enter = press(KeyCode::Enter);
    assert_eq!(filter.handle_key(&enter), FilterOutcome::Kept);
    assert_eq!((filter.query(), filter.is_typing()), ("tea", false));
    assert_eq!(filter.handle_key(&enter), FilterOutcome::Ignored);
    filter.start();
    assert_eq!(filter.query(), "tea");
    filter.clear();
    assert_eq!((filter.query(), filter.is_typing()), ("", false));
}

#[test]
fn esc_and_ctrl_c_drop_the_query() {
    for key in [press(KeyCode::Esc), ctrl('c')] {
        let mut filter = create_typing("tea");
        assert_eq!(filter.handle_key(&key), FilterOutcome::Dropped);
        assert_eq!((filter.query(), filter.is_typing()), ("", false));
        let mut filter = create_typing("tea");
        let held = KeyEvent::new_with_kind(key.code, key.modifiers, KeyEventKind::Repeat);
        assert_eq!(filter.handle_key(&held), FilterOutcome::Consumed);
        assert_eq!(filter.query(), "tea");
    }
}

#[test]
fn backspace_leaves_an_empty_field_when_it_is_pressed_again() {
    let mut filter = create_typing("t");
    let backspace = hold(KeyCode::Backspace);
    assert_eq!(filter.handle_key(&backspace), FilterOutcome::Edited);
    assert_eq!(filter.handle_key(&backspace), FilterOutcome::Consumed);
    assert!(filter.is_typing());
    let backspace = press(KeyCode::Backspace);
    assert_eq!(filter.handle_key(&backspace), FilterOutcome::Dropped);
    assert!(!filter.is_typing());
}

#[test]
fn keys_of_the_list_move_and_edit_nothing() {
    let mut filter = create_typing("tea");
    let moves = [
        (press(KeyCode::Up), Motion::Up(1)),
        (hold(KeyCode::Down), Motion::Down(1)),
        (press(KeyCode::PageDown), Motion::PageDown(1)),
        (press(KeyCode::Home), Motion::Start),
        (press(KeyCode::End), Motion::End),
        (ctrl('k'), Motion::Up(1)),
    ];
    for (key, motion) in moves {
        assert_eq!(filter.handle_key(&key), FilterOutcome::Moved(motion));
    }
    assert_eq!(filter.query(), "tea");
}

#[test]
fn chords_edit_or_are_the_apps() {
    let mut filter = create_typing("green tea");
    assert_eq!(filter.handle_key(&ctrl('w')), FilterOutcome::Edited);
    assert_eq!(filter.query(), "green ");
    assert_eq!(filter.handle_key(&ctrl('r')), FilterOutcome::Ignored);
    let left = press(KeyCode::Left);
    assert_eq!(filter.handle_key(&left), FilterOutcome::Consumed);
    let held = hold(KeyCode::Enter);
    assert_eq!(filter.handle_key(&held), FilterOutcome::Consumed);
    let mut release = press(KeyCode::Char('x'));
    release.kind = KeyEventKind::Release;
    assert_eq!(filter.handle_key(&release), FilterOutcome::Ignored);
    assert!(filter.is_typing());
}

#[test]
fn the_row_keeps_the_cursor_in_sight() {
    let theme = Theme::from_palette(Palette::Dark);
    let filter = create_typing("oolong tea");
    let line = filter.to_line("/ ", 20, &theme);
    assert_eq!(line.to_string(), "/ oolong tea");
    assert_eq!(line.spans[0].style, theme.style(Role::Accent));
    let area = Rect::new(3, 5, 20, 1);
    let position = filter.cursor_position("/ ", area);
    assert_eq!(position, Some(Position::new(15, 5)));

    assert_eq!(filter.to_line("/ ", 6, &theme).to_string(), "/ tea");
    let area = Rect::new(3, 5, 6, 1);
    let position = filter.cursor_position("/ ", area);
    assert_eq!(position, Some(Position::new(8, 5)));
}

#[test]
fn there_is_no_cursor_without_a_cell_or_without_typing() {
    let mut filter = create_typing("tea");
    for area in [Rect::new(0, 0, 2, 1), Rect::new(0, 0, 9, 0)] {
        assert_eq!(filter.cursor_position("/ ", area), None);
    }
    let _ = filter.handle_key(&press(KeyCode::Enter));
    assert_eq!(filter.cursor_position("/ ", Rect::new(0, 0, 9, 1)), None);
    let theme = Theme::from_palette(Palette::Dark);
    assert_eq!(filter.to_line("/ ", 9, &theme).to_string(), "/ tea");
    for width in 0..3 {
        let line = filter.to_line("find: ", width, &theme);
        assert!(count_cells(&line.spans) <= usize::from(width));
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `filter` ``.

- [ ] **Step 3: Write the filter**

A held Backspace deletes the query and stops there. Only a fresh press leaves an
empty field.

Create `crates/avandar-tui-widgets/src/pick/filter.rs`:

```rust
//! A filter field for a list the app draws itself.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::core::find_first_press;
use crate::command::keys::is_press;
use crate::command::motion::{KeyChord, Motion, MotionTable};
use crate::input::{LineEditor, LineOutcome};
use crate::style::fit::truncate_line;
use crate::style::theme::{Role, Theme};
use crate::style::width::{cell_width, text_to_portable};

#[cfg(test)]
mod tests;

const DROPPING_KEYS: [KeyChord; 2] = [KeyChord::plain(KeyCode::Esc), KeyChord::ctrl('c')];
const BACKSPACE: KeyChord = KeyChord::plain(KeyCode::Backspace);
const HOME: KeyChord = KeyChord::plain(KeyCode::Home);
const END: KeyChord = KeyChord::plain(KeyCode::End);

/// A filter field for a list the app draws itself.
///
/// It reads keys only between [`start`](Self::start) and the key that ends
/// typing. Matching is the app's, with
/// [`has_every_word`](crate::command::has_every_word) or a rule of its own.
#[derive(Clone, Default)]
pub struct FilterState {
    field: LineEditor,
    is_typing: bool,
}

/// What a key or a paste did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOutcome {
    /// Not typing, or a chord for the app.
    Ignored,
    /// The field took it, and the query is the same.
    Consumed,
    /// The query changed.
    Edited,
    /// A key that moves in the list while the query stays open.
    Moved(Motion),
    /// Enter: the query stays, typing ends.
    Kept,
    /// Esc, Ctrl+C, or Backspace in an empty field: no query, typing ends.
    Dropped,
}

impl FilterState {
    /// No query, not typing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Begin typing, with the query as it is.
    pub const fn start(&mut self) {
        self.is_typing = true;
    }

    /// No query, not typing.
    pub fn clear(&mut self) {
        self.field.clear();
        self.is_typing = false;
    }

    /// Whether keys go to the field.
    #[must_use]
    pub const fn is_typing(&self) -> bool {
        self.is_typing
    }

    /// What was typed.
    #[must_use]
    pub fn query(&self) -> &str {
        self.field.text()
    }

    /// Reads one key. Keys that move in the list come first, so Home and End
    /// are the list's.
    pub fn handle_key(&mut self, key: &KeyEvent) -> FilterOutcome {
        if !self.is_typing || key.kind == KeyEventKind::Release {
            return FilterOutcome::Ignored;
        }
        match find_first_press(key, &DROPPING_KEYS) {
            Some(true) => return self.drop_query(),
            Some(false) => return FilterOutcome::Consumed,
            None => {}
        }
        if BACKSPACE.matches(key) && self.query().is_empty() {
            // Held, it empties the field and stays in it.
            return if is_press(key) {
                self.drop_query()
            } else {
                FilterOutcome::Consumed
            };
        }
        let keys = MotionTable::typing().with_bindings([(HOME, Motion::Start), (END, Motion::End)]);
        if keys.is_repeat_to_drop(key) {
            return FilterOutcome::Consumed;
        }
        match keys.motion_for(key) {
            Some(Motion::Open) => {
                self.is_typing = false;
                FilterOutcome::Kept
            }
            Some(motion) => FilterOutcome::Moved(*motion),
            None => to_filter_outcome(self.field.handle_key(key)),
        }
    }

    /// Pastes into the field while typing.
    pub fn handle_paste(&mut self, text: &str) -> FilterOutcome {
        if self.is_typing {
            to_filter_outcome(self.field.handle_paste(text))
        } else {
            FilterOutcome::Ignored
        }
    }

    /// `prefix` and the query on one row.
    #[must_use]
    pub fn to_line(&self, prefix: &str, width: u16, theme: &Theme) -> Line<'static> {
        let query = self
            .field
            .view(width.saturating_sub(prefix_width(prefix)), None);
        let line = Line::from(vec![
            Span::styled(prefix, theme.style(Role::Accent)),
            Span::raw(query.text),
        ]);
        truncate_line(&line, usize::from(width))
    }

    /// The cell for the terminal's cursor when [`to_line`](Self::to_line) is
    /// drawn at the top of `area`. `None` while nothing is being typed, and
    /// when the field has no cell there.
    #[must_use]
    pub fn cursor_position(&self, prefix: &str, area: Rect) -> Option<Position> {
        let start = prefix_width(prefix);
        let width = area.width.checked_sub(start)?;
        if !self.is_typing || width == 0 || area.height == 0 {
            return None;
        }
        let column = self.field.view(width, None).cursor_column;
        Some(Position::new(area.x + start + column, area.y))
    }

    /// A query that is kept, as if it had been typed.
    pub(super) fn from_kept(query: &str) -> Self {
        Self {
            field: LineEditor::from_text(query),
            is_typing: false,
        }
    }

    /// The cells the whole query takes, and one for the cursor after it.
    pub(super) fn wanted_width(&self) -> usize {
        cell_width(&text_to_portable(self.query())) + 1
    }

    fn drop_query(&mut self) -> FilterOutcome {
        self.clear();
        FilterOutcome::Dropped
    }
}

/// Counts, never the query.
impl Debug for FilterState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FilterState")
            .field("num_query_clusters", &self.query().graphemes(true).count())
            .field("is_typing", &self.is_typing)
            .finish_non_exhaustive()
    }
}

fn prefix_width(prefix: &str) -> u16 {
    u16::try_from(cell_width(&text_to_portable(prefix))).unwrap_or(u16::MAX)
}

const fn to_filter_outcome(outcome: LineOutcome) -> FilterOutcome {
    match outcome {
        LineOutcome::Ignored => FilterOutcome::Ignored,
        LineOutcome::Consumed => FilterOutcome::Consumed,
        LineOutcome::Edited => FilterOutcome::Edited,
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 284 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add an inline filter"
```

### Task 6: A listing that prints itself

**Files:**

- Create: `src/pick/listing.rs`, `src/pick/listing/words.rs`,
  `src/pick/listing/body.rs`, `src/pick/listing/table.rs`,
  `src/pick/listing/title.rs`, `src/pick/listing/view.rs`,
  `src/pick/listing/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/pick/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub mod filter;
```

with:

```rust
pub mod filter;
pub mod listing;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use filter::{FilterOutcome, FilterState};
```

with:

```rust
pub use filter::{FilterOutcome, FilterState};
pub use listing::{Listing, ListingAnswer, ListingColumn, ListingGroup, ListingRow, ListingWords};
```

Create `crates/avandar-tui-widgets/src/pick/listing/tests.rs`:

```rust
use ratatui::text::Line;

use super::{Listing, ListingColumn, ListingGroup, ListingRow};
use crate::draw::count_cells;
use crate::style::theme::{Paint, Palette, Role, Theme};
use crate::style::width::WidthLimit;

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn create_columns() -> Vec<ListingColumn> {
    let to_column = |(header, role): (&str, Role)| ListingColumn {
        header: header.to_owned(),
        paint: Paint::Role(role),
    };
    let columns = [
        ("name", Role::Accent),
        ("kind", Role::Muted),
        ("notes", Role::Value),
    ];
    columns.map(to_column).into()
}

pub fn create_row(key: u8, group: &str, cells: [&str; 3]) -> ListingRow<u8> {
    let mut row = ListingRow::new(key, cells.map(str::to_owned).into());
    row.group = Some(ListingGroup {
        label: group.to_owned(),
        paint: Paint::Role(Role::Heading),
    });
    row
}

/// Four drinks in two groups that take turns.
pub fn create_listing() -> Listing<u8> {
    let mut mint = create_row(12, "Hot", ["mint", "tea", "fresh"]);
    mint.note = Some("from the garden".to_owned());
    let rows = vec![
        create_row(10, "Hot", ["oolong", "tea", "second steep"]),
        create_row(11, "Cold", ["lemonade", "juice", ""]),
        mint,
        create_row(13, "Cold", ["cold brew", "coffee", "over ice"]),
    ];
    Listing::new("Drinks", create_columns(), rows)
}

fn to_texts(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(ToString::to_string).collect()
}

fn print(listing: &Listing<u8>) -> Vec<String> {
    to_texts(&listing.to_lines(WidthLimit::Natural, &PLAIN))
}

#[test]
fn a_pipe_gets_every_group_at_full_width() {
    let expected = [
        "Drinks 4 rows",
        "",
        "  name       kind    notes",
        "Hot",
        "  oolong     tea     second steep",
        "  mint       tea     fresh",
        "    from the garden",
        "",
        "Cold",
        "  lemonade   juice   ",
        "  cold brew  coffee  over ice",
    ];
    assert_eq!(print(&create_listing()), expected);
}

#[test]
fn a_pipe_gets_the_apps_text_byte_for_byte() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let mut listing = create_listing();
    listing.rows.truncate(1);
    listing.words = listing.words.with_one("drink");
    listing.rows[0].cells = vec![
        format!("e\u{301} {family}"),
        "a\tb".to_owned(),
        "\u{200B}".to_owned(),
    ];
    let lines = print(&listing);
    assert_eq!(lines[0], "Drinks 1 drink");
    assert!(lines[4].contains(&format!("e\u{301} {family}")));
    assert!(lines[4].contains("a\tb"));
    assert!(lines[4].ends_with("  \u{200B}"));
}

#[test]
fn a_query_leaves_rows_that_hold_every_word() {
    let mut listing = create_listing();
    listing.query = "TEA hot".to_owned();
    assert_eq!(listing.matching_rows(), [0, 2]);
    listing.query = "garden".to_owned();
    assert_eq!(listing.matching_rows(), [2]);
    assert_eq!(print(&listing)[0], "Drinks filter: garden   1 of 4");
    // The key is not searched.
    listing.query = "13".to_owned();
    assert_eq!(listing.matching_rows(), Vec::<usize>::new());
    let expected = [
        "Drinks filter: 13   0 of 4",
        "",
        "  name  kind  notes",
        "  nothing matches `13`",
    ];
    assert_eq!(print(&listing), expected);
}

#[test]
fn a_listing_without_rows_is_its_words_for_that() {
    let mut listing = Listing::<u8>::new("Drinks", create_columns(), Vec::new());
    assert_eq!(print(&listing), ["nothing here"]);
    listing.words = listing.words.with_empty("no drinks");
    assert_eq!(print(&listing), ["no drinks"]);
}

#[test]
fn a_narrow_width_is_shared_between_the_columns() {
    let lines = create_listing().to_lines(WidthLimit::Cells(22), &PLAIN);
    let expected = [
        "Drinks 4 rows",
        "",
        "  name   kind   notes",
        "Hot",
        "  oolo…  tea    secon…",
        "  mint   tea    fresh",
        "    from the garden",
        "",
        "Cold",
        "  lemo…  juice  ",
        "  cold…  coff…  over …",
    ];
    assert_eq!(to_texts(&lines), expected);
    for width in 0..30 {
        let lines = create_listing().to_lines(WidthLimit::Cells(width), &PLAIN);
        assert_eq!(lines.is_empty(), width == 0);
        for line in lines {
            assert!(count_cells(&line.spans) <= usize::from(width));
        }
    }
}

#[test]
fn rows_may_have_too_few_cells_too_many_or_no_group() {
    let mut listing = create_listing();
    listing.rows.truncate(1);
    let short = ListingRow::new(1, vec!["water".to_owned()]);
    let long = ListingRow::new(
        2,
        ["milk", "dairy", "cold", "extra"].map(str::to_owned).into(),
    );
    listing.rows.extend([short, long]);
    let expected = [
        "Hot",
        "  oolong  tea    second steep",
        "",
        "  water          ",
        "  milk    dairy  cold",
    ];
    assert_eq!(print(&listing)[3..], expected);
    let nothing: Listing<u8> = Listing::new("Bare", Vec::new(), listing.rows);
    assert_eq!(print(&nothing)[2..5], ["  ", "Hot", "  "]);
}

#[test]
fn a_row_paints_all_of_its_cells() {
    let theme = Theme::from_palette(Palette::Dark);
    let mut listing = create_listing();
    listing.rows[0].paint = Some(Paint::Role(Role::Warning));
    let lines = listing.to_lines(WidthLimit::Natural, &theme);
    let styles_of = |line: usize| -> Vec<_> {
        let cells = lines[line].iter().skip(1);
        cells.map(|span| span.style).collect()
    };
    assert_eq!(lines[3].style, theme.style(Role::Heading));
    assert_eq!(styles_of(4), [theme.style(Role::Warning); 3]);
    let roles = [Role::Accent, Role::Muted, Role::Value];
    assert_eq!(styles_of(5), roles.map(|role| theme.style(role)));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `listing` ``.

- [ ] **Step 3: Write the listing as data**

A note is on a line of its own below its row, and a blank row parts two groups.
`Body` works out once per change which lines there are, for the screen and for a
pipe.

Create `crates/avandar-tui-widgets/src/pick/listing.rs`:

```rust
//! A list to look through: columns, groups, a search, and a reason on each row
//! that cannot be chosen.
//!
//! [`Listing`] is the data and prints itself, so the same rows go to a screen and
//! to a pipe.

mod body;
mod table;
mod title;
mod view;
mod words;

use std::fmt::{self, Debug, Formatter};

use ratatui::text::Line;
use unicode_segmentation::UnicodeSegmentation;

use crate::command::palette::has_every_word;
use crate::style::theme::{Paint, Theme};
use crate::style::width::WidthLimit;

pub use words::ListingWords;

#[cfg(test)]
mod tests;

/// One column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingColumn {
    /// What the column is called, above it.
    pub header: String,
    /// How its cells look, unless the row says otherwise.
    pub paint: Paint,
}

/// The group a row belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingGroup {
    /// The heading as shown. Rows with equal labels are one group.
    pub label: String,
    /// How the heading looks.
    pub paint: Paint,
}

/// What Enter does on a row.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListingAnswer {
    /// Returns its key.
    Chosen,
    /// Shows this reason and stays.
    Refused(String),
    /// Nothing: there is no more to see.
    Nothing,
}

/// One row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingRow<K> {
    /// What the app knows the row by. Not shown, not searched.
    pub key: K,
    /// One text per column. Missing cells are empty, extra ones are ignored.
    pub cells: Vec<String>,
    /// The heading it is listed under.
    pub group: Option<ListingGroup>,
    /// On a line of its own below the cells. Searched.
    pub note: Option<String>,
    /// For the whole row, instead of each column's.
    pub paint: Option<Paint>,
    /// What Enter does.
    pub answer: ListingAnswer,
}

impl<K> ListingRow<K> {
    /// No group, note or paint, and Enter chooses it.
    pub const fn new(key: K, cells: Vec<String>) -> Self {
        Self {
            key,
            cells,
            group: None,
            note: None,
            paint: None,
            answer: ListingAnswer::Chosen,
        }
    }

    /// Whether the group, the cells and the note hold every word of `query`.
    fn matches(&self, query: &str) -> bool {
        let group = self.group.iter().map(|group| group.label.as_str());
        let cells = self.cells.iter().map(String::as_str);
        let texts: Vec<&str> = group.chain(cells).chain(self.note.as_deref()).collect();
        has_every_word(&texts.join(" "), query)
    }
}

/// A titled table of rows, some of which may be filtered out.
#[derive(Clone, PartialEq, Eq)]
pub struct Listing<K> {
    /// What the rows are, above them.
    pub title: String,
    /// The columns, from the left.
    pub columns: Vec<ListingColumn>,
    /// Every row, whether or not the query keeps it.
    pub rows: Vec<ListingRow<K>>,
    /// A filter to start with. Empty shows every row.
    pub query: String,
    /// The words around the rows.
    pub words: ListingWords,
}

impl<K> Listing<K> {
    /// A listing without a filter, in English.
    pub fn new(
        title: impl Into<String>,
        columns: Vec<ListingColumn>,
        rows: Vec<ListingRow<K>>,
    ) -> Self {
        Self {
            title: title.into(),
            columns,
            rows,
            query: String::new(),
            words: ListingWords::default(),
        }
    }

    /// Positions of the rows that hold every word of the query.
    #[must_use]
    pub fn matching_rows(&self) -> Vec<usize> {
        (0..self.rows.len())
            .filter(|row| self.rows[*row].matches(&self.query))
            .collect()
    }

    /// Title and count, a blank row, the column headers, and the rows under
    /// their groups. No marker and no numbers.
    ///
    /// Without any rows it is the words for that and nothing else.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        view::to_plain_lines(self, width, theme)
    }
}

/// Counts, never the query.
impl<K> Debug for Listing<K> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Listing")
            .field("num_query_clusters", &self.query.graphemes(true).count())
            .field("num_columns", &self.columns.len())
            .field("num_rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-widgets/src/pick/listing/words.rs`:

```rust
//! The words a listing draws.

/// The words a listing draws.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingWords {
    /// What one row is called in the count, `entry` for one. Default: `row`.
    pub one: String,
    /// What several are called, `entries`. Default: `rows`.
    pub many: String,
    /// Between the two counts of a filter. Default: `of`.
    pub of: String,
    /// Before the query of a filter that is kept. Default: `filter:`.
    pub filter: String,
    /// Before the query when nothing matches. Default: `nothing matches`.
    pub no_match: String,
    /// Shown instead of rows when there are none at all. Default: `nothing
    /// here`.
    pub empty: String,
}

impl Default for ListingWords {
    fn default() -> Self {
        Self {
            one: "row".to_owned(),
            many: "rows".to_owned(),
            of: "of".to_owned(),
            filter: "filter:".to_owned(),
            no_match: "nothing matches".to_owned(),
            empty: "nothing here".to_owned(),
        }
    }
}

impl ListingWords {
    /// What one row is called.
    #[must_use]
    pub fn with_one(mut self, one: impl Into<String>) -> Self {
        self.one = one.into();
        self
    }

    /// What several rows are called.
    #[must_use]
    pub fn with_many(mut self, many: impl Into<String>) -> Self {
        self.many = many.into();
        self
    }

    /// What is between the two counts of a filter.
    #[must_use]
    pub fn with_of(mut self, of: impl Into<String>) -> Self {
        self.of = of.into();
        self
    }

    /// What is before the query of a filter that is kept.
    #[must_use]
    pub fn with_filter(mut self, filter: impl Into<String>) -> Self {
        self.filter = filter.into();
        self
    }

    /// What is before the query when nothing matches.
    #[must_use]
    pub fn with_no_match(mut self, no_match: impl Into<String>) -> Self {
        self.no_match = no_match.into();
        self
    }

    /// What is shown when there are no rows at all.
    #[must_use]
    pub fn with_empty(mut self, empty: impl Into<String>) -> Self {
        self.empty = empty.into();
        self
    }

    /// `1 entry`, or `12 entries`.
    pub(super) fn count(&self, num_rows: usize) -> String {
        let name = if num_rows == 1 { &self.one } else { &self.many };
        format!("{num_rows} {name}")
    }

    /// `3 of 12`.
    pub(super) fn share(&self, num_shown: usize, num_rows: usize) -> String {
        format!("{num_shown} {} {num_rows}", self.of)
    }
}
```

Create `crates/avandar-tui-widgets/src/pick/listing/body.rs`:

```rust
//! The rows of a listing in the order they are shown, and the lines they take.

use std::collections::HashMap;

use super::Listing;
use crate::pick::core::RowLines;
use crate::style::width::{cell_width, text_to_portable};

/// One line below the column headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyLine {
    /// Between two groups.
    Blank,
    /// The heading of the group this row is in.
    Heading(usize),
    /// The cells of a row.
    Cells(usize),
    /// The note of a row.
    Note(usize),
}

/// What the query leaves of a listing, worked out once per change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    /// Positions in the app's rows, in the order they are shown.
    pub order: Vec<usize>,
    pub lines: Vec<BodyLine>,
    /// Where each row of `order` is in `lines`.
    pub row_lines: Vec<RowLines>,
    /// The cells of the widest text in each column, header included, as it is
    /// drawn.
    pub column_widths: Vec<usize>,
}

impl Body {
    /// The body of what `listing` shows on a screen.
    pub fn from_listing<K>(listing: &Listing<K>) -> Self {
        Self::measure(listing, |text| cell_width(&text_to_portable(text)))
    }

    /// The same for text that is written as the app gave it.
    pub fn from_plain_listing<K>(listing: &Listing<K>) -> Self {
        Self::measure(listing, cell_width)
    }

    fn measure<K>(listing: &Listing<K>, text_width: impl Fn(&str) -> usize) -> Self {
        let mut body = Self {
            order: Vec::new(),
            lines: Vec::new(),
            row_lines: Vec::new(),
            column_widths: Vec::new(),
        };
        for group in group_rows(listing) {
            body.add_group(listing, &group);
        }
        let widest = |column: usize| {
            let cells = body.order.iter().filter_map(|row| {
                let cells = &listing.rows[*row].cells;
                cells.get(column).map(|cell| text_width(cell))
            });
            let header = text_width(&listing.columns[column].header);
            cells.fold(header, usize::max)
        };
        body.column_widths = (0..listing.columns.len()).map(widest).collect();
        body
    }

    fn add_group<K>(&mut self, listing: &Listing<K>, group: &[usize]) {
        if !self.lines.is_empty() {
            self.lines.push(BodyLine::Blank);
        }
        let mut lead = self.lines.len();
        if listing.rows[group[0]].group.is_some() {
            self.lines.push(BodyLine::Heading(group[0]));
        }
        for row in group {
            let start = self.lines.len();
            self.lines.push(BodyLine::Cells(*row));
            if listing.rows[*row].note.is_some() {
                self.lines.push(BodyLine::Note(*row));
            }
            self.order.push(*row);
            self.row_lines.push(RowLines {
                lead,
                start,
                end: start + 1,
                tail: self.lines.len(),
            });
            lead = self.lines.len();
        }
    }
}

/// The rows the query keeps by group, in the order of the first row of each.
/// Rows without a group are one group too.
fn group_rows<K>(listing: &Listing<K>) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut known: HashMap<Option<&str>, usize> = HashMap::new();
    for row in listing.matching_rows() {
        let group = listing.rows[row].group.as_ref();
        let label = group.map(|group| group.label.as_str());
        let group = *known.entry(label).or_insert(groups.len());
        if group == groups.len() {
            groups.push(Vec::new());
        }
        groups[group].push(row);
    }
    groups
}
```

Create `crates/avandar-tui-widgets/src/pick/listing/table.rs`:

```rust
//! The columns of a listing at one width.

use ratatui::text::{Line, Span};

use super::Listing;
use super::body::{Body, BodyLine};
use crate::command::motion::ListSettings;
use crate::command::row::{row_start_spans, row_start_width};
use crate::style::fit::{allocate_column_widths, truncate_to_width};
use crate::style::theme::{Role, Theme};
use crate::style::width::{WidthLimit, cell_width};

/// Between columns, and before the first one where there is no marker.
pub const GAP: &str = "  ";

/// The columns of a listing at one width.
pub struct Table<'a, K> {
    listing: &'a Listing<K>,
    theme: &'a Theme,
    /// What a row starts with on a screen. A pipe has no marker and no
    /// numbers.
    settings: Option<&'a ListSettings>,
    column_widths: Vec<usize>,
    /// Whether the app's text is written as it was given.
    is_natural: bool,
}

impl<'a, K> Table<'a, K> {
    /// Shares `width` between the columns of `body`.
    pub fn new(
        listing: &'a Listing<K>,
        body: &Body,
        settings: Option<&'a ListSettings>,
        width: WidthLimit,
        theme: &'a Theme,
    ) -> Self {
        let mut table = Self {
            listing,
            theme,
            settings,
            column_widths: body.column_widths.clone(),
            is_natural: width == WidthLimit::Natural,
        };
        if let WidthLimit::Cells(width) = width {
            let gaps = GAP.len() * listing.columns.len().saturating_sub(1);
            let room = usize::from(width).saturating_sub(table.start_width() + gaps);
            let natural: Vec<u16> = body
                .column_widths
                .iter()
                .map(|width| to_cells(*width))
                .collect();
            let shared = allocate_column_widths(&natural, to_cells(room));
            table.column_widths = shared.into_iter().map(usize::from).collect();
        }
        table
    }

    /// The names of the columns.
    pub fn header_line(&self) -> Line<'static> {
        let heading = self.theme.style(Role::Heading);
        let mut spans = vec![self.blank_start()];
        for (column, item) in self.listing.columns.iter().enumerate() {
            let text = self.column_text(column, &item.header);
            spans.push(Span::styled(text, heading));
        }
        Line::from(spans)
    }

    /// One line of the body.
    pub fn body_line(&self, line: BodyLine, is_highlighted: bool) -> Line<'static> {
        match line {
            BodyLine::Blank => Line::default(),
            BodyLine::Heading(row) => {
                let group = self.listing.rows[row].group.as_ref();
                group.map_or_else(Line::default, |group| {
                    Line::styled(group.label.clone(), group.paint.to_style(self.theme))
                })
            }
            BodyLine::Cells(row) => self.cells_line(row, is_highlighted),
            BodyLine::Note(row) => {
                let note = self.listing.rows[row].note.as_deref().unwrap_or_default();
                let muted = self.theme.style(Role::Muted);
                Line::from(vec![
                    self.blank_start(),
                    Span::styled(format!("{GAP}{note}"), muted),
                ])
            }
        }
    }

    fn cells_line(&self, row: usize, is_highlighted: bool) -> Line<'static> {
        let rows = &self.listing.rows;
        let mut spans = self.settings.map_or_else(
            || vec![self.blank_start()],
            |settings| row_start_spans(settings, row, rows.len(), is_highlighted, self.theme),
        );
        for (column, item) in self.listing.columns.iter().enumerate() {
            let cell = rows[row].cells.get(column).map_or("", String::as_str);
            let paint = rows[row].paint.unwrap_or(item.paint);
            let text = self.column_text(column, cell);
            spans.push(Span::styled(text, paint.to_style(self.theme)));
        }
        Line::from(spans)
    }

    /// `text` cut and padded to its column, with the gap after it. The last
    /// column is never padded: what comes after it is invisible on a screen
    /// and noise in a pipe.
    fn column_text(&self, column: usize, text: &str) -> String {
        let width = self.column_widths[column];
        let text = if self.is_natural {
            text.into()
        } else {
            truncate_to_width(text, width)
        };
        if column + 1 == self.column_widths.len() {
            return text.into_owned();
        }
        let padding = width.saturating_sub(cell_width(&text));
        format!("{text}{}{GAP}", " ".repeat(padding))
    }

    fn blank_start(&self) -> Span<'static> {
        Span::raw(" ".repeat(self.start_width()))
    }

    /// The cells before the first column.
    fn start_width(&self) -> usize {
        self.settings.map_or(GAP.len(), |settings| {
            row_start_width(settings, self.listing.rows.len())
        })
    }
}

fn to_cells(width: usize) -> u16 {
    u16::try_from(width).unwrap_or(u16::MAX)
}
```

Create `crates/avandar-tui-widgets/src/pick/listing/title.rs`:

```rust
//! The first row of a listing: its title, how many rows there are, and the
//! filter.

use ratatui::text::{Line, Span};

use super::Listing;
use crate::style::theme::{Role, Theme};

/// Between the query and the counts.
const COUNT_GAP: &str = "   ";
/// The title and the count, or a filter that is kept.
pub fn status_line<K>(listing: &Listing<K>, num_shown: usize, theme: &Theme) -> Line<'static> {
    let words = &listing.words;
    let num_rows = listing.rows.len();
    let status = if listing.query.is_empty() {
        words.count(num_rows)
    } else {
        let share = words.share(num_shown, num_rows);
        format!("{} {}{COUNT_GAP}{share}", words.filter, listing.query)
    };
    Line::from(vec![
        title_span(listing, theme),
        Span::styled(status, theme.style(Role::Muted)),
    ])
}

fn title_span<K>(listing: &Listing<K>, theme: &Theme) -> Span<'static> {
    Span::styled(title_text(listing), theme.style(Role::Heading))
}

fn title_text<K>(listing: &Listing<K>) -> String {
    format!("{} ", listing.title)
}
```

Create `crates/avandar-tui-widgets/src/pick/listing/view.rs`:

```rust
//! The rows of a listing, for a screen and for a pipe.

use ratatui::text::Line;

use super::Listing;
use super::body::Body;
use super::table::{GAP, Table};
use super::title;
use crate::style::fit::truncate_line;
use crate::style::theme::{Role, Theme};
use crate::style::width::WidthLimit;

/// Title and count, a blank row, the headers and the rows, or the words for no
/// rows at all.
pub fn to_plain_lines<K>(
    listing: &Listing<K>,
    width: WidthLimit,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let lines = natural_lines(listing, width, theme);
    match width {
        WidthLimit::Natural => lines,
        WidthLimit::Cells(0) => Vec::new(),
        WidthLimit::Cells(width) => {
            let cut = |line: &Line<'_>| truncate_line(line, usize::from(width));
            lines.iter().map(cut).collect()
        }
    }
}

/// The same with nothing cut but the cells.
fn natural_lines<K>(listing: &Listing<K>, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
    if listing.rows.is_empty() {
        let empty = listing.words.empty.clone();
        return vec![Line::styled(empty, theme.style(Role::Muted))];
    }
    let body = match width {
        WidthLimit::Natural => Body::from_plain_listing(listing),
        WidthLimit::Cells(_) => Body::from_listing(listing),
    };
    let table = Table::new(listing, &body, None, width, theme);
    let title = title::status_line(listing, body.order.len(), theme);
    let mut lines = vec![title, Line::default(), table.header_line()];
    lines.extend(body.lines.iter().map(|line| table.body_line(*line, false)));
    if body.lines.is_empty() {
        lines.push(nothing_line(listing, theme));
    }
    lines
}

/// Instead of rows: that nothing matches, or that there is nothing.
fn nothing_line<K>(listing: &Listing<K>, theme: &Theme) -> Line<'static> {
    let words = &listing.words;
    if listing.rows.is_empty() {
        let empty = format!("{GAP}{}", words.empty);
        return Line::styled(empty, theme.style(Role::Muted));
    }
    let no_match = format!("{GAP}{} `{}`", words.no_match, listing.query);
    Line::styled(no_match, theme.style(Role::Warning))
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 291 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a listing that prints itself"
```

### Task 7: Looking through a listing

**Files:**

- Create: `src/pick/listing/state.rs`, `src/pick/listing/state/tests.rs`, both
  in `crates/avandar-tui-widgets/`
- Modify: `src/pick/mod.rs`, `src/pick/listing.rs`,
  `src/pick/listing/title.rs`, `src/pick/listing/view.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use listing::{Listing, ListingAnswer, ListingColumn, ListingGroup, ListingRow, ListingWords};
```

with:

```rust
pub use listing::{
    Listing, ListingAnswer, ListingColumn, ListingGroup, ListingOutcome, ListingRow, ListingState,
    ListingWords,
};
```

Create `crates/avandar-tui-widgets/src/pick/listing/state/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};

use super::super::tests::{create_listing, create_row};
use super::super::{ListingAnswer, ListingOutcome, ListingState};
use crate::command::motion::Motion;
use crate::style::theme::{Palette, Role, Theme};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);
const TALL: Size = Size::new(40, 14);

fn create_state() -> ListingState<u8> {
    ListingState::new(create_listing())
}

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(state: &mut ListingState<u8>, text: &str) {
    for character in text.chars() {
        let outcome = state.handle_key(&press(KeyCode::Char(character)));
        assert_eq!(outcome, ListingOutcome::Consumed);
    }
}

fn draw(state: &ListingState<u8>, size: Size) -> Vec<String> {
    let lines = state.to_lines(size, &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn a_screen_has_a_marker_and_numbers() {
    let expected = [
        "Drinks 4 rows",
        "",
        "     name       kind    notes",
        "Hot",
        "› 1. oolong     tea     second steep    ",
        "  3. mint       tea     fresh",
        "       from the garden",
        "",
        "Cold",
        "  2. lemonade   juice   ",
        "  4. cold brew  coffee  over ice",
        "",
        "",
        "",
    ];
    assert_eq!(draw(&create_state(), TALL), expected);
}

#[test]
fn a_heading_shows_above_the_first_row_of_its_group() {
    let mut state = create_state();
    let size = Size::new(24, 4);
    state.record_size(size);
    assert_eq!(state.page_rows(), 1);
    assert_eq!(draw(&state, size)[3], "› 1. oolo…  tea    seco…");
    let size = Size::new(24, 5);
    let rows = ["Hot", "› 1. oolo…  tea    seco…"];
    assert_eq!(draw(&state, size)[3..], rows);
    assert_eq!(state.scroll_by(2), 2);
    let rows = ["Cold", "› 2. lemo…  juice       "];
    assert_eq!(draw(&state, size)[3..], rows);
    // Rows move by position on the screen, and are known by the app's.
    assert_eq!(state.highlighted_row(), Some(1));
    assert_eq!(state.highlighted_key(), Some(&11));
}

#[test]
fn a_small_size_keeps_the_row_then_the_title_then_the_hint() {
    let settings = ListingState::<u8>::default_settings().with_hint("/ searches");
    let state = create_state().with_settings(settings);
    assert_eq!(draw(&state, Size::new(0, 1)), [""]);
    let first_column = |height| -> Vec<String> {
        let rows = draw(&state, Size::new(30, height));
        rows.iter()
            .map(|row| row.chars().take(6).collect())
            .collect()
    };
    assert_eq!(first_column(1), ["› 1. o"]);
    assert_eq!(first_column(2), ["Drinks", "› 1. o"]);
    assert_eq!(first_column(3), ["Drinks", "› 1. o", "/ sear"]);
    assert_eq!(first_column(4), ["Drinks", "     n", "› 1. o", "/ sear"]);
    let rows = ["Drinks", "", "     n", "› 1. o", "/ sear"];
    assert_eq!(first_column(5), rows);
}

#[test]
fn typing_filters_and_enter_keeps_the_filter() {
    let mut state = create_state();
    assert!(state.highlight_row(3));
    type_text(&mut state, "/te");
    assert!(state.is_searching());
    assert_eq!((state.query(), state.highlighted_row()), ("te", Some(0)));
    assert_eq!(draw(&state, TALL)[0], "Drinks /te   2 of 4");
    // Letters that move elsewhere are text here, and arrows still move.
    type_text(&mut state, "a");
    let _ = state.handle_key(&press(KeyCode::Down));
    assert_eq!(state.highlighted_row(), Some(2));
    let enter = press(KeyCode::Enter);
    assert_eq!(state.handle_key(&enter), ListingOutcome::Consumed);
    assert!(!state.is_searching());
    assert_eq!(state.highlighted_row(), Some(2));
    assert_eq!(draw(&state, TALL)[0], "Drinks filter: tea   2 of 4");
    assert_eq!(state.listing().query, "tea");
    assert_eq!(state.handle_key(&enter), ListingOutcome::Chosen(12));
}

#[test]
fn esc_drops_the_filter_first_and_leaves_then() {
    let mut state = create_state();
    let esc = press(KeyCode::Esc);
    type_text(&mut state, "/tea");
    assert_eq!(state.handle_key(&esc), ListingOutcome::Consumed);
    assert_eq!((state.query(), state.is_searching()), ("", false));

    type_text(&mut state, "/tea");
    let _ = state.handle_key(&press(KeyCode::Enter));
    let mut held = esc;
    held.kind = KeyEventKind::Repeat;
    assert_eq!(state.handle_key(&held), ListingOutcome::Consumed);
    assert_eq!(state.query(), "tea");
    assert_eq!(state.handle_key(&esc), ListingOutcome::Consumed);
    assert_eq!(state.query(), "");
    assert_eq!(state.handle_key(&esc), ListingOutcome::Cancelled);
}

#[test]
fn backspace_edits_and_leaves_an_empty_search() {
    let mut state = create_state();
    let backspace = press(KeyCode::Backspace);
    type_text(&mut state, "/t");
    assert_eq!(state.handle_key(&backspace), ListingOutcome::Consumed);
    assert!(state.is_searching());
    assert_eq!(state.handle_key(&backspace), ListingOutcome::Consumed);
    assert!(!state.is_searching());
    assert_eq!(state.handle_key(&backspace), ListingOutcome::Cancelled);
}

#[test]
fn q_leaves_and_u_pages_up_while_nothing_is_typed() {
    let mut state = create_state();
    state.scroll_to_end();
    let u = press(KeyCode::Char('u'));
    assert_eq!(state.handle_key(&u), ListingOutcome::Consumed);
    assert_eq!(state.highlighted_row(), Some(0));
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for key in [press(KeyCode::Char('q')), press(KeyCode::Left), ctrl_c] {
        assert_eq!(state.handle_key(&key), ListingOutcome::Cancelled);
    }
    let tab = press(KeyCode::Tab);
    assert_eq!(state.handle_key(&tab), ListingOutcome::Ignored);
    type_text(&mut state, "/qu");
    assert_eq!(state.query(), "qu");
    assert_eq!(state.handle_key(&ctrl_c), ListingOutcome::Consumed);
    assert_eq!((state.query(), state.is_searching()), ("", false));
}

#[test]
fn a_refused_row_says_why_until_the_next_key() {
    let mut listing = create_listing();
    listing.rows[0].answer = ListingAnswer::Refused("sold out".to_owned());
    listing.rows[2].answer = ListingAnswer::Nothing;
    let mut state = ListingState::new(listing);
    let last_row = |state: &ListingState<u8>| {
        let lines = state.to_lines(TALL, &Theme::from_palette(Palette::Dark));
        let last = lines.last().expect("there are rows").clone();
        (last.to_string(), last.style)
    };
    let warning = Theme::from_palette(Palette::Dark).style(Role::Warning);
    let enter = press(KeyCode::Enter);
    assert_eq!(state.handle_key(&enter), ListingOutcome::Consumed);
    assert_eq!(last_row(&state), ("sold out".to_owned(), warning));
    let mut held = enter;
    held.kind = KeyEventKind::Repeat;
    assert_eq!(state.handle_key(&held), ListingOutcome::Consumed);
    assert_eq!(last_row(&state).0, "sold out");
    let _ = state.handle_key(&press(KeyCode::Down));
    assert_eq!(last_row(&state).0, "");
    assert_eq!(state.handle_key(&enter), ListingOutcome::Consumed);
    assert_eq!(last_row(&state).0, "");
    state.refuse("not today");
    assert_eq!(last_row(&state).0, "not today");
    type_text(&mut state, "/");
    assert_eq!(last_row(&state).0, "");
}

#[test]
fn replaced_rows_keep_the_highlight_on_its_key_and_the_filter() {
    let mut state = create_state();
    type_text(&mut state, "/tea");
    let _ = state.handle_key(&press(KeyCode::Enter));
    assert!(state.highlight_row(2));
    let green = create_row(9, "Hot", ["green", "tea", ""]);
    let mut rows = create_listing().rows;
    rows.insert(0, green.clone());
    state.replace_rows(rows.clone());
    assert_eq!((state.query(), state.highlighted_key()), ("tea", Some(&12)));
    // The row is gone: the same position, as far as there is one.
    rows.retain(|row| row.key != 12);
    state.replace_rows(rows);
    assert_eq!(state.highlighted_key(), Some(&10));
    state.replace_rows(vec![green]);
    assert_eq!(state.highlighted_key(), Some(&9));
    state.replace_rows(Vec::new());
    assert_eq!(
        (state.highlighted_key(), state.highlighted_row()),
        (None, None)
    );
    assert_eq!(state.apply(Motion::Open), ListingOutcome::Consumed);
    assert_eq!(draw(&state, TALL)[3], "  nothing here");
}

#[test]
fn a_row_the_filter_hides_cannot_be_highlighted() {
    let mut state = create_state();
    type_text(&mut state, "/juice");
    let _ = state.handle_key(&press(KeyCode::Enter));
    assert!(!state.highlight_row(0));
    let one = press(KeyCode::Char('1'));
    assert_eq!(state.handle_key(&one), ListingOutcome::Consumed);
    assert_eq!(state.highlighted_row(), Some(1));
    assert_eq!(
        draw(&state, TALL)[4],
        "› 2. lemonade  juice                    "
    );
}

#[test]
fn a_listing_starts_with_its_query_kept() {
    let mut listing = create_listing();
    listing.query = "coffee".to_owned();
    let mut state = ListingState::new(listing);
    assert_eq!((state.query(), state.is_searching()), ("coffee", false));
    assert_eq!(state.highlighted_key(), Some(&13));
    let _ = state.handle_paste("ignored");
    assert_eq!(state.query(), "coffee");
    // The search goes on where it was.
    type_text(&mut state, "/");
    assert_eq!(state.handle_paste(" ice"), ListingOutcome::Consumed);
    assert_eq!(state.query(), "coffee ice");
}

#[test]
fn the_cursor_is_after_the_query_at_every_width() {
    let mut state = create_state();
    let area = Rect::new(5, 3, 40, 9);
    assert_eq!(state.cursor_position(area), None);
    type_text(&mut state, "/oolong tea");
    assert_eq!(state.cursor_position(area), Some(Position::new(23, 3)));
    let first_row = |width| draw(&state, Size::new(width, 9))[0].clone();
    assert_eq!(first_row(40), "Drinks /oolong tea   1 of 4");
    // The counts go first, then the title, and the end of the query stays.
    assert_eq!(first_row(20), "Drinks /oolong tea");
    assert_eq!(first_row(17), "Drinks /long tea");
    assert_eq!(first_row(12), "/oolong tea");
    assert_eq!(first_row(6), "/ tea");
    for width in 2..30 {
        let area = Rect { width, ..area };
        let position = state.cursor_position(area).expect("the field has a cell");
        assert!(area.contains(position), "{position} at {width}");
        let row = first_row(width);
        let before = usize::from(position.x - area.x);
        let shown: String = row.chars().take(before).collect();
        assert!(shown.ends_with('a') || width < 3, "{row:?} at {width}");
    }
    assert_eq!(state.cursor_position(Rect { height: 1, ..area }), None);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0432]: unresolved imports
`listing::ListingOutcome`, `listing::ListingState` ``.

- [ ] **Step 3: Write the state**

While someone types, the query keeps its cells longest: the counts leave the row
first, then the title.

In `crates/avandar-tui-widgets/src/pick/listing.rs`, replace:

```rust
//! [`Listing`] is the data and prints itself, so the same rows go to a screen and
//! to a pipe.

mod body;
```

with:

```rust
//! [`Listing`] is the data and prints itself, and [`ListingState`] is someone
//! looking through it, so the same listing goes to a screen and to a pipe.

mod body;
mod state;
```

In `crates/avandar-tui-widgets/src/pick/listing.rs`, replace:

```rust

pub use words::ListingWords;
```

with:

```rust

pub use state::{ListingOutcome, ListingState};
pub use words::ListingWords;
```

In `crates/avandar-tui-widgets/src/pick/listing/title.rs`, replace:

```rust

use ratatui::text::{Line, Span};
```

with:

```rust

use ratatui::layout::{Position, Rect};
use ratatui::text::{Line, Span};
```

In `crates/avandar-tui-widgets/src/pick/listing/title.rs`, replace:

```rust
use crate::style::theme::{Role, Theme};

/// Between the query and the counts.
const COUNT_GAP: &str = "   ";
```

with:

```rust
use crate::pick::filter::FilterState;
use crate::style::theme::{Role, Theme};
use crate::style::width::{cell_width, text_to_portable};

/// Before the query while someone types it.
const SEARCH_PREFIX: &str = "/";
/// Between the query and the counts.
const COUNT_GAP: &str = "   ";
/// The cells a query always gets before the words around it have to go.
const MIN_FIELD_WIDTH: usize = 8;

```

In `crates/avandar-tui-widgets/src/pick/listing/title.rs`, replace:

```rust

fn title_span<K>(listing: &Listing<K>, theme: &Theme) -> Span<'static> {
```

with:

```rust

/// The title, the field and the counts while someone types.
pub fn search_line<K>(
    listing: &Listing<K>,
    search: &FilterState,
    num_shown: usize,
    width: u16,
    theme: &Theme,
) -> Line<'static> {
    let layout = SearchLayout::new(listing, search, num_shown, width);
    let field = search.to_line(SEARCH_PREFIX, layout.field_width, theme);
    let mut spans = Vec::new();
    spans.extend(layout.has_title.then(|| title_span(listing, theme)));
    spans.extend(field.spans);
    if layout.has_counts {
        let counts = counts_text(listing, num_shown);
        spans.push(Span::styled(counts, theme.style(Role::Muted)));
    }
    Line::from(spans)
}

/// The cell for the terminal's cursor while someone types, when the row is at
/// the top of `area`.
pub fn cursor_position<K>(
    listing: &Listing<K>,
    search: &FilterState,
    num_shown: usize,
    area: Rect,
) -> Option<Position> {
    let layout = SearchLayout::new(listing, search, num_shown, area.width);
    let start = area.width - layout.width_after_title;
    let field = Rect {
        x: area.x + start,
        width: layout.field_width,
        ..area
    };
    search.cursor_position(SEARCH_PREFIX, field)
}

/// How the first row is shared while someone types. The field keeps its cells
/// longest, and the counts go before the title.
struct SearchLayout {
    has_title: bool,
    has_counts: bool,
    /// The cells from the start of the field to the end of the row.
    width_after_title: u16,
    /// The field with its prefix.
    field_width: u16,
}

impl SearchLayout {
    fn new<K>(listing: &Listing<K>, search: &FilterState, num_shown: usize, width: u16) -> Self {
        let prefix = SEARCH_PREFIX.len();
        let wanted = prefix + search.wanted_width();
        let needed = to_cells(wanted.min(prefix + MIN_FIELD_WIDTH));
        let title = to_cells(text_width(&title_text(listing)));
        let counts = to_cells(text_width(&counts_text(listing, num_shown)));
        let has_title = title.saturating_add(needed) <= width;
        let width_after_title = if has_title { width - title } else { width };
        let has_counts = has_title && counts.saturating_add(needed) <= width_after_title;
        let field_width = if has_counts {
            width_after_title - counts
        } else {
            width_after_title
        };
        Self {
            has_title,
            has_counts,
            width_after_title,
            field_width: field_width.min(to_cells(wanted)),
        }
    }
}

fn title_span<K>(listing: &Listing<K>, theme: &Theme) -> Span<'static> {
```

In `crates/avandar-tui-widgets/src/pick/listing/title.rs`, replace:

```rust
    format!("{} ", listing.title)
}
```

with:

```rust
    format!("{} ", listing.title)
}

fn counts_text<K>(listing: &Listing<K>, num_shown: usize) -> String {
    let share = listing.words.share(num_shown, listing.rows.len());
    format!("{COUNT_GAP}{share}")
}

fn text_width(text: &str) -> usize {
    cell_width(&text_to_portable(text))
}

fn to_cells(width: usize) -> u16 {
    u16::try_from(width).unwrap_or(u16::MAX)
}
```

In `crates/avandar-tui-widgets/src/pick/listing/view.rs`, replace:

```rust

use ratatui::text::Line;
```

with:

```rust

use ratatui::layout::Size;
use ratatui::text::Line;
```

In `crates/avandar-tui-widgets/src/pick/listing/view.rs`, replace:

```rust
use super::body::Body;
use super::table::{GAP, Table};
use super::title;
```

with:

```rust
use super::body::{Body, BodyLine};
use super::state::ListingState;
use super::table::{GAP, Table};
use super::title;
use crate::pick::view::{finish_row, last_row, stack_lines};
```

In `crates/avandar-tui-widgets/src/pick/listing/view.rs`, replace:

```rust
use crate::style::width::WidthLimit;
```

with:

```rust
use crate::style::width::WidthLimit;

/// Exactly `size.height` lines, none wider than `size.width`.
pub fn to_lines<K: Clone + PartialEq>(
    state: &ListingState<K>,
    size: Size,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let layout = state.split_rows(size);
    let listing = &state.listing;
    let settings = &state.list.settings;
    let width = WidthLimit::Cells(size.width);
    let table = Table::new(listing, &state.body, Some(settings), width, theme);
    let num_shown = state.body.order.len();
    let title = if state.is_searching() {
        title::search_line(listing, &state.search, num_shown, size.width, theme)
    } else {
        title::status_line(listing, num_shown, theme)
    };
    let mut above = Vec::new();
    above.extend(layout.has_title.then_some(title));
    above.extend(layout.has_blank.then(Line::default));
    above.extend(layout.has_headers.then(|| table.header_line()));

    let lines = &state.body.lines;
    let shown = state.list.lines_shown(layout.num_rows);
    let shown = shown.start.min(lines.len())..shown.end.min(lines.len());
    let highlighted = state.highlighted_row().map(BodyLine::Cells);
    let mut list: Vec<Line<'static>> = lines[shown]
        .iter()
        .map(|line| {
            let is_highlighted = Some(*line) == highlighted;
            let line = table.body_line(*line, is_highlighted);
            finish_row(line, is_highlighted, size.width, theme)
        })
        .collect();
    if lines.is_empty() && layout.num_rows > 0 {
        list.push(nothing_line(listing, theme));
    }
    let bottom = last_row(state.reason.as_deref(), settings.hint.as_deref(), theme);
    let bottom = bottom.filter(|_| layout.has_last_row);
    stack_lines(above, list, layout.num_rows, bottom, size)
}
```

Create `crates/avandar-tui-widgets/src/pick/listing/state.rs`:

```rust
//! Someone looking through a listing.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

use super::body::Body;
use super::{Listing, ListingAnswer, ListingRow, title, view};
use crate::command::keys::is_press;
use crate::command::motion::{KeyChord, ListSettings, Motion, MotionTable};
use crate::draw::LinesWidget;
use crate::pick::core::{ListCore, ListKey, find_first_press, split_height};
use crate::pick::filter::{FilterOutcome, FilterState};
use crate::style::theme::Theme;

const ESCAPE: KeyChord = KeyChord::plain(KeyCode::Esc);
const SEARCH_KEY: KeyChord = KeyChord::character('/');
const PAGE_UP_KEYS: [KeyChord; 2] = [KeyChord::character('u'), KeyChord::character('U')];
const CLOSING_KEYS: [KeyChord; 4] = [
    ESCAPE,
    KeyChord::character('q'),
    KeyChord::character('Q'),
    KeyChord::ctrl('c'),
];

/// A listing someone is looking through.
#[derive(Clone)]
pub struct ListingState<K> {
    /// Its query is always the one of the search field.
    pub(super) listing: Listing<K>,
    pub(super) search: FilterState,
    pub(super) body: Body,
    pub(super) list: ListCore,
    /// Why the last row could not be chosen.
    pub(super) reason: Option<String>,
}

/// What a key, a paste or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListingOutcome<K> {
    /// Nothing the listing has a use for.
    Ignored,
    /// The listing took it. It may need drawing again.
    Consumed,
    /// Enter on a row whose answer is `Chosen`.
    Chosen(K),
    /// `Back`, `q`, Esc with no filter, or Ctrl+C.
    Cancelled,
}

/// The rows of the screen, in the order they are given away.
pub(super) struct ListingLayout {
    pub has_title: bool,
    pub has_last_row: bool,
    pub has_headers: bool,
    pub has_blank: bool,
    pub num_rows: u16,
}

impl<K: Clone + PartialEq> ListingState<K> {
    /// Starts with the listing's query as a kept filter.
    #[must_use]
    pub fn new(listing: Listing<K>) -> Self {
        let body = Body::from_listing(&listing);
        Self {
            search: FilterState::from_kept(&listing.query),
            list: ListCore::new(Self::default_settings(), body.row_lines.clone()),
            body,
            listing,
            reason: None,
        }
    }

    /// One-handed keys, the marker `› `, and numbers.
    #[must_use]
    pub fn default_settings() -> ListSettings {
        ListSettings::new(MotionTable::one_handed()).with_numbers(true)
    }

    /// The listing with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: ListSettings) -> Self {
        self.list.settings = settings;
        self
    }

    /// The rows and the query as they are now.
    #[must_use]
    pub const fn listing(&self) -> &Listing<K> {
        &self.listing
    }

    /// What the rows are filtered by.
    #[must_use]
    pub fn query(&self) -> &str {
        self.search.query()
    }

    /// Whether keys go to the search field.
    #[must_use]
    pub const fn is_searching(&self) -> bool {
        self.search.is_typing()
    }

    /// The key of the highlighted row.
    #[must_use]
    pub fn highlighted_key(&self) -> Option<&K> {
        Some(&self.listing.rows[self.highlighted_row()?].key)
    }

    /// Other rows. The highlight stays on the same key, or on the nearest
    /// position when that row is gone. The filter stays.
    pub fn replace_rows(&mut self, rows: Vec<ListingRow<K>>) {
        let key = self.highlighted_key().cloned();
        self.listing.rows = rows;
        self.body = Body::from_listing(&self.listing);
        self.list.replace_rows(self.body.row_lines.clone());
        let rows = &self.listing.rows;
        let is_same = |row: &usize| Some(&rows[*row].key) == key.as_ref();
        if let Some(position) = self.body.order.iter().position(is_same) {
            self.list.set_position(position);
        }
    }

    /// Show a reason the app found, until the next key.
    pub fn refuse(&mut self, reason: impl Into<String>) {
        self.reason = Some(reason.into());
    }

    /// `None` when the filter keeps no row.
    #[must_use]
    pub fn highlighted_row(&self) -> Option<usize> {
        self.body.order.get(self.list.position()?).copied()
    }

    /// `false` when there is no such row or the filter does not keep it.
    pub fn highlight_row(&mut self, row: usize) -> bool {
        let position = self.body.order.iter().position(|shown| *shown == row);
        position.is_some_and(|position| self.list.set_position(position))
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> ListingOutcome<K> {
        if self.is_searching() {
            let outcome = self.search.handle_key(key);
            return self.finish_search(outcome);
        }
        match self.list.read_key(key) {
            ListKey::Released => ListingOutcome::Ignored,
            ListKey::Held => ListingOutcome::Consumed,
            ListKey::Motion(motion) => self.apply(motion),
            ListKey::Unbound => self.handle_unbound_key(key),
        }
    }

    /// Pastes into the search field while it is open.
    pub fn handle_paste(&mut self, text: &str) -> ListingOutcome<K> {
        let outcome = self.search.handle_paste(text);
        self.finish_search(outcome)
    }

    /// Does what a motion says.
    pub fn apply(&mut self, motion: Motion) -> ListingOutcome<K> {
        self.reason = None;
        match motion {
            Motion::Numbered(number) => {
                if let Some(row) = usize::from(number).checked_sub(1) {
                    self.highlight_row(row);
                }
                ListingOutcome::Consumed
            }
            Motion::Open => self.choose(),
            Motion::Back => ListingOutcome::Cancelled,
            _ if self.list.apply(motion) => ListingOutcome::Consumed,
            _ => ListingOutcome::Ignored,
        }
    }

    /// Moves the highlight, stopping at the ends. Returns how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.list.scroll_by(rows)
    }

    /// Highlights the first row the filter keeps.
    pub const fn scroll_to_start(&mut self) {
        self.list.scroll_to_start();
    }

    /// Highlights the last row the filter keeps.
    pub fn scroll_to_end(&mut self) {
        self.list.scroll_to_end();
    }

    /// The lines there was room for below the column headers at the last draw.
    /// Ten before it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.list.page_rows()
    }

    /// The size of the listing, for an app that draws without a frame. The
    /// widget calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let layout = self.split_rows(size);
        self.list.record_height(layout.num_rows);
    }

    /// The cell for the terminal's cursor when the listing is drawn in `area`.
    /// `None` when the search field is not open.
    #[must_use]
    pub fn cursor_position(&self, area: Rect) -> Option<Position> {
        if !self.is_searching() || !self.split_rows(area.as_size()).has_title {
            return None;
        }
        title::cursor_position(&self.listing, &self.search, self.body.order.len(), area)
    }

    /// The title, the headers and the rows.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        view::to_lines(self, size, theme)
    }

    /// The listing as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            let layout = self.split_rows(area.as_size());
            let list_area = Rect {
                y: area.y + layout.num_above(),
                height: layout.num_rows,
                ..area
            };
            let order = &self.body.order;
            self.list.record_draw(list_area, |position| order[position]);
            self.to_lines(area.as_size(), theme)
        })
    }

    pub(super) fn split_rows(&self, size: Size) -> ListingLayout {
        let has_last_row = self.reason.is_some() || self.list.settings.hint.is_some();
        let ([has_title, has_last_row, has_headers, has_blank], num_rows) =
            split_height(size.height, [true, has_last_row, true, true]);
        ListingLayout {
            has_title,
            has_last_row,
            has_headers,
            has_blank,
            num_rows,
        }
    }

    fn handle_unbound_key(&mut self, key: &KeyEvent) -> ListingOutcome<K> {
        self.reason = None;
        if PAGE_UP_KEYS.iter().any(|chord| chord.matches(key)) {
            return self.apply(Motion::PageUp(1));
        }
        if SEARCH_KEY.matches(key) {
            self.search.start();
            return ListingOutcome::Consumed;
        }
        if ESCAPE.matches(key) && is_press(key) && !self.query().is_empty() {
            self.search.clear();
            self.filter_again();
            return ListingOutcome::Consumed;
        }
        match find_first_press(key, &CLOSING_KEYS) {
            Some(true) => ListingOutcome::Cancelled,
            Some(false) => ListingOutcome::Consumed,
            None => ListingOutcome::Ignored,
        }
    }

    fn finish_search(&mut self, outcome: FilterOutcome) -> ListingOutcome<K> {
        match outcome {
            FilterOutcome::Ignored => return ListingOutcome::Ignored,
            FilterOutcome::Moved(motion) => return self.apply(motion),
            FilterOutcome::Edited | FilterOutcome::Dropped => self.filter_again(),
            FilterOutcome::Consumed | FilterOutcome::Kept => {}
        }
        self.reason = None;
        ListingOutcome::Consumed
    }

    /// Filters by the search field and highlights the first row that is left.
    fn filter_again(&mut self) {
        self.listing.query = self.search.query().to_owned();
        self.body = Body::from_listing(&self.listing);
        self.list.restart_with(self.body.row_lines.clone());
    }

    fn choose(&mut self) -> ListingOutcome<K> {
        let Some(row) = self.highlighted_row() else {
            return ListingOutcome::Consumed;
        };
        let row = &self.listing.rows[row];
        match &row.answer {
            ListingAnswer::Chosen => ListingOutcome::Chosen(row.key.clone()),
            ListingAnswer::Refused(reason) => {
                self.reason = Some(reason.clone());
                ListingOutcome::Consumed
            }
            ListingAnswer::Nothing => ListingOutcome::Consumed,
        }
    }
}

impl ListingLayout {
    /// The rows above the list.
    fn num_above(&self) -> u16 {
        u16::from(self.has_title) + u16::from(self.has_headers) + u16::from(self.has_blank)
    }
}

/// Counts and the highlight, never the query.
impl<K> Debug for ListingState<K> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let highlighted = self
            .list
            .position()
            .map(|position| self.body.order[position]);
        formatter
            .debug_struct("ListingState")
            .field(
                "num_query_clusters",
                &self.search.query().graphemes(true).count(),
            )
            .field("is_searching", &self.search.is_typing())
            .field("num_rows", &self.listing.rows.len())
            .field("num_visible_rows", &self.body.order.len())
            .field("highlighted_row", &highlighted)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 303 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): search and choose in a listing"
```

### Task 8: Rows of different heights

**Files:**

- Create: `src/pick/list.rs`, `src/pick/list/tests.rs`, both in
  `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/pick/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub mod filter;
```

with:

```rust
pub mod filter;
pub mod list;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use filter::{FilterOutcome, FilterState};
```

with:

```rust
pub use filter::{FilterOutcome, FilterState};
pub use list::{BlockItem, BlockListOutcome, BlockListState};
```

Create `crates/avandar-tui-widgets/src/pick/list/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Size;
use ratatui::style::Style;
use ratatui::text::Line;

use super::{BlockItem, BlockListOutcome, BlockListState};
use crate::command::motion::Motion;
use crate::style::theme::{Palette, Role, Theme};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

/// Items of these rows. One that starts with `#` cannot be highlighted.
fn create_items(texts: &[&str]) -> Vec<BlockItem> {
    let to_item = |text: &&str| BlockItem {
        lines: text
            .lines()
            .map(|line| Line::raw(line.to_owned()))
            .collect(),
        is_selectable: !text.starts_with('#'),
    };
    texts.iter().map(to_item).collect()
}

fn create_list(texts: &[&str]) -> BlockListState {
    BlockListState::new(create_items(texts))
}

fn draw(list: &BlockListState, width: u16, height: u16) -> Vec<String> {
    let lines = list.to_lines(Size::new(width, height), &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn the_band_is_under_every_row_of_the_highlighted_item() {
    let theme = Theme::from_palette(Palette::Dark);
    let mut items = create_items(&["one\ntwo", "three"]);
    items[0].lines[1] = Line::styled("two", theme.style(Role::Success));
    let list = BlockListState::new(items);
    let lines = list.to_lines(Size::new(6, 4), &theme);
    let texts: Vec<String> = lines.iter().map(ToString::to_string).collect();
    assert_eq!(texts, ["one   ", "two   ", "three", ""]);
    let band = theme.selected_over(Style::new());
    let green = theme.selected_over(theme.style(Role::Success));
    assert_eq!(lines[0].spans[0].style, band);
    assert_eq!(lines[1].spans[0].style, green);
    assert_eq!(lines[1].spans[1].style, band);
    assert_eq!(lines[2].spans[0].style, Style::new());
}

#[test]
fn a_heading_is_passed_over_and_shown_with_the_item_below_it() {
    let mut list = create_list(&["#A", "one", "two", "#B", "three", "#end"]);
    assert_eq!(list.highlighted_row(), Some(1));
    assert_eq!(draw(&list, 5, 2), ["#A", "one  "]);
    assert_eq!(list.scroll_by(2), 2);
    assert_eq!(list.highlighted_row(), Some(4));
    assert!(!list.highlight_row(3) && !list.highlight_row(9));
    assert_eq!(draw(&list, 5, 3), ["#B", "three", "#end"]);
    assert_eq!(draw(&list, 5, 1), ["three"]);
    assert_eq!(list.num_rows(), 6);
}

#[test]
fn an_item_taller_than_the_list_is_read_to_its_end() {
    let mut list = create_list(&["a", "1\n2\n3\n4", "b"]);
    list.record_size(Size::new(3, 2));
    let mut seen = Vec::new();
    for _ in 0..4 {
        assert_eq!(list.apply(Motion::Down(1)), BlockListOutcome::Consumed);
        list.record_size(Size::new(3, 2));
        seen.push((list.highlighted_row(), list.first_row()));
    }
    let expected = [(Some(1), 1), (Some(1), 2), (Some(1), 3), (Some(2), 4)];
    assert_eq!(seen, expected);
    assert_eq!(draw(&list, 3, 2), ["4", "b  "]);
}

#[test]
fn open_and_numbers_count_items() {
    let mut list = create_list(&["#A", "one\nmore", "two"]);
    let three = KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE);
    assert_eq!(list.handle_key(&three), BlockListOutcome::Consumed);
    assert_eq!(list.apply(Motion::Open), BlockListOutcome::Chosen(2));
    assert_eq!(list.apply(Motion::Numbered(1)), BlockListOutcome::Consumed);
    assert_eq!(list.highlighted_row(), Some(2));
    for motion in [Motion::Back, Motion::Left(1)] {
        assert_eq!(list.apply(motion), BlockListOutcome::Ignored);
    }
    let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    assert_eq!(list.handle_key(&esc), BlockListOutcome::Ignored);
}

#[test]
fn a_marker_and_a_number_are_before_the_first_row() {
    let settings = BlockListState::default_settings()
        .with_marker("> ")
        .with_numbers(true)
        .with_hint("Enter opens");
    let list = create_list(&["#A", "one\nmore", "two"]).with_settings(settings);
    let expected = [
        "     #A",
        "> 2. one   ",
        "     more  ",
        "  3. two",
        "Enter opens",
    ];
    assert_eq!(draw(&list, 11, 5), expected);
}

#[test]
fn a_list_with_nothing_to_highlight_still_draws() {
    let mut list = create_list(&["#A", "#B"]);
    assert_eq!(list.highlighted_row(), None);
    assert_eq!(list.apply(Motion::Open), BlockListOutcome::Consumed);
    assert_eq!(list.scroll_by(1), 0);
    assert_eq!(draw(&list, 4, 3), ["#A", "#B", ""]);
    let empty = BlockListState::default();
    assert_eq!((empty.num_rows(), empty.first_row()), (0, 0));
    assert_eq!(draw(&empty, 4, 1), [""]);
    // An item without rows cannot be seen, so it cannot be highlighted.
    assert_eq!(create_list(&["", "one"]).highlighted_row(), Some(1));
}

#[test]
fn replaced_items_keep_the_position_or_the_nearest_one() {
    let mut list = create_list(&["a", "b", "c", "d"]);
    assert!(list.highlight_row(2));
    list.replace_items(create_items(&["#A", "b", "c", "d"]));
    assert_eq!(list.highlighted_row(), Some(2));
    list.replace_items(create_items(&["#A", "b", "#C", "d"]));
    assert_eq!(list.highlighted_row(), Some(3));
    list.replace_items(create_items(&["#A", "b", "#C"]));
    assert_eq!(list.highlighted_row(), Some(1));
    list.replace_items(Vec::new());
    assert_eq!(list.highlighted_row(), None);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `list` ``.

- [ ] **Step 3: Write the block list**

Create `crates/avandar-tui-widgets/src/pick/list.rs`:

```rust
//! Rows of text that belong together, one group of them highlighted.

use crossterm::event::KeyEvent;
use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use super::core::{ListCore, ListKey, RowLines, split_height};
use super::view::{finish_row, last_row, stack_lines};
use crate::command::motion::{ListSettings, Motion, MotionTable};
use crate::command::row::{row_start_spans, row_start_width};
use crate::draw::LinesWidget;
use crate::style::theme::Theme;

#[cfg(test)]
mod tests;

/// One item: rows of text that belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockItem {
    /// Already wrapped by the app, with
    /// [`wrap_line`](crate::style::wrap::wrap_line) for one. Rows start at the
    /// left edge, and those wider than the list are cut.
    pub lines: Vec<Line<'static>>,
    /// A heading or a separator cannot be highlighted.
    pub is_selectable: bool,
}

/// Items of any height, one of them highlighted.
#[derive(Debug, Clone)]
pub struct BlockListState {
    items: Vec<BlockItem>,
    /// The items that can be highlighted.
    selectable: Vec<usize>,
    list: ListCore,
}

/// What a key or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockListOutcome {
    /// Nothing the list has a use for.
    Ignored,
    /// The list took it. It may need drawing again.
    Consumed,
    /// `Open` on an item.
    Chosen(usize),
}

impl Default for BlockListState {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl BlockListState {
    /// The first item that can be highlighted is.
    #[must_use]
    pub fn new(items: Vec<BlockItem>) -> Self {
        let (selectable, rows) = measure_items(&items);
        Self {
            items,
            selectable,
            list: ListCore::new(Self::default_settings(), rows),
        }
    }

    /// One-handed keys, and no marker: the band shows the item.
    #[must_use]
    pub fn default_settings() -> ListSettings {
        ListSettings::new(MotionTable::one_handed()).with_marker("")
    }

    /// The list with other settings. A marker or a number is before the first
    /// row of an item.
    #[must_use]
    pub fn with_settings(mut self, settings: ListSettings) -> Self {
        self.list.settings = settings;
        self
    }

    /// Other items. The highlight keeps its position as far as they reach: it
    /// stays on the item with the same position, or the nearest one that can
    /// be highlighted.
    pub fn replace_items(&mut self, items: Vec<BlockItem>) {
        let item = self.highlighted_row().unwrap_or(0);
        let (selectable, rows) = measure_items(&items);
        let position = selectable.partition_point(|selectable| *selectable < item);
        self.items = items;
        self.selectable = selectable;
        self.list.replace_rows(rows);
        if self.highlighted_row() != Some(item) {
            self.list
                .set_position(position.min(self.selectable.len().saturating_sub(1)));
        }
    }

    /// Every row of every item, for a scrollbar.
    #[must_use]
    pub fn num_rows(&self) -> usize {
        self.items.iter().map(|item| item.lines.len()).sum()
    }

    /// The first row shown at the last draw.
    #[must_use]
    pub const fn first_row(&self) -> usize {
        self.list.first_line()
    }

    /// The highlighted item. `None` when no item can be.
    #[must_use]
    pub fn highlighted_row(&self) -> Option<usize> {
        self.selectable.get(self.list.position()?).copied()
    }

    /// Highlights an item. `false` when there is no such item or it cannot be
    /// highlighted.
    pub fn highlight_row(&mut self, row: usize) -> bool {
        let position = self.selectable.binary_search(&row);
        position.is_ok_and(|position| self.list.set_position(position))
    }

    /// Reads one key. Leaving the list is the app's.
    pub fn handle_key(&mut self, key: &KeyEvent) -> BlockListOutcome {
        match self.list.read_key(key) {
            ListKey::Released | ListKey::Unbound => BlockListOutcome::Ignored,
            ListKey::Held => BlockListOutcome::Consumed,
            ListKey::Motion(motion) => self.apply(motion),
        }
    }

    /// Does what a motion says. `Numbered` counts items.
    pub fn apply(&mut self, motion: Motion) -> BlockListOutcome {
        match motion {
            Motion::Numbered(number) => {
                if let Some(item) = usize::from(number).checked_sub(1) {
                    self.highlight_row(item);
                }
                BlockListOutcome::Consumed
            }
            Motion::Open => self
                .highlighted_row()
                .map_or(BlockListOutcome::Consumed, BlockListOutcome::Chosen),
            _ if self.list.apply(motion) => BlockListOutcome::Consumed,
            _ => BlockListOutcome::Ignored,
        }
    }

    /// Moves by items, or by rows inside an item taller than the list, and
    /// stops at the ends. Returns how many such steps it made.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.list.scroll_by(rows)
    }

    /// Highlights the first item.
    pub const fn scroll_to_start(&mut self) {
        self.list.scroll_to_start();
    }

    /// Highlights the last item. One taller than the list shows its end.
    pub fn scroll_to_end(&mut self) {
        self.list.scroll_to_end();
    }

    /// The rows there was room for at the last draw. Ten before it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.list.page_rows()
    }

    /// The size of the list, for an app that draws without a frame. The widget
    /// calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let (_, num_rows) = self.split_rows(size);
        self.list.record_height(num_rows);
    }

    /// The rows on the screen.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let (has_hint, num_rows) = self.split_rows(size);
        let shown = self.list.lines_shown(num_rows);
        let list = self
            .rows_from(shown.start)
            .take(shown.len())
            .map(|(item, row)| self.row_line(item, row, size.width, theme))
            .collect();
        let hint = last_row(None, self.list.settings.hint.as_deref(), theme);
        stack_lines(Vec::new(), list, num_rows, hint.filter(|_| has_hint), size)
    }

    /// The list as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            let (_, height) = self.split_rows(area.as_size());
            let selectable = &self.selectable;
            self.list
                .record_draw(Rect { height, ..area }, |position| selectable[position]);
            self.to_lines(area.as_size(), theme)
        })
    }

    /// Whether the hint has a row, and the rows of the list.
    fn split_rows(&self, size: Size) -> (bool, u16) {
        let ([has_hint], num_rows) = split_height(size.height, [self.list.settings.hint.is_some()]);
        (has_hint, num_rows)
    }

    /// Every row from `first` on: its item, and its position in it.
    fn rows_from(&self, first: usize) -> impl Iterator<Item = (usize, usize)> {
        let mut num_before = 0;
        let items = self
            .items
            .iter()
            .enumerate()
            .filter_map(move |(item, block)| {
                let skipped = first.saturating_sub(num_before);
                num_before += block.lines.len();
                (skipped < block.lines.len()).then_some((item, skipped..block.lines.len()))
            });
        items.flat_map(|(item, rows)| rows.map(move |row| (item, row)))
    }

    fn row_line(&self, item: usize, row: usize, width: u16, theme: &Theme) -> Line<'static> {
        let settings = &self.list.settings;
        let num_items = self.items.len();
        let is_highlighted = self.highlighted_row() == Some(item);
        let mut spans = if row == 0 && self.items[item].is_selectable {
            row_start_spans(settings, item, num_items, is_highlighted, theme)
        } else {
            vec![Span::raw(" ".repeat(row_start_width(settings, num_items)))]
        };
        let line = &self.items[item].lines[row];
        for span in &line.spans {
            let style = line.style.patch(span.style);
            spans.push(Span::styled(span.content.clone(), style));
        }
        finish_row(Line::from(spans), is_highlighted, width, theme)
    }
}

/// The items that can be highlighted, and their rows. What cannot be is shown
/// with the item after it, and at the end with the item before it.
fn measure_items(items: &[BlockItem]) -> (Vec<usize>, Vec<RowLines>) {
    let mut selectable = Vec::new();
    let mut rows: Vec<RowLines> = Vec::new();
    let mut lead = 0;
    let mut end = 0;
    for (position, item) in items.iter().enumerate() {
        let start = end;
        end += item.lines.len();
        // An item without rows cannot be seen.
        if item.is_selectable && !item.lines.is_empty() {
            selectable.push(position);
            rows.push(RowLines {
                lead,
                start,
                end,
                tail: end,
            });
            lead = end;
        }
    }
    if let Some(last) = rows.last_mut() {
        last.tail = end;
    }
    (selectable, rows)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 310 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a list of blocks of any height"
```

### Task 9: Quick-pick and checklist

**Files:**

- Create: `src/pick/quick.rs`, `src/pick/checklist.rs`,
  `src/pick/quick/tests.rs`, `src/pick/checklist/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/pick/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
//! Lists to choose from.

#[cfg(feature = "clap")]
```

with:

```rust
//! Lists to choose from.

pub mod checklist;
#[cfg(feature = "clap")]
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub mod menu;
```

with:

```rust
pub mod menu;
pub mod quick;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
mod view;

#[cfg(feature = "clap")]
```

with:

```rust
mod view;

pub use checklist::{ChecklistOutcome, ChecklistRow, ChecklistState};
#[cfg(feature = "clap")]
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
```

with:

```rust
pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
pub use quick::{QuickPickOutcome, QuickPickRow, QuickPickState};
```

Create `crates/avandar-tui-widgets/src/pick/quick/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

use super::{QuickPickOutcome, QuickPickRow, QuickPickState};
use crate::command::motion::Motion;
use crate::style::theme::{Palette, Role, Theme};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

/// `num_rows` colors, the second of them sold out.
fn create_pick(num_rows: usize) -> QuickPickState<usize> {
    let to_row = |row: usize| QuickPickRow {
        value: row * 10,
        label: format!("color {row}"),
        refusal: (row == 1).then(|| "sold out".to_owned()),
    };
    QuickPickState::new("Colors", (0..num_rows).map(to_row).collect())
}

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn draw(pick: &QuickPickState<usize>, width: u16, height: u16) -> Vec<String> {
    let lines = pick.to_lines(Size::new(width, height), &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn a_digit_chooses_at_once() {
    let mut pick = create_pick(12);
    let three = press(KeyCode::Char('3'));
    let chosen = QuickPickOutcome::Chosen { row: 2, value: 20 };
    assert_eq!(pick.handle_key(&three), chosen);
    assert_eq!(pick.highlighted_row(), Some(2));
    let mut held = three;
    held.kind = KeyEventKind::Repeat;
    assert_eq!(pick.handle_key(&held), QuickPickOutcome::Consumed);
    // A digit is never the start of a longer number.
    let one = press(KeyCode::Char('1'));
    let chosen = QuickPickOutcome::Chosen { row: 0, value: 0 };
    assert_eq!(pick.handle_key(&one), chosen);
    assert_eq!(pick.apply(Motion::Numbered(13)), QuickPickOutcome::Consumed);
    assert_eq!(pick.highlighted_row(), Some(0));
}

#[test]
fn a_refused_choice_says_why() {
    let settings = QuickPickState::<usize>::default_settings().with_hint("a digit chooses");
    let mut pick = create_pick(3).with_settings(settings);
    let rows = [
        "Colors",
        "› 1. color 0        ",
        "  2. color 1  sold …",
        "  3. color 2",
        "a digit chooses",
    ];
    assert_eq!(draw(&pick, 20, 5), rows);
    let two = press(KeyCode::Char('2'));
    assert_eq!(pick.handle_key(&two), QuickPickOutcome::Consumed);
    assert_eq!(pick.highlighted_row(), Some(1));
    let theme = Theme::from_palette(Palette::Dark);
    let last = pick.to_lines(Size::new(20, 5), &theme)[4].clone();
    assert_eq!(last.to_string(), "sold out");
    assert_eq!(last.style, theme.style(Role::Warning));
    let _ = pick.handle_key(&press(KeyCode::Tab));
    assert_eq!(draw(&pick, 20, 5)[4], "a digit chooses");
    let enter = press(KeyCode::Enter);
    assert_eq!(pick.handle_key(&enter), QuickPickOutcome::Consumed);
    assert_eq!(draw(&pick, 20, 5)[4], "sold out");
}

#[test]
fn a_reason_gets_a_row_without_a_hint() {
    let mut pick = create_pick(3);
    assert_eq!(
        draw(&pick, 20, 3)[1..],
        ["› 1. color 0        ", "  2. color 1  sold …"]
    );
    let _ = pick.apply(Motion::Numbered(2));
    assert_eq!(
        draw(&pick, 20, 3)[1..],
        ["› 2. color 1  sold …", "sold out"]
    );
}

#[test]
fn leaving_and_an_empty_list() {
    let mut pick = create_pick(2);
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for key in [press(KeyCode::Esc), press(KeyCode::Left), ctrl_c] {
        assert_eq!(pick.handle_key(&key), QuickPickOutcome::Cancelled);
    }
    let mut held = press(KeyCode::Esc);
    held.kind = KeyEventKind::Repeat;
    assert_eq!(pick.handle_key(&held), QuickPickOutcome::Consumed);
    let mut empty = create_pick(0);
    let enter = press(KeyCode::Enter);
    assert_eq!(empty.handle_key(&enter), QuickPickOutcome::Consumed);
    assert_eq!(empty.highlighted_row(), None);
    assert_eq!(draw(&empty, 9, 2), ["Colors", ""]);
}
```

Create `crates/avandar-tui-widgets/src/pick/checklist/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};

use super::{ChecklistOutcome, ChecklistRow, ChecklistState};
use crate::command::motion::Motion;
use crate::style::theme::{Palette, Theme};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn create_row(label: &str, is_checked: bool) -> ChecklistRow<String> {
    ChecklistRow {
        value: label.to_lowercase(),
        label: label.to_owned(),
        is_checked,
    }
}

fn create_checklist() -> ChecklistState<String> {
    let rows = vec![
        create_row("Tea", true),
        create_row("Milk", false),
        create_row("Salt", true),
    ];
    ChecklistState::new("Shopping", rows)
}

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(checklist: &mut ChecklistState<String>, text: &str) {
    for character in text.chars() {
        let outcome = checklist.handle_key(&press(KeyCode::Char(character)));
        assert_eq!(outcome, ChecklistOutcome::Consumed);
    }
}

fn draw(checklist: &ChecklistState<String>, width: u16, height: u16) -> Vec<String> {
    let lines = checklist.to_lines(Size::new(width, height), &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

fn confirmed(values: &[&str]) -> ChecklistOutcome<String> {
    ChecklistOutcome::Confirmed(values.iter().map(|value| (*value).to_owned()).collect())
}

#[test]
fn space_checks_and_enter_confirms() {
    let mut checklist = create_checklist();
    let space = press(KeyCode::Char(' '));
    assert_eq!(checklist.handle_key(&space), ChecklistOutcome::Consumed);
    let _ = checklist.handle_key(&press(KeyCode::Down));
    assert_eq!(checklist.handle_key(&space), ChecklistOutcome::Consumed);
    let rows = ["Shopping", "  [ ] Tea", "› [x] Milk  ", "  [x] Salt"];
    assert_eq!(draw(&checklist, 12, 4), rows);
    // Held, it would flicker between the two.
    let mut held = space;
    held.kind = KeyEventKind::Repeat;
    assert_eq!(checklist.handle_key(&held), ChecklistOutcome::Consumed);
    let enter = press(KeyCode::Enter);
    assert_eq!(checklist.handle_key(&enter), confirmed(&["milk", "salt"]));
    assert_eq!(
        ChecklistState::<u8>::new("", Vec::new()).apply(Motion::Open),
        ChecklistOutcome::Confirmed(Vec::new())
    );
}

#[test]
fn four_keys_leave() {
    let mut checklist = create_checklist();
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    let keys = [
        press(KeyCode::Esc),
        press(KeyCode::Char('q')),
        press(KeyCode::Left),
        ctrl_c,
    ];
    for key in keys {
        assert_eq!(checklist.handle_key(&key), ChecklistOutcome::Cancelled);
    }
    // Nothing can be added, so `a` goes back as in every list.
    let a = press(KeyCode::Char('a'));
    assert_eq!(checklist.handle_key(&a), ChecklistOutcome::Cancelled);
    let tab = press(KeyCode::Tab);
    assert_eq!(checklist.handle_key(&tab), ChecklistOutcome::Ignored);
}

#[test]
fn words_typed_into_the_field_become_rows_of_the_app() {
    let mut checklist = create_checklist().with_adding("add: ");
    assert_eq!(checklist.handle_paste("early"), ChecklistOutcome::Ignored);
    type_text(&mut checklist, "aq s,;t");
    assert_eq!(checklist.handle_paste("\nu"), ChecklistOutcome::Consumed);
    assert_eq!(draw(&checklist, 20, 5)[4], "add: q s,;t u");
    let enter = press(KeyCode::Enter);
    let words = ["q", "s", "t", "u"].map(str::to_owned).into();
    assert_eq!(checklist.handle_key(&enter), ChecklistOutcome::Added(words));
    // The field is closed again, and Enter confirms.
    assert_eq!(checklist.handle_key(&enter), confirmed(&["tea", "salt"]));
}

#[test]
fn a_field_left_empty_adds_nothing() {
    let mut checklist = create_checklist().with_adding("add: ");
    type_text(&mut checklist, "a , ");
    let enter = press(KeyCode::Enter);
    assert_eq!(checklist.handle_key(&enter), ChecklistOutcome::Consumed);
    type_text(&mut checklist, "ab");
    let esc = press(KeyCode::Esc);
    assert_eq!(checklist.handle_key(&esc), ChecklistOutcome::Consumed);
    assert_eq!(checklist.handle_key(&esc), ChecklistOutcome::Cancelled);
}

#[test]
fn an_added_row_is_checked_and_added_once() {
    let mut checklist = create_checklist();
    assert!(checklist.add_row(create_row("Rice", false)));
    assert!(!checklist.add_row(create_row("MILK", false)));
    let is_checked: Vec<bool> = checklist.rows().iter().map(|row| row.is_checked).collect();
    assert_eq!(is_checked, [true; 4]);
    assert_eq!(checklist.rows()[1].label, "Milk");
    checklist.scroll_to_end();
    assert_eq!(checklist.highlighted_row(), Some(3));
}

#[test]
fn the_cursor_is_in_the_field_while_it_is_open() {
    let settings = ChecklistState::<String>::default_settings().with_hint("Space checks");
    let mut checklist = create_checklist()
        .with_adding("add: ")
        .with_settings(settings);
    let area = Rect::new(2, 1, 20, 6);
    assert_eq!(checklist.cursor_position(area), None);
    type_text(&mut checklist, "arice");
    assert_eq!(checklist.cursor_position(area), Some(Position::new(11, 5)));
    let rows = draw(&checklist, 20, 6);
    assert_eq!(rows[4..], ["add: rice", "Space checks"]);
    // The row, the field, and only then the title and the hint.
    assert_eq!(draw(&checklist, 9, 2), ["› [x] Tea", "add: ice"]);
    let small = Rect::new(2, 1, 20, 1);
    assert_eq!(checklist.cursor_position(small), None);
}

#[test]
fn an_outcome_says_how_much_and_not_what() {
    let words = vec!["secret".to_owned(), "words".to_owned()];
    let added = ChecklistOutcome::<String>::Added(words.clone());
    assert_eq!(format!("{added:?}"), "Added(2 words)");
    let confirmed = ChecklistOutcome::Confirmed(words);
    assert_eq!(format!("{confirmed:?}"), "Confirmed(2 values)");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with `error[E0583]: file not found for module` for `checklist`
and `quick`.

- [ ] **Step 3: Write the two parts**

The one-handed table moves left with `a`. A checklist that takes new rows reads
`a` before the table does.

Create `crates/avandar-tui-widgets/src/pick/quick.rs`:

```rust
//! A short numbered list where a digit chooses at once.

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use super::core::{ListCore, ListKey, find_first_press, single_rows, split_height};
use super::view::{finish_row, last_row, stack_lines};
use crate::command::motion::{KeyChord, ListSettings, Motion, MotionTable};
use crate::command::row::row_start_spans;
use crate::draw::LinesWidget;
use crate::style::theme::{Role, Theme};

#[cfg(test)]
mod tests;

const CLOSING_KEYS: [KeyChord; 2] = [KeyChord::plain(KeyCode::Esc), KeyChord::ctrl('c')];

/// One choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickPickRow<V> {
    /// What [`QuickPickOutcome::Chosen`] returns.
    pub value: V,
    /// What the row says.
    pub label: String,
    /// Why it cannot be chosen now. The row stays visible.
    pub refusal: Option<String>,
}

/// A short numbered list where a digit chooses at once.
#[derive(Debug, Clone)]
pub struct QuickPickState<V> {
    title: String,
    rows: Vec<QuickPickRow<V>>,
    list: ListCore,
    /// Why the last choice was refused.
    reason: Option<String>,
}

/// What a key or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickPickOutcome<V> {
    /// Nothing the list has a use for.
    Ignored,
    /// The list took it. It may need drawing again.
    Consumed,
    /// A digit, or Enter.
    Chosen {
        /// The position of the row.
        row: usize,
        /// Its value.
        value: V,
    },
    /// `Back`, Esc or Ctrl+C.
    Cancelled,
}

/// The rows of the screen, in the order they are given away.
struct QuickPickLayout {
    has_title: bool,
    has_last_row: bool,
    num_rows: u16,
}

impl<V: Clone> QuickPickState<V> {
    /// The first choice is highlighted.
    pub fn new(title: impl Into<String>, rows: Vec<QuickPickRow<V>>) -> Self {
        Self {
            title: title.into(),
            list: ListCore::new(Self::default_settings(), single_rows(rows.len())),
            rows,
            reason: None,
        }
    }

    /// One-handed keys, the marker `› `, and numbers.
    #[must_use]
    pub fn default_settings() -> ListSettings {
        ListSettings::new(MotionTable::one_handed()).with_numbers(true)
    }

    /// The list with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: ListSettings) -> Self {
        self.list.settings = settings;
        self
    }

    /// `None` when there is no choice to highlight.
    #[must_use]
    pub const fn highlighted_row(&self) -> Option<usize> {
        self.list.position()
    }

    /// Highlights a choice. `false` when there is no such row.
    pub const fn highlight_row(&mut self, row: usize) -> bool {
        self.list.set_position(row)
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> QuickPickOutcome<V> {
        match self.list.read_key(key) {
            ListKey::Released => QuickPickOutcome::Ignored,
            ListKey::Held => QuickPickOutcome::Consumed,
            ListKey::Motion(motion) => self.apply(motion),
            ListKey::Unbound => {
                self.reason = None;
                match find_first_press(key, &CLOSING_KEYS) {
                    Some(true) => QuickPickOutcome::Cancelled,
                    Some(false) => QuickPickOutcome::Consumed,
                    None => QuickPickOutcome::Ignored,
                }
            }
        }
    }

    /// Does what a motion says. `Numbered` chooses.
    pub fn apply(&mut self, motion: Motion) -> QuickPickOutcome<V> {
        self.reason = None;
        match motion {
            Motion::Numbered(number) => {
                let row = usize::from(number).checked_sub(1);
                if row.is_some_and(|row| self.highlight_row(row)) {
                    self.choose()
                } else {
                    QuickPickOutcome::Consumed
                }
            }
            Motion::Open => self.choose(),
            Motion::Back => QuickPickOutcome::Cancelled,
            _ if self.list.apply(motion) => QuickPickOutcome::Consumed,
            _ => QuickPickOutcome::Ignored,
        }
    }

    /// Moves the highlight, stopping at the ends. Returns how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.list.scroll_by(rows)
    }

    /// Highlights the first choice.
    pub const fn scroll_to_start(&mut self) {
        self.list.scroll_to_start();
    }

    /// Highlights the last choice.
    pub fn scroll_to_end(&mut self) {
        self.list.scroll_to_end();
    }

    /// The rows there was room for below the title at the last draw. Ten
    /// before it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.list.page_rows()
    }

    /// The size of the list, for an app that draws without a frame. The widget
    /// calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let layout = self.split_rows(size);
        self.list.record_height(layout.num_rows);
    }

    /// The title and the choices below it.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let layout = self.split_rows(size);
        let title = Line::styled(self.title.clone(), theme.style(Role::Heading));
        let title = layout.has_title.then_some(title);
        let list = self
            .list
            .lines_shown(layout.num_rows)
            .take_while(|row| *row < self.rows.len())
            .map(|row| self.row_line(row, size.width, theme))
            .collect();
        let hint = self.list.settings.hint.as_deref();
        let bottom = last_row(self.reason.as_deref(), hint, theme);
        let bottom = bottom.filter(|_| layout.has_last_row);
        let above = title.into_iter().collect();
        stack_lines(above, list, layout.num_rows, bottom, size)
    }

    /// The list as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            let layout = self.split_rows(area.as_size());
            let list_area = Rect {
                y: area.y + u16::from(layout.has_title),
                height: layout.num_rows,
                ..area
            };
            self.list.record_draw(list_area, |row| row);
            self.to_lines(area.as_size(), theme)
        })
    }

    fn split_rows(&self, size: Size) -> QuickPickLayout {
        let has_last_row = self.reason.is_some() || self.list.settings.hint.is_some();
        let ([has_title, has_last_row], num_rows) = split_height(size.height, [true, has_last_row]);
        QuickPickLayout {
            has_title,
            has_last_row,
            num_rows,
        }
    }

    fn choose(&mut self) -> QuickPickOutcome<V> {
        let Some(row) = self.highlighted_row() else {
            return QuickPickOutcome::Consumed;
        };
        self.reason.clone_from(&self.rows[row].refusal);
        if self.reason.is_some() {
            return QuickPickOutcome::Consumed;
        }
        QuickPickOutcome::Chosen {
            row,
            value: self.rows[row].value.clone(),
        }
    }

    fn row_line(&self, row: usize, width: u16, theme: &Theme) -> Line<'static> {
        let settings = &self.list.settings;
        let is_highlighted = self.highlighted_row() == Some(row);
        let mut spans = row_start_spans(settings, row, self.rows.len(), is_highlighted, theme);
        spans.push(Span::raw(self.rows[row].label.clone()));
        if let Some(refusal) = &self.rows[row].refusal {
            let muted = theme.style(Role::Muted);
            spans.push(Span::styled(format!("  {refusal}"), muted));
        }
        finish_row(Line::from(spans), is_highlighted, width, theme)
    }
}
```

Create `crates/avandar-tui-widgets/src/pick/checklist.rs`:

```rust
//! Rows to check, and a field to add more of them.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

use super::core::{ListCore, ListKey, find_first_press, single_rows, split_height};
use super::filter::{FilterOutcome, FilterState};
use super::view::{finish_row, last_row, stack_lines};
use crate::command::keys::is_press;
use crate::command::motion::{KeyChord, ListSettings, Motion, MotionTable};
use crate::command::row::row_start_spans;
use crate::draw::LinesWidget;
use crate::style::theme::{Role, Theme};

#[cfg(test)]
mod tests;

const TOGGLE_KEY: KeyChord = KeyChord::character(' ');
const ADD_KEYS: [KeyChord; 2] = [KeyChord::character('a'), KeyChord::character('A')];
const CLOSING_KEYS: [KeyChord; 4] = [
    KeyChord::plain(KeyCode::Esc),
    KeyChord::character('q'),
    KeyChord::character('Q'),
    KeyChord::ctrl('c'),
];

/// One row to check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistRow<V> {
    /// What [`ChecklistOutcome::Confirmed`] returns.
    pub value: V,
    /// What the row says.
    pub label: String,
    /// Whether it is checked.
    pub is_checked: bool,
}

/// Rows to check, and a field to add more of them.
#[derive(Clone)]
pub struct ChecklistState<V> {
    title: String,
    rows: Vec<ChecklistRow<V>>,
    list: ListCore,
    /// What is before the field for new rows. `None` when none can be added.
    add_prompt: Option<String>,
    field: FilterState,
}

/// What a key, a paste or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum ChecklistOutcome<V> {
    /// Nothing the checklist has a use for.
    Ignored,
    /// The checklist took it. It may need drawing again.
    Consumed,
    /// Words typed into the field for new rows. The app turns each into a row
    /// and calls [`ChecklistState::add_row`].
    Added(Vec<String>),
    /// Enter: the checked values, in order.
    Confirmed(Vec<V>),
    /// Esc, `q` or Ctrl+C.
    Cancelled,
}

/// The rows of the screen, in the order they are given away.
struct ChecklistLayout {
    has_field: bool,
    has_title: bool,
    has_hint: bool,
    num_rows: u16,
}

impl<V: Clone + PartialEq> ChecklistState<V> {
    /// The first row is highlighted, and nothing can be added.
    pub fn new(title: impl Into<String>, rows: Vec<ChecklistRow<V>>) -> Self {
        Self {
            title: title.into(),
            list: ListCore::new(Self::default_settings(), single_rows(rows.len())),
            rows,
            add_prompt: None,
            field: FilterState::new(),
        }
    }

    /// Lets `a` open a field for new rows, after this prompt.
    #[must_use]
    pub fn with_adding(mut self, prompt: impl Into<String>) -> Self {
        self.add_prompt = Some(prompt.into());
        self
    }

    /// One-handed keys and the marker `› `.
    #[must_use]
    pub fn default_settings() -> ListSettings {
        ListSettings::new(MotionTable::one_handed())
    }

    /// The checklist with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: ListSettings) -> Self {
        self.list.settings = settings;
        self
    }

    /// Adds a checked row at the end. `false` when its value is there already,
    /// which is then checked.
    pub fn add_row(&mut self, mut row: ChecklistRow<V>) -> bool {
        if let Some(known) = self.rows.iter_mut().find(|known| known.value == row.value) {
            known.is_checked = true;
            return false;
        }
        row.is_checked = true;
        self.rows.push(row);
        self.list.replace_rows(single_rows(self.rows.len()));
        true
    }

    /// Every row, checked or not.
    #[must_use]
    pub fn rows(&self) -> &[ChecklistRow<V>] {
        &self.rows
    }

    /// `None` when there is no row to highlight.
    #[must_use]
    pub const fn highlighted_row(&self) -> Option<usize> {
        self.list.position()
    }

    /// Highlights a row. `false` when there is no such row.
    pub const fn highlight_row(&mut self, row: usize) -> bool {
        self.list.set_position(row)
    }

    /// Reads one key: for the field while it is open, and otherwise Space and
    /// `a` before the table.
    pub fn handle_key(&mut self, key: &KeyEvent) -> ChecklistOutcome<V> {
        if self.field.is_typing() {
            return self.handle_field_key(key);
        }
        match self.list.read_key(key) {
            ListKey::Released => ChecklistOutcome::Ignored,
            _ if TOGGLE_KEY.matches(key) => {
                if is_press(key) {
                    self.toggle();
                }
                ChecklistOutcome::Consumed
            }
            _ if self.add_prompt.is_some() && find_first_press(key, &ADD_KEYS).is_some() => {
                self.field.start();
                ChecklistOutcome::Consumed
            }
            ListKey::Held => ChecklistOutcome::Consumed,
            ListKey::Motion(motion) => self.apply(motion),
            ListKey::Unbound => match find_first_press(key, &CLOSING_KEYS) {
                Some(true) => ChecklistOutcome::Cancelled,
                Some(false) => ChecklistOutcome::Consumed,
                None => ChecklistOutcome::Ignored,
            },
        }
    }

    /// Pastes into the field while it is open.
    pub fn handle_paste(&mut self, text: &str) -> ChecklistOutcome<V> {
        match self.field.handle_paste(text) {
            FilterOutcome::Ignored => ChecklistOutcome::Ignored,
            _ => ChecklistOutcome::Consumed,
        }
    }

    /// Does what a motion says. `Open` confirms.
    pub fn apply(&mut self, motion: Motion) -> ChecklistOutcome<V> {
        match motion {
            Motion::Numbered(number) => {
                if let Some(row) = usize::from(number).checked_sub(1) {
                    self.highlight_row(row);
                }
                ChecklistOutcome::Consumed
            }
            Motion::Open => {
                let checked = self.rows.iter().filter(|row| row.is_checked);
                ChecklistOutcome::Confirmed(checked.map(|row| row.value.clone()).collect())
            }
            Motion::Back => ChecklistOutcome::Cancelled,
            _ if self.list.apply(motion) => ChecklistOutcome::Consumed,
            _ => ChecklistOutcome::Ignored,
        }
    }

    /// Moves the highlight, stopping at the ends. Returns how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.list.scroll_by(rows)
    }

    /// Highlights the first row.
    pub const fn scroll_to_start(&mut self) {
        self.list.scroll_to_start();
    }

    /// Highlights the last row.
    pub fn scroll_to_end(&mut self) {
        self.list.scroll_to_end();
    }

    /// The rows there was room for below the title at the last draw. Ten
    /// before it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.list.page_rows()
    }

    /// The size of the checklist, for an app that draws without a frame. The
    /// widget calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let layout = self.split_rows(size);
        self.list.record_height(layout.num_rows);
    }

    /// The cell for the terminal's cursor when the checklist is drawn in
    /// `area`. `None` when the field for new rows is not open.
    #[must_use]
    pub fn cursor_position(&self, area: Rect) -> Option<Position> {
        let layout = self.split_rows(area.as_size());
        if !layout.has_field {
            return None;
        }
        let row = Rect {
            y: area.y + u16::from(layout.has_title) + layout.num_rows,
            height: 1,
            ..area
        };
        self.field.cursor_position(self.prompt(), row)
    }

    /// The title, the rows, and the field for new ones while it is open.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let layout = self.split_rows(size);
        let title = Line::styled(self.title.clone(), theme.style(Role::Heading));
        let above = layout.has_title.then_some(title).into_iter().collect();
        let list = self
            .list
            .lines_shown(layout.num_rows)
            .take_while(|row| *row < self.rows.len())
            .map(|row| self.row_line(row, size.width, theme))
            .collect();
        let field = || self.field.to_line(self.prompt(), size.width, theme);
        let hint = last_row(None, self.list.settings.hint.as_deref(), theme);
        let below = [
            layout.has_field.then(field),
            hint.filter(|_| layout.has_hint),
        ];
        stack_lines(
            above,
            list,
            layout.num_rows,
            below.into_iter().flatten(),
            size,
        )
    }

    /// The checklist as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            let layout = self.split_rows(area.as_size());
            let list_area = Rect {
                y: area.y + u16::from(layout.has_title),
                height: layout.num_rows,
                ..area
            };
            self.list.record_draw(list_area, |row| row);
            self.to_lines(area.as_size(), theme)
        })
    }

    fn split_rows(&self, size: Size) -> ChecklistLayout {
        let has_hint = self.list.settings.hint.is_some();
        let ([has_field, has_title, has_hint], num_rows) =
            split_height(size.height, [self.field.is_typing(), true, has_hint]);
        ChecklistLayout {
            has_field,
            has_title,
            has_hint,
            num_rows,
        }
    }

    fn prompt(&self) -> &str {
        self.add_prompt.as_deref().unwrap_or_default()
    }

    fn handle_field_key(&mut self, key: &KeyEvent) -> ChecklistOutcome<V> {
        match self.field.handle_key(key) {
            FilterOutcome::Ignored => return ChecklistOutcome::Ignored,
            FilterOutcome::Moved(motion) => return self.apply(motion),
            FilterOutcome::Kept => {
                let words = split_words(self.field.query());
                self.field.clear();
                if !words.is_empty() {
                    return ChecklistOutcome::Added(words);
                }
            }
            FilterOutcome::Consumed | FilterOutcome::Edited | FilterOutcome::Dropped => {}
        }
        ChecklistOutcome::Consumed
    }

    fn toggle(&mut self) {
        if let Some(row) = self.list.position() {
            self.rows[row].is_checked = !self.rows[row].is_checked;
        }
    }

    fn row_line(&self, row: usize, width: u16, theme: &Theme) -> Line<'static> {
        let settings = &self.list.settings;
        let is_highlighted = self.highlighted_row() == Some(row);
        let mut spans = row_start_spans(settings, row, self.rows.len(), is_highlighted, theme);
        let item = &self.rows[row];
        let mark = if item.is_checked {
            Span::styled("[x] ", theme.style(Role::Accent))
        } else {
            Span::styled("[ ] ", theme.style(Role::Muted))
        };
        spans.extend([mark, Span::raw(item.label.clone())]);
        finish_row(Line::from(spans), is_highlighted, width, theme)
    }
}

/// Counts and the highlight, never what is typed into the field.
impl<V> Debug for ChecklistState<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let num_clusters = self.field.query().graphemes(true).count();
        formatter
            .debug_struct("ChecklistState")
            .field("num_field_clusters", &num_clusters)
            .field("num_rows", &self.rows.len())
            .field("highlighted_row", &self.list.position())
            .finish_non_exhaustive()
    }
}

/// The variant and how much is in it, never what was typed.
impl<V> Debug for ChecklistOutcome<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ignored => formatter.write_str("Ignored"),
            Self::Consumed => formatter.write_str("Consumed"),
            Self::Added(words) => write!(formatter, "Added({} words)", words.len()),
            Self::Confirmed(values) => write!(formatter, "Confirmed({} values)", values.len()),
            Self::Cancelled => formatter.write_str("Cancelled"),
        }
    }
}

/// What is between commas, semicolons and whitespace.
fn split_words(text: &str) -> Vec<String> {
    text.split(|character: char| matches!(character, ',' | ';') || character.is_whitespace())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 321 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a quick-pick and a checklist"
```

### Task 10: What every list promises

The tests so far drove one part each. These hold all six to the same rules: a
widget draws its lines at every size and with every theme, a draw changes
nothing, and the highlighted row is on the screen after every motion.

**Files:**

- Create: `crates/avandar-tui-widgets/tests/pick.rs`
- Modify: `crates/avandar-tui-widgets/tests/settings.rs`,
  `crates/avandar-tui-widgets/tests/redacted_debug.rs`

- [ ] **Step 1: Write the tests**

Create `crates/avandar-tui-widgets/tests/pick.rs`:

```rust
//! What every list part promises, for each of them: the widget draws the
//! lines, a draw changes nothing, and the highlighted row is on the screen
//! after every motion.

mod support {
    pub mod drawing;
    pub mod themes;
}

use avandar_tui_widgets::command::Motion;
use avandar_tui_widgets::pick::{
    BlockItem, BlockListState, ChecklistRow, ChecklistState, Listing, ListingColumn, ListingGroup,
    ListingRow, ListingState, Menu, MenuRow, MenuSet, MenuState, QuickPickRow, QuickPickState,
    Select, SelectRow, SelectState,
};
use avandar_tui_widgets::style::theme::Paint;
use avandar_tui_widgets::{Palette, Role, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Size;
use ratatui::style::Style;
use ratatui::text::Line;

use support::drawing::{assert_draws_lines, for_each_theme_and_size};

/// A label for each row: plain, wide, joined, decomposed, long, empty.
const LABELS: [&str; 6] = [
    "plain",
    "\u{65E5}\u{672C}\u{8A9E} text",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} family",
    "e\u{301}te\u{301} \u{1F1EB}\u{1F1F7}",
    "a label that is much longer than any of the screens here",
    "",
];

const MOTIONS: [Motion; 10] = [
    Motion::Down(1),
    Motion::PageDown(1),
    Motion::Down(3),
    Motion::HalfPageUp(1),
    Motion::End,
    Motion::Up(1),
    Motion::PageUp(1),
    Motion::Numbered(4),
    Motion::HalfPageDown(1),
    Motion::Start,
];

fn label(row: usize) -> String {
    LABELS[row % LABELS.len()].to_owned()
}

fn create_menu(num_rows: usize) -> MenuState<u8, usize> {
    let to_row = |row: usize| match row % 3 {
        0 => MenuRow::action(label(row), row),
        1 => MenuRow::submenu(label(row), 0),
        _ => MenuRow::action(label(row), row).with_note(label(row + 1)),
    };
    let home = Menu {
        id: 0,
        name: "Home".to_owned(),
        rows: (0..num_rows).map(to_row).collect(),
    };
    MenuState::new(MenuSet::new(home))
}

fn create_select(num_rows: usize) -> SelectState<usize> {
    let to_row = |row: usize| {
        let item = SelectRow::new(row, label(row));
        if row.is_multiple_of(2) {
            item
        } else {
            item.with_detail(label(row + 1))
        }
    };
    let rows = (0..num_rows).map(to_row).collect();
    SelectState::new(Select::new("Which of these is it to be?", rows))
}

fn create_listing(num_rows: usize) -> ListingState<usize> {
    let column = |header: &str| ListingColumn {
        header: header.to_owned(),
        paint: Paint::Style(Style::new()),
    };
    let to_row = |row: usize| {
        let mut item = ListingRow::new(row, vec![label(row), label(row + 1)]);
        item.group = (row % 5 != 4).then(|| ListingGroup {
            label: label(row / 5),
            paint: Paint::Role(Role::Heading),
        });
        item.note = (row % 4 == 1).then(|| label(row + 2));
        item
    };
    let columns = vec![column("name"), column(LABELS[1])];
    let rows = (0..num_rows).map(to_row).collect();
    ListingState::new(Listing::new("Things", columns, rows))
}

fn create_block_list(num_rows: usize) -> BlockListState {
    let to_item = |row: usize| BlockItem {
        lines: (0..=row % 4).map(|line| Line::raw(label(line))).collect(),
        is_selectable: row % 5 != 2,
    };
    BlockListState::new((0..num_rows).map(to_item).collect())
}

fn create_quick_pick(num_rows: usize) -> QuickPickState<usize> {
    let to_row = |row: usize| QuickPickRow {
        value: row,
        label: label(row),
        refusal: (row % 3 == 1).then(|| label(row + 1)),
    };
    QuickPickState::new("Pick one", (0..num_rows).map(to_row).collect())
}

fn create_checklist(num_rows: usize) -> ChecklistState<usize> {
    let to_row = |row: usize| ChecklistRow {
        value: row,
        label: label(row),
        is_checked: row.is_multiple_of(2),
    };
    ChecklistState::new("Check some", (0..num_rows).map(to_row).collect())
}

/// Runs a check on each list part, with each of these numbers of rows.
macro_rules! for_each_part {
    ($check:ident, $num_rows:expr) => {
        for num_rows in $num_rows {
            $check!(create_menu(num_rows));
            $check!(create_select(num_rows));
            $check!(create_listing(num_rows));
            $check!(create_block_list(num_rows));
            $check!(create_quick_pick(num_rows));
            $check!(create_checklist(num_rows));
        }
    };
}

macro_rules! check_that_drawing_changes_nothing {
    ($part:expr) => {{
        let mut part = $part;
        let _ = part.apply(Motion::Down(2));
        let highlighted = part.highlighted_row();
        for_each_theme_and_size(|theme, size| {
            let lines = part.to_lines(size, theme);
            assert_eq!(lines.len(), usize::from(size.height));
            assert_draws_lines(part.to_widget_mut(theme), &lines, size);
            let page_rows = part.page_rows();
            assert_draws_lines(part.to_widget_mut(theme), &lines, size);
            assert_eq!(part.page_rows(), page_rows);
            part.record_size(size);
            assert_eq!(part.page_rows(), page_rows);
            assert_eq!(part.to_lines(size, theme), lines);
            assert_eq!(part.highlighted_row(), highlighted);
        });
    }};
}

#[test]
fn a_widget_draws_the_lines_and_changes_nothing_else() {
    for_each_part!(check_that_drawing_changes_nothing, [0, 9]);
}

/// Whether a line of `lines` has the band of a highlighted row.
fn has_band(lines: &[Line<'_>], theme: &Theme) -> bool {
    let band = theme.selected_over(Style::new());
    let mut spans = lines.iter().flatten();
    spans.any(|span| span.style == band)
}

macro_rules! check_that_the_highlight_stays_in_sight {
    ($part:expr) => {{
        let theme = Theme::from_palette(Palette::Dark);
        for height in 1..=9 {
            let size = Size::new(24, height);
            let mut part = $part;
            for motion in MOTIONS {
                let _ = part.apply(motion);
                let is_seen = has_band(&part.to_lines(size, &theme), &theme);
                assert_eq!(is_seen, part.highlighted_row().is_some(), "{motion:?}");
                part.record_size(size);
            }
        }
    }};
}

#[test]
fn the_highlighted_row_is_on_the_screen_after_every_motion() {
    for_each_part!(check_that_the_highlight_stays_in_sight, [0, 1, 9]);
}

#[test]
fn thousands_of_rows_are_drawn_by_the_few_on_the_screen() {
    let theme = Theme::from_palette(Palette::Dark);
    let size = Size::new(40, 12);
    let mut listing = create_listing(5000);
    let mut list = create_block_list(5000);
    listing.scroll_to_end();
    list.scroll_to_end();
    assert!(has_band(&listing.to_lines(size, &theme), &theme));
    assert!(has_band(&list.to_lines(size, &theme), &theme));
    assert_eq!(list.scroll_by(i32::MIN), 1 - 4000);
}

#[test]
fn a_part_with_a_field_shows_it_with_every_theme() {
    let press = |code| KeyEvent::new(code, KeyModifiers::NONE);
    let mut listing = create_listing(9);
    let _ = listing.handle_key(&press(KeyCode::Char('/')));
    let _ = listing.handle_paste(LABELS[1]);
    let mut checklist = create_checklist(9).with_adding("add: ");
    let _ = checklist.handle_key(&press(KeyCode::Char('a')));
    let _ = checklist.handle_paste(LABELS[2]);
    for_each_theme_and_size(|theme, size| {
        let lines = listing.to_lines(size, theme);
        assert_draws_lines(listing.to_widget_mut(theme), &lines, size);
        let lines = checklist.to_lines(size, theme);
        assert_draws_lines(checklist.to_widget_mut(theme), &lines, size);
    });
}
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
use avandar_tui_widgets::layout::{SplitSettings, SplitSide, TabStripSettings};
```

with:

```rust
use avandar_tui_widgets::layout::{SplitSettings, SplitSide, TabStripSettings};
use avandar_tui_widgets::pick::{
    BlockListState, ChecklistState, ListingState, ListingWords, MenuState, QuickPickState,
    SelectState,
};
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
    assert!(!settings.list.is_numbered);
}
```

with:

```rust
    assert!(!settings.list.is_numbered);
}

#[test]
fn listing_words() {
    let words = ListingWords::default();
    let defaults = [&words.one, &words.many, &words.of, &words.filter];
    assert_eq!(defaults, ["row", "rows", "of", "filter:"]);
    assert_eq!(words.no_match, "nothing matches");
    assert_eq!(words.empty, "nothing here");

    let words = words
        .with_one("entry")
        .with_many("entries")
        .with_of("von")
        .with_filter("only:")
        .with_no_match("no entry has")
        .with_empty("no entries");
    let changed = [&words.one, &words.many, &words.of, &words.filter];
    assert_eq!(changed, ["entry", "entries", "von", "only:"]);
    assert_eq!(words.no_match, "no entry has");
    assert_eq!(words.empty, "no entries");
}

#[test]
fn every_list_part_has_settings_of_its_own() {
    let parts = [
        (MenuState::<u8, u8>::default_settings(), "▌ ", true),
        (SelectState::<u8>::default_settings(), "› ", true),
        (ListingState::<u8>::default_settings(), "› ", true),
        (QuickPickState::<u8>::default_settings(), "› ", true),
        (ChecklistState::<u8>::default_settings(), "› ", false),
        (BlockListState::default_settings(), "", false),
    ];
    for (settings, marker, is_numbered) in parts {
        assert_eq!(settings.marker, marker);
        assert_eq!(find_unmeasured_glyph(marker), None);
        assert_eq!(settings.is_numbered, is_numbered);
        assert!(!settings.should_wrap);
        assert_eq!(settings.hint, None);
        // `w` moves up in the one-handed table only.
        let w = KeyEvent::from(KeyCode::Char('w'));
        assert_eq!(settings.keys.motion_for(&w), Some(&Motion::Up(1)));
    }
}
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
```

with:

```rust
use avandar_tui_widgets::pick::{
    ChecklistOutcome, ChecklistState, FilterState, Listing, ListingRow, ListingState,
};
use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
use crossterm::event::{KeyCode, KeyEvent};
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
    vec![
```

with:

```rust
    let mut texts = vec![
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
        ("PaletteState", format_both(&palette)),
```

with:

```rust
        ("PaletteState", format_both(&palette)),
    ];
    texts.extend(pick_texts());
    texts
}

/// The lists with a query or a field in them.
fn pick_texts() -> Vec<(&'static str, String)> {
    let mut filter = FilterState::new();
    filter.start();
    let _ = filter.handle_paste(MARKER);
    let row = ListingRow::new(MARKER, vec![MARKER.to_owned()]);
    let mut listing = Listing::new(MARKER, Vec::new(), vec![row]);
    MARKER.clone_into(&mut listing.query);
    let state = ListingState::new(listing.clone());
    let mut checklist = ChecklistState::<&str>::new(MARKER, Vec::new()).with_adding(MARKER);
    let _ = checklist.handle_key(&KeyEvent::from(KeyCode::Char('a')));
    let _ = checklist.handle_paste(MARKER);
    let checklist_text = format_both(&checklist);
    let added = checklist.handle_key(&KeyEvent::from(KeyCode::Enter));
    let confirmed = ChecklistOutcome::Confirmed(vec![MARKER]);
    vec![
        ("FilterState", format_both(&filter)),
        ("Listing", format_both(&listing)),
        ("ListingState", format_both(&state)),
        ("ChecklistState", checklist_text),
        ("Added", format_both(&added)),
        ("Confirmed", format_both(&confirmed)),
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
         LineView { num_clusters: 3, cursor_column: 3 }"
    );
}
```

with:

```rust
         LineView { num_clusters: 3, cursor_column: 3 }"
    );
}

#[test]
fn a_list_shows_how_much_there_is_and_where_the_highlight_is() {
    let to_row = |name: &str| ListingRow::new((), vec![name.to_owned()]);
    let mut listing = Listing::new("Drinks", Vec::new(), ["tea", "water"].map(to_row).into());
    listing.query = "wat".to_owned();
    assert_eq!(
        format!("{:?}", ListingState::new(listing)),
        "ListingState { num_query_clusters: 3, is_searching: false, num_rows: 2, \
         num_visible_rows: 1, highlighted_row: Some(1), .. }"
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, 4 tests in `pick`, 7 in `settings` and 4 in `redacted_debug`.
Nothing new is written here, so they pass at once. A test that fails has found a
part that breaks a rule: fix the part.

- [ ] **Step 3: See that they can fail**

In `record_size` of `crates/avandar-tui-widgets/src/pick/quick.rs`, put `1` in
place of `layout.num_rows`.

Run: `cargo test -p avandar-tui-widgets --all-features --test pick`

Expected: FAIL in `a_widget_draws_the_lines_and_changes_nothing_else`. Put the
line back with `git checkout crates/avandar-tui-widgets/src/pick/quick.rs`.

- [ ] **Step 4: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "test(widgets): hold every list to the same rules"
```

### Task 11: Clicks

**Files:**

- Modify: `src/pick/mod.rs`, `src/pick/core.rs`, `src/pick/core/tests.rs`,
  `src/pick/menu.rs`, `src/pick/select.rs`, `src/pick/listing.rs`,
  `src/pick/listing/state.rs`, `src/pick/list.rs`, `src/pick/quick.rs`,
  `src/pick/checklist.rs`, `tests/pick.rs`, all in
  `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

For each part, highlighting the row a click names puts the band where the click
was. That a click arrives at the right cell is proved for the whole crate by
`m10-widget-lab`.

In `crates/avandar-tui-widgets/src/pick/core/tests.rs`, replace:

```rust
}

#[test]
fn a_key_is_read_once_however_long_it_is_held() {
```

with:

```rust
}

#[cfg(feature = "mouse")]
#[test]
fn a_draw_records_the_area_of_each_row_on_the_screen() {
    let targets_of = |list: &ListCore| {
        let mut hit_areas = ratatui_mouse::HitAreas::new();
        list.register_hit_areas(&mut hit_areas, |row| row);
        let target_at = |y| hit_areas.target_at((12, y).into()).copied();
        assert_eq!(hit_areas.target_at((13, 6).into()), None);
        [4, 5, 6, 8, 9].map(target_at)
    };
    let mut list = create_list(create_rows(&[2, 1, 3]));
    assert!(list.set_position(2));
    list.record_draw(ratatui::layout::Rect::new(3, 5, 10, 4), |position| {
        position * 10
    });
    assert_eq!(
        targets_of(&list),
        [None, Some(10), Some(20), Some(20), None]
    );
    list.record_height(4);
    assert_eq!(targets_of(&list), [None; 5]);
}

#[test]
fn a_key_is_read_once_however_long_it_is_held() {
```

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust
//! lines, a draw changes nothing, and the highlighted row is on the screen
//! after every motion.
```

with:

```rust
//! lines, a draw changes nothing, the highlighted row is on the screen after
//! every motion, and a click finds the row under it.
```

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust
    });
}
```

with:

```rust
    });
}

#[cfg(feature = "mouse")]
mod clicks {
    use avandar_tui_widgets::pick::{
        BlockListTarget, ChecklistTarget, ListingTarget, MenuTarget, QuickPickTarget, SelectTarget,
    };
    use ratatui::buffer::Buffer;
    use ratatui::layout::{Position, Rect};
    use ratatui::style::Color;
    use ratatui::widgets::Widget;
    use ratatui_mouse::HitAreas;

    use super::*;

    const AREA: Rect = Rect::new(4, 2, 24, 9);

    /// The rows of the screen whose last cell is over the band.
    macro_rules! find_band {
        ($part:expr, $theme:expr) => {{
            let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 20));
            $part.to_widget_mut($theme).render(AREA, &mut buffer);
            let background = $theme.style(Role::Selected).bg;
            let is_in_band = |y: &u16| {
                let last = Position::new(AREA.right() - 1, *y);
                background.is_some_and(|color| buffer[last].bg == color)
            };
            AREA.rows()
                .map(|row| row.y)
                .filter(is_in_band)
                .collect::<Vec<u16>>()
        }};
    }

    /// Highlighting the row under a click puts the band where the click was.
    macro_rules! test_that_a_click_finds_its_row {
        ($name:ident, $part:expr, $target:path) => {
            #[test]
            fn $name() {
                let background = Some(Color::Rgb(0x28, 0x2C, 0x34));
                let theme = Theme::from_background(background, false);
                let mut part = $part;
                let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 20));
                let _ = part.apply(Motion::Down(4));
                part.to_widget_mut(&theme).render(AREA, &mut buffer);
                let mut hit_areas = HitAreas::new();
                part.register_hit_areas(&mut hit_areas, |target| target);
                assert!(!hit_areas.is_empty());
                for (area, target) in hit_areas.iter() {
                    assert_eq!(AREA.intersection(area), area);
                    let $target(row) = target else {
                        panic!("{target:?} is of another part");
                    };
                    let mut clicked = part.clone();
                    assert!(clicked.highlight_row(*row));
                    let band = find_band!(clicked, &theme);
                    // A row that was cut off moves up when it is highlighted.
                    let is_in_area = |y: &u16| (area.y..area.bottom()).contains(y);
                    assert!(
                        band.iter().any(is_in_area),
                        "row {row}: {band:?} is not in {area}"
                    );
                }
                // Lines have no place on a screen.
                part.record_size(AREA.as_size());
                let mut hit_areas = HitAreas::new();
                part.register_hit_areas(&mut hit_areas, |target| target);
                assert!(hit_areas.is_empty());
            }
        };
    }

    test_that_a_click_finds_its_row!(in_a_menu, create_menu(20), MenuTarget::Row);
    test_that_a_click_finds_its_row!(in_a_prompt, create_select(20), SelectTarget::Row);
    test_that_a_click_finds_its_row!(in_a_listing, create_listing(20), ListingTarget::Row);
    test_that_a_click_finds_its_row!(
        in_a_block_list,
        create_block_list(20),
        BlockListTarget::Item
    );
    test_that_a_click_finds_its_row!(in_a_quick_pick, create_quick_pick(20), QuickPickTarget::Row);
    test_that_a_click_finds_its_row!(in_a_checklist, create_checklist(20), ChecklistTarget::Row);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with `error[E0432]: unresolved imports` for the six targets, and
`error[E0599]: no method named register_hit_areas`.

- [ ] **Step 3: Hand out the areas**

The core records them since Task 1. This gives them to the app, as targets.

In `crates/avandar-tui-widgets/src/pick/core.rs`, replace:

```rust

    /// One step up or down. `false` at the end.
```

with:

```rust

    /// Adds the areas of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        to_target: impl FnMut(usize) -> T,
    ) {
        self.drawn_rows.register(hit_areas, to_target);
    }

    /// One step up or down. `false` at the end.
```

In `crates/avandar-tui-widgets/src/pick/menu.rs`, replace:

```rust
    Chosen(A),
```

with:

```rust
    Chosen(A),
}

/// What is under the pointer in a menu.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuTarget {
    /// A row of the menu that was open at the last draw.
    Row(usize),
```

In `crates/avandar-tui-widgets/src/pick/menu.rs`, replace:

```rust

    /// Whether the hint has a row, and the rows of the list.
```

with:

```rust

    /// Adds the area of every row of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(MenuTarget) -> T,
    ) {
        self.list
            .register_hit_areas(hit_areas, |row| to_target(MenuTarget::Row(row)));
    }

    /// Whether the hint has a row, and the rows of the list.
```

In `crates/avandar-tui-widgets/src/pick/select.rs`, replace:

```rust
    Cancelled,
```

with:

```rust
    Cancelled,
}

/// What is under the pointer in a selection prompt.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectTarget {
    /// An answer.
    Row(usize),
```

In `crates/avandar-tui-widgets/src/pick/select.rs`, replace:

```rust

    fn split_rows(&self, size: Size) -> SelectLayout {
```

with:

```rust

    /// Adds the area of every answer of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(SelectTarget) -> T,
    ) {
        self.list
            .register_hit_areas(hit_areas, |row| to_target(SelectTarget::Row(row)));
    }

    fn split_rows(&self, size: Size) -> SelectLayout {
```

In `crates/avandar-tui-widgets/src/pick/listing/state.rs`, replace:

```rust
    Cancelled,
```

with:

```rust
    Cancelled,
}

/// What is under the pointer in a listing.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListingTarget {
    /// A row, with the note below it.
    Row(usize),
```

In `crates/avandar-tui-widgets/src/pick/listing/state.rs`, replace:

```rust

    pub(super) fn split_rows(&self, size: Size) -> ListingLayout {
```

with:

```rust

    /// Adds the area of every row of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(ListingTarget) -> T,
    ) {
        self.list
            .register_hit_areas(hit_areas, |row| to_target(ListingTarget::Row(row)));
    }

    pub(super) fn split_rows(&self, size: Size) -> ListingLayout {
```

In `crates/avandar-tui-widgets/src/pick/listing.rs`, replace:

```rust

pub use state::{ListingOutcome, ListingState};
```

with:

```rust

#[cfg(feature = "mouse")]
pub use state::ListingTarget;
pub use state::{ListingOutcome, ListingState};
```

In `crates/avandar-tui-widgets/src/pick/list.rs`, replace:

```rust
    Chosen(usize),
```

with:

```rust
    Chosen(usize),
}

/// What is under the pointer in a block list.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockListTarget {
    /// An item that can be highlighted.
    Item(usize),
```

In `crates/avandar-tui-widgets/src/pick/list.rs`, replace:

```rust

    /// Whether the hint has a row, and the rows of the list.
```

with:

```rust

    /// Adds the area of every item of the last draw that can be highlighted.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(BlockListTarget) -> T,
    ) {
        self.list
            .register_hit_areas(hit_areas, |item| to_target(BlockListTarget::Item(item)));
    }

    /// Whether the hint has a row, and the rows of the list.
```

In `crates/avandar-tui-widgets/src/pick/quick.rs`, replace:

```rust
    Cancelled,
```

with:

```rust
    Cancelled,
}

/// What is under the pointer in a quick-pick.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickPickTarget {
    /// A choice.
    Row(usize),
```

In `crates/avandar-tui-widgets/src/pick/quick.rs`, replace:

```rust

    fn split_rows(&self, size: Size) -> QuickPickLayout {
```

with:

```rust

    /// Adds the area of every choice of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(QuickPickTarget) -> T,
    ) {
        self.list
            .register_hit_areas(hit_areas, |row| to_target(QuickPickTarget::Row(row)));
    }

    fn split_rows(&self, size: Size) -> QuickPickLayout {
```

In `crates/avandar-tui-widgets/src/pick/checklist.rs`, replace:

```rust
    Cancelled,
```

with:

```rust
    Cancelled,
}

/// What is under the pointer in a checklist.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChecklistTarget {
    /// A row.
    Row(usize),
```

In `crates/avandar-tui-widgets/src/pick/checklist.rs`, replace:

```rust

    fn split_rows(&self, size: Size) -> ChecklistLayout {
```

with:

```rust

    /// Adds the area of every row of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(ChecklistTarget) -> T,
    ) {
        self.list
            .register_hit_areas(hit_areas, |row| to_target(ChecklistTarget::Row(row)));
    }

    fn split_rows(&self, size: Size) -> ChecklistLayout {
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust

pub use checklist::{ChecklistOutcome, ChecklistRow, ChecklistState};
```

with:

```rust

#[cfg(feature = "mouse")]
pub use checklist::ChecklistTarget;
pub use checklist::{ChecklistOutcome, ChecklistRow, ChecklistState};
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use list::{BlockItem, BlockListOutcome, BlockListState};
```

with:

```rust
#[cfg(feature = "mouse")]
pub use list::BlockListTarget;
pub use list::{BlockItem, BlockListOutcome, BlockListState};
#[cfg(feature = "mouse")]
pub use listing::ListingTarget;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
pub use quick::{QuickPickOutcome, QuickPickRow, QuickPickState};
```

with:

```rust
#[cfg(feature = "mouse")]
pub use menu::MenuTarget;
pub use menu::{Menu, MenuDestination, MenuOutcome, MenuRow, MenuSet, MenuState};
#[cfg(feature = "mouse")]
pub use quick::QuickPickTarget;
pub use quick::{QuickPickOutcome, QuickPickRow, QuickPickState};
#[cfg(feature = "mouse")]
pub use select::SelectTarget;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 322 unit tests and 10 in `pick`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): say where the rows of a list are"
```

### Task 12: Finish

**Files:**

- Modify: `crates/avandar-tui-widgets/src/lib.rs`,
  `crates/avandar-tui-widgets/src/pick/mod.rs`,
  `crates/avandar-tui-widgets/README.md`, `README.md`, `docs/widgets.md`,
  `docs/architecture.md`
- Delete: `docs/plans/m11-pick.md`

- [ ] **Step 1: Write the docs**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
//! Lists to choose from.
```

with:

```rust
//! Lists to choose from.
//!
//! | Part | For |
//! | --- | --- |
//! | [`MenuState`] | Menus that open other menus |
//! | [`SelectState`] | A question with a few answers |
//! | [`ListingState`] | A table to look through and search |
//! | [`BlockListState`] | Rows the app wrote, of any height |
//! | [`QuickPickState`] | A short list chosen by its number |
//! | [`ChecklistState`] | Rows to turn on and off, and to add to |
//!
//! [`FilterState`] is a search field for a list the app draws itself.
//!
//! Each of them highlights a row, moves with the keys of its
//! [`ListSettings`](crate::command::ListSettings), and answers what a key asked
//! for. None of them opens, closes or runs anything.
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! With the `mouse` feature, the tabs and the palette say where each of their
//! rows and labels is on the screen.
```

with:

```rust
//! [`pick`] has lists to choose from: menus, a question with a few answers, a
//! listing with a search, a checklist, and rows of any height. With the `clap`
//! feature, menus are made from the definition of a program's commands.
//!
//! With the `mouse` feature, the tabs, the palette and the lists say where each
//! of their rows and labels is on the screen.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
  window from one table of shortcuts.
```

with:

```markdown
  window from one table of shortcuts.
- `pick`: menus, questions, listings with a search, checklists, and lists of rows
  of any height.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
and `register_hit_areas` on the tabs and the palette: where each tab and each
command is on the screen. The umbrella turns it on when both its `mouse` and its
`widgets` are on.
```

with:

```markdown
and `register_hit_areas` on the tabs, the palette and the lists: where each tab
and each row is on the screen. The umbrella turns it on when both its `mouse`
and its `widgets` are on.

The `clap` feature makes menus from the definition of a
[clap](https://docs.rs/clap) program.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown

## License
```

with:

````markdown

## Lists to choose from

A listing is data that prints itself, and a state for someone who looks through
it. So one value serves an app's screen and its output in a pipe.

```rust
use avandar_tui_widgets::pick::{
    Listing, ListingColumn, ListingOutcome, ListingRow, ListingState,
};
use avandar_tui_widgets::style::WidthLimit;
use avandar_tui_widgets::{Palette, Role, Theme};
use crossterm::event::{KeyCode, KeyEvent};

let columns = ["order", "state"].map(|header| ListingColumn {
    header: header.to_owned(),
    paint: Role::Muted.into(),
});
let rows = [["tea", "paid"], ["coffee", "open"]]
    .map(|cells| ListingRow::new(cells[0], cells.map(str::to_owned).to_vec()));
let listing = Listing::new("Orders", columns.to_vec(), rows.to_vec());

let plain = Theme::from_palette(Palette::NoColor);
let printed: Vec<String> = listing
    .to_lines(WidthLimit::Natural, &plain)
    .iter()
    .map(ToString::to_string)
    .collect();
assert_eq!(printed[0], "Orders 2 rows");

let mut state = ListingState::new(listing);
for letter in "/cof".chars() {
    let _ = state.handle_key(&KeyEvent::from(KeyCode::Char(letter)));
}
// The first Enter keeps what the search found, the second chooses.
let _ = state.handle_key(&KeyEvent::from(KeyCode::Enter));
let outcome = state.handle_key(&KeyEvent::from(KeyCode::Enter));
assert_eq!(outcome, ListingOutcome::Chosen("coffee"));
```

## License
````

In `README.md`, replace:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets` | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals and a status line |
```

with:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets`, with `clap` for more | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals, a status line, and menus and lists to choose from |
```

Run `grep -c 'except flags' README.md` and require exactly `1`.

In `docs/widgets.md`, replace:

```markdown

## The mouse
```

with:

```markdown

## Lists to choose from

`pick` has the lists of an app. Which one to take depends on what someone does
with it:

| Part | For | A row that is chosen |
| --- | --- | --- |
| `MenuState` | Menus that open other menus | A submenu opens inside the part. An action goes to the app. |
| `SelectState` | One question with a few answers, each with a line of detail if it needs one | Is the answer |
| `ListingState` | A table to look through and search, in groups | Gives its key to the app, or shows why not |
| `BlockListState` | Rows the app wrote, each of one or more lines | Is a position |
| `QuickPickState` | A short list in a window, chosen by its number | Is the answer |
| `ChecklistState` | Rows to turn on and off, and to add to | Is checked. Enter gives all checked ones. |

`FilterState` is the search field alone, for a list the app draws itself.

### What they share

- **Keys** come from the table in a part's `ListSettings`, `one_handed()` by
  default. `default_settings()` gives a part's own settings to change.
- **A page** is what was on the screen at the last draw, and at least one row.
  Paging and the wheel stop at the ends. Steps go around only with
  `with_wrapping`.
- **A digit** highlights a row, or chooses it in a quick-pick. Rows after the
  ninth have no digit.
- **The highlighted row is always on the screen**, whatever the height. A row
  taller than the list is scrolled line by line.
- **In a small window** the list keeps a row, then the title or the search field
  gets one, then the hint, and headings last.
- **Backspace and Esc** come back as an outcome when the part has no use for
  them, and the app decides whether that closes anything. Held down, they and
  Enter count once.
- **After other data**, `replace_*` keeps the highlight: a listing by the row's
  key, a menu by its position in each menu, the others by position.

### Menus

A `MenuSet` is a table of menus by id, and rows name the menu they open. An app
checks in a test that `missing_submenus` is empty.

`MenuState` remembers the highlighted row of every menu on the way, so going
back lands where one came from. Opening a menu that is already on the way goes
back to it. `breadcrumb` and `path` say where someone is.

With the `clap` feature, `clap_subcommands` lists the commands of a `clap`
program at a path, so an app makes its menus from the definition it parses with.
A test compares the actions of its menus with `clap_leaf_paths`, and a new
command cannot be missing from the menus. Hidden commands are in neither.

### A listing on the screen and in a pipe

A `Listing` is data: columns, groups, and rows with a cell per column.

- `ListingState` is someone looking through it. `/` starts a search. Enter keeps
  what was found, Esc drops it.
- `to_lines` prints it. With `WidthLimit::Natural` nothing is cut, so a program
  can give the same listing to a pipe.

A row's `answer` says what Enter does: give the row's key to the app, refuse
with a reason, or nothing. A reason shows below the list until the next key, and
`refuse` shows one the app found itself. A row's `note` takes a line of its own,
and the search reads it too.

The search keeps the rows that have every word typed, in any order and case, in
the group, the cells or the note. Rows keep their group while someone searches,
and a group without a match goes away.

### Rows of different heights

`BlockListState` takes a `BlockItem` for each row, with the lines the app made
for the width it has. An item that is not selectable, a heading for one, is
shown together with the item below it. Items are cut at the edge of the list
only when a single one is taller than it.

## The mouse
```

In `docs/widgets.md`, replace:

```markdown
| `PaletteState` | `PaletteTarget::Row(row)` | `highlight_row(row)`, and `apply(Motion::Open)` when a click is to choose |
```

with:

```markdown
| `PaletteState` | `PaletteTarget::Row(row)` | `highlight_row(row)`, and `apply(Motion::Open)` when a click is to choose |
| The lists of `pick` | `MenuTarget::Row(row)` and so on, one type for each | The same two |
```

In `docs/architecture.md`, replace:

```markdown
| `vt100` | The emulator behind a terminal pane, and optional mouse surfaces over one, enabled by the mouse crate's `vt100` feature. |
```

with:

```markdown
| `vt100` | The emulator behind a terminal pane, and optional mouse surfaces over one, enabled by the mouse crate's `vt100` feature. |
| `clap` | The definition of a program's commands, enabled only by the widgets crate's `clap` feature, which makes menus from it. |
```

In `docs/architecture.md`, replace:

```markdown
| `command` | Chords and motions, vim's counts, Alt keys, an app's key layers, the palette, shortcuts and help |
```

with:

```markdown
| `command` | Chords and motions, vim's counts, Alt keys, an app's key layers, the palette, shortcuts and help |
| `pick` | Menus, questions, listings, checklists and other lists to choose from |
```

In `docs/architecture.md`, replace:

```markdown

A part that is clicked also remembers where it drew each of its things, in
```

with:

```markdown

The lists of `pick` have one core, `pick/core.rs`. It knows how many lines each
row takes, and keeps the highlighted row, the scroll position and the areas of
the last draw. A list brings its data, its answers and its look, so paging and
scrolling cannot differ from one list to the next.

A part that is clicked also remembers where it drew each of its things, in
```

In `docs/architecture.md`, replace:

```markdown
| `ratatui-mouse` | `HitAreas`, behind the feature `mouse`. The tabs and the palette add where their labels and rows are. |
```

with:

```markdown
| `ratatui-mouse` | `HitAreas`, behind the feature `mouse`. The tabs, the palette and the lists add where their labels and rows are. |
| `clap` | The definition of a program's commands, behind the feature `clap`. Its `Command` is in public signatures. |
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
lints with Rust 1.88, the other two with stable. The crate has at least 322 unit tests
and 25 doc tests. Fix what they report, then run all of them again.

- [ ] **Step 3: Know why no terminal layer runs**

The lists read keys `m10-keys` proved, draw glyphs `m4-style` measured, and hand
out areas the way `m10-widget-lab` clicked them. Layers 3 to 7 have nothing new
to prove here. `m12-form` runs all of them for the whole crate, with a listing
in its form.

- [ ] **Step 4: Delete this plan and commit**

```sh
git rm docs/plans/m11-pick.md
git add README.md docs crates/avandar-tui-widgets
git commit -m "docs(widgets): describe the lists to choose from"
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.
