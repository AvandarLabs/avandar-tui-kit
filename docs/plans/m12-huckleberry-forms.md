# `m12-huckleberry-forms` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** huckleberry-cli's forms run on the toolkit's form engine, in the shell
and outside it, and its own engine is gone.

**Architecture:** `FormState` of the toolkit holds the order of the questions,
Back, Home, what was typed before and why an answer was refused. A command keeps
its model: which questions, what an answer means, and what is sent. A question
is a `Page` of this app: one control, a few words above it and the keys below.
The controls are thin adapters over the parts the app has already: `Field`, the
numbered `SelectState`, `Browser`, `AmountDialState`, and `DialState` for a time
and for a measurement, which stay the app's own controls. `runner.rs` asks the
same form outside the shell, and `inline.rs` draws it there.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, jiff 0.2, tokio
1, and `avandar-tui-kit` with the features it already has, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M12](../specs/roadmap.md#m12-widgets-input),
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose),
[forms](../specs/avandar-tui-widgets.md#forms) and
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m12-huckleberry-dials`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/prompt/dial/amount.rs \| grep -c "AmountDialState"` | `1` or more |
| `m12-form` in the toolkit, at the commit the app is pinned to | `cargo doc -p avandar-tui-widgets --no-deps && ls target/doc/avandar_tui_widgets/input \| grep -E "Form(State\|Model\|Settings)"` | `struct.FormSettings.html`, `struct.FormState.html` and `trait.FormModel.html` |
| The app passes at its base | `git switch -c feat/toolkit-forms origin/feat/toolkit && cargo test --locked` | 1,436 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The app's `FormModel` is the only engine of a form | `grep -rn "trait FormModel\|impl FormModel for" src \| cut -d: -f1 \| sort -u` | A form of its own elsewhere moves the same way in Task 4. |
| Every form is opened by `create_prepared` or by `prompt::flow::runner` | `grep -rn "FormState::create_form" src` | Open the other ones with `flow::open`. |
| A listing keeps a filter that somebody typed, and `clear_filter` drops it | `grep -n "pub fn clear_filter\|pub const fn is_searching" src/listing/browser.rs` | `tests/listing_search.rs` says what a listing in a form owes. Meet it with what is there. |
| `Input` is what every reader of keys hands on | `grep -n "pub enum Input" -A6 src/prompt/host.rs` | Take what `flow::apply` matches on from there. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::input
pub trait FormModel {
    type View: Clone + Ord;
    type Value;
    type Context;
    type Output;
    fn route(&self) -> Vec<Self::View>;
    fn create_control(&self, view: &Self::View, context: &Self::Context) -> Box<dyn Control<Self::Context, Self::Value>>;
    fn accept(&mut self, view: &Self::View, value: Self::Value, context: &Self::Context) -> Result<(), String>;
    fn view_after(&self, view: &Self::View) -> Option<Self::View>;
    fn output(&self, context: &Self::Context) -> Result<Self::Output, String>;
}
pub trait Control<C, V> {
    fn handle_key(&mut self, key: &KeyEvent, context: &C) -> ControlOutcome<V>;
    fn handle_paste(&mut self, text: &str, context: &C) -> ControlOutcome<V>;
    fn wants_key(&self, key: &KeyEvent) -> bool;
    fn refresh(&mut self, context: &C);
    fn record_size(&mut self, size: Size);
    fn cursor_position(&self, area: Rect) -> Option<Position>;
    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}
pub enum ControlOutcome<V> { Ignored, Consumed, Submitted(V), Back, Failed(String), Cancelled }
pub enum FormOutcome<O> { Ignored, Consumed, Moved, Suspended, WentHome, Cancelled, Completed(O) }
pub enum FormMotion { Back, Home, Cancel }

impl FormSettings {
    pub fn with_keys(self, keys: MotionTable<FormMotion>) -> Self;
}
impl<M: FormModel> FormState<M> {
    pub fn new(model: M, context: &M::Context) -> Self;
    pub fn with_settings(self, settings: FormSettings) -> Self;
    pub const fn model(&self) -> &M;
    pub fn view(&self) -> Option<&M::View>;
    pub fn error(&self) -> Option<&str>;
    pub fn handle_key(&mut self, key: &KeyEvent, context: &M::Context) -> FormOutcome<M::Output>;
    pub fn handle_paste(&mut self, text: &str, context: &M::Context) -> FormOutcome<M::Output>;
    pub fn refresh(&mut self, context: &M::Context);
    pub fn record_size(&mut self, size: Size);
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}
```

A `Control` has more methods, with answers of their own, that this app does not
need: `answer_accepted`, `next_deadline` and `tick`.

### Produces

```rust
// src/prompt/flow/mod.rs
pub use avandar_tui_kit::widgets::input::{FormModel, FormOutcome, FormState};
pub struct FormContext { pub now: f64 }
pub trait Questions: FormModel<View = ViewId, Value = Answer, Context = FormContext> {}
pub type Answer = Result<FormValue, String>;
pub type BoxedControl = Box<dyn Control<FormContext, Answer>>;

pub fn open<Model: Questions>(model: Model, now: f64) -> FormState<Model>;
pub fn apply<Model: Questions>(form: &mut FormState<Model>, input: &Input, now: f64) -> FormOutcome<Model::Output>;
pub fn draw<Model: Questions>(form: &mut FormState<Model>, now: f64, size: Size, theme: Theme) -> Vec<Line<'static>>;
pub fn to_control(model: &impl Questions, view: &ViewId, page: Result<Page>) -> BoxedControl;
pub fn keep(answer: Answer, keep: impl FnOnce(FormValue) -> Result<()>) -> Result<(), String>;
pub fn in_words<T>(result: Result<T>) -> Result<T, String>;

impl Page {
    pub fn create_listing(title: &str, columns: &'static [Column], rows: Vec<Row>, selected: Option<&str>) -> Self;
    pub fn create_choices(label: impl Into<String>, rows: Vec<(String, FormValue)>, default: usize) -> Self;
    pub fn create_named_choices(label: &str, values: &[(&str, &str)], default: usize) -> Self;
    pub fn create_text(label: impl Into<String>, text: &str) -> Self;
    pub fn create_secret(label: impl Into<String>, text: &str) -> Self;
    pub fn create_time(label: impl Into<String>, time: TimeState) -> Self;
    pub fn create_event_time(label: &str, calendar: &Calendar, at: Option<f64>, now: f64) -> Self;
    pub fn create_amount(label: &str, units: Units, amount: Option<f64>, can_be_zero: bool) -> Self;
    pub fn create_measurement(measurement: MeasurementState) -> Self;
    pub fn with_notice(self, text: String, tone: Tone) -> Self;
    pub fn with_live_notice(self, say: impl Fn(f64) -> String + 'static, tone: Tone) -> Self;
    pub fn with_leaving_answer(self, answer: FormValue) -> Self;
}
impl<T: Copy> Shared<T> { pub fn new(value: T) -> Self; pub fn get(&self) -> T; pub fn set(&self, value: T); }

// src/prompt/flow/runner.rs
pub fn read<Model: Questions>(model: Model, now: f64, theme: Theme) -> Result<Model::Output>;
pub fn collect<Model: Questions>(form: FormState<Model>, theme: Theme) -> Result<Model::Output>;

// src/prompt/inline.rs
pub(super) struct Sheet { /* private */ }
impl Sheet {
    pub fn draw(&mut self, output: &mut impl Write, lines: &[Line<'_>], cursor: Option<Position>, theme: Theme) -> Result<()>;
    pub fn leave(&self, output: &mut impl Write) -> Result<()>;
}
```

`tui::run` is a plain function now. Gone: `flow::{fields, listing, model, view,
volume}` with the app's own `FormModel`, `FormState`, `FormEvent`, `View`,
`Control` and `ControlEvent`.

## Files

This slice deletes `src/prompt/flow/fields.rs`, `src/prompt/flow/listing.rs`,
`src/prompt/flow/model.rs`, `src/prompt/flow/view.rs` and
`src/prompt/flow/volume.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/prompt/flow/value.rs` | create | What the pages of a form are called, and what they answer |
| `src/prompt/flow/page.rs` | create | One question in this app's frame |
| `src/prompt/flow/choice.rs`, `src/prompt/flow/text.rs`, `src/prompt/flow/amount.rs`, `src/prompt/flow/entry.rs` | create | Numbered answers, a typed answer, an amount and the list of entries, each as a control |
| `src/prompt/flow/shared.rs` | create | An answer that another page of the same form depends on |
| `src/prompt/flow/form.rs` | create | A form with this app's keys, clock and look |
| `src/prompt/flow/refusal.rs` | create | A question that cannot be shown |
| `src/prompt/flow/time.rs`, `src/prompt/flow/measurement.rs` | change | The app's own controls |
| `src/prompt/flow/mod.rs`, `src/prompt/flow/runner.rs` | change | What a form is made of, and asking one outside the shell |
| `src/prompt/flow/model.rs`, `src/prompt/flow/view.rs`, `src/prompt/flow/volume.rs`, `src/prompt/flow/fields.rs`, `src/prompt/flow/listing.rs` | delete | The engine and the controls it had |
| `src/prompt/inline.rs` | create | Lines that are drawn over themselves, and where their cursor is |
| `src/prompt/mod.rs`, `src/prompt/field.rs`, `src/listing/browser.rs`, `src/theme.rs` | change | What the controls use |
| `src/commands/delete_form.rs`, `src/commands/diaper_form.rs`, `src/commands/diaper_form/questions.rs`, `src/commands/edit/retained.rs`, `src/commands/edit/retained/entry.rs`, `src/commands/edit/retained/foods.rs`, `src/commands/edit/retained/questions.rs`, `src/commands/feed/bottle_form.rs`, `src/commands/feed/nursing_form.rs`, `src/commands/feed/solids_form.rs`, `src/commands/growth_form.rs`, `src/commands/pump/form.rs`, `src/commands/pump/form/questions.rs`, `src/commands/sleep_form.rs`, `src/commands/utility_form.rs`, `src/commands/utility_form/child.rs`, `src/commands/utility_form/login.rs`, `src/commands/utility_form/settings.rs`, `src/setup/form.rs` | change | The models, on the toolkit's trait |
| `src/commands/mod.rs`, `src/commands/diaper.rs`, `src/commands/prepared/mod.rs`, `src/commands/prepared/forms.rs`, `src/tui/mod.rs`, `src/tui/forms.rs`, `src/tui/job.rs`, `src/tui/job/work.rs` | change | A form stays on the thread that draws it |
| `src/commands/edit/form.rs`, `src/commands/prepared/tests/*.rs`, `tests/form_*.rs`, `tests/listing_search.rs`, `tests/menu_choices.rs`, `tests/support/prompt_driver.rs` | change | Their tests |
| `tests/form_pages.rs`, `tests/form_refusals.rs` | create | What a page does with a key, and what a refused answer looks like |
| `docs/architecture.md`, `docs/decisions.md`, `docs/nomenclature.md`, `docs/tui.md` | change | Whose the forms are |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Back-and-forth form engine | `FormState` and `FormModel` |
| Form controls | `Control`, over the parts that earlier slices took. The time and the measurement stay here, on `DialState`. |
| Inline prompts | `src/prompt/inline.rs` stays here: a prompt is drawn on the lines after the cursor, which no part of the toolkit does. |

## Rules for this slice

- **The questions do not change**: their order, their words, the answers they
  open on, and what each command sends.
- **Coming back finds everything**: the answer, the half typed text, the row and
  the filter of a list.
- **What a list in a form does stays.** Every assertion of
  `tests/listing_search.rs` is as it was. Only the code that opens the form
  changes there, and one test is added.
- **Left and Esc count alone.** With Shift or Alt they do nothing in a form,
  also on a dial past its first column and in a list with a filter. The app says
  so before the control sees the key, because a dial and a list bind them.
- **A held key moves, turns, types and deletes.** It never answers, goes back or
  goes home.
- **A reason stays** until a key does something. A key that does nothing, a
  release and a new drawing leave it there.
- **A question that cannot be shown** says why. Enter cannot answer it, and
  Left alone goes back.
- **The cursor** stands where letters are typed, outside the shell. It is hidden
  on a menu and on a dial, and comes back below the form however it ends.
- **A form is not `Send`.** It is opened on the thread that draws it. What needs
  the network runs as a task.
- `src/prompt/time.rs` and what is recorded do not change. In a pipe nothing
  changes, and neither does an exit code or what a command says without a
  terminal.

---

### Task 1: The pages of a form

The new controls come first, beside the old ones. Nothing asks with them yet.

**Files:**

- Create: `src/prompt/flow/value.rs`, `src/prompt/flow/page.rs`,
  `src/prompt/flow/choice.rs`, `src/prompt/flow/text.rs`,
  `src/prompt/flow/amount.rs`, `src/prompt/flow/shared.rs`
- Change: `src/prompt/flow/mod.rs`, `src/prompt/flow/model.rs`,
  `src/prompt/flow/time.rs`, `src/prompt/flow/measurement.rs`, `src/theme.rs`
- Test: `tests/form_pages.rs`

- [ ] **Step 1: Write the failing tests**

Create `tests/form_pages.rs`:

```rust
//! One page of a form: what it asks with, what it answers, and what is drawn
//! around it.
use app::{
    cli::{System, Units},
    domain::Calendar,
    prompt::{
        dial::time::{Mode, Opening},
        flow::{
            Answer, FormContext, FormValue, Page, Shared,
            measurement::{Dimension, MeasurementState},
            time::TimeState,
        },
    },
    theme::{Theme, Tone},
};
use avandar_tui_kit::widgets::input::{Control, ControlOutcome};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};

const NOW: f64 = 2_000_000.0;
const SIZE: Size = Size::new(60, 12);

fn press(page: &mut Page, code: KeyCode) -> ControlOutcome<Answer> {
    page.handle_key(&KeyEvent::from(code), &FormContext { now: NOW })
}

/// The answer of Enter. A page that does not answer fails the test.
#[track_caller]
fn enter(page: &mut Page) -> Answer {
    match press(page, KeyCode::Enter) {
        ControlOutcome::Submitted(answer) => answer,
        _ => panic!("Enter answers"),
    }
}

fn type_text(page: &mut Page, text: &str) {
    for letter in text.chars() {
        assert!(matches!(
            press(page, KeyCode::Char(letter)),
            ControlOutcome::Consumed
        ));
    }
}

fn shown_at(page: &mut Page, now: f64, size: Size) -> Vec<String> {
    page.refresh(&FormContext { now });
    page.record_size(size);
    let lines = page.to_lines(size, &Theme::dark(false).shared());
    lines.iter().map(ToString::to_string).collect()
}

fn shown(page: &mut Page) -> Vec<String> {
    shown_at(page, NOW, SIZE)
}

fn weight(system: &Shared<System>) -> Page {
    let weight = MeasurementState::create_measurement(
        "Weight?",
        Some(4.5),
        System::Metric,
        Dimension::Weight,
        true,
    );
    Page::create_measurement(weight.following(system.clone()))
}

#[test]
fn a_choice_answers_what_its_row_means_and_takes_only_the_rows_it_needs() {
    let mut page =
        Page::create_named_choices("Which side?", &[("left", "Left"), ("right", "Right")], 0);
    let lines = shown(&mut page);
    assert_eq!(lines[0], "Which side?");
    assert_eq!(
        lines.last().map(String::as_str),
        Some("← h/a back · Enter set · Esc home")
    );
    assert!(lines.len() < usize::from(SIZE.height), "{lines:?}");
    let _ = press(&mut page, KeyCode::Down);
    assert!(enter(&mut page) == Ok(FormValue::Choice("right".into())));
}

#[test]
fn letters_are_typed_and_left_is_left_to_the_form() {
    let mut page = Page::create_text("Anything to note?", "");
    for letter in ['h', 'A'] {
        assert!(page.wants_key(&KeyEvent::from(KeyCode::Char(letter))));
    }
    let leave = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(!page.wants_key(&leave));
    assert!(!page.wants_key(&KeyEvent::from(KeyCode::Left)));
    type_text(&mut page, "a hat");
    let context = FormContext { now: NOW };
    let _ = page.handle_paste("\nand shoes", &context);
    assert!(enter(&mut page) == Ok(FormValue::Text("a hatand shoes".into())));
    assert_eq!(shown(&mut page)[2], "← back · Enter set · Esc home");
}

#[test]
fn a_secret_never_shows() {
    let mut page = Page::create_secret("Password?", "hunter2");
    let lines = shown(&mut page);
    assert_eq!(lines[1], "> *******");
    assert!(enter(&mut page) == Ok(FormValue::Text("hunter2".into())));
}

#[test]
fn words_above_a_question_wrap_and_the_cursor_moves_down_with_it() {
    let page = Page::create_text("When?", "1pm");
    let words = "About to change a sleep that has been running";
    let mut page = page.with_notice(words.into(), Tone::Muted);
    let lines = shown_at(&mut page, NOW, Size::new(30, 12));
    assert_eq!(lines[2..4], ["When?", "> 1pm"]);
    assert!(lines[..2].join(" ").contains("has been running"));
    let area = Rect::new(4, 1, 30, 12);
    assert_eq!(page.cursor_position(area), Some(Position::new(9, 4)));
}

#[test]
fn words_that_depend_on_the_time_are_said_again() {
    let page = Page::create_named_choices("Keep it?", &[("yes", "Yes")], 0);
    let mut page = page.with_live_notice(|now| format!("It has run {now} s."), Tone::Attention);
    assert_eq!(shown_at(&mut page, 60.0, SIZE)[0], "It has run 60 s.");
    assert_eq!(shown_at(&mut page, 90.0, SIZE)[0], "It has run 90 s.");
}

#[test]
fn a_no_to_the_whole_thing_leaves_the_form() {
    let answers = [("no", "No"), ("yes", "Yes")];
    let page = Page::create_named_choices("Delete it?", &answers, 0);
    let mut page = page.with_leaving_answer(FormValue::Choice("no".into()));
    let left = press(&mut page, KeyCode::Enter);
    assert!(matches!(left, ControlOutcome::Cancelled));
    let _ = press(&mut page, KeyCode::Down);
    assert!(enter(&mut page) == Ok(FormValue::Choice("yes".into())));
}

#[test]
fn a_page_that_cannot_be_made_says_why() {
    let mut page = Page::boxed(Err(anyhow::anyhow!("that entry is gone")));
    page.record_size(SIZE);
    let lines = page.to_lines(SIZE, &Theme::dark(false).shared());
    assert_eq!(lines[0].to_string(), "that entry is gone");
    let context = FormContext { now: NOW };
    let outcome = page.handle_key(&KeyEvent::from(KeyCode::Enter), &context);
    assert!(matches!(outcome, ControlOutcome::Ignored));
}

#[test]
fn a_typed_number_goes_over_to_units_that_are_chosen_later() {
    let system = Shared::new(System::Metric);
    let mut page = weight(&system);
    assert_eq!(
        shown(&mut page)[..2],
        ["Weight? In kilograms. Leave empty to skip.", "> 4.5"]
    );
    system.set(System::Imperial);
    let lines = shown(&mut page);
    assert_eq!(lines[0], "Weight? In pounds. Leave empty to skip.");
    assert!(lines[1].starts_with("> 9.92"), "{lines:?}");
    assert!(enter(&mut page) == Ok(FormValue::Number(4.5)), "to the bit");
}

#[test]
fn a_text_that_is_no_number_keeps_the_units_it_was_typed_in() {
    let system = Shared::new(System::Metric);
    let mut page = weight(&system);
    type_text(&mut page, "x");
    system.set(System::Imperial);
    assert_eq!(
        shown(&mut page)[..2],
        ["Weight? In kilograms. Leave empty to skip.", "> 4.5x"]
    );
    assert!(enter(&mut page) == Err("`4.5x` is not a number".into()));
}

#[test]
fn an_end_follows_the_start_it_cannot_come_before() {
    let start = Shared::new(Some(NOW - 600.0));
    let opening = Opening {
        at: NOW - 300.0,
        mode: Mode::Relative,
        not_before: None,
    };
    let calendar = Calendar::new("UTC").expect("a zone");
    let begun = start.clone();
    let end = TimeState::create_time(calendar, opening, NOW).starting_after(move || begun.get());
    let mut page = Page::create_time("When did it end?", end);
    assert_eq!(shown(&mut page)[0], "When did it end?");
    assert!(enter(&mut page) == Ok(FormValue::Instant(NOW - 300.0)));
    start.set(Some(NOW - 60.0));
    let lines = shown(&mut page);
    let trouble = "Choose a time after it began";
    assert!(lines.iter().any(|line| line == trouble), "{lines:?}");
    assert!(enter(&mut page) == Err(trouble.into()));
}

#[test]
fn a_dial_keeps_the_keys_that_go_back_until_its_first_column() {
    let calendar = Calendar::new("UTC").expect("a zone");
    let mut page = Page::create_event_time("When?", &calendar, None, NOW);
    let back = [KeyCode::Left, KeyCode::Char('h'), KeyCode::Char('A')];
    assert!(back.iter().all(|code| page.wants_key(&(*code).into())));
    let _ = press(&mut page, KeyCode::Left);
    assert!(!back.iter().any(|code| page.wants_key(&(*code).into())));
}

#[test]
fn an_amount_that_is_not_turned_is_answered_to_the_bit() {
    let mut page = Page::create_amount("How much?", Units::Oz, Some(3.3), false);
    assert_eq!(shown(&mut page)[0], "How much?");
    let exactly = FormValue::Volume {
        units: Units::Oz,
        amount: 3.3,
    };
    assert!(enter(&mut page) == Ok(exactly));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test --test form_pages`

Expected: FAIL. It does not compile: `unresolved imports` names `Answer` and
`Page` among others.

- [ ] **Step 3: Say what a page answers, and how two pages share an answer**

`FormValue` and `ViewId` move out of the engine that goes.

Create `src/prompt/flow/value.rs`:

```rust
//! What the pages of a form are called, and what they answer.
use anyhow::{Result, anyhow, bail};
use clap::ValueEnum;

use crate::cli::Units;

/// Stable field identity, optionally scoped to an entry or repeated item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ViewId {
    /// The purpose of the field, independent of its displayed label.
    pub field: &'static str,
    /// The owner of a repeated field, such as a history entry token.
    pub owner: Option<String>,
}

impl ViewId {
    /// A field that a form asks once.
    #[must_use]
    pub const fn new(field: &'static str) -> Self {
        Self { field, owner: None }
    }
}

/// What a page answers: a value, or the sentence that says what is wrong with
/// what is on it.
pub type Answer = Result<FormValue, String>;

/// An accepted control value, before a form interprets its meaning.
///
/// It has no `Debug`: a value can be a password.
#[derive(Clone, PartialEq)]
pub enum FormValue {
    /// The semantic value of a selected row.
    Choice(String),
    /// A text buffer, which may be empty.
    Text(String),
    /// A canonical numeric quantity, independent of display units.
    Number(f64),
    /// An explicit omitted or cleared value.
    Skipped,
    /// A resolved timestamp, including its original precision.
    Instant(f64),
    /// A quantity and the units in which it was accepted.
    Volume {
        /// Display units.
        units: Units,
        /// The accepted amount in those units.
        amount: f64,
    },
    /// A selected item's stable identity.
    Picked(String),
}

impl FormValue {
    /// A resolved instant, without interpreting relative text again.
    pub fn into_instant(self) -> Result<f64> {
        match self {
            Self::Instant(at) => Ok(at),
            _ => bail!("choose a time"),
        }
    }

    /// A text answer, with an explicit empty buffer preserved.
    pub fn into_text(self) -> Result<String> {
        match self {
            Self::Text(text) => Ok(text),
            _ => bail!("enter a value"),
        }
    }

    /// An empty optional text answer means omission, not the old default.
    pub fn into_optional_text(self) -> Result<Option<String>> {
        let text = self.into_text()?;
        Ok((!text.trim().is_empty()).then(|| text.trim().to_owned()))
    }

    /// The meaning of a chosen row, whatever its label says.
    pub fn into_choice(self) -> Result<String> {
        match self {
            Self::Choice(value) => Ok(value),
            _ => bail!("choose a value"),
        }
    }

    /// A chosen row, read by the same parser as a flag.
    pub fn into_choice_of<Value: ValueEnum>(self) -> Result<Value> {
        Value::from_str(&self.into_choice()?, true).map_err(|reason| anyhow!(reason))
    }
}
```

Create `src/prompt/flow/shared.rs`:

```rust
//! An answer that another page of the same form depends on.
use std::sync::{Arc, Mutex, PoisonError};

/// A value that the model of a form writes and a page reads.
///
/// The toolkit makes a page once and keeps it, with what was typed, for as long
/// as the form is open. So a page that depends on an earlier answer, such as an
/// end that cannot come before its start, looks here each time it is shown.
#[derive(Debug, Clone, Default)]
pub struct Shared<T>(Arc<Mutex<T>>);

impl<T: Copy> Shared<T> {
    /// The value to begin with.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(value)))
    }

    /// The value as it is now.
    #[must_use]
    pub fn get(&self) -> T {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes it for everybody who reads it.
    pub fn set(&self, value: T) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = value;
    }
}
```

In `src/prompt/flow/model.rs`, replace:

```rust
use super::{ControlEvent, View};
use crate::{cli::Units, prompt::host::Input, theme::Theme};

/// Stable field identity, optionally scoped to an entry or repeated item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ViewId {
    /// The purpose of the field, independent of its displayed label.
    pub field: &'static str,
    /// The owner of a repeated field, such as a history entry token.
    pub owner: Option<String>,
}

/// An accepted control value, before a form interprets its meaning.
#[derive(Clone, PartialEq)]
pub enum FormValue {
    /// The semantic value of a selected row.
    Choice(String),
    /// A text buffer, which may be empty.
    Text(String),
    /// A canonical numeric quantity, independent of display units.
    Number(f64),
    /// An explicit omitted or cleared value.
    Skipped,
    /// A resolved timestamp, including its original precision.
    Instant(f64),
    /// A quantity and the units in which it was accepted.
    Volume {
        /// Display units.
        units: Units,
        /// The accepted amount in those units.
        amount: f64,
    },
    /// A selected item's stable identity.
    Picked(String),
}
```

with:

```rust
use super::{ControlEvent, FormValue, View, ViewId};
use crate::{prompt::host::Input, theme::Theme};
```

In `src/prompt/flow/mod.rs`, replace:

```rust
mod model;
pub mod runner;
pub mod time;
```

with:

```rust
mod amount;
mod choice;
mod model;
mod page;
pub mod runner;
mod shared;
mod text;
pub mod time;
mod value;
```

In `src/prompt/flow/mod.rs`, replace:

```rust
pub use model::{FormEvent, FormModel, FormState, FormValue, ViewId};
```

with:

```rust
pub use amount::AmountControl;
pub use model::{FormEvent, FormModel, FormState};
pub use page::{BoxedControl, Page};
pub use shared::Shared;
pub use value::{Answer, FormValue, ViewId};
```

In `src/prompt/flow/mod.rs`, replace:

```rust
pub mod listing;
```

with:

```rust
pub mod listing;

/// What the pages of a form are shown with: the clock, which no page reads
/// for itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormContext {
    /// The seconds since the Unix epoch.
    pub now: f64,
}
```

In `src/theme.rs`, replace:

```rust

/// What this tool keeps for itself where the background is dark: a selected
```

with:

```rust

/// The theme that a part of the toolkit hands to what this tool draws in it.
impl From<style::Theme> for Theme {
    fn from(shared: style::Theme) -> Self {
        Self {
            shared,
            has_escapes: true,
        }
    }
}

/// What this tool keeps for itself where the background is dark: a selected
```

- [ ] **Step 4: Write the controls**

Create `src/prompt/flow/choice.rs`:

```rust
//! Numbered answers as a page of a form.
use avandar_tui_kit::widgets::{
    input::{Control, ControlOutcome, form::controls::SelectControl},
    pick::SelectRow,
    style::Theme as SharedTheme,
};
use crossterm::event::KeyEvent;
use ratatui::{layout::Size, text::Line};

use super::{Answer, FormContext, FormValue};
use crate::prompt::select::{HINT, create_select, fit_size, form_keys};

/// A numbered question that takes only the rows it needs, so that its keys are
/// right below the answers.
pub(super) struct ChoiceControl {
    select: SelectControl<FormValue, Answer>,
}

impl ChoiceControl {
    /// Rows with what they answer, and the one to start on.
    pub fn new(label: &str, rows: Vec<(String, FormValue)>, default: usize) -> Self {
        let to_row = |(label, value)| SelectRow::new(value, label);
        let rows = rows.into_iter().map(to_row).collect();
        let select = create_select(label, rows, default, form_keys(), HINT);
        Self {
            select: SelectControl::new(select, |value: &FormValue| Ok(value.clone())),
        }
    }

    fn fit(&self, size: Size) -> Size {
        fit_size(self.select.part(), (size.width, size.height))
    }
}

impl Control<FormContext, Answer> for ChoiceControl {
    fn handle_key(&mut self, key: &KeyEvent, context: &FormContext) -> ControlOutcome<Answer> {
        self.select.handle_key(key, context)
    }

    fn record_size(&mut self, size: Size) {
        let size = self.fit(size);
        Control::<FormContext, Answer>::record_size(&mut self.select, size);
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        Control::<FormContext, Answer>::to_lines(&self.select, self.fit(size), theme)
    }
}
```

Create `src/prompt/flow/text.rs`:

```rust
//! A typed answer as a page of a form.
use avandar_tui_kit::widgets::{
    input::{Control, ControlOutcome, TextFieldOutcome},
    style::Theme as SharedTheme,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Position, Rect, Size},
    text::Line,
};

use super::{Answer, FormContext, FormValue};
use crate::{
    prompt::{field::Field, host::Input},
    theme::Theme,
};

impl Control<FormContext, Answer> for Field {
    fn handle_key(&mut self, key: &KeyEvent, _: &FormContext) -> ControlOutcome<Answer> {
        let outcome = self.handle_input(&Input::Key(*key));
        settle(outcome, || Ok(FormValue::Text(self.text().to_owned())))
    }

    fn handle_paste(&mut self, text: &str, _: &FormContext) -> ControlOutcome<Answer> {
        let outcome = self.handle_input(&Input::Pasted(text.to_owned()));
        settle(outcome, || Ok(FormValue::Text(self.text().to_owned())))
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        is_typed(key)
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        let cursor = Self::cursor_position(self, area.width)?;
        Some(Position::new(area.x + cursor.x, area.y + cursor.y))
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        Self::to_lines(self, size.width, Theme::from(*theme))
    }
}

/// What a key did to a field, for the form.
pub(super) fn settle(
    outcome: TextFieldOutcome,
    answer: impl FnOnce() -> Answer,
) -> ControlOutcome<Answer> {
    match outcome {
        TextFieldOutcome::Ignored => ControlOutcome::Ignored,
        TextFieldOutcome::Submitted => ControlOutcome::Submitted(answer()),
        TextFieldOutcome::Cancelled => ControlOutcome::Cancelled,
        _ => ControlOutcome::Consumed,
    }
}

/// Whether a key is a letter for a field, and not a way to leave the form.
pub(super) const fn is_typed(key: &KeyEvent) -> bool {
    matches!(key.code, KeyCode::Char(_)) && !key.modifiers.contains(KeyModifiers::CONTROL)
}
```

Create `src/prompt/flow/amount.rs`:

```rust
//! An amount as a page of a form, which changes units without rounding.
use avandar_tui_kit::widgets::{
    input::{AmountDialOutcome, AmountDialState, Control, ControlOutcome},
    style::Theme as SharedTheme,
};
use crossterm::event::KeyEvent;
use ratatui::{layout::Size, text::Line};

use super::{Answer, FormContext, FormValue};
use crate::{cli::Units, prompt::dial::amount, render::format, theme::Theme};

/// The amount a dial opens on when nothing is known: a small bottle.
const USUAL: (Units, f64) = (Units::Ml, 60.0);

/// An amount with its units, as it was given or as somebody turned it.
pub struct AmountControl {
    /// The answer before the units were changed, in the units it was given in.
    source: (Units, f64),
    /// The first notch: 1 where zero is not an answer.
    least: u32,
    /// Whether the answer is the notch that is shown, and not `source`.
    is_as_shown: bool,
    dial: AmountDialState,
}

impl AmountControl {
    /// Opens a dial without rounding the amount to a notch.
    #[must_use]
    pub fn new(label: &str, units: Units, amount: Option<f64>, can_be_zero: bool) -> Self {
        let source = amount.map_or(USUAL, |amount| (units, amount));
        let least = u32::from(!can_be_zero);
        let millilitres = format::convert(source.1, source.0, Units::Ml);
        Self {
            source,
            least,
            is_as_shown: false,
            dial: amount::create_dial(label, amount::opening_scale(units), millilitres, least),
        }
    }

    /// The exact quantity in the selected units.
    #[must_use]
    pub fn value(&self) -> (Units, f64) {
        let units = amount::read_units(&self.dial);
        if self.is_as_shown {
            amount::read(&self.dial, self.least)
        } else if units == self.source.0 {
            self.source
        } else {
            (units, format::convert(self.source.1, self.source.0, units))
        }
    }

    /// Takes over what a key changed on the dial, which stood on `scale`.
    fn keep(&mut self, scale: usize, units: Units) {
        if scale == self.dial.unit() {
            self.source = amount::read(&self.dial, self.least);
            self.is_as_shown = false;
        } else {
            // Somebody who asks for other steps in the same units answers with
            // the step they see. Other units are only another way to say the
            // same amount.
            self.is_as_shown = units == amount::read_units(&self.dial);
        }
    }
}

impl Control<FormContext, Answer> for AmountControl {
    fn handle_key(&mut self, key: &KeyEvent, _: &FormContext) -> ControlOutcome<Answer> {
        let (scale, units) = (self.dial.unit(), amount::read_units(&self.dial));
        match self.dial.handle_key(key) {
            AmountDialOutcome::Ignored => ControlOutcome::Ignored,
            AmountDialOutcome::Changed => {
                self.keep(scale, units);
                ControlOutcome::Consumed
            }
            AmountDialOutcome::Submitted => {
                let (units, amount) = self.value();
                ControlOutcome::Submitted(Ok(FormValue::Volume { units, amount }))
            }
            AmountDialOutcome::Cancelled => ControlOutcome::Cancelled,
            _ => ControlOutcome::Consumed,
        }
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        amount::to_lines(&self.dial, size.width, Theme::from(*theme))
    }
}
```

In `src/prompt/flow/time.rs`, replace:

```rust
use avandar_tui_kit::widgets::input::{DialOutcome, DialState};
use crossterm::event::KeyEvent;
use ratatui::text::Line;

use super::{ControlEvent, view::navigation};
```

with:

```rust
use avandar_tui_kit::widgets::{
    input::{Control, ControlOutcome, DialOutcome, DialState},
    style::Theme as SharedTheme,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{layout::Size, text::Line};

use super::{Answer, ControlEvent, FormContext, FormValue, view::navigation};
```

In `src/prompt/flow/time.rs`, replace:

```rust
    calendar: Calendar,
```

with:

```rust
    label: String,
    calendar: Calendar,
    /// The clock when the form last looked at it.
    now: f64,
```

In `src/prompt/flow/time.rs`, replace:

```rust
    not_before: Option<f64>,
```

with:

```rust
    not_before: Option<f64>,
    /// Asks for the answer of another page, which this one cannot come before.
    find_start: Option<Box<dyn Fn() -> Option<f64> + Send>>,
```

In `src/prompt/flow/time.rs`, replace:

```rust
            calendar,
```

with:

```rust
            label: String::new(),
            calendar,
            now,
```

In `src/prompt/flow/time.rs`, replace:

```rust
            not_before: opening.not_before,
```

with:

```rust
            not_before: opening.not_before,
            find_start: None,
```

In `src/prompt/flow/time.rs`, replace:

```rust
            dial,
        }
    }
```

with:

```rust
            dial,
        }
    }

    /// The same control under a question.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// The same control, bound by the answer of another page wherever that
    /// moves to.
    #[must_use]
    pub fn starting_after(mut self, find_start: impl Fn() -> Option<f64> + Send + 'static) -> Self {
        self.not_before = find_start();
        self.find_start = Some(Box::new(find_start));
        self
    }
```

In `src/prompt/flow/time.rs`, replace:

```rust
        self.refresh(now);
        match self.dial.handle_key(&key) {
            DialOutcome::Submitted => ControlEvent::Accept,
            DialOutcome::Cancelled => ControlEvent::Cancel,
```

with:

```rust
        match self.press(key, now) {
            DialOutcome::Submitted => ControlEvent::Accept,
            DialOutcome::Cancelled => ControlEvent::Cancel,
            _ => ControlEvent::Stay,
        }
    }

    /// Turns the dial, and says what the key did to it.
    fn press(&mut self, key: KeyEvent, now: f64) -> DialOutcome {
        self.refresh(now);
        let outcome = self.dial.handle_key(&key);
        match outcome {
```

In `src/prompt/flow/time.rs`, replace:

```rust
                self.refresh(now);
                ControlEvent::Stay
```

with:

```rust
                self.refresh(now);
```

In `src/prompt/flow/time.rs`, replace:

```rust
                ControlEvent::Stay
            }
            DialOutcome::Turned { column } => {
                self.turned(column, now);
                ControlEvent::Stay
            }
            _ => ControlEvent::Stay,
        }
```

with:

```rust
            }
            DialOutcome::Turned { column } => self.turned(column, now),
            _ => {}
        }
        outcome
```

In `src/prompt/flow/time.rs`, replace:

```rust

fn create_dial(label: &str, calendar: &Calendar, opening: Opening, now: f64) -> DialState {
```

with:

```rust

impl Control<FormContext, Answer> for TimeState {
    fn handle_key(&mut self, key: &KeyEvent, context: &FormContext) -> ControlOutcome<Answer> {
        match self.press(*key, context.now) {
            DialOutcome::Ignored => ControlOutcome::Ignored,
            DialOutcome::Submitted => {
                let at = self.value(context.now);
                let answer = at.map(FormValue::Instant);
                ControlOutcome::Submitted(answer.map_err(|error| error.to_string()))
            }
            DialOutcome::Cancelled => ControlOutcome::Cancelled,
            _ => ControlOutcome::Consumed,
        }
    }

    /// The keys that go back go to the column before, until there is none.
    fn wants_key(&self, key: &KeyEvent) -> bool {
        let is_back = matches!(
            key.code,
            KeyCode::Left | KeyCode::Char('h' | 'H' | 'a' | 'A')
        );
        let is_plain = key.modifiers.difference(KeyModifiers::SHIFT).is_empty();
        self.dial.column() > 0 && is_back && is_plain
    }

    fn refresh(&mut self, context: &FormContext) {
        self.now = context.now;
        if let Some(find_start) = &self.find_start {
            self.not_before = find_start();
        }
    }

    fn answer_accepted(&mut self) {
        let _ = self.accept(self.now);
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        Self::to_lines(self, &self.label, self.now, size.width, Theme::from(*theme))
    }
}

fn create_dial(label: &str, calendar: &Calendar, opening: Opening, now: f64) -> DialState {
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
use super::FormValue;
use crate::{cli::System, prompt::field::Field};
use anyhow::{Result, bail};
```

with:

```rust
use super::{
    Answer, FormContext, FormValue, Shared,
    text::{is_typed, settle},
};
use crate::{
    cli::System,
    prompt::{field::Field, host::Input},
    theme::Theme,
};
use anyhow::{Result, bail};
use avandar_tui_kit::widgets::{
    input::{Control, ControlOutcome},
    style::Theme as SharedTheme,
};
use crossterm::event::KeyEvent;
use ratatui::{
    layout::{Position, Rect, Size},
    text::Line,
};
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
    displayed: String,
```

with:

```rust
    displayed: String,
    /// The units chosen on another page of the form.
    chosen: Option<Shared<System>>,
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
            canonical: value,
        }
    }
```

with:

```rust
            canonical: value,
            chosen: None,
        }
    }

    /// The same input, in the units of another page wherever those change to.
    #[must_use]
    pub fn following(mut self, chosen: Shared<System>) -> Self {
        self.chosen = Some(chosen);
        self
    }

    /// Turns the number into other units. A text that is no number yet stays
    /// what it is, in the units it was typed in.
    fn convert_to(&mut self, system: System) {
        let canonical = match self.value() {
            Ok(FormValue::Number(value)) => Some(value),
            Ok(FormValue::Skipped) => None,
            _ => return,
        };
        let (dimension, optional) = (self.dimension, self.optional);
        let chosen = self.chosen.take();
        *self = Self::create_measurement(&self.label, canonical, system, dimension, optional);
        self.chosen = chosen;
    }

```

In `src/prompt/flow/measurement.rs`, replace:

```rust
        &mut self.field
    }
}
```

with:

```rust
        &mut self.field
    }
}

impl Control<FormContext, Answer> for MeasurementState {
    fn handle_key(&mut self, key: &KeyEvent, _: &FormContext) -> ControlOutcome<Answer> {
        let outcome = self.field.handle_input(&Input::Key(*key));
        settle(outcome, || self.value().map_err(|error| error.to_string()))
    }

    fn handle_paste(&mut self, text: &str, _: &FormContext) -> ControlOutcome<Answer> {
        let outcome = self.field.handle_input(&Input::Pasted(text.to_owned()));
        settle(outcome, || self.value().map_err(|error| error.to_string()))
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        is_typed(key)
    }

    fn refresh(&mut self, _: &FormContext) {
        let chosen = self.chosen.as_ref().map(Shared::get);
        if let Some(system) = chosen.filter(|system| *system != self.system) {
            self.convert_to(system);
        }
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        Control::cursor_position(&self.field, area)
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        self.field.to_lines(size.width, Theme::from(*theme))
    }
}
```

- [ ] **Step 5: Write the frame around them**

Create `src/prompt/flow/page.rs`:

```rust
//! One page of a form, in this tool's own frame.
use anyhow::Result;
use avandar_tui_kit::widgets::{
    input::{Control, ControlOutcome},
    style::Theme as SharedTheme,
};
use crossterm::event::KeyEvent;
use ratatui::{
    layout::{Position, Rect, Size},
    text::Line,
};

use super::{
    Answer, FormContext, FormValue, amount::AmountControl, choice::ChoiceControl,
    measurement::MeasurementState, time::TimeState,
};
use crate::{
    cli::Units,
    domain::Calendar,
    prompt::{
        dial::time::{Mode, Opening},
        field::Field,
    },
    render::format,
    theme::{Theme, Tone},
};

/// The keys below a page where letters are typed.
const TYPED_HINT: &str = "← back · Enter set · Esc home";
/// The keys below any other page.
const HINT: &str = "← h/a back · Enter set · Esc home";

/// What a form asks with, whatever it is.
pub type BoxedControl = Box<dyn Control<FormContext, Answer>>;

/// A question of a form: what asks it, a few words above it, and the keys
/// below it.
pub struct Page {
    control: BoxedControl,
    notice: Option<Notice>,
    hint: Option<&'static str>,
    /// The answer that leaves the form instead of going on.
    leaving_answer: Option<FormValue>,
}

/// What is said above a question. It is said again as time goes by.
struct Notice {
    say: Box<dyn Fn(f64) -> String>,
    text: String,
    tone: Tone,
}

impl Page {
    fn new(control: impl Control<FormContext, Answer> + 'static, hint: &'static str) -> Self {
        Self {
            control: Box::new(control),
            notice: None,
            hint: Some(hint),
            leaving_answer: None,
        }
    }

    /// Numbered answers, each with its meaning, and the one to start on.
    #[must_use]
    pub fn create_choices(
        label: impl Into<String>,
        rows: Vec<(String, FormValue)>,
        default: usize,
    ) -> Self {
        Self::new(ChoiceControl::new(&label.into(), rows, default), HINT)
    }

    /// The same for answers that a flag knows by a word.
    #[must_use]
    pub fn create_named_choices(label: &str, values: &[(&str, &str)], default: usize) -> Self {
        let to_row = |(value, label): &(&str, &str)| {
            let answer = FormValue::Choice((*value).to_owned());
            ((*label).to_owned(), answer)
        };
        Self::create_choices(label, values.iter().map(to_row).collect(), default)
    }

    /// A line to type into, with what is known already in it.
    #[must_use]
    pub fn create_text(label: impl Into<String>, text: &str) -> Self {
        Self::new(Field::new(&label.into()).with_text(text), TYPED_HINT)
    }

    /// The same for a secret, which shows as stars.
    #[must_use]
    pub fn create_secret(label: impl Into<String>, text: &str) -> Self {
        let field = Field::new(&label.into()).with_text(text).masked();
        Self::new(field, TYPED_HINT)
    }

    /// A time that is turned.
    #[must_use]
    pub fn create_time(label: impl Into<String>, time: TimeState) -> Self {
        Self::new(time.with_label(label), HINT)
    }

    /// When something happened, opening on what was answered before or on now.
    #[must_use]
    pub fn create_event_time(label: &str, calendar: &Calendar, at: Option<f64>, now: f64) -> Self {
        let opening = Opening {
            at: at.unwrap_or(now),
            mode: Mode::Relative,
            not_before: None,
        };
        let time = TimeState::create_time(calendar.clone(), opening, now);
        Self::create_time(label, time)
    }

    /// An amount that is turned.
    #[must_use]
    pub fn create_amount(
        label: &str,
        units: Units,
        amount: Option<f64>,
        can_be_zero: bool,
    ) -> Self {
        Self::new(AmountControl::new(label, units, amount, can_be_zero), HINT)
    }

    /// A weight or a length that is typed.
    #[must_use]
    pub fn create_measurement(measurement: MeasurementState) -> Self {
        Self::new(measurement, TYPED_HINT)
    }

    /// Says something above the question.
    #[must_use]
    pub fn with_notice(self, text: String, tone: Tone) -> Self {
        self.with_live_notice(move |_| text.clone(), tone)
    }

    /// Says something above the question that depends on the time.
    #[must_use]
    pub fn with_live_notice(mut self, say: impl Fn(f64) -> String + 'static, tone: Tone) -> Self {
        self.notice = Some(Notice {
            say: Box::new(say),
            text: String::new(),
            tone,
        });
        self
    }

    /// Leaves the form when this is the answer: a No to doing it at all.
    #[must_use]
    pub fn with_leaving_answer(mut self, answer: FormValue) -> Self {
        self.leaving_answer = Some(answer);
        self
    }

    /// The page for the form, or a page that says why there is none.
    #[must_use]
    pub fn boxed(page: Result<Self>) -> BoxedControl {
        match page {
            Ok(page) => Box::new(page),
            Err(error) => Box::new(Refusal(format!("{error:#}"))),
        }
    }

    fn notice_lines(&self, width: u16, theme: Theme) -> Vec<Line<'static>> {
        let Some(notice) = &self.notice else {
            return Vec::new();
        };
        let lines = format::wrap(&notice.text, usize::from(width), 0).into_iter();
        lines.map(|line| theme.line(notice.tone, line)).collect()
    }

    /// The rows above the control, and the size that is left for it.
    fn split(&self, size: Size) -> (u16, Size) {
        let num_above = self.notice_lines(size.width, Theme::dark(false)).len();
        let num_above = u16::try_from(num_above).unwrap_or(u16::MAX);
        let num_around = num_above.saturating_add(u16::from(self.hint.is_some()));
        let height = size.height.saturating_sub(num_around);
        (num_above, Size { height, ..size })
    }
}

impl Control<FormContext, Answer> for Page {
    fn handle_key(&mut self, key: &KeyEvent, context: &FormContext) -> ControlOutcome<Answer> {
        match self.control.handle_key(key, context) {
            ControlOutcome::Submitted(Ok(answer))
                if self.leaving_answer.as_ref() == Some(&answer) =>
            {
                ControlOutcome::Cancelled
            }
            outcome => outcome,
        }
    }

    fn handle_paste(&mut self, text: &str, context: &FormContext) -> ControlOutcome<Answer> {
        self.control.handle_paste(text, context)
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        self.control.wants_key(key)
    }

    fn refresh(&mut self, context: &FormContext) {
        if let Some(notice) = &mut self.notice {
            notice.text = (notice.say)(context.now);
        }
        self.control.refresh(context);
    }

    fn record_size(&mut self, size: Size) {
        let (_, control_size) = self.split(size);
        self.control.record_size(control_size);
    }

    fn answer_accepted(&mut self) {
        self.control.answer_accepted();
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        let (num_above, size) = self.split(area.as_size());
        let y = area.y.saturating_add(num_above);
        self.control
            .cursor_position(Rect::new(area.x, y, size.width, size.height))
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        let own_theme = Theme::from(*theme);
        let mut lines = self.notice_lines(size.width, own_theme);
        let (_, control_size) = self.split(size);
        lines.extend(self.control.to_lines(control_size, theme));
        lines.extend(self.hint.map(|hint| own_theme.line(Tone::Muted, hint)));
        lines
    }
}

/// A page that could not be made. It says why, and the way back still works.
struct Refusal(String);

impl Control<FormContext, Answer> for Refusal {
    fn handle_key(&mut self, _: &KeyEvent, _: &FormContext) -> ControlOutcome<Answer> {
        ControlOutcome::Ignored
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        let theme = Theme::from(*theme);
        let lines = format::wrap(&self.0, usize::from(size.width), 0).into_iter();
        lines.map(|line| theme.line(Tone::Warning, line)).collect()
    }
}
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --test form_pages`

Expected: PASS, 12 tests.

- [ ] **Step 7: Commit**

```sh
git add src tests
git commit -m "feat: make the questions of a form controls of the toolkit"
```

### Task 2: The cursor of a question outside the shell

**Files:**

- Create: `src/prompt/inline.rs`
- Change: `src/prompt/mod.rs`, `src/prompt/field.rs`

- [ ] **Step 1: Write the failing tests**

Create `src/prompt/inline.rs`:

```rust
//! Lines that are drawn again and again on the lines the terminal is already
//! using.

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(sheet: &mut Sheet, cursor: Option<Position>) -> String {
        let mut screen = Vec::new();
        let lines = ["When?", "> 1pm", "Enter set"].map(Line::from);
        let theme = Theme::dark(false);
        sheet
            .draw(&mut screen, &lines, cursor, theme)
            .expect("drawn");
        String::from_utf8(screen).expect("text")
    }

    #[test]
    fn the_cursor_goes_where_letters_are_typed_and_the_next_draw_starts_at_the_question() {
        let mut sheet = Sheet::default();
        let first = drawn(&mut sheet, Some(Position::new(5, 1)));
        assert!(first.starts_with("\x1b[1G\x1b[J"), "{first:?}");
        assert!(first.ends_with("\x1b[2A\x1b[6G\x1b[?25h"), "{first:?}");
        let second = drawn(&mut sheet, None);
        assert!(second.starts_with("\x1b[1A\x1b[1G\x1b[J"), "{second:?}");
        assert!(second.ends_with("Enter set\r\n\x1b[?25l"), "{second:?}");
        let third = drawn(&mut sheet, None);
        assert!(third.starts_with("\x1b[3A\x1b[1G\x1b[J"), "{third:?}");
    }

    #[test]
    fn leaving_goes_below_the_lines_and_shows_the_cursor() {
        let mut sheet = Sheet::default();
        for (cursor, moves) in [(Some(Position::new(5, 1)), "\x1b[2B"), (None, "")] {
            let _ = drawn(&mut sheet, cursor);
            let mut screen = Vec::new();
            sheet.leave(&mut screen).expect("left");
            let screen = String::from_utf8(screen).expect("text");
            assert_eq!(screen, format!("{moves}\x1b[1G\x1b[?25h"));
        }
    }
}
```

In `src/prompt/mod.rs`, replace:

```rust
pub mod host;
```

with:

```rust
pub mod host;
mod inline;
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib prompt::`

Expected: FAIL. It does not compile: `cannot find type 'Sheet' in this scope`.

- [ ] **Step 3: Draw lines over themselves with the cursor in them**

In `src/prompt/inline.rs`, replace:

```rust
//! using.
```

with:

```rust
//! using.
use std::io::Write;

use anyhow::{Context, Result};
use crossterm::{cursor, execute, queue};
use ratatui::{layout::Position, text::Line};

use crate::theme::Theme;

/// Where the lines are that were drawn last, seen from the cursor.
#[derive(Debug, Default)]
pub(super) struct Sheet {
    rows_above: u16,
    rows_below: u16,
}

impl Sheet {
    /// Draws lines over the ones before. The cursor goes to `cursor`, seen
    /// from the first cell of the lines, or is hidden below them.
    pub fn draw(
        &mut self,
        output: &mut impl Write,
        lines: &[Line<'_>],
        cursor: Option<Position>,
        theme: Theme,
    ) -> Result<()> {
        let painted: Vec<String> = lines.iter().map(|line| theme.paint_line(line)).collect();
        super::select::redraw(output, &painted, usize::from(self.rows_above))?;
        let num_lines = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        self.rows_above = cursor.map_or(num_lines, |cursor| cursor.y.min(num_lines));
        self.rows_below = num_lines - self.rows_above;
        if let Some(cursor) = cursor {
            move_up(output, self.rows_below)?;
            execute!(output, cursor::MoveToColumn(cursor.x), cursor::Show)
        } else {
            execute!(output, cursor::Hide)
        }
        .context("drawing a question")
    }

    /// Puts the cursor below the lines, which stay on the screen.
    pub fn leave(&self, output: &mut impl Write) -> Result<()> {
        if self.rows_below > 0 {
            queue!(output, cursor::MoveDown(self.rows_below))?;
        }
        execute!(output, cursor::MoveToColumn(0), cursor::Show).context("leaving a question")
    }
}

/// Zero rows would be one: that is what a terminal reads in a zero.
fn move_up(output: &mut impl Write, num_rows: u16) -> Result<()> {
    if num_rows > 0 {
        queue!(output, cursor::MoveUp(num_rows))?;
    }
    Ok(())
}
```

In `src/prompt/field.rs`, replace:

```rust
    host::{self, Input},
```

with:

```rust
    host::{self, Input},
    inline::Sheet,
```

In `src/prompt/field.rs`, replace:

```rust
use anyhow::{Context, Result};
```

with:

```rust
use anyhow::Result;
```

In `src/prompt/field.rs`, replace:

```rust
use crossterm::{cursor, execute, terminal};
```

with:

```rust
use crossterm::terminal;
```

In `src/prompt/field.rs`, replace:

```rust
use std::io::{Write, stderr};
```

with:

```rust
use std::io::stderr;
```

In `src/prompt/field.rs`, replace:

```rust
    let result = read_inline(field, &mut guard, theme);
    let restored = guard.restore();
    eprintln!();
    restored?;
```

with:

```rust
    let mut sheet = Sheet::default();
    let result = read_inline(field, &mut guard, &mut sheet, theme);
    let left = sheet.leave(&mut stderr());
    guard.restore()?;
    left?;
```

In `src/prompt/field.rs`, replace:

```rust
    theme: Theme,
) -> Result<Outcome<String>> {
    let mut output = stderr();
    let mut rows_above = 0;
    loop {
        rows_above = draw(&mut output, &field, rows_above, theme)?;
```

with:

```rust
    sheet: &mut Sheet,
    theme: Theme,
) -> Result<Outcome<String>> {
    loop {
        let (width, _) = terminal::size().unwrap_or((80, 24));
        let (lines, cursor) = (field.to_lines(width, theme), field.cursor_position(width));
        sheet.draw(&mut stderr(), &lines, cursor, theme)?;
```

In `src/prompt/field.rs`, delete:

```rust
}

/// Draws over what was drawn before, which started `rows_above` rows up, and
/// says how many rows above the cursor it starts now.
fn draw(output: &mut impl Write, field: &Field, rows_above: usize, theme: Theme) -> Result<usize> {
    let (width, _) = terminal::size().unwrap_or((80, 24));
    let lines = field.to_lines(width, theme);
    let painted: Vec<String> = lines.iter().map(|line| theme.paint_line(line)).collect();
    super::select::redraw(output, &painted, rows_above)?;
    let cursor = field.cursor_position(width).unwrap_or_default();
    let rows_down = u16::try_from(lines.len()).unwrap_or(u16::MAX) - cursor.y;
    execute!(
        output,
        cursor::MoveUp(rows_down),
        cursor::MoveToColumn(cursor.x),
        cursor::Show
    )
    .context("drawing input")?;
    Ok(usize::from(cursor.y))
```

In `src/prompt/field.rs`, delete:

```rust

    #[test]
    fn a_redraw_starts_where_the_question_did() {
        let mut screen = Vec::new();
        let field = Field::new("When?").with_text("1pm");
        let rows_above = draw(&mut screen, &field, 0, Theme::dark(false)).expect("drawn");
        assert_eq!(rows_above, 1);
        let mut again = Vec::new();
        draw(&mut again, &field, rows_above, Theme::dark(false)).expect("drawn");
        let again = String::from_utf8(again).expect("text");
        assert!(again.starts_with("\x1b[1A\x1b[1G\x1b[J"), "{again:?}");
        assert!(
            again.ends_with("> 1pm\r\n\x1b[1A\x1b[6G\x1b[?25h"),
            "{again:?}"
        );
    }
```

- [ ] **Step 4: Run the tests**

Run: `cargo test --lib prompt::`

Expected: PASS, 60 tests.

- [ ] **Step 5: Commit**

```sh
git add src
git commit -m "refactor: draw inline questions in one place"
```

### Task 3: A form on the thread that draws it

A control of the toolkit is not `Send`, so a form cannot go to a worker and come
back. The network part runs as a task, and the form is opened, filled in and
drawn by the shell's loop. This is still the old engine.

**Files:**

- Change: `src/commands/mod.rs`, `src/commands/prepared/forms.rs`,
  `src/commands/prepared/mod.rs`, `src/tui/forms.rs`, `src/tui/job.rs`,
  `src/tui/job/work.rs`, `src/tui/mod.rs`
- Test: `src/commands/prepared/tests/*.rs`, `tests/form_journeys.rs`,
  `tests/form_lifecycle.rs`, `tests/support/prompt_driver.rs`

- [ ] **Step 1: Let the tests open the form where they use it**

In `src/commands/prepared/tests/support.rs`, replace:

```rust
    prompt::host::{self, Reply, Request},
    session::Context,
};
use anyhow::Result;
use huckleberry_api::{Huckleberry, Session, Zone};
```

with:

```rust
    commands::prepared::{Execution, PreparedCommand},
    interactive::catalog::CommandPath,
    prompt::{
        flow::FormEvent,
        host::{self, Input, Reply, Request},
    },
    session::Context,
    theme::Theme,
    tui::forms::{Forms, Phase},
};
use anyhow::Result;
use crossterm::event::KeyCode;
use huckleberry_api::{Huckleberry, Session, Zone};
use ratatui::{layout::Size, text::Text};
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
    )
```

with:

```rust
    )
}

/// A prepared command that somebody fills in, as the shell does it.
pub struct OpenDraft {
    forms: Forms,
    now: f64,
}
impl OpenDraft {
    pub fn open(command: PreparedCommand) -> Self {
        Self {
            forms: Forms::create_forms(CommandPath(Vec::new()), command),
            now: 10000.0,
        }
    }
    /// The same at another time.
    pub fn at(mut self, now: f64) -> Self {
        self.now = now;
        self
    }
    /// One key. A draft that was left is opened again first.
    pub fn press(&mut self, code: KeyCode) -> FormEvent {
        if self.forms.phase() == Phase::Suspended {
            assert!(self.forms.resume(&CommandPath(Vec::new())));
        }
        self.forms.apply(&Input::Key(code.into()), self.now)
    }
    /// The same key a few times.
    pub fn press_times(&mut self, code: KeyCode, num_times: usize) {
        for _ in 0..num_times {
            let _ = self.press(code);
        }
    }
    /// A row by its number.
    pub fn choose(&mut self, digit: char) {
        let _ = self.press(KeyCode::Char(digit));
        let _ = self.press(KeyCode::Enter);
    }
    pub fn paste(&mut self, text: &str) {
        let _ = self.forms.apply(&Input::Pasted(text.into()), self.now);
    }
    pub fn shown(&mut self) -> String {
        let size = Size::new(80, 24);
        let lines = self.forms.draw(self.now, size, Theme::dark(false));
        Text::from(lines).to_string()
    }
    pub fn is_ready(&self) -> bool {
        self.forms.phase() == Phase::Ready
    }
    /// The work, which the answers are complete for.
    #[track_caller]
    pub fn execute(mut self) -> Execution {
        self.forms.take_execution().expect("every answer is there")
    }
```

In `src/commands/prepared/tests/catalog.rs`, replace:

```rust
use super::support::Fixture;
```

with:

```rust
use super::support::{Fixture, OpenDraft};
```

In `src/commands/prepared/tests/catalog.rs`, replace:

```rust
                    if ["auth logout", "export"].contains(&name.as_str()) {
                        assert!(command.is_ready(), "{name}");
                    } else {
                        assert!(!command.is_ready(), "{name}");
                    }
```

with:

```rust
                    let is_immediate = ["auth logout", "export"].contains(&name.as_str());
                    assert_eq!(OpenDraft::open(command).is_ready(), is_immediate, "{name}");
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
use super::support::{self, Fixture};
use crate::{
    commands::{diaper, diaper_form::DiaperInput, prepared::PreparedCommand},
    prompt::{flow::FormEvent, host::Input},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;

fn press(form: &mut PreparedCommand, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
}
fn choose(form: &mut PreparedCommand, digit: char) {
    press(form, KeyCode::Char(digit));
    press(form, KeyCode::Enter);
}
fn draft(fixture: &Fixture, stub: &support::api::Stub, potty: bool) -> PreparedCommand {
    diaper::prepare_with_client(
```

with:

```rust
use super::support::{self, Fixture, OpenDraft};
use crate::{
    commands::{diaper, diaper_form::DiaperInput},
    prompt::flow::FormEvent,
};
use crossterm::event::KeyCode;
use serde_json::json;

fn draft(fixture: &Fixture, stub: &support::api::Stub, potty: bool) -> OpenDraft {
    let command = diaper::prepare_with_client(
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
    )
    .unwrap()
```

with:

```rust
    );
    OpenDraft::open(command.unwrap())
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
            press(&mut form, KeyCode::Enter);
            choose(&mut form, '2'); // dirty
            choose(&mut form, '3'); // medium amount
            choose(&mut form, '3'); // brown
            press(&mut form, KeyCode::Enter); // consistency
            press(&mut form, KeyCode::Enter); // rash
            form.apply(Input::Pasted("complete note".into()), 10000.0, (80, 24));
            for _ in 0..6 {
                press(&mut form, KeyCode::Left);
            }
            for _ in 0..20 {
                press(&mut form, KeyCode::Up);
            }
            for _ in 0..6 {
                press(&mut form, KeyCode::Enter);
            }
            assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            let _ = form.press(KeyCode::Enter);
            form.choose('2'); // dirty
            form.choose('3'); // medium amount
            form.choose('3'); // brown
            let _ = form.press(KeyCode::Enter); // consistency
            let _ = form.press(KeyCode::Enter); // rash
            form.paste("complete note");
            form.press_times(KeyCode::Left, 6);
            form.press_times(KeyCode::Up, 20);
            form.press_times(KeyCode::Enter, 6);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
                    press(&mut form, code);
                }
                assert!(matches!(
                    press(&mut form, code),
```

with:

```rust
                    let _ = form.press(code);
                }
                assert!(matches!(
                    form.press(code),
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
            press(&mut form, KeyCode::Enter);
            choose(&mut form, '2');
            choose(&mut form, '3');
            press(&mut form, KeyCode::Left);
            press(&mut form, KeyCode::Enter);
            for _ in 0..3 {
                press(&mut form, KeyCode::Enter);
            }
            assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            let _ = form.press(KeyCode::Enter);
            form.choose('2');
            form.choose('3');
            let _ = form.press(KeyCode::Left);
            let _ = form.press(KeyCode::Enter);
            form.press_times(KeyCode::Enter, 3);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
use super::support::{self, Fixture};
```

with:

```rust
use super::support::{self, Fixture, OpenDraft};
```

In `src/commands/prepared/tests/entries.rs`, delete:

```rust
        prepared::PreparedCommand,
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
    prompt::{flow::FormEvent, host::Input},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    prompt::flow::FormEvent,
};
use crossterm::event::KeyCode;
```

In `src/commands/prepared/tests/entries.rs`, delete:

```rust
}
fn press(form: &mut PreparedCommand, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
            let mut form = prepare::prepare_model(
```

with:

```rust
            let mut form = OpenDraft::open(prepare::prepare_model(
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
            )?;
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Char('4'));
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Char('2'));
            press(&mut form, KeyCode::Enter);
            form.apply(Input::Pasted(" changed".into()), 10000.0, (80, 24));
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Left);
            press(&mut form, KeyCode::Down);
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Left);
            press(&mut form, KeyCode::Up);
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Char('1'));
            assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            )?);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Char('4'));
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Char('2'));
            let _ = form.press(KeyCode::Enter);
            form.paste(" changed");
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Left);
            let _ = form.press(KeyCode::Down);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Left);
            let _ = form.press(KeyCode::Up);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Char('1'));
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
            let mut form = delete::prepare_model(
```

with:

```rust
            let mut form = OpenDraft::open(delete::prepare_model(
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
            )?;
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Down);
            press(&mut form, KeyCode::Left);
            press(&mut form, KeyCode::Down);
            press(&mut form, KeyCode::Enter);
            assert!(stub.requests().await.is_empty());
            press(&mut form, KeyCode::Down);
            assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            )?);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Down);
            let _ = form.press(KeyCode::Left);
            let _ = form.press(KeyCode::Down);
            let _ = form.press(KeyCode::Enter);
            assert!(stub.requests().await.is_empty());
            let _ = form.press(KeyCode::Down);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
use super::support::{self, Fixture};
use crate::{
    cli::{FeedAction, NursingAction},
    commands::{feed::prepare::prepare_with_client, prepared::PreparedCommand},
    prompt::{flow::FormEvent, host::Input},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::{Value, json};

fn press(form: &mut PreparedCommand, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
}
```

with:

```rust
use super::support::{self, Fixture, OpenDraft};
use crate::{
    cli::{FeedAction, NursingAction},
    commands::feed::prepare::prepare_with_client,
    prompt::flow::FormEvent,
};
use crossterm::event::KeyCode;
use serde_json::{Value, json};

```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
        let mut form = prepare_with_client(fixture.context(),support::client(&stub),"test-child".into(),FeedAction::Bottle {
            at: None, amount: None, bottle_type: None, units: None, notes: None },10000.0).await?;
        press(&mut form,KeyCode::Enter);
        press(&mut form,KeyCode::Enter);
        press(&mut form,KeyCode::Char('2'));
        press(&mut form,KeyCode::Enter);
        form.apply(Input::Pasted("saved note".into()),10000.0,(80,24));
        for _ in 0..3 { press(&mut form,KeyCode::Left); }
        for _ in 0..20 { press(&mut form,KeyCode::Up); }
        for _ in 0..3 { press(&mut form,KeyCode::Enter); }
        assert_eq!(press(&mut form,KeyCode::Enter),FormEvent::Ready);
```

with:

```rust
        let mut form = OpenDraft::open(prepare_with_client(fixture.context(),support::client(&stub),"test-child".into(),FeedAction::Bottle {
            at: None, amount: None, bottle_type: None, units: None, notes: None },10000.0).await?);
        let _ = form.press(KeyCode::Enter);
        let _ = form.press(KeyCode::Enter);
        let _ = form.press(KeyCode::Char('2'));
        let _ = form.press(KeyCode::Enter);
        form.paste("saved note");
        form.press_times(KeyCode::Left, 3);
        form.press_times(KeyCode::Up, 20);
        form.press_times(KeyCode::Enter, 3);
        assert_eq!(form.press(KeyCode::Enter),FormEvent::Ready);
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
            let mut form = prepare_with_client(fixture.context(),support::client(&stub),"test-child".into(),
                FeedAction::Nursing { action: action(name) },10000.0).await?;
```

with:

```rust
            let mut form = OpenDraft::open(prepare_with_client(fixture.context(),support::client(&stub),"test-child".into(),
                FeedAction::Nursing { action: action(name) },10000.0).await?);
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
                press(&mut form,KeyCode::Enter); // suggested side
                press(&mut form,KeyCode::Left); // retained time
                press(&mut form,KeyCode::Enter);
                assert_eq!(press(&mut form,KeyCode::Enter),FormEvent::Ready);
            } else {
                press(&mut form,KeyCode::Left); // hours
                assert_eq!(press(&mut form,KeyCode::Left),FormEvent::Suspend);
                assert_eq!(press(&mut form,KeyCode::Enter),FormEvent::Ready);
```

with:

```rust
                let _ = form.press(KeyCode::Enter); // suggested side
                let _ = form.press(KeyCode::Left); // retained time
                let _ = form.press(KeyCode::Enter);
                assert_eq!(form.press(KeyCode::Enter),FormEvent::Ready);
            } else {
                let _ = form.press(KeyCode::Left); // hours
                assert_eq!(form.press(KeyCode::Left),FormEvent::Suspend);
                assert_eq!(form.press(KeyCode::Enter),FormEvent::Ready);
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        job.collect(1000.0).await;
        job.feed(key(KeyCode::Left), 1000.0);
        job.collect(1000.0).await;
```

with:

```rust
        job.collect(1000.0);
        job.feed(key(KeyCode::Left), 1000.0);
        job.collect(1000.0);
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        let mut job = Job::resume(draft, Theme::dark(false));
        job.collect(1200.0).await;
```

with:

```rust
        let mut job = Job::resume(draft, Theme::dark(false));
        job.collect(1200.0);
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        job.feed(key(KeyCode::Esc), 1200.0);
        job.collect(1200.0).await;
```

with:

```rust
        job.feed(key(KeyCode::Esc), 1200.0);
        job.collect(1200.0);
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        job.feed(key(KeyCode::Enter), 1000.0);
        job.feed(key(KeyCode::Enter), 1000.0);
        job.collect(1000.0).await;
        job.feed(key(KeyCode::Esc), 1000.0);
```

with:

```rust
        job.feed(key(KeyCode::Enter), 1000.0);
        job.feed(key(KeyCode::Enter), 1000.0);
        job.collect(1000.0);
        job.feed(key(KeyCode::Esc), 1000.0);
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            Text::from(job.visible(24)).to_string().contains("Ready?")
        })
        .await;
```

with:

```rust
            Text::from(job.visible(24)).to_string().contains("Ready?")
        });
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        job.feed(key(KeyCode::Enter), 1000.0);
        drive_until(&mut job, Job::finished).await;
        let (landing, draft) = job.finish();
```

with:

```rust
        job.feed(key(KeyCode::Enter), 1000.0);
        drive_until(&mut job, Job::finished);
        let (landing, draft) = job.finish();
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
async fn drive_until(job: &mut Job, done: impl Fn(&Job) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !done(job) {
        job.collect(1000.0).await;
```

with:

```rust
fn drive_until(job: &mut Job, done: impl Fn(&Job) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !done(job) {
        job.collect(1000.0);
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
```

with:

```rust
        std::thread::sleep(std::time::Duration::from_millis(1));
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        let mut job = job(prepared);
        job.feed(key(KeyCode::Enter), 1000.0);
        job.collect(1000.0).await;
        job.feed(key(KeyCode::Esc), 1000.0);
```

with:

```rust
        let mut job = job(prepared);
        job.feed(key(KeyCode::Enter), 1000.0);
        job.collect(1000.0);
        job.feed(key(KeyCode::Esc), 1000.0);
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            job.finished() || Text::from(job.visible(24)).to_string().contains("Ready?")
        })
        .await;
```

with:

```rust
            job.finished() || Text::from(job.visible(24)).to_string().contains("Ready?")
        });
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        job.feed(key(KeyCode::Enter), 1000.0);
        drive_until(&mut job, Job::finished).await;
        assert_eq!(job.finish().0, Landing::Home);
```

with:

```rust
        job.feed(key(KeyCode::Enter), 1000.0);
        drive_until(&mut job, Job::finished);
        assert_eq!(job.finish().0, Landing::Home);
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
use super::support::{self, Fixture};
use crate::{
    cli::FeedAction,
    commands::{feed::prepare, growth, growth_form::GrowthInput, prepared::PreparedCommand},
    prompt::{flow::FormEvent, host::Input},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use huckleberry_api::GrowthMeasurements;
use serde_json::json;
fn press(form: &mut PreparedCommand, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
}
```

with:

```rust
use super::support::{self, Fixture, OpenDraft};
use crate::{
    cli::FeedAction,
    commands::{feed::prepare, growth, growth_form::GrowthInput},
    prompt::flow::FormEvent,
};
use crossterm::event::KeyCode;
use huckleberry_api::GrowthMeasurements;
use serde_json::json;
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
            let mut form = prepare::prepare_with_client(
                fixture.context(),
                support::client(&stub),
                "test-child".into(),
                FeedAction::Solids {
                    at: None,
                    foods: vec!["Avocado".into(), "Pear".into()],
                    amount: None,
                    reaction: None,
                    notes: None,
                },
                10000.0,
            )
            .await?;
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Down);
            press(&mut form, KeyCode::Enter);
            form.apply(Input::Pasted("half".into()), 10000.0, (80, 24));
            press(&mut form, KeyCode::Left);
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Enter);
            assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            let mut form = OpenDraft::open(
                prepare::prepare_with_client(
                    fixture.context(),
                    support::client(&stub),
                    "test-child".into(),
                    FeedAction::Solids {
                        at: None,
                        foods: vec!["Avocado".into(), "Pear".into()],
                        amount: None,
                        reaction: None,
                        notes: None,
                    },
                    10000.0,
                )
                .await?,
            );
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Down);
            let _ = form.press(KeyCode::Enter);
            form.paste("half");
            let _ = form.press(KeyCode::Left);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
            let mut form = growth::prepare_with_client(
```

with:

```rust
            let mut form = OpenDraft::open(growth::prepare_with_client(
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
            )?;
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Enter);
            form.apply(Input::Pasted("0.45359237".into()), 10000.0, (80, 24));
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Left);
            press(&mut form, KeyCode::Left);
            press(&mut form, KeyCode::Down);
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Enter);
            press(&mut form, KeyCode::Enter);
            assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            )?);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Enter);
            form.paste("0.45359237");
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Left);
            let _ = form.press(KeyCode::Left);
            let _ = form.press(KeyCode::Down);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Enter);
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
use super::support::{self, Fixture};
use crate::{
    cli::{PumpAction, PumpLogOptions, PumpValues, Units},
    commands::{prepared::PreparedCommand, pump::prepare::prepare_with_client},
    prompt::{flow::FormEvent, host::Input},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::{Value, json};
fn press(form: &mut PreparedCommand, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
}
```

with:

```rust
use super::support::{self, Fixture, OpenDraft};
use crate::{
    cli::{PumpAction, PumpLogOptions, PumpValues, Units},
    commands::pump::prepare::prepare_with_client,
    prompt::flow::FormEvent,
};
use crossterm::event::KeyCode;
use serde_json::{Value, json};
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
            let mut form = prepare_with_client(
                fixture.context(),
                support::client(&stub),
                "test-child".into(),
                PumpAction::Stop {
                    at: None,
                    values: PumpValues {
                        amount: Some(90.0),
                        units: Some(Units::Ml),
                        ..PumpValues::default()
                    },
                },
                10000.0,
            )
            .await?;
            press(&mut form, KeyCode::Enter);
            form.apply(Input::Pasted("kept note".into()), 10000.0, (80, 24));
            press(&mut form, KeyCode::Left);
            for _ in 0..10 {
                press(&mut form, KeyCode::Up);
            }
            press(&mut form, KeyCode::Enter);
            assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            let mut form = OpenDraft::open(
                prepare_with_client(
                    fixture.context(),
                    support::client(&stub),
                    "test-child".into(),
                    PumpAction::Stop {
                        at: None,
                        values: PumpValues {
                            amount: Some(90.0),
                            units: Some(Units::Ml),
                            ..PumpValues::default()
                        },
                    },
                    10000.0,
                )
                .await?,
            );
            let _ = form.press(KeyCode::Enter);
            form.paste("kept note");
            let _ = form.press(KeyCode::Left);
            form.press_times(KeyCode::Up, 10);
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
        let mut form = prepare_with_client(fixture.context(),support::client(&stub),"test-child".into(),PumpAction::Log {
            options:PumpLogOptions::default() },10000.0).await?;
        for _ in 0..3 { press(&mut form,KeyCode::Enter); }
        press(&mut form,KeyCode::Char('8'));
        press(&mut form,KeyCode::Enter);
        form.apply(Input::Pasted("1.25".into()),10000.0,(80,24));
        press(&mut form,KeyCode::Left);
        press(&mut form,KeyCode::Enter);
        press(&mut form,KeyCode::Enter);
        assert_eq!(press(&mut form,KeyCode::Enter),FormEvent::Ready);
```

with:

```rust
        let mut form = OpenDraft::open(prepare_with_client(fixture.context(),support::client(&stub),"test-child".into(),PumpAction::Log {
            options:PumpLogOptions::default() },10000.0).await?);
        form.press_times(KeyCode::Enter, 3);
        let _ = form.press(KeyCode::Char('8'));
        let _ = form.press(KeyCode::Enter);
        form.paste("1.25");
        let _ = form.press(KeyCode::Left);
        let _ = form.press(KeyCode::Enter);
        let _ = form.press(KeyCode::Enter);
        assert_eq!(form.press(KeyCode::Enter),FormEvent::Ready);
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
                    let mut form = prepare_with_client(
                        fixture.context(),
                        support::client(&stub),
                        "test-child".into(),
                        action,
                        10000.0,
                    )
                    .await?;
```

with:

```rust
                    let mut form = OpenDraft::open(
                        prepare_with_client(
                            fixture.context(),
                            support::client(&stub),
                            "test-child".into(),
                            action,
                            10000.0,
                        )
                        .await?,
                    );
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
                        assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
                        assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
use super::support::{self, Fixture};
```

with:

```rust
use super::support::{self, Fixture, OpenDraft};
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
    prompt::{flow::FormEvent, host::Input},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    prompt::flow::FormEvent,
};
use crossterm::event::KeyCode;
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
                let mut form = prepare::prepare_model(
```

with:

```rust
                let command = prepare::prepare_model(
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
                if !explicit {
                    assert!(
                        form.render(2000.0, (80, 24), crate::theme::Theme::dark(false))
                            .join("\n")
                            .contains("Resume sleep")
                    );
                    form.apply(
                        Input::Key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE)),
                        2000.0,
                        (80, 24),
                    );
                    assert_eq!(
                        form.apply(
                            Input::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
                            2000.0,
                            (80, 24)
                        ),
                        FormEvent::Ready
                    );
```

with:

```rust
                let mut form = OpenDraft::open(command).at(2000.0);
                if !explicit {
                    assert!(form.shown().contains("Resume sleep"));
                    let _ = form.press(KeyCode::Char('5'));
                    assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
            let form = prepare::prepare_model(
```

with:

```rust
            let command = prepare::prepare_model(
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
            )?;
```

with:

```rust
            )?;
            let form = OpenDraft::open(command).at(2000.0);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
use super::support::{Fixture, hosted};
use crate::{
    commands::prepared::{self, CommandProgress},
    prompt::{flow::FormEvent, host::Input},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
fn key(code: KeyCode) -> Input {
    Input::Key(KeyEvent::new(code, KeyModifiers::NONE))
}
```

with:

```rust
use super::support::{Fixture, OpenDraft, hosted};
use crate::{
    commands::prepared::{self, CommandProgress},
    prompt::flow::FormEvent,
};
use crossterm::event::KeyCode;

```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut command = runtime
        .block_on(prepared::startup(context, 10000.0))
```

with:

```rust
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let command = runtime
        .block_on(prepared::startup(context, 10000.0))
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    assert_eq!(
        command.apply(key(KeyCode::Esc), 10000.0, (80, 24)),
        FormEvent::Home
    );
```

with:

```rust
    let mut command = OpenDraft::open(command);
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Esc), FormEvent::Home);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
        !command.is_ready(),
```

with:

```rust
        !OpenDraft::open(command).is_ready(),
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut command = runtime
        .block_on(prepared::prepare(
```

with:

```rust
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let command = runtime
        .block_on(prepared::prepare(
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    for _ in 0..2 {
        command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    }
    assert!(!config_path.exists());
    command.apply(key(KeyCode::Left), 10000.0, (80, 24));
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    assert_eq!(
        command.apply(key(KeyCode::Enter), 10000.0, (80, 24)),
        FormEvent::Ready
    );
    assert!(!config_path.exists());
    let (progress, _) = hosted(move || runtime.block_on(command.execute()));
```

with:

```rust
    let mut command = OpenDraft::open(command);
    command.press_times(KeyCode::Enter, 2);
    assert!(!config_path.exists());
    let _ = command.press(KeyCode::Left);
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormEvent::Ready);
    assert!(!config_path.exists());
    let work = command.execute();
    let (progress, _) = hosted(move || runtime.block_on(work));
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    assert!(command.is_ready());
    let output = read_view(*command);
```

with:

```rust
    let command = OpenDraft::open(*command);
    assert!(command.is_ready());
    let output = read_view(command);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let mut command = super::super::gates::finish_preparation(context,crate::cli::Command::Now { json: true },10000.0, Err(huckleberry_api::Error::NotAuthenticated.into()), move |context, answer| async move {
```

with:

```rust
    let command = super::super::gates::finish_preparation(context,crate::cli::Command::Now { json: true },10000.0, Err(huckleberry_api::Error::NotAuthenticated.into()), move |context, answer| async move {
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    command.apply(
        Input::Pasted("parent@example.invalid".into()),
        10000.0,
        (80, 24),
    );
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    command.apply(Input::Pasted("test-secret".into()), 10000.0, (80, 24));
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    assert_eq!(
        command.apply(key(KeyCode::Enter), 10000.0, (80, 24)),
        FormEvent::Ready
    );
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
    let (progress, _) = hosted(move || {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(command.execute())
    });
    let CommandProgress::Continue(mut command) = progress else {
        panic!("setup follows sign-in")
    };
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    command.apply(key(KeyCode::Left), 10000.0, (80, 24));
    command.apply(key(KeyCode::Left), 10000.0, (80, 24));
    assert_eq!(
        command.apply(key(KeyCode::Left), 10000.0, (80, 24)),
        FormEvent::Suspend
    );
    for _ in 0..3 {
        command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    }
    let (progress, _) = hosted(move || {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(command.execute())
    });
```

with:

```rust
    let mut command = OpenDraft::open(command);
    command.paste("parent@example.invalid");
    let _ = command.press(KeyCode::Enter);
    command.paste("test-secret");
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormEvent::Ready);
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
    let work = command.execute();
    let (progress, _) = hosted(move || tokio::runtime::Runtime::new().unwrap().block_on(work));
    let CommandProgress::Continue(command) = progress else {
        panic!("setup follows sign-in")
    };
    let mut command = OpenDraft::open(*command);
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Left);
    let _ = command.press(KeyCode::Left);
    assert_eq!(command.press(KeyCode::Left), FormEvent::Suspend);
    command.press_times(KeyCode::Enter, 3);
    let work = command.execute();
    let (progress, _) = hosted(move || tokio::runtime::Runtime::new().unwrap().block_on(work));
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    };
    let output = read_view(*command);
```

with:

```rust
    };
    let output = read_view(OpenDraft::open(*command));
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
fn read_view(command: prepared::PreparedCommand) -> Vec<String> {
    let _serial = crate::prompt::host::one_at_a_time();
    let channel = crate::prompt::host::install();
    let worker = std::thread::spawn(move || {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(command.execute())
    });
```

with:

```rust
fn read_view(command: OpenDraft) -> Vec<String> {
    let work = command.execute();
    let _serial = crate::prompt::host::one_at_a_time();
    let channel = crate::prompt::host::install();
    let worker = std::thread::spawn(move || tokio::runtime::Runtime::new().unwrap().block_on(work));
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
            crate::prompt::host::Request::Frame(_) => {
                crate::prompt::host::Reply::Input(key(KeyCode::Left))
            }
```

with:

```rust
            crate::prompt::host::Request::Frame(_) => crate::prompt::host::Reply::Input(
                crate::prompt::host::Input::Key(KeyCode::Left.into()),
            ),
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let mut command = super::super::gates::finish_preparation(
```

with:

```rust
    let command = super::super::gates::finish_preparation(
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    command.apply(
        Input::Pasted("replacement-secret".into()),
        10000.0,
        (80, 24),
    );
    command.apply(key(KeyCode::Left), 10000.0, (80, 24));
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    assert_eq!(
        command.apply(key(KeyCode::Enter), 10000.0, (80, 24)),
        FormEvent::Ready
    );
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let CommandProgress::Continue(mut command) = runtime.block_on(command.execute()).unwrap()
    else {
        panic!("the requested setting form must follow sign-in")
    };
    command.apply(key(KeyCode::Char('4')), 10000.0, (80, 24));
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    command.apply(key(KeyCode::Left), 10000.0, (80, 24));
    command.apply(key(KeyCode::Enter), 10000.0, (80, 24));
    command.apply(key(KeyCode::Char('2')), 10000.0, (80, 24));
    assert_eq!(
        command.apply(key(KeyCode::Enter), 10000.0, (80, 24)),
        FormEvent::Ready
    );
    assert!(!config_path.exists());
    let (progress, output) = hosted(move || runtime.block_on(command.execute()));
```

with:

```rust
    let mut command = OpenDraft::open(command);
    let _ = command.press(KeyCode::Enter);
    command.paste("replacement-secret");
    let _ = command.press(KeyCode::Left);
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormEvent::Ready);
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let CommandProgress::Continue(command) = runtime.block_on(command.execute()).unwrap() else {
        panic!("the requested setting form must follow sign-in")
    };
    let mut command = OpenDraft::open(*command);
    let _ = command.press(KeyCode::Char('4'));
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Left);
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Char('2'));
    assert_eq!(command.press(KeyCode::Enter), FormEvent::Ready);
    assert!(!config_path.exists());
    let work = command.execute();
    let (progress, output) = hosted(move || runtime.block_on(work));
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
async fn drive(job: &mut Job, done: impl Fn(&Job) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !done(job) {
        job.collect(2000.0).await;
```

with:

```rust
fn drive(job: &mut Job, done: impl Fn(&Job) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !done(job) {
        job.collect(2000.0);
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
        })
        .await;
```

with:

```rust
        });
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
        drive(&mut job, Job::finished).await;
```

with:

```rust
        drive(&mut job, Job::finished);
```

In `tests/form_journeys.rs`, replace:

```rust
#[tokio::test(flavor = "multi_thread")]
async fn fast_navigation_keeps_paste_but_clears_exit_queue() {
```

with:

```rust
#[test]
fn fast_navigation_keeps_paste_but_clears_exit_queue() {
```

In `tests/form_journeys.rs`, replace:

```rust
        job.feed(key(KeyCode::Enter), 10000.0);
        job.collect(10000.0).await;
```

with:

```rust
        job.feed(key(KeyCode::Enter), 10000.0);
        job.collect(10000.0);
```

In `tests/form_journeys.rs`, replace:

```rust
    for _ in 0..3 {
        job.collect(10000.0).await;
```

with:

```rust
    for _ in 0..3 {
        job.collect(10000.0);
```

In `tests/form_journeys.rs`, replace:

```rust
    job.collect(10000.0).await;
```

with:

```rust
    job.collect(10000.0);
```

In `tests/form_journeys.rs`, replace:

```rust
    let mut fresh = create_job(calls.clone());
    fresh.collect(10000.0).await;
```

with:

```rust
    let mut fresh = create_job(calls.clone());
    fresh.collect(10000.0);
```

In `tests/form_journeys.rs`, replace:

```rust
    fresh.feed(key(KeyCode::Esc), 10000.0);
    fresh.collect(10000.0).await;
```

with:

```rust
    fresh.feed(key(KeyCode::Esc), 10000.0);
    fresh.collect(10000.0);
```

In `tests/form_lifecycle.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{layout::Size, text::Text};
```

In `tests/form_lifecycle.rs`, delete:

```rust
const fn key(code: KeyCode) -> Input {
    Input::Key(KeyEvent::new(code, KeyModifiers::NONE))
}
```

In `tests/form_lifecycle.rs`, replace:

```rust
    form.apply(key(code), 1000.0, (80, 24))
```

with:

```rust
    form.apply(&Input::Key(code.into()), 1000.0)
}
fn paste(form: &mut Forms, text: &str) {
    let _ = form.apply(&Input::Pasted(text.into()), 1000.0);
}
fn shown(form: &mut Forms) -> String {
    let lines = form.draw(1000.0, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
```

In `tests/form_lifecycle.rs`, replace:

```rust
    form.apply(Input::Pasted("unfinished note".into()), 1000.0, (80, 24));
    press(&mut form, KeyCode::Left);
    assert!(form.resume(&path("note")));
    assert_eq!(form.phase(), Phase::Collecting);
    assert!(
        form.render(1200.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("unfinished note")
    );
```

with:

```rust
    paste(&mut form, "unfinished note");
    let _ = press(&mut form, KeyCode::Left);
    assert!(form.resume(&path("note")));
    assert_eq!(form.phase(), Phase::Collecting);
    assert!(shown(&mut form).contains("unfinished note"));
```

In `tests/form_lifecycle.rs`, replace:

```rust
    press(&mut form, KeyCode::Left);
    assert!(!form.resume(&path("diaper")));
    assert!(!form.resume(&path("note")));
    assert!(form.render(1000.0, (80, 24), Theme::dark(false)).is_empty());
```

with:

```rust
    let _ = press(&mut form, KeyCode::Left);
    assert!(!form.resume(&path("diaper")));
    assert!(!form.resume(&path("note")));
    assert!(shown(&mut form).is_empty());
```

In `tests/form_lifecycle.rs`, replace:

```rust
        press(&mut form, code);
```

with:

```rust
        let _ = press(&mut form, code);
```

In `tests/form_lifecycle.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter);
    let execution = tokio::spawn(form.take_execution().unwrap());
    press(&mut form, KeyCode::Esc);
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter);
    let execution = tokio::spawn(form.take_execution().unwrap());
    let _ = press(&mut form, KeyCode::Esc);
```

In `tests/form_lifecycle.rs`, replace:

```rust
    let mut form = form(Arc::new(AtomicUsize::new(0)));
    form.apply(Input::Pasted("unfinished note".into()), 1000.0, (80, 24));
    press(&mut form, KeyCode::Left);
    let mut suspended = Some(form);
```

with:

```rust
    let mut form = form(Arc::new(AtomicUsize::new(0)));
    paste(&mut form, "unfinished note");
    let _ = press(&mut form, KeyCode::Left);
    let mut suspended = Some(form);
```

In `tests/form_lifecycle.rs`, replace:

```rust
    assert!(
        resumed
            .render(1000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("unfinished note")
    );
```

with:

```rust
    assert!(shown(&mut resumed).contains("unfinished note"));
```

In `tests/form_lifecycle.rs`, replace:

```rust
        press(&mut form, KeyCode::Left);
```

with:

```rust
        let _ = press(&mut form, KeyCode::Left);
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib commands::prepared`

Expected: FAIL. It does not compile: `no method named 'draw' found`.

- [ ] **Step 3: Open a prepared command**

In `src/commands/prepared/forms.rs`, replace:

```rust
use super::{CommandProgress, Execution};
```

with:

```rust
use super::Execution;
```

In `src/commands/prepared/forms.rs`, replace:

```rust
    theme::Theme,
};
use anyhow::Result;
use std::future::Future;

pub(super) trait PreparedForm: Send {
    fn apply(&mut self, input: Input, now: f64, size: (u16, u16)) -> FormEvent;
    fn render(&self, now: f64, size: (u16, u16), theme: Theme) -> Vec<String>;
    fn execute(self: Box<Self>) -> Execution;
    fn is_ready(&self) -> bool;
}

pub(super) struct Prepared<Form: FormModel, Execute> {
    pub state: Collection<Form>,
```

with:

```rust
    theme::{Theme, painted_to_lines},
};
use ratatui::{layout::Size, text::Line};

/// A command's form while it is filled in, with the work that its answers
/// start. It stays on the thread that draws it.
pub trait OpenForm {
    /// Gives it one key or one paste.
    fn apply(&mut self, input: &Input, now: f64) -> FormEvent;
    /// The question as it is now.
    fn draw(&mut self, now: f64, size: Size, theme: Theme) -> Vec<Line<'static>>;
    /// The work, once, after the form was completed.
    fn take_work(self: Box<Self>) -> Option<Execution>;
}

pub(super) struct FormWithWork<Model: FormModel, Execute> {
    pub form: FormState<Model>,
    pub size: Size,
```

In `src/commands/prepared/forms.rs`, replace:

```rust
pub(super) enum Collection<Form: FormModel> {
    Form(FormState<Form>),
    Answer(Form::Output),
}

impl<Form, Execute, Work> PreparedForm for Prepared<Form, Execute>
where
    Form: FormModel + Send + 'static,
    Form::Output: Send + 'static,
    Execute: FnOnce(Form::Output) -> Work + Send + 'static,
    Work: Future<Output = Result<CommandProgress>> + Send + 'static,
{
    fn apply(&mut self, input: Input, now: f64, size: (u16, u16)) -> FormEvent {
        match &mut self.state {
            Collection::Form(state) => state.apply(input, now, size),
            Collection::Answer(_) => FormEvent::Ready,
        }
    }
    fn render(&self, now: f64, size: (u16, u16), theme: Theme) -> Vec<String> {
        match &self.state {
            Collection::Form(state) => state.render(now, size, theme),
            Collection::Answer(_) => Vec::new(),
        }
    }
    fn is_ready(&self) -> bool {
        matches!(self.state, Collection::Answer(_))
    }
    fn execute(self: Box<Self>) -> Execution {
        let answer = match self.state {
            Collection::Form(state) => state.complete(),
            Collection::Answer(answer) => Ok(answer),
        };
        match answer {
            Ok(submission) => Box::pin((self.execute)(submission)),
            Err(error) => Box::pin(std::future::ready(Err(error))),
        }
```

with:

```rust
impl<Model, Execute> OpenForm for FormWithWork<Model, Execute>
where
    Model: FormModel,
    Execute: FnOnce(Model::Output) -> Execution,
{
    fn apply(&mut self, input: &Input, now: f64) -> FormEvent {
        let size = (self.size.width, self.size.height);
        self.form.apply(input.clone(), now, size)
    }

    fn draw(&mut self, now: f64, size: Size, theme: Theme) -> Vec<Line<'static>> {
        self.size = size;
        painted_to_lines(&self.form.render(now, (size.width, size.height), theme))
    }

    fn take_work(self: Box<Self>) -> Option<Execution> {
        self.form.complete().ok().map(self.execute)
```

In `src/commands/prepared/mod.rs`, replace:

```rust
pub use gates::{prepare, startup};

use crate::{
    prompt::{
        flow::{FormEvent, FormModel, FormState},
        host::Input,
    },
    theme::Theme,
};
use anyhow::Result;
```

with:

```rust
use forms::FormWithWork;
pub use forms::OpenForm;
pub use gates::{prepare, startup};

use crate::prompt::flow::{FormModel, FormState};
use anyhow::Result;
use ratatui::layout::Size;
```

In `src/commands/prepared/mod.rs`, replace:

```rust
/// Owns a typed form and its consuming executor without retaining prompt workers.
pub struct PreparedCommand {
    form: Box<dyn forms::PreparedForm>,
```

with:

```rust
/// A command with what it still has to ask, ready to be shown.
///
/// It is made where the network is. The form itself is made where it is drawn,
/// because it stays there.
pub struct PreparedCommand(Start);

enum Start {
    /// Everything was given. The work can begin.
    Work(Execution),
    /// Opens the form.
    Form(Box<dyn FnOnce() -> Box<dyn OpenForm> + Send>),
}

/// A command on the thread that draws it.
pub enum OpenCommand {
    /// Everything was given. The work can begin.
    Work(Execution),
    /// The form asks for the rest.
    Form(Box<dyn OpenForm>),
```

In `src/commands/prepared/mod.rs`, replace:

```rust
    pub fn create_prepared<Form, Execute, Work>(
        model: Form,
```

with:

```rust
    pub fn create_prepared<Model, Execute, Work>(
        model: Model,
```

In `src/commands/prepared/mod.rs`, replace:

```rust
        Form: FormModel + Send + 'static,
        Form::Output: Send + 'static,
        Execute: FnOnce(Form::Output) -> Work + Send + 'static,
        Work: Future<Output = Result<CommandProgress>> + Send + 'static,
    {
        let state = if model.route().is_empty() {
            forms::Collection::Answer(model.complete()?)
        } else {
            forms::Collection::Form(FormState::create_form(model, now)?)
        };
        Ok(Self {
            form: Box::new(forms::Prepared { state, execute }),
        })
    }

    /// Whether all inputs were supplied and no collection is necessary.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.form.is_ready()
    }

    /// Applies one key to the owned form, without performing I/O.
    pub fn apply(&mut self, input: Input, now: f64, size: (u16, u16)) -> FormEvent {
        self.form.apply(input, now, size)
    }

    /// Draws the current view from retained values.
    #[must_use]
    pub fn render(&self, now: f64, size: (u16, u16), theme: Theme) -> Vec<String> {
        self.form.render(now, size, theme)
    }

    /// Consumes the form so navigation cannot replay a submission.
    #[must_use]
    pub fn execute(self) -> Execution {
        self.form.execute()
```

with:

```rust
        Model: FormModel + Send + 'static,
        Model::Output: Send + 'static,
        Execute: FnOnce(Model::Output) -> Work + Send + 'static,
        Work: Future<Output = Result<CommandProgress>> + Send + 'static,
    {
        let execute = move |output| -> Execution { Box::pin(execute(output)) };
        if model.route().is_empty() {
            return Ok(Self(Start::Work(execute(model.complete()?))));
        }
        let form = FormState::create_form(model, now)?;
        Ok(Self(Start::Form(Box::new(move || {
            Box::new(FormWithWork {
                form,
                size: Size::new(80, 24),
                execute,
            })
        }))))
    }

    /// Opens the form, if there is one.
    #[must_use]
    pub fn open(self) -> OpenCommand {
        match self.0 {
            Start::Work(work) => OpenCommand::Work(work),
            Start::Form(open) => OpenCommand::Form(open()),
        }
```

In `src/tui/forms.rs`, replace:

```rust
    commands::prepared::{CommandProgress, Execution, PreparedCommand},
```

with:

```rust
    commands::prepared::{CommandProgress, Execution, OpenCommand, OpenForm, PreparedCommand},
```

In `src/tui/forms.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEventKind};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEventKind};
use ratatui::{layout::Size, text::Line};
```

In `src/tui/forms.rs`, replace:

```rust
    prepared: Option<PreparedCommand>,
```

with:

```rust
    form: Option<Box<dyn OpenForm>>,
    work: Option<Execution>,
```

In `src/tui/forms.rs`, replace:

```rust
        let phase = if prepared.is_ready() {
            Phase::Ready
        } else {
            Phase::Collecting
        };
        Self {
            path,
            prepared: Some(prepared),
            phase,
            home: false,
        }
    }
```

with:

```rust
        let mut forms = Self {
            path,
            form: None,
            work: None,
            phase: Phase::Ready,
            home: false,
        };
        forms.start(prepared);
        forms
    }

    /// Opens the form of a command, or goes past one that asks nothing.
    fn start(&mut self, prepared: PreparedCommand) {
        match prepared.open() {
            OpenCommand::Work(work) => {
                self.work = Some(work);
                self.phase = Phase::Ready;
            }
            OpenCommand::Form(form) => {
                self.form = Some(form);
                self.phase = Phase::Collecting;
            }
        }
    }

```

In `src/tui/forms.rs`, replace:

```rust
    pub fn apply(&mut self, input: Input, now: f64, size: (u16, u16)) -> FormEvent {
```

with:

```rust
    pub fn apply(&mut self, input: &Input, now: f64) -> FormEvent {
```

In `src/tui/forms.rs`, replace:

```rust
        if self.phase != Phase::Collecting {
            return FormEvent::Stay;
        }
        let event = self
            .prepared
            .as_mut()
            .expect("collecting draft")
            .apply(input, now, size);
        match event {
            FormEvent::Stay => {}
```

with:

```rust
        let Some(form) = self
            .form
            .as_mut()
            .filter(|_| self.phase == Phase::Collecting)
        else {
            return FormEvent::Stay;
        };
        let event = form.apply(input, now);
        match event {
```

In `src/tui/forms.rs`, replace:

```rust
            FormEvent::Ready => self.phase = Phase::Ready,
```

with:

```rust
            FormEvent::Ready => {
                self.work = self.form.take().and_then(OpenForm::take_work);
                self.phase = Phase::Ready;
            }
            FormEvent::Stay => {}
```

In `src/tui/forms.rs`, replace:

```rust
        self.prepared.take().map(PreparedCommand::execute)
```

with:

```rust
        self.work.take()
```

In `src/tui/forms.rs`, replace:

```rust
            CommandProgress::Continue(prepared) if !self.home => {
                self.phase = if prepared.is_ready() {
                    Phase::Ready
                } else {
                    Phase::Collecting
                };
                self.prepared = Some(*prepared);
            }
```

with:

```rust
            CommandProgress::Continue(prepared) if !self.home => self.start(*prepared),
```

In `src/tui/forms.rs`, replace:

```rust
    pub fn render(&self, now: f64, size: (u16, u16), theme: Theme) -> Vec<String> {
        self.prepared
            .as_ref()
            .map_or_else(Vec::new, |form| form.render(now, size, theme))
```

with:

```rust
    pub fn draw(&mut self, now: f64, size: Size, theme: Theme) -> Vec<Line<'static>> {
        let form = self.form.as_mut();
        form.map_or_else(Vec::new, |form| form.draw(now, size, theme))
```

In `src/tui/forms.rs`, replace:

```rust
        self.prepared = None;
```

with:

```rust
        (self.form, self.work) = (None, None);
```

- [ ] **Step 4: Run the preparation and the work as a task**

In `src/tui/job.rs`, replace:

```rust
use avandar_tui_kit::tasks::InputQueue;
use crossterm::event::{KeyCode, KeyEventKind};
use ratatui::text::Line;
use tokio::task::JoinHandle;
```

with:

```rust
use avandar_tui_kit::tasks::{AsyncTask, InputQueue, TaskStatus};
use crossterm::event::{KeyCode, KeyEventKind};
use ratatui::{layout::Size, text::Line};
```

In `src/tui/job.rs`, replace:

```rust

use crate::interactive::catalog::CommandPath;
```

with:

```rust

use crate::commands::prepared::CommandProgress;
use crate::interactive::catalog::CommandPath;
```

In `src/tui/job.rs`, replace:

```rust
use crate::theme::{Theme, painted_to_lines};
```

with:

```rust
use crate::theme::Theme;
```

In `src/tui/job.rs`, replace:

```rust
    handle: Option<JoinHandle<Outcome>>,
```

with:

```rust
    /// What runs where the network is: the preparation, then the work.
    task: AsyncTask<Outcome>,
```

In `src/tui/job.rs`, replace:

```rust
        let handle = work::prepare(path.clone(), globals.clone(), theme);
        Self::create_job(title, path.clone(), theme, channel, Some(handle))
```

with:

```rust
        let task = run(work::prepare(path.clone(), globals.clone(), theme));
        Self::create_job(title, path.clone(), theme, channel, task)
```

In `src/tui/job.rs`, replace:

```rust
        let handle = work::startup(globals.clone(), theme);
```

with:

```rust
        let task = run(work::startup(globals.clone(), theme));
```

In `src/tui/job.rs`, replace:

```rust
            CommandPath(vec!["setup".into()]),
            theme,
            channel,
            Some(handle),
        )
    }
```

with:

```rust
            CommandPath(vec!["setup".into()]),
            theme,
            channel,
            task,
        )
    }
```

In `src/tui/job.rs`, replace:

```rust
        handle: Option<JoinHandle<Outcome>>,
```

with:

```rust
        task: AsyncTask<Outcome>,
```

In `src/tui/job.rs`, replace:

```rust
            handle,
```

with:

```rust
            task,
```

In `src/tui/job.rs`, replace:

```rust
        let mut job = Self::create_job(title, path, theme, host::install(), None);
```

with:

```rust
        let mut job = Self::create_job(title, path, theme, host::install(), AsyncTask::new());
```

In `src/tui/job.rs`, replace:

```rust
            None,
```

with:

```rust
            AsyncTask::new(),
```

In `src/tui/job.rs`, replace:

```rust
        let handle = tokio::spawn(async move {
```

with:

```rust
        let task = run(async move {
```

In `src/tui/job.rs`, replace:

```rust
        Self::create_job(
            "Help".into(),
            CommandPath(Vec::new()),
            theme,
            channel,
            Some(handle),
        )
```

with:

```rust
        Self::create_job("Help".into(), CommandPath(Vec::new()), theme, channel, task)
```

In `src/tui/job.rs`, replace:

```rust
    pub async fn collect(&mut self, now: f64) {
        self.collect_host();
        if self.handle.as_ref().is_some_and(JoinHandle::is_finished) {
            let outcome = self
                .handle
                .take()
                .expect("finished worker")
                .await
                .unwrap_or(Outcome::Finished(Landing::Failed));
            self.accept_outcome(outcome);
```

with:

```rust
    pub fn collect(&mut self, now: f64) {
        self.collect_host();
        match self.task.collect() {
            TaskStatus::Finished(outcome) => self.accept_outcome(outcome),
            TaskStatus::Failed(_) => self.accept_outcome(Outcome::Finished(Landing::Failed)),
            _ => {}
```

In `src/tui/job.rs`, replace:

```rust
                self.handle = Some(work::execute(
                    Box::pin(async {
                        Ok(crate::commands::prepared::CommandProgress::Finished { home: true })
                    }),
```

with:

```rust
                let receipt = CommandProgress::Finished { home: true };
                self.task = run(work::execute(
                    Box::pin(std::future::ready(Ok(receipt))),
```

In `src/tui/job.rs`, replace:

```rust
                    forms.complete(crate::commands::prepared::CommandProgress::Continue(
                        prepared,
                    ));
```

with:

```rust
                    forms.complete(CommandProgress::Continue(prepared));
```

In `src/tui/job.rs`, replace:

```rust
        let size = host::size();
        let theme = self.theme;
        let draw = |forms: &Forms| painted_to_lines(&forms.render(now, size, theme));
```

with:

```rust
        let (width, height) = host::size();
        let theme = self.theme;
        let draw = |forms: &mut Forms| forms.draw(now, Size::new(width, height), theme);
```

In `src/tui/job.rs`, replace:

```rust
                forms.apply(input, now, size);
```

with:

```rust
                let _ = forms.apply(&input, now);
```

In `src/tui/job.rs`, replace:

```rust
            self.handle = Some(work::execute(execution, self.theme));
```

with:

```rust
            self.task = run(work::execute(execution, self.theme));
```

In `src/tui/job.rs`, replace:

```rust
            forms.apply(input.clone(), now, host::size());
```

with:

```rust
            let _ = forms.apply(&input, now);
```

In `src/tui/job.rs`, replace:

```rust
    matches!(input, Input::Key(key) if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release)
```

with:

```rust
    matches!(input, Input::Key(key) if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release)
}

/// Starts what a command does where the network is.
fn run(work: impl Future<Output = Outcome> + Send + 'static) -> AsyncTask<Outcome> {
    let mut task = AsyncTask::new();
    let _ = task.start(work);
    task
```

In `src/tui/job.rs`, replace:

```rust
    fn start_command() -> Job {
        let channel = host::install();
        let choose = || {
            let listing = Listing::new("Foods", "entries", COLUMNS).rows(foods());
            Outcome::Finished(settle(listing.choose(THEME).map(|_| false), THEME))
        };
        let handle = tokio::task::spawn_blocking(choose);
        let path = CommandPath(vec!["foods".into()]);
        Job::create_job("Foods".into(), path, THEME, channel, Some(handle))
```

with:

```rust
    ///
    /// It waits for its answers on a thread of the runtime, as every command
    /// does.
    fn start_command() -> Job {
        let channel = host::install();
        let task = run(async {
            let listing = Listing::new("Foods", "entries", COLUMNS).rows(foods());
            Outcome::Finished(settle(listing.choose(THEME).map(|_| false), THEME))
        });
        let path = CommandPath(vec!["foods".into()]);
        Job::create_job("Foods".into(), path, THEME, channel, task)
```

In `src/tui/job.rs`, replace:

```rust
    async fn land_after(mut job: Job, steps: &[(&str, &[KeyCode])]) -> Landing {
```

with:

```rust
    fn land_after(mut job: Job, steps: &[(&str, &[KeyCode])]) -> Landing {
```

In `src/tui/job.rs`, replace:

```rust
            job.collect(0.0).await;
```

with:

```rust
            job.collect(0.0);
```

In `src/tui/job.rs`, replace:

```rust
            tokio::time::sleep(Duration::from_millis(1)).await;
```

with:

```rust
            std::thread::sleep(Duration::from_millis(1));
```

In `src/tui/job.rs`, replace:

```rust
            .worker_threads(2)
            .enable_time()
            .build()
            .expect("a runtime");
        let landed = runtime.block_on(async { land_after(start(), steps).await });
        assert_eq!(landed, landing);
```

with:

```rust
            .worker_threads(1)
            .build()
            .expect("a runtime");
        let _entered = runtime.enter();
        assert_eq!(land_after(start(), steps), landing);
```

In `src/tui/job/work.rs`, delete:

```rust
use tokio::task::JoinHandle;
```

In `src/tui/job/work.rs`, replace:

```rust
pub(super) fn prepare(
    path: CommandPath,
    globals: SessionOptions,
    theme: Theme,
) -> JoinHandle<Outcome> {
    tokio::spawn(async move {
        match crate::interactive::operation::prepare(
            &path,
            &globals,
            theme,
            huckleberry_api::client::now_seconds(),
        )
        .await
        {
            Ok(Some(prepared)) => Outcome::Continue(Box::new(prepared)),
            Ok(None) => Outcome::Finished(settle(
                Box::pin(crate::interactive::operation::run(&path, &globals, theme)).await,
                theme,
            )),
            Err(error) => Outcome::Finished(settle(Err(error), theme)),
        }
    })
}

pub(super) fn execute(execution: Execution, theme: Theme) -> JoinHandle<Outcome> {
    tokio::spawn(async move { executed(execution.await, theme) })
```

with:

```rust
pub(super) async fn prepare(path: CommandPath, globals: SessionOptions, theme: Theme) -> Outcome {
    let now = huckleberry_api::client::now_seconds();
    match crate::interactive::operation::prepare(&path, &globals, theme, now).await {
        Ok(Some(prepared)) => Outcome::Continue(Box::new(prepared)),
        Ok(None) => Outcome::Finished(settle(
            Box::pin(crate::interactive::operation::run(&path, &globals, theme)).await,
            theme,
        )),
        Err(error) => Outcome::Finished(settle(Err(error), theme)),
    }
}

pub(super) async fn execute(execution: Execution, theme: Theme) -> Outcome {
    executed(execution.await, theme)
```

In `src/tui/job/work.rs`, replace:

```rust
pub(super) fn startup(globals: SessionOptions, theme: Theme) -> JoinHandle<Outcome> {
    tokio::spawn(async move {
        let result = async {
            let context = crate::interactive::session::load_context(&globals, theme)?;
            crate::commands::prepared::startup(context, huckleberry_api::client::now_seconds())
                .await
        }
        .await;
        match result {
            Ok(Some(prepared)) => Outcome::Continue(Box::new(prepared)),
            Ok(None) => Outcome::Finished(Landing::Home),
            Err(error) => Outcome::Finished(settle(Err(error), theme)),
        }
    })
}
```

with:

```rust
pub(super) async fn startup(globals: SessionOptions, theme: Theme) -> Outcome {
    match prepare_startup(&globals, theme).await {
        Ok(Some(prepared)) => Outcome::Continue(Box::new(prepared)),
        Ok(None) => Outcome::Finished(Landing::Home),
        Err(error) => Outcome::Finished(settle(Err(error), theme)),
    }
}

async fn prepare_startup(
    globals: &SessionOptions,
    theme: Theme,
) -> Result<Option<PreparedCommand>> {
    let context = crate::interactive::session::load_context(globals, theme)?;
    crate::commands::prepared::startup(context, huckleberry_api::client::now_seconds()).await
}
```

In `src/tui/mod.rs`, replace:

```rust
pub async fn run(cli: &Cli) -> Result<()> {
```

with:

```rust
pub fn run(cli: &Cli) -> Result<()> {
```

In `src/tui/mod.rs`, replace:

```rust
    let outcome = navigate(&mut shell, &mut app, &globals).await;
```

with:

```rust
    let outcome = navigate(&mut shell, &mut app, &globals);
```

In `src/tui/mod.rs`, replace:

```rust
async fn navigate(shell: &mut Shell, app: &mut App, globals: &SessionOptions) -> Result<()> {
```

with:

```rust
fn navigate(shell: &mut Shell, app: &mut App, globals: &SessionOptions) -> Result<()> {
```

In `src/tui/mod.rs`, replace:

```rust
            running.collect(now_seconds()).await;
```

with:

```rust
            running.collect(now_seconds());
```

In `src/commands/mod.rs`, replace:

```rust
        return Box::pin(crate::tui::run(cli)).await;
```

with:

```rust
        return crate::tui::run(cli);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let mut draft: Option<Forms> = None;
        loop {
            if let Some(job) = job.as_mut() {
                job.collect(10000.0).await;
            }
            shell.draw_with(&mut app, job.as_ref(), 10000.0)?;
```

with:

```rust
        let mut draft: Option<Forms> = None;
        loop {
            if let Some(job) = job.as_mut() {
                job.collect(10000.0);
            }
            shell.draw_with(&mut app, job.as_ref(), 10000.0)?;
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let mut job = Some(Job::resume(forms, Theme::dark(false)));
        loop {
            if let Some(job) = job.as_mut() {
                job.collect(10000.0).await;
            }
            shell.draw_with(&mut app, job.as_ref(), 10000.0)?;
```

with:

```rust
        let mut job = Some(Job::resume(forms, Theme::dark(false)));
        loop {
            if let Some(job) = job.as_mut() {
                job.collect(10000.0);
            }
            shell.draw_with(&mut app, job.as_ref(), 10000.0)?;
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --lib && cargo test --test form_journeys --test form_lifecycle`

Expected: PASS, 1,057 tests in all.

- [ ] **Step 6: Commit**

```sh
git add src tests
git commit -m "refactor: keep a form on the thread that draws it"
```

### Task 4: The engine

**Files:**

- Create: `src/prompt/flow/form.rs`, `src/prompt/flow/refusal.rs`,
  `src/prompt/flow/entry.rs`
- Change: `src/prompt/flow/mod.rs`, `src/prompt/flow/page.rs`,
  `src/prompt/flow/time.rs`, `src/prompt/flow/measurement.rs`,
  `src/prompt/flow/runner.rs`, `src/listing/browser.rs`, every form of a
  command, `src/setup/form.rs`, `src/commands/prepared/forms.rs`,
  `src/commands/prepared/mod.rs`, `src/tui/forms.rs`, `src/tui/job.rs`
- Delete: `src/prompt/flow/model.rs`, `src/prompt/flow/view.rs`,
  `src/prompt/flow/volume.rs`, `src/prompt/flow/fields.rs`,
  `src/prompt/flow/listing.rs`
- Test: `tests/form_refusals.rs`, `tests/form_controls.rs`,
  `tests/listing_search.rs` and the other tests of a form

- [ ] **Step 1: Write the failing tests**

What a refusal and a missing question look like, and which keys do nothing:

Create `tests/form_refusals.rs`:

```rust
//! A refusal stays until it was dealt with, and a question that cannot be shown
//! can be left and never answered.
use anyhow::{Result, bail};
use app::{
    cli::System,
    prompt::{
        flow::{
            self, Answer, BoxedControl, FormContext, FormModel, FormOutcome, FormState, FormValue,
            Page, ViewId,
            measurement::{Dimension, MeasurementState},
        },
        host::Input,
    },
    theme::Theme,
};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{layout::Size, text::Text};

const REASON: &str = "there is no weight to correct";

/// Which measurement to correct, and the measurement if there is one.
struct Correction {
    route: Vec<&'static str>,
    field: String,
}

impl Correction {
    fn page(&self, view: &ViewId) -> Result<Page> {
        if view.field == "field" {
            let fields = [("weight", "Weight"), ("height", "Height")];
            return Ok(Page::create_named_choices("Which one?", &fields, 0));
        }
        if self.field == "weight" {
            bail!(REASON);
        }
        let (metric, length) = (System::Metric, Dimension::Length);
        let height = MeasurementState::create_measurement("Height?", None, metric, length, false);
        Ok(Page::create_measurement(height))
    }
}

impl FormModel for Correction {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = String;

    fn route(&self) -> Vec<ViewId> {
        self.route.iter().copied().map(ViewId::new).collect()
    }

    fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view))
    }

    fn accept(&mut self, _: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        if let FormValue::Choice(field) = answer? {
            self.field = field;
        }
        Ok(())
    }

    fn output(&self, _: &FormContext) -> Result<String, String> {
        Ok(self.field.clone())
    }
}

fn open(route: &[&'static str], field: &str) -> FormState<Correction> {
    let correction = Correction {
        route: route.to_vec(),
        field: field.into(),
    };
    flow::open(correction, 1000.0)
}

fn press_key(form: &mut FormState<Correction>, key: KeyEvent) -> FormOutcome<String> {
    flow::apply(form, &Input::Key(key), 1000.0)
}

fn press(form: &mut FormState<Correction>, code: KeyCode) -> FormOutcome<String> {
    press_key(form, code.into())
}

fn shown(form: &mut FormState<Correction>) -> String {
    let lines = flow::draw(form, 1000.0, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
}

#[test]
fn a_refusal_stays_through_keys_that_do_nothing() {
    let mut form = open(&["measure"], "height");
    let _ = press(&mut form, KeyCode::Enter);
    let refusal = "`` is not a number";
    assert!(shown(&mut form).contains(refusal));
    let of_kind = |code, kind| KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind);
    for key in [
        KeyCode::F(5).into(),
        KeyCode::Up.into(),
        KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT),
        KeyEvent::new(KeyCode::Esc, KeyModifiers::ALT),
        of_kind(KeyCode::Enter, KeyEventKind::Release),
        of_kind(KeyCode::Char('4'), KeyEventKind::Release),
        of_kind(KeyCode::Enter, KeyEventKind::Repeat),
    ] {
        let _ = press_key(&mut form, key);
        assert!(shown(&mut form).contains(refusal), "{key:?}");
    }
    let _ = press(&mut form, KeyCode::Char('4'));
    assert!(!shown(&mut form).contains(refusal));
}

#[test]
fn a_question_that_cannot_be_shown_says_why_and_only_goes_back() {
    let mut form = open(&["field", "measure"], "");
    let _ = press(&mut form, KeyCode::Enter);
    let expected = format!("{REASON}\n← h/a back · Esc home");
    assert_eq!(shown(&mut form), expected);
    for code in [KeyCode::Enter, KeyCode::Right, KeyCode::Char('4')] {
        assert!(matches!(press(&mut form, code), FormOutcome::Ignored));
        assert_eq!(shown(&mut form), expected, "{code:?}");
    }
    let outcome = press(&mut form, KeyCode::Left);
    assert!(matches!(outcome, FormOutcome::Moved));
    let question = shown(&mut form);
    assert!(question.contains("> 1. Weight"), "{question}");
    assert!(question.ends_with(REASON), "{question}");
}

#[test]
fn another_answer_makes_the_question_that_could_not_be_shown() {
    let mut form = open(&["field", "measure"], "");
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Down);
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).starts_with("Height? In centimetres."));
}

#[test]
fn a_first_question_that_cannot_be_shown_is_left_as_any_other() {
    let leave = |code| press(&mut open(&["measure"], "weight"), code);
    assert!(matches!(leave(KeyCode::Enter), FormOutcome::Ignored));
    assert!(matches!(leave(KeyCode::Left), FormOutcome::Suspended));
    assert!(matches!(leave(KeyCode::Char('a')), FormOutcome::Suspended));
    assert!(matches!(leave(KeyCode::Esc), FormOutcome::WentHome));
    let cancel = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    let outcome = press_key(&mut open(&["measure"], "weight"), cancel);
    assert!(matches!(outcome, FormOutcome::Cancelled));
}
```

In `tests/form_controls.rs`, replace:

```rust
//! Navigation belongs to the form while text and dial editing keep their keys.
use app::{
    prompt::{
        flow::{ControlEvent, FormValue, View},
```

with:

```rust
//! The keys that lead out of a question, whatever it asks with.
use app::{
    prompt::{
        flow::{
            self, Answer, BoxedControl, FormContext, FormModel, FormOutcome, FormState, FormValue,
            Page, ViewId,
        },
```

In `tests/form_controls.rs`, replace:

```rust

const fn key(code: KeyCode) -> Input {
    Input::Key(KeyEvent::new(code, KeyModifiers::NONE))
}
fn choice() -> View {
    View::create_choices(
        "Pick",
        vec![("Yes".into(), FormValue::Choice("yes".into()))],
        0,
    )
```

with:

```rust
use ratatui::{layout::Size, text::Text};

/// A form with one question, which any answer completes.
struct OneQuestion {
    create_page: fn() -> Page,
    answer: Option<FormValue>,
}

impl FormModel for OneQuestion {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = FormValue;

    fn route(&self) -> Vec<ViewId> {
        vec![ViewId::new("question")]
    }

    fn create_control(&self, _: &ViewId, _: &FormContext) -> BoxedControl {
        Box::new((self.create_page)())
    }

    fn accept(&mut self, _: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        self.answer = Some(answer?);
        Ok(())
    }

    fn output(&self, _: &FormContext) -> Result<FormValue, String> {
        self.answer.clone().ok_or_else(|| "nothing yet".into())
    }
}

fn ask(create_page: fn() -> Page) -> FormState<OneQuestion> {
    let question = OneQuestion {
        create_page,
        answer: None,
    };
    flow::open(question, 1000.0)
}

fn choice() -> Page {
    Page::create_named_choices("Pick", &[("yes", "Yes")], 0)
}

fn note() -> Page {
    Page::create_text("Notes", "")
}

fn secret() -> Page {
    Page::create_secret("Password", "secret-value")
}

fn press_key(form: &mut FormState<OneQuestion>, key: KeyEvent) -> FormOutcome<FormValue> {
    flow::apply(form, &Input::Key(key), 1000.0)
}

fn press(form: &mut FormState<OneQuestion>, code: KeyCode) -> FormOutcome<FormValue> {
    press_key(form, KeyEvent::from(code))
}

fn shown_at(form: &mut FormState<OneQuestion>, size: Size) -> String {
    let lines = flow::draw(form, 1000.0, size, Theme::dark(false));
    Text::from(lines).to_string()
}

fn shown(form: &mut FormState<OneQuestion>) -> String {
    shown_at(form, Size::new(120, 24))
```

In `tests/form_controls.rs`, replace:

```rust
    for code in [
        KeyCode::Left,
        KeyCode::Char('h'),
        KeyCode::Char('a'),
        KeyCode::Char('H'),
        KeyCode::Char('A'),
    ] {
        assert_eq!(
            choice().apply(key(code), 1000.0, (120, 24)),
            ControlEvent::Back
        );
    }
    assert_eq!(
        choice().apply(key(KeyCode::Esc), 1000.0, (120, 24)),
        ControlEvent::Home
    );
    assert_eq!(
        choice().apply(key(KeyCode::Backspace), 1000.0, (120, 24)),
        ControlEvent::Stay
    );
    for code in [
        KeyCode::Enter,
        KeyCode::Right,
        KeyCode::Char('l'),
        KeyCode::Char('d'),
        KeyCode::Char(' '),
    ] {
        assert_eq!(
            choice().apply(key(code), 1000.0, (120, 24)),
            ControlEvent::Accept
        );
    }
    let hints = choice()
        .render(1000.0, (120, 24), Theme::dark(false))
        .join("\n");
```

with:

```rust
    let letters = ['h', 'a', 'H', 'A'].map(KeyCode::Char);
    for code in letters.into_iter().chain([KeyCode::Left]) {
        let outcome = press(&mut ask(choice), code);
        assert!(matches!(outcome, FormOutcome::Suspended), "{code:?}");
    }
    let outcome = press(&mut ask(choice), KeyCode::Esc);
    assert!(matches!(outcome, FormOutcome::WentHome));
    let outcome = press(&mut ask(choice), KeyCode::Backspace);
    assert!(matches!(outcome, FormOutcome::Ignored));
    let letters = ['l', 'd', ' '].map(KeyCode::Char);
    for code in letters.into_iter().chain([KeyCode::Enter, KeyCode::Right]) {
        let outcome = press(&mut ask(choice), code);
        assert!(matches!(outcome, FormOutcome::Completed(_)), "{code:?}");
    }
    let hints = shown(&mut ask(choice));
```

In `tests/form_controls.rs`, replace:

```rust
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

with:

```rust
    let rows = || Page::create_named_choices("Pick", &[("a", "A"), ("b", "B"), ("c", "C")], 0);
    let mut form = ask(rows);
    for digit in ['3', '2'] {
        let outcome = press(&mut form, KeyCode::Char(digit));
        assert!(matches!(outcome, FormOutcome::Consumed), "{digit}");
    }
    let outcome = press(&mut form, KeyCode::Enter);
    let expected = FormValue::Choice("b".into());
    assert!(matches!(outcome, FormOutcome::Completed(answer) if answer == expected));
```

In `tests/form_controls.rs`, replace:

```rust
    let mut view = View::create_text("Notes", "", false);
    for character in "haha quiet".chars() {
        view.apply(key(KeyCode::Char(character)), 1000.0, (120, 24));
    }
    view.apply(Input::Pasted("first\nsecond".into()), 1000.0, (120, 24));
    assert_eq!(
        view.apply(key(KeyCode::Left), 1000.0, (120, 24)),
        ControlEvent::Back
    );
    assert!(
        matches!(view.value(1000.0).unwrap(), FormValue::Text(value) if value == "haha quietfirstsecond")
    );
    let shown = view
        .render(1000.0, (120, 24), Theme::dark(false))
        .join("\n");
```

with:

```rust
    let mut form = ask(note);
    for character in "haha quiet".chars() {
        let _ = press(&mut form, KeyCode::Char(character));
    }
    let _ = flow::apply(&mut form, &Input::Pasted("first\nsecond".into()), 1000.0);
    let outcome = press(&mut form, KeyCode::Left);
    assert!(matches!(outcome, FormOutcome::Suspended));
    let shown = shown(&mut form);
    assert!(shown.contains("> haha quietfirstsecond"), "{shown}");
```

In `tests/form_controls.rs`, replace:

```rust
fn a_held_key_types_and_deletes_and_never_sends() {
    let mut view = View::create_text("Notes", "a", false);
    let mut hold = |code, kind| {
        let key = KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind);
        let event = view.apply(Input::Key(key), 1000.0, (120, 24));
        assert_eq!(event, ControlEvent::Stay, "{code:?}");
        let value = view.value(1000.0).unwrap();
        matches!(value, FormValue::Text(text) if text == "aa")
    };
    let letter = KeyCode::Char('a');
    assert!(hold(letter, KeyEventKind::Repeat));
    assert!(hold(letter, KeyEventKind::Release));
    for code in [KeyCode::Enter, KeyCode::Left, KeyCode::Esc] {
        assert!(hold(code, KeyEventKind::Repeat), "{code:?}");
    }
    assert!(!hold(KeyCode::Backspace, KeyEventKind::Repeat));
}

#[test]
fn reopened_secret_is_masked() {
    let mut view = View::create_text("Password", "secret-value", true);
    view.apply(key(KeyCode::Left), 1000.0, (120, 24));
    let shown = view
        .render(1000.0, (120, 24), Theme::dark(false))
        .join("\n");
    assert!(shown.contains("************"));
    assert!(!shown.contains("secret-value"));
    assert!(
        matches!(view.value(1000.0).unwrap(), FormValue::Text(value) if value == "secret-value")
    );
```

with:

```rust
fn reopened_secret_is_masked() {
    let mut form = ask(secret);
    let _ = press(&mut form, KeyCode::Left);
    let shown = shown(&mut form);
    assert!(shown.contains("************"));
    assert!(!shown.contains("secret-value"));
    let outcome = press(&mut form, KeyCode::Enter);
    let expected = FormValue::Text("secret-value".into());
    assert!(matches!(outcome, FormOutcome::Completed(answer) if answer == expected));
```

In `tests/form_controls.rs`, replace:

```rust
    let mut view = choice();
    let control = |character| {
        Input::Key(KeyEvent::new(
            KeyCode::Char(character),
            KeyModifiers::CONTROL,
        ))
    };
    assert_eq!(
        view.apply(control('h'), 1000.0, (120, 24)),
        ControlEvent::Stay
    );
    assert_eq!(
        view.apply(control('c'), 1000.0, (120, 24)),
        ControlEvent::Cancel
```

with:

```rust
    let control = |letter| KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
    let outcome = press_key(&mut ask(choice), control('h'));
    assert!(matches!(outcome, FormOutcome::Ignored));
    for create_page in [choice, note] {
        let outcome = press_key(&mut ask(create_page), control('c'));
        assert!(matches!(outcome, FormOutcome::Cancelled));
    }
}

#[test]
fn a_held_key_does_not_leave_a_question_that_has_just_come_up() {
    let mut form = ask(choice);
    for code in [KeyCode::Left, KeyCode::Char('h'), KeyCode::Esc] {
        let held = KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Repeat);
        let outcome = press_key(&mut form, held);
        assert!(matches!(outcome, FormOutcome::Consumed), "{code:?}");
    }
}

fn time() -> Page {
    let calendar = app::domain::Calendar::new("UTC").expect("a zone");
    Page::create_event_time("When?", &calendar, None, 1000.0)
}

fn amount() -> Page {
    Page::create_amount("How much?", app::cli::Units::Ml, None, false)
}

const fn of_kind(code: KeyCode, kind: KeyEventKind) -> KeyEvent {
    KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind)
}

#[test]
fn a_held_key_types_and_deletes_and_never_sends() {
    let mut form = ask(note);
    let _ = press(&mut form, KeyCode::Char('a'));
    let hold = |form: &mut FormState<OneQuestion>, code| {
        for _ in 0..3 {
            let outcome = press_key(form, of_kind(code, KeyEventKind::Repeat));
            assert!(!matches!(outcome, FormOutcome::Completed(_)), "{code:?}");
        }
    };
    hold(&mut form, KeyCode::Char('a'));
    assert!(shown(&mut form).contains("> aaaa\n"));
    let _ = press_key(
        &mut form,
        of_kind(KeyCode::Char('a'), KeyEventKind::Release),
    );
    hold(&mut form, KeyCode::Backspace);
    assert!(shown(&mut form).contains("> a\n"));
    hold(&mut form, KeyCode::Enter);
    let word = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    let _ = press_key(&mut form, word);
    assert!(shown(&mut form).contains("> \n"), "a word goes at once");
}

#[test]
fn a_held_arrow_goes_on_turning_and_moving() {
    let mut form = ask(amount);
    let hold = |form: &mut FormState<OneQuestion>, code| {
        for _ in 0..3 {
            let _ = press_key(form, of_kind(code, KeyEventKind::Repeat));
        }
    };
    hold(&mut form, KeyCode::Down);
    hold(&mut form, KeyCode::Tab);
    let _ = press_key(&mut form, of_kind(KeyCode::Down, KeyEventKind::Release));
    let outcome = press(&mut form, KeyCode::Enter);
    let expected = FormValue::Volume {
        units: app::cli::Units::Ml,
        amount: 63.0,
    };
    assert!(matches!(outcome, FormOutcome::Completed(answer) if answer == expected));
    let rows = || {
        let rows = [("a", "A"), ("b", "B"), ("c", "C"), ("d", "D")];
        Page::create_named_choices("Pick", &rows, 0)
    };
    let mut form = ask(rows);
    hold(&mut form, KeyCode::Down);
    assert!(shown(&mut form).contains("> 4. D"));
}

#[test]
fn left_and_escape_do_nothing_while_another_key_is_held_down() {
    for create_page in [choice, note, secret, amount, time] {
        for modifiers in [KeyModifiers::SHIFT, KeyModifiers::ALT] {
            for code in [KeyCode::Left, KeyCode::Esc] {
                let mut form = ask(create_page);
                let before = shown(&mut form);
                let outcome = press_key(&mut form, KeyEvent::new(code, modifiers));
                assert!(matches!(outcome, FormOutcome::Ignored), "{code:?}");
                assert_eq!(shown(&mut form), before, "{modifiers:?} {code:?}");
            }
        }
    }
    // The minutes are the second column of a time, and Left goes to the hours.
    let mut form = ask(time);
    let before = shown(&mut form);
    let _ = press(&mut form, KeyCode::Left);
    assert_ne!(shown(&mut form), before);
}

#[test]
fn what_is_wrong_with_an_answer_is_a_warning_right_below_the_keys() {
    let page = || {
        let system = app::cli::System::Metric;
        let weight = app::prompt::flow::measurement::MeasurementState::create_measurement(
            "Weight?",
            None,
            system,
            app::prompt::flow::measurement::Dimension::Weight,
            false,
        );
        Page::create_measurement(weight)
    };
    let mut form = ask(page);
    let outcome = press(&mut form, KeyCode::Enter);
    assert!(matches!(outcome, FormOutcome::Consumed));
    let theme = Theme::dark(true);
    let lines = flow::draw(&mut form, 1000.0, Size::new(60, 24), theme);
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(lines[2].to_string().starts_with("← back"));
    let trouble = "`` is not a number";
    assert_eq!(theme.paint_line(&lines[3]), theme.warning(trouble));
    let _ = press(&mut form, KeyCode::Char('4'));
    assert!(
        !shown(&mut form).contains(trouble),
        "gone with the next key"
```

In `tests/form_controls.rs`, replace:

```rust
    use app::prompt::flow::{FormValue, View};
    let view = View::create_choices(
        "Which setting?",
        (0..10)
            .map(|index| {
                (
                    format!("Setting {index}"),
                    FormValue::Choice(index.to_string()),
                )
            })
            .collect(),
        0,
    );
    let lines = view.render(10000.0, (80, 10), app::theme::Theme::dark(false));
    assert!(
        lines.len() <= 10,
        "a second footer must not push the question out of the panel: {lines:?}"
    );
    assert!(lines[0].contains("Which setting?"));
```

with:

```rust
    let settings = || {
        let to_row = |index: usize| {
            let answer = FormValue::Choice(index.to_string());
            (format!("Setting {index}"), answer)
        };
        Page::create_choices("Which setting?", (0..10).map(to_row).collect(), 0)
    };
    let shown = shown_at(&mut ask(settings), Size::new(80, 10));
    assert!(
        shown.lines().count() <= 10,
        "a second footer must not push the question out of the panel: {shown}"
    );
    assert!(shown.starts_with("Which setting?"), "{shown}");
```

In `tests/form_pages.rs`, delete:

```rust
fn a_page_that_cannot_be_made_says_why() {
    let mut page = Page::boxed(Err(anyhow::anyhow!("that entry is gone")));
    page.record_size(SIZE);
    let lines = page.to_lines(SIZE, &Theme::dark(false).shared());
    assert_eq!(lines[0].to_string(), "that entry is gone");
    let context = FormContext { now: NOW };
    let outcome = page.handle_key(&KeyEvent::from(KeyCode::Enter), &context);
    assert!(matches!(outcome, ControlOutcome::Ignored));
}

#[test]
```

A list in a form. The assertions stay, the form behind them changes:

In `tests/listing_search.rs`, replace:

```rust
        flow::{FormEvent, FormModel, FormState, FormValue, View, ViewId, listing::ListingControl},
        host::{self, Input, Reply, Request},
    },
    theme::{Theme, painted_to_lines},
};
use crossterm::event::{KeyCode, KeyEvent};
```

with:

```rust
        flow::{
            self, Answer, BoxedControl, FormContext, FormModel, FormOutcome, FormState, FormValue,
            Page, ViewId,
        },
        host::{self, Input, Reply, Request},
    },
    theme::Theme,
};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

In `tests/listing_search.rs`, replace:

```rust
impl FormModel for FoodForm {
```

with:

```rust
impl FormModel for FoodForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
```

In `tests/listing_search.rs`, replace:

```rust
        let (field, owner) = ("food", None);
        vec![ViewId { field, owner }]
    }

    fn create_view(&self, _: &ViewId, _: f64) -> anyhow::Result<View> {
        let listing = ListingControl::create_listing("Foods", COLUMNS, foods(), None);
        Ok(View::create_listing(listing))
    }

    fn accept(&mut self, _: &ViewId, value: FormValue, _: f64) -> anyhow::Result<()> {
        if let FormValue::Picked(food) = value {
```

with:

```rust
        vec![ViewId::new("food")]
    }

    fn create_control(&self, _: &ViewId, _: &FormContext) -> BoxedControl {
        Box::new(Page::create_listing("Foods", COLUMNS, foods(), None))
    }

    fn accept(&mut self, _: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        if let FormValue::Picked(food) = answer? {
```

In `tests/listing_search.rs`, replace:

```rust
    fn complete(&self) -> anyhow::Result<String> {
```

with:

```rust
    fn output(&self, _: &FormContext) -> Result<String, String> {
```

In `tests/listing_search.rs`, replace:

```rust
    let mut form = FormState::create_form(FoodForm(None), 0.0).unwrap();
    let draw = |form: &FormState<FoodForm>| {
        Text::from(painted_to_lines(&form.render(0.0, SIZE, THEME))).to_string()
    };
    let (mut screens, mut end) = (vec![draw(&form)], End::Open);
    for input in inputs {
        assert_eq!(end, End::Open, "nobody takes {input:?}");
        end = match form.apply(input, 0.0, SIZE) {
            FormEvent::Stay => End::Open,
            FormEvent::Ready => End::Chosen(form.complete().unwrap()),
            FormEvent::Home => End::Home,
            FormEvent::Suspend | FormEvent::Cancel => End::Back,
        };
        screens.push(draw(&form));
```

with:

```rust
    let mut form = flow::open(FoodForm(None), 0.0);
    let draw = |form: &mut FormState<FoodForm>| {
        Text::from(flow::draw(form, 0.0, SIZE.into(), THEME)).to_string()
    };
    let (mut screens, mut end) = (vec![draw(&mut form)], End::Open);
    for input in inputs {
        assert_eq!(end, End::Open, "nobody takes {input:?}");
        end = match flow::apply(&mut form, &input, 0.0) {
            FormOutcome::Completed(food) => End::Chosen(food),
            FormOutcome::WentHome => End::Home,
            FormOutcome::Suspended | FormOutcome::Cancelled => End::Back,
            _ => End::Open,
        };
        screens.push(draw(&mut form));
```

In `tests/listing_search.rs`, replace:

```rust
    journey.assert_shows(&["filter: tea", "› 8. tea mint"]);
}
```

with:

```rust
    journey.assert_shows(&["filter: tea", "› 8. tea mint"]);
}

/// Left and Escape mean something else with another key held down, and a held
/// Enter was let go of too late.
#[test]
fn a_form_leaves_a_search_and_a_filter_alone_for_keys_that_mean_something_else() {
    let held_enter =
        KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, KeyEventKind::Repeat);
    let combined = [KeyModifiers::SHIFT, KeyModifiers::ALT]
        .into_iter()
        .flat_map(|modifiers| {
            [KeyCode::Left, KeyCode::Esc].map(|code| KeyEvent::new(code, modifiers))
        });
    let keys: Vec<KeyEvent> = combined.chain([held_enter]).collect();
    for typed in ["", "/tea m", "/tea\r5", "/zzz\r"] {
        let mut inputs = to_inputs(&[Keys(typed)]);
        let num_typed = inputs.len();
        inputs.extend(keys.iter().copied().map(Input::Key));
        let journey = in_a_form(inputs);
        assert_eq!(journey.end, End::Open, "{typed:?}");
        for screen in &journey.screens[num_typed..] {
            assert_eq!(screen, &journey.screens[num_typed], "{typed:?}");
        }
    }
}
```

In `tests/menu_choices.rs`, replace:

```rust
    use app::prompt::flow::View;
    use app::theme::{Theme, Tone};
    let view = View::create_text("Note", "", false)
        .with_description("Sleeping since りんご time".into(), Tone::Muted);
    let drawn = |columns| view.render(0.0, (columns, 12), Theme::dark(false));
```

with:

```rust
    use app::prompt::flow::{FormContext, Page};
    use app::theme::{Theme, Tone};
    use avandar_tui_kit::widgets::input::Control;
    let page = Page::create_text("Note", "");
    let mut page = page.with_notice("Sleeping since りんご time".into(), Tone::Muted);
    page.refresh(&FormContext { now: 0.0 });
    let drawn = |columns| {
        let size = ratatui::layout::Size::new(columns, 12);
        let lines = page.to_lines(size, &Theme::dark(false).shared());
        let lines = lines.iter().map(ToString::to_string);
        lines.collect::<Vec<_>>()
    };
```

The forms of the commands, opened and drawn the new way:

In `tests/form_diaper.rs`, replace:

```rust
        flow::{FormEvent, FormState},
```

with:

```rust
        flow::{self, FormOutcome, FormState, Questions},
```

In `tests/form_diaper.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
type Form = FormState<DiaperForm>;
fn form(potty: bool) -> Form {
    Form::create_form(
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{layout::Size, text::Text};
type Form = FormState<DiaperForm>;
fn form(potty: bool) -> Form {
    flow::open(
```

In `tests/form_diaper.rs`, replace:

```rust
    .unwrap()
}
fn press(form: &mut Form, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
}
fn choose(form: &mut Form, digit: char) {
    press(form, KeyCode::Char(digit));
    press(form, KeyCode::Enter);
```

with:

```rust
}
fn press<Model: Questions>(
    form: &mut FormState<Model>,
    code: KeyCode,
) -> FormOutcome<Model::Output> {
    flow::apply(form, &Input::Key(KeyEvent::from(code)), 10000.0)
}

fn paste<Model: Questions>(form: &mut FormState<Model>, text: &str) {
    let _ = flow::apply(form, &Input::Pasted(text.into()), 10000.0);
}

/// The answers of a form that Enter completes.
#[track_caller]
fn submit<Model: Questions>(form: &mut FormState<Model>) -> Model::Output {
    match press(form, KeyCode::Enter) {
        FormOutcome::Completed(output) => output,
        outcome => panic!("the form is not complete: {outcome:?}"),
    }
}

fn shown<Model: Questions>(form: &mut FormState<Model>) -> String {
    let lines = flow::draw(form, 10000.0, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
}
fn choose(form: &mut Form, digit: char) {
    let _ = press(form, KeyCode::Char(digit));
    let _ = press(form, KeyCode::Enter);
```

In `tests/form_diaper.rs`, replace:

```rust
        assert_eq!(press(form, KeyCode::Left), FormEvent::Stay);
    }
}
fn shown(form: &Form) -> String {
    form.render(10000.0, (80, 24), Theme::dark(false))
        .join("\n")
```

with:

```rust
        assert!(matches!(press(form, KeyCode::Left), FormOutcome::Moved));
    }
```

In `tests/form_diaper.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter); // now
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter); // now
```

In `tests/form_diaper.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter); // skip consistency
    press(&mut form, KeyCode::Enter); // no rash
    form.apply(Input::Pasted("remember this".into()), 10000.0, (80, 24));
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter); // skip consistency
    let _ = press(&mut form, KeyCode::Enter); // no rash
    paste(&mut form, "remember this");
```

In `tests/form_diaper.rs`, replace:

```rust
        press(&mut form, KeyCode::Up);
    }
    press(&mut form, KeyCode::Enter);
    for _ in 0..5 {
        press(&mut form, KeyCode::Enter);
    }
    assert!(shown(&form).contains("remember this"));
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let submission = form.complete().unwrap();
```

with:

```rust
        let _ = press(&mut form, KeyCode::Up);
    }
    let _ = press(&mut form, KeyCode::Enter);
    for _ in 0..5 {
        let _ = press(&mut form, KeyCode::Enter);
    }
    assert!(shown(&mut form).contains("remember this"));
    let submission = submit(&mut form);
```

In `tests/form_diaper.rs`, replace:

```rust
    for _ in 0..2 {
        press(&mut form, KeyCode::Enter);
    }
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let details = form.complete().unwrap().details;
```

with:

```rust
    for _ in 0..2 {
        let _ = press(&mut form, KeyCode::Enter);
    }
    let details = submit(&mut form).details;
```

In `tests/form_diaper.rs`, replace:

```rust
    for _ in 0..4 {
        press(&mut form, KeyCode::Enter);
    }
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let details = form.complete().unwrap().details;
```

with:

```rust
    for _ in 0..4 {
        let _ = press(&mut form, KeyCode::Enter);
    }
    let details = submit(&mut form).details;
```

In `tests/form_diaper.rs`, replace:

```rust
    let mut form = form(true);
    press(&mut form, KeyCode::Enter);
```

with:

```rust
    let mut form = form(true);
    let _ = press(&mut form, KeyCode::Enter);
```

In `tests/form_diaper.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter);
    for _ in 0..3 {
        press(&mut form, KeyCode::Enter);
    }
    assert!(shown(&form).contains("Anything to note?"));
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let submission = form.complete().unwrap();
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter);
    for _ in 0..3 {
        let _ = press(&mut form, KeyCode::Enter);
    }
    assert!(shown(&mut form).contains("Anything to note?"));
    let submission = submit(&mut form);
```

In `tests/form_entries.rs`, replace:

```rust
        flow::{FormEvent, FormModel, FormState, FormValue, fields, listing::ListingControl},
```

with:

```rust
        flow::{
            self, FormContext, FormModel, FormOutcome, FormState, FormValue, Page, Questions,
            ViewId, listing::ListingControl,
        },
```

In `tests/form_entries.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use huckleberry_api::RowRef;
```

with:

```rust
use avandar_tui_kit::widgets::input::Control;
use crossterm::event::{KeyCode, KeyEvent};
use huckleberry_api::RowRef;
use ratatui::{layout::Size, text::Text};

const NOW: FormContext = FormContext { now: 10000.0 };
```

In `tests/form_entries.rs`, replace:

```rust
fn press<Form: FormModel>(form: &mut FormState<Form>, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
```

with:

```rust
fn press<Model: Questions>(
    form: &mut FormState<Model>,
    code: KeyCode,
) -> FormOutcome<Model::Output> {
    flow::apply(form, &Input::Key(KeyEvent::from(code)), 10000.0)
}

fn paste<Model: Questions>(form: &mut FormState<Model>, text: &str) {
    let _ = flow::apply(form, &Input::Pasted(text.into()), 10000.0);
}

/// The answers of a form that Enter completes.
#[track_caller]
fn submit<Model: Questions>(form: &mut FormState<Model>) -> Model::Output {
    match press(form, KeyCode::Enter) {
        FormOutcome::Completed(output) => output,
        outcome => panic!("the form is not complete: {outcome:?}"),
    }
}

fn shown<Model: Questions>(form: &mut FormState<Model>) -> String {
    let lines = flow::draw(form, 10000.0, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
```

In `tests/form_entries.rs`, replace:

```rust
    FormState::create_form(
```

with:

```rust
    flow::open(
```

In `tests/form_entries.rs`, replace:

```rust
    .unwrap()
}
fn edit_note(form: &mut FormState<EditForm>) {
    press(form, KeyCode::Char('4'));
    press(form, KeyCode::Enter); // notes
    press(form, KeyCode::Char('2'));
    press(form, KeyCode::Enter); // change
}
```

with:

```rust
}
fn edit_note(form: &mut FormState<EditForm>) {
    let _ = press(form, KeyCode::Char('4'));
    let _ = press(form, KeyCode::Enter); // notes
    let _ = press(form, KeyCode::Char('2'));
    let _ = press(form, KeyCode::Enter); // change
}
/// Gives one answer straight to the questions.
fn answer(model: &mut impl Questions, view: &ViewId, value: FormValue) -> Result<(), String> {
    model.accept(view, Ok(value), &NOW)
}

```

In `tests/form_entries.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter);
    edit_note(&mut form);
    form.apply(Input::Pasted(" changed".into()), 10000.0, (80, 24));
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Char('2'));
    press(&mut form, KeyCode::Enter); // time
    press(&mut form, KeyCode::Left); // absolute begins hours
    press(&mut form, KeyCode::Char('1'));
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    assert!(
        form.complete()
            .unwrap()
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter);
    edit_note(&mut form);
    paste(&mut form, " changed");
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Char('2'));
    let _ = press(&mut form, KeyCode::Enter); // time
    let _ = press(&mut form, KeyCode::Left); // absolute begins hours
    let _ = press(&mut form, KeyCode::Char('1'));
    assert!(
        submit(&mut form)
```

In `tests/form_entries.rs`, replace:

```rust
    press(&mut form, KeyCode::Down);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Enter);
    assert_eq!(form.complete().unwrap().target.token, "sleep/b");
```

with:

```rust
    let _ = press(&mut form, KeyCode::Down);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Enter);
    assert_eq!(form.model().output(&NOW).unwrap().target.token, "sleep/b");
```

In `tests/form_entries.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter);
    edit_note(&mut form);
    form.apply(Input::Pasted(" changed".into()), 10000.0, (80, 24));
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Down);
    press(&mut form, KeyCode::Enter);
    edit_note(&mut form);
    let shown = form
        .render(10000.0, (80, 24), Theme::dark(false))
        .join("\n");
    assert!(shown.contains("> B"), "{shown}");
    assert!(!shown.contains("A changed"));
}
#[test]
fn deleted_row_is_not_retargeted() {
    let mut listing = ListingControl::create_listing("Entries", COLUMNS, rows(), None);
    let rows = vec![Row::new("sleep/b", ["B".into()])];
    listing.refresh(ListingControl::create_listing(
        "Entries", COLUMNS, rows, None,
    ));
    assert!(listing.value().is_err());
    listing.apply(
        Input::Key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)),
        (80, 24),
    );
    assert!(matches!(listing.value().unwrap(),FormValue::Picked(value) if value=="sleep/b"));
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter);
    edit_note(&mut form);
    paste(&mut form, " changed");
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Down);
    let _ = press(&mut form, KeyCode::Enter);
    edit_note(&mut form);
    let shown = shown(&mut form);
    assert!(shown.contains("> B"), "{shown}");
    assert!(!shown.contains("A changed"));
```

In `tests/form_entries.rs`, replace:

```rust
    model
        .accept(
            &fields::create_id("entry"),
            FormValue::Picked("sleep/a".into()),
            10000.0,
        )
        .unwrap();
    model
        .accept(
            &fields::create_id("confirm"),
            FormValue::Choice("yes".into()),
            10000.0,
        )
        .unwrap();
    model
        .accept(
            &fields::create_id("entry"),
            FormValue::Picked("sleep/b".into()),
            10000.0,
        )
        .unwrap();
    assert!(model.complete().is_err());
    let view = model
        .create_view(model.route().last().unwrap(), 10000.0)
        .unwrap();
    assert!(matches!(view.value(10000.0).unwrap(),FormValue::Choice(value) if value=="no"));
```

with:

```rust
    answer(
        &mut model,
        &ViewId::new("entry"),
        FormValue::Picked("sleep/a".into()),
    )
    .unwrap();
    answer(
        &mut model,
        &ViewId::new("confirm"),
        FormValue::Choice("yes".into()),
    )
    .unwrap();
    answer(
        &mut model,
        &ViewId::new("entry"),
        FormValue::Picked("sleep/b".into()),
    )
    .unwrap();
    assert!(model.output(&NOW).is_err());
    let mut form = flow::open(model, 10000.0);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Up);
    let outcome = press(&mut form, KeyCode::Enter);
    assert!(matches!(outcome, FormOutcome::Cancelled), "No comes first");
```

In `tests/form_entries.rs`, replace:

```rust
            kind: app::cli::BottleKind::Formula,
            notes: None,
        })),
        timer: None,
    };
    let mut form = FormState::create_form(
        EditForm::create_edit(
            Calendar::new("UTC").unwrap(),
            vec![],
            vec![target],
```

with:

```rust
            kind: app::cli::BottleKind::Formula,
            notes: None,
        })),
        timer: None,
    };
    let mut form = flow::open(
        EditForm::create_edit(
            Calendar::new("UTC").unwrap(),
            vec![],
            vec![target],
```

In `tests/form_entries.rs`, replace:

```rust
    )
    .unwrap();
    press(&mut form, KeyCode::Char('3'));
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
    assert!(form.complete().unwrap().changes.is_empty());
```

with:

```rust
    );
    let _ = press(&mut form, KeyCode::Char('3'));
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
    assert!(form.model().output(&NOW).unwrap().changes.is_empty());
```

In `tests/form_entries.rs`, replace:

```rust
        draft: None,
        timer: None,
    };
    let mut form = FormState::create_form(
        EditForm::create_edit(
            Calendar::new("UTC").unwrap(),
```

with:

```rust
        draft: None,
        timer: None,
    };
    let mut form = flow::open(
        EditForm::create_edit(
            Calendar::new("UTC").unwrap(),
```

In `tests/form_entries.rs`, replace:

```rust
    )
    .unwrap();
    press(&mut form, KeyCode::Char('2'));
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
    assert!(
        form.render(10000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("Fields to change")
    );
    assert_eq!(form.complete().unwrap().started, None);
```

with:

```rust
    );
    let _ = press(&mut form, KeyCode::Char('2'));
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("Fields to change"));
    assert_eq!(form.model().output(&NOW).unwrap().started, None);
```

In `tests/form_entries.rs`, replace:

```rust
            reaction: None,
            notes: None,
        })),
        timer: None,
    };
    let mut form = FormState::create_form(
        EditForm::create_edit(
            Calendar::new("UTC").unwrap(),
            vec![],
            vec![target],
```

with:

```rust
            reaction: None,
            notes: None,
        })),
        timer: None,
    };
    let mut form = flow::open(
        EditForm::create_edit(
            Calendar::new("UTC").unwrap(),
            vec![],
            vec![target],
```

In `tests/form_entries.rs`, replace:

```rust
    )
    .unwrap();
    press(&mut form, KeyCode::Char('3'));
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Char('2'));
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Char('2'));
    press(&mut form, KeyCode::Enter);
    form.apply(Input::Pasted("Pear".into()), 10000.0, (80, 24));
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Char('1'));
    press(&mut form, KeyCode::Enter);
    assert!(
        form.complete()
```

with:

```rust
    );
    let _ = press(&mut form, KeyCode::Char('3'));
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Char('2'));
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Char('2'));
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, "Pear");
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Char('1'));
    let _ = press(&mut form, KeyCode::Enter);
    assert!(
        form.model()
            .output(&NOW)
```

In `tests/form_entries.rs`, replace:

```rust
    let mut list = ListingControl::create_listing("Entries", COLUMNS, rows, None);
    let key = |code| Input::Key(KeyEvent::new(code, KeyModifiers::NONE));
    for _ in 0..15 {
        list.apply(key(KeyCode::Down), (80, 10));
    }
    let before = list.render((80, 10), Theme::dark(false));
    list.apply(key(KeyCode::Up), (80, 10));
    let after = list.render((80, 10), Theme::dark(false));
    assert_eq!(before[3], after[3]);
```

with:

```rust
    let listing = ListingControl::create_listing("Entries", COLUMNS, rows, None);
    let mut page = Page::create_listing(listing);
    let size = Size::new(80, 10);
    page.record_size(size);
    let press = |page: &mut Page, code: KeyCode| {
        let _ = page.handle_key(&code.into(), &NOW);
        page.to_lines(size, &Theme::dark(false).shared())
    };
    let mut before = Vec::new();
    for _ in 0..15 {
        before = press(&mut page, KeyCode::Down);
    }
    let after = press(&mut page, KeyCode::Up);
    assert_eq!(before[3].to_string(), after[3].to_string());
```

In `tests/form_feed.rs`, replace:

```rust
        flow::{FormEvent, FormModel, FormState},
```

with:

```rust
        flow::{self, FormOutcome, FormState, Questions},
```

In `tests/form_feed.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
fn press<Form: FormModel>(form: &mut FormState<Form>, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent};
fn press<Model: Questions>(
    form: &mut FormState<Model>,
    code: KeyCode,
) -> FormOutcome<Model::Output> {
    flow::apply(form, &Input::Key(KeyEvent::from(code)), 10000.0)
}

fn paste<Model: Questions>(form: &mut FormState<Model>, text: &str) {
    let _ = flow::apply(form, &Input::Pasted(text.into()), 10000.0);
}

/// The answers of a form that Enter completes.
#[track_caller]
fn submit<Model: Questions>(form: &mut FormState<Model>) -> Model::Output {
    match press(form, KeyCode::Enter) {
        FormOutcome::Completed(output) => output,
        outcome => panic!("the form is not complete: {outcome:?}"),
    }
```

In `tests/form_feed.rs`, replace:

```rust
    let mut form = FormState::create_form(model, 10000.0).unwrap();
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Char('2'));
    press(&mut form, KeyCode::Enter);
    form.apply(Input::Pasted("quiet feed".into()), 10000.0, (80, 24));
    for _ in 0..3 {
        press(&mut form, KeyCode::Left);
    }
    for _ in 0..20 {
        press(&mut form, KeyCode::Up);
    }
    for _ in 0..3 {
        press(&mut form, KeyCode::Enter);
    }
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let result = form.complete().unwrap();
```

with:

```rust
    let mut form = flow::open(model, 10000.0);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Char('2'));
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, "quiet feed");
    for _ in 0..3 {
        let _ = press(&mut form, KeyCode::Left);
    }
    for _ in 0..20 {
        let _ = press(&mut form, KeyCode::Up);
    }
    for _ in 0..3 {
        let _ = press(&mut form, KeyCode::Enter);
    }
    let result = submit(&mut form);
```

In `tests/form_feed.rs`, replace:

```rust
    let mut form = FormState::create_form(model, 10000.0).unwrap();
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Char('1')); // unfinished side selection
    press(&mut form, KeyCode::Left);
    for _ in 0..20 {
        press(&mut form, KeyCode::Up);
    }
    press(&mut form, KeyCode::Enter);
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let result = form.complete().unwrap();
```

with:

```rust
    let mut form = flow::open(model, 10000.0);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Char('1')); // unfinished side selection
    let _ = press(&mut form, KeyCode::Left);
    for _ in 0..20 {
        let _ = press(&mut form, KeyCode::Up);
    }
    let _ = press(&mut form, KeyCode::Enter);
    let result = submit(&mut form);
```

In `tests/form_feed.rs`, replace:

```rust
    let mut form = FormState::create_form(model, 10000.0).unwrap();
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let result = form.complete().unwrap();
```

with:

```rust
    let mut form = flow::open(model, 10000.0);
    let result = submit(&mut form);
```

In `tests/form_lifecycle.rs`, delete:

```rust
use anyhow::Result;
```

In `tests/form_lifecycle.rs`, replace:

```rust
        flow::{FormEvent, FormModel, FormValue, View, ViewId},
```

with:

```rust
        flow::{
            Answer, BoxedControl, FormContext, FormModel, FormOutcome, FormValue, Page, ViewId,
        },
```

In `tests/form_lifecycle.rs`, replace:

```rust
    type Output = String;
    fn route(&self) -> Vec<ViewId> {
        vec![ViewId {
            field: "note",
            owner: None,
        }]
    }
    fn create_view(&self, _: &ViewId, _: f64) -> Result<View> {
        Ok(View::create_text("Note", &self.0, false))
    }
    fn accept(&mut self, _: &ViewId, value: FormValue, _: f64) -> Result<()> {
        let FormValue::Text(value) = value else {
            panic!("text expected")
        };
        self.0 = value;
        Ok(())
    }
    fn forward(&self, _: &ViewId) -> Option<ViewId> {
        None
    }
    fn complete(&self) -> Result<String> {
```

with:

```rust
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = String;

    fn route(&self) -> Vec<ViewId> {
        vec![ViewId::new("note")]
    }

    fn create_control(&self, _: &ViewId, _: &FormContext) -> BoxedControl {
        Box::new(Page::create_text("Note", &self.0))
    }

    fn accept(&mut self, _: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        let FormValue::Text(note) = answer? else {
            panic!("text expected")
        };
        self.0 = note;
        Ok(())
    }

    fn output(&self, _: &FormContext) -> Result<String, String> {
```

In `tests/form_lifecycle.rs`, replace:

```rust
fn press(form: &mut Forms, code: KeyCode) -> FormEvent {
```

with:

```rust
fn press(form: &mut Forms, code: KeyCode) -> FormOutcome<()> {
```

In `tests/form_lifecycle.rs`, replace:

```rust
    assert_eq!(press(&mut form, KeyCode::Left), FormEvent::Suspend);
```

with:

```rust
    assert_eq!(press(&mut form, KeyCode::Left), FormOutcome::Suspended);
```

In `tests/form_lifecycle.rs`, replace:

```rust
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
    assert_eq!(press(&mut form, KeyCode::Enter), FormOutcome::Completed(()));
```

In `tests/form_lifecycle.rs`, replace:

```rust
    type Output = ();
```

with:

```rust
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = ();

```

In `tests/form_lifecycle.rs`, replace:

```rust
    fn create_view(&self, _: &ViewId, _: f64) -> Result<View> {
        panic!("nothing to ask")
    }
    fn accept(&mut self, _: &ViewId, _: FormValue, _: f64) -> Result<()> {
        panic!("nothing to answer")
    }
    fn forward(&self, _: &ViewId) -> Option<ViewId> {
        None
    }
    fn complete(&self) -> Result<()> {
```

with:

```rust

    fn create_control(&self, _: &ViewId, _: &FormContext) -> BoxedControl {
        panic!("nothing to ask")
    }

    fn accept(&mut self, _: &ViewId, _: Answer, _: &FormContext) -> Result<(), String> {
        panic!("nothing to answer")
    }

    fn output(&self, _: &FormContext) -> Result<(), String> {
```

In `tests/form_measurements.rs`, replace:

```rust
        flow::{FormEvent, FormModel, FormState, FormValue, fields},
```

with:

```rust
        flow::{
            self, FormContext, FormModel, FormOutcome, FormState, FormValue, Questions, ViewId,
        },
```

In `tests/form_measurements.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use huckleberry_api::GrowthMeasurements;
fn press<Form: FormModel>(form: &mut FormState<Form>, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
}
fn paste<Form: FormModel>(form: &mut FormState<Form>, text: &str) {
    form.apply(Input::Pasted(text.into()), 10000.0, (80, 24));
}
fn solids() -> FormState<SolidsForm> {
    FormState::create_form(
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent};
use huckleberry_api::GrowthMeasurements;
use ratatui::{layout::Size, text::Text};

const NOW: FormContext = FormContext { now: 10000.0 };
fn press<Model: Questions>(
    form: &mut FormState<Model>,
    code: KeyCode,
) -> FormOutcome<Model::Output> {
    flow::apply(form, &Input::Key(KeyEvent::from(code)), 10000.0)
}

fn paste<Model: Questions>(form: &mut FormState<Model>, text: &str) {
    let _ = flow::apply(form, &Input::Pasted(text.into()), 10000.0);
}

/// The answers of a form that Enter completes.
#[track_caller]
fn submit<Model: Questions>(form: &mut FormState<Model>) -> Model::Output {
    match press(form, KeyCode::Enter) {
        FormOutcome::Completed(output) => output,
        outcome => panic!("the form is not complete: {outcome:?}"),
    }
}

fn shown<Model: Questions>(form: &mut FormState<Model>) -> String {
    let lines = flow::draw(form, 10000.0, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
}
fn solids() -> FormState<SolidsForm> {
    flow::open(
```

In `tests/form_measurements.rs`, replace:

```rust
        10000.0,
    )
    .unwrap()
}
#[test]
```

with:

```rust
        10000.0,
    )
}
/// Gives one answer straight to the questions.
fn answer(model: &mut impl Questions, view: &ViewId, value: FormValue) -> Result<(), String> {
    model.accept(view, Ok(value), &NOW)
}

#[test]
```

In `tests/form_measurements.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter);
    paste(&mut form, "Avocado");
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Enter);
    assert!(
        form.render(10000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("Avocado")
    );
    press(&mut form, KeyCode::Enter);
    assert!(
        form.render(10000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("Foods:")
    );
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, "Avocado");
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("Avocado"));
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("Foods:"));
```

In `tests/form_measurements.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter);
    paste(&mut form, "Avocado");
    press(&mut form, KeyCode::Enter);
    // The cursor follows the semantic "new" row as Done appears above it.
    press(&mut form, KeyCode::Enter);
    paste(&mut form, "Pear");
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Char('1'));
    press(&mut form, KeyCode::Enter); // Done
    press(&mut form, KeyCode::Enter); // Some
    press(&mut form, KeyCode::Enter); // Skip reaction
    paste(&mut form, "lunch");
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Left);
    for _ in 0..3 {
        press(&mut form, KeyCode::Enter);
    }
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    assert_eq!(
        form.complete()
            .unwrap()
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, "Avocado");
    let _ = press(&mut form, KeyCode::Enter);
    // The cursor follows the semantic "new" row as Done appears above it.
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, "Pear");
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Char('1'));
    let _ = press(&mut form, KeyCode::Enter); // Done
    let _ = press(&mut form, KeyCode::Enter); // Some
    let _ = press(&mut form, KeyCode::Enter); // Skip reaction
    paste(&mut form, "lunch");
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Left);
    for _ in 0..3 {
        let _ = press(&mut form, KeyCode::Enter);
    }
    assert_eq!(
        submit(&mut form)
```

In `tests/form_measurements.rs`, replace:

```rust
    model
        .accept(
            &fields::create_id("system"),
            FormValue::Choice("metric".into()),
            10000.0,
        )
        .unwrap();
    model
        .accept(
            &fields::create_id("weight"),
            FormValue::Number(0.453_592_37),
            10000.0,
        )
        .unwrap();
    model
        .accept(
            &fields::create_id("height"),
            FormValue::Number(2.54),
            10000.0,
        )
        .unwrap();
    model
        .accept(&fields::create_id("head"), FormValue::Skipped, 10000.0)
        .unwrap();
    for system in ["imperial", "metric", "imperial"] {
        model
            .accept(
                &fields::create_id("system"),
                FormValue::Choice(system.into()),
                10000.0,
            )
            .unwrap();
        let answer = model.complete().unwrap();
```

with:

```rust
    answer(
        &mut model,
        &ViewId::new("system"),
        FormValue::Choice("metric".into()),
    )
    .unwrap();
    answer(
        &mut model,
        &ViewId::new("weight"),
        FormValue::Number(0.453_592_37),
    )
    .unwrap();
    answer(&mut model, &ViewId::new("height"), FormValue::Number(2.54)).unwrap();
    answer(&mut model, &ViewId::new("head"), FormValue::Skipped).unwrap();
    for system in ["imperial", "metric", "imperial"] {
        answer(
            &mut model,
            &ViewId::new("system"),
            FormValue::Choice(system.into()),
        )
        .unwrap();
        let answer = model.output(&NOW).unwrap();
```

In `tests/form_measurements.rs`, replace:

```rust
    for system in ["imperial", "metric", "imperial"] {
        model
            .accept(
                &fields::create_id("system"),
                FormValue::Choice(system.into()),
                10000.0,
            )
            .unwrap();
        let answer = model.complete().unwrap();
        let factor = if system == "metric" {
```

with:

```rust
    for system in ["imperial", "metric", "imperial"] {
        answer(
            &mut model,
            &ViewId::new("system"),
            FormValue::Choice(system.into()),
        )
        .unwrap();
        let answer = model.output(&NOW).unwrap();
        let factor = if system == "metric" {
```

In `tests/form_measurements.rs`, replace:

```rust
    let mut form = FormState::create_form(model, 10000.0).unwrap();
    press(&mut form, KeyCode::Down);
    press(&mut form, KeyCode::Enter); // flags now mean 7 lb
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Up);
    press(&mut form, KeyCode::Enter); // convert the retained quantity to kg
    press(&mut form, KeyCode::Enter); // skip length
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let answer = form.complete().unwrap();
```

with:

```rust
    let mut form = flow::open(model, 10000.0);
    let _ = press(&mut form, KeyCode::Down);
    let _ = press(&mut form, KeyCode::Enter); // flags now mean 7 lb
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Up);
    let _ = press(&mut form, KeyCode::Enter); // convert the retained quantity to kg
    let _ = press(&mut form, KeyCode::Enter); // skip length
    let answer = submit(&mut form);
```

In `tests/form_measurements.rs`, replace:

```rust
    let mut form = FormState::create_form(growth(), 10000.0).unwrap();
    press(&mut form, KeyCode::Enter);
    paste(&mut form, "0.45359237");
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter); // height Skip
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Down);
    press(&mut form, KeyCode::Enter);
    let shown = form
        .render(10000.0, (80, 24), Theme::dark(false))
        .join("\n");
```

with:

```rust
    let mut form = flow::open(growth(), 10000.0);
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, "0.45359237");
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter); // height Skip
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Down);
    let _ = press(&mut form, KeyCode::Enter);
    let shown = shown(&mut form);
```

In `tests/form_measurements.rs`, replace:

```rust
        press(&mut form, KeyCode::Enter);
    }
    let answer = form.complete().unwrap();
```

with:

```rust
        let _ = press(&mut form, KeyCode::Enter);
    }
    let answer = form.model().output(&NOW).unwrap();
```

In `tests/form_measurements.rs`, replace:

```rust
    let mut form = FormState::create_form(growth(), 10000.0).unwrap();
    press(&mut form, KeyCode::Enter);
    paste(&mut form, "oops");
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Down);
    press(&mut form, KeyCode::Enter);
    let shown = form
        .render(10000.0, (80, 24), Theme::dark(false))
        .join("\n");
    assert!(shown.contains("kilograms"), "{shown}");
    assert!(shown.contains("oops"), "{shown}");
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Stay);
    for _ in 0..4 {
        press(&mut form, KeyCode::Backspace);
```

with:

```rust
    let mut form = flow::open(growth(), 10000.0);
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, "oops");
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Down);
    let _ = press(&mut form, KeyCode::Enter);
    let shown = shown(&mut form);
    assert!(shown.contains("kilograms"), "{shown}");
    assert!(shown.contains("oops"), "{shown}");
    assert!(matches!(
        press(&mut form, KeyCode::Enter),
        FormOutcome::Consumed
    ));
    for _ in 0..4 {
        let _ = press(&mut form, KeyCode::Backspace);
```

In `tests/form_measurements.rs`, replace:

```rust
        press(&mut form, KeyCode::Enter);
    }
    assert!((form.complete().unwrap().measurements.weight.unwrap() - 1.0).abs() < 1e-9);
```

with:

```rust
        let _ = press(&mut form, KeyCode::Enter);
    }
    assert!(
        (form
            .model()
            .output(&NOW)
            .unwrap()
            .measurements
            .weight
            .unwrap()
            - 1.0)
            .abs()
            < 1e-9
    );
```

In `tests/form_pump.rs`, replace:

```rust
        flow::{FormEvent, FormState},
```

with:

```rust
        flow::{self, FormOutcome, FormState, Questions},
```

In `tests/form_pump.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use huckleberry_api::models::pump::PumpAmounts;
type Form = FormState<PumpForm>;
fn form() -> Form {
    Form::create_form(
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent};
use huckleberry_api::models::pump::PumpAmounts;
use ratatui::{layout::Size, text::Text};
type Form = FormState<PumpForm>;
fn form() -> Form {
    flow::open(
```

In `tests/form_pump.rs`, replace:

```rust
    .unwrap()
}
fn press(form: &mut Form, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
}
fn choose(form: &mut Form, digit: char) {
    press(form, KeyCode::Char(digit));
    press(form, KeyCode::Enter);
```

with:

```rust
}
fn press<Model: Questions>(
    form: &mut FormState<Model>,
    code: KeyCode,
) -> FormOutcome<Model::Output> {
    flow::apply(form, &Input::Key(KeyEvent::from(code)), 10000.0)
}

fn paste<Model: Questions>(form: &mut FormState<Model>, text: &str) {
    let _ = flow::apply(form, &Input::Pasted(text.into()), 10000.0);
}

/// The answers of a form that Enter completes.
#[track_caller]
fn submit<Model: Questions>(form: &mut FormState<Model>) -> Model::Output {
    match press(form, KeyCode::Enter) {
        FormOutcome::Completed(output) => output,
        outcome => panic!("the form is not complete: {outcome:?}"),
    }
}

fn shown<Model: Questions>(form: &mut FormState<Model>) -> String {
    let lines = flow::draw(form, 10000.0, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
}
fn choose(form: &mut Form, digit: char) {
    let _ = press(form, KeyCode::Char(digit));
    let _ = press(form, KeyCode::Enter);
```

In `tests/form_pump.rs`, replace:

```rust
        press(form, KeyCode::Left);
```

with:

```rust
        let _ = press(form, KeyCode::Left);
```

In `tests/form_pump.rs`, replace:

```rust
    let mut form = form();
    for _ in 0..3 {
        press(&mut form, KeyCode::Enter);
    }
```

with:

```rust
    let mut form = form();
    for _ in 0..3 {
        let _ = press(&mut form, KeyCode::Enter);
    }
```

In `tests/form_pump.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
```

In `tests/form_pump.rs`, replace:

```rust
        press(&mut form, KeyCode::Enter);
    }
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    assert_eq!(
        form.complete().unwrap().amounts,
        Some(PumpAmounts::Total(90.0))
    );
```

with:

```rust
        let _ = press(&mut form, KeyCode::Enter);
    }
    assert_eq!(submit(&mut form).amounts, Some(PumpAmounts::Total(90.0)));
```

In `tests/form_pump.rs`, replace:

```rust
    press(&mut form, KeyCode::Enter);
    back(&mut form, 1);
    for _ in 0..3 {
        press(&mut form, KeyCode::Enter);
    }
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    assert_eq!(
        form.complete().unwrap().amounts,
```

with:

```rust
    let _ = press(&mut form, KeyCode::Enter);
    back(&mut form, 1);
    for _ in 0..3 {
        let _ = press(&mut form, KeyCode::Enter);
    }
    assert_eq!(
        submit(&mut form).amounts,
```

In `tests/form_pump.rs`, replace:

```rust
    form.apply(Input::Pasted("1.25".into()), 10000.0, (80, 24));
    back(&mut form, 1);
    assert!(
        form.render(10000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("How long?")
    );
    press(&mut form, KeyCode::Enter);
    assert!(
        form.render(10000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("1.25")
    );
    press(&mut form, KeyCode::Enter);
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    assert_eq!(form.complete().unwrap().duration, Some(75.0));
```

with:

```rust
    paste(&mut form, "1.25");
    back(&mut form, 1);
    assert!(shown(&mut form).contains("How long?"));
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("1.25"));
    let _ = press(&mut form, KeyCode::Enter);
    assert_eq!(submit(&mut form).duration, Some(75.0));
```

In `tests/form_pump.rs`, replace:

```rust
    form.apply(Input::Pasted("1.25".into()), 10000.0, (80, 24));
    press(&mut form, KeyCode::Enter);
    back(&mut form, 2);
    choose(&mut form, '1');
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    assert_eq!(form.complete().unwrap().duration, None);
```

with:

```rust
    paste(&mut form, "1.25");
    let _ = press(&mut form, KeyCode::Enter);
    back(&mut form, 2);
    choose(&mut form, '1');
    assert_eq!(submit(&mut form).duration, None);
```

In `tests/form_pump.rs`, replace:

```rust
    let mut form = FormState::create_form(model, 10000.0).unwrap();
    press(&mut form, KeyCode::Tab);
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let result = form.complete().unwrap();
```

with:

```rust
    let mut form = flow::open(model, 10000.0);
    let _ = press(&mut form, KeyCode::Tab);
    let result = submit(&mut form);
```

In `tests/form_resume_sleep.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, fields},
};
```

with:

```rust
    prompt::flow::{FormContext, FormModel, FormValue, Questions, ViewId},
};

const NOW: FormContext = FormContext { now: 10000.0 };
```

In `tests/form_resume_sleep.rs`, replace:

```rust
    model
        .accept(
            &fields::create_id("entry"),
            FormValue::Picked(format!("sleep/{entry}")),
            2000.0,
        )
        .unwrap();
}
fn menu(model: &EditForm) -> app::prompt::flow::ViewId {
```

with:

```rust
    answer(
        model,
        &ViewId::new("entry"),
        FormValue::Picked(format!("sleep/{entry}")),
    )
    .unwrap();
}
fn menu(model: &EditForm) -> ViewId {
```

In `tests/form_resume_sleep.rs`, replace:

```rust
        .unwrap()
}
#[test]
```

with:

```rust
        .unwrap()
}
/// Gives one answer straight to the questions.
fn answer(model: &mut impl Questions, view: &ViewId, value: FormValue) -> Result<(), String> {
    model.accept(view, Ok(value), &NOW)
}

#[test]
```

In `tests/form_resume_sleep.rs`, replace:

```rust
    model
        .accept(&id, FormValue::Choice("resume".into()), 2000.0)
        .unwrap();
    assert!(model.forward(&id).is_none());
    let answer = model.complete().unwrap();
```

with:

```rust
    answer(&mut model, &id, FormValue::Choice("resume".into())).unwrap();
    assert!(model.view_after(&id).is_none());
    let answer = model.output(&NOW).unwrap();
```

In `tests/form_resume_sleep.rs`, replace:

```rust
    assert!(
        model
            .accept(&menu(&model), FormValue::Choice("resume".into()), 2000.0)
            .is_err()
    );
```

with:

```rust
    let id = menu(&model);
    assert!(answer(&mut model, &id, FormValue::Choice("resume".into())).is_err());
```

In `tests/form_resume_sleep.rs`, replace:

```rust
    model
        .accept(&menu(&model), FormValue::Choice("done".into()), 2000.0)
        .unwrap();
    assert!(model.complete().unwrap().changes.is_empty());
```

with:

```rust
    let id = menu(&model);
    answer(&mut model, &id, FormValue::Choice("done".into())).unwrap();
    assert!(model.output(&NOW).unwrap().changes.is_empty());
```

In `tests/form_resume_sleep.rs`, replace:

```rust
    model
        .accept(&id, FormValue::Choice("at".into()), 2000.0)
        .unwrap();
    let field = model.forward(&id).unwrap();
    model
        .accept(&field, FormValue::Instant(950.0), 2000.0)
        .unwrap();
    assert!(
        model
            .accept(&id, FormValue::Choice("resume".into()), 2000.0)
            .is_err()
    );
```

with:

```rust
    answer(&mut model, &id, FormValue::Choice("at".into())).unwrap();
    let field = model.view_after(&id).unwrap();
    answer(&mut model, &field, FormValue::Instant(950.0)).unwrap();
    assert!(answer(&mut model, &id, FormValue::Choice("resume".into())).is_err());
```

In `tests/form_resume_sleep.rs`, replace:

```rust
    assert_eq!(model.complete().unwrap().changes, ["resume=true"]);
    let mut mixed = editor(vec!["resume=true".into(), "notes=changed".into()]);
    choose(&mut mixed, "latest");
    assert!(mixed.complete().is_err());
```

with:

```rust
    assert_eq!(model.output(&NOW).unwrap().changes, ["resume=true"]);
    let mut mixed = editor(vec!["resume=true".into(), "notes=changed".into()]);
    choose(&mut mixed, "latest");
    assert!(mixed.output(&NOW).is_err());
```

In `tests/form_setup.rs`, replace:

```rust
        flow::{FormEvent, FormModel, FormState, FormValue, fields},
```

with:

```rust
        flow::{
            self, FormContext, FormModel, FormOutcome, FormState, FormValue, Questions, ViewId,
        },
```

In `tests/form_setup.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
fn press<Form: FormModel>(form: &mut FormState<Form>, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        10000.0,
        (80, 24),
    )
}
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{layout::Size, text::Text};

const NOW: FormContext = FormContext { now: 10000.0 };
fn press<Model: Questions>(
    form: &mut FormState<Model>,
    code: KeyCode,
) -> FormOutcome<Model::Output> {
    flow::apply(form, &Input::Key(KeyEvent::from(code)), 10000.0)
}

fn paste<Model: Questions>(form: &mut FormState<Model>, text: &str) {
    let _ = flow::apply(form, &Input::Pasted(text.into()), 10000.0);
}

/// The answers of a form that Enter completes.
#[track_caller]
fn submit<Model: Questions>(form: &mut FormState<Model>) -> Model::Output {
    match press(form, KeyCode::Enter) {
        FormOutcome::Completed(output) => output,
        outcome => panic!("the form is not complete: {outcome:?}"),
    }
}

fn shown<Model: Questions>(form: &mut FormState<Model>) -> String {
    let lines = flow::draw(form, 10000.0, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
}
/// Gives one answer straight to the questions.
fn answer(model: &mut impl Questions, view: &ViewId, value: FormValue) -> Result<(), String> {
    model.accept(view, Ok(value), &NOW)
}

```

In `tests/form_setup.rs`, replace:

```rust
    let mut form =
        FormState::create_form(SetupForm::create_setup(original.clone(), None), 10000.0).unwrap();
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Left);
    assert_eq!(press(&mut form, KeyCode::Left), FormEvent::Suspend);
    assert_eq!(app::setup::missing(&original).len(), 3);
    assert!(form.complete().is_err());
```

with:

```rust
    let mut form = flow::open(SetupForm::create_setup(original.clone(), None), 10000.0);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Left);
    assert!(matches!(
        press(&mut form, KeyCode::Left),
        FormOutcome::Suspended
    ));
    assert_eq!(app::setup::missing(&original).len(), 3);
    assert!(form.model().output(&NOW).is_err());
```

In `tests/form_setup.rs`, replace:

```rust
    let mut form =
        FormState::create_form(SetupForm::create_setup(Config::default(), None), 10000.0).unwrap();
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Down);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    assert!(app::setup::missing(&form.complete().unwrap()).is_empty());
```

with:

```rust
    let mut form = flow::open(SetupForm::create_setup(Config::default(), None), 10000.0);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Down);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
    assert!(app::setup::missing(&submit(&mut form)).is_empty());
```

In `tests/form_setup.rs`, replace:

```rust
    let mut form = FormState::create_form(
        LoginForm::create_login(LoginInput::default()).unwrap(),
        10000.0,
    )
    .unwrap();
    form.apply(
        Input::Pasted("parent@example.invalid".into()),
        10000.0,
        (80, 24),
    );
    press(&mut form, KeyCode::Enter);
    form.apply(Input::Pasted("private password".into()), 10000.0, (80, 24));
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Left);
    let shown = form
        .render(10000.0, (80, 24), Theme::dark(false))
        .join("\n");
    assert!(!shown.contains("private password"));
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Enter);
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    let answer = form.complete().unwrap();
```

with:

```rust
    let mut form = flow::open(
        LoginForm::create_login(LoginInput::default()).unwrap(),
        10000.0,
    );
    paste(&mut form, "parent@example.invalid");
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, "private password");
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Left);
    let shown = shown(&mut form);
    assert!(!shown.contains("private password"));
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Enter);
    let answer = submit(&mut form);
```

In `tests/form_setup.rs`, replace:

```rust
    model
        .accept(
            &fields::create_id("key"),
            FormValue::Choice("timezone".into()),
            10000.0,
        )
        .unwrap();
    let mut form = FormState::create_form(model, 10000.0).unwrap();
    press(&mut form, KeyCode::Char('2'));
    press(&mut form, KeyCode::Enter);
    form.apply(Input::Pasted(" unfinished".into()), 10000.0, (80, 24));
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Char('3'));
    press(&mut form, KeyCode::Enter);
    assert!(
        !form
            .render(10000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("unfinished")
    );
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Char('2'));
    press(&mut form, KeyCode::Enter);
    assert!(
        form.render(10000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("unfinished")
    );
```

with:

```rust
    answer(
        &mut model,
        &ViewId::new("key"),
        FormValue::Choice("timezone".into()),
    )
    .unwrap();
    let mut form = flow::open(model, 10000.0);
    let _ = press(&mut form, KeyCode::Char('2'));
    let _ = press(&mut form, KeyCode::Enter);
    paste(&mut form, " unfinished");
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Char('3'));
    let _ = press(&mut form, KeyCode::Enter);
    assert!(!shown(&mut form).contains("unfinished"));
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Char('2'));
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("unfinished"));
```

In `tests/form_sleep.rs`, replace:

```rust
    commands::sleep_form::{SleepForm, SleepInput, SleepOperation},
    domain::Calendar,
    prompt::{
        flow::{FormEvent, FormModel, FormState, FormValue, fields},
```

with:

```rust
    commands::sleep_form::{SleepForm, SleepInput, SleepOperation, SleepSubmission},
    domain::Calendar,
    prompt::{
        flow::{
            self, FormContext, FormModel, FormOutcome, FormState, FormValue, Questions, ViewId,
        },
```

In `tests/form_sleep.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use huckleberry_api::models::SleepTimer;
use serde_json::json;
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent};
use huckleberry_api::models::SleepTimer;
use ratatui::{layout::Size, text::Text};
use serde_json::json;

const NOW: FormContext = FormContext { now: 2000.0 };
```

In `tests/form_sleep.rs`, replace:

```rust
    model
        .accept(
            &fields::create_id("start"),
            FormValue::Instant(1000.0),
            2000.0,
        )
        .unwrap();
    model
        .accept(
            &fields::create_id("end"),
            FormValue::Instant(1600.0),
            2000.0,
        )
        .unwrap();
    model
}
fn press(form: &mut FormState<SleepForm>, code: KeyCode, now: f64) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        now,
        (80, 24),
    )
}
#[test]
fn moving_start_revalidates_retained_end() {
    let mut form = FormState::create_form(model(false), 2000.0).unwrap();
    press(&mut form, KeyCode::Enter, 2000.0);
    press(&mut form, KeyCode::Left, 2000.0);
    press(&mut form, KeyCode::Left, 2000.0);
    press(&mut form, KeyCode::Char('n'), 1700.0);
    press(&mut form, KeyCode::Enter, 1700.0);
    assert!(form.complete().is_err());
    assert!(
        form.render(1700.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("after it began")
    );
    assert_eq!(press(&mut form, KeyCode::Enter, 1700.0), FormEvent::Stay);
    press(&mut form, KeyCode::Char('n'), 1800.0);
    assert_eq!(press(&mut form, KeyCode::Enter, 1800.0), FormEvent::Ready);
    let answer = form.complete().unwrap();
```

with:

```rust
    answer(
        &mut model,
        &ViewId::new("start"),
        FormValue::Instant(1000.0),
    )
    .unwrap();
    answer(&mut model, &ViewId::new("end"), FormValue::Instant(1600.0)).unwrap();
    model
}
fn press(form: &mut FormState<SleepForm>, code: KeyCode, now: f64) -> FormOutcome<SleepSubmission> {
    flow::apply(form, &Input::Key(KeyEvent::from(code)), now)
}
fn shown(form: &mut FormState<SleepForm>, now: f64) -> String {
    let lines = flow::draw(form, now, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
}
/// Gives one answer straight to the questions.
fn answer(model: &mut impl Questions, view: &ViewId, value: FormValue) -> Result<(), String> {
    model.accept(view, Ok(value), &NOW)
}

#[test]
fn moving_start_revalidates_retained_end() {
    let mut form = flow::open(model(false), 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    let _ = press(&mut form, KeyCode::Left, 2000.0);
    let _ = press(&mut form, KeyCode::Left, 2000.0);
    let _ = press(&mut form, KeyCode::Char('n'), 1700.0);
    let _ = press(&mut form, KeyCode::Enter, 1700.0);
    assert!(form.model().output(&NOW).is_err());
    assert!(shown(&mut form, 1700.0).contains("after it began"));
    assert!(matches!(
        press(&mut form, KeyCode::Enter, 1700.0),
        FormOutcome::Consumed
    ));
    let _ = press(&mut form, KeyCode::Char('n'), 1800.0);
    let FormOutcome::Completed(answer) = press(&mut form, KeyCode::Enter, 1800.0) else {
        panic!("the end is after the start")
    };
```

In `tests/form_sleep.rs`, replace:

```rust
    let mut form = FormState::create_form(model(true), 2000.0).unwrap();
    press(&mut form, KeyCode::Enter, 2000.0);
    press(&mut form, KeyCode::Enter, 2000.0);
    assert!(
        form.render(2000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("Which one")
    );
    assert_eq!(press(&mut form, KeyCode::Left, 2000.0), FormEvent::Stay);
    assert!(
        form.render(2000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("When did it end?")
    );
    press(&mut form, KeyCode::Enter, 2000.0);
    assert_eq!(press(&mut form, KeyCode::Esc, 2000.0), FormEvent::Home);
```

with:

```rust
    let mut form = flow::open(model(true), 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    assert!(shown(&mut form, 2000.0).contains("Which one"));
    assert!(matches!(
        press(&mut form, KeyCode::Left, 2000.0),
        FormOutcome::Moved
    ));
    assert!(shown(&mut form, 2000.0).contains("When did it end?"));
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    assert!(matches!(
        press(&mut form, KeyCode::Esc, 2000.0),
        FormOutcome::WentHome
    ));
```

In `tests/form_sleep.rs`, replace:

```rust
    let mut form = FormState::create_form(model(true), 2000.0).unwrap();
    press(&mut form, KeyCode::Enter, 2000.0);
    press(&mut form, KeyCode::Enter, 2000.0);
    assert_eq!(press(&mut form, KeyCode::Enter, 2000.0), FormEvent::Cancel);
```

with:

```rust
    let mut form = flow::open(model(true), 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    assert!(matches!(
        press(&mut form, KeyCode::Enter, 2000.0),
        FormOutcome::Cancelled
    ));
```

In `tests/form_sleep.rs`, replace:

```rust
    model
        .accept(
            &fields::create_id("start"),
            FormValue::Instant(1000.0),
            2000.0,
        )
        .unwrap();
    model
        .accept(
            &fields::create_id("start"),
            FormValue::Instant(1100.0),
            2300.0,
        )
        .unwrap();
    assert_eq!(model.complete().unwrap().end, Some(1400.0));
```

with:

```rust
    answer(
        &mut model,
        &ViewId::new("start"),
        FormValue::Instant(1000.0),
    )
    .unwrap();
    let later = FormContext { now: 2300.0 };
    model
        .accept(
            &ViewId::new("start"),
            Ok(FormValue::Instant(1100.0)),
            &later,
        )
        .unwrap();
    assert_eq!(model.output(&NOW).unwrap().end, Some(1400.0));
```

In `tests/form_sleep.rs`, replace:

```rust
    let mut form = FormState::create_form(model(true), 2000.0).unwrap();
    press(&mut form, KeyCode::Enter, 2000.0);
    press(&mut form, KeyCode::Enter, 2000.0);
    assert!(
        form.render(2000.0, (80, 24), Theme::dark(false))
            .join("\n")
            .contains("overlaps the sleep in progress")
    );
}
```

with:

```rust
    let mut form = flow::open(model(true), 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    assert!(shown(&mut form, 2000.0).contains("overlaps the sleep in progress"));
}

#[test]
fn an_overlap_says_how_long_the_sleep_has_run_by_now() {
    let mut form = flow::open(model(true), 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    let _ = press(&mut form, KeyCode::Enter, 2000.0);
    let now = shown(&mut form, 2000.0);
    assert!(now.contains("18m."), "{now}");
    let later = shown(&mut form, 9500.0);
    assert!(later.contains("23m."), "{later}");
}
```

In `tests/form_state.rs`, replace:

```rust
use anyhow::{Result, bail};
use app::prompt::flow::{FormEvent, FormModel, FormState, FormValue, View, ViewId};
use app::prompt::host::Input;
use app::theme::Theme;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use app::prompt::flow::{
    self, Answer, BoxedControl, FormContext, FormModel, FormOutcome, FormState, FormValue, Page,
    ViewId,
};
use app::prompt::host::Input;
use app::theme::Theme;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{layout::Size, text::Text};

const NOW: FormContext = FormContext { now: 2000.0 };
```

In `tests/form_state.rs`, replace:

```rust
const fn id(field: &'static str) -> ViewId {
    ViewId { field, owner: None }
}

impl FormModel for Entry {
```

with:

```rust
impl FormModel for Entry {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
```

In `tests/form_state.rs`, replace:

```rust
        let mut route = vec![id("at"), id("mode")];
        if self.dirty {
            route.push(id("colour"));
        }
        route.push(id("notes"));
        route
    }

    fn create_view(&self, view: &ViewId, _now: f64) -> Result<View> {
        Ok(match view.field {
            "at" => View::create_text("Value", "1000", false),
            "mode" => View::create_choices(
                "Contents",
                vec![
                    ("Dirty".into(), FormValue::Choice("dirty".into())),
                    ("Wet".into(), FormValue::Choice("wet".into())),
                ],
                0,
            ),
            "colour" => View::create_choices(
```

with:

```rust
        let mut route = vec!["at", "mode"];
        if self.dirty {
            route.push("colour");
        }
        route.push("notes");
        route.into_iter().map(ViewId::new).collect()
    }

    fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
        Box::new(match view.field {
            "at" => Page::create_text("Value", "1000"),
            "mode" => {
                Page::create_named_choices("Contents", &[("dirty", "Dirty"), ("wet", "Wet")], 0)
            }
            "colour" => Page::create_choices(
```

In `tests/form_state.rs`, replace:

```rust
            _ => View::create_text("Value", "", false),
```

with:

```rust
            _ => Page::create_text("Value", ""),
```

In `tests/form_state.rs`, replace:

```rust
    fn accept(&mut self, view: &ViewId, value: FormValue, _now: f64) -> Result<()> {
        match (view.field, value) {
            ("at", FormValue::Text(value)) => {
                if value.parse::<u32>().is_err() {
                    bail!("Enter a number");
```

with:

```rust
    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        match (view.field, answer?) {
            ("at", FormValue::Text(value)) => {
                if value.parse::<u32>().is_err() {
                    return Err("Enter a number".into());
```

In `tests/form_state.rs`, replace:

```rust
            _ => bail!("wrong field value"),
```

with:

```rust
            _ => return Err("wrong field value".into()),
```

In `tests/form_state.rs`, replace:

```rust
    fn forward(&self, view: &ViewId) -> Option<ViewId> {
        let route = self.route();
        route
            .iter()
            .position(|item| item == view)
            .and_then(|index| route.get(index + 1).cloned())
    }

    fn complete(&self) -> Result<Self::Output> {
```

with:

```rust
    fn output(&self, _: &FormContext) -> Result<Self::Output, String> {
```

In `tests/form_state.rs`, replace:

```rust
fn press(form: &mut FormState<Entry>, code: KeyCode) -> FormEvent {
    form.apply(
        Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
        2000.0,
        (80, 24),
    )
}

fn shown(form: &FormState<Entry>) -> String {
    form.render(2000.0, (80, 24), Theme::dark(false)).join("\n")
```

with:

```rust
fn press(form: &mut FormState<Entry>, code: KeyCode) -> FormOutcome<<Entry as FormModel>::Output> {
    flow::apply(form, &Input::Key(KeyEvent::from(code)), 2000.0)
}

/// A key that brings another question.
#[track_caller]
fn go(form: &mut FormState<Entry>, code: KeyCode) {
    assert!(matches!(press(form, code), FormOutcome::Moved), "{code:?}");
}

fn shown(form: &mut FormState<Entry>) -> String {
    let lines = flow::draw(form, 2000.0, Size::new(80, 24), Theme::dark(false));
    Text::from(lines).to_string()
}

fn colour(form: &FormState<Entry>) -> Option<String> {
    form.model().output(&NOW).expect("always complete").1
```

In `tests/form_state.rs`, replace:

```rust
    let mut form = FormState::create_form(Entry::default(), 2000.0).unwrap();
    for code in [
        KeyCode::Enter,
        KeyCode::Enter,
        KeyCode::Down,
        KeyCode::Enter,
    ] {
        assert_eq!(press(&mut form, code), FormEvent::Stay);
    }
```

with:

```rust
    let mut form = flow::open(Entry::default(), 2000.0);
    go(&mut form, KeyCode::Enter);
    go(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Down);
    go(&mut form, KeyCode::Enter);
```

In `tests/form_state.rs`, replace:

```rust
    press(&mut form, KeyCode::Char('x'));
    for _ in 0..3 {
        assert_eq!(press(&mut form, KeyCode::Left), FormEvent::Stay);
    }
    press(&mut form, KeyCode::Backspace);
    press(&mut form, KeyCode::Char('1'));
    press(&mut form, KeyCode::Enter);
    assert!(shown(&form).contains("> 1. Dirty"));
    press(&mut form, KeyCode::Enter);
    assert!(shown(&form).contains("> 2. Brown"));
    press(&mut form, KeyCode::Enter);
    assert!(shown(&form).contains("> x"));
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Ready);
    assert_eq!(
        form.complete().unwrap(),
        ("1001".into(), Some("brown".into()), "x".into())
    );
```

with:

```rust
    let _ = press(&mut form, KeyCode::Char('x'));
    for _ in 0..3 {
        go(&mut form, KeyCode::Left);
    }
    let _ = press(&mut form, KeyCode::Backspace);
    let _ = press(&mut form, KeyCode::Char('1'));
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("> 1. Dirty"));
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("> 2. Brown"));
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("> x"));
    let FormOutcome::Completed(answers) = press(&mut form, KeyCode::Enter) else {
        panic!("the note was the last question")
    };
    assert_eq!(answers, ("1001".into(), Some("brown".into()), "x".into()));
```

In `tests/form_state.rs`, replace:

```rust
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Down);
    press(&mut form, KeyCode::Enter);
    assert!(!shown(&form).contains("Colour"));
    assert_eq!(form.complete().unwrap().1, None);
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Up);
    press(&mut form, KeyCode::Enter);
    assert!(shown(&form).contains("> 2. Brown"));
```

with:

```rust
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Down);
    let _ = press(&mut form, KeyCode::Enter);
    assert!(!shown(&mut form).contains("Colour"));
    assert_eq!(colour(&form), None);
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Up);
    let _ = press(&mut form, KeyCode::Enter);
    assert!(shown(&mut form).contains("> 2. Brown"));
```

In `tests/form_state.rs`, replace:

```rust
    press(&mut form, KeyCode::Left);
    press(&mut form, KeyCode::Up);
    press(&mut form, KeyCode::Enter);
    press(&mut form, KeyCode::Left);
    assert!(shown(&form).contains("> 1. Skip"));
    assert_eq!(form.complete().unwrap().1, None);
```

with:

```rust
    let _ = press(&mut form, KeyCode::Left);
    let _ = press(&mut form, KeyCode::Up);
    let _ = press(&mut form, KeyCode::Enter);
    let _ = press(&mut form, KeyCode::Left);
    assert!(shown(&mut form).contains("> 1. Skip"));
    assert_eq!(colour(&form), None);
```

In `tests/form_state.rs`, replace:

```rust
    let mut form = FormState::create_form(Entry::default(), 2000.0).unwrap();
    press(&mut form, KeyCode::Char('x'));
    assert_eq!(press(&mut form, KeyCode::Left), FormEvent::Suspend);
    assert!(shown(&form).contains("1000x"));
    assert_eq!(press(&mut form, KeyCode::Enter), FormEvent::Stay);
    assert!(shown(&form).contains("Enter a number"));
```

with:

```rust
    let mut form = flow::open(Entry::default(), 2000.0);
    let _ = press(&mut form, KeyCode::Char('x'));
    let left = press(&mut form, KeyCode::Left);
    assert!(matches!(left, FormOutcome::Suspended));
    assert!(shown(&mut form).contains("1000x"));
    let refused = press(&mut form, KeyCode::Enter);
    assert!(matches!(refused, FormOutcome::Consumed));
    assert!(shown(&mut form).contains("Enter a number"));
```

In `tests/form_values.rs`, replace:

```rust
    flow::{ControlEvent, time::TimeState, volume::VolumeState},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

const fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
```

with:

```rust
    flow::{AmountControl, FormContext, time::TimeState},
};
use avandar_tui_kit::widgets::input::Control;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(time: &mut TimeState, code: KeyCode, now: f64) {
    let _ = time.handle_key(&KeyEvent::from(code), &FormContext { now });
}
/// Turns an amount, which has no clock.
fn turn(amount: &mut AmountControl, code: KeyCode, modifiers: KeyModifiers) {
    let _ = amount.handle_key(&KeyEvent::new(code, modifiers), &FormContext { now: 0.0 });
}
fn press_amount(amount: &mut AmountControl, code: KeyCode) {
    turn(amount, code, KeyModifiers::NONE);
```

In `tests/form_values.rs`, replace:

```rust
        time.apply(press(KeyCode::Tab), instant + 10800.0);
        time.apply(press(KeyCode::Tab), instant + 10800.0);
```

with:

```rust
        press(&mut time, KeyCode::Tab, instant + 10800.0);
        press(&mut time, KeyCode::Tab, instant + 10800.0);
```

In `tests/form_values.rs`, replace:

```rust
    time.apply(press(KeyCode::Char('n')), 10300.0);
```

with:

```rust
    press(&mut time, KeyCode::Char('n'), 10300.0);
```

In `tests/form_values.rs`, replace:

```rust
        time.apply(press(KeyCode::Char('n')), now);
```

with:

```rust
        press(&mut time, KeyCode::Char('n'), now);
```

In `tests/form_values.rs`, replace:

```rust
    time.apply(press(KeyCode::Char('n')), now);
    time.apply(press(KeyCode::Right), now);
    time.apply(press(KeyCode::Up), now);
```

with:

```rust
    press(&mut time, KeyCode::Char('n'), now);
    press(&mut time, KeyCode::Right, now);
    press(&mut time, KeyCode::Up, now);
```

In `tests/form_values.rs`, replace:

```rust
    time.accept(now).unwrap();
    time.apply(press(KeyCode::Char('n')), now);
```

with:

```rust
    time.accept(now).unwrap();
    press(&mut time, KeyCode::Char('n'), now);
```

In `tests/form_values.rs`, replace:

```rust
    time.apply(press(KeyCode::Tab), 10300.0);
    time.apply(press(KeyCode::Right), 10300.0);
    time.apply(press(KeyCode::Tab), 10300.0);
```

with:

```rust
    press(&mut time, KeyCode::Tab, 10300.0);
    press(&mut time, KeyCode::Right, 10300.0);
    press(&mut time, KeyCode::Tab, 10300.0);
```

In `tests/form_values.rs`, replace:

```rust
        assert_eq!(time.apply(press(code), 10000.0), ControlEvent::Stay);
        assert_eq!(time.apply(press(code), 10000.0), ControlEvent::Back);
```

with:

```rust
        assert!(time.wants_key(&code.into()), "{code:?} goes to the hours");
        press(&mut time, KeyCode::Left, 10000.0);
        assert!(!time.wants_key(&code.into()), "{code:?} is the form's");
```

In `tests/form_values.rs`, replace:

```rust
    let mut volume = VolumeState::create_volume(Units::Ml, Some(90.125), 1.0);
    volume.apply(press(KeyCode::Tab));
```

with:

```rust
    let mut volume = AmountControl::new("How much?", Units::Ml, Some(90.125), false);
    press_amount(&mut volume, KeyCode::Tab);
```

In `tests/form_values.rs`, replace:

```rust
    volume.apply(press(KeyCode::Tab));
    assert_eq!(volume.value(), (Units::Oz, 3.0), "the step that is shown");
    volume.apply(press(KeyCode::Tab));
```

with:

```rust
    press_amount(&mut volume, KeyCode::Tab);
    assert_eq!(volume.value(), (Units::Oz, 3.0), "the step that is shown");
    press_amount(&mut volume, KeyCode::Tab);
```

In `tests/form_values.rs`, replace:

```rust
    let mut volume = VolumeState::create_volume(Units::Oz, Some(original), 0.0);
    assert_eq!(volume.value().1.to_bits(), original.to_bits());
    volume.apply(press(KeyCode::BackTab));
    assert_eq!(volume.value().0, Units::Ml);
    volume.apply(press(KeyCode::Tab));
```

with:

```rust
    let mut volume = AmountControl::new("How much?", Units::Oz, Some(original), true);
    assert_eq!(volume.value().1.to_bits(), original.to_bits());
    press_amount(&mut volume, KeyCode::BackTab);
    assert_eq!(volume.value().0, Units::Ml);
    press_amount(&mut volume, KeyCode::Tab);
```

In `tests/form_values.rs`, replace:

```rust
    let mut volume = VolumeState::create_volume(Units::Oz, Some(1.0), 1.0);
    volume.apply(press(KeyCode::Down));
    assert!((volume.value().1 - 1.25).abs() < 1e-9);
    volume.apply(press(KeyCode::Up));
    volume.apply(press(KeyCode::Tab));
    for _ in 0..4 {
        volume.apply(press(KeyCode::Down));
    }
    assert!((volume.value().1 - 1.4).abs() < 1e-9);
    volume.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
    assert!((volume.value().1 - 2.4).abs() < 1e-9);
    volume.apply(press(KeyCode::BackTab));
```

with:

```rust
    let mut volume = AmountControl::new("How much?", Units::Oz, Some(1.0), false);
    press_amount(&mut volume, KeyCode::Down);
    assert!((volume.value().1 - 1.25).abs() < 1e-9);
    press_amount(&mut volume, KeyCode::Up);
    press_amount(&mut volume, KeyCode::Tab);
    for _ in 0..4 {
        press_amount(&mut volume, KeyCode::Down);
    }
    assert!((volume.value().1 - 1.4).abs() < 1e-9);
    turn(&mut volume, KeyCode::Down, KeyModifiers::SHIFT);
    assert!((volume.value().1 - 2.4).abs() < 1e-9);
    press_amount(&mut volume, KeyCode::BackTab);
```

In `tests/form_values.rs`, replace:

```rust
    );
    volume.apply(press(KeyCode::Down));
```

with:

```rust
    );
    press_amount(&mut volume, KeyCode::Down);
```

In `tests/form_values.rs`, replace:

```rust
    let mut volume = VolumeState::create_volume(Units::Oz, Some(0.0), 0.0);
    volume.apply(press(KeyCode::Tab));
    assert!(volume.value().1.abs() < 1e-9);
    volume.apply(press(KeyCode::Tab));
    volume.apply(press(KeyCode::BackTab));
    volume.apply(press(KeyCode::Down));
```

with:

```rust
    let mut volume = AmountControl::new("How much?", Units::Oz, Some(0.0), true);
    press_amount(&mut volume, KeyCode::Tab);
    assert!(volume.value().1.abs() < 1e-9);
    press_amount(&mut volume, KeyCode::Tab);
    press_amount(&mut volume, KeyCode::BackTab);
    press_amount(&mut volume, KeyCode::Down);
```

In `src/commands/edit/form.rs`, replace:

```rust
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    use crossterm::event::KeyCode;
```

In `src/commands/edit/form.rs`, replace:

```rust
        use crate::prompt::flow::FormState;
```

with:

```rust
        use crate::prompt::flow;
```

In `src/commands/edit/form.rs`, replace:

```rust
        let mut form = FormState::create_form(model, 10000.0)?;
```

with:

```rust
        let mut form = flow::open(model, 10000.0);
```

In `src/commands/edit/form.rs`, replace:

```rust
        let press = |form: &mut FormState<_>, code| {
            form.apply(
                host::Input::Key(KeyEvent::new(code, KeyModifiers::NONE)),
                10000.0,
                (80, 24),
            )
        };
        for _ in 0..index {
            press(&mut form, KeyCode::Down);
        }
        press(&mut form, KeyCode::Enter);
        assert!(
            form.render(10000.0, (80, 24), Theme::dark(false))
                .join("\n")
                .contains(expected)
        );
        for code in keys {
            press(&mut form, code);
        }
        Ok(form
            .complete()?
```

with:

```rust
        let mut press = |code: KeyCode| {
            let _ = flow::apply(&mut form, &host::Input::Key(code.into()), 10000.0);
        };
        for _ in 0..index {
            press(KeyCode::Down);
        }
        press(KeyCode::Enter);
        let size = ratatui::layout::Size::new(80, 24);
        let lines = flow::draw(&mut form, 10000.0, size, Theme::dark(false));
        let shown = ratatui::text::Text::from(lines).to_string();
        assert!(shown.contains(expected), "{shown}");
        for code in keys {
            let _ = flow::apply(&mut form, &host::Input::Key(code.into()), 10000.0);
        }
        Ok(flow::answer_of(form.model(), 10000.0)?
```

And the same in the shell:

In `src/commands/prepared/tests/support.rs`, replace:

```rust
        flow::FormEvent,
```

with:

```rust
        flow::FormOutcome,
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
    pub fn press(&mut self, code: KeyCode) -> FormEvent {
```

with:

```rust
    pub fn press(&mut self, code: KeyCode) -> FormOutcome<()> {
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        flow::{FormModel, FormValue, View, ViewId},
```

with:

```rust
        flow::{Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
    type Output = String;
    fn route(&self) -> Vec<ViewId> {
        vec![ViewId {
            field: "note",
            owner: None,
        }]
    }
    fn create_view(&self, _: &ViewId, _: f64) -> Result<View> {
        Ok(View::create_text("Note", &self.0, false))
    }
    fn accept(&mut self, _: &ViewId, value: FormValue, _: f64) -> Result<()> {
        let FormValue::Text(value) = value else {
            panic!("text expected")
        };
        self.0 = value;
        Ok(())
    }
    fn forward(&self, _: &ViewId) -> Option<ViewId> {
        None
    }
    fn complete(&self) -> Result<String> {
```

with:

```rust
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = String;

    fn route(&self) -> Vec<ViewId> {
        vec![ViewId::new("note")]
    }

    fn create_control(&self, _: &ViewId, _: &FormContext) -> BoxedControl {
        Box::new(Page::create_text("Note", &self.0))
    }

    fn accept(&mut self, _: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        let FormValue::Text(note) = answer? else {
            panic!("text expected")
        };
        self.0 = note;
        Ok(())
    }

    fn output(&self, _: &FormContext) -> Result<String, String> {
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        assert!(draft.is_none());
    });
```

with:

```rust
        assert!(draft.is_none());
    });
}

#[test]
fn held_keys_type_through_the_shell_and_only_escape_alone_goes_home() {
    let _serial = host::one_at_a_time();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let prepared =
            PreparedCommand::create_prepared(Note(String::new()), 1000.0, |note| async move {
                crate::render::note(&format!("Saved {note}"));
                Ok(CommandProgress::Finished { home: false })
            })
            .unwrap();
        let mut job = job(prepared);
        let held = |code| {
            let kind = KeyEventKind::Repeat;
            Input::Key(KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind))
        };
        for input in [
            key(KeyCode::Char('a')),
            held(KeyCode::Char('a')),
            held(KeyCode::Char('a')),
            held(KeyCode::Enter),
            Input::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::SHIFT)),
        ] {
            job.feed(input, 1000.0);
            job.collect(1000.0);
        }
        let shown = Text::from(job.visible(24)).to_string();
        assert!(shown.contains("> aaa\n"), "{shown}");
        job.feed(key(KeyCode::Enter), 1000.0);
        drive_until(&mut job, |job| {
            Text::from(job.visible(24)).to_string().contains("Ready?")
        });
        let shown = Text::from(job.visible(24)).to_string();
        assert!(shown.contains("Saved aaa"), "{shown}");
        job.feed(key(KeyCode::Enter), 1000.0);
        drive_until(&mut job, Job::finished);
        assert_eq!(job.finish().0, Landing::Stay);
    });
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
    prompt::flow::FormEvent,
```

with:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
            form.press_times(KeyCode::Enter, 6);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            form.press_times(KeyCode::Enter, 6);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
                    FormEvent::Suspend | FormEvent::Home
```

with:

```rust
                    FormOutcome::Suspended | FormOutcome::WentHome
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
            form.press_times(KeyCode::Enter, 3);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            form.press_times(KeyCode::Enter, 3);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
    prompt::flow::FormEvent,
```

with:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
            let _ = form.press(KeyCode::Char('1'));
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            let _ = form.press(KeyCode::Char('1'));
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
            let _ = form.press(KeyCode::Down);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            let _ = form.press(KeyCode::Down);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
    prompt::flow::FormEvent,
```

with:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
        assert_eq!(form.press(KeyCode::Enter),FormEvent::Ready);
```

with:

```rust
        assert_eq!(form.press(KeyCode::Enter),FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
                assert_eq!(form.press(KeyCode::Enter),FormEvent::Ready);
            } else {
                let _ = form.press(KeyCode::Left); // hours
                assert_eq!(form.press(KeyCode::Left),FormEvent::Suspend);
                assert_eq!(form.press(KeyCode::Enter),FormEvent::Ready);
```

with:

```rust
                assert_eq!(form.press(KeyCode::Enter),FormOutcome::Completed(()));
            } else {
                let _ = form.press(KeyCode::Left); // hours
                assert_eq!(form.press(KeyCode::Left),FormOutcome::Suspended);
                assert_eq!(form.press(KeyCode::Enter),FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
    prompt::flow::FormEvent,
```

with:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
            assert_eq!(stub.requests().await.len(), 1);
```

with:

```rust
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
            assert_eq!(stub.requests().await.len(), 1);
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
            assert!(stub.requests().await.is_empty());
```

with:

```rust
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
            assert!(stub.requests().await.is_empty());
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
    prompt::flow::FormEvent,
```

with:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
            assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
        assert_eq!(form.press(KeyCode::Enter),FormEvent::Ready);
```

with:

```rust
        assert_eq!(form.press(KeyCode::Enter),FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
                        assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
                        assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
    prompt::flow::FormEvent,
```

with:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
                    assert_eq!(form.press(KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
                    assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    prompt::flow::FormEvent,
```

with:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    assert_eq!(command.press(KeyCode::Esc), FormEvent::Home);
```

with:

```rust
    assert_eq!(command.press(KeyCode::Esc), FormOutcome::WentHome);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormEvent::Ready);
    assert!(!config_path.exists());
```

with:

```rust
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormOutcome::Completed(()));
    assert!(!config_path.exists());
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    command.paste("test-secret");
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormEvent::Ready);
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
```

with:

```rust
    command.paste("test-secret");
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormOutcome::Completed(()));
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    assert_eq!(command.press(KeyCode::Left), FormEvent::Suspend);
```

with:

```rust
    assert_eq!(command.press(KeyCode::Left), FormOutcome::Suspended);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormEvent::Ready);
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
```

with:

```rust
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormOutcome::Completed(()));
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let _ = command.press(KeyCode::Char('2'));
    assert_eq!(command.press(KeyCode::Enter), FormEvent::Ready);
```

with:

```rust
    let _ = command.press(KeyCode::Char('2'));
    assert_eq!(command.press(KeyCode::Enter), FormOutcome::Completed(()));
```

- [ ] **Step 2: Run them**

Run: `cargo test --test form_refusals`

Expected: FAIL. It does not compile: `unresolved import` names `FormOutcome`.

- [ ] **Step 3: Open the toolkit's form with this app's keys**

Create `src/prompt/flow/form.rs`:

```rust
//! A form with this tool's keys, clock and look.
use anyhow::{Result, anyhow};
use avandar_tui_kit::widgets::{
    command::{KeyChord, MotionTable},
    input::{FormModel, FormMotion, FormOutcome, FormSettings, FormState},
    style::{Role, Theme as SharedTheme},
};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::{layout::Size, text::Line};

use super::{Answer, BoxedControl, FormValue, Page, ViewId, refusal::Refusal};
use crate::{
    prompt::host::Input,
    theme::{Theme, Tone},
};

/// What the pages of a form are shown with: the clock, which no page reads
/// for itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormContext {
    /// The seconds since the Unix epoch.
    pub now: f64,
}

/// The questions of one command of this tool.
pub trait Questions: FormModel<View = ViewId, Value = Answer, Context = FormContext> {}

impl<Model> Questions for Model where
    Model: FormModel<View = ViewId, Value = Answer, Context = FormContext>
{
}

/// Opens a form on its first question.
#[must_use]
pub fn open<Model: Questions>(model: Model, now: f64) -> FormState<Model> {
    let settings = FormSettings::default().with_keys(keys());
    FormState::new(model, &FormContext { now }).with_settings(settings)
}

/// What leads out of a question. The letters go back where none are typed.
fn keys() -> MotionTable<FormMotion> {
    let back = ['h', 'H', 'a', 'A'].map(|letter| (KeyChord::character(letter), FormMotion::Back));
    let table = MotionTable::new([
        (KeyChord::plain(KeyCode::Left), FormMotion::Back),
        (KeyChord::plain(KeyCode::Esc), FormMotion::Home),
        (KeyChord::ctrl('c'), FormMotion::Cancel),
        (KeyChord::ctrl('d'), FormMotion::Cancel),
    ]);
    table.with_bindings(back).with_press_only(|_| true)
}

/// Gives a form one key or one paste.
pub fn apply<Model: Questions>(
    form: &mut FormState<Model>,
    input: &Input,
    now: f64,
) -> FormOutcome<Model::Output> {
    let context = FormContext { now };
    match input {
        Input::Key(key) if !is_for_form(key) => FormOutcome::Ignored,
        Input::Key(key) => form.handle_key(key, &context),
        Input::Pasted(text) => form.handle_paste(text, &context),
    }
}

/// Whether a form reads a key at all.
///
/// Left and Esc with another key held down belong to somebody who wanted
/// something else, also where a dial or a list would take them. A key that is
/// held goes on moving and typing, but it answers nothing.
const fn is_for_form(key: &KeyEvent) -> bool {
    match key.code {
        KeyCode::Left | KeyCode::Esc => key.modifiers.is_empty(),
        KeyCode::Enter | KeyCode::Tab | KeyCode::BackTab => {
            matches!(key.kind, KeyEventKind::Press)
        }
        _ => true,
    }
}

/// The page of a view as the form keeps it, or one that says why there is
/// none.
pub fn to_control(model: &impl Questions, view: &ViewId, page: Result<Page>) -> BoxedControl {
    match page {
        Ok(page) => Box::new(page),
        Err(error) => Box::new(Refusal {
            reason: format!("{error:#}"),
            has_view_before: model.route().first() != Some(view),
        }),
    }
}

/// The question as it is now, in the cells there are for it. There are no
/// blank lines below it, so what follows is right under it.
#[must_use]
pub fn draw<Model: Questions>(
    form: &mut FormState<Model>,
    now: f64,
    size: Size,
    theme: Theme,
) -> Vec<Line<'static>> {
    form.refresh(&FormContext { now });
    form.record_size(size);
    trim(form.to_lines(size, &form_theme(theme)))
}

/// An answer that is refused is a slip and no failure, so what is wrong with
/// it has the look of a warning.
const fn form_theme(theme: Theme) -> SharedTheme {
    let warning = theme.style(Tone::Warning);
    theme.shared().with_role(Role::Error, warning)
}

fn trim(mut lines: Vec<Line<'static>>) -> Vec<Line<'static>> {
    while lines.last().is_some_and(|line| line.width() == 0) {
        lines.pop();
    }
    lines
}

/// Hands an answer to the model, unless the page has said what is wrong with
/// it already.
pub fn keep(answer: Answer, keep: impl FnOnce(FormValue) -> Result<()>) -> Result<(), String> {
    in_words(keep(answer?))
}

/// An error as the sentence that a form shows.
pub fn in_words<T>(result: Result<T>) -> Result<T, String> {
    result.map_err(|error| format!("{error:#}"))
}

/// What a model answers when nobody is there to ask.
pub fn answer_of<Model: Questions>(model: &Model, now: f64) -> Result<Model::Output> {
    let output = model.output(&FormContext { now });
    output.map_err(|reason| anyhow!(reason))
}
```

Create `src/prompt/flow/refusal.rs`:

```rust
//! A question that cannot be shown.
use avandar_tui_kit::widgets::{
    input::{Control, ControlOutcome},
    style::Theme as SharedTheme,
};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{layout::Size, text::Line};

use super::{Answer, FormContext};
use crate::{
    render::format,
    theme::{Theme, Tone},
};

/// It says why there is no question, and no key answers it.
///
/// Going back from it asks the form to make it again the next time, because an
/// answer that is changed before it can be what was missing.
pub(super) struct Refusal {
    pub reason: String,
    /// Whether there is a question to go back to.
    pub has_view_before: bool,
}

impl Control<FormContext, Answer> for Refusal {
    fn handle_key(&mut self, key: &KeyEvent, _: &FormContext) -> ControlOutcome<Answer> {
        if self.wants_key(key) {
            ControlOutcome::Failed(self.reason.clone())
        } else {
            ControlOutcome::Ignored
        }
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        self.has_view_before && is_back(key)
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        let theme = Theme::from(*theme);
        let reason = format::wrap(&self.reason, usize::from(size.width), 0);
        let reason = reason
            .into_iter()
            .map(|line| theme.line(Tone::Warning, line));
        let hint = theme.line(Tone::Muted, "← h/a back · Esc home");
        reason.chain([hint]).collect()
    }
}

/// The same keys as on a question, and a fresh press of them.
const fn is_back(key: &KeyEvent) -> bool {
    let is_plain = key.modifiers.difference(KeyModifiers::SHIFT).is_empty();
    matches!(key.kind, KeyEventKind::Press)
        && match key.code {
            KeyCode::Left => key.modifiers.is_empty(),
            KeyCode::Char('h' | 'H' | 'a' | 'A') => is_plain,
            _ => false,
        }
}
```

Create `src/prompt/flow/entry.rs`:

```rust
//! Entries to look through as a page of a form.
use avandar_tui_kit::widgets::{
    input::{Control, ControlOutcome},
    pick::ListingOutcome,
    style::Theme as SharedTheme,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{layout::Size, style::Style, text::Line};

use super::{Answer, FormContext, FormValue};
use crate::{
    listing::{Browser, Column, HOSTED_SEARCHING, Hints, Listing, Row},
    theme::Theme,
};

/// What the keys do in a form.
const HINTS: Hints = Hints {
    moving: "↑/↓ j/k w/s move · / searches · Enter chooses · ← h/a back · Esc home",
    searching: HOSTED_SEARCHING,
    filtered: "Esc clears filter · / searches · Enter chooses · ← h/a back · ↑/↓ j/k w/s move",
};

/// A listing whose answer is the key of the row somebody chose.
pub(super) struct EntryControl {
    browser: Browser,
}

impl EntryControl {
    /// Starts on the row with the key `selected`, or on the first one.
    pub fn new(
        title: &str,
        columns: &'static [Column],
        rows: Vec<Row>,
        selected: Option<&str>,
    ) -> Self {
        let row = selected.and_then(|key| rows.iter().position(|row| row.key == key));
        let listing = Listing::new(title, "entries", columns).rows(rows);
        let mut browser = listing.browser(Style::new(), true, HINTS);
        browser.highlight_row(row.unwrap_or_default());
        Self { browser }
    }

    fn fit(&self, size: Size) -> Size {
        self.browser.fit_size((size.width, size.height))
    }
}

impl Control<FormContext, Answer> for EntryControl {
    fn handle_key(&mut self, key: &KeyEvent, _: &FormContext) -> ControlOutcome<Answer> {
        settle(self.browser.handle_key(key))
    }

    fn handle_paste(&mut self, text: &str, _: &FormContext) -> ControlOutcome<Answer> {
        settle(self.browser.handle_paste(text))
    }

    /// Everything is text while a search is typed, and Left ends the search.
    /// Esc drops the filter that a search left before it goes Home.
    fn wants_key(&self, key: &KeyEvent) -> bool {
        match key.code {
            KeyCode::Char(_) => {
                self.browser.is_searching() && !key.modifiers.contains(KeyModifiers::CONTROL)
            }
            KeyCode::Left => self.browser.is_searching(),
            KeyCode::Esc => self.browser.has_kept_filter(),
            _ => false,
        }
    }

    fn record_size(&mut self, size: Size) {
        self.browser.record_size(self.fit(size));
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        self.browser.to_lines(self.fit(size), Theme::from(*theme))
    }
}

/// What a key did to the entries, for the form.
fn settle(outcome: ListingOutcome<String>) -> ControlOutcome<Answer> {
    match outcome {
        ListingOutcome::Chosen(key) => ControlOutcome::Submitted(Ok(FormValue::Picked(key))),
        ListingOutcome::Cancelled => ControlOutcome::Cancelled,
        ListingOutcome::Ignored => ControlOutcome::Ignored,
        _ => ControlOutcome::Consumed,
    }
}
```

In `src/prompt/flow/mod.rs`, replace:

```rust
//! Retained drafts and navigation through the views of a form.
mod amount;
mod choice;
mod model;
mod page;
```

with:

```rust
//! The questions of one command as a form that goes back and forth.
//!
//! What a form is, where Back goes and what it keeps, is the toolkit's
//! [`FormState`]. Here are what this tool asks with ([`Page`]), how a form is
//! opened and drawn, and where one is filled in outside the shell
//! ([`runner`]).
mod amount;
mod choice;
mod entry;
mod form;
mod page;
mod refusal;
```

In `src/prompt/flow/mod.rs`, replace:

```rust
mod view;
pub mod volume;

pub use amount::AmountControl;
pub use model::{FormEvent, FormModel, FormState};
```

with:

```rust

pub use amount::AmountControl;
pub use avandar_tui_kit::widgets::input::{FormModel, FormOutcome, FormState};
pub(crate) use form::answer_of;
pub use form::{FormContext, Questions, apply, draw, in_words, keep, open, to_control};
```

In `src/prompt/flow/mod.rs`, replace:

```rust
pub use view::{ControlEvent, View};

pub mod fields;

pub mod measurement;

pub mod listing;

/// What the pages of a form are shown with: the clock, which no page reads
/// for itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormContext {
    /// The seconds since the Unix epoch.
    pub now: f64,
}
```

with:

```rust

pub mod measurement;
```

In `src/prompt/flow/page.rs`, delete:

```rust
use anyhow::Result;
```

In `src/prompt/flow/page.rs`, replace:

```rust
    measurement::MeasurementState, time::TimeState,
```

with:

```rust
    entry::EntryControl, measurement::MeasurementState, time::TimeState,
```

In `src/prompt/flow/page.rs`, replace:

```rust
    domain::Calendar,
```

with:

```rust
    domain::Calendar,
    listing::{Column, Row},
```

In `src/prompt/flow/page.rs`, replace:

```rust
            leaving_answer: None,
```

with:

```rust
            leaving_answer: None,
        }
    }

    /// Entries to look through, which say themselves what their keys do, and
    /// the key of the one to start on.
    #[must_use]
    pub fn create_listing(
        title: &str,
        columns: &'static [Column],
        rows: Vec<Row>,
        selected: Option<&str>,
    ) -> Self {
        let entries = EntryControl::new(title, columns, rows, selected);
        Self {
            hint: None,
            ..Self::new(entries, HINT)
```

In `src/prompt/flow/page.rs`, delete:

```rust
    /// The page for the form, or a page that says why there is none.
    #[must_use]
    pub fn boxed(page: Result<Self>) -> BoxedControl {
        match page {
            Ok(page) => Box::new(page),
            Err(error) => Box::new(Refusal(format!("{error:#}"))),
        }
    }

```

In `src/prompt/flow/page.rs`, delete:

```rust

/// A page that could not be made. It says why, and the way back still works.
struct Refusal(String);

impl Control<FormContext, Answer> for Refusal {
    fn handle_key(&mut self, _: &KeyEvent, _: &FormContext) -> ControlOutcome<Answer> {
        ControlOutcome::Ignored
    }

    fn to_lines(&self, size: Size, theme: &SharedTheme) -> Vec<Line<'static>> {
        let theme = Theme::from(*theme);
        let lines = format::wrap(&self.0, usize::from(size.width), 0).into_iter();
        lines.map(|line| theme.line(Tone::Warning, line)).collect()
    }
}
```

In `src/prompt/flow/time.rs`, replace:

```rust
use super::{Answer, ControlEvent, FormContext, FormValue, view::navigation};
```

with:

```rust
use super::{Answer, FormContext, FormValue};
```

In `src/prompt/flow/time.rs`, replace:

```rust
    find_start: Option<Box<dyn Fn() -> Option<f64> + Send>>,
```

with:

```rust
    find_start: Option<Box<dyn Fn() -> Option<f64>>>,
```

In `src/prompt/flow/time.rs`, delete:

```rust
    }

    /// Updates the lower bound without changing the retained answer.
    pub const fn set_not_before(&mut self, not_before: Option<f64>) {
        self.not_before = not_before;
    }

    /// Retains the answer while updating its model-owned constraints.
    pub(super) const fn refresh_constraints(&mut self, fresh: &Self) {
        self.not_before = fresh.not_before;
    }

    /// Applies a dial key, leaving the form only from the first column.
    pub fn apply(&mut self, key: KeyEvent, now: f64) -> ControlEvent {
        if let Some(event) = navigation(key, self.dial.column() == 0, true) {
            return event;
        }
        match self.press(key, now) {
            DialOutcome::Submitted => ControlEvent::Accept,
            DialOutcome::Cancelled => ControlEvent::Cancel,
            _ => ControlEvent::Stay,
        }
```

In `src/prompt/flow/time.rs`, replace:

```rust
    #[must_use]
    pub fn to_lines(&self, label: &str, now: f64, width: u16, theme: Theme) -> Vec<Line<'static>> {
```

with:

```rust
    fn draw(&self, width: u16, theme: Theme) -> Vec<Line<'static>> {
        let now = self.now;
```

In `src/prompt/flow/time.rs`, replace:

```rust
        let dial = create_dial(label, &self.calendar, opening, now).with_column(self.dial.column());
```

with:

```rust
        let dial =
            create_dial(&self.label, &self.calendar, opening, now).with_column(self.dial.column());
```

In `src/prompt/flow/time.rs`, replace:

```rust
        Self::to_lines(self, &self.label, self.now, size.width, Theme::from(*theme))
```

with:

```rust
        self.draw(size.width, Theme::from(*theme))
```

In `src/prompt/flow/measurement.rs`, delete:

```rust
    pub(super) fn refresh(&mut self, fresh: Self) {
        if self.system == fresh.system {
            self.field = fresh.field.with_text(self.field.text());
            return;
        }
        let Ok(value) = self.value() else {
            return;
        };
        let canonical = match value {
            FormValue::Number(value) => Some(value),
            FormValue::Skipped => None,
            _ => return,
        };
        *self = Self::create_measurement(
            &fresh.label,
            canonical,
            fresh.system,
            self.dimension,
            self.optional,
        );
    }

    /// The question and the number as it stands.
    pub(super) const fn field(&self) -> &Field {
        &self.field
    }

    pub(super) const fn field_mut(&mut self) -> &mut Field {
        &mut self.field
    }
```

In `src/prompt/flow/runner.rs`, replace:

```rust
//! Terminal transport for the same retained controls the shell drives directly.
use super::{FormEvent, FormModel, FormState};
use crate::{
    prompt::{self, host, terminal::TerminalGuard},
    theme::{Theme, painted_to_lines},
};
use anyhow::{Result, bail};
use crossterm::terminal;
use huckleberry_api::client::now_seconds;

/// Uses the same form for terminal questions and fully supplied flag inputs.
pub fn read<Form: FormModel>(model: Form, now: f64, theme: Theme) -> Result<Form::Output> {
    if model.route().is_empty() || !(prompt::available() || host::hosted()) {
        return model.complete();
    }
    collect(&mut FormState::create_form(model, now)?, theme)
}

/// Collects a form through a host or the existing standalone terminal transport.
pub fn collect<Form: FormModel>(form: &mut FormState<Form>, theme: Theme) -> Result<Form::Output> {
```

with:

```rust
//! A form outside the shell, on the lines the terminal is already using.
use super::{FormOutcome, FormState, Questions, form::answer_of};
use crate::{
    prompt::{self, Cancelled, host, inline::Sheet, terminal::TerminalGuard},
    theme::Theme,
};
use anyhow::{Result, bail};
use crossterm::terminal;
use huckleberry_api::client::now_seconds;
use ratatui::layout::{Rect, Size};

/// Uses the same form for terminal questions and fully supplied flag inputs.
pub fn read<Model: Questions>(model: Model, now: f64, theme: Theme) -> Result<Model::Output> {
    if model.route().is_empty() || !(prompt::available() || host::hosted()) {
        return answer_of(&model, now);
    }
    collect(super::open(model, now), theme)
}

/// Collects a form through a host or on the terminal itself.
pub fn collect<Model: Questions>(form: FormState<Model>, theme: Theme) -> Result<Model::Output> {
```

In `src/prompt/flow/runner.rs`, replace:

```rust
    let result = collect_terminal(form, &mut guard, theme);
    guard.restore()?;
    result
}

fn collect_hosted<Form: FormModel>(
    form: &mut FormState<Form>,
    theme: Theme,
) -> Result<Form::Output> {
    loop {
        let size = host::size();
        let lines = form.render(now_seconds(), size, theme);
        let input = host::frame(painted_to_lines(&lines)).into_result()?;
        match form.apply(input, now_seconds(), size) {
            FormEvent::Ready => return form.complete(),
            FormEvent::Stay => {}
            _ => return Err(prompt::Cancelled.into()),
        }
    }
}

fn collect_terminal<Form: FormModel>(
    form: &mut FormState<Form>,
    guard: &mut TerminalGuard,
    theme: Theme,
) -> Result<Form::Output> {
    let mut drawn = 0;
    let mut output = std::io::stderr();
    loop {
        let size = terminal::size().unwrap_or((80, 24));
        let lines = form.render(now_seconds(), size, theme);
        prompt::select::redraw(&mut output, &lines, drawn)?;
        drawn = lines.len();
        let Some(input) = guard.next_input()? else {
            continue;
        };
        match form.apply(input, now_seconds(), size) {
            FormEvent::Stay => {}
            FormEvent::Ready => return form.complete(),
            _ => return Err(prompt::Cancelled.into()),
        }
    }
}
```

with:

```rust
    let mut sheet = Sheet::default();
    let result = collect_inline(form, &mut guard, &mut sheet, theme);
    let left = sheet.leave(&mut std::io::stderr());
    guard.restore()?;
    left?;
    result
}

fn collect_hosted<Model: Questions>(
    mut form: FormState<Model>,
    theme: Theme,
) -> Result<Model::Output> {
    loop {
        let (width, height) = host::size();
        let lines = super::draw(&mut form, now_seconds(), Size::new(width, height), theme);
        let input = host::frame(lines).into_result()?;
        if let Some(result) = settle(super::apply(&mut form, &input, now_seconds())) {
            return result;
        }
    }
}

fn collect_inline<Model: Questions>(
    mut form: FormState<Model>,
    guard: &mut TerminalGuard,
    sheet: &mut Sheet,
    theme: Theme,
) -> Result<Model::Output> {
    loop {
        let (width, height) = terminal::size().unwrap_or((80, 24));
        // Every line ends with a new one, and the last one needs a row too.
        let size = Size::new(width, height.saturating_sub(1));
        let lines = super::draw(&mut form, now_seconds(), size, theme);
        let cursor = form.cursor_position(Rect::from(size));
        sheet.draw(&mut std::io::stderr(), &lines, cursor, theme)?;
        let Some(input) = guard.next_input()? else {
            continue;
        };
        if let Some(result) = settle(super::apply(&mut form, &input, now_seconds())) {
            return result;
        }
    }
}

/// The end of a form, if this was it. Whoever leaves one, and whichever way,
/// has answered nothing.
fn settle<Output>(outcome: FormOutcome<Output>) -> Option<Result<Output>> {
    match outcome {
        FormOutcome::Completed(output) => Some(Ok(output)),
        FormOutcome::Suspended | FormOutcome::WentHome | FormOutcome::Cancelled => {
            Some(Err(Cancelled.into()))
        }
        _ => None,
    }
}
```

In `src/listing/browser.rs`, delete:

```rust
    /// The row under the cursor, as a position in the rows.
    pub fn highlighted_row(&self) -> Option<usize> {
        self.state.highlighted_row()
    }

```

In `src/listing/browser.rs`, replace:

```rust
    /// The rows of `fresh`. The cursor stays on the same one, or near where it was.
    pub fn replace_rows(&mut self, fresh: Self) {
        self.tones = fresh.tones;
        self.state.replace_rows(fresh.state.listing().rows.clone());
    }

    /// Shows this at the foot until the next key.
    pub fn refuse(&mut self, reason: &str) {
        self.state.refuse(reason);
    }

    /// Ends the typing of a search, and keeps what was typed as a filter.
    pub fn end_search(&mut self) {
```

with:

```rust
    /// Ends the typing of a search, and keeps what was typed as a filter.
    fn end_search(&mut self) {
```

In `src/listing/browser.rs`, replace:

```rust
    fn has_kept_filter(&self) -> bool {
```

with:

```rust
    /// Whether somebody typed the filter and ended the typing.
    pub fn has_kept_filter(&self) -> bool {
```

In `src/listing/browser.rs`, replace:

```rust
            assert_eq!(browser.highlighted_row(), Some(row), "{key:?}");
```

with:

```rust
            assert_eq!(browser.state.highlighted_row(), Some(row), "{key:?}");
```

In `src/listing/browser.rs`, replace:

```rust
        assert_eq!(browser.highlighted_row(), Some(0));
```

with:

```rust
        assert_eq!(browser.state.highlighted_row(), Some(0));
```

In `src/listing/browser.rs`, replace:

```rust
        assert_eq!(browser.highlighted_row(), Some(11));
```

with:

```rust
        assert_eq!(browser.state.highlighted_row(), Some(11));
```

In `src/listing/browser.rs`, replace:

```rust
            assert_eq!(browser.highlighted_row(), Some(row), "{code:?}");
```

with:

```rust
            assert_eq!(browser.state.highlighted_row(), Some(row), "{code:?}");
```

In `src/listing/browser.rs`, replace:

```rust
            assert_eq!(browser.highlighted_row(), Some(1), "{digit}");
```

with:

```rust
            assert_eq!(browser.state.highlighted_row(), Some(1), "{digit}");
```

In `src/listing/browser.rs`, replace:

```rust
            assert_eq!(browser.highlighted_row(), Some(0));
```

with:

```rust
            assert_eq!(browser.state.highlighted_row(), Some(0));
```

In `src/listing/browser.rs`, replace:

```rust
        assert_eq!(browser.highlighted_row(), Some(2));
```

with:

```rust
        assert_eq!(browser.state.highlighted_row(), Some(2));
```

In `src/listing/browser.rs`, replace:

```rust
        while browser.highlighted_row() != Some(11) {
            let before = browser.highlighted_row().expect("a row");
            let seen: Vec<usize> = (0..12).filter(|row| shows(&browser, *row)).collect();
            let _ = press(&mut browser, KeyCode::PageDown);
            let after = browser.highlighted_row().expect("a row");
```

with:

```rust
        while browser.state.highlighted_row() != Some(11) {
            let before = browser.state.highlighted_row().expect("a row");
            let seen: Vec<usize> = (0..12).filter(|row| shows(&browser, *row)).collect();
            let _ = press(&mut browser, KeyCode::PageDown);
            let after = browser.state.highlighted_row().expect("a row");
```

- [ ] **Step 4: Delete the app's own engine**

Delete `src/prompt/flow/model.rs`.

Delete `src/prompt/flow/view.rs`.

Delete `src/prompt/flow/volume.rs`.

Delete `src/prompt/flow/fields.rs`.

Delete `src/prompt/flow/listing.rs`.

- [ ] **Step 5: Move the forms that record something**

In `src/commands/diaper.rs`, replace:

```rust
    prompt::{
        self,
        flow::{FormModel, FormState, runner},
    },
```

with:

```rust
    prompt::{self, flow::runner},
```

In `src/commands/diaper.rs`, replace:

```rust
    let submission = if interactive && !model.route().is_empty() {
        runner::collect(
            &mut FormState::create_form(model, huckleberry_api::client::now_seconds())?,
            context.theme,
        )?
    } else {
        model.complete()?
    };
```

with:

```rust
    let now = huckleberry_api::client::now_seconds();
    let submission = runner::read(model, now, context.theme)?;
```

In `src/commands/diaper_form.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/diaper_form.rs`, replace:

```rust
impl FormModel for DiaperForm {
    type Output = DiaperSubmission;
```

with:

```rust
impl DiaperForm {
    fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        questions::create_page(id.field, self.given.potty, &self.calendar, self.at, now)
    }

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        match (id.field, value) {
            ("at", FormValue::Instant(at)) => self.at = Some(at),
            ("mode", FormValue::Choice(value)) => self.mode = Some(parse(&value)?),
            ("outcome", FormValue::Choice(value)) => self.outcome = Some(parse(&value)?),
            ("notes", FormValue::Text(value)) => {
                self.details.notes = (!value.trim().is_empty()).then(|| value.trim().to_owned());
            }
            ("rash", FormValue::Choice(value)) => self.details.rash = value == "yes",
            (field, value) => self.accept_detail(field, value)?,
        }
        Ok(())
    }

    fn submission(&self) -> Result<DiaperSubmission> {
        let mode = self.mode.ok_or_else(|| anyhow!("provide --mode <MODE>"))?;
        let potty = if self.given.potty {
            Some(
                self.outcome
                    .ok_or_else(|| anyhow!("provide --how <OUTCOME>"))?,
            )
        } else {
            None
        };
        Ok(DiaperSubmission {
            at: self
                .at
                .ok_or_else(|| anyhow!("choose when this happened"))?,
            mode,
            details: self.applicable_details(mode),
            potty,
        })
    }
}

impl FormModel for DiaperForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = DiaperSubmission;

```

In `src/commands/diaper_form.rs`, replace:

```rust
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        questions::create_view(
            id.field,
            self.given.potty,
            &self.calendar,
            self.at.unwrap_or(now),
            now,
        )
    }
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        match (id.field, value) {
            ("at", FormValue::Instant(at)) => self.at = Some(at),
            ("mode", FormValue::Choice(value)) => self.mode = Some(parse(&value)?),
            ("outcome", FormValue::Choice(value)) => self.outcome = Some(parse(&value)?),
            ("notes", FormValue::Text(value)) => {
                self.details.notes = (!value.trim().is_empty()).then(|| value.trim().to_owned());
            }
            ("rash", FormValue::Choice(value)) => self.details.rash = value == "yes",
            (field, value) => self.accept_detail(field, value)?,
        }
        Ok(())
    }
    fn forward(&self, id: &ViewId) -> Option<ViewId> {
        let route = self.route();
        route
            .iter()
            .position(|view| view == id)
            .and_then(|index| route.get(index + 1))
            .cloned()
    }
    fn complete(&self) -> Result<DiaperSubmission> {
        let mode = self.mode.ok_or_else(|| anyhow!("provide --mode <MODE>"))?;
        let potty = if self.given.potty {
            Some(
                self.outcome
                    .ok_or_else(|| anyhow!("provide --how <OUTCOME>"))?,
            )
        } else {
            None
        };
        Ok(DiaperSubmission {
            at: self
                .at
                .ok_or_else(|| anyhow!("choose when this happened"))?,
            mode,
            details: self.applicable_details(mode),
            potty,
        })
```

with:

```rust

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<DiaperSubmission, String> {
        flow::in_words(self.submission())
```

In `src/commands/diaper_form/questions.rs`, replace:

```rust
    prompt::{
        dial::time::{Mode, Opening},
        flow::{FormValue, View, time::TimeState},
    },
```

with:

```rust
    prompt::flow::{FormValue, Page},
```

In `src/commands/diaper_form/questions.rs`, replace:

```rust
pub(super) fn create_view(
```

with:

```rust
pub(super) fn create_page(
```

In `src/commands/diaper_form/questions.rs`, replace:

```rust
    at: f64,
    now: f64,
) -> Result<View> {
    Ok(match field {
        "at" => View::create_time(
            "When?",
            TimeState::create_time(
                calendar.clone(),
                Opening {
                    at,
                    mode: Mode::Relative,
                    not_before: None,
                },
                now,
            ),
        ),
```

with:

```rust
    at: Option<f64>,
    now: f64,
) -> Result<Page> {
    Ok(match field {
        "at" => Page::create_event_time("When?", calendar, at, now),
```

In `src/commands/diaper_form/questions.rs`, replace:

```rust
        "rash" => View::create_choices(
```

with:

```rust
        "rash" => Page::create_choices(
```

In `src/commands/diaper_form/questions.rs`, replace:

```rust
        "notes" => View::create_text("Anything to note?", "", false),
```

with:

```rust
        "notes" => Page::create_text("Anything to note?", ""),
```

In `src/commands/diaper_form/questions.rs`, replace:

```rust
fn choices(label: &str, values: &[(&str, &str)], optional: bool) -> View {
```

with:

```rust
fn choices(label: &str, values: &[(&str, &str)], optional: bool) -> Page {
```

In `src/commands/diaper_form/questions.rs`, replace:

```rust
    View::create_choices(label, rows, 0)
```

with:

```rust
    Page::create_choices(label, rows, 0)
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId, fields, volume::VolumeState},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
            route.push(fields::create_id("at"));
        }
        match (input.amount, input.units) {
            (None, None) => route.push(fields::create_id("volume")),
            (None, Some(_)) => route.push(fields::create_id("amount")),
            (Some(_), None) => route.push(fields::create_id("units")),
```

with:

```rust
            route.push(ViewId::new("at"));
        }
        match (input.amount, input.units) {
            (None, None) => route.push(ViewId::new("volume")),
            (None, Some(_)) => route.push(ViewId::new("amount")),
            (Some(_), None) => route.push(ViewId::new("units")),
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
            route.push(fields::create_id("kind"));
        }
        if input.notes.is_none() {
            route.push(fields::create_id("notes"));
```

with:

```rust
            route.push(ViewId::new("kind"));
        }
        if input.notes.is_none() {
            route.push(ViewId::new("notes"));
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
}
impl FormModel for BottleForm {
    type Output = BottleSubmission;
    fn route(&self) -> Vec<ViewId> {
        self.route.clone()
    }
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        Ok(match id.field {
            "at" => fields::create_time("When?", &self.calendar, self.answer.at, now),
            "volume" => View::create_volume(
                "How much?",
                VolumeState::create_volume(self.defaults.units, self.defaults.amount, 1.0),
            ),
            "units" => fields::create_choices(
```

with:

```rust

    fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        Ok(match id.field {
            "at" => Page::create_event_time("When?", &self.calendar, self.answer.at, now),
            "volume" => Page::create_amount(
                "How much?",
                self.defaults.units,
                self.defaults.amount,
                false,
            ),
            "units" => Page::create_named_choices(
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
            "amount" => View::create_text(
```

with:

```rust
            "amount" => Page::create_text(
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
                false,
            ),
            "kind" => fields::create_choices(
```

with:

```rust
            ),
            "kind" => Page::create_named_choices(
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
            "notes" => View::create_text("Anything to note?", "", false),
```

with:

```rust
            "notes" => Page::create_text("Anything to note?", ""),
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        match id.field {
            "at" => self.answer.at = Some(fields::instant(&value)?),
```

with:

```rust

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        match id.field {
            "at" => self.answer.at = Some(value.into_instant()?),
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
            "units" => self.answer.units = Some(fields::parse_choice(value)?),
            "amount" => {
                let text = fields::text(value)?;
```

with:

```rust
            "units" => self.answer.units = Some(value.into_choice_of()?),
            "amount" => {
                let text = value.into_text()?;
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
            "kind" => self.answer.kind = Some(fields::parse_choice(value)?),
            "notes" => self.answer.notes = fields::optional_text(value)?,
```

with:

```rust
            "kind" => self.answer.kind = Some(value.into_choice_of()?),
            "notes" => self.answer.notes = value.into_optional_text()?,
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
    fn complete(&self) -> Result<BottleSubmission> {
```

with:

```rust

    fn submission(&self) -> Result<BottleSubmission> {
```

In `src/commands/feed/bottle_form.rs`, replace:

```rust
}
fn validate_amount(amount: f64) -> Result<()> {
```

with:

```rust
}

impl FormModel for BottleForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = BottleSubmission;

    fn route(&self) -> Vec<ViewId> {
        self.route.clone()
    }

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<BottleSubmission, String> {
        flow::in_words(self.submission())
    }
}
fn validate_amount(amount: f64) -> Result<()> {
```

In `src/commands/feed/nursing_form.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId, fields},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/feed/nursing_form.rs`, replace:

```rust
            route.push(fields::create_id("at"));
        }
        if input.operation == NursingOperation::Start && input.side.is_none() {
            route.push(fields::create_id("side"));
```

with:

```rust
            route.push(ViewId::new("at"));
        }
        if input.operation == NursingOperation::Start && input.side.is_none() {
            route.push(ViewId::new("side"));
```

In `src/commands/feed/nursing_form.rs`, replace:

```rust
}
impl FormModel for NursingForm {
    type Output = NursingSubmission;
    fn route(&self) -> Vec<ViewId> {
        self.route.clone()
    }
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        Ok(match id.field {
            "at" => fields::create_time(
```

with:

```rust

    fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        Ok(match id.field {
            "at" => Page::create_event_time(
```

In `src/commands/feed/nursing_form.rs`, replace:

```rust
            "side" => fields::create_choices(
```

with:

```rust
            "side" => Page::create_named_choices(
```

In `src/commands/feed/nursing_form.rs`, replace:

```rust
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        match id.field {
            "at" => self.answer.at = Some(fields::instant(&value)?),
            "side" => self.answer.side = Some(fields::parse_choice(value)?),
```

with:

```rust

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        match id.field {
            "at" => self.answer.at = Some(value.into_instant()?),
            "side" => self.answer.side = Some(value.into_choice_of()?),
```

In `src/commands/feed/nursing_form.rs`, replace:

```rust
    fn complete(&self) -> Result<NursingSubmission> {
```

with:

```rust

    fn submission(&self) -> Result<NursingSubmission> {
```

In `src/commands/feed/nursing_form.rs`, replace:

```rust
        })
    }
}
```

with:

```rust
        })
    }
}

impl FormModel for NursingForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = NursingSubmission;

    fn route(&self) -> Vec<ViewId> {
        self.route.clone()
    }

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<NursingSubmission, String> {
        flow::in_words(self.submission())
    }
}
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId, fields},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
    selection: FoodSelection,
```

with:

```rust
    selection: FoodSelection,
    /// The last thing done to the list, which is where it is asked from again.
    last_choice: Option<FormValue>,
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
            known,
```

with:

```rust
            known,
            last_choice: None,
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
    fn food_view(&self) -> View {
```

with:

```rust
    fn food_page(&self) -> Page {
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
        View::create_choices(
            format!("Foods: {}", self.selection.selected.join(", ")),
            choices,
            0,
```

with:

```rust
        let mut answers = choices.iter().map(|(_, answer)| Some(answer));
        let default = answers.position(|answer| answer == self.last_choice.as_ref());
        Page::create_choices(
            format!("Foods: {}", self.selection.selected.join(", ")),
            choices,
            default.unwrap_or_default(),
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
        let value = fields::choice(value)?;
```

with:

```rust
        self.last_choice = Some(value.clone());
        let value = value.into_choice()?;
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
}
impl FormModel for SolidsForm {
    type Output = SolidsSubmission;
    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if self.given.at.is_none() {
            route.push(fields::create_id("at"));
        }
        if self.given.foods.is_empty() {
            route.push(fields::create_id("foods"));
        }
        if self.editing_food {
            route.push(self.create_food_id());
        }
        if self.given.amount.is_none() {
            route.push(fields::create_id("amount"));
            if self.custom_helping {
                route.push(fields::create_id("helping"));
            }
        }
        if self.given.reaction.is_none() {
            route.push(fields::create_id("reaction"));
        }
        if self.given.notes.is_none() {
            route.push(fields::create_id("notes"));
        }
        route
    }
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        Ok(match id.field {
            "at" => fields::create_time("When?", &self.calendar, self.at, now),
            "foods" => self.food_view(),
            "food-name" => View::create_text("Food name?", "", false),
            "amount" => fields::create_choices(
```

with:

```rust

    fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        Ok(match id.field {
            "at" => Page::create_event_time("When?", &self.calendar, self.at, now),
            "foods" => self.food_page(),
            "food-name" => Page::create_text("Food name?", ""),
            "amount" => Page::create_named_choices(
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
            "helping" => View::create_text("How much?", &self.helping, false),
            "reaction" => fields::create_choices(
```

with:

```rust
            "helping" => Page::create_text("How much?", &self.helping),
            "reaction" => Page::create_named_choices(
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
            "notes" => View::create_text(
                "Anything to note?",
                self.notes.as_deref().unwrap_or(""),
                false,
            ),
```

with:

```rust
            "notes" => Page::create_text("Anything to note?", self.notes.as_deref().unwrap_or("")),
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        match id.field {
            "at" => self.at = Some(fields::instant(&value)?),
            "foods" => self.accept_food(value)?,
            "food-name" => {
                let name = fields::text(value)?;
```

with:

```rust

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        match id.field {
            "at" => self.at = Some(value.into_instant()?),
            "foods" => self.accept_food(value)?,
            "food-name" => {
                let name = value.into_text()?;
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
            "amount" => self.custom_helping = fields::choice(value)? == "custom",
            "helping" => {
                let helping = fields::text(value)?;
```

with:

```rust
            "amount" => self.custom_helping = value.into_choice()? == "custom",
            "helping" => {
                let helping = value.into_text()?;
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
                    Some(fields::parse_choice(value)?)
                }
            }
            "notes" => self.notes = fields::optional_text(value)?,
```

with:

```rust
                    Some(value.into_choice_of()?)
                }
            }
            "notes" => self.notes = value.into_optional_text()?,
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
    fn forward(&self, id: &ViewId) -> Option<ViewId> {
        if id.field == "food-name" || id.field == "foods" && !self.foods_done && !self.editing_food
        {
            return Some(fields::create_id("foods"));
        }
        let route = self.route();
        route
            .iter()
            .position(|view| view == id)
            .and_then(|index| route.get(index + 1))
            .cloned()
    }
    fn complete(&self) -> Result<SolidsSubmission> {
```

with:

```rust

    fn submission(&self) -> Result<SolidsSubmission> {
```

In `src/commands/feed/solids_form.rs`, replace:

```rust

/// The same food list used on its own inside an entry's field editor.
```

with:

```rust

impl FormModel for SolidsForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = SolidsSubmission;

    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if self.given.at.is_none() {
            route.push(ViewId::new("at"));
        }
        if self.given.foods.is_empty() {
            route.push(ViewId::new("foods"));
        }
        if self.editing_food {
            route.push(self.create_food_id());
        }
        if self.given.amount.is_none() {
            route.push(ViewId::new("amount"));
            if self.custom_helping {
                route.push(ViewId::new("helping"));
            }
        }
        if self.given.reaction.is_none() {
            route.push(ViewId::new("reaction"));
        }
        if self.given.notes.is_none() {
            route.push(ViewId::new("notes"));
        }
        route
    }

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn view_after(&self, id: &ViewId) -> Option<ViewId> {
        if id.field == "food-name" || id.field == "foods" && !self.foods_done && !self.editing_food
        {
            return Some(ViewId::new("foods"));
        }
        let mut later = self.route().into_iter().skip_while(|view| view != id);
        later.nth(1)
    }

    fn output(&self, _: &FormContext) -> Result<SolidsSubmission, String> {
        flow::in_words(self.submission())
    }
}

/// The same food list used on its own inside an entry's field editor.
```

In `src/commands/feed/solids_form.rs`, replace:

```rust
}
impl FormModel for FoodForm {
    type Output = Vec<String>;
```

with:

```rust

    /// One question of the list.
    pub(crate) fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        self.0.page(id, now)
    }

    /// Takes one answer.
    pub(crate) fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        self.0.keep(id, value)
    }

    /// The names, once there is one.
    pub(crate) fn submission(&self) -> Result<Vec<String>> {
        if self.0.selection.selected.is_empty() {
            bail!("choose at least one food");
        }
        Ok(self.0.selection.selected.clone())
    }
}

impl FormModel for FoodForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = Vec<String>;

```

In `src/commands/feed/solids_form.rs`, replace:

```rust
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        self.0.create_view(id, now)
    }
    fn accept(&mut self, id: &ViewId, value: FormValue, now: f64) -> Result<()> {
        self.0.accept(id, value, now)
    }
    fn forward(&self, id: &ViewId) -> Option<ViewId> {
        self.0
            .forward(id)
            .filter(|id| matches!(id.field, "foods" | "food-name"))
    }
    fn complete(&self) -> Result<Vec<String>> {
        if self.0.selection.selected.is_empty() {
            bail!("choose at least one food");
        }
        Ok(self.0.selection.selected.clone())
```

with:

```rust

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn view_after(&self, id: &ViewId) -> Option<ViewId> {
        self.0
            .view_after(id)
            .filter(|id| matches!(id.field, "foods" | "food-name"))
    }

    fn output(&self, _: &FormContext) -> Result<Vec<String>, String> {
        flow::in_words(self.submission())
```

In `src/commands/growth_form.rs`, replace:

```rust
        FormModel, FormValue, View, ViewId, fields,
```

with:

```rust
        self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, Shared, ViewId,
```

In `src/commands/growth_form.rs`, replace:

```rust
    system: System,
```

with:

```rust
    /// The units every number is asked in.
    system: Shared<System>,
```

In `src/commands/growth_form.rs`, replace:

```rust
            system,
        })
    }
}
impl FormModel for GrowthForm {
    type Output = GrowthSubmission;
    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if self.given.at.is_none() {
            route.push("at");
        }
        if self.given.system.is_none() {
            route.push("system");
        }
        if self.given.measurements == GrowthMeasurements::default() {
            route.push("weight");
        }
        if self.given.measurements.height.is_none() {
            route.push("height");
        }
        if self.given.measurements.head.is_none() {
            route.push("head");
        }
        route.into_iter().map(fields::create_id).collect()
    }
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        Ok(match id.field {
            "at" => fields::create_time("When?", &self.calendar, self.at, now),
            "system" => fields::create_choices(
```

with:

```rust
            system: Shared::new(system),
        })
    }

    fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        Ok(match id.field {
            "at" => Page::create_event_time("When?", &self.calendar, self.at, now),
            "system" => Page::create_named_choices(
```

In `src/commands/growth_form.rs`, replace:

```rust
                usize::from(self.system == System::Imperial),
```

with:

```rust
                usize::from(self.system.get() == System::Imperial),
```

In `src/commands/growth_form.rs`, replace:

```rust
                View::create_measurement(MeasurementState::create_measurement(
                    label,
                    value,
                    self.system,
                    dimension,
                    optional,
                ))
```

with:

```rust
                let system = self.system.get();
                let number =
                    MeasurementState::create_measurement(label, value, system, dimension, optional);
                Page::create_measurement(number.following(self.system.clone()))
```

In `src/commands/growth_form.rs`, replace:

```rust
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        match id.field {
            "at" => self.at = Some(fields::instant(&value)?),
            "system" => {
                self.system = fields::parse_choice(value)?;
                if !self.has_chosen_system {
                    self.canonical = convert(&self.given.measurements, self.system, true);
```

with:

```rust

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        match id.field {
            "at" => self.at = Some(value.into_instant()?),
            "system" => {
                let system = value.into_choice_of()?;
                self.system.set(system);
                if !self.has_chosen_system {
                    self.canonical = convert(&self.given.measurements, system, true);
```

In `src/commands/growth_form.rs`, replace:

```rust
                super::growth::validate(&convert(&candidate, self.system, false))?;
```

with:

```rust
                super::growth::validate(&convert(&candidate, self.system.get(), false))?;
```

In `src/commands/growth_form.rs`, replace:

```rust
    fn complete(&self) -> Result<GrowthSubmission> {
        let measurements = convert(&self.canonical, self.system, false);
```

with:

```rust

    fn submission(&self) -> Result<GrowthSubmission> {
        let measurements = convert(&self.canonical, self.system.get(), false);
```

In `src/commands/growth_form.rs`, replace:

```rust
            system: self.system,
        })
```

with:

```rust
            system: self.system.get(),
        })
    }
}

impl FormModel for GrowthForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = GrowthSubmission;

    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if self.given.at.is_none() {
            route.push("at");
        }
        if self.given.system.is_none() {
            route.push("system");
        }
        if self.given.measurements == GrowthMeasurements::default() {
            route.push("weight");
        }
        if self.given.measurements.height.is_none() {
            route.push("height");
        }
        if self.given.measurements.head.is_none() {
            route.push("head");
        }
        route.into_iter().map(ViewId::new).collect()
    }

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<GrowthSubmission, String> {
        flow::in_words(self.submission())
```

In `src/commands/pump/form.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId, fields},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/pump/form.rs`, replace:

```rust
}
impl FormModel for PumpForm {
    type Output = PumpSubmission;
```

with:

```rust

    fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        questions::create_page(self, id.field, now)
    }

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        match id.field {
            "at" => self.at = Some(value.into_instant()?),
            "mode" => {
                let FormValue::Choice(value) = value else {
                    bail!("choose total or sides");
                };
                self.mode = Some(if value == "leftright" {
                    Mode::Sides
                } else {
                    Mode::Total
                });
            }
            "total" | "left" | "right" => self.accept_quantity(id.field, &value)?,
            "duration" => self.accept_duration(value)?,
            "custom_duration" => {
                self.custom_seconds = value
                    .into_optional_text()?
                    .map(|text| super::prompts::parse_duration(&text))
                    .transpose()?;
            }
            "notes" => self.notes = value.into_optional_text()?,
            _ => bail!("unknown pump field"),
        }
        Ok(())
    }

    fn submission(&self) -> Result<PumpSubmission> {
        if self.given.operation != PumpOperation::Cancel && self.at.is_none() {
            bail!("choose when this happened");
        }
        let (amounts, units) = self.volumes()?;
        Ok(PumpSubmission {
            operation: self.given.operation,
            at: self.at,
            amounts,
            units,
            duration: match self.duration {
                Duration::Value(value) => value,
                Duration::Custom => self.custom_seconds,
            },
            notes: self.notes.clone(),
        })
    }
}

impl FormModel for PumpForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = PumpSubmission;

```

In `src/commands/pump/form.rs`, replace:

```rust
        route.into_iter().map(fields::create_id).collect()
    }
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        questions::create_view(self, id.field, now)
    }
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        match id.field {
            "at" => self.at = Some(fields::instant(&value)?),
            "mode" => {
                let FormValue::Choice(value) = value else {
                    bail!("choose total or sides");
                };
                self.mode = Some(if value == "leftright" {
                    Mode::Sides
                } else {
                    Mode::Total
                });
            }
            "total" | "left" | "right" => self.accept_quantity(id.field, &value)?,
            "duration" => self.accept_duration(value)?,
            "custom_duration" => {
                self.custom_seconds = fields::optional_text(value)?
                    .map(|text| super::prompts::parse_duration(&text))
                    .transpose()?;
            }
            "notes" => self.notes = fields::optional_text(value)?,
            _ => bail!("unknown pump field"),
        }
        Ok(())
    }
    fn complete(&self) -> Result<PumpSubmission> {
        if self.given.operation != PumpOperation::Cancel && self.at.is_none() {
            bail!("choose when this happened");
        }
        let (amounts, units) = self.volumes()?;
        Ok(PumpSubmission {
            operation: self.given.operation,
            at: self.at,
            amounts,
            units,
            duration: match self.duration {
                Duration::Value(value) => value,
                Duration::Custom => self.custom_seconds,
            },
            notes: self.notes.clone(),
        })
```

with:

```rust
        route.into_iter().map(ViewId::new).collect()
    }

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<PumpSubmission, String> {
        flow::in_words(self.submission())
```

In `src/commands/pump/form/questions.rs`, replace:

```rust
use crate::prompt::flow::{View, fields, volume::VolumeState};
use anyhow::{Result, bail};

pub(super) fn create_view(form: &PumpForm, field: &str, now: f64) -> Result<View> {
    Ok(match field {
        "at" => fields::create_time(
```

with:

```rust
use crate::prompt::flow::Page;
use anyhow::{Result, bail};

pub(super) fn create_page(form: &PumpForm, field: &str, now: f64) -> Result<Page> {
    Ok(match field {
        "at" => Page::create_event_time(
```

In `src/commands/pump/form/questions.rs`, replace:

```rust
        "mode" => fields::create_choices(
```

with:

```rust
        "mode" => Page::create_named_choices(
```

In `src/commands/pump/form/questions.rs`, replace:

```rust
            View::create_volume(
                label,
                VolumeState::create_volume(
                    form.given.values.units.unwrap_or(form.defaults.units),
                    amount,
                    0.0,
                ),
            )
        }
        "duration" => fields::create_choices(
```

with:

```rust
            Page::create_amount(
                label,
                form.given.values.units.unwrap_or(form.defaults.units),
                amount,
                true,
            )
        }
        "duration" => Page::create_named_choices(
```

In `src/commands/pump/form/questions.rs`, replace:

```rust
        "custom_duration" => View::create_text("How many minutes?", "", false),
        "notes" => View::create_text("Anything to note?", "", false),
```

with:

```rust
        "custom_duration" => Page::create_text("How many minutes?", ""),
        "notes" => Page::create_text("Anything to note?", ""),
```

In `src/commands/sleep_form.rs`, replace:

```rust
        flow::{FormModel, FormValue, View, ViewId, fields, time::TimeState},
```

with:

```rust
        flow::{
            self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, Shared, ViewId,
            time::TimeState,
        },
```

In `src/commands/sleep_form.rs`, replace:

```rust
    start: Option<f64>,
```

with:

```rust
    /// What the end cannot come before.
    start: Shared<Option<f64>>,
```

In `src/commands/sleep_form.rs`, replace:

```rust
            start: given.start,
```

with:

```rust
            start: Shared::new(given.start),
```

In `src/commands/sleep_form.rs`, replace:

```rust
        let (Some(start), Some(end), Some(timer)) = (self.start, self.end, self.running.as_ref())
```

with:

```rust
        let (Some(start), Some(end), Some(timer)) =
            (self.start.get(), self.end, self.running.as_ref())
```

In `src/commands/sleep_form.rs`, replace:

```rust
    fn describe(&self, id: &ViewId, view: View, now: f64) -> View {
        if id.field == "overlap" {
            let start = self
                .running
                .as_ref()
                .and_then(SleepTimer::started_at)
                .expect("overlapping timer");
            return view.with_description(
                format!(
                    "That overlaps the sleep in progress, which started at {} and has run {}.",
                    format::clock(start, &self.calendar),
                    crate::domain::time::format_duration(now - start)
                ),
                Tone::Attention,
            );
        }
        if self.given.operation == SleepOperation::Stop
            && let Some(message) =
                output::sleep_start_context(self.running.as_ref(), now, &self.calendar)
        {
            return view.with_description(message, Tone::Muted);
        }
        view
    }
    fn accept_start(&mut self, value: &FormValue, now: f64) -> Result<()> {
        let start = fields::instant(value)?;
```

with:

```rust
    /// What is said above every question while a sleep is being stopped.
    fn with_context(&self, page: Page, now: f64) -> Page {
        let is_stopping = self.given.operation == SleepOperation::Stop;
        let (running, calendar) = (self.running.clone(), self.calendar.clone());
        let say = move |now| output::sleep_start_context(running.as_ref(), now, &calendar);
        if is_stopping && say(now).is_some() {
            page.with_live_notice(move |now| say(now).unwrap_or_default(), Tone::Muted)
        } else {
            page
        }
    }

    fn overlap_page(&self) -> Result<Page> {
        let start = self
            .running
            .as_ref()
            .and_then(SleepTimer::started_at)
            .ok_or_else(|| anyhow!("no sleep is running"))?;
        let started = format::clock(start, &self.calendar);
        let say = move |now: f64| {
            format!(
                "That overlaps the sleep in progress, which started at {started} and has run {}.",
                crate::domain::time::format_duration(now - start)
            )
        };
        let question = "Which one do you want to keep?";
        let page = Page::create_named_choices(question, &super::sleep::OVERLAP_CHOICES, 0);
        Ok(page
            .with_live_notice(say, Tone::Attention)
            .with_leaving_answer(FormValue::Choice("cancel".into())))
    }

    fn end_page(&self, now: f64) -> Page {
        let opening = Opening {
            at: self.end.unwrap_or(now),
            mode: Mode::Relative,
            not_before: None,
        };
        let time = TimeState::create_time(self.calendar.clone(), opening, now);
        let start = self.start.clone();
        Page::create_time("When did it end?", time.starting_after(move || start.get()))
    }

    fn accept_start(&mut self, start: f64, now: f64) -> Result<()> {
```

In `src/commands/sleep_form.rs`, replace:

```rust
        self.start = Some(start);
```

with:

```rust
        self.start.set(Some(start));
```

In `src/commands/sleep_form.rs`, replace:

```rust
}
impl FormModel for SleepForm {
    type Output = SleepSubmission;
    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if self.given.operation != SleepOperation::Cancel && self.given.start.is_none() {
            route.push("start");
        }
        if self.given.operation == SleepOperation::Manual {
            if self.given.end.is_none() && self.given.given_end.is_none() {
                route.push("end");
            }
            if self.overlaps() && self.given.overlap.is_none() {
                route.push("overlap");
            }
        }
        route.into_iter().map(fields::create_id).collect()
    }
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        let view = match id.field {
            "start" => fields::create_time(
                match self.given.operation {
```

with:

```rust

    fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        let page = match id.field {
            "start" => {
                let question = match self.given.operation {
```

In `src/commands/sleep_form.rs`, replace:

```rust
                },
                &self.calendar,
                self.start,
                now,
            ),
            "end" => View::create_time(
                "When did it end?",
                TimeState::create_time(
                    self.calendar.clone(),
                    Opening {
                        at: self.end.unwrap_or(now),
                        mode: Mode::Relative,
                        not_before: self.start,
                    },
                    now,
                ),
            ),
            "overlap" => fields::create_choices(
                "Which one do you want to keep?",
                &super::sleep::OVERLAP_CHOICES,
                0,
            ),
            _ => bail!("unknown sleep field"),
        };
        Ok(self.describe(id, view, now))
    }
    fn accept(&mut self, id: &ViewId, value: FormValue, now: f64) -> Result<()> {
        match id.field {
            "start" => self.accept_start(&value, now)?,
            "end" => {
                let end = fields::instant(&value)?;
                validate_interval(
                    &self.calendar,
                    self.start.ok_or_else(|| anyhow!("choose a start"))?,
```

with:

```rust
                };
                Page::create_event_time(question, &self.calendar, self.start.get(), now)
            }
            "end" => self.end_page(now),
            "overlap" => self.overlap_page()?,
            _ => bail!("unknown sleep field"),
        };
        Ok(self.with_context(page, now))
    }

    fn keep(&mut self, id: &ViewId, value: FormValue, now: f64) -> Result<()> {
        match id.field {
            "start" => self.accept_start(value.into_instant()?, now)?,
            "end" => {
                let end = value.into_instant()?;
                validate_interval(
                    &self.calendar,
                    self.start.get().ok_or_else(|| anyhow!("choose a start"))?,
```

In `src/commands/sleep_form.rs`, replace:

```rust
            "overlap" => {
                if matches!(&value,FormValue::Choice(value) if value == "cancel") {
                    return Err(prompt::Cancelled.into());
                }
                self.overlap = Some(fields::parse_choice(value)?);
            }
```

with:

```rust
            "overlap" => self.overlap = Some(value.into_choice_of()?),
```

In `src/commands/sleep_form.rs`, replace:

```rust
    fn complete(&self) -> Result<SleepSubmission> {
        if self.given.operation != SleepOperation::Cancel && self.start.is_none() {
```

with:

```rust

    fn submission(&self) -> Result<SleepSubmission> {
        if self.given.operation != SleepOperation::Cancel && self.start.get().is_none() {
```

In `src/commands/sleep_form.rs`, replace:

```rust
                self.start.expect("checked start"),
```

with:

```rust
                self.start.get().expect("checked start"),
```

In `src/commands/sleep_form.rs`, replace:

```rust
            start: self.start,
```

with:

```rust
            start: self.start.get(),
```

In `src/commands/sleep_form.rs`, replace:

```rust
            running: self.running.clone(),
        })
    }
```

with:

```rust
            running: self.running.clone(),
        })
    }
}

impl FormModel for SleepForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = SleepSubmission;

    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if self.given.operation != SleepOperation::Cancel && self.given.start.is_none() {
            route.push("start");
        }
        if self.given.operation == SleepOperation::Manual {
            if self.given.end.is_none() && self.given.given_end.is_none() {
                route.push("end");
            }
            if self.overlaps() && self.given.overlap.is_none() {
                route.push("overlap");
            }
        }
        route.into_iter().map(ViewId::new).collect()
    }

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(
        &mut self,
        view: &ViewId,
        answer: Answer,
        context: &FormContext,
    ) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value, context.now))
    }

    fn output(&self, _: &FormContext) -> Result<SleepSubmission, String> {
        flow::in_words(self.submission())
    }
```

- [ ] **Step 6: Move the forms that change something**

In `src/commands/delete_form.rs`, replace:

```rust
    prompt::{
        self,
        flow::{FormModel, FormValue, View, ViewId, fields, listing::ListingControl},
    },
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/delete_form.rs`, replace:

```rust
}
impl FormModel for DeleteForm {
    type Output = DeleteSubmission;
```

with:

```rust

    fn page(&self, id: &ViewId) -> Result<Page> {
        Ok(match id.field {
            "entry" => Page::create_listing(
                "Delete which entry?",
                self.columns,
                self.rows.clone(),
                self.selected.as_deref(),
            ),
            "confirm" => Page::create_named_choices(
                "This cannot be undone. Delete it?",
                &[("no", "No"), ("yes", "Yes")],
                0,
            )
            .with_notice(
                format!("About to delete {}.", self.target()?.description),
                Tone::Attention,
            )
            .with_leaving_answer(FormValue::Choice("no".into())),
            _ => bail!("unknown deletion field"),
        })
    }

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        match (id.field, value) {
            ("entry", FormValue::Picked(token)) => {
                if self.selected.as_ref() != Some(&token) {
                    self.confirmed = None;
                }
                self.selected = Some(token);
                self.target()?;
            }
            ("confirm", FormValue::Choice(answer)) if answer == "yes" => {
                self.confirmed = self.selected.clone();
            }
            _ => bail!("choose an entry or confirm it"),
        }
        Ok(())
    }

    fn submission(&self) -> Result<DeleteSubmission> {
        if !self.yes && (self.selected.is_none() || self.confirmed != self.selected) {
            bail!("confirm the selected entry with --yes");
        }
        self.target().cloned()
    }
}

impl FormModel for DeleteForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = DeleteSubmission;

```

In `src/commands/delete_form.rs`, replace:

```rust
            route.push(fields::create_id("entry"));
```

with:

```rust
            route.push(ViewId::new("entry"));
```

In `src/commands/delete_form.rs`, replace:

```rust
    fn create_view(&self, id: &ViewId, _: f64) -> Result<View> {
        Ok(match id.field {
            "entry" => View::create_listing(ListingControl::create_listing(
                "Delete which entry?",
                self.columns,
                self.rows.clone(),
                self.selected.as_deref(),
            )),
            "confirm" => fields::create_choices(
                "This cannot be undone. Delete it?",
                &[("no", "No"), ("yes", "Yes")],
                0,
            )
            .with_description(
                format!("About to delete {}.", self.target()?.description),
                Tone::Attention,
            ),
            _ => bail!("unknown deletion field"),
        })
    }
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        match (id.field, value) {
            ("entry", FormValue::Picked(token)) => {
                if self.selected.as_ref() != Some(&token) {
                    self.confirmed = None;
                }
                self.selected = Some(token);
                self.target()?;
            }
            ("confirm", FormValue::Choice(answer)) => {
                if answer != "yes" {
                    return Err(prompt::Cancelled.into());
                }
                self.confirmed = self.selected.clone();
            }
            _ => bail!("choose an entry or confirm it"),
        }
        Ok(())
    }
    fn complete(&self) -> Result<DeleteSubmission> {
        if !self.yes && (self.selected.is_none() || self.confirmed != self.selected) {
            bail!("confirm the selected entry with --yes");
        }
        self.target().cloned()
```

with:

```rust

    fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<DeleteSubmission, String> {
        flow::in_words(self.submission())
```

In `src/commands/edit/retained.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId, fields, listing::ListingControl},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/edit/retained.rs`, replace:

```rust
            draft.started = started;
```

with:

```rust
            draft.started.set(started);
```

In `src/commands/edit/retained.rs`, replace:

```rust
}
impl FormModel for EditForm {
    type Output = EditSubmission;
    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if !self.fixed {
            route.push(fields::create_id("entry"));
        }
        if self.explicit.is_empty() {
            route.push(self.create_id("fields"));
            if let Ok(draft) = self.current()
                && draft.field.is_some()
            {
                route.push(self.create_id("field"));
                if draft.nested {
                    if draft.field == Some("foods") {
                        route.extend(draft.food_route());
                    } else {
                        route.push(self.create_id("input"));
                    }
                }
            }
        }
        route
    }
    fn create_view(&self, id: &ViewId, now: f64) -> Result<View> {
        match id.field {
            "entry" => Ok(View::create_listing(ListingControl::create_listing(
```

with:

```rust

    fn page(&self, id: &ViewId, now: f64) -> Result<Page> {
        match id.field {
            "entry" => Ok(Page::create_listing(
```

In `src/commands/edit/retained.rs`, replace:

```rust
            ))),
```

with:

```rust
            )),
```

In `src/commands/edit/retained.rs`, replace:

```rust
            "foods" | "food-name" => self.current()?.food_view(id, now),
```

with:

```rust
            "foods" | "food-name" => self.current()?.food_page(id, now),
```

In `src/commands/edit/retained.rs`, replace:

```rust
    fn accept(&mut self, id: &ViewId, value: FormValue, now: f64) -> Result<()> {
```

with:

```rust

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
```

In `src/commands/edit/retained.rs`, replace:

```rust
            draft.accept_food(id, value, now)
        } else {
            draft.accept(id.field, value, &self.calendar, now)
        }
    }
    fn forward(&self, id: &ViewId) -> Option<ViewId> {
        if id.field == "entry" {
            return self.explicit.is_empty().then(|| self.create_id("fields"));
        }
        let draft = self.current().ok()?;
        match id.field {
            "fields" => draft.field.map(|_| self.create_id("field")),
            "field" if draft.nested && draft.field == Some("foods") => {
                draft.food_route().into_iter().next()
            }
            "field" if draft.nested => Some(self.create_id("input")),
            "foods" | "food-name" if draft.nested => draft.food_forward(id),
            "foods" | "food-name" | "field" | "input" => Some(self.create_id("fields")),
            _ => None,
        }
    }
    fn complete(&self) -> Result<EditSubmission> {
```

with:

```rust
            draft.accept_food(id, value)
        } else {
            draft.accept(id.field, value)
        }
    }

    fn submission(&self) -> Result<EditSubmission> {
```

In `src/commands/edit/retained.rs`, replace:

```rust
        })
    }
}
```

with:

```rust
        })
    }
}

impl FormModel for EditForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = EditSubmission;

    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if !self.fixed {
            route.push(ViewId::new("entry"));
        }
        if self.explicit.is_empty() {
            route.push(self.create_id("fields"));
            if let Ok(draft) = self.current()
                && draft.field.is_some()
            {
                route.push(self.create_id("field"));
                if draft.nested {
                    if draft.field == Some("foods") {
                        route.extend(draft.food_route());
                    } else {
                        route.push(self.create_id("input"));
                    }
                }
            }
        }
        route
    }

    fn create_control(&self, view: &ViewId, context: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view, context.now))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn view_after(&self, id: &ViewId) -> Option<ViewId> {
        if id.field == "entry" {
            return self.explicit.is_empty().then(|| self.create_id("fields"));
        }
        let draft = self.current().ok()?;
        match id.field {
            "fields" => draft.field.map(|_| self.create_id("field")),
            "field" if draft.nested && draft.field == Some("foods") => {
                draft.food_route().into_iter().next()
            }
            "field" if draft.nested => Some(self.create_id("input")),
            "foods" | "food-name" if draft.nested => draft.food_forward(id),
            "foods" | "food-name" | "field" | "input" => Some(self.create_id("fields")),
            _ => None,
        }
    }

    fn output(&self, _: &FormContext) -> Result<EditSubmission, String> {
        flow::in_words(self.submission())
    }
}
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
    prompt::flow::{FormValue, View},
```

with:

```rust
    prompt::flow::{FormValue, Page, Shared},
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
    pub started: f64,
```

with:

```rust
    /// What its end cannot come before.
    pub started: Shared<f64>,
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
    pub const fn create_draft(target: EditTarget) -> Self {
        Self {
            started: target.started,
```

with:

```rust
    pub fn create_draft(target: EditTarget) -> Self {
        Self {
            started: Shared::new(target.started),
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
    pub fn menu(&self, calendar: &Calendar) -> View {
```

with:

```rust
    pub fn menu(&self, calendar: &Calendar) -> Page {
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
            self.started,
```

with:

```rust
            self.started.get(),
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
        View::create_choices("Fields to change", choices, 0)
    }
    pub fn accept(
        &mut self,
        view: &str,
        value: FormValue,
        calendar: &Calendar,
        _now: f64,
    ) -> Result<()> {
```

with:

```rust
        let last = |(_, answer): &(String, FormValue)| matches!(answer, FormValue::Choice(field) if Some(field.as_str()) == self.field);
        let default = choices.iter().position(last).unwrap_or_default();
        Page::create_choices("Fields to change", choices, default)
    }
    pub fn accept(&mut self, view: &str, value: FormValue) -> Result<()> {
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
            return self.record_time(field, at, calendar);
```

with:

```rust
            return self.record_time(field, at);
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
        self.record(field, &crate::prompt::flow::fields::text(value)?)
```

with:

```rust
        self.record(field, &value.into_text()?)
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
        let selected = crate::prompt::flow::fields::choice(value)?;
```

with:

```rust
        let selected = value.into_choice()?;
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
        let answer = crate::prompt::flow::fields::choice(value)?;
```

with:

```rust
        let answer = value.into_choice()?;
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
    fn record_time(&mut self, field: &str, at: f64, _calendar: &Calendar) -> Result<()> {
        if field == "duration" {
            if at <= self.started {
```

with:

```rust
    fn record_time(&mut self, field: &str, at: f64) -> Result<()> {
        if field == "duration" {
            if at <= self.started.get() {
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
                self.started,
```

with:

```rust
                self.started.get(),
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
            self.started = at;
```

with:

```rust
            self.started.set(at);
```

In `src/commands/edit/retained/entry.rs`, replace:

```rust
        (self.started.to_bits() != self.target.started.to_bits()).then_some(self.started)
    }
    pub fn validate(&self) -> Result<()> {
        if self.stopped.is_some_and(|stop| stop <= self.started) {
```

with:

```rust
        let started = self.started.get();
        (started.to_bits() != self.target.started.to_bits()).then_some(started)
    }
    pub fn validate(&self) -> Result<()> {
        if self.stopped.is_some_and(|stop| stop <= self.started.get()) {
```

In `src/commands/edit/retained/foods.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId},
```

with:

```rust
    prompt::flow::{FormModel, FormValue, Page, ViewId},
```

In `src/commands/edit/retained/foods.rs`, replace:

```rust
    pub(super) fn food_view(&self, id: &ViewId, now: f64) -> Result<View> {
```

with:

```rust
    pub(super) fn food_page(&self, id: &ViewId, now: f64) -> Result<Page> {
```

In `src/commands/edit/retained/foods.rs`, replace:

```rust
            .create_view(&unscoped(id), now)
    }
    pub(super) fn accept_food(&mut self, id: &ViewId, value: FormValue, now: f64) -> Result<()> {
        let foods = self.foods.as_mut().ok_or_else(|| anyhow!("choose foods"))?;
        let id = unscoped(id);
        foods.accept(&id, value, now)?;
        if foods.forward(&id).is_none() {
            let value = foods.complete()?.join(", ");
```

with:

```rust
            .page(&unscoped(id), now)
    }
    pub(super) fn accept_food(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        let foods = self.foods.as_mut().ok_or_else(|| anyhow!("choose foods"))?;
        let id = unscoped(id);
        foods.keep(&id, value)?;
        if foods.view_after(&id).is_none() {
            let value = foods.submission()?.join(", ");
```

In `src/commands/edit/retained/foods.rs`, replace:

```rust
            .forward(&unscoped(id))
```

with:

```rust
            .view_after(&unscoped(id))
```

In `src/commands/edit/retained/questions.rs`, replace:

```rust
        flow::{FormValue, View, time::TimeState, volume::VolumeState},
```

with:

```rust
        flow::{FormValue, Page, time::TimeState},
```

In `src/commands/edit/retained/questions.rs`, replace:

```rust
    pub fn question(&self, calendar: &Calendar, now: f64) -> Result<View> {
```

with:

```rust
    pub fn question(&self, calendar: &Calendar, now: f64) -> Result<Page> {
```

In `src/commands/edit/retained/questions.rs`, replace:

```rust
            let at = if field == "duration" {
                self.stopped
                    .unwrap_or_else(|| form::stop_of(shown.as_ref(), self.started))
            } else {
                self.started
            };
            return Ok(View::create_time(
                form::label_for(shown.as_ref(), field),
                TimeState::create_time(
                    calendar.clone(),
                    Opening {
                        at,
                        mode: Mode::Absolute,
                        not_before: (field == "duration").then_some(self.started),
                    },
                    now,
                ),
            ));
```

with:

```rust
            return Ok(self.time_page(field, shown.as_ref(), calendar, now));
```

In `src/commands/edit/retained/questions.rs`, replace:

```rust
            return Ok(View::create_volume(
                "How much?",
                VolumeState::create_volume(bottle.units, Some(bottle.amount), 1.0),
```

with:

```rust
            return Ok(Page::create_amount(
                "How much?",
                bottle.units,
                Some(bottle.amount),
                false,
```

In `src/commands/edit/retained/questions.rs`, replace:

```rust
            return Ok(View::create_choices("Duration", choices, 0));
```

with:

```rust
            return Ok(Page::create_choices("Duration", choices, 0));
```

In `src/commands/edit/retained/questions.rs`, replace:

```rust
        Ok(View::create_choices(
```

with:

```rust
        Ok(Page::create_choices(
```

In `src/commands/edit/retained/questions.rs`, replace:

```rust
    pub fn input(&self) -> Result<View> {
```

with:

```rust
    fn time_page(&self, field: &str, shown: Option<&Draft>, calendar: &Calendar, now: f64) -> Page {
        let is_stop = field == "duration";
        let started = self.started.get();
        let at = if is_stop {
            self.stopped
                .unwrap_or_else(|| form::stop_of(shown, started))
        } else {
            started
        };
        let opening = Opening {
            at,
            mode: Mode::Absolute,
            not_before: None,
        };
        let mut time = TimeState::create_time(calendar.clone(), opening, now);
        if is_stop {
            let started = self.started.clone();
            time = time.starting_after(move || Some(started.get()));
        }
        Page::create_time(form::label_for(shown, field), time)
    }
    pub fn input(&self) -> Result<Page> {
```

In `src/commands/edit/retained/questions.rs`, replace:

```rust
            return Ok(View::create_volume(
                field,
                VolumeState::create_volume(pump.units, amount, 0.0),
            ));
        }
        Ok(View::create_text(
            "New value?",
            &raw_value(shown.as_ref(), field),
            false,
```

with:

```rust
            return Ok(Page::create_amount(field, pump.units, amount, true));
        }
        Ok(Page::create_text(
            "New value?",
            &raw_value(shown.as_ref(), field),
```

In `src/commands/utility_form.rs`, replace:

```rust
use crate::prompt::flow::{FormModel, FormValue, View, ViewId, fields};
use anyhow::{Result, bail};
```

with:

```rust
use crate::prompt::flow::{
    self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId,
};
use anyhow::{Result, anyhow, bail};
```

In `src/commands/utility_form.rs`, replace:

```rust
}
impl FormModel for FoodForm {
    type Output = String;
    fn route(&self) -> Vec<ViewId> {
        if self.given {
            Vec::new()
        } else {
            vec![fields::create_id("name")]
        }
    }
    fn create_view(&self, _: &ViewId, _: f64) -> Result<View> {
        Ok(View::create_text(
            "What is it called?",
            self.name.as_deref().unwrap_or_default(),
            false,
        ))
    }
    fn accept(&mut self, _: &ViewId, value: FormValue, _: f64) -> Result<()> {
        self.name = Some(fields::text(value)?);
        self.complete().map(|_| ())
    }
    fn complete(&self) -> Result<String> {
```

with:

```rust

    fn keep(&mut self, value: FormValue) -> Result<()> {
        self.name = Some(value.into_text()?);
        self.submission().map(|_| ())
    }

    fn submission(&self) -> Result<String> {
```

In `src/commands/utility_form.rs`, replace:

```rust

/// A command with no questions still passes through consuming execution.
```

with:

```rust

impl FormModel for FoodForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = String;

    fn route(&self) -> Vec<ViewId> {
        if self.given {
            Vec::new()
        } else {
            vec![ViewId::new("name")]
        }
    }

    fn create_control(&self, _: &ViewId, _: &FormContext) -> BoxedControl {
        let name = self.name.as_deref().unwrap_or_default();
        Box::new(Page::create_text("What is it called?", name))
    }

    fn accept(&mut self, _: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(value))
    }

    fn output(&self, _: &FormContext) -> Result<String, String> {
        flow::in_words(self.submission())
    }
}

/// A command with no questions still passes through consuming execution.
```

In `src/commands/utility_form.rs`, replace:

```rust
    type Output = ();
```

with:

```rust
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = ();

```

In `src/commands/utility_form.rs`, replace:

```rust
    fn create_view(&self, _: &ViewId, _: f64) -> Result<View> {
        bail!("no questions")
    }
    fn accept(&mut self, _: &ViewId, _: FormValue, _: f64) -> Result<()> {
        bail!("no questions")
    }
    fn complete(&self) -> Result<()> {
```

with:

```rust

    fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
        flow::to_control(self, view, Err(anyhow!("no questions")))
    }

    fn accept(&mut self, _: &ViewId, _: Answer, _: &FormContext) -> Result<(), String> {
        Err("no questions".into())
    }

    fn output(&self, _: &FormContext) -> Result<(), String> {
```

In `src/commands/utility_form/child.rs`, replace:

```rust
use crate::prompt::flow::{FormModel, FormValue, View, ViewId, fields};
```

with:

```rust
use crate::prompt::flow::{
    self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId,
};
```

In `src/commands/utility_form/child.rs`, replace:

```rust
}
impl FormModel for ChildForm {
    type Output = ChildSubmission;
    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if !self.given {
            route.push(fields::create_id("child"));
        }
        if self.ask_remember {
            route.push(fields::create_id("remember"));
        }
        route
    }
    fn create_view(&self, id: &ViewId, _: f64) -> Result<View> {
        Ok(if id.field == "remember" {
            fields::create_choices("Remember this child?", &[("yes", "Yes"), ("no", "No")], 0)
        } else {
            View::create_choices(
```

with:

```rust

    fn page(&self, id: &ViewId) -> Page {
        if id.field == "remember" {
            Page::create_named_choices("Remember this child?", &[("yes", "Yes"), ("no", "No")], 0)
        } else {
            Page::create_choices(
```

In `src/commands/utility_form/child.rs`, replace:

```rust
        })
    }
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        let choice = fields::choice(value)?;
```

with:

```rust
        }
    }

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        let choice = value.into_choice()?;
```

In `src/commands/utility_form/child.rs`, replace:

```rust
    fn complete(&self) -> Result<ChildSubmission> {
```

with:

```rust

    fn submission(&self) -> Result<ChildSubmission> {
```

In `src/commands/utility_form/child.rs`, replace:

```rust
            remember: self.remember,
        })
    }
}
```

with:

```rust
            remember: self.remember,
        })
    }
}

impl FormModel for ChildForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = ChildSubmission;

    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if !self.given {
            route.push(ViewId::new("child"));
        }
        if self.ask_remember {
            route.push(ViewId::new("remember"));
        }
        route
    }

    fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
        Box::new(self.page(view))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<ChildSubmission, String> {
        flow::in_words(self.submission())
    }
}
```

In `src/commands/utility_form/login.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId, fields},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/utility_form/login.rs`, replace:

```rust
}
impl FormModel for LoginForm {
    type Output = LoginSubmission;
    fn route(&self) -> Vec<ViewId> {
        [
            ("email", &self.given.email),
            ("password", &self.given.password),
            ("timezone", &self.given.timezone),
        ]
        .into_iter()
        .filter(|(_, value)| value.is_none())
        .map(|(field, _)| fields::create_id(field))
        .collect()
    }
    fn create_view(&self, id: &ViewId, _: f64) -> Result<View> {
        let (label, value, secret) = match id.field {
            "email" => (
                "Account email?",
                self.draft.email.as_deref().unwrap_or_default(),
                false,
            ),
            "password" => (
                "Password?",
                self.draft.password.as_deref().unwrap_or_default(),
                true,
            ),
            "timezone" => (
                "Which timezone does the family keep? (e.g. America/New_York)",
                self.draft.timezone.as_deref().unwrap_or("UTC"),
                false,
            ),
            _ => bail!("unknown sign-in field"),
        };
        Ok(View::create_text(label, value, secret))
    }
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        let text = fields::text(value)?;
```

with:

```rust

    fn page(&self, id: &ViewId) -> Result<Page> {
        let known = |value: &Option<String>| value.clone().unwrap_or_default();
        Ok(match id.field {
            "email" => Page::create_text("Account email?", &known(&self.draft.email)),
            "password" => Page::create_secret("Password?", &known(&self.draft.password)),
            "timezone" => Page::create_text(
                "Which timezone does the family keep? (e.g. America/New_York)",
                self.draft.timezone.as_deref().unwrap_or("UTC"),
            ),
            _ => bail!("unknown sign-in field"),
        })
    }

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        let text = value.into_text()?;
```

In `src/commands/utility_form/login.rs`, replace:

```rust
    fn complete(&self) -> Result<LoginSubmission> {
```

with:

```rust

    fn submission(&self) -> Result<LoginSubmission> {
```

In `src/commands/utility_form/login.rs`, replace:

```rust
        })
    }
}
```

with:

```rust
        })
    }
}

impl FormModel for LoginForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = LoginSubmission;

    fn route(&self) -> Vec<ViewId> {
        [
            ("email", &self.given.email),
            ("password", &self.given.password),
            ("timezone", &self.given.timezone),
        ]
        .into_iter()
        .filter(|(_, value)| value.is_none())
        .map(|(field, _)| ViewId::new(field))
        .collect()
    }

    fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<LoginSubmission, String> {
        flow::in_words(self.submission())
    }
}
```

In `src/commands/utility_form/settings.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId, fields},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/commands/utility_form/settings.rs`, replace:

```rust
}
impl FormModel for SettingsForm {
    type Output = SettingsSubmission;
    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if self.given_key.is_none() {
            route.push(fields::create_id("key"));
        }
        if self.given_value.is_none()
            && let Some(key) = &self.key
        {
            route.push(ViewId {
                field: "value",
                owner: Some(key.clone()),
            });
        }
        route
    }
    fn create_view(&self, id: &ViewId, _: f64) -> Result<View> {
        if id.field == "key" {
            return Ok(View::create_choices(
```

with:

```rust

    fn page(&self, id: &ViewId) -> Result<Page> {
        if id.field == "key" {
            return Ok(Page::create_choices(
```

In `src/commands/utility_form/settings.rs`, replace:

```rust
            View::create_text(label, &value, false)
        } else {
            View::create_choices(
```

with:

```rust
            Page::create_text(label, &value)
        } else {
            Page::create_choices(
```

In `src/commands/utility_form/settings.rs`, replace:

```rust
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        if id.field == "key" {
            let key = fields::choice(value)?;
```

with:

```rust

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        if id.field == "key" {
            let key = value.into_choice()?;
```

In `src/commands/utility_form/settings.rs`, replace:

```rust
    fn complete(&self) -> Result<SettingsSubmission> {
```

with:

```rust

    fn submission(&self) -> Result<SettingsSubmission> {
```

In `src/commands/utility_form/settings.rs`, replace:

```rust
        Ok(SettingsSubmission { key, value })
    }
}
```

with:

```rust
        Ok(SettingsSubmission { key, value })
    }
}

impl FormModel for SettingsForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = SettingsSubmission;

    fn route(&self) -> Vec<ViewId> {
        let mut route = Vec::new();
        if self.given_key.is_none() {
            route.push(ViewId::new("key"));
        }
        if self.given_value.is_none()
            && let Some(key) = &self.key
        {
            route.push(ViewId {
                field: "value",
                owner: Some(key.clone()),
            });
        }
        route
    }

    fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
        flow::to_control(self, view, self.page(view))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<SettingsSubmission, String> {
        flow::in_words(self.submission())
    }
}
```

In `src/setup/form.rs`, replace:

```rust
    prompt::flow::{FormModel, FormValue, View, ViewId, fields},
```

with:

```rust
    prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `src/setup/form.rs`, replace:

```rust
}
impl FormModel for SetupForm {
    type Output = Config;
    fn route(&self) -> Vec<ViewId> {
        self.fields
            .iter()
            .map(|field| fields::create_id(field))
            .collect()
    }
    fn create_view(&self, id: &ViewId, _: f64) -> Result<View> {
        if id.field == "day_mode" {
            return Ok(fields::create_choices(
```

with:

```rust

    fn page(&self, id: &ViewId) -> Page {
        if id.field == "day_mode" {
            return Page::create_named_choices(
```

In `src/setup/form.rs`, replace:

```rust
            ));
```

with:

```rust
            );
```

In `src/setup/form.rs`, replace:

```rust
        Ok(View::create_choices(
```

with:

```rust
        Page::create_choices(
```

In `src/setup/form.rs`, replace:

```rust
        ))
    }
    fn accept(&mut self, id: &ViewId, value: FormValue, _: f64) -> Result<()> {
        self.draft.set(id.field, &fields::choice(value)?)
    }
    fn complete(&self) -> Result<Config> {
```

with:

```rust
        )
    }

    fn keep(&mut self, id: &ViewId, value: FormValue) -> Result<()> {
        self.draft.set(id.field, &value.into_choice()?)
    }

    fn submission(&self) -> Result<Config> {
```

In `src/setup/form.rs`, replace:

```rust
        Ok(self.draft.clone())
    }
}
```

with:

```rust
        Ok(self.draft.clone())
    }
}

impl FormModel for SetupForm {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = Config;

    fn route(&self) -> Vec<ViewId> {
        self.fields.iter().map(|field| ViewId::new(field)).collect()
    }

    fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
        Box::new(self.page(view))
    }

    fn accept(&mut self, view: &ViewId, answer: Answer, _: &FormContext) -> Result<(), String> {
        flow::keep(answer, |value| self.keep(view, value))
    }

    fn output(&self, _: &FormContext) -> Result<Config, String> {
        flow::in_words(self.submission())
    }
}
```

- [ ] **Step 7: Show them in the shell**

In `src/commands/prepared/forms.rs`, replace:

```rust
        flow::{FormEvent, FormModel, FormState},
        host::Input,
    },
    theme::{Theme, painted_to_lines},
```

with:

```rust
        flow::{self, FormModel, FormOutcome, FormState, Questions},
        host::Input,
    },
    theme::Theme,
```

In `src/commands/prepared/forms.rs`, replace:

```rust
    fn apply(&mut self, input: &Input, now: f64) -> FormEvent;
```

with:

```rust
    fn apply(&mut self, input: &Input, now: f64) -> FormOutcome<()>;
```

In `src/commands/prepared/forms.rs`, replace:

```rust
    pub size: Size,
```

with:

```rust
    pub output: Option<Model::Output>,
```

In `src/commands/prepared/forms.rs`, replace:

```rust
    Model: FormModel,
    Execute: FnOnce(Model::Output) -> Execution,
{
    fn apply(&mut self, input: &Input, now: f64) -> FormEvent {
        let size = (self.size.width, self.size.height);
        self.form.apply(input.clone(), now, size)
```

with:

```rust
    Model: Questions,
    Execute: FnOnce(Model::Output) -> Execution,
{
    fn apply(&mut self, input: &Input, now: f64) -> FormOutcome<()> {
        match flow::apply(&mut self.form, input, now) {
            FormOutcome::Completed(output) => {
                self.output = Some(output);
                FormOutcome::Completed(())
            }
            FormOutcome::Moved => FormOutcome::Moved,
            FormOutcome::Suspended => FormOutcome::Suspended,
            FormOutcome::WentHome => FormOutcome::WentHome,
            FormOutcome::Cancelled => FormOutcome::Cancelled,
            FormOutcome::Ignored => FormOutcome::Ignored,
            _ => FormOutcome::Consumed,
        }
```

In `src/commands/prepared/forms.rs`, replace:

```rust
        self.size = size;
        painted_to_lines(&self.form.render(now, (size.width, size.height), theme))
```

with:

```rust
        flow::draw(&mut self.form, now, size, theme)
```

In `src/commands/prepared/forms.rs`, replace:

```rust
        self.form.complete().ok().map(self.execute)
```

with:

```rust
        self.output.map(self.execute)
```

In `src/commands/prepared/mod.rs`, replace:

```rust
use crate::prompt::flow::{FormModel, FormState};
use anyhow::Result;
use ratatui::layout::Size;
```

with:

```rust
use crate::prompt::flow::{self, Questions};
use anyhow::Result;
```

In `src/commands/prepared/mod.rs`, replace:

```rust
        Model: FormModel + Send + 'static,
```

with:

```rust
        Model: Questions + Send + 'static,
```

In `src/commands/prepared/mod.rs`, replace:

```rust
            return Ok(Self(Start::Work(execute(model.complete()?))));
        }
        let form = FormState::create_form(model, now)?;
        Ok(Self(Start::Form(Box::new(move || {
            Box::new(FormWithWork {
                form,
                size: Size::new(80, 24),
```

with:

```rust
            let output = flow::answer_of(&model, now)?;
            return Ok(Self(Start::Work(execute(output))));
        }
        Ok(Self(Start::Form(Box::new(move || {
            Box::new(FormWithWork {
                form: flow::open(model, now),
                output: None,
```

In `src/tui/forms.rs`, replace:

```rust
    prompt::{flow::FormEvent, host::Input},
    theme::Theme,
};
use crossterm::event::{KeyCode, KeyEventKind};
use ratatui::{layout::Size, text::Line};
```

with:

```rust
    prompt::{flow::FormOutcome, host::Input},
    theme::Theme,
};
use ratatui::{layout::Size, text::Line};

use super::job::asks_for_home;
```

In `src/tui/forms.rs`, replace:

```rust
    pub fn apply(&mut self, input: &Input, now: f64) -> FormEvent {
        if self.phase == Phase::Executing {
            self.home |= matches!(input, Input::Key(key) if key.kind == KeyEventKind::Press && key.code == KeyCode::Esc);
            return FormEvent::Stay;
```

with:

```rust
    pub fn apply(&mut self, input: &Input, now: f64) -> FormOutcome<()> {
        if self.phase == Phase::Executing {
            self.home |= asks_for_home(input);
            return FormOutcome::Consumed;
```

In `src/tui/forms.rs`, replace:

```rust
            return FormEvent::Stay;
        };
        let event = form.apply(input, now);
        match event {
            FormEvent::Suspend => self.phase = Phase::Suspended,
            FormEvent::Home => self.discard(true),
            FormEvent::Cancel => self.discard(false),
            FormEvent::Ready => {
```

with:

```rust
            return FormOutcome::Ignored;
        };
        let outcome = form.apply(input, now);
        match outcome {
            FormOutcome::Suspended => self.phase = Phase::Suspended,
            FormOutcome::WentHome => self.discard(true),
            FormOutcome::Cancelled => self.discard(false),
            FormOutcome::Completed(()) => {
```

In `src/tui/forms.rs`, replace:

```rust
            FormEvent::Stay => {}
        }
        event
```

with:

```rust
            _ => {}
        }
        outcome
```

In `src/tui/job.rs`, replace:

```rust
use avandar_tui_kit::tasks::{AsyncTask, InputQueue, TaskStatus};
use crossterm::event::{KeyCode, KeyEventKind};
```

with:

```rust
use avandar_tui_kit::{
    tasks::{AsyncTask, InputQueue, TaskStatus},
    widgets::command::is_press,
};
use crossterm::event::KeyCode;
```

In `src/tui/job.rs`, replace:

```rust
/// Whether this is the key that leads Home.
fn asks_for_home(input: &Input) -> bool {
    matches!(input, Input::Key(key) if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release)
```

with:

```rust
/// Whether an input is Esc alone, pressed and not held.
pub(super) fn asks_for_home(input: &Input) -> bool {
    matches!(input, Input::Key(key) if key.code == KeyCode::Esc && key.modifiers.is_empty() && is_press(key))
```

In `src/tui/job.rs`, replace:

```rust
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    use crossterm::event::{KeyEvent, KeyModifiers};
```

In `src/tui/job.rs`, replace:

```rust
    use crate::prompt::flow::{FormModel, FormValue, View, ViewId, listing::ListingControl};
```

with:

```rust
    use crate::prompt::flow::{self, Answer, BoxedControl, FormContext, FormModel, Page, ViewId};
```

In `src/tui/job.rs`, replace:

```rust
    impl FormModel for FoodForm {
```

with:

```rust
    impl FormModel for FoodForm {
        type View = ViewId;
        type Value = Answer;
        type Context = FormContext;
```

In `src/tui/job.rs`, replace:

```rust
        fn create_view(&self, _: &ViewId, _: f64) -> Result<View> {
            let listing = ListingControl::create_listing("Foods", COLUMNS, foods(), None);
            Ok(View::create_listing(listing))
        }

        fn accept(&mut self, _: &ViewId, _: FormValue, _: f64) -> Result<()> {
```

with:

```rust
        fn create_control(&self, view: &ViewId, _: &FormContext) -> BoxedControl {
            let page = Page::create_listing("Foods", COLUMNS, foods(), None);
            flow::to_control(self, view, Ok(page))
        }

        fn accept(&mut self, _: &ViewId, _: Answer, _: &FormContext) -> Result<(), String> {
```

In `src/tui/job.rs`, replace:

```rust
        fn complete(&self) -> Result<()> {
```

with:

```rust
        fn output(&self, _: &FormContext) -> Result<(), String> {
```

In `tests/form_entries.rs`, replace:

```rust
            ViewId, listing::ListingControl,
```

with:

```rust
            ViewId,
```

In `tests/form_entries.rs`, replace:

```rust
    let listing = ListingControl::create_listing("Entries", COLUMNS, rows, None);
    let mut page = Page::create_listing(listing);
    let size = Size::new(80, 10);
    page.record_size(size);
    let press = |page: &mut Page, code: KeyCode| {
        let _ = page.handle_key(&code.into(), &NOW);
```

with:

```rust
    let mut page = Page::create_listing("Entries", COLUMNS, rows, None);
    let size = Size::new(80, 10);
    let press = |page: &mut Page, code: KeyCode| {
        let _ = page.handle_key(&code.into(), &NOW);
        page.record_size(size);
```

- [ ] **Step 8: Run the tests**

Run: `cargo test --tests`

Expected: PASS, 1,456 tests.

- [ ] **Step 9: Commit**

```sh
git add src tests
git commit -m "refactor: run every form on the toolkit's engine"
```

### Task 5: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/decisions.md`, `docs/nomenclature.md`,
  `docs/tui.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
| `tui/job.rs` | one command running inside the shell, and everything it has said. The panel window is pure, and so is the input queue, which is `avandar-tui-kit`'s. |
```

with:

```markdown
| `tui/job.rs` | one command running inside the shell, and everything it has said. What needs the network runs as a task; its form is filled in on the thread that draws. The panel window is pure, and so is the input queue, which is `avandar-tui-kit`'s. |
| `tui/forms.rs` | a command's form from its first question to the end of its work, also while the menu is over it. |
```

In `docs/architecture.md`, replace:

```markdown
`prompt/flow` holds form answers separately from the view currently being
edited. Views reuse the selection, the field and the dials. Their
Back and Home outcomes are separate from validation and acceptance. Retained
time controls store resolved instants, and volume controls store an unrounded
quantity: moving between views, switching clock modes or changing display units
cannot change an already accepted value. The standalone form runner owns only
input transport and terminal restoration; form decisions take an explicit clock.
```

with:

```markdown
`prompt/flow` holds the forms. What a form is, where Back goes and what it keeps
is the `FormState` of `avandar-tui-kit`; each command has a model with its
questions, what their answers mean and what they add up to. A question is a
`Page`: a menu, a field, a dial or the list of entries, with a few words above it
and its keys below. An answer that is refused stays on its page with the reason,
until a key does something. A question that cannot be made says why, and only Back
leaves it.

A page cannot see the answers of the others. Where one depends on another while
both are open, as the end of a sleep on its start or a weight on the units chosen
before it, the two share a cell (`flow/shared.rs`). Retained
time controls store resolved instants, and volume controls store an unrounded
quantity: moving between views, switching clock modes or changing display units
cannot change an already accepted value. Outside the shell
`prompt/flow/runner.rs` asks the same form: it owns only the keys, the lines and
giving the terminal back. Form decisions take an explicit clock.
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. The field an answer is typed into. The columns of a dial, and the keys that turn them. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. The field an answer is typed into. The columns of a dial, and the keys that turn them. Forms: their views, and Back, Home and Cancel in them. Pinned to one commit. |
```

In `docs/architecture.md`, replace:

```markdown
terminal or through the host, and `prompt/flow/view.rs` keeps one per view of a
```

with:

```markdown
terminal or through the host, and `prompt/flow/choice.rs` makes it a page of a
```

In `docs/architecture.md`, replace:

```markdown
screen that `listing/screen.rs` takes, and `prompt/flow/listing.rs` keeps the
same browser as a question of a form. An Escape that drops a search does not
lead Home: the hosted loop asks again, which is how `tui/job.rs` knows that the
listing used the key itself.
```

with:

```markdown
screen that `listing/screen.rs` takes, and `prompt/flow/entry.rs` makes the same
browser a page of a form. An Escape that drops a search does not lead Home: the
hosted loop asks again, which is how `tui/job.rs` knows that the listing used the
key itself.
```

In `docs/architecture.md`, replace:

```markdown
lines of a terminal, and the panel of the shell.
```

with:

```markdown
lines of a terminal, and the panel of the shell. `prompt/inline.rs` draws a
question over itself on those lines. The cursor stands where letters are typed,
is hidden for a menu or a dial, and comes back below the question.
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** There is a third unit, and Tab takes too many presses.
```

with:

```markdown
**Revisit when.** There is a third unit, and Tab takes too many presses.

## The forms come from a shared toolkit, and each command keeps its questions

**Decision.** A form is a `FormState` of `avandar-tui-kit`: the order of its
questions, Back and Home, what was typed before, and the reason an answer was
refused. A command's questions, what their answers mean and what is sent stay in
its own model. The time dial, the measurements and the list of entries stay
controls of this tool.

**Why.** The engine here did the same, for one app. The toolkit's has the same
promises and is tested with more kinds of question than this tool has. The
decision on retained form drafts stands as it is: only who keeps them changed.

**Consequences.** A form stays on the thread that draws it. The shell's loop is
no longer a future, and what a command needs from the network runs as a task
beside it. A question that cannot be shown says why in its place, where it used to
end the command, and going back asks for it again. Outside the shell the cursor
stands where letters are typed, and is hidden on a menu or a dial.

**Revisit when.** A question needs an answer from the network while the form is
open.
```

In `docs/nomenclature.md`, replace:

```markdown
| **a form view** | One question or containing menu in a retained form. Its identity stays the same when conditional questions change position. |
```

with:

```markdown
| **a form view** | One question or containing menu in a retained form. Its identity stays the same when conditional questions change position. |
| **a page** (of a form) | What a form view is asked with: a control, a few words above it and its keys below. `src/prompt/flow/page.rs`. |
```

In `docs/tui.md`, replace:

```markdown
accepts the current value, including the previous answer when revisiting a view.
```

with:

```markdown
accepts the current value, including the previous answer when revisiting a view.
Left and Escape go back and home only alone: with Shift or Alt they do nothing in
a form. A key that is held types and turns, and never answers or leaves.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
cargo +1.88.0 check --locked --all-targets
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "flow::(model|view|volume|fields|listing)|FormEvent|ControlEvent|create_form\(" src docs/*.md tests
```

Expected: everything passes, with 1,458 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say whose the forms are"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
