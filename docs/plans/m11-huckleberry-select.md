# `m11-huckleberry-select` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every numbered question of huckleberry-cli is the toolkit's
`SelectState`, whether a terminal, the shell or a form asks it.

**Architecture:** `src/prompt/select/control.rs` makes a question with the app's
keys, marker and hint. `src/prompt/select/terminal.rs` asks it on the terminal
or through the host, and `src/prompt/flow/view.rs` holds one per view of a
form. A row carries its answer, so callers no longer keep a second list.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, and
`avandar-tui-kit` with features `charts`, `clap`, `document`, `tasks`, `term`,
`tokio` and `widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M11](../specs/roadmap.md#m11-widgets-pick-and-tree),
[the selection prompt](../specs/avandar-tui-widgets.md#the-selection-prompt)
and [the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m11-huckleberry-menus`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/theme/list.rs \| grep -c "fn with_values"` | `1` |
| `SelectState`, in the toolkit commit the app names | `cargo doc -p avandar-tui-widgets --no-deps && ls target/doc/avandar_tui_widgets/pick/struct.SelectState.html` | The file is there |
| The app passes at its base | `git switch -c feat/toolkit-select origin/feat/toolkit && cargo test --locked` | 1,502 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `widgets::pick` has the items under [Consumes](#consumes) | The page of `pick` in the documentation built above | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `Theme::paint_line` in `src/theme.rs` paints a line span by span | `grep -n -A8 "pub fn paint_line" src/theme.rs` | It comes with `m4-huckleberry-theme`. If it already takes the style of the whole line into account, leave out Task 1. |
| `host::frame` takes ratatui lines | `grep -n "pub fn frame" src/prompt/host.rs` | It comes with `m9a-huckleberry-pager`: hand it what it takes. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::pick
pub struct SelectRow<V> { pub value: V, pub label: String, pub detail: Option<String> }
pub struct Select<V> { pub header: String, pub rows: Vec<SelectRow<V>> }
pub enum SelectOutcome<V> { Ignored, Consumed, Chosen { row: usize, value: V }, Cancelled }

impl<V> SelectRow<V> {
    pub fn new(value: V, label: impl Into<String>) -> Self;
    pub fn with_detail(self, detail: impl Into<String>) -> Self;
}

impl<V: Clone> SelectState<V> {
    pub fn new(select: Select<V>) -> Self;
    pub fn default_settings() -> ListSettings;
    pub fn with_settings(self, settings: ListSettings) -> Self;
    pub const fn select(&self) -> &Select<V>;
    pub const fn highlighted_row(&self) -> Option<usize>;
    pub const fn highlight_row(&mut self, row: usize) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> SelectOutcome<V>;
    pub fn num_lines(&self, width: u16) -> usize;
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

// avandar_tui_kit::widgets::command
impl MotionTable<Motion> { pub fn one_handed() -> Self; }
impl<M: Clone> MotionTable<M> { pub fn without(self, chords: &[KeyChord]) -> Self; }
impl ListSettings {
    pub fn with_keys(self, keys: MotionTable<Motion>) -> Self;
    pub const fn with_marker(self, marker: &'static str) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
}
```

### Produces

```rust
// src/prompt/select/control.rs, exported by prompt::select
pub fn question_keys() -> MotionTable<Motion>;
pub fn form_keys() -> MotionTable<Motion>;
pub fn create_select<Value: Clone>(
    label: &str, rows: Vec<SelectRow<Value>>, default: usize, keys: MotionTable<Motion>, hint: &str,
) -> SelectState<Value>;
pub fn fit_size<Value: Clone>(state: &SelectState<Value>, room: (u16, u16)) -> Size;

// src/prompt/select/terminal.rs, exported by prompt::select
pub const HINT: &str;
pub fn choose<Value: Clone>(label: &str, rows: Vec<SelectRow<Value>>, default: usize, theme: Theme) -> Result<Value>;
pub fn choose_label(label: &str, labels: &[String], default: usize, theme: Theme) -> Result<usize>;

// src/prompt/select/question.rs
pub struct QuestionMenu { pub rows: Vec<SelectRow<Answer>>, pub default: usize }
```

`select::{answer, question_menu, Answer, redraw}` and `View::create_choices`
keep their signatures. Gone: `select::{MenuItem, Selection, SelectionAction,
render}`, `QuestionMenu::{items, answers}` and `session_menu::choose`.

## Files

Two files are deleted: `src/prompt/select/draw.rs` and
`src/prompt/select/model.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/theme.rs` | change | A painted line keeps the look of the whole line |
| `src/prompt/select/control.rs` | create | A question with this tool's keys, marker and hint |
| `src/prompt/select/draw.rs`, `src/prompt/select/model.rs` | delete | |
| `src/prompt/select/mod.rs`, `src/prompt/select/question.rs`, `src/prompt/select/terminal.rs` | change | Rows with their answers, and the two loops that ask |
| `src/prompt/flow/view.rs` | change | A question of a form |
| `src/commands/edit/form.rs`, `src/commands/edit/retained/entry.rs` | change | The fields of an entry as rows |
| `src/interactive/session.rs`, `src/interactive/session_menu.rs`, `src/interactive/mod.rs`, `src/interactive/operation.rs`, `src/interactive/options/mod.rs`, `src/interactive/options/value.rs` | change | Who asks |
| `src/prompt/host.rs`, `src/prompt/tests.rs`, `tests/form_controls.rs`, `tests/menu_choices.rs` | change | Their tests |
| `docs/architecture.md`, `docs/cli.md`, `docs/decisions.md` | change | Whose the questions are, and their keys |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Numbered scrolling selection prompt | `SelectState`, with this tool's keys and marker |
| Question model: flag, config, prompt, or a failure naming the flag | Stays until `m12-huckleberry-fields`. Its rows carry their answers now. |

## Rules for this slice

- **Questions with numbered answers only.** Listings, text fields and dials
  keep their own rows and keys.
- **Only Enter answers a question on its own.** The one-handed table also has
  Right, Space, `l` and `d` for going forward. They answer a question of a form,
  as before, and are left out elsewhere. Backspace is left out of both.
- **The marker stays `> `, and the words of every row and hint stay.**
- **The highlighted answer has the band of the shared palette**, from its
  marker to the edge: bold and bright white on a dark background, as today,
  shaded on a light one, and reversed where the terminal did not say or where
  there is no color. Only the first is bold. The app assumes a dark background
  until `m4-huckleberry-background`, so the tests make the other themes
  themselves, and one changes the theme between two frames as a late answer
  will.
- **The numbers end in one column**, and only the highlighted answer is ever
  shown in part. The keys that move further than one answer never answer.
- **An answer is a value, not a position.** Where a caller has only labels,
  `choose_label` returns the position.
- **A form keeps its highlight** on the same answer when its rows change.
- **The last column stays free**, on the terminal and in the shell.
- **What the prompt leaves behind stays:** one line with the question and the
  answer, nothing when it is left, and the same exit codes and messages
  without a terminal.

---

### Task 1: Keep the look of a whole line

**Files:**

- Change and test: `src/theme.rs`

A hint of the toolkit is one line with one style, and its spans have none.
`paint_line` painted only what the spans have.

- [ ] **Step 1: Write the failing test**

In `src/theme.rs`, replace:

```rust
        assert_eq!(Theme::dark(false).paint_line(&line), "10 ml ");
```

with:

```rust
        assert_eq!(Theme::dark(false).paint_line(&line), "10 ml ");

        let hint = Line::styled("the keys", Theme::dark(true).style(Tone::Muted));
        assert_eq!(
            Theme::dark(true).paint_line(&hint),
            Theme::dark(true).muted("the keys")
        );
```

- [ ] **Step 2: Run it**

Run: `cargo test --lib -- a_line_a_part_drew`

Expected: FAIL. `the keys` comes back without its color.

- [ ] **Step 3: Paint over the style of the line**

In `src/theme.rs`, replace:

```rust
            .map(|span| paint_styled(span.style, &span.content))
```

with:

```rust
            .map(|span| paint_styled(line.style.patch(span.style), &span.content))
```

- [ ] **Step 4: Run it again**

