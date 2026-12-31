# `m12-huckleberry-dials` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** huckleberry-cli's times and amounts turn on the toolkit's dials, and
the loops nobody calls any more are gone, with the docs that describe them.

**Architecture:** `src/prompt/dial/` keeps what the columns count: `time.rs`
builds a `DialState`, `amount.rs` an `AmountDialState`. `mod.rs` is the frame
around both: the room, the lit column, the mark on the current time and the two
rows of keys. The form controls in `src/prompt/flow/` keep the exact answers.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, jiff 0.2, and
`avandar-tui-kit` with the features it already has, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M12](../specs/roadmap.md#m12-widgets-input),
[dials](../specs/avandar-tui-widgets.md#dials) and
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m12-huckleberry-fields`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/prompt/field.rs \| grep -c "TextFieldState"` | `1` or more |
| `DialState` and `AmountDialState`, at the commit the app is pinned to | `cargo doc -p avandar-tui-widgets --no-deps && ls target/doc/avandar_tui_widgets/input \| grep -E "struct.(Amount)?DialState"` | Two files |
| The app passes at its base | `git switch -c feat/toolkit-dials origin/feat/toolkit && cargo test --locked` | 1,506 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| Only its own tests call `prompt::dial::terminal` | `grep -rn "dial::terminal\|dial::time::ask\|dial::volume::ask" src tests` | A caller means that its loop is not dead: keep what it needs and say so. |
| `src/prompt/flow/view.rs` has a control for a time and one for a volume | `grep -nE "(Time\|Volume)\((Time\|Volume)State\)" src/prompt/flow/view.rs` | They go in `m12-huckleberry-forms`, which needs this slice: do this one first. |
| `host::Request` has `Step` | `grep -n "Step" src/prompt/host.rs` | Without it, leave out the edits that take it away. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::input
pub struct DialLandmark { pub label: String, pub positions: Vec<usize> }
pub enum DialOutcome { Ignored, Consumed, Turned { column: usize }, Jumped, Switched, Submitted, Cancelled }

impl Wheel {
    pub const fn new(labels: Vec<String>) -> Self;
    pub const fn with_leap(self, leap: usize) -> Self;
    pub const fn with_ends(self) -> Self;
    pub const fn with_gap(self, gap: u16) -> Self;
    pub fn label(&self) -> &str;
    pub fn label_at(&self, offset: i32) -> Option<&str>;
    pub fn stand_on_label(&mut self, label: &str) -> bool;
}

impl DialState {
    pub fn new(label: impl Into<String>, wheels: Vec<Wheel>) -> Self;
    pub fn with_column(self, column: usize) -> Self;
    pub fn with_landmark(self, landmark: DialLandmark) -> Self;
    pub fn with_trailing(self, word: impl Into<String>) -> Self;
    pub const fn with_switch(self) -> Self;
    pub fn wheels(&self) -> &[Wheel];
    pub fn replace_wheel(&mut self, column: usize, wheel: Wheel) -> Option<Wheel>;
    pub const fn column(&self) -> usize;
    pub fn handle_key(&mut self, key: &KeyEvent) -> DialOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

pub struct AmountNotch { pub label: String, pub amount: f64 }
pub struct AmountUnit { pub name: String, pub notches: Vec<AmountNotch>, pub leap: usize }
pub enum AmountDialOutcome { Ignored, Consumed, Changed, Submitted, Cancelled }

impl AmountDialState {
    pub fn new(label: impl Into<String>, units: Vec<AmountUnit>, unit: usize, amount: f64) -> Self;
    pub const fn amount(&self) -> f64;
    pub const fn unit(&self) -> usize;
    pub fn notch(&self) -> usize;
    pub fn handle_key(&mut self, key: &KeyEvent) -> AmountDialOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}
```

### Produces

```rust
// src/prompt/dial/mod.rs
pub mod amount;
pub mod time;
pub(super) struct Frame<'a> { pub mark: Option<(i32, &'a str)>, pub turning: &'a str, pub more_keys: &'a str }
impl Frame<'_> {
    pub fn to_lines(&self, dial: Vec<Line<'static>>, width: u16, theme: Theme) -> Vec<Line<'static>>;
}

// src/prompt/dial/time.rs
pub(crate) fn relative_dial(label: &str, minutes: i64, furthest: i64) -> DialState;
pub(crate) fn clock_dial(label: &str, time: TimeOfDay) -> DialState;
pub(crate) fn settle(dial: &mut DialState, column: usize, furthest: i64);
pub(crate) fn read_relative(dial: &DialState) -> i64;
pub(crate) fn read_clock(dial: &DialState) -> TimeOfDay;
pub(crate) fn to_lines(dial: &DialState, mode: Mode, now: &[String], width: u16, theme: Theme) -> Vec<Line<'static>>;

// src/prompt/dial/amount.rs
pub(crate) const fn opening_scale(units: Units) -> usize;
pub(crate) fn create_dial(label: &str, scale: usize, millilitres: f64, least: u32) -> AmountDialState;
pub(crate) const fn read_units(dial: &AmountDialState) -> Units;
pub(crate) fn read(dial: &AmountDialState, least: u32) -> (Units, f64);
pub(crate) fn to_lines(dial: &AmountDialState, width: u16, theme: Theme) -> Vec<Line<'static>>;

// src/prompt/flow/time.rs and src/prompt/flow/volume.rs, in place of `render`
impl TimeState {
    pub fn to_lines(&self, label: &str, now: f64, width: u16, theme: Theme) -> Vec<Line<'static>>;
}
impl VolumeState {
    pub fn to_lines(&self, label: &str, width: u16, theme: Theme) -> Vec<Line<'static>>;
}
```

`TimeState` and `VolumeState` keep every other signature, and so do
`dial::time::{Mode, Opening}`. Gone: `dial::{draw, model, terminal, volume,
wheel}`, `host::step` with `Request::Step` and `Reply::Stepped`, and the dials
of `prompt::time`.

## Files

This slice deletes `src/prompt/dial/terminal.rs`, `src/prompt/dial/wheel.rs`,
`src/prompt/dial/model.rs`, `src/prompt/dial/draw.rs` and
`src/prompt/dial/volume.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/prompt/dial/terminal.rs` | delete | The loop of a dial on its own, which animated its turns. No command calls it. |
| `src/prompt/dial/mod.rs` | change | The frame around a dial |
| `src/prompt/dial/time.rs` | change | What the columns of a time count |
| `src/prompt/dial/amount.rs` | create | What the column of an amount counts, in each of the scales |
| `src/prompt/dial/wheel.rs`, `src/prompt/dial/model.rs`, `src/prompt/dial/draw.rs`, `src/prompt/dial/volume.rs` | delete | The toolkit's dials, and `amount.rs` |
| `src/prompt/time.rs`, `src/prompt/host.rs`, `src/tui/job.rs` | change | Without the dead dials and without the steps of an animation |
| `src/prompt/flow/time.rs`, `src/prompt/flow/volume.rs`, `src/prompt/flow/view.rs` | change | The exact answers, over the new dials |
| `src/commands/prepared/tests/setup.rs`, `src/commands/prepared/tests/support.rs`, `src/commands/pump/tests.rs`, `src/interactive/operation.rs`, `src/interactive/operation/summary_tests.rs`, `src/listing/mod.rs`, `src/prompt/tests.rs`, `src/tui/draw/mod.rs`, `tests/form_viewers.rs`, `tests/form_values.rs`, `tests/form_pump.rs` | change | Their tests |
| `docs/tui.md`, `docs/nomenclature.md`, `docs/architecture.md`, `docs/decisions.md` | change | What a dial does now |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Dial picker | `DialState` and `Wheel`. The animated turns are gone. |
| Time dial | Stays here, on `DialState` |
| Amount-with-units dial | `AmountDialState`, with the app's list of notches |

## Rules for this slice

- **The amounts do not change**: 1 ml steps to 710 with a leap of 5, quarter
  ounces to 96 notches with a leap of 4, tenths to 240 with a leap of 10, 60 ml
  first, and no zero where zero is not an answer.
- **An answer nobody turned keeps every decimal**, and a time every second. The
  dial only shows the nearest notch.
- **Tab goes to other steps or other units.** Other units keep the quantity.
  Other steps of the same unit answer with the notch that is shown, as today.
- **A turn is drawn at once.**
- **Times stay the app's own code**: its calendar, its bound on how far back a
  sleep can end, and `[now]` on the row of the column being turned.
- What a command prints, and what it takes as flags, does not change.

---

### Task 1: The loops nobody calls

**Files:**

- Delete: `src/prompt/dial/terminal.rs`
- Change: `src/prompt/dial/mod.rs`, `src/prompt/dial/time.rs`,
  `src/prompt/dial/volume.rs`, `src/prompt/time.rs`, `src/prompt/host.rs`,
  `src/tui/job.rs`
- Test: `src/commands/prepared/tests/setup.rs`,
  `src/commands/prepared/tests/support.rs`, `src/commands/pump/tests.rs`,
  `src/interactive/operation.rs`,
  `src/interactive/operation/summary_tests.rs`, `src/listing/mod.rs`,
  `src/prompt/tests.rs`, `tests/form_viewers.rs`

- [ ] **Step 1: Delete the loop and what only it used**

Every question about a time or an amount is a form now, inline and in the shell,
so nothing asks a dial on its own. The tests that go had these loops as their
subject.

Delete `src/prompt/dial/terminal.rs`.

In `src/prompt/dial/mod.rs`, replace:

```rust
//! a fix in all of them. [`model`] decides what keys do, [`draw`] turns that
//! into lines, and `terminal` owns the screen or lets the shell own it.
```

with:

```rust
//! a fix in all of them. [`model`] decides what keys do and [`draw`] turns that
//! into lines. The form that asks reads the keys and shows the lines.
```

In `src/prompt/dial/mod.rs`, delete:

```rust
mod terminal;
```

In `src/prompt/dial/time.rs`, replace:

```rust
use anyhow::Result;

use super::model::Dial;
use super::terminal::Outcome;
use super::wheel::Wheel;
use crate::domain::clock::{self, TimeOfDay};
use crate::domain::time::Calendar;
use crate::theme::Theme;
```

with:

```rust
use super::model::Dial;
use super::wheel::Wheel;
use crate::domain::clock::TimeOfDay;
```

In `src/prompt/dial/time.rs`, delete:

```rust
/// Asks for a time, in whichever way the answer comes more easily.
///
/// Answers in words the typed field would have taken, so every parser and
/// date rule below this is untouched by which dial said it: `20 min ago` or
/// `1:44 pm`.
///
/// # Errors
///
/// Cancelled when somebody backs out, and a failure when there is no screen.
pub fn ask(
    label: &str,
    calendar: &Calendar,
    now: f64,
    opening: Opening,
    theme: Theme,
) -> Result<String> {
    let furthest = furthest_back(now, opening.not_before);
    let mut mode = opening.mode;
    let mut at = opening.at;
    loop {
        match turn(label, calendar, now, at, mode, furthest, theme)? {
            Said::Answer(answer) => return Ok(answer),
            Said::TheOtherWay(instant) => {
                at = instant;
                mode = other(mode);
            }
        }
    }
}

/// What one pass at the dial produced.
enum Said {
    /// The answer, in words the typed field would have taken.
    Answer(String),
    /// Tab: say it the other way, standing on this instant.
    TheOtherWay(f64),
}

/// One pass at the dial, in one way of saying it.
fn turn(
    label: &str,
    calendar: &Calendar,
    now: f64,
    at: f64,
    mode: Mode,
    furthest: i64,
    theme: Theme,
) -> Result<Said> {
    match mode {
        Mode::Relative => {
            let mut settle = settling(furthest);
            let dial = relative_dial(ago(now, at).clamp(0, furthest), furthest);
            Ok(
                match super::terminal::ask(label, dial, theme, &mut settle)? {
                    Outcome::Submitted(dial) => Said::Answer(said(read_relative(&dial))),
                    Outcome::Switched(dial) => {
                        Said::TheOtherWay(now - read_relative(&dial) as f64 * 60.0)
                    }
                },
            )
        }
        Mode::Absolute => {
            let dial = clock_dial(calendar.time_of_day(at), calendar.time_of_day(now));
            let mut nothing = |_: &mut Dial, _: usize| {};
            Ok(
                match super::terminal::ask(label, dial, theme, &mut nothing)? {
                    Outcome::Submitted(dial) => Said::Answer(read_clock(&dial).label()),
                    Outcome::Switched(dial) => {
                        Said::TheOtherWay(clock::most_recent(read_clock(&dial), now, calendar))
                    }
                },
            )
        }
    }
}

/// The other way of saying it.
const fn other(mode: Mode) -> Mode {
    match mode {
        Mode::Relative => Mode::Absolute,
        Mode::Absolute => Mode::Relative,
    }
}

```

In `src/prompt/dial/time.rs`, delete:

```rust
}

