# `m13-brain-inputs` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every question brain asks in its shell runs on the toolkit's dialogs,
and text can be corrected where the mistake is.

**Architecture:** One `Confirmation` replaces the two brain had. What a Yes does
is a value of `ConfirmedAction`, fixed when the dialog opens. The deletion dialog
builds its text and choices from its state and keeps a `ChoiceState` for them.
The name of a note or a session is a `TextFieldState`, a message to the agent a
`ComposeState`. Sharing is a `FormState` with four steps, one of which waits for
the process that uploads.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `widgets`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-widgets`, brain's adoption](../specs/avandar-tui-widgets.md#brain),
[the input parts](../specs/avandar-tui-widgets.md#input),
[forms](../specs/avandar-tui-widgets.md#forms),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

`m13-brain-tree` is on brain's `main`, and `m12-form` is on the toolkit's.

```sh
git fetch origin && git switch -c feat/toolkit-inputs origin/main
ls src/confirm.rs src/tui/draw_modals.rs src/tui/share src/tui/task_removal
rg -n 'fn create_dark_theme|fn filled' src/render/theme.rs
curl -s https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-widgets/src/input/form.rs | grep -c 'pub trait FormModel'
```

Expected: the two files and the two directories, one line for each function, and
`1`.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The umbrella re-exports the widgets crate flat: `avandar_tui_kit::widgets::{command, input, style}` | `docs/widgets.md` in the toolkit | Change the `use` lines |
| Every drawer takes `theme: &Theme` after the frame | `src/tui/draw/mod.rs` | Follow the order that is there |
| A button's letter answers whatever has the focus, and Esc and Ctrl+C cancel | Task 1's tests in `src/tui/confirmation/tests.rs` | The fix is a slice in the toolkit |
| A new `ChoiceState` starts on its first choice | Task 2's test `a_changed_dialog_starts_on_the_choice_that_only_closes_it` | The same |
| An edit takes the error of a field away | Task 3's test `a_note_that_cannot_be_written_keeps_the_text_and_the_next_edit_clears_the_reason` | The same |
| A step that answers `Failed` goes back to the step before, with its answer | Task 4's test `a_sharing_that_fails_goes_back_with_the_answers_kept` | The same |

## Interfaces

### Consumes

From `avandar_tui_kit::widgets::input`:

```rust
ConfirmButton::new(label, answer).with_key(char)
ConfirmState::new(question, first_button).{with_button, with_focus, with_target}
ConfirmState::{handle_key, wanted_size, to_widget_mut}       // ConfirmOutcome::{Answered(A), Cancelled, ..}
ChoiceState::new(title, Vec<(String, A)>).with_settings(ListSettings)
ChoiceState::{replace_body, highlight_choice, handle_key, wanted_size, to_widget_mut}
TextFieldState::new(label).{with_text, with_help, with_placeholder}
TextFieldState::{text, set_error, error, handle_key, handle_paste, cursor_position, to_lines, to_widget}
ComposeState::{new, text, set_text, handle_key, handle_paste, wanted_rows, cursor_position, to_widget_mut}
trait FormModel { type View; type Value; type Context; type Output; route, create_control, accept, output }
trait Control<C, V> { handle_key, tick, to_lines, .. }       // ControlOutcome::{Ignored, Consumed, Submitted(V), Failed(String), ..}
FormState::new(model, &context).with_settings(FormSettings::default().with_keys(MotionTable<FormMotion>))
FormState::{model, view, error, handle_key, handle_paste, tick, cursor_position, to_widget_mut}
form::controls::TextControl::new(TextFieldState, impl Fn(&str) -> V)
```

From `avandar_tui_kit::widgets::command`: `KeyChord`, `ListSettings`, `Motion` and
`MotionTable`. From `avandar_tui_kit::widgets::layout`: `centered_rect`. From
`avandar_tui_kit::widgets::style`: `Role`, `Theme`, `WidthLimit` and `wrap_line`.
From `m13-brain-style`: `crate::render::theme::filled`. From `m13-brain-layout`: the
toolkit's `ModalHost`, which holds brain's one overlay. From `m13-brain-commands`:
`crate::tui::draw::draw_window`, and chords written as `Ctrl+U`.

### Produces

All inside brain:

```rust
// tui::confirmation
pub(crate) enum ConfirmedAction { CompleteTask { identity, today }, GenerateAgenda, RunTriage, CreatePdf(PathBuf), MoveToTrash(PathBuf) }
pub(crate) enum ConfirmAnswer { Yes, No, Skip }
impl Confirmation {
    pub(crate) fn complete_task(Identity, NaiveDate) -> Self;    // also generate_agenda, run_triage, create_pdf, move_to_trash
    pub(crate) const fn action(&self) -> &ConfirmedAction;
    pub(crate) fn answer_for_key(&mut self, &KeyEvent) -> Option<ConfirmAnswer>;
}
// tui::draw
pub(crate) fn draw_framed_window(f: &mut Frame, border: Style, title: Span<'static>, window: Rect) -> Rect;
// tui::draw_modals
pub(crate) fn draw_modal_frame(f: &mut Frame, accent: Style, title: &str, size: Size, area: Rect) -> Rect;
pub(crate) fn draw_footer(f: &mut Frame, theme: &Theme, keys: &[(&str, &str)], area: Rect);
// tui::task_removal
impl RemovalState { pub(crate) fn dialog(&mut self) -> &mut ChoiceState<Action>; }
// tui::share
pub(crate) enum ShareStep { Path, Expiration, Running, Ready }
impl ShareState { pub(crate) fn step(&self) -> Option<ShareStep>; }
```

`Overlay::Confirmation` replaces `Overlay::{TaskConfirmation, SearchConfirmation}`.
`brain::confirm`, brain's own `ConfirmState`, `ConfirmKind`, `ConfirmChoice` and
`ConfirmIntent`, `enter_inserts_newline`, `wrap_input`, `text_to_keys` and
`SharePhase` are gone.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/confirm.rs` | delete | The second confirmation |
| `src/tui/draw_modals/capture_note.rs`, `src/tui/draw_modals/manual_session_rename.rs` | delete | A drawer for each text dialog |
| `src/tui/tests/input_wrap.rs` | delete | It tested the wrapping of a message, which is the toolkit's now |
| `src/tui/event_loop/paste/tests.rs` | delete, in Task 4 | It tested how a paste was typed key by key, which no dialog needs any more |
| `src/tui/confirmation.rs`, `src/tui/confirmation/tests.rs` | create | What is asked, and what a Yes does |
| `src/tui/handlers/confirmation.rs` | create | Doing it |
| `src/tui/draw_modals/frame.rs` | create | The box and the row of keys that every dialog shares |
| `src/tui/draw_modals/confirmation.rs`, `src/tui/draw_modals/text_dialog.rs`, `src/tui/draw_modals/brain_input.rs` | create | The drawers |
| `src/tui/handlers/session_rename.rs` | create | Checking a session's new name |
| `src/tui/task_removal/details.rs`, `src/tui/task_removal/dialog.rs` | create | The deletion's text, and its `ChoiceState` |
| `src/tui/task_removal/paging_tests.rs` | create | What the page keys show of the text, in windows of every size |
| `src/tui/task_removal/{actions,input,mod,render,render_tests,state}.rs`, `src/tui/task_mutation/coordinator.rs` | change | The state no longer counts rows |
| `src/tui/share/form.rs`, `src/tui/share/running.rs`, `src/tui/share/link.rs`, `src/tui/share/tests.rs` | create | The steps, the wait, the link, and the form end to end |
| `src/tui/share/{draw,mod,worker}.rs`, `src/share/workflow.rs` | change | The form in brain's frame |
| `src/tui/event_loop/{modal_route,paste}.rs` | change | A dialog takes a paste itself |
| `src/tui/draw/palette.rs`, `src/tui/draw/mod.rs` | change | The palette's window can have a border and a title of another color, and the dialogs use it |
| `src/tui/handlers/{capture_note,mod,overlay}.rs`, `src/tui/{draw_modals,keymap,mod,modal_state,modals,search_view}.rs`, `src/tui/overlay/mod.rs`, `src/lib.rs` | change | What is left without the old dialogs |
| `src/tui/app_actions/{capture_note,commands,entry_commands,task_commands,triage}.rs`, `src/tui/state/tasks/triage.rs` | change | Opening the dialogs |
| `src/tui/app_brain/tests/brain_input.rs` | create | A message as a person writes it |
| `src/tui/app_brain/tests/typed_dialogs.rs` | create | What holds in every dialog one types in |
| 18 more test files under `src/tui` | change | The new names, and what is new |
| `tests/tui_state_aggregates_architecture/encapsulation.rs` | change | The guard knows the nudge without its id |
| `Cargo.toml`, `Cargo.lock` | change | Each commit's version |
| 7 files in `docs/` | change | The dialogs |

What becomes of the tests that go: those about the buttons, their focus and their
letters, and the ones about wrapping, describe parts the toolkit has now, with its
own tests for each. brain keeps what is its own: which answer has the focus, which
question can be skipped, what a Yes does, and what each dialog says.

## Rules for this slice

- Every commit bumps brain's patch version, as its `AGENTS.md` asks.
- No question changes its words, and no key that works today stops working. A
  deletion still needs more than a stray Enter: No has the focus, and in the
  deletion dialog the first choice only closes it.
- These change, because the toolkit's parts do so: the focus goes around at the
  ends of a row of buttons; after a choice that changes the deletion's rows, the
  first one is highlighted again; `Ctrl+U` deletes from the cursor back to the
  start of the line, and leaves the rest of it and the other lines; a label stands
  above its field, and its help under it; a question is on the left and its focused
  button in brackets; a choice too long for a narrow window is cut.
- Whatever is cut stays readable before anyone acts: the deletion's details say in
  full what each choice about other tasks and issues does, and they wrap and
  scroll. They say it at every width, so that a resize changes neither the text nor
  the highlighted choice.
- `PageUp` and `PageDown` move the deletion's details by five rows at most, never by
  more of them than show, and by nothing where none shows. The toolkit's own step is
  always five and skips rows in a small window, so brain works its step out at every
  key, from what was drawn last. Both ends hold, and the highlighted choice stays.
- `Ctrl+D` does nothing in a dialog one types in, with or without a text, as
  today. The toolkit's fields leave on it, so brain takes the key before they see
  it, and it reaches no command behind the dialog. `Esc` and `Ctrl+C` leave.
- What an answer applies to is fixed when its dialog opens. Nothing behind the
  dialog changes it.
- No test uploads, opens an editor or writes to a real clipboard.
- Do not run `cargo fmt` over the repository: many files of `main` are not in
  rustfmt's form. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: One confirmation

**Files:** Create `src/tui/confirmation.rs`, `src/tui/confirmation/tests.rs`,
`src/tui/handlers/confirmation.rs`, `src/tui/draw_modals/confirmation.rs` and
`src/tui/draw_modals/frame.rs`. Delete `src/confirm.rs`. Change `src/lib.rs`,
`src/tui/mod.rs`, `src/tui/overlay/mod.rs`, `src/tui/handlers/mod.rs`,
`src/tui/handlers/overlay.rs`, `src/tui/modals.rs`, `src/tui/modal_state.rs`,
`src/tui/draw_modals.rs`, `src/tui/draw/mod.rs`, `src/tui/draw/palette.rs`,
`src/tui/search_view.rs`, `src/tui/event_loop/modal_route.rs`, `src/tui/event_loop/paste.rs`,
`src/tui/task_removal/render.rs`, `src/tui/app_actions/commands.rs`,
`src/tui/app_actions/entry_commands.rs`, `src/tui/app_actions/task_commands.rs`,
`src/tui/app_actions/triage.rs`, `src/tui/state/tasks/triage.rs`,
`src/tui/state/tasks/tests.rs`, `src/tui/tests/state_misc.rs`, eight files in
`src/tui/app_brain/tests/`,
`tests/tui_state_aggregates_architecture/encapsulation.rs` and six docs.

- [ ] **Step 1: Move to the toolkit that has the dialogs**

`TOOLKIT_REV` is the toolkit's newest commit on `main`.

```sh
export TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo metadata --format-version 1 > /dev/null
rg -n 'avandar-tui-kit' Cargo.toml
```

Expected: the one line, with the new commit, and `widgets` among its features.

- [ ] **Step 2: Write the failing tests**

They run over every question brain asks, so that a new one is held to the same
rules.

Create `src/tui/confirmation/tests.rs`:

```rust
use std::path::PathBuf;

use avandar_tui_kit::widgets::style::{Role, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{ConfirmAnswer, Confirmation, ConfirmedAction};
use crate::render::theme::{create_dark_theme, create_theme};
use crate::tasks::identity::{CsvKind, TaskUuid};
use crate::tasks::removal::model::Identity;
use crate::tui::draw_modals::draw_confirmation;

fn press(confirmation: &mut Confirmation, code: KeyCode) -> Option<ConfirmAnswer> {
    confirmation.answer_for_key(&KeyEvent::from(code))
}

fn every_confirmation() -> Vec<Confirmation> {
    let identity = Identity {
        csv: CsvKind::Tasks,
        task_id: "T1".to_owned(),
        task_uuid: TaskUuid::new(),
        task_name: "Pay rent".to_owned(),
    };
    let today = chrono::NaiveDate::from_ymd_opt(2026, 9, 23).unwrap();
    vec![
        Confirmation::complete_task(identity, today),
        Confirmation::generate_agenda(),
        Confirmation::run_triage("Morning Triage".to_owned()),
        Confirmation::create_pdf(PathBuf::from("/notes/plan.md")),
        Confirmation::move_to_trash(PathBuf::from("/notes/plan.md")),
    ]
}

#[test]
fn enter_takes_the_safe_answer() {
    for mut confirmation in every_confirmation() {
        let is_destructive = matches!(confirmation.action(), ConfirmedAction::MoveToTrash(_));
        let expected = if is_destructive {
            ConfirmAnswer::No
        } else {
            ConfirmAnswer::Yes
        };
        assert_eq!(press(&mut confirmation, KeyCode::Enter), Some(expected));
        assert_eq!(confirmation.role() == Role::Error, is_destructive);
    }
}

#[test]
fn a_letter_answers_whatever_has_the_focus() {
    for mut confirmation in every_confirmation() {
        for (letter, answer) in [
            ('y', ConfirmAnswer::Yes),
            ('Y', ConfirmAnswer::Yes),
            ('n', ConfirmAnswer::No),
        ] {
            assert_eq!(
                press(&mut confirmation, KeyCode::Char(letter)),
                Some(answer)
            );
        }
    }
}

#[test]
fn only_the_triage_question_can_be_skipped() {
    for mut confirmation in every_confirmation() {
        let is_triage = *confirmation.action() == ConfirmedAction::RunTriage;
        assert_eq!(confirmation.has_skip(), is_triage);
        assert_eq!(
            press(&mut confirmation, KeyCode::Char('s')),
            is_triage.then_some(ConfirmAnswer::Skip)
        );
        assert_eq!(press(&mut confirmation, KeyCode::Right), None);
        assert_eq!(press(&mut confirmation, KeyCode::Tab), None);
        assert_eq!(
            press(&mut confirmation, KeyCode::Enter) == Some(ConfirmAnswer::Skip),
            is_triage
        );
    }
}

#[test]
fn the_focus_goes_around_at_both_ends() {
    for mut confirmation in every_confirmation() {
        let last = if confirmation.has_skip() { 2 } else { 1 };
        assert!(confirmation.dialog.focus_button(0));
        assert_eq!(press(&mut confirmation, KeyCode::Left), None);
        assert_eq!(confirmation.dialog.focused_button(), last);
        assert_eq!(press(&mut confirmation, KeyCode::Right), None);
        assert_eq!(confirmation.dialog.focused_button(), 0);
    }
}

#[test]
fn leaving_is_a_no() {
    for mut confirmation in every_confirmation() {
        assert_eq!(
            press(&mut confirmation, KeyCode::Esc),
            Some(ConfirmAnswer::No)
        );
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(
            confirmation.answer_for_key(&ctrl_c),
            Some(ConfirmAnswer::No)
        );
    }
}

fn draw(confirmation: &mut Confirmation, theme: &Theme) -> String {
    let backend = ratatui::backend::TestBackend::new(100, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| draw_confirmation(frame, theme, confirmation, frame.area()))
        .unwrap();
    let cells = &terminal.backend().buffer().content;
    cells.iter().map(ratatui::buffer::Cell::symbol).collect()
}

#[test]
fn a_name_in_wide_letters_is_shown_whole() {
    let name = format!("{}.md", "日本語".repeat(4));
    let mut confirmation = Confirmation::create_pdf(PathBuf::from("/notes").join(&name));
    let screen = draw(&mut confirmation, &create_dark_theme());
    // A wide letter leaves the cell after it empty in the buffer.
    assert!(screen.replace(' ', "").contains(&name), "{screen}");
}

#[test]
fn the_dialog_names_every_key() {
    for mut confirmation in every_confirmation() {
        let screen = draw(&mut confirmation, &create_dark_theme());
        assert!(screen.contains("y yes  n no"), "{screen}");
        assert!(screen.contains("Enter confirm  Esc cancel"), "{screen}");
        assert_eq!(screen.contains("s skip"), confirmation.has_skip());
    }
}

#[test]
fn without_color_the_focused_answer_stands_in_brackets() {
    let theme = create_theme(None, true);
    for mut confirmation in every_confirmation() {
        let is_destructive = confirmation.role() == Role::Error;
        let (focused, other) = if is_destructive {
            ("[No]", "[Yes]")
        } else {
            ("[Yes]", "[No]")
        };
        let screen = draw(&mut confirmation, &theme);
        assert!(screen.contains(focused), "{screen}");
        assert!(!screen.contains(other), "{screen}");
    }
}
```

Create `src/tui/confirmation.rs`:

```rust
//! The shell's one confirmation: what it asks, and what a Yes does.

#[cfg(test)]
mod tests;
```

In `src/tui/mod.rs`, replace:

```rust
mod app_sync;
```

with:

```rust
mod app_sync;
mod confirmation;
```

- [ ] **Step 3: Run them**

Run: `cargo test --profile fast-test --lib -- confirmation`

Expected: FAIL to compile: `Confirmation`, `ConfirmedAction`, `ConfirmAnswer` and
`draw_confirmation` do not exist.

- [ ] **Step 4: Write the confirmation**

Replace all of `src/tui/confirmation.rs` with:

```rust
//! The shell's one confirmation: what it asks, and what a Yes does.
//!
//! What the answer applies to is part of the action, and is fixed when the
//! dialog opens. Whatever happens behind the dialog cannot change it.

use std::path::{Path, PathBuf};

use avandar_tui_kit::widgets::input::{ConfirmButton, ConfirmOutcome, ConfirmState};
use avandar_tui_kit::widgets::style::Role;
use chrono::NaiveDate;
use crossterm::event::KeyEvent;

use crate::tasks::removal::model::Identity;

#[cfg(test)]
mod tests;

/// What a Yes does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ConfirmedAction {
    /// Marks the task complete on this day.
    CompleteTask {
        identity: Identity,
        today: NaiveDate,
    },
    /// Asks the agent to write today's agenda.
    GenerateAgenda,
    /// Asks the agent to do today's triage. Skip marks it done without an agent.
    RunTriage,
    /// Makes a PDF next to the Markdown file.
    CreatePdf(PathBuf),
    /// Moves a file or a directory to the Trash.
    MoveToTrash(PathBuf),
}

/// A button of the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConfirmAnswer {
    Yes,
    No,
    Skip,
}

/// The dialog and what it was opened for.
pub(crate) struct Confirmation {
    action: ConfirmedAction,
    title: &'static str,
    pub(super) dialog: ConfirmState<ConfirmAnswer>,
}

impl Confirmation {
    pub(crate) fn complete_task(identity: Identity, today: NaiveDate) -> Self {
        let dialog = create_dialog(format!("Mark {} as complete?", identity.task_id))
            .with_target(identity.task_name.clone());
        Self {
            action: ConfirmedAction::CompleteTask { identity, today },
            title: "Confirm",
            dialog,
        }
    }

    pub(crate) fn generate_agenda() -> Self {
        Self {
            action: ConfirmedAction::GenerateAgenda,
            title: "No agenda for today",
            dialog: create_dialog("Generate today's agenda?"),
        }
    }

    /// `habit` is the habit's name, to look at. The answer always applies to
    /// today's triage.
    pub(crate) fn run_triage(habit: String) -> Self {
        let skip = ConfirmButton::new("Skip", ConfirmAnswer::Skip).with_key('s');
        Self {
            action: ConfirmedAction::RunTriage,
            title: "Daily triage",
            dialog: create_dialog("Today's triage isn't done. Run it now?")
                .with_button(skip)
                .with_target(habit),
        }
    }

    pub(crate) fn create_pdf(path: PathBuf) -> Self {
        let question = format!("Would you like to create a PDF for '{}'?", file_name(&path));
        Self {
            action: ConfirmedAction::CreatePdf(path),
            title: "Create PDF",
            dialog: create_dialog(question),
        }
    }

    /// The one action here that takes something away, so No has the focus and a
    /// stray Enter deletes nothing.
    pub(crate) fn move_to_trash(path: PathBuf) -> Self {
        let question = format!("Delete '{}'? It moves to the Trash.", file_name(&path));
        Self {
            action: ConfirmedAction::MoveToTrash(path),
            title: "Delete",
            dialog: create_dialog(question).with_focus(1),
        }
    }

    pub(crate) const fn action(&self) -> &ConfirmedAction {
        &self.action
    }

    pub(crate) fn into_action(self) -> ConfirmedAction {
        self.action
    }

    pub(crate) const fn title(&self) -> &'static str {
        self.title
    }

    /// Whether the answer applies to something in the brain directory.
    pub(crate) const fn is_about_a_file(&self) -> bool {
        matches!(
            self.action,
            ConfirmedAction::CreatePdf(_) | ConfirmedAction::MoveToTrash(_)
        )
    }

    pub(crate) const fn has_skip(&self) -> bool {
        matches!(self.action, ConfirmedAction::RunTriage)
    }

    /// Red for what takes something away, green for the rest.
    pub(crate) const fn role(&self) -> Role {
        match self.action {
            ConfirmedAction::MoveToTrash(_) => Role::Error,
            ConfirmedAction::CompleteTask { .. }
            | ConfirmedAction::GenerateAgenda
            | ConfirmedAction::RunTriage
            | ConfirmedAction::CreatePdf(_) => Role::Success,
        }
    }

    /// The answer a key gives. Leaving is a No.
    pub(crate) fn answer_for_key(&mut self, key: &KeyEvent) -> Option<ConfirmAnswer> {
        match self.dialog.handle_key(key) {
            ConfirmOutcome::Answered(answer) => Some(answer),
            ConfirmOutcome::Cancelled => Some(ConfirmAnswer::No),
            _ => None,
        }
    }
}

/// Yes has the focus: the person has just asked for the action.
fn create_dialog(question: impl Into<String>) -> ConfirmState<ConfirmAnswer> {
    ConfirmState::new(
        question,
        ConfirmButton::new("Yes", ConfirmAnswer::Yes).with_key('y'),
    )
    .with_button(ConfirmButton::new("No", ConfirmAnswer::No).with_key('n'))
}

/// The last part of the path, or all of it when it has none.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
```


Create `src/tui/handlers/confirmation.rs`:

```rust
//! Answering the shell's confirmation.

use std::path::Path;

use crossterm::event::KeyEvent;

use crate::open_target;
use crate::tui::App;
use crate::tui::confirmation::{ConfirmAnswer, ConfirmedAction};
use crate::tui::overlay::Overlay;
use crate::tui::search_view::create_pdf_inline;

/// Closes the dialog on an answer, and does what the answer asks for.
pub(crate) fn handle_confirmation_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::Confirmation(confirmation)) = app.overlay.modal_mut() else {
        return;
    };
    let Some(answer) = confirmation.answer_for_key(key) else {
        return;
    };
    let Some(Overlay::Confirmation(confirmation)) = app.overlay.close() else {
        return;
    };
    match answer {
        ConfirmAnswer::Yes => run_confirmed(app, confirmation.into_action()),
        ConfirmAnswer::Skip => app.skip_triage(),
        ConfirmAnswer::No => {}
    }
}

fn run_confirmed(app: &mut App, action: ConfirmedAction) {
    match action {
        ConfirmedAction::CompleteTask { identity, today } => app.queue_completion(identity, today),
        ConfirmedAction::GenerateAgenda => app.run_generate_agenda(),
        ConfirmedAction::RunTriage => app.run_triage(),
        ConfirmedAction::CreatePdf(path) => {
            create_pdf_inline(app, &path);
            app.search_refresh();
        }
        ConfirmedAction::MoveToTrash(path) => {
            move_to_trash(&path);
            app.search_refresh();
        }
    }
}

fn move_to_trash(path: &Path) {
    if let Err(error) = open_target::move_to_trash(path) {
        crate::logging::log(format!(
            "brain directory trash failed error={}",
            crate::logging::format_error_chain(error.as_ref())
        ));
    }
}
```

Create `src/tui/draw_modals/frame.rs`:

```rust
//! What the shell's modals share: the box in the middle and the row of keys.

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    Frame,
    layout::{Margin, Rect, Size},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::tui::draw::draw_framed_window;

/// Clears a box in the middle of `area`, draws its border and title, and
/// returns the room inside, one cell away from the border at both sides.
pub(crate) fn draw_modal_frame(
    f: &mut Frame,
    accent: Style,
    title: &str,
    size: Size,
    area: Rect,
) -> Rect {
    let window = centered_rect(area, size);
    let title_style = accent.add_modifier(Modifier::BOLD);
    let inner = draw_framed_window(
        f,
        accent,
        Span::styled(title.to_owned(), title_style),
        window,
    );
    inner.inner(Margin::new(1, 0))
}

/// Each key and what it does, in one row.
pub(crate) fn draw_footer(f: &mut Frame, theme: &Theme, keys: &[(&str, &str)], area: Rect) {
    let key_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let spans: Vec<Span> = keys
        .iter()
        .flat_map(|(key, does)| {
            [
                Span::styled(*key, key_style),
                Span::styled(format!(" {does}  "), theme.style(Role::Muted)),
            ]
        })
        .collect();
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
```

Create `src/tui/draw_modals/confirmation.rs`:

```rust
//! Drawing the shell's confirmation.

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect, Size},
};

use super::frame::{draw_footer, draw_modal_frame};
use crate::render::theme::filled;
use crate::tui::confirmation::Confirmation;

/// The keys of the dialog with the most buttons fit in this. A longer question
/// goes on in the next row.
const TEXT_WIDTH: u16 = 58;

pub(crate) fn draw_confirmation(
    f: &mut Frame,
    theme: &Theme,
    confirmation: &mut Confirmation,
    area: Rect,
) {
    let role = confirmation.role();
    let available = Size::new(
        area.width.saturating_sub(4).min(TEXT_WIDTH),
        area.height.saturating_sub(5),
    );
    let num_rows = confirmation.dialog.wanted_size(available).height;
    let size = Size::new(available.width + 4, num_rows + 5);
    let accent = theme.style(role);
    let inner = draw_modal_frame(f, accent, confirmation.title(), size, area);
    let [_, dialog_area, _, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let dialog_theme = theme.with_role(Role::Selected, filled(theme, role));
    f.render_widget(
        confirmation.dialog.to_widget_mut(&dialog_theme),
        dialog_area,
    );
    let mut keys = vec![("y", "yes"), ("n", "no")];
    if confirmation.has_skip() {
        keys.push(("s", "skip"));
    }
    keys.extend([("←/→", "focus"), ("Enter", "confirm"), ("Esc", "cancel")]);
    draw_footer(f, theme, &keys, footer);
}
```

- [ ] **Step 5: Ask every question with it, and drop the two before it**

Delete `src/confirm.rs`.

In `src/lib.rs`, delete:

```rust
pub mod confirm;
```

In `src/tui/overlay/mod.rs`, replace:

```rust
use crate::confirm::Confirm;
use crate::tui::modal_state::{
    AssigneeFilterState, BrainInputState, CaptureNoteState, ConfirmState, LinkPickerState,
    LogPathModalState, LogSearchState, ManualSessionRenameState, SessionClosePickerState,
    SessionRenamePickerState, SyncLogState,
```

with:

```rust
use crate::tui::confirmation::Confirmation;
use crate::tui::modal_state::{
    AssigneeFilterState, BrainInputState, CaptureNoteState, LinkPickerState, LogPathModalState,
    LogSearchState, ManualSessionRenameState, SessionClosePickerState, SessionRenamePickerState,
    SyncLogState,
```

In `src/tui/overlay/mod.rs`, replace:

```rust
    TaskConfirmation(ConfirmState),
    SearchConfirmation(Confirm),
```

with:

```rust
    /// A question with Yes, No and sometimes Skip.
    Confirmation(Confirmation),
```

In `src/tui/overlay/mod.rs`, delete:

```rust
}

impl Overlay {
    /// The confirm modal's focused button, when a confirm modal is open.
    pub(crate) fn confirm_focus(&self) -> Option<crate::tui::modal_state::ConfirmChoice> {
        match self {
            Self::TaskConfirmation(confirm) => Some(confirm.focus),
            _ => None,
        }
    }
```

In `src/tui/overlay/mod.rs`, replace:

```rust
    TaskConfirmation,
    SearchConfirmation,
```

with:

```rust
    Confirmation,
```

In `src/tui/overlay/mod.rs`, replace:

```rust
        Some(Overlay::TaskConfirmation(_)) => ModalInput::TaskConfirmation,
        Some(Overlay::SearchConfirmation(_)) => ModalInput::SearchConfirmation,
```

with:

```rust
        Some(Overlay::Confirmation(_)) => ModalInput::Confirmation,
```

In `src/tui/overlay/mod.rs`, replace:

```rust
    use std::path::PathBuf;

    use crate::confirm::Confirm;
    use crate::tasks::shortcuts::create_help;
    use crate::tui::modal_state::{
        AssigneeFilterState, BrainInputState, CaptureNoteState, ConfirmState, LinkPickerState,
        LogCopyStatus, LogPathModalState, LogSearchState, ManualSessionRenameState,
        SessionClosePickerState, SessionRenamePickerState, SyncLogState,
```

with:

```rust
    use crate::tasks::shortcuts::create_help;
    use crate::tui::confirmation::Confirmation;
    use crate::tui::modal_state::{
        AssigneeFilterState, BrainInputState, CaptureNoteState, LinkPickerState, LogCopyStatus,
        LogPathModalState, LogSearchState, ManualSessionRenameState, SessionClosePickerState,
        SessionRenamePickerState, SyncLogState,
```

In `src/tui/overlay/mod.rs`, replace:

```rust
                Overlay::TaskConfirmation(ConfirmState::generate_agenda()),
                ModalInput::TaskConfirmation,
            ),
            (
                Overlay::SearchConfirmation(Confirm::pdf(PathBuf::from("plan.md"))),
                ModalInput::SearchConfirmation,
```

with:

```rust
                Overlay::Confirmation(Confirmation::generate_agenda()),
                ModalInput::Confirmation,
```

In `src/tui/handlers/mod.rs`, replace:

```rust
//! Per-surface key handlers (palette / confirm / brain-input / normal /
```

with:

```rust
//! Per-surface key handlers (palette / confirmation / brain-input / normal /
```

In `src/tui/handlers/mod.rs`, replace:

```rust
//!   - `capture_note` — the capture-note input modal
```

with:

```rust
//!   - `capture_note` — the capture-note input modal
//!   - `confirmation` — answering a yes/no question
```

In `src/tui/handlers/mod.rs`, replace:

```rust
mod capture_note;
```

with:

```rust
mod capture_note;
mod confirmation;
```

In `src/tui/handlers/mod.rs`, replace:

```rust
pub(crate) use capture_note::handle_capture_note_key;
```

with:

```rust
pub(crate) use capture_note::handle_capture_note_key;
pub(crate) use confirmation::handle_confirmation_key;
```

In `src/tui/handlers/mod.rs`, replace:

```rust
    handle_brain_input_key, handle_confirm_key, handle_entry_target_picker_key, handle_help_key,
```

with:

```rust
    handle_brain_input_key, handle_entry_target_picker_key, handle_help_key,
```

In `src/tui/handlers/mod.rs`, delete:

```rust
#[cfg(test)]
pub(crate) use overlay::run_confirm_skip;
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
//! Key handlers for the captive overlay modals: command palette, confirm,
//! link-picker, brain-input, and help. Each is a no-op unless its modal is
```

with:

```rust
//! Key handlers for the captive overlay modals: command palette, link-picker,
//! brain-input, and help. Each is a no-op unless its modal is
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
use crate::tui::modal_state::{
    ConfirmChoice, ConfirmKind, ConfirmState, SessionClosePickerState, SessionRenamePickerState,
};
```

with:

```rust
use crate::tui::modal_state::{SessionClosePickerState, SessionRenamePickerState};
```

In `src/tui/handlers/overlay.rs`, delete:

```rust
/// Take the active confirm modal and dispatch its Yes path to the right
/// action handler. No-op when no confirm is open.
pub(crate) fn run_confirm_yes(app: &mut App) {
    let Some(c) = take_task_confirmation(app) else {
        return;
    };
    match c.kind {
        ConfirmKind::MarkComplete => {
            if let Some((identity, today)) = c.completion {
                app.queue_completion(identity, today);
            } else {
                app.task_change_error(format!(
                    "{} confirmation has no captured identity; confirm again",
                    c.task_id
                ));
            }
        }
        ConfirmKind::GenerateAgenda => app.run_generate_agenda(),
        ConfirmKind::RunTriage => app.run_triage(),
    }
}

/// Take the active confirm modal and run its Skip path. Only the
/// daily-triage modal offers Skip; other kinds have no Skip button, so
/// this is a no-op for them (defensive — the key handler already gates
/// `s` on `has_skip`).
pub(crate) fn run_confirm_skip(app: &mut App) {
    let Some(c) = take_task_confirmation(app) else {
        return;
    };
    if c.kind == ConfirmKind::RunTriage {
        app.skip_triage();
    }
}

/// Resolve the confirm modal by the button the user landed on: `Yes` runs
/// the action, `No` cancels, `Skip` runs the skip path.
pub(crate) fn run_confirm_choice(app: &mut App, choice: ConfirmChoice) {
    match choice {
        ConfirmChoice::Yes => run_confirm_yes(app),
        ConfirmChoice::No => {
            app.overlay.close();
        }
        ConfirmChoice::Skip => run_confirm_skip(app),
    }
}

pub(crate) fn handle_confirm_key(app: &mut App, k: &crossterm::event::KeyEvent, ctrl: bool) {
    if !matches!(app.overlay.modal(), Some(Overlay::TaskConfirmation(_))) {
        return;
    }
    match k.code {
        // Cancel paths: Esc / Ctrl-C / N / explicit No-then-Enter (the
        // "Enter with No focused" case is handled below).
        KeyCode::Esc | KeyCode::Char('n' | 'N') => {
            app.overlay.close();
        }
        KeyCode::Char('c') if ctrl => {
            app.overlay.close();
        }
        // Y immediately confirms regardless of which button is focused.
        KeyCode::Char('y' | 'Y') => run_confirm_yes(app),
        // S immediately skips, but only on modals that offer a Skip button
        // (the daily-triage nudge). Ignored elsewhere.
        KeyCode::Char('s' | 'S') if matches!(app.overlay.modal(), Some(Overlay::TaskConfirmation(confirm)) if confirm.has_skip()) =>
        {
            run_confirm_skip(app);
        }
        // Enter resolves with the currently-focused button.
        KeyCode::Enter => {
            if let Some(choice) = app.overlay.modal().and_then(Overlay::confirm_focus) {
                run_confirm_choice(app, choice);
            }
        }
        // Button focus movement. Left group steps toward Yes; right group
        // steps toward No / Skip. Clamped at the ends.
        KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => {
            if let Some(Overlay::TaskConfirmation(confirm)) = app.overlay.modal_mut() {
                confirm.focus_prev();
            }
        }
        KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
            if let Some(Overlay::TaskConfirmation(confirm)) = app.overlay.modal_mut() {
                confirm.focus_next();
            }
        }
        _ => {}
    }
}

```

In `src/tui/handlers/overlay.rs`, delete:

```rust

fn take_task_confirmation(app: &mut App) -> Option<ConfirmState> {
    match app.overlay.close() {
        Some(Overlay::TaskConfirmation(confirm)) => Some(confirm),
        Some(other) => {
            app.overlay.replace(other);
            None
        }
        None => None,
    }
}
```

In `src/tui/modals.rs`, replace:

```rust
//! Confirm + brain-input modal behavior (the state structs live in the
//! crate root so `draw` can read their fields).

use crate::tui::modal_state::{
    BrainInputState, CaptureNoteState, ConfirmChoice, ConfirmIntent, ConfirmKind, ConfirmState,
    ManualSessionRenameState,
};
```

with:

```rust
//! Behavior of the text dialogs, the brain input and the pickers (the state
//! structs live in `modal_state` so `draw` can read their fields).

use crate::tui::modal_state::{BrainInputState, CaptureNoteState, ManualSessionRenameState};
```

In `src/tui/modals.rs`, delete:

```rust
impl ConfirmState {
    pub(crate) fn mark_complete(task_id: String, task_label: String) -> Self {
        Self {
            completion: None,
            kind: ConfirmKind::MarkComplete,
            // Completing a task is constructive — green, not the destructive red.
            intent: ConfirmIntent::Success,
            title: "Confirm".to_owned(),
            prompt: format!("Mark {task_id} as complete?"),
            task_id,
            task_label,
            focus: ConfirmChoice::Yes,
        }
    }

    /// Ctrl+A landed on an empty `/tmp/<today>.md`. Prompts the user to
    /// generate today's agenda before opening it.
    pub(crate) fn generate_agenda() -> Self {
        Self {
            completion: None,
            kind: ConfirmKind::GenerateAgenda,
            // Generating an agenda is constructive.
            intent: ConfirmIntent::Success,
            title: "No agenda for today".to_owned(),
            prompt: "Generate today's agenda?".to_owned(),
            task_id: String::new(),
            task_label: String::new(),
            focus: ConfirmChoice::Yes,
        }
    }

    /// Startup nudge: today's triage habit isn't done. Captures the
    /// habit id + name purely for display; the Yes path always sends a
    /// `/triage` message regardless of which habit is wired in.
    pub(crate) fn run_triage(task_id: String, task_label: String) -> Self {
        Self {
            completion: None,
            kind: ConfirmKind::RunTriage,
            // Running triage is constructive.
            intent: ConfirmIntent::Success,
            title: "Daily triage".to_owned(),
            prompt: "Today's triage isn't done. Run it now?".to_owned(),
            task_id,
            task_label,
            focus: ConfirmChoice::Yes,
        }
    }

    /// The buttons this modal shows, left-to-right. Every modal has
    /// `Yes` / `No`; only the daily-triage nudge adds `Skip`.
    pub(crate) const fn choices(&self) -> &'static [ConfirmChoice] {
        match self.kind {
            ConfirmKind::RunTriage => &[ConfirmChoice::Yes, ConfirmChoice::No, ConfirmChoice::Skip],
            _ => &[ConfirmChoice::Yes, ConfirmChoice::No],
        }
    }

    /// Whether this modal offers the `Skip` button.
    pub(crate) fn has_skip(&self) -> bool {
        self.choices().contains(&ConfirmChoice::Skip)
    }

    /// Move focus one button to the right, clamped at the last choice.
    pub(crate) fn focus_next(&mut self) {
        let choices = self.choices();
        let idx = choices.iter().position(|&c| c == self.focus).unwrap_or(0);
        if idx + 1 < choices.len() {
            self.focus = choices[idx + 1];
        }
    }

    /// Move focus one button to the left, clamped at the first choice.
    pub(crate) fn focus_prev(&mut self) {
        let choices = self.choices();
        let idx = choices.iter().position(|&c| c == self.focus).unwrap_or(0);
        if idx > 0 {
            self.focus = choices[idx - 1];
        }
    }
}
```

In `src/tui/modal_state.rs`, replace:

```rust
//! confirm dialog (with its intent/kind/choice enums),
//! the brain-input composer, the transient flash line, and the windows with a
//! short list. The `App` shell state itself lives in the `tui` root.
```

with:

```rust
//! brain-input composer, the text dialogs, the transient flash line, and the
//! windows with a short list. The confirmation is in
//! [`confirmation`](super::confirmation), and the `App` shell state itself lives
//! in the `tui` root.
```

In `src/tui/modal_state.rs`, delete:

```rust
use avandar_tui_kit::widgets::style::Role;
```

In `src/tui/modal_state.rs`, delete:

```rust

/// Visual intent of a confirm modal — drives the accent (border, title,
/// focused button) and so signals whether the action is constructive or
/// destructive. `Success` is green (e.g. mark-complete), `Danger` is red
/// (e.g. remove).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ConfirmIntent {
    Success,
    Danger,
}

impl ConfirmIntent {
    /// The role the modal's frame, title and chosen button are drawn with.
    pub(crate) const fn role(self) -> Role {
        match self {
            Self::Success => Role::Success,
            Self::Danger => Role::Error,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ConfirmKind {
    MarkComplete,
    /// Triggered when Ctrl+A finds no agenda for today (the `agenda`
    /// helper exited non-zero). Yes path spawns the brain panel with a
    /// "generate today's agenda" prompt.
    GenerateAgenda,
    /// Triggered at tasks-shell startup when the configured daily-triage habit
    /// has not been completed today. Yes path spawns the brain panel
    /// with a `/triage` prompt; the Skip path marks today's triage habit done
    /// deterministically in-process, no agent (see [`ConfirmChoice::Skip`]).
    RunTriage,
}

/// A button in the confirm modal. Every modal has `Yes` / `No`; only the
/// [`ConfirmKind::RunTriage`] modal additionally offers `Skip`, which marks
/// today's Morning Triage habit done deterministically in-process (native
/// completion, no agent) rather than running a pass. See `App::skip_triage`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ConfirmChoice {
    Yes,
    No,
    Skip,
}

/// State for the confirmation modal. Most modals are Yes/No; the
/// daily-triage modal also offers Skip (see [`ConfirmState::choices`]).
/// Bound to a specific task at open time so subsequent navigation can't
/// change what the confirmation actually operates on.
pub(crate) struct ConfirmState {
    /// Which action this confirmation gates. Determines what runs on Yes.
    pub(super) kind: ConfirmKind,
    /// Whether this confirmation is constructive (`Success`, green) or
    /// destructive (`Danger`, red). Drives the modal accent.
    pub(super) intent: ConfirmIntent,
    /// Modal title (rendered in the block border), e.g. "Confirm" or
    /// "Remove T123".
    pub(super) title: String,
    /// Body line shown above the buttons, e.g. "Mark T123 as complete?".
    pub(super) prompt: String,
    /// Task ID this confirmation operates on. Captured at construction.
    pub(super) task_id: String,
    pub(crate) completion: Option<(crate::tasks::removal::model::Identity, chrono::NaiveDate)>,
    /// Task name, shown in a dimmer second line so the user can sanity-
    /// check what they're about to mutate without context-switching to
    /// the list behind the modal.
    pub(super) task_label: String,
    /// Which button is currently focused. Defaults to `Yes` since the user
    /// explicitly invoked the action — they want to confirm, not back out,
    /// in the common case. Movement is constrained to `self.choices()`.
    pub(super) focus: ConfirmChoice,
}
```

In `src/tui/draw/palette.rs`, replace:

```rust
use ratatui::layout::{Rect, Size};
```

with:

```rust
use ratatui::layout::{Rect, Size};
use ratatui::style::Style;
```

In `src/tui/draw/palette.rs`, replace:

```rust
pub(crate) fn draw_window(f: &mut Frame, theme: &Theme, title: &str, window: Rect) -> Rect {
```

with:

```rust
pub(crate) fn draw_window(f: &mut Frame, theme: &Theme, title: &str, window: Rect) -> Rect {
    let title = Span::styled(title.to_owned(), theme.style(Role::Heading));
    draw_framed_window(f, theme.style(Role::Info), title, window)
}

/// The same with a border and a title in a style of their own.
pub(crate) fn draw_framed_window(
    f: &mut Frame,
    border: Style,
    title: Span<'static>,
    window: Rect,
) -> Rect {
```

In `src/tui/draw/palette.rs`, replace:

```rust
        .border_style(theme.style(Role::Info))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(title.to_owned(), theme.style(Role::Heading)),
            Span::raw(" "),
        ]));
```

with:

```rust
        .border_style(border)
        .title(Line::from(vec![Span::raw(" "), title, Span::raw(" ")]));
```

In `src/tui/draw/mod.rs`, replace:

```rust
pub(crate) use crate::tui::draw::palette::draw_window;
use crate::tui::draw::palette::{draw_entry_target_picker, draw_palette};
```

with:

```rust
use crate::tui::draw::palette::{draw_entry_target_picker, draw_palette};
pub(crate) use crate::tui::draw::palette::{draw_framed_window, draw_window};
```

In `src/tui/draw/mod.rs`, replace:

```rust
    draw_brain_input, draw_capture_note, draw_confirm, draw_log_path, draw_log_search,
```

with:

```rust
    draw_brain_input, draw_capture_note, draw_confirmation, draw_log_path, draw_log_search,
```

In `src/tui/draw/mod.rs`, replace:

```rust
        Some(Overlay::TaskConfirmation(state)) => draw_confirm(f, theme, state, area),
        Some(Overlay::SearchConfirmation(state)) => {
            crate::confirm::draw_modal(f, theme, state, main_area);
```

with:

```rust
        Some(Overlay::Confirmation(state)) => {
            // A question about a file stays in the panel that shows the file.
            let area = if state.is_about_a_file() {
                main_area
            } else {
                area
            };
            draw_confirmation(f, theme, state, area);
```

In `src/tui/draw_modals.rs`, replace:

```rust
//! Drawing the confirm + brain-input modals.

mod capture_note;
```

with:

```rust
//! Drawing the modals: the pickers here, and the dialogs in files of their own.

mod capture_note;
mod confirmation;
mod frame;
```

In `src/tui/draw_modals.rs`, replace:

```rust
pub(crate) use capture_note::draw_capture_note;
```

with:

```rust
pub(crate) use capture_note::draw_capture_note;
pub(crate) use confirmation::draw_confirmation;
```

In `src/tui/draw_modals.rs`, replace:

```rust
    layout::{Alignment, Constraint, Direction, Layout, Rect, Size},
```

with:

```rust
    layout::{Constraint, Direction, Layout, Rect, Size},
```

In `src/tui/draw_modals.rs`, replace:

```rust
use crate::render::theme::filled;
use crate::tui::modal_state::{BrainInputState, ConfirmChoice, ConfirmState};

pub(crate) fn draw_confirm(f: &mut Frame, theme: &Theme, state: &ConfirmState, area: Rect) {
    // 60 wide leaves room for moderately long task names; the label is
    // truncated below if it still overflows. Height is 8 to fit the
    // new task-label row between the prompt and the buttons.
    let modal = centered_rect(area, Size::new(60.min(area.width), 8.min(area.height)));
    f.render_widget(Clear, modal);

    // The frame follows the confirmation's intent: success for constructive
    // actions (mark-complete, generate agenda, triage), error for destructive
    // ones (remove).
    let role = state.intent.role();
    let accent = theme.style(role);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(state.title.clone(), accent.add_modifier(Modifier::BOLD)),
            Span::raw(" "),
        ]));
    let inner = block.inner(modal);
    f.render_widget(block, modal);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // spacer
            Constraint::Length(1), // prompt
            Constraint::Length(1), // task label (dim)
            Constraint::Length(1), // spacer
            Constraint::Length(1), // yes / no buttons
            Constraint::Min(0),    // spacer
            Constraint::Length(1), // footer hint
        ])
        .split(inner);

    let prompt = Paragraph::new(Line::from(Span::styled(
        state.prompt.clone(),
        theme.style(Role::Value),
    )))
    .alignment(Alignment::Center);
    f.render_widget(prompt, chunks[1]);

    // Trim the label to fit the inner width with a small margin.
    let max_label_chars = usize::from(inner.width).saturating_sub(4).max(8);
    let label_text = crate::tasks::render::truncate(&state.task_label, max_label_chars);
    let label = Paragraph::new(Line::from(Span::styled(
        label_text,
        theme.style(Role::Muted),
    )))
    .alignment(Alignment::Center);
    f.render_widget(label, chunks[2]);

    let button_style = |focused: bool| {
        if focused {
            filled(theme, role)
        } else {
            theme.style(Role::Muted)
        }
    };
    let mut button_spans = Vec::new();
    for (i, &choice) in state.choices().iter().enumerate() {
        if i > 0 {
            button_spans.push(Span::raw("    "));
        }
        let label = match choice {
            ConfirmChoice::Yes => " Yes ",
            ConfirmChoice::No => " No ",
            ConfirmChoice::Skip => " Skip ",
        };
        button_spans.push(Span::styled(label, button_style(state.focus == choice)));
    }
    let buttons = Paragraph::new(Line::from(button_spans)).alignment(Alignment::Center);
    f.render_widget(buttons, chunks[4]);

    let key_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
    let mut footer_spans = vec![
        Span::styled("y", key_style),
        Span::styled(" yes  ", dim),
        Span::styled("n", key_style),
        Span::styled(" no  ", dim),
    ];
    if state.has_skip() {
        footer_spans.push(Span::styled("s", key_style));
        footer_spans.push(Span::styled(" skip  ", dim));
    }
    footer_spans.extend([
        Span::styled("←/→", key_style),
        Span::styled(" focus  ", dim),
        Span::styled("Enter", key_style),
        Span::styled(" confirm  ", dim),
        Span::styled("Esc", key_style),
        Span::styled(" cancel", dim),
    ]);
    let footer = Paragraph::new(Line::from(footer_spans)).alignment(Alignment::Center);
    f.render_widget(footer, chunks[6]);
}
```

with:

```rust
use crate::tui::modal_state::BrainInputState;
```

In `src/tui/search_view.rs`, delete:

```rust
use crossterm::event::KeyEvent;

use crate::confirm;
```

In `src/tui/search_view.rs`, delete:

```rust
pub(crate) fn route_search_confirm(app: &mut App, k: &KeyEvent) {
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.modal_mut() else {
        return;
    };
    match confirm::handle_key(confirm, *k) {
        confirm::Step::Continue => {}
        confirm::Step::Cancel => {
            app.overlay.close();
        }
        confirm::Step::Accept => {
            if let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.close() {
                match confirm.kind {
                    confirm::ConfirmKind::Pdf => create_pdf_inline(app, &confirm.path),
                    confirm::ConfirmKind::Delete => {
                        if let Err(error) = open_target::move_to_trash(&confirm.path) {
                            crate::logging::log(format!(
                                "brain directory trash failed error={}",
                                crate::logging::format_error_chain(error.as_ref())
                            ));
                        }
                    }
                }
                app.search_refresh();
            }
        }
    }
}

```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
    handle_confirm_key, handle_entry_target_picker_key, handle_help_key, handle_link_picker_key,
    handle_log_path_key, handle_log_search_key, handle_manual_session_rename_key,
    handle_palette_key, handle_session_close_picker_key, handle_session_rename_picker_key,
    handle_sync_log_key, handle_task_target_picker_key,
};
use crate::tui::overlay::{ModalInput, modal_input_target};
use crate::tui::search_view::route_search_confirm;
```

with:

```rust
    handle_confirmation_key, handle_entry_target_picker_key, handle_help_key,
    handle_link_picker_key, handle_log_path_key, handle_log_search_key,
    handle_manual_session_rename_key, handle_palette_key, handle_session_close_picker_key,
    handle_session_rename_picker_key, handle_sync_log_key, handle_task_target_picker_key,
};
use crate::tui::overlay::{ModalInput, modal_input_target};
```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
        ModalInput::TaskConfirmation => handle_confirm_key(app, k, ctrl),
        ModalInput::SearchConfirmation => route_search_confirm(app, k),
```

