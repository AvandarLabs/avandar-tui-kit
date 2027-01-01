# `m12-fields` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the parts of `avandar-tui-widgets` that ask a person for one
thing: a text field, a message, a confirmation, a choice below a text, a
question that also works without a screen, and three dials.

**Architecture:** Each part is built on one that exists. A field is a line editor
with a label, a message is that editor over many lines, a choice dialog is the
core of the lists below a scrolling text, and a question becomes a selection
prompt or a field. The amount dial and the time dial are a `DialState` whose
wheels they make again when their meaning changes. Every part makes lines, and
its widget draws those lines.

**Tech Stack:** Rust 1.88, `ratatui` 0.30, `crossterm` 0.29,
`unicode-segmentation` 1, and `jiff` 1 behind a new feature `jiff`.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M12](../specs/roadmap.md#m12-widgets-input), and of the
widgets spec: [rules for every part](../specs/avandar-tui-widgets.md#rules-for-every-part),
[input](../specs/avandar-tui-widgets.md#input), from
[the text field](../specs/avandar-tui-widgets.md#text-field) to
[the dials](../specs/avandar-tui-widgets.md#dials),
[what `Debug` shows](../specs/avandar-tui-widgets.md#what-debug-shows),
[mouse areas](../specs/avandar-tui-widgets.md#mouse-areas) and the
[test plan](../specs/avandar-tui-widgets.md#test-plan).

---

## Before you start

This slice needs `m11-fuzzy-tree`. It has landed when this passes:

```sh
cargo test -p avandar-tui-widgets --all-features
```

Expected: every test passes, at least 372 unit tests and 28 doc tests among them.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The line editor maps keys in `src/input/line/keys.rs`, with `Step`, `LineCommand` and `command_for_key`, and has a method `offset_after` | `grep -n 'enum\|fn command_for_key\|fn offset_after' crates/avandar-tui-widgets/src/input/line.rs crates/avandar-tui-widgets/src/input/line/keys.rs` | Make the same two enums and two functions reachable from `crate::input` where they are. The message must not have a second table of keys. |
| `src/pick/core.rs` has `ListCore`, `ListKey`, `single_rows` and `split_height`, and `src/pick/view.rs` has `finish_row`, `last_row` and `stack_lines`. Both modules are private to `pick`. | `grep -n 'pub struct\|pub enum\|pub fn' crates/avandar-tui-widgets/src/pick/core.rs crates/avandar-tui-widgets/src/pick/view.rs` | Use what does the same under another name. Stop and report when a list part no longer has a core. |
| `HelpState::from_lines` wraps and scrolls any lines | `grep -n 'pub fn from_lines' crates/avandar-tui-widgets/src/command/shortcuts/help.rs` | Stop: the body of the choice dialog is one |
| `src/draw.rs` has `LinesWidget`, `DrawnAreas`, `push_text` and `count_cells` | `grep -n 'pub' crates/avandar-tui-widgets/src/draw.rs` | Change the `use` lines when one moved |
| `tests/settings.rs`, `tests/redacted_debug.rs`, `tests/support/drawing.rs` and `tests/support/themes.rs` exist | `ls crates/avandar-tui-widgets/tests crates/avandar-tui-widgets/tests/support` | Stop: an earlier slice has not landed |
| `docs/widgets.md` has the chapter `The mouse` last | `grep -n '^## ' docs/widgets.md` | Put the new chapter after the one about trees |

## Interfaces

### Consumes

- `input`: `LineEditor`, `LineOutcome`, `LineSettings` and the private key table.
- `command`: `KeyChord`, `ListSettings`, `Motion`, `MotionTable`, `HelpState`, and
  the private `is_press` and `row_start_spans`.
- `pick`: `Select`, `SelectRow` and the private core.
- `layout::scroll`: `first_row_to_show`. `style`: `Theme`, `Role`, `WidthLimit`,
  `cell_width`, `text_to_portable`, `wrap_line`, `wrap_line_to_rows`, `truncate_line`.
- From `jiff`: `ZonedDateTime`, `Timestamp`, `SignedDuration`, `civil::Date` and
  `civil::Time`.

### Produces

`avandar_tui_widgets::input` re-exports every item.

```rust
// input/text.rs
#[derive(Clone)]
pub struct TextFieldState { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldOutcome {
    Ignored,
    Consumed,
    Edited,
    Submitted,
    Cancelled,
}
impl TextFieldState {
    pub fn new(label: impl Into<String>) -> Self;
    pub fn with_text(self, text: impl Into<String>) -> Self;
    pub fn with_help(self, help: impl Into<String>) -> Self;
    pub fn with_placeholder(self, placeholder: impl Into<String>) -> Self;
    pub const fn with_mask(self, mask: char) -> Self;
    pub fn with_line_settings(self, settings: LineSettings) -> Self;
    pub const fn with_validator(self, validator: fn(&str) -> Result<(), String>) -> Self;
    pub fn text(&self) -> &str;
    pub fn into_text(self) -> String;
    pub fn set_error(&mut self, error: impl Into<String>);
    pub fn error(&self) -> Option<&str>;
    pub fn handle_key(&mut self, key: &KeyEvent) -> TextFieldOutcome;
    pub fn handle_paste(&mut self, text: &str) -> TextFieldOutcome;
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}
impl Debug for TextFieldState;

// input/compose.rs
#[derive(Clone, Default)]
pub struct ComposeState { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeOutcome {
    Ignored,
    Consumed,
    Edited,
    Submitted,
    Cancelled,
}
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeSettings {
    pub max_rows: u16,
}
impl Default for ComposeSettings;
impl ComposeSettings {
    pub const fn with_max_rows(self, max_rows: u16) -> Self;
}
impl ComposeState {
    pub fn new() -> Self;
    pub fn from_text(text: impl Into<String>) -> Self;
    pub const fn with_settings(self, settings: ComposeSettings) -> Self;
    pub fn text(&self) -> &str;
    pub fn into_text(self) -> String;
    pub fn set_text(&mut self, text: impl Into<String>);
    pub const fn cursor(&self) -> usize;
    pub fn handle_key(&mut self, key: &KeyEvent) -> ComposeOutcome;
    pub fn handle_paste(&mut self, text: &str) -> ComposeOutcome;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub const fn scroll_to_start(&mut self);
    pub const fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn wanted_rows(&self, width: u16) -> u16;
    pub fn record_size(&mut self, size: Size);
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
impl Debug for ComposeState;

// input/confirm.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmButton<A> {
    pub label: String,
    pub answer: A,
    pub key: Option<char>,
}
impl<A> ConfirmButton<A> {
    pub fn new(label: impl Into<String>, answer: A) -> Self;
    pub const fn with_key(self, key: char) -> Self;
}
#[derive(Debug, Clone)]
pub struct ConfirmState<A> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmOutcome<A> {
    Ignored,
    Consumed,
    Answered(A),
    Cancelled,
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmTarget {
    Button(usize),
}
impl ConfirmState<bool> {
    pub fn yes_no(question: impl Into<String>, is_destructive: bool) -> Self;
}
impl<A: Clone> ConfirmState<A> {
    pub fn new(question: impl Into<String>, first_button: ConfirmButton<A>) -> Self;
    pub fn with_button(self, button: ConfirmButton<A>) -> Self;
    pub const fn with_focus(self, button: usize) -> Self;
    pub fn with_body(self, body: Vec<Line<'static>>) -> Self;
    pub fn with_target(self, target: impl Into<String>) -> Self;
    pub const fn focused_button(&self) -> usize;
    pub fn focused_answer(&self) -> &A;
    pub const fn focus_button(&mut self, button: usize) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> ConfirmOutcome<A>;
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut HitAreas<T>,
        to_target: impl FnMut(ConfirmTarget) -> T,
    );
}

// input/choice.rs
#[derive(Debug, Clone)]
pub struct ChoiceState<A> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceOutcome<A> {
    Ignored,
    Consumed,
    Answered(A),
    Cancelled,
}
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceTarget {
    Choice(usize),
}
impl<A: Clone> ChoiceState<A> {
    pub fn new(title: impl Into<String>, choices: Vec<(String, A)>) -> Self;
    pub fn default_settings() -> ListSettings;
    pub fn with_settings(self, settings: ListSettings) -> Self;
    pub fn replace_body(&mut self, body: Vec<Line<'static>>);
    pub fn replace_choices(&mut self, choices: Vec<(String, A)>);
    pub const fn highlighted_choice(&self) -> Option<usize>;
    pub const fn highlight_choice(&mut self, choice: usize) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> ChoiceOutcome<A>;
    pub fn apply(&mut self, motion: Motion) -> ChoiceOutcome<A>;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut HitAreas<T>,
        to_target: impl FnMut(ChoiceTarget) -> T,
    );
}

// input/question.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionChoice {
    pub value: String,
    pub hint: Option<String>,
}
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct Question {
    pub subject: String,
    pub label: String,
    pub help: Option<String>,
    pub flag: Option<String>,
    pub choices: Vec<QuestionChoice>,
    pub default: Option<String>,
    pub is_skippable: bool,
}
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum QuestionAnswer {
    Value(String),
    TextWanted,
    Skipped,
    Cleared,
}
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum QuestionReply {
    Accepted(String),
    Blank,
    Unknown,
}
impl Question {
    pub fn new(subject: impl Into<String>, label: impl Into<String>) -> Self;
    pub fn with_help(self, help: impl Into<String>) -> Self;
    pub fn with_flag(self, flag: impl Into<String>) -> Self;
    pub fn with_choices(self, choices: Vec<QuestionChoice>) -> Self;
    pub fn with_default(self, default: impl Into<String>) -> Self;
    pub const fn with_skipping(self, is_skippable: bool) -> Self;
    pub fn to_select(&self, words: &QuestionWords) -> Select<QuestionAnswer>;
    pub fn default_row(&self) -> usize;
    pub fn to_text_field(&self) -> TextFieldState;
    pub fn read_reply(&self, typed: &str) -> QuestionReply;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn no_terminal_message(&self) -> String;
}
impl Debug for Question;
impl Debug for QuestionAnswer;
impl Debug for QuestionReply;

// input/question/words.rs
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionWords {
    pub skip: String,
    pub keep: String,
    pub enter_text: String,
    pub clear: String,
}
impl Default for QuestionWords;
impl QuestionWords {
    pub fn with_skip(self, skip: impl Into<String>) -> Self;
    pub fn with_keep(self, keep: impl Into<String>) -> Self;
    pub fn with_enter_text(self, enter_text: impl Into<String>) -> Self;
    pub fn with_clear(self, clear: impl Into<String>) -> Self;
}

// input/dial.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialLandmark {
    pub label: String,
    pub positions: Vec<usize>,
}
#[derive(Debug, Clone)]
pub struct DialState { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialOutcome {
    Ignored,
    Consumed,
    Turned {
        column: usize,
    },
    Jumped,
    Switched,
    Submitted,
    Cancelled,
}
impl DialState {
    pub fn new(label: impl Into<String>, wheels: Vec<Wheel>) -> Self;
    pub fn with_column(self, column: usize) -> Self;
    pub fn with_landmark(self, landmark: DialLandmark) -> Self;
    pub fn with_trailing(self, word: impl Into<String>) -> Self;
    pub const fn with_switch(self) -> Self;
    pub fn with_hints(self, hints: Vec<String>) -> Self;
    pub fn wheels(&self) -> &[Wheel];
    pub fn wheels_mut(&mut self) -> &mut [Wheel];
    pub fn replace_wheel(&mut self, column: usize, wheel: Wheel) -> Option<Wheel>;
    pub const fn column(&self) -> usize;
    pub fn handle_key(&mut self, key: &KeyEvent) -> DialOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}

// input/dial/wheel.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wheel { /* private */ }
impl Wheel {
    pub const fn new(labels: Vec<String>) -> Self;
    pub const fn with_leap(self, leap: usize) -> Self;
    pub const fn with_ends(self) -> Self;
    pub const fn with_gap(self, gap: u16) -> Self;
    pub const fn position(&self) -> usize;
    pub fn label(&self) -> &str;
    pub fn label_at(&self, offset: i32) -> Option<&str>;
    pub fn turn(&mut self, steps: i32) -> bool;
    pub const fn stand_on(&mut self, position: usize) -> bool;
    pub fn stand_on_label(&mut self, label: &str) -> bool;
}

// input/amount_dial.rs
#[derive(Debug, Clone, PartialEq)]
pub struct AmountNotch {
    pub label: String,
    pub amount: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct AmountUnit {
    pub name: String,
    pub notches: Vec<AmountNotch>,
    pub leap: usize,
}
#[derive(Debug, Clone)]
pub struct AmountDialState { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountDialOutcome {
    Ignored,
    Consumed,
    Changed,
    Submitted,
    Cancelled,
}
impl AmountDialState {
    pub fn new(label: impl Into<String>, units: Vec<AmountUnit>, unit: usize, amount: f64) -> Self;
    pub const fn amount(&self) -> f64;
    pub const fn unit(&self) -> usize;
    pub fn notch(&self) -> usize;
    pub fn handle_key(&mut self, key: &KeyEvent) -> AmountDialOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}

// input/time_dial.rs
#[derive(Debug, Clone)]
pub struct TimeDialState { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeDialOutcome {
    Ignored,
    Consumed,
    Changed,
    Submitted,
    Cancelled,
}
impl TimeDialState {
    pub fn new(label: impl Into<String>, now: ZonedDateTime, settings: TimeDialSettings) -> Self;
    pub fn with_time(self, time: Timestamp) -> Self;
    pub fn set_now(&mut self, now: ZonedDateTime);
    pub fn time(&self) -> ZonedDateTime;
    pub const fn is_now(&self) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> TimeDialOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}

// input/time_dial/settings.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeDialMode {
    Ago,
    Clock,
}
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeDialSettings {
    pub mode: TimeDialMode,
    pub not_before: Option<Timestamp>,
    pub is_twelve_hour: bool,
    pub max_hours_ago: u8,
    pub words: TimeDialWords,
}
impl Default for TimeDialSettings;
impl TimeDialSettings {
    pub const fn with_mode(self, mode: TimeDialMode) -> Self;
    pub const fn with_not_before(self, not_before: Timestamp) -> Self;
    pub const fn with_twelve_hours(self, is_twelve_hour: bool) -> Self;
    pub const fn with_max_hours_ago(self, max_hours_ago: u8) -> Self;
    pub fn with_words(self, words: TimeDialWords) -> Self;
}
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeDialWords {
    pub now: String,
    pub ago: String,
    pub hours: String,
    pub minutes: String,
    pub morning: String,
    pub afternoon: String,
}
impl Default for TimeDialWords;
impl TimeDialWords {
    pub fn with_now(self, now: impl Into<String>) -> Self;
    pub fn with_ago(self, ago: impl Into<String>) -> Self;
    pub fn with_hours(self, hours: impl Into<String>) -> Self;
    pub fn with_minutes(self, minutes: impl Into<String>) -> Self;
    pub fn with_morning(self, morning: impl Into<String>) -> Self;
    pub fn with_afternoon(self, afternoon: impl Into<String>) -> Self;
}
```

- `Question`, `QuestionAnswer` and `QuestionReply` are compared with `==`. Their
  `Debug` shows counts.
- The features `avandar-tui-widgets/jiff`, and `jiff` in the umbrella, which turns
  on `widgets` too.

## Files

All paths but the last six rows are in `crates/avandar-tui-widgets/`. Every
`{file}.rs` with tests of its own has them in `{file}/tests.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/input/mod.rs` | Change | The modules, re-exported |
| `src/input/view.rs` | Create | What the parts share when they draw: text in one style, what gives way at the top, sizes |
| `src/input/text.rs` | Create | `TextFieldState` |
| `src/input/compose.rs`, `src/input/compose/rows.rs` | Create | `ComposeState`, and the drawn rows of its text with the way back to it |
| `src/input/confirm.rs`, `src/input/confirm/buttons.rs`, `src/input/confirm/view.rs` | Create | `ConfirmState`, where its buttons go, and its rows |
| `src/input/choice.rs`, `src/input/choice/view.rs` | Create | `ChoiceState` and its rows |
| `src/input/question.rs`, `src/input/question/words.rs` | Create | `Question`, and the words it adds to a prompt |
| `src/input/dial.rs`, `src/input/dial/wheel.rs`, `src/input/dial/view.rs` | Create | `DialState`, `Wheel`, and their rows |
| `src/input/amount_dial.rs` | Create | `AmountDialState` |
| `src/input/time_dial.rs`, `src/input/time_dial/settings.rs`, `src/input/time_dial/clock.rs`, `src/input/time_dial/wheels.rs` | Create | `TimeDialState`, how it asks, times of day, and what its wheels show |
| `src/input/line.rs`, `src/input/line/keys.rs`, `src/pick/mod.rs` | Change | Lets the parts above use the keys and steps of the line editor, and the core of the lists |
| `src/lib.rs`, `README.md` | Change | Says what the crate has now |
| `tests/input.rs` | Create | What every part promises, and clicks |
| `tests/settings.rs`, `tests/redacted_debug.rs` | Change | The new settings, and the new types that hold typed text |
| `Cargo.toml` | Change | The feature `jiff` |
| `Cargo.toml` of the workspace, `Cargo.lock` | Change | `jiff` |
| `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/tests/widgets.rs` | Change | The umbrella's `jiff` |
| `README.md` of the repository | Change | The crate's row |
| `docs/widgets.md` | Change | The chapter about asking for something |
| `docs/architecture.md` | Change | The family, and the dependency |
| `docs/plans/m12-fields.md` | Delete, in the last task | This plan |

## Rules for this slice

- **What was typed is private.** `Debug` of a type that can hold it is written by
  hand and shows counts. An error may quote it, so `Debug` says only that there
  is one.
- **No clock is read.** The app gives the time dial its now.
- **A held key confirms nothing.** Enter, Esc and the letter of a button count on
  a press only, since the key that opened a dialog may still be down.
- **What is asked about gives way last** in a small area.
- One module per file, no file over 400 lines, no function over 45. Every public
  item has a doc comment. No em dashes.
- `Cargo.lock` changes when `Cargo.toml` does. Commit it, and never write it by
  hand.

### Task 1: A text field

**Files:**

- Create: `src/input/text.rs`, `src/input/text/tests.rs`, `src/input/view.rs`,
  all in `crates/avandar-tui-widgets/`
- Modify: `src/input/mod.rs`, `src/input/line.rs`, both in
  `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust

pub use line::{LineEditor, LineOutcome, LineSettings, LineView};
```

with:

```rust
pub mod text;

pub use line::{LineEditor, LineOutcome, LineSettings, LineView};
pub use text::{TextFieldOutcome, TextFieldState};
```

Create `crates/avandar-tui-widgets/src/input/text/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect};

use super::{TextFieldOutcome, TextFieldState};
use crate::input::LineSettings;
use crate::input::view::draw_rows;
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::WidthLimit;

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(letter: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
}

fn draw(field: &TextFieldState, width: WidthLimit) -> Vec<String> {
    let lines = field.to_lines(width, &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

/// What an app with rules of its own checks.
fn refuse_spaces(text: &str) -> Result<(), String> {
    if text.contains(' ') {
        Err("no spaces, please".to_owned())
    } else {
        Ok(())
    }
}

#[test]
fn enter_submits_what_the_validator_accepts() {
    let mut field = TextFieldState::new("Name")
        .with_text("two words")
        .with_validator(refuse_spaces);
    let enter = press(KeyCode::Enter);
    assert_eq!(field.handle_key(&enter), TextFieldOutcome::Consumed);
    assert_eq!(field.error(), Some("no spaces, please"));

    // Only an edit clears the error.
    let left = press(KeyCode::Left);
    assert_eq!(field.handle_key(&left), TextFieldOutcome::Consumed);
    assert!(field.error().is_some());
    assert_eq!(field.handle_key(&ctrl('w')), TextFieldOutcome::Edited);
    assert_eq!(field.error(), None);
    assert_eq!(field.handle_key(&ctrl('u')), TextFieldOutcome::Edited);
    assert_eq!(field.handle_key(&enter), TextFieldOutcome::Submitted);
    assert_eq!(field.into_text(), "s");
}

#[test]
fn an_error_of_the_app_goes_with_the_next_edit() {
    let mut field = TextFieldState::new("Name");
    field.set_error("taken");
    assert_eq!(field.handle_paste("tea\n"), TextFieldOutcome::Edited);
    assert_eq!(field.error(), None);
    assert_eq!(field.text(), "tea ");
}

#[test]
fn a_held_key_types_but_neither_submits_nor_closes() {
    let mut field = TextFieldState::new("Name");
    let repeat = |code| KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Repeat);
    let held = [
        (KeyCode::Char('a'), TextFieldOutcome::Edited),
        (KeyCode::Enter, TextFieldOutcome::Consumed),
        (KeyCode::Esc, TextFieldOutcome::Consumed),
    ];
    for (code, outcome) in held {
        assert_eq!(field.handle_key(&repeat(code)), outcome, "{code:?}");
    }
    for key in [press(KeyCode::Esc), ctrl('c'), ctrl('d')] {
        assert_eq!(field.handle_key(&key), TextFieldOutcome::Cancelled);
        let release = KeyEvent::new_with_kind(key.code, key.modifiers, KeyEventKind::Release);
        assert_eq!(field.handle_key(&release), TextFieldOutcome::Ignored);
    }
    assert_eq!(field.text(), "a");
}

#[test]
fn the_label_the_help_and_the_error_are_around_the_field() {
    let mut field = TextFieldState::new("Page name")
        .with_help("letters and digits")
        .with_placeholder("notes for today");
    assert_eq!(
        draw(&field, WidthLimit::Cells(11)),
        ["Page name", "letters and", "digits", "notes for …"]
    );
    let _ = field.handle_paste("the cheese is old");
    field.set_error("too long");
    assert_eq!(
        draw(&field, WidthLimit::Cells(11)),
        [
            "Page name",
            "letters and",
            "digits",
            "ese is old",
            "too long"
        ]
    );
    let lines = field.to_lines(WidthLimit::Natural, &PLAIN);
    let styles = lines.iter().map(|line| line.spans[0].style);
    let roles = [Role::Prompt, Role::Muted, Role::Value, Role::Error];
    assert!(styles.eq(roles.map(|role| PLAIN.style(role))));
}

#[test]
fn a_mask_shows_one_character_for_each_one_typed() {
    let text = "e\u{301}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}x";
    let field = TextFieldState::new("Key").with_text(text).with_mask('*');
    assert_eq!(draw(&field, WidthLimit::Cells(9)), ["Key", "***"]);
    assert_eq!(draw(&field, WidthLimit::Natural), ["Key", "***"]);
    assert_eq!(field.into_text(), text);
}

#[test]
fn natural_lines_have_the_text_as_it_is() {
    let text = "\u{1F468}\u{200D}\u{1F469} a\u{200B}b";
    let field = TextFieldState::new(text).with_help(text).with_text(text);
    assert_eq!(draw(&field, WidthLimit::Natural), [text; 3]);
    assert_eq!(draw(&field, WidthLimit::Cells(0)), [""; 0]);
}

#[test]
fn the_field_and_its_cursor_stay_on_the_screen() {
    let mut field = TextFieldState::new("A long label").with_text("typed");
    field.set_error("wrong");
    let cases = [
        (1, vec!["typed"]),
        (2, vec!["label", "typed"]),
        (3, vec!["A long", "label", "typed"]),
        (5, vec!["A long", "label", "typed", "wrong", ""]),
    ];
    for (height, rows) in cases {
        let area = Rect::new(3, 1, 7, height);
        assert_eq!(draw_rows(field.to_widget(&PLAIN), area), rows);
        let cursor_row = 1 + height.min(3) - 1;
        assert_eq!(
            field.cursor_position(area),
            Some(Position::new(8, cursor_row))
        );
    }
    assert_eq!(field.cursor_position(Rect::new(3, 1, 7, 0)), None);
    assert_eq!(field.cursor_position(Rect::new(3, 1, 0, 7)), None);
}

#[test]
fn a_field_without_a_moving_cursor_leaves_left_to_the_app() {
    let settings = LineSettings::default().with_cursor_movable(false);
    let mut field = TextFieldState::new("Name")
        .with_text("ab")
        .with_line_settings(settings);
    let left = press(KeyCode::Left);
    assert_eq!(field.handle_key(&left), TextFieldOutcome::Ignored);
    assert_eq!(field.text(), "ab");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `text` ``.

- [ ] **Step 3: Write the field**

A short area drops the label and the help, and keeps the field and its cursor.

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub mod text;
```

with:

```rust
pub mod text;
mod view;
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
fn count_clusters(text: &str) -> usize {
```

with:

```rust
pub(super) fn count_clusters(text: &str) -> usize {
```

Create `crates/avandar-tui-widgets/src/input/view.rs`:

```rust
//! What the parts that ask for one thing share when they draw.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::style::width::WidthLimit;
use crate::style::wrap::wrap_line;

/// `text` in one style, wrapped unless the width is `Natural`.
pub fn text_lines(text: &str, style: Style, width: WidthLimit) -> Vec<Line<'static>> {
    let line = Line::from(Span::styled(text.to_owned(), style));
    match width {
        WidthLimit::Natural => vec![line],
        WidthLimit::Cells(width) => wrap_line(&line, width),
    }
}

/// How many lines at the top give way in `height` rows, so that the lines from
/// `first` to `last` are on the screen. `first` stays when not all of them fit.
pub fn num_hidden_lines(first: usize, last: usize, height: u16) -> usize {
    (last + 1).saturating_sub(usize::from(height)).min(first)
}

/// The rows a widget draws in `area`, without the spaces at their ends.
#[cfg(test)]
pub fn draw_rows(
    widget: impl ratatui::widgets::Widget,
    area: ratatui::layout::Rect,
) -> Vec<String> {
    let mut buffer = ratatui::buffer::Buffer::empty(area);
    widget.render(area, &mut buffer);
    let rows = area.rows().map(|row| {
        let cells = row.positions().map(|position| buffer[position].symbol());
        cells.collect::<String>().trim_end().to_owned()
    });
    rows.collect()
}
```

Create `crates/avandar-tui-widgets/src/input/text.rs`:

```rust
//! A field with a label.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

use super::line::{LineEditor, LineOutcome, LineSettings, count_clusters};
use super::view::{num_hidden_lines, text_lines};
use crate::command::keys::is_press;
use crate::command::motion::KeyChord;
use crate::draw::LinesWidget;
use crate::style::fit::truncate_line;
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::WidthLimit;

#[cfg(test)]
mod tests;

/// The keys that leave a part someone types into.
pub(super) const CLOSING_KEYS: [KeyChord; 3] = [
    KeyChord::plain(KeyCode::Esc),
    KeyChord::ctrl('c'),
    KeyChord::ctrl('d'),
];

/// What is wrong with a text, if anything.
type Validator = fn(&str) -> Result<(), String>;

/// A labelled line of text with an error below it.
///
/// A masked field draws no character of its text. It does not wipe the memory
/// the text was in.
///
/// ```
/// use avandar_tui_widgets::input::{TextFieldOutcome, TextFieldState};
/// use crossterm::event::{KeyCode, KeyEvent};
///
/// let mut field = TextFieldState::new("Name").with_text("notes");
/// let enter = KeyEvent::from(KeyCode::Enter);
/// assert_eq!(field.handle_key(&enter), TextFieldOutcome::Submitted);
/// // The app looks, and the field stays open until it is content.
/// field.set_error("there is a page with this name");
/// assert!(field.error().is_some());
/// ```
#[derive(Clone)]
pub struct TextFieldState {
    label: String,
    help: Option<String>,
    placeholder: Option<String>,
    mask: Option<char>,
    validator: Option<Validator>,
    editor: LineEditor,
    error: Option<String>,
}

/// What a key or a paste did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldOutcome {
    /// Nothing the field has a use for.
    Ignored,
    /// The field took it. It may need drawing again.
    Consumed,
    /// The text changed. Any error was cleared.
    Edited,
    /// Enter, and the validator, if any, found nothing wrong.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl TextFieldState {
    /// An empty field below `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            help: None,
            placeholder: None,
            mask: None,
            validator: None,
            editor: LineEditor::new(),
            error: None,
        }
    }

    /// The field with a text to go on from.
    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.editor.set_text(text);
        self
    }

    /// Below the label, muted.
    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Shown while the field is empty. Never part of the text.
    #[must_use]
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Shows this character for each one typed.
    #[must_use]
    pub const fn with_mask(mut self, mask: char) -> Self {
        self.mask = Some(mask);
        self
    }

    /// Whether the cursor moves, and how much the field holds.
    #[must_use]
    pub fn with_line_settings(mut self, settings: LineSettings) -> Self {
        self.editor = self.editor.with_settings(settings);
        self
    }

    /// Asked on Enter. An `Err` is shown, and the field stays.
    #[must_use]
    pub const fn with_validator(mut self, validator: fn(&str) -> Result<(), String>) -> Self {
        self.validator = Some(validator);
        self
    }

    /// What was typed.
    #[must_use]
    pub fn text(&self) -> &str {
        self.editor.text()
    }

    /// What was typed, when the field is done.
    #[must_use]
    pub fn into_text(self) -> String {
        self.editor.text().to_owned()
    }

    /// For a check that needs the app: the field shows it until the next edit.
    pub fn set_error(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
    }

    /// The error on the screen.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> TextFieldOutcome {
        if key.kind == KeyEventKind::Release {
            return TextFieldOutcome::Ignored;
        }
        let is_enter = KeyChord::plain(KeyCode::Enter).matches(key);
        let is_closing = CLOSING_KEYS.iter().any(|chord| chord.matches(key));
        if (is_enter || is_closing) && !is_press(key) {
            return TextFieldOutcome::Consumed;
        }
        if is_closing {
            return TextFieldOutcome::Cancelled;
        }
        if is_enter {
            return self.submit();
        }
        let outcome = self.editor.handle_key(key);
        self.finish_edit(outcome)
    }

    /// Inserts pasted text. Line breaks become spaces, so a paste never
    /// submits.
    pub fn handle_paste(&mut self, text: &str) -> TextFieldOutcome {
        let outcome = self.editor.handle_paste(text);
        self.finish_edit(outcome)
    }

    /// Where the terminal's cursor goes when the field is drawn in `area`.
    #[must_use]
    pub fn cursor_position(&self, area: Rect) -> Option<Position> {
        if area.is_empty() {
            return None;
        }
        let theme = Theme::from_palette(Palette::NoColor);
        let field_row = self
            .lines_above(WidthLimit::Cells(area.width), &theme)
            .len();
        let row = field_row - num_hidden_lines(field_row, field_row, area.height);
        let column = self.editor.view(area.width, self.mask).cursor_column;
        // The row is inside the height of the area.
        let row = u16::try_from(row).unwrap_or(u16::MAX);
        Some(Position::new(area.x + column, area.y + row))
    }

    /// The label, the help, the field on a row of its own, and the error.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let mut lines = self.lines_above(width, theme);
        lines.extend(self.field_line(width, theme));
        if let Some(error) = &self.error {
            lines.extend(text_lines(error, theme.style(Role::Error), width));
        }
        lines
    }

    /// The field as a widget. In an area with too few rows, the label and the
    /// help give way.
    #[must_use]
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| self.lines_in(area.as_size(), theme))
    }

    /// The lines without those at the top that give way.
    fn lines_in(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let width = WidthLimit::Cells(size.width);
        let field_row = self.lines_above(width, theme).len();
        let mut lines = self.to_lines(width, theme);
        lines.drain(..num_hidden_lines(field_row, field_row, size.height).min(lines.len()));
        lines
    }

    fn submit(&mut self) -> TextFieldOutcome {
        let verdict = self.validator.map_or(Ok(()), |check| check(self.text()));
        self.error = verdict.err();
        if self.error.is_some() {
            TextFieldOutcome::Consumed
        } else {
            TextFieldOutcome::Submitted
        }
    }

    /// An error is about the text as it was.
    fn finish_edit(&mut self, outcome: LineOutcome) -> TextFieldOutcome {
        match outcome {
            LineOutcome::Ignored => TextFieldOutcome::Ignored,
            LineOutcome::Consumed => TextFieldOutcome::Consumed,
            LineOutcome::Edited => {
                self.error = None;
                TextFieldOutcome::Edited
            }
        }
    }

    /// The label and the help.
    fn lines_above(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let mut lines = text_lines(&self.label, theme.style(Role::Prompt), width);
        if let Some(help) = &self.help {
            lines.extend(text_lines(help, theme.style(Role::Muted), width));
        }
        lines
    }

    /// The text around the cursor, or the placeholder. `None` without a cell
    /// to draw in.
    fn field_line(&self, width: WidthLimit, theme: &Theme) -> Option<Line<'static>> {
        let placeholder = self
            .placeholder
            .as_deref()
            .filter(|_| self.text().is_empty());
        let style = theme.style(if placeholder.is_some() {
            Role::Faint
        } else {
            Role::Value
        });
        match (width, placeholder) {
            (WidthLimit::Cells(0), _) => None,
            (WidthLimit::Cells(width), Some(text)) => {
                let line = Line::from(Span::styled(text, style));
                Some(truncate_line(&line, usize::from(width)))
            }
            (WidthLimit::Cells(width), None) => {
                let view = self.editor.view(width, self.mask);
                Some(Line::from(Span::styled(view.text, style)))
            }
            (WidthLimit::Natural, Some(text)) => {
                Some(Line::from(Span::styled(text.to_owned(), style)))
            }
            (WidthLimit::Natural, None) => {
                Some(Line::from(Span::styled(self.natural_text(), style)))
            }
        }
    }

    fn natural_text(&self) -> String {
        let text = self.text();
        self.mask.map_or_else(
            || text.to_owned(),
            |mask| text.graphemes(true).map(|_| mask).collect(),
        )
    }
}

