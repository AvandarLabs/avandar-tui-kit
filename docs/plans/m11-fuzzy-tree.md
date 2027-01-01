# `m11-fuzzy-tree` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a fuzzy picker to the `pick` family of `avandar-tui-widgets`, a
tree of files, and a walk that reads the entries of a tree from the disk.

**Architecture:** The matcher finds the words of a query in a text itself, one
character per grapheme cluster, and `nucleo-matcher` only scores what it found.
The picker is the list core of `m11-pick` with a field above it. The tree works
out its rows from a flat list of paths, moves in those rows, and hands them to
`tui-tree-widget` to draw. Neither reads the disk: the walk does, behind a
feature of its own.

**Tech Stack:** Rust 1.88, `ratatui` 0.30, `crossterm` 0.29, and behind three new
features `nucleo-matcher` 0.3, `tui-tree-widget` 0.24 and `walkdir` 2.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M11](../specs/roadmap.md#m11-widgets-pick-and-tree), and of
the widgets spec:
[rules for every part](../specs/avandar-tui-widgets.md#rules-for-every-part),
[what every list part has](../specs/avandar-tui-widgets.md#what-every-list-part-has),
[the fuzzy picker](../specs/avandar-tui-widgets.md#the-fuzzy-picker),
[the tree](../specs/avandar-tui-widgets.md#the-tree),
[the walker](../specs/avandar-tui-widgets.md#the-walker) and the
[test plan](../specs/avandar-tui-widgets.md#test-plan).

---

## Before you start

This slice needs `m11-pick`. It has landed when this passes:

```sh
cargo test -p avandar-tui-widgets --all-features
```

Expected: every test passes, at least 322 unit tests and 25 doc tests among them.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `src/pick/core.rs` has `ListCore`, `RowLines`, `ListKey`, `find_first_press` and `split_height`, and `src/pick/view.rs` has `stack_lines`, `finish_row` and `last_row` | `grep -n 'pub fn\|pub struct\|pub enum' crates/avandar-tui-widgets/src/pick/core.rs crates/avandar-tui-widgets/src/pick/view.rs` | Follow the new names. Stop and report when a method of `ListCore` is gone. |
| `FilterState` in `src/pick/filter.rs` draws its field in `to_line` and finds the cursor in `cursor_position` | `grep -n 'fn ' crates/avandar-tui-widgets/src/pick/filter.rs` | Task 2 takes those two bodies out. Take them from where they are. |
| `src/style/precompose.rs` has `compose(letter, mark)`, private to `style` | `grep -n 'fn compose' crates/avandar-tui-widgets/src/style/precompose.rs` | Make whatever joins a letter and a mark visible in the crate |
| `src/draw.rs` has `DrawnAreas`, and `src/layout/scroll.rs` has `first_row_to_show` and `scroll_offset_by` | `grep -rn 'struct DrawnAreas\|fn first_row_to_show\|fn scroll_offset_by' crates/avandar-tui-widgets/src` | Follow the new names |
| `WidgetsError` has `WalkFailed { path, source }` | `grep -n -A 6 'WalkFailed' crates/avandar-tui-widgets/src/error.rs` | Stop: `m4-style` adds every error of the crate |
| `tests/pick.rs` has `for_each_part!` and `test_that_a_click_finds_its_row!` | `grep -n 'macro_rules' crates/avandar-tui-widgets/tests/pick.rs` | Stop: `m11-pick` has not landed |
| In `docs/widgets.md` the chapter `Lists to choose from` ends with `Rows of different heights`, and `The mouse` is the last chapter | `grep -n '^##' docs/widgets.md` | Put the new parts in the same order |

## Interfaces

### Consumes

The items of the first five rows above. From `command`: `KeyChord`, `Motion`,
`MotionTable`, `ListSettings`, `is_press`, and `row_start_spans` and
`row_start_width` of the private `command::row`. `input::LineEditor`. From
`style`: `Theme`, `Role`, `Paint`, `truncate_to_width`. From `ratatui-mouse`:
`HitAreas`.

### Produces

`avandar_tui_widgets::pick` re-exports the items of the first block, behind the
feature `fuzzy`:

```rust
// pick/fuzzy.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyItem<T> {
    pub data: T,
    pub text: String,
    pub group: Option<String>,
    pub paint: Option<Paint>,
}
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyWords {
    pub prompt: String,
    pub of: String,
    pub no_items: String,
    pub no_match: String,
}
impl Default for FuzzyWords;
impl FuzzyWords {
    pub fn with_prompt(self, prompt: impl Into<String>) -> Self;
    pub fn with_of(self, of: impl Into<String>) -> Self;
    pub fn with_no_items(self, no_items: impl Into<String>) -> Self;
    pub fn with_no_match(self, no_match: impl Into<String>) -> Self;
}

// pick/fuzzy/matcher.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatch {
    pub score: u32,
    pub ranges: Vec<Range<usize>>,
}
#[derive(Clone)]
pub struct FuzzyMatcher { /* private */ }
impl Default for FuzzyMatcher;
impl FuzzyMatcher {
    pub fn new() -> Self;
    pub fn find(&mut self, text: &str, query: &str) -> Option<FuzzyMatch>;
}
impl Debug for FuzzyMatcher;

// pick/fuzzy/state.rs
#[derive(Clone)]
pub struct FuzzyState<T> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FuzzyOutcome {
    Ignored,
    Consumed,
    Chosen(usize),
    Cancelled,
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FuzzyTarget {
    Item(usize),
}
impl<T> FuzzyState<T> {
    pub fn new(title: impl Into<String>, items: Vec<FuzzyItem<T>>) -> Self;
    pub fn with_query(self, query: impl Into<String>) -> Self;
    pub fn with_words(self, words: FuzzyWords) -> Self;
    pub fn default_settings() -> ListSettings;
    pub fn with_settings(self, settings: ListSettings) -> Self;
    pub fn replace_items(&mut self, items: Vec<FuzzyItem<T>>);
    pub fn reload_items(&mut self, items: Vec<FuzzyItem<T>>);
    pub fn items(&self) -> &[FuzzyItem<T>];
    pub fn highlighted_item(&self) -> Option<&FuzzyItem<T>>;
    pub fn query(&self) -> &str;
    pub const fn num_matches(&self) -> usize;
    pub fn highlighted_row(&self) -> Option<usize>;
    pub fn highlight_row(&mut self, item: usize) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> FuzzyOutcome;
    pub fn handle_paste(&mut self, text: &str) -> FuzzyOutcome;
    pub fn apply(&mut self, motion: Motion) -> FuzzyOutcome;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub const fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub const fn page_rows(&self) -> u16;
    pub fn record_size(&mut self, size: Size);
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<U>(&self, hit_areas: &mut HitAreas<U>, to_target: impl FnMut(FuzzyTarget) -> U);
}
impl<T> Debug for FuzzyState<T>;
```

`avandar_tui_widgets::tree` re-exports the items of the second, behind `tree`,
and those of `walk.rs` behind `tree-walk`:

```rust
// tree/kind.rs
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    Directory,
    Program,
    Document,
    Data,
    Media,
    Archive,
    Other,
}
pub fn file_kind(path: &Path, is_directory: bool) -> FileKind;
pub fn is_hidden_below(path: &Path, root: &Path) -> bool;
pub fn parent_within(root: &Path, ceiling: &Path) -> Option<PathBuf>;

// tree/build.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub is_directory: bool,
    pub is_hidden: bool,
    pub paint: Option<Paint>,
}
impl TreeEntry {
    pub const fn new(path: PathBuf, is_directory: bool) -> Self;
}

// tree/settings.rs
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeMotion {
    Up(u16),
    Down(u16),
    PageUp,
    PageDown,
    Start,
    End,
    Collapse,
    Expand,
    Toggle,
    FirstSibling,
    LastSibling,
    Open,
}
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct TreeSettings {
    pub keys: MotionTable<TreeMotion>,
    pub ceiling: Option<PathBuf>,
    pub is_showing_hidden: bool,
}
impl Default for TreeSettings;
impl TreeSettings {
    pub fn with_keys(self, keys: MotionTable<TreeMotion>) -> Self;
    pub fn with_ceiling(self, ceiling: impl Into<PathBuf>) -> Self;
    pub const fn with_showing_hidden(self, is_showing_hidden: bool) -> Self;
}

// tree/state.rs
#[derive(Debug)]
pub struct TreeState { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeOutcome {
    Ignored,
    Consumed,
    Chosen(PathBuf),
    ParentChosen(PathBuf),
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeTarget {
    Row(PathBuf),
}
impl TreeState {
    pub fn new(root: PathBuf, entries: Vec<TreeEntry>, settings: TreeSettings) -> Self;
    pub fn root(&self) -> &Path;
    pub fn set_root(&mut self, root: PathBuf);
    pub fn replace_entries(&mut self, entries: Vec<TreeEntry>);
    pub fn set_showing_hidden(&mut self, is_showing_hidden: bool);
    pub fn reveal(&mut self, path: &Path) -> bool;
    pub fn collapse_all(&mut self);
    pub fn highlighted_path(&self) -> Option<&Path>;
    pub fn highlight_path(&mut self, path: &Path) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> TreeOutcome;
    pub fn apply(&mut self, motion: TreeMotion) -> TreeOutcome;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub const fn page_rows(&self) -> u16;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(&self, hit_areas: &mut HitAreas<T>, to_target: impl FnMut(TreeTarget) -> T);
}

// tree/walk.rs
#[non_exhaustive]
#[derive(Debug, Clone, Default)]
pub struct WalkSettings {
    pub should_include_hidden: bool,
    pub skipped_directories: Vec<String>,
    pub max_depth: Option<usize>,
}
impl WalkSettings {
    pub const fn with_hidden(self, should_include_hidden: bool) -> Self;
    pub fn with_skipped_directories(self, skipped_directories: Vec<String>) -> Self;
    pub const fn with_max_depth(self, max_depth: usize) -> Self;
}
#[derive(Debug, Default)]
pub struct WalkReport {
    pub entries: Vec<TreeEntry>,
    pub errors: Vec<WidgetsError>,
}
pub fn walk(roots: &[PathBuf], settings: &WalkSettings) -> WalkReport;
```

`avandar-tui-kit` gets the features `fuzzy`, `tree` and `tree-walk`. Each turns
on `widgets` and the crate's own feature of that name.

Several functions are `const fn` where the spec does not show it, because the
lint `missing_const_for_fn` asks for it. No caller sees a difference.

Inside the crate, for later slices:

```rust
// pick::filter
pub(super) fn field_to_line(field: &LineEditor, prefix: &str, width: u16, theme: &Theme) -> Line<'static>;
pub(super) fn field_cursor(field: &LineEditor, prefix: &str, area: Rect) -> Option<Position>;

// style::precompose
pub fn compose(letter: char, mark: char) -> Option<char>;
```

## Files

All paths but the last six are in `crates/avandar-tui-widgets/`. `matcher.rs`,
both `state.rs`, `kind.rs`, `build.rs` and `walk.rs` have their unit tests in
`{file}/tests.rs`. The other files are tested through their part.

| File | Create or change | What it holds |
| --- | --- | --- |
| `src/lib.rs`, `src/pick/mod.rs`, `src/tree/mod.rs` | Change, change, create | The new modules and their re-exports |
| `src/style/mod.rs`, `src/style/precompose.rs` | Change | `compose`, visible in the crate |
| `src/pick/fuzzy.rs` | Create | An item and the words of a picker |
| `src/pick/fuzzy/matcher.rs` | Create | Where a query is in a text, and how well it fits |
| `src/pick/fuzzy/body.rs` | Create | The order of the matches, and the headings between them |
| `src/pick/fuzzy/state.rs`, `view.rs` | Create | The picker |
| `src/pick/filter.rs` | Change | Drawing a field, for the filter and the picker |
| `src/tree/kind.rs` | Create | What a path says of itself: its kind, whether it is hidden, what is above it |
| `src/tree/build.rs` | Create | From a flat list of paths to directories, and to rows |
| `src/tree/settings.rs` | Create | The motions of a tree, their keys, and its settings |
| `src/tree/state.rs`, `state/motion.rs` | Create | The tree, and moving in it |
| `src/tree/view.rs` | Create | The styled rows, given to `tui-tree-widget` |
| `src/tree/walk.rs` | Create | Entries from the disk |
| `examples/fuzzy_speed.rs` | Create | How long a key takes over 50,000 paths |
| `tests/tree.rs` | Create | What a tree promises on a screen |
| `tests/pick.rs`, `tests/settings.rs`, `tests/redacted_debug.rs` | Change | The picker keeps the rules of every list, and the new settings |
| `Cargo.toml`, `README.md` | Change | The features, and an example |
| `Cargo.toml` (root), `crates/avandar-tui-kit/Cargo.toml` | Change | The dependencies, and the umbrella's features |
| `crates/avandar-tui-kit/tests/widgets.rs` | Change | The umbrella's features work |
| `docs/widgets.md`, `docs/architecture.md`, `README.md` | Change | The guide, the family, the crate table |

## Rules for this slice

- No type of `nucleo-matcher`, `tui-tree-widget` or `walkdir` is in a public
  signature.
- Only `src/tree/walk.rs` reads the disk.
- Paths in tests are made with `PathBuf`, and the tests of the walk make their
  own directory: they run on Windows too.
- What a person typed is in no `Debug`, and neither is what they typed it to
  find.
- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply.
- Private items of a task may be used only by the next one, so `cargo test` may
  warn about unused code before Task 6. After it nothing does.

## Tasks

### Task 1: The matcher

**Files:**

- Create: `src/pick/fuzzy.rs`, `src/pick/fuzzy/matcher.rs`,
  `src/pick/fuzzy/matcher/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/avandar-tui-kit/Cargo.toml`,
  `crates/avandar-tui-kit/tests/widgets.rs`, and in
  `crates/avandar-tui-widgets/` `Cargo.toml`, `src/pick/mod.rs`,
  `src/style/mod.rs`, `src/style/precompose.rs`

- [ ] **Step 1: Write the failing tests, and add the feature**

In `Cargo.toml`, before:

```toml
# Grapheme boundaries for mouse selection over app-held text; already used by ratatui.
```

add:

```toml
# Scores what the fuzzy picker finds, behind the widgets crate's `fuzzy` feature.
# The clusters it is given are cut by the crate itself.
nucleo-matcher = { version = "0.3", default-features = false, features = ["unicode-casefold", "unicode-normalization"] }
```

Append to `crates/avandar-tui-kit/tests/widgets.rs`:

```rust
#[cfg(feature = "fuzzy")]
#[test]
fn umbrella_fuzzy_finds_a_word_across_separators() {
    use avandar_tui_kit::widgets::pick::FuzzyMatcher;

    let found = FuzzyMatcher::new().find("roadmap-spec.md", "mapspec");
    assert_eq!(found.map(|found| found.ranges.len()), Some(2));
}
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
# A part of `widgets` that brings a dependency of its own.
clap = ["widgets", "avandar-tui-widgets/clap"]
```

with:

```toml
# Parts of `widgets` that bring a dependency of their own.
clap = ["widgets", "avandar-tui-widgets/clap"]
fuzzy = ["widgets", "avandar-tui-widgets/fuzzy"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
clap = ["dep:clap"]
```

with:

```toml
clap = ["dep:clap"]
# The fuzzy picker.
fuzzy = ["dep:nucleo-matcher"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
clap = { workspace = true, optional = true }
```

with:

```toml
clap = { workspace = true, optional = true }
nucleo-matcher = { workspace = true, optional = true }
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub mod filter;
```

with:

```rust
pub mod filter;
#[cfg(feature = "fuzzy")]
pub mod fuzzy;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use filter::{FilterOutcome, FilterState};
```

with:

```rust
pub use filter::{FilterOutcome, FilterState};
#[cfg(feature = "fuzzy")]
pub use fuzzy::{FuzzyMatch, FuzzyMatcher};
```

Create `crates/avandar-tui-widgets/src/pick/fuzzy.rs`:

```rust
//! A field and the items its text finds, the best match first.

mod matcher;

pub use matcher::{FuzzyMatch, FuzzyMatcher};
```

Create `crates/avandar-tui-widgets/src/pick/fuzzy/matcher/tests.rs`:

```rust
//! What is found, where, and which of two finds is better.

use super::FuzzyMatcher;

/// The pieces of `text` that `query` highlights.
fn find<'a>(text: &'a str, query: &str) -> Option<Vec<&'a str>> {
    let found = FuzzyMatcher::new().find(text, query)?;
    Some(found.ranges.into_iter().map(|range| &text[range]).collect())
}

fn score(text: &str, query: &str) -> u32 {
    let found = FuzzyMatcher::new().find(text, query);
    found.expect("a match").score
}

#[test]
fn every_word_is_one_run_in_any_order() {
    let text = "notes/roadmap.md";
    assert_eq!(find(text, "map notes"), Some(vec!["notes", "map"]));
    assert_eq!(find(text, "road roadmap"), Some(vec!["roadmap"]));
    assert_eq!(find(text, "rdmp"), None);
    assert_eq!(find(text, "roadmap plan"), None);
}

#[test]
fn separators_count_nowhere() {
    let text = "ann-roadmap_spec.md";
    assert_eq!(find(text, "roadmapspec"), Some(vec!["roadmap", "spec"]));
    assert_eq!(find(text, "ro-ad map.sp"), Some(vec!["roadmap", "sp"]));
    for nothing in ["", "  ", "- _", "..."] {
        assert_eq!(find(text, nothing), Some(Vec::new()));
        assert_eq!(score(text, nothing), 0);
    }
}

#[test]
fn case_counts_once_the_query_has_a_capital() {
    assert_eq!(find("README and notes", "readme"), Some(vec!["README"]));
    assert_eq!(find("README and notes", "README"), Some(vec!["README"]));
    assert_eq!(find("README and notes", "README Notes"), None);
    assert_eq!(find("\u{416}ук", "\u{436}ук"), Some(vec!["\u{416}ук"]));
}

#[test]
fn accents_count_once_the_query_has_one() {
    let decomposed = "re\u{301}sume\u{301}.md";
    for text in ["r\u{E9}sum\u{E9}.md", decomposed] {
        let whole = &text[..text.len() - ".md".len()];
        assert_eq!(find(text, "resume"), Some(vec![whole]));
        assert_eq!(find(text, "r\u{E9}sum\u{E9}"), Some(vec![whole]));
        assert_eq!(find(text, decomposed), Some(vec![whole, "md"]));
        assert_eq!(find(text, "r\u{E9}sume"), None);
    }
    assert_eq!(find("resume.md", "r\u{E9}sum\u{E9}"), None);
}

#[test]
fn what_is_highlighted_is_whole_clusters_of_the_text() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let text = format!("Cafe\u{301}-{family}_menu \u{65E5}\u{672C}\u{8A9E}.md");
    assert_eq!(find(&text, "cafe"), Some(vec!["Cafe\u{301}"]));
    assert_eq!(find(&text, "menu"), Some(vec!["menu"]));
    let across = format!("fe{family}me");
    let pieces = vec!["fe\u{301}", family, "me"];
    assert_eq!(find(&text, &across), Some(pieces));
    let last = "\u{8A9E}md";
    assert_eq!(find(&text, last), Some(vec!["\u{8A9E}", "md"]));
    // Two flags start with different letters of a flag.
    let flags = "\u{1F1EB}\u{1F1F7}\u{1F1E9}\u{1F1EA}";
    assert_eq!(find(flags, &flags[8..]), Some(vec![&flags[8..]]));
}

#[test]
fn a_word_may_start_with_digits_and_end_a_text() {
    assert_eq!(
        find("2026-12-plan.md", "202612plan").map(|found| found.len()),
        Some(3)
    );
    assert_eq!(find("x12ab", "12ab"), Some(vec!["12ab"]));
    assert_eq!(find("n\u{E9} foo", "foo"), Some(vec!["foo"]));
    assert_eq!(find("n\u{E9}", "\u{E9}"), Some(vec!["\u{E9}"]));
}

#[test]
fn the_run_that_fits_best_is_the_one_highlighted() {
    for text in ["explanation/plan.md", "\u{E9}xplanation/plan.md"] {
        let found = FuzzyMatcher::new().find(text, "plan").expect("a match");
        assert_eq!(found.ranges[0].start, text.len() - "plan.md".len());
    }
    let first = FuzzyMatcher::new()
        .find("plan/plan", "plan")
        .expect("a match");
    assert_eq!(first.ranges.first(), Some(&(0..4)));
}

#[test]
fn a_better_fit_scores_higher() {
    assert!(score("notes/plan.md", "plan") > score("notes/explanation.md", "plan"));
    assert!(score("nucleoMatcher", "matcher") > score("nucleomatcher", "matcher"));
    assert_eq!(score("plan", "plan"), score("n\u{E9}/plan", "plan"));
    assert!(score("roadmap", "roadmap") > score("roadmap", "road"));
}

#[test]
fn one_matcher_takes_other_queries_and_texts() {
    let mut matcher = FuzzyMatcher::default();
    let mut starts = |text: &str, query: &str| {
        let found = matcher.find(text, query)?;
        Some(found.ranges.first().map(|range| range.start))
    };
    assert_eq!(starts("one two", "TWO"), None);
    assert_eq!(starts("one two", "two"), Some(Some(4)));
    assert_eq!(starts("two", "two"), Some(Some(0)));
    assert_eq!(starts("", "two"), None);
    assert_eq!(starts("", ""), Some(None));
}

#[test]
fn a_very_long_query_or_text_is_no_problem() {
    let text = "a".repeat(5000);
    assert_eq!(find(&text, &text[..1024]), Some(vec![&text[..1024]]));
    assert_eq!(find(&text, &text[..1025]), None);
    assert_eq!(find("a", &text[..1024]), None);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `matcher` ``.
`Cargo.lock` gets `nucleo-matcher`.

- [ ] **Step 3: Write the matcher**

nucleo has a search of its own, and version 0.3.1 gets three things wrong. In a
text outside ASCII it misses a run at the very end. It misses a word that starts
with two digits, a date for one. In a text outside ASCII it takes the first run
and not the best. So this code finds every run itself, and asks nucleo only for
the score of each, in a slice that starts one character before the run and ends
one after it. The tests of this step have a case for each of the three.

In `crates/avandar-tui-widgets/src/style/precompose.rs`, replace:

```rust
pub(super) fn compose(letter: char, mark: char) -> Option<char> {
```

with:

```rust
pub fn compose(letter: char, mark: char) -> Option<char> {
```

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
mod precompose;
```

with:

```rust
pub(crate) mod precompose;
```

Create `crates/avandar-tui-widgets/src/pick/fuzzy/matcher.rs`:

```rust
//! Finding the words of a query in a text, and scoring how well each fits.
//!
//! The runs are found here, and nucleo only scores them. Its own search misses
//! a run at the end of a text outside ASCII, and a word that starts with two
//! digits, a date for one.

use std::fmt::{self, Debug, Formatter};
use std::ops::Range;

use nucleo_matcher::{Config, Matcher, Utf32Str, chars};
use unicode_segmentation::UnicodeSegmentation;

use crate::style::precompose::compose;

#[cfg(test)]
mod tests;

/// The longest word that is looked for. nucleo counts a score in 16 bits.
const MAX_WORD_CLUSTERS: usize = 1024;

/// Where a query was found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatch {
    /// Higher is better. Comparable within one query only.
    pub score: u32,
    /// Byte ranges of the text to highlight, in order, on cluster boundaries.
    pub ranges: Vec<Range<usize>>,
}

/// Scores texts against a query. Keeps its scratch memory between calls.
///
/// Each word of the query has to be in the text as one run, in any order. Case
/// counts once the query has a capital, and accents once it has one. `-`, `_`
/// and `.` count nowhere.
///
/// ```
/// use avandar_tui_widgets::pick::FuzzyMatcher;
///
/// let mut matcher = FuzzyMatcher::new();
/// let found = matcher.find("roadmap-spec.md", "roadmapspec").unwrap();
/// assert_eq!(found.ranges, [0..7, 8..12]);
/// assert_eq!(matcher.find("roadmap-spec.md", "rspec"), None);
/// ```
#[derive(Clone)]
pub struct FuzzyMatcher {
    scorer: Matcher,
    query: Query,
    text: SearchedText,
}

/// The words of a query, ready to compare.
#[derive(Clone, Default)]
struct Query {
    text: String,
    /// One character per cluster, without separators.
    words: Vec<Vec<char>>,
    has_capital: bool,
    has_accent: bool,
}

/// A text, one character per cluster and without separators.
#[derive(Clone, Default)]
struct SearchedText {
    /// As written, with a space after the last one.
    characters: Vec<char>,
    /// As the query compares them, without that space.
    folded: Vec<char>,
    /// Where each is in the text.
    clusters: Vec<Range<usize>>,
}

impl Default for FuzzyMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FuzzyMatcher {
    /// A matcher that has seen no text.
    #[must_use]
    pub fn new() -> Self {
        Self {
            scorer: Matcher::new(Config::DEFAULT.match_paths()),
            query: Query::default(),
            text: SearchedText::default(),
        }
    }

    /// `None` when a word of `query` is not in `text`, or longer than 1024
    /// characters. An empty query matches everything with a score of 0.
    pub fn find(&mut self, text: &str, query: &str) -> Option<FuzzyMatch> {
        if self.query.text != query {
            self.query = Query::new(query);
            self.scorer.config.ignore_case = !self.query.has_capital;
            self.scorer.config.normalize = !self.query.has_accent;
        }
        let mut score = 0;
        let mut found = Vec::new();
        if !self.query.words.is_empty() {
            self.text.read(text, &self.query);
        }
        for word in &self.query.words {
            let (word_score, start) = self.text.find_best_run(word, &mut self.scorer)?;
            score += u32::from(word_score);
            found.extend(start..start + word.len());
        }
        Some(FuzzyMatch {
            score,
            ranges: self.text.to_byte_ranges(found),
        })
    }
}

/// The name only: the scratch memory holds the last query.
impl Debug for FuzzyMatcher {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FuzzyMatcher")
            .finish_non_exhaustive()
    }
}

impl Query {
    fn new(text: &str) -> Self {
        let words: Vec<Vec<char>> = text
            .split_whitespace()
            .map(|word| {
                let characters = word.graphemes(true).map(cluster_to_character);
                characters.filter(|one| !is_separator(*one)).collect()
            })
            .filter(|word: &Vec<char>| !word.is_empty())
            .collect();
        let is_any = |has: fn(char) -> bool| words.iter().flatten().any(|one| has(*one));
        Self {
            text: text.to_owned(),
            has_capital: is_any(chars::is_upper_case),
            has_accent: is_any(|one| chars::normalize(one) != one),
            words,
        }
    }

    /// `character` as it is compared: small unless the query has a capital,
    /// and without its accent unless the query has one.
    fn fold(&self, character: char) -> char {
        let letter = if self.has_accent || character.is_ascii() {
            character
        } else {
            chars::normalize(character)
        };
        if self.has_capital {
            letter
        } else if letter.is_ascii() {
            letter.to_ascii_lowercase()
        } else {
            chars::to_lower_case(letter)
        }
    }
}

impl SearchedText {
    /// Takes `text` in place of the one before.
    fn read(&mut self, text: &str, query: &Query) {
        self.characters.clear();
        self.folded.clear();
        self.clusters.clear();
        let mut push = |character: char, start: usize, length: usize| {
            if !is_separator(character) {
                self.characters.push(character);
                self.folded.push(query.fold(character));
                self.clusters.push(start..start + length);
            }
        };
        if text.is_ascii() {
            for (offset, byte) in text.bytes().enumerate() {
                push(char::from(byte), offset, 1);
            }
        } else {
            for (offset, cluster) in text.grapheme_indices(true) {
                push(cluster_to_character(cluster), offset, cluster.len());
            }
        }
        self.characters.push(' ');
    }

    /// The score and the start of the run of `word` that fits best, the first
    /// one of equals.
    fn find_best_run(&self, word: &[char], scorer: &mut Matcher) -> Option<(u16, usize)> {
        if word.len() > MAX_WORD_CLUSTERS {
            return None;
        }
        let runs = self.folded.windows(word.len()).enumerate();
        let mut best = None;
        let mut last_start = None;
        for (start, _) in runs.filter(|(_, run)| *run == word) {
            // In a row of equal letters only the first run can start a word.
            let is_repeat = start > 0 && last_start == Some(start - 1);
            last_start = Some(start);
            if is_repeat {
                continue;
            }
            let score = self.score_run(word, start, scorer);
            if best.is_none_or(|(best_score, _)| score > best_score) {
                best = Some((score, start));
            }
        }
        best
    }

    /// nucleo looks at the character before a run, and has to have one after
    /// it to find it.
    fn score_run(&self, word: &[char], start: usize, scorer: &mut Matcher) -> u16 {
        let run = &self.characters[start.saturating_sub(1)..=start + word.len()];
        scorer
            .substring_match(Utf32Str::Unicode(run), Utf32Str::Unicode(word))
            .unwrap_or_default()
    }

    /// Where the characters at `positions` are in the text. Neighbors are one
    /// range.
    fn to_byte_ranges(&self, mut positions: Vec<usize>) -> Vec<Range<usize>> {
        positions.sort_unstable();
        positions.dedup();
        let mut ranges: Vec<Range<usize>> = Vec::new();
        for position in positions {
            let cluster = &self.clusters[position];
            match ranges.last_mut() {
                Some(range) if range.end == cluster.start => range.end = cluster.end,
                _ => ranges.push(cluster.clone()),
            }
        }
        ranges
    }
}

/// What a cluster counts as: its first character, with the marks after it as
/// far as one character holds them all.
fn cluster_to_character(cluster: &str) -> char {
    let mut characters = cluster.chars();
    let mut letter = characters.next().unwrap_or(' ');
    while let Some(joined) = characters.next().and_then(|mark| compose(letter, mark)) {
        letter = joined;
    }
    letter
}

const fn is_separator(character: char) -> bool {
    matches!(character, '-' | '_' | '.')
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets -p avandar-tui-kit --all-features`

Expected: PASS, at least 332 unit tests, and 3 in `widgets` of the umbrella.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-kit crates/avandar-tui-widgets
git commit -m "feat(widgets): find words in a text and score the match"
```

### Task 2: The fuzzy picker

**Files:**

- Create: `src/pick/fuzzy/body.rs`, `src/pick/fuzzy/state.rs`,
  `src/pick/fuzzy/state/tests.rs`, `src/pick/fuzzy/view.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `src/pick/mod.rs`, `src/pick/fuzzy.rs`, `src/pick/filter.rs`,
  `tests/pick.rs`, `tests/settings.rs`, `tests/redacted_debug.rs`, all in
  `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

The picker joins the parts that `tests/pick.rs` holds to the rules of every
list: a widget draws its lines, a draw changes nothing, and the highlighted row
is on the screen after every motion.

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use fuzzy::{FuzzyMatch, FuzzyMatcher};
```

with:

```rust
pub use fuzzy::{FuzzyItem, FuzzyMatch, FuzzyMatcher, FuzzyOutcome, FuzzyState, FuzzyWords};
```

Create `crates/avandar-tui-widgets/src/pick/fuzzy/state/tests.rs`:

```rust
//! Typing, the order of what is found, moving, and the rows on the screen.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};
use ratatui::style::{Color, Modifier, Style};

use super::{FuzzyOutcome, FuzzyState};
use crate::command::motion::{ListSettings, Motion, MotionTable};
use crate::pick::fuzzy::{FuzzyItem, FuzzyWords};
use crate::style::theme::{Paint, Palette, Role, Theme};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn create_item(group: &str, text: &str) -> FuzzyItem<usize> {
    FuzzyItem {
        data: text.len(),
        text: text.to_owned(),
        group: (!group.is_empty()).then(|| group.to_owned()),
        paint: None,
    }
}

/// Two groups that take turns, and an item without one.
fn create_items() -> Vec<FuzzyItem<usize>> {
    vec![
        create_item("Projects", "atlas/explanation.md"),
        create_item("Areas", "health/plan.md"),
        create_item("Projects", "atlas/plan.md"),
        create_item("", "loose.md"),
        create_item("Areas", "home/log.md"),
    ]
}

fn create_picker() -> FuzzyState<usize> {
    FuzzyState::new("Files", create_items())
}

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text<T>(picker: &mut FuzzyState<T>, text: &str) {
    for character in text.chars() {
        let outcome = picker.handle_key(&press(KeyCode::Char(character)));
        assert_eq!(outcome, FuzzyOutcome::Consumed);
    }
}

fn draw<T>(picker: &FuzzyState<T>, width: u16, height: u16) -> Vec<String> {
    let lines = picker.to_lines(Size::new(width, height), &PLAIN);
    let texts = lines.iter().map(ToString::to_string);
    texts.map(|text| text.trim_end().to_owned()).collect()
}

/// The items in the order they are shown.
fn order<T: Clone>(picker: &FuzzyState<T>) -> Vec<usize> {
    let mut picker = picker.clone();
    picker.scroll_to_start();
    let mut shown: Vec<usize> = picker.highlighted_row().into_iter().collect();
    while picker.scroll_by(1) == 1 {
        shown.extend(picker.highlighted_row());
    }
    shown
}

#[test]
fn items_are_listed_by_group_under_headings_with_their_counts() {
    let picker = create_picker();
    assert_eq!(order(&picker), [0, 2, 1, 4, 3]);
    let rows = [
        "Files 5 of 5",
        " ›",
        "────────────────────────",
        "Projects · 2",
        "› atlas/explanation.md",
        "  atlas/plan.md",
        "Areas · 2",
        "  health/plan.md",
        "  home/log.md",
        "  loose.md",
        "",
    ];
    assert_eq!(draw(&picker, 24, 11), rows);
}

#[test]
fn a_query_puts_the_best_match_of_each_group_first() {
    let mut picker = create_picker();
    let _ = picker.apply(Motion::End);
    type_text(&mut picker, "plan");
    assert_eq!((picker.query(), picker.num_matches()), ("plan", 3));
    // A group stays where its first item is, whatever the scores are.
    assert_eq!(order(&picker), [2, 0, 1]);
    assert_eq!(picker.highlighted_row(), Some(2));
    assert_eq!(picker.highlighted_item().unwrap().text, "atlas/plan.md");
    let rows = ["Files 3 of 5", " › plan", "Projects · 2", "› atlas/plan.md"];
    let drawn = draw(&picker, 24, 9);
    assert_eq!([&drawn[..2], &drawn[3..5]].concat(), rows);
    // Equal scores keep the order of the items.
    let equal = ["b/plan", "a/plan"].map(|text| create_item("", text));
    let picker = FuzzyState::new("", equal.to_vec()).with_query("plan");
    assert_eq!(order(&picker), [0, 1]);
}

#[test]
fn enter_chooses_and_a_query_without_a_match_stays_open() {
    let mut picker = create_picker().with_query("log");
    let enter = press(KeyCode::Enter);
    assert_eq!(picker.handle_key(&enter), FuzzyOutcome::Chosen(4));
    let mut held = enter;
    held.kind = KeyEventKind::Repeat;
    assert_eq!(picker.handle_key(&held), FuzzyOutcome::Consumed);
    type_text(&mut picker, "x");
    assert_eq!(picker.highlighted_row(), None);
    assert!(picker.highlighted_item().is_none());
    assert_eq!(picker.handle_key(&enter), FuzzyOutcome::Consumed);
    assert_eq!(draw(&picker, 24, 4)[3], "  nothing matches");
    let _ = picker.handle_key(&press(KeyCode::Backspace));
    assert_eq!(picker.handle_key(&enter), FuzzyOutcome::Chosen(4));
}

#[test]
fn escape_and_ctrl_c_leave_on_a_press() {
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for closing_key in [press(KeyCode::Esc), ctrl_c] {
        let mut picker = create_picker().with_query("plan");
        for (kind, outcome) in [
            (KeyEventKind::Repeat, FuzzyOutcome::Consumed),
            (KeyEventKind::Release, FuzzyOutcome::Ignored),
            (KeyEventKind::Press, FuzzyOutcome::Cancelled),
        ] {
            let key = KeyEvent {
                kind,
                ..closing_key
            };
            assert_eq!(picker.handle_key(&key), outcome);
        }
    }
    let function_key = press(KeyCode::F(1));
    assert_eq!(
        create_picker().handle_key(&function_key),
        FuzzyOutcome::Ignored
    );
}

#[test]
fn letters_are_typed_and_the_arrows_move_without_going_around() {
    let mut picker = create_picker();
    let up = picker.handle_key(&press(KeyCode::Up));
    assert_eq!(
        (up, picker.highlighted_row()),
        (FuzzyOutcome::Consumed, Some(0))
    );
    let _ = picker.handle_key(&press(KeyCode::PageDown));
    assert_eq!(picker.highlighted_row(), Some(3));
    let _ = picker.handle_key(&press(KeyCode::Down));
    assert_eq!(picker.highlighted_row(), Some(3));
    type_text(&mut picker, "j");
    assert_eq!(picker.query(), "j");
    assert_eq!(picker.handle_paste("k"), FuzzyOutcome::Consumed);
    assert_eq!(picker.query(), "jk");
    assert_eq!(picker.apply(Motion::Left(1)), FuzzyOutcome::Ignored);
    assert_eq!(picker.apply(Motion::Back), FuzzyOutcome::Cancelled);
}

#[test]
fn a_row_is_a_position_in_the_apps_items() {
    let settings = ListSettings::new(MotionTable::one_handed()).with_numbers(true);
    let mut picker = create_picker().with_settings(settings).with_query("md");
    assert!(picker.highlight_row(4));
    assert_eq!(picker.highlighted_row(), Some(4));
    assert!(draw(&picker, 24, 20).contains(&"› 5. home/log.md".to_owned()));
    let _ = picker.handle_key(&press(KeyCode::Char('2')));
    assert_eq!(picker.highlighted_row(), Some(1));
    let mut picker = picker.with_query("plan");
    for missing in [4, 5] {
        assert!(!picker.highlight_row(missing));
    }
    assert_eq!(picker.apply(Motion::Numbered(5)), FuzzyOutcome::Consumed);
    assert_eq!(picker.highlighted_row(), Some(2));
}

#[test]
fn fresh_items_keep_the_search_and_other_items_start_a_new_one() {
    let mut picker = create_picker().with_query("plan");
    assert!(picker.highlight_row(1));
    let mut fresh = create_items();
    fresh.insert(0, create_item("Areas", "garden/plan.md"));
    // The same text in another group is another item.
    fresh.insert(0, create_item("Projects", "health/plan.md"));
    picker.reload_items(fresh);
    assert_eq!((picker.query(), picker.num_matches()), ("plan", 5));
    assert_eq!(picker.highlighted_row(), Some(3));
    // With the item gone the highlight stays at its place in the list.
    let items = create_items().split_off(2);
    picker.reload_items(items);
    assert_eq!(picker.highlighted_row(), Some(0));
    picker.replace_items(create_items());
    assert_eq!((picker.query(), picker.highlighted_row()), ("", Some(0)));
    picker.reload_items(Vec::new());
    assert_eq!((picker.items().len(), picker.highlighted_row()), (0, None));
    assert_eq!(draw(&picker, 24, 4)[3], "  nothing here");
}

#[test]
fn matched_text_is_accented_over_the_paint_of_its_item() {
    let theme = Theme::from_palette(Palette::Dark);
    let paint = Style::new()
        .fg(Color::Rgb(1, 2, 3))
        .add_modifier(Modifier::ITALIC);
    let mut item = create_item("", "road-map.md");
    item.paint = Some(Paint::Style(paint));
    let picker = FuzzyState::new("", vec![item.clone(), item]).with_query("roadmap");
    let lines = picker.to_lines(Size::new(20, 5), &theme);
    let matched = paint.patch(theme.style(Role::Accent));
    let matched = matched.add_modifier(Modifier::BOLD);
    let spans = lines[4].spans.iter();
    let drawn: Vec<(&str, Style)> = spans.map(|span| (&*span.content, span.style)).collect();
    let expected = [
        ("  ", Style::new()),
        ("road", matched),
        ("-", paint),
        ("map", matched),
        (".md", paint),
    ];
    assert_eq!(drawn, expected);
}

#[test]
fn the_heading_stays_above_the_first_item_of_its_group() {
    let mut picker = create_picker();
    let size = Size::new(24, 6);
    picker.scroll_to_end();
    picker.record_size(size);
    assert_eq!(picker.page_rows(), 3);
    assert_eq!(
        draw(&picker, 24, 6)[3..],
        ["  health/plan.md", "  home/log.md", "› loose.md"]
    );
    let _ = picker.apply(Motion::Up(2));
    assert_eq!(
        draw(&picker, 24, 6)[3..],
        ["Areas · 2", "› health/plan.md", "  home/log.md"]
    );
}

#[test]
fn a_low_window_keeps_an_item_and_then_the_query() {
    let settings = FuzzyState::<usize>::default_settings().with_hint("Enter opens it");
    let picker = create_picker().with_settings(settings).with_query("log");
    let rows: [&[&str]; 6] = [
        &[],
        &["› home/log.md"],
        &[" › log", "› home/log.md"],
        &["Files 1 of 5", " › log", "› home/log.md"],
        &["Files 1 of 5", " › log", "› home/log.md", "Enter opens it"],
        &[
            "Files 1 of 5",
            " › log",
            "──────────────",
            "› home/log.md",
            "Enter opens it",
        ],
    ];
    for (height, expected) in (0..).zip(rows) {
        assert_eq!(draw(&picker, 14, height), expected);
    }
}

#[test]
fn the_cursor_is_in_the_field() {
    let picker = create_picker().with_query("log");
    let area = Rect::new(4, 2, 20, 9);
    assert_eq!(picker.cursor_position(area), Some(Position::new(10, 3)));
    let low = Rect { height: 2, ..area };
    assert_eq!(picker.cursor_position(low), Some(Position::new(10, 2)));
    for (width, height) in [(20, 1), (3, 9), (0, 0)] {
        let area = Rect {
            width,
            height,
            ..area
        };
        assert_eq!(picker.cursor_position(area), None);
    }
}

#[test]
fn the_words_are_the_apps() {
    let words = FuzzyWords::default()
        .with_prompt("? ")
        .with_of("von")
        .with_no_items("keine Dateien")
        .with_no_match("keine passt");
    let picker = create_picker().with_words(words.clone()).with_query("x y");
    let rows = ["Files 0 von 5", "? x y", "───────────────", "  keine passt"];
    assert_eq!(draw(&picker, 15, 4), rows);
    let empty = FuzzyState::<u8>::new("Files", Vec::new()).with_words(words);
    assert_eq!(draw(&empty, 20, 4)[3], "  keine Dateien");
}
```

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust
};
```

with:

```rust
};
#[cfg(feature = "fuzzy")]
use avandar_tui_widgets::pick::{FuzzyItem, FuzzyState};
```

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust

/// Runs a check on each list part, with each of these numbers of rows.
```

with:

```rust

#[cfg(feature = "fuzzy")]
fn create_fuzzy(num_rows: usize) -> FuzzyState<usize> {
    let to_item = |row: usize| FuzzyItem {
        data: row,
        text: label(row),
        group: (row % 5 != 4).then(|| label(row / 5)),
        paint: (row % 4 == 1).then_some(Paint::Role(Role::Muted)),
    };
    FuzzyState::new("Find one", (0..num_rows).map(to_item).collect())
}

/// Runs a check on each list part, with each of these numbers of rows.
```

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust
            $check!(create_checklist(num_rows));
```

with:

```rust
            $check!(create_checklist(num_rows));
            #[cfg(feature = "fuzzy")]
            $check!(create_fuzzy(num_rows));
```

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust
    let _ = checklist.handle_paste(LABELS[2]);
```

with:

```rust
    let _ = checklist.handle_paste(LABELS[2]);
    #[cfg(feature = "fuzzy")]
    let mut fuzzy = create_fuzzy(9).with_query("e te e");
```

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust
        assert_draws_lines(listing.to_widget_mut(theme), &lines, size);
```

with:

```rust
        assert_draws_lines(listing.to_widget_mut(theme), &lines, size);
        #[cfg(feature = "fuzzy")]
        let lines = fuzzy.to_lines(size, theme);
        #[cfg(feature = "fuzzy")]
        assert_draws_lines(fuzzy.to_widget_mut(theme), &lines, size);
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
};
```

with:

```rust
};
#[cfg(feature = "fuzzy")]
use avandar_tui_widgets::pick::{FuzzyState, FuzzyWords};
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
}

#[test]
fn every_list_part_has_settings_of_its_own() {
```

with:

```rust
}

#[cfg(feature = "fuzzy")]
#[test]
fn fuzzy_words() {
    let words = FuzzyWords::default();
    assert_eq!(words.prompt, " › ");
    assert_eq!(find_unmeasured_glyph(&words.prompt), None);
    assert_eq!(words.of, "of");
    assert_eq!(words.no_items, "nothing here");
    assert_eq!(words.no_match, "nothing matches");

    let words = words
        .with_prompt("? ")
        .with_of("von")
        .with_no_items("no files")
        .with_no_match("no file has this");
    assert_eq!([&words.prompt, &words.of], ["? ", "von"]);
    assert_eq!(words.no_items, "no files");
    assert_eq!(words.no_match, "no file has this");
}

#[cfg(feature = "fuzzy")]
#[test]
fn a_fuzzy_picker_has_the_keys_for_a_list_below_a_field() {
    let settings = FuzzyState::<u8>::default_settings();
    assert_eq!((settings.marker, settings.is_numbered), ("› ", false));
    assert!(!settings.should_wrap && settings.hint.is_none());
    let w = KeyEvent::from(KeyCode::Char('w'));
    assert_eq!(settings.keys.motion_for(&w), None);
    let down = KeyEvent::from(KeyCode::Down);
    assert_eq!(settings.keys.motion_for(&down), Some(&Motion::Down(1)));
}

#[test]
fn every_list_part_has_settings_of_its_own() {
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
    texts.extend(pick_texts());
```

with:

```rust
    texts.extend(pick_texts());
    #[cfg(feature = "fuzzy")]
    texts.extend(fuzzy_texts());
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
        ("Confirmed", format_both(&confirmed)),
```

with:

```rust
        ("Confirmed", format_both(&confirmed)),
    ]
}

/// The fuzzy picker, and the matcher with a query in its memory.
#[cfg(feature = "fuzzy")]
fn fuzzy_texts() -> Vec<(&'static str, String)> {
    use avandar_tui_widgets::pick::{FuzzyItem, FuzzyMatcher, FuzzyState};

    let item = FuzzyItem {
        data: MARKER,
        text: MARKER.to_owned(),
        group: Some(MARKER.to_owned()),
        paint: None,
    };
    let picker = FuzzyState::new(MARKER, vec![item]).with_query(MARKER);
    let mut matcher = FuzzyMatcher::new();
    assert!(matcher.find(MARKER, MARKER).is_some());
    vec![
        ("FuzzyState", format_both(&picker)),
        ("FuzzyMatcher", format_both(&matcher)),
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0432]: unresolved imports `fuzzy::FuzzyItem`,
`fuzzy::FuzzyOutcome`, `fuzzy::FuzzyState`, `fuzzy::FuzzyWords` ``.

- [ ] **Step 3: Write the picker**

The inline filter draws a field and finds its cursor already. Both move into
functions of `filter.rs` that the picker calls too, and the filter's tests hold
them.

In a low window the picker keeps one item longest, then the field, the title, the
hint and the rule. `Body` works out once per change which lines there are.

In `crates/avandar-tui-widgets/src/pick/filter.rs`, replace:

```rust
        let query = self
            .field
            .view(width.saturating_sub(prefix_width(prefix)), None);
        let line = Line::from(vec![
            Span::styled(prefix, theme.style(Role::Accent)),
            Span::raw(query.text),
        ]);
        truncate_line(&line, usize::from(width))
```

with:

```rust
        field_to_line(&self.field, prefix, width, theme)
```

In `crates/avandar-tui-widgets/src/pick/filter.rs`, replace:

```rust
        let start = prefix_width(prefix);
        let width = area.width.checked_sub(start)?;
        if !self.is_typing || width == 0 || area.height == 0 {
            return None;
        }
        let column = self.field.view(width, None).cursor_column;
        Some(Position::new(area.x + start + column, area.y))
```

with:

```rust
        if self.is_typing {
            field_cursor(&self.field, prefix, area)
        } else {
            None
        }
```

In `crates/avandar-tui-widgets/src/pick/filter.rs`, replace:

```rust

fn prefix_width(prefix: &str) -> u16 {
```

with:

```rust

/// `prefix` and the text of `field` on one row.
pub(super) fn field_to_line(
    field: &LineEditor,
    prefix: &str,
    width: u16,
    theme: &Theme,
) -> Line<'static> {
    let text = field
        .view(width.saturating_sub(prefix_width(prefix)), None)
        .text;
    let line = Line::from(vec![
        Span::styled(prefix, theme.style(Role::Accent)),
        Span::raw(text),
    ]);
    truncate_line(&line, usize::from(width))
}

/// The cell for the terminal's cursor in [`field_to_line`], drawn at the top of
/// `area`. `None` when the field has no cell there.
pub(super) fn field_cursor(field: &LineEditor, prefix: &str, area: Rect) -> Option<Position> {
    let start = prefix_width(prefix);
    let width = area.width.checked_sub(start)?;
    if width == 0 || area.height == 0 {
        return None;
    }
    let column = field.view(width, None).cursor_column;
    Some(Position::new(area.x + start + column, area.y))
}

fn prefix_width(prefix: &str) -> u16 {
```

In `crates/avandar-tui-widgets/src/pick/fuzzy.rs`, replace:

```rust
mod matcher;

pub use matcher::{FuzzyMatch, FuzzyMatcher};
```

with:

```rust
mod body;
mod matcher;
mod state;
mod view;

use crate::style::theme::Paint;

pub use matcher::{FuzzyMatch, FuzzyMatcher};
pub use state::{FuzzyOutcome, FuzzyState};

/// One thing to find. `T` is the app's and comes back untouched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyItem<T> {
    /// What the app does something with.
    pub data: T,
    /// Shown and searched.
    pub text: String,
    /// The heading it is listed under. Groups keep the order of their first
    /// item.
    pub group: Option<String>,
    /// The style of the text. `None` is the terminal's own.
    pub paint: Option<Paint>,
}

/// The words a picker draws, for an app in another language.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyWords {
    /// Before the query. Default: ` › `.
    pub prompt: String,
    /// Between the matches and all items. Default: `of`.
    pub of: String,
    /// Shown when there are no items. Default: `nothing here`.
    pub no_items: String,
    /// Shown when no item matches. Default: `nothing matches`.
    pub no_match: String,
}

impl Default for FuzzyWords {
    fn default() -> Self {
        Self {
            prompt: " › ".to_owned(),
            of: "of".to_owned(),
            no_items: "nothing here".to_owned(),
            no_match: "nothing matches".to_owned(),
        }
    }
}

impl FuzzyWords {
    /// Other text before the query.
    #[must_use]
    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = prompt.into();
        self
    }

    /// Another word between the matches and all items.
    #[must_use]
    pub fn with_of(mut self, of: impl Into<String>) -> Self {
        self.of = of.into();
        self
    }

    /// Other words for a picker without items.
    #[must_use]
    pub fn with_no_items(mut self, no_items: impl Into<String>) -> Self {
        self.no_items = no_items.into();
        self
    }

    /// Other words for a query that finds nothing.
    #[must_use]
    pub fn with_no_match(mut self, no_match: impl Into<String>) -> Self {
        self.no_match = no_match.into();
        self
    }
}
```

Create `crates/avandar-tui-widgets/src/pick/fuzzy/body.rs`:

```rust
//! What a query leaves of the items, in the order it is shown, and the lines
//! it takes.

use std::cmp::Reverse;
use std::collections::HashMap;

use super::{FuzzyItem, FuzzyMatch, FuzzyMatcher};
use crate::pick::core::RowLines;

/// An item the query finds.
#[derive(Debug, Clone)]
pub struct FoundItem {
    /// Its position in the app's items.
    pub item: usize,
    pub found: FuzzyMatch,
}

/// One line below the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyLine {
    /// The heading of the group this item is in, and how many of the group the
    /// query finds.
    Heading { item: usize, num_found: usize },
    /// A position in [`Body::found`].
    Found(usize),
}

/// What a query leaves of the items, worked out once per change.
#[derive(Debug, Clone)]
pub struct Body {
    /// In the order they are shown.
    pub found: Vec<FoundItem>,
    pub lines: Vec<BodyLine>,
    /// Where each of `found` is in `lines`.
    pub row_lines: Vec<RowLines>,
}

impl Body {
    /// Asks `matcher` about every item.
    pub fn from_query<T>(items: &[FuzzyItem<T>], query: &str, matcher: &mut FuzzyMatcher) -> Self {
        let ranks = rank_groups(items);
        let mut found: Vec<FoundItem> = items
            .iter()
            .enumerate()
            .filter_map(|(item, data)| {
                let found = matcher.find(&data.text, query)?;
                Some(FoundItem { item, found })
            })
            .collect();
        found.sort_unstable_by_key(|one| (ranks[one.item], Reverse(one.found.score), one.item));
        let mut body = Self {
            found: Vec::new(),
            lines: Vec::new(),
            row_lines: Vec::new(),
        };
        for group in found.chunk_by(|one, other| ranks[one.item] == ranks[other.item]) {
            body.add_group(items, group);
        }
        body.found = found;
        body
    }

    fn add_group<T>(&mut self, items: &[FuzzyItem<T>], group: &[FoundItem]) {
        let mut lead = self.lines.len();
        let item = group[0].item;
        if items[item].group.is_some() {
            self.lines.push(BodyLine::Heading {
                item,
                num_found: group.len(),
            });
        }
        for _ in group {
            let start = self.lines.len();
            self.lines.push(BodyLine::Found(self.row_lines.len()));
            self.row_lines.push(RowLines {
                lead,
                ..RowLines::single(start)
            });
            lead = start + 1;
        }
    }
}

/// For each item, how many groups come before its own. Items without a group
/// are one group too.
fn rank_groups<T>(items: &[FuzzyItem<T>]) -> Vec<usize> {
    let mut ranks: HashMap<Option<&str>, usize> = HashMap::new();
    items
        .iter()
        .map(|item| {
            let next_rank = ranks.len();
            *ranks.entry(item.group.as_deref()).or_insert(next_rank)
        })
        .collect()
}
```

Create `crates/avandar-tui-widgets/src/pick/fuzzy/state.rs`:

```rust
//! Someone looking for an item.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

use super::body::Body;
use super::{FuzzyItem, FuzzyMatcher, FuzzyWords, view};
use crate::command::motion::{KeyChord, ListSettings, Motion, MotionTable};
use crate::draw::LinesWidget;
use crate::input::{LineEditor, LineOutcome};
use crate::pick::core::{ListCore, ListKey, find_first_press, split_height};
use crate::pick::filter::field_cursor;
use crate::style::theme::Theme;

#[cfg(test)]
mod tests;

const CLOSING_KEYS: [KeyChord; 2] = [KeyChord::plain(KeyCode::Esc), KeyChord::ctrl('c')];

/// A field, and the items that match what is typed into it.
///
/// Typing highlights the best match. Matching happens only when the query or
/// the items change, and drawing costs what is on the screen.
#[derive(Clone)]
pub struct FuzzyState<T> {
    pub(super) title: String,
    pub(super) items: Vec<FuzzyItem<T>>,
    pub(super) words: FuzzyWords,
    pub(super) field: LineEditor,
    matcher: FuzzyMatcher,
    pub(super) body: Body,
    pub(super) list: ListCore,
}

/// What a key, a paste or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FuzzyOutcome {
    /// Nothing the picker has a use for.
    Ignored,
    /// The picker took it. It may need drawing again.
    Consumed,
    /// Enter on this item.
    Chosen(usize),
    /// Esc or Ctrl+C.
    Cancelled,
}

/// The rows of the screen, in the order they are given away.
pub(super) struct FuzzyLayout {
    pub has_field: bool,
    pub has_title: bool,
    pub has_hint: bool,
    pub has_rule: bool,
    pub num_rows: u16,
}

impl<T> FuzzyState<T> {
    /// An empty query, which finds every item.
    pub fn new(title: impl Into<String>, items: Vec<FuzzyItem<T>>) -> Self {
        let mut matcher = FuzzyMatcher::new();
        let body = Body::from_query(&items, "", &mut matcher);
        Self {
            title: title.into(),
            items,
            words: FuzzyWords::default(),
            field: LineEditor::new(),
            matcher,
            list: ListCore::new(Self::default_settings(), body.row_lines.clone()),
            body,
        }
    }

    /// The picker with this already typed.
    #[must_use]
    pub fn with_query(mut self, query: impl Into<String>) -> Self {
        self.field.set_text(query);
        self.search_again();
        self
    }

    /// The picker with other words.
    #[must_use]
    pub fn with_words(mut self, words: FuzzyWords) -> Self {
        self.words = words;
        self
    }

    /// Keys for a list below a field, and the marker `› `.
    #[must_use]
    pub fn default_settings() -> ListSettings {
        ListSettings::new(MotionTable::typing())
    }

    /// The picker with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: ListSettings) -> Self {
        self.list.settings = settings;
        self
    }

    /// Other items for a new search: the query is cleared.
    pub fn replace_items(&mut self, items: Vec<FuzzyItem<T>>) {
        self.items = items;
        self.field.clear();
        self.search_again();
    }

    /// The same search over fresh items: the query stays, and so does the
    /// highlight when an item with the same text and group is still there.
    pub fn reload_items(&mut self, items: Vec<FuzzyItem<T>>) {
        let highlighted = self.list.position();
        let highlighted = highlighted.map(|position| self.body.found[position].item);
        let old_items = std::mem::replace(&mut self.items, items);
        self.body = Body::from_query(&self.items, self.field.text(), &mut self.matcher);
        self.list.replace_rows(self.body.row_lines.clone());
        let Some(old_item) = highlighted.map(|item| &old_items[item]) else {
            return;
        };
        let position = self.body.found.iter().position(|found| {
            let item = &self.items[found.item];
            item.text == old_item.text && item.group == old_item.group
        });
        if let Some(position) = position {
            self.list.set_position(position);
        }
    }

    /// Every item, found or not.
    #[must_use]
    pub fn items(&self) -> &[FuzzyItem<T>] {
        &self.items
    }

    /// `None` when the query finds nothing.
    #[must_use]
    pub fn highlighted_item(&self) -> Option<&FuzzyItem<T>> {
        Some(&self.items[self.highlighted_row()?])
    }

    /// What was typed.
    #[must_use]
    pub fn query(&self) -> &str {
        self.field.text()
    }

    /// How many items the query finds.
    #[must_use]
    pub const fn num_matches(&self) -> usize {
        self.body.found.len()
    }

    /// The position of the highlighted item in [`items`](Self::items). `None`
    /// when the query finds nothing.
    #[must_use]
    pub fn highlighted_row(&self) -> Option<usize> {
        Some(self.body.found[self.list.position()?].item)
    }

    /// `false` when there is no such item or the query does not find it.
    pub fn highlight_row(&mut self, item: usize) -> bool {
        let mut found = self.body.found.iter();
        let position = found.position(|found| found.item == item);
        position.is_some_and(|position| self.list.set_position(position))
    }

    /// Reads one key: first as a motion, then as an edit of the query, then as
    /// Esc or Ctrl+C.
    pub fn handle_key(&mut self, key: &KeyEvent) -> FuzzyOutcome {
        match self.list.read_key(key) {
            ListKey::Released => return FuzzyOutcome::Ignored,
            ListKey::Held => return FuzzyOutcome::Consumed,
            ListKey::Motion(motion) => match self.apply(motion) {
                FuzzyOutcome::Ignored => {}
                outcome => return outcome,
            },
            ListKey::Unbound => {}
        }
        match self.field.handle_key(key) {
            LineOutcome::Ignored => match find_first_press(key, &CLOSING_KEYS) {
                Some(true) => FuzzyOutcome::Cancelled,
                Some(false) => FuzzyOutcome::Consumed,
                None => FuzzyOutcome::Ignored,
            },
            outcome => self.finish_edit(outcome),
        }
    }

    /// Pastes into the query.
    pub fn handle_paste(&mut self, text: &str) -> FuzzyOutcome {
        let outcome = self.field.handle_paste(text);
        self.finish_edit(outcome)
    }

    /// Does what a motion says. `Numbered` highlights the item with that number
    /// if the query finds it.
    pub fn apply(&mut self, motion: Motion) -> FuzzyOutcome {
        match motion {
            Motion::Numbered(number) => {
                if let Some(item) = usize::from(number).checked_sub(1) {
                    self.highlight_row(item);
                }
                FuzzyOutcome::Consumed
            }
            // With nothing found the picker stays open, so that a mistyped
            // letter can be taken back.
            Motion::Open => self
                .highlighted_row()
                .map_or(FuzzyOutcome::Consumed, FuzzyOutcome::Chosen),
            Motion::Back => FuzzyOutcome::Cancelled,
            _ if self.list.apply(motion) => FuzzyOutcome::Consumed,
            _ => FuzzyOutcome::Ignored,
        }
    }

    /// Moves the highlight, stopping at the ends. Returns how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.list.scroll_by(rows)
    }

    /// Highlights the first item the query finds.
    pub const fn scroll_to_start(&mut self) {
        self.list.scroll_to_start();
    }

    /// Highlights the last item the query finds.
    pub fn scroll_to_end(&mut self) {
        self.list.scroll_to_end();
    }

    /// The rows there was room for below the rule at the last draw. Ten before
    /// it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.list.page_rows()
    }

    /// The size of the picker, for an app that draws without a frame. The
    /// widget calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let layout = self.split_rows(size);
        self.list.record_height(layout.num_rows);
    }

    /// The cell for the terminal's cursor when the picker is drawn in `area`.
    /// `None` when the field has no cell there.
    #[must_use]
    pub fn cursor_position(&self, area: Rect) -> Option<Position> {
        let layout = self.split_rows(area.as_size());
        if !layout.has_field {
            return None;
        }
        let row = Rect {
            y: area.y + u16::from(layout.has_title),
            height: 1,
            ..area
        };
        field_cursor(&self.field, &self.words.prompt, row)
    }

    /// The title, the query, a rule and what the query finds.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        view::to_lines(self, size, theme)
    }

    /// The picker as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            let layout = self.split_rows(area.as_size());
            let list_area = Rect {
                y: area.y + layout.num_above(),
                height: layout.num_rows,
                ..area
            };
            let found = &self.body.found;
            self.list
                .record_draw(list_area, |position| found[position].item);
            self.to_lines(area.as_size(), theme)
        })
    }

    pub(super) fn split_rows(&self, size: Size) -> FuzzyLayout {
        let has_hint = self.list.settings.hint.is_some();
        let ([has_field, has_title, has_hint, has_rule], num_rows) =
            split_height(size.height, [true, true, has_hint, true]);
        FuzzyLayout {
            has_field,
            has_title,
            has_hint,
            has_rule,
            num_rows,
        }
    }

    fn finish_edit(&mut self, outcome: LineOutcome) -> FuzzyOutcome {
        if outcome == LineOutcome::Edited {
            self.search_again();
        }
        FuzzyOutcome::Consumed
    }

    /// Asks about every item and highlights the best match.
    fn search_again(&mut self) {
        self.body = Body::from_query(&self.items, self.field.text(), &mut self.matcher);
        self.list.restart_with(self.body.row_lines.clone());
    }
}