with:

```rust
        ModalInput::Confirmation => handle_confirmation_key(app, k),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        | ModalInput::TaskConfirmation
        | ModalInput::SearchConfirmation
```

with:

```rust
        | ModalInput::Confirmation
```

In `src/tui/task_removal/render.rs`, replace:

```rust
    let role = crate::tui::modal_state::ConfirmIntent::Danger.role();
```

with:

```rust
    let role = Role::Error;
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
use crate::tui::logs_view::{LogKind, LogsView};
use crate::tui::modal_state::{ConfirmState, FlashKind, LinkPickerState};
```

with:

```rust
use crate::tui::confirmation::Confirmation;
use crate::tui::logs_view::{LogKind, LogsView};
use crate::tui::modal_state::{FlashKind, LinkPickerState};
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
                    .open(Overlay::TaskConfirmation(ConfirmState::generate_agenda()));
```

with:

```rust
                    .open(Overlay::Confirmation(Confirmation::generate_agenda()));
```

In `src/tui/app_actions/entry_commands.rs`, replace:

```rust
use crate::tui::App;
```

with:

```rust
use crate::tui::App;
use crate::tui::confirmation::Confirmation;
```

In `src/tui/app_actions/entry_commands.rs`, replace:

```rust
                let _ =
                    self.overlay
                        .open(Overlay::SearchConfirmation(crate::confirm::Confirm::pdf(
                            path.to_path_buf(),
                        )));
```