/// Counts, never the text. An error may quote it, so only that there is one.
impl Debug for TextFieldState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TextFieldState")
            .field("label", &self.label)
            .field("num_clusters", &count_clusters(self.text()))
            .field("is_masked", &self.mask.is_some())
            .field("has_error", &self.error.is_some())
            .finish_non_exhaustive()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 380 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a text field with a label and an error"
```

### Task 2: A message of several lines

**Files:**

- Create: `src/input/compose.rs`, `src/input/compose/rows.rs`,
  `src/input/compose/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `src/input/mod.rs`, `src/input/line.rs`, `src/input/line/keys.rs`, all
  in `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust

pub mod line;
```

with:

```rust

pub mod compose;
pub mod line;
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust

pub use line::{LineEditor, LineOutcome, LineSettings, LineView};
```

with:

```rust

pub use compose::{ComposeOutcome, ComposeSettings, ComposeState};
pub use line::{LineEditor, LineOutcome, LineSettings, LineView};
```

Create `crates/avandar-tui-widgets/src/input/compose/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};

use super::{ComposeOutcome, ComposeSettings, ComposeState};
use crate::style::corpus::LINES;
use crate::style::theme::{Palette, Theme};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(letter: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
}

fn draw(message: &ComposeState, width: u16, height: u16) -> Vec<String> {
    let lines = message.to_lines(Size::new(width, height), &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

/// The cell of the cursor in an area at the corner of the screen.
fn cursor_cell(message: &ComposeState, width: u16, height: u16) -> (u16, u16) {
    let position = message.cursor_position(Rect::new(0, 0, width, height));
    let Position { x, y } = position.expect("a cell for the cursor");
    (x, y)
}

#[test]
fn enter_submits_and_two_chords_add_a_line() {
    let mut message = ComposeState::new();
    let _ = message.handle_paste("tea");
    for key in [
        KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT),
        ctrl('j'),
        // What the Windows console makes of the byte of Ctrl+J.
        KeyEvent::new(KeyCode::Enter, KeyModifiers::CONTROL),
    ] {
        assert_eq!(message.handle_key(&key), ComposeOutcome::Edited);
    }
    assert_eq!(message.text(), "tea\n\n\n");
    let enter = press(KeyCode::Enter);
    assert_eq!(message.handle_key(&enter), ComposeOutcome::Submitted);
    let held = KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Repeat);
    assert_eq!(message.handle_key(&held), ComposeOutcome::Consumed);
    for key in [press(KeyCode::Esc), ctrl('c'), ctrl('d')] {
        assert_eq!(message.handle_key(&key), ComposeOutcome::Cancelled);
    }
    assert_eq!(message.into_text(), "tea\n\n\n");
}

#[test]
fn a_paste_keeps_its_line_breaks_and_its_tabs() {
    let mut message = ComposeState::new();
    let pasted = "a\r\nb\rc\td\u{1B}\u{7}";
    assert_eq!(message.handle_paste(pasted), ComposeOutcome::Edited);
    assert_eq!(message.text(), "a\nb\nc\td");
    assert_eq!(message.handle_paste("\u{1B}"), ComposeOutcome::Consumed);
}

#[test]
fn up_and_down_move_by_drawn_rows_and_keep_the_column() {
    let mut message = ComposeState::from_text("one two three\n\nfourteen");
    // Rows of 7 cells: `one two`, `three`, ``, `fourtee`, `n`.
    message.record_size(Size::new(8, 9));
    assert_eq!(
        draw(&message, 8, 5),
        ["one two", "three", "", "fourtee", "n"]
    );
    assert_eq!(cursor_cell(&message, 8, 9), (1, 4));
    let up = press(KeyCode::Up);
    let mut cells = Vec::new();
    for _ in 0..5 {
        assert_eq!(message.handle_key(&up), ComposeOutcome::Consumed);
        cells.push(cursor_cell(&message, 8, 9));
    }
    assert_eq!(cells, [(1, 3), (0, 2), (1, 1), (1, 0), (1, 0)]);
    // Another movement sets another column.
    let _ = message.handle_key(&press(KeyCode::End));
    assert_eq!(message.cursor(), "one two three".len());
    assert_eq!(message.scroll_by(9), 3);
    assert_eq!(cursor_cell(&message, 8, 9), (1, 4));
    assert_eq!(message.scroll_by(-1), -1);
    assert_eq!(cursor_cell(&message, 8, 9), (5, 3));
}

#[test]
fn a_cursor_after_a_full_row_has_a_cell() {
    let mut message = ComposeState::from_text("abcdefg");
    assert_eq!(draw(&message, 8, 2), ["abcdefg", ""]);
    assert_eq!(cursor_cell(&message, 8, 2), (7, 0));
    // A space is typed there. It is not drawn, and the word after it wraps.
    let _ = message.handle_paste(" ");
    assert_eq!(cursor_cell(&message, 8, 2), (7, 0));
    let _ = message.handle_paste("h");
    assert_eq!(draw(&message, 8, 2), ["abcdefg", "h"]);
    assert_eq!(cursor_cell(&message, 8, 2), (1, 1));
    // Up from beyond the end of a row that breaks inside a word.
    let mut message = ComposeState::from_text("abcdefghijk\nlonger row");
    message.record_size(Size::new(8, 9));
    message.scroll_to_start();
    let _ = message.scroll_by(2);
    let _ = message.handle_key(&press(KeyCode::End));
    assert_eq!(cursor_cell(&message, 8, 9), (3, 3));
    assert_eq!(message.scroll_by(-3), -3);
    assert_eq!(cursor_cell(&message, 8, 9), (3, 0));
}

#[test]
fn keys_stay_in_the_line_until_they_are_at_its_edge() {
    let mut message = ComposeState::from_text("one two\nthree");
    for (key, cursor) in [
        (press(KeyCode::Home), 8),
        (press(KeyCode::Home), 8),
        (press(KeyCode::Left), 7),
        (ctrl('a'), 0),
        (press(KeyCode::End), 7),
        (press(KeyCode::End), 7),
        (KeyEvent::new(KeyCode::Right, KeyModifiers::ALT), 8),
        (KeyEvent::new(KeyCode::Left, KeyModifiers::ALT), 7),
        (KeyEvent::new(KeyCode::Left, KeyModifiers::ALT), 4),
    ] {
        assert_eq!(message.handle_key(&key), ComposeOutcome::Consumed);
        assert_eq!(message.cursor(), cursor, "{key:?}");
    }
    let edits = [
        (ctrl('k'), "one \nthree"),
        (press(KeyCode::Delete), "one three"),
        (ctrl('w'), "three"),
    ];
    for (key, text) in edits {
        assert_eq!(message.handle_key(&key), ComposeOutcome::Edited);
        assert_eq!(message.text(), text);
    }
    assert_eq!(message.handle_key(&ctrl('u')), ComposeOutcome::Consumed);
    assert_eq!(message.handle_key(&ctrl('r')), ComposeOutcome::Ignored);
}

#[test]
fn a_joined_emoji_is_deleted_as_one() {
    let mut message = ComposeState::from_text(format!("ab {FAMILY}"));
    assert_eq!(draw(&message, 6, 1), ["ab \u{1F468}"]);
    assert_eq!(cursor_cell(&message, 6, 1), (5, 0));
    // One cell less: the emoji is on a row of its own.
    assert_eq!(draw(&message, 5, 2), ["ab", "\u{1F468}"]);
    assert_eq!(cursor_cell(&message, 5, 2), (2, 1));
    let backspace = press(KeyCode::Backspace);
    assert_eq!(message.handle_key(&backspace), ComposeOutcome::Edited);
    assert_eq!(message.text(), "ab ");

    // ATK-37: column 2 of the second line begins inside an original pair.
    let mut flags = ComposeState::from_text("ab\n\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x");
    flags.record_size(Size::new(5, 2));
    flags.scroll_to_start();
    let _ = flags.handle_key(&press(KeyCode::End));
    assert_eq!(flags.scroll_by(1), 1);
    assert_eq!(flags.cursor(), 3 + 15);
    assert_eq!(flags.handle_key(&backspace), ComposeOutcome::Edited);
    assert_eq!(flags.text(), "ab\n\u{1F1FA}\u{200B}x");
}

#[test]
fn the_message_grows_to_its_limit_and_then_scrolls() {
    let settings = ComposeSettings::default().with_max_rows(3);
    let mut message = ComposeState::new().with_settings(settings);
    assert_eq!(message.page_rows(), 10);
    assert_eq!((message.wanted_rows(9), message.wanted_rows(0)), (1, 1));
    let _ = message.handle_paste("1\n2\n3\n4\n5");
    assert_eq!(message.wanted_rows(9), 3);
    message.record_size(Size::new(9, 3));
    assert_eq!(draw(&message, 9, 3), ["3", "4", "5"]);
    let page_up = press(KeyCode::PageUp);
    assert_eq!(message.handle_key(&page_up), ComposeOutcome::Consumed);
    // The rows move as little as the cursor needs.
    assert_eq!(draw(&message, 9, 3), ["2", "3", "4"]);
    assert_eq!(cursor_cell(&message, 9, 3), (1, 0));
    message.scroll_to_end();
    assert_eq!(cursor_cell(&message, 9, 3), (1, 2));
}

#[test]
fn the_cursor_is_on_a_whole_character_wherever_it_goes() {
    for text in [LINES.join("\n"), LINES.concat(), String::new()] {
        for width in [0, 1, 2, 5, 12] {
            let mut message = ComposeState::from_text(text.clone());
            message.record_size(Size::new(width, 4));
            message.scroll_to_start();
            loop {
                let is_boundary = |offset| message.text().is_char_boundary(offset);
                assert!(is_boundary(message.cursor()));
                let area = Rect::new(2, 1, width, 4);
                if width > 0 {
                    let position = message.cursor_position(area).expect("a cell");
                    assert!(area.contains(position), "{position} is not in {area}");
                }
                if message.scroll_by(1) == 0 {
                    break;
                }
                message.record_size(Size::new(width, 4));
            }
            assert_eq!(message.text(), text);
        }
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `compose` ``.

- [ ] **Step 3: Write the message**

The message has the keys of the line editor, so the editor lends it its table and
its steps. A step works inside one line of the text, and from the edge of a line
it goes on in the next. Up and Down remember the column they started from until
another key moves the cursor.

The drawn rows come from `wrap_line_to_rows`, which knows the text of each cell.
The cursor may stand after the last cluster of a full row, and then it is shown
at the start of the next one.

In `crates/avandar-tui-widgets/src/input/line/keys.rs`, replace:

```rust
pub(super) enum Step {
```

with:

```rust
pub(in crate::input) enum Step {
```

In `crates/avandar-tui-widgets/src/input/line/keys.rs`, replace:

```rust
pub(super) enum LineCommand {
```

with:

```rust
pub(in crate::input) enum LineCommand {
```

In `crates/avandar-tui-widgets/src/input/line/keys.rs`, replace:

```rust
pub(super) fn command_for_key(key: &KeyEvent) -> Option<LineCommand> {
```

with:

```rust
pub(in crate::input) fn command_for_key(key: &KeyEvent) -> Option<LineCommand> {
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
mod keys;
```

with:

```rust
pub(super) mod keys;
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
                self.cursor = self.offset_after(step);
```

with:

```rust
                self.cursor = offset_after(&self.text, self.cursor, step);
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
        let target = self.offset_after(step);
```

with:

```rust
        let target = offset_after(&self.text, self.cursor, step);
```

In `crates/avandar-tui-widgets/src/input/line.rs`, delete:

```rust
    }

    fn offset_after(&self, step: Step) -> usize {
        match step {
            Step::ClusterBack => boundary_before(&self.text, self.cursor),
            Step::ClusterForward => boundary_after(&self.text, self.cursor),
            Step::WordBack => word_start_before(&self.text, self.cursor),
            Step::WordForward => word_start_after(&self.text, self.cursor),
            Step::Start => 0,
            Step::End => self.text.len(),
        }
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust

pub(super) fn count_clusters(text: &str) -> usize {
```

with:

```rust

/// Where `step` leads from `cursor` in one line of text.
pub(super) fn offset_after(text: &str, cursor: usize, step: Step) -> usize {
    match step {
        Step::ClusterBack => boundary_before(text, cursor),
        Step::ClusterForward => boundary_after(text, cursor),
        Step::WordBack => word_start_before(text, cursor),
        Step::WordForward => word_start_after(text, cursor),
        Step::Start => 0,
        Step::End => text.len(),
    }
}

pub(super) fn count_clusters(text: &str) -> usize {
```

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
fn boundary_at_or_after(text: &str, offset: usize) -> usize {
```

with:

```rust
pub(super) fn boundary_at_or_after(text: &str, offset: usize) -> usize {
```


Create `crates/avandar-tui-widgets/src/input/compose/rows.rs`:

```rust
//! The drawn rows of a message, and the way from the cursor to a cell and
//! back.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::style::wrap::{WrappedRow, wrap_line_to_rows};

/// One drawn row of a message.
pub struct ComposeRow {
    /// Where its line starts in the message.
    line_start: usize,
    row: WrappedRow,
    /// Whether its line goes on in the next row.
    is_continued: bool,
}

/// The rows of `text`, at least one. They leave a cell free at the end of
/// `width`, so that a cursor after a full row has a cell to stand in.
pub fn rows_from_text(text: &str, width: u16, style: Style) -> Vec<ComposeRow> {
    let room = width.saturating_sub(1).max(1);
    let mut line_start = 0;
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let wrapped = wrap_line_to_rows(&Line::from(Span::styled(line, style)), room);
        let num_rows = wrapped.len();
        rows.extend(
            wrapped
                .into_iter()
                .enumerate()
                .map(|(index, row)| ComposeRow {
                    line_start,
                    row,
                    is_continued: index + 1 < num_rows,
                }),
        );
        line_start += line.len() + 1;
    }
    rows
}

/// The row the cursor is drawn in.
pub fn find_cursor_row(rows: &[ComposeRow], cursor: usize) -> usize {
    let is_before = |row: &ComposeRow| row.is_continued && row.next_start() <= cursor;
    let first_of_line = rows.partition_point(|row| row.line_start <= cursor);
    let line_start = first_of_line
        .checked_sub(1)
        .map_or(0, |last| rows[last].line_start);
    let start = rows.partition_point(|row| row.line_start < line_start);
    start
        + rows[start..]
            .iter()
            .take_while(|row| is_before(row))
            .count()
}

impl ComposeRow {
    /// The row as it is drawn.
    pub fn into_line(self) -> Line<'static> {
        self.row.into_line()
    }

    /// Where the next row of the same line starts in the message.
    const fn next_start(&self) -> usize {
        self.line_start + self.row.next_start()
    }

    /// The column of the cursor in this row.
    pub fn column_of(&self, cursor: usize) -> u16 {
        self.row.column_of(cursor.saturating_sub(self.line_start))
    }

    /// The character drawn at `column`, or where the row ends. A row that
    /// goes on in the next one without a space between has no such place, so
    /// there it is the last character.
    pub fn offset_at(&self, column: u16) -> usize {
        let start = |column| self.line_start + self.row.source_at(column).start;
        let offset = start(column);
        if self.is_continued && offset >= self.next_start() {
            let width = self.row.column_of(usize::MAX);
            return start(width.saturating_sub(1));
        }
        offset
    }
}
```

Create `crates/avandar-tui-widgets/src/input/compose.rs`:

```rust
//! A short message of several lines.

mod rows;

use std::fmt::{self, Debug, Formatter};
use std::ops::Range;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::line::keys::{LineCommand, Step, command_for_key};
use super::line::{boundary_at_or_after, count_clusters, offset_after};
use super::text::CLOSING_KEYS;
use crate::command::keys::is_press;
use crate::command::motion::KeyChord;
use crate::draw::LinesWidget;
use crate::layout::scroll::first_row_to_show;
use crate::style::theme::{Role, Theme};
use rows::{ComposeRow, find_cursor_row, rows_from_text};

#[cfg(test)]
mod tests;

/// The rows a page has before the first draw.
const DEFAULT_PAGE_ROWS: u16 = 10;

/// A new line in every terminal, and in those that report Enter with Alt.
const NEW_LINE_KEYS: [KeyChord; 2] = [
    KeyChord::ctrl('j'),
    KeyChord::new(KeyCode::Enter, KeyModifiers::ALT),
];

/// A short message of several lines.
///
/// Enter submits. Ctrl+J adds a line in every terminal, and Alt+Enter where the
/// terminal reports it. A hint should name both.
///
/// ```
/// use avandar_tui_widgets::input::{ComposeOutcome, ComposeState};
/// use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
///
/// let mut message = ComposeState::from_text("Dear all");
/// let new_line = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL);
/// assert_eq!(message.handle_key(&new_line), ComposeOutcome::Edited);
/// assert_eq!(message.handle_paste("tea is\r\nready"), ComposeOutcome::Edited);
/// assert_eq!(message.text(), "Dear all\ntea is\nready");
/// ```
#[derive(Clone, Default)]
pub struct ComposeState {
    text: String,
    /// A byte offset on a grapheme boundary of `text`.
    cursor: usize,
    settings: ComposeSettings,
    /// The column Up and Down aim for, from the first of them on.
    goal_column: Option<u16>,
    /// The size of the last draw.
    size: Option<Size>,
    /// The first row on the screen.
    first_row: usize,
}

/// What a key or a paste did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeOutcome {
    /// Nothing the message has a use for.
    Ignored,
    /// The cursor moved, or could not move further.
    Consumed,
    /// The text changed.
    Edited,
    /// Enter. The message stays until the app takes it.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

/// How a message looks.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeSettings {
    /// Rows it grows to before it scrolls. Default: 12.
    pub max_rows: u16,
}

impl Default for ComposeSettings {
    fn default() -> Self {
        Self { max_rows: 12 }
    }
}

impl ComposeSettings {
    /// Rows it grows to before it scrolls.
    #[must_use]
    pub const fn with_max_rows(mut self, max_rows: u16) -> Self {
        self.max_rows = max_rows;
        self
    }
}

impl ComposeState {
    /// An empty message.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The cursor starts at the end. Line breaks and control characters are
    /// treated as in a paste.
    pub fn from_text(text: impl Into<String>) -> Self {
        let mut message = Self::new();
        message.set_text(text);
        message
    }

    /// The message with other settings.
    #[must_use]
    pub const fn with_settings(mut self, settings: ComposeSettings) -> Self {
        self.settings = settings;
        self
    }

    /// What was typed. Lines end in `\n`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// What was typed, when the message is done.
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }

    /// Replace the text and put the cursor at its end.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = clean_text(&text.into());
        self.move_to(self.text.len());
    }

    /// The cursor as a byte offset on a grapheme boundary.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> ComposeOutcome {
        if key.kind == KeyEventKind::Release {
            return ComposeOutcome::Ignored;
        }
        let is_one_of = |chords: &[KeyChord]| chords.iter().any(|chord| chord.matches(key));
        if is_one_of(&NEW_LINE_KEYS) {
            return self.insert("\n");
        }
        let answer = if is_one_of(&CLOSING_KEYS) {
            ComposeOutcome::Cancelled
        } else if is_one_of(&[KeyChord::plain(KeyCode::Enter)]) {
            ComposeOutcome::Submitted
        } else if let Some(rows) = self.rows_for_key(key) {
            self.scroll_by(rows);
            return ComposeOutcome::Consumed;
        } else {
            return self.edit(key);
        };
        // A held key moves and types, and gives no answer.
        if is_press(key) {
            answer
        } else {
            ComposeOutcome::Consumed
        }
    }

    /// Inserts pasted text with its line breaks. Tabs stay, and other control
    /// characters are left out.
    pub fn handle_paste(&mut self, text: &str) -> ComposeOutcome {
        self.insert(&clean_text(text))
    }

    /// Moves the cursor by drawn rows, and returns how many it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let drawn = self.rows_at(self.width(), Style::new());
        let start = find_cursor_row(&drawn, self.cursor);
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        let end = if rows < 0 {
            start.saturating_sub(distance)
        } else {
            start.saturating_add(distance).min(drawn.len() - 1)
        };
        if end == start {
            return 0;
        }
        let column = drawn[start].column_of(self.cursor);
        let goal = self.goal_column.unwrap_or(column);
        // The drawn character can begin inside a source grapheme.
        self.cursor = boundary_at_or_after(&self.text, drawn[end].offset_at(goal));
        self.goal_column = Some(goal);
        i32::try_from(end.abs_diff(start)).unwrap_or(i32::MAX) * rows.signum()
    }

    /// Moves the cursor before the first character.
    pub const fn scroll_to_start(&mut self) {
        self.move_to(0);
    }

    /// Moves the cursor after the last character.
    pub const fn scroll_to_end(&mut self) {
        self.move_to(self.text.len());
    }

    /// The rows of the last draw. Ten before it.
    #[must_use]
    pub fn page_rows(&self) -> u16 {
        self.size.map_or(DEFAULT_PAGE_ROWS, |size| size.height)
    }

    /// Rows to give it at this width, 1 to `max_rows`.
    #[must_use]
    pub fn wanted_rows(&self, width: u16) -> u16 {
        let num_rows = self.rows_at(width, Style::new()).len();
        let num_rows = u16::try_from(num_rows).unwrap_or(u16::MAX);
        num_rows.min(self.settings.max_rows.max(1))
    }

    /// The size of the message, for an app that draws without a frame. The
    /// widget calls it itself. Also records the width that Up and Down move in.
    pub fn record_size(&mut self, size: Size) {
        let rows = self.rows_at(size.width, Style::new());
        self.first_row = self.first_row_in(&rows, size.height);
        self.size = Some(size);
    }

    /// Where the terminal's cursor goes when the message is drawn in `area`.
    #[must_use]
    pub fn cursor_position(&self, area: Rect) -> Option<Position> {
        if area.is_empty() {
            return None;
        }
        let rows = self.rows_at(area.width, Style::new());
        let cursor_row = find_cursor_row(&rows, self.cursor);
        let row = cursor_row - self.first_row_in(&rows, area.height);
        // The row is inside the height of the area.
        let row = u16::try_from(row).unwrap_or(u16::MAX);
        let column = rows[cursor_row].column_of(self.cursor).min(area.width - 1);
        Some(Position::new(area.x + column, area.y + row))
    }

    /// The rows around the cursor.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let height = usize::from(size.height);
        let mut lines = Vec::new();
        if size.width > 0 {
            let rows = self.rows_at(size.width, theme.style(Role::Value));
            let first_row = self.first_row_in(&rows, size.height);
            let shown = rows.into_iter().skip(first_row).take(height);
            lines.extend(shown.map(ComposeRow::into_line));
        }
        lines.resize(height, Line::default());
        lines
    }