/// How a relative answer reads back.
fn said(minutes: i64) -> String {
    if minutes == 0 {
        "now".to_owned()
    } else {
        format!("{minutes} min ago")
    }
```

In `src/prompt/dial/time.rs`, delete:

```rust
    fn nothing_ago_reads_back_as_now_rather_than_as_no_minutes() {
        assert_eq!(said(0), "now");
        assert_eq!(said(1), "1 min ago");
        assert_eq!(said(90), "90 min ago");
    }

    #[test]
```

In `src/prompt/dial/time.rs`, delete:

```rust
        assert_eq!(said(read_relative(&dial)), "127 min ago");
```

In `src/prompt/dial/time.rs`, delete:

```rust
        assert_eq!(other(Mode::Relative), Mode::Absolute);
        assert_eq!(other(Mode::Absolute), Mode::Relative);
```

In `src/prompt/dial/volume.rs`, delete:

```rust
use anyhow::Result;

```

In `src/prompt/dial/volume.rs`, delete:

```rust
use crate::render::format;
use crate::theme::Theme;
```

In `src/prompt/dial/volume.rs`, delete:

```rust

/// What the dial starts on when nothing has been recorded yet.
const UNKNOWN_ML: f64 = 60.0;

/// Asks how much, and in what.
///
/// # Errors
///
/// Cancelled when somebody backs out, and a failure when there is no screen.
pub fn ask(label: &str, units: Units, amount: Option<f64>, theme: Theme) -> Result<(Units, f64)> {
    ask_with_minimum(label, units, amount, theme, 1)
}

/// Shares the same dial with the zero-inclusive pump recording question.
fn ask_with_minimum(
    label: &str,
    units: Units,
    amount: Option<f64>,
    theme: Theme,
    minimum: i32,
) -> Result<(Units, f64)> {
    let start = amount.unwrap_or_else(|| format::convert(UNKNOWN_ML, Units::Ml, units));
    let mut fine = false;
    let mut dial = create_dial(units, start, minimum, fine);
    loop {
        match super::terminal::ask(label, dial, theme, &mut |dial, column| {
            settle_with_scale(dial, column, minimum, fine);
        })? {
            super::terminal::Outcome::Submitted(turned) => return Ok(read(&turned)),
            super::terminal::Outcome::Switched(turned) => {
                fine = !fine;
                let (units, amount) = read(&turned);
                dial = create_dial(units, amount, minimum, fine).opening_on(turned.column);
            }
        }
    }
}

/// Asks for a volume that can include zero, as a pumping side can.
pub fn ask_nonnegative(
    label: &str,
    units: Units,
    amount: Option<f64>,
    theme: Theme,
) -> Result<(Units, f64)> {
    ask_with_minimum(label, units, amount, theme, 0)
}

/// Keeps the amount meaning the same thing when the units change.
///
/// Turning the units column is a change of wording, not of quantity: sixty
/// millilitres becomes two ounces, not two millilitres. The new wheel stands
/// on whichever of its notches is nearest, because an exact conversion is
/// almost never one of them.
#[cfg(test)]
fn settle(dial: &mut Dial, column: usize, minimum: i32) {
    settle_with_scale(dial, column, minimum, false);
}

/// Converts the displayed quantity while retaining the selected ounce scale.
fn settle_with_scale(dial: &mut Dial, column: usize, minimum: i32, fine: bool) {
    if column != UNITS {
        return;
    }
    let now = read_units(dial);
    let held: f64 = dial.value(AMOUNT).parse().unwrap_or_default();
    let wanted = format::convert(held, other(now), now);
    *dial = create_dial(now, wanted, minimum, fine).opening_on(column);
}
```

In `src/prompt/dial/volume.rs`, delete:

```rust
/// The other of the two.
const fn other(units: Units) -> Units {
    match units {
        Units::Ml => Units::Oz,
        Units::Oz => Units::Ml,
    }
}

```

In `src/prompt/dial/volume.rs`, replace:

```rust
    use super::*;
```

with:

```rust
    use super::*;
    use crate::render::format;
```

In `src/prompt/dial/volume.rs`, delete:

```rust
    /// Changing the wording is not changing the quantity.
    #[test]
    fn turning_the_units_keeps_the_amount_meaning_the_same_thing() {
        let mut dial = dial_at(Units::Ml, 60.0);
        dial.column = UNITS;
        let column = match dial.apply(press(KeyCode::Down)) {
            super::super::model::DialAction::Turned(column) => column,
            other => panic!("a turn, not {other:?}"),
        };
        settle(&mut dial, column, 1);
        let (units, amount) = read(&dial);
        assert_eq!(units.as_str(), "oz");
        assert!(
            (amount - 2.0).abs() < 0.13,
            "sixty millilitres is about two ounces, not {amount}"
        );
    }

    #[test]
    fn turning_back_again_lands_near_where_it_started() {
        let mut dial = dial_at(Units::Ml, 120.0);
        dial.column = UNITS;
        for _ in 0..2 {
            if let super::super::model::DialAction::Turned(column) =
                dial.apply(press(KeyCode::Down))
            {
                settle(&mut dial, column, 1);
            }
        }
        let (units, amount) = read(&dial);
        assert_eq!(units.as_str(), "ml");
        assert!((amount - 120.0).abs() <= 2.0, "{amount}");
    }

```

In `src/prompt/dial/volume.rs`, delete:

```rust

    #[test]
    fn a_pumping_side_can_record_zero_without_typing() {
        use crate::prompt::host::{self, Input, Reply};
        let _serial = host::one_at_a_time();
        for units in [Units::Ml, Units::Oz] {
            let channel = host::install();
            let asking = std::thread::spawn(move || {
                ask_nonnegative("Left amount?", units, Some(0.0), Theme::dark(false))
            });
            let (_, reply) = channel.requests.recv().expect("a frame");
            reply
                .send(Reply::Input(Input::Key(press(KeyCode::Enter))))
                .expect("listening");
            let (_, amount) = asking.join().expect("ends").expect("a volume");
            host::remove();
            assert!(amount.abs() < f64::EPSILON, "zero became {amount}");
        }
    }
```

In `src/prompt/time.rs`, replace:

```rust
    let question = create_time_question("When did it begin?", "--start <TIME>");
    read(
        context,
        given,
        &question,
        Opening::JustNow { not_before: None },
        |text, interactive| parse_instant(context, text, interactive, clock::most_recent),
    )
```

with:

```rust
    let question = create_time_question("When did it begin?", "--start <TIME>");
    read(context, given, &question, |text, interactive| {
        parse_instant(context, text, interactive, clock::most_recent)
    })
```

In `src/prompt/time.rs`, replace:

```rust
    read(
        context,
        given,
        &question,
        Opening::JustNow {
            not_before: Some(started),
        },
        |text, interactive| {
            parse_instant(context, text, interactive, |time, _, calendar| {
                clock::first_after(time, started, calendar)
            })
        },
    )
```

with:

```rust
    read(context, given, &question, |text, interactive| {
        parse_instant(context, text, interactive, |time, _, calendar| {
            clock::first_after(time, started, calendar)
        })
    })
```

In `src/prompt/time.rs`, replace:

```rust
    let given = given.or_else(|| (!std::io::stdin().is_terminal()).then_some("now"));
    read(
        context,
        given,
        &question,
        Opening::JustNow { not_before: None },
        |text, interactive| parse_instant(context, text, interactive, clock::most_recent),
    )
```

with:

```rust
    let given = given.or_else(|| (!std::io::stdin().is_terminal()).then_some("now"));
    read(context, given, &question, |text, interactive| {
        parse_instant(context, text, interactive, clock::most_recent)
    })
```

In `src/prompt/time.rs`, delete:

```rust
        None,
```

In `src/prompt/time.rs`, delete:

```rust
        // A sleep that ends before it begins is not a duration anybody can
        // store, so the relative dial is not allowed to reach back that far.
        Some(started),
```

In `src/prompt/time.rs`, delete:

```rust
    not_before: Option<f64>,
```

In `src/prompt/time.rs`, replace:

```rust
    read(
        context,
        given,
        &question,
        Opening::Recorded {
            at: current,
            not_before,
        },
        |text, interactive| {
            if text.trim() == shown || text.trim().eq_ignore_ascii_case("keep") {
                return Ok(Some(current));
            }
            if let Some(dated) = parse_dated(text.trim()) {
                let zoned = dated.in_tz(calendar.name())?;
                return Ok(Some(
                    zoned.timestamp().as_second() as f64
                        + f64::from(zoned.timestamp().subsec_nanosecond()) / 1e9,
                ));
            }
            parse_instant(context, text, interactive, resolve_clock)
        },
    )
```

with:

```rust
    read(context, given, &question, |text, interactive| {
        if text.trim() == shown || text.trim().eq_ignore_ascii_case("keep") {
            return Ok(Some(current));
        }
        if let Some(dated) = parse_dated(text.trim()) {
            let zoned = dated.in_tz(calendar.name())?;
            return Ok(Some(
                zoned.timestamp().as_second() as f64
                    + f64::from(zoned.timestamp().subsec_nanosecond()) / 1e9,
            ));
        }
        parse_instant(context, text, interactive, resolve_clock)
    })
```

In `src/prompt/time.rs`, delete:

```rust
            None,
```

In `src/prompt/time.rs`, replace:

```rust
    // No dial here: there is no start to begin one at, and Enter on a dial
    // cannot mean "leave it unrecorded" the way the typed default does.
    read(
        context,
        given,
        &question,
        Opening::Typed,
        |text, interactive| {
            if text.trim().eq_ignore_ascii_case("keep") {
                return Ok(Some(None));
            }
            Ok(parse_instant(context, text, interactive, clock::most_recent)?.map(Some))
        },
    )
```

with:

```rust
    read(context, given, &question, |text, interactive| {
        if text.trim().eq_ignore_ascii_case("keep") {
            return Ok(Some(None));
        }
        Ok(parse_instant(context, text, interactive, clock::most_recent)?.map(Some))
    })
```

In `src/prompt/time.rs`, delete:

```rust
/// Where a question's dial opens, and what it may answer.
#[derive(Debug, Clone, Copy)]
enum Opening {
    /// Something that just happened. The dial opens on how long ago, because
    /// that is how somebody says it out loud: twenty minutes, not 1:24.
    JustNow {
        /// The earliest the answer may be, where something already fixes one.
        not_before: Option<f64>,
    },
    /// An instant already recorded. The dial opens on the clock, standing on
    /// it: a correction starts from what is there, where a relative dial
    /// would have Enter quietly move the entry to now.
    Recorded {
        /// What is recorded.
        at: f64,
        /// The earliest the answer may be, where something already fixes one.
        not_before: Option<f64>,
    },
    /// No dial. The one question that offers to keep a start never recorded
    /// has no instant to open on, and Enter on a dial cannot mean "leave it".
    Typed,
}

```

In `src/prompt/time.rs`, delete:

```rust
    opening: Opening,
```

In `src/prompt/time.rs`, replace:

```rust
        let answer = ask_time(context, question, opening)?;
```

with:

```rust
        let answer = super::ask(question, context.theme)?;
```

In `src/prompt/time.rs`, delete:

```rust
}

/// Asks a time: by turning the dial in the shell, by typing anywhere else.
///
/// The dial answers in the same words somebody would have typed, so every
/// parser, every date rule and every error below here is untouched by it. It
/// is an easier way to say "1:44 pm", not a second meaning for it.
///
/// Typing stays on a bare terminal, where a keyboard is already under both
/// hands and where `32 min ago` is quicker than any number of key presses.
/// The dial cannot say that, which is the other half of why.
fn ask_time(context: &Context, question: &Question, opening: Opening) -> Result<String> {
    use crate::prompt::dial::time::{Mode, Opening as Dialled};
    let now = now_seconds();
    let dialled = match opening {
        Opening::Typed => None,
        Opening::JustNow { not_before } => Some(Dialled {
            at: now,
            mode: Mode::Relative,
            not_before,
        }),
        Opening::Recorded { at, not_before } => Some(Dialled {
            at,
            mode: Mode::Absolute,
            not_before,
        }),
    };
    let Some(dialled) = dialled.filter(|_| crate::prompt::host::hosted()) else {
        return super::ask(question, context.theme);
    };
    crate::prompt::dial::time::ask(
        &question.label,
        &context.calendar()?,
        now,
        dialled,
        context.theme,
    )
```

- [ ] **Step 2: Take the steps of an animation from the host**

In `src/prompt/host.rs`, delete:

```rust
    /// Draw these lines and carry on without waiting: one frame of an
    /// animation, which is a picture rather than a question.
    Step(Vec<Line<'static>>),
```

In `src/prompt/host.rs`, delete:

```rust
    /// A [`Request::Step`] has been drawn.
    Stepped {
        /// Whether somebody has already pressed something.
        ///
        /// An animation holding a key down would otherwise queue a second
        /// behind the first and run minutes late. Told that input is waiting,
        /// the loop drops the rest of the animation and goes to the answer.
        interrupted: bool,
    },
```

In `src/prompt/host.rs`, delete:

```rust
    }
}

