# `m5-huckleberry-data-table` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** huckleberry-cli's summary table is the toolkit's data table, printed
and browsed, and what `h summary` prints into a pipe does not change by a byte.

**Architecture:** The column catalog turns the days into a `DataTable`. Printing
asks it for its lines at full width. Browsing keeps a `DataTableState`: the app
turns a key into one of its motions, records the size before each draw because
the shell draws lines and has no frame for the table, and gets back which cell
was opened. The panel's height is shared by `split_table_and_chart`.

**Tech Stack:** Rust edition 2024, ratatui 0.30, and `avandar-tui-kit` with
features `charts`, `term` and `widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M5](../specs/roadmap.md#m5-avandar-tui-charts),
[data table](../specs/avandar-tui-charts.md#data-table),
[what a reader will notice](../specs/avandar-tui-charts.md#what-a-reader-will-notice)
and [the adoption](../specs/avandar-tui-charts.md#m5-huckleberry-data-table).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m5-huckleberry-plots`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/render/summary/comparison/graph.rs \| grep -c "fn create_plot"` | `1` |
| The app passes at its base | `git switch -c feat/toolkit-data-table origin/feat/toolkit && cargo test --locked` | 1,473 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

The toolkit's commit does not move here: the one that `Cargo.toml` names has the
table. Keep the plots pin even if ATK-56 or ATK-63 has just landed.
The day column uses fixed labels with a minimum of 11 cells. ATK-57
precedes the first browsed free-text row labels, outside this work.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `charts` has the items under [Consumes](#consumes) at its root | `cargo doc -p avandar-tui-charts --no-deps`, then its index page | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| A motion does nothing before the first `record_size`, and in a table without rows | The comment of `DataTableState::apply` | The tests draw once before the first key, and the app always has a row for today. Nothing else rests on it. |
| `Theme` has `shared()`, `style()` and `paint_line()` | `grep -n "pub.* fn " src/theme.rs` | Use the names that are there. |
| `render::summary::chart::lines` takes the rows, a column, the units, a size and a theme | `grep -n "fn lines" -A6 src/render/summary/chart.rs` | Pass what it takes. |
| `tests/support/piped_output.py` exists | `ls tests/support` | It belongs to `m4-huckleberry-width`: finish that first. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::charts
impl TableColumn {
    pub fn new(heading: impl Into<String>, minimum_width: u16) -> Self;
    pub fn with_group(self, group: impl Into<String>) -> Self;
    pub fn with_subgroup(self, subgroup: impl Into<String>) -> Self;
}
impl TableRow {
    pub fn new(label: impl Into<String>, cells: Vec<Option<String>>) -> Self;
    pub fn with_paint(self, paint: impl Into<Paint>) -> Self;
    pub fn with_selected_paint(self, paint: impl Into<Paint>) -> Self;
}
impl DataTable {
    pub const fn new(columns: Vec<TableColumn>, rows: Vec<TableRow>) -> Self;
    pub fn with_label_column(self, heading: impl Into<String>, minimum_width: u16) -> Self;
    pub fn with_notes(self, notes: Vec<Line<'static>>) -> Self;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub const fn browse<'a>(&'a self, state: &'a DataTableState) -> BrowsedTable<'a>;
}
impl BrowsedTable<'_> {
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

#[non_exhaustive]
pub enum DataTableMotion {
    PreviousRow, NextRow, FirstRow, LastRow, PageUp, PageDown,
    PreviousColumn, NextColumn, FirstColumn, LastColumn,
    FirstVisibleColumn, LastVisibleColumn, Activate,
}
#[non_exhaustive]
pub enum DataTableOutcome { Ignored, Consumed, Activated { row: usize, column: usize } }
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DataTableState { /* private */ }
impl DataTableState {
    pub fn apply(&mut self, motion: DataTableMotion) -> DataTableOutcome;
    pub fn record_size(&mut self, table: &DataTable, size: Size);
    pub fn selected_column(&self, table: &DataTable) -> Option<usize>;
    pub const fn scroll_position(&self) -> (usize, usize);
}

pub struct TableChartSplit { pub num_body_rows: u16, pub num_gap_rows: u16, pub num_chart_rows: u16 }
pub fn split_table_and_chart(panel_height: u16, num_fixed_rows: u16, num_body_lines: usize) -> TableChartSplit;

// avandar_tui_kit::widgets::style
pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> usize;
```

### Produces

```rust
// src/render/summary/columns.rs
pub fn create_table(rows: &[DaySummary], units: Units, theme: Theme) -> DataTable;
impl Column {
    pub fn figure(&self, row: &DaySummary, units: Units) -> Option<String>;
}

// src/render/summary/view.rs
pub struct ComparedCell { pub row: usize, pub column: usize }
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State { pub comparison: Option<ComparedCell>, /* .. */ }
impl State {
    pub const fn is_comparing(&self) -> bool;
    pub fn apply(&mut self, key: KeyEvent) -> bool;
}
```

`View` and its three functions, `render::summary::{lines, heading_row,
data_row}` and `Column::{heading, title, value, measure}` keep their
signatures. Gone: the fields `State::selected`, `State::selected_row` and
`State::is_comparing`, `Column::width`, and `heading_cells`, `data_cells`,
`join_cells`, `join_heading_cells`, `group_row` and `subgroup_row` in the
catalog.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/render/summary/columns.rs` | change | The catalog, its figures, and the table made of them |
| `src/render/summary.rs` | change | The printed summary: the table at full width, and the notes |
| `src/render/summary/view.rs` | change | One panel: title, table, chart and hints |
| `src/render/summary/view/state.rs` | change | What a key asks for, and the open comparison |
| `src/render/summary/view_tests.rs`, `tests/form_viewers.rs` | change | Tests that read the screen |
| `src/summary.rs`, `src/tui/summary.rs`, `src/tui/input.rs`, `src/tui/job.rs`, `src/tui/draw/mod.rs`, `src/tui/draw/summary.rs` | change | The two hosts of the view |
| `docs/architecture.md`, `docs/dashboards.md`, `docs/decisions.md` | change | What the toolkit draws and what stays here |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Browsable data table with grouped headers | `DataTable`, `DataTableState` and `split_table_and_chart`. The static catalog of metrics stays, and so do the key map, the comparison and the hints that shorten to fit. |

## Rules for this slice

- **The metric catalog stays**: which columns there are, their headings, groups,
  figures and units.
- **`h summary` in a pipe keeps its bytes.** Task 1 records them in a test before
  anything changes, and Finish compares both builds.
- Notes break between words, separators take the color of their day,
  and a group or subgroup heading that does not fit ends in an ellipsis.
- After `LastColumn` on a narrow panel, widening keeps the left edge.
  The space to the right stays empty until the reader moves left.
- Every key does what it did. The words of the hints, notes and titles stay.

---

### Task 1: The tests say what is on the screen

Today many of them set the fields of the state and read them back. From here on
they press keys and read the title, the brackets and the scroll position, so
the same tests hold for the old code and the new.

**Files:**

- Change: `src/render/summary.rs`, `src/render/summary/view_tests.rs`,
  `tests/form_viewers.rs`

- [ ] **Step 1: Record what the table prints**

In `src/render/summary.rs`, replace:

```rust
            AFTERNOON,
        )
        .join("\n")
    }

    #[test]
```

with:

```rust
            AFTERNOON,
        )
        .join("\n")
    }

    /// Today with a bottle, and a day before it with something of every kind.
    fn two_days() -> Dataset {
        use crate::domain::fixtures::{nursing, sleep};
        let mut data = dataset();
        data.feeds = vec![
            bottle(AFTERNOON - 3_600.0, 90.0),
            bottle(AFTERNOON - 86_400.0, 1_120.0),
            nursing(AFTERNOON - 90_000.0, 600.0, 300.0),
        ];
        data.sleep = vec![
            sleep(AFTERNOON - 97_200.0, 5_400.0),
            sleep(AFTERNOON - 57_600.0, 28_800.0),
        ];
        data.diapers = vec![diaper(AFTERNOON - 86_400.0, true, true)];
        data
    }

    // What a pipe gets for them, cut at the lines between the columns. A
    // question mark stands for the dash of a missing value.
    const GROUPS: &[&str] = &[
        "            ",
        "                                                                                      feed                                                                                       ",
        "                                                                 sleep                                                                 ",
        "                                                       wake time                                                       ",
        "      diaper     ",
    ];

    const SUBGROUPS: &[&str] = &[
        "            ",
        "         ",
        "                                               bottle feed                                                 ",
        "                          nursed                           ",
        "                                                                                                                                       ",
        "                                                                                                                       ",
        "                 ",
    ];

    const HEADINGS: &[&str] = &[
        "day         ",
        "   feeds ",
        "  milk ml    formula ml    breast ml    daytime milk ml    night milk ml    milk ml/feed    % feed daytime ",
        "    nursed    daytime nursed    night nursed    nurse/feed ",
        "      sleep      night*    % night slept    night naps         day    day naps     longest    avg naps    avg night nap    avg day nap ",
        "   wake time    night wake*    day wake    avg wake window    avg night wake window    avg day wake window     longest ",
        "     wet    dirty",
    ];

    const TODAY: &[&str] = &[
        "Mon 22 Sep~ ",
        "       1         90            90            ?                 90                ?              90              100%           ?                 ?               ?             ? ",
        "          ?           ?                ?             ?           ?           ?           ?           ?                ?              ? ",
        "           ?              ?           ?                  ?                        ?                      ?           ? ",
        "       ?        ?",
    ];

    const THE_DAY_BEFORE: &[&str] = &[
        "Sun 21 Sep  ",
        "       2       1120          1120            ?               1120                ?            1120              100%         15m               15m               ?           15m ",
        "     9h 30m       8h 0m              73%             1      1h 30m           1       8h 0m      4h 45m            8h 0m         1h 30m ",
        "     14h 30m          3h 0m     11h 30m             9h 30m                    2h 0m                 7h 30m      9h 30m ",
        "       1        1",
    ];

    /// A script that reads this table may count on every space in it.
    #[test]
    fn the_table_in_a_pipe_is_byte_for_byte_what_it_always_was() {
        let printed = table(&two_days(), 2);
        let expected = [GROUPS, SUBGROUPS, HEADINGS, TODAY, THE_DAY_BEFORE]
            .map(|segments| segments.join("│").replace('?', format::MISSING));
        assert_eq!(printed.lines().take(5).collect::<Vec<_>>(), expected);
    }

    #[test]