with:

```rust
                let _ = self
                    .overlay
                    .open(Overlay::Confirmation(Confirmation::create_pdf(
                        path.to_path_buf(),
                    )));
```

In `src/tui/app_actions/entry_commands.rs`, replace:

```rust
                let _ = self.overlay.open(Overlay::SearchConfirmation(
                    crate::confirm::Confirm::delete(path.to_path_buf()),
                ));
```

with:

```rust
                let _ = self
                    .overlay
                    .open(Overlay::Confirmation(Confirmation::move_to_trash(
                        path.to_path_buf(),
                    )));
```

In `src/tui/app_actions/task_commands.rs`, replace:

```rust
use crate::tui::modal_state::{BrainInputState, ConfirmState, FlashKind};
```

with:

```rust
use crate::tui::confirmation::Confirmation;
use crate::tui::modal_state::{BrainInputState, FlashKind};
```

In `src/tui/app_actions/task_commands.rs`, replace:

```rust
                let mut confirmation =
                    ConfirmState::mark_complete(target.id.clone(), target.label.clone());
                confirmation.completion = Some((identity, chrono::Local::now().date_naive()));
                let _ = self.overlay.open(Overlay::TaskConfirmation(confirmation));
```

with:

```rust
                let today = chrono::Local::now().date_naive();
                let _ = self
                    .overlay
                    .open(Overlay::Confirmation(Confirmation::complete_task(
                        identity, today,
                    )));
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
use crate::tui::modal_state::{ConfirmKind, ConfirmState, FlashKind};
```

with:

```rust
use crate::tui::confirmation::{Confirmation, ConfirmedAction};
use crate::tui::modal_state::FlashKind;
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
                .open(Overlay::TaskConfirmation(ConfirmState::run_triage(
                    nudge.task_id,
```

with:

```rust
                .open(Overlay::Confirmation(Confirmation::run_triage(
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
            Some(Overlay::TaskConfirmation(confirm)) if confirm.kind == ConfirmKind::RunTriage => {
```

with:

```rust
            Some(Overlay::Confirmation(confirmation))
                if *confirmation.action() == ConfirmedAction::RunTriage =>
            {
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
                        .open(Overlay::TaskConfirmation(ConfirmState::run_triage(
                            nudge.task_id,
```

with:

```rust
                        .open(Overlay::Confirmation(Confirmation::run_triage(
```

In `src/tui/state/tasks/triage.rs`, delete:

```rust
    pub(crate) task_id: String,
```

In `src/tui/state/tasks/triage.rs`, delete:

```rust
            task_id: habit.id.clone(),
```

- [ ] **Step 6: Give the tests that open one the new names**

In `src/tui/state/tasks/tests.rs`, delete:

```rust
    assert_eq!(target.task_id, "H1");
```

In `src/tui/tests/state_misc.rs`, replace:

```rust
//! Tests for shell_quote, BrainInputState::finalize, the ConfirmState
//! constructors / choices / intents, mouse hit-testing, and the submit countdown.

use avandar_tui_kit::widgets::style::Role;
```

with:

```rust
//! Tests for shell_quote, BrainInputState::finalize, mouse hit-testing, and the
//! submit countdown.
```

In `src/tui/tests/state_misc.rs`, replace:

```rust
use crate::tui::modal_state::{
    BrainInputState, ConfirmChoice, ConfirmIntent, ConfirmKind, ConfirmState,
};
```

with:

```rust
use crate::tui::modal_state::BrainInputState;
```

In `src/tui/tests/state_misc.rs`, delete:

```rust
// --- ConfirmState constructors ---

#[test]
fn generate_agenda_ctor_uses_correct_kind_and_title() {
    let s = ConfirmState::generate_agenda();
    assert_eq!(s.kind, ConfirmKind::GenerateAgenda);
    assert!(s.title.contains("agenda"));
    assert_eq!(s.focus, ConfirmChoice::Yes, "Yes should be default-focused");
}

#[test]
fn run_triage_ctor_carries_task_id_and_label() {
    let s = ConfirmState::run_triage("H31".to_owned(), "Morning Triage".to_owned());
    assert_eq!(s.kind, ConfirmKind::RunTriage);
    assert_eq!(s.task_id, "H31");
    assert_eq!(s.task_label, "Morning Triage");
}

// --- ConfirmChoice: the triage modal alone offers a third "Skip" button ---

#[test]
fn triage_confirm_offers_yes_no_skip() {
    let s = ConfirmState::run_triage("H31".to_owned(), "Morning Triage".to_owned());
    assert_eq!(
        s.choices(),
        &[ConfirmChoice::Yes, ConfirmChoice::No, ConfirmChoice::Skip]
    );
    assert!(s.has_skip());
}

#[test]
fn non_triage_confirms_are_yes_no_only() {
    for s in [
        ConfirmState::mark_complete("T1".to_owned(), "x".to_owned()),
        ConfirmState::generate_agenda(),
    ] {
        assert_eq!(s.choices(), &[ConfirmChoice::Yes, ConfirmChoice::No]);
        assert!(!s.has_skip());
    }
}

#[test]
fn confirm_focus_defaults_to_yes() {
    assert_eq!(
        ConfirmState::run_triage("H1".to_owned(), "T".to_owned()).focus,
        ConfirmChoice::Yes
    );
    assert_eq!(
        ConfirmState::mark_complete("T1".to_owned(), "x".to_owned()).focus,
        ConfirmChoice::Yes
    );
}

#[test]
fn triage_focus_walks_all_three_and_clamps_at_the_ends() {
    let mut s = ConfirmState::run_triage("H1".to_owned(), "T".to_owned());
    s.focus_next();
    assert_eq!(s.focus, ConfirmChoice::No);
    s.focus_next();
    assert_eq!(s.focus, ConfirmChoice::Skip);
    s.focus_next();
    assert_eq!(s.focus, ConfirmChoice::Skip, "clamps at the right end");
    s.focus_prev();
    assert_eq!(s.focus, ConfirmChoice::No);
    s.focus_prev();
    assert_eq!(s.focus, ConfirmChoice::Yes);
    s.focus_prev();
    assert_eq!(s.focus, ConfirmChoice::Yes, "clamps at the left end");
}

#[test]
fn binary_confirm_focus_never_reaches_skip() {
    let mut s = ConfirmState::mark_complete("T1".to_owned(), "x".to_owned());
    s.focus_next();
    assert_eq!(s.focus, ConfirmChoice::No);
    s.focus_next();
    assert_eq!(s.focus, ConfirmChoice::No, "no Skip button to move onto");
}

// The daily-triage modal's Skip button no longer sends a brain prompt: it
// completes the managed daily-triage occurrence deterministically in-process.
// The end-to-end App test lives in `app_brain::tests::triage`
// (`skip_button_marks_managed_daily_triage_done_without_launching_an_agent`);
// the pure completion logic is covered in
// `tasks::triage_habits::complete_managed`.

// --- ConfirmIntent: green for constructive, red for destructive ---

#[test]
fn mark_complete_is_a_success_intent() {
    // Completing a task is constructive, so the modal reads green.
    let s = ConfirmState::mark_complete("T1".to_owned(), "x".to_owned());
    assert_eq!(s.intent, ConfirmIntent::Success);
}

#[test]
fn agenda_and_triage_are_success_intents() {
    assert_eq!(
        ConfirmState::generate_agenda().intent,
        ConfirmIntent::Success
    );
    assert_eq!(
        ConfirmState::run_triage("H1".to_owned(), "Triage".to_owned()).intent,
        ConfirmIntent::Success
    );
}

#[test]
fn a_constructive_confirm_looks_like_success_and_a_destructive_one_like_an_error() {
    assert_eq!(ConfirmIntent::Success.role(), Role::Success);
    assert_eq!(ConfirmIntent::Danger.role(), Role::Error);
}

```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
use crate::main_view::MainView;
```

with:

```rust
use crate::main_view::MainView;
use crate::tui::confirmation::ConfirmedAction;
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    let Some(Overlay::TaskConfirmation(confirm)) = app.overlay.modal() else {
        panic!("expected a confirmation, got another overlay");
    };
    &confirm.task_id
```

with:

```rust
    let Some(Overlay::Confirmation(confirmation)) = app.overlay.modal() else {
        panic!("expected a confirmation, got another overlay");
    };
    let ConfirmedAction::CompleteTask { identity, .. } = confirmation.action() else {
        panic!("expected a confirmation of a task");
    };
    &identity.task_id
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.modal() else {
        panic!("choosing an entry should raise the delete confirmation");
    };
    assert!(confirm.path.starts_with(app.context.workspace_root()));
```

with:

```rust
    let Some(Overlay::Confirmation(confirmation)) = app.overlay.modal() else {
        panic!("choosing an entry should raise the delete confirmation");
    };
    let ConfirmedAction::MoveToTrash(path) = confirmation.action() else {
        panic!("expected a confirmation of the deletion");
    };
    assert!(path.starts_with(app.context.workspace_root()));
```

In `src/tui/app_brain/tests/hints.rs`, replace:

```rust
        Some(Overlay::SearchConfirmation(_))
```

with:

```rust
        Some(Overlay::Confirmation(_))
```

In `src/tui/app_brain/tests/overlay_draw.rs`, replace:

```rust
use super::*;
```

with:

```rust
use super::*;
use crate::tui::confirmation::Confirmation;
```

In `src/tui/app_brain/tests/overlay_draw.rs`, replace:

```rust
        Overlay::SearchConfirmation(crate::confirm::Confirm::pdf(PathBuf::from("plan.md"))),
```

with:

```rust
        Overlay::Confirmation(Confirmation::create_pdf(PathBuf::from("plan.md"))),
```

In `src/tui/app_brain/tests/skill_session.rs`, replace:

```rust
        .replace(crate::tui::overlay::Overlay::TaskConfirmation(
            crate::tui::modal_state::ConfirmState::run_triage(
                "H35".to_owned(),
                "Morning Triage".to_owned(),
            ),
        ));
    crate::tui::handlers::run_confirm_skip(&mut app);
```

with:

```rust
        .replace(crate::tui::overlay::Overlay::Confirmation(
            crate::tui::confirmation::Confirmation::run_triage("Morning Triage".to_owned()),
        ));
    crate::tui::handlers::handle_confirmation_key(&mut app, &KeyCode::Char('s').into());
```

In `src/tui/app_brain/tests/task_mutation_queue.rs`, replace:

```rust
        Some(Overlay::TaskConfirmation(_))
```

with:

```rust
        Some(Overlay::Confirmation(_))
```

In `src/tui/app_brain/tests/task_mutation_snapshots.rs`, replace:

```rust
            Some(Overlay::TaskConfirmation(_))
```

with:

```rust
            Some(Overlay::Confirmation(_))
```

In `src/tui/app_brain/tests/tree.rs`, replace:

```rust
use crate::tui::action::GlobalAction;
```

with:

```rust
use crate::tui::action::GlobalAction;
use crate::tui::confirmation::ConfirmedAction;
```

In `src/tui/app_brain/tests/tree.rs`, replace:

```rust
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.modal() else {
        panic!("no question");
    };
    assert_eq!(confirm.path, projects(&app).join(name));
```

with:

```rust
    let Some(Overlay::Confirmation(confirmation)) = app.overlay.modal() else {
        panic!("no question");
    };
    let trashed = ConfirmedAction::MoveToTrash(projects(&app).join(name));
    assert_eq!(*confirmation.action(), trashed);
```

In `src/tui/app_brain/tests/tree.rs`, replace:

```rust
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.modal() else {
        panic!("no question");
    };
    assert_eq!(confirm.path, projects(&app).join("a.md"));
```

with:

```rust
    let Some(Overlay::Confirmation(confirmation)) = app.overlay.modal() else {
        panic!("no question");
    };
    let trashed = ConfirmedAction::MoveToTrash(projects(&app).join("a.md"));
    assert_eq!(*confirmation.action(), trashed);
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
use crate::tasks::shortcuts::create_help;
```

with:

```rust
use crate::tasks::shortcuts::create_help;
use crate::tui::confirmation::{Confirmation, ConfirmedAction};
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
    assert!(
        matches!(app.overlay.modal(), Some(Overlay::TaskConfirmation(confirmation))
                if confirmation.kind == crate::tui::modal_state::ConfirmKind::RunTriage
        )
    );
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::Confirmation(confirmation))
            if *confirmation.action() == ConfirmedAction::RunTriage
    ));
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
    app.overlay.replace(Overlay::TaskConfirmation(
        crate::tui::modal_state::ConfirmState::run_triage(
            "H1".to_owned(),
            "Morning Triage".to_owned(),
        ),
    ));
```

with:

```rust
    app.overlay
        .replace(Overlay::Confirmation(Confirmation::run_triage(
            "Morning Triage".to_owned(),
        )));
```

In `tests/tui_state_aggregates_architecture/encapsulation.rs`, replace:

```rust
        (
            "struct",
            "DailyTriageNudge",
            "pub(crate)task_id:String,pub(crate)task_label:String,",
        ),
```

with:

```rust
        ("struct", "DailyTriageNudge", "pub(crate)task_label:String,"),
```

- [ ] **Step 7: Run the tests**

Run: `cargo test --profile fast-test --lib -- confirmation overlay triage command_targets hints tree skill_session task_mutation state_misc`

Expected: PASS.

- [ ] **Step 8: Update the docs**

In `docs/architecture.md`, replace:

```markdown
### `confirm.rs`
The shared yes/no confirmation modal. Like the palette, it has **no screen of
its own**: the shell holds a `Confirm { path, kind, yes }` in its active overlay, the host
drives its pure `handle_key` (returns `Continue`/`Cancel`/`Accept`), and paints
it with `draw_modal` as a centered overlay. `ConfirmKind` selects the flavor:
**Pdf** (green, defaults to Yes; opened by `Ctrl-G` on a `.md` file) and
**Delete** (red, defaults to **No** because it's destructive; opened by
`Ctrl-D` on any entry). The pure `accent`/`title`/`question` helpers key off
`kind`; on `Accept` the host converts (Pdf) or trashes (Delete) in place. The
key handling, the kind-keyed chrome, and the button styling are unit-tested.
```

with:

```markdown
### `tui/confirmation.rs`
The shell's one confirmation. A `Confirmation` is a question on the toolkit's
`ConfirmState` and a `ConfirmedAction`, which says what a Yes does and to what:
complete a task, write the agenda, run the triage, make a PDF, or move an entry
to the Trash. The action is fixed when the dialog opens, so nothing that changes
behind it can change what it applies to. Moving to the Trash is red and starts
on **No**, because it takes something away; the others are green and start on
Yes. Only the triage question has **Skip**. `handlers/confirmation.rs` does what
was answered, and `draw_modals/confirmation.rs` draws it.
```

In `docs/architecture.md`, replace:

```markdown
task confirmation, search confirmation, link picker, assignee filter, help, and
```

with:

```markdown
confirmation, link picker, assignee filter, help, and
```

In `docs/architecture.md`, replace:

```markdown
receives `App`. The logs renderer accepts only the selected `LogsView`. Overlays span that composed shell; the
search confirmation stays centered inside the search `main_area`, matching the
picker's pre-shell render.
```

with:

```markdown
receives `App`. The logs renderer accepts only the selected `LogsView`. Overlays span that composed shell; a
question about a file stays centered inside the search `main_area`, next to the
file it is about.
```

In `docs/architecture.md`, replace:

```markdown
`app_*`, `shell`) are the tasks view's. The windows with a short list are in
```

with:

```markdown
`app_*`, `shell`) are the tasks view's. The yes/no questions and the dialogs one
types in share one frame and one row of keys (`draw_modals/frame.rs`). The windows
with a short list are in
```

In `docs/architecture.md`, replace:

```markdown
structs (`ConfirmState`, `BrainInputState`,
`SessionRenamePickerState`, `SessionClosePickerState`,
`ManualSessionRenameState`, `HelpState`,
`SyncLogState`, `LinkPickerState`, `AssigneeFilterState`, and the confirm enums)
```

with:

```markdown
structs (`BrainInputState`,
`SessionRenamePickerState`, `SessionClosePickerState`,
`ManualSessionRenameState`, `HelpState`,
`SyncLogState`, `LinkPickerState`, and `AssigneeFilterState`)
```

In `docs/data-model.md`, replace:

```markdown
a file / markdown) and `confirm::Confirm` data, and the persistent shell stores
```

with:

```markdown
a file / markdown), and the persistent shell stores
```

In `docs/data-model.md`, replace:

```markdown
without a picker. Search confirmation holds the target `path`, a `ConfirmKind`
(`Pdf` → green, defaults Yes; `Delete` → red, defaults No), and the highlighted
button. On `Accept`, Pdf converts the file in place and Delete trashes it; the
picker refreshes and the shell stays open.
```

with:

```markdown
without a picker. A `Confirmation` holds a `ConfirmedAction` with the path or the
task it applies to. On Yes, `CreatePdf` converts the file in place and
`MoveToTrash` trashes it; the picker refreshes and the shell stays open.
```

In `docs/decisions.md`, replace:

```markdown
key router and draw pass exhaustively match the same enum. Task and search
confirmations remain distinct variants because their accepted actions are
different; the single owner does not unify their behavior.
```

with:

```markdown
key router and draw pass exhaustively match the same enum. There is one
confirmation, and what a Yes does is a value of the closed enum
`ConfirmedAction`.
```

In `docs/decisions.md`, replace:

```markdown
`ConfirmKind::RunTriage` modal, so an unrelated confirmation the user opened in
```

with:

```markdown
`ConfirmedAction::RunTriage` question, so an unrelated confirmation the user opened in
```

In `docs/decisions.md`, replace:

```markdown

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

with:

```markdown

## Why brain's dialogs are the toolkit's

brain had two confirmations with a handler each, and every dialog with text read
its keys itself. None could move the cursor inside what was typed. The fields,
the buttons and the lists of choices are the toolkit's now, and brain says what
is asked and what an answer does.

- **One confirmation.** What a Yes does is a value, with the task or the path it
  applies to, made when the dialog opens. The focus goes around at the ends. A
  deletion still starts on No.

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

In `docs/glossary.md`, replace:

```markdown
| **confirm modal** | The Yes/No (or Yes/No/Skip) overlay for destructive or expensive actions. | `confirm` / `ConfirmState` |
```

with:

```markdown
| **confirm modal** | The Yes/No (or Yes/No/Skip) overlay for destructive or expensive actions. | `tui::confirmation::Confirmation` |
```

In `docs/integrations.md`, replace:

```markdown
- **Confirmed first.** Both entry points route through the red `confirm.rs`
  modal (default **No**); the trash only runs on `Accept`.
```

with:

```markdown
- **Confirmed first.** Both entry points route through the red confirmation
  (default **No**); the trash only runs on Yes.
```

In `docs/testing.md`, replace:

```markdown
- **The confirmation modal** (`confirm.rs`). `handle_key` as a pure state
  machine: PDF is Yes-by-default so Enter accepts while Delete is No-by-default
  so a stray Enter cancels, toggling flips it, `y`/`n` answer directly,
  `Esc`/`Ctrl-c` cancel; plus each `ConfirmKind` carries its own accent
  (green/red), title, and question, the selected button carries the accent
  fill, and the modal shows just the file name.
```

with:

```markdown
- **The confirmation** (`tui/confirmation/tests.rs`). Each test runs over every
  question brain asks: Enter gives the safe answer, so a deletion needs more than
  a stray Enter; `y` and `n` answer whatever has the focus; only the triage can be
  skipped; leaving is a No. The keys themselves are the toolkit's and are tested
  there.