Run: `cargo test --lib -- a_line_a_part_drew`

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
git add src/theme.rs
git commit -m "fix: paint a line in its own style"
```

### Task 2: The questions

**Files:**

- Create: `src/prompt/select/control.rs`
- Delete: `src/prompt/select/draw.rs`, `src/prompt/select/model.rs`
- Change: `src/prompt/select/mod.rs`, `src/prompt/select/question.rs`,
  `src/prompt/select/terminal.rs`, `src/prompt/flow/view.rs`,
  `src/commands/edit/retained/entry.rs`, `src/interactive/session.rs`,
  `src/interactive/session_menu.rs`, `src/interactive/mod.rs`,
  `src/interactive/operation.rs`, `src/interactive/options/mod.rs`,
  `src/interactive/options/value.rs`
- Change and test: `src/commands/edit/form.rs`, `src/prompt/host.rs`
- Test: `src/prompt/tests.rs`, `tests/form_controls.rs`,
  `tests/menu_choices.rs`

- [ ] **Step 1: Write the failing tests**

In `tests/menu_choices.rs`, replace:

```rust
use app::prompt::select::{Selection, SelectionAction};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
use app::{
    prompt::select::{HINT, create_select, fit_size, question_keys},
    theme::{Theme, Tone},
};
use avandar_tui_kit::widgets::pick::{SelectOutcome, SelectRow, SelectState};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::style::{Color, Modifier};
use ratatui::text::Line;