    /// The message as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            self.record_size(area.as_size());
            self.to_lines(area.as_size(), theme)
        })
    }

    /// Before the first draw no text is wrapped.
    fn width(&self) -> u16 {
        self.size.map_or(u16::MAX, |size| size.width)
    }

    fn rows_at(&self, width: u16, style: Style) -> Vec<ComposeRow> {
        rows_from_text(&self.text, width, style)
    }

    fn first_row_in(&self, rows: &[ComposeRow], height: u16) -> usize {
        let cursor_row = find_cursor_row(rows, self.cursor);
        first_row_to_show(self.first_row, cursor_row, height.into(), rows.len())
    }

    fn rows_for_key(&self, key: &KeyEvent) -> Option<i32> {
        let page = i32::from(self.page_rows().max(1));
        let movements = [
            (KeyCode::Up, -1),
            (KeyCode::Down, 1),
            (KeyCode::PageUp, -page),
            (KeyCode::PageDown, page),
        ];
        let is_for_key = |code| KeyChord::plain(code).matches(key);
        let mut found = movements.iter().filter(|(code, _)| is_for_key(*code));
        found.next().map(|(_, rows)| *rows)
    }

    /// The keys of the line editor.
    fn edit(&mut self, key: &KeyEvent) -> ComposeOutcome {
        match command_for_key(key) {
            Some(LineCommand::Insert(character)) => self.insert(character.encode_utf8(&mut [0; 4])),
            Some(LineCommand::Delete(step)) if !self.text.is_empty() => {
                let target = self.offset_after(step);
                self.delete(target.min(self.cursor)..target.max(self.cursor))
            }
            Some(LineCommand::Move(step)) => {
                self.move_to(self.offset_after(step));
                ComposeOutcome::Consumed
            }
            Some(LineCommand::Delete(_)) | None => ComposeOutcome::Ignored,
        }
    }

    /// Where `step` leads inside the line of the cursor. From the edge of the
    /// line, a step by a character or a word crosses the line break.
    fn offset_after(&self, step: Step) -> usize {
        let before = &self.text[..self.cursor];
        let start = before.rfind('\n').map_or(0, |offset| offset + 1);
        let after = &self.text[self.cursor..];
        let end = after
            .find('\n')
            .map_or(self.text.len(), |offset| self.cursor + offset);
        let offset = offset_after(&self.text[start..end], self.cursor - start, step);
        match step {
            Step::ClusterBack | Step::WordBack if self.cursor == start => start.saturating_sub(1),
            Step::ClusterForward | Step::WordForward if self.cursor == end => {
                self.text.len().min(end + 1)
            }
            _ => start + offset,
        }
    }

    fn insert(&mut self, addition: &str) -> ComposeOutcome {
        if addition.is_empty() {
            return ComposeOutcome::Consumed;
        }
        self.text.insert_str(self.cursor, addition);
        // What was typed may have joined the character after it.
        self.move_to(boundary_at_or_after(
            &self.text,
            self.cursor + addition.len(),
        ));
        ComposeOutcome::Edited
    }

    fn delete(&mut self, range: Range<usize>) -> ComposeOutcome {
        if range.is_empty() {
            return ComposeOutcome::Consumed;
        }
        self.text.replace_range(range.clone(), "");
        // What was on both sides may now be one cluster.
        self.move_to(boundary_at_or_after(&self.text, range.start));
        ComposeOutcome::Edited
    }

    const fn move_to(&mut self, cursor: usize) {
        self.cursor = cursor;
        self.goal_column = None;
    }
}

/// Counts and the cursor, never the text.
impl Debug for ComposeState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ComposeState")
            .field("num_lines", &self.text.split('\n').count())
            .field("num_clusters", &count_clusters(&self.text))
            .field("cursor", &self.cursor)
            .finish_non_exhaustive()
    }
}

/// `text` with `\n` for every line break, and without control characters but
/// tabs.
fn clean_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
        .collect()
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 388 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a message of several lines"
```

### Task 3: A confirmation

**Files:**

- Create: `src/input/confirm.rs`, `src/input/confirm/buttons.rs`,
  `src/input/confirm/view.rs`, `src/input/confirm/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `src/input/mod.rs`, `src/input/view.rs`, both in
  `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub mod compose;
```

with:

```rust
pub mod compose;
pub mod confirm;
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub use compose::{ComposeOutcome, ComposeSettings, ComposeState};
```

with:

```rust
pub use compose::{ComposeOutcome, ComposeSettings, ComposeState};
pub use confirm::{ConfirmButton, ConfirmOutcome, ConfirmState};
```

Create `crates/avandar-tui-widgets/src/input/confirm/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;

use super::{ConfirmButton, ConfirmOutcome, ConfirmState};
use crate::style::theme::{Palette, Role, Theme};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn letter(character: char) -> KeyEvent {
    press(KeyCode::Char(character))
}

fn draw<A: Clone>(dialog: &ConfirmState<A>, width: u16, height: u16) -> Vec<String> {
    let lines = dialog.to_lines(Size::new(width, height), &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

/// A dialog whose answers are not in the order of its buttons.
fn create_dialog(num_buttons: usize) -> ConfirmState<char> {
    let mut buttons = [
        ConfirmButton::new("Copy", 'z').with_key('c'),
        ConfirmButton::new("Print", 'a').with_key('p'),
        ConfirmButton::new("Send", 'm'),
        ConfirmButton::new("Nothing", 'b').with_key('n'),
    ]
    .into_iter();
    let first = buttons.next().expect("a first button");
    let dialog = ConfirmState::new("What to do?", first);
    buttons
        .take(num_buttons - 1)
        .fold(dialog, ConfirmState::with_button)
}

/// The label in brackets, with the column it starts in.
fn find_focus(dialog: &ConfirmState<char>) -> (usize, String) {
    let row = &draw(dialog, 60, 2)[1];
    let start = row.find('[').expect("a focused button");
    let end = row.find(']').expect("the end of the button");
    (start, row[start + 1..end].to_owned())
}

#[test]
fn the_safe_answer_has_the_focus() {
    let enter = press(KeyCode::Enter);
    let mut harmless = ConfirmState::yes_no("Save the page?", false);
    assert_eq!(harmless.focused_button(), 0);
    assert_eq!(harmless.handle_key(&enter), ConfirmOutcome::Answered(true));
    let mut dangerous = ConfirmState::yes_no("Delete the page?", true);
    assert_eq!(dangerous.focused_answer(), &false);
    assert_eq!(
        dangerous.handle_key(&enter),
        ConfirmOutcome::Answered(false)
    );
    for (key, answer) in [('y', true), ('Y', true), ('n', false)] {
        let answered = ConfirmOutcome::Answered(answer);
        assert_eq!(dangerous.handle_key(&letter(key)), answered);
    }
}

#[test]
fn the_arrows_go_to_the_next_button_as_drawn() {
    let labels = ["Copy", "Print", "Send", "Nothing"];
    for num_buttons in 2..=4 {
        for (right, left) in [
            (press(KeyCode::Right), press(KeyCode::Left)),
            (letter('l'), letter('h')),
            (press(KeyCode::Tab), press(KeyCode::BackTab)),
        ] {
            let mut dialog = create_dialog(num_buttons);
            let mut places = vec![find_focus(&dialog)];
            for _ in 1..num_buttons {
                assert_eq!(dialog.handle_key(&right), ConfirmOutcome::Consumed);
                places.push(find_focus(&dialog));
            }
            assert!(places.is_sorted_by(|one, other| one.0 < other.0));
            assert!(
                places
                    .iter()
                    .map(|place| &place.1)
                    .eq(&labels[..num_buttons])
            );
            // Past the last one is the first, and the way back is the same.
            assert_eq!(dialog.handle_key(&right), ConfirmOutcome::Consumed);
            assert_eq!(find_focus(&dialog), places[0]);
            for place in places.iter().rev() {
                assert_eq!(dialog.handle_key(&left), ConfirmOutcome::Consumed);
                assert_eq!(&find_focus(&dialog), place);
            }
        }
    }
}

#[test]
fn a_key_of_a_button_comes_before_the_arrows() {
    let mut dialog = ConfirmState::new("Hold?", ConfirmButton::new("Hold", 1).with_key('h'))
        .with_button(ConfirmButton::new("Let go", 2));
    assert_eq!(dialog.handle_key(&letter('h')), ConfirmOutcome::Answered(1));
    let ctrl_h = KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL);
    assert_eq!(dialog.handle_key(&ctrl_h), ConfirmOutcome::Ignored);
    assert_eq!(dialog.handle_key(&letter('x')), ConfirmOutcome::Ignored);
}

#[test]
fn a_held_key_gives_no_answer() {
    let mut dialog = create_dialog(2);
    let held = |code| KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Repeat);
    for code in [KeyCode::Enter, KeyCode::Char('c'), KeyCode::Esc] {
        assert_eq!(dialog.handle_key(&held(code)), ConfirmOutcome::Consumed);
    }
    let release =
        KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Release);
    assert_eq!(dialog.handle_key(&release), ConfirmOutcome::Ignored);
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for key in [press(KeyCode::Esc), ctrl_c] {
        assert_eq!(dialog.handle_key(&key), ConfirmOutcome::Cancelled);
    }
}

#[test]
fn the_target_is_cut_in_the_middle() {
    let dialog = ConfirmState::yes_no("Delete it?", true)
        .with_target("notes/archive/june.md")
        .with_body(vec![Line::from("It has two pages.")]);
    assert_eq!(dialog.wanted_size(Size::new(80, 24)), Size::new(21, 4));
    assert_eq!(
        draw(&dialog, 21, 5),
        [
            "Delete it?",
            "notes/archive/june.md",
            "It has two pages.",
            " Yes  [No]",
            ""
        ]
    );
    let narrow = [
        "Delete it?",
        "notes…ne.md",
        "It has two",
        "pages.",
        " Yes  [No]",
    ];
    assert_eq!(draw(&dialog, 11, 5), narrow);
    assert_eq!(dialog.wanted_size(Size::new(11, 24)), Size::new(11, 5));
    // The buttons stay when there is no room for the text.
    assert_eq!(draw(&dialog, 11, 2), ["Delete it?", " Yes  [No]"]);
    assert_eq!(draw(&dialog, 11, 1), [" Yes  [No]"]);
}

#[test]
fn buttons_without_room_go_on_in_the_next_row() {
    let mut dialog = create_dialog(4);
    assert_eq!(
        draw(&dialog, 14, 4),
        ["What to do?", "[Copy]  Print ", " Send ", " Nothing "]
    );
    assert_eq!(draw(&dialog, 14, 2), ["What to do?", "[Copy]  Print "]);
    assert!(dialog.focus_button(3) && !dialog.focus_button(4));
    assert_eq!(draw(&dialog, 14, 2), ["What to do?", "[Nothing]"]);
    assert_eq!(draw(&dialog, 5, 1), ["[Not…"]);
    assert_eq!(draw(&dialog, 0, 2), ["", ""]);
}

#[test]
fn the_focus_is_in_the_role_for_what_is_selected() {
    let theme = Theme::from_palette(Palette::Dark);
    let dialog = ConfirmState::yes_no("Save?", false);
    let lines = dialog.to_lines(Size::new(20, 2), &theme);
    let selected = theme.selected_over(theme.style(Role::Value));
    assert_eq!(lines[1].spans[0].style, selected);
    assert_eq!(lines[1].spans[0].content, "[Yes]");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `confirm` ``.

- [ ] **Step 3: Write the confirmation**

The first button is part of `new`, so there is always one with the focus. The
brackets around it are there without color too.


In `crates/avandar-tui-widgets/src/input/view.rs`, replace:

```rust

use crate::style::width::WidthLimit;
```

with:

```rust

use crate::draw::count_cells;
use crate::style::width::WidthLimit;
```

In `crates/avandar-tui-widgets/src/input/view.rs`, replace:

```rust

/// The rows a widget draws in `area`, without the spaces at their ends.
```

with:

```rust

/// The cells the widest of `lines` takes.
pub fn widest(lines: &[Line<'_>]) -> u16 {
    let widths = lines.iter().map(|line| count_cells(&line.spans));
    u16::try_from(widths.max().unwrap_or(0)).unwrap_or(u16::MAX)
}

/// The number of `lines`, for a size.
pub fn count_rows(lines: &[Line<'_>]) -> u16 {
    u16::try_from(lines.len()).unwrap_or(u16::MAX)
}

/// The rows a widget draws in `area`, without the spaces at their ends.
```

Create `crates/avandar-tui-widgets/src/input/confirm/buttons.rs`:

```rust
//! Where the buttons of a confirmation are.

use crate::style::width::{cell_width, text_to_portable};

/// The cells between two buttons.
const GAP: usize = 1;
/// The cells of the brackets, or of the spaces in their place.
const BRACKETS: usize = 2;

/// Where a button is, in the rows of the buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonPlace {
    pub row: usize,
    pub column: usize,
    pub width: usize,
}

/// The place of each button: from the left, and in the next row when there is
/// no room beside the one before.
pub fn place_buttons<'a>(
    labels: impl Iterator<Item = &'a str>,
    max_width: usize,
) -> Vec<ButtonPlace> {
    let mut row = 0;
    let mut next_column = 0;
    labels
        .map(|label| {
            let width = (cell_width(&text_to_portable(label)) + BRACKETS).min(max_width);
            if next_column > 0 && next_column + width > max_width {
                row += 1;
                next_column = 0;
            }
            let column = next_column;
            next_column += width + GAP;
            ButtonPlace { row, column, width }
        })
        .collect()
}
```

Create `crates/avandar-tui-widgets/src/input/confirm/view.rs`:

```rust
//! The rows of a confirmation.

use ratatui::layout::Size;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::ConfirmState;
use super::buttons::{ButtonPlace, place_buttons};
use crate::draw::push_text;
use crate::input::view::{count_rows, text_lines, widest};
use crate::layout::scroll::first_row_to_show;
use crate::style::fit::truncate_to_width;
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::{WidthLimit, cell_width, text_to_portable};
use crate::style::wrap::wrap_line;

/// Counting rows takes no color.
const NO_COLOR: Theme = Theme::from_palette(Palette::NoColor);

/// How a dialog shares its height.
struct ConfirmLayout {
    places: Vec<ButtonPlace>,
    num_text_rows: usize,
    first_button_row: usize,
    num_button_rows: usize,
}

/// Exactly `size.height` lines, none wider than `size.width`.
pub fn to_lines<A>(state: &ConfirmState<A>, size: Size, theme: &Theme) -> Vec<Line<'static>> {
    let mut lines = text_rows(state, size.width, theme);
    let layout = split_rows(state, lines.len(), size);
    lines.truncate(layout.num_text_rows);
    let shown = layout.first_button_row..layout.first_button_row + layout.num_button_rows;
    lines.extend(shown.map(|row| button_line(state, &layout.places, row, theme)));
    lines.resize(usize::from(size.height), Line::default());
    lines
}

/// The size of the text and the buttons, as wide as they are in one row each.
pub fn wanted_size<A>(state: &ConfirmState<A>, available: Size) -> Size {
    let natural = [
        text_lines(&state.question, Style::new(), WidthLimit::Natural),
        text_lines(target_text(state), Style::new(), WidthLimit::Natural),
        state.body.clone(),
    ];
    let widest_text = widest(&natural.concat());
    let places = place_buttons(labels(state), usize::MAX);
    let last = places.last().map_or(0, |place| place.column + place.width);
    let width = u16::try_from(last).unwrap_or(u16::MAX).max(widest_text);
    let width = width.min(available.width);
    let num_text_rows = count_rows(&text_rows(state, width, &NO_COLOR));
    let num_button_rows = place_buttons(labels(state), usize::from(width))
        .last()
        .map_or(0, |place| place.row + 1);
    let num_button_rows = u16::try_from(num_button_rows).unwrap_or(u16::MAX);
    let height = num_text_rows.saturating_add(num_button_rows);
    Size::new(width, height.min(available.height))
}

/// The row of the focused button comes first, then one row of text, then the
/// other buttons, then the rest of the text.
fn split_rows<A>(state: &ConfirmState<A>, num_text_rows: usize, size: Size) -> ConfirmLayout {
    let places = place_buttons(labels(state), usize::from(size.width));
    let num_rows = places.last().map_or(0, |place| place.row + 1);
    let height = usize::from(size.height);
    let num_free = if num_text_rows > 0 && height > 1 {
        height - 1
    } else {
        height
    };
    let num_button_rows = num_rows.min(num_free);
    let focused_row = places[state.focus].row;
    ConfirmLayout {
        num_text_rows: num_text_rows.min(height - num_button_rows),
        first_button_row: first_row_to_show(0, focused_row, num_button_rows, num_rows),
        num_button_rows,
        places,
    }
}

/// The question, the target and the body.
fn text_rows<A>(state: &ConfirmState<A>, width: u16, theme: &Theme) -> Vec<Line<'static>> {
    let limit = WidthLimit::Cells(width);
    let mut lines = text_lines(&state.question, theme.style(Role::Prompt), limit);
    if width > 0 && state.target.is_some() {
        let target = elide_middle(target_text(state), usize::from(width));
        lines.push(Line::from(Span::styled(target, theme.style(Role::Value))));
    }
    lines.extend(state.body.iter().flat_map(|line| wrap_line(line, width)));
    lines
}

/// The buttons of one row. The focused one is in brackets, so that color is
/// not needed to tell.
fn button_line<A>(
    state: &ConfirmState<A>,
    places: &[ButtonPlace],
    row: usize,
    theme: &Theme,
) -> Line<'static> {
    let mut spans = Vec::new();
    let mut end = 0;
    for (button, place) in places.iter().enumerate() {
        if place.row != row {
            continue;
        }
        push_text(&mut spans, &" ".repeat(place.column - end), Style::new());
        let label = &state.buttons[button].label;
        let value = theme.style(Role::Value);
        let (text, style) = if button == state.focus {
            (format!("[{label}]"), theme.selected_over(value))
        } else {
            (format!(" {label} "), value)
        };
        push_text(&mut spans, &truncate_to_width(&text, place.width), style);
        end = place.column + place.width;
    }
    Line::from(spans)
}

fn labels<A>(state: &ConfirmState<A>) -> impl Iterator<Item = &str> {
    state.buttons.iter().map(|button| button.label.as_str())
}

fn target_text<A>(state: &ConfirmState<A>) -> &str {
    state.target.as_deref().unwrap_or_default()
}

/// `text` with `…` in its middle when it is wider than `width`: its start says
/// what it is, and its end often tells it from others.
fn elide_middle(text: &str, width: usize) -> String {
    let text = text_to_portable(text);
    if cell_width(&text) <= width {
        return text.into_owned();
    }
    let room = width.saturating_sub(1);
    let start = take_within(text.graphemes(true), room.div_ceil(2));
    let mut end = take_within(text.graphemes(true).rev(), room / 2);
    end.reverse();
    format!("{}…{}", start.concat(), end.concat())
}

/// The first of `clusters` that take no more than `width` cells together.
fn take_within<'a>(clusters: impl Iterator<Item = &'a str>, width: usize) -> Vec<&'a str> {
    let mut used = 0;
    clusters
        .take_while(|cluster| {
            used += cell_width(cluster);
            used <= width
        })
        .collect()
}
```

Create `crates/avandar-tui-widgets/src/input/confirm.rs`:

```rust
//! A question with its answers side by side.

mod buttons;
mod view;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::command::keys::is_press;
use crate::command::motion::KeyChord;
use crate::draw::LinesWidget;
use crate::style::theme::Theme;

#[cfg(test)]
mod tests;

const LEFT_KEYS: [KeyChord; 3] = [
    KeyChord::plain(KeyCode::Left),
    KeyChord::character('h'),
    KeyChord::plain(KeyCode::BackTab),
];
const RIGHT_KEYS: [KeyChord; 3] = [
    KeyChord::plain(KeyCode::Right),
    KeyChord::character('l'),
    KeyChord::plain(KeyCode::Tab),
];
const CLOSING_KEYS: [KeyChord; 2] = [KeyChord::plain(KeyCode::Esc), KeyChord::ctrl('c')];

/// One answer of a confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmButton<A> {
    /// What the button says.
    pub label: String,
    /// What [`ConfirmOutcome::Answered`] returns.
    pub answer: A,
    /// Answers at once, in either case.
    pub key: Option<char>,
}

impl<A> ConfirmButton<A> {
    /// A button without a key of its own.
    pub fn new(label: impl Into<String>, answer: A) -> Self {
        Self {
            label: label.into(),
            answer,
            key: None,
        }
    }

    /// The button with a key that answers at once.
    #[must_use]
    pub const fn with_key(mut self, key: char) -> Self {
        self.key = Some(key);
        self
    }
}

/// A question with its answers side by side.
///
/// What the answer applies to belongs to the dialog, as its target. So the
/// answer cannot apply to something that was selected later.
///
/// ```
/// use avandar_tui_widgets::input::{ConfirmOutcome, ConfirmState};
/// use crossterm::event::{KeyCode, KeyEvent};
///
/// let mut dialog = ConfirmState::yes_no("Delete this page?", true).with_target("notes/june.md");
/// // The safe answer has the focus.
/// let enter = KeyEvent::from(KeyCode::Enter);
/// assert_eq!(dialog.handle_key(&enter), ConfirmOutcome::Answered(false));
/// let y = KeyEvent::from(KeyCode::Char('y'));
/// assert_eq!(dialog.handle_key(&y), ConfirmOutcome::Answered(true));
/// ```
#[derive(Debug, Clone)]
pub struct ConfirmState<A> {
    question: String,
    target: Option<String>,
    body: Vec<Line<'static>>,
    /// Never empty.
    buttons: Vec<ConfirmButton<A>>,
    /// A position in `buttons`.
    focus: usize,
}

/// What a key did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmOutcome<A> {
    /// Nothing the dialog has a use for.
    Ignored,
    /// The dialog took it. It may need drawing again.
    Consumed,
    /// Enter, or the key of a button.
    Answered(A),
    /// Esc or Ctrl+C. Not the same as answering no.
    Cancelled,
}

impl ConfirmState<bool> {
    /// `Yes` on `y` and `No` on `n`. The safe answer has the focus: `No` when
    /// `is_destructive`, otherwise `Yes`.
    pub fn yes_no(question: impl Into<String>, is_destructive: bool) -> Self {
        Self::new(question, ConfirmButton::new("Yes", true).with_key('y'))
            .with_button(ConfirmButton::new("No", false).with_key('n'))
            .with_focus(usize::from(is_destructive))
    }
}

impl<A: Clone> ConfirmState<A> {
    /// The first button has the focus.
    pub fn new(question: impl Into<String>, first_button: ConfirmButton<A>) -> Self {
        Self {
            question: question.into(),
            target: None,
            body: Vec::new(),
            buttons: vec![first_button],
            focus: 0,
        }
    }

    /// The dialog with one more button at the right.
    #[must_use]
    pub fn with_button(mut self, button: ConfirmButton<A>) -> Self {
        self.buttons.push(button);
        self
    }

    /// The button that has the focus first. Without such a button nothing
    /// changes, so this comes after the buttons.
    #[must_use]
    pub const fn with_focus(mut self, button: usize) -> Self {
        self.focus_button(button);
        self
    }

    /// Lines under the question.
    #[must_use]
    pub fn with_body(mut self, body: Vec<Line<'static>>) -> Self {
        self.body = body;
        self
    }

    /// What the answer applies to, on a line of its own, cut in the middle.
    #[must_use]
    pub fn with_target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    /// The button with the focus, counted from the left.
    #[must_use]
    pub const fn focused_button(&self) -> usize {
        self.focus
    }

    /// The answer of the focused button, for a click that answers.
    #[must_use]
    pub fn focused_answer(&self) -> &A {
        &self.buttons[self.focus].answer
    }

    /// Gives a button the focus. `false` when there is no such button.
    pub const fn focus_button(&mut self, button: usize) -> bool {
        let is_there = button < self.buttons.len();
        if is_there {
            self.focus = button;
        }
        is_there
    }

    /// Reads one key: the keys of the buttons, then the arrows, Tab, `h` and
    /// `l`, then Enter.
    pub fn handle_key(&mut self, key: &KeyEvent) -> ConfirmOutcome<A> {
        if key.kind == KeyEventKind::Release {
            return ConfirmOutcome::Ignored;
        }
        let is_one_of = |chords: &[KeyChord]| chords.iter().any(|chord| chord.matches(key));
        let answer = if let Some(button) = self.button_for_key(key) {
            ConfirmOutcome::Answered(self.buttons[button].answer.clone())
        } else if is_one_of(&LEFT_KEYS) {
            let last = self.buttons.len() - 1;
            self.focus = self.focus.checked_sub(1).unwrap_or(last);
            return ConfirmOutcome::Consumed;
        } else if is_one_of(&RIGHT_KEYS) {
            self.focus = (self.focus + 1) % self.buttons.len();
            return ConfirmOutcome::Consumed;
        } else if is_one_of(&[KeyChord::plain(KeyCode::Enter)]) {
            ConfirmOutcome::Answered(self.focused_answer().clone())
        } else if is_one_of(&CLOSING_KEYS) {
            ConfirmOutcome::Cancelled
        } else {
            return ConfirmOutcome::Ignored;
        };
        // A held key moves the focus, and gives no answer.
        if is_press(key) {
            answer
        } else {
            ConfirmOutcome::Consumed
        }
    }

    /// The size that shows everything, no larger than `available`.
    #[must_use]
    pub fn wanted_size(&self, available: Size) -> Size {
        view::wanted_size(self, available)
    }

    /// The question, the target and the body, and the buttons below them. The
    /// buttons go on in another row when there is no room beside each other.
    ///
    /// The row of the focused button is always there. The text gives way first,
    /// from its end.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        view::to_lines(self, size, theme)
    }

    /// The dialog as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| self.to_lines(area.as_size(), theme))
    }

    fn button_for_key(&self, key: &KeyEvent) -> Option<usize> {
        let KeyCode::Char(typed) = key.code else {
            return None;
        };
        if !key.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
            return None;
        }
        let is_typed = |wanted: char| wanted.to_lowercase().eq(typed.to_lowercase());
        self.buttons
            .iter()
            .position(|button| button.key.is_some_and(is_typed))
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 395 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a confirmation"
```

### Task 4: A choice below a text

**Files:**

- Create: `src/input/choice.rs`, `src/input/choice/view.rs`,
  `src/input/choice/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `src/input/mod.rs`, `src/input/view.rs`, `src/pick/mod.rs`, all in
  `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust

pub mod compose;
```

with:

```rust

pub mod choice;
pub mod compose;
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust

pub use compose::{ComposeOutcome, ComposeSettings, ComposeState};
```

with:

```rust

pub use choice::{ChoiceOutcome, ChoiceState};
pub use compose::{ComposeOutcome, ComposeSettings, ComposeState};
```

Create `crates/avandar-tui-widgets/src/input/choice/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;

use super::{ChoiceOutcome, ChoiceState};
use crate::command::motion::Motion;
use crate::style::theme::{Palette, Theme};

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn create_dialog(num_body_lines: usize) -> ChoiceState<char> {
    let choices = [("Send", 's'), ("Keep", 'k'), ("Drop", 'd')];
    let choices = choices.map(|(label, answer)| (label.to_owned(), answer));
    let mut dialog = ChoiceState::new("New pages", choices.to_vec());
    let to_line = |number| Line::from(format!("page {number}"));
    dialog.replace_body((1..=num_body_lines).map(to_line).collect());
    dialog
}

fn draw(dialog: &ChoiceState<char>, width: u16, height: u16) -> Vec<String> {
    let lines = dialog.to_lines(Size::new(width, height), &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn every_arrow_moves_between_the_choices_and_wraps() {
    let mut dialog = create_dialog(0);
    let forward = [KeyCode::Down, KeyCode::Right, KeyCode::Tab];
    let back = [KeyCode::Up, KeyCode::Left, KeyCode::BackTab];
    for (code, choice) in forward.into_iter().zip([1, 2, 0]) {
        assert_eq!(dialog.handle_key(&press(code)), ChoiceOutcome::Consumed);
        assert_eq!(dialog.highlighted_choice(), Some(choice));
    }
    for (code, choice) in back.into_iter().zip([2, 1, 0]) {
        assert_eq!(dialog.handle_key(&press(code)), ChoiceOutcome::Consumed);
        assert_eq!(dialog.highlighted_choice(), Some(choice));
    }
}

#[test]
fn enter_answers_once_and_esc_does_not_answer() {
    let mut dialog = create_dialog(3);
    assert!(dialog.highlight_choice(2) && !dialog.highlight_choice(3));
    let enter = press(KeyCode::Enter);
    assert_eq!(dialog.handle_key(&enter), ChoiceOutcome::Answered('d'));
    for code in [KeyCode::Enter, KeyCode::Esc] {
        let held = KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Repeat);
        assert_eq!(dialog.handle_key(&held), ChoiceOutcome::Consumed);
    }
    let release = KeyEvent::new_with_kind(KeyCode::Tab, KeyModifiers::NONE, KeyEventKind::Release);
    assert_eq!(dialog.handle_key(&release), ChoiceOutcome::Ignored);
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for key in [press(KeyCode::Esc), ctrl_c, press(KeyCode::Backspace)] {
        assert_eq!(dialog.handle_key(&key), ChoiceOutcome::Cancelled);
    }
    assert_eq!(dialog.apply(Motion::Numbered(1)), ChoiceOutcome::Consumed);
    assert_eq!(dialog.highlighted_choice(), Some(0));
    assert_eq!(dialog.apply(Motion::WordBack(1)), ChoiceOutcome::Ignored);
}

#[test]
fn a_page_moves_the_body_by_five_rows_and_no_choice() {
    let mut dialog = create_dialog(30);
    dialog.record_size(Size::new(20, 9));
    assert_eq!(dialog.page_rows(), 5);
    let page_down = press(KeyCode::PageDown);
    assert_eq!(dialog.handle_key(&page_down), ChoiceOutcome::Consumed);
    assert_eq!(draw(&dialog, 20, 9)[1], "page 6");
    assert_eq!(dialog.highlighted_choice(), Some(0));
    assert_eq!(dialog.scroll_by(-9), -5);
    dialog.scroll_to_end();
    assert_eq!(draw(&dialog, 20, 9)[5], "page 30");
    assert_eq!(dialog.scroll_by(1), 0);
    dialog.scroll_to_start();
    assert_eq!(draw(&dialog, 20, 9)[1], "page 1");
}

#[test]
fn the_choices_follow_a_short_body() {
    let settings = ChoiceState::<char>::default_settings().with_hint("Enter chooses");
    let dialog = create_dialog(2).with_settings(settings);
    let rows = [
        "New pages",
        "page 1",
        "page 2",
        "› Send       ",
        "  Keep",
        "  Drop",
        "Enter chooses",
    ];
    assert_eq!(draw(&dialog, 13, 7), rows);
    assert_eq!(dialog.wanted_size(Size::new(80, 24)), Size::new(13, 7));
    assert_eq!(dialog.wanted_size(Size::new(5, 3)), Size::new(5, 3));
    let mut padded = rows.map(str::to_owned).to_vec();
    padded.extend([String::new(), String::new()]);
    assert_eq!(draw(&dialog, 13, 9), padded);
}

#[test]
fn in_a_small_window_the_highlighted_choice_comes_first() {
    let mut dialog = create_dialog(9);
    assert!(dialog.highlight_choice(1));
    let band = "› Keep   ";
    assert_eq!(draw(&dialog, 9, 1), [band]);
    assert_eq!(draw(&dialog, 9, 2), ["New pages", band]);
    assert_eq!(draw(&dialog, 9, 3), ["New pages", "page 1", band]);
    let rows = ["New pages", "page 1", "  Send", band];
    assert_eq!(draw(&dialog, 9, 4), rows);
    assert_eq!(draw(&dialog, 0, 2), ["", ""]);
}

#[test]
fn another_body_and_other_choices_start_from_the_top() {
    let mut dialog = create_dialog(9);
    dialog.record_size(Size::new(9, 6));
    dialog.scroll_to_end();
    assert!(dialog.highlight_choice(2));
    dialog.replace_body(vec![Line::from("sent")]);
    dialog.replace_choices(vec![("Close".to_owned(), 'c')]);
    let rows = ["New pages", "sent", "› Close  ", "", "", ""];
    assert_eq!(draw(&dialog, 9, 6), rows);
    dialog.replace_choices(Vec::new());
    assert_eq!(dialog.highlighted_choice(), None);
    assert_eq!(
        dialog.handle_key(&press(KeyCode::Enter)),
        ChoiceOutcome::Consumed
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `choice` ``.

- [ ] **Step 3: Write the dialog**

The choices are a list like those of `pick`, so they use its core. The text above
them is a `HelpState`, which keeps its place when the width changes.

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
mod core;
```