```

In `docs/testing.md`, replace:

```markdown
| `src/<module>.rs` → `#[cfg(test)] mod tests` | Pure-function unit tests for that module's branches (paths, settings, config, open_target, picker, palette, confirm, render, session, entry). |
```

with:

```markdown
| `src/<module>.rs` → `#[cfg(test)] mod tests` | Pure-function unit tests for that module's branches (paths, settings, config, open_target, picker, palette, render, session, entry). |
```

- [ ] **Step 9: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src tests docs
git commit -m "refactor: ask every yes or no with one dialog (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: The deletion as a choice

**Files:** Create `src/tui/task_removal/details.rs`,
`src/tui/task_removal/dialog.rs` and `src/tui/task_removal/paging_tests.rs`. Change
`src/tui/task_removal/actions.rs`,
`src/tui/task_removal/input.rs`, `src/tui/task_removal/mod.rs`,
`src/tui/task_removal/render.rs`, `src/tui/task_removal/render_tests.rs`,
`src/tui/task_removal/state.rs`, `src/tui/task_mutation/coordinator.rs`,
`src/tui/draw_modals.rs`,
`src/tui/app_brain/tests/native_task_removal_hotkey.rs` and five docs.

- [ ] **Step 1: Write the failing tests**

The new ones are about an Enter that was meant for the screen before, where the
highlight kept its number while the rows under it changed, and about what each
choice does in a window that cuts its row. The page keys have a file of their own:
it reads the details from the screen, with none, one, three, five and eleven rows
of them in sight, to both ends and back, after a resize, and before a drawing.

Create `src/tui/task_removal/paging_tests.rs`:

```rust
//! What Page Up and Page Down do to the details, read from the screen.

use crossterm::event::KeyCode;

use super::super::super::{RemovalScreen, RemovalState, actions::choices};
use super::{draw_rows, press, state_with_every_choice};

/// Narrow enough to wrap what the choices do.
const WIDTH: u16 = 44;

/// Heights at that width, and how many rows of the details they show.
const NO_ROW: u16 = 8;
const ONE_ROW: u16 = 9;
const THREE_ROWS: u16 = 16;
const FIVE_ROWS: u16 = 18;
const ELEVEN_ROWS: u16 = 24;

/// The choice that is highlighted while the details move.
const CHOICE: usize = 3;

fn create_state() -> RemovalState {
    let mut state = state_with_every_choice();
    for _ in 0..CHOICE {
        press(&mut state, KeyCode::Down);
    }
    state
}

/// The rows of the details that a window of this size shows.
fn draw_details(state: &mut RemovalState, width: u16, height: u16) -> Vec<String> {
    let is_choice = |row: &str| {
        matches!(row, "Cancel" | "Delete task [d]")
            || ["›", "●", "○"].iter().any(|mark| row.starts_with(mark))
    };
    draw_rows(state, width, height)
        .into_iter()
        .skip_while(|row| row != "Delete this task?")
        .skip(1)
        .take_while(|row| !is_choice(row))
        .collect()
}

/// Every row of the details at this width, read without a page key.
fn read_all_details(width: u16) -> Vec<String> {
    let mut state = create_state();
    let mut rows = draw_details(&mut state, width, ONE_ROW);
    while state.dialog().scroll_by(1) == 1 {
        rows.extend(draw_details(&mut state, width, ONE_ROW));
    }
    rows
}

/// Which row of the details stands at the top of the window.
fn find_first_row(state: &mut RemovalState, width: u16, height: u16) -> usize {
    let shown = draw_details(state, width, height);
    let all = read_all_details(width);
    let mut places = (0..all.len()).filter(|first| all[*first..].starts_with(&shown));
    let first_row = places.next().expect("the window shows rows of the details");
    assert_eq!(places.next(), None, "{shown:#?}");
    first_row
}

/// Presses the key once more than the way takes, and compares every screen with
/// the rows that have to be there.
fn assert_pages(state: &mut RemovalState, code: KeyCode, height: u16, first_rows: &[usize]) {
    let all = read_all_details(WIDTH);
    for first_row in first_rows {
        let shown = draw_details(state, WIDTH, height);
        assert_eq!(shown, all[*first_row..first_row + shown.len()], "{height}");
        press(state, code);
        assert_eq!(state.dialog().highlighted_choice(), Some(CHOICE));
    }
    let shown = draw_details(state, WIDTH, height);
    let last_row = *first_rows.last().expect("a way has an end");
    assert_eq!(shown, all[last_row..last_row + shown.len()], "{height}");
}

/// Every row comes by on the way down and on the way up.
#[test]
fn a_page_moves_by_the_rows_that_show_and_by_five_at_most() {
    let all = read_all_details(WIDTH);
    let sizes = [
        (ONE_ROW, 1, 1),
        (THREE_ROWS, 3, 3),
        (FIVE_ROWS, 5, 5),
        (ELEVEN_ROWS, 11, 5),
    ];
    for (height, num_shown, step) in sizes {
        let mut state = create_state();
        assert_eq!(draw_details(&mut state, WIDTH, height).len(), num_shown);
        let last_page = all.len() - num_shown;
        let down: Vec<usize> = (0..last_page).step_by(step).chain([last_page]).collect();
        let up: Vec<usize> = (0..=last_page).rev().step_by(step).chain([0]).collect();

        assert_pages(&mut state, KeyCode::PageDown, height, &down);
        assert_pages(&mut state, KeyCode::PageUp, height, &up);
    }
}

#[test]
fn a_page_moves_nothing_where_no_row_of_the_details_shows() {
    for code in [KeyCode::PageDown, KeyCode::PageUp] {
        let mut state = create_state();
        // To the end of a wrapped line, which another width wraps elsewhere.
        for _ in 0..7 {
            draw_details(&mut state, WIDTH, ONE_ROW);
            press(&mut state, KeyCode::PageDown);
        }
        assert_eq!(draw_details(&mut state, WIDTH, ONE_ROW), ["T9)."]);
        let before = draw_details(&mut state, WIDTH, FIVE_ROWS);

        // Another width too: the rows are wrapped again, and still none moves.
        for width in [WIDTH, 30] {
            assert_eq!(
                draw_details(&mut state, width, NO_ROW),
                Vec::<String>::new()
            );
            press(&mut state, code);
            press(&mut state, code);
            assert_eq!(state.dialog().highlighted_choice(), Some(CHOICE));
        }

        assert_eq!(draw_details(&mut state, WIDTH, FIVE_ROWS), before);
    }
}

#[test]
fn a_page_is_worked_out_again_after_a_resize() {
    let mut state = create_state();
    let windows = [
        (WIDTH, ELEVEN_ROWS, KeyCode::PageDown, 5),
        (WIDTH, FIVE_ROWS, KeyCode::PageDown, 5),
        (WIDTH, THREE_ROWS, KeyCode::PageDown, 3),
        (30, THREE_ROWS, KeyCode::PageDown, 3),
        (WIDTH, FIVE_ROWS, KeyCode::PageUp, 5),
        (30, THREE_ROWS, KeyCode::PageUp, 3),
        (WIDTH, ELEVEN_ROWS, KeyCode::PageUp, 5),
    ];
    for (width, height, code, step) in windows {
        let before = find_first_row(&mut state, width, height);
        press(&mut state, code);
        let after = find_first_row(&mut state, width, height);
        assert_eq!(before.abs_diff(after), step, "{width}x{height} {code:?}");
        assert_eq!(state.dialog().highlighted_choice(), Some(CHOICE));
    }
}

/// A choice may build the dialog again between two drawings.
#[test]
fn a_page_moves_nothing_before_the_details_are_drawn() {
    let mut state = create_state();
    let start = draw_details(&mut state, WIDTH, FIVE_ROWS);
    let RemovalScreen::Preview(plan) = &mut state.screen else {
        unreachable!()
    };
    plan.options.dependents = crate::tasks::removal::model::Dependents::Unlink;

    press(&mut state, KeyCode::PageDown);

    assert_eq!(draw_details(&mut state, WIDTH, FIVE_ROWS), start);
}

#[test]
fn what_every_choice_does_can_be_read_in_a_narrow_window() {
    for (width, height) in [(30, 16), (30, 30), (44, 16), (60, 24), (80, 24), (120, 40)] {
        let mut state = create_state();
        let mut read = draw_details(&mut state, width, height);
        let num_shown = read.len();
        for _ in 0..99 {
            press(&mut state, KeyCode::PageDown);
            let page = draw_details(&mut state, width, height);
            let num_known = (0..=num_shown)
                .rev()
                .find(|num_rows| read.ends_with(&page[..*num_rows]));
            read.extend_from_slice(&page[num_known.unwrap_or_default()..]);
        }
        let details = read
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for (action, label) in choices(&state) {
            let Some(explanation) = action.explanation() else {
                continue;
            };
            let label = label.trim_start_matches(|mark: char| !mark.is_alphanumeric());
            assert!(explanation.starts_with(label), "{explanation}");
            assert!(
                details.contains(&explanation),
                "{width}x{height}: {details}"
            );
        }
    }
}
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::Role;

use super::{RemovalScreen, RemovalState, lines};
use crate::render::theme::{create_dark_theme, filled};
use crate::tasks::removal::model::{FileEdit, Options, RemovalPlan};
```

with:

```rust
use avandar_tui_kit::widgets::input::ChoiceOutcome;
use avandar_tui_kit::widgets::style::Role;
use crossterm::event::{KeyCode, KeyEvent};

use super::super::{RemovalScreen, actions::Action, details::create_details};
use super::RemovalState;
use crate::render::theme::create_dark_theme;
use crate::tasks::removal::model::{ExternalAction, FileEdit, Options, RemovalPlan};

#[path = "paging_tests.rs"]
mod paging;

```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
        targets: vec!["T1".into()],
        options: Options::default(),
        operation_id: None,
        notice: String::new(),
        abandon_confirm: false,
        scroll: 0,
        selected: 0,
        screen: RemovalScreen::Preview(RemovalPlan {
            pending_consent: None,
            presentation_labels: std::collections::BTreeMap::new(),
            maintenance: None,
```

with:

```rust
        targets: vec!["T1".into()],
        options: Options::default(),
        operation_id: None,
        notice: String::new(),
        abandon_confirm: false,
        dialog: None,
        screen: RemovalScreen::Preview(RemovalPlan {
            pending_consent: None,
            presentation_labels: std::collections::BTreeMap::new(),
            maintenance: None,
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
}

#[test]
fn native_task_removal_preview_shows_relationship_effects_and_plain_policy_choices() {
```

with:

```rust
}

fn dialog_text(state: &RemovalState) -> String {
    let details = create_details(state);
    [vec![details.heading], details.lines].concat().join("\n")
}

fn press(state: &mut RemovalState, code: KeyCode) {
    let _ = state.handle_key(&KeyEvent::from(code));
}

#[test]
fn native_task_removal_preview_shows_relationship_effects_and_plain_policy_choices() {
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    let mut state = preview_state();
    let text = lines(&state).join("\n");
```

with:

```rust
    let mut state = preview_state();
    let text = dialog_text(&state);
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    state.operation_id = Some("saved-operation".into());
    let text = lines(&state).join("\n");
```

with:

```rust
    state.operation_id = Some("saved-operation".into());
    let text = dialog_text(&state);
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
        super::choices(&state)
```

with:

```rust
        super::super::actions::choices(&state)
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    assert!(!lines(&state).join("\n").contains("[p]"));
```

with:

```rust
    assert!(!dialog_text(&state).contains("[p]"));
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    assert!(!lines(&state).join("\n").contains("[r]"));
```

with:

```rust
    assert!(!dialog_text(&state).contains("[r]"));
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
        targets: vec!["T2".into()],
        options: Options::default(),
        operation_id: None,
        notice: String::new(),
        abandon_confirm: false,
        scroll: 0,
        selected: 0,
        screen: RemovalScreen::Preview(RemovalPlan {
            pending_consent: None,
            presentation_labels: std::collections::BTreeMap::new(),
            maintenance: None,
```

with:

```rust
        targets: vec!["T2".into()],
        options: Options::default(),
        operation_id: None,
        notice: String::new(),
        abandon_confirm: false,
        dialog: None,
        screen: RemovalScreen::Preview(RemovalPlan {
            pending_consent: None,
            presentation_labels: std::collections::BTreeMap::new(),
            maintenance: None,
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    };
    let text = lines(&state).join("\n");
```

with:

```rust
    };
    let text = dialog_text(&state);
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    let mut state = preview_state();
    state.notice = "Long detail ".repeat(40);
    state.scroll = u16::MAX;
    state.selected = 3;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(44, 16)).unwrap();
    terminal
        .draw(|frame| super::draw(frame, &create_dark_theme(), &mut state, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let text: String = buffer
```

with:

```rust
    let theme = create_dark_theme();
    let mut state = preview_state();
    state.notice = "Long detail ".repeat(40);
    for _ in 0..3 {
        press(&mut state, KeyCode::Down);
    }
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(44, 16)).unwrap();
    let mut screen = |state: &mut RemovalState| {
        terminal
            .draw(|frame| super::draw(frame, &theme, state, frame.area()))
            .unwrap();
        terminal.backend().buffer().clone()
    };
    let start = screen(&mut state);
    for _ in 0..99 {
        press(&mut state, KeyCode::PageDown);
    }
    let end = screen(&mut state);
    press(&mut state, KeyCode::PageUp);
    let above_the_end = screen(&mut state);

    let text: String = end
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    assert!(
        state.scroll < u16::MAX,
        "scroll must clamp at the end so PageUp responds immediately"
    );
    assert!(text.contains("Esc close"), "{text}");
    assert!(buffer.content.iter().any(|cell| {
        cell.style()
            .patch(filled(&create_dark_theme(), Role::Error))
            == cell.style()
    }));
```

with:

```rust
    assert!(text.contains("Esc close"), "{text}");
    assert!(text.contains("› ○ Stop waiting"), "{text}");
    assert_ne!(start, end);
    assert_ne!(end, above_the_end, "a page up past the end moves at once");
}

/// The rows move when a choice changes what can be done. An Enter meant for the
/// choice before must not land on the deletion.
#[test]
fn a_changed_dialog_starts_on_the_choice_that_only_closes_it() {
    let mut state = preview_state();
    let RemovalScreen::Preview(plan) = &mut state.screen else {
        unreachable!()
    };
    let blocker = crate::tasks::removal::model::Problem::new(
        "dependents_exist",
        "T2 depends on removed T1",
        serde_json::json!({}),
    );
    plan.blockers.push(blocker);
    press(&mut state, KeyCode::Down);
    assert_eq!(state.dialog().highlighted_choice(), Some(1));

    let RemovalScreen::Preview(plan) = &mut state.screen else {
        unreachable!()
    };
    plan.blockers.clear();

    let outcome = state.handle_key(&KeyEvent::from(KeyCode::Enter));
    assert_eq!(outcome, ChoiceOutcome::Answered(Action::Close));
}

/// A preview with every choice about other tasks and issues.
fn state_with_every_choice() -> RemovalState {
    let mut state = preview_state();
    let RemovalScreen::Preview(plan) = &mut state.screen else {
        unreachable!()
    };
    plan.external.push(ExternalAction {
        adapter: "tracker".into(),
        issue: "DEMO-1".into(),
        action_id: "private".into(),
    });
    state
}

/// The rows of the dialog in a window of this size, without its border.
fn draw_rows(state: &mut RemovalState, width: u16, height: u16) -> Vec<String> {
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| super::draw(frame, &create_dark_theme(), state, frame.area()))
        .unwrap();
    let cells = &terminal.backend().buffer().content;
    let rows = cells.chunks(usize::from(width)).map(|row| {
        let row: String = row.iter().map(ratatui::buffer::Cell::symbol).collect();
        row.trim_matches(|character: char| " │".contains(character))
            .to_owned()
    });
    rows.collect()
}

#[test]
fn another_window_size_keeps_the_choice_and_its_explanation() {
    let mut state = state_with_every_choice();
    for _ in 0..3 {
        press(&mut state, KeyCode::Down);
    }
    for (width, height) in [(80, 24), (30, 16), (120, 40), (44, 16)] {
        let rows = draw_rows(&mut state, width, height);
        let is_shown = rows.iter().any(|row| row.starts_with("› ○ Stop waiting"));
        assert!(is_shown, "{rows:#?}");
        assert_eq!(state.dialog().highlighted_choice(), Some(3));
    }
}

#[test]
fn a_letter_never_chooses() {
    let mut state = preview_state();
    press(&mut state, KeyCode::Down);
    for letter in ['l', 'd', ' ', 'D', 'j', 'h', '1'] {
        let outcome = state.handle_key(&KeyEvent::from(KeyCode::Char(letter)));
        assert_eq!(outcome, ChoiceOutcome::Ignored, "{letter}");
    }
    assert_eq!(state.dialog().highlighted_choice(), Some(1));
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    state.screen = RemovalScreen::Running { operation_id: None };
    let text = lines(&state).join("\n");
```

with:

```rust
    state.screen = RemovalScreen::Running { operation_id: None };
    let text = dialog_text(&state);
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
        state.selected = selected;
```

with:

```rust
        assert!(state.dialog().highlight_choice(selected));
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
        ));
    }
}
```

with:

```rust
        ));
    }
}

#[test]
fn native_task_removal_ctrl_backspace_asks_before_it_deletes() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = super::super::colors::app(&tmp);
    let calls = Arc::new(Mutex::new(Vec::new()));
    app.services
        .replace_removal_service(Box::new(NativeRecorder {
            calls: calls.clone(),
            results: VecDeque::new(),
        }));
    let key = KeyEvent::new(KeyCode::Backspace, KeyModifiers::CONTROL);
    assert!(!crate::tui::event_loop::update_application(
        &mut app,
        &crossterm::event::Event::Key(key)
    ));
    app.tick_removal();

    assert!(matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(_))));
    assert!(matches!(
        calls.lock().unwrap().as_slice(),
        [Request::Preview { .. }]
    ));
}
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
}

#[test]
fn native_task_removal_completion_preserves_details_and_newer_modals() {
```

with:

```rust
}

/// The rows of the first preview are gone, so what was highlighted there says
/// nothing about the second one.
#[test]
fn native_task_removal_enter_after_a_rebuilt_preview_only_closes_it() {
    use crate::tasks::removal::model::{Dependents, Problem};
    for (num_down, chosen) in [(1, Dependents::Rewire), (2, Dependents::Unlink)] {
        let tmp = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&tmp, &cli, AgentKind::Claude);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let replies = Arc::new(Mutex::new(VecDeque::new()));
        app.services.replace_removal_service(Box::new(Controlled {
            calls: calls.clone(),
            replies: replies.clone(),
        }));
        let show = |app: &mut App, plan: RemovalPlan| {
            let generation = calls.lock().unwrap().last().unwrap().0;
            let reply = (generation, Response::Preview(Ok(plan)));
            replies.lock().unwrap().push_back(reply);
            app.tick_removal();
        };
        let press = |app: &mut App, code: KeyCode| {
            crate::tui::task_removal::handle_key(app, &KeyEvent::from(code));
        };
        app.run_remove("T1");
        let mut blocked = plan();
        let problem = Problem::new("dependents_exist", "T2 needs T1", serde_json::json!({}));
        blocked.blockers.push(problem);
        show(&mut app, blocked);
        for _ in 0..num_down {
            press(&mut app, KeyCode::Down);
        }
        press(&mut app, KeyCode::Enter);
        let mut ready = plan();
        ready.options.dependents = chosen;
        show(&mut app, ready);

        press(&mut app, KeyCode::Enter);

        assert!(!app.overlay.is_open(), "{chosen:?}");
        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 2, "{chosen:?}");
        assert!(matches!(&calls[1].1, Request::Preview { options, .. }
            if options.dependents == chosen));
    }
}

#[test]
fn native_task_removal_completion_preserves_details_and_newer_modals() {
```

- [ ] **Step 2: Run them**

Run: `cargo test --profile fast-test --lib -- task_removal`

Expected: FAIL to compile: `RemovalState` has no `dialog` and no `handle_key`, and
there is no `details` module.

- [ ] **Step 3: Say what the dialog shows**

Create `src/tui/task_removal/details.rs`:

```rust
//! What the dialog says about the deletion at each point.

use super::actions::choices;
use super::effects;
use super::state::{RemovalScreen, RemovalState};
use crate::tasks::removal::model::{Identity, Problem, RemovalPlan};
use crate::tasks::removal::operations::Receipt;

/// The text above the choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Details {
    pub(super) heading: String,
    pub(super) lines: Vec<String>,
}

impl Details {
    fn new(heading: &str, lines: Vec<String>) -> Self {
        Self {
            heading: heading.to_owned(),
            lines,
        }
    }
}

pub(super) fn create_details(state: &RemovalState) -> Details {
    let mut details = if state.abandon_confirm {
        Details::new(
            "Stop trying to delete this task?",
            to_strings(&[
                "",
                "The task stays in Brain. Any linked issues already canceled stay canceled.",
                "If an issue's status is uncertain, check progress before stopping.",
            ]),
        )
    } else {
        match &state.screen {
            RemovalScreen::Preview(plan) => Details::new("Delete this task?", describe_plan(plan)),
            RemovalScreen::Running { operation_id } => describe_running(operation_id.is_some()),
            RemovalScreen::Failed(problem) => Details::new(
                "Deletion needs attention",
                vec![String::new(), problem.message.clone()],
            ),
            RemovalScreen::Finished(receipt) => describe_receipt(receipt),
        }
    };
    details.lines.extend(explain_choices(state));
    if !state.notice.is_empty() {
        details.lines.insert(0, state.notice.clone());
        details.lines.insert(0, String::new());
    }
    details
}

/// The choices about other tasks and issues, each in full.
fn explain_choices(state: &RemovalState) -> Vec<String> {
    let explanations: Vec<String> = choices(state)
        .iter()
        .filter_map(|(action, _)| action.explanation())
        .collect();
    if explanations.is_empty() {
        return explanations;
    }
    [to_strings(&["", "What the choices do"]), explanations].concat()
}

fn describe_plan(plan: &RemovalPlan) -> Vec<String> {
    let mut lines: Vec<String> = plan.targets.iter().map(describe_task).collect();
    lines.extend(to_strings(&[
        "",
        "This removes the task from Brain. There is no undo.",
    ]));
    let effects = effects::relationships(plan);
    if !effects.is_empty() {
        lines.extend(to_strings(&["", "Other tasks and projects affected"]));
        lines.extend(effects);
    }
    if !plan.external.is_empty() {
        lines.push(String::new());
        lines.extend(
            plan.external
                .iter()
                .map(|effect| format!("Linked issue {} will also be canceled.", effect.issue)),
        );
    }
    if !plan.blockers.is_empty() {
        lines.extend(to_strings(&["", "Before you can delete"]));
        lines.extend(plan.blockers.iter().flat_map(describe_blocker));
    }
    lines.extend(plan.warnings.iter().map(describe_warning));
    lines
}

fn describe_blocker(problem: &Problem) -> Vec<String> {
    if problem.code != "dependents_exist" {
        return vec![problem.message.clone()];
    }
    vec![
        problem
            .message
            .replace("depends on removed", "is waiting for"),
        "Choose what the waiting tasks should do below. They will not be deleted.".to_owned(),
    ]
}

fn describe_running(is_saved: bool) -> Details {
    let (heading, line) = if is_saved {
        (
            "Checking saved deletion...",
            "You can close this window. Checking saved progress will continue.",
        )
    } else {
        (
            "Checking deletion details...",
            "Nothing has been deleted. You can cancel this check.",
        )
    };
    Details::new(heading, to_strings(&["", line]))
}

fn describe_receipt(receipt: &Receipt) -> Details {
    let heading = if receipt.committed {
        "Task deleted"
    } else {
        "Task was not deleted"
    };
    let mut lines: Vec<String> = receipt.removed.iter().map(describe_task).collect();
    lines.extend(receipt.warnings.iter().map(describe_warning));
    Details::new(heading, lines)
}

fn describe_task(task: &Identity) -> String {
    format!("{}: {}", task.task_id, task.task_name)
}

fn describe_warning(problem: &Problem) -> String {
    format!("Note: {}", problem.message)
}

fn to_strings(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_owned()).collect()
}
```

- [ ] **Step 4: Keep a `ChoiceState` for it**

Create `src/tui/task_removal/dialog.rs`:

```rust
//! What the dialog shows: a heading, the details, and what can be done.

use avandar_tui_kit::widgets::command::{KeyChord, ListSettings, Motion, MotionTable};
use avandar_tui_kit::widgets::input::{ChoiceOutcome, ChoiceState};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::Size;
use ratatui::text::Line;

use super::actions::{Action, choices};
use super::details::{Details, create_details};
use super::state::RemovalState;

/// How many rows a page key moves the details at most.
const PAGE_ROWS: u16 = 5;

/// The dialog as it was built last, and what it was built from.
///
/// It is built again when the details or the choices are others, with the first
/// choice highlighted: that one only closes the dialog. So an Enter meant for
/// the screen before never deletes.
#[derive(Clone)]
pub(crate) struct RemovalDialog {
    details: Details,
    choices: Vec<(Action, String)>,
    pub(super) list: ChoiceState<Action>,
}

impl RemovalDialog {
    fn new(details: Details, choices: Vec<(Action, String)>) -> Self {
        let rows = choices
            .iter()
            .map(|(action, label)| (label.clone(), *action))
            .collect();
        let settings = ListSettings::new(create_keys()).with_wrapping(true);
        let mut list = ChoiceState::new(details.heading.clone(), rows).with_settings(settings);
        let mut body: Vec<Line> = details.lines.iter().cloned().map(Line::from).collect();
        // A row between the details and the choices.
        body.push(Line::default());
        list.replace_body(body);
        // None of it shows before it is drawn.
        list.record_size(Size::ZERO);
        Self {
            details,
            choices,
            list,
        }
    }
}

impl RemovalState {
    /// The dialog for what the state says now.
    pub(crate) fn dialog(&mut self) -> &mut ChoiceState<Action> {
        let details = create_details(self);
        let choices = choices(self);
        let dialog = self
            .dialog
            .take()
            .filter(|dialog| dialog.details == details && dialog.choices == choices)
            .unwrap_or_else(|| RemovalDialog::new(details, choices));
        &mut self.dialog.insert(dialog).list
    }

    pub(super) fn handle_key(&mut self, key: &KeyEvent) -> ChoiceOutcome<Action> {
        let dialog = self.dialog();
        // No further than what shows: a row that is skipped is one nobody reads.
        let num_rows = i32::from(dialog.page_rows().min(PAGE_ROWS));
        let num_rows = match key.code {
            _ if key.kind == KeyEventKind::Release => return ChoiceOutcome::Ignored,
            KeyCode::PageUp => -num_rows,
            KeyCode::PageDown => num_rows,
            _ => return dialog.handle_key(key),
        };
        // Without a row that shows, not even the place it stands at is touched.
        if num_rows != 0 {
            dialog.scroll_by(num_rows);
        }
        ChoiceOutcome::Consumed
    }
}

/// Only Enter chooses. The toolkit's table has letters for that too, and this
/// dialog deletes.
fn create_keys() -> MotionTable<Motion> {
    let keys = [
        (KeyCode::Up, Motion::Up(1)),
        (KeyCode::Down, Motion::Down(1)),
        (KeyCode::Enter, Motion::Open),
    ];
    MotionTable::new(keys.map(|(code, motion)| (KeyChord::plain(code), motion)))
        .with_press_only(|motion| *motion == Motion::Open)
}
```

In `src/tui/task_removal/state.rs`, replace:

```rust
use crate::tasks::removal::{
```

with:

```rust
use super::dialog::RemovalDialog;
use crate::tasks::removal::{
```

In `src/tui/task_removal/state.rs`, replace:

```rust
    pub scroll: u16,
    pub selected: usize,
```

with:

```rust
    /// What is on the screen. [`RemovalState::dialog`] keeps it up to date.
    pub dialog: Option<RemovalDialog>,
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
mod actions;
```

with:

```rust
mod actions;
mod details;
mod dialog;
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
            scroll: 0,
            selected: 0,
```

with:

```rust
            dialog: None,
```

In `src/tui/task_removal/actions.rs`, replace:

```rust
pub(super) enum Action {
```

with:

```rust
pub(crate) enum Action {
```

In `src/tui/task_removal/actions.rs`, replace:

```rust
    Back,
```

with:

```rust
    Back,
}

const REWIRE: &str = "Wait for the tasks this one was waiting for";
const UNLINK: &str = "Stop waiting for this task";
const KEEP_ISSUES: &str = "Leave linked issues unchanged";
const CANCEL_ISSUES: &str = "Cancel linked issues too";

impl Action {
    /// What a choice about other tasks and issues leads to, with its whole label
    /// in front: a narrow window cuts the row of the choice.
    pub(super) fn explanation(self) -> Option<String> {
        let (label, consequence) = match self {
            Self::Dependencies(Dependents::Rewire) => (
                REWIRE,
                "the tasks that waited for this one wait for those instead.",
            ),
            Self::Dependencies(Dependents::Unlink) => (
                UNLINK,
                "the tasks that waited for this one no longer do, and nothing takes its place.",
            ),
            Self::Issue(LinkedIssue::Keep) => {
                (KEEP_ISSUES, "they stay as they are in their tracker.")
            }
            Self::Issue(LinkedIssue::Cancel) => (
                CANCEL_ISSUES,
                "they are canceled in their tracker when the task is deleted. Brain cannot undo that.",
            ),
            _ => return None,
        };
        Some(format!("{label}: {consequence}"))
    }
```

In `src/tui/task_removal/actions.rs`, replace:

```rust
                for (value, label) in [
                    (
                        Dependents::Rewire,
                        "Wait for the tasks this one was waiting for",
                    ),
                    (Dependents::Unlink, "Stop waiting for this task"),
                ] {
```

with:

```rust
                for (value, label) in [(Dependents::Rewire, REWIRE), (Dependents::Unlink, UNLINK)] {
```

In `src/tui/task_removal/actions.rs`, replace:

```rust
                rows.push((
                    Action::Issue(LinkedIssue::Keep),
                    mark("Leave linked issues unchanged", keep),
                ));
                rows.push((
                    Action::Issue(LinkedIssue::Cancel),
                    mark("Cancel linked issues too", !keep),
```

with:

```rust
                rows.push((Action::Issue(LinkedIssue::Keep), mark(KEEP_ISSUES, keep)));
                rows.push((
                    Action::Issue(LinkedIssue::Cancel),
                    mark(CANCEL_ISSUES, !keep),
```

In `src/tui/task_mutation/coordinator.rs`, delete:

```rust
        state.scroll = 0;
        state.selected = 0;
```

Replace all of `src/tui/task_removal/input.rs` with:

```rust
use super::{actions::Action, worker::Request};
use crate::tui::{
    App,
    overlay::Overlay,
    palette::{Command, TaskCommand},
};
use avandar_tui_kit::widgets::input::ChoiceOutcome;
use crossterm::event::KeyEvent;

pub(crate) fn handle_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::TaskRemoval(state)) = app.overlay.modal_mut() else {
        return;
    };
    if crate::tui::keymap::confirms_task_removal(key) {
        app.execute_command(Command::Task(TaskCommand::Remove));
        return;
    }
    match state.handle_key(key) {
        ChoiceOutcome::Answered(action) => {
            let state = state.clone();
            execute(app, state, action);
        }
        ChoiceOutcome::Cancelled => {
            app.overlay.close();
        }
        _ => {}
    }
}

fn execute(app: &mut App, mut state: super::RemovalState, action: Action) {
    match action {
        Action::Close => {
            app.overlay.close();
        }
        Action::Delete => app.execute_command(Command::Task(TaskCommand::Remove)),
        Action::Dependencies(value) => {
            state.options.dependents = value;
            app.removal_preview(state);
        }
        Action::Issue(value) => {
            state.options.linked_issue = value;
            app.removal_preview(state);
        }
        Action::Preview => app.removal_preview(state),
        Action::Abandon | Action::Back => {
            state.abandon_confirm = action == Action::Abandon;
            app.overlay.replace(Overlay::TaskRemoval(state));
        }
        Action::Status | Action::Resume | Action::ConfirmAbandon => {
            if let Some(id) = state.operation_id.clone() {
                let request = match action {
                    Action::Status => Request::Status(id),
                    Action::Resume => Request::Resume(id),
                    _ => Request::Abandon(id),
                };
                app.removal_request(state, request);
            }
        }
    }
}
```

Replace all of `src/tui/task_removal/render.rs` with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin, Rect, Size},
};

use super::RemovalState;
use crate::render::theme::filled;
use crate::tui::draw_modals::{draw_footer, draw_modal_frame};

const MAX_WIDTH: u16 = 78;
const MAX_HEIGHT: u16 = 30;

/// Below this width the keys take two rows.
const ONE_ROW_WIDTH: u16 = 60;

/// The border at both sides and the two cells inside it.
const COLUMNS_AROUND: u16 = 6;

pub(crate) fn draw(frame: &mut Frame, theme: &Theme, state: &mut RemovalState, area: Rect) {
    let width = area.width.min(MAX_WIDTH);
    let num_footer_rows = if width < ONE_ROW_WIDTH { 2 } else { 1 };
    // The border, the row above the dialog and the row under it.
    let num_rows_around = 4 + num_footer_rows;
    let dialog = state.dialog();
    let text_width = width.saturating_sub(COLUMNS_AROUND);
    let num_wanted = dialog.wanted_size(Size::new(text_width, u16::MAX)).height;
    let height = num_wanted
        .saturating_add(num_rows_around)
        .min(area.height.min(MAX_HEIGHT));
    let accent = theme.style(Role::Error);
    let size = Size::new(width, height);
    let inner = draw_modal_frame(frame, accent, "Delete task", size, area);
    let [_, dialog_area, _, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(num_footer_rows),
    ])
    .areas(inner.inner(Margin::new(1, 0)));
    let dialog_theme = theme.with_role(Role::Selected, filled(theme, Role::Error));
    frame.render_widget(dialog.to_widget_mut(&dialog_theme), dialog_area);
    draw_keys(frame, theme, num_wanted > dialog_area.height, footer);
}