/// The keys below a question where they do not fit whole.
const KEYS: &str = "↑/↓ j/k w/s move · 1-9…";
```

In `tests/menu_choices.rs`, replace:

```rust
#[test]
fn digits_highlight_the_corresponding_item_until_enter() {
    let mut state = Selection::new(11, 10);
    for (digit, cursor) in [
        ('1', 0),
        ('2', 1),
        ('3', 2),
        ('4', 3),
        ('5', 4),
        ('6', 5),
        ('7', 6),
        ('8', 7),
        ('9', 8),
    ] {
        assert_eq!(
            state.apply(key(KeyCode::Char(digit)), 11, 3),
            SelectionAction::Stay
        );
        assert_eq!(state.cursor, cursor);
        assert_eq!(
            state.apply(key(KeyCode::Enter), 11, 3),
            SelectionAction::Submit(cursor)
        );
```

with:

```rust
/// A question that returns the position of the answer.
fn ask(label: &str, answers: &[&str], default: usize) -> SelectState<usize> {
    let to_row = |(index, answer): (usize, &&str)| SelectRow::new(index, *answer);
    let rows = answers.iter().enumerate().map(to_row).collect();
    create_select(label, rows, default, question_keys(), HINT)
}

/// A question with `count` answers that all say the same.
fn ask_among(count: usize, default: usize) -> SelectState<usize> {
    ask("Choose", &vec!["An answer"; count], default)
}

fn press(state: &mut SelectState<usize>, code: KeyCode) -> SelectOutcome<usize> {
    state.handle_key(&key(code))
}

const fn chosen(row: usize) -> SelectOutcome<usize> {
    SelectOutcome::Chosen { row, value: row }
}

/// The question as a terminal shows it where this many cells are free.
fn painted(state: &mut SelectState<usize>, room: (u16, u16), theme: Theme) -> Vec<String> {
    let size = fit_size(state, room);
    state.record_size(size);
    let lines = state.to_lines(size, &theme.shared());
    lines.iter().map(|line| theme.paint_line(line)).collect()
}

/// The same without color, and without the spaces that fill the highlighted
/// row.
fn drawn(state: &mut SelectState<usize>, room: (u16, u16)) -> Vec<String> {
    let lines = painted(state, room, Theme::dark(false));
    lines
        .iter()
        .map(|line| line.trim_end().to_owned())
        .collect()
}

#[test]
fn digits_highlight_the_corresponding_item_until_enter() {
    let mut state = ask_among(11, 10);
    for (digit, row) in ('1'..='9').zip(0..) {
        assert_eq!(
            press(&mut state, KeyCode::Char(digit)),
            SelectOutcome::Consumed
        );
        assert_eq!(state.highlighted_row(), Some(row));
        assert_eq!(press(&mut state, KeyCode::Enter), chosen(row));
```

In `tests/menu_choices.rs`, replace:

```rust
    let mut state = Selection::new(11, 0);
    state.apply(key(KeyCode::Char('9')), 11, 3);
    assert_eq!((state.cursor, state.top), (8, 6));
    state.apply(key(KeyCode::Down), 11, 3);
    assert_eq!(state.cursor, 9);
    state.apply(key(KeyCode::Down), 11, 3);
    assert_eq!(
        state.apply(key(KeyCode::Enter), 11, 3),
        SelectionAction::Submit(10)
    );
    state.apply(key(KeyCode::Char('1')), 11, 3);
    assert_eq!((state.cursor, state.top), (0, 0));
```

with:

```rust
    let mut state = ask_among(11, 0);
    let _ = press(&mut state, KeyCode::Char('9'));
    let shown = drawn(&mut state, (40, 5));
    assert_eq!(shown[1], "   7. An answer");
    assert_eq!(shown[3], ">  9. An answer");
    let _ = press(&mut state, KeyCode::Down);
    assert_eq!(state.highlighted_row(), Some(9));
    let _ = press(&mut state, KeyCode::Down);
    assert_eq!(press(&mut state, KeyCode::Enter), chosen(10));
    let _ = press(&mut state, KeyCode::Char('1'));
    assert_eq!(drawn(&mut state, (40, 5))[1], ">  1. An answer");
```

In `tests/menu_choices.rs`, replace:

```rust
    for (count, default, digit) in [(3, 1, '4'), (3, 1, '9'), (11, 10, '0'), (0, 0, '1')] {
        let mut state = Selection::new(count, default);
        assert_eq!(
            state.apply(key(KeyCode::Char(digit)), count, 20),
            SelectionAction::Stay
        );
        assert_eq!(state.cursor, default);
```

with:

```rust
    for (count, default, digit) in [(3, 1, '4'), (3, 1, '9'), (11, 10, '0')] {
        let mut state = ask_among(count, default);
        assert_ne!(
            press(&mut state, KeyCode::Char(digit)),
            SelectOutcome::Cancelled
        );
        assert_eq!(state.highlighted_row(), Some(default));
```

In `tests/menu_choices.rs`, replace:

```rust
    let mut state = Selection::new(11, 8);
    for digit in ['1', '0'] {
        assert_eq!(
            state.apply(key(KeyCode::Char(digit)), 11, 20),
            SelectionAction::Stay
        );
        assert_eq!(state.cursor, 0);
```

with:

```rust
    let mut state = ask_among(11, 8);
    for digit in ['1', '0'] {
        let _ = press(&mut state, KeyCode::Char(digit));
        assert_eq!(state.highlighted_row(), Some(0));
```

In `tests/menu_choices.rs`, replace:

```rust
    let mut state = Selection::new(9, 0);
    for event in [
        KeyEvent::new_with_kind(
            KeyCode::Char('4'),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        ),
        KeyEvent::new_with_kind(KeyCode::Char('4'), KeyModifiers::NONE, KeyEventKind::Repeat),
        KeyEvent::new(KeyCode::Char('4'), KeyModifiers::CONTROL),
    ] {
        assert_eq!(state.apply(event, 9, 3), SelectionAction::Stay);
        assert_eq!(state.cursor, 0);
```

with:

```rust
    let mut state = ask_among(9, 0);
    let four = KeyCode::Char('4');
    for event in [
        KeyEvent::new_with_kind(four, KeyModifiers::NONE, KeyEventKind::Release),
        KeyEvent::new_with_kind(four, KeyModifiers::NONE, KeyEventKind::Repeat),
        KeyEvent::new(four, KeyModifiers::CONTROL),
    ] {
        assert_ne!(state.handle_key(&event), SelectOutcome::Cancelled);
        assert_eq!(state.highlighted_row(), Some(0));
```

In `tests/menu_choices.rs`, replace:

```rust
            let mut state = Selection::new(3, 0);
            assert_eq!(
                state.apply(key(KeyCode::Char(down)), 3, 2),
                SelectionAction::Stay
            );
            assert_eq!(state.cursor, 1);
            assert_eq!(
                state.apply(key(KeyCode::Enter), 3, 2),
                SelectionAction::Submit(1)
            );
            state.apply(key(KeyCode::Char(up)), 3, 2);
            assert_eq!(state.cursor, 0);
```

with:

```rust
            let mut state = ask_among(3, 0);
            assert_eq!(
                press(&mut state, KeyCode::Char(down)),
                SelectOutcome::Consumed
            );
            assert_eq!(press(&mut state, KeyCode::Enter), chosen(1));
            let _ = press(&mut state, KeyCode::Char(up));
            assert_eq!(state.highlighted_row(), Some(0));
```

In `tests/menu_choices.rs`, replace:

```rust
/// Horizontal keys never move the highlight or submit a menu answer.
#[test]
fn horizontal_keys_never_move_or_submit_a_menu() {
    for letter in ['h', 'H', 'a', 'A', 'p', 'P', 'l', 'L', 'd', 'D'] {
        let mut state = Selection::new(3, 1);
        assert_ne!(
            state.apply(key(KeyCode::Char(letter)), 3, 2),
            SelectionAction::Submit(1)
        );
        assert_eq!(
            state.cursor, 1,
            "`{letter}` is not a movement key and must not move the cursor"
        );
```

with:

```rust
/// What goes forward in the shell's menus answers no question, and Backspace,
/// which leaves them, does not leave one.
#[test]
fn only_enter_answers_and_backspace_does_nothing() {
    let keys = ['l', 'L', 'd', 'D', ' ', 'p', 'P'].map(KeyCode::Char);
    for code in keys.into_iter().chain([KeyCode::Right, KeyCode::Backspace]) {
        let mut state = ask_among(3, 1);
        assert_eq!(
            press(&mut state, code),
            SelectOutcome::Ignored,
            "{code:?} is no answer"
        );
        assert_eq!(state.highlighted_row(), Some(1), "{code:?} does not move");
```

In `tests/menu_choices.rs`, replace:

```rust
    for code in ['h', 'H', 'a', 'A']
        .map(KeyCode::Char)
        .into_iter()
        .chain([KeyCode::Left])
    {
        let mut state = Selection::new(3, 1);
        assert_eq!(
            state.apply(key(code), 3, 2),
            SelectionAction::Cancel,
```

with:

```rust
    let letters = ['h', 'H', 'a', 'A'].map(KeyCode::Char);
    for code in letters.into_iter().chain([KeyCode::Left, KeyCode::Esc]) {
        let mut state = ask_among(3, 1);
        assert_eq!(
            press(&mut state, code),
            SelectOutcome::Cancelled,
```

In `tests/menu_choices.rs`, replace:

```rust
#[test]
fn empty_menu_cannot_submit_and_movement_stops_at_boundaries() {
    let mut empty = Selection::new(0, 8);
    assert_eq!(
        empty.apply(key(KeyCode::Enter), 0, 0),
        SelectionAction::Stay
    );
    let mut state = Selection::new(100, 99);
    state.apply(key(KeyCode::Down), 100, 2);
    assert_eq!(state.cursor, 99);
    assert_eq!(state.top, 98);
    let mut first = Selection::new(3, 0);
    first.apply(key(KeyCode::Up), 3, 2);
    assert_eq!(first.cursor, 0);
```

with:

```rust
/// Every key that moves further than one answer moves the highlight and no more.
#[test]
fn the_keys_of_a_long_question_move_and_do_not_answer() {
    let control = |letter| KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
    let size = Size::new(40, 8);
    for (event, row) in [
        (key(KeyCode::PageUp), 4),
        (key(KeyCode::PageDown), 16),
        (key(KeyCode::Char('g')), 0),
        (key(KeyCode::Char('G')), 19),
        (key(KeyCode::Home), 0),
        (key(KeyCode::End), 19),
        (control('n'), 11),
        (control('p'), 9),
    ] {
        let mut state = ask_among(20, 10);
        state.record_size(size);
        assert_eq!(state.handle_key(&event), SelectOutcome::Consumed);
        assert_eq!(state.highlighted_row(), Some(row), "{event:?}");
    }
}

#[test]
fn empty_menu_cannot_submit_and_movement_stops_at_boundaries() {
    let mut empty = ask_among(0, 8);
    assert_eq!(press(&mut empty, KeyCode::Enter), SelectOutcome::Consumed);
    let mut state = ask_among(100, 99);
    let _ = press(&mut state, KeyCode::Down);
    assert_eq!(state.highlighted_row(), Some(99));
    let mut first = ask_among(3, 0);
    let _ = press(&mut first, KeyCode::Up);
    assert_eq!(first.highlighted_row(), Some(0));
}

#[test]
fn a_default_past_the_last_answer_highlights_the_last() {
    assert_eq!(ask_among(3, 8).highlighted_row(), Some(2));
```

In `tests/menu_choices.rs`, replace:

```rust
    let mut state = Selection::new(2, 1);
    let release =
        KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Release);
    assert_eq!(state.apply(release, 2, 2), SelectionAction::Stay);
    assert_eq!(
        state.apply(key(KeyCode::Esc), 2, 2),
        SelectionAction::Cancel
    );
    assert_eq!(
        state.apply(
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
            2,
            2
        ),
        SelectionAction::Cancel
    );
```

with:

```rust
    let mut state = ask_among(2, 1);
    let release =
        KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Release);
    assert_eq!(state.handle_key(&release), SelectOutcome::Ignored);
    for letter in ['c', 'd'] {
        let leave = KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
        assert_eq!(state.handle_key(&leave), SelectOutcome::Cancelled);
    }
```

In `tests/menu_choices.rs`, replace:

```rust
    use app::prompt::select::{MenuItem, render};
    let items = vec![MenuItem {
        label: "A very long 🥑 food name".into(),
        detail: None,
    }];
    let lines = render(
        "Food?",
        &items,
        &Selection::new(1, 0),
        16,
        4,
        app::theme::Theme::dark(false),
    );
    assert!(lines.iter().any(|line| line.starts_with("> 1. ")));
    assert!(
        lines
            .iter()
            .all(|line| ratatui::text::Line::raw(line).width() <= 16)
    );
```

with:

```rust
    let mut state = ask("Food?", &["A very long 🥑 food name"], 0);
    let lines = drawn(&mut state, (16, 4));
    assert!(lines.iter().any(|line| line.starts_with("> 1. ")));
    assert!(lines.iter().all(|line| Line::raw(line).width() < 16));
```

In `tests/menu_choices.rs`, replace:

```rust
    assert_eq!(menu.answers[menu.default], Answer::Value("no".into()));
    assert!(!menu.answers.contains(&Answer::Skip));
    let optional = question_menu(&required.optional());
    assert_eq!(optional.answers[optional.default], Answer::Skip);
    let unknown = question_menu(&required.with_default("legacy"));
    assert_eq!(
        unknown.answers[unknown.default],
```

with:

```rust
    assert_eq!(menu.rows[menu.default].value, Answer::Value("no".into()));
    assert!(menu.rows.iter().all(|row| row.value != Answer::Skip));
    let optional = question_menu(&required.optional());
    assert_eq!(optional.rows[optional.default].value, Answer::Skip);
    let unknown = question_menu(&required.with_default("legacy"));
    assert_eq!(
        unknown.rows[unknown.default].value,
```

In `tests/menu_choices.rs`, replace:

```rust
    assert_eq!(text.answers, vec![Answer::Skip, Answer::Text]);
```

with:

```rust
    let answers = text.rows.iter().map(|row| &row.value);
    assert!(answers.eq([&Answer::Skip, &Answer::Text]));
```

In `tests/menu_choices.rs`, replace:

```rust
    use app::prompt::select::{MenuItem, render};
    let items = vec![MenuItem {
        label: "unique beginning and important ending".into(),
        detail: None,
    }];
    let lines = render(
        "Choose",
        &items,
        &Selection::new(1, 0),
        20,
        8,
        app::theme::Theme::dark(false),
    );
    assert!(lines.join(" ").contains("ending"));
    assert!(lines.len() <= 8);
    assert!(
        lines
            .iter()
            .all(|line| ratatui::text::Line::raw(line).width() < 20)
    );
```

with:

```rust
    let mut state = ask("Choose", &["unique beginning and important ending"], 0);
    let lines = drawn(&mut state, (20, 8));
    assert!(lines.join(" ").contains("ending"));
    assert!(lines.len() <= 8);
    assert!(lines.iter().all(|line| Line::raw(line).width() < 20));
```

In `tests/menu_choices.rs`, replace:

```rust
fn a_long_menu_row_breaks_between_words_and_a_cut_label_says_so() {
    use app::prompt::select::{MenuItem, render};
    let items = vec![MenuItem {
        label: "Banana mashed with oat milk".into(),
        detail: None,
    }];
    let lines = render(
        "Which food did they have?",
        &items,
        &Selection::new(1, 0),
        20,
        8,
        app::theme::Theme::dark(false),
    );
    assert_eq!(
        lines[..3],
        [
            "Which food did the…",
```

with:

```rust
fn a_long_question_and_a_long_answer_break_between_words() {
    let mut state = ask(
        "Which food did they have?",
        &["Banana mashed with oat milk"],
        0,
    );
    assert_eq!(
        drawn(&mut state, (20, 8))[..4],
        [
            "Which food did they",
            "have?",
```

In `tests/menu_choices.rs`, replace:

```rust

/// One cell decides, and a wide character takes two. The menu leaves the last
```

with:

```rust

#[test]
fn the_numbers_end_in_one_column_from_ten_answers_on() {
    let rows = |count| drawn(&mut ask_among(count, 0), (40, 20));
    let nine = rows(9);
    assert_eq!([&nine[1], &nine[9]], ["> 1. An answer", "  9. An answer"]);
    let ten = rows(10);
    assert_eq!([&ten[1], &ten[10]], [">  1. An answer", "  10. An answer"]);
}

/// An answer that has no room for all of its lines is left out, and the one
/// under the cursor shows how it starts.
#[test]
fn only_the_highlighted_answer_is_ever_shown_in_part() {
    let answers = ["Breast", "A bottle of the milk that was pumped"];
    let mut state = ask("Which one?", &answers, 0);
    let mut shown = |row, height| {
        state.highlight_row(row);
        let mut lines = drawn(&mut state, (24, height));
        let around = [lines.remove(0), lines.pop().unwrap()];
        assert_eq!(around, ["Which one?", KEYS]);
        lines
    };
    let long = ["> 2. A bottle of the", "     milk that was", "     pumped"];
    assert_eq!(shown(0, 5), ["> 1. Breast", "", ""]);
    assert_eq!(shown(1, 5), long);
    assert_eq!(shown(1, 4), long[..2]);
    assert_eq!(shown(1, 3), long[..1]);
    let whole = ["> 1. Breast", "  2. A bottle of the", long[1], long[2]];
    assert_eq!(shown(0, 6), whole);
}

#[test]
fn a_question_shows_an_answer_and_the_keys_where_no_row_is_free() {
    let mut state = ask("Which side?", &["Left", "Right"], 1);
    for height in 0..=3 {
        let lines = drawn(&mut state, (80, height));
        assert_eq!(lines, ["Which side?", "> 2. Right", HINT]);
    }
}

/// One cell decides, and a wide character takes two. The menu leaves the last
```

In `tests/menu_choices.rs`, replace:

```rust
fn a_menu_breaks_or_shortens_only_what_does_not_fit() {
    use app::prompt::select::{MenuItem, render};
    let items = vec![MenuItem {
        label: "Mashed りんご".into(),
        detail: None,
    }];
    let drawn = |columns: u16| {
        let theme = app::theme::Theme::dark(false);
        let lines = render(
            "Which food?",
            &items,
            &Selection::new(1, 0),
            columns,
            8,
            theme,
        );
        lines[..lines.len() - 1].to_vec()
    };
    let whole = ["Which food?", "> 1. Mashed りんご"];
    assert_eq!(drawn(60), whole);
    assert_eq!(drawn(19), whole);
    let broken = ["> 1. Mashed", "     りんご"];
    assert_eq!(drawn(18), ["Which food?", broken[0], broken[1]]);
    assert_eq!(drawn(12), ["Which food?", broken[0], broken[1]]);
    assert_eq!(drawn(11)[0], "Which foo…");
```

with:

```rust
fn a_menu_breaks_only_what_does_not_fit() {
    let shown = |columns: u16| {
        let mut lines = drawn(&mut ask("Which food?", &["Mashed りんご"], 0), (columns, 8));
        lines.pop();
        lines
    };
    let whole = ["Which food?", "> 1. Mashed りんご"];
    assert_eq!(shown(60), whole);
    assert_eq!(shown(19), whole);
    let broken = ["> 1. Mashed", "     りんご"];
    assert_eq!(shown(18), ["Which food?", broken[0], broken[1]]);
    assert_eq!(shown(12), ["Which food?", broken[0], broken[1]]);
    assert_eq!(shown(11)[..2], ["Which", "food?"]);
```

In `tests/menu_choices.rs`, replace:

```rust
    use app::prompt::select::{MenuItem, render};
    let items = vec![MenuItem {
        label: "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} dinner".into(),
        detail: None,
    }];
    let lines = render(
        "Which?",
        &items,
        &Selection::new(1, 0),
        40,
        8,
        app::theme::Theme::dark(false),
    );
```

with:

```rust
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} dinner";
    let lines = drawn(&mut ask("Which?", &[family], 0), (40, 8));
```

In `tests/menu_choices.rs`, replace:

```rust
    use app::prompt::select::{MenuItem, render};
    use app::theme::Theme;

    let items = ["First", "Second"].map(|label| MenuItem {
        label: label.into(),
        detail: None,
    });
    let mut state = Selection::new(items.len(), 0);
    for (key, cursor) in [(KeyCode::Down, 1), (KeyCode::Up, 0)] {
        state.apply(KeyEvent::new(key, KeyModifiers::NONE), items.len(), 10);
        let lines = render("Choose", &items, &state, 80, 10, Theme::dark(true));
        assert_eq!(
            lines[cursor + 1],
            format!("\x1b[1;97m> {}. {}\x1b[0m", cursor + 1, items[cursor].label)
        );
        assert!(!lines[2 - cursor].contains('\x1b'));
        let plain = render("Choose", &items, &state, 80, 10, Theme::dark(false));
        assert!(plain.iter().all(|line| !line.contains('\x1b')));
```

with:

```rust
    let answers = ["First", "Second"];
    let mut state = ask("Choose", &answers, 0);
    for (code, row) in [(KeyCode::Down, 1), (KeyCode::Up, 0)] {
        let _ = press(&mut state, code);
        let lines = painted(&mut state, (80, 10), Theme::dark(true));
        let highlighted = format!("\x1b[1;97m> {}. {}", row + 1, answers[row]);
        assert!(lines[row + 1].starts_with(&highlighted), "{lines:?}");
        assert!(!lines[2 - row].contains("\x1b[1;97m"), "{lines:?}");
        let plain = painted(&mut state, (80, 10), Theme::dark(false));
        assert!(plain.iter().all(|line| !line.contains('\x1b')));
    }
}

/// Dark, light, unknown, and no color.
fn every_theme() -> [Theme; 4] {
    [
        Theme::dark(true),
        Theme::from_background(Some(Color::Rgb(255, 255, 255)), false),
        Theme::from_background(None, false),
        Theme::from_background(None, true),
    ]
}

/// Checks the highlighted answer, from its number to the last cell of the row:
/// bold and bright on a dark background, the shared shade on a light one, and
/// reversed where neither is known or there is no color.
#[track_caller]
fn assert_highlight(theme: Theme, row: &Line<'_>) {
    let [dark, light, ..] = every_theme();
    let shade = light.style(Tone::Selected).bg;
    let look = match theme {
        _ if theme == dark => (None, Modifier::BOLD),
        _ if theme == light => (shade, Modifier::empty()),
        _ => (None, Modifier::REVERSED),
    };
    assert!(shade.is_some() && row.to_string().starts_with("> 1. "));
    assert_eq!(row.width(), 30);
    for cell in row.styled_graphemes(row.style).skip(2) {
        let watched = Modifier::BOLD.union(Modifier::REVERSED);
        let modifiers = cell.style.add_modifier.intersection(watched);
        assert_eq!((cell.style.bg, modifiers), look, "{cell:?}");
        assert!(theme != dark || cell.style.fg == Some(Color::White));
    }
}

#[test]
fn the_highlighted_answer_has_the_band_of_its_palette() {
    let state = ask("Choose", &["First", "Second"], 0);
    for theme in every_theme() {
        let lines = state.to_lines(Size::new(30, 4), &theme.shared());
        assert_highlight(theme, &lines[1]);
        assert_eq!(lines[2].to_string(), "  2. Second");
    }
}

/// A terminal can say that its background is light after a question is there.
#[test]
fn a_light_background_that_is_known_late_shades_the_answer_from_then_on() {
    let state = ask("Choose", &["First", "Second"], 0);
    let [_, light, unknown, _] = every_theme();
    for theme in [unknown, light] {
        let lines = state.to_lines(Size::new(30, 4), &theme.shared());
        assert_highlight(theme, &lines[1]);
```

In `tests/menu_choices.rs`, replace:

```rust
    use app::prompt::select::{MenuItem, render};
    use app::theme::Theme;

    let items = [MenuItem {
        label: "A long menu label that wraps".into(),
        detail: None,
    }];
    let lines = render(
        "Choose",
        &items,
        &Selection::new(1, 0),
        15,
        20,
        Theme::dark(true),
    );
```

with:

```rust
    let mut state = ask("Choose", &["A long menu label that wraps"], 0);
    let lines = painted(&mut state, (15, 20), Theme::dark(true));
```

In `tests/form_controls.rs`, replace:

```rust
    );
    for code in [
```

with:

```rust
    );
    assert_eq!(
        choice().apply(key(KeyCode::Backspace), 1000.0, (120, 24)),
        ControlEvent::Stay
    );
    for code in [
```

In `tests/form_controls.rs`, replace:

```rust
    assert!(hints.contains("Esc home"), "{hints}");
```

with:

```rust
    assert!(hints.contains("Esc home"), "{hints}");
}

#[test]
fn a_digit_highlights_an_answer_of_a_form_and_enter_gives_it() {
    let answer = |text: &str| (text.to_owned(), FormValue::Choice(text.to_owned()));
    let mut view = View::create_choices("Pick", ["a", "b", "c"].map(answer).to_vec(), 0);
    for (code, event) in [
        (KeyCode::Char('3'), ControlEvent::Stay),
        (KeyCode::Char('2'), ControlEvent::Stay),
        (KeyCode::Enter, ControlEvent::Accept),
    ] {
        assert_eq!(view.apply(key(code), 1000.0, (120, 24)), event, "{code:?}");
    }
    let value = view.value(1000.0).unwrap();
    assert!(matches!(value, FormValue::Choice(text) if text == "b"));
```

In `src/prompt/tests.rs`, replace:

```rust
        let menu = crate::prompt::select::question_menu(&question);
        let labels: Vec<&str> = menu.items.iter().map(|item| item.label.as_str()).collect();
```

with:

```rust
        let menu = crate::prompt::select::question_menu(&question);
        let labels: Vec<&str> = menu.rows.iter().map(|row| row.label.as_str()).collect();
```

In `src/prompt/tests.rs`, replace:

```rust
        let menu = crate::prompt::select::question_menu(&notes());
        let labels: Vec<&str> = menu.items.iter().map(|item| item.label.as_str()).collect();
```

with:

```rust
        let menu = crate::prompt::select::question_menu(&notes());
        let labels: Vec<&str> = menu.rows.iter().map(|row| row.label.as_str()).collect();
```

In `src/prompt/host.rs`, delete:

```rust
    use crate::prompt::select::MenuItem;
```

In `src/prompt/host.rs`, replace:

```rust
    fn items() -> Vec<MenuItem> {
        ["First", "Second"]
            .into_iter()
            .map(|label| MenuItem {
                label: label.into(),
                detail: None,
            })
            .collect()
```

with:

```rust
    fn pick_one() -> Result<usize> {
        let labels = ["First", "Second"].map(str::to_owned);
        crate::prompt::select::choose_label("Pick one", &labels, 0, Theme::dark(false))
```

In `src/prompt/host.rs`, replace:

```rust
        let channel = install();
        let asking = std::thread::spawn(|| {
            crate::prompt::select::choose("Pick one", &items(), 0, Theme::dark(false))
        });

```

with:

```rust
        let channel = install();
        let asking = std::thread::spawn(pick_one);

```

In `src/prompt/host.rs`, replace:

```rust
        let channel = install();
        let asking = std::thread::spawn(|| {
            crate::prompt::select::choose("Pick one", &items(), 0, Theme::dark(false))
        });
        let (_request, reply) = channel.requests.recv().expect("a frame");
```

with:

```rust
        let channel = install();
        let asking = std::thread::spawn(pick_one);
        let (_request, reply) = channel.requests.recv().expect("a frame");
```

In `src/commands/edit/form.rs`, replace:

```rust
        menu_items(Some(draft), fields, changes, started, &calendar)
            .into_iter()
            .map(|item| match item.detail {
                Some(detail) => format!("{}: {detail}", item.label),
                None => item.label,
```

with:

```rust
        field_rows(Some(draft), fields, changes, started, &calendar)
            .into_iter()
            .map(|row| match row.detail {
                Some(detail) => format!("{}: {detail}", row.label),
                None => row.label,
```

- [ ] **Step 2: Run them**

Run: `cargo test --test menu_choices`

Expected: FAIL. It does not compile: `unresolved imports
'app::prompt::select::HINT', 'app::prompt::select::create_select'` and more.

- [ ] **Step 3: Make a question with this tool's keys**

Create `src/prompt/select/control.rs`:

```rust
//! A question with numbered answers, as every place in this tool asks it.
//!
//! The part of `avandar-tui-kit` keeps the highlight, reads the keys and draws
//! the rows. Here is what this tool asks of it.

use avandar_tui_kit::widgets::{
    command::{KeyChord, Motion, MotionTable},
    pick::{Select, SelectRow, SelectState},
};
use crossterm::event::KeyCode;
use ratatui::layout::Size;

/// What goes forward in a menu of commands and in a form, and does nothing in
/// a question on its own: nobody answers one by moving on.
const FORWARD_KEYS: [KeyChord; 6] = [
    KeyChord::plain(KeyCode::Right),
    KeyChord::character(' '),
    KeyChord::character('l'),
    KeyChord::character('L'),
    KeyChord::character('d'),
    KeyChord::character('D'),
];

/// The question, an answer and the keys, drawn also where fewer rows are free.
const MIN_HEIGHT: u16 = 3;

/// The keys of a question on its own. Only Enter answers it.
#[must_use]
pub fn question_keys() -> MotionTable<Motion> {
    form_keys().without(&FORWARD_KEYS)
}

/// The keys of a question in a form, where the way forward answers it too.
///
/// Backspace leaves a menu, and is left out of both: it is what corrects a
/// typed answer, one question further on.
#[must_use]
pub fn form_keys() -> MotionTable<Motion> {
    MotionTable::one_handed().without(&[KeyChord::plain(KeyCode::Backspace)])
}

/// A question that starts on its default, or on the last answer when there
/// are not that many. `hint` says what the keys do, below the answers.
#[must_use]
pub fn create_select<Value: Clone>(
    label: &str,
    rows: Vec<SelectRow<Value>>,
    default: usize,
    keys: MotionTable<Motion>,
    hint: &str,
) -> SelectState<Value> {
    let last_row = rows.len().saturating_sub(1);
    let settings = SelectState::<Value>::default_settings()
        .with_keys(keys)
        .with_marker("> ")
        .with_hint(hint);
    let mut state = SelectState::new(Select::new(label, rows)).with_settings(settings);
    state.highlight_row(default.min(last_row));
    state
}

/// The size a question takes where `width` by `height` cells are free: no
/// taller than its answers, never less than [`MIN_HEIGHT`], and with the last
/// column left alone.
#[must_use]
pub fn fit_size<Value: Clone>(state: &SelectState<Value>, (width, height): (u16, u16)) -> Size {
    let width = width.saturating_sub(1).max(1);
    let num_lines = u16::try_from(state.num_lines(width)).unwrap_or(u16::MAX);
    Size::new(width, height.max(MIN_HEIGHT).min(num_lines))
}
```

Delete `src/prompt/select/draw.rs`.

Delete `src/prompt/select/model.rs`.

- [ ] **Step 4: Ask it**

In `src/prompt/select/mod.rs`, replace:

```rust
mod draw;
mod model;
pub use draw::render;
pub use model::{MenuItem, Selection, SelectionAction};
mod question;
mod terminal;
pub use question::{Answer, QuestionMenu, question_menu};
pub use terminal::choose;
pub(crate) use terminal::redraw;
```

with:

```rust
mod control;
mod question;
mod terminal;
pub use control::{create_select, fit_size, form_keys, question_keys};
pub use question::{Answer, QuestionMenu, question_menu};
pub(crate) use terminal::redraw;
pub use terminal::{HINT, choose, choose_label};
```

In `src/prompt/select/mod.rs`, replace:

```rust
    let index = choose(question.label, &menu.items, menu.default, theme)?;
    match &menu.answers[index] {
        Answer::Value(value) => Ok(Some(value.clone())),
```

with:

```rust
    match choose(question.label, menu.rows, menu.default, theme)? {
        Answer::Value(value) => Ok(Some(value)),
```

In `src/prompt/select/question.rs`, replace:

```rust
use super::MenuItem;
use crate::prompt::Question;
```

with:

```rust
use crate::prompt::Question;
use avandar_tui_kit::widgets::pick::SelectRow;
```

In `src/prompt/select/question.rs`, replace:

```rust
    /// Display rows.
    pub items: Vec<MenuItem>,
    /// Parallel answers, preserving Skip distinctly.
    pub answers: Vec<Answer>,
```

with:

```rust
    /// The answers, preserving Skip distinctly, each with what its row says.
    pub rows: Vec<SelectRow<Answer>>,
```

In `src/prompt/select/question.rs`, replace:

```rust
        self.items.push(MenuItem {
            label,
            detail: None,
        });
        self.answers.push(answer);
```

with:

```rust
        self.rows.push(SelectRow::new(answer, label));
```

In `src/prompt/select/question.rs`, replace:

```rust
        items: Vec::new(),
        answers: Vec::new(),
```

with:

```rust
        rows: Vec::new(),
```

In `src/prompt/select/question.rs`, replace:

```rust
        menu.default = menu
            .answers
            .iter()
            .position(|answer| *answer == Answer::Value(default.into()))
            .unwrap_or(0);
```

with:

```rust
        let answer = Answer::Value(default.into());
        let default_row = menu.rows.iter().position(|row| row.value == answer);
        menu.default = default_row.unwrap_or(0);
```

In `src/prompt/select/terminal.rs`, replace:

```rust
use super::{MenuItem, Selection, SelectionAction, render};
use crate::{
    prompt::{Cancelled, terminal::TerminalGuard},
    theme::{Theme, painted_to_lines},
};
use anyhow::{Context, Result, bail};
use avandar_tui_kit::widgets::style::truncate_to_width;
use crossterm::{cursor, event, execute, terminal};
use std::io::{Write, stderr};

/// Chooses a numbered entry; no value is returned on cancellation.
pub fn choose(label: &str, items: &[MenuItem], default: usize, theme: Theme) -> Result<usize> {
    if items.is_empty() {
        bail!("there are no choices available");
    }
    if crate::prompt::host::hosted() {
        return hosted(label, items, default, theme);
```

with:

```rust
use super::{create_select, fit_size, question_keys};
use crate::{
    prompt::{
        Cancelled,
        host::{self, Input},
        terminal::TerminalGuard,
    },
    theme::Theme,
};
use anyhow::{Context, Result, bail};
use avandar_tui_kit::widgets::{
    pick::{SelectOutcome, SelectRow, SelectState},
    style::truncate_to_width,
};
use crossterm::{cursor, event, execute, terminal};
use ratatui::text::Line;
use std::io::{Write, stderr};

/// What the keys do, below the answers.
pub const HINT: &str = "↑/↓ j/k w/s move · 1-9 highlight · Enter selects · ← h/a back";

/// The same in the shell, where Escape goes Home.
const HOSTED_HINT: &str = "↑/↓ j/k w/s · Enter select · ← h/a back · Esc home";

/// Chooses a numbered answer; no value is returned on cancellation.
pub fn choose<Value: Clone>(
    label: &str,
    rows: Vec<SelectRow<Value>>,
    default: usize,
    theme: Theme,
) -> Result<Value> {
    if rows.is_empty() {
        bail!("there are no choices available");
    }
    let create = |hint| create_select(label, rows, default, question_keys(), hint);
    if host::hosted() {
        return hosted(create(HOSTED_HINT), theme);
```

In `src/prompt/select/terminal.rs`, replace:

```rust
    let result = collect(label, items, default, theme);
    guard.restore()?;
    result
```

with:

```rust
    let result = collect(create(HINT), theme);
    guard.restore()?;
    result
}

/// Chooses among labels that need no more said about them, and returns which.
pub fn choose_label(label: &str, labels: &[String], default: usize, theme: Theme) -> Result<usize> {
    let to_row = |(index, label): (usize, &String)| SelectRow::new(index, label);
    let rows = labels.iter().enumerate().map(to_row).collect();
    choose(label, rows, default, theme)
```

In `src/prompt/select/terminal.rs`, replace:

```rust
fn hosted(label: &str, items: &[MenuItem], default: usize, theme: Theme) -> Result<usize> {
    let mut state = Selection::new(items.len(), default);
    let (width, height) = crate::prompt::host::size();
    loop {
        let mut lines = render(label, items, &state, width, height, theme);
        if let Some(hint) = lines.last_mut() {
            *hint = theme.muted(&truncate_to_width(
                "↑/↓ j/k w/s · Enter select · ← h/a back · Esc home",
                usize::from(width),
            ));
        }
        let input = crate::prompt::host::frame(painted_to_lines(&lines))?;
        let crate::prompt::host::Input::Key(key) = input else {
```

with:

```rust
fn hosted<Value: Clone>(mut state: SelectState<Value>, theme: Theme) -> Result<Value> {
    loop {
        let lines = draw(&mut state, host::size(), theme);
        let Input::Key(key) = host::frame(lines)? else {
```

In `src/prompt/select/terminal.rs`, replace:

```rust
        match state.apply(key, items.len(), usize::from(height).saturating_sub(2)) {
            SelectionAction::Stay => {}
            SelectionAction::Submit(index) => return Ok(index),
            SelectionAction::Cancel => return Err(Cancelled.into()),
```

with:

```rust
        match state.handle_key(&key) {
            SelectOutcome::Chosen { value, .. } => return Ok(value),
            SelectOutcome::Cancelled => return Err(Cancelled.into()),
            _ => {}
```

In `src/prompt/select/terminal.rs`, replace:

```rust
fn collect(label: &str, items: &[MenuItem], default: usize, theme: Theme) -> Result<usize> {
    let mut state = Selection::new(items.len(), default);
```

with:

```rust
fn collect<Value: Clone>(mut state: SelectState<Value>, theme: Theme) -> Result<Value> {
```

In `src/prompt/select/terminal.rs`, replace:

```rust
        let lines = render(label, items, &state, width, height.saturating_sub(1), theme);
        redraw(&mut output, &lines, drawn)?;
        drawn = lines.len();
        if let event::Event::Key(key) = event::read().context("reading menu selection")? {
            match state.apply(key, items.len(), usize::from(height).saturating_sub(3)) {
                SelectionAction::Stay => {}
                SelectionAction::Submit(index) => {
                    redraw(
                        &mut output,
                        &[truncate_to_width(
                            &format!("{label} {}", items[index].label),
                            usize::from(width).saturating_sub(1),
                        )
                        .into_owned()],
                        drawn,
                    )?;
                    return Ok(index);
                }
                SelectionAction::Cancel => {
                    redraw(&mut output, &[], drawn)?;
                    return Err(Cancelled.into());
                }
            }
        }
    }
```

with:

```rust
        let lines = draw(&mut state, (width, height.saturating_sub(1)), theme);
        let lines: Vec<String> = lines.iter().map(|line| theme.paint_line(line)).collect();
        redraw(&mut output, &lines, drawn)?;
        drawn = lines.len();
        let event::Event::Key(key) = event::read().context("reading menu selection")? else {
            continue;
        };
        match state.handle_key(&key) {
            SelectOutcome::Chosen { row, value } => {
                let select = state.select();
                let answered = format!("{} {}", select.header, select.rows[row].label);
                let answered = truncate_to_width(&answered, usize::from(width).saturating_sub(1));
                redraw(&mut output, &[answered.into_owned()], drawn)?;
                return Ok(value);
            }
            SelectOutcome::Cancelled => {
                redraw(&mut output, &[], drawn)?;
                return Err(Cancelled.into());
            }
            _ => {}
        }
    }
}

/// The question in the cells there are for it.
fn draw<Value: Clone>(
    state: &mut SelectState<Value>,
    room: (u16, u16),
    theme: Theme,
) -> Vec<Line<'static>> {
    let size = fit_size(state, room);
    state.record_size(size);
    state.to_lines(size, &theme.shared())
```

- [ ] **Step 5: Hold it in a form**

In `src/prompt/flow/view.rs`, replace:

```rust
use anyhow::{Result, anyhow};
```

with:

```rust
use anyhow::{Result, anyhow};
use avandar_tui_kit::widgets::pick::{SelectOutcome, SelectRow, SelectState};
```

In `src/prompt/flow/view.rs`, replace:

```rust
use crate::prompt::{
    Question,
    host::Input,
    select::{self, MenuItem, Selection, SelectionAction},
    text,
};
```

with:

```rust
use crate::prompt::{Question, host::Input, select, text};
```

In `src/prompt/flow/view.rs`, replace:

```rust
    Choice {
        rows: Vec<MenuItem>,
        values: Vec<FormValue>,
        selection: Selection,
    },
    Text {
        typed: String,
        secret: bool,
    },
```

with:

```rust
    Choice(SelectState<FormValue>),
    Text { typed: String, secret: bool },
```

In `src/prompt/flow/view.rs`, replace:

```rust
        let selection = Selection::new(choices.len(), default);
        let (rows, values) = choices
            .into_iter()
            .map(|(label, value)| {
                (
                    MenuItem {
                        label,
                        detail: None,
                    },
                    value,
                )
            })
            .unzip();
        Self {
            label: label.into(),
            description: None,
            control: Control::Choice {
                rows,
                values,
                selection,
            },
```

with:

```rust
        let rows = choices
            .into_iter()
            .map(|(label, value)| SelectRow::new(value, label))
            .collect();
        let (label, keys) = (label.into(), select::form_keys());
        let choice = select::create_select(&label, rows, default, keys, select::HINT);
        Self {
            label,
            description: None,
            control: Control::Choice(choice),
```

In `src/prompt/flow/view.rs`, replace:

```rust
            (
                Control::Choice {
                    rows,
                    values,
                    selection,
                },
                Control::Choice {
                    rows: fresh_rows,
                    values: fresh_values,
                    selection: fresh_selection,
                },
            ) => {
                selection.cursor = values
                    .get(selection.cursor)
                    .and_then(|value| fresh_values.iter().position(|fresh| fresh == value))
                    .unwrap_or(fresh_selection.cursor);
                selection.top = selection.top.min(selection.cursor);
                *rows = fresh_rows;
                *values = fresh_values;
            }
```

with:

```rust
            (Control::Choice(choice), Control::Choice(fresh)) => refresh_choice(choice, fresh),
```

In `src/prompt/flow/view.rs`, replace:

```rust
                if let Some(event) =
                    navigation(key, true, matches!(self.control, Control::Choice { .. }))
                {
```

with:

```rust
                let is_choice = matches!(self.control, Control::Choice(_));
                if let Some(event) = navigation(key, true, is_choice) {
```

In `src/prompt/flow/view.rs`, replace:

```rust
        match &mut self.control {
            Control::Choice {
                rows, selection, ..
            } => match selection.apply(
                forward_key(key),
                rows.len(),
                usize::from(size.1).saturating_sub(2),
            ) {
                SelectionAction::Submit(_) => ControlEvent::Accept,
                SelectionAction::Cancel => ControlEvent::Cancel,
                SelectionAction::Stay => ControlEvent::Stay,
            },
```

with:

```rust
        let room = self.control_size(size);
        match &mut self.control {
            Control::Choice(choice) => {
                // What is on the screen now, which is where a page moves from.
                choice.record_size(select::fit_size(choice, room));
                match choice.handle_key(&key) {
                    SelectOutcome::Chosen { .. } => ControlEvent::Accept,
                    SelectOutcome::Cancelled => ControlEvent::Cancel,
                    _ => ControlEvent::Stay,
                }
            }
```

In `src/prompt/flow/view.rs`, replace:

```rust
            Control::Choice {
                values, selection, ..
            } => values
                .get(selection.cursor)
```

with:

```rust
            Control::Choice(choice) => highlighted_value(choice)
```

In `src/prompt/flow/view.rs`, replace:

```rust
        let mut lines = Vec::new();
        if let Some((description, tone)) = &self.description {
            lines.extend(
                format::wrap(description, usize::from(size.0), 0)
                    .into_iter()
                    .map(|line| theme.paint(*tone, &line)),
            );
        }
        let height = size
            .1
            .saturating_sub(u16::try_from(lines.len()).unwrap_or(u16::MAX))
            .saturating_sub(1);
        lines.extend(match &self.control {
            Control::Listing(listing) => listing.render(size, theme),
            Control::Choice {
                rows, selection, ..
            } => select::render(&self.label, rows, selection, size.0, height, theme),
```

with:

```rust
        let mut lines = self.description_lines(size.0, theme);
        lines.extend(match &self.control {
            Control::Listing(listing) => listing.render(size, theme),
            Control::Choice(choice) => {
                let room = select::fit_size(choice, self.control_size(size));
                let rows = choice.to_lines(room, &theme.shared());
                rows.iter().map(|line| theme.paint_line(line)).collect()
            }
```

In `src/prompt/flow/view.rs`, replace:

```rust
        lines
    }
}
```

with:

```rust
        lines
    }

    fn description_lines(&self, width: u16, theme: Theme) -> Vec<String> {
        let Some((description, tone)) = &self.description else {
            return Vec::new();
        };
        format::wrap(description, usize::from(width), 0)
            .into_iter()
            .map(|line| theme.paint(*tone, &line))
            .collect()
    }

    /// The cells for the control, between its description and the keys.
    fn control_size(&self, (width, height): (u16, u16)) -> (u16, u16) {
        let num_above = self.description_lines(width, Theme::dark(false)).len();
        let num_around = u16::try_from(num_above + 1).unwrap_or(u16::MAX);
        (width, height.saturating_sub(num_around))
    }
}

fn highlighted_value(choice: &SelectState<FormValue>) -> Option<&FormValue> {
    let row = choice.highlighted_row()?;
    Some(&choice.select().rows[row].value)
}

/// The answers as they are now, with the highlight on the same one if it is
/// still there.
fn refresh_choice(choice: &mut SelectState<FormValue>, mut fresh: SelectState<FormValue>) {
    if choice.select() == fresh.select() {
        return;
    }
    let highlighted = highlighted_value(choice);
    let mut rows = fresh.select().rows.iter();
    if let Some(row) = rows.position(|row| Some(&row.value) == highlighted) {
        fresh.highlight_row(row);
    }
    *choice = fresh;
}
```

In `src/prompt/flow/view.rs`, delete:

```rust

const fn forward_key(mut key: crossterm::event::KeyEvent) -> crossterm::event::KeyEvent {
    if !key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(
            key.code,
            KeyCode::Right | KeyCode::Char('l' | 'L' | 'd' | 'D' | ' ')
        )
    {
        key.code = KeyCode::Enter;
    }
    key
}
```

In `src/commands/edit/form.rs`, replace:

```rust
    prompt::{self, select::MenuItem},
```

with:

```rust
    prompt::{self, flow::FormValue},
```

In `src/commands/edit/form.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_kit::widgets::pick::SelectRow;
```

In `src/commands/edit/form.rs`, replace:

```rust
/// The picker's lines: every field with the value the entry would be saved with.
```

with:

```rust
/// The picker's rows: every field with the value the entry would be saved with.
```

In `src/commands/edit/form.rs`, replace:

```rust
pub(super) fn menu_items(
```

with:

```rust
pub(super) fn field_rows(
```

In `src/commands/edit/form.rs`, replace:

```rust
) -> Vec<MenuItem> {
    let shown = shown_draft(draft, changes);
    let mut items = vec![MenuItem {
        label: "Done".into(),
        detail: Some("no further changes".into()),
    }];
```

with:

```rust
) -> Vec<SelectRow<FormValue>> {
    let shown = shown_draft(draft, changes);
    let done = SelectRow::new(FormValue::Choice("done".into()), "Done");
    let mut rows = vec![done.with_detail("no further changes")];
```

In `src/commands/edit/form.rs`, replace:

```rust
        items.push(MenuItem {
            label: format!("Edit {}", label_for(draft, field)),
            detail: Some(if edited {
                format!("{value} (changed)")
            } else {
                value
            }),
        });
    }
    items
```

with:

```rust
        let detail = if edited {
            format!("{value} (changed)")
        } else {
            value
        };
        let label = format!("Edit {}", label_for(draft, field));
        let row = SelectRow::new(FormValue::Choice((*field).into()), label);
        rows.push(row.with_detail(detail));
    }
    rows
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
        let items = form::menu_items(
```

with:

```rust
        let rows = form::field_rows(
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
        let values = std::iter::once("done")
            .chain(names)
            .map(|field| FormValue::Choice(field.into()));
        let mut choices: Vec<_> = items
            .into_iter()
            .zip(values)
            .map(|(item, value)| {
                (
                    format!("{} · {}", item.label, item.detail.unwrap_or_default()),
                    value,
                )
```

with:

```rust
        let mut choices: Vec<_> = rows
            .into_iter()
            .map(|row| {
                let detail = row.detail.unwrap_or_default();
                (format!("{} · {detail}", row.label), row.value)
```

- [ ] **Step 6: Move the callers**

In `src/interactive/session.rs`, replace:

```rust
use crate::cli::Cli;
```

with:

```rust
use crate::{cli::Cli, prompt::select};
use avandar_tui_kit::widgets::pick::SelectRow;
```

In `src/interactive/session.rs`, replace:

```rust
    let items = user
        .child_list
        .iter()
        .map(|child| crate::prompt::select::MenuItem {
            label: child.nickname.clone().unwrap_or_else(|| child.cid.clone()),
            detail: Some(child.cid.clone()),
        })
        .collect::<Vec<_>>();
    let index = crate::prompt::select::choose("Which child?", &items, 0, context.theme)?;
    Ok(user.child_list[index].cid.clone())
```

with:

```rust
    let children = user.child_list.iter();
    let rows = children.map(|child| {
        let name = child.nickname.as_ref().unwrap_or(&child.cid);
        SelectRow::new(child.cid.clone(), name).with_detail(&child.cid)
    });
    select::choose("Which child?", rows.collect(), 0, context.theme)
```

In `src/interactive/session_menu.rs`, replace:

```rust
    prompt::{
        self, Question,
        select::{self, MenuItem},
    },
```

with:

```rust
    prompt::{self, Question, select::choose_label},
```

In `src/interactive/session_menu.rs`, replace:

```rust
        let index = match choose("Session options", &labels, 0, theme) {
```

with:

```rust
        let index = match choose_label("Session options", &labels, 0, theme) {
```

In `src/interactive/session_menu.rs`, replace:

```rust
) -> Result<()> {
    match choose(
```

with:

```rust
) -> Result<()> {
    match choose_label(
```

In `src/interactive/session_menu.rs`, replace:

```rust
async fn child(pending: &mut SessionOptions, theme: Theme) -> Result<()> {
    match choose(
```

with:

```rust
async fn child(pending: &mut SessionOptions, theme: Theme) -> Result<()> {
    match choose_label(
```

In `src/interactive/session_menu.rs`, delete:

```rust
pub(super) fn choose(
    title: &str,
    labels: &[String],
    default: usize,
    theme: Theme,
) -> Result<usize> {
    let items = labels
        .iter()
        .map(|label| MenuItem {
            label: label.clone(),
            detail: None,
        })
        .collect::<Vec<_>>();
    select::choose(title, &items, default, theme)
}

```

In `src/interactive/mod.rs`, replace:

```rust
use crate::theme::Theme;
use anyhow::Result;
use session_menu::choose;
```

with:

```rust
use crate::{prompt::select::choose_label, theme::Theme};
use anyhow::Result;
```

In `src/interactive/mod.rs`, replace:

```rust
    choose("Ready?", &["Continue".into()], 0, theme).map(|_| ())
```

with:

```rust
    choose_label("Ready?", &["Continue".into()], 0, theme).map(|_| ())
```

In `src/interactive/mod.rs`, replace:

```rust
        selected = choose("Help for which command?", &labels, selected, theme)?;
```

with:

```rust
        selected = choose_label("Help for which command?", &labels, selected, theme)?;
```

In `src/interactive/operation.rs`, delete:

```rust
    session_menu::choose,
```

In `src/interactive/operation.rs`, replace:

```rust
    prompt,
```

with:

```rust
    prompt::{self, select::choose_label},
```

In `src/interactive/operation.rs`, replace:

```rust
        match choose("Anything else?", &labels, 0, theme)? {
```

with:

```rust
        match choose_label("Anything else?", &labels, 0, theme)? {
```

In `src/interactive/options/mod.rs`, replace:

```rust
use crate::{
    prompt::select::{self, MenuItem},
    theme::Theme,
};
```

with:

```rust
use crate::{prompt::select, theme::Theme};
```

In `src/interactive/options/mod.rs`, replace:

```rust
        let items = labels
            .into_iter()
            .map(|label| MenuItem {
                label,
                detail: None,
            })
            .collect::<Vec<_>>();
        let index = select::choose("Command options", &items, 0, theme)?;
```

with:

```rust
        let index = select::choose_label("Command options", &labels, 0, theme)?;
```

In `src/interactive/options/value.rs`, replace:

```rust
    prompt::{
        self, Question,
        select::{self, MenuItem},
    },
```

with:

```rust
    prompt::{self, Question, select},
```

In `src/interactive/options/value.rs`, replace:

```rust
    let items = labels
        .iter()
        .map(|label| MenuItem {
            label: label.clone(),
            detail: None,
        })
        .collect::<Vec<_>>();
    select::choose(title, &items, default, context.theme)
```

with:

```rust
    select::choose_label(title, labels, default, context.theme)
```

- [ ] **Step 7: Run the tests**

Run: `cargo test --lib && cargo test --test menu_choices --test form_controls --test form_state --test form_entries`

Expected: PASS.

- [ ] **Step 8: Commit**

```sh
git add src tests
git commit -m "refactor: ask numbered questions with the toolkit"
```

### Task 3: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/cli.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
escape code. The summary and the pager make such lines themselves. The
prompts, the listings and the receipts still paint text, because that is what
```

with:

```markdown
escape code. The summary, the pager and the numbered questions make such lines
themselves. The other prompts, the listings and the receipts still paint text, because that is what
```

In `docs/architecture.md`, replace:

```markdown
The shared prompt selection model in `prompt/select` interprets arrow,
J/K, and 1-9 navigation without terminal I/O, with bounded cursor and scroll
state. Number shortcuts highlight the corresponding item in every command and
prompt menu; only Enter submits. Items after nine remain reachable by navigation.
```

with:

```markdown
A numbered question is a `SelectState` of `avandar-tui-kit`, which holds the
highlight, scrolls and draws the rows. `prompt/select/control.rs` makes one with
this tool's keys, marker and hint, `prompt/select/terminal.rs` asks it on the
terminal or through the host, and `prompt/flow/view.rs` keeps one per view of a
form. Every row carries its answer. Number shortcuts highlight the
corresponding item in every command and prompt menu. In a question on its own
only Enter submits, and in a form the keys that go forward do too. Items after
nine remain reachable by navigation.
```

In `docs/cli.md`, replace:

```markdown
Enter accepts the highlighted item. Zero and numbers beyond the menu's length
are ignored; items 10 and later remain reachable with arrows or letter keys.
The highlighted item is bold bright
white, including wrapped label lines, when terminal styling is enabled. Optional
```

with:

```markdown
`PgUp`/`PgDn` move by a page, and `g`/`Home` and `G`/`End` to the first and the
last item. Enter accepts the highlighted item. Zero and numbers beyond the
menu's length are ignored; items 10 and later remain reachable with arrows or
letter keys. The highlighted item is bold bright white, including wrapped label
lines, when terminal styling is enabled. A long question goes on below, and an
item is shown whole or not at all, unless it is taller than the menu. Optional
```

In `docs/decisions.md`, replace:

```markdown
child.
```

with:

```markdown
child.

## A numbered question is a part of a shared toolkit

**Decision.** Every numbered question is a `SelectState` of `avandar-tui-kit`,
made in `prompt/select/control.rs`. A row carries its answer, so a caller gets
the answer back and not a position in a second list. The keys, the marker, the
hint and the words of the rows stay here.

**Why.** The highlight, the digits, the scrolling and the wrapping know nothing
about a baby. The same question is drawn by a terminal, by the shell and by a
form, and all three now draw the same lines.

**Consequences.** A question on its own is still answered only with Enter: its
keys are the one-handed ones without those that go forward. Backspace is left
out as well, so it leaves no question. A question that does not fit in a line
goes on in the next and is not cut. The numbers are quieter than the answers
and end in the same column, and an answer that does not fit whole waits until
the highlight reaches it.

**Revisit when.** A question needs more than one answer.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "MenuItem|SelectionAction|Selection::new|menu_items|select::render|session_menu::choose" src tests docs/*.md
```

Expected: everything passes, with 1,510 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say whose the numbered questions are"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