impl FuzzyLayout {
    /// The rows above the list.
    fn num_above(&self) -> u16 {
        u16::from(self.has_title) + u16::from(self.has_field) + u16::from(self.has_rule)
    }
}

/// Counts and the highlight, never the query.
impl<T> Debug for FuzzyState<T> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FuzzyState")
            .field("num_query_clusters", &self.query().graphemes(true).count())
            .field("num_items", &self.items.len())
            .field("num_matches", &self.num_matches())
            .field("highlighted_row", &self.highlighted_row())
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-widgets/src/pick/fuzzy/view.rs`:

```rust
//! The rows of a picker.

use ratatui::layout::Size;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::FuzzyItem;
use super::body::{BodyLine, FoundItem};
use super::state::FuzzyState;
use crate::command::row::{row_start_spans, row_start_width};
use crate::draw::push_text;
use crate::pick::filter::field_to_line;
use crate::pick::view::{finish_row, last_row, stack_lines};
use crate::style::theme::{Role, Theme};

/// Exactly `size.height` lines, none wider than `size.width`.
pub fn to_lines<T>(state: &FuzzyState<T>, size: Size, theme: &Theme) -> Vec<Line<'static>> {
    let layout = state.split_rows(size);
    let field = || field_to_line(&state.field, &state.words.prompt, size.width, theme);
    let rule = || {
        Line::styled(
            "─".repeat(usize::from(size.width)),
            theme.style(Role::Muted),
        )
    };
    let mut above = Vec::new();
    above.extend(layout.has_title.then(|| title_line(state, theme)));
    above.extend(layout.has_field.then(field));
    above.extend(layout.has_rule.then(rule));

    let shown = state.list.lines_shown(layout.num_rows);
    let lines = state.body.lines.iter();
    let mut list: Vec<Line<'static>> = lines
        .skip(shown.start)
        .take(shown.len())
        .map(|line| match line {
            BodyLine::Heading { item, num_found } => {
                heading_line(&state.items[*item], *num_found, theme)
            }
            BodyLine::Found(position) => item_line(state, *position, size.width, theme),
        })
        .collect();
    if state.body.lines.is_empty() && layout.num_rows > 0 {
        list.push(nothing_line(state, theme));
    }
    let hint = last_row(None, state.list.settings.hint.as_deref(), theme);
    let hint = hint.filter(|_| layout.has_hint);
    stack_lines(above, list, layout.num_rows, hint, size)
}