with:

```rust
pub(crate) mod core;
```

In `crates/avandar-tui-widgets/src/pick/mod.rs`, replace:

```rust
mod view;
```

with:

```rust
pub(crate) mod view;
```


In `crates/avandar-tui-widgets/src/input/view.rs`, replace:

```rust

use ratatui::style::Style;
```

with:

```rust

use ratatui::layout::Size;
use ratatui::style::Style;
```

In `crates/avandar-tui-widgets/src/input/view.rs`, replace:

```rust

use crate::draw::count_cells;
```

with:

```rust

use crate::command::shortcuts::HelpState;
use crate::draw::count_cells;
```

In `crates/avandar-tui-widgets/src/input/view.rs`, replace:

```rust

/// The rows a widget draws in `area`, without the spaces at their ends.
```

with:

```rust

/// The size `body` takes in `width` cells at most, without a panel around it.
pub fn measure_body(body: &HelpState, width: u16) -> Size {
    // Its own measure has room for a border.
    let border = 2;
    let wanted = body.wanted_size(Size::new(width.saturating_add(border), u16::MAX));
    Size::new(
        wanted.width.saturating_sub(border),
        wanted.height.saturating_sub(border),
    )
}

/// The rows a widget draws in `area`, without the spaces at their ends.
```

Create `crates/avandar-tui-widgets/src/input/choice/view.rs`:

```rust
//! The rows of a choice dialog.

use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};

use super::ChoiceState;
use crate::command::row::row_start_spans;
use crate::input::view::{measure_body, widest};
use crate::pick::core::split_height;
use crate::pick::view::{finish_row, last_row, stack_lines};
use crate::style::theme::{Palette, Role, Theme};

/// How a dialog shares its height.
pub struct ChoiceLayout {
    num_title_rows: u16,
    pub num_body_rows: u16,
    pub num_list_rows: u16,
    has_hint: bool,
}

impl ChoiceLayout {
    /// The rows of the choices when the dialog is drawn in `area`.
    pub const fn list_area(&self, area: Rect) -> Rect {
        Rect {
            y: area.y + self.num_title_rows + self.num_body_rows,
            height: self.num_list_rows,
            ..area
        }
    }
}

/// One choice first, then the title, a row of the body, the hint, the other
/// choices, and the rest of the body.
pub fn split_rows<A>(state: &ChoiceState<A>, size: Size) -> ChoiceLayout {
    let num_wanted = measure_body(&state.body, size.width).height;
    let has_wanted_hint = state.list.settings.hint.is_some();
    let ([has_title, has_body, has_hint], num_free) =
        split_height(size.height, [true, num_wanted > 0, has_wanted_hint]);
    let num_choices = u16::try_from(state.choices.len()).unwrap_or(u16::MAX);
    let num_list_rows = num_choices.min(num_free);
    let num_left = num_free - num_list_rows;
    ChoiceLayout {
        num_title_rows: u16::from(has_title),
        num_body_rows: num_wanted.min(u16::from(has_body) + num_left),
        num_list_rows,
        has_hint,
    }
}

/// Exactly `size.height` lines, none wider than `size.width`.
pub fn to_lines<A: Clone>(state: &ChoiceState<A>, size: Size, theme: &Theme) -> Vec<Line<'static>> {
    let layout = split_rows(state, size);
    let mut above = Vec::new();
    if layout.num_title_rows > 0 {
        above.push(title_line(state, theme));
    }
    let body_size = Size::new(size.width, layout.num_body_rows);
    above.extend(state.body.to_lines(body_size, theme));
    let shown = state.list.lines_shown(layout.num_list_rows);
    let rows = shown.filter(|choice| *choice < state.choices.len());
    let list = rows
        .map(|choice| {
            let is_highlighted = state.highlighted_choice() == Some(choice);
            let line = choice_line(state, choice, is_highlighted, theme);
            finish_row(line, is_highlighted, size.width, theme)
        })
        .collect();
    let hint = last_row(None, state.list.settings.hint.as_deref(), theme);
    let hint = hint.filter(|_| layout.has_hint);
    stack_lines(above, list, layout.num_list_rows, hint, size)
}

/// The size of everything with the body in as few rows as it can have.
pub fn wanted_size<A: Clone>(state: &ChoiceState<A>, available: Size) -> Size {
    let theme = Theme::from_palette(Palette::NoColor);
    let mut lines = vec![title_line(state, &theme)];
    lines.extend((0..state.choices.len()).map(|choice| choice_line(state, choice, false, &theme)));
    lines.extend(last_row(None, state.list.settings.hint.as_deref(), &theme));
    let body = measure_body(&state.body, available.width);
    let width = widest(&lines).max(body.width);
    let num_rows = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    Size::new(
        width.min(available.width),
        num_rows.saturating_add(body.height).min(available.height),
    )
}

fn title_line<A>(state: &ChoiceState<A>, theme: &Theme) -> Line<'static> {
    let style = theme.style(Role::Heading);
    Line::from(Span::styled(state.title.clone(), style))
}

/// `{marker}{label}`, with a number if the settings say so.
fn choice_line<A>(
    state: &ChoiceState<A>,
    choice: usize,
    is_highlighted: bool,
    theme: &Theme,
) -> Line<'static> {
    let settings = &state.list.settings;
    let num_choices = state.choices.len();
    let mut spans = row_start_spans(settings, choice, num_choices, is_highlighted, theme);
    spans.push(Span::styled(
        state.choices[choice].0.clone(),
        theme.style(Role::Value),
    ));
    Line::from(spans)
}
```

Create `crates/avandar-tui-widgets/src/input/choice.rs`:

```rust
//! A body that scrolls above a list of choices.

mod view;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::command::keys::is_press;
use crate::command::motion::{KeyChord, ListSettings, Motion, MotionTable};
use crate::command::shortcuts::HelpState;
use crate::draw::LinesWidget;
use crate::pick::core::{ListCore, ListKey, single_rows};
use crate::style::theme::Theme;

#[cfg(test)]
mod tests;

/// How far Page Up and Page Down move the body.
const BODY_STEP: i32 = 5;

const CLOSING_KEYS: [KeyChord; 2] = [KeyChord::plain(KeyCode::Esc), KeyChord::ctrl('c')];

/// Keys that move between the choices, whatever the table says about them.
const CHOICE_KEYS: [(KeyChord, Motion); 4] = [
    (KeyChord::plain(KeyCode::Left), Motion::Up(1)),
    (KeyChord::plain(KeyCode::BackTab), Motion::Up(1)),
    (KeyChord::plain(KeyCode::Right), Motion::Down(1)),
    (KeyChord::plain(KeyCode::Tab), Motion::Down(1)),
];

/// A body that scrolls above a list of choices.
///
/// ```
/// use avandar_tui_widgets::input::{ChoiceOutcome, ChoiceState};
/// use crossterm::event::{KeyCode, KeyEvent};
///
/// let choices = vec![("Send now".to_owned(), true), ("Later".to_owned(), false)];
/// let mut dialog = ChoiceState::new("Two pages are new", choices);
/// dialog.replace_body(vec!["june.md".into(), "july.md".into()]);
/// let _ = dialog.handle_key(&KeyEvent::from(KeyCode::Tab));
/// let outcome = dialog.handle_key(&KeyEvent::from(KeyCode::Enter));
/// assert_eq!(outcome, ChoiceOutcome::Answered(false));
/// ```
#[derive(Debug, Clone)]
pub struct ChoiceState<A> {
    title: String,
    body: HelpState,
    choices: Vec<(String, A)>,
    list: ListCore,
}

/// What a key or a motion did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceOutcome<A> {
    /// Nothing the dialog has a use for.
    Ignored,
    /// The dialog took it. It may need drawing again.
    Consumed,
    /// Enter on a choice.
    Answered(A),
    /// Esc or Ctrl+C.
    Cancelled,
}

impl<A: Clone> ChoiceState<A> {
    /// The first choice is highlighted, and there is no body.
    pub fn new(title: impl Into<String>, choices: Vec<(String, A)>) -> Self {
        let rows = single_rows(choices.len());
        Self {
            title: title.into(),
            body: HelpState::from_lines(Vec::new()),
            choices,
            list: ListCore::new(Self::default_settings(), rows),
        }
    }

    /// One-handed keys, the marker `› `, and wrapping.
    #[must_use]
    pub fn default_settings() -> ListSettings {
        ListSettings::new(MotionTable::one_handed()).with_wrapping(true)
    }

    /// The dialog with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: ListSettings) -> Self {
        self.list.settings = settings;
        self
    }

    /// Another body, shown from its start.
    pub fn replace_body(&mut self, body: Vec<Line<'static>>) {
        self.body = HelpState::from_lines(body);
    }

    /// Other choices, for a dialog that moves on while it is open. The first
    /// one is highlighted.
    pub fn replace_choices(&mut self, choices: Vec<(String, A)>) {
        self.list.restart_with(single_rows(choices.len()));
        self.choices = choices;
    }

    /// `None` when there is no choice.
    #[must_use]
    pub const fn highlighted_choice(&self) -> Option<usize> {
        self.list.position()
    }

    /// Highlights a choice. `false` when there is no such choice.
    pub const fn highlight_choice(&mut self, choice: usize) -> bool {
        self.list.set_position(choice)
    }

    /// Reads one key. Left, Right, Tab and `BackTab` move between the choices.
    /// The other keys are those of the settings.
    pub fn handle_key(&mut self, key: &KeyEvent) -> ChoiceOutcome<A> {
        if key.kind == KeyEventKind::Release {
            return ChoiceOutcome::Ignored;
        }
        let is_key = |(chord, _): &&(KeyChord, Motion)| chord.matches(key);
        if let Some((_, motion)) = CHOICE_KEYS.iter().find(is_key) {
            return self.apply(*motion);
        }
        if CLOSING_KEYS.iter().any(|chord| chord.matches(key)) {
            return if is_press(key) {
                ChoiceOutcome::Cancelled
            } else {
                ChoiceOutcome::Consumed
            };
        }
        match self.list.read_key(key) {
            ListKey::Motion(motion) => self.apply(motion),
            ListKey::Held => ChoiceOutcome::Consumed,
            ListKey::Released | ListKey::Unbound => ChoiceOutcome::Ignored,
        }
    }

    /// Moves between the choices, or takes one. A page moves the body, by five
    /// rows.
    pub fn apply(&mut self, motion: Motion) -> ChoiceOutcome<A> {
        match motion {
            Motion::PageUp(times) => {
                self.scroll_by(-BODY_STEP * i32::from(times));
            }
            Motion::PageDown(times) => {
                self.scroll_by(BODY_STEP * i32::from(times));
            }
            Motion::Numbered(number) => {
                if let Some(choice) = usize::from(number).checked_sub(1) {
                    self.highlight_choice(choice);
                }
            }
            Motion::Open => {
                let answer = self
                    .highlighted_choice()
                    .map(|choice| &self.choices[choice].1);
                return answer.map_or(ChoiceOutcome::Consumed, |answer| {
                    ChoiceOutcome::Answered(answer.clone())
                });
            }
            Motion::Back => return ChoiceOutcome::Cancelled,
            _ if self.list.apply(motion) => {}
            _ => return ChoiceOutcome::Ignored,
        }
        ChoiceOutcome::Consumed
    }

    /// Scrolls the body, stopping at its ends. Returns how far it moved. The
    /// highlighted choice stays.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.body.scroll_by(rows)
    }

    /// Shows the start of the body.
    pub fn scroll_to_start(&mut self) {
        self.body.scroll_to_start();
    }

    /// Shows the end of the body.
    pub fn scroll_to_end(&mut self) {
        self.body.scroll_to_end();
    }

    /// Rows of the body at the last draw. Ten before it.
    #[must_use]
    pub fn page_rows(&self) -> u16 {
        self.body.page_rows()
    }

    /// The size that shows everything, no larger than `available`.
    #[must_use]
    pub fn wanted_size(&self, available: Size) -> Size {
        view::wanted_size(self, available)
    }

    /// The size of the dialog, for an app that draws without a frame. The
    /// widget calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let layout = view::split_rows(self, size);
        self.body
            .record_size(Size::new(size.width, layout.num_body_rows));
        self.list.record_height(layout.num_list_rows);
    }

    /// The title, the body, the choices and the hint. The highlighted choice
    /// comes first when there is no room for all, then the title, then a row of
    /// the body.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        view::to_lines(self, size, theme)
    }

    /// The dialog as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            self.record_size(area.as_size());
            let list_area = view::split_rows(self, area.as_size()).list_area(area);
            self.list.record_draw(list_area, |choice| choice);
            self.to_lines(area.as_size(), theme)
        })
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 401 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a choice dialog with a text to read"
```

### Task 5: A question, on a screen or without one

**Files:**

- Create: `src/input/question.rs`, `src/input/question/words.rs`,
  `src/input/question/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/input/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub mod line;
```

with:

```rust
pub mod line;
pub mod question;
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub use line::{LineEditor, LineOutcome, LineSettings, LineView};
```

with:

```rust
pub use line::{LineEditor, LineOutcome, LineSettings, LineView};
pub use question::{Question, QuestionAnswer, QuestionChoice, QuestionReply, QuestionWords};
```

Create `crates/avandar-tui-widgets/src/input/question/tests.rs`:

```rust
use super::{Question, QuestionAnswer, QuestionChoice, QuestionReply, QuestionWords};
use crate::style::theme::{Palette, Theme};
use crate::style::width::WidthLimit;

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn create_choices() -> Vec<QuestionChoice> {
    let to_choice = |(value, hint): (&str, Option<&str>)| QuestionChoice {
        value: value.to_owned(),
        hint: hint.map(str::to_owned),
    };
    let choices = [
        ("s", Some("Small")),
        ("l", Some("Large")),
        ("4", None),
        ("xl", None),
    ];
    choices.map(to_choice).to_vec()
}

fn draw(question: &Question, width: WidthLimit) -> Vec<String> {
    let lines = question.to_lines(width, &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

/// The rows of the prompt with what each answers, and the highlighted one.
fn describe_select(question: &Question) -> (Vec<(String, QuestionAnswer)>, usize) {
    let select = question.to_select(&QuestionWords::default());
    let rows = select.rows.into_iter().map(|row| {
        let detail = row
            .detail
            .map_or_else(String::new, |detail| format!(": {detail}"));
        (format!("{}{detail}", row.label), row.value)
    });
    (rows.collect(), question.default_row())
}

fn value(text: &str) -> QuestionAnswer {
    QuestionAnswer::Value(text.to_owned())
}

fn row(label: &str, answer: QuestionAnswer) -> (String, QuestionAnswer) {
    (label.to_owned(), answer)
}

#[test]
fn a_question_with_choices_has_a_row_for_each() {
    let question = Question::new("size", "Which size?").with_choices(create_choices());
    let choices = [
        row("Small (s)", value("s")),
        row("Large (l)", value("l")),
        row("4", value("4")),
        row("xl", value("xl")),
    ];
    assert_eq!(describe_select(&question), (choices.to_vec(), 0));
    let with_default = question.clone().with_default("4");
    assert_eq!(describe_select(&with_default), (choices.to_vec(), 2));

    let skippable = question.clone().with_skipping(true);
    let mut rows = vec![row("Skip", QuestionAnswer::Skipped)];
    rows.extend(choices.clone());
    assert_eq!(describe_select(&skippable), (rows, 0));

    let mut rows = vec![row("Keep current value: 38", value("38"))];
    rows.extend(choices);
    rows.push(row("Clear value", QuestionAnswer::Cleared));
    let other_default = question.with_default("38").with_skipping(true);
    assert_eq!(describe_select(&other_default), (rows, 0));
}

#[test]
fn a_question_without_choices_asks_for_text() {
    let question = Question::new("name", "Name?").with_help("Of the page.");
    let text_row = row("Enter text", QuestionAnswer::TextWanted);
    assert_eq!(describe_select(&question), (vec![text_row.clone()], 0));
    let with_default = question.clone().with_default("june");
    let keep = row("Keep current value: june", value("june"));
    assert_eq!(describe_select(&with_default), (vec![keep, text_row], 0));
    let select = question.to_select(&QuestionWords::default());
    assert_eq!(select.header, "Name? Of the page.");
}

#[test]
fn a_typed_line_is_a_value_a_number_or_nothing() {
    let question = Question::new("size", "Which size?").with_choices(create_choices());
    let accepted = |value: &str| QuestionReply::Accepted(value.to_owned());
    for (typed, reply) in [
        ("l\n", accepted("l")),
        (" 2 ", accepted("l")),
        // A value comes before a number.
        ("4", accepted("4")),
        ("3", accepted("4")),
        ("0", QuestionReply::Unknown),
        ("5", QuestionReply::Unknown),
        ("L", QuestionReply::Unknown),
        ("\r\n", QuestionReply::Blank),
    ] {
        assert_eq!(question.read_reply(typed), reply, "{typed:?}");
    }
    let with_default = question.with_default("m");
    assert_eq!(with_default.read_reply("  "), accepted("m"));
    let open = Question::new("name", "Name?");
    assert_eq!(open.read_reply(" two words\n"), accepted("two words"));
}

#[test]
fn a_prompt_read_line_by_line_has_numbers_and_the_default() {
    let question = Question::new("size", "Which size?")
        .with_help("It cannot be changed later.")
        .with_choices(create_choices())
        .with_default("s");
    assert_eq!(
        draw(&question, WidthLimit::Natural),
        [
            "Which size? [s]",
            "It cannot be changed later.",
            "1. Small (s)",
            "2. Large (l)",
            "3. 4",
            "4. xl"
        ]
    );
    let narrow = draw(&question, WidthLimit::Cells(12));
    assert_eq!(narrow[..2], ["Which size?", "[s]"]);
    assert_eq!(draw(&question, WidthLimit::Cells(0)), [""; 0]);
}

#[test]
fn the_field_shows_the_default_while_it_is_empty() {
    let question = Question::new("name", "Name?")
        .with_help("Of the page.")
        .with_default("june");
    let field = question.to_text_field();
    assert_eq!(field.text(), "");
    let lines = field.to_lines(WidthLimit::Natural, &PLAIN);
    let rows: Vec<String> = lines.iter().map(ToString::to_string).collect();
    assert_eq!(rows, ["Name?", "Of the page.", "june"]);
}

#[test]
fn a_program_that_cannot_ask_says_what_to_pass() {
    let question = Question::new("volume", "How much?");
    assert_eq!(
        question.no_terminal_message(),
        "no volume (stdin is not a terminal, so I cannot ask)"
    );
    assert_eq!(
        question.with_flag("--volume").no_terminal_message(),
        "no volume: pass --volume (stdin is not a terminal, so I cannot ask)"
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `question` ``.

- [ ] **Step 3: Write the question**

A typed line that is a value and also the number of another choice means the
value.


Create `crates/avandar-tui-widgets/src/input/question/words.rs`:

```rust
//! The words of the rows a question adds to its choices.

/// The rows [`Question::to_select`](super::Question::to_select) adds around
/// the choices.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionWords {
    /// Default: `Skip`.
    pub skip: String,
    /// Default: `Keep current value`.
    pub keep: String,
    /// Default: `Enter text`.
    pub enter_text: String,
    /// Default: `Clear value`.
    pub clear: String,
}

impl Default for QuestionWords {
    fn default() -> Self {
        Self {
            skip: "Skip".to_owned(),
            keep: "Keep current value".to_owned(),
            enter_text: "Enter text".to_owned(),
            clear: "Clear value".to_owned(),
        }
    }
}

impl QuestionWords {
    /// Going on without a value.
    #[must_use]
    pub fn with_skip(mut self, skip: impl Into<String>) -> Self {
        self.skip = skip.into();
        self
    }

    /// Leaving the value as it is.
    #[must_use]
    pub fn with_keep(mut self, keep: impl Into<String>) -> Self {
        self.keep = keep.into();
        self
    }

    /// Typing the answer.
    #[must_use]
    pub fn with_enter_text(mut self, enter_text: impl Into<String>) -> Self {
        self.enter_text = enter_text.into();
        self
    }

    /// Taking the value away.
    #[must_use]
    pub fn with_clear(mut self, clear: impl Into<String>) -> Self {
        self.clear = clear.into();
        self
    }
}
```

Create `crates/avandar-tui-widgets/src/input/question.rs`:

```rust
//! What a program needs to know, however it can ask.

mod words;

use std::fmt::{self, Debug, Formatter};

use ratatui::text::{Line, Span};

use super::line::count_clusters;
use super::text::TextFieldState;
use super::view::text_lines;
use crate::draw::push_text;
use crate::pick::select::{Select, SelectRow};
use crate::style::theme::{Role, Theme};
use crate::style::width::WidthLimit;
use crate::style::wrap::wrap_line;

pub use words::QuestionWords;

#[cfg(test)]
mod tests;

/// One of the answers a question has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionChoice {
    /// What the app gets.
    pub value: String,
    /// What the value means. Shown first, with the value in parentheses.
    pub hint: Option<String>,
}

/// Something a program needs to know, however it can ask: a list, a field, a
/// line read from a stream, or a message for someone who is not there.
///
/// ```
/// use avandar_tui_widgets::input::{Question, QuestionReply};
///
/// let question = Question::new("volume", "How much?")
///     .with_flag("--volume")
///     .with_default("30");
/// assert!(question.read_reply("45") == QuestionReply::Accepted("45".to_owned()));
/// assert!(question.read_reply("\n") == QuestionReply::Accepted("30".to_owned()));
/// assert_eq!(
///     question.no_terminal_message(),
///     "no volume: pass --volume (stdin is not a terminal, so I cannot ask)",
/// );
/// ```
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct Question {
    /// What is missing, as it follows the word `no`: `volume`.
    pub subject: String,
    /// What to show when asking: `How much?`
    pub label: String,
    /// More about it, muted.
    pub help: Option<String>,
    /// The flag that answers it without asking, as it is typed: `--volume`.
    pub flag: Option<String>,
    /// The answers there are. None of them means any text.
    pub choices: Vec<QuestionChoice>,
    /// The answer when nothing is typed.
    pub default: Option<String>,
    /// Whether the program can do without an answer.
    pub is_skippable: bool,
}

/// What a row of [`Question::to_select`] answers.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum QuestionAnswer {
    /// This value.
    Value(String),
    /// Ask for text next, since no row holds the answer.
    TextWanted,
    /// Go on without a value.
    Skipped,
    /// Take away the value there is.
    Cleared,
}

/// What typed text means as an answer.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum QuestionReply {
    /// This value.
    Accepted(String),
    /// Nothing was typed, and there is no default.
    Blank,
    /// Not one of the choices.
    Unknown,
}

impl Question {
    /// No help, no flag, no choices and no default, and it must be answered.
    pub fn new(subject: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            label: label.into(),
            help: None,
            flag: None,
            choices: Vec::new(),
            default: None,
            is_skippable: false,
        }
    }

    /// More about it, muted.
    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// The flag that answers it without asking, as it is typed.
    #[must_use]
    pub fn with_flag(mut self, flag: impl Into<String>) -> Self {
        self.flag = Some(flag.into());
        self
    }

    /// The answers there are.
    #[must_use]
    pub fn with_choices(mut self, choices: Vec<QuestionChoice>) -> Self {
        self.choices = choices;
        self
    }

    /// The answer when nothing is typed.
    #[must_use]
    pub fn with_default(mut self, default: impl Into<String>) -> Self {
        self.default = Some(default.into());
        self
    }

    /// Whether the program can do without an answer.
    #[must_use]
    pub const fn with_skipping(mut self, is_skippable: bool) -> Self {
        self.is_skippable = is_skippable;
        self
    }

    /// The numbered prompt for it, with the help after the label.
    ///
    /// Its rows are, each if it makes sense: skip, keep the current value, the
    /// choices, enter text, clear.
    #[must_use]
    pub fn to_select(&self, words: &QuestionWords) -> Select<QuestionAnswer> {
        let mut rows = Vec::new();
        if self.is_skippable && self.default.is_none() {
            rows.push(SelectRow::new(QuestionAnswer::Skipped, &words.skip));
        }
        if let Some(value) = self.default_beside_choices() {
            let answer = QuestionAnswer::Value(value.to_owned());
            rows.push(SelectRow::new(answer, &words.keep).with_detail(value));
        }
        rows.extend(self.choices.iter().map(|choice| {
            let answer = QuestionAnswer::Value(choice.value.clone());
            SelectRow::new(answer, choice_label(choice))
        }));
        if self.choices.is_empty() {
            rows.push(SelectRow::new(
                QuestionAnswer::TextWanted,
                &words.enter_text,
            ));
        }
        if self.is_skippable && self.default.is_some() {
            rows.push(SelectRow::new(QuestionAnswer::Cleared, &words.clear));
        }
        let header = self.help.as_ref().map_or_else(
            || self.label.clone(),
            |help| format!("{} {help}", self.label),
        );
        Select::new(header, rows)
    }

    /// The row of `to_select` to highlight first: the one with the default, or
    /// the first.
    #[must_use]
    pub fn default_row(&self) -> usize {
        // A default among the choices has no row of its own above them.
        self.default_choice().unwrap_or(0)
    }

    /// The text field for it. The default shows while the field is empty, since
    /// that is what [`read_reply`](Self::read_reply) makes of an empty one.
    #[must_use]
    pub fn to_text_field(&self) -> TextFieldState {
        let mut field = TextFieldState::new(&self.label);
        if let Some(help) = &self.help {
            field = field.with_help(help);
        }
        if let Some(default) = &self.default {
            field = field.with_placeholder(default);
        }
        field
    }

    /// Reads a typed line: a choice's value or number, any text when there
    /// are no choices, the default when it is blank. Spaces and line breaks
    /// around it are left out.
    #[must_use]
    pub fn read_reply(&self, typed: &str) -> QuestionReply {
        let typed = typed.trim();
        if typed.is_empty() {
            let default = self.default.clone();
            return default.map_or(QuestionReply::Blank, QuestionReply::Accepted);
        }
        if self.choices.is_empty() {
            return QuestionReply::Accepted(typed.to_owned());
        }
        let by_value = self.choices.iter().find(|choice| choice.value == typed);
        let choice = by_value.or_else(|| {
            let number: usize = typed.parse().ok()?;
            self.choices.get(number.checked_sub(1)?)
        });
        choice.map_or(QuestionReply::Unknown, |choice| {
            QuestionReply::Accepted(choice.value.clone())
        })
    }

    /// Label, help and numbered choices, for a prompt read line by line. The
    /// default is in brackets after the label.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let mut label = vec![Span::styled(self.label.clone(), theme.style(Role::Prompt))];
        if let Some(default) = &self.default {
            push_text(&mut label, " [", theme.style(Role::Muted));
            push_text(&mut label, default, theme.style(Role::Value));
            push_text(&mut label, "]", theme.style(Role::Muted));
        }
        let num_digits = self.choices.len().to_string().len();
        let choices = self.choices.iter().enumerate().map(|(index, choice)| {
            let number = format!("{:>num_digits$}. ", index + 1);
            Line::from(vec![
                Span::styled(number, theme.style(Role::Muted)),
                Span::styled(choice_label(choice), theme.style(Role::Value)),
            ])
        });
        let to_rows = |line: Line<'static>| match width {
            WidthLimit::Natural => vec![line],
            WidthLimit::Cells(width) => wrap_line(&line, width),
        };
        let mut lines = to_rows(Line::from(label));
        if let Some(help) = &self.help {
            lines.extend(text_lines(help, theme.style(Role::Muted), width));
        }
        lines.extend(choices.flat_map(to_rows));
        lines
    }

    /// For a program that cannot ask. With a flag: `no volume: pass --volume
    /// (stdin is not a terminal, so I cannot ask)`.
    #[must_use]
    pub fn no_terminal_message(&self) -> String {
        let flag = self.flag.as_ref();
        let advice = flag.map_or_else(String::new, |flag| format!(": pass {flag}"));
        format!(
            "no {}{advice} (stdin is not a terminal, so I cannot ask)",
            self.subject
        )
    }

    /// The position of the default among the choices.
    fn default_choice(&self) -> Option<usize> {
        let default = self.default.as_ref()?;
        let mut choices = self.choices.iter();
        choices.position(|choice| choice.value == *default)
    }

    /// A default that is not one of the choices.
    fn default_beside_choices(&self) -> Option<&str> {
        let default = self.default.as_deref();
        default.filter(|_| self.default_choice().is_none())
    }
}