```

- [ ] **Step 2: Move with keys and read the screen**

In `src/render/summary/view_tests.rs`, replace:

```rust
    state.apply(KeyEvent::new(code, KeyModifiers::NONE))
```

with:

```rust
    state.apply(KeyEvent::new(code, KeyModifiers::NONE))
}

fn draw(view: &View<'_>, state: &mut State, size: (u16, u16)) -> Vec<String> {
    view.lines(state, size, Theme::dark(false))
}

/// A reader who has moved to a column on a panel of this size.
fn at_column(view: &View<'_>, column: usize, size: (u16, u16)) -> State {
    let mut state = State::default();
    let _ = draw(view, &mut state, size);
    for _ in 0..column {
        assert!(!press(&mut state, KeyCode::Right));
    }
    state
}

/// The selected column, counted from 0, as the title says it.
fn shown_column(lines: &[String]) -> usize {
    let (_, rest) = lines[0].split_once("column ").expect("a title");
    let (column, _) = rest.split_once('/').expect("a count of columns");
    column.parse::<usize>().expect("a number") - 1
}

/// How far the rows have scrolled and how far they can, as the hints say it.
fn shown_scroll(lines: &[String]) -> (usize, usize) {
    let hints = lines.iter().find(|line| line.contains("Esc/q back"));
    let position = hints.and_then(|line| line.rsplit(' ').next());
    let (scroll, limit) = position
        .and_then(|position| position.split_once('/'))
        .expect("a scroll position");
    let to_offset = |text: &str| text.parse::<usize>().expect("a number") - 1;
    (to_offset(scroll), to_offset(limit))
}

/// Sixty days without an entry, on a wide panel, to move around in.
const ROAMING: (u16, u16) = (240, 35);

