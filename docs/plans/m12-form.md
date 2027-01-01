# `m12-form` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add forms to `avandar-tui-widgets`: views that ask one thing after
another, a session that follows a command to the end of its work, and a result
that stays until it is read. Then finish the crate: decide whether `style` needs
a crate of its own, give the umbrella its feature `full`, and run every scenario
of `widget_lab` in every configuration.

**Architecture:** The app writes a model, and `FormState` asks what the model's
route says, one view at a time. Each view asks through the trait `Control`, which
every part of the toolkit has a wrapper for and an app can write its own for. The
model's type is hidden in `PreparedForm`, so `FormSession` can follow any form
with a state machine of five phases. No part runs the work: the app takes it,
once.

**Tech Stack:** Rust 1.88, `ratatui` 0.30, `crossterm` 0.29, and `jiff` 1
behind the feature `jiff`. The laboratory's harnesses are Node 22 or later and Python 3.10 or later.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M12](../specs/roadmap.md#m12-widgets-input) and its
[pending proofs](../specs/roadmap.md#pending-proofs), and of the widgets spec
[forms](../specs/avandar-tui-widgets.md#forms),
[the slices of M12](../specs/avandar-tui-widgets.md#slices-of-m12),
[the ninth-crate check](../specs/avandar-tui-widgets.md#the-ninth-crate-check),
[`widget_lab`](../specs/avandar-tui-widgets.md#widget_lab),
[features](../specs/avandar-tui-widgets.md#dependencies-and-features) and the
[test plan](../specs/avandar-tui-widgets.md#test-plan).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks), including the lab setup and Python check.

This slice needs `m12-fields`, `m5-charts-tables`, `m6-tasks-process` and
`m9a-document-open`. These show that they have landed:

```sh
for slice in m12-fields m5-charts-tables m6-tasks-process m9a-document-open; do
  test ! -e "docs/plans/$slice.md" || exit 1
done
grep -nE '^(jiff|charts|process|tokio|markdown) = ' crates/avandar-tui-kit/Cargo.toml
cargo test -p avandar-tui-widgets --all-features --lib
```

Expected: the first prints nothing, because a finished slice deletes its plan.
The second prints five features. The third passes with at least 432 tests.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `TextFieldState` and `DialState` have a private `lines_in` that drops the rows that give way in a small area, and their widgets draw it | `grep -n 'fn lines_in' crates/avandar-tui-widgets/src/input/text.rs crates/avandar-tui-widgets/src/input/dial.rs` | Give each such a function, and let the widget call it: a control draws the same rows |
| `ComposeState` and `LineEditor` decide in one place whether they use a key: `command_for_key` in `src/input/line/keys.rs` | `grep -rn 'command_for_key' crates/avandar-tui-widgets/src/input` | Write the two `uses_key` of Task 3 on what decides it now |
| `ListCore` has the motion table of a list and `src/pick/view.rs` has `last_row` and `stack_lines` | `grep -n 'motion_for\|fn last_row\|fn stack_lines' crates/avandar-tui-widgets/src/pick/core.rs crates/avandar-tui-widgets/src/pick/view.rs` | Use what does the same under another name |
| `widget_lab` gives the keys to one of four parts, in the order line, list, tabs, palette, and Tab goes to the next | `grep -n 'Focus::' crates/avandar-tui-widgets/examples/widget_lab/parts.rs` | Put the form last whatever the order is, and list the parts before it in the three scenarios |
| The scenarios of `widget_lab` are in one file per topic for each harness | `ls rig/xterm/src/labs/widget_lab rig/orca/labs/widget_lab rig/iterm2/driver/labs/widget_scenarios` | Add the form where the other topics are |
| Every feature of the umbrella is one row, or one list, of texts | `sed -n '/^\[features\]/,/^\[dependencies\]/p' crates/avandar-tui-kit/Cargo.toml` | Teach `read_features` of Task 9 the other form |

## Interfaces

### Consumes

- `input`: every part `m12-fields` added, with their outcomes.
- `pick`: `SelectState`, `ListingState`, and the private core and view.
- `command`: `KeyChord`, `MotionTable`, `Motion`, `HelpState`, and the private
  `find_first_press`.
- `style`: `Theme`, `Role`, `WidthLimit`. Private: `draw::LinesWidget`,
  `input::view::{text_lines, widest}`.
- From `jiff`: `ZonedDateTime`.
- For the laboratory: `pick::fuzzy` and the modules `m10-widget-lab` left in
  `examples/widget_lab/`.

### Produces

`avandar_tui_widgets::input` re-exports every item but the controls, which are in
`input::form::controls`.

```rust
// input/form.rs
pub trait FormModel {
    type View: Clone + Ord;
    type Value;
    type Context;
    type Output;
    fn route(&self) -> Vec<Self::View>;
    fn create_control(
        &self,
        view: &Self::View,
        context: &Self::Context,
    ) -> Box<dyn Control<Self::Context, Self::Value>>;
    fn accept(
        &mut self,
        view: &Self::View,
        value: Self::Value,
        context: &Self::Context,
    ) -> Result<(), String>;
    fn view_after(&self, view: &Self::View) -> Option<Self::View> { /* a default */ }
    fn output(&self, context: &Self::Context) -> Result<Self::Output, String>;
}

// input/form/control.rs
pub trait Control<C, V> {
    fn handle_key(&mut self, key: &KeyEvent, context: &C) -> ControlOutcome<V>;
    fn handle_paste(&mut self, _text: &str, _context: &C) -> ControlOutcome<V> { /* a default */ }
    fn wants_key(&self, _key: &KeyEvent) -> bool { /* a default */ }
    fn refresh(&mut self, _context: &C) {}
    fn record_size(&mut self, _size: Size) {}
    fn answer_accepted(&mut self) {}
    fn next_deadline(&self) -> Option<Instant> { /* a default */ }
    fn tick(&mut self, _now: Instant, _context: &C) -> ControlOutcome<V> { /* a default */ }
    fn cursor_position(&self, _area: Rect) -> Option<Position> { /* a default */ }
    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}
#[must_use]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum ControlOutcome<V> {
    Ignored,
    Consumed,
    Submitted(V),
    Back,
    Failed(String),
    Cancelled,
}

// input/form/settings.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormMotion {
    Back,
    Home,
    Cancel,
}
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct FormSettings {
    pub keys: MotionTable<FormMotion>,
    pub hint: Option<String>,
}
impl Default for FormSettings;
impl FormSettings {
    pub fn with_keys(self, keys: MotionTable<FormMotion>) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
}

// input/form/state.rs
pub struct FormState<M: FormModel> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum FormOutcome<O> {
    Ignored,
    Consumed,
    Moved,
    Suspended,
    WentHome,
    Cancelled,
    Completed(O),
}
impl<M: FormModel> FormState<M> {
    pub fn new(model: M, context: &M::Context) -> Self;
    pub fn with_settings(self, settings: FormSettings) -> Self;
    pub const fn model(&self) -> &M;
    pub fn view(&self) -> Option<&M::View>;
    pub fn error(&self) -> Option<&str>;
    pub fn complete(&mut self, context: &M::Context) -> FormOutcome<M::Output>;
    pub fn handle_key(&mut self, key: &KeyEvent, context: &M::Context) -> FormOutcome<M::Output>;
    pub fn handle_paste(&mut self, text: &str, context: &M::Context) -> FormOutcome<M::Output>;
    pub fn next_deadline(&self) -> Option<Instant>;
    pub fn tick(&mut self, now: Instant, context: &M::Context) -> FormOutcome<M::Output>;
    pub fn refresh(&mut self, context: &M::Context);
    pub fn record_size(&mut self, size: Size);
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}

// input/form/controls/typed.rs
pub struct TextControl<V> { /* private */ }
impl<V> TextControl<V> {
    pub fn new(field: TextFieldState, to_value: impl Fn(&str) -> V + 'static) -> Self;
    pub const fn part(&self) -> &TextFieldState;
    pub const fn part_mut(&mut self) -> &mut TextFieldState;
}
impl<C, V> Control<C, V> for TextControl<V>;
pub struct ComposeControl<V> { /* private */ }
impl<V> ComposeControl<V> {
    pub fn new(compose: ComposeState, to_value: impl Fn(&str) -> V + 'static) -> Self;
    pub const fn part(&self) -> &ComposeState;
    pub const fn part_mut(&mut self) -> &mut ComposeState;
}
impl<C, V> Control<C, V> for ComposeControl<V>;

// input/form/controls/picked.rs
pub struct SelectControl<S, V> { /* private */ }
impl<S: Clone, V> SelectControl<S, V> {
    pub fn new(select: SelectState<S>, to_value: impl Fn(&S) -> V + 'static) -> Self;
    pub const fn part(&self) -> &SelectState<S>;
    pub const fn part_mut(&mut self) -> &mut SelectState<S>;
}
impl<C, S: Clone, V> Control<C, V> for SelectControl<S, V>;
pub struct ListingControl<K, V> { /* private */ }
impl<K: Clone + PartialEq, V> ListingControl<K, V> {
    pub fn new(listing: ListingState<K>, to_value: impl Fn(&K) -> V + 'static) -> Self;
    pub const fn part(&self) -> &ListingState<K>;
    pub const fn part_mut(&mut self) -> &mut ListingState<K>;
}
impl<C, K: Clone + PartialEq, V> Control<C, V> for ListingControl<K, V>;
pub struct ConfirmControl<A, V> { /* private */ }
impl<A: Clone, V> ConfirmControl<A, V> {
    pub fn new(confirm: ConfirmState<A>, to_value: impl Fn(&A) -> V + 'static) -> Self;
    pub const fn part(&self) -> &ConfirmState<A>;
    pub const fn part_mut(&mut self) -> &mut ConfirmState<A>;
}
impl<C, A: Clone, V> Control<C, V> for ConfirmControl<A, V>;

// input/form/controls/dials.rs
pub struct DialControl<V> { /* private */ }
impl<V> DialControl<V> {
    pub fn new(dial: DialState, to_value: impl Fn(&[Wheel]) -> V + 'static) -> Self;
    pub const fn part(&self) -> &DialState;
    pub const fn part_mut(&mut self) -> &mut DialState;
}
impl<C, V> Control<C, V> for DialControl<V>;
pub struct AmountControl<V> { /* private */ }
impl<V> AmountControl<V> {
    pub fn new(dial: AmountDialState, to_value: impl Fn(&AmountDialState) -> V + 'static) -> Self;
    pub const fn part(&self) -> &AmountDialState;
    pub const fn part_mut(&mut self) -> &mut AmountDialState;
}
impl<C, V> Control<C, V> for AmountControl<V>;

// input/form/controls/time.rs
pub struct TimeControl<C, V> { /* private */ }
impl<C, V> TimeControl<C, V> {
    pub fn new(
        dial: TimeDialState,
        to_now: impl Fn(&C) -> ZonedDateTime + 'static,
        to_value: impl Fn(&ZonedDateTime) -> V + 'static,
    ) -> Self;
    pub const fn part(&self) -> &TimeDialState;
    pub const fn part_mut(&mut self) -> &mut TimeDialState;
}
impl<C, V> Control<C, V> for TimeControl<C, V>;

// input/form/prepared.rs
pub struct PreparedForm<C, W> { /* private */ }
impl<C, W> PreparedForm<C, W> {
    pub fn new<M>(form: FormState<M>, work: impl FnOnce(M::Output) -> W + 'static) -> Self
    where
        M: FormModel<Context = C> + 'static;
}

// input/form/session.rs
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionPhase {
    Collecting,
    Suspended,
    Ready,
    Working,
    Finished,
}
pub enum WorkResult<C, W> {
    Done {
        should_go_home: bool,
    },
    AskAgain(PreparedForm<C, W>),
}
pub struct FormSession<K, C, W> { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionOutcome {
    Ignored,
    Consumed,
    Moved,
    Suspended,
    WentHome,
    Cancelled,
    Ready,
}
impl<K: PartialEq, C, W> FormSession<K, C, W> {
    pub fn new(key: K, form: PreparedForm<C, W>, context: &C) -> Self;
    pub const fn key(&self) -> &K;
    pub const fn phase(&self) -> SessionPhase;
    pub fn resume(&mut self, key: &K) -> bool;
    pub fn take_work(&mut self) -> Option<W>;
    pub fn finish(&mut self, result: WorkResult<C, W>, context: &C);
    pub const fn should_go_home(&self) -> bool;
    pub fn error(&self) -> Option<&str>;
    pub fn handle_key(&mut self, key: &KeyEvent, context: &C) -> SessionOutcome;
    pub fn handle_paste(&mut self, text: &str, context: &C) -> SessionOutcome;
    pub fn next_deadline(&self) -> Option<Instant>;
    pub fn tick(&mut self, now: Instant, context: &C) -> SessionOutcome;
    pub fn refresh(&mut self, context: &C);
    pub fn record_size(&mut self, size: Size);
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}

// input/form/hold.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Retry {
    Offered,
    Never,
}
#[derive(Clone)]
pub struct ResultHold { /* private */ }
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldOutcome {
    Ignored,
    Consumed,
    Dismissed,
    WentHome,
    RetryRequested,
}
impl ResultHold {
    pub fn success(lines: Vec<Line<'static>>) -> Self;
    pub fn failure(lines: Vec<Line<'static>>, retry: Retry) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
    pub const fn is_failure(&self) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> HoldOutcome;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

- `Debug` of every type that can hold an answer is written by hand. It shows
  phases and counts.
- The umbrella's feature `full`: every other feature of it.
- `crates/avandar-tui-widgets/docs/forms.md`: a guide whose examples are doc tests.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `crates/avandar-tui-widgets/src/input/form.rs` | Create | `FormModel`, and the modules re-exported |
| `crates/avandar-tui-widgets/src/input/form/control.rs` | Create | `Control`, `ControlOutcome` |
| `crates/avandar-tui-widgets/src/input/form/settings.rs` | Create | `FormMotion`, `FormSettings` |
| `crates/avandar-tui-widgets/src/input/form/state.rs` | Create | `FormState`, `FormOutcome` |
| `crates/avandar-tui-widgets/src/input/form/view.rs` | Create | How a form shares its rows between a control, an error and a hint |
| `crates/avandar-tui-widgets/src/input/form/controls.rs` | Create | The table of the controls |
| `crates/avandar-tui-widgets/src/input/form/controls/typed.rs`, `picked.rs`, `dials.rs`, `time.rs` in the same directory | Create | The controls: what is typed, what is picked, two dials, and the time dial behind `jiff` |
| `crates/avandar-tui-widgets/src/input/form/prepared.rs` | Create | `PreparedForm`, and a form whose model has no name |
| `crates/avandar-tui-widgets/src/input/form/session.rs` | Create | `FormSession` and its phases |
| `crates/avandar-tui-widgets/src/input/form/hold.rs` | Create | `ResultHold` |
| `crates/avandar-tui-widgets/src/input/form/stand_in.rs`, `tests.rs`, `controls/tests.rs`, `session/tests.rs`, `hold/tests.rs` in the same directory | Create | An invented form, and the unit tests |
| `text.rs`, `line.rs`, `compose.rs`, `dial.rs`, `amount_dial.rs`, `time_dial.rs` in `crates/avandar-tui-widgets/src/input/` | Change | What a control asks its part: which keys it uses, and the rows for a size |
| `core.rs`, `select.rs`, `listing/state.rs` in `crates/avandar-tui-widgets/src/pick/` | Change | Whether a key goes back in the list's own table |
| `crates/avandar-tui-widgets/src/input/mod.rs`, `src/lib.rs`, `README.md` | Change | The module, and what the crate has now |
| `crates/avandar-tui-widgets/docs/forms.md` | Create | The guide: a hub, a gate, a step that works |
| `crates/avandar-tui-widgets/tests/form.rs` | Create | What a form promises with every control |
| `crates/avandar-tui-widgets/tests/settings.rs`, `tests/redacted_debug.rs` | Change | The new settings, and the types that hold an answer |
| `crates/avandar-tui-widgets/examples/widget_lab/form.rs` | Create | A form with a listing and a fuzzy picker |
| `widget_lab.rs`, `widget_lab/args.rs`, `widget_lab/draw.rs`, `widget_lab/parts.rs` in `crates/avandar-tui-widgets/examples/` | Change | The form as the fifth part |
| `crates/avandar-tui-widgets/Cargo.toml` | Change | The laboratory needs `fuzzy` too |
| `rig/xterm/src/labs/widget_lab/form.mjs`, `form_steps.mjs` | Create | The scenario, and the steps it shares with Orca's |
| `rig/xterm/src/labs/widget_lab.mjs`, `rig/xterm/src/labs/widget_lab/chord_keys.mjs` | Change | The scenario's entry, and three key names |
| `rig/orca/labs/widget_lab/form.mjs` | Create | The scenario in Orca |
| `rig/orca/labs/widget_lab.mjs`, `rig/orca/labs/widget_lab/key_bytes.mjs`, `rig/orca/labs/widget_lab/scenarios.mjs`, `rig/orca/test/widget_lab.test.mjs` | Change | Its entry, the bytes of three keys, two helpers exported, and a test |
| `rig/iterm2/driver/labs/widget_scenarios/form.py` | Create | The scenario in iTerm2 |
| `rig/iterm2/driver/labs/widget_lab.py`, `rig/iterm2/driver/labs/widget_scenarios/session.py`, `rig/iterm2/tests/test_widget_scenarios_unit.py` | Change | Its entry, two keys, and tests |
| `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/tests/full.rs` | Change, create | `full`, and the test that it leaves nothing out |
| `crates/avandar-tui-kit/README.md`, `crates/avandar-tui-kit/src/lib.rs`, `README.md` | Change | `full`, and what the widgets crate has now |
| `docs/widgets.md`, `docs/architecture.md`, `docs/terminals.md`, `docs/decisions.md` | Change | Forms, the cost of `style`, three more keys, the decision about `style`, and what became of the one about the capability probe |
| `docs/plans/m12-form.md` | Delete, in the last task | This plan |

## Rules for this slice

- **An answer is private.** `Debug` never shows one, nor an error, which may
  quote it.
- **No clock is read and no work is run.** The app passes a context on every call,
  and takes the work.
- **A form knows no part.** `form/state.rs` and `form/session.rs` see the trait
  only. What is special about a part is in its control.
- A key that leaves a view does it once, however long it is held.
- `docs/decisions.md`, `docs/terminals.md` and the umbrella's manifest are shared
  with other slices. Rebase before Tasks 1, 9 and 10.
- No function over 45 lines, no file over 400. Every public item has a doc comment.
  No em dashes.
- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply.

### Task 1: Does `style` need a crate of its own?

This is the open question of the crate, and it is settled before anything is
added. Three crates depend on this one for `style` alone. It becomes a ninth
crate, `avandar-tui-style`, when one of these is true:

| Reason to split | Checked in |
| --- | --- |
| Without features the crate has a direct dependency besides `ratatui`, `crossterm` and `unicode-segmentation` | Step 1 |
| A crate outside charts, document and pty needs a role or a width | Step 2 |
| An app with charts alone builds more than two seconds, or more than a tenth of its build, longer than with a crate that has only `style` | Step 3 |

Either way this slice goes on: a split is a slice of its own after it.

**Files:**

- Modify: `docs/decisions.md`, `docs/widgets.md`

- [ ] **Step 1: Look at the dependencies**

Run: `cargo tree -p avandar-tui-widgets --no-default-features --edges normal --target all --depth 1`

Expected: `crossterm`, `ratatui` and `unicode-segmentation`, and nothing else.

- [ ] **Step 2: Look at who needs it**

```sh
grep -l 'avandar-tui-widgets' crates/*/Cargo.toml
grep -rnE 'cell_width|unicode_width' crates/ratatui-mouse/src crates/avandar-tui-{agent,tasks,term}/src
```

Expected: the first prints the manifests of `avandar-tui-charts`,
`avandar-tui-document`, `avandar-tui-kit`, `avandar-tui-pty` and the crate's own.
The second prints one line, in `words.rs` of `ratatui-mouse`: it asks ratatui for
the width of a character to find a word under the pointer, and needs nothing of
`style`. Read any other line before you go on.

- [ ] **Step 3: Measure a clean build**

Nothing else may run on the machine. The script takes about two minutes on 14
cores. It keeps `crossterm` in both builds, because an app that draws on a
terminal has it anyway.

````sh
work="$(mktemp -d)"
cat > "$work/measure.sh" <<'SCRIPT'
#!/usr/bin/env bash
# usage: measure.sh <empty directory outside the repository>
# Builds an app that only uses avandar-tui-charts, clean, with the widgets crate
# as it is and with nothing in it but `style`. Run it at the repository's root,
# on a machine that does nothing else.
set -euo pipefail
root="$PWD"; work="$(cd "$1" && pwd)"

for variant in whole style; do
  mkdir -p "$work/$variant" "$work/app-$variant/src"
  git archive HEAD | tar -x -C "$work/$variant"
  cat > "$work/app-$variant/Cargo.toml" <<TOML
[package]
name = "charts-only"
version = "0.0.0"
edition = "2024"

[dependencies]
avandar-tui-charts = { path = "../$variant/crates/avandar-tui-charts" }

[workspace]
TOML
  cat > "$work/app-$variant/src/main.rs" <<'RUST'
use avandar_tui_charts as _;

fn main() {}
RUST
done

widgets="$work/style/crates/avandar-tui-widgets"
find "$widgets/src" -mindepth 1 -maxdepth 1 ! -name style -exec rm -r {} +
printf 'pub mod style;\n' > "$widgets/src/lib.rs"

cp "$root/Cargo.lock" "$work/app-whole/Cargo.lock"
(cd "$work/app-whole" && cargo fetch)
cp "$work/app-whole/Cargo.lock" "$work/app-style/Cargo.lock"

measure() {
  local app="$work/app-$1" profile="$2" start
  rm -rf "$app/target"
  start="$(python3 -c 'import time; print(time.monotonic())')"
  (cd "$app" && cargo build --offline --quiet ${profile:+"$profile"})
  python3 -c 'import sys, time; print(f"{time.monotonic() - float(sys.argv[1]):.2f}")' "$start"
}

for profile in "" --release; do
  # The two take turns, so that a change in the machine's speed meets both.
  for _ in 1 2 3; do
    for variant in whole style; do
      measure "$variant" "$profile" >> "$work/${profile:-debug}-$variant.txt"
    done
  done
done
python3 - "$work" <<'PY'
import pathlib, statistics, sys
work = pathlib.Path(sys.argv[1])
for profile in ("debug", "--release"):
    whole, style = (
        statistics.median(map(float, (work / f"{profile}-{variant}.txt").read_text().split()))
        for variant in ("whole", "style")
    )
    difference = whole - style
    print(f"{profile.strip('-')}: {whole:.2f} s, with style alone {style:.2f} s, "
          f"difference {difference:.2f} s, {100 * difference / whole:.1f} % of the build")
PY
SCRIPT
mkdir "$work/builds"
bash "$work/measure.sh" "$work/builds"
rustc --version
````

Expected: two lines, one for debug and one for release, each with a difference of
at most 2 s and at most 10 % of the build. Remove the directory `$work` when you
have the numbers.

- [ ] **Step 4: Write down the numbers and the answer**

Put your numbers, your machine and your compiler in place of the ones here.

In `docs/widgets.md`, replace:

```markdown
   directions, so it cannot be listed without them.
```

with:

```markdown
   directions, so it cannot be listed without them.

### What sharing it costs

Three crates build all of this one to get `style`. An app that uses the charts
crate and nothing else was built clean to see what that costs: once with this
crate as it is, and once with nothing in it but `style`.

| Build | As it is | `style` alone | Difference |
| --- | --- | --- | --- |
| Debug | 11.3 s | 11.6 s | None |
| Release | 14.9 s | 14.1 s | 0.8 s, 5 % of the build |

Each is the median of three builds, on an Apple M4 Pro with 14 cores and Rust
1.100. The [decision](decisions.md#style-stays-in-the-widgets-crate) that rests on
them says when to measure again.
```

In `docs/decisions.md`, replace:

```markdown
cluster with ratatui's widths and leaves the text as it was.
```

with:

```markdown
cluster with ratatui's widths and leaves the text as it was.

## `style` stays in the widgets crate

**Decision.** `style` does not become a ninth crate. The document, charts and pty
crates go on depending on `avandar-tui-widgets` for it.

**Why.** The crate is complete now, so the three reasons to split it could be
checked. Without features it still has three dependencies: ratatui, crossterm and
unicode-segmentation. No crate but those three needs a role or a width. An app
with the charts crate alone builds 0.8 s longer in release than it would with
`style` alone, and no longer in debug. The limit was two seconds or a tenth of the
build. The numbers are in [widgets.md](widgets.md#what-sharing-it-costs).

**Consequences.** `./scripts/ci/check-features.sh` holds the crate to its three
dependencies on every change. `style` still imports nothing from its sibling
modules, so it can move later without breaking an app.

**Revisit when.** The widgets crate gains another family of parts, or one of the
three reasons comes true.
```

If a reason to split holds, the section in `docs/decisions.md` says this instead,
with the reason and its numbers in the second paragraph, and the link in
`docs/widgets.md` goes to its heading:

```markdown
## `style` becomes a crate of its own

**Decision.** `style` moves to a ninth crate, `avandar-tui-style`. The widgets
crate re-exports it as `avandar_tui_widgets::style`, so no app changes.

**Why.** The widgets crate is complete now, and one of the three reasons to split
it holds.

**Consequences.** The document, charts and pty crates depend on the new crate and
no longer on the widgets crate. Moving the directory is a slice of its own, before
the next release.

**Revisit when.** Never: a published crate stays.
```

Report the split as soon as you know it. The move itself is not part of this
slice.

- [ ] **Step 5: Commit**

```sh
git add docs/widgets.md docs/decisions.md
git commit -m "docs: decide whether style needs a crate of its own"
```

### Task 2: A form

**Files:**

- Create: `src/input/form.rs`, `src/input/form/control.rs`,
  `src/input/form/settings.rs`, `src/input/form/state.rs`,
  `src/input/form/view.rs`, `src/input/form/stand_in.rs`,
  `src/input/form/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/input/mod.rs`

- [ ] **Step 1: Write the failing tests**

The form of the tests is about a thing that was read: its kind, its pages if it is
a book, and a note. Its control writes down every call it gets.

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub mod dial;
```

with:

```rust
pub mod dial;
pub mod form;
```

Create `crates/avandar-tui-widgets/src/input/form/stand_in.rs`:

```rust
//! An invented form for tests, with a control that records its calls.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

use super::{Control, ControlOutcome, FormModel, FormOutcome, FormState};
use crate::style::theme::Theme;

/// What an app would pass along: a clock, and here the record of calls.
#[derive(Default)]
pub struct Clock {
    pub hour: u8,
    pub deadline: Option<Instant>,
    pub calls: Rc<RefCell<Vec<String>>>,
}

impl Clock {
    pub fn take_calls(&self) -> Vec<String> {
        self.calls.take()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asked {
    Kind,
    Pages,
    Note,
}

/// Something that was read. Only a book has pages.
#[derive(Default)]
pub struct Reading {
    pub answers: BTreeMap<Asked, String>,
    pub has_nothing_to_ask: bool,
    /// Whether the note leads back to the kind, and an empty kind ends.
    pub is_hub: bool,
}

impl FormModel for Reading {
    type View = Asked;
    type Value = String;
    type Context = Clock;
    type Output = String;

    fn route(&self) -> Vec<Asked> {
        if self.has_nothing_to_ask {
            return Vec::new();
        }
        let is_book = self
            .answers
            .get(&Asked::Kind)
            .is_some_and(|kind| kind == "book");
        let mut route = vec![Asked::Kind];
        route.extend(is_book.then_some(Asked::Pages));
        route.push(Asked::Note);
        route
    }

    fn create_control(&self, view: &Asked, clock: &Clock) -> Box<dyn Control<Clock, String>> {
        clock.calls.borrow_mut().push(format!("create {view:?}"));
        Box::new(StandIn {
            name: format!("{view:?} of {}", self.answers.len()),
            typed: String::new(),
            hour: clock.hour,
            deadline: clock.deadline,
            calls: Rc::clone(&clock.calls),
        })
    }

    fn accept(&mut self, view: &Asked, value: String, _: &Clock) -> Result<(), String> {
        if *view == Asked::Pages && value.parse::<u16>().is_err() {
            return Err("pages are a number".to_owned());
        }
        self.answers.insert(*view, value);
        Ok(())
    }

    fn view_after(&self, view: &Asked) -> Option<Asked> {
        if self.is_hub {
            let has_kind = self
                .answers
                .get(&Asked::Kind)
                .is_some_and(|it| !it.is_empty());
            return match view {
                Asked::Kind => has_kind.then_some(Asked::Note),
                Asked::Pages | Asked::Note => Some(Asked::Kind),
            };
        }
        let mut later_views = self.route().into_iter().skip_while(|asked| asked != view);
        later_views.next()?;
        later_views.next()
    }

    fn output(&self, _: &Clock) -> Result<String, String> {
        if self.answers.get(&Asked::Note).is_some_and(String::is_empty) {
            return Err("write a note".to_owned());
        }
        let answers: Vec<&str> = self.answers.values().map(String::as_str).collect();
        Ok(answers.join(", "))
    }
}

/// Letters are typed and Enter submits them. F1 to F3 are the other answers.
pub struct StandIn {
    name: String,
    typed: String,
    hour: u8,
    deadline: Option<Instant>,
    calls: Rc<RefCell<Vec<String>>>,
}

impl StandIn {
    fn record(&self, call: &str) {
        self.calls.borrow_mut().push(call.to_owned());
    }
}

impl Control<Clock, String> for StandIn {
    fn handle_key(&mut self, key: &KeyEvent, _: &Clock) -> ControlOutcome<String> {
        self.record("key");
        match key.code {
            KeyCode::Char(letter) if key.modifiers.is_empty() => {
                self.typed.push(letter);
                ControlOutcome::Consumed
            }
            KeyCode::Left => {
                self.typed.pop();
                ControlOutcome::Consumed
            }
            KeyCode::Enter => ControlOutcome::Submitted(self.typed.clone()),
            KeyCode::F(1) => ControlOutcome::Back,
            KeyCode::F(2) => ControlOutcome::Failed("no answer came".to_owned()),
            KeyCode::F(3) => ControlOutcome::Cancelled,
            _ => ControlOutcome::Ignored,
        }
    }

    fn handle_paste(&mut self, text: &str, _: &Clock) -> ControlOutcome<String> {
        self.record("paste");
        self.typed.push_str(text);
        ControlOutcome::Consumed
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        key.code == KeyCode::Left && !self.typed.is_empty()
    }

    fn refresh(&mut self, clock: &Clock) {
        self.record("refresh");
        self.hour = clock.hour;
    }

    fn record_size(&mut self, size: Size) {
        self.record(&format!("size {size}"));
    }

    fn answer_accepted(&mut self) {
        self.record("accepted");
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.deadline
    }

    fn tick(&mut self, now: Instant, _: &Clock) -> ControlOutcome<String> {
        self.record("tick");
        if self.deadline.is_some_and(|deadline| deadline <= now) {
            self.deadline = None;
            ControlOutcome::Submitted("time".to_owned())
        } else {
            ControlOutcome::Ignored
        }
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        let column = u16::try_from(self.typed.len()).ok()?;
        (area.height > 1).then(|| Position::new(area.x + column, area.y + 1))
    }

    fn to_lines(&self, _: Size, _: &Theme) -> Vec<Line<'static>> {
        vec![
            Line::from(format!("{} at {}", self.name, self.hour)),
            Line::from(self.typed.clone()),
            Line::default(),
        ]
    }
}

pub fn press(code: KeyCode) -> KeyEvent {
    KeyEvent::from(code)
}

pub fn ctrl(letter: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
}

/// Types `text` and presses Enter.
pub fn answer(form: &mut FormState<Reading>, text: &str, clock: &Clock) -> FormOutcome<String> {
    for letter in text.chars() {
        let outcome = form.handle_key(&press(KeyCode::Char(letter)), clock);
        assert_eq!(outcome, FormOutcome::Consumed);
    }
    form.handle_key(&press(KeyCode::Enter), clock)
}
```

Create `crates/avandar-tui-widgets/src/input/form/tests.rs`:

```rust
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect, Size};

use super::stand_in::{Asked, Clock, Reading, answer, ctrl, press};
use super::{FormModel, FormMotion, FormOutcome, FormSettings, FormState};
use crate::command::motion::{KeyChord, MotionTable};
use crate::input::view::{draw_rows, widest};
use crate::style::theme::{Palette, Theme};

fn create_form(clock: &Clock) -> FormState<Reading> {
    let form = FormState::new(Reading::default(), clock);
    clock.take_calls();
    form
}

fn create_theme() -> Theme {
    Theme::from_palette(Palette::NoColor)
}

fn lines_of(form: &FormState<Reading>, width: u16, height: u16) -> Vec<String> {
    let lines = form.to_lines(Size::new(width, height), &create_theme());
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn a_form_asks_the_views_of_its_route_and_ends_with_the_output() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    assert_eq!(form.view(), Some(&Asked::Kind));
    assert_eq!(answer(&mut form, "film", &clock), FormOutcome::Moved);
    assert_eq!(form.view(), Some(&Asked::Note));
    assert_eq!(form.model().answers[&Asked::Kind], "film");
    let output = "film, good".to_owned();
    assert_eq!(
        answer(&mut form, "good", &clock),
        FormOutcome::Completed(output)
    );
}

#[test]
fn an_answer_makes_the_route_longer_and_shorter() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = answer(&mut form, "book", &clock);
    assert_eq!(form.view(), Some(&Asked::Pages));
    let _ = form.handle_paste("12", &clock);
    let _ = form.handle_key(&press(KeyCode::BackTab), &clock);
    for _ in 0..4 {
        let _ = form.handle_key(&press(KeyCode::Left), &clock);
    }
    let _ = answer(&mut form, "film", &clock);
    assert_eq!(form.view(), Some(&Asked::Note));

    // Back leads to the view that was shown before, and the pages were kept.
    let _ = form.handle_key(&press(KeyCode::BackTab), &clock);
    assert_eq!(form.view(), Some(&Asked::Kind));
    for _ in 0..4 {
        let _ = form.handle_key(&press(KeyCode::Left), &clock);
    }
    let _ = answer(&mut form, "book", &clock);
    assert_eq!(form.view(), Some(&Asked::Pages));
    assert_eq!(lines_of(&form, 20, 2)[1], "12");
}

#[test]
fn back_shows_what_was_typed_and_suspends_on_the_first_view() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = answer(&mut form, "film", &clock);
    let _ = form.handle_paste("half", &clock);
    let back = press(KeyCode::BackTab);
    assert_eq!(form.handle_key(&back, &clock), FormOutcome::Moved);
    assert_eq!(lines_of(&form, 20, 2)[1], "film");
    assert_eq!(form.handle_key(&back, &clock), FormOutcome::Suspended);

    // The same form can be shown again.
    let enter = press(KeyCode::Enter);
    assert_eq!(form.handle_key(&enter, &clock), FormOutcome::Moved);
    assert_eq!(lines_of(&form, 20, 2)[1], "half");
}

#[test]
fn an_answer_the_model_does_not_take_shows_why_until_a_key_is_used() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = answer(&mut form, "book", &clock);
    assert_eq!(answer(&mut form, "many", &clock), FormOutcome::Consumed);
    assert_eq!(form.view(), Some(&Asked::Pages));
    assert_eq!(form.error(), Some("pages are a number"));
    assert!(!clock.take_calls().contains(&"accepted many".to_owned()));

    let unused = press(KeyCode::Insert);
    assert_eq!(form.handle_key(&unused, &clock), FormOutcome::Ignored);
    assert!(form.error().is_some());
    form.refresh(&clock);
    assert!(form.error().is_some());
    let _ = form.handle_paste("", &clock);
    assert_eq!(form.error(), None);
}

#[test]
fn the_reason_there_is_no_output_shows_on_the_last_view() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = answer(&mut form, "film", &clock);
    assert_eq!(answer(&mut form, "", &clock), FormOutcome::Consumed);
    assert_eq!(form.view(), Some(&Asked::Note));
    assert_eq!(form.error(), Some("write a note"));
}

#[test]
fn the_keys_of_the_form_come_first_unless_the_control_wants_them() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = answer(&mut form, "film", &clock);
    let left = press(KeyCode::Left);
    let _ = form.handle_paste("a", &clock);
    assert_eq!(form.handle_key(&left, &clock), FormOutcome::Consumed);
    assert_eq!(form.view(), Some(&Asked::Note));
    assert_eq!(form.handle_key(&left, &clock), FormOutcome::Moved);

    let escape = press(KeyCode::Esc);
    assert_eq!(form.handle_key(&escape, &clock), FormOutcome::WentHome);
    for letter in ['c', 'd'] {
        let outcome = form.handle_key(&ctrl(letter), &clock);
        assert_eq!(outcome, FormOutcome::Cancelled);
    }
}

#[test]
fn a_held_key_leaves_one_view_and_a_release_does_nothing() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = answer(&mut form, "film", &clock);
    clock.take_calls();
    let of_kind = |kind| KeyEvent::new_with_kind(KeyCode::BackTab, KeyModifiers::SHIFT, kind);
    let held = of_kind(KeyEventKind::Repeat);
    assert_eq!(form.handle_key(&held, &clock), FormOutcome::Consumed);
    let released = of_kind(KeyEventKind::Release);
    assert_eq!(form.handle_key(&released, &clock), FormOutcome::Ignored);
    assert_eq!(form.view(), Some(&Asked::Note));
    assert_eq!(clock.take_calls(), ["refresh"]);
}

#[test]
fn an_app_brings_its_own_keys_and_a_hint() {
    let clock = Clock::default();
    let keys = MotionTable::new([(KeyChord::plain(KeyCode::Tab), FormMotion::Home)]);
    let settings = FormSettings::default()
        .with_keys(keys)
        .with_hint("tab leaves");
    let mut form = create_form(&clock).with_settings(settings);
    let tab = press(KeyCode::Tab);
    assert_eq!(form.handle_key(&tab, &clock), FormOutcome::WentHome);
    let escape = press(KeyCode::Esc);
    assert_eq!(form.handle_key(&escape, &clock), FormOutcome::Ignored);
    assert_eq!(lines_of(&form, 20, 3), ["Kind of 0 at 0", "", "tab leaves"]);
    assert_eq!(lines_of(&form, 20, 1), ["Kind of 0 at 0"]);
}

#[test]
fn refresh_shows_a_new_clock_and_keeps_a_half_typed_answer() {
    let mut clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = form.handle_paste("half", &clock);
    clock.hour = 9;
    form.refresh(&clock);
    assert_eq!(lines_of(&form, 20, 2), ["Kind of 0 at 9", "half"]);
    assert_eq!(form.view(), Some(&Asked::Kind));

    // Every handler refreshes first.
    clock.take_calls();
    let _ = form.handle_key(&press(KeyCode::Char('a')), &clock);
    let _ = form.handle_paste("b", &clock);
    let _ = form.tick(Instant::now(), &clock);
    let calls = ["refresh", "key", "refresh", "paste", "refresh", "tick"];
    assert_eq!(clock.take_calls(), calls);
}

#[test]
fn a_step_that_failed_says_so_on_the_view_before_and_starts_over() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = answer(&mut form, "film", &clock);
    let _ = form.handle_paste("half", &clock);
    let failing = press(KeyCode::F(2));
    assert_eq!(form.handle_key(&failing, &clock), FormOutcome::Moved);
    assert_eq!(form.view(), Some(&Asked::Kind));
    assert_eq!(form.error(), Some("no answer came"));
    clock.take_calls();
    let _ = form.handle_key(&press(KeyCode::Enter), &clock);
    assert!(clock.take_calls().contains(&"create Note".to_owned()));
    assert_eq!(lines_of(&form, 20, 2)[1], "");

    // On the first view there is nowhere to go back to.
    let mut form = create_form(&clock);
    assert_eq!(form.handle_key(&failing, &clock), FormOutcome::Consumed);
    assert_eq!(form.error(), Some("no answer came"));
}

#[test]
fn a_control_goes_back_and_cancels_by_itself() {
    let clock = Clock::default();
    let mut form = create_form(&clock);
    let _ = answer(&mut form, "film", &clock);
    let back = press(KeyCode::F(1));
    assert_eq!(form.handle_key(&back, &clock), FormOutcome::Moved);
    let cancel = press(KeyCode::F(3));
    assert_eq!(form.handle_key(&cancel, &clock), FormOutcome::Cancelled);
}

#[test]
fn a_view_the_form_comes_back_to_is_made_again_with_the_new_answers() {
    let clock = Clock::default();
    let model = Reading {
        is_hub: true,
        ..Reading::default()
    };
    let mut form = FormState::new(model, &clock);
    let _ = answer(&mut form, "film", &clock);
    assert_eq!(answer(&mut form, "good", &clock), FormOutcome::Moved);
    assert_eq!(lines_of(&form, 20, 2), ["Kind of 2 at 0", ""]);
    // The hub is the first view, however many fields were seen.
    let back = press(KeyCode::BackTab);
    assert_eq!(form.handle_key(&back, &clock), FormOutcome::Suspended);
}

#[test]
fn a_form_with_nothing_to_ask_gives_its_output_at_once() {
    let clock = Clock::default();
    let model = Reading {
        has_nothing_to_ask: true,
        answers: [(Asked::Note, "good".to_owned())].into(),
        ..Reading::default()
    };
    let mut form = FormState::new(model, &clock);
    assert_eq!(form.view(), None);
    assert_eq!(form.next_deadline(), None);
    let enter = press(KeyCode::Enter);
    assert_eq!(form.handle_key(&enter, &clock), FormOutcome::Ignored);
    assert_eq!(form.handle_paste("a", &clock), FormOutcome::Ignored);
    let back = press(KeyCode::BackTab);
    assert_eq!(form.handle_key(&back, &clock), FormOutcome::Suspended);
    assert_eq!(form.cursor_position(Rect::new(0, 0, 9, 9)), None);
    let output = FormOutcome::Completed("good".to_owned());
    assert_eq!(form.complete(&clock), output);
}

#[test]
fn the_view_after_is_the_next_one_of_the_route() {
    let mut model = Reading::default();
    assert_eq!(model.view_after(&Asked::Kind), Some(Asked::Note));
    assert_eq!(model.view_after(&Asked::Note), None);
    // A view that left the route has none after it.
    assert_eq!(model.view_after(&Asked::Pages), None);
    model.answers.insert(Asked::Kind, "book".to_owned());
    assert_eq!(model.view_after(&Asked::Kind), Some(Asked::Pages));
    assert_eq!(model.view_after(&Asked::Pages), Some(Asked::Note));
}

#[test]
fn an_error_is_right_below_the_text_and_leaves_the_control_a_row() {
    let clock = Clock::default();
    let mut form = create_form(&clock).with_settings(FormSettings::default().with_hint("esc"));
    let _ = answer(&mut form, "book", &clock);
    let _ = answer(&mut form, "", &clock);
    let title = "Pages of 1 at 0";
    let error = "pages are a number";
    assert_eq!(lines_of(&form, 20, 5), [title, "", error, "", "esc"]);
    assert_eq!(lines_of(&form, 20, 2), [title, error]);
    assert_eq!(lines_of(&form, 20, 1), [title]);
    let narrow = lines_of(&form, 9, 6);
    assert_eq!(narrow[2..], ["pages are", "a number", "", "esc"]);
}

#[test]
fn the_control_knows_the_rows_it_has_on_every_view() {
    let clock = Clock::default();
    let mut form = create_form(&clock).with_settings(FormSettings::default().with_hint("esc"));
    form.record_size(Size::new(20, 6));
    assert_eq!(clock.take_calls(), ["size 20x5"]);
    let _ = answer(&mut form, "book", &clock);
    // The next view has never been drawn, and knows them too.
    let calls = clock.take_calls();
    assert_eq!(calls.last(), Some(&"size 20x5".to_owned()));
    let _ = answer(&mut form, "", &clock);
    assert_eq!(clock.take_calls().last(), Some(&"size 20x4".to_owned()));
    let _ = form.handle_key(&press(KeyCode::Char('1')), &clock);
    assert_eq!(clock.take_calls().last(), Some(&"size 20x5".to_owned()));
}

#[test]
fn the_widget_draws_the_lines_at_every_size() {
    let clock = Clock::default();
    let theme = create_theme();
    let mut form = create_form(&clock).with_settings(FormSettings::default().with_hint("esc"));
    let _ = answer(&mut form, "book", &clock);
    let _ = answer(&mut form, "many", &clock);
    for area in (0..=12).flat_map(|y| (0..=24).map(move |x| Rect::new(3, 2, x, y))) {
        let lines = form.to_lines(area.as_size(), &theme);
        assert_eq!(lines.len(), usize::from(area.height));
        assert!(widest(&lines) <= area.width);
        let rows = draw_rows(form.to_widget_mut(&theme), area);
        let expected: Vec<String> = lines
            .iter()
            .map(|line| line.to_string().trim_end().to_owned())
            .collect();
        assert_eq!(rows, expected);
    }
}

#[test]
fn the_cursor_is_where_the_control_has_it() {
    let clock = Clock::default();
    let mut form = create_form(&clock).with_settings(FormSettings::default().with_hint("esc"));
    let _ = form.handle_paste("abc", &clock);
    let area = Rect::new(4, 7, 20, 3);
    assert_eq!(form.cursor_position(area), Some(Position::new(7, 8)));
    // One of two rows is the hint's.
    assert_eq!(form.cursor_position(Rect { height: 2, ..area }), None);
}

#[test]
fn a_tick_goes_to_the_view_on_the_screen() {
    let start = Instant::now();
    let deadline = start + Duration::from_secs(2);
    let clock = Clock {
        deadline: Some(deadline),
        ..Clock::default()
    };
    let mut form = create_form(&clock);
    assert_eq!(form.next_deadline(), Some(deadline));
    assert_eq!(form.tick(start, &clock), FormOutcome::Ignored);
    assert_eq!(form.tick(deadline, &clock), FormOutcome::Moved);
    assert_eq!(form.model().answers[&Asked::Kind], "time");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features --lib`

Expected: FAIL with ``error[E0583]: file not found for module `form` ``.

- [ ] **Step 3: Write the form**

The controls stay in a map from view to control, so a view that left the route is
found again as it was. What Back does comes from the views that were shown.

One case needs care. When the model goes on to a view that is already on the way
from the first one, as a hub does after each field, that way ends there, and the
view's control is made again. So it shows the answers given since, and Back leaves
the hub instead of walking through every field again.

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
pub use dial::{DialLandmark, DialOutcome, DialState, Wheel};
```

with:

```rust
pub use dial::{DialLandmark, DialOutcome, DialState, Wheel};
pub use form::{
    Control, ControlOutcome, FormModel, FormMotion, FormOutcome, FormSettings, FormState,
};
```

Create `crates/avandar-tui-widgets/src/input/form/control.rs`:

```rust
//! What asks for one value of a form.

use std::fmt::{self, Debug, Formatter};
use std::time::Instant;

use crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

use crate::style::theme::Theme;

/// Something that asks for one value. The toolkit's parts have one each, and
/// an app writes its own.
///
/// `C` is the app's context, `V` is what the form's views answer with. Only
/// two methods have to be written.
///
/// ```
/// use avandar_tui_widgets::input::form::{Control, ControlOutcome};
/// use avandar_tui_widgets::style::theme::Theme;
/// use crossterm::event::{KeyCode, KeyEvent};
/// use ratatui::layout::Size;
/// use ratatui::text::Line;
///
/// /// Any key goes on.
/// struct Welcome;
///
/// impl<C> Control<C, ()> for Welcome {
///     fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<()> {
///         if key.is_press() {
///             ControlOutcome::Submitted(())
///         } else {
///             ControlOutcome::Ignored
///         }
///     }
///
///     fn to_lines(&self, _: Size, _: &Theme) -> Vec<Line<'static>> {
///         vec![Line::from("Press any key to begin")]
///     }
/// }
///
/// let outcome = Welcome.handle_key(&KeyEvent::from(KeyCode::Enter), &"any context");
/// assert_eq!(outcome, ControlOutcome::Submitted(()));
/// ```
pub trait Control<C, V> {
    /// Reads one key.
    fn handle_key(&mut self, key: &KeyEvent, context: &C) -> ControlOutcome<V>;

    /// Reads a paste.
    fn handle_paste(&mut self, _text: &str, _context: &C) -> ControlOutcome<V> {
        ControlOutcome::Ignored
    }

    /// Whether the control needs a key the form would take to leave: a letter
    /// while text is typed, Left while a cursor or a column can move.
    fn wants_key(&self, _key: &KeyEvent) -> bool {
        false
    }

    /// Takes what the control shows from the context as it is now. Called when
    /// the view shows again, before every key, and by
    /// [`FormState::refresh`](super::FormState::refresh). Keeps an unfinished
    /// answer.
    fn refresh(&mut self, _context: &C) {}

    /// Records what a draw in `size` shows. Called by
    /// [`FormState::record_size`](super::FormState::record_size) and by the
    /// form's widget.
    fn record_size(&mut self, _size: Size) {}

    /// Called after the model took the value, to keep it as the answer the
    /// view goes back to.
    fn answer_accepted(&mut self) {}

    /// When [`Control::tick`] has something to do, with no key in between.
    fn next_deadline(&self) -> Option<Instant> {
        None
    }

    /// Does what is due at `now`.
    fn tick(&mut self, _now: Instant, _context: &C) -> ControlOutcome<V> {
        ControlOutcome::Ignored
    }

    /// Where the terminal's cursor goes when the control is drawn in `area`.
    fn cursor_position(&self, _area: Rect) -> Option<Position> {
        None
    }

    /// The rows of the control. What does not fit in `size` is cut off.
    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

/// What a key, a paste or a tick did.
#[must_use]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum ControlOutcome<V> {
    /// Not used. The form looks at its own keys next.
    Ignored,
    /// The control took it. It may need drawing again.
    Consumed,
    /// The answer.
    Submitted(V),
    /// Go to the view before.
    Back,
    /// Go to the view before and show this there: a step that worked in the
    /// background and failed.
    Failed(String),
    /// Leave the form.
    Cancelled,
}

/// The variant, never the answer or the sentence.
impl<V> Debug for ControlOutcome<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Ignored => "Ignored",
            Self::Consumed => "Consumed",
            Self::Submitted(_) => "Submitted",
            Self::Back => "Back",
            Self::Failed(_) => "Failed",
            Self::Cancelled => "Cancelled",
        })
    }
}
```

Create `crates/avandar-tui-widgets/src/input/form/settings.rs`:

```rust
//! The keys and the hint of a form.

use crossterm::event::KeyCode;

use crate::command::motion::{KeyChord, MotionTable};

/// What a key of the form asks for, whatever the view is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormMotion {
    /// To the view before, or out of the form on the first one.
    Back,
    /// To the app's first screen.
    Home,
    /// Out of the form, without the answers.
    Cancel,
}

/// The keys and the hint of a form.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct FormSettings {
    /// Default: Left and `BackTab` go back, Esc goes home, Ctrl+C and Ctrl+D
    /// cancel. A held key does each of them once.
    pub keys: MotionTable<FormMotion>,
    /// The last row, muted. Default: none.
    pub hint: Option<String>,
}

impl Default for FormSettings {
    fn default() -> Self {
        let keys = MotionTable::new([
            (KeyChord::plain(KeyCode::Left), FormMotion::Back),
            (KeyChord::plain(KeyCode::BackTab), FormMotion::Back),
            (KeyChord::plain(KeyCode::Esc), FormMotion::Home),
            (KeyChord::ctrl('c'), FormMotion::Cancel),
            (KeyChord::ctrl('d'), FormMotion::Cancel),
        ]);
        Self {
            keys: keys.with_press_only(|_| true),
            hint: None,
        }
    }
}

impl FormSettings {
    /// Other keys. A table that should leave once per press says so with
    /// [`MotionTable::with_press_only`].
    #[must_use]
    pub fn with_keys(mut self, keys: MotionTable<FormMotion>) -> Self {
        self.keys = keys;
        self
    }

    /// A last row that says what the keys do.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}
```

Create `crates/avandar-tui-widgets/src/input/form/view.rs`:

```rust
//! The rows of a form.

use ratatui::layout::Size;
use ratatui::text::Line;

use crate::draw::count_cells;
use crate::input::view::text_lines;
use crate::pick::view::{last_row, stack_lines};
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::WidthLimit;

/// How a form shares its height.
pub struct FormLayout {
    pub num_control_rows: u16,
    num_error_rows: u16,
    has_hint: bool,
}

/// One row for the control first, then the error, then the hint, and the
/// control takes the rest.
pub fn split_rows(error: Option<&str>, has_wanted_hint: bool, size: Size) -> FormLayout {
    let theme = Theme::from_palette(Palette::NoColor);
    let num_wanted = error.map_or(0, |error| error_lines(error, size.width, &theme).len());
    let num_free = size.height.saturating_sub(1);
    let num_error_rows = u16::try_from(num_wanted).unwrap_or(u16::MAX).min(num_free);
    let has_hint = has_wanted_hint && num_free > num_error_rows;
    FormLayout {
        num_control_rows: size.height - num_error_rows - u16::from(has_hint),
        num_error_rows,
        has_hint,
    }
}

/// Exactly `size.height` lines, none wider than `size.width`. The error comes
/// right below the text of the control, and below `cursor_row`.
pub fn stack_rows(
    mut control: Vec<Line<'static>>,
    cursor_row: Option<u16>,
    (error, hint): (Option<&str>, Option<&str>),
    size: Size,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let layout = split_rows(error, hint.is_some(), size);
    control.truncate(layout.num_control_rows.into());
    if let Some(error) = error {
        let last_text = control
            .iter()
            .rposition(|line| count_cells(&line.spans) > 0);
        let num_text_rows = last_text.map_or(0, |row| row + 1);
        let num_typed_rows = cursor_row.map_or(0, |row| usize::from(row) + 1);
        control.truncate(num_text_rows.max(num_typed_rows));
        let error = error_lines(error, size.width, theme).into_iter();
        control.extend(error.take(layout.num_error_rows.into()));
    }
    let hint = last_row(None, hint, theme).filter(|_| layout.has_hint);
    let num_rows = size.height - u16::from(layout.has_hint);
    stack_lines(Vec::new(), control, num_rows, hint, size)
}

fn error_lines(error: &str, width: u16, theme: &Theme) -> Vec<Line<'static>> {
    text_lines(error, theme.style(Role::Error), WidthLimit::Cells(width))
}
```

Create `crates/avandar-tui-widgets/src/input/form/state.rs`:

```rust
//! A form being filled in.

use std::collections::BTreeMap;
use std::fmt::{self, Debug, Formatter};
use std::time::Instant;

use crossterm::event::{KeyEvent, KeyEventKind};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::view::{FormLayout, split_rows, stack_rows};
use super::{Control, ControlOutcome, FormModel, FormMotion, FormSettings};
use crate::draw::LinesWidget;
use crate::style::theme::Theme;

type BoxedControl<M> = Box<dyn Control<<M as FormModel>::Context, <M as FormModel>::Value>>;

/// A form being filled in.
///
/// Each view's control stays in the form with what was typed or turned. Going
/// back follows the views that were shown, and shows each as it was left.
pub struct FormState<M: FormModel> {
    model: M,
    settings: FormSettings,
    /// The views from the first to the one on the screen, as they were shown.
    /// Each has a control.
    shown: Vec<M::View>,
    controls: BTreeMap<M::View, BoxedControl<M>>,
    error: Option<String>,
    /// The size of the last draw.
    size: Option<Size>,
}

/// What a key, a paste or a tick did.
#[must_use]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum FormOutcome<O> {
    /// Nothing the form has a use for.
    Ignored,
    /// The form took it. It may need drawing again.
    Consumed,
    /// Another view shows.
    Moved,
    /// Back on the first view. The answers are kept: the same form can be
    /// shown again.
    Suspended,
    /// The key for leaving to the app's first screen.
    WentHome,
    /// The key for leaving without the answers.
    Cancelled,
    /// No view is left, and this is what the answers make.
    Completed(O),
}

impl<M: FormModel> FormState<M> {
    /// Shows the first view of the route.
    #[must_use]
    pub fn new(model: M, context: &M::Context) -> Self {
        let mut form = Self {
            settings: FormSettings::default(),
            shown: Vec::new(),
            controls: BTreeMap::new(),
            error: None,
            size: None,
            model,
        };
        if let Some(first_view) = form.model.route().into_iter().next() {
            form.go_on_to(first_view, context);
        }
        form
    }

    /// The form with other settings.
    #[must_use]
    pub fn with_settings(mut self, settings: FormSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The answers so far, in the app's own terms.
    #[must_use]
    pub const fn model(&self) -> &M {
        &self.model
    }

    /// The view on the screen. `None` when the route is empty: there is nothing
    /// to ask.
    #[must_use]
    pub fn view(&self) -> Option<&M::View> {
        self.shown.last()
    }

    /// The error on the screen.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The output, for a form with nothing to ask.
    pub fn complete(&mut self, context: &M::Context) -> FormOutcome<M::Output> {
        match self.model.output(context) {
            Ok(output) => FormOutcome::Completed(output),
            Err(reason) => self.refuse(reason),
        }
    }

    /// Reads one key. The form's own keys come first, unless the control wants
    /// the key. An error goes away with the first key that is used.
    pub fn handle_key(&mut self, key: &KeyEvent, context: &M::Context) -> FormOutcome<M::Output> {
        if key.kind == KeyEventKind::Release {
            return FormOutcome::Ignored;
        }
        self.refresh(context);
        let is_wanted = self.control().is_some_and(|control| control.wants_key(key));
        if !is_wanted {
            if self.settings.keys.is_repeat_to_drop(key) {
                return FormOutcome::Consumed;
            }
            if let Some(motion) = self.settings.keys.motion_for(key).copied() {
                return self.apply(motion, context);
            }
        }
        let outcome = self.control_mut().map(|it| it.handle_key(key, context));
        self.settle_input(outcome, context)
    }

    /// Pastes into the view on the screen.
    pub fn handle_paste(&mut self, text: &str, context: &M::Context) -> FormOutcome<M::Output> {
        self.refresh(context);
        let outcome = self.control_mut().map(|it| it.handle_paste(text, context));
        self.settle_input(outcome, context)
    }

    /// When [`FormState::tick`] has something to do, with no key in between.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.control()?.next_deadline()
    }

    /// Does what is due at `now`.
    pub fn tick(&mut self, now: Instant, context: &M::Context) -> FormOutcome<M::Output> {
        self.refresh(context);
        let outcome = self.control_mut().map(|it| it.tick(now, context));
        self.settle(outcome.unwrap_or(ControlOutcome::Ignored), context)
    }

    /// Brings the shown view up to date with the app's context: a clock that
    /// moved on, a list that finished loading. Call it before drawing, since
    /// drawing sees no context. It changes no answer, no error and no view.
    pub fn refresh(&mut self, context: &M::Context) {
        if let Some(control) = self.control_mut() {
            control.refresh(context);
        }
    }

    /// The size of the form, for an app that draws without a frame. The widget
    /// calls it itself.
    pub fn record_size(&mut self, size: Size) {
        self.size = Some(size);
        self.record_control_size();
    }

    /// Where the terminal's cursor goes when the form is drawn in `area`.
    #[must_use]
    pub fn cursor_position(&self, area: Rect) -> Option<Position> {
        let height = self.split_rows(area.as_size()).num_control_rows;
        self.control()?.cursor_position(Rect { height, ..area })
    }

    /// The control of the view, the error under it, and the hint in the last
    /// row.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let height = self.split_rows(size).num_control_rows;
        let control_size = Size { height, ..size };
        let control = self.control();
        let lines = control.map(|control| control.to_lines(control_size, theme));
        let cursor = self.cursor_position(Rect::from(size));
        let texts = (self.error(), self.settings.hint.as_deref());
        stack_rows(
            lines.unwrap_or_default(),
            cursor.map(|cursor| cursor.y),
            texts,
            size,
            theme,
        )
    }

    /// The form as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            self.record_size(area.as_size());
            self.to_lines(area.as_size(), theme)
        })
    }

    fn control(&self) -> Option<&BoxedControl<M>> {
        self.controls.get(self.shown.last()?)
    }

    fn control_mut(&mut self) -> Option<&mut BoxedControl<M>> {
        self.controls.get_mut(self.shown.last()?)
    }

    fn apply(&mut self, motion: FormMotion, context: &M::Context) -> FormOutcome<M::Output> {
        self.clear_error();
        match motion {
            FormMotion::Back => self.go_back(context),
            FormMotion::Home => FormOutcome::WentHome,
            FormMotion::Cancel => FormOutcome::Cancelled,
        }
    }

    /// What a person typed took the error away, unless it was not used.
    fn settle_input(
        &mut self,
        outcome: Option<ControlOutcome<M::Value>>,
        context: &M::Context,
    ) -> FormOutcome<M::Output> {
        match outcome {
            None | Some(ControlOutcome::Ignored) => FormOutcome::Ignored,
            Some(outcome) => {
                self.clear_error();
                self.settle(outcome, context)
            }
        }
    }

    fn settle(
        &mut self,
        outcome: ControlOutcome<M::Value>,
        context: &M::Context,
    ) -> FormOutcome<M::Output> {
        match outcome {
            ControlOutcome::Ignored => FormOutcome::Ignored,
            ControlOutcome::Consumed => FormOutcome::Consumed,
            ControlOutcome::Submitted(value) => self.accept(value, context),
            ControlOutcome::Back => self.go_back(context),
            ControlOutcome::Failed(reason) => self.fail(reason, context),
            ControlOutcome::Cancelled => FormOutcome::Cancelled,
        }
    }

    fn accept(&mut self, value: M::Value, context: &M::Context) -> FormOutcome<M::Output> {
        let Some(view) = self.shown.last().cloned() else {
            return FormOutcome::Ignored;
        };
        if let Err(reason) = self.model.accept(&view, value, context) {
            return self.refuse(reason);
        }
        if let Some(control) = self.control_mut() {
            control.answer_accepted();
        }
        match self.model.view_after(&view) {
            Some(next_view) => {
                self.go_on_to(next_view, context);
                FormOutcome::Moved
            }
            None => self.complete(context),
        }
    }

    /// Shows `view`, with the control it had when the form was there before.
    ///
    /// A view on the way from the first one to this one is where that way ends
    /// now: Back leads to the view before it. Its control is made again, since
    /// it shows answers given since, as a hub does.
    fn go_on_to(&mut self, view: M::View, context: &M::Context) {
        if let Some(place) = self.shown.iter().position(|shown| *shown == view) {
            self.shown.truncate(place);
            self.controls.remove(&view);
        }
        self.controls
            .entry(view.clone())
            .or_insert_with(|| self.model.create_control(&view, context));
        self.shown.push(view);
        self.refresh(context);
        self.record_control_size();
    }

    fn go_back(&mut self, context: &M::Context) -> FormOutcome<M::Output> {
        if self.shown.len() < 2 {
            return FormOutcome::Suspended;
        }
        self.shown.pop();
        self.refresh(context);
        self.record_control_size();
        FormOutcome::Moved
    }

    /// The step that failed starts over when the form comes to it again.
    fn fail(&mut self, reason: String, context: &M::Context) -> FormOutcome<M::Output> {
        let failed_view = self.shown.last().cloned();
        let outcome = self.go_back(context);
        let has_moved = matches!(outcome, FormOutcome::Moved);
        if let Some(view) = failed_view.filter(|_| has_moved) {
            self.controls.remove(&view);
        }
        let refused = self.refuse(reason);
        if has_moved { outcome } else { refused }
    }

    fn refuse(&mut self, reason: String) -> FormOutcome<M::Output> {
        self.error = Some(reason);
        self.record_control_size();
        FormOutcome::Consumed
    }

    fn clear_error(&mut self) {
        if self.error.take().is_some() {
            self.record_control_size();
        }
    }

    /// The control has the rows the error and the hint leave.
    fn record_control_size(&mut self) {
        let Some(size) = self.size else {
            return;
        };
        let height = self.split_rows(size).num_control_rows;
        if let Some(control) = self.control_mut() {
            control.record_size(Size { height, ..size });
        }
    }

    fn split_rows(&self, size: Size) -> FormLayout {
        split_rows(self.error(), self.settings.hint.is_some(), size)
    }
}

/// The name of the type and how many views were asked, never an answer.
impl<M: FormModel> Debug for FormState<M> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FormState")
            .field("num_shown_views", &self.shown.len())
            .field("has_error", &self.error.is_some())
            .finish_non_exhaustive()
    }
}

/// The variant, never the output.
impl<O> Debug for FormOutcome<O> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Ignored => "Ignored",
            Self::Consumed => "Consumed",
            Self::Moved => "Moved",
            Self::Suspended => "Suspended",
            Self::WentHome => "WentHome",
            Self::Cancelled => "Cancelled",
            Self::Completed(_) => "Completed",
        })
    }
}
```

Create `crates/avandar-tui-widgets/src/input/form.rs`:

```rust
//! A form asks one view at a time.
//!
//! The app writes a model: which views there are given the answers so far, what
//! each view asks with, and what the answers make. The toolkit keeps the
//! answers, moves between the views and shows what is wrong.
//!
//! | Part | For |
//! | --- | --- |
//! | [`FormModel`] | What the app writes |
//! | [`Control`] | What asks for one value. |
//! | [`FormState`] | A form being filled in |

pub mod control;
mod settings;
mod state;
mod view;

pub use control::{Control, ControlOutcome};
pub use settings::{FormMotion, FormSettings};
pub use state::{FormOutcome, FormState};

/// What a form asks, in the app's terms.
pub trait FormModel {
    /// Names a view. An enum, or a field with the item it belongs to.
    type View: Clone + Ord;
    /// What a view answers with.
    type Value;
    /// What the app passes through to its views: a clock, a catalog, limits.
    type Context;
    /// What the finished form makes.
    type Output;

    /// The views in order, given the answers so far. Read again after every
    /// answer.
    fn route(&self) -> Vec<Self::View>;

    /// The control that asks for `view`, filled in with what is known.
    fn create_control(
        &self,
        view: &Self::View,
        context: &Self::Context,
    ) -> Box<dyn Control<Self::Context, Self::Value>>;

    /// Takes an answer.
    ///
    /// # Errors
    ///
    /// The sentence to show. The view stays.
    fn accept(
        &mut self,
        view: &Self::View,
        value: Self::Value,
        context: &Self::Context,
    ) -> Result<(), String>;

    /// The view after `view`, or `None` when the form is done asking. By
    /// default the next one of the route, and `None` for a view that left it.
    fn view_after(&self, view: &Self::View) -> Option<Self::View> {
        let mut later_views = self.route().into_iter().skip_while(|asked| asked != view);
        later_views.next()?;
        later_views.next()
    }

    /// Called when no view is left.
    ///
    /// # Errors
    ///
    /// The sentence to show on the last view.
    fn output(&self, context: &Self::Context) -> Result<Self::Output, String>;
}

#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod tests;
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features --lib`

Expected: PASS, at least 451 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add forms that ask one view at a time"
```

### Task 3: A control for every part

**Files:**

- Create: `src/input/form/controls.rs`, `src/input/form/controls/typed.rs`,
  `src/input/form/controls/picked.rs`, `src/input/form/controls/dials.rs`,
  `src/input/form/controls/time.rs`, `src/input/form/controls/tests.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `src/input/form.rs`, `src/input/text.rs`, `src/input/line.rs`,
  `src/input/compose.rs`, `src/input/dial.rs`, `src/input/amount_dial.rs`,
  `src/input/time_dial.rs`, `src/pick/core.rs`, `src/pick/select.rs`,
  `src/pick/listing/state.rs`, all in `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/form.rs`, replace:

```rust
//! | [`Control`] | What asks for one value. |
//! | [`FormState`] | A form being filled in |

pub mod control;
```

with:

```rust
//! | [`Control`] | What asks for one value. [`controls`] has one for each part of the toolkit. |
//! | [`FormState`] | A form being filled in |
//!
//! ```
//! use avandar_tui_widgets::input::form::controls::TextControl;
//! use avandar_tui_widgets::input::form::{Control, FormModel, FormOutcome, FormState};
//! use avandar_tui_widgets::input::TextFieldState;
//! use crossterm::event::{KeyCode, KeyEvent};
//!
//! #[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
//! enum Asked {
//!     Title,
//!     Place,
//! }
//!
//! #[derive(Default)]
//! struct NewPage {
//!     title: String,
//!     place: String,
//! }
//!
//! impl FormModel for NewPage {
//!     type View = Asked;
//!     type Value = String;
//!     type Context = ();
//!     type Output = String;
//!
//!     fn route(&self) -> Vec<Asked> {
//!         vec![Asked::Title, Asked::Place]
//!     }
//!
//!     fn create_control(&self, view: &Asked, _: &()) -> Box<dyn Control<(), String>> {
//!         let label = match view {
//!             Asked::Title => "What is it called?",
//!             Asked::Place => "Where does it go?",
//!         };
//!         Box::new(TextControl::new(TextFieldState::new(label), str::to_owned))
//!     }
//!
//!     fn accept(&mut self, view: &Asked, value: String, _: &()) -> Result<(), String> {
//!         if value.is_empty() {
//!             return Err("one word is enough".to_owned());
//!         }
//!         match view {
//!             Asked::Title => self.title = value,
//!             Asked::Place => self.place = value,
//!         }
//!         Ok(())
//!     }
//!
//!     fn output(&self, _: &()) -> Result<String, String> {
//!         Ok(format!("{}/{}", self.place, self.title))
//!     }
//! }
//!
//! let mut form = FormState::new(NewPage::default(), &());
//! let enter = KeyEvent::from(KeyCode::Enter);
//! let _ = form.handle_paste("june", &());
//! assert_eq!(form.handle_key(&enter, &()), FormOutcome::Moved);
//! let _ = form.handle_paste("notes", &());
//! let outcome = form.handle_key(&enter, &());
//! assert_eq!(outcome, FormOutcome::Completed("notes/june".to_owned()));
//! ```

pub mod control;
pub mod controls;
```

Create `crates/avandar-tui-widgets/src/input/form/controls/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Rect, Size};

use super::{
    AmountControl, ComposeControl, ConfirmControl, DialControl, ListingControl, SelectControl,
    TextControl,
};
use crate::input::form::{Control, ControlOutcome};
use crate::input::{
    AmountDialState, AmountNotch, AmountUnit, ComposeState, ConfirmState, DialState, LineSettings,
    TextFieldState, Wheel,
};
use crate::pick::{
    Listing, ListingColumn, ListingRow, ListingState, Select, SelectRow, SelectState,
};
use crate::style::theme::{Paint, Palette, Role, Theme};

const LEFT: KeyEvent = KeyEvent::new(KeyCode::Left, KeyModifiers::NONE);
const LETTER_A: KeyEvent = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE);
const CTRL_C: KeyEvent = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);

fn press<V>(control: &mut dyn Control<(), V>, code: KeyCode) -> ControlOutcome<V> {
    control.handle_key(&KeyEvent::from(code), &())
}

fn wants(control: &dyn Control<(), String>, code: KeyCode) -> bool {
    control.wants_key(&KeyEvent::from(code))
}

fn rows_of(control: &dyn Control<(), String>, width: u16, height: u16) -> Vec<String> {
    let theme = Theme::from_palette(Palette::NoColor);
    let lines = control.to_lines(Size::new(width, height), &theme);
    lines.iter().map(ToString::to_string).collect()
}

fn create_select() -> SelectControl<u8, String> {
    let rows = vec![SelectRow::new(1, "one"), SelectRow::new(2, "two")];
    let select = SelectState::new(Select::new("Which?", rows));
    SelectControl::new(select, u8::to_string)
}

fn create_listing() -> ListingControl<u8, String> {
    let columns = vec![ListingColumn {
        header: "name".to_owned(),
        paint: Paint::Role(Role::Value),
    }];
    let to_row = |(key, name): (u8, &str)| ListingRow::new(key, vec![name.to_owned()]);
    let rows = [(1, "june"), (2, "july")].map(to_row).to_vec();
    let listing = ListingState::new(Listing::new("Pages", columns, rows));
    ListingControl::new(listing, u8::to_string)
}

#[test]
fn text_and_compose_submit_what_was_typed() {
    let field = TextFieldState::new("Name").with_text("jun");
    let mut text = TextControl::new(field, str::to_uppercase);
    let mut compose = ComposeControl::new(ComposeState::from_text("jun"), str::to_uppercase);
    for control in [
        &mut text as &mut dyn Control<(), String>,
        &mut compose as &mut dyn Control<(), String>,
    ] {
        assert_eq!(press(control, KeyCode::Char('e')), ControlOutcome::Consumed);
        assert_eq!(control.handle_paste("!", &()), ControlOutcome::Consumed);
        let answer = ControlOutcome::Submitted("JUNE!".to_owned());
        assert_eq!(press(control, KeyCode::Enter), answer);
        assert_eq!(press(control, KeyCode::Esc), ControlOutcome::Cancelled);
        assert_eq!(press(control, KeyCode::F(1)), ControlOutcome::Ignored);
        assert!(control.cursor_position(Rect::new(0, 0, 9, 3)).is_some());
    }
}

#[test]
fn a_field_wants_the_keys_its_editor_uses() {
    let text = TextControl::new(TextFieldState::new("Name").with_text("a"), str::to_owned);
    let compose = ComposeControl::new(ComposeState::from_text("a"), str::to_owned);
    for control in [&text as &dyn Control<(), String>, &compose] {
        for code in [
            KeyCode::Char('q'),
            KeyCode::Backspace,
            KeyCode::Left,
            KeyCode::Right,
        ] {
            assert!(wants(control, code), "{code}");
        }
        for code in [KeyCode::Esc, KeyCode::BackTab, KeyCode::Enter] {
            assert!(!wants(control, code), "{code}");
        }
        assert!(!control.wants_key(&CTRL_C));
    }
    assert!(wants(&compose, KeyCode::Up));
    assert!(!wants(&text, KeyCode::Up));
}

#[test]
fn a_field_leaves_the_keys_it_has_no_use_for() {
    let settings = LineSettings::default().with_cursor_movable(false);
    let field = TextFieldState::new("Name")
        .with_line_settings(settings)
        .with_text("a");
    let mut control = TextControl::new(field, str::to_owned);
    assert!(!wants(&control, KeyCode::Left));
    assert!(wants(&control, KeyCode::Backspace));
    // With nothing to delete, Backspace is free for the form.
    let _ = press(&mut control, KeyCode::Backspace);
    assert!(!wants(&control, KeyCode::Backspace));
}

#[test]
fn a_field_stays_on_the_screen_in_one_row() {
    let field = TextFieldState::new("Name").with_text("june");
    let control = TextControl::new(field, str::to_owned);
    assert_eq!(rows_of(&control, 9, 1), ["june"]);
}

#[test]
fn a_prompt_submits_its_value_and_goes_back_by_its_own_table() {
    let mut control = create_select();
    assert_eq!(press(&mut control, KeyCode::Down), ControlOutcome::Consumed);
    let answer = ControlOutcome::Submitted("2".to_owned());
    assert_eq!(press(&mut control, KeyCode::Enter), answer);
    for code in [KeyCode::Char('h'), KeyCode::Backspace, KeyCode::Left] {
        assert_eq!(press(&mut control, code), ControlOutcome::Back);
        assert!(!wants(&control, code));
    }
    assert_eq!(press(&mut control, KeyCode::Esc), ControlOutcome::Cancelled);
    assert_eq!(press(&mut control, KeyCode::F(1)), ControlOutcome::Ignored);
    Control::<(), String>::record_size(&mut control, Size::new(20, 2));
    assert_eq!(control.part().page_rows(), 1);
    assert_eq!(rows_of(&control, 20, 3)[0], "Which?");
}

#[test]
fn a_listing_submits_its_key_and_goes_back_by_its_own_table() {
    let mut control = create_listing();
    let answer = ControlOutcome::Submitted("1".to_owned());
    assert_eq!(press(&mut control, KeyCode::Enter), answer);
    let outcome = press(&mut control, KeyCode::Char('h'));
    assert_eq!(outcome, ControlOutcome::Back);
    let outcome = press(&mut control, KeyCode::Char('q'));
    assert_eq!(outcome, ControlOutcome::Cancelled);
    assert_eq!(press(&mut control, KeyCode::F(1)), ControlOutcome::Ignored);
}

#[test]
fn a_listing_wants_every_key_but_escape_while_it_is_searched() {
    let mut control = create_listing();
    let codes = [KeyCode::Left, KeyCode::BackTab, KeyCode::Char('h')];
    assert!(codes.iter().all(|code| !wants(&control, *code)));
    let _ = press(&mut control, KeyCode::Char('/'));
    assert!(codes.iter().all(|code| wants(&control, *code)));
    assert!(!wants(&control, KeyCode::Esc));
    let outcome = Control::<(), String>::handle_paste(&mut control, "july", &());
    assert_eq!(outcome, ControlOutcome::Consumed);
    let area = Rect::new(0, 0, 40, 5);
    let cursor = Control::<(), String>::cursor_position(&control, area);
    assert!(cursor.is_some());
    // The letter is typed, and is not the table's Back.
    let outcome = press(&mut control, KeyCode::Char('h'));
    assert_eq!(outcome, ControlOutcome::Consumed);
    assert_eq!(control.part().query(), "julyh");
}

#[test]
fn a_question_submits_the_answer_of_its_button() {
    let question = ConfirmState::yes_no("Empty it?", true);
    let mut control = ConfirmControl::new(question, bool::to_string);
    // The focus is on the second button, and Left has somewhere to go.
    assert!(wants(&control, KeyCode::Left));
    let _ = press(&mut control, KeyCode::Left);
    assert!(!wants(&control, KeyCode::Left));
    let answer = ControlOutcome::Submitted("true".to_owned());
    assert_eq!(press(&mut control, KeyCode::Enter), answer);
    assert_eq!(press(&mut control, KeyCode::Esc), ControlOutcome::Cancelled);
    assert_eq!(press(&mut control, KeyCode::F(1)), ControlOutcome::Ignored);
    assert!(control.part_mut().focus_button(1));
    assert_eq!(rows_of(&control, 20, 4)[0], "Empty it?");
}

#[test]
fn a_dial_submits_its_wheels() {
    let wheel = || Wheel::new((0..10).map(|digit| digit.to_string()).collect());
    let dial = DialState::new("How far?", vec![wheel(), wheel()]);
    let mut control = DialControl::new(dial, |wheels: &[Wheel]| {
        wheels
            .iter()
            .map(|wheel| wheel.position().to_string())
            .collect()
    });
    assert!(!wants(&control, KeyCode::Left));
    let _ = press(&mut control, KeyCode::Right);
    assert_eq!(control.part().column(), 1);
    assert!(wants(&control, KeyCode::Left));
    let _ = press(&mut control, KeyCode::Up);
    let position = control.part().wheels()[1].position();
    let answer = ControlOutcome::Submitted(format!("0{position}"));
    assert_eq!(press(&mut control, KeyCode::Enter), answer);
    assert_eq!(press(&mut control, KeyCode::Esc), ControlOutcome::Cancelled);
    let outcome = Control::<(), String>::handle_key(&mut control, &LETTER_A, &());
    assert_ne!(outcome, ControlOutcome::Cancelled);
}

#[test]
fn an_amount_submits_its_measure_and_unit() {
    let notch = |amount: f64| AmountNotch {
        amount,
        label: amount.to_string(),
    };
    let unit = |name: &str| AmountUnit {
        name: name.to_owned(),
        notches: vec![notch(1.0), notch(2.0)],
        leap: 1,
    };
    let units = vec![unit("km"), unit("mi")];
    let dial = AmountDialState::new("How far?", units, 0, 2.0);
    let mut control = AmountControl::new(dial, |dial: &AmountDialState| {
        format!("{} in {}", dial.amount(), dial.unit())
    });
    assert!(!Control::<(), String>::wants_key(&control, &LEFT));
    let answer = ControlOutcome::Submitted("2 in 0".to_owned());
    assert_eq!(press(&mut control, KeyCode::Enter), answer);
    assert_eq!(press(&mut control, KeyCode::Up), ControlOutcome::Consumed);
    assert_eq!(press(&mut control, KeyCode::Esc), ControlOutcome::Cancelled);
    assert_eq!(rows_of(&control, 20, 9)[0], "How far?");
}

#[cfg(feature = "jiff")]
#[test]
fn a_time_follows_the_clock_of_the_context() {
    use jiff::tz::TimeZone;
    use jiff::{Timestamp, ZonedDateTime};

    use super::TimeControl;
    use crate::input::{TimeDialSettings, TimeDialState};

    let to_time = |second: &i64| -> ZonedDateTime {
        let time = Timestamp::from_second(*second).expect("a second in range");
        time.to_zoned_datetime(TimeZone::UTC)
    };
    let dial = TimeDialState::new("When?", to_time(&0), TimeDialSettings::default());
    let mut control = TimeControl::new(dial, to_time, |time| time.timestamp().as_second());
    control.refresh(&7200);
    let enter = KeyEvent::from(KeyCode::Enter);
    let outcome = control.handle_key(&enter, &7200);
    assert_eq!(outcome, ControlOutcome::Submitted(7200));

    // An hour ago stays an hour ago when the clock moves on.
    let _ = control.handle_key(&KeyEvent::from(KeyCode::Up), &7200);
    let chosen = control.part().time();
    assert!(!control.part().is_now());
    control.refresh(&7260);
    assert_eq!(control.part().time(), chosen);
    let is_wanted = Control::<i64, i64>::wants_key(&control, &LEFT);
    assert!(is_wanted, "the dial opens on its second column");
    let escape = KeyEvent::from(KeyCode::Esc);
    let outcome = control.handle_key(&escape, &7260);
    assert_eq!(outcome, ControlOutcome::Cancelled);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features --lib`

Expected: FAIL with ``error[E0583]: file not found for module `controls` ``.

- [ ] **Step 3: Let the parts answer a control**

A control needs to know which keys its editor would use, which key means Back in a
list's own table, and the rows a dial or a field shows in a size. The parts know
all three.

In `crates/avandar-tui-widgets/src/input/line.rs`, replace:

```rust
        self.cursor
```

with:

```rust
        self.cursor
    }

    /// Whether `key` types, deletes or moves here.
    pub(super) fn uses_key(&self, key: &KeyEvent) -> bool {
        keys::command_for_key(key).is_some_and(|command| match command {
            LineCommand::Insert(_) => true,
            LineCommand::Delete(_) => !self.text.is_empty(),
            LineCommand::Move(_) => self.settings.is_cursor_movable,
        })
```

In `crates/avandar-tui-widgets/src/input/text.rs`, replace:

```rust
    fn lines_in(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
```

with:

```rust
    pub(super) fn lines_in(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
```

In `crates/avandar-tui-widgets/src/input/text.rs`, replace:

```rust
        lines.drain(..num_hidden_lines(field_row, field_row, size.height).min(lines.len()));
        lines
    }
```

with:

```rust
        lines.drain(..num_hidden_lines(field_row, field_row, size.height).min(lines.len()));
        lines
    }

    /// Whether the field types, deletes or moves with `key`.
    pub(super) fn uses_key(&self, key: &KeyEvent) -> bool {
        self.editor.uses_key(key)
    }
```

In `crates/avandar-tui-widgets/src/input/compose.rs`, replace:

```rust
            ComposeOutcome::Consumed
        }
    }
```

with:

```rust
            ComposeOutcome::Consumed
        }
    }

    /// Whether `key` types, deletes or moves here.
    pub(super) fn uses_key(&self, key: &KeyEvent) -> bool {
        let is_for_editor = command_for_key(key).is_some_and(|command| {
            !matches!(command, LineCommand::Delete(_)) || !self.text.is_empty()
        });
        let is_new_line = NEW_LINE_KEYS.iter().any(|chord| chord.matches(key));
        is_for_editor || is_new_line || self.rows_for_key(key).is_some()
    }
```

In `crates/avandar-tui-widgets/src/input/dial.rs`, replace:

```rust
    fn lines_in(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
```

with:

```rust
    pub(super) fn lines_in(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
```

In `crates/avandar-tui-widgets/src/input/amount_dial.rs`, replace:

```rust

    /// The dial as a widget.
```

with:

```rust

    /// The columns, for a control that draws them and asks where the focus is.
    pub(super) const fn wheels(&self) -> &DialState {
        &self.dial
    }

    /// The dial as a widget.
```

In `crates/avandar-tui-widgets/src/input/time_dial.rs`, replace:

```rust

    /// The dial as a widget.
```

with:

```rust

    /// The columns, for a control that draws them and asks where the focus is.
    pub(super) const fn wheels(&self) -> &DialState {
        &self.dial
    }

    /// The dial as a widget.
```

In `crates/avandar-tui-widgets/src/pick/core.rs`, replace:

```rust
        self.first_line
```

with:

```rust
        self.first_line
    }

    /// Whether the table of the list says to go back on `key`.
    pub fn is_back_key(&self, key: &KeyEvent) -> bool {
        self.settings.keys.motion_for(key) == Some(&Motion::Back)
```

In `crates/avandar-tui-widgets/src/pick/select.rs`, replace:

```rust

    /// Reads one key.
```

with:

```rust

    /// Whether the table of the settings says to go back on `key`.
    pub(crate) fn is_back_key(&self, key: &KeyEvent) -> bool {
        self.list.is_back_key(key)
    }

    /// Reads one key.
```

In `crates/avandar-tui-widgets/src/pick/listing/state.rs`, replace:

```rust
        position.is_some_and(|position| self.list.set_position(position))
```

with:

```rust
        position.is_some_and(|position| self.list.set_position(position))
    }

    /// Whether the table of the settings says to go back on `key`.
    pub(crate) fn is_back_key(&self, key: &KeyEvent) -> bool {
        self.list.is_back_key(key)
```

- [ ] **Step 4: Write the controls**

Create `crates/avandar-tui-widgets/src/input/form/controls.rs`:

```rust
//! One control for each part that asks for something.
//!
//! Each of them wraps one part. `to_value` turns the part's answer into the
//! form's, and `part` and `part_mut` reach what the wrapper does not cover.
//!
//! | The part answers | The control answers |
//! | --- | --- |
//! | `Submitted`, `Chosen`, `Answered` | `Submitted`, with `to_value` of the answer |
//! | `Cancelled`, for a key that is `Back` in the list's table | `Back` |
//! | `Cancelled`, for any other key | `Cancelled` |
//! | `Ignored` | `Ignored` |
//! | Anything else | `Consumed` |
//!
//! | Control | Keys it wants before the form's own |
//! | --- | --- |
//! | Text, compose | Every key the editor uses, Left and Right only while the cursor is movable |
//! | Listing | Every key but Esc while its search is open, none otherwise |
//! | Select | None |
//! | Confirm, dials | Left, while it is not on its first button or column |
//!
//! A dial whose columns depend on each other, or that has two forms, needs the
//! app between a turn and the next draw. That is a control of the app's own
//! around [`DialState`](crate::input::DialState).

mod dials;
mod picked;
#[cfg(feature = "jiff")]
mod time;
mod typed;

use crossterm::event::{KeyCode, KeyEvent};

use crate::command::motion::KeyChord;

pub use dials::{AmountControl, DialControl};
pub use picked::{ConfirmControl, ListingControl, SelectControl};
#[cfg(feature = "jiff")]
pub use time::TimeControl;
pub use typed::{ComposeControl, TextControl};

#[cfg(test)]
mod tests;

/// What a control makes of its part's answer.
type ToValue<A, V> = Box<dyn Fn(&A) -> V>;

/// Whether `key` moves the focus to the left, away from `place`.
fn moves_left_from(place: usize, key: &KeyEvent) -> bool {
    place > 0 && KeyChord::plain(KeyCode::Left).matches(key)
}
```

Create `crates/avandar-tui-widgets/src/input/form/controls/typed.rs`:

```rust
//! Controls that are typed into.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

use super::ToValue;
use crate::input::compose::{ComposeOutcome, ComposeState};
use crate::input::form::{Control, ControlOutcome};
use crate::input::text::{TextFieldOutcome, TextFieldState};
use crate::style::theme::Theme;

/// A [`TextFieldState`] that asks for a value.
pub struct TextControl<V> {
    field: TextFieldState,
    to_value: ToValue<str, V>,
}

impl<V> TextControl<V> {
    /// `to_value` gets what was typed.
    pub fn new(field: TextFieldState, to_value: impl Fn(&str) -> V + 'static) -> Self {
        Self {
            field,
            to_value: Box::new(to_value),
        }
    }

    /// The field.
    #[must_use]
    pub const fn part(&self) -> &TextFieldState {
        &self.field
    }

    /// The field, to change it.
    pub const fn part_mut(&mut self) -> &mut TextFieldState {
        &mut self.field
    }

    fn settle(&self, outcome: TextFieldOutcome) -> ControlOutcome<V> {
        match outcome {
            TextFieldOutcome::Ignored => ControlOutcome::Ignored,
            TextFieldOutcome::Consumed | TextFieldOutcome::Edited => ControlOutcome::Consumed,
            TextFieldOutcome::Submitted => {
                ControlOutcome::Submitted((self.to_value)(self.field.text()))
            }
            TextFieldOutcome::Cancelled => ControlOutcome::Cancelled,
        }
    }
}

impl<C, V> Control<C, V> for TextControl<V> {
    fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<V> {
        let outcome = self.field.handle_key(key);
        self.settle(outcome)
    }

    fn handle_paste(&mut self, text: &str, _: &C) -> ControlOutcome<V> {
        let outcome = self.field.handle_paste(text);
        self.settle(outcome)
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        self.field.uses_key(key)
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        self.field.cursor_position(area)
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.field.lines_in(size, theme)
    }
}

/// The name only: what was typed is nobody else's.
impl<V> Debug for TextControl<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TextControl")
            .finish_non_exhaustive()
    }
}

/// A [`ComposeState`] that asks for a value.
pub struct ComposeControl<V> {
    compose: ComposeState,
    to_value: ToValue<str, V>,
}

impl<V> ComposeControl<V> {
    /// `to_value` gets what was typed, with its line breaks.
    pub fn new(compose: ComposeState, to_value: impl Fn(&str) -> V + 'static) -> Self {
        Self {
            compose,
            to_value: Box::new(to_value),
        }
    }

    /// The message.
    #[must_use]
    pub const fn part(&self) -> &ComposeState {
        &self.compose
    }

    /// The message, to change it.
    pub const fn part_mut(&mut self) -> &mut ComposeState {
        &mut self.compose
    }

    fn settle(&self, outcome: ComposeOutcome) -> ControlOutcome<V> {
        match outcome {
            ComposeOutcome::Ignored => ControlOutcome::Ignored,
            ComposeOutcome::Consumed | ComposeOutcome::Edited => ControlOutcome::Consumed,
            ComposeOutcome::Submitted => {
                ControlOutcome::Submitted((self.to_value)(self.compose.text()))
            }
            ComposeOutcome::Cancelled => ControlOutcome::Cancelled,
        }
    }
}

impl<C, V> Control<C, V> for ComposeControl<V> {
    fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<V> {
        let outcome = self.compose.handle_key(key);
        self.settle(outcome)
    }

    fn handle_paste(&mut self, text: &str, _: &C) -> ControlOutcome<V> {
        let outcome = self.compose.handle_paste(text);
        self.settle(outcome)
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        self.compose.uses_key(key)
    }

    fn record_size(&mut self, size: Size) {
        self.compose.record_size(size);
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        self.compose.cursor_position(area)
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.compose.to_lines(size, theme)
    }
}

/// The name only: what was typed is nobody else's.
impl<V> Debug for ComposeControl<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ComposeControl")
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-widgets/src/input/form/controls/picked.rs`:

```rust
//! Controls that offer answers to pick from.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

use super::{ToValue, moves_left_from};
use crate::command::motion::KeyChord;
use crate::input::confirm::{ConfirmOutcome, ConfirmState};
use crate::input::form::{Control, ControlOutcome};
use crate::pick::listing::{ListingOutcome, ListingState};
use crate::pick::select::{SelectOutcome, SelectState};
use crate::style::theme::Theme;

/// A [`SelectState`] that asks for a value.
pub struct SelectControl<S, V> {
    select: SelectState<S>,
    to_value: ToValue<S, V>,
}

impl<S: Clone, V> SelectControl<S, V> {
    /// `to_value` gets the value of the chosen answer.
    pub fn new(select: SelectState<S>, to_value: impl Fn(&S) -> V + 'static) -> Self {
        Self {
            select,
            to_value: Box::new(to_value),
        }
    }

    /// The prompt.
    #[must_use]
    pub const fn part(&self) -> &SelectState<S> {
        &self.select
    }

    /// The prompt, to change it.
    pub const fn part_mut(&mut self) -> &mut SelectState<S> {
        &mut self.select
    }
}

impl<C, S: Clone, V> Control<C, V> for SelectControl<S, V> {
    fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<V> {
        match self.select.handle_key(key) {
            SelectOutcome::Ignored => ControlOutcome::Ignored,
            SelectOutcome::Consumed => ControlOutcome::Consumed,
            SelectOutcome::Chosen { value, .. } => {
                ControlOutcome::Submitted((self.to_value)(&value))
            }
            SelectOutcome::Cancelled if self.select.is_back_key(key) => ControlOutcome::Back,
            SelectOutcome::Cancelled => ControlOutcome::Cancelled,
        }
    }

    fn record_size(&mut self, size: Size) {
        self.select.record_size(size);
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.select.to_lines(size, theme)
    }
}

/// The name only.
impl<S, V> Debug for SelectControl<S, V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SelectControl")
            .finish_non_exhaustive()
    }
}

/// A [`ListingState`] that asks for a value.
pub struct ListingControl<K, V> {
    listing: ListingState<K>,
    to_value: ToValue<K, V>,
}

impl<K: Clone + PartialEq, V> ListingControl<K, V> {
    /// `to_value` gets the key of the chosen row.
    pub fn new(listing: ListingState<K>, to_value: impl Fn(&K) -> V + 'static) -> Self {
        Self {
            listing,
            to_value: Box::new(to_value),
        }
    }

    /// The listing.
    #[must_use]
    pub const fn part(&self) -> &ListingState<K> {
        &self.listing
    }

    /// The listing, to change it.
    pub const fn part_mut(&mut self) -> &mut ListingState<K> {
        &mut self.listing
    }

    /// `is_back` is about the key, before the listing read it.
    fn settle(&self, outcome: ListingOutcome<K>, is_back: bool) -> ControlOutcome<V> {
        match outcome {
            ListingOutcome::Ignored => ControlOutcome::Ignored,
            ListingOutcome::Consumed => ControlOutcome::Consumed,
            ListingOutcome::Chosen(key) => ControlOutcome::Submitted((self.to_value)(&key)),
            ListingOutcome::Cancelled if is_back => ControlOutcome::Back,
            ListingOutcome::Cancelled => ControlOutcome::Cancelled,
        }
    }
}

impl<C, K: Clone + PartialEq, V> Control<C, V> for ListingControl<K, V> {
    fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<V> {
        let is_back = self.listing.is_back_key(key);
        let outcome = self.listing.handle_key(key);
        self.settle(outcome, is_back)
    }

    fn handle_paste(&mut self, text: &str, _: &C) -> ControlOutcome<V> {
        let outcome = self.listing.handle_paste(text);
        self.settle(outcome, false)
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        self.listing.is_searching() && !KeyChord::plain(KeyCode::Esc).matches(key)
    }

    fn record_size(&mut self, size: Size) {
        self.listing.record_size(size);
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        self.listing.cursor_position(area)
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.listing.to_lines(size, theme)
    }
}

/// The name only: a search is nobody else's.
impl<K, V> Debug for ListingControl<K, V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ListingControl")
            .finish_non_exhaustive()
    }
}

/// A [`ConfirmState`] that asks for a value.
pub struct ConfirmControl<A, V> {
    confirm: ConfirmState<A>,
    to_value: ToValue<A, V>,
}

impl<A: Clone, V> ConfirmControl<A, V> {
    /// `to_value` gets the answer of the button.
    pub fn new(confirm: ConfirmState<A>, to_value: impl Fn(&A) -> V + 'static) -> Self {
        Self {
            confirm,
            to_value: Box::new(to_value),
        }
    }

    /// The question.
    #[must_use]
    pub const fn part(&self) -> &ConfirmState<A> {
        &self.confirm
    }

    /// The question, to change it.
    pub const fn part_mut(&mut self) -> &mut ConfirmState<A> {
        &mut self.confirm
    }
}

impl<C, A: Clone, V> Control<C, V> for ConfirmControl<A, V> {
    fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<V> {
        match self.confirm.handle_key(key) {
            ConfirmOutcome::Ignored => ControlOutcome::Ignored,
            ConfirmOutcome::Consumed => ControlOutcome::Consumed,
            ConfirmOutcome::Answered(answer) => ControlOutcome::Submitted((self.to_value)(&answer)),
            ConfirmOutcome::Cancelled => ControlOutcome::Cancelled,
        }
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        moves_left_from(self.confirm.focused_button(), key)
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.confirm.to_lines(size, theme)
    }
}

/// The name only.
impl<A, V> Debug for ConfirmControl<A, V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfirmControl")
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-widgets/src/input/form/controls/dials.rs`:

```rust
//! Controls that are turned.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::KeyEvent;
use ratatui::layout::Size;
use ratatui::text::Line;

use super::{ToValue, moves_left_from};
use crate::input::amount_dial::{AmountDialOutcome, AmountDialState};
use crate::input::dial::{DialOutcome, DialState, Wheel};
use crate::input::form::{Control, ControlOutcome};
use crate::style::theme::Theme;

/// A [`DialState`] that asks for a value.
pub struct DialControl<V> {
    dial: DialState,
    to_value: ToValue<[Wheel], V>,
}

impl<V> DialControl<V> {
    /// `to_value` gets the wheels as they stand.
    pub fn new(dial: DialState, to_value: impl Fn(&[Wheel]) -> V + 'static) -> Self {
        Self {
            dial,
            to_value: Box::new(to_value),
        }
    }

    /// The dial.
    #[must_use]
    pub const fn part(&self) -> &DialState {
        &self.dial
    }

    /// The dial, to change it.
    pub const fn part_mut(&mut self) -> &mut DialState {
        &mut self.dial
    }
}

impl<C, V> Control<C, V> for DialControl<V> {
    fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<V> {
        match self.dial.handle_key(key) {
            DialOutcome::Ignored => ControlOutcome::Ignored,
            DialOutcome::Submitted => {
                ControlOutcome::Submitted((self.to_value)(self.dial.wheels()))
            }
            DialOutcome::Cancelled => ControlOutcome::Cancelled,
            DialOutcome::Consumed
            | DialOutcome::Turned { .. }
            | DialOutcome::Jumped
            | DialOutcome::Switched => ControlOutcome::Consumed,
        }
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        moves_left_from(self.dial.column(), key)
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.dial.lines_in(size, theme)
    }
}

/// The name only.
impl<V> Debug for DialControl<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DialControl")
            .finish_non_exhaustive()
    }
}

/// An [`AmountDialState`] that asks for a value.
pub struct AmountControl<V> {
    dial: AmountDialState,
    to_value: ToValue<AmountDialState, V>,
}

impl<V> AmountControl<V> {
    /// `to_value` gets the dial, for the amount and the unit it was given in.
    pub fn new(dial: AmountDialState, to_value: impl Fn(&AmountDialState) -> V + 'static) -> Self {
        Self {
            dial,
            to_value: Box::new(to_value),
        }
    }

    /// The dial.
    #[must_use]
    pub const fn part(&self) -> &AmountDialState {
        &self.dial
    }

    /// The dial, to change it.
    pub const fn part_mut(&mut self) -> &mut AmountDialState {
        &mut self.dial
    }
}

impl<C, V> Control<C, V> for AmountControl<V> {
    fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<V> {
        match self.dial.handle_key(key) {
            AmountDialOutcome::Ignored => ControlOutcome::Ignored,
            AmountDialOutcome::Consumed | AmountDialOutcome::Changed => ControlOutcome::Consumed,
            AmountDialOutcome::Submitted => ControlOutcome::Submitted((self.to_value)(&self.dial)),
            AmountDialOutcome::Cancelled => ControlOutcome::Cancelled,
        }
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        moves_left_from(self.dial.wheels().column(), key)
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.dial.wheels().lines_in(size, theme)
    }
}

/// The name only.
impl<V> Debug for AmountControl<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AmountControl")
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-widgets/src/input/form/controls/time.rs`:

```rust
//! A control that asks when something happened.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::KeyEvent;
use jiff::ZonedDateTime;
use ratatui::layout::Size;
use ratatui::text::Line;

use super::{ToValue, moves_left_from};
use crate::input::form::{Control, ControlOutcome};
use crate::input::time_dial::{TimeDialOutcome, TimeDialState};
use crate::style::theme::Theme;

/// A [`TimeDialState`] that asks for a value.
pub struct TimeControl<C, V> {
    dial: TimeDialState,
    to_now: ToValue<C, ZonedDateTime>,
    to_value: ToValue<ZonedDateTime, V>,
}

impl<C, V> TimeControl<C, V> {
    /// `to_now` reads the app's clock from the context, on every refresh.
    pub fn new(
        dial: TimeDialState,
        to_now: impl Fn(&C) -> ZonedDateTime + 'static,
        to_value: impl Fn(&ZonedDateTime) -> V + 'static,
    ) -> Self {
        Self {
            dial,
            to_now: Box::new(to_now),
            to_value: Box::new(to_value),
        }
    }

    /// The dial.
    #[must_use]
    pub const fn part(&self) -> &TimeDialState {
        &self.dial
    }

    /// The dial, to change it.
    pub const fn part_mut(&mut self) -> &mut TimeDialState {
        &mut self.dial
    }
}

impl<C, V> Control<C, V> for TimeControl<C, V> {
    fn handle_key(&mut self, key: &KeyEvent, _: &C) -> ControlOutcome<V> {
        match self.dial.handle_key(key) {
            TimeDialOutcome::Ignored => ControlOutcome::Ignored,
            TimeDialOutcome::Consumed | TimeDialOutcome::Changed => ControlOutcome::Consumed,
            TimeDialOutcome::Submitted => {
                ControlOutcome::Submitted((self.to_value)(&self.dial.time()))
            }
            TimeDialOutcome::Cancelled => ControlOutcome::Cancelled,
        }
    }

    fn wants_key(&self, key: &KeyEvent) -> bool {
        moves_left_from(self.dial.wheels().column(), key)
    }

    fn refresh(&mut self, context: &C) {
        self.dial.set_now((self.to_now)(context));
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.dial.wheels().lines_in(size, theme)
    }
}

/// The name only.
impl<C, V> Debug for TimeControl<C, V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TimeControl")
            .finish_non_exhaustive()
    }
}
```

- [ ] **Step 5: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features --lib`

Expected: PASS, at least 462 tests.

- [ ] **Step 6: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add a form control for every part that asks"
```

### Task 4: A form and its work

**Files:**

- Create: `src/input/form/prepared.rs`, `src/input/form/session.rs`,
  `src/input/form/session/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `src/input/form.rs`, `src/input/form/state.rs`, `src/input/mod.rs`, all
  in `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/form.rs`, replace:

```rust
//! | [`FormState`] | A form being filled in |
```

with:

```rust
//! | [`FormState`] | A form being filled in |
//! | [`PreparedForm`] | A form and what to do with its output |
//! | [`FormSession`] | A form, from its first view to the end of the work |
```

In `crates/avandar-tui-widgets/src/input/form.rs`, replace:

```rust
pub mod controls;
```

with:

```rust
pub mod controls;
pub mod prepared;
pub mod session;
```

In `crates/avandar-tui-widgets/src/input/form.rs`, replace:

```rust
pub use control::{Control, ControlOutcome};
```

with:

```rust
pub use control::{Control, ControlOutcome};
pub use prepared::PreparedForm;
pub use session::{FormSession, SessionOutcome, SessionPhase, WorkResult};
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
    Control, ControlOutcome, FormModel, FormMotion, FormOutcome, FormSettings, FormState,
```

with:

```rust
    Control, ControlOutcome, FormModel, FormMotion, FormOutcome, FormSession, FormSettings,
    FormState, PreparedForm, SessionOutcome, SessionPhase, WorkResult,
```

Create `crates/avandar-tui-widgets/src/input/form/session/tests.rs`:

```rust
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Rect, Size};

use super::{FormSession, SessionOutcome, SessionPhase, WorkResult};
use crate::input::form::stand_in::{Asked, Clock, Reading, ctrl, press};
use crate::input::form::{FormState, PreparedForm};
use crate::style::theme::{Palette, Theme};

type Session = FormSession<&'static str, Clock, String>;

fn prepare(model: Reading, clock: &Clock) -> PreparedForm<Clock, String> {
    PreparedForm::new(FormState::new(model, clock), |output| {
        format!("write {output}")
    })
}

/// A form with nothing to ask, whose output cannot be made without a note.
fn answered(note: &str) -> Reading {
    Reading {
        has_nothing_to_ask: true,
        answers: [(Asked::Note, note.to_owned())].into(),
        ..Reading::default()
    }
}

fn create_session(clock: &Clock) -> Session {
    FormSession::new("read", prepare(Reading::default(), clock), clock)
}

/// A session whose work was taken.
fn create_working(clock: &Clock) -> Session {
    let mut session = FormSession::new("read", prepare(answered("good"), clock), clock);
    assert_eq!(session.phase(), SessionPhase::Ready);
    assert_eq!(session.take_work().as_deref(), Some("write good"));
    session
}

fn rows_of(session: &Session) -> Vec<String> {
    let theme = Theme::from_palette(Palette::NoColor);
    let lines = session.to_lines(Size::new(20, 2), &theme);
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn a_session_goes_from_the_first_view_to_the_end_of_the_work() {
    let clock = Clock::default();
    let mut session = create_session(&clock);
    assert_eq!(session.key(), &"read");
    assert_eq!(session.phase(), SessionPhase::Collecting);
    assert_eq!(session.take_work(), None);
    let enter = press(KeyCode::Enter);
    let _ = session.handle_paste("film", &clock);
    assert_eq!(session.handle_key(&enter, &clock), SessionOutcome::Moved);
    let _ = session.handle_paste("good", &clock);
    assert_eq!(session.handle_key(&enter, &clock), SessionOutcome::Ready);
    assert_eq!(session.phase(), SessionPhase::Ready);
    assert_eq!(rows_of(&session), ["Note of 1 at 0", "good"]);

    assert_eq!(session.take_work().as_deref(), Some("write film, good"));
    assert_eq!(session.phase(), SessionPhase::Working);
    assert_eq!(session.take_work(), None);
    assert_eq!(rows_of(&session), ["Note of 1 at 0", "good"]);

    let result = WorkResult::Done {
        should_go_home: false,
    };
    session.finish(result, &clock);
    assert_eq!(session.phase(), SessionPhase::Finished);
    assert!(!session.should_go_home());
    assert_eq!(rows_of(&session), ["", ""]);
    assert_eq!(session.take_work(), None);
}

#[test]
fn a_suspended_session_is_resumed_by_its_own_key_only() {
    let clock = Clock::default();
    let back = press(KeyCode::BackTab);
    let mut session = create_session(&clock);
    let _ = session.handle_paste("fi", &clock);
    let outcome = session.handle_key(&back, &clock);
    assert_eq!(outcome, SessionOutcome::Suspended);
    assert_eq!(session.phase(), SessionPhase::Suspended);
    assert_eq!(rows_of(&session), ["", ""]);
    assert_eq!(session.handle_key(&back, &clock), SessionOutcome::Ignored);
    assert!(session.resume(&"read"));
    assert_eq!(rows_of(&session)[1], "fi");

    let _ = session.handle_key(&back, &clock);
    assert!(!session.resume(&"write"));
    assert_eq!(session.phase(), SessionPhase::Finished);
    assert!(!session.resume(&"read"));
}

#[test]
fn a_form_with_nothing_to_ask_is_ready_or_says_why_not() {
    let clock = Clock::default();
    let session = FormSession::new("read", prepare(answered("good"), &clock), &clock);
    assert_eq!(session.phase(), SessionPhase::Ready);
    let session = FormSession::new("read", prepare(answered(""), &clock), &clock);
    assert_eq!(session.phase(), SessionPhase::Finished);
    assert_eq!(session.error(), Some("write a note"));
}

#[test]
fn leaving_finishes_the_session() {
    let clock = Clock::default();
    let mut session = create_session(&clock);
    let outcome = session.handle_key(&ctrl('c'), &clock);
    assert_eq!(outcome, SessionOutcome::Cancelled);
    assert_eq!(session.phase(), SessionPhase::Finished);
    assert!(!session.should_go_home());

    let mut session = create_session(&clock);
    let outcome = session.handle_key(&press(KeyCode::Esc), &clock);
    assert_eq!(outcome, SessionOutcome::WentHome);
    assert_eq!(session.phase(), SessionPhase::Finished);
    assert!(session.should_go_home());

    // The work of a form that is ready was not taken yet, and never is.
    let mut session = FormSession::new("read", prepare(answered("good"), &clock), &clock);
    let _ = session.handle_key(&press(KeyCode::Esc), &clock);
    assert_eq!(session.take_work(), None);
}

#[test]
fn keys_wait_for_the_work_and_home_is_remembered() {
    let clock = Clock::default();
    let mut session = create_working(&clock);
    clock.take_calls();
    for key in [press(KeyCode::Enter), ctrl('c'), press(KeyCode::Char('a'))] {
        assert_eq!(session.handle_key(&key, &clock), SessionOutcome::Consumed);
    }
    let release = KeyEvent::new_with_kind(KeyCode::Esc, KeyModifiers::NONE, KeyEventKind::Release);
    let outcome = session.handle_key(&release, &clock);
    assert_eq!(outcome, SessionOutcome::Ignored);
    assert_eq!(session.handle_paste("a", &clock), SessionOutcome::Consumed);
    let outcome = session.tick(Instant::now(), &clock);
    assert_eq!(outcome, SessionOutcome::Ignored);
    session.refresh(&clock);
    assert_eq!(session.next_deadline(), None);
    assert_eq!(session.cursor_position(Rect::new(0, 0, 9, 9)), None);
    assert_eq!(clock.take_calls(), [""; 0]);

    let outcome = session.handle_key(&press(KeyCode::Esc), &clock);
    assert_eq!(outcome, SessionOutcome::WentHome);
    assert_eq!(session.phase(), SessionPhase::Working);
    // The person left, so what follows is not asked.
    let next_form = prepare(Reading::default(), &clock);
    session.finish(WorkResult::AskAgain(next_form), &clock);
    assert_eq!(session.phase(), SessionPhase::Finished);
    assert!(session.should_go_home());
}

#[test]
fn work_can_ask_again() {
    let clock = Clock::default();
    let mut session = create_working(&clock);
    session.record_size(Size::new(20, 3));
    clock.take_calls();
    let next_form = prepare(Reading::default(), &clock);
    session.finish(WorkResult::AskAgain(next_form), &clock);
    assert_eq!(session.phase(), SessionPhase::Collecting);
    // The form that follows knows the size of the one before.
    let calls = clock.take_calls();
    assert!(calls.contains(&"size 20x3".to_owned()));
    let _ = session.handle_paste("film", &clock);
    let outcome = session.handle_key(&press(KeyCode::Enter), &clock);
    assert_eq!(outcome, SessionOutcome::Moved);
}

#[test]
fn a_result_counts_only_while_the_work_is_done() {
    let clock = Clock::default();
    let mut session = create_session(&clock);
    let result = WorkResult::Done {
        should_go_home: true,
    };
    session.finish(result, &clock);
    assert_eq!(session.phase(), SessionPhase::Collecting);
    assert!(!session.should_go_home());
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features --lib`

Expected: FAIL with ``error[E0583]: file not found for module `prepared` ``, and
the same for `session`.

- [ ] **Step 3: Write the session**

`PreparedForm` keeps the finished output until the work is taken, and says only
that it has one. The session is a table of its five phases: what a key, a paste, a
tick and a draw do in each.

In `crates/avandar-tui-widgets/src/input/form/state.rs`, replace:

```rust

    fn control(&self) -> Option<&BoxedControl<M>> {
```

with:

```rust

    /// The motion `key` has in the form's own table.
    pub(super) fn motion_for(&self, key: &KeyEvent) -> Option<FormMotion> {
        self.settings.keys.motion_for(key).copied()
    }

    /// How many views are between the first one and the one on the screen, with
    /// both.
    pub(super) const fn num_shown_views(&self) -> usize {
        self.shown.len()
    }

    fn control(&self) -> Option<&BoxedControl<M>> {
```

Create `crates/avandar-tui-widgets/src/input/form/prepared.rs`:

```rust
//! A form with what to do with its output.

use std::fmt::{self, Debug, Formatter};
use std::time::Instant;

use crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

use super::{FormModel, FormMotion, FormOutcome, FormState};
use crate::style::theme::Theme;

/// A form and what to do with its output, whatever the model's type.
///
/// It goes to a [`FormSession`](super::FormSession), so an app that has twenty
/// forms holds each of them in the same field.
pub struct PreparedForm<C, W> {
    pub(super) form: Box<dyn AnyForm<C, W>>,
}

impl<C, W> PreparedForm<C, W> {
    /// `work` runs once, when `take_work` is called on a finished form.
    pub fn new<M>(form: FormState<M>, work: impl FnOnce(M::Output) -> W + 'static) -> Self
    where
        M: FormModel<Context = C> + 'static,
    {
        Self {
            form: Box::new(FormWithWork {
                form,
                output: None,
                work: Some(work),
            }),
        }
    }
}

/// The name of the type and how many views were asked, never an answer.
impl<C, W> Debug for PreparedForm<C, W> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PreparedForm")
            .field("num_shown_views", &self.form.num_shown_views())
            .finish_non_exhaustive()
    }
}

/// A form whose model is not named. It keeps its output and says only that it
/// has one.
pub(super) trait AnyForm<C, W> {
    fn complete(&mut self, context: &C) -> FormOutcome<()>;
    fn handle_key(&mut self, key: &KeyEvent, context: &C) -> FormOutcome<()>;
    fn handle_paste(&mut self, text: &str, context: &C) -> FormOutcome<()>;
    fn tick(&mut self, now: Instant, context: &C) -> FormOutcome<()>;
    fn next_deadline(&self) -> Option<Instant>;
    fn refresh(&mut self, context: &C);
    fn record_size(&mut self, size: Size);
    fn cursor_position(&self, area: Rect) -> Option<Position>;
    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    fn error(&self) -> Option<&str>;
    fn motion_for(&self, key: &KeyEvent) -> Option<FormMotion>;
    fn num_shown_views(&self) -> usize;
    /// What the work makes of the output. `None` before there is one, and
    /// after the first call.
    fn take_work(&mut self) -> Option<W>;
}

struct FormWithWork<M: FormModel, F> {
    form: FormState<M>,
    output: Option<M::Output>,
    work: Option<F>,
}

impl<M: FormModel, F> FormWithWork<M, F> {
    fn keep_output(&mut self, outcome: FormOutcome<M::Output>) -> FormOutcome<()> {
        match outcome {
            FormOutcome::Ignored => FormOutcome::Ignored,
            FormOutcome::Consumed => FormOutcome::Consumed,
            FormOutcome::Moved => FormOutcome::Moved,
            FormOutcome::Suspended => FormOutcome::Suspended,
            FormOutcome::WentHome => FormOutcome::WentHome,
            FormOutcome::Cancelled => FormOutcome::Cancelled,
            FormOutcome::Completed(output) => {
                self.output = Some(output);
                FormOutcome::Completed(())
            }
        }
    }
}

impl<M, F, W> AnyForm<M::Context, W> for FormWithWork<M, F>
where
    M: FormModel,
    F: FnOnce(M::Output) -> W,
{
    fn complete(&mut self, context: &M::Context) -> FormOutcome<()> {
        let outcome = self.form.complete(context);
        self.keep_output(outcome)
    }

    fn handle_key(&mut self, key: &KeyEvent, context: &M::Context) -> FormOutcome<()> {
        let outcome = self.form.handle_key(key, context);
        self.keep_output(outcome)
    }

    fn handle_paste(&mut self, text: &str, context: &M::Context) -> FormOutcome<()> {
        let outcome = self.form.handle_paste(text, context);
        self.keep_output(outcome)
    }

    fn tick(&mut self, now: Instant, context: &M::Context) -> FormOutcome<()> {
        let outcome = self.form.tick(now, context);
        self.keep_output(outcome)
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.form.next_deadline()
    }

    fn refresh(&mut self, context: &M::Context) {
        self.form.refresh(context);
    }

    fn record_size(&mut self, size: Size) {
        self.form.record_size(size);
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        self.form.cursor_position(area)
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.form.to_lines(size, theme)
    }

    fn error(&self) -> Option<&str> {
        self.form.error()
    }

    fn motion_for(&self, key: &KeyEvent) -> Option<FormMotion> {
        self.form.motion_for(key)
    }

    fn num_shown_views(&self) -> usize {
        self.form.num_shown_views()
    }

    fn take_work(&mut self) -> Option<W> {
        let output = self.output.take()?;
        let work = self.work.take()?;
        Some(work(output))
    }
}
```

Create `crates/avandar-tui-widgets/src/input/form/session.rs`:

```rust
//! A form, from its first view to the end of the work.

use std::fmt::{self, Debug, Formatter};
use std::time::Instant;

use crossterm::event::{KeyEvent, KeyEventKind};
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::{FormMotion, FormOutcome, PreparedForm};
use crate::draw::LinesWidget;
use crate::style::theme::Theme;

#[cfg(test)]
mod tests;

/// Where a session is on its way.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionPhase {
    /// A view is asking.
    Collecting,
    /// Left with Back. `resume` shows it again.
    Suspended,
    /// The answers are complete and the work was not taken yet.
    Ready,
    /// The app is doing the work.
    Working,
    /// Nothing is left. The session can be dropped.
    Finished,
}

/// What came of the work.
pub enum WorkResult<C, W> {
    /// It is done, well or badly. The app shows what came of it.
    Done {
        /// Whether the app should go to its first screen.
        should_go_home: bool,
    },
    /// Another form follows, for a command that asks in two rounds.
    AskAgain(PreparedForm<C, W>),
}

/// The variant, never an answer.
impl<C, W> Debug for WorkResult<C, W> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Done { should_go_home } => formatter
                .debug_struct("Done")
                .field("should_go_home", should_go_home)
                .finish(),
            Self::AskAgain(form) => formatter.debug_tuple("AskAgain").field(form).finish(),
        }
    }
}

/// One command being filled in and run. `K` is what the app knows it by.
///
/// `W` is whatever the app runs: a future, a task, a closure. The session makes
/// it and hands it over, once. It runs nothing.
///
/// ```
/// use avandar_tui_widgets::input::form::controls::ConfirmControl;
/// use avandar_tui_widgets::input::form::{
///     Control, FormModel, FormSession, FormState, PreparedForm, SessionOutcome, SessionPhase,
///     WorkResult,
/// };
/// use avandar_tui_widgets::input::ConfirmState;
/// use crossterm::event::{KeyCode, KeyEvent};
///
/// struct Clean;
///
/// impl FormModel for Clean {
///     type View = ();
///     type Value = bool;
///     type Context = ();
///     type Output = ();
///
///     fn route(&self) -> Vec<()> {
///         vec![()]
///     }
///
///     fn create_control(&self, _: &(), _: &()) -> Box<dyn Control<(), bool>> {
///         let question = ConfirmState::yes_no("Empty the cache?", false);
///         Box::new(ConfirmControl::new(question, |answer| *answer))
///     }
///
///     fn accept(&mut self, _: &(), is_sure: bool, _: &()) -> Result<(), String> {
///         is_sure.then_some(()).ok_or_else(|| "nothing was removed".to_owned())
///     }
///
///     fn output(&self, _: &()) -> Result<(), String> {
///         Ok(())
///     }
/// }
///
/// let form = PreparedForm::new(FormState::new(Clean, &()), |()| "remove the files");
/// let mut session = FormSession::new("clean", form, &());
/// let outcome = session.handle_key(&KeyEvent::from(KeyCode::Char('y')), &());
/// assert_eq!(outcome, SessionOutcome::Ready);
/// // The app does the work, and says what came of it.
/// assert_eq!(session.take_work(), Some("remove the files"));
/// session.finish(WorkResult::Done { should_go_home: true }, &());
/// assert_eq!(session.phase(), SessionPhase::Finished);
/// ```
pub struct FormSession<K, C, W> {
    key: K,
    form: PreparedForm<C, W>,
    phase: SessionPhase,
    should_go_home: bool,
    /// The size of the last draw, for a form that follows this one.
    size: Option<Size>,
}

/// What a key, a paste or a tick did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionOutcome {
    /// Nothing the session has a use for.
    Ignored,
    /// The session took it. It may need drawing again.
    Consumed,
    /// Another view shows.
    Moved,
    /// Back on the first view. The phase is `Suspended`.
    Suspended,
    /// The key for leaving to the app's first screen. The phase is `Finished`,
    /// or still `Working` when the work was taken.
    WentHome,
    /// The phase is `Finished`.
    Cancelled,
    /// The answers are complete. The phase is `Ready`, and `take_work` has the
    /// work.
    Ready,
}

impl<K: PartialEq, C, W> FormSession<K, C, W> {
    /// A form with nothing to ask is `Ready` at once. When its output cannot
    /// be made either, the session is `Finished` and `error` says why.
    pub fn new(key: K, form: PreparedForm<C, W>, context: &C) -> Self {
        let mut session = Self {
            key,
            form,
            phase: SessionPhase::Collecting,
            should_go_home: false,
            size: None,
        };
        session.start(context);
        session
    }

    /// What the app knows the command by.
    #[must_use]
    pub const fn key(&self) -> &K {
        &self.key
    }

    /// Where the session is on its way.
    #[must_use]
    pub const fn phase(&self) -> SessionPhase {
        self.phase
    }

    /// Shows a suspended form again when `key` is its own. Otherwise the
    /// session is finished and `false` is returned.
    pub fn resume(&mut self, key: &K) -> bool {
        let is_resumed = self.phase == SessionPhase::Suspended && self.key == *key;
        self.phase = if is_resumed {
            SessionPhase::Collecting
        } else {
            SessionPhase::Finished
        };
        is_resumed
    }

    /// The work, once. `None` in every phase but `Ready`.
    pub fn take_work(&mut self) -> Option<W> {
        if self.phase != SessionPhase::Ready {
            return None;
        }
        self.phase = SessionPhase::Working;
        self.form.form.take_work()
    }

    /// Ends `Working`. In any other phase it does nothing.
    ///
    /// A form that follows is not asked when the person went home meanwhile.
    pub fn finish(&mut self, result: WorkResult<C, W>, context: &C) {
        if self.phase != SessionPhase::Working {
            return;
        }
        self.phase = SessionPhase::Finished;
        match result {
            WorkResult::Done { should_go_home } => self.should_go_home |= should_go_home,
            WorkResult::AskAgain(form) if !self.should_go_home => {
                self.form = form;
                if let Some(size) = self.size {
                    self.form.form.record_size(size);
                }
                self.start(context);
            }
            WorkResult::AskAgain(_) => {}
        }
    }

    /// Whether the app should go to its first screen: Home was asked for, or
    /// the work asked for it.
    #[must_use]
    pub const fn should_go_home(&self) -> bool {
        self.should_go_home
    }

    /// What is wrong with an answer, or why there is no output.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.form.form.error()
    }

    /// Reads one key. Until the work is done only the key for Home does
    /// anything, and it stops no work.
    pub fn handle_key(&mut self, key: &KeyEvent, context: &C) -> SessionOutcome {
        match self.phase {
            SessionPhase::Collecting => {
                let outcome = self.form.form.handle_key(key, context);
                self.settle(&outcome)
            }
            SessionPhase::Ready | SessionPhase::Working if key.kind != KeyEventKind::Release => {
                if self.form.form.motion_for(key) == Some(FormMotion::Home) {
                    self.go_home()
                } else {
                    SessionOutcome::Consumed
                }
            }
            _ => SessionOutcome::Ignored,
        }
    }

    /// Pastes into the view that is asking.
    pub fn handle_paste(&mut self, text: &str, context: &C) -> SessionOutcome {
        match self.phase {
            SessionPhase::Collecting => {
                let outcome = self.form.form.handle_paste(text, context);
                self.settle(&outcome)
            }
            SessionPhase::Ready | SessionPhase::Working => SessionOutcome::Consumed,
            SessionPhase::Suspended | SessionPhase::Finished => SessionOutcome::Ignored,
        }
    }

    /// When [`FormSession::tick`] has something to do, with no key in between.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.is_collecting()
            .then(|| self.form.form.next_deadline())
            .flatten()
    }

    /// Does what is due at `now`.
    pub fn tick(&mut self, now: Instant, context: &C) -> SessionOutcome {
        if !self.is_collecting() {
            return SessionOutcome::Ignored;
        }
        let outcome = self.form.form.tick(now, context);
        self.settle(&outcome)
    }

    /// As [`FormState::refresh`](super::FormState::refresh), for the form that
    /// is being asked.
    pub fn refresh(&mut self, context: &C) {
        if self.is_collecting() {
            self.form.form.refresh(context);
        }
    }

    /// The size of the form, for an app that draws without a frame. The widget
    /// calls it itself.
    pub fn record_size(&mut self, size: Size) {
        self.size = Some(size);
        self.form.form.record_size(size);
    }

    /// `None` in every phase but `Collecting`.
    #[must_use]
    pub fn cursor_position(&self, area: Rect) -> Option<Position> {
        self.is_collecting()
            .then(|| self.form.form.cursor_position(area))
            .flatten()
    }

    /// The last view while `Collecting`, `Ready` and `Working`. Blank rows in
    /// the other phases.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        match self.phase {
            SessionPhase::Collecting | SessionPhase::Ready | SessionPhase::Working => {
                self.form.form.to_lines(size, theme)
            }
            SessionPhase::Suspended | SessionPhase::Finished => {
                vec![Line::default(); size.height.into()]
            }
        }
    }

    /// The session as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            self.record_size(area.as_size());
            self.to_lines(area.as_size(), theme)
        })
    }

    fn is_collecting(&self) -> bool {
        self.phase == SessionPhase::Collecting
    }

    /// Asks the first view, or goes past a form without one.
    fn start(&mut self, context: &C) {
        self.phase = SessionPhase::Collecting;
        if self.form.form.num_shown_views() == 0 {
            let outcome = self.form.form.complete(context);
            self.phase = if matches!(outcome, FormOutcome::Completed(())) {
                SessionPhase::Ready
            } else {
                SessionPhase::Finished
            };
        }
    }

    fn settle(&mut self, outcome: &FormOutcome<()>) -> SessionOutcome {
        match outcome {
            FormOutcome::Ignored => SessionOutcome::Ignored,
            FormOutcome::Consumed => SessionOutcome::Consumed,
            FormOutcome::Moved => SessionOutcome::Moved,
            FormOutcome::Suspended => {
                self.phase = SessionPhase::Suspended;
                SessionOutcome::Suspended
            }
            FormOutcome::WentHome => self.go_home(),
            FormOutcome::Cancelled => {
                self.phase = SessionPhase::Finished;
                SessionOutcome::Cancelled
            }
            FormOutcome::Completed(()) => {
                self.phase = SessionPhase::Ready;
                SessionOutcome::Ready
            }
        }
    }

    /// The work that was taken goes on: it may be writing.
    fn go_home(&mut self) -> SessionOutcome {
        self.should_go_home = true;
        if self.phase != SessionPhase::Working {
            self.phase = SessionPhase::Finished;
        }
        SessionOutcome::WentHome
    }
}

/// The phase and how many views were asked, never an answer.
impl<K, C, W> Debug for FormSession<K, C, W> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FormSession")
            .field("phase", &self.phase)
            .field("num_shown_views", &self.form.form.num_shown_views())
            .finish_non_exhaustive()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features --lib`

Expected: PASS, at least 469 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): follow a form to the end of its work"
```

### Task 5: A result that waits

**Files:**

- Create: `src/input/form/hold.rs`, `src/input/form/hold/tests.rs`, both in
  `crates/avandar-tui-widgets/`
- Modify: `src/input/form.rs`, `src/input/mod.rs`, both in
  `crates/avandar-tui-widgets/`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/input/form.rs`, replace:

```rust
//! | [`FormSession`] | A form, from its first view to the end of the work |
```

with:

```rust
//! | [`FormSession`] | A form, from its first view to the end of the work |
//! | [`ResultHold`] | What came of the work, until it has been read |
```

In `crates/avandar-tui-widgets/src/input/form.rs`, replace:

```rust
pub mod controls;
```

with:

```rust
pub mod controls;
pub mod hold;
```

In `crates/avandar-tui-widgets/src/input/form.rs`, replace:

```rust
pub use control::{Control, ControlOutcome};
```

with:

```rust
pub use control::{Control, ControlOutcome};
pub use hold::{HoldOutcome, ResultHold, Retry};
```

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
    FormState, PreparedForm, SessionOutcome, SessionPhase, WorkResult,
```

with:

```rust
    FormState, HoldOutcome, PreparedForm, ResultHold, Retry, SessionOutcome, SessionPhase,
    WorkResult,
```

Create `crates/avandar-tui-widgets/src/input/form/hold/tests.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;

use super::{HoldOutcome, ResultHold, Retry};
use crate::input::view::draw_rows;
use crate::style::theme::{Palette, Theme};

fn create_lines(num_lines: usize) -> Vec<Line<'static>> {
    (1..=num_lines)
        .map(|number| Line::from(format!("line {number}")))
        .collect()
}

fn press(hold: &mut ResultHold, code: KeyCode) -> HoldOutcome {
    hold.handle_key(&KeyEvent::from(code))
}

fn rows_of(hold: &ResultHold, width: u16, height: u16) -> Vec<String> {
    let theme = Theme::from_palette(Palette::NoColor);
    let lines = hold.to_lines(Size::new(width, height), &theme);
    lines.iter().map(ToString::to_string).collect()
}

#[test]
fn a_result_stays_until_a_key_dismisses_it() {
    let mut hold = ResultHold::success(create_lines(2));
    assert!(!hold.is_failure());
    for code in [KeyCode::Enter, KeyCode::Left, KeyCode::Backspace] {
        assert_eq!(press(&mut hold, code), HoldOutcome::Dismissed);
    }
    assert_eq!(press(&mut hold, KeyCode::Esc), HoldOutcome::WentHome);
    for code in [KeyCode::Char('r'), KeyCode::Char('h'), KeyCode::Right] {
        assert_eq!(press(&mut hold, code), HoldOutcome::Ignored);
    }
}

#[test]
fn a_failure_offers_to_retry_only_what_reads() {
    let mut hold = ResultHold::failure(create_lines(1), Retry::Offered);
    assert!(hold.is_failure());
    let outcome = press(&mut hold, KeyCode::Char('r'));
    assert_eq!(outcome, HoldOutcome::RetryRequested);
    let mut hold = ResultHold::failure(create_lines(1), Retry::Never);
    assert!(hold.is_failure());
    let outcome = press(&mut hold, KeyCode::Char('r'));
    assert_eq!(outcome, HoldOutcome::Ignored);
}

#[test]
fn the_key_that_ended_the_form_does_not_dismiss_the_result() {
    let mut hold = ResultHold::success(create_lines(1));
    let of_kind = |kind| KeyEvent::new_with_kind(KeyCode::Enter, KeyModifiers::NONE, kind);
    let repeated = hold.handle_key(&of_kind(KeyEventKind::Repeat));
    assert_eq!(repeated, HoldOutcome::Consumed);
    let released = hold.handle_key(&of_kind(KeyEventKind::Release));
    assert_eq!(released, HoldOutcome::Ignored);
}

#[test]
fn a_long_result_scrolls() {
    let mut hold = ResultHold::success(create_lines(9)).with_hint("enter goes on");
    hold.record_size(Size::new(20, 4));
    assert_eq!(hold.page_rows(), 3);
    let _ = press(&mut hold, KeyCode::Char('j'));
    let rows = ["line 2", "line 3", "line 4", "enter goes on"];
    assert_eq!(rows_of(&hold, 20, 4), rows);
    let _ = press(&mut hold, KeyCode::PageDown);
    assert_eq!(rows_of(&hold, 20, 4)[0], "line 5");
    hold.scroll_to_end();
    assert_eq!(rows_of(&hold, 20, 4)[2], "line 9");
    assert_eq!(hold.scroll_by(-2), -2);
    hold.scroll_to_start();
    assert_eq!(rows_of(&hold, 20, 4)[0], "line 1");
}

#[test]
fn the_lines_come_before_the_hint_and_are_wrapped() {
    let lines = vec![Line::from("one two three")];
    let mut hold = ResultHold::success(lines).with_hint("enter goes on");
    assert_eq!(rows_of(&hold, 8, 1), ["one two"]);
    let rows = ["one two", "three", "enter g…"];
    assert_eq!(rows_of(&hold, 8, 3), rows);
    let theme = Theme::from_palette(Palette::NoColor);
    let area = Rect::new(1, 1, 8, 3);
    assert_eq!(draw_rows(hold.to_widget_mut(&theme), area), rows);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features --lib`

Expected: FAIL with ``error[E0583]: file not found for module `hold` ``.

- [ ] **Step 3: Write the result**

The Enter that ended the form may still be held, so a repeated key dismisses
nothing.

Create `crates/avandar-tui-widgets/src/input/form/hold.rs`:

```rust
//! A result on the screen until it has been read.

use std::fmt::{self, Debug, Formatter};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::command::motion::{KeyChord, MotionTable};
use crate::command::shortcuts::{HelpOutcome, HelpState};
use crate::draw::LinesWidget;
use crate::pick::core::{find_first_press, split_height};
use crate::pick::view::{last_row, stack_lines};
use crate::style::theme::Theme;

#[cfg(test)]
mod tests;

const DISMISSING_KEYS: [KeyChord; 3] = [
    KeyChord::plain(KeyCode::Enter),
    KeyChord::plain(KeyCode::Left),
    KeyChord::plain(KeyCode::Backspace),
];
const HOME_KEYS: [KeyChord; 1] = [KeyChord::plain(KeyCode::Esc)];
const RETRY_KEYS: [KeyChord; 1] = [KeyChord::character('r')];

/// Whether the work may be offered again after a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Retry {
    /// It only reads.
    Offered,
    /// It may have written something. The person starts over on purpose.
    Never,
}

/// A result on screen until it has been read.
///
/// ```
/// use avandar_tui_widgets::input::form::{HoldOutcome, ResultHold, Retry};
/// use crossterm::event::{KeyCode, KeyEvent};
///
/// let lines = vec!["the server did not answer".into()];
/// let mut hold = ResultHold::failure(lines, Retry::Offered).with_hint("r tries again");
/// let outcome = hold.handle_key(&KeyEvent::from(KeyCode::Char('r')));
/// assert_eq!(outcome, HoldOutcome::RetryRequested);
/// ```
#[derive(Clone)]
pub struct ResultHold {
    num_lines: usize,
    body: HelpState,
    /// `None` for a success.
    retry: Option<Retry>,
    hint: Option<String>,
}

/// What a key did.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldOutcome {
    /// Nothing the result has a use for.
    Ignored,
    /// The result took it. It may need drawing again.
    Consumed,
    /// Enter, Left or Backspace.
    Dismissed,
    /// Esc.
    WentHome,
    /// `r`, on a failure with `Retry::Offered`.
    RetryRequested,
}

impl ResultHold {
    /// What the work made.
    #[must_use]
    pub fn success(lines: Vec<Line<'static>>) -> Self {
        Self {
            num_lines: lines.len(),
            body: HelpState::from_lines(lines),
            retry: None,
            hint: None,
        }
    }

    /// Why the work failed.
    #[must_use]
    pub fn failure(lines: Vec<Line<'static>>, retry: Retry) -> Self {
        Self {
            retry: Some(retry),
            ..Self::success(lines)
        }
    }

    /// A last row that says what the keys do, muted.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Whether the work failed.
    #[must_use]
    pub const fn is_failure(&self) -> bool {
        self.retry.is_some()
    }

    /// Reads one key. The key that ended the form may still be held, so a
    /// repeat leaves nothing.
    pub fn handle_key(&mut self, key: &KeyEvent) -> HoldOutcome {
        if key.kind == KeyEventKind::Release {
            return HoldOutcome::Ignored;
        }
        let answers = [
            (&DISMISSING_KEYS[..], HoldOutcome::Dismissed),
            (&HOME_KEYS[..], HoldOutcome::WentHome),
            (self.retry_keys(), HoldOutcome::RetryRequested),
        ];
        for (chords, outcome) in answers {
            match find_first_press(key, chords) {
                Some(true) => return outcome,
                Some(false) => return HoldOutcome::Consumed,
                None => {}
            }
        }
        let keys = MotionTable::one_handed();
        let moved = keys.motion_for(key).map(|motion| self.body.apply(*motion));
        match moved {
            Some(HelpOutcome::Consumed) => HoldOutcome::Consumed,
            _ => HoldOutcome::Ignored,
        }
    }

    /// Scrolls the lines, which are wrapped to the width. Returns how far it
    /// moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.body.scroll_by(rows)
    }

    /// Shows the first row.
    pub fn scroll_to_start(&mut self) {
        self.body.scroll_to_start();
    }

    /// Shows the last full page.
    pub fn scroll_to_end(&mut self) {
        self.body.scroll_to_end();
    }

    /// The rows of the lines at the last draw. Ten before it.
    #[must_use]
    pub fn page_rows(&self) -> u16 {
        self.body.page_rows()
    }

    /// The size of the result, for an app that draws without a frame. The
    /// widget calls it itself.
    pub fn record_size(&mut self, size: Size) {
        let (_, height) = self.split_rows(size);
        self.body.record_size(Size { height, ..size });
    }

    /// The lines, and the hint in the last row.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let (has_hint, height) = self.split_rows(size);
        let body = self.body.to_lines(Size { height, ..size }, theme);
        let hint = last_row(None, self.hint.as_deref(), theme).filter(|_| has_hint);
        stack_lines(Vec::new(), body, height, hint, size)
    }

    /// The result as a widget.
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |area: Rect| {
            self.record_size(area.as_size());
            self.to_lines(area.as_size(), theme)
        })
    }

    const fn retry_keys(&self) -> &'static [KeyChord] {
        match self.retry {
            Some(Retry::Offered) => &RETRY_KEYS,
            Some(Retry::Never) | None => &[],
        }
    }

    /// Whether there is room for the hint, and the rows of the lines.
    fn split_rows(&self, size: Size) -> (bool, u16) {
        let ([has_hint], num_rows) = split_height(size.height, [self.hint.is_some()]);
        (has_hint, num_rows)
    }
}

/// Counts, never the text.
impl Debug for ResultHold {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResultHold")
            .field("num_lines", &self.num_lines)
            .field("is_failure", &self.is_failure())
            .finish_non_exhaustive()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets --all-features --lib`

Expected: PASS, at least 474 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): hold a result until it has been read"
```

### Task 6: What every form promises, and the guide

**Files:**

- Create: `crates/avandar-tui-widgets/tests/form.rs`,
  `crates/avandar-tui-widgets/docs/forms.md`
- Modify: `crates/avandar-tui-widgets/tests/settings.rs`,
  `crates/avandar-tui-widgets/tests/redacted_debug.rs`,
  `crates/avandar-tui-widgets/src/input/form.rs`

- [ ] **Step 1: Write the tests**

A form with each control of the toolkit draws its lines at every size, with an
error and a hint below them, and keeps its cursor on the screen.

Create `crates/avandar-tui-widgets/tests/form.rs`:

```rust
//! What a form promises whatever it asks with: its widget draws its lines and
//! nothing else, a draw changes no answer, and the cursor is on the screen.

mod support {
    pub mod drawing;
    pub mod themes;
}

use avandar_tui_widgets::input::form::controls::{
    AmountControl, ComposeControl, ConfirmControl, DialControl, ListingControl, SelectControl,
    TextControl,
};
use avandar_tui_widgets::input::form::{
    Control, FormModel, FormOutcome, FormSettings, FormState, ResultHold, Retry,
};
use avandar_tui_widgets::input::{
    AmountDialState, AmountNotch, AmountUnit, ComposeState, ConfirmButton, ConfirmState, DialState,
    TextFieldState, Wheel,
};
use avandar_tui_widgets::pick::{
    Listing, ListingRow, ListingState, Select, SelectRow, SelectState,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;

use support::drawing::{assert_draws_lines, for_each_theme_and_size};

const WIDE: &str = "\u{65E5}\u{672C}\u{8A9E} text";
const LONG: &str = "a text that is much longer than any of the screens here";

/// One view for each control of the toolkit. The model takes no answer, so
/// every view shows an error once it has been answered.
struct AskWith(usize);

const NUM_CONTROLS: usize = 7;

impl FormModel for AskWith {
    type View = usize;
    type Value = ();
    type Context = ();
    type Output = ();

    fn route(&self) -> Vec<usize> {
        vec![self.0]
    }

    fn create_control(&self, view: &usize, (): &()) -> Box<dyn Control<(), ()>> {
        create_control(*view)
    }

    fn accept(&mut self, _: &usize, (): (), (): &()) -> Result<(), String> {
        Err(LONG.to_owned())
    }

    fn output(&self, (): &()) -> Result<(), String> {
        Ok(())
    }
}

fn create_control(view: usize) -> Box<dyn Control<(), ()>> {
    match view {
        0 => Box::new(TextControl::new(create_field(), |_| ())),
        1 => Box::new(ComposeControl::new(ComposeState::from_text(LONG), |_| ())),
        2 => {
            let rows = vec![SelectRow::new((), WIDE).with_detail(LONG)];
            let select = SelectState::new(Select::new(LONG, rows));
            Box::new(SelectControl::new(select, |()| ()))
        }
        3 => {
            let rows = vec![ListingRow::new((), vec![WIDE.to_owned()])];
            let listing = ListingState::new(Listing::new(LONG, Vec::new(), rows));
            Box::new(ListingControl::new(listing, |()| ()))
        }
        4 => {
            let question = ConfirmState::new(LONG, ConfirmButton::new(WIDE, ()));
            Box::new(ConfirmControl::new(question, |()| ()))
        }
        5 => {
            let wheel = Wheel::new(vec![WIDE.to_owned(), LONG.to_owned()]);
            Box::new(DialControl::new(DialState::new(LONG, vec![wheel]), |_| ()))
        }
        _ => {
            let notches = vec![AmountNotch {
                label: WIDE.to_owned(),
                amount: 1.0,
            }];
            let unit = AmountUnit {
                name: LONG.to_owned(),
                notches,
                leap: 1,
            };
            let dial = AmountDialState::new(LONG, vec![unit], 0, 1.0);
            Box::new(AmountControl::new(dial, |_| ()))
        }
    }
}

fn create_field() -> TextFieldState {
    TextFieldState::new(LONG).with_help(WIDE).with_text(LONG)
}

#[test]
fn a_form_draws_the_lines_of_every_control_and_its_error() {
    for view in 0..NUM_CONTROLS {
        let settings = FormSettings::default().with_hint(LONG);
        let mut form = FormState::new(AskWith(view), &()).with_settings(settings);
        let outcome = form.handle_key(&KeyEvent::from(KeyCode::Enter), &());
        assert_eq!(outcome, FormOutcome::Consumed, "view {view}");
        for_each_theme_and_size(|theme, size| {
            form.record_size(size);
            let lines = form.to_lines(size, theme);
            assert_eq!(lines.len(), usize::from(size.height));
            assert_draws_lines(form.to_widget_mut(theme), &lines, size);
            let area = Rect::new(3, 1, size.width, size.height);
            let cursor = form.cursor_position(area);
            assert!(cursor.is_none_or(|cursor| area.contains(cursor)));
        });
        assert_eq!(form.error(), Some(LONG), "view {view}");
    }
}

#[test]
fn a_result_draws_its_lines() {
    let lines = vec![Line::from(WIDE), Line::from(""), Line::from(LONG)];
    let success = ResultHold::success(lines.clone());
    let failure = ResultHold::failure(lines, Retry::Offered).with_hint(LONG);
    for mut hold in [success, failure] {
        for_each_theme_and_size(|theme, size: Size| {
            hold.record_size(size);
            let lines = hold.to_lines(size, theme);
            assert_eq!(lines.len(), usize::from(size.height));
            assert_draws_lines(hold.to_widget_mut(theme), &lines, size);
        });
    }
}
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust
use avandar_tui_widgets::command::{KeyChord, ListSettings, Motion, MotionTable, PaletteSettings};
```

with:

```rust
use avandar_tui_widgets::command::{KeyChord, ListSettings, Motion, MotionTable, PaletteSettings};
use avandar_tui_widgets::input::form::{FormMotion, FormSettings};
```

In `crates/avandar-tui-widgets/tests/settings.rs`, replace:

```rust

#[cfg(feature = "jiff")]
```

with:

```rust

#[test]
fn form_settings() {
    let defaults = FormSettings::default();
    assert_eq!(defaults.hint, None);
    let chords = |settings: &FormSettings, motion| -> Vec<String> {
        let chords = settings.keys.chords_for(&motion);
        chords.map(|chord| chord.to_string()).collect()
    };
    assert_eq!(chords(&defaults, FormMotion::Back), ["Left", "Shift+Tab"]);
    assert_eq!(chords(&defaults, FormMotion::Home), ["Esc"]);
    assert_eq!(chords(&defaults, FormMotion::Cancel), ["Ctrl+C", "Ctrl+D"]);

    let keys = MotionTable::new([(KeyChord::plain(KeyCode::F(9)), FormMotion::Home)]);
    let settings = defaults.with_keys(keys).with_hint("F9 leaves");
    assert_eq!(chords(&settings, FormMotion::Home), ["F9"]);
    assert_eq!(chords(&settings, FormMotion::Back), [""; 0]);
    assert_eq!(settings.hint.as_deref(), Some("F9 leaves"));
}

#[cfg(feature = "jiff")]
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
use avandar_tui_widgets::command::{PaletteRow, PaletteState};
```

with:

```rust
use avandar_tui_widgets::command::{PaletteRow, PaletteState};
use avandar_tui_widgets::input::form::controls::{ComposeControl, TextControl};
use avandar_tui_widgets::input::form::{
    Control, ControlOutcome, FormModel, FormOutcome, FormSession, FormState, PreparedForm,
    ResultHold, Retry, WorkResult,
};
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust
    texts.extend(input_texts());
```

with:

```rust
    texts.extend(input_texts());
    texts.extend(form_texts());
```

In `crates/avandar-tui-widgets/tests/redacted_debug.rs`, replace:

```rust

fn format_both(value: &impl Debug) -> String {
```

with:

```rust

/// A form with one question. It takes no answer but refuses with it.
struct AskOnce;

impl FormModel for AskOnce {
    type View = ();
    type Value = String;
    type Context = ();
    type Output = String;

    fn route(&self) -> Vec<()> {
        vec![()]
    }

    fn create_control(&self, (): &(), (): &()) -> Box<dyn Control<(), String>> {
        let field = TextFieldState::new("Name").with_text(MARKER);
        Box::new(TextControl::new(field, str::to_owned))
    }

    fn accept(&mut self, (): &(), value: String, (): &()) -> Result<(), String> {
        Err(value)
    }

    fn output(&self, (): &()) -> Result<String, String> {
        Ok(MARKER.to_owned())
    }
}

/// A form with an answer and an error, and what comes after it.
fn form_texts() -> Vec<(&'static str, String)> {
    let mut form = FormState::new(AskOnce, &());
    let _ = form.handle_key(&KeyEvent::from(KeyCode::Enter), &());
    assert_eq!(form.error(), Some(MARKER));
    let form_text = format_both(&form);
    let prepared = PreparedForm::new(form, |answer| answer);
    let prepared_text = format_both(&prepared);
    let mut session = FormSession::new(MARKER, prepared, &());
    let _ = session.handle_paste(MARKER, &());
    let next_form = PreparedForm::new(FormState::new(AskOnce, &()), |answer| answer);
    let field = TextFieldState::new("Name").with_text(MARKER);
    let text = TextControl::new(field, str::to_owned);
    let compose = ComposeControl::new(ComposeState::from_text(MARKER), str::to_owned);
    let submitted = ControlOutcome::Submitted(MARKER);
    let failed = ControlOutcome::<()>::Failed(MARKER.to_owned());
    let failure = ResultHold::failure(vec![Line::from(MARKER)], Retry::Never);
    vec![
        ("FormState", form_text),
        ("PreparedForm", prepared_text),
        ("FormSession", format_both(&session)),
        ("AskAgain", format_both(&WorkResult::AskAgain(next_form))),
        ("TextControl", format_both(&text)),
        ("ComposeControl", format_both(&compose)),
        ("Submitted", format_both(&submitted)),
        ("Failed", format_both(&failed)),
        ("Completed", format_both(&FormOutcome::Completed(MARKER))),
        ("ResultHold", format_both(&failure)),
    ]
}

fn format_both(value: &impl Debug) -> String {
```

- [ ] **Step 2: Write the guide**

It lies in the crate's directory, so that its examples are compiled with the crate
and shipped with it.

Create `crates/avandar-tui-widgets/docs/forms.md`:

````markdown
# Forms

A form asks one view at a time. The app writes a `FormModel`: which views there
are given the answers so far, what each view asks with, and what the answers
make. `FormState` keeps the answers, moves between the views and shows what is
wrong. Every example here is compiled and run as a test.

Three shapes come up again and again. None of them needs anything the form does
not have.

## A view that depends on an answer

Going back and forth shows each view as it was left, so a view is told apart
from another by its name and by nothing else. When what a view asks depends on
an earlier answer, put that answer in the name: `Value("theme")` and
`Value("language")` are two views, and each keeps its own text.

## A hub

A hub is a list of fields with their current values. Each row opens one, and
one row finishes. It is a form whose first view is the list, and `view_after` of
every field is the hub again.

A view the form comes back to this way is made again by `create_control`, so
the values are the new ones, and Back on the hub leaves the form instead of
going through the fields once more.

```rust
use avandar_tui_widgets::input::TextFieldState;
use avandar_tui_widgets::input::form::controls::{SelectControl, TextControl};
use avandar_tui_widgets::input::form::{Control, FormModel, FormOutcome, FormState};
use avandar_tui_widgets::pick::{Select, SelectRow, SelectState};
use crossterm::event::{KeyCode, KeyEvent};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Field {
    Title,
    Place,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Asked {
    Hub,
    Field(Field),
}

enum Answer {
    /// A row of the hub: a field to open, or `None` to save.
    Opened(Option<Field>),
    Text(String),
}

struct EditPage {
    title: String,
    place: String,
    opened: Option<Field>,
}

impl FormModel for EditPage {
    type View = Asked;
    type Value = Answer;
    type Context = ();
    type Output = String;

    fn route(&self) -> Vec<Asked> {
        vec![Asked::Hub]
    }

    fn create_control(&self, view: &Asked, _: &()) -> Box<dyn Control<(), Answer>> {
        let text = match view {
            Asked::Hub => {
                let rows = vec![
                    SelectRow::new(Some(Field::Title), "Title").with_detail(&self.title),
                    SelectRow::new(Some(Field::Place), "Place").with_detail(&self.place),
                    SelectRow::new(None, "Save"),
                ];
                let select = SelectState::new(Select::new("What should change?", rows));
                return Box::new(SelectControl::new(select, |field| Answer::Opened(*field)));
            }
            Asked::Field(Field::Title) => &self.title,
            Asked::Field(Field::Place) => &self.place,
        };
        let field = TextFieldState::new("The new value").with_text(text);
        Box::new(TextControl::new(field, |text| Answer::Text(text.to_owned())))
    }

    fn accept(&mut self, view: &Asked, answer: Answer, _: &()) -> Result<(), String> {
        match (view, answer) {
            (Asked::Field(Field::Title), Answer::Text(text)) => self.title = text,
            (Asked::Field(Field::Place), Answer::Text(text)) => self.place = text,
            (_, Answer::Opened(field)) => self.opened = field,
            (Asked::Hub, Answer::Text(_)) => {}
        }
        Ok(())
    }

    fn view_after(&self, view: &Asked) -> Option<Asked> {
        match view {
            Asked::Hub => self.opened.map(Asked::Field),
            Asked::Field(_) => Some(Asked::Hub),
        }
    }

    fn output(&self, _: &()) -> Result<String, String> {
        Ok(format!("{}/{}", self.place, self.title))
    }
}

let page = EditPage {
    title: "june".to_owned(),
    place: "notes".to_owned(),
    opened: None,
};
let mut form = FormState::new(page, &());
let mut press = |code| form.handle_key(&KeyEvent::from(code), &());

// Open the title, type two letters, and go back to the hub.
assert_eq!(press(KeyCode::Enter), FormOutcome::Moved);
let _ = press(KeyCode::Char('-'));
let _ = press(KeyCode::Char('2'));
assert_eq!(press(KeyCode::Enter), FormOutcome::Moved);

// The third row saves.
let _ = press(KeyCode::Char('3'));
let saved = FormOutcome::Completed("notes/june-2".to_owned());
assert_eq!(press(KeyCode::Enter), saved);
```

## A gate

A gate is something that must exist before a command can run: an account to
send from, a folder to write to. It is a form of its own. Its work makes the
thing, and ends in `AskAgain` with the form that was wanted. The person sees one
command from beginning to end, and the wanted form never has to know about the
gate.

```rust
use avandar_tui_widgets::input::TextFieldState;
use avandar_tui_widgets::input::form::controls::TextControl;
use avandar_tui_widgets::input::form::{
    Control, FormModel, FormSession, FormState, PreparedForm, SessionOutcome, SessionPhase,
    WorkResult,
};
use crossterm::event::{KeyCode, KeyEvent};

/// A form with one question.
struct AskOne {
    question: &'static str,
    answer: String,
}

impl AskOne {
    fn new(question: &'static str) -> FormState<Self> {
        let model = Self {
            question,
            answer: String::new(),
        };
        FormState::new(model, &())
    }
}

impl FormModel for AskOne {
    type View = ();
    type Value = String;
    type Context = ();
    type Output = String;

    fn route(&self) -> Vec<()> {
        vec![()]
    }

    fn create_control(&self, _: &(), _: &()) -> Box<dyn Control<(), String>> {
        let field = TextFieldState::new(self.question);
        Box::new(TextControl::new(field, str::to_owned))
    }

    fn accept(&mut self, _: &(), answer: String, _: &()) -> Result<(), String> {
        self.answer = answer;
        Ok(())
    }

    fn output(&self, _: &()) -> Result<String, String> {
        Ok(self.answer.clone())
    }
}

#[derive(Debug, PartialEq)]
enum Work {
    AddAccount(String),
    Send { to: String },
}

let enter = KeyEvent::from(KeyCode::Enter);

// There is no account yet, so the command begins with the gate.
let gate = PreparedForm::new(AskOne::new("Which account?"), Work::AddAccount);
let mut session = FormSession::new("send", gate, &());
let _ = session.handle_paste("home", &());
assert_eq!(session.handle_key(&enter, &()), SessionOutcome::Ready);

// The app does the work of the gate, and asks what it wanted to ask.
assert_eq!(session.take_work(), Some(Work::AddAccount("home".to_owned())));
let wanted = PreparedForm::new(AskOne::new("To whom?"), |to| Work::Send { to });
session.finish(WorkResult::AskAgain(wanted), &());
assert_eq!(session.phase(), SessionPhase::Collecting);
let _ = session.handle_paste("ada", &());
assert_eq!(session.handle_key(&enter, &()), SessionOutcome::Ready);
assert_eq!(session.take_work(), Some(Work::Send { to: "ada".to_owned() }));
```

When the person goes home while the gate's work runs, the session finishes and
the wanted form is not asked.

## A step that works

A step in the middle of a form can wait for something: a search, a file being
read, an answer from a server. It is a control of the app's own. Its `tick`
looks in the context for the result and answers `Submitted`, or `Failed` with a
sentence that shows on the view before. `next_deadline` says when to look again.

Dropping the control stops the worker. The form drops it when the step failed,
and starts another one the next time. It also drops every control when the form
itself is dropped.

```rust
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use avandar_tui_widgets::input::form::{Control, ControlOutcome};
use avandar_tui_widgets::style::theme::Theme;
use crossterm::event::KeyEvent;
use ratatui::layout::Size;
use ratatui::text::Line;

/// What the app knows, among it the result once the worker sent it.
struct App {
    num_pages: Option<Result<usize, String>>,
}

/// The worker looks at this now and then, and stops when it is set.
struct Search {
    should_stop: Rc<Cell<bool>>,
    looks_again_at: Instant,
}

impl Control<App, usize> for Search {
    fn handle_key(&mut self, _: &KeyEvent, _: &App) -> ControlOutcome<usize> {
        ControlOutcome::Ignored
    }

    fn next_deadline(&self) -> Option<Instant> {
        Some(self.looks_again_at)
    }

    fn tick(&mut self, now: Instant, app: &App) -> ControlOutcome<usize> {
        match &app.num_pages {
            Some(Ok(num_pages)) => ControlOutcome::Submitted(*num_pages),
            Some(Err(reason)) => ControlOutcome::Failed(reason.clone()),
            None if now >= self.looks_again_at => {
                self.looks_again_at = now + Duration::from_millis(100);
                ControlOutcome::Consumed
            }
            None => ControlOutcome::Ignored,
        }
    }

    fn to_lines(&self, _: Size, _: &Theme) -> Vec<Line<'static>> {
        vec![Line::from("Counting the pages")]
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.should_stop.set(true);
    }
}

let start = Instant::now();
let should_stop = Rc::new(Cell::new(false));
let mut search = Search {
    should_stop: Rc::clone(&should_stop),
    looks_again_at: start,
};
let mut app = App { num_pages: None };
assert_eq!(search.tick(start, &app), ControlOutcome::Consumed);
app.num_pages = Some(Ok(12));
assert_eq!(search.tick(start, &app), ControlOutcome::Submitted(12));
drop(search);
assert!(should_stop.get());
```

## The result

Work that ended is shown until it has been read. `ResultHold` holds the lines,
scrolls them, and offers to try again after a failure only when the app says
that the work does nothing but read. After work that may have written something,
the person starts over on purpose.
````

In `crates/avandar-tui-widgets/src/input/form.rs`, replace:

```rust

#[cfg(test)]
```

with:

```rust

/// The guide is made of examples, and each of them runs.
#[cfg(doctest)]
#[doc = include_str!("../../docs/forms.md")]
struct FormsGuide;

#[cfg(test)]
```

- [ ] **Step 3: Run them**

Run: `cargo test -p avandar-tui-widgets --all-features`

Expected: PASS, 2 tests in `form`, 16 in `settings`, 5 in `redacted_debug`,
and 45 doc tests, three of them `FormsGuide`. The code is there already, so they
pass at once. A test that fails has found a control or a form that breaks a rule.

- [ ] **Step 4: See that they can fail**

In `cursor_position` of `crates/avandar-tui-widgets/src/input/form/state.rs`, put
`Rect { y: area.y + 1, height, ..area }` in place of `Rect { height, ..area }`.

Run: `cargo test -p avandar-tui-widgets --all-features --test form`

Expected: FAIL in `a_form_draws_the_lines_of_every_control_and_its_error`: the
cursor is below a form of one row.
Put the line back with
`git checkout crates/avandar-tui-widgets/src/input/form/state.rs`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "test(widgets): hold forms to the rules of every part"
```

### Task 7: The form in the laboratory

`widget_lab` gets a fifth part: a form that asks for a service in a listing and
for a place in the fuzzy picker. The toolkit has no control for that picker, so
the laboratory writes one, as an app would.

**Files:**

- Create: `rig/xterm/src/labs/widget_lab/form.mjs`,
  `rig/xterm/src/labs/widget_lab/form_steps.mjs`,
  `crates/avandar-tui-widgets/examples/widget_lab/form.rs`
- Modify: `rig/xterm/src/labs/widget_lab.mjs`,
  `rig/xterm/src/labs/widget_lab/chord_keys.mjs`,
  `crates/avandar-tui-widgets/Cargo.toml`, and in
  `crates/avandar-tui-widgets/examples/`: `widget_lab.rs`, `widget_lab/args.rs`,
  `widget_lab/draw.rs`, `widget_lab/parts.rs`

- [ ] **Step 1: Write the failing scenario**

Each step is a key, and what the form must make of it. They are the keys a form
takes for itself or leaves to its view: Left, Shift+Tab, Esc, Backspace, Delete and
Enter, letters, and a paste.

Create `rig/xterm/src/labs/widget_lab/form_steps.mjs`:

```js
/** What each key must do to the form, for the drivers that press them. */

import assert from 'node:assert/strict';

/** One of the places to pick, long enough to be a paste on Windows. */
export const PASTED_PLACE = 'Kyoto, Japan';

const answer = (outcome, view, output = null) => ({ part: 'form', outcome, view, output });

/**
 * Each step presses a key, named as the crate names it, or pastes. The form
 * asks for a service in a listing and for a place in a fuzzy picker, and starts
 * over whenever it is left.
 */
export const FORM_STEPS = Object.freeze([
  { key: 'Down', answer: answer('Consumed', 'Service') },
  { key: '/', answer: answer('Consumed', 'Service') },
  { key: 'b', answer: answer('Consumed', 'Service') },
  // It deletes in the open search, where Backspace would otherwise leave the form.
  { key: 'Backspace', answer: answer('Consumed', 'Service') },
  { key: 'm', answer: answer('Consumed', 'Service') },
  // It closes the search. The next one chooses the only row left.
  { key: 'Enter', answer: answer('Consumed', 'Service') },
  { key: 'Enter', answer: answer('Moved', 'Place') },
  { key: 'k', answer: answer('Consumed', 'Place') },
  // It moves in the query. With nothing typed it goes back.
  { key: 'Left', answer: answer('Consumed', 'Place') },
  { key: 'Delete', answer: answer('Consumed', 'Place') },
  { key: 'Left', answer: answer('Moved', 'Service') },
  { key: 'Enter', answer: answer('Moved', 'Place') },
  { key: 'Shift+Tab', answer: answer('Moved', 'Service') },
  { key: 'Enter', answer: answer('Moved', 'Place') },
  { paste: PASTED_PLACE, answer: answer('Consumed', 'Place') },
  { key: 'Enter', answer: answer('Completed', 'Service', 'Mail to Kyoto, Japan') },
  { key: 'Enter', answer: answer('Moved', 'Place') },
  { key: 'Esc', answer: answer('WentHome', 'Service') },
]);

/** Whether a record is what the form made of a key or a paste. */
export const isFormRecord = (record) => record.part === 'form';

/** Checks what one step logged, and that it reached the form once. */
export function assertFormAnswer(records, step) {
  const changes = records.filter(isFormRecord);
  assert.deepEqual(changes, [step.answer], `${step.key ?? 'a paste'}: ${JSON.stringify(records)}`);
}
```

Create `rig/xterm/src/labs/widget_lab/form.mjs`:

```js
/** The form, from its first view to its output, with the keys a person presses. */

import { chordToPlaywrightKey } from './chord_keys.mjs';
import { assertFormAnswer, FORM_STEPS, isFormRecord } from './form_steps.mjs';
import { moveFocus, pasteText, runAwaitedStep, withWidgetLab } from './steps.mjs';

function runFormStep(context, { key, paste }) {
  if (paste !== undefined) {
    return pasteText(context, paste, (records) => records.some(isFormRecord));
  }
  // Inside tmux, Escape and the F2 of the fence arrive as Esc, O and Q when they come together.
  const pressKey = () => context.bridge.page.keyboard.press(chordToPlaywrightKey(key));
  return runAwaitedStep(context, pressKey, isFormRecord, key);
}

/** Every key and the paste do to the form what they do in the crate's own tests. */
export function runFormScenario(runtime) {
  return withWidgetLab(runtime, 'form', async (context) => {
    for (const part of ['list', 'tabs', 'palette', 'form']) await moveFocus(context, part);
    for (const step of FORM_STEPS) assertFormAnswer(await runFormStep(context, step), step);
    return { numSteps: FORM_STEPS.length };
  });
}
```

In `rig/xterm/src/labs/widget_lab/chord_keys.mjs`, replace:

```js
  Backspace: 'Backspace',
```

with:

```js
  Backspace: 'Backspace',
  Delete: 'Delete',
  Esc: 'Escape',
  Tab: 'Tab',
```

In `rig/xterm/src/labs/widget_lab/chord_keys.mjs`, replace:

```js
  const [, prefix, keyName] = /^((?:Ctrl\+|Alt\+)*)(.+)$/.exec(chordName);
```

with:

```js
  const [, prefix, keyName] = /^((?:Ctrl\+|Alt\+|Shift\+)*)(.+)$/.exec(chordName);
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
import { runPanicScenario, runQuitScenario } from './widget_lab/exits.mjs';
```

with:

```js
import { runPanicScenario, runQuitScenario } from './widget_lab/exits.mjs';
import { runFormScenario } from './widget_lab/form.mjs';
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
  features: ['mouse'],
  summary: 'Chords, Alt keys, line editing, pastes, tabs, a palette and clicks',
```

with:

```js
  features: ['fuzzy', 'mouse'],
  summary: 'Chords, Alt keys, line editing, pastes, tabs, a palette, a form and clicks',
```

In `rig/xterm/src/labs/widget_lab.mjs`, replace:

```js
    },
  },
```

with:

```js
    },
    form: {
      ...EVERYWHERE,
      summary: 'A form with a listing and a fuzzy picker, filled in with keys and a paste',
      run: runFormScenario,
    },
  },
```

- [ ] **Step 2: Run it**

Run: `just xterm widget_lab form`

Expected: FAIL with `Tab must focus the form`.

- [ ] **Step 3: Add the form to the laboratory**

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
required-features = ["mouse"]
```

with:

```toml
required-features = ["fuzzy", "mouse"]
```

Create `crates/avandar-tui-widgets/examples/widget_lab/form.rs`:

```rust
//! A form with a listing and a fuzzy picker.

use avandar_tui_widgets::input::form::controls::ListingControl;
use avandar_tui_widgets::input::form::{
    Control, ControlOutcome, FormModel, FormOutcome, FormSettings, FormState,
};
use avandar_tui_widgets::pick::fuzzy::{FuzzyItem, FuzzyOutcome, FuzzyState};
use avandar_tui_widgets::pick::listing::{Listing, ListingColumn, ListingRow, ListingState};
use avandar_tui_widgets::style::theme::{Paint, Theme};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Position, Rect, Size};
use ratatui::style::Style;
use ratatui::text::Line;
use serde_json::{Value, json};

const HINT: &str = "Enter goes on  Left goes back  Esc starts over";
const SERVICES: [(&str, &str); 3] = [("Books", "8080"), ("Mail", "2525"), ("Search", "9200")];
const PLACES: [&str; 3] = ["Kyoto, Japan", "Lima, Peru", "Oslo, Norway"];

/// The two views.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asked {
    Service,
    Place,
}

/// The answers so far, as positions in the two lists.
#[derive(Default)]
pub struct MoveService {
    service: usize,
    place: usize,
}

impl FormModel for MoveService {
    type View = Asked;
    type Value = usize;
    type Context = ();
    type Output = String;

    fn route(&self) -> Vec<Asked> {
        vec![Asked::Service, Asked::Place]
    }

    fn create_control(&self, view: &Asked, (): &()) -> Box<dyn Control<(), usize>> {
        match view {
            Asked::Service => Box::new(ListingControl::new(create_services(), |row| *row)),
            Asked::Place => Box::new(PlaceControl::new()),
        }
    }

    fn accept(&mut self, view: &Asked, answer: usize, (): &()) -> Result<(), String> {
        match view {
            Asked::Service => self.service = answer,
            Asked::Place => self.place = answer,
        }
        Ok(())
    }

    fn output(&self, (): &()) -> Result<String, String> {
        let (service, _) = SERVICES[self.service];
        Ok(format!("{service} to {}", PLACES[self.place]))
    }
}

/// The form as a part of the laboratory. It starts over whenever it is left.
pub struct FormPart {
    pub form: FormState<MoveService>,
}

impl FormPart {
    pub fn new() -> Self {
        let settings = FormSettings::default().with_hint(HINT);
        Self {
            form: FormState::new(MoveService::default(), &()).with_settings(settings),
        }
    }

    pub fn handle_key(&mut self, key: &KeyEvent) -> Value {
        let outcome = self.form.handle_key(key, &());
        self.settle(&outcome)
    }

    pub fn handle_paste(&mut self, text: &str) -> Value {
        let outcome = self.form.handle_paste(text, &());
        self.settle(&outcome)
    }

    /// The record of `outcome`, with the view that shows after it.
    fn settle(&mut self, outcome: &FormOutcome<String>) -> Value {
        let output = match outcome {
            FormOutcome::Completed(output) => Some(output),
            _ => None,
        };
        if !matches!(
            outcome,
            FormOutcome::Ignored | FormOutcome::Consumed | FormOutcome::Moved
        ) {
            *self = Self::new();
        }
        json!({
            "part": "form",
            "outcome": format!("{outcome:?}"),
            "view": self.form.view().map(|view| format!("{view:?}")),
            "output": output,
        })
    }
}

fn create_services() -> ListingState<usize> {
    let columns = ["Service", "Port"].map(|header| ListingColumn {
        header: header.to_owned(),
        paint: Paint::from(Style::new()),
    });
    let rows = SERVICES.into_iter().enumerate();
    let rows = rows
        .map(|(row, (name, port))| ListingRow::new(row, vec![name.to_owned(), port.to_owned()]));
    ListingState::new(Listing::new(
        "Which service?",
        columns.into(),
        rows.collect(),
    ))
}

/// The fuzzy picker as a view: what an app writes for a part that has no
/// control in the toolkit.
struct PlaceControl {
    picker: FuzzyState<()>,
}

impl PlaceControl {
    fn new() -> Self {
        let items = PLACES.map(|place| FuzzyItem {
            data: (),
            text: place.to_owned(),
            group: None,
            paint: None,
        });
        Self {
            picker: FuzzyState::new("Where should it run?", items.into()),
        }
    }
}

impl Control<(), usize> for PlaceControl {
    fn handle_key(&mut self, key: &KeyEvent, (): &()) -> ControlOutcome<usize> {
        to_control_outcome(&self.picker.handle_key(key))
    }

    fn handle_paste(&mut self, text: &str, (): &()) -> ControlOutcome<usize> {
        to_control_outcome(&self.picker.handle_paste(text))
    }

    /// Left moves in the query while there is one, and goes back otherwise.
    fn wants_key(&self, key: &KeyEvent) -> bool {
        key.code == KeyCode::Left && !self.picker.query().is_empty()
    }

    fn record_size(&mut self, size: Size) {
        self.picker.record_size(size);
    }

    fn cursor_position(&self, area: Rect) -> Option<Position> {
        self.picker.cursor_position(area)
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        self.picker.to_lines(size, theme)
    }
}

const fn to_control_outcome(outcome: &FuzzyOutcome) -> ControlOutcome<usize> {
    match outcome {
        FuzzyOutcome::Consumed => ControlOutcome::Consumed,
        FuzzyOutcome::Chosen(place) => ControlOutcome::Submitted(*place),
        FuzzyOutcome::Cancelled => ControlOutcome::Cancelled,
        _ => ControlOutcome::Ignored,
    }
}
```

In `crates/avandar-tui-widgets/examples/widget_lab.rs`, replace:

```rust
mod draw;
```

with:

```rust
mod draw;
#[path = "widget_lab/form.rs"]
mod form;
```

In `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`, replace:

```rust
use serde_json::{Value, json};
```

with:

```rust
use serde_json::{Value, json};

use crate::form::FormPart;
```

In `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`, replace:

```rust
    Palette,
}
```

with:

```rust
    Palette,
    Form,
}
```

In `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`, replace:

```rust
    pub palette: PaletteState<usize>,
```

with:

```rust
    pub palette: PaletteState<usize>,
    pub form: FormPart,
```

In `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`, replace:

```rust
            palette: PaletteState::new("Commands", commands),
```

with:

```rust
            palette: PaletteState::new("Commands", commands),
            form: FormPart::new(),
```

In `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`, replace:

```rust
            Focus::Palette => (Focus::Field, "line"),
```

with:

```rust
            Focus::Palette => (Focus::Form, "form"),
            Focus::Form => (Focus::Field, "line"),
```

In `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`, replace:

```rust
            }
        }
```

with:

```rust
            }
            Focus::Form => self.form.handle_key(key),
        }
```

In `crates/avandar-tui-widgets/examples/widget_lab/parts.rs`, replace:

```rust
            }
            Focus::List | Focus::Tabs => None,
```

with:

```rust
            }
            Focus::Form => Some(self.form.handle_paste(text)),
            Focus::List | Focus::Tabs => None,
```

In `crates/avandar-tui-widgets/examples/widget_lab/draw.rs`, replace:

```rust
/// The narrowest window with room for the palette beside the list.
```

with:

```rust
/// The narrowest window with room for the palette or the form beside the list.
```

In `crates/avandar-tui-widgets/examples/widget_lab/draw.rs`, replace:

```rust
    let (list_area, palette_area) = split_columns(body, MIN_COLUMNS_WIDTH, GUTTER);
```

with:

```rust
    let (list_area, side_area) = split_columns(body, MIN_COLUMNS_WIDTH, GUTTER);
```

In `crates/avandar-tui-widgets/examples/widget_lab/draw.rs`, replace:

```rust
    if let Some(palette_area) = palette_area {
        draw_palette(frame, parts, hit_areas, palette_area, &theme);
```

with:

```rust
    match side_area {
        Some(area) if parts.focus == Focus::Form => draw_form(frame, parts, area, &theme),
        Some(area) => draw_palette(frame, parts, hit_areas, area, &theme),
        None => {}
```

In `crates/avandar-tui-widgets/examples/widget_lab/draw.rs`, replace:

```rust
        frame.set_cursor_position(cursor);
    }
}
```

with:

```rust
        frame.set_cursor_position(cursor);
    }
}

/// The form takes the palette's place while it has the focus.
fn draw_form(frame: &mut Frame<'_>, parts: &mut Parts, area: Rect, theme: &Theme) {
    let panel = Panel::new("Form")
        .with_focus(true)
        .to_block(area.width, theme);
    let inside = panel.inner(area);
    let form = &mut parts.form.form;
    frame.render_widget(panel, area);
    frame.render_widget(form.to_widget_mut(theme), inside);
    if let Some(cursor) = form.cursor_position(inside) {
        frame.set_cursor_position(cursor);
    }
}
```

In `crates/avandar-tui-widgets/examples/widget_lab/args.rs`, replace:

```rust
quits, Ctrl+X panics. Every other key goes to the focused part.
```

with:

```rust
quits, Ctrl+X panics. Every other key goes to the focused part. The form shows
in the palette's place while it has the focus.
```

- [ ] **Step 4: Run it again**

Run: `just xterm widget_lab form`

Expected: PASS, with `"numSteps":18` in the report.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets rig/xterm
git commit -m "test(widgets): fill in a form in widget_lab"
```

### Task 8: The same form in Orca and iTerm2

**Files:**

- Create: `rig/orca/labs/widget_lab/form.mjs`,
  `rig/iterm2/driver/labs/widget_scenarios/form.py`
- Modify: `rig/orca/labs/widget_lab.mjs`,
  `rig/orca/labs/widget_lab/key_bytes.mjs`,
  `rig/orca/labs/widget_lab/scenarios.mjs`, `rig/orca/test/widget_lab.test.mjs`,
  `rig/iterm2/driver/labs/widget_lab.py`,
  `rig/iterm2/driver/labs/widget_scenarios/session.py`,
  `rig/iterm2/tests/test_widget_scenarios_unit.py`

- [ ] **Step 1: Write the failing tests**

They run the scenarios on a stand-in for the laboratory.

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js

import { chordToBytes, pointerToBytes, textToPasteBytes } from '../labs/widget_lab/key_bytes.mjs';
```

with:

```js

import { FORM_STEPS } from '../../xterm/src/labs/widget_lab/form_steps.mjs';
import { runFormScenario } from '../labs/widget_lab/form.mjs';
import { chordToBytes, pointerToBytes, textToPasteBytes } from '../labs/widget_lab/key_bytes.mjs';
```

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js
/** A terminal that answers each send with the records `answerBytes` returns, and a fence. */
```

with:

```js
/** A terminal that answers each send with the records `answerBytes` returns, and F2 with a fence. */
```

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js
      assert.ok(text.endsWith(FENCE), 'every step ends in a fence');
      answerBytes(text.slice(0, -FENCE.length)).forEach(record);
      return record({ fence: 1 });
```

with:

```js
      const hasFence = text.endsWith(FENCE);
      const bytes = hasFence ? text.slice(0, -FENCE.length) : text;
      if (bytes !== '') answerBytes(bytes).forEach(record);
      return hasFence ? record({ fence: 1 }) : undefined;
```

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js
    ['Alt+Backspace', '\x1b\x7f'], ['Space', ' '], ['G', 'G'], ['$', '$'],
```

with:

```js
    ['Alt+Backspace', '\x1b\x7f'], ['Shift+Tab', '\x1b[Z'], ['Space', ' '], ['G', 'G'], ['$', '$'],
```

In `rig/orca/test/widget_lab.test.mjs`, replace:

```js
  assert.deepEqual(sent, ['\x1b[<0;12;1M\x1b[<0;12;1m']);
});
```

with:

```js
  assert.deepEqual(sent, ['\x1b[<0;12;1M\x1b[<0;12;1m']);
});