/// What it means and the value in parentheses, or the value alone.
fn choice_label(choice: &QuestionChoice) -> String {
    choice.hint.as_ref().map_or_else(
        || choice.value.clone(),
        |hint| format!("{hint} ({})", choice.value),
    )
}

/// Never the default or a choice: either may be an answer given before.
impl Debug for Question {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Question")
            .field("subject", &self.subject)
            .field("flag", &self.flag)
            .field("num_choices", &self.choices.len())
            .field("has_default", &self.default.is_some())
            .finish_non_exhaustive()
    }
}

/// How much text there is, never the text.
impl Debug for QuestionAnswer {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(value) => write_count(formatter, "Value", value),
            Self::TextWanted => formatter.write_str("TextWanted"),
            Self::Skipped => formatter.write_str("Skipped"),
            Self::Cleared => formatter.write_str("Cleared"),
        }
    }
}

/// How much text there is, never the text.
impl Debug for QuestionReply {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Accepted(value) => write_count(formatter, "Accepted", value),
            Self::Blank => formatter.write_str("Blank"),
            Self::Unknown => formatter.write_str("Unknown"),
        }
    }
}

fn write_count(formatter: &mut Formatter<'_>, name: &str, value: &str) -> fmt::Result {
    formatter
        .debug_struct(name)
        .field("num_clusters", &count_clusters(value))
        .finish()
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 407 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a question a script can answer too"
```

### Task 6: Dials

**Files:**

- Create: `src/input/dial.rs`, `src/input/dial/wheel.rs`,
  `src/input/dial/view.rs`, `src/input/dial/tests.rs`,
  `src/input/dial/wheel/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/input/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub mod confirm;
```

with:

```rust
pub mod confirm;
pub mod dial;
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub use confirm::{ConfirmButton, ConfirmOutcome, ConfirmState};
```

with:

```rust
pub use confirm::{ConfirmButton, ConfirmOutcome, ConfirmState};
pub use dial::{DialLandmark, DialOutcome, DialState, Wheel};
```

Create `crates/avandar-tui-widgets/src/input/dial/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use super::{DialLandmark, DialOutcome, DialState, Wheel};
use crate::input::view::draw_rows;
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::WidthLimit;

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn numbers(range: std::ops::Range<u8>) -> Wheel {
    Wheel::new(range.map(|number| number.to_string()).collect())
}

/// A month, its days, and a year that stops at both ends.
fn create_dial() -> DialState {
    let years = numbers(24..27).with_ends();
    let wheels = vec![numbers(1..13), numbers(1..32).with_leap(7), years];
    DialState::new("Which day?", wheels)
}

fn draw(dial: &DialState, width: WidthLimit) -> Vec<String> {
    let lines = dial.to_lines(width, &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

fn labels(dial: &DialState) -> Vec<&str> {
    dial.wheels().iter().map(Wheel::label).collect()
}

#[test]
fn a_step_and_a_leap_have_keys_for_either_hand() {
    let shift = |code| KeyEvent::new(code, KeyModifiers::SHIFT);
    let forward = [
        (press(KeyCode::Down), "2"),
        (press(KeyCode::Char('j')), "3"),
        (press(KeyCode::Char('s')), "4"),
        (shift(KeyCode::Down), "11"),
        (press(KeyCode::Char('J')), "18"),
        (shift(KeyCode::Char('S')), "25"),
        (press(KeyCode::PageDown), "1"),
    ];
    let back = [
        (press(KeyCode::Up), "31"),
        (press(KeyCode::Char('k')), "30"),
        (press(KeyCode::Char('w')), "29"),
        (shift(KeyCode::Up), "22"),
        (press(KeyCode::Char('K')), "15"),
        (shift(KeyCode::Char('W')), "8"),
        (press(KeyCode::PageUp), "1"),
    ];
    let mut dial = create_dial().with_column(1);
    for (key, label) in forward.into_iter().chain(back) {
        assert_eq!(dial.handle_key(&key), DialOutcome::Turned { column: 1 });
        assert_eq!(labels(&dial), ["1", label, "24"], "{key:?}");
    }
}

#[test]
fn left_of_the_first_column_is_for_the_form() {
    let mut dial = create_dial();
    let left = [KeyCode::Left, KeyCode::Char('h'), KeyCode::Char('a')];
    let right = [KeyCode::Right, KeyCode::Char('l'), KeyCode::Char('d')];
    for (left, right) in left.into_iter().zip(right) {
        let (left, right) = (press(left), press(right));
        assert_eq!(dial.handle_key(&left), DialOutcome::Ignored);
        for column in 1..3 {
            assert_eq!(dial.handle_key(&right), DialOutcome::Consumed);
            assert_eq!(dial.column(), column);
        }
        assert_eq!(dial.handle_key(&right), DialOutcome::Ignored);
        // The year is at its first end.
        let up = press(KeyCode::Up);
        assert_eq!(dial.handle_key(&up), DialOutcome::Consumed);
        for _ in 0..2 {
            assert_eq!(dial.handle_key(&left), DialOutcome::Consumed);
        }
    }
}

#[test]
fn a_held_key_turns_and_does_not_answer() {
    let mut dial = create_dial().with_switch();
    let held = |code| KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Repeat);
    let turned = DialOutcome::Turned { column: 0 };
    assert_eq!(dial.handle_key(&held(KeyCode::Down)), turned);
    for (code, outcome) in [
        (KeyCode::Enter, DialOutcome::Submitted),
        (KeyCode::Esc, DialOutcome::Cancelled),
        (KeyCode::Tab, DialOutcome::Switched),
        (KeyCode::BackTab, DialOutcome::Switched),
    ] {
        assert_eq!(dial.handle_key(&held(code)), DialOutcome::Consumed);
        assert_eq!(dial.handle_key(&press(code)), outcome);
        let release = KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Release);
        assert_eq!(dial.handle_key(&release), DialOutcome::Ignored);
    }
    for letter in ['c', 'd'] {
        let key = KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
        assert_eq!(dial.handle_key(&key), DialOutcome::Cancelled);
    }
    // Neither a landmark nor another form.
    let mut plain = create_dial();
    for code in [KeyCode::Tab, KeyCode::Char('n'), KeyCode::Char('x')] {
        assert_eq!(plain.handle_key(&press(code)), DialOutcome::Ignored);
    }
}

#[test]
fn the_values_have_two_neighbors_and_the_focus_a_rule() {
    let landmark = DialLandmark {
        label: "today".to_owned(),
        positions: vec![11, 30, 1],
    };
    let mut dial = create_dial()
        .with_column(1)
        .with_trailing("(new)")
        .with_landmark(landmark)
        .with_hints(vec!["Enter sets it".to_owned()]);
    let rows = [
        "Which day?",
        "11  30    ",
        "12  31    ",
        " 1   1  24  (new)",
        " 2   2  25",
        " 3   3  26",
        "    ──",
        "Enter sets it",
    ];
    assert_eq!(draw(&dial, WidthLimit::Natural), rows);
    let n = press(KeyCode::Char('n'));
    assert_eq!(dial.handle_key(&n), DialOutcome::Jumped);
    assert_eq!(labels(&dial), ["12", "31", "25"]);
    let drawn = draw(&dial, WidthLimit::Cells(24));
    assert_eq!(drawn[3], "12  31  25  (new)  today");
    // One step back in every column shows it one row down.
    for wheel in dial.wheels_mut() {
        assert!(wheel.turn(-1));
    }
    assert_eq!(draw(&dial, WidthLimit::Cells(24))[4], "12  31  25  today");
}

#[test]
fn the_value_is_bold_and_the_others_fade() {
    let theme = Theme::from_palette(Palette::Dark);
    let dial = DialState::new("How many?", vec![numbers(1..9)]);
    let lines = dial.to_lines(WidthLimit::Cells(9), &theme);
    let styles: Vec<_> = lines[1..6].iter().map(|line| line.spans[0].style).collect();
    let value = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let [muted, faint] = [Role::Muted, Role::Faint].map(|role| theme.style(role));
    assert_eq!(styles, [faint, muted, value, muted, faint]);
}

#[test]
fn a_column_may_get_another_wheel() {
    let mut dial = create_dial().with_column(1);
    let mut days = numbers(1..30);
    assert!(days.stand_on(28));
    let old = dial.replace_wheel(1, days).expect("a wheel to replace");
    assert_eq!(old.label(), "1");
    assert_eq!(labels(&dial), ["1", "29", "24"]);
    assert_eq!(dial.replace_wheel(3, old), None);

    let mut empty = DialState::new("Nothing", Vec::new()).with_column(4);
    for (code, outcome) in [
        (KeyCode::Down, DialOutcome::Consumed),
        (KeyCode::PageUp, DialOutcome::Consumed),
        (KeyCode::Right, DialOutcome::Ignored),
        (KeyCode::Enter, DialOutcome::Submitted),
    ] {
        assert_eq!(empty.handle_key(&press(code)), outcome);
    }
    assert_eq!(draw(&empty, WidthLimit::Cells(9))[0], "Nothing");
}

#[test]
fn in_a_small_area_the_values_come_first() {
    let dial = DialState::new("How many, please?", vec![numbers(1..9)]);
    let cases = [
        (1, vec!["1"]),
        (2, vec!["1", "2"]),
        (4, vec!["1", "2", "3", "─"]),
        (5, vec!["8", "1", "2", "3", "─"]),
        (6, vec!["7", "8", "1", "2", "3", "─"]),
        (
            9,
            vec!["How many,", "please?", "7", "8", "1", "2", "3", "─", ""],
        ),
    ];
    for (height, rows) in cases {
        let area = Rect::new(3, 1, 9, height);
        assert_eq!(draw_rows(dial.to_widget(&PLAIN), area), rows);
    }
}

#[test]
fn wide_labels_line_up() {
    let labels = ["\u{65E5}", "\u{1F468}\u{200D}\u{1F469}", "x"].map(str::to_owned);
    let dial = DialState::new("", vec![Wheel::new(labels.to_vec()), numbers(1..4)]);
    let rows = draw(&dial, WidthLimit::Cells(9));
    assert_eq!(rows[2..5], [" x  3", "\u{65E5}  1", "\u{1F468}  2"]);
}
```

Create `crates/avandar-tui-widgets/src/input/dial/wheel/tests.rs`:

```rust
use super::Wheel;

fn create_wheel(num_labels: usize) -> Wheel {
    Wheel::new((0..num_labels).map(|label| label.to_string()).collect())
}

/// The labels of the five rows a dial draws.
fn drawn(wheel: &Wheel) -> [Option<&str>; 5] {
    [-2, -1, 0, 1, 2].map(|offset| wheel.label_at(offset))
}

#[test]
fn a_label_is_drawn_once_however_few_there_are() {
    assert_eq!(drawn(&create_wheel(0)), [None; 5]);
    assert_eq!(drawn(&create_wheel(1)), [None, None, Some("0"), None, None]);
    let mut two = create_wheel(2);
    assert_eq!(drawn(&two), [None, None, Some("0"), Some("1"), None]);
    assert!(two.turn(1));
    assert_eq!(drawn(&two), [None, None, Some("1"), Some("0"), None]);
    assert_eq!(
        drawn(&create_wheel(3)),
        [None, Some("2"), Some("0"), Some("1"), None]
    );
    assert_eq!(
        drawn(&create_wheel(4)),
        [None, Some("3"), Some("0"), Some("1"), Some("2")]
    );
    assert_eq!(
        drawn(&create_wheel(5)),
        [Some("3"), Some("4"), Some("0"), Some("1"), Some("2")]
    );
}

#[test]
fn a_wheel_wraps_or_stops_at_its_ends() {
    let mut wheel = create_wheel(5);
    assert!(wheel.turn(-1) && wheel.position() == 4);
    assert!(wheel.turn(8) && wheel.position() == 2);
    assert!(!wheel.turn(10) && !wheel.turn(0) && !wheel.turn(-10));
    let mut wheel = create_wheel(5).with_ends();
    assert!(!wheel.turn(-1));
    assert!(wheel.turn(8) && wheel.position() == 4);
    assert_eq!(drawn(&wheel), [Some("2"), Some("3"), Some("4"), None, None]);
    assert!(wheel.turn(i32::MIN) && wheel.position() == 0);
    assert!(!create_wheel(1).turn(1) && !create_wheel(0).turn(1));
    assert_eq!(create_wheel(0).label(), "");
}

#[test]
fn a_wheel_stands_only_where_there_is_a_label() {
    let mut wheel = create_wheel(3);
    assert!(wheel.stand_on(2) && !wheel.stand_on(3));
    assert_eq!(wheel.label(), "2");
    assert!(wheel.stand_on_label("1") && !wheel.stand_on_label("9"));
    assert_eq!(wheel.position(), 1);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `dial` ``.

- [ ] **Step 3: Write the dial**


Create `crates/avandar-tui-widgets/src/input/dial/wheel.rs`:

```rust
//! One column of a dial.

use crate::style::width::{cell_width, text_to_portable};

#[cfg(test)]
mod tests;

/// The cells after a wheel, unless it has its own.
const DEFAULT_GAP: u16 = 2;

/// One wheel: labels in order and the one it stands on.
///
/// ```
/// use avandar_tui_widgets::input::Wheel;
///
/// let labels = ["mon", "tue", "wed"].map(str::to_owned);
/// let mut wheel = Wheel::new(labels.to_vec());
/// assert!(wheel.turn(-1));
/// assert_eq!(wheel.label(), "wed");
/// assert_eq!(wheel.label_at(1), Some("mon"));
/// // Three labels are drawn once each.
/// assert_eq!(wheel.label_at(2), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wheel {
    labels: Vec<String>,
    position: usize,
    leap: usize,
    has_ends: bool,
    gap: u16,
}

impl Wheel {
    /// Stands on the first label, wraps, and leaps by 1.
    #[must_use]
    pub const fn new(labels: Vec<String>) -> Self {
        Self {
            labels,
            position: 0,
            leap: 1,
            has_ends: false,
            gap: DEFAULT_GAP,
        }
    }

    /// Steps of one leap, at least 1.
    #[must_use]
    pub const fn with_leap(mut self, leap: usize) -> Self {
        self.leap = if leap == 0 { 1 } else { leap };
        self
    }

    /// Stops at both ends instead of wrapping.
    #[must_use]
    pub const fn with_ends(mut self) -> Self {
        self.has_ends = true;
        self
    }

    /// Cells after this wheel. Default: 2.
    #[must_use]
    pub const fn with_gap(mut self, gap: u16) -> Self {
        self.gap = gap;
        self
    }

    /// The position of the label it stands on.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// The label it stands on. Empty for a wheel without labels.
    #[must_use]
    pub fn label(&self) -> &str {
        self.label_at(0).unwrap_or_default()
    }

    /// The label this many steps away, as it is drawn: `None` past an end,
    /// and never the same label twice on one wheel.
    #[must_use]
    pub fn label_at(&self, offset: i32) -> Option<&str> {
        self.labels
            .get(self.position_at(offset)?)
            .map(String::as_str)
    }

    /// Turns by steps, forward when positive. Whether the wheel moved.
    pub fn turn(&mut self, steps: i32) -> bool {
        let end = if steps < 0 {
            0
        } else {
            self.labels.len().saturating_sub(1)
        };
        let position = self.position_after(steps).unwrap_or(end);
        let has_moved = position != self.position;
        self.position = position;
        has_moved
    }

    /// Goes to a position. `false` when there is no such position.
    pub const fn stand_on(&mut self, position: usize) -> bool {
        let is_there = position < self.labels.len();
        if is_there {
            self.position = position;
        }
        is_there
    }

    /// Goes to a label. `false` when there is no such label.
    pub fn stand_on_label(&mut self, label: &str) -> bool {
        let mut labels = self.labels.iter();
        labels
            .position(|other| other == label)
            .is_some_and(|position| self.stand_on(position))
    }

    /// The position of [`label_at`](Self::label_at).
    pub(super) fn position_at(&self, offset: i32) -> Option<usize> {
        let num_labels = self.labels.len();
        let distance = usize::try_from(offset.unsigned_abs()).ok()?;
        // On a wheel that wraps, one label more is after the value than before.
        let max_distance = match offset {
            _ if self.has_ends => num_labels,
            ..0 => num_labels.saturating_sub(1) / 2,
            _ => num_labels / 2,
        };
        self.position_after(offset)
            .filter(|_| distance <= max_distance)
    }

    /// The steps of one leap.
    pub(super) fn leap(&self) -> i32 {
        i32::try_from(self.leap).unwrap_or(i32::MAX)
    }

    pub(super) const fn gap(&self) -> u16 {
        self.gap
    }

    /// The cells of the widest label.
    pub(super) fn width(&self) -> usize {
        let widths = self.labels.iter().map(|label| label_width(label));
        widths.max().unwrap_or(0)
    }

    /// `None` past an end, and on a wheel without labels.
    fn position_after(&self, steps: i32) -> Option<usize> {
        let distance = usize::try_from(steps.unsigned_abs()).unwrap_or(usize::MAX);
        let num_labels = self.labels.len();
        let position = if self.has_ends || num_labels == 0 {
            if steps < 0 {
                self.position.checked_sub(distance)?
            } else {
                self.position.checked_add(distance)?
            }
        } else {
            let distance = distance % num_labels;
            let forward = if steps < 0 {
                num_labels - distance
            } else {
                distance
            };
            (self.position + forward) % num_labels
        };
        (position < num_labels).then_some(position)
    }
}

/// The cells of a label as it is drawn.
pub(super) fn label_width(label: &str) -> usize {
    cell_width(&text_to_portable(label))
}
```

Create `crates/avandar-tui-widgets/src/input/dial/view.rs`:

```rust
//! The rows of a dial.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::wheel::label_width;
use super::{DialLandmark, DialState, Wheel};
use crate::draw::push_text;
use crate::input::view::text_lines;
use crate::style::fit::truncate_line;
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::WidthLimit;

/// The rows shown at each side of the value.
const REACH: i32 = 2;
/// Before the word after the last wheel, and before a landmark's name.
const GAP: &str = "  ";

/// The label, a row for each step around the values, the rule under the column
/// with the focus, and the hints.
pub fn to_lines(dial: &DialState, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
    let mut lines = text_lines(&dial.label, theme.style(Role::Prompt), width);
    let rows = (-REACH..=REACH).map(|offset| wheel_line(dial, offset, theme));
    let rows = rows.chain([rule_line(dial, theme)]);
    match width {
        WidthLimit::Natural => lines.extend(rows),
        WidthLimit::Cells(0) => {}
        WidthLimit::Cells(width) => {
            lines.extend(rows.map(|row| truncate_line(&row, usize::from(width))));
        }
    }
    let muted = theme.style(Role::Muted);
    let hints = dial.hints.iter();
    lines.extend(hints.flat_map(|hint| text_lines(hint, muted, width)));
    lines
}

/// The row of the values and the row of the rule. `None` without a cell to draw
/// in.
pub fn find_rows(dial: &DialState, width: u16) -> Option<(usize, usize)> {
    if width == 0 {
        return None;
    }
    let theme = Theme::from_palette(Palette::NoColor);
    let label = text_lines(
        &dial.label,
        theme.style(Role::Prompt),
        WidthLimit::Cells(width),
    );
    let num_label_rows = label.len();
    Some((num_label_rows + 2, num_label_rows + 5))
}

/// The labels `offset` steps from the values, each at the right edge of its
/// column.
fn wheel_line(dial: &DialState, offset: i32, theme: &Theme) -> Line<'static> {
    let style = match offset {
        0 => theme.style(Role::Value).add_modifier(Modifier::BOLD),
        -1 | 1 => theme.style(Role::Muted),
        _ => theme.style(Role::Faint),
    };
    let mut spans = Vec::new();
    for (index, wheel) in dial.wheels.iter().enumerate() {
        let label = wheel.label_at(offset).unwrap_or_default();
        let num_blank = gap_before(dial, index) + wheel.width() - label_width(label);
        push_text(&mut spans, &" ".repeat(num_blank), Style::new());
        push_text(&mut spans, label, style);
    }
    if let Some(word) = dial.trailing.as_ref().filter(|_| offset == 0) {
        push_text(&mut spans, GAP, Style::new());
        push_text(&mut spans, word, theme.style(Role::Muted));
    }
    let landmark = dial.landmark.as_ref();
    if let Some(landmark) = landmark.filter(|landmark| is_at_landmark(dial, landmark, offset)) {
        let style = if offset == 0 {
            theme.style(Role::Accent)
        } else {
            style
        };
        push_text(&mut spans, GAP, Style::new());
        push_text(&mut spans, &landmark.label, style);
    }
    Line::from(spans)
}

/// A line under the column with the focus, so that color is not needed to tell.
fn rule_line(dial: &DialState, theme: &Theme) -> Line<'static> {
    let Some(focused) = dial.wheels.get(dial.column) else {
        return Line::default();
    };
    let before = dial.wheels[..dial.column].iter().enumerate();
    let width_before: usize = before
        .map(|(index, wheel)| gap_before(dial, index) + wheel.width())
        .sum();
    let num_blank = width_before + gap_before(dial, dial.column);
    Line::from(vec![
        Span::raw(" ".repeat(num_blank)),
        Span::styled("─".repeat(focused.width()), theme.style(Role::Accent)),
    ])
}

/// The cells between a wheel and the one before it.
fn gap_before(dial: &DialState, column: usize) -> usize {
    column
        .checked_sub(1)
        .map_or(0, |before| usize::from(dial.wheels[before].gap()))
}

/// Whether the row `offset` steps away has the label of the landmark in every
/// column.
fn is_at_landmark(dial: &DialState, landmark: &DialLandmark, offset: i32) -> bool {
    let has_every_wheel = landmark.positions.len() == dial.wheels.len();
    let mut columns = dial.wheels.iter().zip(&landmark.positions);
    let is_there =
        |(wheel, position): (&Wheel, &usize)| wheel.position_at(offset) == Some(*position);
    has_every_wheel && !dial.wheels.is_empty() && columns.all(is_there)
}
```

Create `crates/avandar-tui-widgets/src/input/dial.rs`:

```rust
//! A row of wheels to turn, for amounts and times.

mod view;
mod wheel;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::text::CLOSING_KEYS;
use super::view::num_hidden_lines;
use crate::command::keys::is_press;
use crate::draw::LinesWidget;
use crate::style::theme::Theme;
use crate::style::width::WidthLimit;

pub use wheel::Wheel;

#[cfg(test)]
mod tests;

/// A place to jump to with `n`: a position for every wheel, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialLandmark {
    /// Drawn after the wheels, in the row where the landmark is.
    pub label: String,
    /// The position of each wheel, from the left.
    pub positions: Vec<usize>,
}

/// A row of wheels, each showing the values around the one it stands on.
///
/// ```
/// use avandar_tui_widgets::input::{DialOutcome, DialState, Wheel};
/// use crossterm::event::{KeyCode, KeyEvent};
///
/// let hours = Wheel::new((0..24).map(|hour| format!("{hour:02}")).collect());
/// let minutes = Wheel::new((0..60).map(|minute| format!("{minute:02}")).collect());
/// let mut dial = DialState::new("When?", vec![hours, minutes.with_leap(5)]);
/// for code in [KeyCode::Down, KeyCode::Right, KeyCode::PageDown] {
///     let _ = dial.handle_key(&KeyEvent::from(code));
/// }
/// let labels: Vec<&str> = dial.wheels().iter().map(Wheel::label).collect();
/// assert_eq!(labels, ["01", "05"]);
/// ```
#[derive(Debug, Clone)]
pub struct DialState {
    label: String,
    wheels: Vec<Wheel>,
    /// The wheel with the focus. 0 when there is none.
    column: usize,
    landmark: Option<DialLandmark>,
    trailing: Option<String>,
    has_switch: bool,
    hints: Vec<String>,
}

/// What a key did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialOutcome {
    /// Nothing the dial has a use for.
    Ignored,
    /// The dial took it. It may need drawing again.
    Consumed,
    /// This wheel turned. The app may now settle the others.
    Turned {
        /// The wheel, counted from the left.
        column: usize,
    },
    /// Every wheel went to the landmark.
    Jumped,
    /// Tab or `BackTab` on a dial with two forms. The app builds the other one.
    Switched,
    /// Enter.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

/// What a key asks of a dial.
#[derive(Clone, Copy)]
enum DialKey {
    Step(i32),
    Leap(i32),
    Column(isize),
    Landmark,
    Switch,
    Submit,
    Cancel,
}

impl DialState {
    /// Wheels side by side below `label`.
    pub fn new(label: impl Into<String>, wheels: Vec<Wheel>) -> Self {
        Self {
            label: label.into(),
            wheels,
            column: 0,
            landmark: None,
            trailing: None,
            has_switch: false,
            hints: Vec::new(),
        }
    }

    /// The column that has the focus first. Default: 0. Past the last one it
    /// is the last.
    #[must_use]
    pub fn with_column(mut self, column: usize) -> Self {
        self.column = column.min(self.wheels.len().saturating_sub(1));
        self
    }

    /// The dial with a place to jump to.
    #[must_use]
    pub fn with_landmark(mut self, landmark: DialLandmark) -> Self {
        self.landmark = Some(landmark);
        self
    }

    /// A word after the last wheel.
    #[must_use]
    pub fn with_trailing(mut self, word: impl Into<String>) -> Self {
        self.trailing = Some(word.into());
        self
    }

    /// Lets Tab switch forms.
    #[must_use]
    pub const fn with_switch(mut self) -> Self {
        self.has_switch = true;
        self
    }

    /// Rows under the wheels, muted.
    #[must_use]
    pub fn with_hints(mut self, hints: Vec<String>) -> Self {
        self.hints = hints;
        self
    }

    /// The wheels, from the left.
    #[must_use]
    pub fn wheels(&self) -> &[Wheel] {
        &self.wheels
    }

    /// The wheels, to turn them from the app.
    pub fn wheels_mut(&mut self) -> &mut [Wheel] {
        &mut self.wheels
    }

    /// Another wheel in the same place, for a column whose values depend on
    /// another column. Stands where the new wheel stands. Returns the old
    /// wheel, or `None` when there is no such column.
    pub fn replace_wheel(&mut self, column: usize, wheel: Wheel) -> Option<Wheel> {
        let old_wheel = self.wheels.get_mut(column)?;
        Some(std::mem::replace(old_wheel, wheel))
    }

    /// The column with the focus.
    #[must_use]
    pub const fn column(&self) -> usize {
        self.column
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> DialOutcome {
        let Some(asked) = read_dial_key(key) else {
            return DialOutcome::Ignored;
        };
        match asked {
            DialKey::Step(steps) => self.turn(steps),
            DialKey::Leap(times) => {
                let leap = self.wheels.get(self.column).map_or(0, Wheel::leap);
                self.turn(times * leap)
            }
            DialKey::Column(change) => {
                let column = self.column.checked_add_signed(change);
                let column = column.filter(|column| *column < self.wheels.len());
                column.map_or(DialOutcome::Ignored, |column| {
                    self.column = column;
                    DialOutcome::Consumed
                })
            }
            DialKey::Landmark => self.jump(),
            DialKey::Switch if !self.has_switch => DialOutcome::Ignored,
            // A held key turns, and does nothing else.
            _ if !is_press(key) => DialOutcome::Consumed,
            DialKey::Switch => DialOutcome::Switched,
            DialKey::Submit => DialOutcome::Submitted,
            DialKey::Cancel => DialOutcome::Cancelled,
        }
    }

    /// The label, the five rows of the wheels, the rule and the hints.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        view::to_lines(self, width, theme)
    }