fn with_empty_days(num_days: usize, check: impl FnOnce(&View<'_>)) {
    with_days(&dataset(), num_days, check);
}

/// Shows these days and the notes under them, as the command itself does.
fn with_days(data: &Dataset, num_days: usize, check: impl FnOnce(&View<'_>)) {
    let calendar = Calendar::utc();
    let rows = summaries::build(data, &calendar, DayRule::default(), AFTERNOON, num_days);
    check(&View {
        is_hosted: false,
        rows: &rows,
        dataset: data,
        calendar: &calendar,
        units: Units::Ml,
        now: AFTERNOON,
        coverage: (AFTERNOON - 30.0 * 86400.0, AFTERNOON),
    });
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    for code in [
        KeyCode::Tab,
        KeyCode::Right,
        KeyCode::Char('l'),
        KeyCode::Char('d'),
    ] {
        let mut state = State::default();
        for expected in (1..COLUMNS.len()).chain([COLUMNS.len() - 1]) {
            assert!(!press(&mut state, code));
            assert_eq!(state.selected, expected);
        }
    }
    for code in [
        KeyCode::BackTab,
        KeyCode::Left,
        KeyCode::Char('h'),
        KeyCode::Char('a'),
    ] {
        let mut state = State {
            selected: COLUMNS.len() - 1,
            ..State::default()
        };
        for expected in (0..COLUMNS.len() - 1).rev().chain([0]) {
            assert!(!press(&mut state, code));
            assert_eq!(state.selected, expected);
        }
    }
```

with:

```rust
    let last = COLUMNS.len() - 1;
    let to_the_end: Vec<usize> = (1..=last).chain([last]).collect();
    let to_the_start: Vec<usize> = (0..last).rev().chain([0]).collect();
    with_empty_days(60, |view| {
        for (first, codes, expected) in [
            (
                0,
                [
                    KeyCode::Tab,
                    KeyCode::Right,
                    KeyCode::Char('l'),
                    KeyCode::Char('d'),
                ],
                to_the_end,
            ),
            (
                last,
                [
                    KeyCode::BackTab,
                    KeyCode::Left,
                    KeyCode::Char('h'),
                    KeyCode::Char('a'),
                ],
                to_the_start,
            ),
        ] {
            for code in codes {
                let mut state = at_column(view, first, ROAMING);
                for column in &expected {
                    assert!(!press(&mut state, code));
                    assert_eq!(shown_column(&draw(view, &mut state, ROAMING)), *column);
                }
            }
        }
    });
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let mut state = State {
        selected: 1,
        ..State::default()
    };
    assert!(!state.apply(KeyEvent::new(KeyCode::Tab, KeyModifiers::SHIFT)));
    assert_eq!(state.selected, 0);
    assert!(!state.apply(KeyEvent::new(KeyCode::Tab, KeyModifiers::SHIFT)));
    assert_eq!(state.selected, 0);
    state.apply(KeyEvent::new_with_kind(
        KeyCode::Tab,
        KeyModifiers::NONE,
        KeyEventKind::Release,
    ));
    assert_eq!(state.selected, 0);
    assert!(press(&mut state, KeyCode::Esc));
```

with:

```rust
    with_empty_days(60, |view| {
        let mut state = at_column(view, 1, ROAMING);
        for _ in 0..2 {
            assert!(!state.apply(KeyEvent::new(KeyCode::Tab, KeyModifiers::SHIFT)));
            assert_eq!(shown_column(&draw(view, &mut state, ROAMING)), 0);
        }
        state.apply(KeyEvent::new_with_kind(
            KeyCode::Tab,
            KeyModifiers::NONE,
            KeyEventKind::Release,
        ));
        assert_eq!(shown_column(&draw(view, &mut state, ROAMING)), 0);
        assert!(press(&mut state, KeyCode::Esc));
    });
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let mut state = State {
        selected: 4,
        scroll: 3,
        limit: 10,
        ..State::default()
    };
    for modifiers in [KeyModifiers::NONE, KeyModifiers::SHIFT] {
        for (first, last) in [('g', 'G'), ('0', '$')] {
            state.selected = 4;
            assert!(!state.apply(KeyEvent::new(KeyCode::Char(last), modifiers)));
            assert_eq!(state.selected, COLUMNS.len() - 1);
            assert_eq!(state.scroll, 3);
            assert!(!state.apply(KeyEvent::new(KeyCode::Char(first), modifiers)));
            assert_eq!(state.selected, 0);
            assert_eq!(state.scroll, 3);
        }
    }
    assert!(!press(&mut state, KeyCode::End));
    assert_eq!(state.scroll, 10);
    assert!(!press(&mut state, KeyCode::Home));
    assert_eq!(state.scroll, 0);
```

with:

```rust
    with_empty_days(60, |view| {
        let mut state = at_column(view, 4, ROAMING);
        press(&mut state, KeyCode::PageDown);
        let (scroll, limit) = shown_scroll(&draw(view, &mut state, ROAMING));
        assert!(0 < scroll && scroll < limit, "{scroll} of {limit}");
        for modifiers in [KeyModifiers::NONE, KeyModifiers::SHIFT] {
            for (first, last) in [('g', 'G'), ('0', '$')] {
                for (code, column) in [(last, COLUMNS.len() - 1), (first, 0)] {
                    assert!(!state.apply(KeyEvent::new(KeyCode::Char(code), modifiers)));
                    let lines = draw(view, &mut state, ROAMING);
                    assert_eq!(shown_column(&lines), column);
                    assert_eq!(shown_scroll(&lines), (scroll, limit));
                }
            }
        }
        assert!(!press(&mut state, KeyCode::End));
        let lines = draw(view, &mut state, ROAMING);
        assert_eq!(shown_scroll(&lines), (limit, limit));
        assert!(!press(&mut state, KeyCode::Home));
        assert_eq!(shown_scroll(&draw(view, &mut state, ROAMING)), (0, limit));
    });
```

In `src/render/summary/view_tests.rs`, replace:

```rust
            let mut state = State {
                selected,
                ..State::default()
            };
            let lines = view.lines(&mut state, size, Theme::dark(false));
```

with:

```rust
            let mut state = at_column(&view, selected, size);
            let lines = draw(&view, &mut state, size);
```

In `src/render/summary/view_tests.rs`, replace:

```rust
            let mut state = State {
                selected: COLUMNS
                    .iter()
                    .position(|column| column.heading(Units::Ml) == heading)
                    .unwrap(),
                ..State::default()
            };
            let lines = view.lines(&mut state, (32, 14), Theme::dark(false));
```

with:

```rust
            let column = COLUMNS
                .iter()
                .position(|column| column.heading(Units::Ml) == heading)
                .unwrap();
            let mut state = at_column(&view, column, (32, 14));
            let lines = draw(&view, &mut state, (32, 14));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    press(&mut state, KeyCode::Home);
    assert_eq!(state.scroll, 0);
```

with:

```rust
    press(&mut state, KeyCode::Home);
    assert_eq!(shown_scroll(&draw(&view, &mut state, (80, 14))).0, 0);
```

In `src/render/summary/view_tests.rs`, replace:

```rust
            assert!(navigation.contains(&format!("{}/{}", state.scroll + 1, state.limit + 1)));
```

with:

```rust
            let (scroll, limit) = shown_scroll(&lines);
            assert!(scroll <= limit, "{navigation}");
```

In `src/render/summary/view_tests.rs`, replace:

```rust
        let mut state = State {
            selected: 12,
            scroll: 2,
            ..State::default()
        };
        for width in [100, 36, 20, 200, 80] {
            let before = view.lines(&mut state, (width, 24), Theme::dark(false));
            let range = visible_columns(
                state.first_column,
                state.selected,
                Units::Ml,
                usize::from(width),
            );
            let scroll = state.scroll;
            for (key, expected) in visible_edge_keys(range) {
                assert_visible_edge(&view, &mut state, key, expected, width, &before);
                assert_eq!(state.scroll, scroll);
```

with:

```rust
        let mut state = at_column(&view, 12, (100, 24));
        press(&mut state, KeyCode::Home);
        for _ in 0..2 {
            press(&mut state, KeyCode::PageDown);
        }
        for width in [100, 36, 20, 200, 80] {
            let before = draw(&view, &mut state, (width, 24));
            for (key, is_first) in visible_edge_keys() {
                assert_visible_edge(&view, &mut state, (key, is_first), width, &before);
```

In `src/render/summary/view_tests.rs`, replace:

```rust

fn assert_visible_edge(
```

with:

```rust

/// The selected heading is in brackets, so the row of headings says whether it
/// is the first or the last one shown. The first line of data has its day.
fn assert_visible_edge(
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    key: KeyEvent,
    expected: usize,
```

with:

```rust
    (key, is_first): (KeyEvent, bool),
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    for _ in 0..2 {
        assert!(!state.apply(key));
        assert_eq!(state.selected, expected, "{key:?}, width {width}");
        let after = view.lines(state, (width, 24), Theme::dark(false));
        assert_eq!(before[1..3], after[1..3]);
        assert_eq!(
            before[4]
                .replace(['[', ']'], "")
                .split_whitespace()
                .collect::<Vec<_>>(),
            after[4]
                .replace(['[', ']'], "")
                .split_whitespace()
                .collect::<Vec<_>>()
        );
```

with:

```rust
    let without_brackets = |line: &str| -> Vec<String> {
        let line = line.replace(['[', ']'], " ");
        line.split_whitespace().map(str::to_owned).collect()
    };
    for _ in 0..2 {
        assert!(!state.apply(key));
        let after = draw(view, state, (width, 24));
        let headings = after[3].trim_start_matches("day").trim_matches([' ', '│']);
        let is_at_edge = if is_first {
            headings.starts_with('[')
        } else {
            headings.ends_with(']')
        };
        assert!(is_at_edge, "{key:?}, width {width}: {headings}");
        assert_eq!(before[1..3], after[1..3]);
        assert_eq!(without_brackets(&before[4]), without_brackets(&after[4]));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
fn visible_edge_keys(range: Range<usize>) -> Vec<(KeyEvent, usize)> {
    let mut keys = Vec::new();
    for modifiers in [KeyModifiers::NONE, KeyModifiers::SHIFT] {
        for (code, expected) in [
            (KeyCode::Char('H'), range.start),
            (KeyCode::Char('L'), range.end - 1),
            (KeyCode::Char('A'), range.start),
            (KeyCode::Char('D'), range.end - 1),
        ] {
            keys.push((KeyEvent::new(code, modifiers), expected));
        }
    }
    keys.extend([
        (
            KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT),
            range.start,
        ),
        (
            KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT),
            range.end - 1,
        ),
    ]);
```

with:

```rust
/// Each key, and whether it asks for the first column shown or the last.
fn visible_edge_keys() -> Vec<(KeyEvent, bool)> {
    let letters = [('H', true), ('L', false), ('A', true), ('D', false)];
    let mut keys = vec![
        (KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT), true),
        (KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT), false),
    ];
    for modifiers in [KeyModifiers::NONE, KeyModifiers::SHIFT] {
        keys.extend(
            letters.map(|(letter, is_first)| {
                (KeyEvent::new(KeyCode::Char(letter), modifiers), is_first)
            }),
        );
    }
```

In `src/render/summary/view_tests.rs`, replace:

```rust
        let mut state = State {
            selected: 1,
            ..State::default()
        };
        let draw = |state: &mut State| view.lines(state, (100, 24), Theme::dark(false)).join("\n");
```

with:

```rust
        let mut state = at_column(&view, 1, (100, 24));
        let draw = |state: &mut State| draw(&view, state, (100, 24)).join("\n");
```

- [ ] **Step 3: Give the hosted view a day to move in**

`h summary` always has a row for today. This test passed none.

In `tests/form_viewers.rs`, replace:

```rust
    }))?;
```

with:

```rust
    }))?;
    let calendar = app::domain::Calendar::new("UTC")?;
    let rule = app::domain::today::DayRule::assumed();
    let rows = app::domain::summaries::build(&dataset, &calendar, rule, 10000.0, 1);
```

In `tests/form_viewers.rs`, replace:

```rust
            rows: &[],
            dataset: &dataset,
            calendar: &app::domain::Calendar::new("UTC")?,
```

with:

```rust
            rows: &rows,
            dataset: &dataset,
            calendar: &calendar,
```

- [ ] **Step 4: Run them**

Run:

```sh
cargo test --lib render::summary
cargo test --test form_viewers
```

Expected: PASS, 73 and 8 tests. Nothing but tests has changed.

- [ ] **Step 5: Commit**

```sh
git add src/render/summary.rs src/render/summary/view_tests.rs tests/form_viewers.rs
git commit -m "test: read the summary's state from the screen"
```

### Task 2: The printed table

**Files:**

- Change: `src/render/summary/columns.rs`, `src/render/summary.rs`

- [ ] **Step 1: Turn the days into a table**

The old pieces stay until Task 3, because the panel still uses them.

In `src/render/summary/columns.rs`, replace:

```rust
use crate::domain::cumulative::{Measure, Metric, Period};
use crate::{cli::Units, domain::summaries::DaySummary, render::format};
```

with:

```rust
use avandar_tui_kit::charts::{DataTable, TableColumn, TableRow};

use crate::domain::cumulative::{Measure, Metric, Period};
use crate::{
    cli::Units,
    domain::summaries::DaySummary,
    render::format,
    theme::{Theme, Tone},
};
```

In `src/render/summary/columns.rs`, replace:

```rust
    fn cell(&self, row: &DaySummary, units: Units) -> String {
        let value = (self.pick)(row).map_or_else(
            || format::MISSING.to_owned(),
            |value| match self.kind {
                Kind::Count => format!("{value:.0}"),
                Kind::Volume => format::volume_bare(Some(value), units),
                Kind::Duration => crate::domain::time::format_duration(value),
                Kind::Percentage => format!("{value:.0}%"),
            },
        );
        format::pad_left(&value, self.width(units))
```

with:

```rust
    /// The value as the table shows it, or `None` when nothing was recorded.
    #[must_use]
    pub fn figure(&self, row: &DaySummary, units: Units) -> Option<String> {
        let value = (self.pick)(row)?;
        Some(match self.kind {
            Kind::Count => format!("{value:.0}"),
            Kind::Volume => format::volume_bare(Some(value), units),
            Kind::Duration => crate::domain::time::format_duration(value),
            Kind::Percentage => format!("{value:.0}%"),
        })
    }

    fn cell(&self, row: &DaySummary, units: Units) -> String {
        let value = self.figure(row, units);
        let value = value.as_deref().unwrap_or(format::MISSING);
        format::pad_left(value, self.width(units))
    }

    fn to_table(&self, units: Units) -> TableColumn {
        let minimum_width = if matches!(self.kind, Kind::Duration) {
            8
        } else {
            5
        };
        TableColumn::new(self.heading(units), minimum_width)
            .with_group(self.group)
            .with_subgroup(self.subgroup)
```

In `src/render/summary/columns.rs`, replace:

```rust
];
```

with:

```rust
];

/// Every day and every metric, in the shape that is printed and browsed.
///
/// Today is the row somebody is looking for, so it is the brightest one rather
/// than the dimmest. The rest stay fully legible.
#[must_use]
pub fn create_table(rows: &[DaySummary], units: Units, theme: Theme) -> DataTable {
    let columns = COLUMNS.iter().map(|column| column.to_table(units));
    let rows = rows.iter().map(|row| {
        let cells = COLUMNS.iter().map(|column| column.figure(row, units));
        let (tone, selected) = if row.partial {
            (Tone::Today, Tone::Prompt)
        } else {
            (Tone::Value, Tone::Accent)
        };
        TableRow::new(super::day_label(row), cells.collect())
            .with_paint(theme.style(tone))
            .with_selected_paint(theme.style(selected))
    });
    DataTable::new(columns.collect(), rows.collect()).with_label_column("day", 11)
}
```

- [ ] **Step 2: Print it at its full width**

One test walked through every window of the subgroup headings. That is the
crate's now, and what stays is where this table's two subgroups stand.

In `src/render/summary.rs`, replace:

```rust
//! below the table, never as a verdict painted onto a day's row.
```

with:

```rust
//! below the table, never as a verdict painted onto a day's row.

use std::slice;

use avandar_tui_kit::widgets::style::WidthLimit;
```

In `src/render/summary.rs`, replace:

```rust
use columns::{
    COLUMNS, data_cells, group_row, heading_cells, join_cells, join_heading_cells, subgroup_row,
};
```

with:

```rust
use columns::create_table;
```

In `src/render/summary.rs`, replace:

```rust
    let mut lines = vec![
        theme.heading(&group_row(units, 0..COLUMNS.len())),
        theme.heading(&subgroup_row(units, 0..COLUMNS.len())),
        theme.heading(&heading_row(units)),
    ];
    for row in rows {
        let text = data_row(row, units);
        // Today is the row somebody is looking for, so it is the brightest
        // one rather than the dimmest. The rest stay fully legible.
        lines.push(if row.partial {
            theme.today(&text)
        } else {
            theme.value(&text)
        });
    }
```

with:

```rust
    let mut lines = table_lines(rows, units, theme);
```

In `src/render/summary.rs`, replace:

```rust

/// The heading row, with the volume unit named in it.
```

with:

```rust

/// The table at its full width: three rows of headings, and a row per day.
fn table_lines(rows: &[DaySummary], units: Units, theme: Theme) -> Vec<String> {
    let table = create_table(rows, units, theme);
    let lines = table.to_lines(WidthLimit::Natural, &theme.shared());
    lines.iter().map(|line| theme.paint_line(line)).collect()
}

/// The heading row, with the volume unit named in it.
```

In `src/render/summary.rs`, replace:

```rust
    join_heading_cells(
        "day",
        &heading_cells(units, 0..COLUMNS.len(), None),
        0..COLUMNS.len(),
    )
```

with:

```rust
    last_line(&[], units)
```

In `src/render/summary.rs`, replace:

```rust
    join_cells(
        &day_label(row),
        &data_cells(row, units, 0..COLUMNS.len()),
        0..COLUMNS.len(),
    )
```

with:

```rust
    last_line(slice::from_ref(row), units)
}

fn last_line(rows: &[DaySummary], units: Units) -> String {
    let lines = table_lines(rows, units, Theme::dark(false));
    lines.into_iter().next_back().unwrap_or_default()
```

In `src/render/summary.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use super::columns::COLUMNS;
```

In `src/render/summary.rs`, replace:

```rust
    fn summary_subheaders_span_only_their_feeding_columns_at_every_scroll_position() {
        for start in 0..COLUMNS.len() {
            for end in start + 1..=COLUMNS.len() {
                let headings = heading_row(Units::Ml);
                let subgroup = subgroup_row(Units::Ml, start..end);
                let leaves = join_heading_cells(
                    "day",
                    &heading_cells(Units::Ml, start..end, None),
                    start..end,
                );
                assert_eq!(subgroup.chars().count(), leaves.chars().count());
                if start == 0 && end == COLUMNS.len() {
                    let bottle = subgroup.find("bottle feed").unwrap();
                    let nursing = subgroup.find("nursed").unwrap();
                    assert!(bottle > headings.find("feeds").unwrap());
                    assert!(bottle < headings.find("nursed").unwrap());
                    assert!(nursing > headings.find("milk ml/feed").unwrap());
                    assert!(nursing < headings.find("sleep").unwrap());
                }
            }
        }
```

with:

```rust
    fn summary_subheaders_span_only_their_feeding_columns() {
        let rendered = table(&dataset(), 1);
        let lines: Vec<_> = rendered.lines().collect();
        assert_eq!(lines[1].chars().count(), lines[2].chars().count());
        let bottle = lines[1].find("bottle feed").unwrap();
        let nursing = lines[1].find("nursed").unwrap();
        assert!(bottle > lines[2].find("feeds").unwrap());
        assert!(bottle < lines[2].find("nursed").unwrap());
        assert!(nursing > lines[2].find("milk ml/feed").unwrap());
        assert!(nursing < lines[2].find("sleep").unwrap());
```

- [ ] **Step 3: Run the tests**

Run:

```sh
cargo test --lib render::summary
cargo test --test public_api
```

Expected: PASS, 73 and 15 tests, the recorded table among them.

- [ ] **Step 4: Commit**

```sh
git add src/render/summary.rs src/render/summary/columns.rs
git commit -m "refactor: print the summary with the toolkit's table"
```

### Task 3: The browsed table

**Files:**

- Change: `src/render/summary/view.rs`, `src/render/summary/view/state.rs`,
  `src/render/summary/columns.rs`, `src/render/summary/view_tests.rs`,
  `src/summary.rs`, `src/tui/summary.rs`, `src/tui/input.rs`, `src/tui/job.rs`,
  `src/tui/draw/mod.rs`, `src/tui/draw/summary.rs`

- [ ] **Step 1: Write the failing tests**

The crate covers separators in every window. Before replacing that test,
extend `visible_edge_shortcuts_keep_the_rendered_window_and_vertical_scroll`
in `src/render/summary/view_tests.rs`. Call `assert_last_column_resize(&view);`
before `let mut state = at_column(&view, 12, (100, 24));`, for both
hosted and standalone panels. Put this helper beside `assert_visible_edge`.

```rust
/// A jump to the end on a narrow panel keeps the last heading alone
/// when the panel grows. Moving left reveals the neighboring heading.
fn assert_last_column_resize(view: &View<'_>) {
    let mut last = at_column(view, 0, (20, 24));
    assert!(!press(&mut last, KeyCode::Char('G')));
    for width in [20, 200] {
        let lines = draw(view, &mut last, (width, 24));
        assert_eq!(shown_column(&lines), COLUMNS.len() - 1);
        let headings = lines[3].trim_start_matches("day").trim_matches([' ', '│']);
        assert!(headings.starts_with('[') && headings.ends_with(']'), "{headings}");
    }
    assert!(!press(&mut last, KeyCode::Char('H')));
    assert_eq!(shown_column(&draw(view, &mut last, (200, 24))), COLUMNS.len() - 1);
    assert!(!press(&mut last, KeyCode::Left));
    let moved = draw(view, &mut last, (200, 24));
    assert_eq!(shown_column(&moved), COLUMNS.len() - 2);
    let headings = moved[3].trim_start_matches("day").trim_matches([' ', '│']);
    assert!(headings.starts_with('[') && !headings.ends_with(']'), "{headings}");
}
```

Keep this check when switching to `DataTableState`. The selected column
alone cannot distinguish a fixed left edge from a recentered window.

In `src/render/summary/view_tests.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::truncate_to_width;
```

with:

```rust
use std::collections::BTreeSet;

use avandar_tui_kit::widgets::style::truncate_to_width;
```

In `src/render/summary/view_tests.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
use crate::theme::Tone;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::style::Color;
```

In `src/render/summary/view_tests.rs`, replace:

```rust
#[test]
fn feed_header_delimiters_follow_visible_subcategory_boundaries() {
    let calendar = Calendar::new("America/New_York").unwrap();
    let data = dataset();
    let view = View {
        is_hosted: true,
        rows: &[],
        dataset: &data,
        calendar: &calendar,
        units: Units::Oz,
        now: AFTERNOON,
        coverage: (AFTERNOON - 30.0 * 86400.0, AFTERNOON),
    };
    for (range, expected) in [
        (0..12, vec![12, 22, 130]),
        (1..12, vec![12, 120]),
        (2..12, vec![109]),
        (6..10, vec![46]),
        (7..12, vec![30]),
        (8..12, vec![12]),
        (9..12, vec![]),
    ] {
        for selected in range.clone() {
            let lines = view.head(range.clone(), selected, usize::MAX, Theme::dark(false));
            for line in &lines[2..=3] {
                let separators: Vec<_> = line
                    .chars()
                    .enumerate()
                    .filter_map(|(position, character)| (character == '│').then_some(position))
                    .collect();
                assert_eq!(separators, expected, "{range:?}: {line}");
                assert_eq!(line.chars().count(), table_width(range.clone(), Units::Oz));
            }
        }
    }
```

with:

```rust
/// What is between the last day and the chart.
fn shown_notes(view: &View<'_>, width: u16) -> Vec<String> {
    let lines = draw(view, &mut State::default(), (width, 120));
    let below_the_days = lines.into_iter().skip(4 + view.rows.len());
    below_the_days
        .take_while(|line| line != "feed / feeds")
        .collect()
}

#[test]
fn a_note_breaks_between_words_on_every_panel_that_has_room_for_them() {
    let mut data = dataset();
    data.feeds = vec![bottle(AFTERNOON - 86_400.0, 90.0)];
    with_days(&data, 3, |view| {
        let words = |width| -> Vec<String> {
            let notes = shown_notes(view, width).join("\n");
            notes.split_whitespace().map(str::to_owned).collect()
        };
        let whole = words(400);
        assert!(whole.contains(&"pediatrician".to_owned()), "{whole:?}");
        for width in [32, 60, 80] {
            assert_eq!(words(width), whole, "{width} columns");
        }
    });
}

#[test]
fn the_lines_between_columns_take_the_color_of_their_day() {
    let every_theme = [
        Theme::dark(true),
        Theme::from_background(Some(Color::Rgb(255, 255, 255)), false),
        Theme::from_background(None, false),
        Theme::from_background(None, true),
    ];
    with_empty_days(2, |view| {
        for theme in every_theme {
            let lines = view.lines(&mut State::default(), (80, 24), theme);
            for (line, tone) in [(&lines[4], Tone::Today), (&lines[5], Tone::Value)] {
                let line = crate::tui::draw::painted(line);
                let separators = line.spans.iter().filter(|span| span.content.contains('│'));
                let styles: Vec<_> = separators.map(|span| span.style).collect();
                assert!(!styles.is_empty(), "{line}");
                assert!(
                    styles.iter().all(|style| *style == theme.style(tone)),
                    "{tone:?} in {theme:?}: {styles:?}"
                );
            }
        }
    });
}

/// Every heading of a group or a subgroup that a panel shows while somebody
/// goes through all the columns.
fn shared_headings(view: &View<'_>, width: u16) -> BTreeSet<String> {
    let mut state = State::default();
    let mut headings = BTreeSet::new();
    for _ in COLUMNS {
        let lines = draw(view, &mut state, (width, 24));
        let segments = lines[1..3].iter().flat_map(|line| line.split('│'));
        headings.extend(segments.map(|segment| segment.trim().to_owned()));
        press(&mut state, KeyCode::Right);
    }
    headings.remove("");
    headings
}

/// Both levels, in every window a reader can move to. At twenty columns there is
/// room for the six letters of one group and not for the nine of another.
#[test]
fn a_shared_heading_is_cut_only_where_it_does_not_fit_and_says_so() {
    let always = ["diaper", "feed", "nursed", "sleep"];
    with_empty_days(2, |view| {
        for (width, others) in [
            (20, ["bottle…", "wake t…", "wake …"]),
            (32, ["bottle feed", "bottle f…", "wake time"]),
            (60, ["bottle feed", "wake time", "wake time"]),
            (80, ["bottle feed", "wake time", "wake time"]),
        ] {
            let expected = always.into_iter().chain(others).map(str::to_owned);
            assert_eq!(
                shared_headings(view, width),
                expected.collect(),
                "{width} columns"
            );
        }
    });
}

#[test]
fn a_shared_heading_that_fits_exactly_stays_whole() {
    with_empty_days(2, |view| {
        for (heading, shown) in [("breast ml", "bottle feed"), ("milk ml", "bottle f…")] {
            let column = COLUMNS
                .iter()
                .position(|column| column.heading(Units::Ml) == heading)
                .unwrap();
            let lines = draw(view, &mut at_column(view, column, (32, 24)), (32, 24));
            assert!(lines[3].ends_with(&format!("[{heading}]")), "{}", lines[3]);
            assert!(lines[2].ends_with(shown), "{}", lines[2]);
        }
    });
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib summary::view`

Expected: FAIL, 4 of 23:
`a_note_breaks_between_words_on_every_panel_that_has_room_for_them`,
`the_lines_between_columns_take_the_color_of_their_day`,
`a_shared_heading_is_cut_only_where_it_does_not_fit_and_says_so` and
`a_shared_heading_that_fits_exactly_stays_whole`.

- [ ] **Step 3: Turn keys into motions**

In `src/render/summary/view/state.rs`, replace:

```rust
//! Pure cell navigation and comparison modal input.

use super::COLUMNS;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// Selection and vertical scroll, independent of terminal I/O.
#[derive(Default)]
pub struct State {
    /// Index of the selected numeric column; the day column cannot be selected.
    pub selected: usize,
    /// Selected daily row, retained independently of the column.
    pub selected_row: usize,
    /// Whether the cumulative comparison owns the keyboard.
    pub is_comparing: bool,
    pub(super) row_count: usize,
    pub(super) scroll: usize,
    pub(super) first_column: usize,
    pub(super) last_column: usize,
    pub(super) limit: usize,
    pub(super) page: usize,
```

with:

```rust
//! Which cell is selected, what each key asks for, and the comparison modal.

use avandar_tui_kit::charts::{DataTableMotion, DataTableOutcome, DataTableState};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// The cell whose cumulative comparison is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComparedCell {
    /// Position in the daily rows, newest first.
    pub row: usize,
    /// Position in the column catalog.
    pub column: usize,
}

/// Where the reader is in the table, independent of terminal I/O.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State {
    /// Selection, visible columns and scroll, as the last draw recorded them.
    pub(super) table: DataTableState,
    /// The comparison that owns the keyboard while it is open.
    pub comparison: Option<ComparedCell>,
```

In `src/render/summary/view/state.rs`, replace:

```rust
    /// Apply one key, returning true when the view should close.
    pub fn apply(&mut self, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Release {
            return false;
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            return false;
        }
        if self.is_comparing {
            return self.modal_key(key);
```

with:

```rust
    /// Whether the cumulative comparison owns the keyboard.
    #[must_use]
    pub const fn is_comparing(&self) -> bool {
        self.comparison.is_some()
    }

    /// Apply one key, returning true when the view should close.
    pub fn apply(&mut self, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Release || key.modifiers.contains(KeyModifiers::ALT) {
            return false;
        }
        if self.is_comparing() {
            return self.apply_to_comparison(key);
```

In `src/render/summary/view/state.rs`, replace:

```rust
        match key.code {
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('q' | 'Q') => return true,
            KeyCode::Enter | KeyCode::Char(' ') if self.row_count > 0 => self.is_comparing = true,
            KeyCode::Down | KeyCode::Char('j' | 'J' | 's' | 'S') => {
                self.move_row(1, true);
            }
            KeyCode::Up | KeyCode::Char('k' | 'K' | 'w' | 'W') => {
                self.move_row(1, false);
            }
            KeyCode::PageDown => self.scroll = self.scroll.saturating_add(self.page),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(self.page),
            KeyCode::Char('g' | '0') => self.selected = 0,
            KeyCode::Char('G' | '$') => self.selected = COLUMNS.len() - 1,
            KeyCode::Home => {
                self.selected_row = 0;
                self.scroll = 0;
            }
            KeyCode::End => {
                self.selected_row = self.row_count.saturating_sub(1);
                self.scroll = self.limit;
            }
            _ => self.column_key(key),
        }
        self.scroll = self.scroll.min(self.limit);
```

with:

```rust
        if matches!(
            key.code,
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('q' | 'Q')
        ) {
            return true;
        }
        if let Some(motion) = find_motion(key)
            && let DataTableOutcome::Activated { row, column } = self.table.apply(motion)
        {
            self.comparison = Some(ComparedCell { row, column });
        }
```

In `src/render/summary/view/state.rs`, replace:

```rust
    fn column_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Left if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.selected = self.first_column;
            }
            KeyCode::Right if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.selected = self.last_column;
            }
            KeyCode::Char('H' | 'A') => self.selected = self.first_column,
            KeyCode::Char('L' | 'D') => self.selected = self.last_column,
            KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h' | 'a') => {
                self.previous_column();
            }
            KeyCode::Tab if key.modifiers.contains(KeyModifiers::SHIFT) => self.previous_column(),
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l' | 'd') => {
                self.selected = (self.selected + 1).min(COLUMNS.len() - 1);
            }
            _ => {}
        }
    }

    fn modal_key(&mut self, key: KeyEvent) -> bool {
```

with:

```rust
    fn apply_to_comparison(&mut self, key: KeyEvent) -> bool {
```

In `src/render/summary/view/state.rs`, replace:

```rust
            self.is_comparing = false;
```

with:

```rust
            self.comparison = None;
```

In `src/render/summary/view/state.rs`, replace:

```rust

    fn move_row(&mut self, amount: usize, forward: bool) {
        if forward && self.selected_row + 1 >= self.row_count {
            self.scroll = self.scroll.saturating_add(amount);
        } else if !forward && self.scroll > self.selected_row {
            self.scroll = self.scroll.saturating_sub(amount);
        } else {
            self.selected_row = if forward {
                self.selected_row
                    .saturating_add(amount)
                    .min(self.row_count.saturating_sub(1))
            } else {
                self.selected_row.saturating_sub(amount)
            };
            self.reveal_row();
        }
    }

    pub(super) fn fit_rows(&mut self, total: usize, visible: usize) {
        let has_resized = self.page > 0 && self.page != visible.max(1);
        self.page = visible.max(1);
        if has_resized && self.scroll <= self.selected_row {
            self.reveal_row();
        }
        self.limit = total.saturating_sub(visible);
        self.scroll = self.scroll.min(self.limit);
    }

    fn reveal_row(&mut self) {
        if self.selected_row < self.scroll {
            self.scroll = self.selected_row;
        } else if self.selected_row >= self.scroll + self.page {
            self.scroll = self.selected_row + 1 - self.page.max(1);
        }
    }

    const fn previous_column(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }
```

with:

```rust
}

/// What a key asks of the table: arrows, or either hand's letters.
const fn find_motion(key: KeyEvent) -> Option<DataTableMotion> {
    let is_shifted = key.modifiers.contains(KeyModifiers::SHIFT);
    Some(match key.code {
        KeyCode::Enter | KeyCode::Char(' ') => DataTableMotion::Activate,
        KeyCode::Down | KeyCode::Char('j' | 'J' | 's' | 'S') => DataTableMotion::NextRow,
        KeyCode::Up | KeyCode::Char('k' | 'K' | 'w' | 'W') => DataTableMotion::PreviousRow,
        KeyCode::PageDown => DataTableMotion::PageDown,
        KeyCode::PageUp => DataTableMotion::PageUp,
        KeyCode::Home => DataTableMotion::FirstRow,
        KeyCode::End => DataTableMotion::LastRow,
        KeyCode::Char('g' | '0') => DataTableMotion::FirstColumn,
        KeyCode::Char('G' | '$') => DataTableMotion::LastColumn,
        KeyCode::Char('H' | 'A') => DataTableMotion::FirstVisibleColumn,
        KeyCode::Char('L' | 'D') => DataTableMotion::LastVisibleColumn,
        KeyCode::Left if is_shifted => DataTableMotion::FirstVisibleColumn,
        KeyCode::Right if is_shifted => DataTableMotion::LastVisibleColumn,
        KeyCode::Tab if is_shifted => DataTableMotion::PreviousColumn,
        KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h' | 'a') => {
            DataTableMotion::PreviousColumn
        }
        KeyCode::Tab | KeyCode::Right | KeyCode::Char('l' | 'd') => DataTableMotion::NextColumn,
        _ => return None,
    })
```

- [ ] **Step 4: Draw the panel from the table**

In `src/render/summary/view.rs`, replace:

```rust
use std::ops::Range;

use avandar_tui_kit::widgets::style::{cell_width, truncate_line, truncate_to_width};
```

with:

```rust
use avandar_tui_kit::{
    charts::split_table_and_chart,
    widgets::style::{cell_width, truncate_line, wrapped_height},
};
use ratatui::{layout::Size, text::Line};
```

In `src/render/summary/view.rs`, replace:

```rust
    theme::{Theme, Tone},
```

with:

```rust
    theme::Theme,
```

In `src/render/summary/view.rs`, replace:

```rust
    columns::{
        COLUMNS, data_cells, group_row, heading_cells, join_cells, join_heading_cells, subgroup_row,
    },
```

with:

```rust
    columns::{COLUMNS, create_table},
```

In `src/render/summary/view.rs`, replace:

```rust
pub use state::State;
```

with:

```rust
pub use state::{ComparedCell, State};

/// Groups, feeding subcategories and the headings of the columns.
const NUM_HEADER_ROWS: u16 = 3;
```

In `src/render/summary/view.rs`, replace:

```rust
        if state.is_comparing
            && let Some(row) = self.rows.get(state.selected_row)
        {
            return self.comparison_lines(row.day, state.selected, size, theme);
```

with:

```rust
        if let Some(cell) = state.comparison
            && let Some(row) = self.rows.get(cell.row)
        {
            return self.comparison_lines(row.day, cell.column, size, theme);
```

In `src/render/summary/view.rs`, replace:

```rust
        state.row_count = self.rows.len();
        state.selected_row = state.selected_row.min(state.row_count.saturating_sub(1));
        let width = usize::from(size.0);
        let height = usize::from(size.1);
        if height < 6 {
            return small_panel(size);
        }
        let range = visible_columns(state.first_column, state.selected, self.units, width);
        state.first_column = range.start;
        state.last_column = range.end - 1;
        let head_height = if height < 12 { 3 } else { 4 };
        // Below ten rows, the gap would displace the last visible data row or bars.
        let chart_gap = u16::from(height >= 10);
        let footer_height = 1 + u16::from(!self.is_hosted);
        let content_height = size
            .1
            .saturating_sub(head_height + footer_height + chart_gap);
        let minimum_chart_height = (size.1 / 3)
            .clamp(4, 9)
            .min(content_height.saturating_sub(1));
        let body = self.body(range.clone(), state, width, theme);
        let body_height = usize::from(content_height - minimum_chart_height).min(body.len());
        let chart_height = content_height - body_height as u16;
        state.fit_rows(body.len(), body_height);
        let mut lines = self.head(range, state.selected, width, theme);
        if head_height == 3 {
            lines.remove(0);
        }
        lines.extend(body.into_iter().skip(state.scroll).take(body_height));
        if chart_height > 0 {
            lines.extend((0..chart_gap).map(|_| String::new()));
            lines.extend(chart::lines(
                self.rows,
                &COLUMNS[state.selected],
                self.units,
                (size.0, chart_height),
```

with:

```rust
        if size.1 < 6 {
            return small_panel(size);
        }
        let size = Size::from(size);
        let notes = self.notes(theme);
        let num_body_lines = self.rows.len() + wrapped_height(&notes, size.width);
        let num_title_rows = u16::from(size.height >= 12);
        let num_hint_rows = 1 + u16::from(!self.is_hosted);
        let split = split_table_and_chart(
            size.height,
            num_title_rows + NUM_HEADER_ROWS + num_hint_rows,
            num_body_lines,
        );
        let table = create_table(self.rows, self.units, theme).with_notes(notes);
        let table_size = Size::new(size.width, NUM_HEADER_ROWS + split.num_body_rows);
        state.table.record_size(&table, table_size);
        let column = state.table.selected_column(&table).unwrap_or(0);

        let mut lines = Vec::new();
        if num_title_rows > 0 {
            lines.push(self.title(column, theme));
        }
        let drawn = table
            .browse(&state.table)
            .to_lines(table_size, &theme.shared());
        lines.extend(drawn.iter().map(|line| theme.paint_line(line)));
        if split.num_chart_rows > 0 {
            lines.extend((0..split.num_gap_rows).map(|_| String::new()));
            let chart_size = (size.width, split.num_chart_rows);
            lines.extend(chart::lines(
                self.rows,
                &COLUMNS[column],
                self.units,
                chart_size,
```

In `src/render/summary/view.rs`, replace:

```rust
        lines.extend(self.status(state, width, theme));
        lines.truncate(height);
```

with:

```rust
        let width = usize::from(size.width);
        lines.extend(self.status(state, width, theme));
```

In `src/render/summary/view.rs`, replace:

```rust
    fn head(
        &self,
        range: Range<usize>,
        selected: usize,
        width: usize,
        theme: Theme,
    ) -> Vec<String> {
        let mut cells = heading_cells(self.units, range.clone(), Some(selected));
        fit_single_column(&mut cells, range.clone(), self.units, width);
        for (index, cell) in range.clone().zip(&mut cells) {
            *cell = theme.paint(
                if index == selected {
                    Tone::Prompt
                } else {
                    Tone::Heading
                },
                cell,
            );
        }
```

with:

```rust
    fn title(&self, column: usize, theme: Theme) -> String {
```

In `src/render/summary/view.rs`, replace:

```rust
        vec![
            theme.heading(&format!(
                "Summary · {}{age} · column {}/{} · ~ partial",
                self.dataset.child.name,
                selected + 1,
                COLUMNS.len()
            )),
            theme.heading(&group_row(self.units, range.clone())),
            theme.heading(&subgroup_row(self.units, range.clone())),
            join_heading_cells(&theme.heading("day        "), &cells, range),
        ]
    }

    fn body(&self, range: Range<usize>, state: &State, width: usize, theme: Theme) -> Vec<String> {
        let selected = state.selected;
        let mut lines: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .map(|(row_index, row)| {
                let mut cells = data_cells(row, self.units, range.clone());
                if let Some(cell) = cells.get_mut(selected - range.start)
                    && row_index == state.selected_row
                {
                    *cell =
                        super::format::pad_left(&format!("[{}]", cell.trim()), cell_width(cell));
                }
                fit_single_column(&mut cells, range.clone(), self.units, width);
                for (index, cell) in range.clone().zip(&mut cells) {
                    let tone = match (row.partial, index == selected) {
                        (true, true) => Tone::Prompt,
                        (true, false) => Tone::Today,
                        (false, true) => Tone::Accent,
                        (false, false) => Tone::Value,
                    };
                    *cell = theme.paint(tone, cell);
                }
                let day = super::format::pad(&super::day_label(row), 11);
                let day = theme.paint(
                    if row.partial {
                        Tone::Today
                    } else {
                        Tone::Value
                    },
                    &day,
                );
                join_cells(&day, &cells, range.clone())
            })
            .collect();
        for line in self.notes(theme) {
            lines.extend(wrap(&line, width));
        }
        lines
    }
    fn notes(&self, theme: Theme) -> Vec<String> {
        if self.is_hosted {
```

with:

```rust
        theme.heading(&format!(
            "Summary · {}{age} · column {}/{} · ~ partial",
            self.dataset.child.name,
            column + 1,
            COLUMNS.len()
        ))
    }

    fn notes(&self, theme: Theme) -> Vec<Line<'static>> {
        let notes = if self.is_hosted {
```

In `src/render/summary/view.rs`, replace:

```rust
            )
        }
```

with:

```rust
            )
        };
        notes
            .iter()
            .map(|line| crate::tui::draw::painted(line))
            .collect()
```

In `src/render/summary/view.rs`, replace:

```rust
    let position = format!("{}/{}", state.scroll + 1, state.limit + 1);
```

with:

```rust
    let (scroll, limit) = state.table.scroll_position();
    let position = format!("{}/{}", scroll + 1, limit + 1);
```

In `src/render/summary/view.rs`, delete:

```rust
}

/// Keep the viewport anchored until selection passes an edge or resizing hides it.
fn visible_columns(first: usize, selected: usize, units: Units, width: usize) -> Range<usize> {
    let mut start = first.min(selected);
    while start < selected && table_width(start..selected + 1, units) > width {
        start += 1;
    }
    let mut end = selected + 1;
    while end < COLUMNS.len() && table_width(start..end + 1, units) <= width {
        end += 1;
    }
    start..end
}

fn table_width(range: Range<usize>, units: Units) -> usize {
    11 + range
        .map(|index| {
            COLUMNS[index].width(units)
                + if index == 0 || COLUMNS[index - 1].group != COLUMNS[index].group {
                    3
                } else {
                    2
                }
        })
        .sum::<usize>()
}

/// A long heading must not push its right-aligned values off a narrow panel.
fn fit_single_column(cells: &mut [String], range: Range<usize>, units: Units, width: usize) {
    let [cell] = cells else { return };
    let prefix_width = table_width(range.clone(), units) - COLUMNS[range.start].width(units);
    let available = width.saturating_sub(prefix_width);
    if cell_width(cell) > available {
        *cell = fit_cell(cell, available);
    }
}

fn fit_cell(cell: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let text = cell.trim();
    if cell_width(text) <= width {
        return super::format::pad_left(text, width);
    }
    // The bracket that marks the selected cell stays closed.
    if text.starts_with('[') && width > 1 {
        return format!("{}]", truncate_to_width(text, width - 1));
    }
    truncate_to_width(text, width).into_owned()
```

In `src/render/summary/view.rs`, delete:

```rust

fn wrap(line: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return Vec::new();
    }
    let painted = crate::tui::draw::painted(line);
    let mut lines = vec![String::new()];
    let mut used = 0;
    for span in painted.spans {
        for character in span.content.chars() {
            let piece = ratatui::text::Span::styled(character.to_string(), span.style);
            let cells = piece.width();
            if used + cells > width {
                lines.push(String::new());
                used = 0;
            }
            lines
                .last_mut()
                .expect("one line exists")
                .push_str(&paint_span(&piece));
            used += cells;
        }
    }
    lines
}
```

- [ ] **Step 5: Take the old pieces out of the catalog**

In `src/render/summary/columns.rs`, delete:

```rust

use std::{fmt::Write as _, ops::Range};
```

In `src/render/summary/columns.rs`, delete:

```rust
    /// Width in terminal cells, including room for selection brackets.
    #[must_use]
    pub fn width(&self, units: Units) -> usize {
        self.heading(units)
            .len()
            .max(if matches!(self.kind, Kind::Duration) {
                8
            } else {
                5
            })
            + 2
    }

```

In `src/render/summary/columns.rs`, delete:

```rust
    }

    fn cell(&self, row: &DaySummary, units: Units) -> String {
        let value = self.figure(row, units);
        let value = value.as_deref().unwrap_or(format::MISSING);
        format::pad_left(value, self.width(units))
```

In `src/render/summary/columns.rs`, delete:

```rust
/// Leaf headings for the selected visible range.
#[must_use]
pub fn heading_cells(units: Units, range: Range<usize>, selected: Option<usize>) -> Vec<String> {
    range
        .map(|index| {
            let column = &COLUMNS[index];
            let heading = column.heading(units);
            let heading = if selected == Some(index) {
                format!("[{heading}]")
            } else {
                heading
            };
            format::pad_left(&heading, column.width(units))
        })
        .collect()
}

/// Data cells for the same range as the headings.
#[must_use]
pub fn data_cells(row: &DaySummary, units: Units, range: Range<usize>) -> Vec<String> {
    range.map(|index| COLUMNS[index].cell(row, units)).collect()
}

/// A fixed day label and numeric cells, separated at category boundaries.
#[must_use]
pub fn join_cells(day: &str, cells: &[String], range: Range<usize>) -> String {
    join_row(day, cells, range, |column| column.group)
}

/// Leaf headings with delimiters at category and feeding subcategory boundaries.
#[must_use]
pub fn join_heading_cells(day: &str, cells: &[String], range: Range<usize>) -> String {
    join_row(day, cells, range, |column| column.subgroup)
}

fn join_row(
    day: &str,
    cells: &[String],
    range: Range<usize>,
    label: fn(&Column) -> &str,
) -> String {
    let mut line = format::pad(day, 11);
    for (index, cell) in range.zip(cells) {
        line.push_str(separator(index, label));
        line.push_str(cell);
    }
    line
}

fn separator(index: usize, label: fn(&Column) -> &str) -> &'static str {
    if index == 0 || COLUMNS[index - 1].group != COLUMNS[index].group {
        " │ "
    } else if label(&COLUMNS[index - 1]) != label(&COLUMNS[index]) {
        // Use the existing gap so headers, data and viewport widths stay aligned.
        " │"
    } else {
        "  "
    }
}

/// Merged category headings, spanning their visible leaf columns.
#[must_use]
pub fn group_row(units: Units, range: Range<usize>) -> String {
    merged_row(units, range, |column| column.group)
}

/// Merged feeding subcategories; total feeds has no subcategory.
#[must_use]
pub fn subgroup_row(units: Units, range: Range<usize>) -> String {
    merged_row(units, range, |column| column.subgroup)
}

fn merged_row(units: Units, range: Range<usize>, label: fn(&Column) -> &str) -> String {
    let mut line = " ".repeat(11);
    let mut index = range.start;
    while index < range.end {
        let start = index;
        let group = COLUMNS[index].group;
        let heading = label(&COLUMNS[index]);
        while index < range.end
            && COLUMNS[index].group == group
            && label(&COLUMNS[index]) == heading
        {
            index += 1;
        }
        let width = (start..index)
            .map(|column| COLUMNS[column].width(units))
            .sum::<usize>()
            + (index - start - 1) * 2;
        line.push_str(separator(start, label));
        let heading: String = heading.chars().take(width).collect();
        let _ = write!(line, "{heading:^width$}");
    }
    line
}

```

In `src/render/summary/columns.rs`, replace:

```rust
    };
```

with:

```rust
    };

    /// What the table shows, with the dash it has for a missing value.
    fn shown(column: &Column, row: &DaySummary, units: Units) -> String {
        let figure = column.figure(row, units);
        figure.unwrap_or_else(|| format::MISSING.to_owned())
    }
```

In `src/render/summary/columns.rs`, replace:

```rust
                assert_eq!(column.cell(&row, units).trim(), display);
```

with:

```rust
                assert_eq!(shown(column, &row, units), display);
```

In `src/render/summary/columns.rs`, replace:

```rust
            assert_eq!(column.cell(row, units).trim(), display);
```

with:

```rust
            assert_eq!(shown(column, row, units), display);
```

In `src/render/summary/columns.rs`, replace:

```rust
                let cells = data_cells(&rows[1], units, index - 1..index + 1);
                assert_eq!(cells[1].trim(), count);
```

with:

```rust
                assert_eq!(shown(&COLUMNS[index], &rows[1], units), count);
```

- [ ] **Step 6: Ask the state in both hosts**

A comparison now remembers which cell it is about. The shell's tests draw the
panel once before they move in it, as the shell does.

In `src/summary.rs`, replace:

```rust
        if !state.is_comparing
```

with:

```rust
        if !state.is_comparing()
```

In `src/summary.rs`, replace:

```rust
                if state.is_comparing {
```

with:

```rust
                if state.is_comparing() {
```

In `src/tui/summary.rs`, replace:

```rust
        let rows = self.rows(reading, now);
        let Some(row) = rows.get(self.state.selected_row) else {
```

with:

```rust
        let Some(cell) = self.state.comparison else {
            return Vec::new();
        };
        let rows = self.rows(reading, now);
        let Some(row) = rows.get(cell.row) else {
```

In `src/tui/summary.rs`, replace:

```rust
        .comparison_lines(row.day, self.state.selected, size, theme)
```

with:

```rust
        .comparison_lines(row.day, cell.column, size, theme)
```

In `src/tui/summary.rs`, replace:

```rust
        lines
    }
}
```

with:

```rust
        lines
    }
}

/// What a test that moves in the shell's table starts from.
#[cfg(test)]
pub mod fixtures {
    use crate::{
        cli::Units,
        domain::{
            Calendar,
            fixtures::{AFTERNOON, dataset},
            today::DayRule,
        },
        tui::App,
    };

    /// Draws the panel with a week read, and returns the selected column as its
    /// title counts it, from 1.
    pub fn draw_week(app: &mut App) -> usize {
        app.facts
            .replace(dataset(), Calendar::utc(), Units::Ml, DayRule::default());
        let reading = app.facts.reading().expect("a week was just read");
        let lines = app.summary.lines(reading, (120, 30), AFTERNOON, app.theme);
        let (_, rest) = lines[0].split_once("column ").expect("a title");
        let (column, _) = rest.split_once('/').expect("a count of columns");
        column.parse().expect("a number")
    }
}
```

In `src/tui/input.rs`, replace:

```rust
    if should_discard && !app.summary.state.is_comparing {
```

with:

```rust
    if should_discard && !app.summary.state.is_comparing() {
```

In `src/tui/input.rs`, replace:

```rust
        if app.summary.state.is_comparing {
```

with:

```rust
        if app.summary.state.is_comparing() {
```

In `src/tui/input.rs`, replace:

```rust
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
    use super::*;
    use crate::tui::summary::fixtures::draw_week;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

In `src/tui/input.rs`, replace:

```rust
            let mut app = App::new();
```

with:

```rust
            let mut app = App::new();
            assert_eq!(draw_week(&mut app), 1);
```

In `src/tui/input.rs`, replace:

```rust
            assert_eq!(app.focus, Panel::Summary);
            assert_eq!(app.summary.state.selected, 1);
```

with:

```rust
            assert_eq!(app.focus, Panel::Summary);
            assert_eq!(draw_week(&mut app), 2);
```

In `src/tui/input.rs`, replace:

```rust
            assert_eq!(app.cursor(), 1);
            assert_eq!(app.summary.state.selected, 1);
```

with:

```rust
            assert_eq!(app.cursor(), 1);
            assert_eq!(draw_week(&mut app), 2);
```

In `src/tui/input.rs`, replace:

```rust
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    use super::*;
    use crate::render::summary::view::{ComparedCell, State};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `src/tui/input.rs`, replace:

```rust
        app.summary.state.is_comparing = true;
        app.summary.state.selected = 2;
```

with:

```rust
        app.summary.state.comparison = Some(ComparedCell { row: 0, column: 2 });
```

In `src/tui/input.rs`, replace:

```rust
        assert!(app.summary.state.is_comparing);
```

with:

```rust
        assert!(app.summary.state.is_comparing());
```

In `src/tui/input.rs`, replace:

```rust
        assert!(!app.summary.state.is_comparing);
        assert_eq!(app.focus, Panel::Summary);
        assert_eq!(app.summary.state.selected, 2);
```

with:

```rust
        assert!(!app.summary.state.is_comparing());
        assert_eq!(app.focus, Panel::Summary);
        assert_eq!(app.summary.state, State::default(), "nothing else moved");
```

In `src/tui/job.rs`, replace:

```rust
    use crate::tui::{App, Intent, input::route, state::Panel};
```

with:

```rust
    use crate::render::summary::view::ComparedCell;
    use crate::tui::{App, Intent, input::route, state::Panel, summary::fixtures::draw_week};
```

In `src/tui/job.rs`, replace:

```rust
        let mut app = App::new();
        let mut job = Job::idle("A question", &[]);
```

with:

```rust
        let mut app = App::new();
        draw_week(&mut app);
        let mut job = Job::idle("A question", &[]);
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(app.summary.state.selected, 1);
        assert!(job.exchange.take().is_none());
```

with:

```rust
        assert_eq!(
            app.summary.state.comparison,
            Some(ComparedCell { row: 0, column: 1 })
        );
        assert!(job.exchange.take().is_none());
        send(&mut app, &mut job, press(KeyCode::Esc, KeyModifiers::NONE));
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let hints = if app.summary.state.is_comparing {
```

with:

```rust
    let hints = if app.summary.state.is_comparing() {
```

In `src/tui/draw/mod.rs`, replace:

```rust
    fn no_color_reaches_every_screen_of_the_shell() {
```

with:

```rust
    fn no_color_reaches_every_screen_of_the_shell() {
        use crate::render::summary::view::ComparedCell;
```

In `src/tui/draw/mod.rs`, replace:

```rust
        screens[0].summary.state.is_comparing = true;
```

with:

```rust
        screens[0].summary.state.comparison = Some(ComparedCell { row: 0, column: 0 });
```

In `src/tui/draw/summary.rs`, replace:

```rust
    if !app.summary.state.is_comparing {
```

with:

```rust
    if !app.summary.state.is_comparing() {
```

- [ ] **Step 7: Run the tests**

Run:

```sh
cargo test --lib render::summary
cargo test --lib tui::
cargo test --test form_viewers
```

Expected: PASS, 76, 56 and 8 tests.

- [ ] **Step 8: Commit**

```sh
git add src/render/summary src/summary.rs src/tui
git commit -m "feat: browse the summary in the toolkit's table"
```

### Task 4: Finish

**Files:**

- Change: `docs/dashboards.md`, `docs/architecture.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/dashboards.md`, replace:

```markdown
stay right-aligned within the panel.
```

with:

```markdown
stay right-aligned within the panel. A category or feeding heading that is wider
than the columns shown under it ends in an ellipsis too.
```

In `docs/dashboards.md`, replace:

```markdown
into all height left after the table, wrapped notes, navigation and, outside
```

with:

```markdown
into all height left after the table, notes wrapped between words, navigation and, outside
```

In `docs/architecture.md`, replace:

```markdown
`render::summary::view::View`, whose state handles cell selection, column cycling, vertical
scrolling, and modal navigation without I/O. Its horizontal viewport retains its first column until the
selection crosses an edge. The shared column catalog supplies headings, table cells,
and graph values; `render::summary::chart` hands the daily values and their
seven-complete-day average to the column chart of `avandar-tui-kit`. The shell
retains the shared view state across focus changes and refreshes. Drawing takes mutable app state to update the
Summary viewport after resizing. Redirected output and JSON bypass the
input loop.
```

with:

```markdown
`render::summary::view::View`. The column catalog in `render::summary::columns`
supplies headings, table cells and graph values, and turns the days into the
data table of `avandar-tui-kit`, which is printed at its full width or browsed.
The browsed table owns the selected cell, the visible columns and the vertical
scroll. `view::State` holds that, turns this tool's keys into its motions, and
keeps which cell's comparison is open; `render::summary::chart` hands the daily values and their
seven-complete-day average to the column chart of `avandar-tui-kit`. The shell
retains the shared view state across focus changes and refreshes. Drawing takes
mutable app state, because the table records the size it is drawn at before the
next key moves in it. A refresh that brings fewer days never moves the
selection. Redirected output and JSON bypass the input loop.
```

In `docs/architecture.md`, replace:

```markdown
`render/trends.rs` and `render/stripes.rs`, and the summary's two graphs. The
code here holds what to draw and in which words: a part gives back styled lines, and `Theme::paint_line` turns them
into what is printed. `render/format.rs` provides local
```

with:

```markdown
`render/trends.rs` and `render/stripes.rs`, and the summary's table and two
graphs. The code here holds what to draw and in which words: a part gives back
styled lines, and `Theme::paint_line` turns them into what is printed. `render/format.rs` provides local
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots and receipt tables. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. Pinned to one commit. |
```

In `docs/decisions.md`, replace:

```markdown
## Charts and receipt tables are drawn by a shared toolkit

**Decision.** The bars of `trends`, its sparkline, the strips of `stripes`, the
summary's daily columns and its comparison graph, and the box around a receipt
come from the `charts` part of `avandar-tui-kit`. What goes into them stays
here: the metrics, the figures, every title and note, which mark is drawn over
which, and which days the average is made of.
```

with:

```markdown
## Charts and tables are drawn by a shared toolkit

**Decision.** The bars of `trends`, its sparkline, the strips of `stripes`, the
summary's table, its daily columns and its comparison graph, and the box around
a receipt come from the `charts` part of `avandar-tui-kit`. What goes into them
stays here: the metrics, the figures, every title and note, which mark is drawn
over which, which days the average is made of, and what each key does.
```

In `docs/decisions.md`, replace:

```markdown
**Consequences.** What `trends` and `stripes` print into a pipe is the same
byte for byte, and two tests hold a recorded copy of it. The hours beside the
dashboard's strips end in one column. The axis of the comparison graph stays in
one column when it goes up to 5000, also in a pipe: that is the only printed
output that changed.
```

with:

```markdown
**Consequences.** What `trends`, `stripes` and `summary` print into a pipe is
the same byte for byte, and three tests hold a recorded copy of it. The hours
beside the dashboard's strips end in one column. In the summary, notes break
between words, the lines between columns take the color of their day, and a
shared heading that does not fit says so. The axis of the comparison graph
stays in one column when it goes up to 5000, also in a pipe: that is the only
printed output that changed.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario session
grep -rnE "fn (heading_cells|data_cells|join_\w+|merged_row|group_row|visible_columns|table_width|fit_single_column|fit_cell|wrap)\(" src/render/summary src/render/summary.rs
```

Expected: everything passes, with 1,477 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journey in `PTY checks passed`, and the
last command prints nothing. Fix what they report, then run all of them again.
The journey needs `CARGO_TARGET_DIR` unset, and reaches no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say who draws the summary's table"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