test('every key of the form is sent without a fence, and its answer checked', async () => {
  const parts = ['list', 'tabs', 'palette', 'form'];
  const createAnswer = (answers, sent) => (bytes) => {
    if (bytes === '\t') return [{ focus: parts.shift() }];
    sent.push(bytes);
    return [answers.shift()];
  };
  const answers = FORM_STEPS.map(({ answer }) => answer);
  const sent = [];
  const report = await runFormScenario(createRuntime(createAnswer([...answers], sent)));
  assert.equal(report.numSteps, FORM_STEPS.length);
  assert.equal(sent.at(-1), '\x1b');
  assert.ok(sent.includes('\x1b[200~Kyoto, Japan\x1b[201~'));
  parts.push('list', 'tabs', 'palette', 'form');
  const wrongAnswers = [{ ...answers[0], view: 'Place' }];
  await assert.rejects(runFormScenario(createRuntime(createAnswer(wrongAnswers, []))), /Down: /);
});
```

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python
from driver.labs.widget_scenarios import keys, option_keys, pointer  # noqa: E402
```

with:

```python
from driver.labs.widget_scenarios import form, keys, option_keys, pointer  # noqa: E402
```

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python
            ("Alt+Enter", ["keydown", "meta", "key", "enter", "keyup", "meta"]),