    /// The dial as a widget. In an area with too few rows, the label gives way,
    /// then the rows above the values.
    #[must_use]
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| self.lines_in(area.as_size(), theme))
    }

    /// The lines without those at the top that give way.
    fn lines_in(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let mut lines = self.to_lines(WidthLimit::Cells(size.width), theme);
        if let Some((value_row, rule_row)) = view::find_rows(self, size.width) {
            lines.drain(..num_hidden_lines(value_row, rule_row, size.height));
        }
        lines
    }

    fn turn(&mut self, steps: i32) -> DialOutcome {
        let column = self.column;
        let wheel = self.wheels.get_mut(column);
        if wheel.is_some_and(|wheel| wheel.turn(steps)) {
            DialOutcome::Turned { column }
        } else {
            DialOutcome::Consumed
        }
    }

    fn jump(&mut self) -> DialOutcome {
        let Some(landmark) = &self.landmark else {
            return DialOutcome::Ignored;
        };
        for (wheel, position) in self.wheels.iter_mut().zip(&landmark.positions) {
            wheel.stand_on(*position);
        }
        DialOutcome::Jumped
    }
}

/// What `key` asks for. `None` for a release and for any other key. Shift
/// makes a step a leap, and so does a capital, which is how most terminals
/// report Shift and a letter.
fn read_dial_key(key: &KeyEvent) -> Option<DialKey> {
    if key.kind == KeyEventKind::Release {
        return None;
    }
    if CLOSING_KEYS.iter().any(|chord| chord.matches(key)) {
        return Some(DialKey::Cancel);
    }
    let is_shifted = key.modifiers.contains(KeyModifiers::SHIFT);
    if !key.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
        return None;
    }
    let is_leap = is_shifted || matches!(key.code, KeyCode::Char('A'..='Z'));
    let turn = |direction: i32| {
        if is_leap {
            DialKey::Leap(direction)
        } else {
            DialKey::Step(direction)
        }
    };
    let code = match key.code {
        KeyCode::Char(character) => KeyCode::Char(character.to_ascii_lowercase()),
        code => code,
    };
    Some(match code {
        KeyCode::Down | KeyCode::Char('j' | 's') => turn(1),
        KeyCode::Up | KeyCode::Char('k' | 'w') => turn(-1),
        KeyCode::PageDown => DialKey::Leap(1),
        KeyCode::PageUp => DialKey::Leap(-1),
        KeyCode::Left | KeyCode::Char('h' | 'a') => DialKey::Column(-1),
        KeyCode::Right | KeyCode::Char('l' | 'd') => DialKey::Column(1),
        KeyCode::Char('n') => DialKey::Landmark,
        KeyCode::Tab | KeyCode::BackTab => DialKey::Switch,
        KeyCode::Enter if !is_shifted => DialKey::Submit,
        _ => return None,
    })
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 418 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a dial of wheels"
```

### Task 7: A dial for an amount

**Files:**

- Create: `src/input/amount_dial.rs`, `src/input/amount_dial/tests.rs`, both in
  `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/input/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust

pub mod choice;
```

with:

```rust

pub mod amount_dial;
pub mod choice;
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust

pub use choice::{ChoiceOutcome, ChoiceState};
```

with:

```rust

pub use amount_dial::{AmountDialOutcome, AmountDialState, AmountNotch, AmountUnit};
pub use choice::{ChoiceOutcome, ChoiceState};
```

Create `crates/avandar-tui-widgets/src/input/amount_dial/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent};

use super::{AmountDialOutcome, AmountDialState, AmountNotch, AmountUnit};
use crate::style::theme::{Palette, Theme};
use crate::style::width::WidthLimit;

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

/// `num_notches` notches from one on, each worth `size` in grams.
fn create_unit(name: &str, num_notches: u8, size: f64, leap: usize) -> AmountUnit {
    let to_notch = |number: u8| AmountNotch {
        label: number.to_string(),
        amount: f64::from(number) * size,
    };
    AmountUnit {
        name: name.to_owned(),
        notches: (1..=num_notches).map(to_notch).collect(),
        leap,
    }
}

fn create_dial(amount: f64) -> AmountDialState {
    let units = vec![
        create_unit("g", 200, 1.0, 10),
        create_unit("oz", 7, 28.35, 1),
        create_unit("cups", 2, 120.0, 1),
    ];
    AmountDialState::new("How much flour?", units, 0, amount)
}

fn press(dial: &mut AmountDialState, code: KeyCode) -> AmountDialOutcome {
    dial.handle_key(&KeyEvent::from(code))
}

fn is_amount(dial: &AmountDialState, amount: f64) -> bool {
    (dial.amount() - amount).abs() < 1e-9
}

fn draw(dial: &AmountDialState) -> Vec<String> {
    let lines = dial.to_lines(WidthLimit::Cells(20), &PLAIN);
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn another_unit_never_changes_the_amount() {
    let mut dial = create_dial(130.0);
    let mut places = Vec::new();
    for _ in 0..10 {
        let changed = AmountDialOutcome::Changed;
        assert_eq!(press(&mut dial, KeyCode::Tab), changed);
        assert!(is_amount(&dial, 130.0));
        places.push((dial.unit(), dial.notch()));
    }
    let round = [(1, 4), (2, 0), (0, 129)];
    assert!(places.iter().eq(round.iter().cycle().take(10)));
    assert_eq!(
        press(&mut dial, KeyCode::BackTab),
        AmountDialOutcome::Changed
    );
    assert_eq!((dial.unit(), dial.notch()), (0, 129));
}

#[test]
fn turning_the_wheel_is_what_changes_the_amount() {
    let mut dial = create_dial(130.0);
    for (code, amount) in [
        (KeyCode::Down, 131.0),
        (KeyCode::PageDown, 141.0),
        (KeyCode::PageUp, 131.0),
        (KeyCode::Up, 130.0),
    ] {
        assert_eq!(press(&mut dial, code), AmountDialOutcome::Changed);
        assert!(is_amount(&dial, amount));
    }
    let _ = press(&mut dial, KeyCode::Tab);
    assert_eq!(press(&mut dial, KeyCode::Down), AmountDialOutcome::Changed);
    assert!(is_amount(&dial, 6.0 * 28.35));
    assert_eq!(
        press(&mut dial, KeyCode::Enter),
        AmountDialOutcome::Submitted
    );
    assert_eq!(press(&mut dial, KeyCode::Esc), AmountDialOutcome::Cancelled);
    assert_eq!(press(&mut dial, KeyCode::Left), AmountDialOutcome::Ignored);
}

#[test]
fn the_wheel_stops_at_the_least_and_the_most() {
    let mut dial = create_dial(-5.0);
    assert_eq!(dial.notch(), 0);
    assert!(is_amount(&dial, -5.0));
    assert_eq!(press(&mut dial, KeyCode::Up), AmountDialOutcome::Consumed);
    let rows = ["How much flour?", "", "", "  1  g", "  2", "  3", "───"];
    let drawn: Vec<String> = draw(&dial)
        .iter()
        .map(|row| row.trim_end().into())
        .collect();
    assert_eq!(drawn, rows);
    let dial = create_dial(f64::INFINITY);
    assert!(dial.notch() < 200);
    // Between two notches the lower one is as near.
    assert_eq!(create_dial(4.5).notch(), 3);
}

#[test]
fn a_dial_without_notches_answers_nothing() {
    let mut dial = AmountDialState::new("How much?", Vec::new(), 3, 7.0);
    for code in [KeyCode::Enter, KeyCode::Down] {
        assert_eq!(press(&mut dial, code), AmountDialOutcome::Consumed);
    }
    assert_eq!(press(&mut dial, KeyCode::Tab), AmountDialOutcome::Ignored);
    assert_eq!(draw(&dial)[0], "How much?");
    assert!(draw(&dial)[1..].iter().all(String::is_empty));

    // A unit without any does not keep someone from the next one.
    let units = vec![create_unit("jars", 0, 1.0, 1), create_unit("g", 9, 1.0, 0)];
    let mut dial = AmountDialState::new("How much?", units, 0, 7.0);
    assert_eq!(
        press(&mut dial, KeyCode::Enter),
        AmountDialOutcome::Consumed
    );
    assert_eq!(press(&mut dial, KeyCode::Tab), AmountDialOutcome::Changed);
    assert_eq!(
        press(&mut dial, KeyCode::Enter),
        AmountDialOutcome::Submitted
    );
    assert_eq!(
        press(&mut dial, KeyCode::PageDown),
        AmountDialOutcome::Changed
    );
    assert!(is_amount(&dial, 8.0));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `amount_dial` ``.

- [ ] **Step 3: Write the dial**

The amount changes when the wheel is turned, and never when the unit is. So ten
changes of unit lose nothing.


Create `crates/avandar-tui-widgets/src/input/amount_dial.rs`:

```rust
//! A dial for one amount in the unit someone likes best.

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::dial::{DialOutcome, DialState, Wheel};
use crate::style::theme::Theme;
use crate::style::width::WidthLimit;

#[cfg(test)]
mod tests;

/// One position of an amount dial: its text, and the amount it stands for in
/// a measure all units share.
#[derive(Debug, Clone, PartialEq)]
pub struct AmountNotch {
    /// What the wheel shows.
    pub label: String,
    /// The amount in the shared measure.
    pub amount: f64,
}

/// A unit, with the amounts that can be chosen in it.
#[derive(Debug, Clone, PartialEq)]
pub struct AmountUnit {
    /// Drawn after the wheel.
    pub name: String,
    /// From low to high. Leave out what cannot be chosen, zero for one.
    pub notches: Vec<AmountNotch>,
    /// Notches of one leap, at least 1.
    pub leap: usize,
}

/// One wheel of amounts, and Tab to change the unit.
///
/// Changing the unit keeps the amount itself and only moves the wheel to the
/// nearest notch. So going to another unit and back changes nothing.
///
/// ```
/// use avandar_tui_widgets::input::{AmountDialState, AmountNotch, AmountUnit};
/// use crossterm::event::{KeyCode, KeyEvent};
///
/// let create_unit = |name: &str, minutes: f64| AmountUnit {
///     name: name.to_owned(),
///     notches: (1..=8)
///         .map(|number| AmountNotch {
///             label: number.to_string(),
///             amount: f64::from(number) * minutes,
///         })
///         .collect(),
///     leap: 1,
/// };
/// let units = vec![create_unit("quarter hours", 15.0), create_unit("hours", 60.0)];
/// let mut dial = AmountDialState::new("How long?", units, 0, 45.0);
/// let _ = dial.handle_key(&KeyEvent::from(KeyCode::Tab));
/// assert_eq!((dial.unit(), dial.notch()), (1, 0));
/// // 45 minutes, although the wheel can only stand on an hour.
/// assert!((dial.amount() - 45.0).abs() < f64::EPSILON);
/// ```
#[derive(Debug, Clone)]
pub struct AmountDialState {
    label: String,
    units: Vec<AmountUnit>,
    /// A position in `units`. 0 when there is none.
    unit: usize,
    amount: f64,
    /// One wheel, with the notches of the unit.
    dial: DialState,
}

/// What a key did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountDialOutcome {
    /// Nothing the dial has a use for.
    Ignored,
    /// The dial took it. It may need drawing again.
    Consumed,
    /// The amount or the unit is another one.
    Changed,
    /// Enter.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl AmountDialState {
    /// Starts in `units[unit]`, on the notch nearest to `amount`. Without such
    /// a unit it starts in the last one.
    #[must_use]
    pub fn new(label: impl Into<String>, units: Vec<AmountUnit>, unit: usize, amount: f64) -> Self {
        let label = label.into();
        let unit = unit.min(units.len().saturating_sub(1));
        Self {
            dial: create_dial(&label, &units, unit, amount),
            label,
            units,
            unit,
            amount,
        }
    }

    /// The amount in the shared measure.
    #[must_use]
    pub const fn amount(&self) -> f64 {
        self.amount
    }

    /// The position of the unit, for an app that stores what the person saw.
    #[must_use]
    pub const fn unit(&self) -> usize {
        self.unit
    }

    /// The position of the notch the wheel stands on, in its unit.
    #[must_use]
    pub fn notch(&self) -> usize {
        self.dial.wheels().first().map_or(0, Wheel::position)
    }

    /// Reads one key. Tab goes to the next unit and `BackTab` to the one before.
    pub fn handle_key(&mut self, key: &KeyEvent) -> AmountDialOutcome {
        match self.dial.handle_key(key) {
            DialOutcome::Ignored => AmountDialOutcome::Ignored,
            DialOutcome::Turned { .. } => {
                if let Some(notch) = self.current_notch() {
                    self.amount = notch.amount;
                }
                AmountDialOutcome::Changed
            }
            DialOutcome::Switched => {
                let num_units = self.units.len();
                let steps = if key.code == KeyCode::BackTab {
                    num_units - 1
                } else {
                    1
                };
                self.unit = (self.unit + steps) % num_units;
                self.dial = create_dial(&self.label, &self.units, self.unit, self.amount);
                AmountDialOutcome::Changed
            }
            DialOutcome::Submitted if self.current_notch().is_some() => {
                AmountDialOutcome::Submitted
            }
            DialOutcome::Consumed | DialOutcome::Jumped | DialOutcome::Submitted => {
                AmountDialOutcome::Consumed
            }
            DialOutcome::Cancelled => AmountDialOutcome::Cancelled,
        }
    }

    /// The label, the five rows of the wheel with the unit, and the rule.
    /// Without an amount to choose, the label alone.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        self.dial.to_lines(width, theme)
    }

    /// The dial as a widget.
    #[must_use]
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a {
        self.dial.to_widget(theme)
    }

    fn current_notch(&self) -> Option<&AmountNotch> {
        self.units.get(self.unit)?.notches.get(self.notch())
    }
}

/// The wheel of `units[unit]`, on the notch nearest to `amount`.
fn create_dial(label: &str, units: &[AmountUnit], unit: usize, amount: f64) -> DialState {
    let shown = units.get(unit).filter(|unit| !unit.notches.is_empty());
    let dial = shown.map_or_else(
        || DialState::new(label, Vec::new()),
        |unit| {
            let labels = unit.notches.iter().map(|notch| notch.label.clone());
            let mut wheel = Wheel::new(labels.collect())
                .with_leap(unit.leap)
                .with_ends();
            wheel.stand_on(find_nearest(&unit.notches, amount));
            DialState::new(label, vec![wheel]).with_trailing(&unit.name)
        },
    );
    if units.len() > 1 {
        dial.with_switch()
    } else {
        dial
    }
}

/// The position of the notch nearest to `amount`, the lower of two.
fn find_nearest(notches: &[AmountNotch], amount: f64) -> usize {
    let distances = notches.iter().map(|notch| (notch.amount - amount).abs());
    distances
        .enumerate()
        .min_by(|one, other| one.1.total_cmp(&other.1))
        .map_or(0, |(position, _)| position)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 422 unit tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a dial for an amount and its unit"
```

### Task 8: A dial for a time

**Files:**

- Create: `src/input/time_dial.rs`, `src/input/time_dial/clock.rs`,
  `src/input/time_dial/settings.rs`, `src/input/time_dial/wheels.rs`,
  `src/input/time_dial/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `Cargo.toml`, `crates/avandar-tui-widgets/Cargo.toml`,
  `crates/avandar-tui-widgets/src/input/mod.rs`,
  `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/tests/widgets.rs`

- [ ] **Step 1: Write the failing tests**

The tests write their time zones as rules, `NST5NDT,M3.2.0,M11.1.0` for one, so they
need no time zone database.

In `Cargo.toml`, replace:

```toml
walkdir = "2"
```

with:

```toml
walkdir = "2"
# Times with a time zone, behind the widgets crate's `jiff` feature. The app
# chooses where its time zones come from, with features of its own.
jiff = { version = "1", default-features = false, features = ["std"] }
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
tree-walk = ["tree", "dep:walkdir"]
```

with:

```toml
tree-walk = ["tree", "dep:walkdir"]
# The time dial.
jiff = ["dep:jiff"]
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
walkdir = { workspace = true, optional = true }
```

with:

```toml
walkdir = { workspace = true, optional = true }
# Its `ZonedDateTime` and `Timestamp` are in public signatures.
jiff = { workspace = true, optional = true }
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub mod text;
```

with:

```rust
pub mod text;
#[cfg(feature = "jiff")]
pub mod time_dial;
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub use text::{TextFieldOutcome, TextFieldState};
```

with:

```rust
pub use text::{TextFieldOutcome, TextFieldState};
#[cfg(feature = "jiff")]
pub use time_dial::{
    TimeDialMode, TimeDialOutcome, TimeDialSettings, TimeDialState, TimeDialWords,
};
```

Create `crates/avandar-tui-widgets/src/input/time_dial/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

use super::{TimeDialMode, TimeDialOutcome, TimeDialSettings, TimeDialState, TimeDialWords};
use crate::style::theme::{Palette, Theme};
use crate::style::width::WidthLimit;

const PLAIN: Theme = Theme::from_palette(Palette::NoColor);

/// The summer time of an invented place: from 2 to 3 at night on the second
/// Sunday of March, and from 2 to 1 on the first Sunday of November.
fn zone() -> TimeZone {
    TimeZone::posix("NST5NDT,M3.2.0,M11.1.0").expect("a time zone")
}

/// A moment by its time in UTC.
fn moment(text: &str) -> Timestamp {
    text.parse().expect("a moment")
}

fn local(text: &str) -> ZonedDateTime {
    moment(text).to_zoned_datetime(zone())
}

fn clock_settings() -> TimeDialSettings {
    TimeDialSettings::default().with_mode(TimeDialMode::Clock)
}

fn press(dial: &mut TimeDialState, code: KeyCode) -> TimeDialOutcome {
    dial.handle_key(&KeyEvent::from(code))
}

/// Presses a key that has to change the time, and returns the clock then.
fn turn(dial: &mut TimeDialState, code: KeyCode) -> String {
    assert_eq!(press(dial, code), TimeDialOutcome::Changed, "{code:?}");
    describe(dial)
}

/// The day of the month and the time, in the zone of the dial.
fn describe(dial: &TimeDialState) -> String {
    let time = dial.time();
    let (day, hour, minute) = (time.day(), time.hour(), time.minute());
    format!("{day} {hour:02}:{minute:02}")
}

/// The row of the values.
fn value_row(dial: &TimeDialState) -> String {
    let lines = dial.to_lines(WidthLimit::Cells(40), &PLAIN);
    lines[3].to_string().trim().to_owned()
}

#[test]
fn up_goes_further_back_and_down_stops_at_now() {
    let now = local("2026-06-01T13:05:30Z");
    let mut dial = TimeDialState::new("When?", now.clone(), TimeDialSettings::default());
    assert!(dial.is_now() && dial.time() == now);
    assert_eq!(value_row(&dial), "0h  00m  ago  now");
    assert_eq!(turn(&mut dial, KeyCode::Up), "1 09:04");
    assert!(!dial.is_now());
    assert_eq!(turn(&mut dial, KeyCode::PageUp), "1 08:59");
    assert_eq!(value_row(&dial), "0h  06m  ago");
    assert_eq!(press(&mut dial, KeyCode::Left), TimeDialOutcome::Consumed);
    assert_eq!(turn(&mut dial, KeyCode::Up), "1 07:59");
    assert_eq!(turn(&mut dial, KeyCode::Down), "1 08:59");
    assert_eq!(press(&mut dial, KeyCode::Down), TimeDialOutcome::Consumed);
    assert_eq!(press(&mut dial, KeyCode::Left), TimeDialOutcome::Ignored);
    // The seconds of now count, so that the time is exactly that long ago.
    assert_eq!(dial.time().timestamp(), moment("2026-06-01T12:59:30Z"));
    assert_eq!(turn(&mut dial, KeyCode::Char('n')), "1 09:05");
    assert!(dial.is_now());
    assert_eq!(
        press(&mut dial, KeyCode::Char('n')),
        TimeDialOutcome::Consumed
    );
    assert_eq!(press(&mut dial, KeyCode::Enter), TimeDialOutcome::Submitted);
    assert_eq!(press(&mut dial, KeyCode::Esc), TimeDialOutcome::Cancelled);
}

#[test]
fn the_minutes_end_where_the_dial_does() {
    let now = local("2026-06-01T13:05:00Z");
    let first = moment("2026-06-01T11:55:00Z");
    let settings = TimeDialSettings::default().with_not_before(first);
    let mut dial = TimeDialState::new("When?", now.clone(), settings);
    // 70 minutes: down from 0 minutes comes round to 59.
    assert_eq!(turn(&mut dial, KeyCode::Down), "1 08:06");
    assert_eq!(press(&mut dial, KeyCode::Left), TimeDialOutcome::Consumed);
    assert_eq!(turn(&mut dial, KeyCode::Up), "1 07:55");
    assert_eq!(value_row(&dial), "1h  10m  ago");
    assert_eq!(press(&mut dial, KeyCode::Up), TimeDialOutcome::Consumed);

    let settings = TimeDialSettings::default().with_max_hours_ago(2);
    let dial = TimeDialState::new("When?", now, settings).with_time(moment("2026-05-01T00:00:00Z"));
    assert_eq!(value_row(&dial), "2h  59m  ago");
}

#[test]
fn the_chosen_time_follows_the_clock_only_from_now() {
    let mut dial = TimeDialState::new(
        "When?",
        local("2026-06-01T13:05:00Z"),
        TimeDialSettings::default(),
    );
    dial.set_now(local("2026-06-01T13:07:00Z"));
    assert_eq!(describe(&dial), "1 09:07");
    assert_eq!(turn(&mut dial, KeyCode::Up), "1 09:06");
    dial.set_now(local("2026-06-01T13:09:30Z"));
    assert_eq!(describe(&dial), "1 09:06");
    assert_eq!(value_row(&dial), "0h  03m  ago");
    // A clock that was put back.
    dial.set_now(local("2026-06-01T13:00:00Z"));
    assert!(dial.is_now());
    // Another zone shows the same moment.
    let _ = press(&mut dial, KeyCode::Up);
    let utc = moment("2026-06-01T13:00:00Z").to_zoned_datetime(TimeZone::UTC);
    dial.set_now(utc);
    assert_eq!(describe(&dial), "1 12:59");
}

#[test]
fn a_clock_time_is_the_latest_that_is_not_after_now() {
    let now = local("2026-06-01T13:05:20Z");
    let mut dial = TimeDialState::new("When?", now, clock_settings());
    assert_eq!(value_row(&dial), "9:05  am  now");
    assert_eq!(turn(&mut dial, KeyCode::Down), "31 10:05");
    assert_eq!(turn(&mut dial, KeyCode::Down), "31 11:05");
    // The hours carry the half of the day.
    assert_eq!(turn(&mut dial, KeyCode::Down), "31 12:05");
    assert_eq!(value_row(&dial), "12:05  pm");
    assert_eq!(turn(&mut dial, KeyCode::Up), "31 11:05");
    for column in 1..=2 {
        assert_eq!(press(&mut dial, KeyCode::Right), TimeDialOutcome::Consumed);
        assert_eq!(dial.dial.column(), column);
    }
    assert_eq!(turn(&mut dial, KeyCode::Down), "31 23:05");
    assert_eq!(value_row(&dial), "11:05  pm");
    assert_eq!(press(&mut dial, KeyCode::Left), TimeDialOutcome::Consumed);
    assert_eq!(turn(&mut dial, KeyCode::PageUp), "31 23:00");
    assert_eq!(turn(&mut dial, KeyCode::Up), "31 23:59");
    // Back to the minute it is now.
    assert_eq!(turn(&mut dial, KeyCode::Char('n')), "1 09:05");
    assert_eq!(turn(&mut dial, KeyCode::Up), "1 09:04");
    assert_eq!(turn(&mut dial, KeyCode::Down), "1 09:05");
    assert!(dial.is_now());
}

#[test]
fn tab_asks_for_the_same_time_the_other_way() {
    let now = local("2026-06-01T13:05:00Z");
    let mut dial = TimeDialState::new("When?", now, TimeDialSettings::default())
        .with_time(moment("2026-06-01T11:45:00Z"));
    assert_eq!(value_row(&dial), "1h  20m  ago");
    assert_eq!(press(&mut dial, KeyCode::Tab), TimeDialOutcome::Changed);
    assert_eq!(value_row(&dial), "7:45  am");
    assert_eq!(turn(&mut dial, KeyCode::Up), "1 06:45");
    assert_eq!(press(&mut dial, KeyCode::BackTab), TimeDialOutcome::Changed);
    assert_eq!(value_row(&dial), "2h  20m  ago");
}

#[test]
fn a_time_outside_goes_to_the_nearer_end() {
    let now = local("2026-06-01T13:05:00Z");
    // From 11 pm to 9:05 am.
    let settings = clock_settings().with_not_before(moment("2026-06-01T03:00:00Z"));
    let mut dial =
        TimeDialState::new("When?", now, settings).with_time(moment("2026-06-01T12:50:00Z"));
    assert_eq!(turn(&mut dial, KeyCode::Down), "1 09:05");
    assert!(dial.is_now());
    assert_eq!(press(&mut dial, KeyCode::Down), TimeDialOutcome::Consumed);
    for hour in ["08", "07", "06", "05", "04", "03", "02", "01", "00"] {
        assert_eq!(turn(&mut dial, KeyCode::Up), format!("1 {hour}:05"));
    }
    assert_eq!(turn(&mut dial, KeyCode::Up), "31 23:05");
    assert_eq!(turn(&mut dial, KeyCode::Up), "31 23:00");
    assert_eq!(press(&mut dial, KeyCode::Up), TimeDialOutcome::Consumed);
    // Of several days, the first time after the earliest moment.
    let settings = clock_settings().with_not_before(moment("2026-05-20T14:00:00Z"));
    let now = local("2026-06-01T13:05:00Z");
    let mut dial = TimeDialState::new("When?", now, settings);
    assert_eq!(turn(&mut dial, KeyCode::Up), "21 08:05");
    assert_eq!(turn(&mut dial, KeyCode::Down), "21 09:05");
    assert_eq!(turn(&mut dial, KeyCode::Down), "20 10:05");
}

#[test]
fn an_hour_the_clock_skips_is_an_hour_later() {
    // 5:30 in the morning after the night without a 2:30.
    let now = local("2026-03-08T09:30:00Z");
    let mut dial = TimeDialState::new("When?", now, clock_settings());
    let turns = ["8 04:30", "8 03:30", "8 01:30", "8 00:30", "7 23:30"];
    for time in turns {
        assert_eq!(turn(&mut dial, KeyCode::Up), time);
    }
    for time in ["8 00:30", "8 01:30", "8 03:30", "8 04:30"] {
        assert_eq!(turn(&mut dial, KeyCode::Down), time);
    }
    // At 3:10 there was no 3:30 yet, so 2:30 is the one of the day before.
    let now = local("2026-03-08T07:10:00Z");
    let settings = clock_settings().with_twelve_hours(false);
    let mut dial =
        TimeDialState::new("When?", now, settings).with_time(moment("2026-03-08T06:30:00Z"));
    assert_eq!(value_row(&dial), "01:30");
    assert_eq!(turn(&mut dial, KeyCode::Down), "7 02:30");
}

#[test]
fn a_time_the_clock_shows_twice_is_the_later_that_has_been() {
    // 1:30 is at 5:30 and again at 6:30 in UTC.
    let choose = |now: &str, not_before: Option<&str>| {
        let mut settings = clock_settings();
        settings.not_before = not_before.map(moment);
        let mut dial = TimeDialState::new("When?", local(now), settings)
            .with_time(moment("2026-11-01T04:30:00Z"));
        assert_eq!(turn(&mut dial, KeyCode::Down), "1 01:30");
        dial.time().timestamp()
    };
    let first = moment("2026-11-01T05:30:00Z");
    let second = moment("2026-11-01T06:30:00Z");
    assert_eq!(choose("2026-11-01T10:00:00Z", None), second);
    assert_eq!(choose("2026-11-01T06:10:00Z", None), first);
    let earliest = Some("2026-11-01T04:00:00Z");
    assert_eq!(choose("2026-11-01T10:00:00Z", earliest), second);
    assert_eq!(choose("2026-11-01T06:10:00Z", earliest), first);
}

#[test]
fn the_words_are_the_apps() {
    let words = TimeDialWords::default()
        .with_now("jetzt")
        .with_ago("her")
        .with_hours(" Std")
        .with_minutes(" Min");
    let settings = TimeDialSettings::default().with_words(words);
    let dial = TimeDialState::new("Wann?", local("2026-06-01T13:05:00Z"), settings);
    assert_eq!(value_row(&dial), "0 Std  00 Min  her  jetzt");
}

#[test]
fn an_earliest_time_after_now_leaves_only_now() {
    let settings = clock_settings().with_not_before(moment("2026-06-02T00:00:00Z"));
    let mut dial = TimeDialState::new("When?", local("2026-06-01T13:05:00Z"), settings);
    for code in [KeyCode::Up, KeyCode::Down, KeyCode::PageDown] {
        assert_eq!(press(&mut dial, code), TimeDialOutcome::Consumed);
        assert!(dial.is_now());
    }
    assert_eq!(press(&mut dial, KeyCode::Tab), TimeDialOutcome::Changed);
    assert_eq!(press(&mut dial, KeyCode::Up), TimeDialOutcome::Consumed);
}
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
tree-walk = ["widgets", "avandar-tui-widgets/tree-walk"]
```

with:

```toml
tree-walk = ["widgets", "avandar-tui-widgets/tree-walk"]
jiff = ["widgets", "avandar-tui-widgets/jiff"]
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
crossterm.workspace = true
```

with:

```toml
crossterm.workspace = true
jiff.workspace = true
```

In `crates/avandar-tui-kit/tests/widgets.rs`, replace:

```rust
    assert!(tree.reveal(&root.join("src/lib.rs")));
}
```

with:

```rust
    assert!(tree.reveal(&root.join("src/lib.rs")));
}

#[cfg(feature = "jiff")]
#[test]
fn umbrella_jiff_has_the_time_dial() {
    use avandar_tui_kit::widgets::input::{TimeDialSettings, TimeDialState};

    let now = jiff::Timestamp::UNIX_EPOCH.to_zoned_datetime(jiff::tz::TimeZone::UTC);
    let dial = TimeDialState::new("When?", now.clone(), TimeDialSettings::default());
    assert!(dial.is_now() && dial.time() == now);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: FAIL with ``error[E0583]: file not found for module `time_dial` ``.

- [ ] **Step 3: Write the dial**

`clock.rs` answers which moment a time of day was, the latest one that is not after
now. An hour that summer time skips has no such moment. Of an hour that comes
twice, it is the later one that has passed.

The wheels are made again after every change, since the hours that can be chosen
depend on the day and the minutes on the hour.


Create `crates/avandar-tui-widgets/src/input/time_dial/settings.rs`:

```rust
//! How a time dial asks, and its words.

use jiff::Timestamp;

/// How the dial asks: how long ago, or at what time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeDialMode {
    /// Hours and minutes before now.
    Ago,
    /// A time of day.
    Clock,
}