/// Draws one frame of an animation and carries straight on.
///
/// Answers whether to stop animating: either somebody has pressed something
/// and is waiting, or the host has gone and there is nothing to draw on.
#[must_use]
pub fn step(lines: Vec<Line<'static>>) -> bool {
    match send(Request::Step(lines)) {
        Some(Reply::Stepped { interrupted }) => interrupted,
        _ => true,
```

In `src/tui/job.rs`, delete:

```rust
                }
                Ok((Request::Step(lines), reply)) => {
                    self.exchange.show(lines);
                    let _ = reply.send(Reply::Stepped {
                        interrupted: self.exchange.has_input(),
                    });
```

In `src/commands/prepared/tests/setup.rs`, delete:

```rust
            crate::prompt::host::Request::Step(_) => {
                crate::prompt::host::Reply::Stepped { interrupted: false }
            }
```

In `src/commands/prepared/tests/support.rs`, delete:

```rust
            Request::Step(_) => {
                let _ = reply.send(Reply::Stepped { interrupted: false });
            }
```

In `src/commands/pump/tests.rs`, delete:

```rust
            Request::Step(_) => {
                reply
                    .send(Reply::Stepped { interrupted: true })
                    .expect("drawing");
            }
```

In `src/interactive/operation.rs`, delete:

```rust
                Request::Step(_) => Reply::Stepped { interrupted: false },
```

In `src/interactive/operation/summary_tests.rs`, delete:

```rust
            Request::Step(_) => {
                reply.send(Reply::Stepped { interrupted: false }).unwrap();
            }
```

In `src/listing/mod.rs`, delete:

```rust
                Request::Step(_) => Reply::Stepped { interrupted: false },
```

In `src/prompt/tests.rs`, delete:

```rust
            Request::Step(lines) => panic!("an animation rather than a frame: {lines:?}"),
```

In `tests/form_viewers.rs`, delete:

```rust
            Request::Step(_) => Reply::Stepped { interrupted: false },
```

- [ ] **Step 3: Run the tests**

Run: `cargo test --lib && cargo test --test form_viewers`

Expected: PASS, 1,116 tests.

- [ ] **Step 4: Commit**

```sh
git add src tests
git commit -m "refactor: remove the dial loops that nothing calls"
```

### Task 2: The time dial

**Files:**

- Change: `src/prompt/dial/mod.rs`, `src/prompt/dial/time.rs`,
  `src/prompt/flow/time.rs`, `src/prompt/flow/view.rs`

- [ ] **Step 1: Write the failing tests**

In `src/prompt/dial/mod.rs`, replace:

```rust
pub mod wheel;
```

with:

```rust
pub mod wheel;

#[cfg(test)]
mod tests {
    use super::*;
    use avandar_tui_kit::widgets::{
        input::{DialState, Wheel},
        style::WidthLimit,
    };

    const THEME: Theme = Theme::dark(true);

    /// Two columns of nine digits, with the second one under the cursor.
    fn framed(mark: Option<(i32, &str)>, width: u16) -> Vec<Line<'static>> {
        let create_wheel = || Wheel::new((1..=9).map(|digit| digit.to_string()).collect());
        let dial = DialState::new("How far?", vec![create_wheel(), create_wheel()]).with_column(1);
        let frame = Frame {
            mark,
            turning: "↑/↓ turn",
            more_keys: "",
        };
        let lines = dial.to_lines(WidthLimit::Cells(width), &THEME.shared());
        frame.to_lines(lines, width, THEME)
    }

    fn looks(line: &Line<'_>) -> Vec<(String, ratatui::style::Style)> {
        let spans = line.spans.iter();
        let spans = spans.filter(|span| !span.content.trim().is_empty());
        spans
            .map(|span| (span.content.to_string(), span.style))
            .collect()
    }

    #[test]
    fn only_the_column_under_the_cursor_is_lit_with_the_rule_under_it() {
        let lines = framed(None, 40);
        let value = looks(&lines[4]);
        let expected =
            [Tone::Value, Tone::Selected].map(|tone| ("1".to_owned(), THEME.style(tone)));
        assert_eq!(value, expected);
        let rule = looks(&lines[7]);
        assert_eq!(rule, [("─".to_owned(), THEME.style(Tone::Selected))]);
        assert_eq!(lines[7].to_string(), "     ─", "under the second column");
    }

    #[test]
    fn the_far_neighbours_are_fainter_than_the_near_ones() {
        let lines = framed(None, 40);
        for (row, tone) in [(2, Tone::Faint), (3, Tone::Muted), (6, Tone::Faint)] {
            assert_eq!(looks(&lines[row])[0].1, THEME.style(tone), "row {row}");
        }
    }

    /// The mark recedes with the row it is on, and moves no column.
    #[test]
    fn the_mark_dims_with_whatever_row_it_has_moved_to() {
        let bare = framed(None, 40);
        for (offset, tone) in [(0, Tone::Accent), (-1, Tone::Muted), (2, Tone::Faint)] {
            let lines = framed(Some((offset, "[now]")), 40);
            let row = usize::try_from(offset + 4).expect("a row");
            let mark = looks(&lines[row]).pop().expect("a mark");
            assert_eq!(mark, ("[now]".to_owned(), THEME.style(tone)));
            assert_eq!(lines[row].to_string(), format!("{}  [now]", bare[row]));
        }
    }

    #[test]
    fn a_narrow_panel_keeps_the_columns_and_cuts_the_keys() {
        let lines = framed(None, 8);
        assert_eq!(lines[4].to_string(), "  1  1");
        let keys = lines.last().map(ToString::to_string);
        assert_eq!(keys.as_deref(), Some("Enter …"));
    }
}
```

In `src/prompt/dial/time.rs`, replace:

```rust
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    use avandar_tui_kit::widgets::input::DialOutcome;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    const UP: KeyCode = KeyCode::Up;
    const DOWN: KeyCode = KeyCode::Down;
```

In `src/prompt/dial/time.rs`, replace:

```rust
    fn down() -> KeyEvent {
        KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)
    }

    fn leap_up() -> KeyEvent {
        KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT)
    }

    fn up() -> KeyEvent {
        KeyEvent::new(KeyCode::Up, KeyModifiers::NONE)
```

with:

```rust
    /// A relative dial with the hours under the cursor.
    fn hours_dial(minutes: i64, furthest: i64) -> DialState {
        relative_dial("When?", minutes, furthest).with_column(HOURS_AGO)
    }

    /// Presses keys on a clock, where no column depends on another.
    fn turn(dial: &mut DialState, codes: &[KeyCode]) {
        for code in codes {
            let _ = dial.handle_key(&KeyEvent::from(*code));
        }
    }

    /// Presses one key on a relative dial, and settles its minutes as a form
    /// does.
    fn press(dial: &mut DialState, key: impl Into<KeyEvent>, furthest: i64) {
        if let DialOutcome::Turned { column } = dial.handle_key(&key.into()) {
            settle(dial, column, furthest);
        }
    }

    fn shifted(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::SHIFT)
    }

    /// What a column shows around its value, from two above to two below.
    fn column(dial: &DialState, index: usize) -> [&str; 5] {
        [-2, -1, 0, 1, 2].map(|offset| dial.wheels()[index].label_at(offset).unwrap_or_default())
    }

    fn drawn(dial: &DialState, mode: Mode, now: &[String]) -> Vec<String> {
        let lines = to_lines(dial, mode, now, 60, Theme::dark(false));
        let texts = lines.iter().map(ToString::to_string);
        texts.map(|line| line.trim_end().to_owned()).collect()
```

In `src/prompt/dial/time.rs`, replace:

```rust
    fn the_hours_stop_at_nothing_ago_rather_than_coming_round() {
        let mut dial = relative_dial(0, 1439);
        dial.column = HOURS_AGO;
        dial.apply(down());
        assert_eq!(dial.value(HOURS_AGO), "0h");
```

with:

```rust
    fn relative_hours_grow_upward_and_stop_at_both_ends() {
        let mut dial = hours_dial(0, 1439);
        assert_eq!(column(&dial, HOURS_AGO), ["2h", "1h", "0h", "", ""]);
        press(&mut dial, DOWN, 1439);
        assert_eq!(read_relative(&dial), 0, "nothing below nought");
        let mut dial = hours_dial(1380, 1439);
        assert_eq!(column(&dial, HOURS_AGO), ["", "", "23h", "22h", "21h"]);
        press(&mut dial, UP, 1439);
        assert_eq!(read_relative(&dial), 1380, "nothing above the furthest");
    }

    #[test]
    fn an_hour_is_one_press_with_shift_too() {
        let mut dial = hours_dial(0, 1439);
        for (key, minutes) in [
            (KeyEvent::from(UP), 60),
            (shifted(UP), 120),
            (KeyEvent::from(DOWN), 60),
            (shifted(DOWN), 0),
            (KeyEvent::from(KeyCode::Char('k')), 60),
            (KeyEvent::from(KeyCode::Char('K')), 120),
            (KeyEvent::from(KeyCode::Char('J')), 60),
            (KeyEvent::from(KeyCode::Char('j')), 0),
        ] {
            press(&mut dial, key, 1439);
            assert_eq!(read_relative(&dial), minutes, "key {key:?}");
        }
    }

    /// The minutes come round, because the hour above them carries it.
    #[test]
    fn relative_minutes_grow_upward_and_come_round() {
        let mut dial = relative_dial("When?", 0, 1439);
        let around = ["02m", "01m", "00m", "59m", "58m"];
        assert_eq!(column(&dial, MINUTES_AGO), around);
        press(&mut dial, DOWN, 1439);
        assert_eq!(read_relative(&dial), 59);
        press(&mut dial, UP, 1439);
```

In `src/prompt/dial/time.rs`, replace:

```rust
    fn relative_hours_increase_above_zero_with_nothing_below_it() {
        let dial = relative_dial(0, 1439);
        assert_eq!(dial.wheels[HOURS_AGO].shown_at(-2), "2h");
        assert_eq!(dial.wheels[HOURS_AGO].shown_at(-1), "1h");
        assert_eq!(dial.wheels[HOURS_AGO].shown_at(1), "");
        assert_eq!(dial.wheels[HOURS_AGO].shown_at(2), "");
    }

    #[test]
    fn relative_hours_increase_upward_and_decrease_downward() {
        let mut dial = relative_dial(0, 1439);
        dial.column = HOURS_AGO;
        for (key, minutes) in [
            (up(), 60),
            (leap_up(), 120),
            (down(), 60),
            (KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT), 0),
        ] {
            dial.apply(key);
            assert_eq!(read_relative(&dial), minutes, "key {key:?}");
        }
        for (letter, minutes) in [('k', 60), ('K', 120), ('J', 60), ('j', 0)] {
            dial.apply(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::NONE));
            assert_eq!(read_relative(&dial), minutes, "key {letter}");
```

with:

```rust
    fn the_minutes_turn_one_and_leap_five() {
        let mut dial = relative_dial("When?", 0, 600);
        for (key, minutes) in [
            (KeyEvent::from(UP), 1),
            (shifted(UP), 6),
            (shifted(DOWN), 1),
            (KeyEvent::from(DOWN), 0),
            (KeyEvent::from(KeyCode::Char('k')), 1),
            (KeyEvent::from(KeyCode::Char('K')), 6),
            (KeyEvent::from(KeyCode::Char('J')), 1),
            (KeyEvent::from(KeyCode::Char('j')), 0),
        ] {
            press(&mut dial, key, 600);
            assert_eq!(read_relative(&dial), minutes, "key {key:?}");
```

In `src/prompt/dial/time.rs`, replace:

```rust
    fn relative_hours_hold_at_the_maximum_with_nothing_above_it() {
        let mut dial = relative_dial(1380, 1439);
        dial.column = HOURS_AGO;
        dial.apply(up());
        assert_eq!(read_relative(&dial), 1380);
        assert_eq!(dial.wheels[HOURS_AGO].shown_at(-1), "");
        assert_eq!(dial.wheels[HOURS_AGO].shown_at(1), "22h");
    }

    #[test]
    fn a_two_hour_range_shows_zero_below_one() {
        let mut dial = relative_dial(60, 90);
        dial.column = HOURS_AGO;
        assert_eq!(dial.wheels[HOURS_AGO].shown_at(1), "0h");
        assert!(dial.is_landmark(1), "now is one turn down");
        assert_eq!(dial.wheels[HOURS_AGO].shown_at(-1), "");
    }

    /// The minutes still come round, because the hour above them carries it.
    #[test]
    fn the_minutes_still_come_round() {
        let mut dial = relative_dial(0, 1439);
        dial.column = MINUTES_AGO;
        dial.apply(down());
        assert_eq!(dial.value(MINUTES_AGO), "59m");
        dial.apply(up());
        assert_eq!(read_relative(&dial), 0);
    }

    #[test]
    fn relative_minutes_are_drawn_increasing_upward() {
        let drawn = super::super::draw::render(
            "When?",
            &relative_dial(0, 1439),
            60,
            crate::theme::Theme::dark(false),
        );
        let rows = ["02m", "01m", "00m", "59m", "58m"].map(|label| {
            drawn
                .iter()
                .position(|line| line.contains(label))
                .expect("a visible minute")
        });
        assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "{drawn:?}");
    }

    /// Two numbers and a letter each is not a sentence. The word says which
    /// way the dial is counting without anybody having to work it out.
    #[test]
    fn the_relative_dial_spells_out_ago() {
        let drawn = super::super::draw::render(
            "When?",
            &relative_dial(66, 1439),
            60,
            crate::theme::Theme::dark(false),
        );
        let centre = drawn
            .iter()
            .find(|line| line.contains("1h") && line.contains("06m"))
            .expect("a centre row");
        assert!(centre.trim_end().ends_with("ago"), "{centre:?}");
        let others = drawn
            .iter()
            .filter(|line| line.contains("ago") && line.contains('m'))
            .count();
        assert_eq!(others, 1, "and says it once, on the row that is the answer");
    }

    /// The clock says what time it was, not how long ago, so it says nothing.
    #[test]
    fn the_clock_dial_spells_out_nothing() {
        let drawn = super::super::draw::render(
            "When?",
            &clock_dial(at(13, 44), at(13, 44)),
            60,
            crate::theme::Theme::dark(false),
        );
        assert!(
            !drawn
                .iter()
                .any(|line| line.contains(" : ") && line.contains("ago")),
            "{drawn:?}"
        );
    }

    /// Most corrections are minutes: the thing was twenty minutes ago, not
    /// two hours. The column somebody came to turn is already under the
    /// cursor, and the hours are one key to the left when they are wanted.
    #[test]
    fn the_relative_dial_opens_on_the_minutes() {
        assert_eq!(relative_dial(0, 1439).column, MINUTES_AGO);
        assert_eq!(relative_dial(66, 1439).column, MINUTES_AGO);
    }

    /// The clock still opens on the hour, which is where reading one starts.
    #[test]
    fn the_clock_dial_still_opens_on_the_hour() {
        assert_eq!(clock_dial(at(13, 44), at(13, 44)).column, HOUR);
    }

    /// Nothing ago is now, and the dial says so without being asked.
    #[test]
    fn the_relative_dial_opens_on_nothing_ago() {
        let dial = relative_dial(0, 600);
        assert_eq!(dial.value(HOURS_AGO), "0h");
        assert_eq!(dial.value(MINUTES_AGO), "00m");
        assert_eq!(read_relative(&dial), 0);
        assert!(dial.is_landmark(0), "and marks it as now");
    }

    #[test]
    fn the_two_columns_add_up_to_the_answer() {
        let mut dial = relative_dial(0, 600);
        dial.column = HOURS_AGO;
        dial.apply(up());
        dial.apply(up());
        dial.column = MINUTES_AGO;
        for _ in 0..7 {
            dial.apply(up());
        }
        assert_eq!(read_relative(&dial), 2 * 60 + 7);
    }

    #[test]
    fn the_minutes_turn_one_and_leap_five() {
        let mut dial = relative_dial(0, 600);
        dial.column = MINUTES_AGO;
        dial.apply(up());
        assert_eq!(dial.value(MINUTES_AGO), "01m");
        dial.apply(leap_up());
        assert_eq!(dial.value(MINUTES_AGO), "06m");
        dial.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
        assert_eq!(read_relative(&dial), 1);
        dial.apply(down());
        assert_eq!(read_relative(&dial), 0);
    }

    #[test]
    fn relative_minute_letters_increase_upward_and_decrease_downward() {
        let mut dial = relative_dial(0, 1439);
        for (letter, minutes) in [('k', 1), ('K', 6), ('J', 1), ('j', 0)] {
            dial.apply(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::NONE));
            assert_eq!(read_relative(&dial), minutes, "key {letter}");
        }
    }

    #[test]
    fn rebuilt_relative_minutes_keep_the_value_and_increase_upward() {
        let mut dial = relative_dial(45, 90);
        let mut settle = settling(90);
        dial.column = HOURS_AGO;
        dial.apply(up());
        settle(&mut dial, HOURS_AGO);
        assert_eq!(read_relative(&dial), 90, "clamped to the fixed start");
        dial.column = MINUTES_AGO;
        dial.apply(up());
        assert_eq!(read_relative(&dial), 60, "wraps after thirty minutes");
        dial.apply(up());
        assert_eq!(read_relative(&dial), 61);
        dial.column = HOURS_AGO;
        dial.apply(down());
        settle(&mut dial, HOURS_AGO);
        assert_eq!(read_relative(&dial), 1, "keeps the minute when rebuilt");
        dial.column = MINUTES_AGO;
        dial.apply(up());
        assert_eq!(read_relative(&dial), 2);
```

with:

```rust
    fn the_two_columns_add_up_to_the_answer() {
        let mut dial = hours_dial(0, 600);
        for key in [UP, UP, KeyCode::Right, UP, UP, UP] {
            press(&mut dial, key, 600);
        }
        assert_eq!(read_relative(&dial), 2 * 60 + 3);
```

In `src/prompt/dial/time.rs`, replace:

```rust
                assert_eq!(read_relative(&relative_dial(minutes, furthest)), minutes);
```

with:

```rust
                let dial = relative_dial("When?", minutes, furthest);
                assert_eq!(read_relative(&dial), minutes);
```

In `src/prompt/dial/time.rs`, replace:

```rust
    /// A sleep that ends before it begins is not a duration anybody can
    /// store, so the dial simply does not offer anything earlier.
    #[test]
    fn the_dial_cannot_reach_back_past_a_start_already_fixed() {
        let furthest = 90;
        let mut dial = relative_dial(0, furthest);
        dial.column = HOURS_AGO;
        let mut settle = settling(furthest);

        // The hours reach one and no further.
        for _ in 0..5 {
            dial.apply(up());
            settle(&mut dial, HOURS_AGO);
        }
        assert_eq!(dial.wheels[HOURS_AGO].count(), 2, "nought and one");

        // And at one hour, only thirty minutes are left to give.
        assert_eq!(dial.value(HOURS_AGO), "1h");
        assert_eq!(dial.wheels[MINUTES_AGO].count(), 31, "nought to thirty");
        dial.column = MINUTES_AGO;
        for _ in 0..90 {
            dial.apply(down());
            assert!(
                read_relative(&dial) <= furthest,
                "{} minutes is past the start",
                read_relative(&dial)
            );
```

with:

```rust
    /// Two numbers and a letter each is not a sentence. The word says which
    /// way the dial is counting, on the row that is the answer and nowhere
    /// else. The clock says what time it was, so it needs none.
    #[test]
    fn only_the_answer_of_the_relative_dial_spells_out_ago() {
        let dial = relative_dial("When?", 66, 1439);
        let lines = drawn(&dial, Mode::Relative, &relative_columns());
        let said: Vec<&String> = lines[..7]
            .iter()
            .filter(|line| line.contains("ago"))
            .collect();
        assert_eq!(said, ["   1h   06m  ago"]);
        let now = clock_columns(at(13, 44));
        let lines = drawn(&clock_dial("When?", at(13, 44)), Mode::Absolute, &now);
        assert!(
            !lines[..7].iter().any(|line| line.contains("ago")),
            "{lines:?}"
        );
    }

    /// Most corrections are minutes: the thing was twenty minutes ago, not two
    /// hours. Reading a clock starts at the hour.
    #[test]
    fn the_relative_dial_opens_on_the_minutes_and_the_clock_on_the_hour() {
        for minutes in [0, 66] {
            let dial = relative_dial("When?", minutes, 1439);
            assert_eq!(dial.column(), MINUTES_AGO);
        }
        assert_eq!(clock_dial("When?", at(13, 44)).column(), HOUR);
    }

    /// A sleep that ends before it begins is not a duration anybody can store,
    /// so the dial does not offer anything earlier.
    #[test]
    fn the_dial_cannot_reach_back_past_a_start_already_fixed() {
        let mut dial = hours_dial(0, 90);
        for _ in 0..5 {
            press(&mut dial, UP, 90);
        }
        assert_eq!(read_relative(&dial), 60, "nought and one");
        press(&mut dial, KeyCode::Right, 90);
        for _ in 0..90 {
            press(&mut dial, DOWN, 90);
            let minutes = read_relative(&dial);
            assert!((60..=90).contains(&minutes), "{minutes}");
```

In `src/prompt/dial/time.rs`, replace:

```rust
    /// Turning the hours back gives the minutes their range again.
    #[test]
    fn the_minutes_get_their_range_back_when_the_hours_come_down() {
        let furthest = 90;
        let mut dial = relative_dial(60, furthest);
        dial.column = HOURS_AGO;
        let mut settle = settling(furthest);
        assert_eq!(dial.wheels[MINUTES_AGO].count(), 31);
        dial.apply(down());
        settle(&mut dial, HOURS_AGO);
        assert_eq!(dial.value(HOURS_AGO), "0h");
        assert_eq!(dial.wheels[MINUTES_AGO].count(), 60, "all of them again");
```

with:

```rust
    #[test]
    fn minutes_that_were_rebuilt_keep_their_value_and_get_their_range_back() {
        let mut dial = hours_dial(45, 90);
        press(&mut dial, UP, 90);
        assert_eq!(read_relative(&dial), 90, "cut at the fixed start");
        press(&mut dial, KeyCode::Right, 90);
        press(&mut dial, UP, 90);
        assert_eq!(read_relative(&dial), 60, "round after thirty minutes");
        press(&mut dial, UP, 90);
        press(&mut dial, KeyCode::Left, 90);
        press(&mut dial, DOWN, 90);
        assert_eq!(read_relative(&dial), 1, "the minute it was on");
        press(&mut dial, KeyCode::Right, 90);
        press(&mut dial, DOWN, 90);
        press(&mut dial, DOWN, 90);
        assert_eq!(read_relative(&dial), 59, "all of them again");
```

In `src/prompt/dial/time.rs`, replace:

```rust
        assert_eq!(relative_dial(0, 600).switch.as_deref(), Some("clock"));
        assert_eq!(
            clock_dial(at(13, 44), at(13, 44)).switch.as_deref(),
            Some("ago")
        );
    }

    /// The dial opens on now, so it says so.
    #[test]
    fn the_dial_points_out_now_when_it_is_standing_on_it() {
        let now = at(13, 44);
        let dial = clock_dial(now, now);
        assert!(dial.is_landmark(0));
        for offset in [-2, -1, 1, 2] {
            assert!(!dial.is_landmark(offset), "offset {offset}");
```

with:

```rust
        let now = clock_columns(at(13, 44));
        for (mut dial, mode, leads_to) in [
            (relative_dial("When?", 0, 600), Mode::Relative, "tab clock"),
            (clock_dial("When?", at(13, 44)), Mode::Absolute, "tab ago"),
        ] {
            let keys = drawn(&dial, mode, &now).pop().expect("the keys");
            assert!(keys.starts_with(leads_to), "{keys}");
            let tab = KeyEvent::from(KeyCode::Tab);
            assert_eq!(dial.handle_key(&tab), DialOutcome::Switched);
```

In `src/prompt/dial/time.rs`, replace:

```rust
    /// Turning back by hand is a column at a time; one key is the way back.
    #[test]
    fn pressing_n_puts_the_dial_back_on_now() {
        let now = at(13, 44);
        let mut dial = clock_dial(at(9, 15), now);
        assert_eq!(read_clock(&dial), at(9, 15));
        dial.apply(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        assert_eq!(read_clock(&dial), now, "every column at once");
        assert!(dial.is_landmark(0), "and it says so");
    }

    /// Turn away and the mark stays on the hour you left, which is the row
    /// to turn back to.
    #[test]
    fn turning_away_leaves_the_mark_on_the_row_that_puts_it_back() {
        let now = at(13, 44);
        let mut dial = clock_dial(now, now);
        dial.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(read_clock(&dial), at(14, 44), "two in the afternoon now");
        assert!(dial.is_landmark(-1), "and one is the row above");
        assert!(!dial.is_landmark(0));
    }

    /// The mark is about the column being turned, so it moves with the
    /// cursor rather than staying on the hour.
    #[test]
    fn the_mark_moves_to_the_minutes_when_the_minutes_are_being_turned() {
        let now = at(13, 44);
        let mut dial = clock_dial(at(14, 44), now);
        assert!(dial.is_landmark(-1), "the hour it came from");
        dial.column = MINUTE;
        assert!(
            dial.is_landmark(0),
            "the minutes never moved, so theirs is the middle row"
        );
```

with:

```rust
    /// The mark is about the column being turned: turn the hour away and it
    /// stays on the hour you left, move to the minutes and it is beside them.
    #[test]
    fn the_mark_is_on_the_row_that_puts_this_column_back() {
        let now = clock_columns(at(13, 44));
        let marked = |dial: &DialState| {
            let lines = drawn(dial, Mode::Absolute, &now);
            let marks = lines[2..7].iter().map(|line| line.ends_with("  [now]"));
            marks.enumerate().find(|(_, is_marked)| *is_marked)
        };
        let mut dial = clock_dial("When?", at(13, 44));
        assert_eq!(marked(&dial), Some((2, true)), "it opens on now");
        turn(&mut dial, &[DOWN]);
        assert_eq!(read_clock(&dial), at(14, 44));
        assert_eq!(marked(&dial), Some((1, true)), "one is the row above");
        turn(&mut dial, &[KeyCode::Right]);
        assert_eq!(marked(&dial), Some((2, true)), "these never moved");
        assert_eq!(marked(&clock_dial("When?", at(9, 15))), None);
```

In `src/prompt/dial/time.rs`, replace:

```rust
    fn a_dial_opened_on_some_other_time_points_out_nothing() {
        let dial = clock_dial(at(9, 15), at(13, 44));
        for offset in -2..=2 {
            assert!(!dial.is_landmark(offset), "offset {offset}");
        }
    }

    /// Turning back to the current time brings it back.
    #[test]
    fn coming_back_to_now_points_it_out_again() {
        let now = at(13, 44);
        let mut dial = clock_dial(at(13, 42), now);
        dial.column = MINUTE;
        for _ in 0..2 {
            dial.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        }
        assert!(dial.is_landmark(0), "it is that time again");
    }

    #[test]
    fn a_time_goes_onto_the_dial_and_comes_back_unchanged() {
```

with:

```rust
    fn a_time_goes_onto_the_clock_and_comes_back_unchanged() {
```

In `src/prompt/dial/time.rs`, replace:

```rust
                assert_eq!(read_clock(&clock_dial(time, time)), time, "{hour}:{minute}");
```

with:

```rust
                assert_eq!(
                    read_clock(&clock_dial("When?", time)),
                    time,
                    "{hour}:{minute}"
                );
```

In `src/prompt/dial/time.rs`, replace:

```rust
        assert_eq!(clock_dial(at(0, 0), at(0, 0)).value(HOUR), "12");
        assert_eq!(clock_dial(at(0, 0), at(0, 0)).value(HALF), "am");
        assert_eq!(clock_dial(at(12, 0), at(12, 0)).value(HOUR), "12");
        assert_eq!(clock_dial(at(12, 0), at(12, 0)).value(HALF), "pm");
    }

    /// A plain turn is one minute and shift is five, which is the way round
    /// a correction usually wants.
    #[test]
    fn the_minutes_turn_one_at_a_time_and_leap_five_with_shift() {
        let mut dial = clock_dial(at(13, 44), at(13, 44));
        dial.column = MINUTE;
        dial.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(read_clock(&dial), at(13, 45));
        dial.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
        assert_eq!(read_clock(&dial), at(13, 50));
        dial.apply(KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT));
        assert_eq!(read_clock(&dial), at(13, 45));
```

with:

```rust
        assert_eq!(clock_columns(at(0, 0)), ["12", ": 00", "am"]);
        assert_eq!(clock_columns(at(12, 0)), ["12", ": 00", "pm"]);
```

In `src/prompt/dial/time.rs`, replace:

```rust
    fn the_half_of_the_day_never_moves_when_the_hour_passes_twelve() {
        let mut dial = clock_dial(at(11, 0), at(11, 0));
        for _ in 0..3 {
            dial.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        }
        assert_eq!(dial.value(HOUR), "2");
        assert_eq!(dial.value(HALF), "am", "and stayed where it was put");
```

with:

```rust
    fn the_half_of_the_day_moves_only_when_it_is_turned_whichever_way() {
        let mut dial = clock_dial("When?", at(11, 0));
        turn(&mut dial, &[DOWN, DOWN, DOWN]);
        assert_eq!(read_clock(&dial), at(2, 0), "past twelve and still morning");
        turn(&mut dial, &[KeyCode::Right, KeyCode::Right, DOWN]);
        assert_eq!(read_clock(&dial), at(14, 0));
        turn(&mut dial, &[UP]);
```

In `src/prompt/dial/time.rs`, replace:

```rust
    fn the_half_of_the_day_toggles_whichever_way_it_is_turned() {
        let mut dial = clock_dial(at(1, 0), at(1, 0));
        dial.column = HALF;
        dial.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(read_clock(&dial), at(13, 0));
        dial.apply(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(read_clock(&dial), at(1, 0));
```

with:

```rust
    fn a_clock_is_drawn_with_its_columns_the_mark_and_the_keys() {
        let now = clock_columns(at(13, 43));
        let mut dial = clock_dial("When?", at(13, 44));
        turn(&mut dial, &[KeyCode::Right]);
        assert_eq!(
            drawn(&dial, Mode::Absolute, &now),
            [
                "When?",
                "",
                "  11 : 42",
                "  12 : 43       [now]",
                "   1 : 44   pm",
                "   2 : 45   am",
                "   3 : 46",
                "     ────",
                "",
                "←/→ h/l a/d column · ↑/↓ j/k w/s turn · shift leaps",
                "tab ago · n [now] · Enter set · Esc home",
            ]
        );
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib prompt::dial`

Expected: FAIL. It does not compile: `cannot find struct, variant or union type
'Frame' in this scope` among the errors.

- [ ] **Step 3: Write the frame**

In `src/prompt/dial/mod.rs`, replace:

```rust
//! The time dial: three turning columns instead of a typed time.
//!
//! A parent at 3am has one hand free and is not going to type "1:44 pm". The
//! dial is the phone's time picker in a terminal: an hour, a minute and a
//! half of the day, each turned with the arrow keys, each showing the values
//! either side of the one chosen so it reads as a wheel rather than a number.
//!
//! It is one component used everywhere a time is asked for, so a fix here is
//! a fix in all of them. [`model`] decides what keys do and [`draw`] turns that
//! into lines. The form that asks reads the keys and shows the lines.
```

with:

```rust
//! Answers that are turned instead of typed: a time, and how much milk.
//!
//! Somebody at 3am has one hand free and is not going to type "1:44 pm". A dial
//! is a phone's time picker in a terminal: a row of columns, each showing the
//! values around the one chosen.
//!
//! The columns, what a key does to them and how they are drawn are the
//! `avandar-tui-kit` dial's. What they count is in [`time`]. What is here is the
//! frame a dial is shown in: room around the columns, the lit one, the mark on
//! the current time, and two rows that say which keys there are.
use avandar_tui_kit::widgets::style::truncate_to_width;
use ratatui::text::{Line, Span};

use crate::theme::{Theme, Tone};
```

In `src/prompt/dial/mod.rs`, replace:

```rust
pub mod wheel;
```

with:

```rust
pub mod wheel;

/// How far the columns sit from the edge.
const INDENT: &str = "  ";
/// The rows of the columns, with the rule under them. They end what a dial
/// draws.
const NUM_DIAL_ROWS: usize = 6;
/// How far from the chosen values a row can be.
const REACH: i32 = 2;
/// How to leave, on a line of its own so neither has to be cut to fit.
const LEAVING: &str = "Enter set · Esc home";

/// What a dial shows besides its columns.
pub(super) struct Frame<'a> {
    /// The row to point out, counted from the chosen one, and what to call it.
    pub mark: Option<(i32, &'a str)>,
    /// How to turn the columns.
    pub turning: &'a str,
    /// What else there is to press, before Enter and Esc.
    pub more_keys: &'a str,
}

impl Frame<'_> {
    /// The lines of a dial with this around them.
    pub fn to_lines(
        &self,
        mut dial: Vec<Line<'static>>,
        width: u16,
        theme: Theme,
    ) -> Vec<Line<'static>> {
        let mut rows = dial.split_off(dial.len().saturating_sub(NUM_DIAL_ROWS));
        light_focus(&mut rows, theme);
        self.point_out(&mut rows, theme);
        for row in &mut rows {
            row.spans.insert(0, Span::raw(INDENT));
        }
        let leaving = format!("{}{LEAVING}", self.more_keys);
        let hints = [self.turning, &leaving].map(|hint| {
            let shown = truncate_to_width(hint, usize::from(width).saturating_sub(1));
            theme.line(Tone::Muted, shown)
        });
        let mut lines = dial;
        lines.push(Line::default());
        lines.extend(rows);
        lines.push(Line::default());
        lines.extend(hints);
        lines
    }

    /// Writes the mark after the columns, so that pointing a row out never
    /// shifts them.
    ///
    /// It recedes with the row it is on. Left bright on a row whose numbers have
    /// gone quiet, it would be the loudest thing on the screen while being the
    /// least important one.
    fn point_out(&self, rows: &mut [Line<'static>], theme: Theme) {
        let Some((offset, label)) = self.mark else {
            return;
        };
        let tone = match offset {
            0 => Tone::Accent,
            -1 | 1 => Tone::Muted,
            _ => Tone::Faint,
        };
        let row = usize::try_from(offset + REACH).ok();
        if let Some(row) = row.and_then(|row| rows.get_mut(row)) {
            row.spans.push(Span::raw("  "));
            row.spans
                .push(Span::styled(label.to_owned(), theme.style(tone)));
        }
    }
}

/// Lights the value of the column that the keys turn, and the rule under it.
/// The other values stay readable, and the rule says it without color.
fn light_focus(rows: &mut [Line<'static>], theme: Theme) {
    let Some((rule, rows)) = rows.split_last_mut() else {
        return;
    };
    let Some((blank, focus)) = rule.spans.split_first_mut() else {
        return;
    };
    for span in &mut *focus {
        span.style = theme.style(Tone::Selected);
    }
    let start = blank.width();
    let end = start + focus.iter().map(Span::width).sum::<usize>();
    let values = rows.iter_mut().rev().nth(REACH.unsigned_abs() as usize);
    let mut place = 0;
    for span in values.into_iter().flat_map(|row| &mut row.spans) {
        let is_focused = (start..end).contains(&place);
        let tone = if is_focused {
            Tone::Selected
        } else {
            Tone::Value
        };
        place += span.width();
        if !span.content.trim().is_empty() {
            span.style = theme.style(tone);
        }
    }
}
```

- [ ] **Step 4: Count time on the toolkit's wheels**

In `src/prompt/dial/time.rs`, replace:

```rust

use super::model::Dial;
use super::wheel::Wheel;
use crate::domain::clock::TimeOfDay;
```

with:

```rust
use avandar_tui_kit::widgets::{
    input::{DialLandmark, DialState, Wheel},
    style::WidthLimit,
};
use ratatui::text::Line;

use super::{Frame, REACH};
use crate::{domain::clock::TimeOfDay, theme::Theme};
```

In `src/prompt/dial/time.rs`, replace:

```rust

// -- Saying it as how long ago ----------------------------------------------
```

with:

```rust

/// The key that puts every column back on now at once.
///
/// It has no places to turn to: whoever asks builds the dial again, on the
/// instant the key was pressed rather than on a minute of it.
fn create_landmark() -> DialLandmark {
    DialLandmark {
        label: NOW.to_owned(),
        positions: Vec::new(),
    }
}

/// The dial in its frame, with the current time marked.
///
/// `now` is what each column reads then. The mark is asked of the column being
/// turned and no other: it says where to turn this column back to, and there is
/// hardly ever a row that is the current time in every column.
pub(crate) fn to_lines(
    dial: &DialState,
    mode: Mode,
    now: &[String],
    width: u16,
    theme: Theme,
) -> Vec<Line<'static>> {
    let wheel = dial.wheels().get(dial.column());
    let wanted = now.get(dial.column()).map(String::as_str);
    let shows_now = |offset: &i32| wheel.and_then(|wheel| wheel.label_at(*offset)) == wanted;
    let frame = Frame {
        mark: (-REACH..=REACH).find(shows_now).map(|offset| (offset, NOW)),
        turning: "←/→ h/l a/d column · ↑/↓ j/k w/s turn · shift leaps",
        // Tab is named by where it leads.
        more_keys: match mode {
            Mode::Relative => "tab clock · n [now] · ",
            Mode::Absolute => "tab ago · n [now] · ",
        },
    };
    let lines = dial.to_lines(WidthLimit::Cells(width.saturating_sub(2)), &theme.shared());
    frame.to_lines(lines, width, theme)
}

// -- Saying it as how long ago ----------------------------------------------
```

In `src/prompt/dial/time.rs`, replace:

```rust
pub(crate) fn relative_dial(minutes: i64, furthest: i64) -> Dial {
    let hours = (minutes / 60).min(furthest / 60);
    Dial::new(vec![
        hours_wheel(furthest, hours),
        minutes_wheel(allowed(hours, furthest), minutes % 60),
    ])
```

with:

```rust
pub(crate) fn relative_dial(label: &str, minutes: i64, furthest: i64) -> DialState {
    let hours = (minutes / 60).min(furthest / 60);
    let wheels = vec![
        hours_wheel(furthest, hours),
        minutes_wheel(allowed(hours, furthest), minutes % 60),
    ];
```

In `src/prompt/dial/time.rs`, replace:

```rust
    .opening_on(MINUTES_AGO)
    .marking(NOW, vec![hour_label(0), minute_label(0)])
    .reading(AGO)
    .switching_to("clock")
```

with:

```rust
    DialState::new(label, wheels)
        .with_column(MINUTES_AGO)
        .with_landmark(create_landmark())
        .with_trailing(AGO)
        .with_switch()
}

/// What the relative dial reads now.
pub(crate) fn relative_columns() -> Vec<String> {
    vec![hour_label(0), minute_label(0)]
```

In `src/prompt/dial/time.rs`, replace:

```rust
    Wheel::new(
        (0..=furthest / 60).rev().map(hour_label).collect(),
        usize::try_from(furthest / 60 - standing).unwrap_or_default(),
        1,
        "",
    )
    .holding()
```

with:

```rust
    let labels = (0..=furthest / 60).rev().map(hour_label).collect();
    let wheel = Wheel::new(labels).with_ends().with_gap(3);
    standing_on(wheel, &hour_label(standing))
```

In `src/prompt/dial/time.rs`, replace:

```rust
    Wheel::new(
        (0..=most).rev().map(minute_label).collect(),
        usize::try_from(most - standing.min(most)).unwrap_or_default(),
        MINUTE_LEAP,
        "   ",
    )
}

/// Keeps the minutes within what the hours have left.
```

with:

```rust
    let labels = (0..=most).rev().map(minute_label).collect();
    let wheel = Wheel::new(labels).with_leap(MINUTE_LEAP);
    standing_on(wheel, &minute_label(standing.min(most)))
}

/// Every wheel is built around a value it has.
fn standing_on(mut wheel: Wheel, label: &str) -> Wheel {
    wheel.stand_on_label(label);
    wheel
}

/// Keeps the minutes within what the hours have left, after a column was
/// turned.
```

In `src/prompt/dial/time.rs`, replace:

```rust
pub(crate) fn settling(furthest: i64) -> impl FnMut(&mut Dial, usize) {
    move |dial, column| {
        if column != HOURS_AGO {
            return;
        }
        let hours = read_number(dial.value(HOURS_AGO));
        let held = read_number(dial.value(MINUTES_AGO));
        if let Some(wheel) = dial.wheels.get_mut(MINUTES_AGO) {
            *wheel = minutes_wheel(allowed(hours, furthest), held);
        }
```

with:

```rust
pub(crate) fn settle(dial: &mut DialState, column: usize, furthest: i64) {
    if column == HOURS_AGO {
        let hours = read_number(value(dial, HOURS_AGO));
        let held = read_number(value(dial, MINUTES_AGO));
        dial.replace_wheel(MINUTES_AGO, minutes_wheel(allowed(hours, furthest), held));
```

In `src/prompt/dial/time.rs`, replace:

```rust
pub(crate) fn read_relative(dial: &Dial) -> i64 {
    read_number(dial.value(HOURS_AGO)) * 60 + read_number(dial.value(MINUTES_AGO))
}

/// The digits in a label such as `2h` or `05m`.
fn read_number(label: &str) -> i64 {
    label
        .trim_end_matches(|glyph: char| !glyph.is_ascii_digit())
```

with:

```rust
pub(crate) fn read_relative(dial: &DialState) -> i64 {
    read_number(value(dial, HOURS_AGO)) * 60 + read_number(value(dial, MINUTES_AGO))
}

/// What a column is standing on.
fn value(dial: &DialState, column: usize) -> &str {
    dial.wheels().get(column).map_or("", Wheel::label)
}

/// The digits in a label such as `2h`, `05m` or `: 44`.
fn read_number(label: &str) -> i64 {
    label
        .trim_matches(|glyph: char| !glyph.is_ascii_digit())
```

In `src/prompt/dial/time.rs`, replace:

```rust
/// One function, so the labels a wheel is built from and the labels a
/// landmark is matched against can never disagree about how to write half
/// past one.
fn columns_of(time: TimeOfDay) -> [String; 3] {
    let (hour, afternoon) = split(time);
    [
        hour.to_string(),
        format!("{:02}", time.minute),
        if afternoon { "pm" } else { "am" }.to_owned(),
    ]
```

with:

```rust
/// One function, so where a wheel stands and which row is marked as now can
/// never disagree about how to write half past one.
pub(crate) fn clock_columns(time: TimeOfDay) -> Vec<String> {
    let (hour, afternoon) = split(time);
    vec![
        hour.to_string(),
        clock_minute_label(time.minute),
        if afternoon { "pm" } else { "am" }.to_owned(),
    ]
}

fn clock_minute_label(minute: i8) -> String {
    format!(": {minute:02}")
```

In `src/prompt/dial/time.rs`, replace:

```rust
/// The three wheels, standing at a time, pointing out the current one.
pub(crate) fn clock_dial(time: TimeOfDay, now: TimeOfDay) -> Dial {
    let (hour, afternoon) = split(time);
    Dial::new(vec![
        Wheel::new(
            (1..=12).map(|hour| hour.to_string()).collect(),
            usize::try_from(hour - 1).unwrap_or_default(),
            1,
            "",
        ),
        Wheel::new(
            (0..60).map(|minute| format!("{minute:02}")).collect(),
            usize::try_from(time.minute).unwrap_or_default(),
            MINUTE_LEAP,
            " : ",
        ),
        Wheel::new(
            vec!["am".to_owned(), "pm".to_owned()],
            usize::from(afternoon),
            1,
            "   ",
        ),
    ])
    .marking(NOW, columns_of(now).to_vec())
    .switching_to("ago")
```

with:

```rust
/// The three wheels, standing at a time.
pub(crate) fn clock_dial(label: &str, time: TimeOfDay) -> DialState {
    let hours = (1..=12).map(|hour| hour.to_string()).collect();
    let minutes = (0..60).map(clock_minute_label).collect();
    let halves = vec!["am".to_owned(), "pm".to_owned()];
    let wheels = [
        Wheel::new(hours).with_gap(1),
        Wheel::new(minutes).with_leap(MINUTE_LEAP).with_gap(3),
        Wheel::new(halves),
    ];
    let wheels = wheels.into_iter().zip(clock_columns(time));
    let wheels = wheels.map(|(wheel, column)| standing_on(wheel, &column));
    DialState::new(label, wheels.collect())
        .with_landmark(create_landmark())
        .with_switch()
```

In `src/prompt/dial/time.rs`, replace:

```rust
pub(crate) fn read_clock(dial: &Dial) -> TimeOfDay {
    let hour: i8 = dial.value(HOUR).parse().unwrap_or(12);
    let minute: i8 = dial.value(MINUTE).parse().unwrap_or_default();
    let hour = match (hour, dial.value(HALF)) {
```

with:

```rust
pub(crate) fn read_clock(dial: &DialState) -> TimeOfDay {
    let hour = i8::try_from(read_number(value(dial, HOUR))).unwrap_or(12);
    let minute = i8::try_from(read_number(value(dial, MINUTE))).unwrap_or_default();
    let hour = match (hour, value(dial, HALF)) {
```

- [ ] **Step 5: Keep the exact time over them**

In `src/prompt/flow/time.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
use avandar_tui_kit::widgets::input::{DialOutcome, DialState};
use crossterm::event::KeyEvent;
use ratatui::text::Line;
```

In `src/prompt/flow/time.rs`, replace:

```rust
    prompt::dial::{
        self,
        model::{Dial, DialAction},
        time::{Mode, Opening},
    },
    theme::Theme,
```

with:

```rust
    prompt::dial::time::{self, Mode, Opening},
    theme::{Theme, Tone},
```

In `src/prompt/flow/time.rs`, replace:

```rust
    dial: Dial,
```

with:

```rust
    dial: DialState,
```

In `src/prompt/flow/time.rs`, replace:

```rust
        let dial = create_dial(&calendar, opening.at, now, opening.mode, opening.not_before);
```

with:

```rust
        let dial = create_dial("", &calendar, opening, now);
```

In `src/prompt/flow/time.rs`, replace:

```rust
        if let Some(event) = navigation(key, self.dial.column == 0, true) {
            return event;
        }
        if key.kind == KeyEventKind::Press
            && !key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('n' | 'N'))
        {
            self.at = now;
            self.recorded = Some(now);
            self.floating_now = false;
            self.refresh(now);
            return ControlEvent::Stay;
        }
        self.refresh(now);
        match self.dial.apply(key) {
            DialAction::Submit => ControlEvent::Accept,
            DialAction::Cancel => ControlEvent::Cancel,
            DialAction::Stay => ControlEvent::Stay,
            DialAction::Jumped => {
                self.at = now;
```

with:

```rust
        if let Some(event) = navigation(key, self.dial.column() == 0, true) {
            return event;
        }
        self.refresh(now);
        match self.dial.handle_key(&key) {
            DialOutcome::Submitted => ControlEvent::Accept,
            DialOutcome::Cancelled => ControlEvent::Cancel,
            DialOutcome::Jumped => {
                self.at = now;
                self.recorded = Some(now);
```

In `src/prompt/flow/time.rs`, replace:

```rust
            DialAction::Switched => {
```

with:

```rust
            DialOutcome::Switched => {
```

In `src/prompt/flow/time.rs`, replace:

```rust
                self.dial = create_dial(
                    &self.calendar,
                    self.effective_at(now),
                    now,
                    self.mode,
                    self.not_before,
                );
                ControlEvent::Stay
            }
            DialAction::Turned(column) => {
```

with:

```rust
                self.dial = create_dial("", &self.calendar, self.opening(now), now);
                ControlEvent::Stay
            }
            DialOutcome::Turned { column } => {
```

In `src/prompt/flow/time.rs`, replace:

```rust
            }
        }
```

with:

```rust
            }
            _ => ControlEvent::Stay,
        }
```

In `src/prompt/flow/time.rs`, replace:

```rust
                dial::time::settling(dial::time::furthest_back(now, self.not_before))(
                    &mut self.dial,
                    column,
                );
                now - dial::time::read_relative(&self.dial) as f64 * 60.0
            }
            Mode::Absolute => {
                let time = dial::time::read_clock(&self.dial);
```

with:

```rust
                let furthest = time::furthest_back(now, self.not_before);
                time::settle(&mut self.dial, column, furthest);
                now - time::read_relative(&self.dial) as f64 * 60.0
            }
            Mode::Absolute => {
                let time = time::read_clock(&self.dial);
```

In `src/prompt/flow/time.rs`, replace:

```rust
    fn refresh(&mut self, now: f64) {
        let column = self.dial.column;
        self.dial = create_dial(
            &self.calendar,
            self.effective_at(now),
            now,
            self.mode,
            self.not_before,
        )
        .opening_on(column);
```

with:

```rust
    /// What a dial that shows the answer as it is now opens on.
    const fn opening(&self, now: f64) -> Opening {
        Opening {
            at: self.effective_at(now),
            mode: self.mode,
            not_before: self.not_before,
        }
    }

    fn refresh(&mut self, now: f64) {
        let column = self.dial.column();
        self.dial = create_dial("", &self.calendar, self.opening(now), now).with_column(column);
```

In `src/prompt/flow/time.rs`, replace:

```rust
    pub fn render(&self, label: &str, now: f64, width: u16, theme: Theme) -> Vec<String> {
        let dial = create_dial(&self.calendar, self.effective_at(now), now, self.mode, None)
            .opening_on(self.dial.column);
        let mut lines = dial::draw::render(label, &dial, width, theme);
        for line in &mut lines {
            *line = line.replace("Esc back", "Esc home");
        }
        if let Err(error) = self.value(now) {
            lines.push(theme.warning(&error.to_string()));
```

with:

```rust
    pub fn to_lines(&self, label: &str, now: f64, width: u16, theme: Theme) -> Vec<Line<'static>> {
        let opening = Opening {
            not_before: None,
            ..self.opening(now)
        };
        let dial = create_dial(label, &self.calendar, opening, now).with_column(self.dial.column());
        let read_now = match self.mode {
            Mode::Relative => time::relative_columns(),
            Mode::Absolute => time::clock_columns(self.calendar.time_of_day(now)),
        };
        let mut lines = time::to_lines(&dial, self.mode, &read_now, width, theme);
        if let Err(error) = self.value(now) {
            lines.push(theme.line(Tone::Warning, error.to_string()));
```

In `src/prompt/flow/time.rs`, replace:

```rust
fn create_dial(
    calendar: &Calendar,
    at: f64,
    now: f64,
    mode: Mode,
    not_before: Option<f64>,
) -> Dial {
    match mode {
        Mode::Relative => {
            let furthest = dial::time::furthest_back(now, not_before);
            dial::time::relative_dial(dial::time::ago(now, at).min(furthest), furthest)
        }
        Mode::Absolute => {
            dial::time::clock_dial(calendar.time_of_day(at), calendar.time_of_day(now))
        }
```

with:

```rust
fn create_dial(label: &str, calendar: &Calendar, opening: Opening, now: f64) -> DialState {
    match opening.mode {
        Mode::Relative => {
            let furthest = time::furthest_back(now, opening.not_before);
            let minutes = time::ago(now, opening.at).min(furthest);
            time::relative_dial(label, minutes, furthest)
        }
        Mode::Absolute => time::clock_dial(label, calendar.time_of_day(opening.at)),
```

In `src/prompt/flow/view.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
use ratatui::text::Line;
```

In `src/prompt/flow/view.rs`, replace:

```rust
                let rows = choice.to_lines(room, &theme.shared());
                rows.iter().map(|line| theme.paint_line(line)).collect()
            }
            Control::Text(field) => painted(field, size.0, theme),
            Control::Measurement(measurement) => painted(measurement.field(), size.0, theme),
            Control::Time(time) => time.render(&self.label, now, size.0, theme),
```

with:

```rust
                paint(&choice.to_lines(room, &theme.shared()), theme)
            }
            Control::Text(field) => paint(&field.to_lines(size.0, theme), theme),
            Control::Measurement(measurement) => {
                paint(&measurement.field().to_lines(size.0, theme), theme)
            }
            Control::Time(time) => paint(&time.to_lines(&self.label, now, size.0, theme), theme),
```

In `src/prompt/flow/view.rs`, replace:

```rust
/// A field as painted lines, which is what the other controls draw.
fn painted(field: &Field, width: u16, theme: Theme) -> Vec<String> {
    let lines = field.to_lines(width, theme);
```

with:

```rust
/// The lines of a control as painted text, which is what the others draw.
fn paint(lines: &[Line<'_>], theme: Theme) -> Vec<String> {
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib prompt::dial && cargo test --test form_values`

Expected: PASS, 86 tests.

- [ ] **Step 7: Commit**

```sh
git add src
git commit -m "refactor: turn times on the toolkit's dial"
```

### Task 3: The amount dial

**Files:**

- Create: `src/prompt/dial/amount.rs`
- Change: `src/prompt/dial/mod.rs`, `src/prompt/flow/volume.rs`,
  `src/prompt/flow/view.rs`
- Delete: `src/prompt/dial/volume.rs`, `src/prompt/dial/wheel.rs`,
  `src/prompt/dial/model.rs`, `src/prompt/dial/draw.rs`
- Test: `src/tui/draw/mod.rs`, `tests/form_values.rs`, `tests/form_pump.rs`

- [ ] **Step 1: Write the failing tests**

Create `src/prompt/dial/amount.rs`:

```rust
//! The dial, configured to answer an amount and the units it is in.
//!
//! One wheel, and Tab for the units. The units were never a separate thing to
//! decide: "how much" is one answer with a number and a unit in it, and asking
//! twice made somebody confirm a choice they had already made.

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    const DOWN: KeyEvent = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
    const LEAP_DOWN: KeyEvent = KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT);
    const LEAP_UP: KeyEvent = KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT);
    const TAB: KeyEvent = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);

    /// A dial for a bottle, which is never empty.
    fn dial_at(units: Units, amount: f64) -> AmountDialState {
        let millilitres = format::convert(amount, units, Units::Ml);
        create_dial("How much?", opening_scale(units), millilitres, 1)
    }

    /// What the dial shows on the row that answers, after these keys.
    fn shown_after(dial: &mut AmountDialState, keys: &[KeyEvent]) -> String {
        for key in keys {
            let _ = dial.handle_key(key);
        }
        let lines = to_lines(dial, 60, Theme::dark(false));
        lines[4].to_string().trim().to_owned()
    }

    #[test]
    fn every_scale_reaches_the_same_largest_bottle() {
        for scale in &SCALES {
            let largest = format::convert(scale.amount(scale.most), scale.units, Units::Ml);
            assert!((largest - 710.0).abs() <= 1.0, "{}: {largest}", scale.name);
        }
        assert_eq!(shown_after(&mut dial_at(Units::Ml, 9e3), &[]), "710  ml");
        let mut ounces = dial_at(Units::Oz, 100.0);
        assert_eq!(shown_after(&mut ounces, &[]), "24.00  oz (0.25 steps)");
        assert_eq!(shown_after(&mut ounces, &[DOWN]), "24.00  oz (0.25 steps)");
    }

    #[test]
    fn millilitres_turn_one_at_a_time_and_leap_five() {
        let mut dial = dial_at(Units::Ml, 60.0);
        assert_eq!(shown_after(&mut dial, &[DOWN]), "61  ml");
        assert_eq!(shown_after(&mut dial, &[LEAP_DOWN]), "66  ml");
        assert_eq!(shown_after(&mut dial, &[LEAP_UP]), "61  ml");
        assert_eq!(read(&dial, 1), (Units::Ml, 61.0));
    }

    /// A quarter or a tenth plainly, and a whole ounce with shift.
    #[test]
    fn ounces_turn_by_quarters_or_tenths_and_leap_a_whole_one() {
        let mut dial = dial_at(Units::Oz, 2.0);
        assert_eq!(shown_after(&mut dial, &[DOWN]), "2.25  oz (0.25 steps)");
        let leapt = shown_after(&mut dial, &[LEAP_DOWN]);
        assert_eq!(leapt, "3.25  oz (0.25 steps)");
        let _ = shown_after(&mut dial, &[LEAP_UP, LEAP_UP]);
        let fine = shown_after(&mut dial, &[TAB, DOWN]);
        assert_eq!(fine, "1.30  oz (0.1 steps)");
        let leapt = shown_after(&mut dial, &[LEAP_DOWN]);
        assert_eq!(leapt, "2.30  oz (0.1 steps)");
        assert_eq!(read(&dial, 1), (Units::Oz, 2.3), "not 2.3000000000000003");
    }

    #[test]
    fn tab_goes_through_the_scales_and_says_where_it_leads() {
        let mut dial = dial_at(Units::Ml, 60.0);
        let keys = |dial: &AmountDialState| {
            let lines = to_lines(dial, 60, Theme::dark(false));
            lines.last().map(ToString::to_string).unwrap_or_default()
        };
        assert_eq!(keys(&dial), "tab oz · Enter set · Esc home");
        assert_eq!(shown_after(&mut dial, &[TAB]), "2.00  oz (0.25 steps)");
        assert_eq!(keys(&dial), "tab 0.1 steps · Enter set · Esc home");
        assert_eq!(shown_after(&mut dial, &[TAB]), "2.00  oz (0.1 steps)");
        assert_eq!(keys(&dial), "tab ml · Enter set · Esc home");
        assert_eq!(shown_after(&mut dial, &[TAB]), "60  ml");
    }

    #[test]
    fn zero_is_on_the_wheel_only_where_it_is_an_answer() {
        for units in [Units::Ml, Units::Oz] {
            let scale = opening_scale(units);
            let smallest = [0, 1].map(|least| read(&create_dial("", scale, 0.0, least), least).1);
            let [nothing, one_notch] = smallest;
            assert!(nothing.abs() < f64::EPSILON, "zero can be pumped");
            assert!(one_notch > 0.0, "but it cannot be drunk");
        }
    }
}
```

In `src/prompt/dial/mod.rs`, replace:

```rust

pub mod draw;
```

with:

```rust

pub mod amount;
pub mod draw;
```

In `tests/form_values.rs`, replace:

```rust
    let mut volume = VolumeState::create_volume(Units::Ml, Some(90.125), 1.0);
    volume.apply(press(KeyCode::Right));
    volume.apply(press(KeyCode::Up));
```

with:

```rust
    let mut volume = VolumeState::create_volume(Units::Ml, Some(90.125), 1.0);
    volume.apply(press(KeyCode::Tab));
```

In `tests/form_values.rs`, replace:

```rust
    assert!((amount - 90.125 / 29.573_529_562_5).abs() < 1e-9);
    volume.apply(press(KeyCode::Down));
```

with:

```rust
    assert!((amount - 90.125 / 29.573_529_562_5).abs() < 1e-9);
    volume.apply(press(KeyCode::Tab));
    assert_eq!(volume.value(), (Units::Oz, 3.0), "the step that is shown");
    volume.apply(press(KeyCode::Tab));
```

In `tests/form_values.rs`, replace:

```rust
    volume.apply(press(KeyCode::Right));
    volume.apply(press(KeyCode::Up));
    volume.apply(press(KeyCode::Down));
```

with:

```rust
    volume.apply(press(KeyCode::BackTab));
    assert_eq!(volume.value().0, Units::Ml);
    volume.apply(press(KeyCode::Tab));
```

In `tests/form_values.rs`, replace:

```rust
    volume.apply(press(KeyCode::Right));
    volume.apply(press(KeyCode::Down));
    volume.apply(press(KeyCode::Down));
    volume.apply(press(KeyCode::Left));
```

with:

```rust
    volume.apply(press(KeyCode::Tab));
    volume.apply(press(KeyCode::BackTab));
```

In `tests/form_pump.rs`, replace:

```rust
    press(&mut form, KeyCode::Right);
    press(&mut form, KeyCode::Up);
```

with:

```rust
    press(&mut form, KeyCode::Tab);
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib prompt::dial::amount`

Expected: FAIL. It does not compile: `cannot find function 'create_dial' in this
scope` among the errors.

- [ ] **Step 3: Count milk in three scales**

In `src/prompt/dial/amount.rs`, replace:

```rust
//! twice made somebody confirm a choice they had already made.
```

with:

```rust
//! twice made somebody confirm a choice they had already made.
use avandar_tui_kit::widgets::{
    input::{AmountDialState, AmountNotch, AmountUnit},
    style::WidthLimit,
};
use ratatui::text::Line;

use super::Frame;
use crate::{cli::Units, render::format, theme::Theme};

/// One way of counting milk: the units, and how far apart the notches are.
struct Scale {
    units: Units,
    /// What the dial says after the amount.
    name: &'static str,
    /// What Tab is called where it leads here.
    switch: &'static str,
    /// How much one notch is.
    step: f64,
    /// The largest amount, in notches.
    most: u32,
    /// How many notches a shifted turn is.
    leap: usize,
    decimals: usize,
}

/// The scales, in the order Tab goes through them.
///
/// Millilitres are whole numbers and leap five. Ounces are quarters, or tenths,
/// and leap a whole ounce in both. All of them end at the same bottle, so that
/// changing the units near the top does not quietly cap the amount. A test
/// holds them together.
const SCALES: [Scale; 3] = [
    Scale {
        units: Units::Ml,
        name: "ml",
        switch: "ml",
        step: 1.0,
        most: 710,
        leap: 5,
        decimals: 0,
    },
    Scale {
        units: Units::Oz,
        name: "oz (0.25 steps)",
        switch: "oz",
        step: 0.25,
        most: 96,
        leap: 4,
        decimals: 2,
    },
    Scale {
        units: Units::Oz,
        name: "oz (0.1 steps)",
        switch: "0.1 steps",
        step: 0.1,
        most: 240,
        leap: 10,
        decimals: 2,
    },
];

impl Scale {
    /// What the wheel shows this many notches up from nothing.
    fn label(&self, position: u32) -> String {
        let amount = f64::from(position) * self.step;
        format!("{amount:.*}", self.decimals)
    }

    /// The amount the wheel shows there. It is read off the label, so that nine
    /// quarters or three tenths are the decimal somebody saw.
    fn amount(&self, position: u32) -> f64 {
        self.label(position).parse().unwrap_or_default()
    }

    /// The notches from `least` up, which is what leaves zero out.
    fn create_unit(&self, least: u32) -> AmountUnit {
        let notches = (least..=self.most).map(|position| AmountNotch {
            label: self.label(position),
            amount: format::convert(self.amount(position), self.units, Units::Ml),
        });
        AmountUnit {
            name: self.name.to_owned(),
            notches: notches.collect(),
            leap: self.leap,
        }
    }
}

/// The scale an amount in these units opens on.
pub(crate) const fn opening_scale(units: Units) -> usize {
    match units {
        Units::Ml => 0,
        Units::Oz => 1,
    }
}

/// The dial on one of the scales, standing nearest this many millilitres.
pub(crate) fn create_dial(
    label: &str,
    scale: usize,
    millilitres: f64,
    least: u32,
) -> AmountDialState {
    let units = SCALES.iter().map(|scale| scale.create_unit(least));
    AmountDialState::new(label, units.collect(), scale, millilitres)
}

/// Which units the dial is standing on.
pub(crate) const fn read_units(dial: &AmountDialState) -> Units {
    SCALES[dial.unit()].units
}

/// The units and the amount the dial shows, when its first notch is `least`.
pub(crate) fn read(dial: &AmountDialState, least: u32) -> (Units, f64) {
    let position = u32::try_from(dial.notch()).unwrap_or(u32::MAX);
    let scale = &SCALES[dial.unit()];
    (scale.units, scale.amount(position.saturating_add(least)))
}

/// The dial in its frame, with Tab named by where it leads.
pub(crate) fn to_lines(dial: &AmountDialState, width: u16, theme: Theme) -> Vec<Line<'static>> {
    let following = &SCALES[(dial.unit() + 1) % SCALES.len()];
    let frame = Frame {
        mark: None,
        turning: "↑/↓ j/k w/s turn · shift leaps",
        more_keys: &format!("tab {} · ", following.switch),
    };
    let lines = dial.to_lines(WidthLimit::Cells(width.saturating_sub(2)), &theme.shared());
    frame.to_lines(lines, width, theme)
}
```

- [ ] **Step 4: Keep the exact amount over them**

In `src/prompt/flow/volume.rs`, replace:

```rust
use super::{ControlEvent, view::navigation};
use crate::{
    cli::Units,
    prompt::dial::{
        self,
        model::{Dial, DialAction},
    },
    render::format,
    theme::Theme,
};
use crossterm::event::KeyEvent;

/// A retained amount, canonical in millilitres and displayed in chosen units.
pub struct VolumeState {
    millilitres: f64,
    source_amount: (Units, f64),
    units: Units,
    minimum: i32,
    fine: bool,
    dial: Dial,
```

with:

```rust
use avandar_tui_kit::widgets::input::{AmountDialOutcome, AmountDialState};
use crossterm::event::KeyEvent;
use ratatui::text::Line;

use super::{ControlEvent, view::navigation};
use crate::{cli::Units, prompt::dial::amount, render::format, theme::Theme};

/// The amount a dial opens on when nothing is known: a small bottle.
const USUAL: (Units, f64) = (Units::Ml, 60.0);

/// An amount with its units, as it was given or as somebody turned it.
pub struct VolumeState {
    /// The answer before the units were changed, in the units it was given in.
    source: (Units, f64),
    /// The first notch: 1 where zero is not an answer.
    least: u32,
    /// Whether the answer is the notch that is shown, and not `source`.
    is_as_shown: bool,
    dial: AmountDialState,
```

In `src/prompt/flow/volume.rs`, replace:

```rust
    /// Builds the existing two-column dial, retaining unrounded input amounts.
    #[must_use]
    pub fn create_volume(units: Units, amount: Option<f64>, minimum: f64) -> Self {
        let millilitres = amount.map_or(60.0, |amount| format::convert(amount, units, Units::Ml));
        let minimum = i32::from(minimum > 0.0);
        let dial = dial::volume::create_dial(
            units,
            format::convert(millilitres, Units::Ml, units),
            minimum,
            false,
        );
        Self {
            millilitres,
            source_amount: amount.map_or((Units::Ml, 60.0), |amount| (units, amount)),
            units,
            minimum,
            fine: false,
            dial,
```

with:

```rust
    /// Opens a dial without rounding the amount to a notch.
    #[must_use]
    pub fn create_volume(units: Units, amount: Option<f64>, minimum: f64) -> Self {
        let source = amount.map_or(USUAL, |amount| (units, amount));
        let least = u32::from(minimum > 0.0);
        let millilitres = format::convert(source.1, source.0, Units::Ml);
        Self {
            source,
            least,
            is_as_shown: false,
            dial: amount::create_dial("", amount::opening_scale(units), millilitres, least),
```

In `src/prompt/flow/volume.rs`, replace:

```rust
        if let Some(event) = navigation(key, self.dial.column == 0, true) {
            return event;
        }
        match self.dial.apply(key) {
            DialAction::Submit => ControlEvent::Accept,
            DialAction::Cancel => ControlEvent::Cancel,
            DialAction::Turned(1) => {
                self.units = dial::volume::read_units(&self.dial);
                self.rebuild_dial(1);
                ControlEvent::Stay
            }
            DialAction::Switched => {
                self.fine = !self.fine;
                self.rebuild_dial(self.dial.column);
                self.source_amount = dial::volume::read(&self.dial);
                self.millilitres = format::convert(self.source_amount.1, self.units, Units::Ml);
                ControlEvent::Stay
            }
            DialAction::Turned(_) => {
                self.source_amount = dial::volume::read(&self.dial);
                self.millilitres = format::convert(self.source_amount.1, self.units, Units::Ml);
                ControlEvent::Stay
            }
            _ => ControlEvent::Stay,
        }
    }

    /// Keeps the exact answer while rebuilding the visible notches.
    fn rebuild_dial(&mut self, column: usize) {
        self.dial = dial::volume::create_dial(self.units, self.value().1, self.minimum, self.fine)
            .opening_on(column);
```

with:

```rust
        if let Some(event) = navigation(key, true, true) {
            return event;
        }
        let scale = self.dial.unit();
        let units = amount::read_units(&self.dial);
        match self.dial.handle_key(&key) {
            AmountDialOutcome::Submitted => return ControlEvent::Accept,
            AmountDialOutcome::Cancelled => return ControlEvent::Cancel,
            AmountDialOutcome::Changed if scale == self.dial.unit() => {
                self.source = amount::read(&self.dial, self.least);
                self.is_as_shown = false;
            }
            // Somebody who asks for other steps in the same units answers with
            // the step they see. Other units are only another way to say the
            // same amount.
            AmountDialOutcome::Changed => {
                self.is_as_shown = units == amount::read_units(&self.dial);
            }
            _ => {}
        }
        ControlEvent::Stay
```

In `src/prompt/flow/volume.rs`, replace:

```rust
        if self.units == self.source_amount.0 {
            self.source_amount
        } else {
            (
                self.units,
                format::convert(self.millilitres, Units::Ml, self.units),
            )
```

with:

```rust
        let units = amount::read_units(&self.dial);
        if self.is_as_shown {
            amount::read(&self.dial, self.least)
        } else if units == self.source.0 {
            self.source
        } else {
            (units, format::convert(self.source.1, self.source.0, units))
```

In `src/prompt/flow/volume.rs`, replace:

```rust
    /// Draws the same volume dial as a standalone prompt.
    #[must_use]
    pub fn render(&self, label: &str, width: u16, theme: Theme) -> Vec<String> {
        dial::draw::render(label, &self.dial, width, theme)
            .into_iter()
            .map(|line| line.replace("Esc back", "Esc home"))
            .collect()
```

with:

```rust
    /// Draws the dial under its question.
    #[must_use]
    pub fn to_lines(&self, label: &str, width: u16, theme: Theme) -> Vec<Line<'static>> {
        let (scale, millilitres) = (self.dial.unit(), self.dial.amount());
        let dial = amount::create_dial(label, scale, millilitres, self.least);
        amount::to_lines(&dial, width, theme)
```

In `src/prompt/flow/view.rs`, replace:

```rust
            Control::Volume(volume) => volume.render(&self.label, size.0, theme),
```

with:

```rust
            Control::Volume(volume) => paint(&volume.to_lines(&self.label, size.0, theme), theme),
```

In `src/tui/draw/mod.rs`, replace:

```rust
        use crate::prompt::dial::{draw, model::Dial, wheel::Wheel};
        // Drawing a command tells its prompts how big the panel is.
        let _serial = crate::prompt::host::one_at_a_time();
        let dial = Dial {
            wheels: vec![Wheel::new(
                (0..60).map(|value| value.to_string()).collect(),
                23,
                5,
                "",
            )],
            column: 0,
            landmark: None,
            switch: None,
            trailing: Some("minutes ago".to_owned()),
        };
        let lines = draw::render("When?", &dial, 38, crate::theme::Theme::dark(false));
        let drawn = crate::theme::painted_to_lines(&lines);
        let job = crate::tui::job::Job::idle("Log sleep", &drawn);
```

with:

```rust
        use crate::prompt::dial::amount;
        // Drawing a command tells its prompts how big the panel is.
        let _serial = crate::prompt::host::one_at_a_time();
        let dial = amount::create_dial("How much?", 0, 120.0, 1);
        let lines = amount::to_lines(&dial, 38, crate::theme::Theme::dark(false));
        let job = crate::tui::job::Job::idle("Log a bottle", &lines);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        for line in lines.iter().filter(|line| !line.trim().is_empty()) {
```

with:

```rust
        let lines = lines.iter().map(ToString::to_string);
        for line in lines.filter(|line| !line.trim().is_empty()) {
```

- [ ] **Step 5: Delete the dial of its own**

In `src/prompt/dial/mod.rs`, replace:

```rust
//! `avandar-tui-kit` dial's. What they count is in [`time`]. What is here is the
//! frame a dial is shown in: room around the columns, the lit one, the mark on
//! the current time, and two rows that say which keys there are.
```

with:

```rust
//! `avandar-tui-kit` dials'. What they count is in [`time`] and [`amount`]. What
//! is here is the frame a dial is shown in: room around the columns, the lit
//! one, the mark on the current time, and two rows that say which keys there are.
```

In `src/prompt/dial/mod.rs`, replace:

```rust
pub mod draw;
pub mod model;
pub mod time;
pub mod volume;
pub mod wheel;
```

with:

```rust
pub mod time;
```

Delete `src/prompt/dial/volume.rs`.

Delete `src/prompt/dial/wheel.rs`.

Delete `src/prompt/dial/model.rs`.

Delete `src/prompt/dial/draw.rs`.

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib && cargo test --test form_values --test form_pump --test form_feed`

Expected: PASS, 1,065 tests.

- [ ] **Step 7: Commit**

```sh
git add src tests
git commit -m "refactor: turn amounts on the toolkit's amount dial"
```

### Task 4: Finish

**Files:**

- Change: `docs/tui.md`, `docs/nomenclature.md`, `docs/architecture.md`,
  `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/tui.md`, replace:

```markdown
half of the day; a volume has two, the amount and its units.
```

with:

```markdown
half of the day; a volume has one, with its units beside it.
```

In `docs/tui.md`, replace:

````markdown
  12 : 43   am
   1 : 44   pm  [now]
   2 : 45
   3 : 46
  ──
  ←/→ h/l a/d column · ↑/↓ j/k w/s turn · shift leaps
  n [now] · Enter set · Esc home
```
````

with:

````markdown
  12 : 43
   1 : 44   pm  [now]
   2 : 45   am
   3 : 46
  ──

←/→ h/l a/d column · ↑/↓ j/k w/s turn · shift leaps
tab ago · n [now] · Enter set · Esc home
```

A column of two values shows the other one below, in whichever half of the day
it stands: drawn on both sides, it would look like a wheel of three.
````

In `docs/tui.md`, replace:

````markdown
land on, and it is named after that mark so the two read as one idea. A jump
redraws rather than animating, because nothing about a reset is worth watching
travel.

```
````

with:

```markdown
land on, and it is named after that mark so the two read as one idea.
```

In `docs/tui.md`, replace:

```markdown
   0h   00m ago  [now]
```

with:

```markdown
   0h   00m  ago  [now]
```

In `docs/tui.md`, replace:

```markdown
   1.75   ml
   2.00   oz
```

with:

```markdown
   1.75
   2.00  oz (0.25 steps)
```

In `docs/tui.md`, replace:

```markdown
  ─────
```

with:

```markdown
  ─────

↑/↓ j/k w/s turn · shift leaps
tab 0.1 steps · Enter set · Esc home
```

In `docs/tui.md`, replace:

```markdown
  turn a quarter by default. Tab toggles ounces between 0.25 and 0.1 steps;
  Shift always leaps one ounce. The dial shows its active step and the Tab
  destination. Switching steps selects the nearest notch on the new scale,
  so Enter saves exactly the amount shown.
  Millilitres keep whole-number steps.
- **Every column cycles.** Past 59 comes 00, past 12 comes 1, and the values
  above and below are always drawn, so no column ever looks like it has run
  out.
```

with:

```markdown
  turn a quarter or a tenth and leap a whole one.
- **Tab says it another way.** A time goes between how long ago and the clock.
  An amount goes from millilitres to ounces in quarters, to ounces in tenths,
  and back; the dial names the step it is on, and the line below names where Tab
  leads. Going from quarters to tenths answers with the notch that is shown, so
  Enter saves exactly that amount. Going to other units keeps the quantity to
  the drop, and only the wheel moves to the nearest notch.
- **A column that counts in circles comes round.** Past 59 comes 00, past 12
  comes 1. The hours ago and the amounts have two ends: nothing is drawn past
  them, and a turn there does nothing. An amount that came round would make the
  smallest bottle the largest with one press.
```

In `docs/tui.md`, replace:

```markdown
- **A turn is animated.** Five minutes is drawn as five minutes going past, so
  the turn can be seen to travel and in which direction. A key held down cuts
  the animation short rather than queueing behind it: whoever is holding it is
  already ahead of the screen.
```

with:

```markdown
- **A turn is there at once.** Nothing travels: the next key is often already
  pressed, and a picture that catches up later answers nobody.
```

In `docs/tui.md`, replace:

```markdown
It is one component, `src/prompt/dial/`. `wheel.rs` is a column, `model.rs` is
a row of them and what keys do, `draw.rs` turns that into lines, and `time.rs`
and `volume.rs` are the two things we currently count. Adding a third is a
list of labels and two numbers, and a fix to the dial is a fix to all of them.
```

with:

```markdown
The wheels, their keys and the five rows are the dials of `avandar-tui-kit`.
`src/prompt/dial/` has what is ours: `time.rs` and `amount.rs` are the two things
we count, and `mod.rs` is the frame around both, with the lit column, the mark
and the two lines of keys. Adding a third thing to count is a list of labels and
two numbers, and a fix to the frame is a fix to all of them.
```

In `docs/tui.md`, replace:

```markdown
asking twice made somebody confirm a choice they had already made. Turning the
units column changes the wording rather than the quantity, so sixty
millilitres becomes two ounces and the amount wheel is rebuilt underneath it,
standing on whichever notch is nearest. `--set units=oz` still names the field
on the command line, where there is no dial to carry it.

**Typing stays on a bare terminal.** There a keyboard is already under both
hands, and `32 min ago` is quicker than any number of key presses: the dial
cannot say that, and relative answers are most of what gets typed. The dial
answers in the same words somebody would have typed, so every parser and every
date rule beneath it is untouched either way.
```

with:

```markdown
asking twice made somebody confirm a choice they had already made. Tab changes
the wording rather than the quantity, so sixty millilitres becomes two ounces.
`--set units=oz` still names the field on the command line, where there is no
dial to carry it.

**A command outside the shell shows the same dial**, in the lines below the
prompt. A flag is where words are quicker: `--at '32 min ago'` answers without
any dial, and is read by the same date rules.
```

In `docs/nomenclature.md`, replace:

```markdown
| **a step** (of a prompt) | A frame drawn without waiting for anybody: one picture of an animation. The host takes it and says whether a key is already waiting, which is how a held key cuts an animation short. |
| **a dial** | The turning columns that answer a value in the shell without typing. `src/prompt/dial/`. Never called a picker. |
| **the time dial** | A dial of three columns: hour, minute, the half of the day. |
| **the volume dial** | A dial of two: the amount, and the units it is in. |
```

with:

```markdown
| **a dial** | The turning columns that answer a value in the shell without typing. `src/prompt/dial/`. Never called a picker. |
| **the time dial** | A dial of three columns: hour, minute, the half of the day. |
| **the volume dial** | A dial of one column: the amount, with its units beside it. |
| **a scale** (of the volume dial) | One way to count milk: millilitres, ounces in quarters, ounces in tenths. Tab goes to the next one. |
```

In `docs/architecture.md`, replace:

```markdown
edited. Views reuse the selection, text and dial models and renderers. Their
```

with:

```markdown
edited. Views reuse the selection, the field and the dials. Their
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. The field an answer is typed into. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. The field an answer is typed into. The columns of a dial, and the keys that turn them. Pinned to one commit. |
```

In `docs/decisions.md`, replace:

```markdown
beginning.
```

with:

```markdown
beginning.

## The dials come from a shared toolkit, and an amount has one column

**Decision.** The time dial is a `DialState` of `avandar-tui-kit`, and the volume
dial an `AmountDialState`: one wheel, and Tab goes from millilitres to ounces in
quarters to ounces in tenths. What the wheels count, the limits of a time, the
frame around a dial and its hints stay here. The animated turns are gone: no
command had used them since the forms.

**Why.** The units had a column of their own beside a Tab that changed the step of
the ounces, so there were two ways to change how an amount is said, and Tab did
nothing in millilitres. One key now does both, and the amount is never more
than its own column.

**Consequences.** The amounts did not change: 1 ml steps to 710, quarter and tenth
ounces to 24, 60 ml first, and no zero for a bottle. The wheel stops at its
ends. Left leaves the question at once, because there is no column to go back
to. An amount nobody turned is still recorded with every decimal it came with.

**Revisit when.** There is a third unit, and Tab takes too many presses.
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
grep -rnE "dial::(draw|model|terminal|volume|wheel)|host::step|Request::Step|Stepped" src docs tests
```

Expected: everything passes, with 1,436 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say what a dial does now"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