```

with:

```python
            ("Alt+Enter", ["keydown", "meta", "key", "enter", "keyup", "meta"]),
            ("Shift+Tab", ["keydown", "shift", "key", "tab", "keyup", "shift"]),
```

In `rig/iterm2/tests/test_widget_scenarios_unit.py`, replace:

```python

if __name__ == "__main__":
```

with:

```python

class FormTests(unittest.TestCase):
    def run_with_answers(self, answers: list[Record]) -> dict[str, object]:
        parts = iter(("list", "tabs", "palette", "form"))
        remaining_answers = iter(answers)

        def answer(tokens: tuple[str, ...]) -> list[Record]:
            if tokens == ("key", "tab"):
                return [{"focus": next(parts)}]
            return [next(remaining_answers)] if tokens else []

        return run_with_fake_lab(form, "run_form_scenario", answer)

    def test_every_answer_is_checked_before_the_fence(self) -> None:
        answers = [expected for _, expected in form.FORM_STEPS]
        self.assertEqual(self.run_with_answers(answers)["numSteps"], len(answers))

    def test_a_key_that_leaves_the_view_is_refused(self) -> None:
        wrong_answer = {"part": "form", "outcome": "Moved", "view": "Place", "output": None}
        with self.assertRaisesRegex(DriverRuntimeError, "Down gave .*Moved"):
            self.run_with_answers([wrong_answer])