/// How a time dial asks, and which times it offers.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeDialSettings {
    /// How it asks first. Default: `Ago`.
    pub mode: TimeDialMode,
    /// The earliest time that can be chosen. Default: none.
    pub not_before: Option<Timestamp>,
    /// Whether the clock has 12 hours. Default: yes.
    pub is_twelve_hour: bool,
    /// The most hours `Ago` goes back. Default: 23.
    pub max_hours_ago: u8,
    /// Every word of the dial.
    pub words: TimeDialWords,
}

impl Default for TimeDialSettings {
    fn default() -> Self {
        Self {
            mode: TimeDialMode::Ago,
            not_before: None,
            is_twelve_hour: true,
            max_hours_ago: 23,
            words: TimeDialWords::default(),
        }
    }
}

impl TimeDialSettings {
    /// How it asks first.
    #[must_use]
    pub const fn with_mode(mut self, mode: TimeDialMode) -> Self {
        self.mode = mode;
        self
    }

    /// The earliest time that can be chosen.
    #[must_use]
    pub const fn with_not_before(mut self, not_before: Timestamp) -> Self {
        self.not_before = Some(not_before);
        self
    }

    /// A clock with 12 hours, or with 24.
    #[must_use]
    pub const fn with_twelve_hours(mut self, is_twelve_hour: bool) -> Self {
        self.is_twelve_hour = is_twelve_hour;
        self
    }

    /// The most hours `Ago` goes back.
    #[must_use]
    pub const fn with_max_hours_ago(mut self, max_hours_ago: u8) -> Self {
        self.max_hours_ago = max_hours_ago;
        self
    }

    /// Other words.
    #[must_use]
    pub fn with_words(mut self, words: TimeDialWords) -> Self {
        self.words = words;
        self
    }
}

/// The words of a time dial.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeDialWords {
    /// Marks the current time. Default: `now`.
    pub now: String,
    /// After the hours and minutes before now. Default: `ago`.
    pub ago: String,
    /// After a number of hours. Default: `h`.
    pub hours: String,
    /// After a number of minutes. Default: `m`.
    pub minutes: String,
    /// The first half of the day. Default: `am`.
    pub morning: String,
    /// The second half of the day. Default: `pm`.
    pub afternoon: String,
}

impl Default for TimeDialWords {
    fn default() -> Self {
        Self {
            now: "now".to_owned(),
            ago: "ago".to_owned(),
            hours: "h".to_owned(),
            minutes: "m".to_owned(),
            morning: "am".to_owned(),
            afternoon: "pm".to_owned(),
        }
    }
}

impl TimeDialWords {
    /// Marks the current time.
    #[must_use]
    pub fn with_now(mut self, now: impl Into<String>) -> Self {
        self.now = now.into();
        self
    }

    /// After the hours and minutes before now.
    #[must_use]
    pub fn with_ago(mut self, ago: impl Into<String>) -> Self {
        self.ago = ago.into();
        self
    }

    /// After a number of hours.
    #[must_use]
    pub fn with_hours(mut self, hours: impl Into<String>) -> Self {
        self.hours = hours.into();
        self
    }

    /// After a number of minutes.
    #[must_use]
    pub fn with_minutes(mut self, minutes: impl Into<String>) -> Self {
        self.minutes = minutes.into();
        self
    }

    /// The first half of the day.
    #[must_use]
    pub fn with_morning(mut self, morning: impl Into<String>) -> Self {
        self.morning = morning.into();
        self
    }

    /// The second half of the day.
    #[must_use]
    pub fn with_afternoon(mut self, afternoon: impl Into<String>) -> Self {
        self.afternoon = afternoon.into();
        self
    }
}
```

Create `crates/avandar-tui-widgets/src/input/time_dial/clock.rs`:

```rust
//! Which moment a time of day stands for.

use jiff::civil::{Date, Time};
use jiff::tz::AmbiguousOffset;
use jiff::{Timestamp, ZonedDateTime};

/// The moment `clock` stands for in the time zone of `now`: the latest one
/// that is not after now, or the first one from `not_before` on.
///
/// When neither fits between `not_before` and now, it is the nearer of the two.
pub fn find_moment(clock: Time, now: &ZonedDateTime, not_before: Option<Timestamp>) -> Timestamp {
    let latest = now.timestamp();
    let Some(earliest) = not_before else {
        let is_past = |moment: &Timestamp| *moment <= latest;
        let mut days = days_from(now.date(), -1);
        return days
            .find_map(|date| moment_on(date, clock, now).filter(is_past))
            .unwrap_or(latest);
    };
    if earliest >= latest {
        return latest;
    }
    let first_date = earliest.to_zoned_datetime(now.time_zone().clone()).date();
    let is_from_earliest = |moment: &Timestamp| *moment >= earliest;
    let after = days_from(first_date, 1)
        .find_map(|date| moment_on(date, clock, now).filter(is_from_earliest))
        .unwrap_or(latest);
    if after <= latest {
        return after;
    }
    let before = days_from(first_date, -1)
        .find_map(|date| moment_on(date, clock, now).filter(|moment| *moment < earliest))
        .unwrap_or(earliest);
    let is_nearer_to_now = after.duration_since(latest) <= earliest.duration_since(before);
    if is_nearer_to_now { latest } else { earliest }
}

/// `date` and the two days next to it in one direction. A day of 24 hours has
/// every time of day, and a day a change of the clock cut short may lack one.
fn days_from(date: Date, step: i32) -> impl Iterator<Item = Date> {
    let next_day = move |date: &Date| {
        if step < 0 {
            date.yesterday().ok()
        } else {
            date.tomorrow().ok()
        }
    };
    std::iter::successors(Some(date), next_day).take(3)
}

/// The moment of a time of day on `date`.
///
/// A time the clock skips is the time an hour later, by as much as the clock
/// skips. One it shows twice is the later of the two that is not after now.
fn moment_on(date: Date, clock: Time, now: &ZonedDateTime) -> Option<Timestamp> {
    let moment = now
        .time_zone()
        .to_ambiguous_timestamp(date.to_datetime(clock));
    let is_shown_twice = matches!(moment.offset(), AmbiguousOffset::Fold { .. });
    let later = moment.later().ok()?;
    if is_shown_twice && later > now.timestamp() {
        return moment.earlier().ok();
    }
    Some(later)
}
```

Create `crates/avandar-tui-widgets/src/input/time_dial/wheels.rs`:

```rust
//! The wheels of both ways to ask, and what they say after a turn.

use jiff::civil::Time;
use jiff::{Timestamp, ZonedDateTime};

use super::settings::{TimeDialMode, TimeDialSettings, TimeDialWords};
use crate::input::dial::{DialLandmark, DialState, Wheel};

/// The column of the hours, in both ways to ask.
const HOURS: usize = 0;
/// The column of the minutes, in both ways to ask.
const MINUTES: usize = 1;
/// The minutes of one leap.
const MINUTE_LEAP: usize = 5;
const MINUTES_PER_HOUR: i64 = 60;

/// The column someone turns first: most corrections are of a few minutes.
pub const fn first_column(mode: TimeDialMode) -> usize {
    match mode {
        TimeDialMode::Ago => MINUTES,
        TimeDialMode::Clock => HOURS,
    }
}

/// How far back someone can go.
#[derive(Clone, Copy)]
pub struct AgoReach {
    pub num_minutes: i64,
}

impl AgoReach {
    /// The hours of the settings, and no minute before `not_before`.
    pub fn new(settings: &TimeDialSettings, now: Timestamp) -> Self {
        let most = i64::from(settings.max_hours_ago) * MINUTES_PER_HOUR + MINUTES_PER_HOUR - 1;
        let since_first = settings
            .not_before
            .map(|first| now.duration_since(first).as_mins());
        Self {
            num_minutes: since_first.unwrap_or(most).clamp(0, most),
        }
    }

    /// The whole minutes from `time` to `now`, as far as the dial reaches.
    pub fn minutes_since(self, time: Timestamp, now: Timestamp) -> i64 {
        now.duration_since(time)
            .as_mins()
            .clamp(0, self.num_minutes)
    }

    /// Both wheels grow upward, so that up is further back.
    pub fn create_dial(self, label: &str, num_minutes: i64, words: &TimeDialWords) -> DialState {
        let hours = num_minutes / MINUTES_PER_HOUR;
        let minutes = num_minutes % MINUTES_PER_HOUR;
        let max_hours = self.num_minutes / MINUTES_PER_HOUR;
        let max_minutes = self.max_minutes(hours);
        let hour_labels = (0..=max_hours).rev();
        let hour_labels = hour_labels.map(|hour| format!("{hour}{}", words.hours));
        let minute_labels = (0..=max_minutes).rev();
        let minute_labels = minute_labels.map(|minute| format!("{minute:02}{}", words.minutes));
        let mut hour_wheel = Wheel::new(hour_labels.collect()).with_ends();
        hour_wheel.stand_on(to_position(max_hours - hours));
        let mut minute_wheel = Wheel::new(minute_labels.collect()).with_leap(MINUTE_LEAP);
        minute_wheel.stand_on(to_position(max_minutes - minutes));
        let now = DialLandmark {
            label: words.now.clone(),
            positions: vec![to_position(max_hours), to_position(max_minutes)],
        };
        DialState::new(label, vec![hour_wheel, minute_wheel])
            .with_trailing(&words.ago)
            .with_landmark(now)
    }

    /// The minutes the wheels stand on after `column` was turned away from
    /// `old_minutes`.
    pub fn read_wheels(self, wheels: &[Wheel], column: usize, old_minutes: i64) -> i64 {
        let mut hours = old_minutes / MINUTES_PER_HOUR;
        let mut minutes = old_minutes % MINUTES_PER_HOUR;
        let position = wheels.get(column).map_or(0, Wheel::position);
        let position = i64::try_from(position).unwrap_or(0);
        if column == HOURS {
            hours = self.num_minutes / MINUTES_PER_HOUR - position;
        } else {
            minutes = self.max_minutes(hours) - position;
        }
        hours * MINUTES_PER_HOUR + minutes.min(self.max_minutes(hours))
    }

    /// The most minutes on top of `hours`.
    fn max_minutes(self, hours: i64) -> i64 {
        (self.num_minutes - hours * MINUTES_PER_HOUR).clamp(0, MINUTES_PER_HOUR - 1)
    }
}

/// What a clock shows, to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockReading {
    /// From 0 to 23.
    hour: i8,
    minute: i8,
}

impl ClockReading {
    pub fn from_time(time: &ZonedDateTime) -> Self {
        Self {
            hour: time.hour(),
            minute: time.minute(),
        }
    }

    pub const fn to_time(self) -> Time {
        Time::constant(self.hour, self.minute, 0, 0)
    }

    /// The steps `column` was turned to stand at `position`, the short way.
    pub fn steps_to(self, position: usize, column: usize, is_twelve_hour: bool) -> i8 {
        let old_position = self.positions(is_twelve_hour).get(column).copied();
        let num_labels = match column {
            HOURS if is_twelve_hour => 12,
            HOURS => 24,
            MINUTES => 60,
            _ => 2,
        };
        let forward = (position + num_labels - old_position.unwrap_or(position)) % num_labels;
        let steps = i8::try_from(forward).unwrap_or(0);
        let num_labels = i8::try_from(num_labels).unwrap_or(i8::MAX);
        if steps > num_labels / 2 {
            steps - num_labels
        } else {
            steps
        }
    }

    /// The clock after a turn. The hours carry the half of the day with them,
    /// so that one step is one hour, noon and midnight included.
    pub const fn turned(self, column: usize, steps: i8, is_twelve_hour: bool) -> Self {
        let Self { hour, minute } = self;
        match column {
            HOURS => Self {
                hour: (hour + steps).rem_euclid(24),
                minute,
            },
            MINUTES => Self {
                hour,
                minute: (minute + steps).rem_euclid(60),
            },
            _ if is_twelve_hour => Self {
                hour: (hour + 12) % 24,
                minute,
            },
            _ => self,
        }
    }

    /// The hour, the minute and, with twelve hours, the half of the day.
    pub fn create_dial(
        self,
        label: &str,
        now: Self,
        is_twelve_hour: bool,
        words: &TimeDialWords,
    ) -> DialState {
        let hours: Vec<String> = if is_twelve_hour {
            (1..=12).map(|hour: u8| hour.to_string()).collect()
        } else {
            (0..24).map(|hour| format!("{hour:02}")).collect()
        };
        let minutes = (0..60).map(|minute| format!(":{minute:02}")).collect();
        let mut wheels = vec![
            Wheel::new(hours).with_gap(0),
            Wheel::new(minutes).with_leap(MINUTE_LEAP),
        ];
        if is_twelve_hour {
            let halves = vec![words.morning.clone(), words.afternoon.clone()];
            wheels.push(Wheel::new(halves));
        }
        for (wheel, position) in wheels.iter_mut().zip(self.positions(is_twelve_hour)) {
            wheel.stand_on(position);
        }
        DialState::new(label, wheels).with_landmark(DialLandmark {
            label: words.now.clone(),
            positions: now.positions(is_twelve_hour),
        })
    }

    /// Where each wheel stands to show this.
    fn positions(self, is_twelve_hour: bool) -> Vec<usize> {
        let hour = to_position(self.hour);
        let minute = to_position(self.minute);
        if is_twelve_hour {
            // The wheel goes from 1 to 12.
            vec![(hour + 11) % 12, minute, hour / 12]
        } else {
            vec![hour, minute]
        }
    }
}

fn to_position(number: impl TryInto<usize>) -> usize {
    number.try_into().unwrap_or(0)
}
```

Create `crates/avandar-tui-widgets/src/input/time_dial.rs`:

```rust
//! A dial for a time that is not in the future.

mod clock;
mod settings;
mod wheels;

use crossterm::event::KeyEvent;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::dial::{DialOutcome, DialState, Wheel};
use crate::style::theme::Theme;
use crate::style::width::WidthLimit;
use wheels::{AgoReach, ClockReading};

pub use settings::{TimeDialMode, TimeDialSettings, TimeDialWords};

#[cfg(test)]
mod tests;

/// A dial for a time that is not in the future: how long ago, or at what time
/// of day. Tab changes between the two, and `n` goes back to now.
///
/// The dial reads no clock. The app gives it the time with
/// [`set_now`](Self::set_now), and while the dial stands on now the chosen time
/// follows.
///
/// ```
/// use avandar_tui_widgets::input::{TimeDialMode, TimeDialSettings, TimeDialState};
/// use crossterm::event::{KeyCode, KeyEvent};
/// use jiff::civil::date;
/// use jiff::tz::TimeZone;
///
/// let now = date(2026, 6, 1).at(9, 5, 0, 0).to_zoned_datetime(TimeZone::UTC)?;
/// let settings = TimeDialSettings::default().with_mode(TimeDialMode::Clock);
/// let mut dial = TimeDialState::new("When?", now, settings);
/// // From nine to ten: that was yesterday.
/// let _ = dial.handle_key(&KeyEvent::from(KeyCode::Down));
/// assert_eq!(dial.time().datetime(), date(2026, 5, 31).at(10, 5, 0, 0));
/// # Ok::<(), jiff::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct TimeDialState {
    label: String,
    now: ZonedDateTime,
    /// `mode` is the way it asks at the moment.
    settings: TimeDialSettings,
    /// `None` while it stands on now.
    chosen: Option<Timestamp>,
    /// The wheels of the chosen time. Made again after every change.
    dial: DialState,
}

/// What a key did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeDialOutcome {
    /// Nothing the dial has a use for.
    Ignored,
    /// The dial took it. It may need drawing again.
    Consumed,
    /// Another time, or the other way of asking.
    Changed,
    /// Enter.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl TimeDialState {
    /// Stands on `now`.
    #[must_use]
    pub fn new(label: impl Into<String>, now: ZonedDateTime, settings: TimeDialSettings) -> Self {
        let mut state = Self {
            label: label.into(),
            now,
            settings,
            chosen: None,
            dial: DialState::new("", Vec::new()),
        };
        state.rebuild(wheels::first_column(state.settings.mode));
        state
    }

    /// Stands on an earlier time.
    #[must_use]
    pub fn with_time(mut self, time: Timestamp) -> Self {
        self.choose(time);
        self.rebuild(self.dial.column());
        self
    }

    /// The app's clock. While the dial stands on now, the chosen time follows.
    pub fn set_now(&mut self, now: ZonedDateTime) {
        self.now = now;
        if let Some(chosen) = self.chosen {
            self.choose(chosen);
        }
        self.rebuild(self.dial.column());
    }

    /// Never later than the last `now`, never before `not_before`.
    #[must_use]
    pub fn time(&self) -> ZonedDateTime {
        self.chosen.map_or_else(
            || self.now.clone(),
            |chosen| chosen.to_zoned_datetime(self.now.time_zone().clone()),
        )
    }

    /// Whether it stands on now and moves with it.
    #[must_use]
    pub const fn is_now(&self) -> bool {
        self.chosen.is_none()
    }

    /// Reads one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> TimeDialOutcome {
        let old_time = self.time();
        let mut column = self.dial.column();
        match self.dial.handle_key(key) {
            DialOutcome::Ignored => return TimeDialOutcome::Ignored,
            DialOutcome::Consumed => return TimeDialOutcome::Consumed,
            DialOutcome::Submitted => return TimeDialOutcome::Submitted,
            DialOutcome::Cancelled => return TimeDialOutcome::Cancelled,
            DialOutcome::Jumped => self.chosen = None,
            DialOutcome::Turned { .. } => match self.settings.mode {
                TimeDialMode::Ago => self.settle_ago(column),
                TimeDialMode::Clock => self.settle_clock(column, &old_time),
            },
            DialOutcome::Switched => {
                self.settings.mode = match self.settings.mode {
                    TimeDialMode::Ago => TimeDialMode::Clock,
                    TimeDialMode::Clock => TimeDialMode::Ago,
                };
                if let Some(chosen) = self.chosen {
                    self.choose(chosen);
                }
                column = wheels::first_column(self.settings.mode);
                self.rebuild(column);
                return TimeDialOutcome::Changed;
            }
        }
        self.rebuild(column);
        if self.time() == old_time {
            TimeDialOutcome::Consumed
        } else {
            TimeDialOutcome::Changed
        }
    }

    /// The label, the five rows of the wheels, and the rule.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        self.dial.to_lines(width, theme)
    }

    /// The dial as a widget.
    #[must_use]
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a {
        self.dial.to_widget(theme)
    }

    /// Stands on `time`, or on the nearest time that can be chosen.
    fn choose(&mut self, time: Timestamp) {
        let now = self.now.timestamp();
        let mut time = self
            .settings
            .not_before
            .map_or(time, |first| time.max(first));
        let mut is_now = time >= now;
        if self.settings.mode == TimeDialMode::Ago {
            let reach = self.reach();
            time = time.max(minutes_before(now, reach.num_minutes));
            is_now |= reach.minutes_since(time, now) == 0;
        }
        self.chosen = (!is_now).then_some(time);
    }

    /// The minutes someone can go back.
    fn reach(&self) -> AgoReach {
        AgoReach::new(&self.settings, self.now.timestamp())
    }

    /// Reads the hours and the minutes that were turned to.
    fn settle_ago(&mut self, column: usize) {
        let now = self.now.timestamp();
        let reach = self.reach();
        let num_minutes = reach.minutes_since(self.chosen.unwrap_or(now), now);
        let num_minutes = reach.read_wheels(self.dial.wheels(), column, num_minutes);
        self.chosen = (num_minutes > 0).then(|| minutes_before(now, num_minutes));
    }

    /// Reads the time of day that was turned to.
    fn settle_clock(&mut self, column: usize, old_time: &ZonedDateTime) {
        let old_reading = ClockReading::from_time(old_time);
        let Some(position) = self.dial.wheels().get(column).map(Wheel::position) else {
            return;
        };
        let is_twelve_hour = self.settings.is_twelve_hour;
        let steps = old_reading.steps_to(position, column, is_twelve_hour);
        let mut reading = old_reading.turned(column, steps, is_twelve_hour);
        let mut moment = self.moment_of(reading);
        if moment == old_time.timestamp() {
            // The clock skips this hour, so the turn goes on to the next one.
            reading = reading.turned(column, steps, is_twelve_hour);
            moment = self.moment_of(reading);
        }
        let is_now = ClockReading::from_time(&self.now) == reading
            && self.now.timestamp().duration_since(moment) < SignedDuration::from_mins(1);
        self.chosen = (!is_now && moment < self.now.timestamp()).then_some(moment);
    }

    fn moment_of(&self, reading: ClockReading) -> Timestamp {
        clock::find_moment(reading.to_time(), &self.now, self.settings.not_before)
    }

    fn rebuild(&mut self, column: usize) {
        let words = &self.settings.words;
        let dial = match self.settings.mode {
            TimeDialMode::Ago => {
                let now = self.now.timestamp();
                let reach = self.reach();
                let num_minutes = reach.minutes_since(self.chosen.unwrap_or(now), now);
                reach.create_dial(&self.label, num_minutes, words)
            }
            TimeDialMode::Clock => {
                let reading = ClockReading::from_time(&self.time());
                let now = ClockReading::from_time(&self.now);
                let is_twelve_hour = self.settings.is_twelve_hour;
                reading.create_dial(&self.label, now, is_twelve_hour, words)
            }
        };
        self.dial = dial.with_switch().with_column(column);
    }
}