/// The row about the details is there while some of them are out of sight.
fn draw_keys(frame: &mut Frame, theme: &Theme, can_scroll: bool, area: Rect) {
    let choosing = [("↑↓", "choose"), ("Enter", "select")];
    let mut leaving = vec![("Esc", "close")];
    if can_scroll {
        leaving.push(("PgUp/PgDn", "details"));
    }
    if area.height > 1 {
        let [first, second] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);
        draw_footer(frame, theme, &choosing, first);
        draw_footer(frame, theme, &leaving, second);
    } else {
        draw_footer(frame, theme, &[&choosing[..], &leaving].concat(), area);
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
pub(super) mod tests;
```


In `src/tui/draw_modals.rs`, replace:

```rust
pub(crate) use confirmation::draw_confirmation;
```

with:

```rust
pub(crate) use confirmation::draw_confirmation;
pub(crate) use frame::{draw_footer, draw_modal_frame};
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --profile fast-test --lib -- task_removal task_mutation`

Expected: PASS.

- [ ] **Step 6: Update the docs**

In `docs/architecture.md`, replace:

```markdown
`tui/task_removal/{state,input,render,effects,actions}` owns consent display and
choices. A ready Apply closes immediately and hides its targets. Read-only
preview text explicitly says nothing has been deleted; Cancel remains selected
```

with:

```markdown
`tui/task_removal/{state,details,dialog,input,render,effects,actions}` owns
consent display and choices. The state says what is known; `details` and `actions`
turn it into text and choices, and `dialog` keeps the toolkit's `ChoiceState` for
them. When the text or the choices change it makes a new one, on the first choice,
which only closes. So an Enter meant for the screen before never deletes. A ready
Apply closes immediately and hides its targets. Read-only preview text explicitly
says nothing has been deleted; Cancel remains selected
```

In `docs/decisions.md`, replace:

```markdown
  deletion still starts on No.
```

with:

```markdown
  deletion still starts on No.
- **The deletion starts over when its choices do.** The highlight used to keep its
  number while the rows under it changed, and could end on Delete.
- **A choice has one row, and its meaning has as many as it needs.** Inheriting
  what a task waited for and dropping the wait begin alike, and a narrow window cuts
  both. So the details say in full what each choice does, at every width: a dialog
  that changed with the width would lose the highlighted choice on a resize.
```

In `docs/features.md`, replace:

```markdown
or cancel them too, and appear only when relevant. Choosing either kind of option
```

with:

```markdown
or cancel them too, and appear only when relevant. The details end with what each
of these choices does, in full: a narrow window cuts a choice at its edge, and the
details wrap and scroll. Choosing either kind of option
```

In `docs/keybindings.md`, replace:

```markdown
| `PageUp` / `PageDown` | Scroll long details without changing the selected choice |
```

with:

```markdown
| `PageUp` / `PageDown` | Scroll long details by five rows, or by as many as a smaller window shows, without changing the selected choice |
```

In `docs/testing.md`, replace:

```markdown
while Enter still defaults to Cancel. Modified keys and unavailable deletion
```

with:

```markdown
while Enter still defaults to Cancel, also after a choice that changed the rows. In
every window size the page keys show what each choice does: they move five rows at
most, never more than show, and nothing where no row shows. Read them from the
screen, in both directions. Modified keys and unavailable deletion
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "fix: start a changed deletion on the choice that only closes it (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: The dialogs one types in

**Files:** Create `src/tui/app_brain/tests/brain_input.rs`,
`src/tui/app_brain/tests/typed_dialogs.rs`, `src/tui/draw_modals/brain_input.rs`, `src/tui/draw_modals/text_dialog.rs` and
`src/tui/handlers/session_rename.rs`. Delete `src/tui/draw_modals/capture_note.rs`,
`src/tui/draw_modals/manual_session_rename.rs` and `src/tui/tests/input_wrap.rs`.
Change `src/tui/app_actions/capture_note.rs`, `src/tui/draw_modals.rs`,
`src/tui/event_loop/modal_route.rs`, `src/tui/event_loop/paste.rs`,
`src/tui/event_loop/paste/tests.rs`, `src/tui/handlers/capture_note.rs`,
`src/tui/handlers/mod.rs`, `src/tui/handlers/overlay.rs`, `src/tui/keymap.rs`,
`src/tui/modal_state.rs`, `src/tui/modals.rs`, `src/tui/tests/brain_keys.rs`,
`src/tui/tests/mod.rs`, `src/tui/tests/state_misc.rs`, four files in
`src/tui/app_brain/tests/` and five docs.

- [ ] **Step 1: Write the failing tests**

`typed_dialogs.rs` holds every dialog one types in to the same rules, and sends its
keys the way the shell does.

Create `src/tui/app_brain/tests/typed_dialogs.rs`:

```rust
//! What holds in every dialog one types in, with the keys going the way they
//! go in the shell.

use crossterm::event::{Event, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::style::Color;

use super::colors::app;
use super::*;
use crate::render::theme::create_theme;
use crate::tui::action::GlobalAction;
use crate::tui::modal_state::{BrainInputState, ManualSessionRenameState};
use crate::tui::model::create_tab_ids;
use crate::tui::overlay::Overlay;
use crate::tui::palette::Command;

type Open = fn(&mut App);

const DIALOGS: [(&str, Open); 3] = [
    ("Message brain", open_message),
    ("New capture note", |app| {
        app.execute_command(Command::Global(GlobalAction::CreateCaptureNote));
    }),
    ("Rename Atlas session", |app| {
        let [tab] = create_tab_ids();
        let state = ManualSessionRenameState::rename(tab, "Atlas");
        app.overlay.replace(Overlay::ManualSessionRename(state));
    }),
];

fn open_message(app: &mut App) {
    let state = BrainInputState::about("T1".to_owned(), "Draft the plan".to_owned());
    app.overlay.replace(Overlay::BrainInput(state));
}

fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    let key = Event::Key(KeyEvent::new(code, modifiers));
    assert!(!crate::tui::event_loop::update_application(app, &key));
}

fn press_ctrl(app: &mut App, letter: char) {
    press(app, KeyCode::Char(letter), KeyModifiers::CONTROL);
}

/// Types a text. A line break is the key for one.
fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        match character {
            '\n' => press(app, KeyCode::Enter, KeyModifiers::ALT),
            _ => press(app, KeyCode::Char(character), KeyModifiers::NONE),
        }
    }
}

/// The whole screen, and where the cursor stands in it.
fn draw(app: &mut App) -> (Buffer, Position) {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, app))
        .unwrap();
    let cursor = terminal.get_cursor_position().unwrap();
    (terminal.backend().buffer().clone(), cursor)
}

fn text_of(screen: &Buffer) -> String {
    let cells = screen.content.iter();
    cells.map(ratatui::buffer::Cell::symbol).collect()
}

fn message(app: &App) -> (&str, usize) {
    let Some(Overlay::BrainInput(state)) = app.overlay.modal() else {
        panic!("expected the message dialog");
    };
    (state.message.text(), state.message.cursor())
}

/// The toolkit's fields leave on it, and in the lists behind the dialog it
/// completes a task or deletes a file.
#[test]
fn ctrl_d_does_nothing_with_or_without_a_text() {
    let temporary = tempfile::tempdir().unwrap();
    for (title, open) in DIALOGS {
        for text in ["", "three days", "first row\nsecond row\nthird row"] {
            if text.contains('\n') && title != "Message brain" {
                continue;
            }
            let mut app = app(&temporary);
            open(&mut app);
            type_text(&mut app, text);
            press(&mut app, KeyCode::Left, KeyModifiers::NONE);
            press(&mut app, KeyCode::Up, KeyModifiers::NONE);
            let before = draw(&mut app);
            assert!(text_of(&before.0).contains(title), "{title}");

            press_ctrl(&mut app, 'd');
            press_ctrl(&mut app, 'D');

            assert!(draw(&mut app) == before, "{title}: {text:?}");
            press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
            assert!(!app.overlay.is_open(), "{title}: nothing was behind it");
        }
    }
}

#[test]
fn esc_and_ctrl_c_leave_a_dialog_with_a_text() {
    let temporary = tempfile::tempdir().unwrap();
    for (title, open) in DIALOGS {
        for (code, modifiers) in [
            (KeyCode::Esc, KeyModifiers::NONE),
            (KeyCode::Char('c'), KeyModifiers::CONTROL),
        ] {
            let mut app = app(&temporary);
            open(&mut app);
            type_text(&mut app, "three days");
            press(&mut app, code, modifiers);
            assert!(!app.overlay.is_open(), "{title}: {code:?}");
        }
    }
}

#[test]
fn ctrl_u_deletes_only_what_is_before_the_cursor_in_its_line() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    open_message(&mut app);
    let long_line = "a few words ".repeat(15);
    type_text(&mut app, &format!("first\n{long_line}\nlast"));
    draw(&mut app);
    press(&mut app, KeyCode::Up, KeyModifiers::NONE);
    let (_, cursor) = message(&app);
    let line_start = "first\n".len();
    let in_line = cursor - line_start;
    assert!(
        (70..long_line.len()).contains(&in_line),
        "not in a wrapped row"
    );

    press_ctrl(&mut app, 'u');

    let expected = format!("first\n{}\nlast", &long_line[in_line..]);
    assert_eq!(message(&app), (expected.as_str(), line_start));
}

#[test]
fn ctrl_u_leaves_what_is_after_the_cursor_of_a_field() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    app.execute_command(Command::Global(GlobalAction::CreateCaptureNote));
    type_text(&mut app, "Green tea");
    for _ in 0..3 {
        press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    }
    press_ctrl(&mut app, 'u');

    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
        panic!("expected the capture-note dialog");
    };
    assert_eq!(state.field.text(), "tea");
}

#[test]
fn without_color_a_dialog_still_says_what_it_wants() {
    let temporary = tempfile::tempdir().unwrap();
    for (title, open) in DIALOGS {
        let mut app = app(&temporary);
        app.set_theme(create_theme(None, true));
        open(&mut app);
        type_text(&mut app, "three days");
        let (screen, cursor) = draw(&mut app);

        let is_colored =
            |cell: &ratatui::buffer::Cell| (cell.fg, cell.bg) != (Color::Reset, Color::Reset);
        assert!(!screen.content.iter().any(is_colored), "{title}");
        let text = text_of(&screen);
        for expected in [title, "three days", "Enter", "Esc cancel"] {
            assert!(text.contains(expected), "{title}: {text}");
        }
        assert_eq!(screen[(cursor.x - 1, cursor.y)].symbol(), "s", "{title}");
    }
}
```

Create `src/tui/app_brain/tests/brain_input.rs`:

```rust
//! Writing a message to the agent, from the keys to the screen.

use crossterm::event::{KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::colors::app;
use super::*;
use crate::tui::handlers::handle_brain_input_key;
use crate::tui::modal_state::BrainInputState;
use crate::tui::overlay::Overlay;

fn open_message(app: &mut App) {
    app.overlay
        .replace(Overlay::BrainInput(BrainInputState::about(
            "T1".to_owned(),
            "Draft the plan".to_owned(),
        )));
}

fn message(app: &App) -> &str {
    let Some(Overlay::BrainInput(state)) = app.overlay.modal() else {
        panic!("expected the message dialog");
    };
    state.message.text()
}

fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    handle_brain_input_key(app, &KeyEvent::new(code, modifiers));
}

fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        press(app, KeyCode::Char(character), KeyModifiers::NONE);
    }
}

/// The rows of a frame, and where the cursor stands in it.
fn draw(app: &mut App) -> (Vec<String>, (u16, u16)) {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, app))
        .unwrap();
    let cursor = terminal.get_cursor_position().unwrap();
    let cells = &terminal.backend().buffer().content;
    let rows = cells
        .chunks(100)
        .map(|row| row.iter().map(ratatui::buffer::Cell::symbol).collect())
        .collect();
    (rows, cursor.into())
}

#[test]
fn a_message_can_be_corrected_in_the_line_above() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    open_message(&mut app);
    type_text(&mut app, "Pln");
    press(&mut app, KeyCode::Enter, KeyModifiers::ALT);
    type_text(&mut app, "today");
    press(&mut app, KeyCode::Char('j'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Up, KeyModifiers::NONE);
    press(&mut app, KeyCode::Up, KeyModifiers::NONE);
    press(&mut app, KeyCode::End, KeyModifiers::NONE);
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    type_text(&mut app, "a");

    assert_eq!(message(&app), "Plan\ntoday\n");
}

#[test]
fn the_cursor_stands_after_the_last_cell_of_wide_text() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    open_message(&mut app);
    let (_, (empty, row)) = draw(&mut app);
    type_text(&mut app, "日本語");

    assert_eq!(draw(&mut app).1, (empty + 6, row));
}

#[test]
fn a_long_message_stops_at_twelve_rows_and_keeps_the_line_being_written() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    open_message(&mut app);
    for number in 1..=20 {
        type_text(&mut app, &format!("row {number:02}"));
        if number < 20 {
            press(&mut app, KeyCode::Enter, KeyModifiers::ALT);
        }
    }

    let (rows, (_, cursor_row)) = draw(&mut app);
    let num_shown = rows.iter().filter(|row| row.contains("row ")).count();
    assert_eq!(num_shown, 12, "{rows:#?}");
    assert!(rows[usize::from(cursor_row)].contains("row 20"));
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod brain_directory_tree;
```

with:

```rust
mod brain_directory_tree;
mod brain_input;
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod triage_overlay;
```

with:

```rust
mod triage_overlay;
mod typed_dialogs;
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
use super::*;
use crate::tui::action::GlobalAction;
use crate::tui::modal_state::FlashKind;
```

with:

```rust
use crossterm::event::{Event, KeyEvent};

use super::*;
use crate::tui::action::GlobalAction;
use crate::tui::handlers::handle_capture_note_key;
use crate::tui::modal_state::{CaptureNoteState, FlashKind};
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
fn typed(app: &mut App, text: &str) {
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal_mut() else {
        panic!("expected the capture-note modal");
    };
    for character in text.chars() {
        state.push(character);
```

with:

```rust
fn open_modal(app: &App) -> &CaptureNoteState {
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
        panic!("expected the capture-note modal");
    };
    state
}

fn press(app: &mut App, code: KeyCode) {
    handle_capture_note_key(app, &KeyEvent::from(code));
}

fn typed(app: &mut App, text: &str) {
    for character in text.chars() {
        press(app, KeyCode::Char(character));
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
        panic!("expected the capture-note modal");
    };
    assert_eq!(
        state.helper_text(),
        format!(
            "If left empty the note's title will default to the timestamp {}",
            state.timestamp()
        )
    );
    assert_eq!(state.buffer().len(), 0);
```

with:

```rust
    let hint = format!(
        "If left empty the note's title will default to the timestamp {}",
        open_modal(&app).timestamp
    );
    assert_eq!(open_modal(&app).field.text().len(), 0);
    // The hint is the only place the timestamp format is stated, so a modal too
    // narrow to hold it would silently drop the promise it makes.
    let screen = rendered(&mut app);
    assert!(screen.contains("New capture note"), "{screen}");
    assert!(screen.contains(&hint), "the hint was cut off: {screen}");
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
        panic!("expected the capture-note modal");
    };
    let timestamp = state.timestamp().to_owned();
```

with:

```rust
    let timestamp = open_modal(&app).timestamp.clone();
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
fn the_modal_puts_the_whole_hint_on_screen() {
    // The hint is the only place the timestamp format is stated, so a modal
    // too narrow to hold it would silently drop the promise it makes.
```

with:

```rust
fn a_name_can_be_corrected_in_its_middle_and_a_paste_lands_at_the_cursor() {
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
        panic!("expected the capture-note modal");
    };
    let hint = state.helper_text();

    let screen = rendered(&mut app);

    assert!(screen.contains("New capture note"), "{screen}");
    assert!(screen.contains(&hint), "the hint was cut off: {screen}");
```

with:

```rust
    typed(&mut app, "Tea ceremny");
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left);
    typed(&mut app, "o");
    press(&mut app, KeyCode::Home);
    let paste = Event::Paste("Green ".to_owned());
    assert!(!crate::tui::event_loop::update_application(
        &mut app, &paste
    ));

    assert_eq!(open_modal(&app).field.text(), "Green Tea ceremony");
}

#[test]
fn a_note_that_cannot_be_written_keeps_the_text_and_the_next_edit_clears_the_reason() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    // A file where the directory should be.
    std::fs::write(app.context.workspace_root().join("capture"), "").unwrap();
    app.execute_command(Command::Global(GlobalAction::CreateCaptureNote));
    typed(&mut app, "Tea");
    press(&mut app, KeyCode::Enter);

    let screen = rendered(&mut app);
    assert!(screen.contains("Note could not be created"), "{screen}");
    typed(&mut app, "s");
    assert_eq!(open_modal(&app).field.text(), "Teas");
    assert_eq!(open_modal(&app).field.error(), None);
```

In `src/tui/app_brain/tests/manual_session/rename.rs`, replace:

```rust
    assert!(rendered.contains("> Atlas"), "{rendered}");
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(crate::tui::overlay::Overlay::ManualSessionRename(state))
            if state.field.text() == "Atlas"
    ));
```

In `src/tui/app_brain/tests/paste.rs`, replace:

```rust
    assert_eq!(state.buffer(), "one two");
```

with:

```rust
    assert_eq!(state.field.text(), "one two");
```

In `src/tui/event_loop/paste/tests.rs`, replace:

```rust
/// The characters typed. `\n` stands for the key that adds a line.
fn typed(text: &str, has_lines: bool) -> String {
    text_to_keys(text, has_lines)
        .into_iter()
        .map(|key| match key.code {
            KeyCode::Enter => '\n',
```

with:

```rust
/// The characters typed.
fn typed(text: &str) -> String {
    text_to_keys(text)
        .into_iter()
        .map(|key| match key.code {
```

In `src/tui/event_loop/paste/tests.rs`, replace:

```rust
fn a_line_break_is_a_line_only_where_the_input_has_lines() {
    let text = "one\r\ntwo\rthree\nfour\n";

    assert_eq!(typed(text, true), "one\ntwo\nthree\nfour");
    assert_eq!(typed(text, false), "one two three four");
```

with:

```rust
fn a_line_break_is_a_space_and_the_last_one_is_dropped() {
    assert_eq!(typed("one\r\ntwo\rthree\nfour\n"), "one two three four");
```

In `src/tui/event_loop/paste/tests.rs`, replace:

```rust
    assert_eq!(typed("a\tb\u{1b}[31mc\u{7f}", false), "a b[31mc");
```

with:

```rust
    assert_eq!(typed("a\tb\u{1b}[31mc\u{7f}"), "a b[31mc");
```

Delete `src/tui/tests/input_wrap.rs`.

In `src/tui/tests/mod.rs`, delete:

```rust
mod input_wrap;
```

In `src/tui/tests/brain_keys.rs`, replace:

```rust
//! Tests for the Alt+Enter newline rule and for the keys that start a turn.

use crate::tui::handlers::brain_key_starts_turn;
use crate::tui::keymap::enter_inserts_newline;
use crossterm::event::KeyCode;

// --- enter_inserts_newline: multiline compose in the brain-input modal ---

#[test]
fn bare_enter_submits_not_newline() {
    assert!(!enter_inserts_newline(false));
}

#[test]
fn alt_enter_inserts_a_newline() {
    // Alt+Enter is the reliable newline binding (distinct Meta sequence
    // on every terminal); a bare Enter still submits.
    assert!(enter_inserts_newline(true));
}
```

with:

```rust
//! Tests for the keys that start a turn.

use crate::tui::handlers::brain_key_starts_turn;
use crossterm::event::KeyCode;
```

In `src/tui/tests/state_misc.rs`, replace:

```rust
    s.buffer = "   \t  ".to_owned();
```

with:

```rust
    s.message.set_text("   \t  ");
```

In `src/tui/tests/state_misc.rs`, replace:

```rust
    s.buffer = "  hi there  ".to_owned();
```

with:

```rust
    s.message.set_text("  hi there  ");
```

In `src/tui/tests/state_misc.rs`, replace:

```rust
    s.buffer = "what's the latest?".to_owned();
```

with:

```rust
    s.message.set_text("what's the latest?");
```

- [ ] **Step 2: Run them**

Run: `cargo test --profile fast-test --lib -- typed_dialogs brain_input capture_note`

Expected: FAIL to compile: the states have no `field` and no `message`, and
`handle_brain_input_key` asks for one argument more.

- [ ] **Step 3: Give each dialog a field, and the message a `ComposeState`**

In `src/tui/modal_state.rs`, replace:

```rust

use avandar_tui_kit::widgets::pick::{BlockListState, FilterState, QuickPickState};
```

with:

```rust

use avandar_tui_kit::widgets::input::{ComposeState, TextFieldState};
use avandar_tui_kit::widgets::pick::{BlockListState, FilterState, QuickPickState};
```

In `src/tui/modal_state.rs`, replace:

```rust
/// State for the brain-input modal. The buffer is the raw user text; when
```

with:

```rust
/// State for the brain-input modal. `message` is what the user types; when
```

In `src/tui/modal_state.rs`, replace:

```rust
pub(crate) struct BrainInputState {
    pub(super) buffer: String,
```

with:

```rust
pub(crate) struct BrainInputState {
    pub(super) message: ComposeState,
```

In `src/tui/modal_state.rs`, replace:

```rust
    pub(super) buffer: String,
    pub(super) timestamp: String,
    pub(super) error: Option<String>,
}

pub(crate) struct ManualSessionRenameState {
    pub(super) buffer: String,
    pub(super) error: Option<String>,
```

with:

```rust
    pub(super) field: TextFieldState,
    pub(super) timestamp: String,
}

/// State for the dialog that renames a session. The field starts with the
/// title the session has.
pub(crate) struct ManualSessionRenameState {
    pub(super) field: TextFieldState,
```

In `src/tui/modals.rs`, replace:

```rust
//! Behavior of the text dialogs, the brain input and the pickers (the state
//! structs live in `modal_state` so `draw` can read their fields).
```

with:

```rust
//! Behavior of the text dialogs and the brain input (the state
//! structs live in `modal_state` so `draw` can read their fields).

use avandar_tui_kit::widgets::input::{ComposeState, TextFieldState};
```

In `src/tui/modals.rs`, replace:

```rust
    pub(crate) const fn new(timestamp: String) -> Self {
        Self {
            buffer: String::new(),
            timestamp,
            error: None,
        }
    }

    pub(crate) fn buffer(&self) -> &str {
        &self.buffer
    }

    pub(crate) fn timestamp(&self) -> &str {
        &self.timestamp
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The hint under the input line, naming the title an empty submission
    /// would get.
    pub(crate) fn helper_text(&self) -> String {
        crate::capture_note::helper_text(&self.timestamp)
    }

    pub(crate) fn push(&mut self, character: char) {
        self.buffer.push(character);
        self.error = None;
    }

    pub(crate) fn pop(&mut self) {
        self.buffer.pop();
        self.error = None;
    }

    pub(crate) fn clear(&mut self) {
        self.buffer.clear();
        self.error = None;
```

with:

```rust
    /// The help names the title that an empty submission would get.
    pub(crate) fn new(timestamp: String) -> Self {
        let field = TextFieldState::new("What do you want to call it?")
            .with_help(crate::capture_note::helper_text(&timestamp));
        Self { field, timestamp }
```

In `src/tui/modals.rs`, replace:

```rust
            buffer: title.to_owned(),
            error: None,
```

with:

```rust
            field: TextFieldState::new("Enter a new name for this session").with_text(title),
```

In `src/tui/modals.rs`, delete:

```rust
    }

    pub(crate) fn buffer(&self) -> &str {
        &self.buffer
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
```

In `src/tui/modals.rs`, replace:

```rust
    pub(crate) const fn about(task_id: String, task_label: String) -> Self {
        Self {
            buffer: String::new(),
```

with:

```rust
    pub(crate) fn about(task_id: String, task_label: String) -> Self {
        Self {
            message: ComposeState::new(),
```

In `src/tui/modals.rs`, replace:

```rust
    /// Assemble the final message to send: the user buffer, optionally
```

with:

```rust
    /// Assemble the final message to send: what the user typed, optionally
```

In `src/tui/modals.rs`, replace:

```rust
        let buf = self.buffer.trim();
        if buf.is_empty() {
```

with:

```rust
        let text = self.message.text().trim();
        if text.is_empty() {
```

In `src/tui/modals.rs`, replace:

```rust
                format!("This message is about {id} ({label}): {buf}")
            }
            (Some(id), None) => format!("This message is about {id}: {buf}"),
            _ => buf.to_owned(),
```

with:

```rust
                format!("This message is about {id} ({label}): {text}")
            }
            (Some(id), None) => format!("This message is about {id}: {text}"),
            _ => text.to_owned(),
```

In `src/tui/keymap.rs`, delete:

```rust
/// Whether an Enter keystroke in the brain-input modal should insert a
/// newline (multiline compose) rather than submit. We bind this to
/// `Alt+Enter` only: a bare terminal can't distinguish `Shift+Enter` from
/// `Enter` (both are `0x0D`) without the kitty keyboard protocol, whereas
/// `Alt+Enter` arrives as a distinct Meta sequence (`ESC 0x0D`) on every
/// terminal, so it's the one reliable newline binding.
pub(crate) const fn enter_inserts_newline(alt: bool) -> bool {
    alt
}

```

In `src/tui/app_actions/capture_note.rs`, replace:

```rust
        let created = crate::capture_note::create(&root, state.buffer(), state.timestamp());
```

with:

```rust
        let created = crate::capture_note::create(&root, state.field.text(), &state.timestamp);
```

In `src/tui/app_actions/capture_note.rs`, replace:

```rust
                    state.error = Some(format!("Note could not be created: {error:#}"));
```

with:

```rust
                    state
                        .field
                        .set_error(format!("Note could not be created: {error:#}"));
```

Replace all of `src/tui/handlers/capture_note.rs` with:

```rust
//! The capture-note modal's captive key handler.
//!
//! Everything but the final spawn lives on [`App::submit_capture_note`], which
//! writes the note, refreshes the brain directory, and hands back the path;
//! opening it is the same fire-and-forget editor tab the brain-directory view
//! uses for any other text file.

use avandar_tui_kit::widgets::input::TextFieldOutcome;
use crossterm::event::KeyEvent;

use crate::tui::App;
use crate::tui::overlay::Overlay;
use crate::tui::search_view::open_selection;

pub(crate) fn handle_capture_note_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal_mut() else {
        return;
    };
    match state.field.handle_key(key) {
        TextFieldOutcome::Cancelled => {
            app.overlay.close();
        }
        TextFieldOutcome::Submitted => {
            if let Some(path) = app.submit_capture_note() {
                open_selection(&path, app.edit_protection().as_ref());
            }
        }
        _ => {}
    }
}
```


`Ctrl+D` never gets as far as a field: `modal_route.rs` takes it first.

Create `src/tui/handlers/session_rename.rs`:

```rust
//! Naming a session: the dialog stays open until the name is taken.

use avandar_tui_kit::widgets::input::TextFieldOutcome;
use crossterm::event::KeyEvent;

use crate::manual_session::{MAIN_SESSION_TITLE, ManualSessionName, ManualSessionNameError};
use crate::tui::App;
use crate::tui::model::SessionTabId;
use crate::tui::overlay::Overlay;

pub(crate) fn handle_manual_session_rename_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::ManualSessionRename(state)) = app.overlay.modal_mut() else {
        return;
    };
    match state.field.handle_key(key) {
        TextFieldOutcome::Cancelled => {
            app.overlay.close();
        }
        TextFieldOutcome::Submitted => {
            let (target, typed) = (state.target(), state.field.text().to_owned());
            let renamed = rename_session(app, target, &typed);
            match (renamed, app.overlay.modal_mut()) {
                (Err(reason), Some(Overlay::ManualSessionRename(state))) => {
                    state.field.set_error(reason);
                }
                _ => {
                    app.overlay.close();
                }
            }
        }
        _ => {}
    }
}

/// The error is what the dialog says.
fn rename_session(app: &mut App, target: SessionTabId, typed: &str) -> Result<(), String> {
    let other_titles = app
        .brain
        .manual_session_rows()
        .into_iter()
        .filter(|row| row.id != target)
        .map(|row| row.title);
    let titles: Vec<String> = std::iter::once(MAIN_SESSION_TITLE.to_owned())
        .chain(other_titles)
        .collect();
    let name = ManualSessionName::parse(typed, &titles)
        .map_err(|error| to_message(error, typed, &titles))?;
    app.rename_manual_session(target, &name)
        .map_err(|error| format!("Session could not be renamed: {error:#}"))
}

fn to_message(error: ManualSessionNameError, typed: &str, titles: &[String]) -> String {
    match error {
        ManualSessionNameError::Blank => "Session name cannot be blank".to_owned(),
        ManualSessionNameError::Duplicate => {
            let title = titles
                .iter()
                .find(|title| title.eq_ignore_ascii_case(typed.trim()))
                .map_or_else(|| typed.trim(), String::as_str);
            format!("A session named {title} is already open")
        }
    }
}
```

In `src/tui/handlers/mod.rs`, replace:

```rust
mod overlay;
```

with:

```rust
mod overlay;
mod session_rename;
```

In `src/tui/handlers/mod.rs`, replace:

```rust
    handle_brain_input_key, handle_entry_target_picker_key, handle_help_key,
    handle_manual_session_rename_key, handle_palette_key, handle_sync_log_key,
    handle_task_target_picker_key,
};
```

with:

```rust
    handle_brain_input_key, handle_entry_target_picker_key, handle_help_key, handle_palette_key,
    handle_sync_log_key, handle_task_target_picker_key,
};
pub(crate) use session_rename::handle_manual_session_rename_key;
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyModifiers};

use crate::tui::App;
use crate::tui::keymap::enter_inserts_newline;
```

with:

```rust
use avandar_tui_kit::widgets::input::ComposeOutcome;
use crossterm::event::KeyCode;

use crate::tui::App;
```

In `src/tui/handlers/overlay.rs`, delete:

```rust
    }
}

pub(crate) fn handle_manual_session_rename_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let Some(Overlay::ManualSessionRename(state)) = app.overlay.modal_mut() else {
        return;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            app.overlay.close();
        }
        KeyCode::Enter => {
            let target = state.target();
            let input = state.buffer.clone();
            let titles: Vec<String> =
                std::iter::once(crate::manual_session::MAIN_SESSION_TITLE.to_owned())
                    .chain(
                        app.brain
                            .manual_session_rows()
                            .into_iter()
                            .filter(|row| row.id != target)
                            .map(|row| row.title),
                    )
                    .collect();
            match crate::manual_session::ManualSessionName::parse(&input, &titles) {
                Ok(name) => match app.rename_manual_session(target, &name) {
                    Ok(()) => {
                        app.overlay.close();
                    }
                    Err(error) => {
                        if let Some(Overlay::ManualSessionRename(state)) = app.overlay.modal_mut() {
                            state.error = Some(format!("Session could not be renamed: {error:#}"));
                        }
                    }
                },
                Err(crate::manual_session::ManualSessionNameError::Blank) => {
                    state.error = Some("Session name cannot be blank".to_owned());
                }
                Err(crate::manual_session::ManualSessionNameError::Duplicate) => {
                    let title = titles
                        .iter()
                        .find(|title| title.eq_ignore_ascii_case(input.trim()))
                        .map_or_else(|| input.trim(), String::as_str);
                    state.error = Some(format!("A session named {title} is already open"));
                }
            }
        }
        KeyCode::Char('u' | 'U') if ctrl => {
            state.buffer.clear();
            state.error = None;
        }
        KeyCode::Backspace => {
            state.buffer.pop();
            state.error = None;
        }
        KeyCode::Char(character)
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER)
                && !character.is_control() =>
        {
            state.buffer.push(character);
            state.error = None;
        }
        _ => {}
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
pub(crate) fn handle_brain_input_key(app: &mut App, k: &crossterm::event::KeyEvent, ctrl: bool) {
    if !matches!(app.overlay.modal(), Some(Overlay::BrainInput(_))) {
        return;
    }
    let alt = k.modifiers.contains(KeyModifiers::ALT);
    match k.code {
        KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c') if ctrl => {
            app.overlay.close();
        }
        // Alt+Enter inserts a newline instead of sending, so the user can
        // compose a multiline message. See `enter_inserts_newline` for why
        // Alt+Enter rather than Shift+Enter.
        KeyCode::Enter if enter_inserts_newline(alt) => {
            if let Some(Overlay::BrainInput(state)) = app.overlay.modal_mut() {
                state.buffer.push('\n');
            }
        }
        KeyCode::Enter => {
            // Take ownership so `finalize` can move the buffer + context.
```

with:

```rust
pub(crate) fn handle_brain_input_key(app: &mut App, k: &crossterm::event::KeyEvent) {
    let Some(Overlay::BrainInput(state)) = app.overlay.modal_mut() else {
        return;
    };
    match state.message.handle_key(k) {
        ComposeOutcome::Cancelled => {
            app.overlay.close();
        }
        ComposeOutcome::Submitted => {
            // Take ownership so `finalize` can move the message + context.
```

In `src/tui/handlers/overlay.rs`, delete:

```rust
            }
        }
        KeyCode::Char('u') if ctrl => {
            if let Some(Overlay::BrainInput(state)) = app.overlay.modal_mut() {
                state.buffer.clear();
            }
        }
        KeyCode::Backspace => {
            if let Some(Overlay::BrainInput(state)) = app.overlay.modal_mut() {
                state.buffer.pop();
            }
        }
        KeyCode::Char(c) if !ctrl => {
            if let Some(Overlay::BrainInput(state)) = app.overlay.modal_mut() {
                state.buffer.push(c);
```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
//! captive input handler.
```

with:

```rust
//! captive input handler.

use crossterm::event::KeyCode;
```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
    match modal_input_target(app.overlay.modal()) {
```

with:

```rust
    let target = modal_input_target(app.overlay.modal());
    if ctrl && is_idle_with_ctrl(target, k.code) {
        return true;
    }
    match target {
```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
        ModalInput::BrainInput => handle_brain_input_key(app, k, ctrl),
```

with:

```rust
        ModalInput::BrainInput => handle_brain_input_key(app, k),
```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
}
```

with:

```rust
}

/// `Ctrl+D` does nothing in a dialog one types in. The toolkit's fields leave on
/// it and would lose the text, and in the lists behind the dialog it completes a
/// task or deletes a file.
const fn is_idle_with_ctrl(target: ModalInput, code: KeyCode) -> bool {
    let is_typed_in = matches!(
        target,
        ModalInput::BrainInput
            | ModalInput::CaptureNote
            | ModalInput::ManualSessionRename
            | ModalInput::Share
    );
    is_typed_in && matches!(code, KeyCode::Char('d' | 'D'))
}
```

- [ ] **Step 4: Draw them**

Create `src/tui/draw_modals/text_dialog.rs`:

```rust
//! The dialogs that ask for one line of text.

use avandar_tui_kit::widgets::input::TextFieldState;
use avandar_tui_kit::widgets::style::{Role, Theme, WidthLimit};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect, Size},
};

use super::frame::{draw_footer, draw_modal_frame};
use crate::tui::modal_state::{CaptureNoteState, ManualSessionRenameState};

/// What is around the field.
struct TextDialog<'a> {
    title: &'a str,
    width: u16,
    keys: &'a [(&'a str, &'a str)],
}

pub(crate) fn draw_capture_note(
    f: &mut Frame,
    theme: &Theme,
    state: &CaptureNoteState,
    area: Rect,
) {
    // Wide enough for the help with its timestamp in one row.
    let dialog = TextDialog {
        title: "New capture note",
        width: 84,
        keys: &[
            ("Enter", "create and open"),
            ("Ctrl+U", "clear to start"),
            ("Esc", "cancel"),
        ],
    };
    draw_text_dialog(f, theme, &dialog, &state.field, area);
}

pub(crate) fn draw_manual_session_rename(
    f: &mut Frame,
    theme: &Theme,
    state: &ManualSessionRenameState,
    area: Rect,
) {
    let dialog = TextDialog {
        title: &format!("Rename {} session", state.original_title()),
        width: 70,
        keys: &[
            ("Enter", "rename"),
            ("Ctrl+U", "clear to start"),
            ("Esc", "cancel"),
        ],
    };
    draw_text_dialog(f, theme, &dialog, &state.field, area);
}

fn draw_text_dialog(
    f: &mut Frame,
    theme: &Theme,
    dialog: &TextDialog,
    field: &TextFieldState,
    area: Rect,
) {
    let width = dialog.width.min(area.width);
    let text_width = WidthLimit::Cells(width.saturating_sub(4));
    let num_rows = field.to_lines(text_width, theme).len();
    // A row for an error is there from the start, so that the first one does
    // not move the dialog.
    let num_rows = num_rows + usize::from(field.error().is_none());
    let height = u16::try_from(num_rows + 5).unwrap_or(u16::MAX);
    let accent = theme.style(Role::Accent);
    let inner = draw_modal_frame(f, accent, dialog.title, Size::new(width, height), area);
    let [_, field_area, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    f.render_widget(field.to_widget(theme), field_area);
    if let Some(cursor) = field.cursor_position(field_area) {
        f.set_cursor_position(cursor);
    }
    draw_footer(f, theme, dialog.keys, footer);
}
```

Create `src/tui/draw_modals/brain_input.rs`:

```rust
//! The dialog that writes a message to the agent.

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect, Size},
    text::Line,
    widgets::Paragraph,
};

use super::frame::{draw_footer, draw_modal_frame};
use crate::tui::modal_state::BrainInputState;

const MODAL_WIDTH: u16 = 70;

/// The `> ` before the message.
const PROMPT_WIDTH: u16 = 2;

/// The border, the row of the task and the row of keys.
const NUM_ROWS_AROUND: u16 = 4;

pub(crate) fn draw_brain_input(
    f: &mut Frame,
    theme: &Theme,
    state: &mut BrainInputState,
    area: Rect,
) {
    let width = MODAL_WIDTH.min(area.width);
    let text_width = width.saturating_sub(4 + PROMPT_WIDTH);
    let max_rows = area.height.saturating_sub(NUM_ROWS_AROUND).max(1);
    let num_rows = state.message.wanted_rows(text_width).min(max_rows);
    let title = state.about_task.as_ref().map_or_else(
        || "Message brain".to_owned(),
        |id| format!("Message brain about {id}"),
    );
    let size = Size::new(width, num_rows + NUM_ROWS_AROUND);
    let inner = draw_modal_frame(f, theme.style(Role::Accent), &title, size, area);
    let [task_row, message_rows, _, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(num_rows),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(inner);
    if let Some(label) = &state.task_label {
        let label = crate::tasks::render::truncate(label, usize::from(task_row.width));
        let line = Line::styled(label, theme.style(Role::Muted));
        f.render_widget(Paragraph::new(line), task_row);
    }
    draw_message(f, theme, state, message_rows);
    let keys = [
        ("Enter", "send"),
        ("Alt+Enter", "newline"),
        ("Ctrl+U", "clear to start"),
        ("Esc", "cancel"),
    ];
    draw_footer(f, theme, &keys, footer);
}

fn draw_message(f: &mut Frame, theme: &Theme, state: &mut BrainInputState, area: Rect) {
    let [prompt, message_area] =
        Layout::horizontal([Constraint::Length(PROMPT_WIDTH), Constraint::Min(0)]).areas(area);
    let line = Line::styled("> ", theme.style(Role::Prompt));
    f.render_widget(Paragraph::new(line), prompt);
    f.render_widget(state.message.to_widget_mut(theme), message_area);
    if let Some(cursor) = state.message.cursor_position(message_area) {
        f.set_cursor_position(cursor);
    }
}
```

In `src/tui/draw_modals.rs`, replace:

```rust
//! Drawing the modals: the pickers here, and the dialogs in files of their own.

mod capture_note;
```

with:

```rust
//! Drawing the modals one answers or types in, and the two about the logs.

mod brain_input;
```

In `src/tui/draw_modals.rs`, replace:

```rust
mod manual_session_rename;
pub(crate) use capture_note::draw_capture_note;
```

with:

```rust
mod text_dialog;
pub(crate) use brain_input::draw_brain_input;
```

In `src/tui/draw_modals.rs`, replace:

```rust
pub(crate) use manual_session_rename::draw_manual_session_rename;

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, text_to_portable, wrap_ranges};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect, Size},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

use crate::tui::modal_state::BrainInputState;

/// Soft-wrap `text` into display rows no wider than `width` cells, honoring
/// explicit `\n` as hard line breaks and preferring to break between
/// words. The space at a break belongs to neither row, and a word longer
/// than `width` is split. The cursor (always at the end of the buffer in
/// this modal) is the end of the last row. Always returns at least one
/// (possibly empty) row.
pub(crate) fn wrap_input(text: &str, width: usize) -> Vec<String> {
    let width = u16::try_from(width.max(1)).unwrap_or(u16::MAX);
    text.split('\n')
        .flat_map(|line| {
            wrap_ranges(line, width)
                .into_iter()
                .map(|range| text_to_portable(&line[range]).into_owned())
        })
        .collect()
}

/// Horizontal room taken by the `" > "` prompt / continuation indent.
const BRAIN_INPUT_MARGIN: usize = 3;

pub(crate) fn draw_brain_input(f: &mut Frame, theme: &Theme, state: &BrainInputState, area: Rect) {
    let accent = theme.style(Role::Accent);

    // Wrap the buffer to the text column so the input grows downward and
    // reads as multiline. Width is known from the (fixed) modal width, so
    // we can size the modal height to fit the wrapped rows.
    let modal_width = 70.min(area.width);
    let inner_width = usize::from(modal_width).saturating_sub(2);
    let text_width = inner_width.saturating_sub(BRAIN_INPUT_MARGIN).max(1);
    let rows = wrap_input(&state.buffer, text_width);
    // Fixed chrome around the input: 2 border + 1 label/spacer + 1 footer.
    let max_input_rows = usize::from(area.height).saturating_sub(4).max(1);
    let input_rows = rows.len().clamp(1, max_input_rows.min(12));
    let modal_height = u16::try_from(input_rows + 4)
        .unwrap_or(u16::MAX)
        .min(area.height);
    let modal = centered_rect(area, Size::new(modal_width, modal_height));
    f.render_widget(Clear, modal);

    let title = state.about_task.as_ref().map_or_else(
        || "Message brain".to_owned(),
        |id| format!("Message brain about {id}"),
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(title, accent.add_modifier(Modifier::BOLD)),
            Span::raw(" "),
        ]));
    let inner = block.inner(modal);
    f.render_widget(block, modal);

    let input_h = u16::try_from(input_rows).unwrap_or(1);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),       // task label (dim) OR spacer
            Constraint::Length(input_h), // input (wrapped, multiline)
            Constraint::Min(0),          // spacer
            Constraint::Length(1),       // footer
        ])
        .split(inner);

    // Top row: dim task label when present, otherwise leave the spacer
    // empty so the input still has breathing room below the title.
    if let Some(label) = &state.task_label {
        let max_chars = usize::from(inner.width).saturating_sub(2).max(8);
        let label_text = crate::tasks::render::truncate(label, max_chars);
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw(" "),
                Span::styled(label_text, theme.style(Role::Muted)),
            ])),
            chunks[0],
        );
    }

    // Render the wrapped rows. When the buffer is taller than the input
    // area, show the tail so the cursor stays visible. The `> ` prompt
    // prefixes the first visible row; continuation rows are indented to
    // align under the text.
    let prompt_style = theme.style(Role::Prompt);
    let text_style = theme.style(Role::Value);
    let first_visible = rows.len().saturating_sub(input_rows);
    let input_lines: Vec<Line> = rows[first_visible..]
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let prefix = if first_visible + i == 0 { " > " } else { "   " };
            Line::from(vec![
                Span::styled(prefix, prompt_style),
                Span::styled(row.clone(), text_style),
            ])
        })
        .collect();
    f.render_widget(Paragraph::new(input_lines), chunks[1]);

    // The cursor is always at the end of the buffer, i.e. the end of the
    // last wrapped row, on the last visible input line.
    let last_width = rows.last().map_or(0, |row| cell_width(row));
    let cursor_x = chunks[1]
        .x
        .saturating_add(u16::try_from(BRAIN_INPUT_MARGIN).unwrap_or(0))
        .saturating_add(u16::try_from(last_width).unwrap_or(u16::MAX))
        .min(chunks[1].x + chunks[1].width.saturating_sub(1));
    let cursor_y = chunks[1]
        .y
        .saturating_add(u16::try_from(input_rows.saturating_sub(1)).unwrap_or(0));
    f.set_cursor_position((cursor_x, cursor_y));

    let key_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
    let footer = Line::from(vec![
        Span::raw(" "),
        Span::styled("Enter", key_style),
        Span::styled(" send  ", dim),
        Span::styled("⌥Enter", key_style),
        Span::styled(" newline  ", dim),
        Span::styled("^U", key_style),
        Span::styled(" clear  ", dim),
        Span::styled("Esc", key_style),
        Span::styled(" cancel", dim),
    ]);
    f.render_widget(Paragraph::new(footer), chunks[3]);
}
```

with:

```rust
pub(crate) use text_dialog::{draw_capture_note, draw_manual_session_rename};
```

Delete `src/tui/draw_modals/capture_note.rs`.

Delete `src/tui/draw_modals/manual_session_rename.rs`.

- [ ] **Step 5: Hand a paste to the dialog**

It lands at the cursor. Only the queries are still typed.

In `src/tui/event_loop/paste.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent};
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
    /// The input of the open modal. `true` when it holds several lines.
    Modal(bool),
```

with:

```rust
    /// A dialog of the toolkit's, which reads a paste itself.
    Dialog,
    /// The input of the sharing dialog.
    ShareInput,
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        Some(TextTarget::SessionAgent) => handle_session_tab_input(app, AgentInput::Paste(text)),
```

with:

```rust
        Some(TextTarget::SessionAgent) => handle_session_tab_input(app, AgentInput::Paste(text)),
        Some(TextTarget::Dialog) => paste_into_dialog(app, text),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        Some(TextTarget::Modal(has_lines)) => type_text(app, has_lines, text),
```

with:

```rust
        Some(TextTarget::ShareInput) => type_text(app, text),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        ModalInput::BrainInput => Some(TextTarget::Modal(true)),
```

with:

```rust
        ModalInput::BrainInput | ModalInput::CaptureNote | ModalInput::ManualSessionRename => {
            Some(TextTarget::Dialog)
        }
        ModalInput::Share => Some(TextTarget::ShareInput),
```

In `src/tui/event_loop/paste.rs`, delete:

```rust
        ModalInput::CaptureNote | ModalInput::Share | ModalInput::ManualSessionRename => {
            Some(TextTarget::Modal(false))
        }
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
/// Types `text` into the input of the open modal, past every shortcut.
fn type_text(app: &mut App, has_lines: bool, text: &str) {
    for key in text_to_keys(text, has_lines) {
```

with:

```rust
/// A message keeps its lines. In a field each line break is a space, and one at
/// the very end is dropped: it came with the copied line, and nobody meant it.
fn paste_into_dialog(app: &mut App, text: &str) {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let text = text.strip_suffix('\r').unwrap_or(text);
    match app.overlay.modal_mut() {
        Some(Overlay::BrainInput(state)) => drop(state.message.handle_paste(text)),
        Some(Overlay::CaptureNote(state)) => drop(state.field.handle_paste(text)),
        Some(Overlay::ManualSessionRename(state)) => drop(state.field.handle_paste(text)),
        _ => {}
    }
}

/// Types `text` into the sharing dialog, past every shortcut.
fn type_text(app: &mut App, text: &str) {
    for key in text_to_keys(text) {
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
/// The keys that type `text`. A line break is a new line where the input holds
/// several, and a space elsewhere. One at the very end is dropped: it came with
/// the copied line, and nobody meant it. A tab is a space.
fn text_to_keys(text: &str, has_lines: bool) -> Vec<KeyEvent> {
```

with:

```rust
/// The keys that type `text`. A line break is a space. One at the very end is
/// dropped: it came with the copied line, and nobody meant it. A tab is a space.
fn text_to_keys(text: &str) -> Vec<KeyEvent> {
```

In `src/tui/event_loop/paste.rs`, delete:

```rust
            '\n' if has_lines => Some(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT)),
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --profile fast-test --lib -- typed_dialogs brain_input capture_note paste rename brain_keys state_misc`

Expected: PASS.

- [ ] **Step 7: Update the docs**

In `docs/architecture.md`, replace:

```markdown
agent whose panel has the keyboard, or types it into the open input, where a
line break is a space unless the input holds several lines. Where nothing takes
text it is dropped.
```

with:

```markdown
agent whose panel has the keyboard, or to the open dialog, where it lands at the
cursor and a line break is a space unless the dialog holds several lines. Into a
picker or a search it is typed. Where nothing takes text it is dropped.
```

In `docs/decisions.md`, replace:

```markdown
That is not a guess: `keymap::enter_inserts_newline` already relies on exactly
that byte sequence for the brain-input modal's newline, so the binding is
```

with:

```markdown
That is not a guess: the message to the agent already relied on exactly
that byte sequence for its line break, so the binding was
```

In `docs/decisions.md`, replace:

```markdown
  number while the rows under it changed, and could end on Delete.
```

with:

```markdown
  number while the rows under it changed, and could end on Delete.
- **A field with a cursor.** `Ctrl+U` deletes back to the start of the line, as in
  a shell, so at the end of the text it still clears it. The label is above the
  field, and a row for an error is there from the start, so the first one does not
  move the dialog.
- **`Ctrl+D` is idle in a dialog one types in.** The toolkit's fields leave on it. In
  brain it never did anything there, and a habit from the shell must not throw away a
  message of several lines. `event_loop/modal_route.rs` takes the key before the field
  sees it, so it does not reach the lists behind the dialog either, where it completes
  a task or deletes a file.
- **A message with rows.** It grows to 12 rows and then scrolls. `Ctrl+J` adds a
  line where a terminal sends nothing for `Alt+Enter`.
```

In `docs/features.md`, replace:

```markdown
Enter saves the trimmed unique title, Backspace edits, `Ctrl+U` clears, and Esc
```

with:

```markdown
Enter saves the trimmed unique title, `Ctrl+U` clears back to the start, and Esc
```

In `docs/features.md`, replace:

```markdown
  the line and `Esc` abandons it. A name already in use gains a numeric
```

with:

```markdown
  back to the start of the line and `Esc` abandons it. A name already in use gains a numeric
```

In `docs/keybindings.md`, replace:

```markdown
printable single-line text, Backspace, and `Ctrl+U` (clear). Enter validates
```

with:

```markdown
printable single-line text, Backspace, and `Ctrl+U` (clear back to the start). Enter validates
```

In `docs/keybindings.md`, replace:

```markdown
`Ctrl+U` clears the line, `Esc` abandons it.
```

with:

```markdown
`Ctrl+U` clears back to its start, `Esc` abandons it.
```

In `docs/keybindings.md`, replace:

```markdown
  it in an editor tab, `Ctrl+U` clears, `Esc` cancels. Captive while open.
```

with:

```markdown
  it in an editor tab, `Ctrl+U` clears back to the start, `Esc` cancels. Captive
  while open.
- **Every dialog one types in** edits like a shell: `←`/`→` and `Home`/`End`,
  `Alt+←`/`Alt+→` by word, `Ctrl+W` for the word before the cursor, `Ctrl+U` back
  to the start of the line. What is after the cursor stays, and so do the other
  lines of a message. A paste lands at the cursor. `Esc` and `Ctrl+C` leave without
  asking. `Ctrl+D` does nothing.
```

In `docs/keybindings.md`, replace:

```markdown
- **Brain-input** (`Ctrl+Shift+M`) — compose a seeded message. `Alt+Enter` newline, `Enter` send.
```

with:

```markdown
- **Brain-input** (`Ctrl+Shift+M`) — compose a seeded message. `Alt+Enter` or
  `Ctrl+J` newline, `Enter` send, `↑`/`↓` move between its rows.
```

In `docs/keybindings.md`, replace:

```markdown
`Alt+Enter` arrives as `ESC 0x0D` on every terminal — the same fact
`keymap::enter_inserts_newline` already relies on for the brain-input modal.
```

with:

```markdown
`Alt+Enter` arrives as `ESC 0x0D` on every terminal. The message to the agent
relies on the same fact for its line break.
```

In `docs/testing.md`, replace:

```markdown
  Every place with a text input, and the places without one.
```

with:

```markdown
  Every place with a text input, and the places without one.
- **Dialogs one types in** (`tui/app_brain/tests/{brain_input,capture_note}.rs`,
  `tui/app_brain/tests/manual_session/rename.rs`). What brain adds to the
  toolkit's fields: the text is there, a failure keeps it and says why, the next
  edit takes the reason away, and the cursor is drawn where one types.
  `tui/app_brain/tests/typed_dialogs.rs` has what holds in all of them and in
  sharing: the keys that leave, the one that does nothing, `Ctrl+U` in the middle of
  a text, and the look without color.
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs
git commit -m "feat: correct a message or a name where the mistake is (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: Sharing as a form

**Files:** Create `src/tui/share/form.rs`, `src/tui/share/link.rs`,
`src/tui/share/running.rs` and `src/tui/share/tests.rs`. Change
`src/tui/share/draw.rs`, `src/tui/share/mod.rs`, `src/tui/share/worker.rs`,
`src/share/workflow.rs`, `src/tui/event_loop/paste.rs`. Delete
`src/tui/event_loop/paste/tests.rs`. Change
`src/tui/app_brain/tests/share.rs`, `src/tui/app_brain/tests/typed_dialogs.rs` and
four docs.

- [ ] **Step 1: Write the failing tests**

A script stands in for the process that uploads, and a function for the
clipboard.

Create `src/tui/share/tests.rs`:

```rust
//! The form end to end, with stand-ins for the process and the clipboard.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use avandar_tui_kit::widgets::input::FormOutcome;
use crossterm::event::{KeyCode, KeyEvent};

use super::form::{ShareContext, ShareStep};
use super::worker::{Worker, tests::run_script};
use super::{ShareState, handle_paste};
use crate::workspace::{WorkspaceContext, WorkspaceId, WorkspaceName};

thread_local! {
    static COPIES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

const SHARED: &str = r#"printf '%s\n' '{"path":"/example/paper.pdf","url":"https://example.test/download","expires_at":"2026-10-17T00:00:00+00:00"}'"#;

type Start = fn(&WorkspaceContext, &Path, Duration) -> Result<Worker>;
type Copy = fn(&str) -> Result<()>;

const FINISH: Start = |_, _, _| Ok(run_script(SHARED));
const FAIL: Start = |_, _, _| {
    Ok(run_script(
        "printf '%s\\n' 'network unavailable' >&2; exit 1",
    ))
};
const COPY: Copy = |url| {
    COPIES.with_borrow_mut(|copies| copies.push(url.to_owned()));
    Ok(())
};
const REFUSE_COPY: Copy = |_| bail!("no clipboard here");

fn create_workspace(root: &Path) -> WorkspaceContext {
    WorkspaceContext::new(
        root,
        WorkspaceId::parse("8ccd7c41-1b6e-4a3c-b91e-1b0117b77a2b").unwrap(),
        WorkspaceName::parse("family").unwrap(),
        root,
        "tester",
        root,
    )
    .unwrap()
}

struct Sharing {
    state: ShareState,
    file: PathBuf,
    _directory: tempfile::TempDir,
}

impl Sharing {
    fn new(start: Start, copy: Copy) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("paper.pdf");
        std::fs::write(&file, b"PDF").unwrap();
        let context = ShareContext {
            cwd: directory.path().to_path_buf(),
            workspace: create_workspace(directory.path()),
            start,
            copy,
        };
        Self {
            state: ShareState::new(None, context),
            file,
            _directory: directory,
        }
    }

    fn press(&mut self, code: KeyCode) -> FormOutcome<()> {
        self.state
            .form
            .handle_key(&KeyEvent::from(code), &self.state.context)
    }

    fn paste(&mut self, text: &str) {
        handle_paste(&mut self.state, text);
    }

    fn step(&self) -> ShareStep {
        self.state.step().expect("the form always shows a step")
    }

    /// Answers both questions and waits until the process has ended.
    fn share(&mut self, duration: &str) {
        self.paste("paper.pdf");
        let _ = self.press(KeyCode::Enter);
        assert_eq!(self.step(), ShareStep::Expiration);
        self.paste(duration);
        let _ = self.press(KeyCode::Enter);
        assert_eq!(self.step(), ShareStep::Running);
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.step() == ShareStep::Running {
            assert!(Instant::now() < deadline, "the process did not end");
            let _ = self.state.form.tick(Instant::now(), &self.state.context);
            std::thread::yield_now();
        }
    }

    fn screen(&mut self) -> String {
        let theme = crate::render::theme::create_dark_theme();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 24)).unwrap();
        terminal
            .draw(|frame| super::draw(frame, &theme, &mut self.state, frame.area()))
            .unwrap();
        let cells = terminal.backend().buffer().content.iter();
        cells.map(ratatui::buffer::Cell::symbol).collect()
    }
}

