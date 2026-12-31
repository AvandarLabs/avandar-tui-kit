# `m12-dif-confirm` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** The question dif asks at launch is the toolkit's confirmation with
dif's three answers, and nothing the toolkit replaced is left in dif.

**Architecture:** `start_review/mod.rs` makes a `ConfirmState` whose answers are
what to say to the LLM, or nothing. `start_review/control.rs` gives it the keys
and does what the answer says. `overlays.rs` places and frames it like the other
two windows. The last task also goes through the adoption tables and dif's inventory
page, file by file.

**Tech Stack:** Rust edition 2024, `avandar-tui-kit` with the features dif has.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M12](../specs/roadmap.md#m12-widgets-input),
[the adoption](../specs/avandar-tui-widgets.md#dif),
[confirm and choice](../specs/avandar-tui-widgets.md#confirm-and-choice),
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose),
[acceptance](../specs/roadmap.md#integrated-acceptance-criteria) and
[dif's inventory](../inventory/dif.md).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-confirm`. While the pull
request of `m10-dif-layout` is open, start from its branch instead, and rebase
when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m12-fields` | `git clone --quiet https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && grep -rn 'pub struct ConfirmState' "$TOOLKIT/crates/avandar-tui-widgets/src/input"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | One line |
| `m10-dif-layout` | `ls apps/difit-wrapper/src/tui/panes.rs && grep -n 'fn draw_status' apps/difit-wrapper/src/tui/draw.rs` | One line each |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 634 tests |

Tests that run a program in a pane start `$SHELL -ic` and wait up to 10 seconds.
A slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
the tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures | Read `$TOOLKIT/crates/avandar-tui-widgets/src/input/confirm.rs` and `style/wrap.rs` | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| The dif files have the shape `m10-dif-layout` left | Every edit below finds its text once | Apply the edit by its meaning |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::input
impl<A> ConfirmButton<A> {
    pub fn new(label: impl Into<String>, answer: A) -> Self;
    pub fn with_key(self, key: char) -> Self; // in either case
}
#[non_exhaustive]
pub enum ConfirmOutcome<A> { Ignored, Consumed, Answered(A), Cancelled }
impl<A: Clone> ConfirmState<A> {
    pub fn new(question: impl Into<String>, first_button: ConfirmButton<A>) -> Self;
    pub fn with_button(self, button: ConfirmButton<A>) -> Self;
    pub fn with_body(self, body: Vec<Line<'static>>) -> Self;
    pub fn handle_key(&mut self, key: &KeyEvent) -> ConfirmOutcome<A>;
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
// avandar_tui_kit::widgets::layout and ::style::wrap
pub fn inset_rect(area: Rect, horizontal: u16, vertical: u16) -> Rect;
pub fn wrap_line(line: &Line<'_>, width: u16) -> Vec<Line<'static>>;
```

### Produces

```rust
// src/tui/start_review/mod.rs
pub type StartReviewQuestion = ConfirmState<Option<Prompt>>;
pub fn create_start_review(target: &PromptTarget, comparison_label: &str) -> StartReviewQuestion;
// src/tui/start_review/control.rs
impl App {
    pub const fn start_review_open(&self) -> bool;
    pub fn answer_start_review(&mut self, key: &KeyEvent);
}
// src/tui/overlays.rs
pub fn draw_start_review(f: &mut Frame, question: &mut StartReviewQuestion, theme: &Theme);
```

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | The toolkit's commit |
| `src/tui/start_review/mod.rs` | Change, all of it | The question's words and its three buttons |
| `src/tui/start_review/control.rs` | Change, all of it | What dif does with the answer |
| `src/tui/start_review/modal.rs`, `start_review/keys.rs`, `start_review/draw.rs` | Delete | The toolkit keeps the focus, reads the keys and draws |
| `src/tui/overlays.rs` | Change | Where the question is, its frame, and what its keys do |
| `src/tui/draw.rs`, `src/tui/keys.rs`, `src/tui/app/mod.rs`, `src/tui/startup/mod.rs` | Change | The new names |
| `src/tui/app/start_review_tests.rs` | Create | The question by key and screen |
| `src/tui/app/command_tests.rs` | Change | Its person can say what a cell looks like |
| `src/tui/app/color_tests.rs`, `app/pane_tests.rs`, `app/typing_tests.rs` | Change | The new names |
| `docs/architecture.md`, `docs/keybindings.md`, `docs/testing.md` | Change | The question and its keys |

What becomes of the tests that go: the keys, the order of the answers and what
each one sends are tested on a whole screen now. How a button looks is a test of
the toolkit.

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- The three answers keep their words, their order and their keys: `p`, `c` and
  `n` in either case, `Enter` for the focused one, and `Esc` or `Ctrl+C` for
  none. Prepare has the focus first. The arrows, `Tab`, `Shift+Tab`, `h` and `l`
  move it and go around at the ends.
- The question takes every key while it is open. None reaches the LLM pane, and
  nothing starts a review but an answer. A capital `H` or `L`, an answer's letter
  with `Alt` and the repeat of a key that is held are no answers.
- As the screen gets smaller, the text gives way first, then the buttons without
  the focus, then the keys below them. The window ends right below what it holds.
- A click does nothing, as before.
- What the slices before this one replaced is looked for in the last task, not
  cleaned up. Something that is left is taken out in a change of its own.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: The question at launch

**Files:** `Cargo.toml`, `Cargo.lock`, `src/tui/app/start_review_tests.rs`,
`src/tui/app/command_tests.rs`, `src/tui/app/mod.rs`,
`src/tui/start_review/mod.rs`, `src/tui/start_review/control.rs`,
`src/tui/start_review/modal.rs`, `src/tui/start_review/keys.rs`,
`src/tui/start_review/draw.rs`, `src/tui/overlays.rs`, `src/tui/draw.rs`,
`src/tui/keys.rs`, `src/tui/startup/mod.rs`, `src/tui/app/color_tests.rs`,
`src/tui/app/pane_tests.rs`, `src/tui/app/typing_tests.rs`

- [ ] **Step 1: Write the tests of what a person reads and answers**

Create `apps/difit-wrapper/src/tui/app/start_review_tests.rs`:

```rust
//! The question dif asks at launch, as a person reads and answers it.

use std::time::Instant;

use avandar_tui_kit::widgets::style::theme::{Palette, Role, Theme};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::style::Modifier;

use super::command_tests::Person;
use crate::tui::event_loop::dispatch_input;
use crate::tui::start_review::StartReviewModal;

/// dif with its question open, on a screen of `width` by `height` cells.
fn asked_at(width: u16, height: u16) -> Person {
    let mut person = Person::at(width, height);
    let question = StartReviewModal::new(&person.app.prompts, "@ develop".into());
    person.app.start_review = Some(question);
    person
}

/// A key as a terminal reports it while it is held down.
fn hold(person: &mut Person, code: KeyCode) {
    let key = KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Repeat);
    let key = Event::Key(key);
    dispatch_input(&mut person.app, &key, Instant::now(), &mut |_| {
        panic!("no key here copies")
    });
}

/// Whether the question is still open, and what the LLM is told next.
fn state(person: &Person) -> (bool, Option<String>) {
    let next_prompt = person.app.waiting_prompts.front();
    let is_open = person.app.start_review.is_some();
    (is_open, next_prompt.map(ToString::to_string))
}

#[test]
fn the_question_names_the_comparison_and_marks_the_button_of_enter() {
    let mut person = asked_at(100, 24);
    for row in [
        "No diff review found",
        "No prepared diff guide exists for @ develop.",
        "[Prepare] Critique Not now",
        "p prepare · c critique · n not now · ←/→ move · enter choose",
    ] {
        assert!(person.shows(row), "{row}\n{:#?}", person.screen());
    }

    person.app.theme = Theme::from_palette(Palette::NoColor);
    assert!(person.shows("[Prepare] Critique Not now"));
}

#[test]
fn the_question_and_the_focused_button_have_colors_of_their_own() {
    let mut person = asked_at(100, 24);
    for palette in [Palette::Dark, Palette::Light] {
        person.app.theme = Theme::from_palette(palette);
        let prompt = person.app.theme.style(Role::Prompt).fg;
        assert_eq!(Some(person.cell_of("No prepared").fg), prompt);
        for (button, is_focused) in [("[Prepare]", true), ("Not now", false)] {
            let modifiers = person.cell_of(button).modifier;
            assert_eq!(modifiers.contains(Modifier::REVERSED), is_focused);
        }
    }
}

#[test]
fn the_window_ends_below_its_keys() {
    let mut person = asked_at(100, 24);
    let keys = person.find("p prepare").unwrap();
    let below_the_keys = person.find("╰").unwrap();
    assert_eq!(below_the_keys.y, keys.y + 2, "{:#?}", person.screen());
}

#[test]
fn each_answer_has_its_keys() {
    let prepare = Some("/review-prep .");
    let critique = Some("/review-critique .");
    for (code, modifiers, prompt) in [
        (KeyCode::Char('p'), KeyModifiers::NONE, prepare),
        (KeyCode::Char('P'), KeyModifiers::SHIFT, prepare),
        (KeyCode::Enter, KeyModifiers::NONE, prepare),
        (KeyCode::Char('c'), KeyModifiers::NONE, critique),
        (KeyCode::Char('C'), KeyModifiers::SHIFT, critique),
        (KeyCode::Char('n'), KeyModifiers::NONE, None),
        (KeyCode::Char('N'), KeyModifiers::SHIFT, None),
        (KeyCode::Esc, KeyModifiers::NONE, None),
        (KeyCode::Char('c'), KeyModifiers::CONTROL, None),
    ] {
        let mut person = asked_at(80, 24);
        person.press(code, modifiers);
        let expected = (false, prompt.map(str::to_owned));
        assert_eq!(state(&person), expected, "{code:?} {modifiers:?}");
    }
}

#[test]
fn the_arrows_follow_the_buttons_on_the_screen_and_go_around() {
    use KeyCode::{BackTab, Char, Left, Right, Tab};
    let critique = Some("/review-critique .");
    for (codes, prompt) in [
        (vec![Right], critique),
        (vec![Tab], critique),
        (vec![Char('l')], critique),
        (vec![Right, Right], None),
        (vec![Right, Right, Right], Some("/review-prep .")),
        (vec![Left], None),
        (vec![BackTab, BackTab], critique),
        (vec![Char('h'), Left], critique),
    ] {
        let mut person = asked_at(80, 24);
        for code in &codes {
            person.press(*code, KeyModifiers::NONE);
        }
        person.press(KeyCode::Enter, KeyModifiers::NONE);
        let expected = (false, prompt.map(str::to_owned));
        assert_eq!(state(&person), expected, "{codes:?}");
    }
}

#[test]
fn capital_letters_do_not_move_between_the_buttons() {
    for (character, modifiers) in [
        ('H', KeyModifiers::SHIFT),
        ('L', KeyModifiers::SHIFT),
        ('H', KeyModifiers::NONE),
        ('L', KeyModifiers::NONE),
    ] {
        let mut person = asked_at(80, 24);
        person.press(KeyCode::Tab, KeyModifiers::NONE);
        person.press(KeyCode::Char(character), modifiers);
        person.press(KeyCode::Enter, KeyModifiers::NONE);
        let expected = (false, Some("/review-critique .".to_owned()));
        assert_eq!(state(&person), expected, "{character} {modifiers:?}");
    }
}

#[test]
fn any_other_key_does_nothing_and_does_not_reach_the_llm() {
    let mut person = asked_at(80, 24);
    for (character, modifiers) in [
        ('y', KeyModifiers::NONE),
        ('q', KeyModifiers::NONE),
        ('r', KeyModifiers::CONTROL),
        ('h', KeyModifiers::ALT),
        ('p', KeyModifiers::ALT),
        ('c', KeyModifiers::ALT),
        ('n', KeyModifiers::ALT),
        ('P', KeyModifiers::ALT | KeyModifiers::SHIFT),
    ] {
        person.press(KeyCode::Char(character), modifiers);
        assert_eq!(state(&person), (true, None), "{character} {modifiers:?}");
    }
    person.press(KeyCode::Backspace, KeyModifiers::NONE);
    assert_eq!(state(&person), (true, None));
    assert!(person.app.llm_pane().recent_writes().is_empty());
}

#[test]
fn a_held_key_moves_and_gives_no_answer() {
    use KeyCode::{Char, Enter, Esc, Tab};
    let mut person = asked_at(80, 24);
    for code in [Enter, Char('p'), Char('c'), Char('n'), Esc] {
        hold(&mut person, code);
        assert_eq!(state(&person), (true, None), "{code:?}");
    }
    hold(&mut person, Tab);
    hold(&mut person, Enter);
    assert!(person.shows("[Critique]"), "{:#?}", person.screen());
    assert_eq!(state(&person), (true, None));
    assert!(person.app.llm_pane().recent_writes().is_empty());
}

#[test]
fn a_click_on_an_answer_does_nothing() {
    let mut person = asked_at(80, 24);
    let before = person.screen();
    person.click("Not now");
    assert_eq!(state(&person), (true, None));
    assert_eq!(person.screen(), before);
}

#[test]
fn the_focused_button_stays_in_view_as_the_screen_gets_smaller() {
    for (width, height) in [
        (80, 24),
        (80, 8),
        (80, 5),
        (40, 12),
        (24, 14),
        (24, 9),
        (24, 5),
    ] {
        let mut person = asked_at(width, height);
        for button in ["[Prepare]", "[Critique]", "[Not now]", "[Prepare]"] {
            let screen = person.screen();
            assert!(
                person.shows(button),
                "{width}x{height} {button}\n{screen:#?}"
            );
            person.press(KeyCode::Tab, KeyModifiers::NONE);
        }
    }
}
```

In `apps/difit-wrapper/src/tui/app/command_tests.rs`, replace:

```rust
    fn cell_of(&mut self, text: &str) -> &Cell {
```

with:

```rust
    pub(super) fn cell_of(&mut self, text: &str) -> &Cell {
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
mod layout_tests;
```

with:

```rust
mod layout_tests;
#[cfg(test)]
mod start_review_tests;
```

- [ ] **Step 2: Run the tests**

Run:

```sh
cargo test --lib start_review_tests
```

Expected: FAIL. Seven of ten fail at an assertion: no button is in brackets, the
question has no color of its own, a small screen has no buttons, the window has a
row too many, and a capital `H`, a letter with `Alt` and a held key count. The three about the answers, the arrows
and a click pass. They must go on passing.

- [ ] **Step 3: Pin the toolkit to the newest commit of its `main`**

Run:

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo update -p avandar-tui-kit
git diff Cargo.toml Cargo.lock
```

Expected: a new commit in the toolkit's line of `Cargo.toml`, and the same one
beside every toolkit crate in the lockfile. No other package changes its version.

- [ ] **Step 4: Make the question**

An answer holds what to say to the LLM, so nothing chosen later can change it.

Replace all of `apps/difit-wrapper/src/tui/start_review/mod.rs` with:

```rust
//! The question dif asks at launch when the comparison has no prepared review:
//! prepare one, critique the diff, or neither.
//!
//! The toolkit's confirmation holds the buttons and reads the keys. [`control`]
//! does what the answer says.

use avandar_tui_kit::widgets::input::{ConfirmButton, ConfirmState};
use ratatui::text::Line;

use crate::inject::prompt::{Prompt, PromptTarget};

mod control;

/// The open question. An answer is what to say to the LLM, or nothing.
pub type StartReviewQuestion = ConfirmState<Option<Prompt>>;

/// What the buttons do.
const EXPLANATION: &str = "Prepare writes the guide, summary, and test plan. Critique reviews the diff and leaves findings.";

/// Ask about `target`, which a person reads as `comparison_label`, such as
/// `@ develop`. Enter prepares the review.
#[must_use]
pub fn create_start_review(target: &PromptTarget, comparison_label: &str) -> StartReviewQuestion {
    let prepare = ConfirmButton::new("Prepare", Some(target.prepare())).with_key('p');
    let critique = ConfirmButton::new("Critique", Some(target.critique())).with_key('c');
    let not_now = ConfirmButton::new("Not now", None).with_key('n');
    let question = format!("No prepared diff guide exists for {comparison_label}.");
    ConfirmState::new(question, prepare)
        .with_button(critique)
        .with_button(not_now)
        .with_body(vec![
            Line::default(),
            Line::from(EXPLANATION),
            Line::default(),
        ])
}
```

- [ ] **Step 5: Do what the answer says**

Replace all of `apps/difit-wrapper/src/tui/start_review/control.rs` with:

```rust
//! What [`App`] does with the answer to the question at launch.

use avandar_tui_kit::widgets::input::ConfirmOutcome;
use avandar_tui_kit::widgets::style::theme::Role;
use crossterm::event::KeyEvent;

use crate::inject::prompt::Prompt;
use crate::tui::app::App;
use crate::tui::app::log::write_log;

impl App {
    /// Whether the question at launch is open.
    #[must_use]
    pub const fn start_review_open(&self) -> bool {
        self.start_review.is_some()
    }

    /// Give a key to the open question. It takes every one, so that a stray key
    /// neither reaches the LLM pane nor reads as an answer.
    pub fn answer_start_review(&mut self, key: &KeyEvent) {
        let Some(question) = self.start_review.as_mut() else {
            return;
        };
        let prompt = match question.handle_key(key) {
            ConfirmOutcome::Answered(prompt) => prompt,
            ConfirmOutcome::Cancelled => None,
            _ => return,
        };
        self.start_review = None;
        if let Some(prompt) = prompt {
            self.start_review_with(prompt);
        }
    }

    /// Say `prompt` to the LLM, or say in the log that there is none.
    fn start_review_with(&mut self, prompt: Prompt) {
        if !self.llm_alive() {
            self.log(
                Role::Error,
                "[dif] No LLM pane is running, so the review could not be \
                 started. Restart dif to get one.",
            );
            return;
        }
        let starting = "[dif] Starting a diff review...";
        let theme = self.theme;
        write_log(self.llm_pane_mut(), &theme, Role::Info, starting);
        self.type_prompt(prompt);
    }
}
```

- [ ] **Step 6: Place and frame it, and delete dif's own**

In `apps/difit-wrapper/src/tui/overlays.rs`, replace:

```rust
//! The two windows a person opens over the panes: the command palette and the
//! keyboard shortcuts. The toolkit lists what is in them, and this module
```

with:

```rust
//! The windows over the panes: the command palette, the keyboard shortcuts and
//! the question at launch. The toolkit draws what is in them, and this module
```

In `apps/difit-wrapper/src/tui/overlays.rs`, replace:

```rust
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};
```

with:

```rust
use avandar_tui_kit::widgets::style::wrap::wrap_line;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect, Size};
use ratatui::text::{Line, Span, Text};
```

In `apps/difit-wrapper/src/tui/overlays.rs`, replace:

```rust
use super::commands::Command;
```

with:

```rust
use super::commands::Command;
use super::start_review::StartReviewQuestion;
```

In `apps/difit-wrapper/src/tui/overlays.rs`, replace:

```rust
const GUTTER: u16 = 1;
```

with:

```rust
const GUTTER: u16 = 1;
/// How wide the question at launch is where there is room.
const QUESTION_WIDTH: u16 = 70;
/// The blank cells around the question, inside the window's own.
const QUESTION_PADDING: u16 = 1;
/// What the keys of the question do.
const QUESTION_KEYS: &str = "p prepare · c critique · n not now · ←/→ move · enter choose";
```

In `apps/difit-wrapper/src/tui/overlays.rs`, replace:

```rust

/// Draw an empty window of `size` in the middle of the screen, and return the
```

with:

```rust

/// Draw the question at launch over the panes, with what its keys do below the
/// buttons.
pub fn draw_start_review(f: &mut Frame, question: &mut StartReviewQuestion, theme: &Theme) {
    // The border, the gutter and the padding, on both sides.
    let edges = Size::new(
        2 * (1 + GUTTER + QUESTION_PADDING),
        2 * (1 + QUESTION_PADDING),
    );
    let screen = f.area();
    let room = Size::new(
        QUESTION_WIDTH.min(screen.width).saturating_sub(edges.width),
        screen.height.saturating_sub(edges.height),
    );
    let keys = Line::styled(QUESTION_KEYS, theme.style(Role::Muted));
    let keys = Text::from(wrap_line(&keys, room.width));
    let key_rows = u16::try_from(keys.height()).unwrap_or(u16::MAX);
    let question_rows = question.wanted_size(room).height;
    // One blank row is between the buttons and the keys.
    let height = question_rows
        .saturating_add(key_rows)
        .saturating_add(1 + edges.height);

    let title = Line::styled("No diff review found", theme.style(Role::Heading));
    let window = draw_window(f, title, Size::new(QUESTION_WIDTH, height), theme);
    let inside = inset_rect(window, QUESTION_PADDING, QUESTION_PADDING);
    let [buttons, _, hint] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(key_rows),
    ])
    .areas(inside);
    f.render_widget(question.to_widget_mut(theme), buttons);
    f.render_widget(keys, hint);
}

/// Draw an empty window of `size` in the middle of the screen, and return the
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use super::overlays::{draw_help, draw_palette};
```

with:

```rust
use super::overlays::{draw_help, draw_palette, draw_start_review};
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    if let Some(modal) = app.start_review.as_ref() {
        super::start_review::draw_start_review(f, modal, f.area(), &theme);
```

with:

```rust
    if let Some(question) = app.start_review.as_mut() {
        draw_start_review(f, question, &theme);
```

Delete `apps/difit-wrapper/src/tui/start_review/modal.rs`.

Delete `apps/difit-wrapper/src/tui/start_review/keys.rs`.

Delete `apps/difit-wrapper/src/tui/start_review/draw.rs`.

- [ ] **Step 7: Ask it at launch, and give it the keys**

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use super::start_review::StartReviewModal;
```

with:

```rust
use super::start_review::StartReviewQuestion;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// The "no diff review found, start one?" modal, open when `Some`.
    /// Raised at launch when no review is prepared; nothing starts a review
    /// unless the reviewer answers Yes here.
    pub start_review: Option<StartReviewModal>,
```

with:

```rust
    /// The "no diff review found, start one?" question, open when `Some`.
    /// Raised at launch when no review is prepared; nothing starts a review
    /// unless the reviewer asks for one here.
    pub start_review: Option<StartReviewQuestion>,
```

In `apps/difit-wrapper/src/tui/keys.rs`, delete:

```rust
use super::start_review::handle_start_review_key;
```

In `apps/difit-wrapper/src/tui/keys.rs`, replace:

```rust
        Layer::StartReview => handle_start_review_key(app, key),
```

with:

```rust
        Layer::StartReview => app.answer_start_review(key),
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use super::start_review::StartReviewModal;
```

with:

```rust
use super::start_review::{StartReviewQuestion, create_start_review};
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
    start_review: Option<StartReviewModal>,
```

with:

```rust
    start_review: Option<StartReviewQuestion>,
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        .then(|| StartReviewModal::new(&prompts, comparison_label(&target.comparison)));
```

with:

```rust
        .then(|| create_start_review(&prompts, &comparison_label(&target.comparison)));
```

- [ ] **Step 8: Use the new names in the tests**

In `apps/difit-wrapper/src/tui/app/start_review_tests.rs`, replace:

```rust
use crate::tui::start_review::StartReviewModal;
```

with:

```rust
use crate::tui::start_review::create_start_review;
```

In `apps/difit-wrapper/src/tui/app/start_review_tests.rs`, replace:

```rust
    let question = StartReviewModal::new(&person.app.prompts, "@ develop".into());
```

with:

```rust
    let question = create_start_review(&person.app.prompts, "@ develop");
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
use crate::tui::start_review::StartReviewModal;
```

with:

```rust
use crate::tui::start_review::create_start_review;
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
    app.start_review = Some(StartReviewModal::new(&app.prompts, ".".into()));
```

with:

```rust
    app.start_review = Some(create_start_review(&app.prompts, "."));
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
use crate::tui::start_review::StartReviewModal;
```

with:

```rust
use crate::tui::start_review::create_start_review;
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
    app.start_review = Some(StartReviewModal::new(&app.prompts, ".".into()));

    app.confirm_start_review();
```

with:

```rust
    app.start_review = Some(create_start_review(&app.prompts, "."));

    app.answer_start_review(&KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
use crate::tui::start_review::StartReviewModal;
```

with:

```rust
use crate::tui::start_review::create_start_review;
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
    app.start_review = Some(StartReviewModal::new(&app.prompts, ".".into()));
```

with:

```rust
    app.start_review = Some(create_start_review(&app.prompts, "."));
```

- [ ] **Step 9: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS.

- [ ] **Step 10: Commit**

```sh
git add Cargo.toml Cargo.lock src
git commit -m "feat(difit-wrapper): ask at launch with the toolkit's confirmation"
```

### Task 2: Finish

**Files:** `docs/architecture.md`, `docs/keybindings.md`, `docs/testing.md`

- [ ] **Step 1: Update the app's docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    ├── overlays.rs    the command palette and the help window, placed and framed
    ├── start_review/   the "no diff review found, start one?" modal
    │   ├── modal.rs    pure state + wording (Choice, Outcome, StartReviewModal)
    │   ├── control.rs  the `impl App` surface that answers it
    │   ├── keys.rs     its key map (pure key -> intent) + handler
    │   └── draw.rs     its renderer (Prepare, Critique, and Not now)
```

with:

```markdown
    ├── overlays.rs    the command palette, the help window and the start-review question, placed and framed
    ├── start_review/   the "no diff review found, start one?" question
    │   ├── mod.rs      its words and its buttons, each with what to say to the LLM
    │   └── control.rs  the `impl App` surface that answers it
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  theme, the split, the tabs, the status line, the palette and the shortcuts, and
  measures text in terminal cells. `tasks` runs the watchers and hands requests
  from one thread to another. `agent` knows how Claude Code and Codex are
  started, resumed and typed to, and which comments they have. `resume-evidence`
  looks for a saved conversation, and `uuid` makes new session ids.
```

with:

```markdown
  theme, the split, the tabs, the status line, the palette, the shortcuts and the
  start-review question, and measures text in terminal cells. `tasks` runs the
  watchers and hands requests from one thread to another. `agent` knows how Claude
  Code and Codex are started, resumed and typed to, and which comments they have.
  `resume-evidence` looks for a saved conversation, and `uuid` makes new session
  ids.
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
| `Enter` | Activate the selected action. Prepare is selected initially |
```

with:

```markdown
| `Enter` | Activate the selected action, which is in brackets. Prepare is selected initially |
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
  stays three seconds.
```

with:

```markdown
  stays three seconds.
- `tui::app::start_review_tests`: the start-review question on a screen, what each
  key answers, that the arrows follow the buttons and go around, and that the
  focused button stays in view on a small screen. A held key, a key with `Alt` and
  a click answer nothing, and no key reaches the LLM.
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 637 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone with `-- --test-threads=1`: its tests
pick free ports, and two of them can pick the same one.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'StartReviewModal|StartReviewKey|start_review_action|confirm_start_review|select_start_review|Outcome::Inject|modal\.rs' src tests docs AGENTS.md
```

Expected: no line.

- [ ] **Step 4: Look for the files the slices replaced**

Run:

```sh
git ls-files \
  src/pty_pane.rs src/session.rs \
  src/inject/dispatcher.rs src/inject/reply_watcher.rs \
  src/tui/keymap.rs src/tui/vim.rs src/tui/palette.rs \
  src/tui/draw_palette.rs src/tui/draw_help.rs src/tui/modal_layout.rs \
  src/tui/markdown src/tui/multi_click.rs src/tui/selection.rs \
  src/tui/app/diff_settlement.rs src/tui/startup/llm_command.rs \
  src/tui/start_review/modal.rs src/tui/start_review/keys.rs \
  src/tui/start_review/draw.rs
```

Expected: no output.

- [ ] **Step 5: Look for the libraries and the code behind them**

Run:

```sh
grep -nE '^(vt100|tui-term|pulldown-cmark|ratatui-mouse|unicode-width|base64)\b' Cargo.toml
grep -rnE 'enable_raw_mode|EnterAlternateScreen|EnableMouseCapture|set_hook|crossterm::event::(poll|read)\b|vt100::|openpty|Color::Rgb|pbcopy' src --include='*.rs' --exclude='*_tests.rs'
```

Expected: no line from either.

- [ ] **Step 6: Compare each part of the inventory with what dif has**

Read each file in the second column. It holds what the third column says and no
more.

| Part in the inventory | File in dif now | What stays dif's |
| --- | --- | --- |
| Terminal setup and teardown | `src/tui/terminal.rs` | Which steps the guard takes, and the words after a background panic |
| Event loop with layered key capture | `src/tui/event_loop.rs`, `src/tui/keys.rs` | The loop, the chords and the order of the layers |
| Clipboard | `src/clipboard.rs` | The preference for the local tool, and what the status line says |
| Mouse modes, hit-testing, clamping | `src/tui/mouse.rs` | The targets |
| Multi-click, words and lines, selection, highlight, extraction | None | Nothing |
| Drag-to-copy controller | `src/tui/app/select.rs`, `select/surfaces.rs` | What dif does with an outcome, and which pane a target means |
| Embedded terminal pane | `src/shell_pane.rs` | The command, and the Git variables a child does not get |
| Its renderer, the placeholder of an ended child | `src/tui/draw.rs` | The words and the titles |
| Key events to bytes | None | Nothing |
| Activity log in a pane | `src/tui/app/log.rs` | The lines and their roles |
| Restart a child in place | `src/tui/app/review_surface.rs`, `app/session.rs` | When to restart, and the wait for the server's port |
| Typing a prompt | `src/tui/app/prompts.rs` | Which prompt, and when |
| Launch and resume | `src/agent.rs`, `src/tui/app/session.rs` | dif's short names of the agents, and where it saves a session's id |
| Message queue | `src/inject/dispatch.rs`, `inject/mode.rs`, `inject/prompt.rs` | Which comments are open, the browser's switches, the words |
| Local control endpoint, session metadata | None | Nothing. dif dropped both by itself. |
| Palette, its renderer | `src/tui/commands.rs`, `src/tui/overlays.rs` | The commands, the window's place and frame |
| Shortcuts, help, status line chips | `src/tui/shortcuts.rs` | The rows |
| Vim motions | `src/tui/keys.rs`, `src/tui/app/scroll.rs` | `d`, `u` and `o`, and which view moves |
| Two panes with focus, centered rectangle | `src/tui/panes.rs`, `src/tui/overlays.rs` | The names of the panes |
| Views and tabs, status line, notice | `src/tui/main_diff_view.rs`, `src/tui/draw.rs`, `src/tui/app/mod.rs` | The views, the hints, and how long a notice stays |
| Scrolling per pane | `src/tui/app/scroll.rs` | Whether a pane shows a document or a terminal |
| Confirm dialog | `src/tui/start_review/` | The words, the answers and what they do |
| Markdown, wrapping, tables | None | Nothing |
| Document view | `src/tui/guide.rs` | Where the file is, and reading it again |
| Open what the cursor is on | `src/tui/open_target.rs` | `nvim` in a tmux window or an iTerm2 tab |
| Change alert | `src/tui/change_alert.rs`, `src/tui/app/llm.rs` | Who made the change, and the words |
| Watchers | `src/git_watcher.rs`, `src/difit/poller.rs` | What a pass reads |

The parts under "Out of scope" on the inventory page are dif's own and are not
looked at. If a file holds more than its row says, stop: name the file and the
part, and take it out in a change of its own before this slice lands.

- [ ] **Step 7: Check that one commit of the toolkit serves the whole app**

Run:

```sh
grep -oE 'avandar-tui-kit\?rev=[0-9a-f]{40}' Cargo.lock | sort -u
grep -cE '^name = "ratatui(-core)?"$' Cargo.lock
```

Expected: one line from the first, with the commit of Task 1. `2` from the
second: one version of `ratatui` and one of `ratatui-core`.

- [ ] **Step 8: Commit and push the branch**

```sh
git add docs
git commit -m "docs(difit-wrapper): describe the question at launch"
git push -u origin HEAD
```

- [ ] **Step 9: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m10-dif-layout` while that one is open. Merging needs the maintainer's
approval, and the next dif slice may build on this branch until then.

Title: `feat(difit-wrapper): take the question at launch from avandar-tui-kit`

```markdown
The question dif asks when a comparison has no prepared review is the
confirmation of `avandar-tui-kit` with dif's three answers. With this, every
part of dif that the toolkit has comes from there.

What a person sees:

- The question has a color of its own, and the focused button is in brackets, so
  it can be told without color.
- On a small screen the text gives way and the focused button stays.
- A capital `H` or `L` no longer moves between the buttons, and a letter with
  `Alt` is no answer. A key that is held moves the focus and never answers.

The answers, their order and their documented keys are the same, and the arrows
follow the buttons on the screen.

Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` in `apps/difit-wrapper`. No file that the toolkit replaced is left.
```

- [ ] **Step 10: Read the checks once the pull request is open into `develop`**

They run on pull requests into `develop`, not on pushed branches.

Run:

```sh
gh pr checks --watch
```

Expected: `difit-wrapper` and `lint-pr-title` succeed, and no job fails.

The slice has landed when that pull request is merged into `develop`. This plan
is deleted in the toolkit's repository by a docs change after that.