fn minutes_before(now: Timestamp, num_minutes: i64) -> Timestamp {
    now.saturating_sub(SignedDuration::from_mins(num_minutes))
        .unwrap_or(now)
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features && cargo test -p avandar-tui-kit --all-features --test widgets`

Expected: PASS, at least 432 unit tests, and 5 in the umbrella's `widgets`.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates
git commit -m "feat(widgets): add a dial for a time that has passed"
```

### Task 9: What every part promises

The tests so far drove one part each. These hold all of them to the same rules: a
widget draws its lines at every size and with every theme, a draw changes no
answer, the cursor is on the screen, text for a pipe is the app's own, and
`Debug` shows nothing that was typed.

**Files:**

- Create: `crates/avandar-tui-widgets/tests/input.rs`
- Modify: `crates/avandar-tui-widgets/tests/settings.rs`,
  `crates/avandar-tui-widgets/tests/redacted_debug.rs`

- [ ] **Step 1: Write the tests**

Create `crates/avandar-tui-widgets/tests/input.rs`:

```rust
//! What every part of `input` promises: its widget draws its lines and nothing
//! else, a draw changes no answer, the cursor is on the screen, and a click
//! finds what is under it.

mod support {
    pub mod drawing;
    pub mod themes;
}

use avandar_tui_widgets::Theme;
use avandar_tui_widgets::input::{
    AmountDialState, AmountNotch, AmountUnit, ChoiceState, ComposeState, ConfirmButton,
    ConfirmState, DialLandmark, DialState, Question, QuestionChoice, TextFieldState, Wheel,
};
use avandar_tui_widgets::style::WidthLimit;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use support::drawing::{assert_draws_lines, for_each_theme_and_size};

/// Plain, wide, joined, decomposed, long and empty text, and a line break.
const TEXTS: [&str; 7] = [
    "plain",
    "\u{65E5}\u{672C}\u{8A9E} text",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} family",
    "e\u{301}te\u{301} \u{1F1EB}\u{1F1F7}",
    "a text that is much longer than any of the screens here",
    "",
    "tab\tand\nbreak \u{2764}\u{FE0F}\u{200B}",
];

const fn text(index: usize) -> &'static str {
    TEXTS[index % TEXTS.len()]
}

/// The text of a line with every character it has. `to_string` leaves line
/// breaks out.
fn content(line: &Line<'_>) -> String {
    line.iter().map(|span| span.content.as_ref()).collect()
}

fn body(num_lines: usize) -> Vec<Line<'static>> {
    (0..num_lines).map(|line| Line::from(text(line))).collect()
}

fn create_field(index: usize) -> TextFieldState {
    let mut field = TextFieldState::new(text(index))
        .with_help(text(index + 1))
        .with_placeholder(text(index + 2))
        .with_text(text(index + 3));
    field.set_error(text(index + 4));
    field
}

fn create_dial(index: usize) -> DialState {
    let wheel = |num_labels: usize| Wheel::new((0..num_labels).map(|at| text(at).into()).collect());
    let landmark = DialLandmark {
        label: text(index + 1).to_owned(),
        positions: vec![1, 0, 0],
    };
    DialState::new(text(index), vec![wheel(6), wheel(index), wheel(1)])
        .with_column(index)
        .with_landmark(landmark)
        .with_trailing(text(index + 2))
        .with_hints(vec![text(index + 3).to_owned()])
}

fn create_amount_dial(index: usize) -> AmountDialState {
    let to_notch = |at: usize| AmountNotch {
        label: text(at).to_owned(),
        amount: 1.5,
    };
    let unit = AmountUnit {
        name: text(index).to_owned(),
        notches: (0..index).map(to_notch).collect(),
        leap: 0,
    };
    AmountDialState::new(text(index), vec![unit], 0, 1.0)
}

/// Checks a part that takes as many rows as it needs.
macro_rules! check_part_with_a_width {
    ($part:expr) => {{
        let part = $part;
        for_each_theme_and_size(|theme, size| {
            let area = Rect::new(0, 0, size.width, size.height);
            part.to_widget(theme).render(area, &mut Buffer::empty(area));
            if size.height < 12 {
                return;
            }
            let lines = part.to_lines(WidthLimit::Cells(size.width), theme);
            assert!(size.width > 0 || lines.is_empty());
            let height = u16::try_from(lines.len()).expect("a few rows");
            let whole = Size::new(size.width, height + 1);
            assert_draws_lines(part.to_widget(theme), &lines, whole);
        });
    }};
}

#[test]
fn a_part_with_a_width_draws_its_lines() {
    // Each of them has the texts from there on.
    for index in [2, 5] {
        check_part_with_a_width!(create_field(index));
        check_part_with_a_width!(create_field(index).with_mask('*'));
        check_part_with_a_width!(create_dial(index));
        check_part_with_a_width!(create_amount_dial(index));
    }
}

/// Checks a part that fills the size it is given. `$answer` is what a draw must
/// not change.
macro_rules! check_part_with_a_size {
    ($part:expr, $answer:expr) => {{
        let mut part = $part;
        let answer = $answer(&part);
        for_each_theme_and_size(|theme, size| {
            let lines = part.to_lines(size, theme);
            assert_eq!(lines.len(), usize::from(size.height));
            assert_draws_lines(part.to_widget_mut(theme), &lines, size);
            assert_draws_lines(part.to_widget_mut(theme), &lines, size);
            assert_eq!($answer(&part), answer);
        });
    }};
}

fn create_confirm(index: usize) -> ConfirmState<usize> {
    let button = |at: usize| ConfirmButton::new(text(at), at);
    let first = ConfirmState::new(text(index), button(0))
        .with_target(text(index + 1))
        .with_body(body(index));
    (1..=index)
        .fold(first, |dialog, at| dialog.with_button(button(at)))
        .with_focus(index)
}

fn create_choice(index: usize) -> ChoiceState<usize> {
    let choices = (0..index).map(|at| (text(at).to_owned(), at)).collect();
    let settings = ChoiceState::<usize>::default_settings()
        .with_numbers(index.is_multiple_of(2))
        .with_hint(text(index));
    let mut dialog = ChoiceState::new(text(index), choices).with_settings(settings);
    dialog.replace_body(body(index * 3));
    dialog.highlight_choice(index / 2);
    dialog
}

#[test]
fn a_part_with_a_size_draws_its_lines_and_changes_nothing_else() {
    for index in [0, 3] {
        check_part_with_a_size!(create_confirm(index), ConfirmState::focused_button);
        check_part_with_a_size!(create_choice(index), ChoiceState::highlighted_choice);
    }
    for lines in [vec![], TEXTS.to_vec()] {
        let mut message = ComposeState::from_text(lines.join("\n"));
        let text = message.text().to_owned();
        message.scroll_by(-2);
        let answer = |message: &ComposeState| (message.text().to_owned(), message.cursor());
        assert_eq!(answer(&message).0, text);
        check_part_with_a_size!(message.clone(), answer);
        for_each_theme_and_size(|_, size| {
            let area = Rect::new(3, 1, size.width, size.height);
            let position = message.cursor_position(area);
            assert_eq!(position.is_none(), area.is_empty());
            assert!(position.is_none_or(|position| area.contains(position)));
        });
    }
}

#[test]
fn a_message_of_thousands_of_lines_shows_the_few_around_its_cursor() {
    let theme = Theme::from_background(None, false);
    let size = Size::new(40, 12);
    let mut message = ComposeState::from_text("a line\n".repeat(5000));
    message.record_size(size);
    for code in [KeyCode::PageUp, KeyCode::Up, KeyCode::Backspace] {
        let _ = message.handle_key(&KeyEvent::from(code));
    }
    assert_eq!(message.to_lines(size, &theme).len(), 12);
    assert_eq!(message.scroll_by(i32::MIN), -(5000 - 12 - 1 - 1));
}

#[test]
fn natural_lines_are_the_apps_text_byte_for_byte() {
    let theme = Theme::from_background(None, false);
    for text in TEXTS {
        let field = TextFieldState::new(text)
            .with_help(text)
            .with_placeholder(text);
        let lines = field.to_lines(WidthLimit::Natural, &theme);
        assert_eq!(lines.len(), 3);
        for line in &lines {
            assert_eq!(content(line), text);
        }
        let choice = QuestionChoice {
            value: text.to_owned(),
            hint: None,
        };
        let question = Question::new("one", text)
            .with_help(text)
            .with_choices(vec![choice]);
        let lines = question.to_lines(WidthLimit::Natural, &theme);
        assert_eq!(content(&lines[0]), text);
        assert_eq!(content(&lines[2]), format!("1. {text}"));
    }
}

#[cfg(feature = "jiff")]
#[test]
fn a_time_dial_draws_its_lines() {
    use avandar_tui_widgets::input::{
        TimeDialMode, TimeDialSettings, TimeDialState, TimeDialWords,
    };

    let now = jiff::Timestamp::UNIX_EPOCH.to_zoned_datetime(jiff::tz::TimeZone::UTC);
    let words = TimeDialWords::default()
        .with_hours(TEXTS[1])
        .with_afternoon(TEXTS[2]);
    let settings = TimeDialSettings::default().with_words(words);
    for mode in [TimeDialMode::Ago, TimeDialMode::Clock] {
        let settings = settings.clone().with_mode(mode);
        check_part_with_a_width!(TimeDialState::new(TEXTS[4], now.clone(), settings));
    }
}
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
use avandar_tui_widgets::input::{LineEditor, LineOutcome, LineSettings};
```

with:

```rust
use avandar_tui_widgets::input::{
    ChoiceState, ComposeSettings, ComposeState, LineEditor, LineOutcome, LineSettings,
    QuestionWords,
};
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
    }
}
```

with:

```rust
    }
}

#[test]
fn compose_settings() {
    let defaults = ComposeSettings::default();
    assert_eq!(defaults.max_rows, 12);
    let settings = defaults.with_max_rows(2);
    assert_eq!(settings.max_rows, 2);
    let message = ComposeState::from_text("a\nb\nc").with_settings(settings);
    assert_eq!(message.wanted_rows(9), 2);
}

#[test]
fn choice_settings() {
    let settings = ChoiceState::<u8>::default_settings();
    assert_eq!(settings.marker, "› ");
    assert!(settings.should_wrap && !settings.is_numbered);
    assert_eq!(settings.hint, None);
    let w = KeyEvent::from(KeyCode::Char('w'));
    assert_eq!(settings.keys.motion_for(&w), Some(&Motion::Up(1)));
}

#[test]
fn question_words() {
    let words = QuestionWords::default();
    let defaults = [&words.skip, &words.keep, &words.enter_text, &words.clear];
    let expected = ["Skip", "Keep current value", "Enter text", "Clear value"];
    assert_eq!(defaults, expected);

    let words = words
        .with_skip("Later")
        .with_keep("As it is")
        .with_enter_text("Type it")
        .with_clear("None");
    let changed = [&words.skip, &words.keep, &words.enter_text, &words.clear];
    assert_eq!(changed, ["Later", "As it is", "Type it", "None"]);
}

#[cfg(feature = "jiff")]
#[test]
fn time_dial_settings() {
    use avandar_tui_widgets::input::{TimeDialMode, TimeDialSettings, TimeDialWords};

    let defaults = TimeDialSettings::default();
    assert_eq!(defaults.mode, TimeDialMode::Ago);
    assert_eq!(defaults.not_before, None);
    assert!(defaults.is_twelve_hour);
    assert_eq!(defaults.max_hours_ago, 23);
    let words = &defaults.words;
    let ago = [&words.now, &words.ago, &words.hours, &words.minutes];
    assert_eq!(ago, ["now", "ago", "h", "m"]);
    assert_eq!([&words.morning, &words.afternoon], ["am", "pm"]);

    let words = TimeDialWords::default()
        .with_now("a")
        .with_ago("b")
        .with_hours("c")
        .with_minutes("d")
        .with_morning("e")
        .with_afternoon("f");
    let settings = defaults
        .with_mode(TimeDialMode::Clock)
        .with_not_before(jiff::Timestamp::UNIX_EPOCH)
        .with_twelve_hours(false)
        .with_max_hours_ago(5)
        .with_words(words);
    assert_eq!(settings.mode, TimeDialMode::Clock);
    assert_eq!(settings.not_before, Some(jiff::Timestamp::UNIX_EPOCH));
    assert!(!settings.is_twelve_hour);
    assert_eq!(settings.max_hours_ago, 5);
    let words = &settings.words;
    let ago = [&words.now, &words.ago, &words.hours, &words.minutes];
    assert_eq!(ago, ["a", "b", "c", "d"]);
    assert_eq!([&words.morning, &words.afternoon], ["e", "f"]);
}
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
use avandar_tui_widgets::input::LineEditor;
```

with:

```rust
use avandar_tui_widgets::input::{
    ComposeState, LineEditor, Question, QuestionAnswer, QuestionChoice, QuestionWords,
    TextFieldState,
};
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
    texts.extend(pick_texts());
```

with:

```rust
    texts.extend(pick_texts());
    texts.extend(input_texts());
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust

fn format_both(value: &impl Debug) -> String {
```

with:

```rust

/// The parts that ask for one thing.
fn input_texts() -> Vec<(&'static str, String)> {
    let mut field = TextFieldState::new("Name")
        .with_text(MARKER)
        .with_placeholder(MARKER);
    let _ = field.handle_paste(MARKER);
    field.set_error(format!("{MARKER} is taken"));
    let mut message = ComposeState::from_text(MARKER);
    let _ = message.handle_paste(&format!("\n{MARKER}"));
    let choice = QuestionChoice {
        value: MARKER.to_owned(),
        hint: Some(MARKER.to_owned()),
    };
    let question = Question::new("name", MARKER)
        .with_help(MARKER)
        .with_choices(vec![choice])
        .with_default(MARKER);
    let select = question.to_select(&QuestionWords::default());
    vec![
        ("TextFieldState", format_both(&field)),
        ("ComposeState", format_both(&message)),
        ("Question", format_both(&question)),
        ("Value", format_both(&select.rows[0].value)),
        ("Accepted", format_both(&question.read_reply(MARKER))),
    ]
}

fn format_both(value: &impl Debug) -> String {
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
         num_visible_rows: 1, highlighted_row: Some(1), .. }"
    );
}
```

with:

```rust
         num_visible_rows: 1, highlighted_row: Some(1), .. }"
    );
}

#[test]
fn a_part_that_asks_shows_how_much_was_answered() {
    let field = TextFieldState::new("Key")
        .with_text("e\u{301}t")
        .with_mask('*');
    assert_eq!(
        format!("{field:?}"),
        "TextFieldState { label: \"Key\", num_clusters: 2, is_masked: true, \
         has_error: false, .. }"
    );
    let message = ComposeState::from_text("one\ntwo");
    assert_eq!(
        format!("{message:?}"),
        "ComposeState { num_lines: 2, num_clusters: 7, cursor: 7, .. }"
    );
    let question = Question::new("size", "Which?").with_flag("--size");
    assert_eq!(
        format!("{question:?} {:?}", QuestionAnswer::Value("xl".to_owned())),
        "Question { subject: \"size\", flag: Some(\"--size\"), num_choices: 0, \
         has_default: false, .. } Value { num_clusters: 2 }"
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, 5 tests in `input`, 15 in `settings` and 5 in `redacted_debug`.
Nothing new is written here, so they pass at once. A test that fails has found a
part that breaks a rule: fix the part.

- [ ] **Step 3: See that they can fail**

In `cursor_position` of `crates/avandar-tui-widgets/src/input/compose.rs`, put
`let row = cursor_row;` in place of the line that starts with
`let row = cursor_row -`.

Run: `cargo test -p avandar-tui-widgets --all-features --test input`

Expected: FAIL in `a_part_with_a_size_draws_its_lines_and_changes_nothing_else`.
Put the line back with `git checkout crates/avandar-tui-widgets/src/input/compose.rs`.

- [ ] **Step 4: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "test(widgets): hold every part that asks to the same rules"
```

### Task 10: Clicks

**Files:**

- Modify: `src/input/mod.rs`, `src/input/confirm.rs`, `src/input/confirm/view.rs`,
  `src/input/choice.rs`, `tests/input.rs`, all in `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

They draw a dialog, look for a label on the screen, and ask what is under its
first cell. That a click arrives at the right cell is proved for the whole crate
by `m10-widget-lab`.

In `crates/avandar-tui-widgets/tests/input.rs`, replace:

```rust
        check_part_with_a_width!(TimeDialState::new(TEXTS[4], now.clone(), settings));
    }
}
```

with:

```rust
        check_part_with_a_width!(TimeDialState::new(TEXTS[4], now.clone(), settings));
    }
}

#[cfg(feature = "mouse")]
mod clicks {
    use avandar_tui_widgets::input::{ChoiceTarget, ConfirmTarget};
    use avandar_tui_widgets::{Palette, Role};
    use ratatui_mouse::HitAreas;

    use super::*;

    const AREA: Rect = Rect::new(4, 2, 30, 9);

    #[test]
    fn a_click_on_a_button_gives_it_the_focus() {
        let theme = Theme::from_palette(Palette::NoColor);
        let mut dialog = create_confirm(4);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 20));
        dialog.to_widget_mut(&theme).render(AREA, &mut buffer);
        let mut hit_areas = HitAreas::new();
        dialog.register_hit_areas(&mut hit_areas, |target| target);
        assert!(!hit_areas.is_empty());
        for (area, target) in hit_areas.iter() {
            let ConfirmTarget::Button(button) = target else {
                panic!("{target:?} is no button");
            };
            assert_eq!(AREA.intersection(area), area);
            assert!(dialog.focus_button(*button));
            assert_eq!(dialog.focused_answer(), button);
            let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 20));
            dialog.to_widget_mut(&theme).render(AREA, &mut buffer);
            assert_eq!(buffer[area.as_position()].symbol(), "[");
        }
    }

    #[test]
    fn a_click_on_a_choice_highlights_it() {
        let theme = Theme::from_palette(Palette::Dark);
        let mut dialog = create_choice(5);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 20));
        dialog.to_widget_mut(&theme).render(AREA, &mut buffer);
        let mut hit_areas = HitAreas::new();
        dialog.register_hit_areas(&mut hit_areas, |target| target);
        assert_eq!(hit_areas.iter().count(), 5);
        for (area, target) in hit_areas.iter() {
            let ChoiceTarget::Choice(choice) = target else {
                panic!("{target:?} is no choice");
            };
            assert!(dialog.highlight_choice(*choice));
            let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 20));
            dialog.to_widget_mut(&theme).render(AREA, &mut buffer);
            let accent = theme.selected_over(theme.style(Role::Accent));
            let first = &buffer[area.as_position()];
            assert_eq!((first.symbol(), Some(first.fg)), ("›", accent.fg));
        }
        // Lines have no place on a screen.
        dialog.record_size(AREA.as_size());
        let mut hit_areas = HitAreas::new();
        dialog.register_hit_areas(&mut hit_areas, |target| target);
        assert!(hit_areas.is_empty());
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features --test input`

Expected: FAIL with `error[E0432]: unresolved imports` for `ChoiceTarget` and
`ConfirmTarget`.

- [ ] **Step 3: Hand out the areas**

The choices are recorded by the core of the lists already. The buttons are
recorded here, with and without the feature.

In `crates/avandar-tui-widgets/src/input/confirm/view.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::layout::{Rect, Size};
```

In `crates/avandar-tui-widgets/src/input/confirm/view.rs`, replace:

```rust
    Size::new(width, height.min(available.height))
```

with:

```rust
    Size::new(width, height.min(available.height))
}

/// Where each button is that a draw in `area` shows.
pub fn button_areas<A>(state: &ConfirmState<A>, area: Rect) -> Vec<(Rect, usize)> {
    let num_text_rows = text_rows(state, area.width, &NO_COLOR).len();
    let layout = split_rows(state, num_text_rows, area.as_size());
    let shown = layout.first_button_row..layout.first_button_row + layout.num_button_rows;
    // Everything on the screen fits in the area.
    let to_cells = |cells: usize| u16::try_from(cells).unwrap_or(u16::MAX);
    let places = layout.places.iter().enumerate();
    places
        .filter(|(_, place)| shown.contains(&place.row) && place.width > 0)
        .map(|(button, place)| {
            let row = layout.num_text_rows + place.row - shown.start;
            let x = area.x + to_cells(place.column);
            let y = area.y + to_cells(row);
            (Rect::new(x, y, to_cells(place.width), 1), button)
        })
        .collect()
```

In `crates/avandar-tui-widgets/src/input/confirm.rs`, replace:

```rust
use crate::draw::LinesWidget;
```

with:

```rust
use crate::draw::{DrawnAreas, LinesWidget};
```

In `crates/avandar-tui-widgets/src/input/confirm.rs`, replace:

```rust
    focus: usize,
```

with:

```rust
    focus: usize,
    /// The buttons on the screen.
    drawn_buttons: DrawnAreas<usize>,
```

In `crates/avandar-tui-widgets/src/input/confirm.rs`, replace:

```rust
    Cancelled,
```

with:

```rust
    Cancelled,
}

/// What is under the pointer in a confirmation.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmTarget {
    /// A button, counted from the left.
    Button(usize),
```

In `crates/avandar-tui-widgets/src/input/confirm.rs`, replace:

```rust
            focus: 0,
```

with:

```rust
            focus: 0,
            drawn_buttons: DrawnAreas::new(),
```

In `crates/avandar-tui-widgets/src/input/confirm.rs`, replace:

```rust
        LinesWidget(move |area: Rect| self.to_lines(area.as_size(), theme))
```

with:

```rust
        LinesWidget(move |area: Rect| {
            let areas = view::button_areas(self, area);
            self.drawn_buttons.replace(areas);
            self.to_lines(area.as_size(), theme)
        })
    }

    /// Adds the area of every button of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(ConfirmTarget) -> T,
    ) {
        self.drawn_buttons
            .register(hit_areas, |button| to_target(ConfirmTarget::Button(button)));
```

In `crates/avandar-tui-widgets/src/input/choice.rs`, replace:

```rust
    Cancelled,
```

with:

```rust
    Cancelled,
}

/// What is under the pointer in a choice dialog.
#[cfg(feature = "mouse")]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceTarget {
    /// A choice, counted from the top.
    Choice(usize),
```

In `crates/avandar-tui-widgets/src/input/choice.rs`, replace:

```rust
    }
}
```

with:

```rust
    }

    /// Adds the area of every choice of the last draw.
    #[cfg(feature = "mouse")]
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut ratatui_mouse::HitAreas<T>,
        mut to_target: impl FnMut(ChoiceTarget) -> T,
    ) {
        self.list
            .register_hit_areas(hit_areas, |choice| to_target(ChoiceTarget::Choice(choice)));
    }
}
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub use choice::{ChoiceOutcome, ChoiceState};
pub use compose::{ComposeOutcome, ComposeSettings, ComposeState};
```

with:

```rust
#[cfg(feature = "mouse")]
pub use choice::ChoiceTarget;
pub use choice::{ChoiceOutcome, ChoiceState};
pub use compose::{ComposeOutcome, ComposeSettings, ComposeState};
#[cfg(feature = "mouse")]
pub use confirm::ConfirmTarget;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, at least 432 unit tests and 7 in `input`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): say where the buttons and choices of a dialog are"
```

### Task 11: Finish

**Files:**

- Modify: `crates/avandar-tui-widgets/src/lib.rs`,
  `crates/avandar-tui-widgets/src/input/mod.rs`,
  `crates/avandar-tui-widgets/README.md`, `README.md`, `docs/widgets.md`,
  `docs/architecture.md`
- Delete: `docs/plans/m12-fields.md`

- [ ] **Step 1: Write the docs**

The table of families in `docs/architecture.md` gets `input` in two rows. The line
editor is below the palette and the lists, which type into it. The parts of this
slice are above them.

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
//! Parts that take what a person types.
```

with:

```rust
//! Parts that ask a person for something.
//!
//! | Part | Asks for |
//! | --- | --- |
//! | [`TextFieldState`] | A line of text, with a label and an error |
//! | [`ComposeState`] | A message of several lines |
//! | [`ConfirmState`] | One of two to four answers, side by side |
//! | [`ChoiceState`] | One of a list of choices, below text to read |
//! | [`DialState`] | A value from each of its wheels |
//! | [`AmountDialState`] | An amount, in one of several units |
//! | `TimeDialState`, with the feature `jiff` | When something happened |
//!
//! [`Question`] is what a program needs to know, however it can ask.
//! [`LineEditor`] is the line of text every field here is built on.
//!
//! Each part answers what a key did, and keeps what was typed or turned until
//! the app is done with it. None of them saves anything.
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! Alt keys and an app's key layers. [`input`] has a line of text being typed.
//! `command` also has a palette, and an app's shortcuts as one table that its
//! footer, its help window and its tests are made from.
```

with:

```rust
//! Alt keys and an app's key layers. It also has a palette, and an app's
//! shortcuts as one table that its footer, its help window and its tests are made
//! from.
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//!
//! With the `tree` feature, `tree` shows files from a list of paths, and with
```

with:

```rust
//!
//! [`input`] asks for something: a line of text, a message, an answer to a
//! question, an amount. With the `jiff` feature it also asks for a time.
//!
//! With the `tree` feature, `tree` shows files from a list of paths, and with
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! With the `mouse` feature, the tabs, the palette, the lists and the tree say
//! where each of their rows and labels is on the screen.
```

with:

```rust
//! With the `mouse` feature, the tabs, the palette, the lists, the dialogs and
//! the tree say where each of their rows and labels is on the screen.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
- `input`: a line of text being typed.
```

with:

```markdown
- `input`: a line of text being typed, fields and messages, confirmations, dials
  for amounts and times, and questions that can also be asked without a screen.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
and `register_hit_areas` on the tabs, the palette, the lists and the tree: where
each tab and each row is on the screen. The umbrella turns it on when both its
`mouse` and its `widgets` are on.
```

with:

```markdown
and `register_hit_areas` on the tabs, the palette, the lists, the dialogs and the
tree: where each tab, row and button is on the screen. The umbrella turns it on
when both its `mouse` and its `widgets` are on.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
| `tree-walk` | `tree`, and the walk over the disk | `walkdir` |
```

with:

```markdown
| `tree-walk` | `tree`, and the walk over the disk | `walkdir` |
| `jiff` | The dial that asks for a time | `jiff`, without its time zones: the app chooses where those come from |
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown

## License
```

with:

````markdown

## Asking for something

A question is data too. An app shows it as a prompt or a field, a script gets a
line of text read against it, and where nobody can answer it says which flag was
missing.

```rust
use avandar_tui_widgets::input::{
    Question, QuestionAnswer, QuestionChoice, QuestionReply, QuestionWords,
};
use avandar_tui_widgets::pick::{SelectOutcome, SelectState};
use crossterm::event::{KeyCode, KeyEvent};

let sizes = ["small", "large"].map(|size| QuestionChoice {
    value: size.to_owned(),
    hint: None,
});
let question = Question::new("size", "Which size?")
    .with_flag("--size")
    .with_choices(sizes.to_vec());

// On a screen.
let mut prompt = SelectState::new(question.to_select(&QuestionWords::default()));
let _ = prompt.handle_key(&KeyEvent::from(KeyCode::Down));
let large = QuestionAnswer::Value("large".to_owned());
let outcome = prompt.handle_key(&KeyEvent::from(KeyCode::Enter));
assert!(outcome == SelectOutcome::Chosen { row: 1, value: large });

// From a line of input, by its value or its number.
assert!(question.read_reply("2\n") == QuestionReply::Accepted("large".to_owned()));

// When nobody can answer.
let message = question.no_terminal_message();
assert!(message.starts_with("no size: pass --size"));
```

## License
````

In `README.md`, replace:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets`, with `clap`, `fuzzy`, `tree` and `tree-walk` for more | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals, a status line, menus and lists to choose from, a fuzzy picker, and a tree of files |
```

with:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets`, with `clap`, `fuzzy`, `tree`, `tree-walk` and `jiff` for more | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals, a status line, menus and lists to choose from, a fuzzy picker, a tree of files, fields, confirmations and dials |
```

Run `grep -c 'except flags' README.md` and require exactly `1`.

In `docs/widgets.md`, replace:

```markdown

## The mouse
```

with:

```markdown

## Asking for something

The rest of `input` asks a person for one thing each. A part keeps what was
typed or turned, says what a key did, and leaves saving to the app.

| Part | Asks for |
| --- | --- |
| `TextFieldState` | A line of text, with a label, help and an error |
| `ComposeState` | A message of several lines |
| `ConfirmState` | One of two to four answers, side by side |
| `ChoiceState` | One of a list of choices, below text to read first |
| `DialState` | A value from each of its wheels |
| `AmountDialState` | An amount, in one of several units |
| `TimeDialState`, with the feature `jiff` | When something happened |

- **Enter answers once.** A held Enter, Esc or letter of a button does nothing,
  so the key that opened a dialog does not answer it.
- **Esc and Ctrl+C** come back as `Cancelled`. Ctrl+D does too, in the parts that
  are typed into and in the dials.
- **In a small window** the thing that is asked about gives way last: the field,
  the row of the cursor, the button with the focus, the values of a dial.

### Fields and messages

A `TextFieldState` shows an error under the field until the next edit. A
validator is asked on Enter. A check that needs the app, a name that is taken
for one, runs after `Submitted`, and `set_error` shows what it found. With
`with_mask` no character of the text is drawn. The memory it was in is not wiped.

In a `ComposeState` Enter sends and two keys start a new line, Alt+Enter and
Ctrl+J. Some terminals send a plain Enter for Alt+Enter, so a hint names both.
Up and Down move by the rows on the screen, and keep the column. A step by a
character or a word goes on in the next line at the end of one. `wanted_rows` is
the height for the text, up to `max_rows`.

### Confirmations and choices

`ConfirmState::yes_no` puts the focus on the answer that does no harm. What the
answer applies to is part of the dialog, as its target. The app reads it from
there and not from what is selected by the time someone answers.

Left and Right go from button to button as drawn. When the buttons do not fit
beside each other, they go on in another row.

`ChoiceState` is for a decision that takes some reading. Page Up and Page Down
scroll the text, and every other motion is about the choices. `replace_body` and
`replace_choices` let a dialog go on to its next step while it is open.

### Questions

A `Question` is what a program needs to know. How it asks depends on where it
runs:

| Where | How |
| --- | --- |
| A screen | `to_select`, or `to_text_field` when any text will do |
| Lines in, lines out | `to_lines` prints it, and `read_reply` reads the answer: a value, a number, or nothing for the default |
| Nobody is there | `no_terminal_message` names what is missing and the flag that gives it |

### Dials

A dial asks for a number without a keyboard full of digits. Each wheel shows the
values around its own.

| Key | Does |
| --- | --- |
| Up and Down, k and j, w and s | Turns a wheel by one |
| The same with Shift, Page Up, Page Down | Turns it by its leap |
| Left and Right, h and l, a and d | Goes to another wheel |
| `n` | Goes to the landmark, if the dial has one |
| Tab | Says `Switched`, in a dial that has another way to ask |

`AmountDialState` has one wheel and a list of units. The amount is kept in one
measure that all units share, so going to another unit and back changes nothing.

`TimeDialState` asks how long ago, or at what time, and Tab goes from one to the
other. It never answers with a time that is still to come. The landmark is now,
and while the dial stands on it, it moves with the clock the app gives it in
`set_now`. A time that the change to summer time skips is stepped over. Of one
that comes twice, it is the later one that has passed.

The app says which time zone now is in. The crate brings no time zones: an app
turns on the features of `jiff` it needs.

## The mouse
```

In `docs/widgets.md`, replace:

```markdown
| The lists of `pick` | `MenuTarget::Row(row)` and so on, one type for each | The same two |
```

with:

```markdown
| The lists of `pick` | `MenuTarget::Row(row)` and so on, one type for each | The same two |
| `ConfirmState` | `ConfirmTarget::Button(button)` | `focus_button(button)`, and the button's answer when a click is to answer |
| `ChoiceState` | `ChoiceTarget::Choice(choice)` | `highlight_choice(choice)`, and `apply(Motion::Open)` when a click is to choose |
```

In `docs/architecture.md`, replace:

```markdown
| `walkdir` | Listing what is below a directory, enabled only by the widgets crate's `tree-walk` feature. |
```

with:

```markdown
| `walkdir` | Listing what is below a directory, enabled only by the widgets crate's `tree-walk` feature. |
| `jiff` | Times with a time zone, enabled only by the widgets crate's `jiff` feature. Without the time zones it can bundle: the app turns those on if it wants them. |
```

In `docs/architecture.md`, replace:

```markdown
| `input` | A line of text being typed |
```

with:

```markdown
| `input::line` | A line of text being typed |
```

In `docs/architecture.md`, replace:

```markdown
| `tree` | A tree of files, and the walk that reads its entries |
```

with:

```markdown
| `tree` | A tree of files, and the walk that reads its entries |
| `input`, the rest | Fields, messages, confirmations, questions and dials |
```

In `docs/architecture.md`, replace:

```markdown

A part that is clicked also remembers where it drew each of its things, in
```

with:

```markdown

The parts of `input` that ask for something are built on what is above them: a
field on the line editor, the choice dialog on the core of the lists, a question
on the selection prompt. The amount dial and the time dial are a `DialState` with
a meaning for its wheels, which they make again when that meaning changes. No part
reads a clock: the app gives the time dial its now.

A part that is clicked also remembers where it drew each of its things, in
```

In `docs/architecture.md`, replace:

```markdown
| `ratatui-mouse` | `HitAreas`, behind the feature `mouse`. The tabs, the palette, the lists and the tree add where their labels and rows are. |
```

with:

```markdown
| `ratatui-mouse` | `HitAreas`, behind the feature `mouse`. The tabs, the palette, the lists, the dialogs and the tree add where their labels, buttons and rows are. |
```

In `docs/architecture.md`, replace:

```markdown
| `walkdir` | Reading directories, behind the feature `tree-walk`. |
```

with:

```markdown
| `walkdir` | Reading directories, behind the feature `tree-walk`. |
| `jiff` | The time dial, behind the feature `jiff`. Its `ZonedDateTime` and `Timestamp` are in public signatures. |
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
lints with Rust 1.88, the other two with stable. The crate has at least 432 unit tests
and 38 doc tests. Fix what they report, then run all of them again.

- [ ] **Step 3: Know why no terminal layer runs**

These parts read keys `m10-keys` proved, among them Alt+Enter, Ctrl+J and a paste
of two lines. They draw glyphs `m4-style` measured, and hand out areas the way
`m10-widget-lab` clicked them. Layers 3 to 7 have nothing new to prove here.
`m12-form` runs all of them for the whole crate.

- [ ] **Step 4: Delete this plan and commit**

```sh
git rm docs/plans/m12-fields.md
git add README.md docs crates/avandar-tui-widgets
git commit -m "docs(widgets): describe the parts that ask for something"
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.
