# `m12-huckleberry-fields` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** huckleberry-cli asks its questions with the toolkit's `Question` and
reads typed answers with the toolkit's text field, and a prompt says how it ended
with a type instead of an error.

**Architecture:** `src/prompt/field.rs` is one line to type into, over
`TextFieldState`, with the app's `> ` in front. The terminal, the shell's panel
and the forms all read it. `src/prompt/outcome.rs` has the `Outcome` of a prompt
and the two error markers, which are made only where a command hears of it.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, and
`avandar-tui-kit` with the features it already has, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M12](../specs/roadmap.md#m12-widgets-input),
[the text field](../specs/avandar-tui-widgets.md#text-field),
[questions](../specs/avandar-tui-widgets.md#questions) and
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m11-huckleberry-listing`, on `feat/toolkit` | `git fetch origin && git grep -c "ListingState" origin/feat/toolkit -- src/listing` | One line or more |
| `m12-fields`, on the toolkit's `main` | `curl -fsSL https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-widgets/src/input/mod.rs \| grep -E "pub use (question\|text)::"` | Two lines |
| The app passes at its base | `git switch -c feat/toolkit-fields origin/feat/toolkit && cargo test --locked` | 1,512 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

If this is the first update to include ATK-56 or ATK-63, review each
changed curve before any app edits.
After saving `BEFORE` and before Task 1, run the
[chart pin check](README.md#checking-a-new-chart-pin). Keep `TOOLKIT_REV`
and the new `BEFORE` for the rest of this plan. Finish must still report
`0 different` against the build with only the pin changed.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `widgets::input` has the items under [Consumes](#consumes) | `cargo doc -p avandar-tui-widgets --no-deps` in the toolkit, then the page of `input` | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `select::choose` takes rows that carry their answers, and gives the answer | `grep -n -A6 "pub fn choose<" src/prompt/select/terminal.rs` | It comes with `m11-huckleberry-select`: finish that first. |
| `host::frame` takes `Vec<Line<'static>>` | `grep -n "pub fn frame" src/prompt/host.rs` | It comes with `m9a-huckleberry-pager`: finish that first. |
| `Theme` has `shared`, `style` and `paint_line` | `grep -nE "pub (const )?fn (shared\|style\|paint_line)" src/theme.rs` | They come with `m4-huckleberry-theme`: use the names that are there. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::input
pub struct Question {
    pub subject: String,
    pub label: String,
    pub help: Option<String>,
    pub flag: Option<String>,
    pub choices: Vec<QuestionChoice>,
    pub default: Option<String>,
    pub is_skippable: bool,
}
pub struct QuestionChoice { pub value: String, pub hint: Option<String> }
pub enum QuestionAnswer { Value(String), TextWanted, Skipped, Cleared }
pub enum QuestionReply { Accepted(String), Blank, Unknown }

impl Question {
    pub fn new(subject: impl Into<String>, label: impl Into<String>) -> Self;
    pub fn with_help(self, help: impl Into<String>) -> Self;
    pub fn with_flag(self, flag: impl Into<String>) -> Self;
    pub fn with_choices(self, choices: Vec<QuestionChoice>) -> Self;
    pub fn with_default(self, default: impl Into<String>) -> Self;
    pub const fn with_skipping(self, is_skippable: bool) -> Self;
    pub fn to_select(&self, words: &QuestionWords) -> Select<QuestionAnswer>;
    pub fn default_row(&self) -> usize;
    pub fn read_reply(&self, typed: &str) -> QuestionReply;
    pub fn no_terminal_message(&self) -> String;
}

impl TextFieldState {
    pub fn new(label: impl Into<String>) -> Self;
    pub fn with_help(self, help: impl Into<String>) -> Self;
    pub fn with_text(self, text: impl Into<String>) -> Self;
    pub const fn with_mask(self, mask: char) -> Self;
    pub fn with_line_settings(self, settings: LineSettings) -> Self;
    pub fn text(&self) -> &str;
    pub fn into_text(self) -> String;
    pub fn handle_key(&mut self, key: &KeyEvent) -> TextFieldOutcome;
    pub fn handle_paste(&mut self, pasted: &str) -> TextFieldOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
}
```

### Produces

```rust
// src/prompt/outcome.rs
pub enum Outcome<T> { Answered(T), Cancelled, WentHome }
impl<T> Outcome<T> {
    pub fn into_result(self) -> Result<T>;
}

// src/prompt/host.rs
pub fn frame(lines: Vec<Line<'static>>) -> Outcome<Input>;

// src/prompt/field.rs
pub struct Field { /* a TextFieldState and the marker in front of the answer */ }
impl Field {
    pub fn new(label: &str) -> Self;
    pub fn from_question(question: &Question) -> Self;
    pub fn with_text(self, text: &str) -> Self;
    pub fn masked(self) -> Self;
    pub fn text(&self) -> &str;
    pub fn handle_input(&mut self, input: &Input) -> TextFieldOutcome;
    pub fn to_lines(&self, width: u16, theme: Theme) -> Vec<Line<'static>>;
    pub fn cursor_position(&self, width: u16) -> Option<Position>;
}

// src/prompt/mod.rs
pub use avandar_tui_kit::widgets::input::{Question, QuestionChoice};
pub fn ask(question: &Question, theme: Theme) -> Result<String>;
pub fn ask_optional(question: &Question, theme: Theme) -> Result<Option<String>>;
pub fn ask_secret(question: &Question, theme: Theme) -> Result<String>;
pub fn create_choice(value: &str, hint: &str) -> QuestionChoice;

// src/commands/settings.rs
pub fn value_choices(key: &str) -> &'static [&'static str];
```

`prompt::{Cancelled, Home, is_cancelled, is_home, confirm, available}` keep
their signatures. Gone: `prompt::{Choice, Reply, interpret, render,
unanswerable_message, interpret_confirmation}`, `select::{answer, Answer,
QuestionMenu, question_menu}`, and what `text` and `secret` had.

## Files

This slice deletes `src/prompt/text.rs`, `src/prompt/secret.rs`,
`src/prompt/question.rs` and `src/prompt/select/question.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | change | The toolkit's current commit |
| `src/prompt/outcome.rs` | create | How a prompt can end, and the two error markers |
| `src/prompt/field.rs` | create | The line an answer is typed into, and reading it in both places |
| `src/prompt/text.rs`, `src/prompt/secret.rs` | delete | The field does both |
| `src/prompt/question.rs`, `src/prompt/select/question.rs` | delete | The toolkit's `Question` |
| `src/prompt/mod.rs`, `src/prompt/host.rs`, `src/prompt/select/mod.rs`, `src/prompt/select/terminal.rs`, `src/prompt/time.rs`, `src/prompt/pager.rs` | change | Asking, and handing outcomes on |
| `src/prompt/flow/view.rs`, `src/prompt/flow/measurement.rs`, `src/prompt/flow/runner.rs` | change | A form's typed answers, in the same field |
| `src/prompt/dial/terminal.rs`, `src/listing/mod.rs`, `src/summary.rs` | change | The other readers of a hosted key |
| `src/commands/growth_form.rs`, `src/commands/settings.rs`, `src/commands/sleep.rs`, `src/commands/sleep_form.rs`, `src/commands/utility_form/settings.rs`, `src/commands/views.rs`, `src/interactive/options/mod.rs`, `src/interactive/options/value.rs`, `src/interactive/session_menu.rs` | change | Their questions |
| `src/prompt/tests.rs`, `tests/form_controls.rs`, `tests/menu_choices.rs`, `tests/one_hand_forms.rs`, `tests/public_api.rs`, `tests/support/prompt_driver.rs`, `tests/support/interactive_pty.py` | change | Their tests |
| `docs/architecture.md`, `docs/decisions.md` | change | Whose the questions and the field are |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Question model: flag, config, prompt, or a failure naming the flag | `Question` |
| Text input | `TextFieldState`, behind the app's `Field` |
| Secret input | The same field, with a mask |
| Typed cancel and home outcomes | `Outcome`. The markers stay here, for scripts that read exit codes. |

## Rules for this slice

- **What a command says without a terminal does not change**, and neither does
  its exit code. A test runs the program for it.
- **The app's `> ` stays**, after what Enter alone answers. The shell's panel
  shows no cursor, so without it an empty field cannot be seen.
- **The cursor stays at the end.** Left goes back in every form.
- **A paste loses its control characters**, before the toolkit sees it. It would
  turn a line break into a space.
- **A secret shows no default.** What Enter would answer is a secret too.
- **A held letter or Backspace repeats, in a form too.** A held Enter answers
  nothing: it may still be down from the question before.
- A test that reaches a prompt outside a host would open a real terminal. Test
  the question's rows, or run the program with no terminal.

---

### Task 1: How a prompt ends

**Files:**

- Create: `src/prompt/outcome.rs`
- Change: `Cargo.toml`, `Cargo.lock`, `src/prompt/mod.rs`, `src/prompt/host.rs`,
  `src/prompt/text.rs`, `src/prompt/pager.rs`, `src/prompt/select/terminal.rs`,
  `src/prompt/flow/runner.rs`, `src/prompt/dial/terminal.rs`,
  `src/listing/mod.rs`, `src/summary.rs`

- [ ] **Step 1: Verify the toolkit pin chosen before Task 1**

Run:

```sh
grep '^avandar-tui-kit = ' Cargo.toml | grep -F "${TOOLKIT_REV:?check the pin before Task 1}" || exit 1
cargo check --all-targets
```

Expected: no error. `git diff Cargo.lock` moves no package that is not the
toolkit's, and shows nothing when the app is at that commit already.

- [ ] **Step 2: Write the failing tests**

Create `src/prompt/outcome.rs`:

```rust
//! How a prompt can end, and how the command that asked hears of it.
//!
//! The prompts themselves end in an [`Outcome`]. A command is a chain of
//! functions that fail with an error, and leaving a prompt has to stop all of
//! them without looking like a failure. So at the edge of `prompt` an outcome
//! turns into its answer or into one of the two markers here, which `main` and
//! the shell tell apart from a real failure.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outcome_becomes_its_answer_or_the_marker_its_command_stops_with() {
        assert_eq!(Outcome::Answered(7).into_result().expect("an answer"), 7);
        let cancelled = Outcome::<u8>::Cancelled.into_result().expect_err("left");
        assert!(is_cancelled(&cancelled) && !is_home(&cancelled));
        let home = Outcome::<u8>::WentHome.into_result().expect_err("left");
        assert!(is_home(&home) && !is_cancelled(&home));
    }

    #[test]
    fn a_marker_is_recognized_under_what_a_command_was_doing() {
        for outcome in [Outcome::<u8>::Cancelled, Outcome::WentHome] {
            let left = outcome.into_result().expect_err("left");
            let was_home = is_home(&left);
            let wrapped = left.context("logging a feed").context("running the menu");
            assert_eq!(is_home(&wrapped), was_home);
            assert_eq!(is_cancelled(&wrapped), !was_home);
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
mod outcome;
```

In `src/prompt/host.rs`, replace:

```rust
    fn pick_one() -> Result<usize> {
```

with:

```rust
    fn pick_one() -> anyhow::Result<usize> {
```

In `src/prompt/host.rs`, replace:

```rust
    #[test]
    fn a_host_that_goes_away_reads_as_a_cancellation_rather_than_a_hang() {
```

with:

```rust
    #[test]
    fn escape_goes_home_and_a_host_that_has_gone_away_cancels() {
        let _serial = one_at_a_time();
        let channel = install();
        let asking = std::thread::spawn(|| [frame(Vec::new()), frame(Vec::new())]);
        let (_, reply) = channel.requests.recv().expect("a frame");
        reply
            .send(Reply::Input(Input::Key(KeyEvent::from(KeyCode::Esc))))
            .expect("listening");
        let (_, reply) = channel.requests.recv().expect("a second frame");
        drop(reply);
        let ended = asking.join().expect("both end");
        assert!(matches!(ended, [Outcome::WentHome, Outcome::Cancelled]));
        remove();
    }

    #[test]
    fn a_host_that_goes_away_reads_as_a_cancellation_rather_than_a_hang() {
```

- [ ] **Step 3: Run them**

Run: `cargo test --lib prompt::`

Expected: FAIL. It does not compile: `cannot find type 'Outcome' in this scope`.

- [ ] **Step 4: Say how a prompt ended**

In `src/prompt/outcome.rs`, replace:

```rust
//! the shell tell apart from a real failure.
```

with:

```rust
//! the shell tell apart from a real failure.
use anyhow::Result;

/// What became of a prompt.
#[must_use]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome<T> {
    /// An answer.
    Answered(T),
    /// Left without one: back to where the command was started.
    Cancelled,
    /// Escape inside the shell: back to its first menu.
    WentHome,
}

impl<T> Outcome<T> {
    /// The answer, or the marker its command stops with.
    pub fn into_result(self) -> Result<T> {
        match self {
            Self::Answered(answer) => Ok(answer),
            Self::Cancelled => Err(Cancelled.into()),
            Self::WentHome => Err(Home.into()),
        }
    }
}

/// A cancelled question, distinct from an I/O or validation failure.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("cancelled")
    }
}
impl std::error::Error for Cancelled {}

/// Recognizes cancellation even after contextual error wrapping.
#[must_use]
pub fn is_cancelled(error: &anyhow::Error) -> bool {
    error.is::<Cancelled>()
}

/// A hosted Escape, distinct from returning one view or reporting a failure.
#[derive(Debug)]
pub struct Home;

impl std::fmt::Display for Home {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("return to Home")
    }
}
impl std::error::Error for Home {}

/// Recognizes the shell's Home intent through contextual error wrapping.
#[must_use]
pub fn is_home(error: &anyhow::Error) -> bool {
    error.is::<Home>()
}
```

In `src/prompt/mod.rs`, replace:

```rust
pub use question::{Choice, Question, Reply, interpret, render, unanswerable_message};
pub use secret::{Keystroke, MASK, interpret_keystroke};

/// A cancelled question, distinct from an I/O or validation failure.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("cancelled")
    }
}
impl std::error::Error for Cancelled {}

/// Recognizes cancellation even after contextual error wrapping.
#[must_use]
pub fn is_cancelled(error: &anyhow::Error) -> bool {
    error.is::<Cancelled>()
}

/// A hosted Escape, distinct from returning one view or reporting a failure.
#[derive(Debug)]
pub struct Home;
impl std::fmt::Display for Home {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("return to Home")
    }
}
impl std::error::Error for Home {}
/// Recognizes the shell's Home intent through contextual error wrapping.
#[must_use]
pub fn is_home(error: &anyhow::Error) -> bool {
    error.is::<Home>()
}
```

with:

```rust
pub use outcome::{Cancelled, Home, Outcome, is_cancelled, is_home};
pub use question::{Choice, Question, Reply, interpret, render, unanswerable_message};
pub use secret::{Keystroke, MASK, interpret_keystroke};
```

In `src/prompt/host.rs`, replace:

```rust
use anyhow::Result;
use avandar_tui_kit::term::input::KeyOrPaste;
use crossterm::event::KeyEvent;
use ratatui::text::Line;

use super::Cancelled;
```

with:

```rust
use avandar_tui_kit::term::input::KeyOrPaste;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::text::Line;

use super::Outcome;
```

In `src/prompt/host.rs`, replace:

```rust
/// A host that has gone away reads as a cancellation: the screen it was
/// drawing on is not there any more, so neither is the answer.
fn send(request: Request) -> Result<Reply> {
```

with:

```rust
/// `None` is a host that has gone away: the screen it was drawing on is not
/// there any more, so neither is the answer.
fn send(request: Request) -> Option<Reply> {
```

In `src/prompt/host.rs`, replace:

```rust
    match sent {
        Some(Ok(())) => answer.recv().map_err(|_| Cancelled.into()),
        _ => Err(Cancelled.into()),
    }
```

with:

```rust
    sent?.ok()?;
    answer.recv().ok()
```

In `src/prompt/host.rs`, replace:

```rust
pub fn frame(lines: Vec<Line<'static>>) -> Result<Input> {
    match send(Request::Frame(lines))? {
        Reply::Input(Input::Key(key))
            if key.code == crossterm::event::KeyCode::Esc
                && key.kind != crossterm::event::KeyEventKind::Release =>
        {
            Err(super::Home.into())
        }
        Reply::Input(input) => Ok(input),
        Reply::Shown | Reply::Stepped { .. } => Err(Cancelled.into()),
```

with:

```rust
///
/// Escape is the shell's way home from any question, and a host that has gone
/// away cancels it.
pub fn frame(lines: Vec<Line<'static>>) -> Outcome<Input> {
    match send(Request::Frame(lines)) {
        Some(Reply::Input(Input::Key(key)))
            if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release =>
        {
            Outcome::WentHome
        }
        Some(Reply::Input(input)) => Outcome::Answered(input),
        _ => Outcome::Cancelled,
```

In `src/prompt/host.rs`, replace:

```rust
        Ok(Reply::Stepped { interrupted }) => interrupted,
```

with:

```rust
        Some(Reply::Stepped { interrupted }) => interrupted,
```

- [ ] **Step 5: Turn it into an error where a command hears of it**

In `src/prompt/text.rs`, replace:

```rust
        match crate::prompt::host::frame(painted_to_lines(&lines))? {
```

with:

```rust
        match crate::prompt::host::frame(painted_to_lines(&lines)).into_result()? {
```

In `src/prompt/pager.rs`, replace:

```rust
        if let Input::Key(key) = host::frame(pager.lines(host::size(), theme))?
```

with:

```rust
        if let Input::Key(key) = host::frame(pager.lines(host::size(), theme)).into_result()?
```

In `src/prompt/select/terminal.rs`, replace:

```rust
        let Input::Key(key) = host::frame(lines)? else {
```

with:

```rust
        let Input::Key(key) = host::frame(lines).into_result()? else {
```

In `src/prompt/flow/runner.rs`, replace:

```rust
        let input = host::frame(painted_to_lines(&lines))?;
```

with:

```rust
        let input = host::frame(painted_to_lines(&lines)).into_result()?;
```

In `src/prompt/dial/terminal.rs`, replace:

```rust
        let host::Input::Key(key) = host::frame(lines)? else {
```

with:

```rust
        let host::Input::Key(key) = host::frame(lines).into_result()? else {
```

In `src/listing/mod.rs`, replace:

```rust
    host::{self, Input},
    is_home,
```

with:

```rust
    Outcome,
    host::{self, Input},
```

In `src/listing/mod.rs`, replace:

```rust
                Ok(Input::Key(key)) => key,
                Ok(Input::Pasted(text)) => {
```

with:

```rust
                Outcome::Answered(Input::Key(key)) => key,
                Outcome::Answered(Input::Pasted(text)) => {
```

In `src/listing/mod.rs`, replace:

```rust
                Err(error) if is_home(&error) && browser.clear_filter() => continue,
                Err(error) => return Err(error),
```

with:

```rust
                Outcome::WentHome if browser.clear_filter() => continue,
                left => return left.into_result().map(|_| None),
```

In `src/summary.rs`, replace:

```rust
        if let host::Input::Key(key) = host::frame(lines)?
```

with:

```rust
        if let host::Input::Key(key) = host::frame(lines).into_result()?
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib prompt::`

Expected: PASS, 139 tests.

- [ ] **Step 7: Commit**

```sh
git add Cargo.toml Cargo.lock src
git commit -m "refactor: say how a prompt ended with a type"
```

### Task 2: The field

**Files:**

- Create: `src/prompt/field.rs`
- Change: `src/prompt/mod.rs`, `src/prompt/select/mod.rs`,
  `src/prompt/flow/view.rs`, `src/prompt/flow/measurement.rs`,
  `src/commands/growth_form.rs`
- Delete: `src/prompt/text.rs`, `src/prompt/secret.rs`
- Test: `src/prompt/tests.rs`, `tests/form_controls.rs`

- [ ] **Step 1: Write the failing tests**

Create `src/prompt/field.rs`:

```rust
//! A line to type an answer into.
//!
//! The typing, the mask and the part of a long answer that shows are the
//! `avandar-tui-kit` text field's. What is this tool's own is the `> ` in front
//! of the answer, with what Enter alone answers before it, and the two places a
//! field is read: on the lines the terminal is already using, and in the panel
//! of the shell.

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

    fn shown(field: &Field, width: u16) -> Vec<String> {
        let lines = field.to_lines(width, Theme::dark(false));
        lines.iter().map(ToString::to_string).collect()
    }

    fn press(field: &mut Field, code: KeyCode, modifiers: KeyModifiers) -> TextFieldOutcome {
        field.handle_input(&Input::Key(KeyEvent::new(code, modifiers)))
    }

    #[test]
    fn a_question_shows_its_help_and_what_enter_answers() {
        let help = "E.g. '1:23 pm' or '123pm' or '32 min ago' are all valid";
        let question = Question::new("time", "When?", "--at")
            .with_help(help)
            .with_default("now");
        let theme = Theme::dark(true);
        let field = Field::from_question(&question).with_text("1pm");
        let lines = field.to_lines(60, theme);
        let painted: Vec<String> = lines.iter().map(|line| theme.paint_line(line)).collect();
        assert_eq!(
            painted,
            [
                theme.prompt("When?"),
                theme.muted(help),
                format!("{}{}", theme.value("[now] > "), theme.value("1pm")),
            ]
        );
        assert_eq!(field.cursor_position(60), Some(Position::new(11, 2)));
    }

    #[test]
    fn an_empty_field_still_shows_where_to_type() {
        let field = Field::new("Who should I greet?");
        assert_eq!(shown(&field, 40), ["Who should I greet?", "> "]);
        assert_eq!(field.cursor_position(40), Some(Position::new(2, 1)));
    }

    #[test]
    fn a_long_question_wraps_and_the_answer_stays_below_it() {
        let field = Field::new("Anything to note about the night?").with_text("no");
        let lines = shown(&field, 14);
        assert_eq!(lines.last().map(String::as_str), Some("> no"));
        let row = u16::try_from(lines.len() - 1).expect("a row");
        assert_eq!(field.cursor_position(14), Some(Position::new(4, row)));
    }

    #[test]
    fn long_input_keeps_the_insertion_point_visible() {
        let question =
            Question::new("note", "Notes?", "--notes").with_default("a very long default");
        let field = Field::from_question(&question).with_text("beginning of a long note END");
        let line = shown(&field, 19).pop().expect("a line");
        assert!(line.ends_with("END"), "{line}");
        assert!(cell_width(&line) <= 18, "{line}");
        assert_eq!(field.cursor_position(19), Some(Position::new(18, 1)));
    }

    #[test]
    fn a_long_answer_is_cut_between_pictures_and_never_inside_one() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let field = Field::new("Notes?").with_text(&format!("sat with {}", family.repeat(3)));
        assert_eq!(
            shown(&field, 8),
            ["Notes?", "> \u{1F468}\u{1F468}"],
            "two of the three, each as its first person"
        );
    }

    #[test]
    fn a_narrow_field_ends_in_the_last_whole_wide_character() {
        let field = Field::new("Notes?").with_text("ate \u{6885}\u{5E72}\u{7C73}");
        for (width, end) in [(9, "> \u{6885}\u{5E72}\u{7C73}"), (8, "> \u{5E72}\u{7C73}")] {
            let line = shown(&field, width).pop().expect("a line");
            assert_eq!(line, end, "{width} cells");
            let cursor = field.cursor_position(width).expect("a cursor");
            assert_eq!(usize::from(cursor.x), cell_width(&line));
        }
    }

    #[test]
    fn a_held_key_repeats_and_a_held_enter_does_not_answer() {
        let mut field = Field::new("Notes?");
        let mut hold = |code, kind| {
            let key = KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind);
            let outcome = field.handle_input(&Input::Key(key));
            assert_ne!(outcome, TextFieldOutcome::Submitted, "{kind:?}");
            field.text().to_owned()
        };
        let letter = KeyCode::Char('z');
        assert_eq!(hold(letter, KeyEventKind::Press), "z");
        assert_eq!(hold(letter, KeyEventKind::Repeat), "zz");
        assert_eq!(hold(letter, KeyEventKind::Release), "zz");
        assert_eq!(hold(KeyCode::Enter, KeyEventKind::Repeat), "zz");
        assert_eq!(hold(KeyCode::Backspace, KeyEventKind::Repeat), "z");
    }

    #[test]
    fn a_secret_is_stars_and_no_control_key_types_into_it() {
        let question = Question::new("password", "Password?", "--password").with_default("hunter2");
        let mut field = Field::from_question(&question).masked();
        for (code, modifiers) in [
            (KeyCode::Char('h'), KeyModifiers::NONE),
            (KeyCode::Char('a'), KeyModifiers::CONTROL),
            (KeyCode::Char('H'), KeyModifiers::SHIFT),
        ] {
            let _ = press(&mut field, code, modifiers);
        }
        assert_eq!(field.text(), "hH");
        assert_eq!(shown(&field, 40), ["Password?", "> **"]);
        let left = press(&mut field, KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(left, TextFieldOutcome::Cancelled, "and never submitted");
    }

    #[test]
    fn left_is_not_a_key_of_the_field_so_a_form_can_go_back_with_it() {
        let mut field = Field::new("Notes?").with_text("ab");
        let left = press(&mut field, KeyCode::Left, KeyModifiers::NONE);
        assert_eq!(left, TextFieldOutcome::Ignored);
        let _ = press(&mut field, KeyCode::Char('c'), KeyModifiers::NONE);
        assert_eq!(field.text(), "abc");
    }

    /// A dictated phrase arrives as one paste, and must land whole.
    #[test]
    fn a_paste_lands_whole_and_after_whatever_was_already_typed() {
        let mut field = Field::new("When?").with_text("at ");
        let _ = field.handle_input(&Input::Pasted("30 minutes ago".into()));
        assert_eq!(field.text(), "at 30 minutes ago");
    }

    /// A pasted newline would otherwise read as Enter and submit the answer
    /// halfway through, which is how a two-line dictation loses its second
    /// line.
    #[test]
    fn control_characters_in_a_paste_are_left_out_rather_than_obeyed() {
        let mut field = Field::new("When?");
        let _ = field.handle_input(&Input::Pasted("30 minutes\nago\t".into()));
        assert_eq!(field.text(), "30 minutesago");
    }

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
}
```

In `src/prompt/mod.rs`, replace:

```rust
pub mod dial;
```

with:

```rust
pub mod dial;
mod field;
```

In `tests/form_controls.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

In `tests/form_controls.rs`, replace:

```rust
#[test]
fn reopened_secret_is_masked() {
```

with:

```rust
#[test]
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
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib prompt::field`

Expected: FAIL. It does not compile: `cannot find type 'Field' in this scope`.

- [ ] **Step 3: Write the field**

In `src/prompt/field.rs`, replace:

```rust
//! of the shell.
```

with:

```rust
//! of the shell.
use super::{
    Outcome, Question,
    host::{self, Input},
    terminal::TerminalGuard,
};
use crate::theme::{Theme, Tone};
use anyhow::{Context, Result};
use avandar_tui_kit::widgets::{
    input::{LineSettings, TextFieldOutcome, TextFieldState},
    style::{WidthLimit, cell_width, truncate_to_width},
};
use crossterm::{cursor, execute, terminal};
use ratatui::{
    layout::{Position, Rect},
    text::{Line, Span},
};
use std::io::{Write, stderr};

/// A labelled line of text with this tool's marker in front of it.
///
/// Its cursor stays at the end, because Left goes back in every form.
pub struct Field {
    text: TextFieldState,
    marker: String,
}

impl Field {
    /// An empty field below a question.
    #[must_use]
    pub fn new(label: &str) -> Self {
        Self::from_text(TextFieldState::new(label), None)
    }

    /// The field for a question that no row answers.
    #[must_use]
    pub fn from_question(question: &Question<'_>) -> Self {
        let mut text = TextFieldState::new(question.label);
        if let Some(help) = question.help {
            text = text.with_help(help);
        }
        Self::from_text(text, question.default)
    }

    fn from_text(text: TextFieldState, default: Option<&str>) -> Self {
        Self {
            text: text.with_line_settings(LineSettings::default().with_cursor_movable(false)),
            marker: default.map_or_else(|| "> ".into(), |default| format!("[{default}] > ")),
        }
    }

    /// The field with an answer to go on from.
    #[must_use]
    pub fn with_text(mut self, text: &str) -> Self {
        self.text = self.text.with_text(text);
        self
    }

    /// The field with a star for every character typed into it. What Enter
    /// alone answers is a secret too, so it does not show.
    #[must_use]
    pub fn masked(mut self) -> Self {
        self.text = self.text.with_mask('*');
        "> ".clone_into(&mut self.marker);
        self
    }

    /// What has been typed.
    #[must_use]
    pub fn text(&self) -> &str {
        self.text.text()
    }

    /// Reads one key or one paste.
    ///
    /// Control characters are left out of a paste rather than obeyed: a pasted
    /// newline would otherwise read as Enter and submit the answer halfway
    /// through, which is how a dictated phrase loses everything after its first
    /// line.
    pub fn handle_input(&mut self, input: &Input) -> TextFieldOutcome {
        match input {
            Input::Key(key) => self.text.handle_key(key),
            Input::Pasted(text) => {
                let typed: String = text.chars().filter(|glyph| !glyph.is_control()).collect();
                self.text.handle_paste(&typed)
            }
        }
    }

    /// The question, its help, and the answer after the marker.
    #[must_use]
    pub fn to_lines(&self, width: u16, theme: Theme) -> Vec<Line<'static>> {
        let marker = self.shown_marker(width);
        let answer_area = area_after(&marker, width);
        let draw = |area: Rect| {
            let lines = self
                .text
                .to_lines(WidthLimit::Cells(area.width), &theme.shared());
            let row = self.text.cursor_position(area).map(|cursor| cursor.y);
            row.map(|row| (lines, usize::from(row)))
        };
        let (Some((mut lines, row)), Some((mut answer, answer_row))) =
            (draw(area_after("", width)), draw(answer_area))
        else {
            return Vec::new();
        };
        let mut line = answer.swap_remove(answer_row);
        line.spans
            .insert(0, Span::styled(marker, theme.style(Tone::Value)));
        lines[row] = line;
        lines
    }

    /// Where the cursor goes when the lines start at the first cell.
    #[must_use]
    pub fn cursor_position(&self, width: u16) -> Option<Position> {
        let answer_area = area_after(&self.shown_marker(width), width);
        let row = self.text.cursor_position(area_after("", width))?.y;
        let column = self.text.cursor_position(answer_area)?.x;
        Some(Position::new(column, row))
    }

    /// The marker, or as much of it as leaves two thirds of the line to an
    /// answer.
    fn shown_marker(&self, width: u16) -> String {
        let room = usize::from(width).saturating_sub(1);
        let room = if self.text().is_empty() {
            room
        } else {
            room / 3
        };
        truncate_to_width(&self.marker, room).into_owned()
    }
}

/// The cells of a line that `width` cells have after a marker, on as many rows
/// as there could be.
fn area_after(marker: &str, width: u16) -> Rect {
    let used = u16::try_from(cell_width(marker)).unwrap_or(u16::MAX);
    Rect::new(used, 0, width.saturating_sub(used), u16::MAX)
}

/// Reads one answer, in the shell's panel when there is one.
pub(super) fn read(field: Field, theme: Theme) -> Result<Outcome<String>> {
    if host::hosted() {
        return Ok(read_hosted(field, theme));
    }
    let mut guard = TerminalGuard::enter()?;
    let result = read_inline(field, &mut guard, theme);
    let restored = guard.restore();
    eprintln!();
    restored?;
    result
}

fn read_hosted(mut field: Field, theme: Theme) -> Outcome<String> {
    loop {
        let (width, _) = host::size();
        let input = match host::frame(field.to_lines(width, theme)) {
            Outcome::Answered(input) => input,
            Outcome::Cancelled => return Outcome::Cancelled,
            Outcome::WentHome => return Outcome::WentHome,
        };
        match field.handle_input(&input) {
            TextFieldOutcome::Submitted => return Outcome::Answered(field.text.into_text()),
            TextFieldOutcome::Cancelled => return Outcome::Cancelled,
            _ => {}
        }
    }
}

fn read_inline(
    mut field: Field,
    guard: &mut TerminalGuard,
    theme: Theme,
) -> Result<Outcome<String>> {
    let mut output = stderr();
    let mut rows_above = 0;
    loop {
        rows_above = draw(&mut output, &field, rows_above, theme)?;
        let Some(input) = guard.next_input()? else {
            continue;
        };
        match field.handle_input(&input) {
            TextFieldOutcome::Submitted => return Ok(Outcome::Answered(field.text.into_text())),
            TextFieldOutcome::Cancelled => return Ok(Outcome::Cancelled),
            _ => {}
        }
    }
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
}
```

- [ ] **Step 4: Ask with it**

In `src/prompt/mod.rs`, replace:

```rust
mod secret;
pub mod select;
pub mod terminal;
mod text;
```

with:

```rust
pub mod select;
pub mod terminal;
```

In `src/prompt/mod.rs`, replace:

```rust
pub use outcome::{Cancelled, Home, Outcome, is_cancelled, is_home};
pub use question::{Choice, Question, Reply, interpret, render, unanswerable_message};
pub use secret::{Keystroke, MASK, interpret_keystroke};
```

with:

```rust
use field::Field;
pub use outcome::{Cancelled, Home, Outcome, is_cancelled, is_home};
pub use question::{Choice, Question, Reply, interpret, render, unanswerable_message};
```

In `src/prompt/mod.rs`, replace:

```rust
        let answer = text::read(question, theme, false)?;
        match interpret(&answer, &[], question.default) {
```

with:

```rust
        let typed = field::read(Field::from_question(question), theme)?.into_result()?;
        match interpret(&typed, &[], question.default) {
```

In `src/prompt/mod.rs`, replace:

```rust
        let typed = text::read(&asked, theme, false)?;
        return Ok((!typed.trim().is_empty()).then(|| typed.trim().to_owned()));
```

with:

```rust
        return read_or_skip(&asked, theme);
```

In `src/prompt/mod.rs`, replace:

```rust

/// Reads a secret without showing its contents.
```

with:

```rust

/// Reads an answer of which nothing is one.
fn read_or_skip(question: &Question<'_>, theme: Theme) -> Result<Option<String>> {
    let typed = field::read(Field::from_question(question), theme)?.into_result()?;
    let typed = typed.trim();
    Ok((!typed.is_empty()).then(|| typed.to_owned()))
}

/// Reads a secret without showing its contents.
```

In `src/prompt/mod.rs`, replace:

```rust
    let answer = text::read(question, theme, true)?;
```

with:

```rust
    let answer = field::read(Field::from_question(question).masked(), theme)?.into_result()?;
```

In `src/prompt/select/mod.rs`, replace:

```rust
        Answer::Text => {
            let value = super::text::read(question, theme, false)?;
            Ok((!value.trim().is_empty()).then(|| value.trim().to_owned()))
        }
```

with:

```rust
        Answer::Text => super::read_or_skip(question, theme),
```

- [ ] **Step 5: Type into it in a form**

In `src/prompt/flow/view.rs`, replace:

```rust
use avandar_tui_kit::widgets::pick::{SelectOutcome, SelectRow, SelectState};
```

with:

```rust
use avandar_tui_kit::widgets::{
    input::TextFieldOutcome,
    pick::{SelectOutcome, SelectRow, SelectState},
};
```

In `src/prompt/flow/view.rs`, replace:

```rust
use crate::prompt::{Question, host::Input, select, text};
```

with:

```rust
use crate::prompt::{field::Field, host::Input, select};
```

In `src/prompt/flow/view.rs`, replace:

```rust
    Text { typed: String, secret: bool },
```

with:

```rust
    Text(Field),
```

In `src/prompt/flow/view.rs`, replace:

```rust
    pub fn create_measurement(label: impl Into<String>, measurement: MeasurementState) -> Self {
        Self {
            label: label.into(),
```

with:

```rust
    pub const fn create_measurement(measurement: MeasurementState) -> Self {
        Self {
            label: String::new(),
```

In `src/prompt/flow/view.rs`, replace:

```rust
        Self {
            label: label.into(),
            description: None,
            control: Control::Text {
                typed: value.into(),
                secret,
            },
```

with:

```rust
        let label = label.into();
        let field = Field::new(&label).with_text(value);
        Self {
            label,
            description: None,
            control: Control::Text(if secret { field.masked() } else { field }),
```

In `src/prompt/flow/view.rs`, replace:

```rust
            (Control::Listing(listing), Control::Listing(fresh)) => listing.refresh(*fresh),
```

with:

```rust
            (Control::Listing(listing), Control::Listing(fresh)) => listing.refresh(*fresh),
            (Control::Text(field), Control::Text(fresh)) => *field = fresh.with_text(field.text()),
```

In `src/prompt/flow/view.rs`, replace:

```rust
                value.refresh(&fresh_value);
```

with:

```rust
                value.refresh(fresh_value);
```

In `src/prompt/flow/view.rs`, replace:

```rust
        match input {
            Input::Pasted(pasted) => {
                match &mut self.control {
                    Control::Text { typed, .. } => text::paste(typed, &pasted),
                    Control::Measurement(value) => text::paste(&mut value.typed, &pasted),
                    _ => {}
                }
                ControlEvent::Stay
            }
            Input::Key(key) => {
                match &mut self.control {
                    Control::Time(time) => return time.apply(key, now),
                    Control::Volume(volume) => return volume.apply(key),
                    _ => {}
                }
                let is_choice = matches!(self.control, Control::Choice(_));
                if let Some(event) = navigation(key, true, is_choice) {
                    return event;
                }
                self.apply_control(key, size)
            }
```

with:

```rust
        let Input::Key(key) = input else {
            if let Some(field) = self.field_mut() {
                let _ = field.handle_input(&input);
            }
            return ControlEvent::Stay;
        };
        match &mut self.control {
            Control::Time(time) => return time.apply(key, now),
            Control::Volume(volume) => return volume.apply(key),
            _ => {}
        }
        let has_letters = matches!(self.control, Control::Choice(_));
        if let Some(event) = navigation(key, true, has_letters) {
            return event;
        }
        if let Some(field) = self.field_mut() {
            return match field.handle_input(&input) {
                TextFieldOutcome::Submitted => ControlEvent::Accept,
                TextFieldOutcome::Cancelled => ControlEvent::Cancel,
                _ => ControlEvent::Stay,
            };
        }
        self.apply_choice(key, size)
    }

    /// The field that a text or a number is typed into.
    const fn field_mut(&mut self) -> Option<&mut Field> {
        match &mut self.control {
            Control::Text(field) => Some(field),
            Control::Measurement(measurement) => Some(measurement.field_mut()),
            _ => None,
```

In `src/prompt/flow/view.rs`, replace:

```rust
    fn apply_control(&mut self, key: crossterm::event::KeyEvent, size: (u16, u16)) -> ControlEvent {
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
            Control::Text { typed, .. } | Control::Measurement(MeasurementState { typed, .. }) => {
                match text::typing(key, typed) {
                    text::Typing::Done => ControlEvent::Accept,
                    text::Typing::Stay => ControlEvent::Stay,
                    text::Typing::Cancel => ControlEvent::Cancel,
                }
            }
            Control::Time(_) | Control::Volume(_) | Control::Listing(_) => ControlEvent::Stay,
```

with:

```rust
    fn apply_choice(&mut self, key: crossterm::event::KeyEvent, size: (u16, u16)) -> ControlEvent {
        let room = self.control_size(size);
        let Control::Choice(choice) = &mut self.control else {
            return ControlEvent::Stay;
        };
        // What is on the screen now, which is where a page moves from.
        choice.record_size(select::fit_size(choice, room));
        match choice.handle_key(&key) {
            SelectOutcome::Chosen { .. } => ControlEvent::Accept,
            SelectOutcome::Cancelled => ControlEvent::Cancel,
            _ => ControlEvent::Stay,
```

In `src/prompt/flow/view.rs`, replace:

```rust
            Control::Text { typed, .. } => Ok(FormValue::Text(typed.clone())),
```

with:

```rust
            Control::Text(field) => Ok(FormValue::Text(field.text().to_owned())),
```

In `src/prompt/flow/view.rs`, replace:

```rust
            Control::Text { typed, secret } => text::lines(
                &Question::new("value", &self.label, ""),
                typed,
                *secret,
                theme,
            ),
            Control::Measurement(value) => value.render(&self.label, theme),
```

with:

```rust
            Control::Text(field) => painted(field, size.0, theme),
            Control::Measurement(measurement) => painted(measurement.field(), size.0, theme),
```

In `src/prompt/flow/view.rs`, replace:

```rust
        let back = if matches!(self.control, Control::Text { .. } | Control::Measurement(_)) {
```

with:

```rust
        let back = if matches!(self.control, Control::Text(_) | Control::Measurement(_)) {
```

In `src/prompt/flow/view.rs`, replace:

```rust
/// Navigation before the control interprets ordinary input.
```

with:

```rust
/// A field as painted lines, which is what the other controls draw.
fn painted(field: &Field, width: u16, theme: Theme) -> Vec<String> {
    let lines = field.to_lines(width, theme);
    lines.iter().map(|line| theme.paint_line(line)).collect()
}

/// Navigation before the control interprets ordinary input. A held key goes on
/// typing, deleting and moving, but it answers nothing and leaves nothing.
```

In `src/prompt/flow/view.rs`, replace:

```rust
    if key.kind != KeyEventKind::Press {
        return Some(ControlEvent::Stay);
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return matches!(key.code, KeyCode::Char('c' | 'd')).then_some(ControlEvent::Cancel);
    }
    match key.code {
        KeyCode::Esc => Some(ControlEvent::Home),
        KeyCode::Left if back => Some(ControlEvent::Back),
        KeyCode::Char('h' | 'H' | 'a' | 'A') if back && letters => Some(ControlEvent::Back),
        _ => None,
    }
```

with:

```rust
    let is_held = key.kind == KeyEventKind::Repeat;
    let is_deciding = matches!(key.code, KeyCode::Enter | KeyCode::Tab | KeyCode::BackTab);
    if key.kind == KeyEventKind::Release || is_held && is_deciding {
        return Some(ControlEvent::Stay);
    }
    let leaving = match key.code {
        KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            ControlEvent::Cancel
        }
        _ if key.modifiers.contains(KeyModifiers::CONTROL) => return None,
        KeyCode::Esc => ControlEvent::Home,
        KeyCode::Left if back => ControlEvent::Back,
        KeyCode::Char('h' | 'H' | 'a' | 'A') if back && letters => ControlEvent::Back,
        _ => return None,
    };
    Some(if is_held { ControlEvent::Stay } else { leaving })
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
use crate::{
    cli::System,
    prompt::{Question, text},
    theme::Theme,
};
```

with:

```rust
use crate::{cli::System, prompt::field::Field};
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
    pub(super) typed: String,
```

with:

```rust
    label: String,
    field: Field,
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
    pub fn create_measurement(
```

with:

```rust
    pub fn create_measurement(
        label: &str,
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
        Self {
            displayed: typed.clone(),
            typed,
```

with:

```rust
        let ending = if optional {
            " Leave empty to skip."
        } else {
            ""
        };
        let question = format!("{label} In {}.{ending}", dimension.unit(system));
        Self {
            label: label.to_owned(),
            field: Field::new(&question).with_text(&typed),
            displayed: typed,
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
        if self.typed.trim().is_empty() && self.optional {
            return Ok(FormValue::Skipped);
        }
        if self.typed == self.displayed
```

with:

```rust
        let typed = self.field.text();
        if typed.trim().is_empty() && self.optional {
            return Ok(FormValue::Skipped);
        }
        if typed == self.displayed
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
        let number = self
            .typed
            .trim()
            .parse::<f64>()
            .map_err(|_| anyhow::anyhow!("`{}` is not a number", self.typed))?;
```

with:

```rust
        let number = typed
            .trim()
            .parse::<f64>()
            .map_err(|_| anyhow::anyhow!("`{typed}` is not a number"))?;
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
    pub(super) fn refresh(&mut self, fresh: &Self) {
        if self.system == fresh.system {
```

with:

```rust
    pub(super) fn refresh(&mut self, fresh: Self) {
        if self.system == fresh.system {
            self.field = fresh.field.with_text(self.field.text());
```

In `src/prompt/flow/measurement.rs`, replace:

```rust
        *self = Self::create_measurement(canonical, fresh.system, self.dimension, self.optional);
    }
    pub(super) fn render(&self, label: &str, theme: Theme) -> Vec<String> {
        let label = format!(
            "{label} In {}.{}",
            self.dimension.unit(self.system),
            if self.optional {
                " Leave empty to skip."
            } else {
                ""
            }
        );
        text::lines(
            &Question::new("measurement", &label, ""),
            &self.typed,
            false,
            theme,
        )
```

with:

```rust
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
```

In `src/commands/growth_form.rs`, replace:

```rust
                View::create_measurement(
                    label,
                    MeasurementState::create_measurement(value, self.system, dimension, optional),
                )
```

with:

```rust
                View::create_measurement(MeasurementState::create_measurement(
                    label,
                    value,
                    self.system,
                    dimension,
                    optional,
                ))
```

- [ ] **Step 6: Delete the readers it replaces**

The tests that go had the old text buffer and the old mask as their subject.

Delete `src/prompt/text.rs`.

Delete `src/prompt/secret.rs`.

In `src/prompt/tests.rs`, delete:

```rust
use crossterm::event::{KeyCode, KeyModifiers};

```

In `src/prompt/tests.rs`, delete:

```rust
}

#[test]
fn a_typed_character_becomes_one_asterisk_of_the_mask() {
    assert_eq!(
        interpret_keystroke(KeyCode::Char('h'), KeyModifiers::NONE),
        Keystroke::Add('h')
    );
    assert_eq!(
        interpret_keystroke(KeyCode::Char('H'), KeyModifiers::SHIFT),
        Keystroke::Add('H'),
        "shift is how a capital arrives, not a control key"
    );
}

#[test]
fn control_c_abandons_rather_than_submitting_what_was_typed_so_far() {
    assert_eq!(
        interpret_keystroke(KeyCode::Char('c'), KeyModifiers::CONTROL),
        Keystroke::Cancel
    );
    assert_eq!(
        interpret_keystroke(KeyCode::Char('d'), KeyModifiers::CONTROL),
        Keystroke::Cancel
    );
    assert_eq!(
        interpret_keystroke(KeyCode::Esc, KeyModifiers::NONE),
        Keystroke::Cancel
    );
}

#[test]
fn a_control_character_carrying_a_letter_is_not_that_letter() {
    // The trap this guards: `Ctrl-a` must not silently become an `a` in
    // somebody's password.
    assert_eq!(
        interpret_keystroke(KeyCode::Char('a'), KeyModifiers::CONTROL),
        Keystroke::Ignore
    );
}

#[test]
fn backspace_takes_a_character_back() {
    assert_eq!(
        interpret_keystroke(KeyCode::Backspace, KeyModifiers::NONE),
        Keystroke::Remove
    );
    assert_eq!(
        interpret_keystroke(KeyCode::Char('u'), KeyModifiers::CONTROL),
        Keystroke::Remove
    );
}

#[test]
fn enter_finishes_the_answer() {
    assert_eq!(
        interpret_keystroke(KeyCode::Enter, KeyModifiers::NONE),
        Keystroke::Submit
    );
}

#[test]
fn a_key_with_no_meaning_here_is_ignored() {
    for code in [KeyCode::Up, KeyCode::F(1), KeyCode::Tab] {
        assert_eq!(
            interpret_keystroke(code, KeyModifiers::NONE),
            Keystroke::Ignore,
            "{code:?}"
        );
    }
```

- [ ] **Step 7: Run the tests**

Run: `cargo test --lib prompt:: && cargo test --test form_controls --test one_hand_forms`

Expected: PASS, 151 tests.

- [ ] **Step 8: Commit**

```sh
git add src
git commit -m "refactor: read typed answers with the toolkit's text field"
```

### Task 3: The question

**Files:**

- Change: `src/prompt/mod.rs`, `src/prompt/field.rs`, `src/prompt/select/mod.rs`,
  `src/prompt/time.rs`, `src/commands/settings.rs`, `src/commands/sleep.rs`,
  `src/commands/sleep_form.rs`, `src/commands/utility_form/settings.rs`,
  `src/commands/views.rs`, `src/interactive/options/mod.rs`,
  `src/interactive/options/value.rs`, `src/interactive/session_menu.rs`
- Delete: `src/prompt/question.rs`, `src/prompt/select/question.rs`
- Test: `src/prompt/tests.rs`, `tests/menu_choices.rs`,
  `tests/one_hand_forms.rs`, `tests/public_api.rs`,
  `tests/support/prompt_driver.rs`

- [ ] **Step 1: Write the failing tests**

In `src/prompt/tests.rs`, replace:

```rust
const SETTINGS: [Choice<'static>; 2] = [
    Choice {
        value: "greeting",
        hint: "the opening word",
    },
    Choice {
        value: "verbose",
        hint: "more detail",
    },
];

#[test]
fn free_text_is_taken_as_typed_once_trimmed() {
    assert_eq!(
        interpret("  Ada \n", &[], None),
        Reply::Accepted("Ada".to_owned())
    );
```

with:

```rust
fn rows_of(question: &Question) -> Vec<(String, QuestionAnswer)> {
    let rows = menu_rows(question).into_iter();
    rows.map(|row| (row.label, row.value)).collect()
}

fn colour() -> Question {
    Question::new("colour", "What colour?")
        .with_flag("--color <COLOUR>")
        .with_choices(vec![
            create_choice("yellow", "Yellow"),
            create_choice("green", "Green"),
        ])
}

fn is_value(answer: &QuestionAnswer, wanted: &str) -> bool {
    matches!(answer, QuestionAnswer::Value(value) if value == wanted)
}

/// The rows are the answers, and skipping is one of them rather than an empty
/// field nobody can see.
#[test]
fn an_optional_question_with_choices_is_a_menu_that_opens_on_skip() {
    let question = colour().with_skipping(true);
    let rows = rows_of(&question);
    let labels: Vec<&str> = rows.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels, ["Skip", "Yellow (yellow)", "Green (green)"]);
    assert!(matches!(
        rows[question.default_row()].1,
        QuestionAnswer::Skipped
    ));
    assert!(is_value(&rows[2].1, "green"));
```

In `src/prompt/tests.rs`, replace:

```rust
fn an_empty_answer_takes_the_default() {
    assert_eq!(
        interpret("\n", &[], Some("Hello")),
        Reply::Accepted("Hello".to_owned())
    );
```

with:

```rust
fn a_required_question_opens_on_its_default_and_offers_no_way_around_it() {
    let question = colour().with_default("green");
    let rows = rows_of(&question);
    assert_eq!(rows.len(), 2);
    assert!(is_value(&rows[question.default_row()].1, "green"));
}

/// A value from before the choices existed is still there to keep.
#[test]
fn a_default_that_is_no_choice_is_kept_by_its_own_row() {
    let question = colour().with_default("grey");
    let rows = rows_of(&question);
    assert_eq!(rows[0].0, "Keep current value (grey)");
    assert!(is_value(&rows[question.default_row()].1, "grey"));
```

In `src/prompt/tests.rs`, replace:

```rust
fn an_empty_answer_without_a_default_leaves_the_question_standing() {
    assert_eq!(interpret("   \n", &[], None), Reply::Blank);
}

#[test]
fn a_choice_can_be_picked_by_number() {
    assert_eq!(
        interpret("2", &SETTINGS, None),
        Reply::Accepted("verbose".to_owned())
    );
}

#[test]
fn a_choice_can_be_picked_by_name() {
    assert_eq!(
        interpret("greeting", &SETTINGS, None),
        Reply::Accepted("greeting".to_owned())
    );
}

#[test]
fn a_number_outside_the_list_is_not_a_choice() {
    for answer in ["0", "3", "-1"] {
        assert_eq!(
            interpret(answer, &SETTINGS, None),
            Reply::Unknown(answer.to_owned()),
            "{answer} should not pick anything"
        );
    }
}

#[test]
fn something_else_entirely_is_reported_back() {
    assert_eq!(
        interpret("verbos", &SETTINGS, None),
        Reply::Unknown("verbos".to_owned())
    );
}

#[test]
fn the_rendered_question_numbers_every_choice_and_shows_the_default() {
    let question = Question::new("setting to change", "Which setting?", "<KEY>")
        .with_choices(&SETTINGS)
        .with_default("greeting");
    let text = render(&question, Theme::dark(false));
    assert!(text.starts_with("Which setting?\n"), "{text}");
    assert!(text.contains("1) greeting  the opening word"), "{text}");
    assert!(text.contains("2) verbose   more detail"), "{text}");
    assert!(text.ends_with("[greeting] > "), "{text}");
}

#[test]
fn helper_text_is_muted_and_keeps_the_default_on_the_answer_line() {
    let help = "E.g. '1:23 pm' or '123pm' or '32 min ago' are all valid";
    let question = Question::new("time", "When?", "--at <TIME>")
        .with_help(help)
        .with_default("now");
    for color in [false, true] {
        let theme = Theme::dark(color);
        assert_eq!(
            render(&question, theme),
            format!(
                "{}\n{}\n[{}] > ",
                theme.prompt("When?"),
                theme.muted(help),
                theme.value("now")
            )
        );
    }
}

#[test]
fn an_optional_question_says_that_enter_skips_it() {
    let question = Question::new("colour", "What colour?", "--color <COLOUR>").optional();
    let text = render(&question, Theme::dark(false));
    assert!(text.contains("(enter to skip)"), "{text}");
    assert!(text.ends_with("> "), "{text}");
}

#[test]
fn a_question_with_a_default_shows_the_default_rather_than_the_skip_hint() {
    let question = Question::new("colour", "What colour?", "--color <COLOUR>")
        .optional()
        .with_default("yellow");
    let text = render(&question, Theme::dark(false));
    assert!(!text.contains("(enter to skip)"), "{text}");
    assert!(text.ends_with("[yellow] > "), "{text}");
}

#[test]
fn a_free_text_question_renders_a_bare_prompt() {
    let question = Question::new("name to greet", "Who should I greet?", "--name <NAME>");
    let text = render(&question, Theme::dark(false));
    assert_eq!(text, "Who should I greet?\n> ");
}

#[test]
fn a_confirmation_takes_a_yes_or_a_no_and_defaults_otherwise() {
    assert!(interpret_confirmation("y\n", false));
    assert!(interpret_confirmation("YES", false));
    assert!(!interpret_confirmation("n", true));
    assert!(!interpret_confirmation("No\n", true));
    assert!(
        interpret_confirmation("\n", true),
        "an empty answer takes the default"
    );
    assert!(
        !interpret_confirmation("maybe", false),
        "so does anything else"
    );
}

#[test]
fn the_unanswerable_failure_names_the_flag() {
    let question = Question::new("name to greet", "Who should I greet?", "--name <NAME>");
    assert_eq!(
        unanswerable_message(&question),
        "no name to greet: pass --name <NAME> (stdin is not a terminal, so I cannot ask)"
    );
}

#[cfg(test)]
```

with:

```rust
fn an_optional_value_can_be_cleared_or_typed_again() {
    let question = Question::new("note", "Notes?")
        .with_skipping(true)
        .with_default("slept badly");
    let rows = rows_of(&question);
    let labels: Vec<&str> = rows.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Keep current value (slept badly)",
            "Enter text",
            "Clear value"
        ]
    );
    assert!(matches!(rows[1].1, QuestionAnswer::TextWanted));
    assert!(matches!(rows[2].1, QuestionAnswer::Cleared));
}

```

In `src/prompt/tests.rs`, replace:

```rust
    fn notes() -> Question<'static> {
        Question::new("notes", "Anything to note?", "--notes <TEXT>").optional()
```

with:

```rust
    fn notes() -> Question {
        Question::new("notes", "Anything to note?").with_skipping(true)
```

In `src/prompt/tests.rs`, delete:

```rust
    /// The boundary, checked where it is decided rather than through a host:
    /// a question with something to choose between still builds a menu, Skip
    /// row and all. There the rows are the answers and skipping is one of
    /// them, rather than an empty field nobody can see.
    #[test]
    fn a_question_with_choices_still_builds_a_menu_with_a_skip_row() {
        const CHOICES: [crate::prompt::Choice<'static>; 2] = [
            crate::prompt::Choice {
                value: "yellow",
                hint: "Yellow",
            },
            crate::prompt::Choice {
                value: "green",
                hint: "Green",
            },
        ];
        let question = Question::new("colour", "What colour?", "--color <COLOUR>")
            .with_choices(&CHOICES)
            .optional();
        let menu = crate::prompt::select::question_menu(&question);
        let labels: Vec<&str> = menu.rows.iter().map(|row| row.label.as_str()).collect();
        assert!(labels.contains(&"Skip"), "{labels:?}");
        assert!(
            labels.iter().any(|label| label.contains("Yellow")),
            "{labels:?}"
        );
    }

    /// And a question with nothing to choose between is not a menu at all.
    #[test]
    fn a_free_text_question_is_the_only_one_that_skips_the_menu() {
        let menu = crate::prompt::select::question_menu(&notes());
        let labels: Vec<&str> = menu.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Skip", "Enter text"],
            "the menu it would have built, which the shell now never shows"
        );
    }

```

In `tests/menu_choices.rs`, replace:

```rust
#[test]
fn defaults_skip_and_text_are_distinct_answers() {
    use app::prompt::select::{Answer, question_menu};
    use app::prompt::{Choice, Question};
    let choices = [
        Choice {
            value: "yes",
            hint: "Yes",
        },
        Choice {
            value: "no",
            hint: "No",
        },
    ];
    let required = Question::new("answer", "Choose", "--answer").with_choices(&choices);
    let menu = question_menu(&required.with_default("no"));
    assert_eq!(menu.rows[menu.default].value, Answer::Value("no".into()));
    assert!(menu.rows.iter().all(|row| row.value != Answer::Skip));
    let optional = question_menu(&required.optional());
    assert_eq!(optional.rows[optional.default].value, Answer::Skip);
    let unknown = question_menu(&required.with_default("legacy"));
    assert_eq!(
        unknown.rows[unknown.default].value,
        Answer::Value("legacy".into())
    );
    let text = question_menu(&Question::new("note", "Notes?", "--notes").optional());
    let answers = text.rows.iter().map(|row| &row.value);
    assert!(answers.eq([&Answer::Skip, &Answer::Text]));
```

with:

```rust
/// A script that left a value out is told which flag it needs, and gets the
/// exit code of a failure. Nothing waits for an answer nobody can give.
#[test]
fn a_command_without_a_terminal_names_the_flag_instead_of_asking() {
    let folder = std::env::temp_dir().join(format!("h-no-terminal-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let config = folder.join("config.toml");
    let settings = "day_start = \"6:00\"\nday_end = \"19:30\"\nday_mode = \"discrete\"\n";
    std::fs::write(&config, settings).expect("the settings");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_huckleberry-cli"))
        .env_clear()
        .arg("--config")
        .arg(&config)
        .args(["--offline", "not-read.json", "trends"])
        .output()
        .expect("the command ran");
    std::fs::remove_dir_all(&folder).expect("the folder goes");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "error: no metric to chart: pass --metric <METRIC> (stdin is not a terminal, so I cannot \
         ask)\n"
    );
```

In `tests/one_hand_forms.rs`, replace:

```rust
        assert_eq!(
            choices
                .iter()
                .map(|choice| choice.value)
                .collect::<Vec<_>>(),
            expected
        );
```

with:

```rust
        assert_eq!(choices, expected);
```

In `tests/one_hand_forms.rs`, replace:

```rust
    assert_eq!(app::commands::sleep::overlap_choices()[0].value, "cancel");
```

with:

```rust
    assert_eq!(app::commands::sleep::OVERLAP_CHOICES[0].0, "cancel");
```

In `tests/public_api.rs`, replace:

```rust
use app::prompt::{Question, Reply, interpret, unanswerable_message};
use app::render;
use app::theme::{Theme, Tone};
```

with:

```rust
use app::prompt::Question;
use app::render;
use app::theme::{Theme, Tone};
use avandar_tui_kit::widgets::input::QuestionReply;
```

In `tests/public_api.rs`, replace:

```rust
    let question = Question::new("amount", "How much?", "--amount <NUMBER>");
    assert!(unanswerable_message(&question).contains("--amount <NUMBER>"));
    assert_eq!(
        interpret(" 90 \n", question.choices, question.default),
        Reply::Accepted("90".to_owned())
```

with:

```rust
    let question = Question::new("amount", "How much?").with_flag("--amount <NUMBER>");
    assert!(question.no_terminal_message().contains("--amount <NUMBER>"));
    assert_eq!(
        question.read_reply(" 90 \n"),
        QuestionReply::Accepted("90".to_owned())
```

In `tests/support/prompt_driver.rs`, replace:

```rust
use app::prompt::{self, Choice, Question};
```

with:

```rust
use app::prompt::{self, Question};
```

In `tests/support/prompt_driver.rs`, replace:

```rust
    let choices = [
        Choice {
            value: "yes",
            hint: "Yes",
        },
        Choice {
            value: "no",
            hint: "No",
        },
    ];
    let question = Question::new("choice", "Choose answer", "--answer")
        .with_choices(&choices)
```

with:

```rust
    let choices = vec![
        prompt::create_choice("yes", "Yes"),
        prompt::create_choice("no", "No"),
    ];
    let question = Question::new("choice", "Choose answer")
        .with_flag("--answer")
        .with_choices(choices.clone())
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let question = Question::new("note", "Existing note", "--notes")
            .optional()
```

with:

```rust
        let question = Question::new("note", "Existing note")
            .with_flag("--notes")
            .with_skipping(true)
```

In `tests/support/prompt_driver.rs`, replace:

```rust
                &Question::new("answer", "After text", "--answer").with_choices(&choices),
```

with:

```rust
                &Question::new("answer", "After text")
                    .with_flag("--answer")
                    .with_choices(choices.clone()),
```

In `tests/support/prompt_driver.rs`, replace:

```rust
            &Question::new("secret", "Secret input", "--password"),
```

with:

```rust
            &Question::new("secret", "Secret input").with_flag("--password"),
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let result = prompt::ask(&Question::new("text", "Text to cancel", "--text"), theme);
```

with:

```rust
        let result = prompt::ask(
            &Question::new("text", "Text to cancel").with_flag("--text"),
            theme,
        );
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let optional = Question::new("note", "Optional note", "--notes").optional();
```

with:

```rust
        let optional = Question::new("note", "Optional note")
            .with_flag("--notes")
            .with_skipping(true);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
            prompt::ask(&Question::new("time", "Enter time", "--at"), theme)?
```

with:

```rust
            prompt::ask(
                &Question::new("time", "Enter time").with_flag("--at"),
                theme
            )?
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib prompt::`

Expected: FAIL. It does not compile: `cannot find function 'menu_rows' in this
scope` among the errors.

- [ ] **Step 3: Ask the toolkit's question**

In `src/prompt/mod.rs`, replace:

```rust
//! Shared prompts: finite choices are menus, free values use a text editor.
```

with:

```rust
//! Shared prompts: finite choices are menus, free values use a text field.
//!
//! What a question is, which rows and which field it has, and what a program
//! without a terminal says instead, are `avandar_tui_kit::widgets::input`'s.
```

In `src/prompt/mod.rs`, delete:

```rust
mod question;
```

In `src/prompt/mod.rs`, replace:

```rust
use field::Field;
pub use outcome::{Cancelled, Home, Outcome, is_cancelled, is_home};
pub use question::{Choice, Question, Reply, interpret, render, unanswerable_message};
```

with:

```rust
use avandar_tui_kit::widgets::{
    input::{QuestionAnswer, QuestionReply, QuestionWords},
    pick::SelectRow,
};
use field::Field;

pub use avandar_tui_kit::widgets::input::{Question, QuestionChoice};
pub use outcome::{Cancelled, Home, Outcome, is_cancelled, is_home};
```

In `src/prompt/mod.rs`, replace:

```rust
pub fn ask(question: &Question<'_>, theme: Theme) -> Result<String> {
    if !available() {
        bail!(unanswerable_message(question));
    }
    if !question.choices.is_empty() {
        return select::answer(question, theme)?.ok_or_else(|| Cancelled.into());
```

with:

```rust
pub fn ask(question: &Question, theme: Theme) -> Result<String> {
    if !available() {
        bail!(question.no_terminal_message());
    }
    if !question.choices.is_empty() {
        return match choose_answer(question, theme)? {
            QuestionAnswer::Value(value) => Ok(value),
            _ => Err(Cancelled.into()),
        };
```

In `src/prompt/mod.rs`, replace:

```rust
        match interpret(&typed, &[], question.default) {
            Reply::Accepted(value) => return Ok(value),
```

with:

```rust
        match question.read_reply(&typed) {
            QuestionReply::Accepted(value) => return Ok(value),
```

In `src/prompt/mod.rs`, replace:

```rust
        }
    }
}
```

with:

```rust
        }
    }
}

/// The rows of a question that is asked with a menu: its choices, and what a
/// question adds to them.
fn menu_rows(question: &Question) -> Vec<SelectRow<QuestionAnswer>> {
    let kept = question.default.as_deref().unwrap_or_default();
    let words = QuestionWords::default().with_keep(format!("Keep current value ({kept})"));
    let mut rows = question.to_select(&words).rows;
    for row in &mut rows {
        // The kept value is in the words already.
        row.detail = None;
    }
    rows
}

fn choose_answer(question: &Question, theme: Theme) -> Result<QuestionAnswer> {
    let (rows, default) = (menu_rows(question), question.default_row());
    select::choose(&question.label, rows, default, theme)
}
```

In `src/prompt/mod.rs`, replace:

```rust
pub fn ask_optional(question: &Question<'_>, theme: Theme) -> Result<Option<String>> {
    if host::hosted() && question.choices.is_empty() {
        let asked = if question.help.is_some() {
            *question
        } else {
            question.with_help(SKIP_HINT)
        };
```

with:

```rust
pub fn ask_optional(question: &Question, theme: Theme) -> Result<Option<String>> {
    if host::hosted() && question.choices.is_empty() {
        let mut asked = question.clone();
        asked.help.get_or_insert_with(|| SKIP_HINT.to_owned());
```

In `src/prompt/mod.rs`, replace:

```rust
    select::answer(&question.optional(), theme)
```

with:

```rust
    match choose_answer(&question.clone().with_skipping(true), theme)? {
        QuestionAnswer::Value(value) => Ok(Some(value)),
        QuestionAnswer::TextWanted => read_or_skip(question, theme),
        _ => Ok(None),
    }
```

In `src/prompt/mod.rs`, replace:

```rust
fn read_or_skip(question: &Question<'_>, theme: Theme) -> Result<Option<String>> {
```

with:

```rust
fn read_or_skip(question: &Question, theme: Theme) -> Result<Option<String>> {
```

In `src/prompt/mod.rs`, replace:

```rust
pub fn ask_secret(question: &Question<'_>, theme: Theme) -> Result<String> {
    if !available() {
        bail!(unanswerable_message(question));
```

with:

```rust
pub fn ask_secret(question: &Question, theme: Theme) -> Result<String> {
    if !available() {
        bail!(question.no_terminal_message());
```

In `src/prompt/mod.rs`, replace:

```rust

/// A Yes/No menu whose highlighted answer is the existing default.
```

with:

```rust

/// One of a question's answers, with a few words about what picking it does.
#[must_use]
pub fn create_choice(value: &str, hint: &str) -> QuestionChoice {
    QuestionChoice {
        value: value.to_owned(),
        hint: Some(hint.to_owned()),
    }
}

/// A Yes/No menu whose highlighted answer is the existing default.
```

In `src/prompt/mod.rs`, replace:

```rust
    let choices = [
        Choice {
            value: "yes",
            hint: "Yes",
        },
        Choice {
            value: "no",
            hint: "No",
        },
    ];
    let question = Question::new("confirmation", label, "--yes")
        .with_choices(&choices)
```

with:

```rust
    let question = Question::new("confirmation", label)
        .with_flag("--yes")
        .with_choices(vec![create_choice("yes", "Yes"), create_choice("no", "No")])
```

In `src/prompt/mod.rs`, delete:

```rust
/// Interprets legacy line confirmations for noninteractive callers.
#[must_use]
pub fn interpret_confirmation(input: &str, default: bool) -> bool {
    match input.trim().to_lowercase().as_str() {
        "y" | "yes" => true,
        "n" | "no" => false,
        _ => default,
    }
}

```

In `src/prompt/field.rs`, replace:

```rust
    pub fn from_question(question: &Question<'_>) -> Self {
        let mut text = TextFieldState::new(question.label);
        if let Some(help) = question.help {
            text = text.with_help(help);
        }
        Self::from_text(text, question.default)
```

with:

```rust
    pub fn from_question(question: &Question) -> Self {
        let mut text = TextFieldState::new(&question.label);
        if let Some(help) = &question.help {
            text = text.with_help(help);
        }
        Self::from_text(text, question.default.as_deref())
```

In `src/prompt/field.rs`, replace:

```rust
        let question = Question::new("time", "When?", "--at")
```

with:

```rust
        let question = Question::new("time", "When?")
```

In `src/prompt/field.rs`, replace:

```rust
        let question =
            Question::new("note", "Notes?", "--notes").with_default("a very long default");
```

with:

```rust
        let question = Question::new("note", "Notes?").with_default("a very long default");
```

In `src/prompt/field.rs`, replace:

```rust
        let question = Question::new("password", "Password?", "--password").with_default("hunter2");
```

with:

```rust
        let question = Question::new("password", "Password?").with_default("hunter2");
```

In `src/prompt/select/mod.rs`, replace:

```rust
mod question;
mod terminal;
pub use control::{create_select, fit_size, form_keys, question_keys};
pub use question::{Answer, QuestionMenu, question_menu};
pub(crate) use terminal::redraw;
pub use terminal::{HINT, choose, choose_label};

/// Asks a prepared question and interprets its selection.
pub fn answer(
    question: &crate::prompt::Question<'_>,
    theme: crate::theme::Theme,
) -> anyhow::Result<Option<String>> {
    let menu = question_menu(question);
    match choose(question.label, menu.rows, menu.default, theme)? {
        Answer::Value(value) => Ok(Some(value)),
        Answer::Skip => Ok(None),
        Answer::Text => super::read_or_skip(question, theme),
    }
}
```

with:

```rust
mod terminal;
pub use control::{create_select, fit_size, form_keys, question_keys};
pub(crate) use terminal::redraw;
pub use terminal::{HINT, choose, choose_label};
```

- [ ] **Step 4: Delete the app's own**

Delete `src/prompt/question.rs`.

Delete `src/prompt/select/question.rs`.

- [ ] **Step 5: Make every question one of those**

In `src/prompt/time.rs`, replace:

```rust
use super::{Choice, Question};
```

with:

```rust
use super::{Question, create_choice};
```

In `src/prompt/time.rs`, replace:

```rust
const fn create_time_question<'a>(label: &'a str, flag: &'a str) -> Question<'a> {
    Question::new("time", label, flag).with_help(TIME_HELP)
```

with:

```rust
fn create_time_question(label: &str, flag: &str) -> Question {
    Question::new("time", label)
        .with_flag(flag)
        .with_help(TIME_HELP)
```

In `src/prompt/time.rs`, replace:

```rust
    let question = create_time_question(label, flag).with_default(&shown);
```

with:

```rust
    let question = create_time_question(label, flag).with_default(shown.as_str());
```

In `src/prompt/time.rs`, replace:

```rust
    question: &Question<'_>,
```

with:

```rust
    question: &Question,
```

In `src/prompt/time.rs`, replace:

```rust
fn ask_time(context: &Context, question: &Question<'_>, opening: Opening) -> Result<String> {
```

with:

```rust
fn ask_time(context: &Context, question: &Question, opening: Opening) -> Result<String> {
```

In `src/prompt/time.rs`, replace:

```rust
        question.label,
```

with:

```rust
        &question.label,
```

In `src/prompt/time.rs`, replace:

```rust
    let morning_label = morning.label();
    let afternoon_label = afternoon.label();
    let choices = [
        Choice {
            value: "am",
            hint: &morning_label,
        },
        Choice {
            value: "pm",
            hint: &afternoon_label,
        },
    ];
    let question = Question::new(
        "half of the day",
        "Which one?",
        "--start <TIME> with am or pm",
    )
    .with_choices(&choices);
```

with:

```rust
    let question = Question::new("half of the day", "Which one?")
        .with_flag("--start <TIME> with am or pm")
        .with_choices(vec![
            create_choice("am", &morning.label()),
            create_choice("pm", &afternoon.label()),
        ]);
```

In `src/commands/settings.rs`, delete:

```rust
use crate::prompt::Choice;
```

In `src/commands/settings.rs`, replace:

```rust
pub fn value_choices(key: &str) -> Vec<Choice<'static>> {
    let values: &[&str] = match key {
```

with:

```rust
pub fn value_choices(key: &str) -> &'static [&'static str] {
    match key {
```

In `src/commands/settings.rs`, replace:

```rust
    };
    values
        .iter()
        .map(|value| Choice { value, hint: "" })
        .collect()
```

with:

```rust
    }
```

In `src/commands/sleep.rs`, delete:

```rust
use crate::prompt::Choice;
```

In `src/commands/sleep.rs`, replace:

```rust
/// Choices for overlap resolution, beginning with a non-mutating escape.
#[must_use]
pub const fn overlap_choices() -> &'static [Choice<'static>] {
    const CHOICES: [Choice<'static>; 4] = [
        Choice {
            value: "cancel",
            hint: "Cancel without changing either sleep",
        },
        Choice {
            value: "discard-sleep",
            hint: "Throw away the sleep in progress, and keep this entry",
        },
        Choice {
            value: "discard-manual",
            hint: "Keep the sleep in progress, and throw away this entry",
        },
        Choice {
            value: "record-sleep",
            hint: "Finish and record the sleep in progress, and throw away this entry",
        },
    ];
    &CHOICES
}
```

with:

```rust
/// How to settle two sleeps at once, as a flag has it and as a person reads it.
/// The first changes nothing.
pub const OVERLAP_CHOICES: [(&str, &str); 4] = [
    ("cancel", "Cancel without changing either sleep"),
    (
        "discard-sleep",
        "Throw away the sleep in progress, and keep this entry",
    ),
    (
        "discard-manual",
        "Keep the sleep in progress, and throw away this entry",
    ),
    (
        "record-sleep",
        "Finish and record the sleep in progress, and throw away this entry",
    ),
];
```

In `src/commands/sleep_form.rs`, replace:

```rust
                &super::sleep::overlap_choices()
                    .iter()
                    .map(|choice| (choice.value, choice.hint))
                    .collect::<Vec<_>>(),
```

with:

```rust
                &super::sleep::OVERLAP_CHOICES,
```

In `src/commands/utility_form/settings.rs`, replace:

```rust
                    .map(|choice| (choice.value.into(), FormValue::Choice(choice.value.into())))
```

with:

```rust
                    .map(|choice| ((*choice).into(), FormValue::Choice((*choice).into())))
```

In `src/commands/utility_form/settings.rs`, replace:

```rust
                    .position(|choice| choice.value == value)
```

with:

```rust
                    .position(|choice| *choice == value)
```

In `src/commands/views.rs`, replace:

```rust
use crate::prompt::{self, Choice, Question};
```

with:

```rust
use crate::prompt::{self, Question};
```

In `src/commands/views.rs`, replace:

```rust
    let choices: Vec<Choice<'_>> = TrendMetric::ALL
        .iter()
        .map(|metric| Choice {
            value: metric.as_str(),
            hint: metric.title(),
        })
        .collect();
    let question = Question::new("metric to chart", "Which number?", "--metric <METRIC>")
        .with_choices(&choices);
```

with:

```rust
    let choices = TrendMetric::ALL
        .iter()
        .map(|metric| prompt::create_choice(metric.as_str(), metric.title()))
        .collect();
    let question = Question::new("metric to chart", "Which number?")
        .with_flag("--metric <METRIC>")
        .with_choices(choices);
```

In `src/interactive/options/mod.rs`, replace:

```rust
                    .map(|choice| choice.value.into())
```

with:

```rust
                    .map(|choice| (*choice).to_owned())
```

In `src/interactive/options/value.rs`, replace:

```rust
    let question = Question::new("option value", "Value?", "the corresponding command flag");
```

with:

```rust
    let question =
        Question::new("option value", "Value?").with_flag("the corresponding command flag");
```

In `src/interactive/options/value.rs`, replace:

```rust
                    &Question::new("value", "Value?", "--value"),
```

with:

```rust
                    &Question::new("value", "Value?").with_flag("--value"),
```

In `src/interactive/session_menu.rs`, replace:

```rust
                    &Question::new("path", "Path?", "--config or --offline"),
```

with:

```rust
                    &Question::new("path", "Path?").with_flag("--config or --offline"),
```

In `src/interactive/session_menu.rs`, replace:

```rust
                &Question::new("child", "Child ID?", "--child <CID>"),
```

with:

```rust
                &Question::new("child", "Child ID?").with_flag("--child <CID>"),
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib prompt:: && cargo test --test menu_choices --test one_hand_forms --test public_api`

Expected: PASS, 175 tests.

- [ ] **Step 7: Commit**

```sh
git add src tests
git commit -m "refactor: ask with the toolkit's question"
```

### Task 4: Finish

**Files:**

- Change: `tests/support/interactive_pty.py`, `docs/architecture.md`,
  `docs/decisions.md`

- [ ] **Step 1: Let the journeys wait for every answer**

A terminal library that finds a key and a new window size in the same moment
reports one of the two, and keeps the other to itself until something else is
typed. The journeys ask for a complete frame with a new size. On a slow machine
they asked again before the first answer was there, and that second size could
meet the next key. A frame can also answer a size before the program has taken the
signal that came with it.

So a journey types only after one more frame than the one it waited for, or when a
program that draws only when something happens has been silent for a while. It also
reads until the program has ended, and after the last setup question it waits for
the question of the view, not for a word that is always on the screen.

In `tests/support/interactive_pty.py`, replace:

```python

class Terminal:
```

with:

```python

# What every frame ends with: the cursor is hidden or shown.
FRAME_END = re.compile(rb"\x1b\[\?25[hl]")

# Longer than the shell ever goes without drawing, which is a second.
SILENCE = 1.5


class Terminal:
```

In `tests/support/interactive_pty.py`, replace:

```python
        self.transcript = b""
```

with:

```python
        self.transcript = b""
        self.is_listening = False
```

In `tests/support/interactive_pty.py`, replace:

```python
    def receive(self):
        """Takes what the program has written. A program whose output nobody takes stops."""
        readable, _, _ = select.select([self.master], [], [], 0.1)
```

with:

```python
    def receive(self, wait=0.1):
        """Takes what the program has written, if anything. A program whose output nobody takes stops."""
        readable, _, _ = select.select([self.master], [], [], wait)
```

In `tests/support/interactive_pty.py`, replace:

```python
            self.transcript += chunk

```

with:

```python
            self.transcript += chunk
            self.written_at = time.monotonic()
        return bool(readable)

```

In `tests/support/interactive_pty.py`, replace:

```python

    def finish(self):
        assert self.process.wait(timeout=10) == 0
```

with:

```python
        # What comes from here on was written after the signal was sent.
        while self.receive(wait=0):
            pass
        self.signaled_at = len(self.buffer)

    def has_gone_on(self, is_there):
        """Whether the program drew once more after the frame that made `is_there` true, and after the signal.

        Between two frames it takes the signal and the keys that are waiting. A list
        on its own draws only when something happens, so a program that stays silent
        has done both as well.
        """
        if time.monotonic() - self.written_at > SILENCE:
            return True
        frames = FRAME_END.split(self.buffer.rpartition(b"\x1b[2J")[2])
        shown_in = next(index for index in range(len(frames)) if is_there(b"".join(frames[:index + 1])))
        num_since_signal = len(FRAME_END.findall(self.buffer[self.signaled_at:]))
        return len(frames) - 1 >= shown_in + 2 and num_since_signal >= 2

    def finish(self):
        deadline = time.monotonic() + 15
        while self.process.poll() is None:
            assert time.monotonic() < deadline, f"the program does not end: {self.process.args}"
            self.receive()
        assert self.process.returncode == 0
```

In `tests/support/interactive_pty.py`, replace:

```python

def ui(terminal, text, keys=None):
```

with:

```python

def to_text(output):
    return re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", output).decode("utf-8", errors="replace")


def ui(terminal, text, keys=None):
```

In `tests/support/interactive_pty.py`, replace:

```python
    key, only when the program has answered the last resize.
    """
```

with:

```python
    key, only when the program has answered every resize and drawn once more.
    """
    def is_there(output):
        return "".join(text.split()) in "".join(to_text(output).split())

```

In `tests/support/interactive_pty.py`, replace:

```python
        plain = re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", latest).decode("utf-8", errors="replace")
        if is_answered and time.monotonic() >= earliest and re.sub(r"\s+", "", text) in re.sub(r"\s+", "", plain):
            return
        if time.monotonic() > deadline:
            raise AssertionError(f"UI timeout for {text!r}: {plain[-4000:]}")
        # Without an answer the program had not started to listen.
        if time.monotonic() - refreshed > (0.3 if is_answered else 3):
```

with:

```python
        terminal.is_listening |= bool(is_answered)
        is_shown = is_answered and time.monotonic() >= earliest and is_there(latest)
        if is_shown and terminal.has_gone_on(is_there):
            return
        if time.monotonic() > deadline:
            raise AssertionError(f"UI timeout for {text!r}: {to_text(latest)[-4000:]}")
        # A program that has not started to listen never sees a resize, so that one
        # is repeated. A program that listens answers late, but it answers.
        can_repeat = not is_shown and (is_answered or not terminal.is_listening)
        if can_repeat and time.monotonic() - refreshed > (0.3 if is_answered else 3):
```

In `tests/support/interactive_pty.py`, replace:

```python
            ui(terminal, "Summary", "\r")
```

with:

```python
            ui(terminal, "Which number?", "\r")
```

Run: `python3 tests/support/interactive_pty.py --scenario all`

Expected: PASS, `PTY checks passed`.

- [ ] **Step 2: Commit**

```sh
git add tests
git commit -m "test: let the journeys wait for every answer"
```

- [ ] **Step 3: Docs**

In `docs/architecture.md`, replace:

```markdown
├── prompt/mod.rs        asking for a value that was left out
```

with:

```markdown
├── prompt/mod.rs        asking for a value that was left out
├── prompt/field.rs  the line an answer is typed into
├── prompt/outcome.rs  how a prompt can end
```

In `docs/architecture.md`, replace:

```markdown
(`prompt/select`), the text fields (`prompt/text`) and the browsable listings
```

with:

```markdown
(`prompt/select`), the text fields (`prompt/field`) and the browsable listings
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. The field an answer is typed into. Pinned to one commit. |
```

In `docs/architecture.md`, replace:

```markdown
Prompt input now uses a scoped raw-mode guard for text and selection. Typed
cancellation travels through anyhow without string matching. Text, questions,
password key interpretation, and menu selection live in separate prompt files.
```

with:

```markdown
Prompt input uses a scoped raw-mode guard for text and selection. A question,
the rows its choices make, what a typed line answers and the sentence for a
command without a terminal are `Question` of `avandar-tui-kit`. The typing, the
stars of a secret and the part of a long answer that shows are its text field,
which `prompt/field.rs` gives this tool's `> ` and two places to be read in: the
lines of a terminal, and the panel of the shell.

A prompt ends with an `Outcome`: answered, cancelled, or gone home. At the edge
of `prompt` the last two become the errors `Cancelled` and `Home`, which commands
pass on through anyhow and `main.rs` turns into an exit code. Nothing compares
their text.
```

In `docs/decisions.md`, replace:

```markdown
the row.
```

with:

```markdown
the row.

## Questions and typed answers come from a shared toolkit

**Decision.** `Question` and the text field of `avandar-tui-kit` replace this
tool's own. The `> ` in front of an answer, with what Enter alone answers before
it, stays here. So does the rule that a paste loses its control characters. A
prompt ends with an `Outcome`, and only the edge of `prompt` turns "cancelled"
and "gone home" into errors.

**Why.** The tool had one reader for the terminal, one for the shell, one for a
secret and one inside forms, and each knew a slightly different set of keys. The
field has to draw its `> ` because the panel of the shell shows no cursor: without
it, an empty field cannot be seen.

**Consequences.** Every field edits the same way: Backspace removes a whole
picture, Ctrl+W a word, Ctrl+U everything, and a held key repeats. A question
that is wider than the terminal wraps. A long answer shows its end
in the shell too. The cursor of a field does not move, because Left goes back.
What a command without a terminal says, and its exit code, did not change.

**Revisit when.** An answer is long enough that somebody wants to correct its
beginning.
```

- [ ] **Step 4: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
cargo +1.88.0 check --locked --all-targets
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "unanswerable_message|question_menu|interpret_confirmation|prompt::(text|secret)" src docs tests
```

Expected: everything passes, with 1,506 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 5: Commit and push**

```sh
git add docs
git commit -m "docs: say whose the questions and the text field are"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 4 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