#[test]
fn a_finished_sharing_copies_the_link_and_enter_copies_it_again() {
    let mut sharing = Sharing::new(FINISH, COPY);
    sharing.share("");

    assert_eq!(sharing.step(), ShareStep::Ready);
    assert!(sharing.screen().contains("copied to clipboard"));
    assert_eq!(sharing.press(KeyCode::Enter), FormOutcome::Consumed);
    assert_eq!(COPIES.take(), ["https://example.test/download"; 2]);
    assert_eq!(sharing.press(KeyCode::Esc), FormOutcome::Cancelled);
}

#[test]
fn a_copy_that_fails_leaves_the_link_on_the_screen() {
    let mut sharing = Sharing::new(FINISH, REFUSE_COPY);
    sharing.share("3 days");

    let screen = sharing.screen();
    assert!(screen.contains("https://example.test/download"));
    assert!(screen.contains("no clipboard here"));
    assert!(screen.contains("Enter tries again"));
}

#[test]
fn a_sharing_that_fails_goes_back_with_the_answers_kept() {
    let mut sharing = Sharing::new(FAIL, COPY);
    sharing.share("3 days");

    assert_eq!(sharing.step(), ShareStep::Expiration);
    let screen = sharing.screen();
    assert!(screen.contains("network unavailable"), "{screen}");
    assert!(screen.contains("3 days"), "{screen}");
    let file = sharing.file.canonicalize().unwrap();
    let path = sharing.state.form.model().path().unwrap();
    assert_eq!(path.canonicalize().unwrap(), file);
    // The next edit takes the reason away.
    let _ = sharing.press(KeyCode::Backspace);
    assert!(!sharing.screen().contains("network unavailable"));
}