fn title_line<T>(state: &FuzzyState<T>, theme: &Theme) -> Line<'static> {
    let counts = format!(
        " {} {} {}",
        state.num_matches(),
        state.words.of,
        state.items.len()
    );
    Line::from(vec![
        Span::styled(state.title.clone(), theme.style(Role::Heading)),
        Span::styled(counts, theme.style(Role::Muted)),
    ])
}

fn heading_line<T>(item: &FuzzyItem<T>, num_found: usize, theme: &Theme) -> Line<'static> {
    let group = item.group.clone().unwrap_or_default();
    Line::from(vec![
        Span::styled(group, theme.style(Role::Heading)),
        Span::styled(format!(" · {num_found}"), theme.style(Role::Muted)),
    ])
}

fn item_line<T>(
    state: &FuzzyState<T>,
    position: usize,
    width: u16,
    theme: &Theme,
) -> Line<'static> {
    let FoundItem { item, found } = &state.body.found[position];
    let is_highlighted = state.list.position() == Some(position);
    let settings = &state.list.settings;
    let mut spans = row_start_spans(settings, *item, state.items.len(), is_highlighted, theme);
    let FuzzyItem { text, paint, .. } = &state.items[*item];
    let style = paint.map_or_else(Style::new, |paint| paint.to_style(theme));
    let matched = style
        .patch(theme.style(Role::Accent))
        .add_modifier(Modifier::BOLD);
    let mut end = 0;
    for range in &found.ranges {
        push_text(&mut spans, &text[end..range.start], style);
        push_text(&mut spans, &text[range.clone()], matched);
        end = range.end;
    }
    push_text(&mut spans, &text[end..], style);
    finish_row(Line::from(spans), is_highlighted, width, theme)
}