if __name__ == "__main__":
```

- [ ] **Step 2: Run them**

```sh
node --test rig/orca/test/widget_lab.test.mjs
python3 -m unittest discover -s rig/iterm2/tests -p 'test_widget_scenarios_unit.py'
```

Expected: FAIL. The first cannot find the module `form.mjs`, and the second cannot
import the name `form`.

- [ ] **Step 3: Write the scenarios**

A step waits for the form's answer before it sends the fence, in both. Esc and a
fence right behind it would arrive in tmux as three other keys.

In `rig/orca/labs/widget_lab/key_bytes.mjs`, replace:

```js
  Backspace: '\x7f',
```

with:

```js
  Backspace: '\x7f',
  Delete: '\x1b[3~',
  Esc: ESCAPE,
  'Shift+Tab': '\x1b[Z',
```

In `rig/orca/labs/widget_lab/scenarios.mjs`, replace:

```js
async function runFencedStep(session, bytes) {
```

with:

```js
export async function runFencedStep(session, bytes) {
```

In `rig/orca/labs/widget_lab/scenarios.mjs`, replace:

```js
function withWidgetLab(runtime, scenario, runSteps) {
```

with:

```js
export function withWidgetLab(runtime, scenario, runSteps) {
```

Create `rig/orca/labs/widget_lab/form.mjs`:

```js
/** The widget laboratory's form in Orca, checked over its own records. */

import assert from 'node:assert/strict';

import {
  assertFormAnswer, FORM_STEPS, isFormRecord,
} from '../../../xterm/src/labs/widget_lab/form_steps.mjs';
import { chordToBytes, textToPasteBytes } from './key_bytes.mjs';
import { runFencedStep, withWidgetLab } from './scenarios.mjs';

/** Every key and the paste do to the form what they do in the crate's own tests. */
export function runFormScenario(runtime) {
  return withWidgetLab(runtime, 'form', async (session) => {
    for (const part of ['list', 'tabs', 'palette', 'form']) {
      const records = await runFencedStep(session, chordToBytes('Tab'));
      assert.ok(records.some((record) => record.focus === part), `Tab must focus the ${part}`);
    }
    for (const step of FORM_STEPS) {
      const bytes = step.paste === undefined ? chordToBytes(step.key) : textToPasteBytes(step.paste);
      assertFormAnswer(await runAnsweredStep(session, bytes, step.key ?? 'a paste'), step);
    }
    return { numSteps: FORM_STEPS.length };
  });
}

/**
 * Sends `bytes`, waits until the form answered, and then sends the fence.
 * Inside tmux, Escape and an F2 right behind it arrive as Esc, O and Q.
 */
async function runAnsweredStep(session, bytes, label) {
  const numRecords = session.readRecords().length;
  await session.send(bytes);
  await session.waitForRecords(
    (records) => (records.slice(numRecords).some(isFormRecord) ? true : null), `the answer to ${label}`,
  );
  await runFencedStep(session, '');
  return session.readRecords().slice(numRecords);
}
```

In `rig/orca/labs/widget_lab.mjs`, replace:

```js

import {
```

with:

```js

import { runFormScenario } from './widget_lab/form.mjs';
import {
```

In `rig/orca/labs/widget_lab.mjs`, replace:

```js
  summary: 'Chords, line editing, pastes and clicks',
```

with:

```js
  summary: 'Chords, line editing, pastes, clicks and a form',
```

In `rig/orca/labs/widget_lab.mjs`, replace:

```js
    },
  },
```

with:

```js
    },
    form: {
      ...EVERYWHERE,
      summary: 'A form with a listing and a fuzzy picker, filled in with keys and a paste',
      run: runFormScenario,
    },
  },
```

In `rig/iterm2/driver/labs/widget_scenarios/session.py`, replace:

```python
    "Backspace": "bsp", "Delete": "del",
```

with:

```python
    "Backspace": "bsp", "Delete": "del", "Esc": "esc",
```

In `rig/iterm2/driver/labs/widget_scenarios/session.py`, replace:

```python
    held = [{"Ctrl": modifiers.ctrl_key, "Alt": modifiers.option_key}[prefix] for prefix in prefixes]
```

with:

```python
    modifier_keys = {"Ctrl": modifiers.ctrl_key, "Alt": modifiers.option_key, "Shift": modifiers.shift_key}
    held = [modifier_keys[prefix] for prefix in prefixes]
```

Create `rig/iterm2/driver/labs/widget_scenarios/form.py`:

```python
"""The laboratory's form, from its first view to its output."""

from __future__ import annotations

from driver.labs.widget_scenarios.session import (
    Record, WidgetLab, chord_to_tokens, open_widget_lab, require,
)
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import build_chord_tokens

PASTED_PLACE = "Kyoto, Japan"


def _form(outcome: str, view: str, output: str | None = None) -> Record:
    return {"part": "form", "outcome": outcome, "view": view, "output": output}


# Each chord and what the form answers. `None` pastes a place.
FORM_STEPS = (
    ("Down", _form("Consumed", "Service")),
    ("/", _form("Consumed", "Service")),
    ("b", _form("Consumed", "Service")),
    # It deletes in the open search, where Backspace would otherwise leave the form.
    ("Backspace", _form("Consumed", "Service")),
    ("m", _form("Consumed", "Service")),
    # It closes the search. The next one chooses the only row left.
    ("Enter", _form("Consumed", "Service")),
    ("Enter", _form("Moved", "Place")),
    ("k", _form("Consumed", "Place")),
    # It moves in the query. With nothing typed it goes back.
    ("Left", _form("Consumed", "Place")),
    ("Delete", _form("Consumed", "Place")),
    ("Left", _form("Moved", "Service")),
    ("Enter", _form("Moved", "Place")),
    ("Shift+Tab", _form("Moved", "Service")),
    ("Enter", _form("Moved", "Place")),
    (None, _form("Consumed", "Place")),
    ("Enter", _form("Completed", "Service", "Mail to Kyoto, Japan")),
    ("Enter", _form("Moved", "Place")),
    ("Esc", _form("WentHome", "Service")),
)


def is_form_record(record: Record) -> bool:
    """Whether a record is what the form made of a key or a paste."""
    return record.get("part") == "form"


def take_form_step(lab: WidgetLab, chord: str | None, expected: Record) -> None:
    """Presses one chord, or pastes, and checks what the form made of it."""
    label = chord or "Command+V"
    if chord is None:
        tokens = build_chord_tokens("v", (lab.modifiers.command_key,))
    else:
        tokens = chord_to_tokens(chord, lab.modifiers)
    # Inside tmux, Escape and an F2 right behind it arrive as Esc, O and Q.
    records = lab.run_until_logged(tokens, label, is_form_record)
    changes = [record for record in records if is_form_record(record)]
    require(changes == [expected], f"{label} gave {changes}, not {expected}: {records}.")


def run_form_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """A form with a listing and a fuzzy picker, filled in with keys and a paste."""
    clipboard = context.vm.read_guest_clipboard()
    try:
        context.vm.write_guest_clipboard(PASTED_PLACE)
        with open_widget_lab(context, "form") as lab:
            for part in ("list", "tabs", "palette", "form"):
                require({"focus": part} in lab.press("Tab"), f"Tab must focus the {part}.")
            for chord, expected in FORM_STEPS:
                take_form_step(lab, chord, expected)
    finally:
        context.vm.write_guest_clipboard(clipboard)
    return {"scenario": "form", "numSteps": len(FORM_STEPS), "passed": True}
```

In `rig/iterm2/driver/labs/widget_lab.py`, replace:

```python

from driver.labs.widget_scenarios.keys import (
```

with:

```python

from driver.labs.widget_scenarios.form import run_form_scenario
from driver.labs.widget_scenarios.keys import (
```

In `rig/iterm2/driver/labs/widget_lab.py`, replace:

```python
    "clicks": run_clicks_scenario,
```

with:

```python
    "clicks": run_clicks_scenario,
    "form": run_form_scenario,
```

- [ ] **Step 4: Run them again**

Run the two commands of Step 2.

Expected: PASS, 5 tests and 9 tests.

- [ ] **Step 5: Commit**

```sh
git add rig/orca rig/iterm2
git commit -m "test(widgets): fill in the form in Orca and iTerm2"
```

### Task 9: The umbrella's `full`

**Files:**

- Create: `crates/avandar-tui-kit/tests/full.rs`
- Modify: `crates/avandar-tui-kit/Cargo.toml`

- [ ] **Step 1: Write the failing test**

Create `crates/avandar-tui-kit/tests/full.rs`:

```rust
//! `full` turns on every feature there is, so a new feature that is not in it
//! fails here.

use std::collections::BTreeMap;

const MANIFEST: &str = include_str!("../Cargo.toml");

/// Each feature of `manifest` with what it turns on, for a `[features]` table
/// with nothing but lists of texts.
fn read_features(manifest: &str) -> BTreeMap<&str, Vec<&str>> {
    let table = manifest
        .split("\n[")
        .find_map(|table| table.strip_prefix("features]"))
        .expect("the manifest has a table of features");
    let mut features = BTreeMap::new();
    let mut feature = "";
    for line in table
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
    {
        let list = match line.split_once(" = ") {
            Some((name, list)) => {
                feature = name;
                list
            }
            None => line,
        };
        if !feature.is_empty() {
            let texts = list.split('"').skip(1).step_by(2);
            features
                .entry(feature)
                .or_insert_with(Vec::new)
                .extend(texts);
        }
    }
    features
}

#[test]
fn full_lists_every_other_feature() {
    let mut features = read_features(MANIFEST);
    let full = features.remove("full").expect("there is a feature `full`");
    assert_eq!(
        features.remove("default"),
        Some(vec![]),
        "nothing is on by default"
    );
    let missing: Vec<&str> = features
        .into_keys()
        .filter(|feature| !full.contains(feature))
        .collect();
    assert_eq!(missing, [""; 0], "add these to `full`");
}

#[test]
fn a_feature_is_read_with_its_list_on_one_line_or_on_many() {
    let manifest = "\
[package]
name = \"kit\"

[features]
default = []
# Glue.
mouse = [
    \"dep:mouse\",
    # It turns nothing on.
    \"term?/mouse\",
]
term = [\"dep:term\"]

[dependencies]
term = { path = \"term\" }
";
    let expected = [
        ("default", vec![]),
        ("mouse", vec!["dep:mouse", "term?/mouse"]),
        ("term", vec!["dep:term"]),
    ];
    assert_eq!(read_features(manifest), BTreeMap::from(expected));
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p avandar-tui-kit --test full`

Expected: FAIL with ``there is a feature `full` ``. The test of `read_features`
passes.

- [ ] **Step 3: Add the feature**

If the manifest has a feature that is not in this list, the next step names it.
Add it.

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
jiff = ["widgets", "avandar-tui-widgets/jiff"]
```

with:

```toml
jiff = ["widgets", "avandar-tui-widgets/jiff"]
# Every feature above. A test fails when one is missing.
full = [
    "agent",
    "charts",
    "clap",
    "document",
    "fuzzy",
    "jiff",
    "markdown",
    "mouse",
    "process",
    "pty",
    "resume-evidence",
    "tasks",
    "term",
    "tokio",
    "tree",
    "tree-walk",
    "uuid",
    "widgets",
]
```

- [ ] **Step 4: Run it again**

Run: `cargo test -p avandar-tui-kit --test full && cargo test -p avandar-tui-kit --features full`

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-kit
git commit -m "feat: turn on every part with the feature full"
```

### Task 10: Finish

**Files:**

- Modify: `README.md`, `crates/avandar-tui-widgets/README.md`,
  `crates/avandar-tui-widgets/src/lib.rs`,
  `crates/avandar-tui-widgets/src/input/mod.rs`,
  `crates/avandar-tui-kit/README.md`, `crates/avandar-tui-kit/src/lib.rs`,
  `docs/widgets.md`, `docs/architecture.md`, `docs/terminals.md`,
  `docs/decisions.md`
- Delete: `docs/plans/m12-form.md`

- [ ] **Step 1: Write the docs**

The row in `docs/terminals.md` says what Step 3 is to find in every column. Correct
it when a run finds something else. The section of `docs/decisions.md` about the
capability probe gets a paragraph that says where the probe is now.

In `crates/avandar-tui-widgets/src/input/mod.rs`, replace:

```rust
//!
//! [`Question`] is what a program needs to know, however it can ask.
```

with:

```rust
//!
//! [`form`] puts several of them one after the other, with a way back.
//! [`Question`] is what a program needs to know, however it can ask.
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! question, an amount. With the `jiff` feature it also asks for a time.
```

with:

```rust
//! question, an amount. With the `jiff` feature it also asks for a time. A form
//! asks for several things, one view at a time.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown
  for amounts and times, and questions that can also be asked without a screen.
```

with:

```markdown
  for amounts and times, questions that can also be asked without a screen, and
  forms that ask one thing after another.
```

In `crates/avandar-tui-widgets/README.md`, replace:

```markdown

## License
```

with:

````markdown

## Forms

A form asks one view at a time. The app says which views there are given the
answers so far, what each asks with, and what the answers make. Going back shows
each view as it was left. Every part above has a control for a form, and an app
writes its own for anything else.

```rust
use avandar_tui_widgets::input::form::controls::{ConfirmControl, TextControl};
use avandar_tui_widgets::input::form::{Control, FormModel, FormOutcome, FormState};
use avandar_tui_widgets::input::{ConfirmState, TextFieldState};
use crossterm::event::{KeyCode, KeyEvent};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Asked {
    Name,
    IsShared,
}

enum Answer {
    Name(String),
    IsShared(bool),
}

#[derive(Default)]
struct NewList {
    name: String,
    is_shared: bool,
}

impl FormModel for NewList {
    type View = Asked;
    type Value = Answer;
    type Context = ();
    type Output = String;

    fn route(&self) -> Vec<Asked> {
        vec![Asked::Name, Asked::IsShared]
    }

    fn create_control(&self, view: &Asked, _: &()) -> Box<dyn Control<(), Answer>> {
        match view {
            Asked::Name => {
                let field = TextFieldState::new("What is the list called?");
                Box::new(TextControl::new(field, |name| Answer::Name(name.to_owned())))
            }
            Asked::IsShared => {
                let question = ConfirmState::yes_no("Share it?", false);
                Box::new(ConfirmControl::new(question, |is_shared| Answer::IsShared(*is_shared)))
            }
        }
    }

    fn accept(&mut self, _: &Asked, answer: Answer, _: &()) -> Result<(), String> {
        match answer {
            Answer::Name(name) if name.is_empty() => return Err("a list has a name".to_owned()),
            Answer::Name(name) => self.name = name,
            Answer::IsShared(is_shared) => self.is_shared = is_shared,
        }
        Ok(())
    }

    fn output(&self, _: &()) -> Result<String, String> {
        let reader = if self.is_shared { "everyone" } else { "you" };
        Ok(format!("{} for {reader}", self.name))
    }
}

let mut form = FormState::new(NewList::default(), &());
let _ = form.handle_paste("Groceries", &());
let enter = KeyEvent::from(KeyCode::Enter);
assert_eq!(form.handle_key(&enter, &()), FormOutcome::Moved);
let outcome = form.handle_key(&KeyEvent::from(KeyCode::Char('y')), &());
assert_eq!(outcome, FormOutcome::Completed("Groceries for everyone".to_owned()));
```

A session goes on from there to the end of the work, and a result stays on the
screen until it has been read. The
[guide to forms](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/crates/avandar-tui-widgets/docs/forms.md)
has the shapes that come up again: a hub, something that has to exist first, and
a step that works in the background.

## License
````

In `README.md`, replace:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets`, with `clap`, `fuzzy`, `tree`, `tree-walk` and `jiff` for more | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals, a status line, menus and lists to choose from, a fuzzy picker, a tree of files, fields, confirmations and dials |
```

with:

```markdown
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets`, with `clap`, `fuzzy`, `tree`, `tree-walk` and `jiff` for more | A theme of semantic roles, text width, wrapping and copying that agree in every terminal (except flags and letters with marks that have no one-character form, such as q with an acute accent, pointed Hebrew, and Thai and Devanagari vowel signs, which the Windows console may draw wider; separate-letter Hangul and keycaps were not measured), split panes, tabs, modals, a status line, menus and lists to choose from, a fuzzy picker, a tree of files, fields, confirmations, dials and forms |
```

Run `grep -c 'except flags' README.md` and require exactly `1`.

In `crates/avandar-tui-kit/README.md`, replace:

```markdown
[repository's README](https://github.com/AvandarLabs/avandar-tui-kit#how-it-is-organized).
```

with:

```markdown
[repository's README](https://github.com/AvandarLabs/avandar-tui-kit#how-it-is-organized).
The feature `full` turns on every one of them, with every optional part. It is for
trying things out: an app that ships lists what it uses.
```

In `crates/avandar-tui-kit/src/lib.rs`, replace:

```rust
/// Theme roles, text width, wrapping and fitting.
```

with:

```rust
/// The parts most apps share: a theme and text width, splits and tabs, keys and
/// commands, lists to choose from, fields and forms. The `clap`, `fuzzy`, `tree`,
/// `tree-walk` and `jiff` features each add a part.
```

In `docs/widgets.md`, replace:

```markdown

## The mouse
```

with:

```markdown

### Forms

A form asks one view at a time. The app writes a `FormModel`, and the form keeps
the answers, moves between the views and shows what is wrong.

| Part | What it does |
| --- | --- |
| `FormModel` | Says which views there are given the answers so far, what each asks with, and what the answers make |
| `Control` | Asks for one value. `form::controls` has one for each part above, and for the selection prompt and the listing. |
| `FormState` | Shows one view, goes on when the model took its answer, and goes back |
| `FormSession` | Follows one command from its first view to the end of its work |
| `ResultHold` | Keeps what came of the work on the screen until it has been read |

- **Going back keeps every view as it was left.** A view belongs to its name, so
  what it asks may only depend on what its name holds.
- **The form reads a key first, unless the control wants it.** Left goes back,
  but in a field it moves the cursor, and in a listing's open search every key but
  Esc belongs to the search.
- **An answer the model refuses** leaves the view as it is, with the reason below
  it. The reason goes away with the next key that does something.
- **Work is taken once.** `take_work` hands the app what it runs, and the answers
  are gone after it, so nothing here can run a write twice. A result offers to try
  again only when the app said that the work just reads.
- **A control of the app's own** needs two methods. The fuzzy picker in
  `examples/widget_lab/form.rs` is one.

A form makes no areas for the mouse: every view is answered with the keyboard.

The [guide to forms](../crates/avandar-tui-widgets/docs/forms.md) builds the three
shapes that come up again: a hub of fields, something that has to exist first, and
a step that works in the background. Its examples are run as tests.

## The mouse
```

In `docs/architecture.md`, replace:

```markdown
`charts`, `tasks`), with nothing on by default. An app depends on the umbrella
```

with:

```markdown
`charts`, `tasks`), with nothing on by default, and `full` for all of them. An app depends on the umbrella
```

In `docs/architecture.md`, replace:

```markdown
| `input`, the rest | Fields, messages, confirmations, questions and dials |
```

with:

```markdown
| `input`, the rest | Fields, messages, confirmations, questions, dials, and the forms that ask with them |
```

In `docs/architecture.md`, replace:

```markdown
reads a clock: the app gives the time dial its now.
```

with:

```markdown
reads a clock: the app gives the time dial its now.

`input/form` knows none of those parts. A form asks through the trait in
`form/control.rs`, and `form/controls/` has the one file per kind of part that
turns its outcomes into the form's, so an app's own control is no different from
the toolkit's. `form/state.rs` is one form, `form/prepared.rs` hides the type of
its model, and `form/session.rs` holds what a command is in the middle of. None of
them runs the work.
```

In `docs/terminals.md`, replace:

```markdown
| `Backspace`, `Ctrl+H`, `Ctrl+J` | `Backspace` arrives as itself, `Ctrl+H` and `Ctrl+J` as the letter with `ctrl=true`. `Alt+Backspace` arrives as `{alt-backspace}` and `Ctrl+Backspace` as `{ctrl-backspace}`, which depend on iTerm2's key mappings | `Backspace` and `Ctrl+J` the same. `Ctrl+H` and `Ctrl+Backspace` are one byte and both arrive as `h` with `ctrl=true`; `Alt+Backspace` arrives with `alt=true` | The console makes keys of the bytes: `Ctrl+H` and `Ctrl+Backspace` both arrive as `Backspace` with `ctrl=true`, and `Ctrl+J` as `Enter` with `ctrl=true`; `Alt+Backspace` arrives with `alt=true` |
```

with:

```markdown
| `Backspace`, `Ctrl+H`, `Ctrl+J` | `Backspace` arrives as itself, `Ctrl+H` and `Ctrl+J` as the letter with `ctrl=true`. `Alt+Backspace` arrives as `{alt-backspace}` and `Ctrl+Backspace` as `{ctrl-backspace}`, which depend on iTerm2's key mappings | `Backspace` and `Ctrl+J` the same. `Ctrl+H` and `Ctrl+Backspace` are one byte and both arrive as `h` with `ctrl=true`; `Alt+Backspace` arrives with `alt=true` | The console makes keys of the bytes: `Ctrl+H` and `Ctrl+Backspace` both arrive as `Backspace` with `ctrl=true`, and `Ctrl+J` as `Enter` with `ctrl=true`; `Alt+Backspace` arrives with `alt=true` |
| `Shift+Tab`, `Delete`, `Esc` | Arrive as themselves, `Shift+Tab` as `BackTab` | The same | The same |
```

In `docs/decisions.md`, replace:

```markdown

**Revisit when.** Milestone 3 lands `avandar-tui-term` and moves
```

with:

```markdown

**Since then.** Milestone 3 landed. `capability_probe` is an example of
`avandar-tui-term`, and what stayed behind, the proof about `.cmd` shims and the
tests of the rig, is the member crate `rig/checks`.

**Revisit when.** Milestone 3 lands `avandar-tui-term` and moves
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
node --test "rig/orca/test/*.test.mjs"
python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
```

Expected: no warning about the toolkit's code and no failure. CI's Linux job
lints with Rust 1.88, the other two with stable. The widgets crate has at least 474 unit
tests and 46 doc tests. Fix what they report, then run all of them again.

- [ ] **Step 3: Run the terminal layers for the whole crate**

This is the completing run of `avandar-tui-widgets`: every scenario of
`widget_lab`, in every configuration.

Layers 3 and 4, on macOS and in the Linux container:

```sh
just xterm widget_lab
just xterm-tmux stock widget_lab
just xterm-tmux full widget_lab
just linux ./rig/xterm/run.sh widget_lab
just linux ./rig/xterm/run-tmux.sh stock widget_lab
just linux ./rig/xterm/run-tmux.sh full widget_lab
```

Expected: PASS for every scenario of `all`, `form` with 18 steps among them.

Layer 5, on a machine with Orca running:

```sh
just orca widget_lab
just orca --tmux stock widget_lab
just orca --tmux full widget_lab
```

Expected: PASS for `motions`, `arrivals`, `paste`, `clicks` and `form`.

Layer 6, on the machine that has the virtual machine:

```sh
just iterm2 widget_lab
just iterm2 widget_lab --tmux stock
just iterm2 widget_lab --tmux full
just iterm2 widget_lab --tmux cc-stock
just iterm2 widget_lab --tmux cc-full
```

Expected: PASS for all ten scenarios. If one step of `form` fails and `motions`
passes, the log named by `RIG_ITERM2_LOG_DIR` shows the key that arrived. A key
that arrives as another one is a fact for `docs/terminals.md`, and the form's
default table must still have a key for what it did.

Layer 7 is CI, in Step 5. It runs `all` on the three platforms, alone and in both
tmux configurations where there is tmux.

- [ ] **Step 4: Delete this plan and commit**

The spec stays where it is. It moves to `docs/archive/` with the others, in
`roadmap-acceptance`.

```sh
git rm docs/plans/m12-form.md
git add README.md docs crates
git commit -m "docs(widgets): describe forms" \
  -m "Also say in the decisions where the capability probe is now."
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows.

The slice is ready to land, and with it the widgets crate is complete: a reviewed
branch is fast-forwarded into `main`.