#[test]
fn a_duration_out_of_range_keeps_the_question() {
    let mut sharing = Sharing::new(FINISH, COPY);
    sharing.paste("paper.pdf");
    let _ = sharing.press(KeyCode::Enter);
    sharing.paste("1 year");
    let _ = sharing.press(KeyCode::Enter);

    assert_eq!(sharing.step(), ShareStep::Expiration);
    assert!(sharing.state.form.error().unwrap().contains("7 days"));
}
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
use crate::tui::share::{SharePhase, handle_key};
```

with:

```rust
use crate::tui::share::{ShareStep, handle_key};
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
    assert!(matches!(state(&app).phase, SharePhase::Path));
    type_text(&mut app, "/not/a/real/file.pdf");
    app.submit_share();
    assert!(matches!(state(&app).phase, SharePhase::Path));
    assert!(
        state(&app)
            .error
            .as_ref()
```

with:

```rust
    assert_eq!(state(&app).step(), Some(ShareStep::Path));
    type_text(&mut app, "/not/a/real/file.pdf");
    handle_key(&mut app, &KeyCode::Enter.into());
    assert_eq!(state(&app).step(), Some(ShareStep::Path));
    assert!(
        state(&app)
            .error()
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
    assert!(matches!(&state(&app).phase, SharePhase::Expiration(picked) if picked == &path));
    assert_eq!(state(&app).duration().unwrap().as_secs(), 604_800);
    type_text(&mut app, "1 year");
    app.submit_share();
    assert!(state(&app).error.as_ref().unwrap().contains("7 days"));
    assert_eq!(state(&app).buffer, "1 year");
```

with:

```rust
    assert_eq!(state(&app).step(), Some(ShareStep::Expiration));
    assert_eq!(state(&app).path(), Some(path.as_path()));
    type_text(&mut app, "1 year");
    handle_key(&mut app, &KeyCode::Enter.into());
    assert!(state(&app).error().unwrap().contains("7 days"));
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
    app.execute_command(Command::Entry(EntryCommand::Share));
    assert!(matches!(state(&app).phase, SharePhase::Expiration(_)));
```

with:

```rust
    app.execute_command(Command::Entry(EntryCommand::Share));
    assert_eq!(state(&app).step(), Some(ShareStep::Expiration));
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
    assert!(matches!(&state(&app).phase, SharePhase::Expiration(path) if path == &expected));
```

with:

```rust
    assert_eq!(state(&app).step(), Some(ShareStep::Expiration));
    assert_eq!(state(&app).path(), Some(expected.as_path()));
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
    app.submit_share();
    assert!(matches!(state(&app).phase, SharePhase::Expiration(_)));
    assert_eq!(state(&app).buffer.len(), 0);
```

with:

```rust
    handle_key(&mut app, &KeyCode::Enter.into());
    assert_eq!(state(&app).step(), Some(ShareStep::Expiration));
```

In `src/tui/app_brain/tests/typed_dialogs.rs`, replace:

```rust
use crate::tui::palette::Command;
```

with:

```rust
use crate::tui::palette::{Command, EntryCommand};
```

In `src/tui/app_brain/tests/typed_dialogs.rs`, replace:

```rust
const DIALOGS: [(&str, Open); 3] = [
```

with:

```rust
const DIALOGS: [(&str, Open); 5] = [
```

In `src/tui/app_brain/tests/typed_dialogs.rs`, replace:

```rust
        app.overlay.replace(Overlay::ManualSessionRename(state));
```

with:

```rust
        app.overlay.replace(Overlay::ManualSessionRename(state));
    }),
    ("File or directory to share", |app| {
        app.execute_command(Command::Entry(EntryCommand::Share));
    }),
    ("How long should the link work?", |app| {
        let file = app.context.workspace_root().join("projects/plan.md");
        app.run_entry_command(EntryCommand::Share, &file);
```

In `src/tui/app_brain/tests/typed_dialogs.rs`, replace:

```rust
#[test]
fn without_color_a_dialog_still_says_what_it_wants() {
```

with:

```rust
#[test]
fn a_paste_brings_no_control_character_and_no_last_line_break() {
    let temporary = tempfile::tempdir().unwrap();
    for (title, open) in DIALOGS {
        let mut app = app(&temporary);
        open(&mut app);
        let paste = Event::Paste("a\u{1b}[31mb\u{7f}c\r\n".to_owned());
        assert!(!crate::tui::event_loop::update_application(
            &mut app, &paste
        ));
        type_text(&mut app, "d");

        let text = text_of(&draw(&mut app).0);
        assert!(text.contains("a[31mbcd"), "{title}: {text}");
    }
}

#[test]
fn without_color_a_dialog_still_says_what_it_wants() {
```

- [ ] **Step 2: Run them**

Run: `cargo test --profile fast-test --lib -- share`

Expected: FAIL to compile: there is no `ShareStep`, and `ShareState` has no
`step`, `path` and `error`.

- [ ] **Step 3: Let a test start any script as the worker**

In `src/tui/share/worker.rs`, replace:

```rust
use std::path::{Path, PathBuf};
```

with:

```rust
use std::path::Path;
```

In `src/tui/share/worker.rs`, delete:

```rust
    pub(super) path: PathBuf,
```

In `src/tui/share/worker.rs`, replace:

```rust
        Self::from_child(child, path.to_path_buf())
    }

    fn from_child(mut child: Child, path: PathBuf) -> Result<Self> {
```

with:

```rust
        Self::from_child(child)
    }

    fn from_child(mut child: Child) -> Result<Self> {
```

In `src/tui/share/worker.rs`, delete:

```rust
            path,
```

In `src/tui/share/worker.rs`, replace:

```rust
mod tests {
```

with:

```rust
pub(super) mod tests {
```

In `src/tui/share/worker.rs`, replace:

```rust
    fn child(script: &str) -> Child {
        Command::new("/bin/sh")
```

with:

```rust
    /// A worker that runs a script in place of `brain share`.
    pub(in crate::tui::share) fn run_script(script: &str) -> Worker {
        let child = Command::new("/bin/sh")
```

In `src/tui/share/worker.rs`, replace:

```rust
            .unwrap()
```

with:

```rust
            .unwrap();
        Worker::from_child(child).unwrap()
```

In `src/tui/share/worker.rs`, replace:

```rust
        let child = child(
```

with:

```rust
        let mut worker = run_script(
```

In `src/tui/share/worker.rs`, delete:

```rust
        let mut worker = Worker::from_child(child, PathBuf::from("/example/paper.pdf")).unwrap();
```

In `src/tui/share/worker.rs`, replace:

```rust
        let child = child("printf '%s\\n' 'network unavailable' >&2; exit 1");
        let mut worker = Worker::from_child(child, PathBuf::new()).unwrap();
```

with:

```rust
        let mut worker = run_script("printf '%s\\n' 'network unavailable' >&2; exit 1");
```

In `src/tui/share/worker.rs`, replace:

```rust
        let child = child("exec sleep 30");
        let pid = child.id();
        let worker = Worker::from_child(child, PathBuf::new()).unwrap();
```

with:

```rust
        let worker = run_script("exec sleep 30");
        let pid = worker.child.id();
```

In `src/share/workflow.rs`, replace:

```rust
#[derive(Serialize, Deserialize)]
```

with:

```rust
#[derive(Clone, Serialize, Deserialize)]
```

- [ ] **Step 4: Write the steps**

Create `src/tui/share/form.rs`:

```rust
//! The questions of sharing, the wait, and the link at the end, as one form.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result};
use avandar_tui_kit::widgets::command::{KeyChord, MotionTable};
use avandar_tui_kit::widgets::input::form::controls::TextControl;
use avandar_tui_kit::widgets::input::{
    Control, FormModel, FormMotion, FormSettings, FormState, TextFieldState,
};
use crossterm::event::KeyCode;

use super::link::{LinkControl, SharedLink};
use super::running::RunningControl;
use super::worker::Worker;
use crate::share::ShareResult;
use crate::workspace::WorkspaceContext;

/// Where the form is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ShareStep {
    Path,
    Expiration,
    Running,
    Ready,
}

const STEPS: [ShareStep; 4] = [
    ShareStep::Path,
    ShareStep::Expiration,
    ShareStep::Running,
    ShareStep::Ready,
];

/// What a step answers with.
pub(crate) enum ShareAnswer {
    Path(String),
    Expiration(String),
    Shared(ShareResult),
}

/// What the form does outside itself.
pub(crate) struct ShareContext {
    pub(super) cwd: PathBuf,
    pub(super) workspace: WorkspaceContext,
    pub(super) start: fn(&WorkspaceContext, &Path, Duration) -> Result<Worker>,
    pub(super) copy: fn(&str) -> Result<()>,
}

/// The answers so far.
pub(crate) struct ShareModel {
    /// Whether the path was picked before the form opened.
    is_path_given: bool,
    path: Option<PathBuf>,
    /// The process that shares, until the step that waits for it takes it.
    worker: Cell<Option<Worker>>,
    link: Option<SharedLink>,
}

impl ShareModel {
    pub(super) fn new(path: Option<PathBuf>) -> Self {
        Self {
            is_path_given: path.is_some(),
            path,
            worker: Cell::new(None),
            link: None,
        }
    }

    /// What is shared, once it is known.
    pub(super) fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn try_accept(&mut self, answer: ShareAnswer, context: &ShareContext) -> Result<()> {
        match answer {
            ShareAnswer::Path(typed) => {
                self.path = Some(context.resolve(Path::new(typed.trim()))?);
            }
            ShareAnswer::Expiration(typed) => {
                let duration = crate::share::expiration(&typed)?;
                // It may have gone since it was picked.
                let path =
                    context.resolve(self.path.as_deref().unwrap_or_else(|| Path::new("")))?;
                let worker = (context.start)(&context.workspace, &path, duration)?;
                self.worker.set(Some(worker));
            }
            ShareAnswer::Shared(result) => {
                self.link = Some(SharedLink::copied(result, context));
            }
        }
        Ok(())
    }
}

impl ShareContext {
    fn resolve(&self, path: &Path) -> Result<PathBuf> {
        crate::share::resolve_path(path, &self.cwd, self.workspace.root())
    }

    pub(super) fn copy_link(&self, url: &str) -> Result<()> {
        (self.copy)(url).context("Could not copy download link")
    }
}

impl FormModel for ShareModel {
    type View = ShareStep;
    type Value = ShareAnswer;
    type Context = ShareContext;
    type Output = ();

    fn route(&self) -> Vec<ShareStep> {
        STEPS[usize::from(self.is_path_given)..].to_vec()
    }

    fn create_control(
        &self,
        step: &ShareStep,
        _: &ShareContext,
    ) -> Box<dyn Control<ShareContext, ShareAnswer>> {
        match step {
            ShareStep::Path => Box::new(create_path_control()),
            ShareStep::Expiration => Box::new(create_expiration_control()),
            ShareStep::Running => Box::new(RunningControl::new(self.worker.take())),
            ShareStep::Ready => Box::new(LinkControl::new(self.link.clone())),
        }
    }

    fn accept(
        &mut self,
        _: &ShareStep,
        answer: ShareAnswer,
        context: &ShareContext,
    ) -> Result<(), String> {
        self.try_accept(answer, context).map_err(|error| {
            crate::logging::log(format!(
                "share submit failed error={}",
                crate::logging::format_error_chain(error.as_ref())
            ));
            format!("{error:#}")
        })
    }

    fn output(&self, _: &ShareContext) -> Result<(), String> {
        Ok(())
    }
}

/// The form at its first question. Esc leaves from every step, and a sharing
/// that runs ends with the form.
pub(super) fn create_form(path: Option<PathBuf>, context: &ShareContext) -> FormState<ShareModel> {
    let keys = [
        (KeyChord::plain(KeyCode::Esc), FormMotion::Cancel),
        (KeyChord::ctrl('c'), FormMotion::Cancel),
    ];
    let keys = MotionTable::new(keys).with_press_only(|_| true);
    FormState::new(ShareModel::new(path), context)
        .with_settings(FormSettings::default().with_keys(keys))
}

fn create_path_control() -> TextControl<ShareAnswer> {
    let field = TextFieldState::new("File or directory to share")
        .with_help("Relative paths start at the current working directory.");
    TextControl::new(field, |typed| ShareAnswer::Path(typed.to_owned()))
}

fn create_expiration_control() -> TextControl<ShareAnswer> {
    let field = TextFieldState::new("How long should the link work?")
        .with_help(
            "Blank defaults to 7 days. Examples: 1h, 12 hours, 3 days.\n\
             Backblaze allows 1 second through 7 days.\n\
             Directories become a ZIP inside the selected directory.",
        )
        .with_placeholder("7 days");
    TextControl::new(field, |typed| ShareAnswer::Expiration(typed.to_owned()))
}
```

Create `src/tui/share/running.rs`:

```rust
//! The step that waits for the sharing process.

use std::time::Instant;

use avandar_tui_kit::widgets::input::{Control, ControlOutcome};
use avandar_tui_kit::widgets::style::{Role, Theme, wrap_line};
use crossterm::event::KeyEvent;
use ratatui::layout::Size;
use ratatui::text::Line;

use super::form::{ShareAnswer, ShareContext};
use super::worker::Worker;

/// Shows what the process last said it does. Dropping it ends the process.
pub(super) struct RunningControl {
    worker: Option<Worker>,
    progress: String,
}

impl RunningControl {
    pub(super) fn new(worker: Option<Worker>) -> Self {
        Self {
            worker,
            progress: "Preparing to share...".to_owned(),
        }
    }
}

impl Control<ShareContext, ShareAnswer> for RunningControl {
    fn handle_key(&mut self, _: &KeyEvent, _: &ShareContext) -> ControlOutcome<ShareAnswer> {
        ControlOutcome::Ignored
    }

    /// A failure goes back to the question before, which still has its answer.
    fn tick(&mut self, _: Instant, _: &ShareContext) -> ControlOutcome<ShareAnswer> {
        let Some(worker) = &mut self.worker else {
            return ControlOutcome::Failed("Sharing did not start".to_owned());
        };
        match worker.poll(&mut self.progress) {
            Ok(None) => ControlOutcome::Consumed,
            Ok(Some(result)) => ControlOutcome::Submitted(ShareAnswer::Shared(result)),
            Err(error) => {
                crate::logging::log(format!(
                    "share worker failed error={}",
                    crate::logging::format_error_chain(error.as_ref())
                ));
                ControlOutcome::Failed(format!("{error:#}"))
            }
        }
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let progress = Line::styled(self.progress.clone(), theme.style(Role::Value));
        let hint = "The link will be copied when ready.";
        let mut lines = wrap_line(&progress, size.width);
        lines.push(Line::default());
        lines.push(Line::styled(hint, theme.style(Role::Muted)));
        lines
    }
}
```

Create `src/tui/share/link.rs`:

```rust
//! The last step: the link, and Enter to copy it again.

use avandar_tui_kit::widgets::input::{Control, ControlOutcome};
use avandar_tui_kit::widgets::style::{Role, Theme, wrap_line};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Size;
use ratatui::text::Line;

use super::form::{ShareAnswer, ShareContext};
use crate::share::ShareResult;

/// A link and what became of its last copy.
#[derive(Clone)]
pub(super) struct SharedLink {
    result: ShareResult,
    copy: Result<(), String>,
}

impl SharedLink {
    /// Copies the link of a sharing that has just finished.
    pub(super) fn copied(result: ShareResult, context: &ShareContext) -> Self {
        let copy = copy(&result, context);
        Self { result, copy }
    }
}

/// The URL itself never reaches the log.
fn copy(result: &ShareResult, context: &ShareContext) -> Result<(), String> {
    context.copy_link(&result.url).map_err(|error| {
        crate::logging::log(format!(
            "share clipboard copy failed error={}",
            crate::logging::format_error_chain(error.as_ref())
        ));
        format!("{error:#}. Enter tries again.")
    })
}

pub(super) struct LinkControl {
    /// `None` only without a finished sharing, which no route leads to.
    link: Option<SharedLink>,
}

impl LinkControl {
    pub(super) const fn new(link: Option<SharedLink>) -> Self {
        Self { link }
    }
}

impl Control<ShareContext, ShareAnswer> for LinkControl {
    fn handle_key(
        &mut self,
        key: &KeyEvent,
        context: &ShareContext,
    ) -> ControlOutcome<ShareAnswer> {
        if key.code != KeyCode::Enter || !key.is_press() {
            return ControlOutcome::Ignored;
        }
        if let Some(link) = &mut self.link {
            link.copy = copy(&link.result, context);
        }
        ControlOutcome::Consumed
    }

    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let Some(SharedLink { result, copy }) = &self.link else {
            return Vec::new();
        };
        let heading = match copy {
            Ok(()) => "Download link copied to clipboard",
            Err(_) => "Download link ready",
        };
        let value = |text: String| Line::styled(text, theme.style(Role::Value));
        let mut lines = vec![
            Line::styled(heading, theme.style(Role::Accent)),
            value(result.path.display().to_string()),
            value(format!("Expires: {}", result.expires_at)),
            Line::default(),
            value(result.url.clone()),
            Line::default(),
            Line::styled(
                "Anyone with this link can download until it expires.",
                theme.style(Role::Muted),
            ),
        ];
        if let Err(reason) = copy {
            lines.push(Line::styled(reason.clone(), theme.style(Role::Error)));
        }
        lines
            .iter()
            .flat_map(|line| wrap_line(line, size.width))
            .collect()
    }
}
```

- [ ] **Step 5: Put the form in brain's frame**

Replace all of `src/tui/share/mod.rs` with:

```rust
//! Captive sharing flow. Slow work runs in a workspace-pinned child process.
mod draw;
mod form;
mod link;
mod running;
mod worker;
pub(crate) use draw::draw;

use std::path::Path;
use std::time::Instant;

use avandar_tui_kit::widgets::input::{FormOutcome, FormState};
use crossterm::event::KeyEvent;

use crate::tui::App;
use crate::tui::overlay::Overlay;
pub(crate) use form::ShareStep;
use form::{ShareContext, ShareModel, create_form};
use worker::Worker;

#[cfg(test)]
mod tests;

pub(crate) struct ShareState {
    form: FormState<ShareModel>,
    context: ShareContext,
}

impl ShareState {
    fn new(path: Option<&Path>, context: ShareContext) -> Self {
        Self {
            form: create_form(path.map(Path::to_path_buf), &context),
            context,
        }
    }

    pub(crate) fn step(&self) -> Option<ShareStep> {
        self.form.view().copied()
    }

    #[cfg(test)]
    pub(crate) fn path(&self) -> Option<&Path> {
        self.form.model().path()
    }

    #[cfg(test)]
    pub(crate) fn error(&self) -> Option<&str> {
        self.form.error()
    }
}

impl App {
    pub(crate) fn open_share_input(&mut self, path: Option<&Path>) {
        match std::env::current_dir() {
            Ok(cwd) => {
                let context = ShareContext {
                    cwd,
                    workspace: self.context.workspace().clone(),
                    start: Worker::start,
                    copy: |url| crate::open_target::copy_to_clipboard(Path::new(url)),
                };
                let _ = self
                    .overlay
                    .open(Overlay::Share(ShareState::new(path, context)));
            }
            Err(error) => {
                crate::logging::log(format!(
                    "share open failed: cannot resolve current directory error={error}"
                ));
                self.status
                    .set_flash(crate::tui::modal_state::FlashKind::Error(format!(
                        "Cannot resolve current directory: {error}"
                    )));
            }
        }
    }

    pub(crate) fn tick_share(&mut self) {
        let Some(Overlay::Share(state)) = self.overlay.modal_mut() else {
            return;
        };
        let has_moved = matches!(
            state.form.tick(Instant::now(), &state.context),
            FormOutcome::Moved
        );
        // Sharing a directory leaves a ZIP in it.
        if has_moved && state.step() == Some(ShareStep::Ready) {
            self.search_refresh();
        }
    }
}

pub(crate) fn handle_key(app: &mut App, key: &KeyEvent) {
    let Some(Overlay::Share(state)) = app.overlay.modal_mut() else {
        return;
    };
    // Dropping the form ends a sharing that runs.
    if state.form.handle_key(key, &state.context) == FormOutcome::Cancelled {
        app.overlay.close();
    }
}

pub(crate) fn handle_paste(state: &mut ShareState, text: &str) {
    // A paste never leaves the form.
    let _ = state.form.handle_paste(text, &state.context);
}
```

Replace all of `src/tui/share/draw.rs` with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect, Size},
    text::Line,
    widgets::Paragraph,
};

use super::ShareState;
use super::form::ShareStep;
use crate::tui::draw_modals::{draw_footer, draw_modal_frame};

const SIZE: Size = Size::new(94, 18);

pub(crate) fn draw(frame: &mut Frame, theme: &Theme, state: &mut ShareState, area: Rect) {
    let accent = theme.style(Role::Accent);
    let inner = draw_modal_frame(frame, accent, "Share a download link", SIZE, area);
    let step = state.step();
    // Which file it is about, where a question does not say it.
    let path = match step {
        Some(ShareStep::Expiration) => state.form.model().path(),
        _ => None,
    };
    let num_path_rows = if path.is_some() { 2 } else { 0 };
    let [_, path_area, form_area, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(num_path_rows),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    if let Some(path) = path {
        let line = Line::styled(path.display().to_string(), theme.style(Role::Value));
        frame.render_widget(Paragraph::new(line), path_area);
    }
    frame.render_widget(state.form.to_widget_mut(theme), form_area);
    if let Some(cursor) = state.form.cursor_position(form_area) {
        frame.set_cursor_position(cursor);
    }
    draw_footer(frame, theme, keys_for_step(step), footer);
}

const fn keys_for_step(step: Option<ShareStep>) -> &'static [(&'static str, &'static str)] {
    match step {
        Some(ShareStep::Path) => &[
            ("Enter", "choose path"),
            ("Ctrl+U", "clear to start"),
            ("Esc", "cancel"),
        ],
        Some(ShareStep::Expiration) => &[
            ("Enter", "share"),
            ("Ctrl+U", "clear to start"),
            ("Esc", "cancel"),
        ],
        Some(ShareStep::Running) => &[("Esc", "cancel sharing")],
        Some(ShareStep::Ready) | None => &[("Enter", "copy link"), ("Esc", "close")],
    }
}
```


With the last dialog that got its paste as keys goes the code that typed them.

In `src/tui/event_loop/paste.rs`, delete:

```rust

use crossterm::event::{KeyCode, KeyEvent};
```

In `src/tui/event_loop/paste.rs`, delete:

```rust
use super::modal_route::route_modal_key;

```

In `src/tui/event_loop/paste.rs`, delete:

```rust
    /// The input of the sharing dialog.
    ShareInput,
```

In `src/tui/event_loop/paste.rs`, delete:

```rust
        Some(TextTarget::ShareInput) => type_text(app, text),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        ModalInput::BrainInput | ModalInput::CaptureNote | ModalInput::ManualSessionRename => {
            Some(TextTarget::Dialog)
        }
        ModalInput::Share => Some(TextTarget::ShareInput),
```

with:

```rust
        ModalInput::BrainInput
        | ModalInput::CaptureNote
        | ModalInput::ManualSessionRename
        | ModalInput::Share => Some(TextTarget::Dialog),
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
        Some(Overlay::ManualSessionRename(state)) => drop(state.field.handle_paste(text)),
```

with:

```rust
        Some(Overlay::ManualSessionRename(state)) => drop(state.field.handle_paste(text)),
        Some(Overlay::Share(state)) => crate::tui::share::handle_paste(state, text),
```

In `src/tui/event_loop/paste.rs`, delete:

```rust

/// Types `text` into the sharing dialog, past every shortcut.
fn type_text(app: &mut App, text: &str) {
    for key in text_to_keys(text) {
        route_modal_key(app, &key, false);
    }
}

/// The keys that type `text`. A line break is a space. One at the very end is
/// dropped: it came with the copied line, and nobody meant it. A tab is a space.
fn text_to_keys(text: &str) -> Vec<KeyEvent> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.strip_suffix('\n').unwrap_or(&text);
    text.chars()
        .filter_map(|character| match character {
            '\n' | '\t' => Some(KeyCode::Char(' ').into()),
            _ if character.is_control() => None,
            _ => Some(KeyCode::Char(character).into()),
        })
        .collect()
}

#[cfg(test)]
mod tests;
```

Delete `src/tui/event_loop/paste/tests.rs`.

- [ ] **Step 6: Run the tests**

Run: `cargo test --profile fast-test --lib -- share typed_dialogs paste`

Expected: PASS.

- [ ] **Step 7: Update the docs**

In `docs/architecture.md`, replace:

```markdown
`tui/share/` owns the path/expiration/progress/result modal, renderer, and child
worker. The worker runs the CLI with the canonical workspace selector, expected
UUID, explicit path/duration, and JSON output. Captured progress is polled by
App's recurring tick; no cloud IO or compression runs on the event loop.
The overlay owns the child process group and terminates/reaps it on cancellation
or shutdown. The result remains visible after automatic clipboard copy.
```

with:

```markdown
`tui/share/` is one of the toolkit's forms. `form.rs` has its steps, path,
expiration, progress and link, and what is known after each. `running.rs` waits
for the child worker and `link.rs` shows the link and copies it. A path that was
picked before leaves its step out. The worker runs the CLI with the canonical
workspace selector, expected UUID, explicit path/duration, and JSON output. The
step polls it on App's recurring tick; no cloud IO or compression runs on the
event loop. The step owns the child process group, so leaving the form or
shutting down terminates and reaps it. A sharing that fails goes back to the
question before it, with the reason and the answers kept. The link stays visible
after the automatic clipboard copy.
```

In `docs/decisions.md`, replace:

```markdown
  line where a terminal sends nothing for `Alt+Enter`.
```

with:

```markdown
  line where a terminal sends nothing for `Alt+Enter`.
- **Sharing is a form.** Its steps know nothing of each other, and the toolkit
  goes back a step with the answers kept when the upload fails. Only `Esc` and
  `Ctrl+C` leave it.
```

In `docs/keybindings.md`, replace:

```markdown
shares; Ctrl+U clears input; Esc/Ctrl+C cancels. Invalid paths and durations stay
```

with:

```markdown
shares; Ctrl+U clears back to the start; Esc/Ctrl+C cancels. Invalid paths and durations stay
```

In `docs/testing.md`, replace:

```markdown
default expiry, modal rendering, and child progress/result/cancellation.
```

with:

```markdown
default expiry, modal rendering, and child progress/result/cancellation.
`tui/share/tests.rs` runs the whole form with a script in place of brain and a
function in place of the clipboard.
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs
git commit -m "refactor: share through a form (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -n 'crate::confirm\b|ConfirmKind|ConfirmIntent|ConfirmChoice|TaskConfirmation|SearchConfirmation|enter_inserts_newline|wrap_input|text_to_keys|SharePhase' src tests docs --glob '!docs/{superpowers,product-manager,code-walkthroughs,investigations}/**'
rg -n '(buffer|input)\.(push|pop)\(' src/tui --glob '!**/tests/**'
cargo tree -d --depth 0 -e normal | grep -E '^(ratatui|crossterm) '
```

Expected: nothing from the first and the last. The second lists only the queries of
the pickers and the searches, if any.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
```

Expected: both succeed. Fix what they report, then run both again.

- [ ] **Step 3: See it in a terminal**

No agent and no signed-in session is needed. In iTerm2, and in the terminal of
Orca or VS Code, each once directly and once inside tmux. Use the virtual machine
that the toolkit's [`docs/testing.md`](../testing.md) describes, never the
development machine's own desktop. Start `cargo run --release -- tasks all` in a
throwaway workspace with a few tasks.

- `Ctrl+D` on a task: Yes has the focus, `→` and `Tab` go around, `y` and `n`
  answer. In the brain-directory view, `Ctrl+D` on a file: the box is red and No
  has the focus.
- `Ctrl+Backspace` on a task: the first choice is highlighted, and again after
  each choice that changes the rows. In a window 44 columns wide the keys take two
  rows. The details scroll with `PageUp` and `PageDown`, and end with what each
  choice about other tasks does. Make the window so low that three rows of them
  show: each press goes on with the row after the last. Make the window wider and narrower again: the
  highlighted choice stays.
- **Create a new capture note** in the palette: type a name, go back with `←`,
  correct it, paste a word. The cursor stands where one types. `Ctrl+U` in the
  middle leaves what is after the cursor, `Ctrl+D` does nothing, `Esc` leaves.
- The message to the agent, from the palette's **Message brain**: `Alt+Enter` and
  `Ctrl+J` add a line, `↑` and `↓` move between the rows, and the thirteenth row
  scrolls. `Ctrl+D` changes nothing. Leave with `Esc`: do not send it.
- **Share a file or directory**: a path that does not exist says so and stays.
  With a file, `1 year` says that 7 days is the most. Leave with `Esc`.

- [ ] **Step 4: Run the live matrices**

They drive the whole shell with real agent programs against local model servers
in throwaway homes, with no signed-in session. Read "The milestone gate" in
brain's `docs/testing.md` first. `$SUPPORTED` is a directory outside the
repository that holds a `claude` (2.1.345 or later) and a `codex` (0.178.0 or
later) program, and `$RESULTS` one for the reports.

```sh
cargo build --release --locked --bin brain --example m2_screen
cargo build --profile fast-test --locked --bin brain --features test-leases --target-dir target/test-leases
python3 -B scripts/check_m1_trust.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-inputs-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-inputs-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: four commits, each with its version. The repository has no CI
workflow, so Steps 2 and 4 are the checks.

Landing means brain reads no key of a dialog itself, and `m13-brain-documents` can
change how a shared link is copied in one place, `src/tui/share/link.rs`.