/// Instead of items: that nothing matches, or that there is nothing.
fn nothing_line<T>(state: &FuzzyState<T>, theme: &Theme) -> Line<'static> {
    let (words, role) = if state.items.is_empty() {
        (&state.words.no_items, Role::Muted)
    } else {
        (&state.words.no_match, Role::Warning)
    };
    let start = row_start_width(&state.list.settings, state.items.len());
    Line::from(vec![
        Span::raw(" ".repeat(start)),
        Span::styled(words.clone(), theme.style(role)),
    ])
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 344 unit tests, 10 in `pick`, 9 in `settings` and 4 in
`redacted_debug`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a fuzzy picker"
```

### Task 3: From paths to rows

**Files:**

- Create: `src/tree/mod.rs`, `src/tree/kind.rs`, `src/tree/kind/tests.rs`,
  `src/tree/build.rs`, `src/tree/build/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/avandar-tui-kit/Cargo.toml`,
  `crates/avandar-tui-widgets/Cargo.toml`,
  `crates/avandar-tui-widgets/src/lib.rs`

- [ ] **Step 1: Write the failing tests, and add the feature**

In `Cargo.toml`, before:

```toml
# Grapheme boundaries for mouse selection over app-held text; already used by ratatui.
```

add:

```toml
# Draws the widgets crate's tree, behind `tree`.
tui-tree-widget = "0.24"
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
fuzzy = ["widgets", "avandar-tui-widgets/fuzzy"]
```

with:

```toml
fuzzy = ["widgets", "avandar-tui-widgets/fuzzy"]
tree = ["widgets", "avandar-tui-widgets/tree"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
fuzzy = ["dep:nucleo-matcher"]
```

with:

```toml
fuzzy = ["dep:nucleo-matcher"]
# The tree of files.
tree = ["dep:tui-tree-widget"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
nucleo-matcher = { workspace = true, optional = true }
```

with:

```toml
nucleo-matcher = { workspace = true, optional = true }
tui-tree-widget = { workspace = true, optional = true }
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
pub mod style;
```

with:

```rust
pub mod style;
#[cfg(feature = "tree")]
pub mod tree;
```

Create `crates/avandar-tui-widgets/src/tree/mod.rs`:

```rust
//! A tree of files from a flat list of paths.

mod build;
mod kind;

pub use build::TreeEntry;
pub use kind::{FileKind, file_kind, is_hidden_below, parent_within};
```

Create `crates/avandar-tui-widgets/src/tree/kind/tests.rs`:

```rust
//! Kinds, hidden names and the way up.

use std::path::{Path, PathBuf};

use super::{ENDINGS, FileKind, file_kind, is_hidden_below, parent_within};

#[test]
fn the_ending_decides_in_any_case() {
    let cases = [
        ("build.rs", FileKind::Program),
        ("INSTALL.SH", FileKind::Program),
        ("plan.md", FileKind::Document),
        ("README", FileKind::Document),
        (".gitignore", FileKind::Document),
        ("config.toml", FileKind::Data),
        ("scan.Pdf", FileKind::Media),
        ("backup.tar.gz", FileKind::Archive),
        ("save.xyz", FileKind::Other),
        ("name.", FileKind::Other),
    ];
    for (name, kind) in cases {
        assert_eq!(file_kind(Path::new(name), false), kind, "{name}");
        assert_eq!(file_kind(Path::new(name), true), FileKind::Directory);
    }
}

#[test]
fn every_ending_is_in_the_table_once() {
    let mut endings: Vec<&str> = ENDINGS.iter().flat_map(|(_, one)| *one).copied().collect();
    let num_endings = endings.len();
    endings.sort_unstable();
    endings.dedup();
    assert_eq!(endings.len(), num_endings);
    assert!(endings.iter().all(|one| *one == one.to_lowercase()));
}

#[test]
fn a_dot_counts_only_below_the_root() {
    let root = Path::new("/disk/.config/app");
    let is_hidden = |path: &str| is_hidden_below(Path::new(path), root);
    assert!(is_hidden("/disk/.config/app/.cache"));
    assert!(is_hidden("/disk/.config/app/.cache/log.txt"));
    assert!(!is_hidden("/disk/.config/app/notes.d/log.txt"));
    assert!(!is_hidden("/disk/.config/app"));
    assert!(!is_hidden("/disk/.profile"));
}

#[test]
fn the_way_up_ends_at_the_ceiling() {
    let ceiling = Path::new("/work");
    let parent = |root: &str| parent_within(Path::new(root), ceiling);
    assert_eq!(
        parent("/work/notes/old"),
        Some(PathBuf::from("/work/notes"))
    );
    assert_eq!(parent("/work/notes"), Some(PathBuf::from("/work")));
    assert_eq!(parent("/work"), None);
    assert_eq!(parent("/"), None);
    assert_eq!(parent("/workshop/notes"), None);
}
```

Create `crates/avandar-tui-widgets/src/tree/build/tests.rs`:

```rust
//! The shape of a tree and its rows.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{TreeEntry, TreeNodes, TreeRow, entry_name};

/// An entry for a path. One that ends in a slash is a directory.
fn create_entry(path: &str) -> TreeEntry {
    TreeEntry::new(PathBuf::from(path), path.ends_with('/'))
}

fn build(paths: &[&str]) -> TreeNodes {
    let entries: Vec<TreeEntry> = paths.iter().map(|path| create_entry(path)).collect();
    TreeNodes::from_entries(Path::new("/work"), &entries, false)
}

/// Every row with all directories open, as text.
fn outline(tree: &TreeNodes) -> Vec<String> {
    let open: HashSet<PathBuf> = tree.positions.keys().cloned().collect();
    let to_text = |row: TreeRow| {
        let entry = &tree.node(row.node?).entry;
        let slash = if entry.is_directory { "/" } else { "" };
        let indent = " ".repeat(row.depth);
        Some(format!("{indent}{}{slash}", entry_name(&entry.path)))
    };
    tree.to_rows(false, &open)
        .into_iter()
        .filter_map(to_text)
        .collect()
}

#[test]
fn directories_come_first_and_case_does_not_count() {
    let tree = build(&[
        "/work/b.md",
        "/work/Zoo/",
        "/work/A.md",
        "/work/apes/",
        "/work/a.md",
    ]);
    assert_eq!(outline(&tree), ["apes/", "Zoo/", "A.md", "a.md", "b.md"]);
}

#[test]
fn directories_nobody_named_are_added() {
    let tree = build(&["/work/notes/2026/plan.md", "/work/notes/log.md"]);
    let rows = ["notes/", " 2026/", "  plan.md", " log.md"];
    assert_eq!(outline(&tree), rows);
}

#[test]
fn a_named_directory_keeps_its_look_whenever_it_is_named() {
    let mut named = create_entry("/work/notes/");
    named.paint = Some(ratatui::style::Style::new().into());
    let inside = create_entry("/work/notes/log.md");
    // A file with something in it is a directory.
    let mut wrong = named.clone();
    wrong.is_directory = false;
    for entries in [
        [&named, &inside],
        [&inside, &named],
        [&wrong, &inside],
        [&inside, &wrong],
    ] {
        let entries = entries.map(Clone::clone);
        let tree = TreeNodes::from_entries(Path::new("/work"), &entries, false);
        assert_eq!(outline(&tree), ["notes/", " log.md"]);
        let node = tree.find(&named.path).expect("in the tree");
        assert_eq!(tree.node(node).entry, named);
    }
}

#[test]
fn what_is_not_below_the_root_and_what_comes_again_is_left_out() {
    let tree = build(&[
        "/work/",
        "/disk/log.md",
        "/workshop/a.md",
        "/work/a.md",
        "/work/a.md/",
    ]);
    assert_eq!(outline(&tree), ["a.md"]);
    assert_eq!(tree.find(Path::new("/work")), None);
}

#[test]
fn hidden_entries_bring_no_directories_with_them() {
    let mut hidden = create_entry("/work/.cache/log.md");
    hidden.is_hidden = true;
    let entries = [hidden, create_entry("/work/a.md")];
    let root = Path::new("/work");
    let tree = TreeNodes::from_entries(root, &entries, false);
    assert_eq!(outline(&tree), ["a.md"]);
    let tree = TreeNodes::from_entries(root, &entries, true);
    assert_eq!(outline(&tree), [".cache/", " log.md", "a.md"]);
    let cache = tree.find(Path::new("/work/.cache")).expect("in the tree");
    assert!(tree.node(cache).entry.is_hidden);
}

#[test]
fn a_row_knows_its_depth_and_the_row_it_is_in() {
    let tree = build(&["/work/a/b/c.md", "/work/a/d.md", "/work/e.md"]);
    let open = HashSet::from([PathBuf::from("/work/a"), PathBuf::from("/work/a/b")]);
    let rows = tree.to_rows(true, &open);
    let places: Vec<_> = rows.iter().map(|row| (row.depth, row.parent_row)).collect();
    let expected = [
        (0, None),
        (0, None),
        (1, Some(1)),
        (2, Some(2)),
        (1, Some(1)),
        (0, None),
    ];
    assert_eq!(places, expected);
    assert_eq!(rows[0].node, None);
    let file = tree.find(Path::new("/work/a/b/c.md")).expect("in the tree");
    let above: Vec<&Path> = tree.ancestors(file).collect();
    assert_eq!(above, [Path::new("/work/a/b"), Path::new("/work/a")]);
    // A directory below a closed one stays out of sight.
    let open = HashSet::from([PathBuf::from("/work/a/b")]);
    assert_eq!(tree.to_rows(false, &open).len(), 2);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with `error[E0583]: file not found for module` for `build` and
`kind`. `Cargo.lock` gets `tui-tree-widget`.

- [ ] **Step 3: Write the two modules**

`TreeNodes` is made once from the entries, with the directories no entry names.
`to_rows` lists what is in sight for a set of open directories.

Create `crates/avandar-tui-widgets/src/tree/kind.rs`:

```rust
//! What a path says about a file, without a look at the disk.

use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// What a file name says a file is.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    /// Whatever its name is.
    Directory,
    /// Scripts, source code and what runs.
    Program,
    /// Text to read, and names without an ending, `README` for one.
    Document,
    /// Structured data, settings and logs.
    Data,
    /// Pictures, sound, video, and pages made for print.
    Media,
    /// Files packed into one.
    Archive,
    /// Any other ending.
    Other,
}

#[rustfmt::skip]
const ENDINGS: [(FileKind, &[&str]); 5] = [
    (FileKind::Program, &[
        "bash", "bat", "c", "cc", "cjs", "cmd", "cpp", "cs", "css", "exe", "fish", "go", "h",
        "hpp", "java", "js", "jsx", "kt", "lua", "mjs", "php", "pl", "ps1", "py", "r", "rb", "rs",
        "scala", "scss", "sh", "swift", "ts", "tsx", "vue", "zig", "zsh",
    ]),
    (FileKind::Document, &[
        "adoc", "htm", "html", "markdown", "md", "mdx", "org", "rst", "rtf", "tex", "text", "txt",
    ]),
    (FileKind::Data, &[
        "cfg", "conf", "csv", "db", "env", "ini", "json", "jsonl", "lock", "log", "parquet",
        "sql", "sqlite", "toml", "tsv", "xml", "yaml", "yml",
    ]),
    (FileKind::Media, &[
        "aac", "avi", "bmp", "doc", "docx", "epub", "flac", "gif", "heic", "jpeg", "jpg", "m4a",
        "mkv", "mov", "mp3", "mp4", "odt", "ogg", "pdf", "png", "ppt", "pptx", "svg", "tiff",
        "wav", "webm", "webp", "xls", "xlsx",
    ]),
    (FileKind::Archive, &[
        "7z", "bz2", "dmg", "gz", "iso", "jar", "pkg", "rar", "tar", "tgz", "xz", "zip", "zst",
    ]),
];

/// The kind for a name. No disk is read.
///
/// ```
/// use std::path::Path;
///
/// use avandar_tui_widgets::tree::{FileKind, file_kind};
///
/// assert_eq!(file_kind(Path::new("/notes/Plan.MD"), false), FileKind::Document);
/// assert_eq!(file_kind(Path::new("/notes.md"), true), FileKind::Directory);
/// ```
#[must_use]
pub fn file_kind(path: &Path, is_directory: bool) -> FileKind {
    if is_directory {
        return FileKind::Directory;
    }
    let Some(ending) = path.extension() else {
        return FileKind::Document;
    };
    let ending = ending.to_string_lossy().to_ascii_lowercase();
    ENDINGS
        .iter()
        .find(|(_, endings)| endings.contains(&&*ending))
        .map_or(FileKind::Other, |(kind, _)| *kind)
}

/// Whether a part of `path` below `root` starts with a dot. `false` for a path
/// that is not below it.
#[must_use]
pub fn is_hidden_below(path: &Path, root: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|below| {
        below
            .iter()
            .any(|part| part.as_encoded_bytes().starts_with(b"."))
    })
}

/// The directory above `root`, unless that is above `ceiling`. `None` for a
/// root that is not below it.
#[must_use]
pub fn parent_within(root: &Path, ceiling: &Path) -> Option<PathBuf> {
    let parent = root.parent()?;
    parent.starts_with(ceiling).then(|| parent.to_path_buf())
}
```

Create `crates/avandar-tui-widgets/src/tree/build.rs`:

```rust
//! From a flat list of paths to a tree, and from the tree to its visible rows.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::kind::is_hidden_below;
use crate::style::theme::Paint;

#[cfg(test)]
mod tests;

/// One path, as the app or the walker found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    /// Absolute.
    pub path: PathBuf,
    /// Whether it is a directory. The tree does not ask the disk.
    pub is_directory: bool,
    /// Whether a part of the path below its root starts with a dot.
    pub is_hidden: bool,
    /// Instead of the style of its [`FileKind`](super::FileKind), for kinds
    /// only the app knows.
    pub paint: Option<Paint>,
}

impl TreeEntry {
    /// An entry that is not hidden and has the style of its kind.
    #[must_use]
    pub const fn new(path: PathBuf, is_directory: bool) -> Self {
        Self {
            path,
            is_directory,
            is_hidden: false,
            paint: None,
        }
    }
}

/// An entry and what is directly in it.
#[derive(Debug)]
pub struct TreeNode {
    pub entry: TreeEntry,
    parent: Option<usize>,
    /// Directories first, then names without regard to case.
    children: Vec<usize>,
}

impl TreeNode {
    /// Whether there is something to open.
    pub const fn has_children(&self) -> bool {
        !self.children.is_empty()
    }
}

/// Every entry below a root.
#[derive(Debug, Default)]
pub struct TreeNodes {
    nodes: Vec<TreeNode>,
    /// What is directly in the root.
    top: Vec<usize>,
    positions: HashMap<PathBuf, usize>,
}

/// One visible row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeRow {
    /// `None` for the way up.
    pub node: Option<usize>,
    pub depth: usize,
    /// The row of the directory it is in. `None` directly in the root.
    pub parent_row: Option<usize>,
}

impl TreeNodes {
    /// The tree of the entries below `root`. Directories that no entry names
    /// are added, and a path that comes again is left out.
    pub fn from_entries(root: &Path, entries: &[TreeEntry], is_showing_hidden: bool) -> Self {
        let mut tree = Self::default();
        let mut named = HashSet::new();
        for entry in entries {
            let is_shown = is_showing_hidden || !entry.is_hidden;
            let is_below = entry.path != root && entry.path.starts_with(root);
            if is_shown && is_below && named.insert(&entry.path) {
                tree.insert(root, entry);
            }
        }
        tree.sort();
        tree
    }

    /// `None` when `path` is not in the tree.
    pub fn find(&self, path: &Path) -> Option<usize> {
        self.positions.get(path).copied()
    }

    pub fn node(&self, node: usize) -> &TreeNode {
        &self.nodes[node]
    }

    /// The directories `node` is in, the nearest first.
    pub fn ancestors(&self, node: usize) -> impl Iterator<Item = &Path> {
        let parents =
            std::iter::successors(self.nodes[node].parent, |parent| self.nodes[*parent].parent);
        parents.map(|parent| &*self.nodes[parent].entry.path)
    }

    /// The rows someone sees while the directories in `open` are open.
    pub fn to_rows(&self, has_way_up: bool, open: &HashSet<PathBuf>) -> Vec<TreeRow> {
        let way_up = TreeRow {
            node: None,
            depth: 0,
            parent_row: None,
        };
        let mut rows: Vec<TreeRow> = has_way_up.then_some(way_up).into_iter().collect();
        let to_row = |node: &usize, depth, parent_row| TreeRow {
            node: Some(*node),
            depth,
            parent_row,
        };
        let top = self.top.iter().rev();
        let mut waiting: Vec<TreeRow> = top.map(|node| to_row(node, 0, None)).collect();
        while let Some(row) = waiting.pop() {
            let position = rows.len();
            rows.push(row);
            let node = row.node.map(|node| &self.nodes[node]);
            let Some(node) = node.filter(|node| open.contains(&node.entry.path)) else {
                continue;
            };
            let children = node.children.iter().rev();
            waiting.extend(children.map(|child| to_row(child, row.depth + 1, Some(position))));
        }
        rows
    }

    /// Adds `entry` and the directories above it that are not there yet. One
    /// that is there because something is in it takes the look of `entry`.
    fn insert(&mut self, root: &Path, entry: &TreeEntry) {
        if let Some(node) = self.find(&entry.path) {
            let is_directory = entry.is_directory || self.nodes[node].has_children();
            self.nodes[node].entry = TreeEntry {
                is_directory,
                ..entry.clone()
            };
            return;
        }
        let missing: Vec<&Path> = entry
            .path
            .ancestors()
            .skip(1)
            .take_while(|above| *above != root && self.find(above).is_none())
            .collect();
        for directory in missing.into_iter().rev() {
            let mut above = TreeEntry::new(directory.to_path_buf(), true);
            above.is_hidden = is_hidden_below(directory, root);
            self.push(above);
        }
        self.push(entry.clone());
    }

    /// Adds an entry whose directory is there or is the root.
    fn push(&mut self, entry: TreeEntry) {
        let position = self.nodes.len();
        let parent = entry.path.parent().and_then(|parent| self.find(parent));
        let siblings = match parent {
            Some(parent) => {
                // Something in it says more than a wrong entry.
                self.nodes[parent].entry.is_directory = true;
                &mut self.nodes[parent].children
            }
            None => &mut self.top,
        };
        siblings.push(position);
        self.positions.insert(entry.path.clone(), position);
        self.nodes.push(TreeNode {
            entry,
            parent,
            children: Vec::new(),
        });
    }

    fn sort(&mut self) {
        let keys: Vec<_> = self
            .nodes
            .iter()
            .map(|node| sort_key(&node.entry))
            .collect();
        let by_key = |one: &usize, other: &usize| keys[*one].cmp(&keys[*other]);
        self.top.sort_by(by_key);
        for node in &mut self.nodes {
            node.children.sort_by(by_key);
        }
    }
}

/// The last part of a path, as it is shown and sorted.
pub fn entry_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Two names that differ only by case keep one order, whatever order the
/// entries come in.
fn sort_key(entry: &TreeEntry) -> (Reverse<bool>, String, String) {
    let name = entry_name(&entry.path);
    (Reverse(entry.is_directory), name.to_lowercase(), name)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 354 unit tests.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-kit crates/avandar-tui-widgets
git commit -m "feat(widgets): make the rows of a tree from a list of paths"
```

### Task 4: The tree

**Files:**

- Create: `src/tree/settings.rs`, `src/tree/state.rs`,
  `src/tree/state/motion.rs`, `src/tree/state/tests.rs`, `src/tree/view.rs`,
  `tests/tree.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/tree/mod.rs`,
  `crates/avandar-tui-widgets/tests/settings.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/tree/mod.rs`, replace:

```rust
mod kind;
```

with:

```rust
mod kind;
mod settings;
mod state;
mod view;
```

In `crates/avandar-tui-widgets/src/tree/mod.rs`, replace:

```rust
pub use kind::{FileKind, file_kind, is_hidden_below, parent_within};
```

with:

```rust
pub use kind::{FileKind, file_kind, is_hidden_below, parent_within};
pub use settings::{TreeMotion, TreeSettings};
pub use state::{TreeOutcome, TreeState};
```

Create `crates/avandar-tui-widgets/src/tree/state/tests.rs`:

```rust
//! Moving, opening, fresh entries, the root, and the rows on the screen.

use std::path::{Path, PathBuf};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

use super::{TreeOutcome, TreeState};
use crate::command::motion::{KeyChord, MotionTable};
use crate::style::theme::{Palette, Role, Theme};
use crate::tree::{TreeEntry, TreeMotion, TreeSettings, is_hidden_below};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

const PATHS: [&str; 7] = [
    "/work/notes/2026/plan.md",
    "/work/notes/log.md",
    "/work/notes/tasks.md",
    "/work/src/main.rs",
    "/work/.git/config",
    "/work/README",
    "/work/todo.txt",
];

fn create_entries(paths: &[&str]) -> Vec<TreeEntry> {
    let to_entry = |path: &&str| {
        let mut entry = TreeEntry::new(
            PathBuf::from(path.trim_end_matches('/')),
            path.ends_with('/'),
        );
        entry.is_hidden = is_hidden_below(&entry.path, Path::new("/work"));
        entry
    };
    paths.iter().map(to_entry).collect()
}

fn create_tree() -> TreeState {
    let entries = create_entries(&PATHS);
    TreeState::new(PathBuf::from("/work"), entries, TreeSettings::default())
}

/// A tree of what is in `root`, which may go up to `/work`.
fn create_tree_below(root: &str) -> TreeState {
    let settings = TreeSettings::default().with_ceiling("/work");
    TreeState::new(PathBuf::from(root), create_entries(&PATHS), settings)
}

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn press_all(tree: &mut TreeState, keys: &str) {
    for character in keys.chars() {
        let outcome = tree.handle_key(&press(KeyCode::Char(character)));
        assert_eq!(outcome, TreeOutcome::Consumed);
    }
}

fn highlighted(tree: &TreeState) -> &str {
    let path = tree.highlighted_path().expect("a highlighted entry");
    path.to_str().expect("text")
}

fn draw_with(tree: &mut TreeState, width: u16, height: u16, theme: &Theme) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    tree.to_widget_mut(theme).render(area, &mut buffer);
    buffer
}

fn draw(tree: &mut TreeState, width: u16, height: u16) -> Vec<String> {
    let buffer = draw_with(tree, width, height, &PLAIN);
    let rows = buffer.content().chunks(usize::from(width));
    let to_text = |row: &[ratatui::buffer::Cell]| -> String {
        row.iter().map(ratatui::buffer::Cell::symbol).collect()
    };
    rows.map(|row| to_text(row).trim_end().to_owned()).collect()
}

#[test]
fn every_motion_works_before_the_first_draw() {
    let mut tree = create_tree();
    assert_eq!(highlighted(&tree), "/work/notes");
    press_all(&mut tree, "l");
    assert_eq!(highlighted(&tree), "/work/notes");
    press_all(&mut tree, "lj");
    assert_eq!(highlighted(&tree), "/work/notes/log.md");
    press_all(&mut tree, "L");
    assert_eq!(highlighted(&tree), "/work/notes/tasks.md");
    press_all(&mut tree, "H");
    assert_eq!(highlighted(&tree), "/work/notes/2026");
    press_all(&mut tree, "jh");
    assert_eq!(highlighted(&tree), "/work/notes");
    press_all(&mut tree, "h");
    assert_eq!(tree.scroll_by(10), 3);
    assert_eq!(highlighted(&tree), "/work/todo.txt");
    let _ = tree.handle_key(&press(KeyCode::Home));
    assert_eq!(highlighted(&tree), "/work/notes");
    let _ = tree.handle_key(&press(KeyCode::PageDown));
    assert_eq!(highlighted(&tree), "/work/todo.txt");
}

#[test]
fn a_motion_without_a_way_to_go_keeps_the_highlight() {
    let mut tree = create_tree();
    press_all(&mut tree, "hkH");
    assert_eq!(highlighted(&tree), "/work/notes");
    let _ = tree.handle_key(&press(KeyCode::End));
    press_all(&mut tree, "jlhL ");
    assert_eq!(highlighted(&tree), "/work/todo.txt");
    let mut empty = TreeState::new(PathBuf::from("/a"), Vec::new(), TreeSettings::default());
    press_all(&mut empty, "jkhlHL ");
    let enter = empty.handle_key(&press(KeyCode::Enter));
    assert_eq!(
        (enter, empty.highlighted_path()),
        (TreeOutcome::Consumed, None)
    );
    assert_eq!(draw(&mut empty, 5, 1), [""]);
}

#[test]
fn enter_takes_a_file_and_toggles_a_directory() {
    let mut tree = create_tree();
    let enter = press(KeyCode::Enter);
    assert_eq!(tree.handle_key(&enter), TreeOutcome::Consumed);
    assert!(tree.highlight_path(Path::new("/work/notes/log.md")));
    let chosen = TreeOutcome::Chosen(PathBuf::from("/work/notes/log.md"));
    assert_eq!(tree.handle_key(&enter), chosen);
    assert!(tree.highlight_path(Path::new("/work/notes")));
    assert_eq!(tree.handle_key(&enter), TreeOutcome::Consumed);
    assert!(!tree.highlight_path(Path::new("/work/notes/log.md")));
}

#[test]
fn space_and_enter_count_once_while_they_are_held() {
    let mut tree = create_tree();
    for code in [KeyCode::Char(' '), KeyCode::Enter] {
        for (kind, outcome) in [
            (KeyEventKind::Repeat, TreeOutcome::Consumed),
            (KeyEventKind::Release, TreeOutcome::Ignored),
        ] {
            let key = KeyEvent {
                kind,
                ..press(code)
            };
            assert_eq!(tree.handle_key(&key), outcome);
        }
    }
    assert_eq!(draw(&mut tree, 12, 2), ["› ▸ notes/", "  ▸ src/"]);
    let open = MotionTable::new([(KeyChord::character('o'), TreeMotion::Open)]);
    let settings = TreeSettings::default().with_keys(open);
    let mut tree = TreeState::new(PathBuf::from("/work"), create_entries(&PATHS), settings);
    let held = KeyEvent {
        kind: KeyEventKind::Repeat,
        ..press(KeyCode::Char('o'))
    };
    assert_eq!(tree.handle_key(&held), TreeOutcome::Consumed);
    assert_eq!(draw(&mut tree, 12, 2), ["› ▸ notes/", "  ▸ src/"]);
    let other = tree.handle_key(&press(KeyCode::Char('j')));
    assert_eq!(other, TreeOutcome::Ignored);
}

#[test]
fn a_tree_looks_like_one() {
    let mut tree = create_tree();
    assert!(tree.reveal(Path::new("/work/notes/2026/plan.md")));
    let rows = [
        "  ▾ notes/",
        "    ▾ 2026/",
        "›       plan.md",
        "      log.md",
        "      tasks.md",
        "  ▸ src/",
        "    README",
        "    todo.txt",
        "",
    ];
    assert_eq!(draw(&mut tree, 18, 9), rows);
    // A name too long for its row is cut like any other text.
    assert_eq!(
        draw(&mut tree, 12, 5)[2..5],
        ["›       pla…", "      log.md", "      tasks…"]
    );
}

#[test]
fn drawing_scrolls_no_more_than_it_must() {
    let mut tree = create_tree();
    assert!(tree.reveal(Path::new("/work/notes/2026/plan.md")));
    tree.scroll_to_end();
    let last_rows = ["  ▸ src/", "    README", "›   todo.txt"];
    assert_eq!(draw(&mut tree, 20, 3), last_rows);
    assert_eq!(draw(&mut tree, 20, 3), last_rows);
    assert_eq!(tree.page_rows(), 3);
    assert_eq!(tree.scroll_by(-1), -1);
    assert_eq!(draw(&mut tree, 20, 3)[1], "›   README");
    // A taller window has no blank rows below the last one.
    assert_eq!(draw(&mut tree, 20, 5)[4], "    todo.txt");
    // Without room for a row the first one is kept for the next size.
    let _ = draw(&mut tree, 20, 0);
    assert_eq!(tree.page_rows(), 0);
    assert_eq!(tree.apply(TreeMotion::PageUp), TreeOutcome::Consumed);
    assert_eq!(
        draw(&mut tree, 20, 5)[2..],
        ["› ▸ src/", "    README", "    todo.txt"]
    );
    let _ = tree.apply(TreeMotion::Start);
    assert_eq!(draw(&mut tree, 20, 2), ["› ▾ notes/", "    ▾ 2026/"]);
}

#[test]
fn each_kind_has_its_color_and_the_highlight_is_a_band() {
    let theme = Theme::from_background(Some(Color::Rgb(0x28, 0x2C, 0x34)), false);
    let own = Style::new().fg(Color::Rgb(1, 2, 3));
    let mut entries = create_entries(&["/work/a/", "/work/b.rs", "/work/c.md", "/work/d.zip"]);
    let mut painted = create_entries(&["/work/e.rs"]);
    painted[0].paint = Some(own.into());
    let mut hidden = create_entries(&["/work/f.rs"]);
    hidden[0].is_hidden = true;
    entries.extend(painted);
    entries.extend(hidden);
    let settings = TreeSettings::default().with_showing_hidden(true);
    let mut tree = TreeState::new(PathBuf::from("/work"), entries, settings);
    let buffer = draw_with(&mut tree, 12, 6, &theme);
    let color = |row: u16| buffer[(4, row)].fg;
    let role = |role: Role| theme.style(role).fg.unwrap_or_default();
    let expected = [
        role(Role::Accent),
        role(Role::Value),
        Color::Reset,
        role(Role::Muted),
        Color::Rgb(1, 2, 3),
        role(Role::Faint),
    ];
    assert_eq!([0, 1, 2, 3, 4, 5].map(color), expected);
    let band = theme.style(Role::Selected).bg.expect("a color");
    let is_in_band = |position: &(u16, u16)| buffer[*position].bg == band;
    assert!((0..12).all(|column| is_in_band(&(column, 0)) && !is_in_band(&(column, 1))));
    assert_eq!(buffer[(0, 0)].fg, role(Role::Accent));
}

#[test]
fn fresh_entries_keep_the_open_directories_and_the_highlight() {
    let mut tree = create_tree();
    assert!(tree.reveal(Path::new("/work/notes/log.md")));
    let mut paths = PATHS.to_vec();
    paths.insert(0, "/work/notes/a.md");
    tree.replace_entries(create_entries(&paths));
    assert_eq!(highlighted(&tree), "/work/notes/log.md");
    // Gone, the highlight is on the row that took its place.
    tree.replace_entries(create_entries(&["/work/notes/tasks.md", "/work/README"]));
    assert_eq!(highlighted(&tree), "/work/notes/tasks.md");
    // Nothing below is left either, so it goes up.
    tree.scroll_to_end();
    tree.replace_entries(create_entries(&["/work/notes/tasks.md"]));
    assert_eq!(highlighted(&tree), "/work/notes/tasks.md");
    tree.replace_entries(create_entries(&["/work/other.md"]));
    assert_eq!(highlighted(&tree), "/work/other.md");
    tree.replace_entries(Vec::new());
    assert_eq!(tree.highlighted_path(), None);
    // A directory that comes back is open as before.
    tree.replace_entries(create_entries(&PATHS));
    assert!(tree.highlight_path(Path::new("/work/notes/log.md")));
}

#[test]
fn hidden_entries_show_when_asked_for() {
    let mut tree = create_tree();
    let hidden = Path::new("/work/.git/config");
    assert!(!tree.reveal(hidden));
    tree.set_showing_hidden(true);
    assert_eq!(highlighted(&tree), "/work/notes");
    assert!(tree.reveal(hidden));
    tree.set_showing_hidden(false);
    assert_eq!(highlighted(&tree), "/work/notes");
}

#[test]
fn closing_everything_keeps_the_highlight_around_where_it_was() {
    let mut tree = create_tree();
    assert!(tree.reveal(Path::new("/work/notes/2026/plan.md")));
    tree.collapse_all();
    assert_eq!(highlighted(&tree), "/work/notes");
    press_all(&mut tree, "l");
    assert!(!tree.highlight_path(Path::new("/work/notes/2026/plan.md")));
}

#[test]
fn the_way_up_is_a_row_until_the_ceiling() {
    let mut tree = create_tree_below("/work/notes/2026");
    assert_eq!(highlighted(&tree), "/work/notes/2026/plan.md");
    assert_eq!(draw(&mut tree, 12, 2), ["    ../", "›   plan.md"]);
    press_all(&mut tree, "k");
    assert_eq!(tree.highlighted_path(), None);
    press_all(&mut tree, "hlHL ");
    assert_eq!(tree.highlighted_path(), None);
    let notes = PathBuf::from("/work/notes");
    let outcome = tree.handle_key(&press(KeyCode::Enter));
    assert_eq!(outcome, TreeOutcome::ParentChosen(notes.clone()));
    tree.set_root(notes);
    assert_eq!(tree.root(), Path::new("/work/notes"));
    assert_eq!(highlighted(&tree), "/work/notes/2026");
    // Two levels at once open the one between.
    let mut tree = create_tree_below("/work/notes/2026");
    tree.set_root(PathBuf::from("/work"));
    assert_eq!(highlighted(&tree), "/work/notes/2026");
    assert_eq!(draw(&mut tree, 12, 2), ["  ▾ notes/", "›   ▸ 2026/"]);
    tree.set_root(PathBuf::from("/work/src"));
    assert_eq!(highlighted(&tree), "/work/src/main.rs");
    assert!(tree.highlight_path(Path::new("/work")));
    assert_eq!(tree.highlighted_path(), None);
}

#[test]
fn the_old_root_is_highlighted_once_its_entry_comes() {
    let settings = || TreeSettings::default().with_ceiling("/work");
    let mut tree = TreeState::new(PathBuf::from("/work/new"), Vec::new(), settings());
    tree.set_root(PathBuf::from("/work"));
    assert_eq!(tree.highlighted_path(), None);
    let entries = create_entries(&["/work/a.md", "/work/new/", "/work/z.md"]);
    tree.replace_entries(entries.clone());
    assert_eq!(highlighted(&tree), "/work/new");
    // Someone who has moved since is left where they are.
    let mut tree = TreeState::new(PathBuf::from("/work/new"), Vec::new(), settings());
    tree.set_root(PathBuf::from("/work"));
    tree.replace_entries(create_entries(&["/work/a.md", "/work/z.md"]));
    let _ = tree.apply(TreeMotion::Down(1));
    tree.replace_entries(entries);
    assert_eq!(highlighted(&tree), "/work/z.md");
}
```

Create `crates/avandar-tui-widgets/tests/tree.rs`:

```rust
//! What a tree promises on a screen: a draw changes nothing and stays in its
//! area, and the highlighted row is in sight.
#![cfg(feature = "tree")]

mod support {
    #[expect(dead_code, reason = "a tree has no lines of its own to compare with")]
    pub mod drawing;
    pub mod themes;
}

use std::path::PathBuf;

use avandar_tui_widgets::Theme;
use avandar_tui_widgets::tree::{TreeEntry, TreeMotion, TreeSettings, TreeState};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use support::drawing::for_each_theme_and_size;

const MOTIONS: [TreeMotion; 9] = [
    TreeMotion::Down(2),
    TreeMotion::PageDown,
    TreeMotion::Expand,
    TreeMotion::End,
    TreeMotion::Collapse,
    TreeMotion::PageUp,
    TreeMotion::FirstSibling,
    TreeMotion::LastSibling,
    TreeMotion::Start,
];

/// Twelve directories inside each other, with wide, joined and decomposed
/// names beside them.
fn create_tree() -> TreeState {
    let names = [
        "\u{65E5}\u{672C}\u{8A9E}.md",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}.png",
        "re\u{301}sume\u{301}.pdf",
        "plain",
    ];
    let mut directory = PathBuf::from("/work/deep");
    let mut entries = Vec::new();
    for level in 0..12 {
        directory.push(format!("level-{level}"));
        let files = names.iter().map(|name| directory.join(name));
        entries.extend(files.map(|path| TreeEntry::new(path, false)));
    }
    let settings = TreeSettings::default().with_ceiling("/work");
    let mut tree = TreeState::new(PathBuf::from("/work/deep"), entries, settings);
    assert!(tree.reveal(&directory.join("plain")));
    tree
}

/// Draws over a screen of `~`, two cells from the left and one from the top.
fn draw(tree: &mut TreeState, theme: &Theme, width: u16, height: u16) -> (Buffer, Rect) {
    let area = Rect::new(2, 1, width, height);
    let screen = Rect::new(0, 0, width + 4, height + 2);
    let mut buffer = Buffer::filled(screen, Cell::new("~"));
    tree.to_widget_mut(theme).render(area, &mut buffer);
    (buffer, area)
}

#[test]
fn a_draw_stays_in_its_area_and_changes_nothing() {
    let mut tree = create_tree();
    let highlighted = tree.highlighted_path().map(ToOwned::to_owned);
    for_each_theme_and_size(|theme, size| {
        let (buffer, area) = draw(&mut tree, theme, size.width, size.height);
        for position in buffer.area.positions() {
            assert!(area.contains(position) || buffer[position].symbol() == "~");
        }
        assert_eq!(tree.page_rows(), size.height);
        let (again, _) = draw(&mut tree, theme, size.width, size.height);
        assert_eq!(again, buffer);
    });
    assert_eq!(tree.highlighted_path(), highlighted.as_deref());
}

#[test]
fn the_highlighted_row_is_on_the_screen_after_every_motion() {
    let theme = Theme::from_background(None, true);
    for height in 1..=9 {
        let mut tree = create_tree();
        for motion in MOTIONS {
            let _ = tree.apply(motion);
            let (buffer, area) = draw(&mut tree, &theme, 30, height);
            let is_marked = |row: &Rect| buffer[(row.x, row.y)].symbol() == "›";
            assert_eq!(area.rows().filter(is_marked).count(), 1, "{motion:?}");
        }
    }
}

#[test]
fn thousands_of_open_rows_are_no_problem() {
    let to_entry = |number: u32| TreeEntry::new(format!("/work/{number}/a.md").into(), false);
    let entries: Vec<TreeEntry> = (0..5000).map(to_entry).collect();
    let mut tree = TreeState::new("/work".into(), entries, TreeSettings::default());
    for _ in 0..3 {
        let _ = tree.apply(TreeMotion::Toggle);
        assert_eq!(tree.scroll_by(2), 2);
    }
    tree.scroll_to_end();
    let theme = Theme::from_background(None, false);
    let (buffer, area) = draw(&mut tree, &theme, 12, 5);
    assert_eq!(buffer[(area.x, area.bottom() - 1)].symbol(), "›");
}
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
}

#[test]
fn every_list_part_has_settings_of_its_own() {
```

with:

```rust
}

#[cfg(feature = "tree")]
#[test]
fn tree_settings() {
    use avandar_tui_widgets::tree::{TreeMotion, TreeSettings};

    let defaults = TreeSettings::default();
    assert_eq!(defaults.ceiling, None);
    assert!(!defaults.is_showing_hidden);
    let pressed = |key: char| {
        defaults
            .keys
            .motion_for(&KeyEvent::from(KeyCode::Char(key)))
    };
    assert_eq!(pressed('h'), Some(&TreeMotion::Collapse));
    assert_eq!(pressed('H'), Some(&TreeMotion::FirstSibling));
    assert_eq!(pressed('.'), None);

    let dot = KeyChord::character('.');
    let settings = defaults
        .with_keys(MotionTable::new([(dot, TreeMotion::Start)]))
        .with_ceiling("/work")
        .with_showing_hidden(true);
    let chords: Vec<KeyChord> = settings.keys.chords_for(&TreeMotion::Start).collect();
    assert_eq!(chords, [dot]);
    assert_eq!(settings.ceiling, Some("/work".into()));
    assert!(settings.is_showing_hidden);
}

#[test]
fn every_list_part_has_settings_of_its_own() {
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with `error[E0583]: file not found for module` for `settings`,
`state` and `view`.

- [ ] **Step 3: Write the tree**

The tree knows its rows, the highlighted one and the first one on the screen.
`tui-tree-widget` is told all three and asked for nothing. Three habits of the
widget shape `view.rs`:

- Its rows are known to it only after a draw, so one draw into a cell of scratch
  follows each new set of rows.
- It draws the indent of a deep row past the right edge of a narrow area, so it
  draws into a buffer of its own, and the area is copied from there.
- It shows an arrow only for a row that has children, so a closed directory is
  given one child that is never drawn.

Create `crates/avandar-tui-widgets/src/tree/settings.rs`:

```rust
//! Which keys move in a tree, how high it goes, and whether hidden files show.

use std::path::PathBuf;

use crossterm::event::KeyCode;

use crate::command::motion::{KeyChord, MotionTable};

/// What a key does in a tree.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeMotion {
    /// Up by this many rows.
    Up(u16),
    /// Down by this many rows.
    Down(u16),
    /// Up by the rows of the last draw.
    PageUp,
    /// Down by the rows of the last draw.
    PageDown,
    /// The first row.
    Start,
    /// The last row.
    End,
    /// Close a directory, or go to its parent.
    Collapse,
    /// Open a directory, or go to its first child.
    Expand,
    /// Open a closed directory, close an open one.
    Toggle,
    /// The first row in the same directory.
    FirstSibling,
    /// The last row in the same directory.
    LastSibling,
    /// Take the row.
    Open,
}

/// How a tree behaves.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct TreeSettings {
    /// Default: the arrows, h, j, k and l, H and L for the ends of a
    /// directory, Page Up, Page Down, Home, End, Space and Enter.
    pub keys: MotionTable<TreeMotion>,
    /// The highest directory the tree may show. With one, a `../` row leads
    /// up until it is reached. Default: none, no `../` row.
    pub ceiling: Option<PathBuf>,
    /// Whether hidden entries show. Default: no.
    pub is_showing_hidden: bool,
}

impl Default for TreeSettings {
    fn default() -> Self {
        Self {
            keys: create_keys(),
            ceiling: None,
            is_showing_hidden: false,
        }
    }
}

impl TreeSettings {
    /// Other keys.
    #[must_use]
    pub fn with_keys(mut self, keys: MotionTable<TreeMotion>) -> Self {
        self.keys = keys;
        self
    }

    /// A `../` row up to this directory.
    #[must_use]
    pub fn with_ceiling(mut self, ceiling: impl Into<PathBuf>) -> Self {
        self.ceiling = Some(ceiling.into());
        self
    }

    /// Whether hidden entries show.
    #[must_use]
    pub const fn with_showing_hidden(mut self, is_showing_hidden: bool) -> Self {
        self.is_showing_hidden = is_showing_hidden;
        self
    }
}

/// The arrows and vim's letters, Space to open and close, Enter to take.
/// Space and Enter count once while they are held.
fn create_keys() -> MotionTable<TreeMotion> {
    let keys = [
        (KeyCode::Up, TreeMotion::Up(1)),
        (KeyCode::Down, TreeMotion::Down(1)),
        (KeyCode::Left, TreeMotion::Collapse),
        (KeyCode::Right, TreeMotion::Expand),
        (KeyCode::PageUp, TreeMotion::PageUp),
        (KeyCode::PageDown, TreeMotion::PageDown),
        (KeyCode::Home, TreeMotion::Start),
        (KeyCode::End, TreeMotion::End),
        (KeyCode::Char(' '), TreeMotion::Toggle),
        (KeyCode::Enter, TreeMotion::Open),
    ];
    let letters = [
        ('k', TreeMotion::Up(1)),
        ('j', TreeMotion::Down(1)),
        ('h', TreeMotion::Collapse),
        ('l', TreeMotion::Expand),
        ('H', TreeMotion::FirstSibling),
        ('L', TreeMotion::LastSibling),
    ];
    MotionTable::new(keys.map(|(code, motion)| (KeyChord::plain(code), motion)))
        .with_bindings(letters.map(|(letter, motion)| (KeyChord::character(letter), motion)))
        .with_press_only(|motion| matches!(motion, TreeMotion::Toggle | TreeMotion::Open))
}
```

Create `crates/avandar-tui-widgets/src/tree/state.rs`:

```rust
//! Someone looking through a tree.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crossterm::event::{KeyEvent, KeyEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::build::{TreeEntry, TreeNodes, TreeRow};
use super::kind::parent_within;
use super::settings::{TreeMotion, TreeSettings};
use super::view::{DrawnTree, TreeView};
use crate::command::keys::is_press;
use crate::draw::DrawnAreas;
use crate::layout::scroll::{first_row_to_show, scroll_offset_by};
use crate::style::theme::Theme;

mod motion;
#[cfg(test)]
mod tests;

/// The rows of a page before the first draw.
const DEFAULT_PAGE_ROWS: u16 = 10;

/// A tree of files, which of its directories are open, and the highlighted
/// row.
#[derive(Debug)]
pub struct TreeState {
    root: PathBuf,
    /// Also what is hidden and what is outside the root.
    entries: Vec<TreeEntry>,
    settings: TreeSettings,
    nodes: TreeNodes,
    /// Also directories that are not in the tree now.
    open: HashSet<PathBuf>,
    rows: Vec<TreeRow>,
    /// Where the `../` row leads.
    way_up: Option<PathBuf>,
    /// A position in `rows`.
    highlighted: usize,
    /// To highlight as soon as there is an entry for it.
    awaited: Option<PathBuf>,
    /// The first row on the screen.
    first_shown: usize,
    page_rows: u16,
    drawn: DrawnTree,
    drawn_rows: DrawnAreas<PathBuf>,
}

/// What a key or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeOutcome {
    /// Nothing the tree has a use for.
    Ignored,
    /// The tree took it. It may need drawing again.
    Consumed,
    /// `Open` on a file.
    Chosen(PathBuf),
    /// `Open` on `../`. The app calls [`TreeState::set_root`] with this
    /// directory.
    ParentChosen(PathBuf),
}

impl TreeState {
    /// A tree with every directory closed and its first entry highlighted.
    #[must_use]
    pub fn new(root: PathBuf, entries: Vec<TreeEntry>, settings: TreeSettings) -> Self {
        let mut tree = Self {
            root,
            entries,
            settings,
            nodes: TreeNodes::default(),
            open: HashSet::new(),
            rows: Vec::new(),
            way_up: None,
            highlighted: 0,
            awaited: None,
            first_shown: 0,
            page_rows: DEFAULT_PAGE_ROWS,
            drawn: DrawnTree::default(),
            drawn_rows: DrawnAreas::new(),
        };
        tree.build();
        tree.highlight_first_entry();
        tree
    }

    /// The directory whose entries are the first level.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Show the tree from another directory. The old root is highlighted when
    /// it is below the new one, as soon as the tree has something for it.
    pub fn set_root(&mut self, root: PathBuf) {
        let old_root = std::mem::replace(&mut self.root, root);
        self.build();
        self.highlight_first_entry();
        self.first_shown = 0;
        self.awaited = None;
        if old_root != self.root && old_root.starts_with(&self.root) && !self.reveal(&old_root) {
            self.awaited = Some(old_root);
        }
    }

    /// Fresh entries. Open directories and the highlight stay when they are
    /// still there. Otherwise the highlight goes to the nearest row.
    pub fn replace_entries(&mut self, entries: Vec<TreeEntry>) {
        self.entries = entries;
        self.build_around_highlight();
    }

    /// Whether hidden entries are in the tree.
    pub fn set_showing_hidden(&mut self, is_showing_hidden: bool) {
        if self.settings.is_showing_hidden != is_showing_hidden {
            self.settings.is_showing_hidden = is_showing_hidden;
            self.build_around_highlight();
        }
    }

    /// Open every directory above `path` and highlight it. `false` when it is
    /// not in the tree.
    pub fn reveal(&mut self, path: &Path) -> bool {
        let Some(node) = self.nodes.find(path) else {
            return false;
        };
        let above = self.nodes.ancestors(node).map(Path::to_path_buf);
        self.open.extend(above);
        self.update_rows();
        self.highlight_path(path)
    }

    /// Closes every directory. The highlight goes to the one that was around
    /// it.
    pub fn collapse_all(&mut self) {
        while let Some(parent_row) = self.parent_of_highlighted() {
            self.highlighted = parent_row;
        }
        let path = self.path_at(self.highlighted).map(Path::to_path_buf);
        self.open.clear();
        self.update_rows();
        if let Some(path) = path {
            self.highlight_path(&path);
        }
    }

    /// `None` on the `../` row, and when the tree is empty.
    #[must_use]
    pub fn highlighted_path(&self) -> Option<&Path> {
        let row = self.rows.get(self.highlighted)?;
        Some(&self.nodes.node(row.node?).entry.path)
    }

    /// `false` when no row someone can see has this path. The path of the `../`
    /// row is the directory it leads to.
    pub fn highlight_path(&mut self, path: &Path) -> bool {
        let row = (0..self.rows.len()).find(|row| self.path_at(*row) == Some(path));
        if let Some(row) = row {
            self.awaited = None;
            self.highlighted = row;
        }
        row.is_some()
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> TreeOutcome {
        if key.kind == KeyEventKind::Release {
            return TreeOutcome::Ignored;
        }
        if self.settings.keys.is_repeat_to_drop(key) {
            return TreeOutcome::Consumed;
        }
        match self.settings.keys.motion_for(key).copied() {
            // An app's own table may not say that Enter counts once.
            Some(TreeMotion::Open) if !is_press(key) => TreeOutcome::Consumed,
            Some(motion) => self.apply(motion),
            None => TreeOutcome::Ignored,
        }
    }

    /// Moves the highlight, stopping at the ends. Returns how far it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.awaited = None;
        let (highlighted, moved) = scroll_offset_by(self.highlighted, rows, 1, self.rows.len());
        self.highlighted = highlighted;
        moved
    }

    /// Highlights the first row.
    pub fn scroll_to_start(&mut self) {
        self.awaited = None;
        self.highlighted = 0;
    }

    /// Highlights the last row someone can see.
    pub fn scroll_to_end(&mut self) {
        self.awaited = None;
        self.highlighted = self.rows.len().saturating_sub(1);
    }

    /// The rows there was room for at the last draw. Ten before it.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.page_rows
    }

    /// The tree as a widget. An empty one draws nothing.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        TreeWidget { tree: self, theme }
    }

    /// The path a row stands for: that of its entry, or where `../` leads.
    fn path_at(&self, row: usize) -> Option<&Path> {
        let way_up = self.way_up.as_deref();
        let node = self.rows.get(row)?.node;
        node.map_or(way_up, |node| Some(&self.nodes.node(node).entry.path))
    }

    /// The first row that is not `../`, if there is one.
    fn highlight_first_entry(&mut self) {
        let first_entry = self.rows.iter().position(|row| row.node.is_some());
        self.highlighted = first_entry.unwrap_or_default();
    }

    /// Builds the tree from the entries.
    fn build(&mut self) {
        let ceiling = self.settings.ceiling.as_deref();
        self.way_up = ceiling.and_then(|ceiling| parent_within(&self.root, ceiling));
        let is_showing_hidden = self.settings.is_showing_hidden;
        self.nodes = TreeNodes::from_entries(&self.root, &self.entries, is_showing_hidden);
        self.update_rows();
    }

    /// Builds the tree again. The highlight goes to the first of these that is
    /// left: its row, the rows after it, the rows before it.
    fn build_around_highlight(&mut self) {
        let order = (self.highlighted..self.rows.len()).chain((0..self.highlighted).rev());
        let old_paths: Vec<PathBuf> = order
            .filter_map(|row| self.path_at(row).map(Path::to_path_buf))
            .collect();
        self.build();
        let rows = (0..self.rows.len()).filter_map(|row| Some((self.path_at(row)?, row)));
        let rows: HashMap<&Path, usize> = rows.collect();
        let nearest = old_paths.iter().find_map(|path| rows.get(&**path).copied());
        match nearest {
            Some(row) => self.highlighted = row,
            None => self.highlight_first_entry(),
        }
        if let Some(awaited) = self.awaited.take()
            && !self.reveal(&awaited)
        {
            self.awaited = Some(awaited);
        }
    }

    fn update_rows(&mut self) {
        self.rows = self.nodes.to_rows(self.way_up.is_some(), &self.open);
        self.drawn.forget();
    }
}

struct TreeWidget<'a> {
    tree: &'a mut TreeState,
    theme: &'a Theme,
}

impl Widget for TreeWidget<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area);
        let Self { tree, theme } = self;
        tree.page_rows = area.height;
        tree.first_shown = first_row_to_show(
            tree.first_shown,
            tree.highlighted,
            usize::from(area.height),
            tree.rows.len(),
        );
        let view = TreeView {
            nodes: &tree.nodes,
            rows: &tree.rows,
            highlighted: tree.highlighted,
            first_shown: tree.first_shown,
        };
        tree.drawn.draw(&view, area, buffer, theme);
        let shown = tree.first_shown..tree.rows.len();
        let paths = shown.filter_map(|row| tree.path_at(row).map(Path::to_path_buf));
        let areas: Vec<(Rect, PathBuf)> = area.rows().zip(paths).collect();
        tree.drawn_rows.replace(areas);
    }
}
```

Create `crates/avandar-tui-widgets/src/tree/state/motion.rs`:

```rust
//! What each motion does to a tree.

use std::path::Path;

use super::{TreeOutcome, TreeState};
use crate::tree::build::TreeRow;
use crate::tree::settings::TreeMotion;

impl TreeState {
    /// Does what a motion says.
    pub fn apply(&mut self, motion: TreeMotion) -> TreeOutcome {
        self.awaited = None;
        let page = i32::from(self.page_rows.max(1));
        match motion {
            TreeMotion::Up(rows) => drop(self.scroll_by(-i32::from(rows))),
            TreeMotion::Down(rows) => drop(self.scroll_by(i32::from(rows))),
            TreeMotion::PageUp => drop(self.scroll_by(-page)),
            TreeMotion::PageDown => drop(self.scroll_by(page)),
            TreeMotion::Start => self.scroll_to_start(),
            TreeMotion::End => self.scroll_to_end(),
            TreeMotion::Collapse => self.collapse(),
            TreeMotion::Expand => self.expand(),
            TreeMotion::Toggle => self.toggle(),
            TreeMotion::FirstSibling => self.highlight_sibling(false),
            TreeMotion::LastSibling => self.highlight_sibling(true),
            TreeMotion::Open => return self.choose(),
        }
        TreeOutcome::Consumed
    }

    pub(super) fn parent_of_highlighted(&self) -> Option<usize> {
        self.rows.get(self.highlighted)?.parent_row
    }

    /// The highlighted directory and whether it is open, if there is something
    /// in it.
    fn highlighted_directory(&self) -> Option<(&Path, bool)> {
        let node = self.nodes.node(self.rows.get(self.highlighted)?.node?);
        let path = &*node.entry.path;
        node.has_children()
            .then(|| (path, self.open.contains(path)))
    }

    fn collapse(&mut self) {
        if let Some((_, true)) = self.highlighted_directory() {
            self.toggle();
        } else if let Some(parent_row) = self.parent_of_highlighted() {
            self.highlighted = parent_row;
        }
    }

    fn expand(&mut self) {
        match self.highlighted_directory() {
            Some((_, true)) => self.highlighted += 1,
            Some((_, false)) => self.toggle(),
            None => {}
        }
    }

    /// Opens or closes the highlighted directory, which keeps its place.
    fn toggle(&mut self) {
        let Some((path, is_open)) = self.highlighted_directory() else {
            return;
        };
        let path = path.to_path_buf();
        if is_open {
            self.open.remove(&path);
        } else {
            self.open.insert(path);
        }
        self.update_rows();
    }

    fn highlight_sibling(&mut self, is_last: bool) {
        let Some(row) = self.rows.get(self.highlighted) else {
            return;
        };
        let is_sibling = |other: &TreeRow| {
            other.parent_row == row.parent_row && other.node.is_some() && row.node.is_some()
        };
        let sibling = if is_last {
            self.rows.iter().rposition(is_sibling)
        } else {
            self.rows.iter().position(is_sibling)
        };
        self.highlighted = sibling.unwrap_or(self.highlighted);
    }

    fn choose(&mut self) -> TreeOutcome {
        let Some(path) = self.path_at(self.highlighted).map(Path::to_path_buf) else {
            return TreeOutcome::Consumed;
        };
        match self.rows[self.highlighted].node {
            None => TreeOutcome::ParentChosen(path),
            Some(node) if self.nodes.node(node).entry.is_directory => {
                self.toggle();
                TreeOutcome::Consumed
            }
            Some(_) => TreeOutcome::Chosen(path),
        }
    }
}
```

Create `crates/avandar-tui-widgets/src/tree/view.rs`:

```rust
//! Drawing the rows of a tree with `tui-tree-widget`.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Text;
use ratatui::widgets::StatefulWidget;
use tui_tree_widget::{Tree, TreeItem};

use super::build::{TreeEntry, TreeNodes, TreeRow, entry_name};
use super::kind::{FileKind, file_kind};
use crate::style::fit::truncate_to_width;
use crate::style::theme::{Role, Theme};

/// Before the highlighted row. The other rows get spaces.
const MARKER: &str = "› ";
const CLOSED: &str = "▸ ";
const OPEN: &str = "▾ ";
const NOTHING_TO_OPEN: &str = "  ";
/// The cells of each of the four.
const SYMBOL_WIDTH: usize = 2;
/// What the widget puts before a row for each directory it is in.
const INDENT_WIDTH: usize = 2;
/// The label of the way up.
const WAY_UP: &str = "../";
/// Stands for everything in a closed directory. Rows are numbered from zero.
const UNSEEN: usize = usize::MAX;

/// What is drawn, kept until the rows, the theme or the width change.
#[derive(Debug, Default)]
pub struct DrawnTree {
    made_for: Option<(Theme, u16)>,
    /// Each row goes by its number.
    items: Vec<TreeItem<'static, usize>>,
    widget: tui_tree_widget::TreeState<usize>,
}

/// The rows of a tree and which of them someone sees.
pub struct TreeView<'a> {
    pub nodes: &'a TreeNodes,
    pub rows: &'a [TreeRow],
    pub highlighted: usize,
    pub first_shown: usize,
}

impl DrawnTree {
    /// The rows are other ones now.
    pub const fn forget(&mut self) {
        self.made_for = None;
    }

    /// Draws `view` in `area`, which is inside `buffer`.
    pub fn draw(&mut self, view: &TreeView<'_>, area: Rect, buffer: &mut Buffer, theme: &Theme) {
        if view.rows.is_empty() || area.is_empty() {
            return;
        }
        let is_new = self.made_for != Some((*theme, area.width));
        if is_new {
            self.made_for = Some((*theme, area.width));
            self.items = view.create_items(theme, usize::from(area.width));
            self.widget = view.create_widget_state();
        }
        // The numbers of the rows are all different, so there is always a tree.
        let Ok(tree) = Tree::new(&self.items) else {
            return;
        };
        let tree = tree
            .highlight_symbol(MARKER)
            .highlight_style(theme.style(Role::Selected))
            .node_closed_symbol(CLOSED)
            .node_open_symbol(OPEN)
            .node_no_children_symbol(NOTHING_TO_OPEN);
        if is_new {
            // The widget counts its rows while it draws, and scrolls no further
            // than it has counted.
            let cell = Rect::new(0, 0, 1, 1);
            tree.clone()
                .render(cell, &mut Buffer::empty(cell), &mut self.widget);
        }
        self.widget.select(view.widget_path(view.highlighted));
        self.widget.scroll_up(usize::MAX);
        self.widget.scroll_down(view.first_shown);
        // In a buffer of its own, because the indent of a deep row may be wider
        // than the area.
        let mut drawn = Buffer::empty(area);
        for position in area.positions() {
            drawn[position] = buffer[position].clone();
        }
        tree.render(area, &mut drawn, &mut self.widget);
        view.style_marker(area, &mut drawn, theme);
        for position in area.positions() {
            buffer[position] = drawn[position].clone();
        }
    }
}

impl TreeView<'_> {
    /// The rows inside each other, for the widget. A closed directory holds one
    /// row nobody sees, so that a large tree costs what is open in it.
    fn create_items(&self, theme: &Theme, width: usize) -> Vec<TreeItem<'static, usize>> {
        // From the last row up, what is in a directory comes before it.
        let mut levels: Vec<Vec<TreeItem<'static, usize>>> = Vec::new();
        for (number, row) in self.rows.iter().enumerate().rev() {
            if levels.len() < row.depth + 2 {
                levels.resize_with(row.depth + 2, Vec::new);
            }
            let mut children = std::mem::take(&mut levels[row.depth + 1]);
            children.reverse();
            if children.is_empty() && self.has_children(row) {
                children.push(TreeItem::new_leaf(UNSEEN, ""));
            }
            let start = 2 * SYMBOL_WIDTH + row.depth * INDENT_WIDTH;
            let text = self.row_text(row, theme, width.saturating_sub(start));
            levels[row.depth].extend(TreeItem::new(number, text, children));
        }
        let mut top = levels.into_iter().next().unwrap_or_default();
        top.reverse();
        top
    }

    /// The open directories, as the widget names them.
    fn create_widget_state(&self) -> tui_tree_widget::TreeState<usize> {
        let mut widget = tui_tree_widget::TreeState::default();
        for row in self.rows {
            if let Some(parent_row) = row.parent_row {
                widget.open(self.widget_path(parent_row));
            }
        }
        widget
    }

    /// The widget's name for a row: its number, after those of the directories
    /// it is in.
    fn widget_path(&self, row: usize) -> Vec<usize> {
        let above = std::iter::successors(Some(row), |row| self.rows[*row].parent_row);
        let mut path: Vec<usize> = above.collect();
        path.reverse();
        path
    }

    fn has_children(&self, row: &TreeRow) -> bool {
        row.node
            .is_some_and(|node| self.nodes.node(node).has_children())
    }

    fn row_text(&self, row: &TreeRow, theme: &Theme, width: usize) -> Text<'static> {
        let Some(node) = row.node else {
            return Text::styled(WAY_UP, theme.style(Role::Muted));
        };
        let entry = &self.nodes.node(node).entry;
        let mut label = entry_name(&entry.path);
        if entry.is_directory {
            label.push('/');
        }
        let label = truncate_to_width(&label, width).into_owned();
        Text::styled(label, entry_style(entry, theme))
    }

    /// The widget draws the marker in the style of the row.
    fn style_marker(&self, area: Rect, buffer: &mut Buffer, theme: &Theme) {
        let rows = area.rows().zip(self.first_shown..);
        let marker = rows
            .filter(|(_, row)| *row == self.highlighted)
            .map(|(row, _)| Rect { width: 1, ..row });
        for cell in marker {
            buffer.set_style(cell, theme.selected_over(theme.style(Role::Accent)));
        }
    }
}

fn entry_style(entry: &TreeEntry, theme: &Theme) -> Style {
    if let Some(paint) = entry.paint {
        return paint.to_style(theme);
    }
    let role = match file_kind(&entry.path, entry.is_directory) {
        _ if entry.is_hidden => Role::Faint,
        FileKind::Directory => Role::Accent,
        FileKind::Program => Role::Value,
        FileKind::Data | FileKind::Media => Role::Info,
        FileKind::Archive | FileKind::Other => Role::Muted,
        FileKind::Document => return Style::new(),
    };
    theme.style(role)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 366 unit tests, 10 in `settings` and 3 in `tree`.

- [ ] **Step 5: See that a draw outside the area is caught**

In `draw` of `crates/avandar-tui-widgets/src/tree/view.rs`, put
`tree.render(area, buffer, &mut self.widget); return;` in place of
`tree.render(area, &mut drawn, &mut self.widget);`.

Run: `cargo test -p avandar-tui-widgets --all-features --test tree`

Expected: FAIL in `a_draw_stays_in_its_area_and_changes_nothing`. Put the line
back.

- [ ] **Step 6: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a tree of files"
```

### Task 5: The walk

**Files:**

- Create: `src/tree/walk.rs`, `src/tree/walk/tests.rs`, both in
  `crates/avandar-tui-widgets/`
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/avandar-tui-kit/Cargo.toml`,
  `crates/avandar-tui-kit/tests/widgets.rs`, and in
  `crates/avandar-tui-widgets/` `Cargo.toml`, `src/tree/mod.rs`,
  `tests/settings.rs`

- [ ] **Step 1: Write the failing tests, and add the feature**

In `Cargo.toml`, before:

```toml
# Grapheme boundaries for mouse selection over app-held text; already used by ratatui.
```

add:

```toml
# Lists directories, behind the widgets crate's `tree-walk` feature.
walkdir = "2"
```

Append to `crates/avandar-tui-kit/tests/widgets.rs`:

```rust
#[cfg(feature = "tree-walk")]
#[test]
fn umbrella_tree_shows_what_a_walk_found() {
    use avandar_tui_kit::widgets::tree::{TreeSettings, TreeState, WalkSettings, walk};

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let report = walk(std::slice::from_ref(&root), &WalkSettings::default());
    let mut tree = TreeState::new(root.clone(), report.entries, TreeSettings::default());
    assert!(tree.reveal(&root.join("src/lib.rs")));
}
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
tree = ["widgets", "avandar-tui-widgets/tree"]
```

with:

```toml
tree = ["widgets", "avandar-tui-widgets/tree"]
tree-walk = ["widgets", "avandar-tui-widgets/tree-walk"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
tree = ["dep:tui-tree-widget"]
```

with:

```toml
tree = ["dep:tui-tree-widget"]
# Reads the entries of a tree from the disk.
tree-walk = ["tree", "dep:walkdir"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
tui-tree-widget = { workspace = true, optional = true }
```

with:

```toml
tui-tree-widget = { workspace = true, optional = true }
walkdir = { workspace = true, optional = true }
```

In `crates/avandar-tui-widgets/src/tree/mod.rs`, replace:

```rust
mod view;
```

with:

```rust
mod view;
#[cfg(feature = "tree-walk")]
mod walk;
```

In `crates/avandar-tui-widgets/src/tree/mod.rs`, replace:

```rust
pub use state::{TreeOutcome, TreeState};
```

with:

```rust
pub use state::{TreeOutcome, TreeState};
#[cfg(feature = "tree-walk")]
pub use walk::{WalkReport, WalkSettings, walk};
```

Create `crates/avandar-tui-widgets/src/tree/walk/tests.rs`:

```rust
//! Walks over a directory made for each test.

use std::fs;
use std::path::{Path, PathBuf};

use super::{WalkReport, WalkSettings, walk};
#[cfg(unix)]
use crate::error::WidgetsError;

/// A directory that is removed with everything in it.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let directory = std::env::temp_dir().join(format!("walk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        for inside in ["b/.cache", "b/target/debug", "a", ".git"] {
            fs::create_dir_all(directory.join(inside)).expect("a directory");
        }
        for file in [
            "b/plan.md",
            "b/.cache/x",
            "b/target/debug/app",
            "a/1.md",
            ".git/config",
            "c",
        ] {
            fs::write(directory.join(file), "").expect("a file");
        }
        Self(directory)
    }

    /// What a walk found, relative to this place. Directories end in a slash.
    fn names(&self, report: &WalkReport) -> Vec<String> {
        let to_name = |path: &Path| {
            let parts = path.strip_prefix(&self.0).expect("below the place").iter();
            let parts: Vec<_> = parts.map(|part| part.to_string_lossy()).collect();
            parts.join("/")
        };
        let entries = report.entries.iter();
        entries
            .map(|entry| to_name(&entry.path) + if entry.is_directory { "/" } else { "" })
            .collect()
    }

    fn walk(&self, settings: &WalkSettings) -> WalkReport {
        walk(std::slice::from_ref(&self.0), settings)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn everything_but_hidden_names_is_listed_in_order() {
    let place = Place::new("order");
    let report = place.walk(&WalkSettings::default());
    let names = [
        "a/",
        "a/1.md",
        "b/",
        "b/plan.md",
        "b/target/",
        "b/target/debug/",
    ];
    let found = place.names(&report);
    assert_eq!(found[..6], names);
    assert_eq!(found[6..], ["b/target/debug/app", "c"]);
    assert!(report.entries.iter().all(|entry| !entry.is_hidden));
    assert!(report.errors.is_empty());
}

#[test]
fn hidden_names_say_that_they_are() {
    let place = Place::new("hidden");
    let settings = WalkSettings::default().with_hidden(true);
    let mut report = place.walk(&settings);
    report.entries.retain(|entry| entry.is_hidden);
    let names = [".git/", ".git/config", "b/.cache/", "b/.cache/x"];
    assert_eq!(place.names(&report), names);
}

#[test]
fn directories_can_be_skipped_and_the_depth_limited() {
    let place = Place::new("limits");
    let skipped = vec!["target".to_owned(), "c".to_owned()];
    let settings = WalkSettings::default().with_skipped_directories(skipped);
    // `c` is a file.
    let names = ["a/", "a/1.md", "b/", "b/plan.md", "c"];
    assert_eq!(place.names(&place.walk(&settings)), names);
    let settings = settings.with_max_depth(1);
    assert_eq!(place.names(&place.walk(&settings)), ["a/", "b/", "c"]);
}

#[test]
fn roots_are_read_in_turn_and_a_missing_one_is_skipped() {
    let place = Place::new("roots");
    let roots = ["b", "missing", "a", ".git"].map(|name| place.0.join(name));
    let settings = WalkSettings::default().with_max_depth(1);
    let report = walk(&roots, &settings);
    let names = ["b/plan.md", "b/target/", "a/1.md", ".git/config"];
    assert_eq!(place.names(&report), names);
    // What counts is the path below its root.
    assert!(report.entries.iter().all(|entry| !entry.is_hidden));
    assert!(report.errors.is_empty());
}

#[cfg(unix)]
#[test]
fn a_directory_that_cannot_be_read_hides_nothing_else() {
    use std::os::unix::fs::PermissionsExt;

    let place = Place::new("closed");
    let closed = place.0.join("a");
    let set_mode = |mode| fs::set_permissions(&closed, fs::Permissions::from_mode(mode));
    set_mode(0o000).expect("a closed directory");
    // Someone who runs the tests as root can read it all the same.
    let is_closed = fs::read_dir(&closed).is_err();
    let report = place.walk(&WalkSettings::default().with_max_depth(2));
    set_mode(0o700).expect("an open directory");
    let mut names = vec!["a/", "b/", "b/plan.md", "b/target/", "c"];
    if !is_closed {
        names.insert(1, "a/1.md");
    }
    assert_eq!(place.names(&report), names);
    let failed: Vec<&Path> = report.errors.iter().map(failed_path).collect();
    assert_eq!(failed, vec![&*closed; usize::from(is_closed)]);
}

#[cfg(unix)]
#[test]
fn links_are_listed_and_not_followed() {
    use std::os::unix::fs::symlink;

    let place = Place::new("links");
    symlink(&place.0, place.0.join("a/again")).expect("a link");
    symlink("itself", place.0.join("itself")).expect("a link");
    let settings = WalkSettings::default().with_max_depth(4);
    let found = place.names(&place.walk(&settings));
    assert_eq!(found[1..3], ["a/1.md", "a/again"]);
    assert_eq!(found.last().map(String::as_str), Some("itself"));
    // As a root a link is followed, and one that leads nowhere is an error.
    let roots = ["a/again/a", "itself"].map(|name| place.0.join(name));
    let report = walk(&roots, &settings);
    assert_eq!(place.names(&report), ["a/again/a/1.md", "a/again/a/again"]);
    let failed: Vec<&Path> = report.errors.iter().map(failed_path).collect();
    assert_eq!(failed, [&*roots[1]]);
}

#[cfg(unix)]
fn failed_path(error: &WidgetsError) -> &Path {
    let WidgetsError::WalkFailed { path, .. } = error else {
        panic!("{error} is not from a walk");
    };
    path
}
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
}

#[test]
fn every_list_part_has_settings_of_its_own() {
```

with:

```rust
}

#[cfg(feature = "tree-walk")]
#[test]
fn walk_settings() {
    use avandar_tui_widgets::tree::WalkSettings;

    let defaults = WalkSettings::default();
    assert!(!defaults.should_include_hidden && defaults.skipped_directories.is_empty());
    assert_eq!(defaults.max_depth, None);

    let settings = defaults
        .with_hidden(true)
        .with_skipped_directories(vec!["target".to_owned()])
        .with_max_depth(3);
    assert!(settings.should_include_hidden);
    assert_eq!(settings.skipped_directories, ["target"]);
    assert_eq!(settings.max_depth, Some(3));
}

#[test]
fn every_list_part_has_settings_of_its_own() {
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `walk` ``.
`Cargo.lock` gets `walkdir`, `same-file` and `winapi-util`.

- [ ] **Step 3: Write the walk**

A directory that cannot be read is in both lists of the report: it is there, and
what it holds is not known.

Create `crates/avandar-tui-widgets/src/tree/walk.rs`:

```rust
//! Reading the entries of a tree from the disk.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use walkdir::{DirEntry, WalkDir};

use super::build::TreeEntry;
use super::kind::is_hidden_below;
use crate::error::WidgetsError;

#[cfg(test)]
mod tests;

/// What a walk looks at.
#[non_exhaustive]
#[derive(Debug, Clone, Default)]
pub struct WalkSettings {
    /// Whether names that start with a dot are listed and entered. Default:
    /// no.
    pub should_include_hidden: bool,
    /// Directory names never listed and never entered, `target` for one.
    /// Default: none.
    pub skipped_directories: Vec<String>,
    /// How far below a root. 1 is what is directly in it. Default: no limit.
    pub max_depth: Option<usize>,
}

impl WalkSettings {
    /// Whether names that start with a dot are listed and entered.
    #[must_use]
    pub const fn with_hidden(mut self, should_include_hidden: bool) -> Self {
        self.should_include_hidden = should_include_hidden;
        self
    }

    /// Directory names to leave out.
    #[must_use]
    pub fn with_skipped_directories(mut self, skipped_directories: Vec<String>) -> Self {
        self.skipped_directories = skipped_directories;
        self
    }

    /// How far below a root to go.
    #[must_use]
    pub const fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = Some(max_depth);
        self
    }

    fn is_wanted(&self, entry: &DirEntry) -> bool {
        let name = entry.file_name();
        let is_hidden = name.as_encoded_bytes().starts_with(b".");
        let is_skipped =
            entry.file_type().is_dir() && self.skipped_directories.iter().any(|one| **one == *name);
        entry.depth() == 0 || !is_skipped && (self.should_include_hidden || !is_hidden)
    }
}

/// What a walk found, and what it could not read.
#[derive(Debug, Default)]
pub struct WalkReport {
    /// For each root in turn, in the order of the names.
    pub entries: Vec<TreeEntry>,
    /// One [`WalkFailed`](WidgetsError::WalkFailed) per path that could not be
    /// read.
    pub errors: Vec<WidgetsError>,
}

/// Everything below `roots`. The roots themselves are not listed, a root that
/// does not exist is skipped, and links are not followed.
///
/// It returns when everything has been read, so an app with a large tree calls
/// it in a task.
#[must_use]
pub fn walk(roots: &[PathBuf], settings: &WalkSettings) -> WalkReport {
    let mut report = WalkReport::default();
    for root in roots {
        let found = WalkDir::new(root)
            .max_depth(settings.max_depth.unwrap_or(usize::MAX))
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|entry| settings.is_wanted(entry));
        for entry in found {
            match entry {
                Ok(entry) if entry.depth() == 0 => {}
                Ok(entry) => report.entries.push(create_tree_entry(&entry, root)),
                Err(error) if is_missing_root(&error) => {}
                Err(error) => report.errors.push(to_walk_failed(error, root)),
            }
        }
    }
    report
}

fn create_tree_entry(entry: &DirEntry, root: &Path) -> TreeEntry {
    let is_hidden = is_hidden_below(entry.path(), root);
    TreeEntry {
        is_hidden,
        ..TreeEntry::new(entry.path().to_path_buf(), entry.file_type().is_dir())
    }
}

fn is_missing_root(error: &walkdir::Error) -> bool {
    let kind = error.io_error().map(io::Error::kind);
    error.depth() == 0 && kind == Some(ErrorKind::NotFound)
}

fn to_walk_failed(error: walkdir::Error, root: &Path) -> WidgetsError {
    let path = error.path().unwrap_or(root).to_path_buf();
    // Only a walk that follows links has errors of its own.
    let source = error.into_io_error();
    WidgetsError::WalkFailed {
        path,
        source: source.unwrap_or_else(|| ErrorKind::Other.into()),
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets -p avandar-tui-kit --all-features`

Expected: PASS, at least 372 unit tests, 11 in `settings`, and 4 in `widgets` of the
umbrella.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-kit crates/avandar-tui-widgets
git commit -m "feat(widgets): read the entries of a tree from the disk"
```

### Task 6: Clicks

**Files:**

- Modify: `src/pick/mod.rs`, `src/pick/fuzzy.rs`, `src/pick/fuzzy/state.rs`,
  `src/tree/mod.rs`, `src/tree/state.rs`, `tests/pick.rs`, `tests/tree.rs`, all
  in `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

Highlighting what a click names puts the marker where the click was.

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust
mod clicks {
```

with:

```rust
mod clicks {
    #[cfg(feature = "fuzzy")]
    use avandar_tui_widgets::pick::FuzzyTarget;
```

In `crates/avandar-tui-widgets/tests/pick.rs`, replace:

```rust
    test_that_a_click_finds_its_row!(in_a_checklist, create_checklist(20), ChecklistTarget::Row);
```

with:

```rust
    test_that_a_click_finds_its_row!(in_a_checklist, create_checklist(20), ChecklistTarget::Row);
    #[cfg(feature = "fuzzy")]
    test_that_a_click_finds_its_row!(in_a_fuzzy_picker, create_fuzzy(20), FuzzyTarget::Item);
```

In `crates/avandar-tui-widgets/tests/tree.rs`, replace:

```rust
//! area, and the highlighted row is in sight.
```

with:

```rust
//! area, the highlighted row is in sight, and a click finds the row under it.
```

In `crates/avandar-tui-widgets/tests/tree.rs`, replace:

```rust
    assert_eq!(buffer[(area.x, area.bottom() - 1)].symbol(), "›");
}
```

with:

```rust
    assert_eq!(buffer[(area.x, area.bottom() - 1)].symbol(), "›");
}

#[cfg(feature = "mouse")]
#[test]
fn a_click_finds_the_row_under_it() {
    use avandar_tui_widgets::tree::TreeTarget;
    use ratatui_mouse::HitAreas;

    let theme = Theme::from_background(None, false);
    let mut tree = create_tree();
    let mut hit_areas = HitAreas::new();
    tree.register_hit_areas(&mut hit_areas, |target| target);
    assert!(hit_areas.is_empty());
    tree.scroll_to_start();
    let (_, area) = draw(&mut tree, &theme, 30, 9);
    tree.register_hit_areas(&mut hit_areas, |target| target);
    assert_eq!(hit_areas.iter().count(), 9);
    for (row, (row_area, target)) in area.rows().zip(hit_areas.iter()) {
        assert_eq!(row_area, row);
        let TreeTarget::Row(path) = target else {
            panic!("{target:?} is not a row");
        };
        assert!(tree.highlight_path(path));
        let (buffer, _) = draw(&mut tree, &theme, 30, 9);
        assert_eq!(buffer[(row.x, row.y)].symbol(), "›");
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with `error[E0432]: unresolved import` for `TreeTarget` and
`FuzzyTarget`, and `error[E0599]: no method named register_hit_areas`.

- [ ] **Step 3: Hand out the areas**

Both parts record them already.

In `crates/avandar-tui-widgets/src/pick/fuzzy/state.rs`, replace:

```rust
    Cancelled,
```

with:

```rust
    Cancelled,
}

/// What is under the pointer in a picker.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FuzzyTarget {
    /// An item. A click calls [`FuzzyState::highlight_row`].
    Item(usize),
```

In `crates/avandar-tui-widgets/src/pick/fuzzy/state.rs`, replace:

```rust

    pub(super) fn split_rows(&self, size: Size) -> FuzzyLayout {
```

with:

```rust

    /// Adds the area of every item of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<U>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<U>,
        mut to_target: impl FnMut(FuzzyTarget) -> U,
    ) {
        self.list
            .register_hit_areas(hit_areas, |item| to_target(FuzzyTarget::Item(item)));
    }

    pub(super) fn split_rows(&self, size: Size) -> FuzzyLayout {
```

In `crates/avandar-tui-widgets/src/pick/fuzzy.rs`, replace:

```rust
pub use matcher::{FuzzyMatch, FuzzyMatcher};
```

with:

```rust
pub use matcher::{FuzzyMatch, FuzzyMatcher};
#[cfg(feature = "mouse")]
pub use state::FuzzyTarget;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
pub use filter::{FilterOutcome, FilterState};
```

with:

```rust
pub use filter::{FilterOutcome, FilterState};
#[cfg(all(feature = "fuzzy", feature = "mouse"))]
pub use fuzzy::FuzzyTarget;
```

In `crates/avandar-tui-widgets/src/tree/state.rs`, replace:

```rust
    ParentChosen(PathBuf),
```

with:

```rust
    ParentChosen(PathBuf),
}

/// What is under the pointer in a tree.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeTarget {
    /// The path of the row. For the `../` row, the directory it leads to. A
    /// click calls [`TreeState::highlight_path`].
    Row(PathBuf),
```

In `crates/avandar-tui-widgets/src/tree/state.rs`, replace:

```rust

    /// The path a row stands for: that of its entry, or where `../` leads.
```

with:

```rust

    /// Adds the area of every row of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(TreeTarget) -> T,
    ) {
        self.drawn_rows
            .register(hit_areas, |path| to_target(TreeTarget::Row(path)));
    }

    /// The path a row stands for: that of its entry, or where `../` leads.
```

In `crates/avandar-tui-widgets/src/tree/mod.rs`, replace:

```rust
pub use settings::{TreeMotion, TreeSettings};
```

with:

```rust
pub use settings::{TreeMotion, TreeSettings};
#[cfg(feature = "mouse")]
pub use state::TreeTarget;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 372 unit tests, 11 in `pick` and 4 in `tree`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): say where the rows of the picker and the tree are"
```

### Task 7: How long a key takes

The picker matches on the thread that draws, so an app has to know how many
items that is good for. This measures it.

**Files:**

- Create: `crates/avandar-tui-widgets/examples/fuzzy_speed.rs`
- Modify: `crates/avandar-tui-widgets/Cargo.toml`

- [ ] **Step 1: Write the measurement**

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml

[lints]
```

with:

```toml

[[example]]
name = "fuzzy_speed"
required-features = ["fuzzy"]

[lints]
```

Create `crates/avandar-tui-widgets/examples/fuzzy_speed.rs`:

```rust
//! Measures how long the fuzzy picker takes for one key over 50,000 paths.
//!
//! ```sh
//! cargo run --release -p avandar-tui-widgets --example fuzzy_speed --features fuzzy
//! ```
//!
//! The docs quote what it prints: `docs/widgets.md`, about the fuzzy picker.

use std::time::Instant;

use avandar_tui_widgets::pick::{FuzzyItem, FuzzyState};

const NUM_PATHS: usize = 50_000;
/// The time printed is the one in the middle, so a busy moment of the machine is
/// not in it.
const NUM_ROUNDS: usize = 9;

const AREAS: [&str; 5] = ["projects", "areas", "resources", "archive", "inbox"];
const NAMES: [&str; 7] = [
    "roadmap-spec",
    "meeting_notes",
    "explanation",
    "plan",
    "re\u{301}sume\u{301}",
    "budget-2026",
    "README",
];

fn main() {
    let items: Vec<FuzzyItem<usize>> = (0..NUM_PATHS).map(create_item).collect();
    let num_bytes: usize = items.iter().map(|item| item.text.len()).sum();
    println!("{NUM_PATHS} paths of {} bytes each", num_bytes / NUM_PATHS);
    let mut picker = FuzzyState::new("Files", items);
    for query in ["p", "plan", "roadmapspec 42", "resume", "nowhere"] {
        let mut times = Vec::with_capacity(NUM_ROUNDS);
        for _ in 0..NUM_ROUNDS {
            picker = picker.with_query("");
            let start = Instant::now();
            let _ = picker.handle_paste(query);
            times.push(start.elapsed());
        }
        times.sort_unstable();
        let time = times[NUM_ROUNDS / 2];
        println!(
            "{query:<16} {:>6} matches {time:>8.1?}",
            picker.num_matches()
        );
    }
}

fn create_item(number: usize) -> FuzzyItem<usize> {
    let area = AREAS[number % AREAS.len()];
    let name = NAMES[number % NAMES.len()];
    FuzzyItem {
        data: number,
        text: format!(
            "~/{area}/clients/client-{}/2026/{number}/{name}.md",
            number % 97
        ),
        group: Some(area.to_owned()),
        paint: None,
    }
}
```

- [ ] **Step 2: Run it three times**

Run:
`cargo run --release -p avandar-tui-widgets --example fuzzy_speed --features fuzzy`

Expected: `50000 paths of 51 bytes each`, and for each of five queries the number
of its matches and the middle one of nine times. With Rust 1.88 on an Apple M4
Pro these were 15 to 20 ms: 20 for `p`, 18 for `plan`, 16 for `roadmapspec 42`,
17 for `resume`, 15 for `nowhere`. `docs/widgets.md` quotes them in Task 8.

A slower or a busy machine prints more, and the docs keep the numbers above. Numbers three
times as high on a similar machine mean that something is made per item that was
made per query: look in `FuzzyMatcher::find`, whose buffers live as long as the
matcher.

- [ ] **Step 3: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "test(widgets): measure the fuzzy picker over many paths"
```

### Task 8: Finish

**Files:**

- Modify: `README.md`, `docs/widgets.md`, `docs/architecture.md`, and in
  `crates/avandar-tui-widgets/` `README.md`, `src/lib.rs`, `src/pick/mod.rs`,
  `src/tree/mod.rs`
- Delete: `docs/plans/m11-fuzzy-tree.md`

- [ ] **Step 1: Write the docs**

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
//! | [`ChecklistState`] | Rows to turn on and off, and to add to |
```

with:

```rust
//! | [`ChecklistState`] | Rows to turn on and off, and to add to |
//!
//! With the `fuzzy` feature, [`FuzzyState`] is a field and what it finds, the
//! best match first.
```

In `crates/avandar-tui-widgets/src/tree/mod.rs`, replace:

```rust
//! A tree of files from a flat list of paths.
```

with:

```rust
//! A tree of files from a flat list of paths.
//!
//! The app reads the disk, or `walk` does with the `tree-walk` feature, and
//! [`TreeState`] shows what they found. It opens and closes directories and
//! says which file was chosen, and never looks at the disk itself.
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! feature, menus are made from the definition of a program's commands.
//!
//! With the `mouse` feature, the tabs, the palette and the lists say where each
//! of their rows and labels is on the screen.
```

with:

```rust
//! feature, menus are made from the definition of a program's commands. With
//! `fuzzy` there is a picker that finds things by some of their text.
//!
//! With the `tree` feature, `tree` shows files from a list of paths, and with
//! `tree-walk` it can read that list from the disk.
//!
//! With the `mouse` feature, the tabs, the palette, the lists and the tree say
//! where each of their rows and labels is on the screen.
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
/// Compiles the README's examples.
#[cfg(doctest)]
```

with:

```rust
/// Compiles the README's examples with the features they use.
#[cfg(all(doctest, feature = "fuzzy", feature = "tree"))]
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
- `pick`: menus, questions, listings with a search, checklists, and lists of rows
  of any height.
```

with:

```markdown
- `pick`: menus, questions, listings with a search, checklists, lists of rows of
  any height, and a fuzzy picker.
- `tree`: a tree of files, and a walk that reads one from the disk.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
and `register_hit_areas` on the tabs, the palette and the lists: where each tab
and each row is on the screen. The umbrella turns it on when both its `mouse`
and its `widgets` are on.

The `clap` feature makes menus from the definition of a
[clap](https://docs.rs/clap) program.
```

with:

```markdown
and `register_hit_areas` on the tabs, the palette, the lists and the tree: where
each tab and each row is on the screen. The umbrella turns it on when both its
`mouse` and its `widgets` are on.

The other features each add a part and the dependency behind it. The umbrella has
them under the same names.

| Feature | Adds | Dependency |
| --- | --- | --- |
| `clap` | Menus from the definition of a [clap](https://docs.rs/clap) program | `clap` |
| `fuzzy` | The fuzzy picker | `nucleo-matcher`, under the MPL-2.0 license |
| `tree` | The tree of files | `tui-tree-widget` |
| `tree-walk` | `tree`, and the walk over the disk | `walkdir` |
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
## License

MIT.
```

with:

````markdown
## Finding a file

The fuzzy picker finds an item by some of its text, and the tree shows where it
is. Both take what the app has: neither reads the disk.

```rust
use std::path::PathBuf;

use avandar_tui_widgets::pick::{FuzzyItem, FuzzyOutcome, FuzzyState};
use avandar_tui_widgets::tree::{TreeEntry, TreeSettings, TreeState};
use crossterm::event::{KeyCode, KeyEvent};

let paths = ["/work/docs/roadmap-spec.md", "/work/docs/plan.md", "/work/todo.md"];
let items = paths.map(|path| FuzzyItem {
    data: PathBuf::from(path),
    text: path.to_owned(),
    group: None,
    paint: None,
});
let mut picker = FuzzyState::new("Files", items.to_vec());
let _ = picker.handle_paste("mapspec");
let outcome = picker.handle_key(&KeyEvent::from(KeyCode::Enter));
assert_eq!(outcome, FuzzyOutcome::Chosen(0));

let entries = paths.map(|path| TreeEntry::new(PathBuf::from(path), false));
let mut tree = TreeState::new("/work".into(), entries.to_vec(), TreeSettings::default());
assert!(tree.reveal(&picker.items()[0].data));
```

## License

MIT. An app that turns `fuzzy` on also ships
[nucleo-matcher](https://crates.io/crates/nucleo-matcher), which is MPL-2.0.
````

In `README.md`, replace:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets`, with `clap` for more | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals, a status line, and menus and lists to choose from |
```

with:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets`, with `clap`, `fuzzy`, `tree` and `tree-walk` for more | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals, a status line, menus and lists to choose from, a fuzzy picker, and a tree of files |
```

Run `grep -c 'except flags' README.md` and require exactly `1`.

In `docs/widgets.md`, replace:

```markdown
| `ChecklistState` | Rows to turn on and off, and to add to | Is checked. Enter gives all checked ones. |
```

with:

```markdown
| `ChecklistState` | Rows to turn on and off, and to add to | Is checked. Enter gives all checked ones. |
| `FuzzyState`, with the feature `fuzzy` | Thousands of things found by typing, in groups | Is a position |
```

In `docs/widgets.md`, replace:

```markdown
  default. `default_settings()` gives a part's own settings to change.
```

with:

```markdown
  default, and `typing()` in the fuzzy picker. `default_settings()` gives a
  part's own settings to change.
```

In `docs/widgets.md`, replace:

```markdown
  key, a menu by its position in each menu, the others by position.
```

with:

```markdown
  key, a menu by its position in each menu, the others by position. The fuzzy
  picker has `replace_items` for a new search and `reload_items` for the same
  one.
```

In `docs/widgets.md`, replace:

```markdown

## The mouse
```

with:

```markdown

### The fuzzy picker

`FuzzyState` is a field and a list of what the text in it finds, and is behind
the feature `fuzzy`. An item has a text, which is shown and searched, a group it
is listed under, and the app's own data.

| The query | Finds |
| --- | --- |
| `road spec` | Every word as one run of letters, in any order |
| `roadmapspec` | `roadmap-spec.md`: `-`, `_` and `.` count in neither |
| `resume` | `Résumé` as well: case and accents do not count |
| `README`, `résumé` | Only these: a capital makes case count, and an accent makes accents count |

Each group lists its best match first, and the first item of all is highlighted.
Groups never change places while someone types. A match at the start of a word
is better than one inside it.

Matching runs when a key changes the query, on the thread that calls
`handle_key`. One key over 50,000 paths of 50 bytes took 15 to 20 milliseconds
in a release build on an Apple M4 Pro. `examples/fuzzy_speed.rs` measures it
again. An app with many more gives a `FuzzyMatcher` to a task and the picker
only what it finds. The matcher looks for one query in one text and says where
it is.

nucleo gives the scores. Its own search is not used: version 0.3.1 misses a run
at the end of a text outside ASCII, and a word that starts with two digits, a
date for one.

## Trees of files

`tree` shows a flat list of paths as a tree, behind the feature `tree`. An app
gives it a `TreeEntry` for each path and need not name the directories between
them. `TreeState` never looks at the disk.

| Key | Does |
| --- | --- |
| Up and Down, k and j | Moves by a row |
| Right, l | Opens a directory, then goes into it |
| Left, h | Closes a directory, or goes to the one around the row |
| Space | Opens or closes a directory |
| H, L | Goes to the first or the last row in the same directory |
| Page Up, Page Down, Home, End | As in a list |
| Enter | Takes a file, opens or closes a directory |

`TreeSettings::keys` is this table, for an app to change. Showing hidden files
and reading the disk again are the app's own keys, with `set_showing_hidden` and
`replace_entries`.

- **Fresh entries** keep the open directories and the highlight. When the
  highlighted file is gone, the highlight goes to the row that took its place.
- **The way up.** With a `ceiling` the first row is `../` until the root is the
  ceiling. Enter on it answers `ParentChosen`. The app calls `set_root` with that
  directory, and `replace_entries` when it has read it. The old root is
  highlighted as soon as it is in the tree.
- **`reveal`** opens every directory around a path and highlights it.
- **Hidden** is what the app says of an entry. `is_hidden_below` answers it for a
  path and a root.
- **Colors** go by `file_kind`, which reads the name only. An entry with a
  `paint` has that one, and a hidden entry is faint.

`tui-tree-widget` draws the tree and is in no public signature. Which rows there
are, which one is highlighted and which is the first on the screen are worked
out by the crate, so a tree moves before its first draw. The styled rows are
made again only when the rows, the theme or the width change.

### Reading the disk

`walk`, behind the feature `tree-walk`, reads everything below some roots into
entries, in the order of the names. `WalkSettings` leaves out hidden names, which
is the default, directories by name, and what is deeper than some level. Links
are listed and not followed.

What cannot be read is in the report's `errors`, one `WalkFailed` for each path,
and everything else is in its `entries`. `walk` returns when it is done, so an
app calls it in a task.

## The mouse
```

In `docs/widgets.md`, replace:

```markdown
| The lists of `pick` | `MenuTarget::Row(row)` and so on, one type for each | The same two |
```

with:

```markdown
| The lists of `pick` | `MenuTarget::Row(row)` and so on, one type for each | The same two |
| `TreeState` | `TreeTarget::Row(path)` | `highlight_path(&path)`, and `apply(TreeMotion::Open)` when a click is to open |
```

In `docs/architecture.md`, replace:

```markdown
| `clap` | The definition of a program's commands, enabled only by the widgets crate's `clap` feature, which makes menus from it. |
```

with:

```markdown
| `clap` | The definition of a program's commands, enabled only by the widgets crate's `clap` feature, which makes menus from it. |
| `nucleo-matcher` | How well a text fits a query, enabled only by the widgets crate's `fuzzy` feature. Its license is MPL-2.0. |
| `tui-tree-widget` | Drawing a tree of files, enabled only by the widgets crate's `tree` feature. |
| `walkdir` | Listing what is below a directory, enabled only by the widgets crate's `tree-walk` feature. |
```

In `docs/architecture.md`, replace:

```markdown
| `pick` | Menus, questions, listings, checklists and other lists to choose from |
```

with:

```markdown
| `pick` | Menus, questions, listings, checklists, the fuzzy picker and other lists to choose from |
| `tree` | A tree of files, and the walk that reads its entries |
```

In `docs/architecture.md`, replace:

```markdown

A part that is clicked also remembers where it drew each of its things, in
```

with:

```markdown

The tree is the one part without lines: `tui-tree-widget` draws it, in
`tree/view.rs`. The widget is told each time which rows there are, which one is
highlighted and which comes first, and is asked nothing. `tree/build.rs` makes
the rows and `tree/state.rs` moves in them. Only `tree/walk.rs` reads the disk.

A part that is clicked also remembers where it drew each of its things, in
```

In `docs/architecture.md`, replace:

```markdown
| `ratatui-mouse` | `HitAreas`, behind the feature `mouse`. The tabs, the palette and the lists add where their labels and rows are. |
| `clap` | The definition of a program's commands, behind the feature `clap`. Its `Command` is in public signatures. |
```

with:

```markdown
| `ratatui-mouse` | `HitAreas`, behind the feature `mouse`. The tabs, the palette, the lists and the tree add where their labels and rows are. |
| `clap` | The definition of a program's commands, behind the feature `clap`. Its `Command` is in public signatures. |
| `nucleo-matcher` | The score of a match in the fuzzy picker, behind the feature `fuzzy`. The crate finds the matches itself. |
| `tui-tree-widget` | Drawing the tree, behind the feature `tree`. |
| `walkdir` | Reading directories, behind the feature `tree-walk`. |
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
lints with Rust 1.88, the other two with stable. The crate has at least 372 unit tests
and 28 doc tests. Fix what they report, then run all of them again.

- [ ] **Step 3: Know why no terminal layer runs**

The picker and the tree read keys `m10-keys` proved, draw glyphs `m4-style`
measured, and hand out areas the way `m10-widget-lab` clicked them. Layers 3 to 7
have nothing new to prove here. `m12-form` runs all of them for the whole crate,
with a fuzzy picker in its form.

- [ ] **Step 4: Delete this plan and commit**

```sh
git rm docs/plans/m11-fuzzy-tree.md
git add README.md docs crates/avandar-tui-widgets
git commit -m "docs(widgets): describe the fuzzy picker and the tree"
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.
