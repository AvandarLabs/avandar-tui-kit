# `m13-brain-layout` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** brain's one modal, its two panels, the bands below them, its tabs and
its status row are the toolkit's parts, and every shortcut in the help can be
reached.

**Architecture:** `App` keeps a `ModalHost<Overlay>`. `ShellState` keeps one
`SplitState` for focus and sides, and the tabs in a `TabsState`.
`App::shell_geometry` is the one answer for where things are. A failure is a
`Banner`, and the row below the tasks a `StatusLine` made from what brain knows.
Which tab follows a closed one, and the number of each launch, stay brain's.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `pty`, `term` and `widgets`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-widgets`, brain's adoption](../specs/avandar-tui-widgets.md#brain),
[layout](../specs/avandar-tui-widgets.md#layout-and-command),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

`m13-brain-style` is on brain's `main`, and `m10-widget-lab` is on the toolkit's.

```sh
git fetch origin && git switch -c refactor/toolkit-layout origin/main
ls src/render/theme.rs src/tui/draw/layout.rs src/tui/draw/error.rs src/tui/draw/geometry.rs
grep -c 'overlay: Option<Overlay>' src/tui/mod.rs
```

Expected: the four files, and `1`.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| Every drawer takes `theme: &Theme` after the frame | `grep -n 'pub(crate) fn draw_help' src/tui/draw_help.rs` | Give the new drawers what the others take |
| `ModalHost::open` gives the modal back when one is open | `docs/widgets.md` in the toolkit | Every `let _ = self.overlay.open(..)` keeps its meaning: an open modal stays |
| `TabsState::replace_tabs` keeps the active tab by its id | Task 3's test `the_active_tab_is_on_the_screen_when_the_tabs_do_not_all_fit` | Select the active one again after replacing |
| Even halves: with an odd width the main view has the smaller half when it is at the left | `cargo test --profile fast-test --lib panel_geometry` | Set `with_primary_percent` |

## Interfaces

### Consumes

From `avandar_tui_kit::widgets::layout`:

```rust
ModalHost::<M>::{new, is_open, modal, modal_mut, open -> Result<(), M>, replace -> Option<M>, close -> Option<M>}
SplitState::{new, areas, focused_pane, pane_on, focus, swap_sides}, SplitSettings::with_primary_side
split_frame(Rect, header: u16, footer: u16, min_body: u16) -> FrameAreas
centered_rect(Rect, Size) -> Rect, inset_rect(Rect, u16, u16) -> Rect
Banner::{new, num_rows, to_widget}
TabId, TabIds::{new, issue}, Tab::new, TabsState::{new, replace_tabs, rename, select, cycle, active_id, to_widget_mut}
StatusLine::{new, flash, set_background, set_warning, set_hint, to_lines, to_widget}, FlashEnd::NextKey
```

From `avandar_tui_kit::widgets::style`: `wrap_line`. From `m13-brain-style`:
`create_theme` and the roles.

### Produces

```rust
// brain::tui, inside brain
pub(crate) struct App { overlay: ModalHost<Overlay>, /* .. */ }
impl App { pub(crate) fn shell_geometry(&self, area: Rect) -> ShellGeometry; }

// brain::tui::state::ShellState
pub(crate) const fn split(&self) -> &SplitState;
pub(crate) fn tab_strip(&mut self, visible: &[SessionHandle], titles: Vec<String>)
    -> Option<&mut TabsState<SessionHandle>>;                     // None with one tab or none

// brain::tui::draw::geometry
pub(crate) struct BandRows { error: u16, pending: u16, update: u16 }
pub(crate) fn compute_shell_geometry(area: Rect, rows: BandRows, split: Option<&SplitState>, tab_count: usize) -> ShellGeometry;
pub(crate) fn panel_areas(brain_area: Rect, tab_count: usize) -> FrameAreas;   // tabs, screen, keys

// brain::tui::model
pub(crate) use avandar_tui_kit::widgets::layout::TabId as SessionTabId;

// brain::tui::status_warning
pub(crate) fn create_status_line(theme: &Theme, flash: Option<&FlashKind>, sync_status: Option<&str>,
    persistent_warning: Option<&str>, hint: Line<'static>) -> StatusLine;
```

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/tui/draw/layout.rs` | delete | Replaced by `centered_rect`; one function moves to `tasks_panel.rs` |
| `src/tui/draw/error.rs` | delete | Replaced by `Banner` |
| `src/tui/tests/render_routing.rs` | delete | It tested a copy; its tests move beside the code that runs |
| `src/tui/draw/bands.rs` | create | The bands below the panels |
| `src/tui/state/tasks/interaction/tests.rs`, `src/tui/app_brain/tests/panels.rs`, `src/tui/app_brain/tests/help.rs` | create | Tests |
| `src/tui/overlay/mod.rs`, `src/tui/mod.rs`, `src/tui/app_state/construct.rs` | change | The host |
| `src/tui/app_actions/`, `src/tui/handlers/`, `src/tui/event_loop/`, `src/tui/task_removal/`, `src/tui/share/mod.rs`, `src/tui/sync_conflicts/mod.rs`, `src/tui/sync_engine/app.rs`, `src/tui/search_view.rs`, `src/tui/app_manual_session/attach.rs` | change | The host's methods instead of three functions |
| `src/tui/draw/geometry.rs`, `src/tui/app_brain_tab.rs`, `src/tui/state/shell.rs` | change | Focus, sides and areas |
| `src/tui/model.rs`, `src/tui/state/brain/`, `src/tui/state/shell/selection.rs`, `src/tui/draw/brain_panel.rs` | change | Tab ids and tabs |
| `src/tui/status_warning.rs`, `src/tui/draw/tasks_panel.rs`, `src/tui/draw_help.rs` | change | The status row, the help |
| `src/confirm.rs`, `src/tui/draw_*.rs`, `src/tui/draw_modals/`, `src/tui/share/draw.rs`, `src/tui/sync_conflicts/draw.rs`, `src/tui/task_removal/render.rs` | change | `centered_rect` from the toolkit |
| `tests/tui_overlay_architecture.rs`, `tests/tui_dependencies_architecture/`, `tests/tui_state_aggregates_architecture/` | change | The new fields |
| 6 files in `docs/` | change | The same, in words |

Tests that go away because the toolkit has them: the four about opening, replacing
and closing a modal. brain's rule for the tab after a closed one keeps its tests.

## Rules for this slice

- Every commit bumps brain's version, as its `AGENTS.md` asks: the patch number.
- `geometry.rs` stays: which bands there are, and what a panel holds, is brain's
  arrangement. It adds no arithmetic of its own.
- The launch counter stays beside the `TabId` in `SessionHandle`, so a late answer
  of an earlier launch still finds nothing.
- An id that is issued and then not used is gone. Nothing depends on the ids
  being without gaps.
- `PanelSide` stays in the database's words, `left` and `right`.
- Do not run `cargo fmt` over the repository. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: One modal host

**Files:** Change the three guards, `src/tui/overlay/mod.rs`, `src/tui/mod.rs`,
`src/tui/app_state/construct.rs`, 23 more files that open or close a modal, 25
test files, 3 files in `docs/`.

- [ ] **Step 1: Change the guards**

In `tests/tui_dependencies_architecture/boundaries.rs`, replace:

```rust
        field_type_count(app_body, &["Option", "<", "Overlay", ">"]),
```

with:

```rust
        field_type_count(app_body, &["ModalHost", "<", "Overlay", ">"]),
```

In `tests/tui_overlay_architecture.rs`, replace:

```rust
        tui.contains("overlay: Option<Overlay>"),
        "the shell must own exactly one data-bearing overlay slot"
    );
    assert_eq!(
        tui.matches("Option<Overlay>").count(),
        1,
        "the shell must expose only one overlay slot"
```

with:

```rust
        tui.contains("overlay: ModalHost<Overlay>"),
        "the shell must own exactly one host for its modals"
    );
    assert_eq!(
        tui.matches("ModalHost<").count(),
        1,
        "the shell must expose only one host"
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    ("overlay", "Option<Overlay>"),
```

with:

```rust
    ("overlay", "ModalHost<Overlay>"),
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --no-fail-fast --test tui_overlay_architecture --test tui_dependencies_architecture --test tui_state_aggregates_architecture
```

Expected: FAIL in each of the three, `the shell must own exactly one host for its
modals` in the first.

- [ ] **Step 3: Give the shell a host**

In `src/tui/overlay/mod.rs`, replace:

```rust
//! The shell's single modal owner and its explicit state transitions.
```

with:

```rust
//! What the shell's one modal can be, and who gets its keys. The host that holds
//! it, and opens, replaces and closes it, is the toolkit's.
```

In `src/tui/overlay/mod.rs`, delete:

```rust
/// Open `next` only when no modal is active.
pub(crate) fn open_overlay(active: &mut Option<Overlay>, next: Overlay) -> bool {
    if active.is_some() {
        return false;
    }
    *active = Some(next);
    true
}

/// Replace the active modal as one explicit transition.
pub(crate) fn replace_overlay(active: &mut Option<Overlay>, next: Overlay) -> Option<Overlay> {
    active.replace(next)
}

/// Close and return the active modal.
pub(crate) fn close_overlay(active: &mut Option<Overlay>) -> Option<Overlay> {
    active.take()
}

```

In `src/tui/overlay/mod.rs`, replace:

```rust
    use crate::tui::overlay::{
        ModalInput, Overlay, close_overlay, modal_input_target, open_overlay, replace_overlay,
    };
```

with:

```rust
    use crate::tui::overlay::{ModalInput, Overlay, modal_input_target};
```

In `src/tui/overlay/mod.rs`, delete:

```rust
    }

    #[test]
    fn opening_populates_an_empty_overlay_slot() {
        let mut active = None;

        assert!(open_overlay(
            &mut active,
            Overlay::Help(HelpState { scroll: 4 })
        ));
        assert!(matches!(
            active,
            Some(Overlay::Help(HelpState { scroll: 4 }))
        ));
    }

    #[test]
    fn opening_does_not_overwrite_an_active_overlay() {
        let mut active = Some(Overlay::Help(HelpState { scroll: 4 }));

        assert!(!open_overlay(
            &mut active,
            Overlay::SyncLog(SyncLogState { scroll: 8 })
        ));
        assert!(matches!(
            active,
            Some(Overlay::Help(HelpState { scroll: 4 }))
        ));
    }

    #[test]
    fn replacing_returns_the_displaced_overlay() {
        let mut active = Some(Overlay::Help(HelpState { scroll: 4 }));

        let previous = replace_overlay(&mut active, Overlay::SyncLog(SyncLogState { scroll: 8 }));

        assert!(matches!(
            previous,
            Some(Overlay::Help(HelpState { scroll: 4 }))
        ));
        assert!(matches!(
            active,
            Some(Overlay::SyncLog(SyncLogState { scroll: 8 }))
        ));
    }

    #[test]
    fn closing_returns_the_active_overlay_and_leaves_none() {
        let mut active = Some(Overlay::Help(HelpState { scroll: 4 }));

        let closed = close_overlay(&mut active);

        assert!(matches!(
            closed,
            Some(Overlay::Help(HelpState { scroll: 4 }))
        ));
        assert!(active.is_none());
```

In `src/tui/mod.rs`, replace:

```rust

use self::overlay::Overlay;
```

with:

```rust

use avandar_tui_kit::widgets::layout::ModalHost;

use self::overlay::Overlay;
```

In `src/tui/mod.rs`, replace:

```rust
    overlay: Option<Overlay>,
```

with:

```rust
    overlay: ModalHost<Overlay>,
```

In `src/tui/app_state/construct.rs`, replace:

```rust

use chrono::NaiveDate;
```

with:

```rust

use avandar_tui_kit::widgets::layout::ModalHost;
use chrono::NaiveDate;
```

In `src/tui/app_state/construct.rs`, replace:

```rust
            overlay: None,
```

with:

```rust
            overlay: ModalHost::new(),
```

- [ ] **Step 4: Open, replace and close through it**

`open_overlay(&mut x, y)` becomes `x.open(y).is_ok()`, `replace_overlay` becomes
`replace`, `close_overlay` becomes `close`, and a look at the `Option` becomes
`modal()` or `modal_mut()`.

In `src/tui/app_actions/capture_note.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_actions/capture_note.rs`, replace:

```rust
        open_overlay(
            &mut self.overlay,
            Overlay::CaptureNote(CaptureNoteState::new(crate::capture_note::now_timestamp())),
        );
```

with:

```rust
        let _ = self
            .overlay
            .open(Overlay::CaptureNote(CaptureNoteState::new(
                crate::capture_note::now_timestamp(),
            )));
```

In `src/tui/app_actions/capture_note.rs`, replace:

```rust
        let Some(Overlay::CaptureNote(state)) = self.overlay.as_ref() else {
```

with:

```rust
        let Some(Overlay::CaptureNote(state)) = self.overlay.modal() else {
```

In `src/tui/app_actions/capture_note.rs`, replace:

```rust
                close_overlay(&mut self.overlay);
```

with:

```rust
                self.overlay.close();
```

In `src/tui/app_actions/capture_note.rs`, replace:

```rust
                if let Some(Overlay::CaptureNote(state)) = self.overlay.as_mut() {
```

with:

```rust
                if let Some(Overlay::CaptureNote(state)) = self.overlay.modal_mut() {
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
        }
        close_overlay(&mut self.overlay);
```

with:

```rust
        }
        self.overlay.close();
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
                open_overlay(
                    &mut self.overlay,
                    Overlay::TaskConfirmation(ConfirmState::generate_agenda()),
                );
```

with:

```rust
                let _ = self
                    .overlay
                    .open(Overlay::TaskConfirmation(ConfirmState::generate_agenda()));
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
                open_overlay(
                    &mut self.overlay,
                    Overlay::LinkPicker(LinkPickerState::new(task_id, links)),
                );
```

with:

```rust
                let _ = self
                    .overlay
                    .open(Overlay::LinkPicker(LinkPickerState::new(task_id, links)));
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
            .as_ref()
```

with:

```rust
            .modal()
```

In `src/tui/app_actions/commands.rs`, replace:

```rust
        self.status.set_flash(flash);
        close_overlay(&mut self.overlay);
```

with:

```rust
        self.status.set_flash(flash);
        self.overlay.close();
```

In `src/tui/app_actions/entry_commands.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_actions/entry_commands.rs`, replace:

```rust
                open_overlay(
                    &mut self.overlay,
                    Overlay::SearchConfirmation(crate::confirm::Confirm::pdf(path.to_path_buf())),
                );
```

with:

```rust
                let _ =
                    self.overlay
                        .open(Overlay::SearchConfirmation(crate::confirm::Confirm::pdf(
                            path.to_path_buf(),
                        )));
```

In `src/tui/app_actions/entry_commands.rs`, replace:

```rust
                open_overlay(
                    &mut self.overlay,
                    Overlay::SearchConfirmation(crate::confirm::Confirm::delete(
                        path.to_path_buf(),
                    )),
                );
```

with:

```rust
                let _ = self.overlay.open(Overlay::SearchConfirmation(
                    crate::confirm::Confirm::delete(path.to_path_buf()),
                ));
```

In `src/tui/app_actions/global.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_actions/global.rs`, replace:

```rust
                open_overlay(
                    &mut self.overlay,
                    Overlay::SyncLog(SyncLogState { scroll: u16::MAX }),
                );
```

with:

```rust
                let _ = self
                    .overlay
                    .open(Overlay::SyncLog(SyncLogState { scroll: u16::MAX }));
```

In `src/tui/app_actions/global.rs`, replace:

```rust
                open_overlay(
                    &mut self.overlay,
                    Overlay::AssigneeFilter(AssigneeFilterState::new(
                        self.tasks.assignment_snapshot().users,
                        self.tasks.assignment_snapshot().filter,
                    )),
                );
```

with:

```rust
                let _ = self
                    .overlay
                    .open(Overlay::AssigneeFilter(AssigneeFilterState::new(
                        self.tasks.assignment_snapshot().users,
                        self.tasks.assignment_snapshot().filter,
                    )));
```

In `src/tui/app_actions/global.rs`, replace:

```rust
                open_overlay(&mut self.overlay, Overlay::Help(HelpState { scroll: 0 }));
```

with:

```rust
                let _ = self.overlay.open(Overlay::Help(HelpState { scroll: 0 }));
```

In `src/tui/app_actions/logs.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_actions/logs.rs`, replace:

```rust
        open_overlay(
            &mut self.overlay,
            Overlay::LogPath(LogPathModalState::new(files, copy_status)),
        );
```

with:

```rust
        let _ = self
            .overlay
            .open(Overlay::LogPath(LogPathModalState::new(files, copy_status)));
```

In `src/tui/app_actions/logs.rs`, replace:

```rust
        open_overlay(
            &mut self.overlay,
            Overlay::LogSearch(LogSearchState::new(entries)),
        );
```

with:

```rust
        let _ = self
            .overlay
            .open(Overlay::LogSearch(LogSearchState::new(entries)));
```

In `src/tui/app_actions/targets.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_actions/targets.rs`, replace:

```rust
        open_overlay(&mut self.overlay, Overlay::TaskTargetPicker(picker));
```

with:

```rust
        let _ = self.overlay.open(Overlay::TaskTargetPicker(picker));
```

In `src/tui/app_actions/targets.rs`, replace:

```rust
        open_overlay(
            &mut self.overlay,
            Overlay::EntryTargetPicker(EntryTargetPicker::new(
                command,
                crate::picker::App::new(&entries, ""),
            )),
        );
```

with:

```rust
        let _ = self
            .overlay
            .open(Overlay::EntryTargetPicker(EntryTargetPicker::new(
                command,
                crate::picker::App::new(&entries, ""),
            )));
```

In `src/tui/app_actions/task_commands.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_actions/task_commands.rs`, replace:

```rust
                open_overlay(&mut self.overlay, Overlay::TaskConfirmation(confirmation));
            }
            TaskCommand::MessageBrainAbout => {
                open_overlay(
                    &mut self.overlay,
                    Overlay::BrainInput(BrainInputState::about(
                        target.id.clone(),
                        target.label.clone(),
                    )),
                );
```

with:

```rust
                let _ = self.overlay.open(Overlay::TaskConfirmation(confirmation));
            }
            TaskCommand::MessageBrainAbout => {
                let _ = self
                    .overlay
                    .open(Overlay::BrainInput(BrainInputState::about(
                        target.id.clone(),
                        target.label.clone(),
                    )));
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
            open_overlay(
                &mut self.overlay,
                Overlay::TaskConfirmation(ConfirmState::run_triage(
                    nudge.task_id,
                    nudge.task_label,
                )),
            );
```

with:

```rust
            let _ = self
                .overlay
                .open(Overlay::TaskConfirmation(ConfirmState::run_triage(
                    nudge.task_id,
                    nudge.task_label,
                )));
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
        let occupancy = match self.overlay.as_ref() {
```

with:

```rust
        let occupancy = match self.overlay.modal() {
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
                    open_overlay(
                        &mut self.overlay,
                        Overlay::TaskConfirmation(ConfirmState::run_triage(
                            nudge.task_id,
                            nudge.task_label,
                        )),
                    );
```

with:

```rust
                    let _ = self
                        .overlay
                        .open(Overlay::TaskConfirmation(ConfirmState::run_triage(
                            nudge.task_id,
                            nudge.task_label,
                        )));
```

In `src/tui/app_actions/triage.rs`, replace:

```rust
                close_overlay(&mut self.overlay);
```

with:

```rust
                self.overlay.close();
```

In `src/tui/app_manual_session/attach.rs`, replace:

```rust
        if select_on_ready {
            let unsuperseded = deferred.is_none_or(|saved| {
                saved.nav_revision == self.shell.navigation_revision() && self.overlay.is_none()
            });
            if unsuperseded && let Some(handle) = self.brain.admissions().handle_for_tab(BrainTab::Main) {
```

with:

```rust
        if select_on_ready {
            let unsuperseded = deferred.is_none_or(|saved| {
                saved.nav_revision == self.shell.navigation_revision() && !self.overlay.is_open()
            });
            if unsuperseded && let Some(handle) = self.brain.admissions().handle_for_tab(BrainTab::Main) {
```

In `src/tui/app_manual_session/attach.rs`, replace:

```rust
        if select_on_ready {
            let unsuperseded = deferred.is_none_or(|saved| {
                saved.nav_revision == self.shell.navigation_revision() && self.overlay.is_none()
            });
            if unsuperseded && let Some(handle) = self.brain.admissions().handle_for_tab(tab) {
```

with:

```rust
        if select_on_ready {
            let unsuperseded = deferred.is_none_or(|saved| {
                saved.nav_revision == self.shell.navigation_revision() && !self.overlay.is_open()
            });
            if unsuperseded && let Some(handle) = self.brain.admissions().handle_for_tab(tab) {
```

In `src/tui/app_manual_session/attach.rs`, replace:

```rust
            saved.nav_revision == self.shell.navigation_revision() && self.overlay.is_none()
```

with:

```rust
            saved.nav_revision == self.shell.navigation_revision() && !self.overlay.is_open()
```

In `src/tui/draw/mod.rs`, replace:

```rust
        error::draw_error_in_band(f, theme, message, app.overlay.is_none(), band);
```

with:

```rust
        error::draw_error_in_band(f, theme, message, !app.overlay.is_open(), band);
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let sync_log = matches!(app.overlay, Some(Overlay::SyncLog(_))).then(|| {
```

with:

```rust
    let sync_log = matches!(app.overlay.modal(), Some(Overlay::SyncLog(_))).then(|| {
```

In `src/tui/draw/mod.rs`, replace:

```rust
    match app.overlay.as_mut() {
```

with:

```rust
    match app.overlay.modal_mut() {
```

In `src/tui/event_loop/modal_route.rs`, replace:

```rust
    match modal_input_target(app.overlay.as_ref()) {
```

with:

```rust
    match modal_input_target(app.overlay.modal()) {
```

In `src/tui/event_loop/paste.rs`, replace:

```rust
    match modal_input_target(app.overlay.as_ref()) {
```

with:

```rust
    match modal_input_target(app.overlay.modal()) {
```

In `src/tui/event_loop/run.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/event_loop/run.rs`, replace:

```rust
    let had_overlay = app.overlay.is_some();
    let requested_quit = dispatch_key(app, &k);
    if !had_overlay && app.overlay.is_some() {
```

with:

```rust
    let had_overlay = app.overlay.is_open();
    let requested_quit = dispatch_key(app, &k);
    if !had_overlay && app.overlay.is_open() {
```

In `src/tui/event_loop/run.rs`, replace:

```rust
        && app.overlay.is_none()
```

with:

```rust
        && !app.overlay.is_open()
```

In `src/tui/event_loop/run.rs`, replace:

```rust
        open_overlay(
            &mut app.overlay,
            Overlay::CommandPalette(CommandPaletteState::new(&context)),
        );
```

with:

```rust
        let _ = app
            .overlay
            .open(Overlay::CommandPalette(CommandPaletteState::new(&context)));
```

In `src/tui/handlers/capture_note.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/handlers/capture_note.rs`, replace:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.as_mut() else {
```

with:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal_mut() else {
```

In `src/tui/handlers/capture_note.rs`, replace:

```rust
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            close_overlay(&mut app.overlay);
```

with:

```rust
            app.overlay.close();
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            app.overlay.close();
```

In `src/tui/handlers/input.rs`, replace:

```rust
    if app.overlay.is_some() {
```

with:

```rust
    if app.overlay.is_open() {
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
        let Some(Overlay::LogPath(state)) = app.overlay.as_mut() else {
```

with:

```rust
        let Some(Overlay::LogPath(state)) = app.overlay.modal_mut() else {
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
            KeyCode::Esc => {
                close_overlay(&mut app.overlay);
```

with:

```rust
            KeyCode::Esc => {
                app.overlay.close();
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
            KeyCode::Char('c' | 'C') if ctrl => {
                close_overlay(&mut app.overlay);
```

with:

```rust
            KeyCode::Char('c' | 'C') if ctrl => {
                app.overlay.close();
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
            KeyCode::Char('q') if plain => {
                close_overlay(&mut app.overlay);
```

with:

```rust
            KeyCode::Char('q') if plain => {
                app.overlay.close();
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
            let status = LogCopyStatus::for_path(&path);
            if let Some(Overlay::LogPath(state)) = app.overlay.as_mut() {
```

with:

```rust
            let status = LogCopyStatus::for_path(&path);
            if let Some(Overlay::LogPath(state)) = app.overlay.modal_mut() {
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
            };
            if let Some(Overlay::LogPath(state)) = app.overlay.as_mut() {
```

with:

```rust
            };
            if let Some(Overlay::LogPath(state)) = app.overlay.modal_mut() {
```

In `src/tui/handlers/log_path.rs`, replace:

```rust
            close_overlay(&mut app.overlay);
```

with:

```rust
            app.overlay.close();
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
        let Some(Overlay::LogSearch(state)) = app.overlay.as_mut() else {
```

with:

```rust
        let Some(Overlay::LogSearch(state)) = app.overlay.modal_mut() else {
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
            KeyCode::Esc => {
                close_overlay(&mut app.overlay);
```

with:

```rust
            KeyCode::Esc => {
                app.overlay.close();
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
            KeyCode::Char('c' | 'C') if ctrl => {
                close_overlay(&mut app.overlay);
```

with:

```rust
            KeyCode::Char('c' | 'C') if ctrl => {
                app.overlay.close();
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
            let feedback = LogCopyStatus::for_path(&path).line();
            if let Some(Overlay::LogSearch(state)) = app.overlay.as_mut() {
```

with:

```rust
            let feedback = LogCopyStatus::for_path(&path).line();
            if let Some(Overlay::LogSearch(state)) = app.overlay.modal_mut() {
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
            };
            if let Some(Overlay::LogSearch(state)) = app.overlay.as_mut() {
```

with:

```rust
            };
            if let Some(Overlay::LogSearch(state)) = app.overlay.modal_mut() {
```

In `src/tui/handlers/log_search.rs`, replace:

```rust
            close_overlay(&mut app.overlay);
```

with:

```rust
            app.overlay.close();
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay, open_overlay, replace_overlay};
use crate::tui::palette::{EntryPickerStep, PaletteStep};

impl App {
    pub(crate) fn open_session_rename_picker(&mut self) {
        open_overlay(
            &mut self.overlay,
            Overlay::SessionRenamePicker(SessionRenamePickerState::new(
                self.brain.rename_session_rows(),
            )),
        );
```

with:

```rust
use crate::tui::overlay::Overlay;
use crate::tui::palette::{EntryPickerStep, PaletteStep};

impl App {
    pub(crate) fn open_session_rename_picker(&mut self) {
        let _ = self
            .overlay
            .open(Overlay::SessionRenamePicker(SessionRenamePickerState::new(
                self.brain.rename_session_rows(),
            )));
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
        open_overlay(
            &mut self.overlay,
            Overlay::SessionClosePicker(SessionClosePickerState::new(rows, active)),
        );
    }
}

pub(crate) fn handle_session_close_picker_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let Some(Overlay::SessionClosePicker(state)) = app.overlay.as_mut() else {
        return;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => {
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            close_overlay(&mut app.overlay);
        }
        KeyCode::Up => state.move_up(),
        KeyCode::Down => state.move_down(),
        KeyCode::Char('k' | 'K') if ctrl => state.move_up(),
        KeyCode::Char('j' | 'J') if ctrl => state.move_down(),
        KeyCode::Enter => {
            let selected = state.rows().get(state.selected()).cloned();
            if let Some(row) = selected {
                close_overlay(&mut app.overlay);
                app.close_session_target(row.target);
            }
        }
        _ => {}
    }
}

pub(crate) fn handle_session_rename_picker_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let Some(Overlay::SessionRenamePicker(state)) = app.overlay.as_mut() else {
        return;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => {
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            close_overlay(&mut app.overlay);
```

with:

```rust
        let _ = self
            .overlay
            .open(Overlay::SessionClosePicker(SessionClosePickerState::new(
                rows, active,
            )));
    }
}

pub(crate) fn handle_session_close_picker_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let Some(Overlay::SessionClosePicker(state)) = app.overlay.modal_mut() else {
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
        KeyCode::Up => state.move_up(),
        KeyCode::Down => state.move_down(),
        KeyCode::Char('k' | 'K') if ctrl => state.move_up(),
        KeyCode::Char('j' | 'J') if ctrl => state.move_down(),
        KeyCode::Enter => {
            let selected = state.rows().get(state.selected()).cloned();
            if let Some(row) = selected {
                app.overlay.close();
                app.close_session_target(row.target);
            }
        }
        _ => {}
    }
}

pub(crate) fn handle_session_rename_picker_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let Some(Overlay::SessionRenamePicker(state)) = app.overlay.modal_mut() else {
        return;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            app.overlay.close();
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
                replace_overlay(
                    &mut app.overlay,
                    Overlay::ManualSessionRename(ManualSessionRenameState::rename(id, &row.title)),
                );
            }
        }
        _ => {}
    }
}

pub(crate) fn handle_manual_session_rename_key(app: &mut App, key: &crossterm::event::KeyEvent) {
    let Some(Overlay::ManualSessionRename(state)) = app.overlay.as_mut() else {
        return;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Esc => {
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            close_overlay(&mut app.overlay);
```

with:

```rust
                app.overlay.replace(Overlay::ManualSessionRename(
                    ManualSessionRenameState::rename(id, &row.title),
                ));
            }
        }
        _ => {}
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
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
                        close_overlay(&mut app.overlay);
                    }
                    Err(error) => {
                        if let Some(Overlay::ManualSessionRename(state)) = app.overlay.as_mut() {
```

with:

```rust
                        app.overlay.close();
                    }
                    Err(error) => {
                        if let Some(Overlay::ManualSessionRename(state)) = app.overlay.modal_mut() {
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    let Some(Overlay::CommandPalette(palette)) = app.overlay.as_mut() else {
        return;
    };
    match palette.handle_key(*k) {
        PaletteStep::Continue => {}
        PaletteStep::Cancel => {
            close_overlay(&mut app.overlay);
        }
        PaletteStep::Confirm(command) => app.execute_command(command),
    }
}

/// The "which task?" picker a task command raises when nothing was
/// highlighted. Confirming runs the command it was opened for.
pub(crate) fn handle_task_target_picker_key(app: &mut App, k: &crossterm::event::KeyEvent) {
    let Some(Overlay::TaskTargetPicker(picker)) = app.overlay.as_mut() else {
        return;
    };
    let command = picker.command();
    match picker.handle_key(*k) {
        PaletteStep::Continue => {}
        PaletteStep::Cancel => {
            close_overlay(&mut app.overlay);
        }
        PaletteStep::Confirm(choice) => {
            close_overlay(&mut app.overlay);
            app.run_task_command(command, &choice);
        }
    }
}

/// The "which file or directory?" picker an entry command raises when nothing
/// was highlighted.
pub(crate) fn handle_entry_target_picker_key(app: &mut App, k: &crossterm::event::KeyEvent) {
    let Some(Overlay::EntryTargetPicker(picker)) = app.overlay.as_mut() else {
        return;
    };
    let command = picker.command();
    match picker.handle_key(*k) {
        EntryPickerStep::Continue => {}
        EntryPickerStep::Cancel => {
            close_overlay(&mut app.overlay);
        }
        EntryPickerStep::Confirm(path) => {
            close_overlay(&mut app.overlay);
```

with:

```rust
    let Some(Overlay::CommandPalette(palette)) = app.overlay.modal_mut() else {
        return;
    };
    match palette.handle_key(*k) {
        PaletteStep::Continue => {}
        PaletteStep::Cancel => {
            app.overlay.close();
        }
        PaletteStep::Confirm(command) => app.execute_command(command),
    }
}

/// The "which task?" picker a task command raises when nothing was
/// highlighted. Confirming runs the command it was opened for.
pub(crate) fn handle_task_target_picker_key(app: &mut App, k: &crossterm::event::KeyEvent) {
    let Some(Overlay::TaskTargetPicker(picker)) = app.overlay.modal_mut() else {
        return;
    };
    let command = picker.command();
    match picker.handle_key(*k) {
        PaletteStep::Continue => {}
        PaletteStep::Cancel => {
            app.overlay.close();
        }
        PaletteStep::Confirm(choice) => {
            app.overlay.close();
            app.run_task_command(command, &choice);
        }
    }
}

/// The "which file or directory?" picker an entry command raises when nothing
/// was highlighted.
pub(crate) fn handle_entry_target_picker_key(app: &mut App, k: &crossterm::event::KeyEvent) {
    let Some(Overlay::EntryTargetPicker(picker)) = app.overlay.modal_mut() else {
        return;
    };
    let command = picker.command();
    match picker.handle_key(*k) {
        EntryPickerStep::Continue => {}
        EntryPickerStep::Cancel => {
            app.overlay.close();
        }
        EntryPickerStep::Confirm(path) => {
            app.overlay.close();
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
            close_overlay(&mut app.overlay);
        }
        ConfirmChoice::Skip => run_confirm_skip(app),
    }
}

pub(crate) fn handle_confirm_key(app: &mut App, k: &crossterm::event::KeyEvent, ctrl: bool) {
    if !matches!(app.overlay, Some(Overlay::TaskConfirmation(_))) {
        return;
    }
    match k.code {
        // Cancel paths: Esc / Ctrl-C / N / explicit No-then-Enter (the
        // "Enter with No focused" case is handled below).
        KeyCode::Esc | KeyCode::Char('n' | 'N') => {
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c') if ctrl => {
            close_overlay(&mut app.overlay);
        }
        // Y immediately confirms regardless of which button is focused.
        KeyCode::Char('y' | 'Y') => run_confirm_yes(app),
        // S immediately skips, but only on modals that offer a Skip button
        // (the daily-triage nudge). Ignored elsewhere.
        KeyCode::Char('s' | 'S') if matches!(app.overlay.as_ref(), Some(Overlay::TaskConfirmation(confirm)) if confirm.has_skip()) =>
        {
            run_confirm_skip(app);
        }
        // Enter resolves with the currently-focused button.
        KeyCode::Enter => {
            if let Some(choice) = app.overlay.as_ref().and_then(Overlay::confirm_focus) {
                run_confirm_choice(app, choice);
            }
        }
        // Button focus movement. Left group steps toward Yes; right group
        // steps toward No / Skip. Clamped at the ends.
        KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => {
            if let Some(Overlay::TaskConfirmation(confirm)) = app.overlay.as_mut() {
                confirm.focus_prev();
            }
        }
        KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
            if let Some(Overlay::TaskConfirmation(confirm)) = app.overlay.as_mut() {
```

with:

```rust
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
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    let Some(Overlay::LinkPicker(picker)) = app.overlay.as_mut() else {
        return;
    };
    match k.code {
        KeyCode::Esc => {
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c') if ctrl => {
            close_overlay(&mut app.overlay);
```

with:

```rust
    let Some(Overlay::LinkPicker(picker)) = app.overlay.modal_mut() else {
        return;
    };
    match k.code {
        KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c') if ctrl => {
            app.overlay.close();
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    let Some(Overlay::AssigneeFilter(picker)) = app.overlay.as_mut() else {
        return;
    };
    let apply = match k.code {
        KeyCode::Esc => {
            close_overlay(&mut app.overlay);
            return;
        }
        KeyCode::Char('c') if ctrl => {
            close_overlay(&mut app.overlay);
```

with:

```rust
    let Some(Overlay::AssigneeFilter(picker)) = app.overlay.modal_mut() else {
        return;
    };
    let apply = match k.code {
        KeyCode::Esc => {
            app.overlay.close();
            return;
        }
        KeyCode::Char('c') if ctrl => {
            app.overlay.close();
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
        close_overlay(&mut app.overlay);
        app.tasks.set_assignment_filter(selected);
    }
}

pub(crate) fn handle_brain_input_key(app: &mut App, k: &crossterm::event::KeyEvent, ctrl: bool) {
    if !matches!(app.overlay, Some(Overlay::BrainInput(_))) {
        return;
    }
    let alt = k.modifiers.contains(KeyModifiers::ALT);
    match k.code {
        KeyCode::Esc => {
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c') if ctrl => {
            close_overlay(&mut app.overlay);
        }
        // Alt+Enter inserts a newline instead of sending, so the user can
        // compose a multiline message. See `enter_inserts_newline` for why
        // Alt+Enter rather than Shift+Enter.
        KeyCode::Enter if enter_inserts_newline(alt) => {
            if let Some(Overlay::BrainInput(state)) = app.overlay.as_mut() {
                state.buffer.push('\n');
            }
        }
        KeyCode::Enter => {
            // Take ownership so `finalize` can move the buffer + context.
            let Some(Overlay::BrainInput(state)) = close_overlay(&mut app.overlay) else {
```

with:

```rust
        app.overlay.close();
        app.tasks.set_assignment_filter(selected);
    }
}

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
            let Some(Overlay::BrainInput(state)) = app.overlay.close() else {
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
            if let Some(Overlay::BrainInput(state)) = app.overlay.as_mut() {
                state.buffer.clear();
            }
        }
        KeyCode::Backspace => {
            if let Some(Overlay::BrainInput(state)) = app.overlay.as_mut() {
                state.buffer.pop();
            }
        }
        KeyCode::Char(c) if !ctrl => {
            if let Some(Overlay::BrainInput(state)) = app.overlay.as_mut() {
```

with:

```rust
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
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    let Some(Overlay::Help(help)) = app.overlay.as_mut() else {
        return;
    };
    match k.code {
        KeyCode::Char('q' | 'Q' | '?') | KeyCode::Esc => {
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c') if ctrl => {
            close_overlay(&mut app.overlay);
```

with:

```rust
    let Some(Overlay::Help(help)) = app.overlay.modal_mut() else {
        return;
    };
    match k.code {
        KeyCode::Char('q' | 'Q' | '?') | KeyCode::Esc => {
            app.overlay.close();
        }
        KeyCode::Char('c') if ctrl => {
            app.overlay.close();
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    let Some(Overlay::SyncLog(log)) = app.overlay.as_mut() else {
        return;
    };
    match k.code {
        KeyCode::Char('q' | 'Q') | KeyCode::Esc => {
            close_overlay(&mut app.overlay);
```

with:

```rust
    let Some(Overlay::SyncLog(log)) = app.overlay.modal_mut() else {
        return;
    };
    match k.code {
        KeyCode::Char('q' | 'Q') | KeyCode::Esc => {
            app.overlay.close();
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
    match close_overlay(&mut app.overlay) {
        Some(Overlay::TaskConfirmation(confirm)) => Some(confirm),
        other => {
            app.overlay = other;
            None
        }
```

with:

```rust
    match app.overlay.close() {
        Some(Overlay::TaskConfirmation(confirm)) => Some(confirm),
        Some(other) => {
            app.overlay.replace(other);
            None
        }
        None => None,
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/handlers/tasks_view.rs`, replace:

```rust
                open_overlay(
                    &mut app.overlay,
                    Overlay::CommandPalette(CommandPaletteState::new_task_actions(&context)),
                );
```

with:

```rust
                let _ = app.overlay.open(Overlay::CommandPalette(
                    CommandPaletteState::new_task_actions(&context),
                ));
```

In `src/tui/search_view.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/search_view.rs`, replace:

```rust
            open_overlay(
                &mut app.overlay,
                Overlay::CommandPalette(CommandPaletteState::new(&context)),
            );
```

with:

```rust
            let _ = app
                .overlay
                .open(Overlay::CommandPalette(CommandPaletteState::new(&context)));
```

In `src/tui/search_view.rs`, replace:

```rust
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.as_mut() else {
```

with:

```rust
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.modal_mut() else {
```

In `src/tui/search_view.rs`, replace:

```rust
            close_overlay(&mut app.overlay);
        }
        confirm::Step::Accept => {
            if let Some(Overlay::SearchConfirmation(confirm)) = close_overlay(&mut app.overlay) {
```

with:

```rust
            app.overlay.close();
        }
        confirm::Step::Accept => {
            if let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.close() {
```

In `src/tui/share/mod.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/share/mod.rs`, replace:

```rust
                open_overlay(
                    &mut self.overlay,
                    Overlay::Share(ShareState::new(path.map(Path::to_path_buf), cwd)),
                );
```

with:

```rust
                let _ = self.overlay.open(Overlay::Share(ShareState::new(
                    path.map(Path::to_path_buf),
                    cwd,
                )));
```

In `src/tui/share/mod.rs`, replace:

```rust
    pub(crate) fn submit_share(&mut self) {
        let Some(Overlay::Share(state)) = &mut self.overlay else {
```

with:

```rust
    pub(crate) fn submit_share(&mut self) {
        let Some(Overlay::Share(state)) = self.overlay.modal_mut() else {
```

In `src/tui/share/mod.rs`, replace:

```rust
    pub(crate) fn tick_share(&mut self) {
        let Some(Overlay::Share(state)) = &mut self.overlay else {
```

with:

```rust
    pub(crate) fn tick_share(&mut self) {
        let Some(Overlay::Share(state)) = self.overlay.modal_mut() else {
```

In `src/tui/share/mod.rs`, replace:

```rust
    let Some(Overlay::Share(state)) = &mut app.overlay else {
```

with:

```rust
    let Some(Overlay::Share(state)) = app.overlay.modal_mut() else {
```

In `src/tui/share/mod.rs`, replace:

```rust
            close_overlay(&mut app.overlay);
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            close_overlay(&mut app.overlay);
```

with:

```rust
            app.overlay.close();
        }
        KeyCode::Char('c' | 'C') if ctrl => {
            app.overlay.close();
```

In `src/tui/sync_conflicts/mod.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/sync_conflicts/mod.rs`, replace:

```rust
    let Some(Overlay::SyncConflicts(review)) = app.overlay.as_mut() else {
```

with:

```rust
    let Some(Overlay::SyncConflicts(review)) = app.overlay.modal_mut() else {
```

In `src/tui/sync_conflicts/mod.rs`, replace:

```rust
            close_overlay(&mut app.overlay);
```

with:

```rust
            app.overlay.close();
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay, open_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
                open_overlay(
                    &mut self.overlay,
                    Overlay::SyncConflicts(ConflictReview::new(name, list)),
                );
```

with:

```rust
                let _ = self
                    .overlay
                    .open(Overlay::SyncConflicts(ConflictReview::new(name, list)));
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
        if let Some(Overlay::SyncConflicts(review)) = self.overlay.as_mut() {
```

with:

```rust
        if let Some(Overlay::SyncConflicts(review)) = self.overlay.modal_mut() {
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
        let Some(Overlay::SyncConflicts(review)) = self.overlay.as_ref() else {
```

with:

```rust
        let Some(Overlay::SyncConflicts(review)) = self.overlay.modal() else {
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
        let Some(Overlay::SyncConflicts(review)) = self.overlay.as_mut() else {
```

with:

```rust
        let Some(Overlay::SyncConflicts(review)) = self.overlay.modal_mut() else {
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
            close_overlay(&mut self.overlay);
```

with:

```rust
            self.overlay.close();
```

In `src/tui/task_removal/input.rs`, replace:

```rust
    overlay::{Overlay, close_overlay},
```

with:

```rust
    overlay::Overlay,
```

In `src/tui/task_removal/input.rs`, replace:

```rust
        close_overlay(&mut app.overlay);
        return;
    }
    let Some(Overlay::TaskRemoval(state)) = &app.overlay else {
```

with:

```rust
        app.overlay.close();
        return;
    }
    let Some(Overlay::TaskRemoval(state)) = app.overlay.modal() else {
```

In `src/tui/task_removal/input.rs`, replace:

```rust
    app.overlay = Some(Overlay::TaskRemoval(state));
```

with:

```rust
    app.overlay.replace(Overlay::TaskRemoval(state));
```

In `src/tui/task_removal/input.rs`, replace:

```rust
            close_overlay(&mut app.overlay);
```

with:

```rust
            app.overlay.close();
```

In `src/tui/task_removal/input.rs`, replace:

```rust
            app.overlay = Some(Overlay::TaskRemoval(state));
```

with:

```rust
            app.overlay.replace(Overlay::TaskRemoval(state));
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
use crate::tui::{
    App,
    modal_state::FlashKind,
    overlay::{Overlay, close_overlay, replace_overlay},
};
```

with:

```rust
use crate::tui::{App, modal_state::FlashKind, overlay::Overlay};
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
        let Some(Overlay::TaskRemoval(state)) = &self.overlay else {
```

with:

```rust
        let Some(Overlay::TaskRemoval(state)) = self.overlay.modal() else {
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
            replace_overlay(&mut self.overlay, Overlay::TaskRemoval(state.clone()));
```

with:

```rust
            self.overlay.replace(Overlay::TaskRemoval(state.clone()));
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
            close_overlay(&mut self.overlay);
        } else {
            replace_overlay(&mut self.overlay, Overlay::TaskRemoval(state));
```

with:

```rust
            self.overlay.close();
        } else {
            self.overlay.replace(Overlay::TaskRemoval(state));
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
            let visible = matches!(&self.overlay, Some(Overlay::TaskRemoval(modal)) if modal.generation == generation);
```

with:

```rust
            let visible = matches!(self.overlay.modal(), Some(Overlay::TaskRemoval(modal)) if modal.generation == generation);
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                    close_overlay(&mut self.overlay);
                } else {
                    replace_overlay(&mut self.overlay, Overlay::TaskRemoval(state));
```

with:

```rust
                    self.overlay.close();
                } else {
                    self.overlay.replace(Overlay::TaskRemoval(state));
```

- [ ] **Step 5: Follow in the tests**

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.as_mut() else {
```

with:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal_mut() else {
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust

    let Some(Overlay::CaptureNote(state)) = app.overlay.as_ref() else {
```

with:

```rust

    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
        app.overlay.is_none(),
```

with:

```rust
        !app.overlay.is_open(),
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
    let root = app.context.workspace_root().to_path_buf();
    app.execute_command(Command::Global(GlobalAction::CreateCaptureNote));
    let Some(Overlay::CaptureNote(state)) = app.overlay.as_ref() else {
        panic!("expected the capture-note modal");
```

with:

```rust
    let root = app.context.workspace_root().to_path_buf();
    app.execute_command(Command::Global(GlobalAction::CreateCaptureNote));
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
        panic!("expected the capture-note modal");
```

In `src/tui/app_brain/tests/capture_note.rs`, replace:

```rust
    let mut app = app(&temporary);
    app.execute_command(Command::Global(GlobalAction::CreateCaptureNote));
    let Some(Overlay::CaptureNote(state)) = app.overlay.as_ref() else {
        panic!("expected the capture-note modal");
```

with:

```rust
    let mut app = app(&temporary);
    app.execute_command(Command::Global(GlobalAction::CreateCaptureNote));
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
        panic!("expected the capture-note modal");
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    let Some(Overlay::TaskConfirmation(confirm)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::TaskConfirmation(confirm)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    let Some(Overlay::TaskTargetPicker(picker)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::TaskTargetPicker(picker)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust

    assert!(app.overlay.is_none());
}
```

with:

```rust

    assert!(!app.overlay.is_open());
}
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    let Some(Overlay::EntryTargetPicker(picker)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::EntryTargetPicker(picker)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust

    assert!(app.overlay.is_none());
    assert!(matches!(
```

with:

```rust

    assert!(!app.overlay.is_open());
    assert!(matches!(
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::CommandPalette(_))));
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::CommandPalette(_))
    ));
```

In `src/tui/app_brain/tests/command_targets.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::Help(_))));
```

with:

```rust
    assert!(matches!(app.overlay.modal(), Some(Overlay::Help(_))));
```

In `src/tui/app_brain/tests/manual_session/close.rs`, replace:

```rust

    assert!(app.overlay.is_none());
    assert_eq!(app.brain.user_session_rows().len(), 1);
```

with:

```rust

    assert!(!app.overlay.is_open());
    assert_eq!(app.brain.user_session_rows().len(), 1);
```

In `src/tui/app_brain/tests/manual_session/close.rs`, replace:

```rust

    assert!(app.overlay.is_none());
    assert_eq!(app.brain.manual_session_rows().len(), 0);
```

with:

```rust

    assert!(!app.overlay.is_open());
    assert_eq!(app.brain.manual_session_rows().len(), 0);
```

In `src/tui/app_brain/tests/manual_session/failure_feedback.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::CommandPalette(_))));
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::CommandPalette(_))
    ));
```

In `src/tui/app_brain/tests/manual_session/failure_feedback.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::SessionClosePicker(_))));
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::SessionClosePicker(_))
    ));
```

In `src/tui/app_brain/tests/manual_session/failure_feedback.rs`, replace:

```rust
    choose_search_command(app, "Start new brain session");
    assert!(app.overlay.is_none());
```

with:

```rust
    choose_search_command(app, "Start new brain session");
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/manual_session/failure_feedback.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::SessionRenamePicker(_))));
    assert!(rendered(&mut app).contains("Show brain logs"));
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(app.overlay.is_none());
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::SessionRenamePicker(_))
    ));
    assert!(rendered(&mut app).contains("Show brain logs"));
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
fn open_palette(app: &mut App, view: MainView) {
    close_overlay(&mut app.overlay);
```

with:

```rust
fn open_palette(app: &mut App, view: MainView) {
    app.overlay.close();
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
    let Some(Overlay::CommandPalette(palette)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::CommandPalette(palette)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
    }
    close_overlay(&mut app.overlay);
```

with:

```rust
    }
    app.overlay.close();
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
    key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.overlay.is_none());
```

with:

```rust
    key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
        assert_eq!(app.effective_brain_tab(), Some(BrainTab::Main));
        assert!(app.overlay.is_none());
```

with:

```rust
        assert_eq!(app.effective_brain_tab(), Some(BrainTab::Main));
        assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
        choose(&mut app, "Start new brain session");
        assert!(app.overlay.is_none());
```

with:

```rust
        choose(&mut app, "Start new brain session");
        assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::LogPath(_))));
    key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(app.overlay.is_none());
```

with:

```rust
    assert!(matches!(app.overlay.modal(), Some(Overlay::LogPath(_))));
    key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::LogSearch(_))));
```

with:

```rust
    assert!(matches!(app.overlay.modal(), Some(Overlay::LogSearch(_))));
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
    let Some(Overlay::LogSearch(state)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::LogSearch(state)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/manual_session/palette.rs`, replace:

```rust
    assert_eq!(state.query(), "cov");
    key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(app.overlay.is_none());
}
```

with:

```rust
    assert_eq!(state.query(), "cov");
    key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(!app.overlay.is_open());
}
```

In `src/tui/app_brain/tests/manual_session/rename.rs`, replace:

```rust
    assert!(app.overlay.is_some());
```

with:

```rust
    assert!(app.overlay.is_open());
```

In `src/tui/app_brain/tests/manual_session/rename.rs`, replace:

```rust
    assert!(app.overlay.is_none());
```

with:

```rust
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/manual_session/rename.rs`, replace:

```rust

    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(
        app.overlay,
        Some(crate::tui::overlay::Overlay::SessionRenamePicker(_))
    ));
```

with:

```rust

    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(
        app.overlay.modal(),
        Some(crate::tui::overlay::Overlay::SessionRenamePicker(_))
    ));
```

In `src/tui/app_brain/tests/manual_session/rename.rs`, replace:

```rust
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(
        app.overlay,
        Some(crate::tui::overlay::Overlay::SessionRenamePicker(_))
    ));
```

with:

```rust
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(
        app.overlay.modal(),
        Some(crate::tui::overlay::Overlay::SessionRenamePicker(_))
    ));
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
            matches!(app.overlay, Some(Overlay::TaskRemoval(ref state)) if matches!(state.screen, RemovalScreen::Preview(_)))
```

with:

```rust
            matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(state)) if matches!(state.screen, RemovalScreen::Preview(_)))
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
        matches!(app.overlay, Some(Overlay::TaskRemoval(ref state)) if matches!(state.screen, RemovalScreen::Running { .. }) && state.targets == ["T2"])
```

with:

```rust
        matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(state)) if matches!(state.screen, RemovalScreen::Running { .. }) && state.targets == ["T2"])
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
        app.overlay.is_none(),
```

with:

```rust
        !app.overlay.is_open(),
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    app.tick_removal();
    assert!(app.overlay.is_none());
```

with:

```rust
    app.tick_removal();
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
        matches!(app.overlay, Some(Overlay::TaskRemoval(ref state)) if state.operation_id.as_deref() == Some("saved-operation"))
```

with:

```rust
        matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(state)) if state.operation_id.as_deref() == Some("saved-operation"))
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
        matches!(app.overlay, Some(Overlay::TaskRemoval(ref state)) if matches!(state.screen, RemovalScreen::Preview(_)))
```

with:

```rust
        matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(state)) if matches!(state.screen, RemovalScreen::Preview(_)))
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::TaskTargetPicker(_))));
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::TaskTargetPicker(_))
    ));
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    assert!(app.overlay.is_some());
```

with:

```rust
    assert!(app.overlay.is_open());
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    );
    assert!(app.overlay.is_none());
```

with:

```rust
    );
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
            }));
        app.run_remove("T1");
        app.tick_removal();
        let Some(Overlay::TaskRemoval(state)) = &mut app.overlay else {
            panic!("expected deletion preview");
        };
        state.selected = selected;
```

with:

```rust
            }));
        app.run_remove("T1");
        app.tick_removal();
        let Some(Overlay::TaskRemoval(state)) = app.overlay.modal_mut() else {
            panic!("expected deletion preview");
        };
        state.selected = selected;
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
            app.overlay.is_none(),
```

with:

```rust
            !app.overlay.is_open(),
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
            }));
        app.run_remove("T1");
        app.tick_removal();
        let Some(Overlay::TaskRemoval(state)) = &mut app.overlay else {
            panic!("expected deletion preview");
        };
        match unavailable {
```

with:

```rust
            }));
        app.run_remove("T1");
        app.tick_removal();
        let Some(Overlay::TaskRemoval(state)) = app.overlay.modal_mut() else {
            panic!("expected deletion preview");
        };
        match unavailable {
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
        assert!(app.overlay.is_some(), "{unavailable}");
```

with:

```rust
        assert!(app.overlay.is_open(), "{unavailable}");
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
            assert!(matches!(app.overlay, Some(Overlay::Help(_))));
        } else {
            assert!(app.overlay.is_none());
```

with:

```rust
            assert!(matches!(app.overlay.modal(), Some(Overlay::Help(_))));
        } else {
            assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/native_task_removal_worker.rs`, replace:

```rust
            if matches!(app.overlay, Some(Overlay::TaskRemoval(ref state)) if matches!(state.screen, RemovalScreen::Preview(_)))
```

with:

```rust
            if matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(state)) if matches!(state.screen, RemovalScreen::Preview(_)))
```

In `src/tui/app_brain/tests/native_task_removal_worker.rs`, replace:

```rust
        matches!(app.overlay, Some(Overlay::TaskRemoval(ref state)) if matches!(&state.screen, RemovalScreen::Preview(plan) if plan.blockers.is_empty() && plan.options.dependents == crate::tasks::removal::model::Dependents::Rewire))
```

with:

```rust
        matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(state)) if matches!(&state.screen, RemovalScreen::Preview(plan) if plan.blockers.is_empty() && plan.options.dependents == crate::tasks::removal::model::Dependents::Rewire))
```

In `src/tui/app_brain/tests/native_task_removal_worker.rs`, replace:

```rust
        if let Some(Overlay::TaskRemoval(state)) = &app.overlay
```

with:

```rust
        if let Some(Overlay::TaskRemoval(state)) = app.overlay.modal()
```

In `src/tui/app_brain/tests/overlay_draw.rs`, replace:

```rust
    app.overlay = Some(overlay);
```

with:

```rust
    app.overlay.replace(overlay);
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    app.overlay = Some(Overlay::Help(HelpState { scroll: 0 }));
```

with:

```rust
    app.overlay.replace(Overlay::Help(HelpState { scroll: 0 }));
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    app.overlay = None;
```

with:

```rust
    app.overlay.close();
```

In `src/tui/app_brain/tests/paste.rs`, replace:

```rust
    app.execute_command(Command::Global(GlobalAction::ShowShortcuts));
    assert!(matches!(app.overlay, Some(Overlay::Help(_))));
```

with:

```rust
    app.execute_command(Command::Global(GlobalAction::ShowShortcuts));
    assert!(matches!(app.overlay.modal(), Some(Overlay::Help(_))));
```

In `src/tui/app_brain/tests/paste.rs`, replace:

```rust

    assert!(matches!(app.overlay, Some(Overlay::Help(_))));
```

with:

```rust

    assert!(matches!(app.overlay.modal(), Some(Overlay::Help(_))));
```

In `src/tui/app_brain/tests/paste.rs`, replace:

```rust
    app.overlay = Some(Overlay::BrainInput(BrainInputState::about(
        "T1".to_owned(),
        "Pay rent".to_owned(),
    )));
```

with:

```rust
    app.overlay
        .replace(Overlay::BrainInput(BrainInputState::about(
            "T1".to_owned(),
            "Pay rent".to_owned(),
        )));
```

In `src/tui/app_brain/tests/paste.rs`, replace:

```rust
    let Some(Overlay::BrainInput(state)) = app.overlay.take() else {
```

with:

```rust
    let Some(Overlay::BrainInput(state)) = app.overlay.close() else {
```

In `src/tui/app_brain/tests/paste.rs`, replace:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::CaptureNote(state)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/receiver.rs`, replace:

```rust
    let context = app.palette_context();
    app.overlay = Some(crate::tui::overlay::Overlay::CommandPalette(
        crate::tui::palette::CommandPaletteState::new(&context),
    ));
    for character in "enable receiver".chars() {
```

with:

```rust
    let context = app.palette_context();
    app.overlay
        .replace(crate::tui::overlay::Overlay::CommandPalette(
            crate::tui::palette::CommandPaletteState::new(&context),
        ));
    for character in "enable receiver".chars() {
```

In `src/tui/app_brain/tests/receiver.rs`, replace:

```rust
    let context = app.palette_context();
    app.overlay = Some(crate::tui::overlay::Overlay::CommandPalette(
        crate::tui::palette::CommandPaletteState::new(&context),
    ));
    for character in "disable receiver".chars() {
```

with:

```rust
    let context = app.palette_context();
    app.overlay
        .replace(crate::tui::overlay::Overlay::CommandPalette(
            crate::tui::palette::CommandPaletteState::new(&context),
        ));
    for character in "disable receiver".chars() {
```

In `src/tui/app_brain/tests/review_catchup_fixes.rs`, replace:

```rust
        assert!(app.overlay.is_some());
```

with:

```rust
        assert!(app.overlay.is_open());
```

In `src/tui/app_brain/tests/review_catchup_fixes.rs`, replace:

```rust
            app.overlay.is_some(),
```

with:

```rust
            app.overlay.is_open(),
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
    app.overlay = Some(Overlay::Help(crate::tui::modal_state::HelpState { scroll: 0 }));
```

with:

```rust
    app.overlay.replace(Overlay::Help(crate::tui::modal_state::HelpState { scroll: 0 }));
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
    assert!(app.overlay.is_some());
```

with:

```rust
    assert!(app.overlay.is_open());
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
    assert!(app.overlay.is_none());
```

with:

```rust
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
    let Some(Overlay::Share(state)) = &app.overlay else {
```

with:

```rust
    let Some(Overlay::Share(state)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
    assert!(app.overlay.is_none());
```

with:

```rust
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/share.rs`, replace:

```rust
    crate::tui::overlay::close_overlay(&mut app.overlay);
```

with:

```rust
    app.overlay.close();
```

In `src/tui/app_brain/tests/skill_session.rs`, replace:

```rust
    app.overlay = Some(crate::tui::overlay::Overlay::TaskConfirmation(
        crate::tui::modal_state::ConfirmState::run_triage(
            "H35".to_owned(),
            "Morning Triage".to_owned(),
        ),
    ));
```

with:

```rust
    app.overlay
        .replace(crate::tui::overlay::Overlay::TaskConfirmation(
            crate::tui::modal_state::ConfirmState::run_triage(
                "H35".to_owned(),
                "Morning Triage".to_owned(),
            ),
        ));
```

In `src/tui/app_brain/tests/skill_session.rs`, replace:

```rust
    assert!(app.overlay.is_none(), "modal should be dismissed");
```

with:

```rust
    assert!(!app.overlay.is_open(), "modal should be dismissed");
```

In `src/tui/app_brain/tests/sync_conflicts.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::SyncConflicts(_))));
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::SyncConflicts(_))
    ));
```

In `src/tui/app_brain/tests/sync_conflicts.rs`, replace:

```rust
        matches!(app.overlay, Some(Overlay::SyncConflicts(_))),
```

with:

```rust
        matches!(app.overlay.modal(), Some(Overlay::SyncConflicts(_))),
```

In `src/tui/app_brain/tests/sync_conflicts.rs`, replace:

```rust
        app.overlay.is_none(),
```

with:

```rust
        !app.overlay.is_open(),
```

In `src/tui/app_brain/tests/sync_conflicts.rs`, replace:

```rust
    let Some(Overlay::SyncConflicts(review)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::SyncConflicts(review)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/sync_conflicts.rs`, replace:

```rust
    assert!(app.overlay.is_none());
```

with:

```rust
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/sync_protect.rs`, replace:

```rust
    let Some(Overlay::EntryTargetPicker(picker)) = app.overlay.as_ref() else {
```

with:

```rust
    let Some(Overlay::EntryTargetPicker(picker)) = app.overlay.modal() else {
```

In `src/tui/app_brain/tests/task_mutation_queue.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::TaskConfirmation(_))));
```

with:

```rust
    assert!(matches!(
        app.overlay.modal(),
        Some(Overlay::TaskConfirmation(_))
    ));
```

In `src/tui/app_brain/tests/task_mutation_queue.rs`, replace:

```rust
    );
    assert!(start.elapsed() < Duration::from_millis(200));
    assert!(app.overlay.is_none());
    assert!(
```

with:

```rust
    );
    assert!(start.elapsed() < Duration::from_millis(200));
    assert!(!app.overlay.is_open());
    assert!(
```

In `src/tui/app_brain/tests/task_mutation_queue.rs`, replace:

```rust
        if matches!(&app.overlay,Some(Overlay::TaskRemoval(state)) if matches!(state.screen,crate::tui::task_removal::RemovalScreen::Preview(_)))
```

with:

```rust
        if matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(state)) if matches!(state.screen,crate::tui::task_removal::RemovalScreen::Preview(_)))
```

In `src/tui/app_brain/tests/task_mutation_queue.rs`, replace:

```rust
    key(&mut app, KeyCode::Char('d'));
    assert!(start.elapsed() < Duration::from_millis(200));
    assert!(app.overlay.is_none());
    assert!(
```

with:

```rust
    key(&mut app, KeyCode::Char('d'));
    assert!(start.elapsed() < Duration::from_millis(200));
    assert!(!app.overlay.is_open());
    assert!(
```

In `src/tui/app_brain/tests/task_mutation_queue.rs`, replace:

```rust
        app.overlay.is_some(),
```

with:

```rust
        app.overlay.is_open(),
```

In `src/tui/app_brain/tests/task_mutation_queue.rs`, replace:

```rust
    crate::tui::overlay::close_overlay(&mut app.overlay);
```

with:

```rust
    app.overlay.close();
```

In `src/tui/app_brain/tests/task_mutation_queue.rs`, replace:

```rust
    key(&mut app, KeyCode::Char('d'));
    assert!(app.overlay.is_none());
```

with:

```rust
    key(&mut app, KeyCode::Char('d'));
    assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/task_mutation_settlement.rs`, replace:

```rust
        assert!(app.overlay.is_none());
```

with:

```rust
        assert!(!app.overlay.is_open());
```

In `src/tui/app_brain/tests/task_mutation_settlement.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::Help(_))));
```

with:

```rust
    assert!(matches!(app.overlay.modal(), Some(Overlay::Help(_))));
```

In `src/tui/app_brain/tests/task_mutation_settlement.rs`, replace:

```rust
    app.overlay = None;
```

with:

```rust
    app.overlay.close();
```

In `src/tui/app_brain/tests/task_mutation_settlement.rs`, replace:

```rust
        matches!(&app.overlay, Some(Overlay::TaskRemoval(state)) if state.operation_id.as_deref() == Some("saved-operation"))
```

with:

```rust
        matches!(app.overlay.modal(), Some(Overlay::TaskRemoval(state)) if state.operation_id.as_deref() == Some("saved-operation"))
```

In `src/tui/app_brain/tests/task_mutation_snapshots.rs`, replace:

```rust
        assert!(matches!(app.overlay, Some(Overlay::TaskConfirmation(_))));
```

with:

```rust
        assert!(matches!(
            app.overlay.modal(),
            Some(Overlay::TaskConfirmation(_))
        ));
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
use crate::tui::overlay::{Overlay, close_overlay};
```

with:

```rust
use crate::tui::overlay::Overlay;
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
    app.overlay = Some(Overlay::Help(HelpState { scroll: 0 }));
```

with:

```rust
    app.overlay.replace(Overlay::Help(HelpState { scroll: 0 }));
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
    assert!(matches!(app.overlay, Some(Overlay::Help(_))));
```

with:

```rust
    assert!(matches!(app.overlay.modal(), Some(Overlay::Help(_))));
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
    close_overlay(&mut app.overlay);
    app.tick_triage_gate();

    assert!(matches!(
        app.overlay,
        Some(Overlay::TaskConfirmation(ref confirmation))
            if confirmation.kind == crate::tui::modal_state::ConfirmKind::RunTriage
    ));
```

with:

```rust
    app.overlay.close();
    app.tick_triage_gate();

    assert!(
        matches!(app.overlay.modal(), Some(Overlay::TaskConfirmation(confirmation))
                if confirmation.kind == crate::tui::modal_state::ConfirmKind::RunTriage
        )
    );
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
    app.overlay = Some(Overlay::TaskConfirmation(
```

with:

```rust
    app.overlay.replace(Overlay::TaskConfirmation(
```

In `src/tui/app_brain/tests/triage_overlay.rs`, replace:

```rust
    assert!(app.overlay.is_none(), "the stale triage nudge must close");
```

with:

```rust
    assert!(!app.overlay.is_open(), "the stale triage nudge must close");
```

- [ ] **Step 6: Watch them pass**

```sh
cargo test --profile fast-test --no-fail-fast --test tui_overlay_architecture --test tui_dependencies_architecture --test tui_state_aggregates_architecture
cargo test --profile fast-test --lib -- overlay palette capture_note native_task_removal share sync_conflicts
rg -n '(open|replace|close)_overlay' src
```

Expected: PASS, and `rg` finds nothing.

- [ ] **Step 7: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
exactly one `overlay: Option<Overlay>`. The data-bearing variants cover the
```

with:

```markdown
exactly one `overlay: ModalHost<Overlay>`. The data-bearing variants cover the
```

In `docs/architecture.md`, replace:

```markdown
unrepresentable; `overlay/mod.rs` owns the pure open, replace, route, and close
transitions. Input routing and drawing exhaustively match that same enum, so no
```

with:

```markdown
unrepresentable. The toolkit's host opens, replaces, and closes; `overlay/mod.rs`
says what a modal can be and who gets its keys. Input routing and drawing exhaustively match that same enum, so no
```

In `docs/data-model.md`, replace:

```markdown
the resulting overlay in its single `Option<Overlay>`. The entry context is what
```

with:

```markdown
the resulting overlay in its single `ModalHost<Overlay>`. The entry context is what
```

In `docs/decisions.md`, replace:

```markdown
`Option<Overlay>` whose data-bearing variants cover every existing modal.
```

with:

```markdown
`ModalHost<Overlay>` whose data-bearing variants cover every existing modal.
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src tests docs
git commit -m "refactor: keep the one modal in the toolkit's host (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: One answer for where things are

**Files:** Create `src/tui/draw/bands.rs`,
`src/tui/state/tasks/interaction/tests.rs`, `src/tui/app_brain/tests/panels.rs`.
Delete `src/tui/draw/layout.rs`, `src/tui/draw/error.rs`,
`src/tui/tests/render_routing.rs`. Change `src/tui/draw/geometry.rs`,
`src/tui/state/shell.rs`, `src/tui/app_brain_tab.rs`, 21 more files under `src/`,
one guard, 3 files in `docs/`.

- [ ] **Step 1: Write the failing tests**

A failure says that it is one, without its color. The guard learns that `split`
stands where `focus` and `panel_side` stood.

Create `src/tui/app_brain/tests/panels.rs`:

```rust
//! Where a frame puts the main view, the brain panel and the bands below them.

use avandar_tui_kit::widgets::style::Role;
use ratatui::buffer::Buffer;

use super::colors::{app, cell_of, frame};
use super::*;
use crate::tui::action::GlobalAction;

/// The rows of a frame as text.
pub(super) fn rows(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        })
        .collect()
}

#[test]
fn an_error_says_what_it_is_and_how_to_dismiss_it() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    app.status
        .set_error("the note could not be saved".to_owned());

    let rows = rows(&frame(&mut app));
    assert_eq!(rows[22].trim_end(), " error: the note could not be saved");
    assert_eq!(rows[23].trim_end(), " Esc dismiss error");
}

#[test]
fn a_long_error_wraps_and_only_its_label_has_the_color_of_an_error() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let message = "the note could not be saved because the disk is full, so it stays in the \
                   window until there is room for it";
    app.status.set_error(message.to_owned());

    let buffer = frame(&mut app);
    let error = app.shell.theme().style(Role::Error).fg.unwrap();
    assert_eq!(cell_of(&buffer, "error:").fg, error);
    assert_ne!(cell_of(&buffer, "the note could").fg, error);
    let rows = rows(&buffer);
    assert!(rows[21].starts_with(" error: the note"), "{rows:#?}");
    assert!(rows[22].trim_end().ends_with("room for it"), "{rows:#?}");
    assert_eq!(rows[23].trim_end(), " Esc dismiss error");
}

/// Esc belongs to the open window, so the band does not offer it.
#[test]
fn an_error_below_a_window_does_not_offer_its_key() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    app.status
        .set_error("the note could not be saved".to_owned());
    app.execute_global_action(GlobalAction::ShowShortcuts);

    let rows = rows(&frame(&mut app));
    assert!(rows[22].starts_with(" error: the note"), "{rows:#?}");
    assert!(!rows.concat().contains("dismiss error"), "{rows:#?}");
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod panel_screen;
```

with:

```rust
mod panel_screen;
mod panels;
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "focus",
    "panel_side",
```

with:

```rust
    "split",
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib panels
cargo test --profile fast-test --test tui_state_aggregates_architecture
```

Expected: FAIL, the 3 of `panels.rs`: the band has no `error: ` before the message.
The guard reports the fields of `ShellState`.

- [ ] **Step 3: Compute the areas once**

In `src/tui/draw/geometry.rs`, replace:

```rust
//! Pure shell geometry shared across drawing, hit-testing, resize handling,
//! and tab-visibility transitions.

use ratatui::layout::{Constraint, Direction, Layout, Rect};

use crate::state::PanelSide;

/// Computed layout regions for one shell frame.
```

with:

```rust
//! Where the parts of the shell are: one answer for drawing, for the mouse and
//! for the size an agent's screen is told.

use avandar_tui_kit::widgets::layout::{FrameAreas, SplitState, split_frame};
use ratatui::{
    layout::Rect,
    widgets::{Block, Borders},
};

/// The rows the bands below the panels want.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BandRows {
    pub(crate) error: u16,
    pub(crate) pending: u16,
    pub(crate) update: u16,
}

/// Where the parts of one frame are.
```

In `src/tui/draw/geometry.rs`, replace:

```rust
/// Compute the global status bands, full-width or 50/50 split regions, and
/// non-zero inner PTY area for the brain panel.
```

with:

```rust
/// The bands from the bottom up, an error lowest, and what they leave to the
/// main view and the brain panel. `split` is `None` while no panel is open.
```

In `src/tui/draw/geometry.rs`, replace:

```rust
    error_height: u16,
    has_pending: bool,
    has_update: bool,
    panel_visible: bool,
    panel_side: PanelSide,
    tab_count: usize,
) -> ShellGeometry {
    let (area, error_band) = if error_height > 0 {
        let clamped = error_height.min(area.height);
        let [content, banner] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(clamped)]).areas(area);
        (content, Some(banner))
    } else {
        (area, None)
    };

    let (area, pending_band) = if has_pending {
        let [content, status] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
        (content, Some(status))
    } else {
        (area, None)
    };

    let (content_area, update_band) = if has_update {
        let [content, notice] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
        (content, Some(notice))
    } else {
        (area, None)
    };

    let (main_area, brain_area) = if panel_visible {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(content_area);
        match panel_side {
            PanelSide::Right => (cols[0], Some(cols[1])),
            PanelSide::Left => (cols[1], Some(cols[0])),
        }
    } else {
        (content_area, None)
    };

    let brain_inner_term = brain_area.and_then(|rect| brain_inner_term_area(rect, tab_count));

```

with:

```rust
    rows: BandRows,
    split: Option<&SplitState>,
    tab_count: usize,
) -> ShellGeometry {
    let (area, error_band) = cut_band(area, rows.error);
    let (area, pending_band) = cut_band(area, rows.pending);
    let (content_area, update_band) = cut_band(area, rows.update);
    let panes = split.map(|split| split.areas(content_area));
    let brain_area = panes.map(|panes| panes.secondary);
```

In `src/tui/draw/geometry.rs`, replace:

```rust
        main_area,
        brain_area,
        brain_inner_term,
```

with:

```rust
        main_area: panes.map_or(content_area, |panes| panes.primary),
        brain_area,
        brain_inner_term: brain_area
            .map(|area| panel_areas(area, tab_count).body)
            .filter(|body| !body.is_empty()),
```

In `src/tui/draw/geometry.rs`, replace:

```rust
/// Compute the exact inner PTY area inside the bordered brain panel, returning
/// `None` whenever either dimension is zero so zero-size PTY resizes are
/// suppressed.
#[must_use]
pub(crate) fn brain_inner_term_area(brain_area: Rect, tab_count: usize) -> Option<Rect> {
    // Matches `Block::default().borders(Borders::LEFT | Borders::TOP)`.
    let inner_x = brain_area.x.saturating_add(1);
    let inner_y = brain_area.y.saturating_add(1);
    let inner_w = brain_area.width.saturating_sub(1);
    let inner_h = brain_area.height.saturating_sub(1);

    let has_tabs = tab_count > 1;
    let mut term_y = inner_y;
    let mut body_h = inner_h;
    if has_tabs && body_h > 0 {
        term_y = term_y.saturating_add(1);
        body_h = body_h.saturating_sub(1);
    }
    let footer_h = body_h.min(1);
    let term_h = body_h.saturating_sub(footer_h);
    if inner_w == 0 || term_h == 0 {
        return None;
    }
    Some(Rect {
        x: inner_x,
        y: term_y,
        width: inner_w,
        height: term_h,
    })
```

with:

```rust
/// `area` without its last `num_rows` rows, and those rows.
fn cut_band(area: Rect, num_rows: u16) -> (Rect, Option<Rect>) {
    let parts = split_frame(area, 0, num_rows, 0);
    (parts.body, (num_rows > 0).then_some(parts.footer))
}

/// The border of the brain panel: a line at the left and one on top.
pub(crate) fn panel_block() -> Block<'static> {
    Block::new().borders(Borders::LEFT | Borders::TOP)
}

/// Inside the panel's border: the tabs while there is more than one, the
/// agent's screen, and a row of keys.
#[must_use]
pub(crate) fn panel_areas(brain_area: Rect, tab_count: usize) -> FrameAreas {
    let inner = panel_block().inner(brain_area);
    split_frame(inner, u16::from(tab_count > 1), 1, 0)
```

Create `src/tui/draw/bands.rs`:

```rust
//! The bands below the panels: what failed, what is being saved, and a newer
//! version.

use avandar_tui_kit::widgets::{
    layout::{Banner, inset_rect, split_frame},
    style::{Role, Theme},
};
use ratatui::{
    Frame,
    layout::Rect,
    style::Modifier,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::tui::update_notice::{AvailableUpdate, format_update_strip};

/// The rows of an error and of the key that dismisses it.
#[must_use]
pub(crate) fn error_band_rows(message: &str, area: Rect) -> u16 {
    create_error_banner(message)
        .num_rows(inset_rect(area, 1, 0).width)
        .saturating_add(1)
        .min(area.height)
}

fn create_error_banner(message: &str) -> Banner {
    Banner::new(Role::Error, "error", message)
}

pub(super) fn draw_error_band(
    f: &mut Frame,
    theme: &Theme,
    message: &str,
    can_dismiss: bool,
    band: Rect,
) {
    let parts = split_frame(inset_rect(band, 1, 0), 0, 1, 0);
    f.render_widget(create_error_banner(message).to_widget(theme), parts.body);
    if can_dismiss {
        let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("Esc", key),
                Span::styled(" dismiss error", theme.style(Role::Muted)),
            ])),
            parts.footer,
        );
    }
}

pub(super) fn draw_pending_band(f: &mut Frame, theme: &Theme, pending: usize, band: Rect) {
    let plural = if pending == 1 { "" } else { "s" };
    f.render_widget(
        Paragraph::new(format!(" Saving {pending} task change{plural}…"))
            .style(theme.style(Role::Muted)),
        band,
    );
}

pub(super) fn draw_update_band(f: &mut Frame, theme: &Theme, update: &AvailableUpdate, band: Rect) {
    let role = if update.migration_pending {
        Role::Warning
    } else {
        Role::Muted
    };
    f.render_widget(
        Paragraph::new(format_update_strip(update)).style(theme.style(role)),
        band,
    );
}
```

Delete `src/tui/draw/error.rs`.

Delete `src/tui/draw/layout.rs`.

In `src/tui/draw/mod.rs`, replace:

```rust
//!   - `layout`      — wrapped-row offsets, selection band, brighten, flash,
//!     modal centering

mod brain_panel;
pub(crate) mod error;
pub(crate) mod geometry;
pub(crate) mod layout;
pub(super) mod tasks_panel;

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{Frame, layout::Rect};
```

with:

```rust
//!   - `bands`: the rows below the panels
//!   - `geometry`: where each of these is

pub(crate) mod bands;
mod brain_panel;
pub(crate) mod geometry;
pub(super) mod tasks_panel;

use ratatui::Frame;
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let error_height = app
        .status
        .error()
        .map_or(0, |message| error::error_banner_height(message, total));
    let pending = app.services.pending_task_changes();
    let geom = geometry::compute_shell_geometry(
        total,
        error_height,
        pending > 0,
        app.status.available_update().is_some(),
        app.brain.any_panel_visible(),
        app.shell.panel_side(),
        app.brain.tab_titles().len(),
    );

    if let (Some(message), Some(band)) = (app.status.error(), geom.error_band) {
        error::draw_error_in_band(f, theme, message, !app.overlay.is_open(), band);
    }
    if let Some(status) = geom.pending_band {
        f.render_widget(
            ratatui::widgets::Paragraph::new(format!(
                " Saving {pending} task change{}…",
                if pending == 1 { "" } else { "s" }
            ))
            .style(theme.style(Role::Muted)),
            status,
        );
    }
    if let (Some(update), Some(notice)) = (app.status.available_update(), geom.update_band) {
        render_update_notice_in_band(f, theme, notice, update);
```

with:

```rust
    let geom = app.shell_geometry(total);

    if let (Some(message), Some(band)) = (app.status.error(), geom.error_band) {
        bands::draw_error_band(f, theme, message, !app.overlay.is_open(), band);
    }
    if let Some(band) = geom.pending_band {
        bands::draw_pending_band(f, theme, app.services.pending_task_changes(), band);
    }
    if let (Some(update), Some(band)) = (app.status.available_update(), geom.update_band) {
        bands::draw_update_band(f, theme, update, band);
```

In `src/tui/draw/mod.rs`, delete:

```rust

fn render_update_notice_in_band(
    f: &mut Frame,
    theme: &Theme,
    notice: Rect,
    update: &crate::tui::update_notice::AvailableUpdate,
) {
    let role = if update.migration_pending {
        Role::Warning
    } else {
        Role::Muted
    };
    f.render_widget(
        ratatui::widgets::Paragraph::new(crate::tui::update_notice::format_update_strip(update))
            .style(theme.style(role)),
        notice,
    );
}
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    widgets::{Block, Borders, Paragraph},
```

with:

```rust
    widgets::Paragraph,
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
use crate::agent::AgentController;
```

with:

```rust
use crate::agent::AgentController;
use crate::tui::draw::geometry::{panel_areas, panel_block};
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    let block = Block::default()
        .borders(Borders::LEFT | Borders::TOP)
        .border_style(border)
        .title(title);
    let inner = block.inner(area);
    f.render_widget(block, area);

    // With any additional tab open, the top inner row is a tab strip; the
    // bottom row is always the help / status footer. The PTY fills what's left.
    let mut term_y = inner.y;
    let mut body_h = inner.height;
    if has_tabs && body_h > 0 {
        let tab_area = Rect {
            x: inner.x,
            y: term_y,
            width: inner.width,
            height: 1,
        };
        f.render_widget(
            Paragraph::new(vec![tab_bar_line(theme, tab_titles, active_index)]),
            tab_area,
        );
        term_y = term_y.saturating_add(1);
        body_h = body_h.saturating_sub(1);
    }
    let footer_h = body_h.min(1);
    let term_h = body_h.saturating_sub(footer_h);
    let term_area = Rect {
        x: inner.x,
        y: term_y,
        width: inner.width,
        height: term_h,
    };
    let footer_area = Rect {
        x: inner.x,
        y: term_y + term_h,
        width: inner.width,
        height: footer_h,
    };
```

with:

```rust
    f.render_widget(panel_block().border_style(border).title(title), area);

    // The PTY fills what the tabs and the row of keys leave.
    let parts = panel_areas(area, tab_titles.len());
    if has_tabs {
        f.render_widget(
            Paragraph::new(vec![tab_bar_line(theme, tab_titles, active_index)]),
            parts.header,
        );
    }
    let term_area = parts.body;
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
        && term_area.height > 0
        && term_area.width > 0
```

with:

```rust
        && !term_area.is_empty()
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    } else if starting && term_area.height > 0 && term_area.width > 0 {
```

with:

```rust
    } else if starting && !term_area.is_empty() {
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    f.render_widget(Paragraph::new(vec![footer]), footer_area);
```

with:

```rust
    f.render_widget(Paragraph::new(vec![footer]), parts.footer);
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
use crate::render::theme::lifted;
use crate::tasks::render::{compact_footer_line, search_bar_line, search_footer_line};
use crate::tui::draw::layout::brighten_band_text;
```

with:

```rust
use crate::render::theme::{lifted, lifted_color};
use crate::tasks::render::{compact_footer_line, search_bar_line, search_footer_line};
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust

pub(crate) fn tasks_header_height(line_count: usize) -> u16 {
```

with:

```rust

/// Move the text in `band` away from the background, cell by cell. Called
/// after the body Paragraph has written its span colors, so that every cell
/// keeps the hue it ended up with.
fn brighten_band_text(f: &mut Frame, theme: &Theme, band: Rect) {
    let buf = f.buffer_mut();
    for y in band.y..band.y.saturating_add(band.height) {
        for x in band.x..band.x.saturating_add(band.width) {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_fg(lifted_color(theme, cell.fg));
            }
        }
    }
}

pub(crate) fn tasks_header_height(line_count: usize) -> u16 {
```

In `src/tui/status_warning.rs`, delete:

```rust
use crate::tui::draw::layout::flash_line;
```

In `src/tui/status_warning.rs`, replace:

```rust
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ),
    ])
}

```

with:

```rust
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ),
    ])
}

fn flash_line(theme: &Theme, flash: &FlashKind) -> Line<'static> {
    match flash {
        FlashKind::Info(msg) => Line::from(vec![
            Span::raw(" "),
            Span::styled(
                msg.clone(),
                theme.style(Role::Success).add_modifier(Modifier::BOLD),
            ),
        ]),
        FlashKind::Error(msg) => Line::from(vec![
            Span::raw(" "),
            Span::styled(
                msg.clone(),
                theme.style(Role::Error).add_modifier(Modifier::BOLD),
            ),
        ]),
    }
}

```

In `src/tui/state/shell.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::Theme;
```

with:

```rust
use avandar_tui_kit::widgets::{
    layout::{SplitPane, SplitSettings, SplitSide, SplitState},
    style::Theme,
};
```

In `src/tui/state/shell.rs`, replace:

```rust
    focus: Panel,
    panel_side: PanelSide,
```

with:

```rust
    /// The main view beside the brain panel: which has the keyboard, and on
    /// which side each is.
    split: SplitState,
```

In `src/tui/state/shell.rs`, replace:

```rust
            focus: Panel::Tasks,
            panel_side,
```

with:

```rust
            split: create_split(panel_side),
```

In `src/tui/state/shell.rs`, replace:

```rust
        self.focus
    }

    pub(crate) const fn focus_tasks(&mut self) {
        self.focus = Panel::Tasks;
```

with:

```rust
        match self.split.focused_pane() {
            SplitPane::Primary => Panel::Tasks,
            SplitPane::Secondary => Panel::Brain,
        }
    }

    fn set_focus(&mut self, panel: Panel) {
        self.split.focus(match panel {
            Panel::Tasks => SplitPane::Primary,
            Panel::Brain => SplitPane::Secondary,
        });
    }

    pub(crate) const fn split(&self) -> &SplitState {
        &self.split
    }

    pub(crate) fn focus_tasks(&mut self) {
        self.set_focus(Panel::Tasks);
```

In `src/tui/state/shell.rs`, replace:

```rust
    pub(crate) const fn apply_startup_destination(&mut self, destination: StartupDestination) {
```

with:

```rust
    pub(crate) fn apply_startup_destination(&mut self, destination: StartupDestination) {
```

In `src/tui/state/shell.rs`, replace:

```rust
                self.main_view = MainView::Tasks;
                self.focus = Panel::Tasks;
```

with:

```rust
                self.main_view = MainView::Tasks;
                self.set_focus(Panel::Tasks);
```

In `src/tui/state/shell.rs`, replace:

```rust
                self.main_view = MainView::BrainSearch;
                self.focus = Panel::Tasks;
```

with:

```rust
                self.main_view = MainView::BrainSearch;
                self.set_focus(Panel::Tasks);
```

In `src/tui/state/shell.rs`, replace:

```rust
                self.main_view = MainView::Tasks;
                self.focus = Panel::Brain;
```

with:

```rust
                self.main_view = MainView::Tasks;
                self.set_focus(Panel::Brain);
```

In `src/tui/state/shell.rs`, replace:

```rust
                self.main_view = MainView::BrainSearch;
                self.focus = Panel::Brain;
```

with:

```rust
                self.main_view = MainView::BrainSearch;
                self.set_focus(Panel::Brain);
```

In `src/tui/state/shell.rs`, replace:

```rust
    pub(crate) const fn panel_side(&self) -> PanelSide {
        self.panel_side
```

with:

```rust
    pub(crate) fn panel_side(&self) -> PanelSide {
        match self.split.pane_on(SplitSide::Start) {
            SplitPane::Primary => PanelSide::Right,
            SplitPane::Secondary => PanelSide::Left,
        }
```

In `src/tui/state/shell.rs`, replace:

```rust
    pub(crate) const fn focus_brain(&mut self) {
        self.focus = Panel::Brain;
```

with:

```rust
    pub(crate) fn focus_brain(&mut self) {
        self.set_focus(Panel::Brain);
```

In `src/tui/state/shell.rs`, replace:

```rust
    pub(crate) fn toggle_panel_side(&mut self) {
        self.panel_side = self.panel_side.flipped();
```

with:

```rust
    pub(crate) const fn toggle_panel_side(&mut self) {
        self.split.swap_sides();
```

In `src/tui/state/shell.rs`, replace:

```rust
        if !self.brain_selection.select(handle, visible) {
            return false;
        }
        self.focus = Panel::Brain;
        self.bump_navigation_revision();
        true
```

with:

```rust
        if !self.brain_selection.select(handle, visible) {
            return false;
        }
        self.set_focus(Panel::Brain);
        self.bump_navigation_revision();
        true
```

In `src/tui/state/shell.rs`, replace:

```rust
        }
        self.focus = Panel::Brain;
        true
```

with:

```rust
        }
        self.set_focus(Panel::Brain);
        true
```

In `src/tui/state/shell.rs`, replace:

```rust
        if !self.brain_selection.select_tab(requested, visible) {
            return false;
        }
        self.focus = Panel::Brain;
        self.bump_navigation_revision();
        true
```

with:

```rust
        if !self.brain_selection.select_tab(requested, visible) {
            return false;
        }
        self.set_focus(Panel::Brain);
        self.bump_navigation_revision();
        true
```

In `src/tui/state/shell.rs`, replace:

```rust
        if self.brain_selection.select_slot(visible, slot).is_none() {
            return false;
        }
        self.focus = Panel::Brain;
        self.bump_navigation_revision();
        true
```

with:

```rust
        if self.brain_selection.select_slot(visible, slot).is_none() {
            return false;
        }
        self.set_focus(Panel::Brain);
        self.bump_navigation_revision();
        true
```

In `src/tui/state/shell.rs`, replace:

```rust
        if self.brain_selection.cycle(visible, forward).is_none() {
            return false;
        }
        self.focus = Panel::Brain;
        self.bump_navigation_revision();
        true
```

with:

```rust
        if self.brain_selection.cycle(visible, forward).is_none() {
            return false;
        }
        self.set_focus(Panel::Brain);
        self.bump_navigation_revision();
        true
```

In `src/tui/state/shell.rs`, replace:

```rust
        if new.is_empty() {
            self.brain_selection.clear();
            self.focus = Panel::Tasks;
            self.brain_rect = None;
        }
```

with:

```rust
        if new.is_empty() {
            self.brain_selection.clear();
            self.set_focus(Panel::Tasks);
            self.brain_rect = None;
        }
```

In `src/tui/state/shell.rs`, replace:

```rust
        if new.is_empty() {
            self.brain_selection.clear();
            self.focus = Panel::Tasks;
            self.brain_rect = None;
            return;
```

with:

```rust
        if new.is_empty() {
            self.brain_selection.clear();
            self.set_focus(Panel::Tasks);
            self.brain_rect = None;
            return;
```

In `src/tui/state/shell.rs`, replace:

```rust
                let _ = self.brain_selection.select(prev, new);
                self.focus = prev_focus;
```

with:

```rust
                let _ = self.brain_selection.select(prev, new);
                self.set_focus(prev_focus);
```

In `src/tui/state/shell.rs`, replace:

```rust
                self.brain_selection.reconcile(old, new);
                self.focus = prev_focus;
```

with:

```rust
                self.brain_selection.reconcile(old, new);
                self.set_focus(prev_focus);
```

In `src/tui/state/shell.rs`, replace:

```rust
        self.brain_selection.reconcile(old, new);
    }
}
```

with:

```rust
        self.brain_selection.reconcile(old, new);
    }
}

/// The panes side by side, half each, with the brain panel on `panel_side`.
fn create_split(panel_side: PanelSide) -> SplitState {
    let main_view_side = match panel_side {
        PanelSide::Right => SplitSide::Start,
        PanelSide::Left => SplitSide::End,
    };
    SplitState::new(SplitSettings::default().with_primary_side(main_view_side))
}
```

In `src/tui/app_brain_tab.rs`, replace:

```rust
//! Shared brain-panel tab observation and user navigation.
```

with:

```rust
//! Shared brain-panel tab observation and user navigation.

use ratatui::layout::Rect;
```

In `src/tui/app_brain_tab.rs`, replace:

```rust
use crate::tui::App;
```

with:

```rust
use crate::tui::App;
use crate::tui::draw::bands::error_band_rows;
use crate::tui::draw::geometry::{BandRows, ShellGeometry, compute_shell_geometry};
```

In `src/tui/app_brain_tab.rs`, replace:

```rust
    /// Pure layout-rect refresh (`brain_rect` only, zero controller access).
    /// Safe to call from receiver-reachable tab reconciliation paths.
    pub(crate) fn sync_panel_rect(&mut self) -> Option<ratatui::layout::Rect> {
```

with:

```rust
    /// Where the parts of the shell are on a terminal of this size.
    #[must_use]
    pub(crate) fn shell_geometry(&self, area: Rect) -> ShellGeometry {
        let rows = BandRows {
            error: self
                .status
                .error()
                .map_or(0, |message| error_band_rows(message, area)),
            pending: u16::from(self.services.pending_task_changes() > 0),
            update: u16::from(self.status.available_update().is_some()),
        };
        let split = self.brain.any_panel_visible().then(|| self.shell.split());
        compute_shell_geometry(area, rows, split, self.brain.tab_titles().len())
    }

    /// Pure layout-rect refresh (`brain_rect` only, zero controller access).
    /// Safe to call from receiver-reachable tab reconciliation paths.
    pub(crate) fn sync_panel_rect(&mut self) -> Option<Rect> {
```

In `src/tui/app_brain_tab.rs`, replace:

```rust
        let error_height = self.status.error().map_or(0, |message| {
            crate::tui::draw::error::error_banner_height(message, total)
        });
        let geom = crate::tui::draw::geometry::compute_shell_geometry(
            total,
            error_height,
            self.services.pending_task_changes() > 0,
            self.status.available_update().is_some(),
            true,
            self.shell.panel_side(),
            self.brain.tab_titles().len(),
        );
```

with:

```rust
        let geom = self.shell_geometry(total);
```

In `src/tui/app_brain_tab.rs`, replace:

```rust
            .record_terminal_area(ratatui::layout::Rect::new(0, 0, width, height));
```

with:

```rust
            .record_terminal_area(Rect::new(0, 0, width, height));
```

- [ ] **Step 4: Center modals with the toolkit**

In `src/confirm.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, text_to_portable};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, text_to_portable};
```

In `src/confirm.rs`, replace:

```rust
    layout::{Constraint, Direction, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Direction, Layout, Rect, Size},
```

In `src/confirm.rs`, replace:

```rust
    let modal = centered_rect(width, height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(width, height));
```

In `src/confirm.rs`, delete:

```rust
}

/// A `width`×`height` rectangle centered within `area` (clamped to it).
fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
```

In `src/tui/draw_assignee.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/draw_assignee.rs`, replace:

```rust
    layout::{Constraint, Direction, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Direction, Layout, Rect, Size},
```

In `src/tui/draw_assignee.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_assignee.rs`, replace:

```rust
    let modal = centered_rect(62.min(area.width), height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(62.min(area.width), height));
```

In `src/tui/draw_help.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

In `src/tui/draw_help.rs`, replace:

```rust
    layout::{Constraint, Direction, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Direction, Layout, Rect, Size},
```

In `src/tui/draw_help.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_help.rs`, replace:

```rust
    let modal = centered_rect(width, height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(width, height));
```

In `src/tui/draw_modals.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, text_to_portable, wrap_ranges};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, text_to_portable, wrap_ranges};
```

In `src/tui/draw_modals.rs`, replace:

```rust
    layout::{Alignment, Constraint, Direction, Layout, Rect},
```

with:

```rust
    layout::{Alignment, Constraint, Direction, Layout, Rect, Size},
```

In `src/tui/draw_modals.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_modals.rs`, replace:

```rust
    let modal = centered_rect(60.min(area.width), 8.min(area.height), area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(60.min(area.width), 8.min(area.height)));
```

In `src/tui/draw_modals.rs`, replace:

```rust
    let modal = centered_rect(72.min(area.width), height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(72.min(area.width), height));
```

In `src/tui/draw_modals.rs`, replace:

```rust
    let modal = centered_rect(modal_width, modal_height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(modal_width, modal_height));
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
    layout::{Constraint, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Layout, Rect, Size},
```

In `src/tui/draw_modals/capture_note.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
    let modal = centered_rect(84.min(area.width), 10.min(area.height), area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(84.min(area.width), 10.min(area.height)));
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, wrap_line};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, wrap_line};
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
    layout::{Constraint, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Layout, Rect, Size},
```

In `src/tui/draw_modals/log_path.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
    let modal = centered_rect(modal_width, modal_height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(modal_width, modal_height));
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
    layout::{Constraint, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Layout, Rect, Size},
```

In `src/tui/draw_modals/log_search.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
    let modal = centered_rect(modal_width, modal_height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(modal_width, modal_height));
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
    layout::{Constraint, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Layout, Rect, Size},
```

In `src/tui/draw_modals/manual_session_rename.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
    let modal = centered_rect(70.min(area.width), 8.min(area.height), area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(70.min(area.width), 8.min(area.height)));
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
    layout::{Constraint, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Layout, Rect, Size},
```

In `src/tui/draw_modals/session_close.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
    let modal = centered_rect(92.min(area.width), height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(92.min(area.width), height));
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
    layout::{Constraint, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Layout, Rect, Size},
```

In `src/tui/draw_modals/session_rename.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
    let modal = centered_rect(70.min(area.width), height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(70.min(area.width), height));
```

In `src/tui/draw_palette.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

In `src/tui/draw_palette.rs`, replace:

```rust
    layout::{Constraint, Direction, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Direction, Layout, Rect, Size},
```

In `src/tui/draw_palette.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_palette.rs`, replace:

```rust
    let modal = centered_rect(width, height_cap(area.height), area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(width, height_cap(area.height)));
```

In `src/tui/draw_palette.rs`, replace:

```rust
    let modal = centered_rect(palette_width(view.entries, area.width), height, area);
```

with:

```rust
    let modal = centered_rect(
        area,
        Size::new(palette_width(view.entries, area.width), height),
    );
```

In `src/tui/draw_sync_log.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::Rect;
```

with:

```rust
use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
```

In `src/tui/draw_sync_log.rs`, delete:

```rust
use super::draw::layout::centered_rect;
```

In `src/tui/draw_sync_log.rs`, replace:

```rust
    let modal = centered_rect(width, height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(width, height));
```

In `src/tui/share/draw.rs`, replace:

```rust
use crate::tui::draw::layout::centered_rect;
```

with:

```rust
use avandar_tui_kit::widgets::layout::centered_rect;
```

In `src/tui/share/draw.rs`, replace:

```rust
    layout::{Constraint, Layout, Rect},
```

with:

```rust
    layout::{Constraint, Layout, Rect, Size},
```

In `src/tui/share/draw.rs`, replace:

```rust
    let modal = centered_rect(94.min(area.width), 18.min(area.height), area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(94.min(area.width), 18.min(area.height)));
```

In `src/tui/sync_conflicts/draw.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::Rect;
```

with:

```rust
use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
```

In `src/tui/sync_conflicts/draw.rs`, delete:

```rust
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/sync_conflicts/draw.rs`, replace:

```rust
    let modal = centered_rect(width, height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(width, height));
```

In `src/tui/task_removal/render.rs`, replace:

```rust
use crate::render::theme::filled;
```

with:

```rust
use crate::render::theme::filled;
use avandar_tui_kit::widgets::layout::centered_rect;
```

In `src/tui/task_removal/render.rs`, replace:

```rust
    layout::{Constraint, Layout, Margin, Rect},
```

with:

```rust
    layout::{Constraint, Layout, Margin, Rect, Size},
```

In `src/tui/task_removal/render.rs`, replace:

```rust
    let modal = crate::tui::draw::layout::centered_rect(width, height, area);
```

with:

```rust
    let modal = centered_rect(area, Size::new(width, height));
```

- [ ] **Step 5: Test the code that runs**

`draw/layout.rs` had a copy of two functions for the tests alone. The tests move
beside the ones the list of tasks scrolls with.

In `src/tui/state/tasks/interaction.rs`, replace:

```rust
    offsets[logical.start.min(last)]..offsets[logical.end.min(last)]
}
```

with:

```rust
    offsets[logical.start.min(last)]..offsets[logical.end.min(last)]
}

#[cfg(test)]
mod tests;
```

Create `src/tui/state/tasks/interaction/tests.rs`:

```rust
//! Where a task is on the screen once its lines are wrapped.

use super::{visual_range, visual_row_offsets};

#[test]
fn offsets_are_a_prefix_sum_of_wrapped_heights() {
    // Three single-row lines -> rows 0,1,2 and a total of 3.
    assert_eq!(visual_row_offsets(&[1, 1, 1]), vec![0, 1, 2, 3]);
}

#[test]
fn offsets_account_for_a_wrapped_line() {
    // The middle line wraps to 3 visual rows, so every line after it is
    // pushed down by 2 — which is what keeps the band on its task.
    assert_eq!(visual_row_offsets(&[1, 3, 1]), vec![0, 1, 4, 5]);
}

#[test]
fn empty_body_has_a_single_zero_offset() {
    assert_eq!(visual_row_offsets(&[]), vec![0]);
}

#[test]
fn visual_range_maps_a_task_past_a_wrapped_line() {
    // offsets for heights [1,3,1]; task at logical line 1 occupies the
    // 3 wrapped rows 1..4, not the logical 1..2.
    let offsets = visual_row_offsets(&[1, 3, 1]);
    assert_eq!(visual_range(&offsets, 1..2), 1..4);
    assert_eq!(visual_range(&offsets, 0..1), 0..1);
    assert_eq!(visual_range(&offsets, 2..3), 4..5);
}

#[test]
fn visual_range_clamps_out_of_bounds_indices() {
    let offsets = visual_row_offsets(&[1, 1]); // [0,1,2]
    assert_eq!(visual_range(&offsets, 5..9), 2..2);
    assert_eq!(visual_range(&[], 0..3), 0..0);
}
```

Delete `src/tui/tests/render_routing.rs`.

In `src/tui/tests/mod.rs`, delete:

```rust
mod render_routing;
```

- [ ] **Step 6: Watch them pass**

```sh
cargo test --profile fast-test --lib -- panels panel_geometry failure_feedback interaction shell:: confirm:: draw_
cargo test --profile fast-test --test tui_state_aggregates_architecture
```

Expected: PASS.

- [ ] **Step 7: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
panel and the brain panel beside it (`ShellState::panel_side`). The task
```

with:

```markdown
panel and the brain panel beside it. Which of the two has the keyboard, which
side each is on, and where they are come from one toolkit `SplitState` in
`ShellState`, and `App::shell_geometry` answers for drawing, for the mouse, and
for the size an agent's screen is told. The task
```

In `docs/architecture.md`, replace:

```markdown
error slot. `draw/error.rs` reserves a wrapped, themed banner below both panels
```

with:

```markdown
error slot. `draw/bands.rs` draws it as a wrapped banner below both panels
```

In `docs/features.md`, replace:

```markdown
Manual-session launch, persistence, and close failures appear in a red error
banner below both panels, visible in Tasks, Brain Search, and Logs. The message
```

with:

```markdown
Manual-session launch, persistence, and close failures appear in a banner that
starts with `error:` below both panels, visible in Tasks, Brain Search, and Logs. The message
```

In `docs/glossary.md`, replace:

```markdown
| **error banner** | Persistent failure feedback below both panels in every main view. Typing and navigation preserve it; Esc dismisses it after any active modal has closed. | `StatusState::error`; `tui::draw::error` |
```

with:

```markdown
| **error banner** | Persistent failure feedback below both panels in every main view. Typing and navigation preserve it; Esc dismisses it after any active modal has closed. | `StatusState::error`; `tui::draw::bands` |
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src tests docs
git commit -m "refactor: arrange the shell with the toolkit (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: The active tab is always on screen

**Files:** Change `src/tui/model.rs`, `src/tui/state/shell.rs`,
`src/tui/state/shell/selection.rs`, `src/tui/state/brain.rs`,
`src/tui/state/brain/admission.rs`, `src/tui/state/brain/receiver.rs`,
`src/tui/draw/mod.rs`, `src/tui/draw/brain_panel.rs`, `src/tui/app_brain_tab.rs`,
`src/tui/app_brain/receiver/recovery_launch/effects/activation.rs`, 11 test
files, 4 files in `docs/`.

- [ ] **Step 1: Write the failing tests**

In `src/tui/app_brain/tests/panels.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::Role;
```

with:

```rust
use avandar_tui_kit::widgets::style::Role;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
```

In `src/tui/app_brain/tests/panels.rs`, replace:

```rust
use crate::tui::action::GlobalAction;
```

with:

```rust
use crate::manual_session::ManualSessionName;
use crate::tui::action::GlobalAction;
use crate::tui::draw::draw;
```

In `src/tui/app_brain/tests/panels.rs`, replace:

```rust
    assert!(!rows.concat().contains("dismiss error"), "{rows:#?}");
}
```

with:

```rust
    assert!(!rows.concat().contains("dismiss error"), "{rows:#?}");
}

/// The rows of a frame on a screen `width` cells wide.
fn rows_at(app: &mut App, width: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
    terminal.draw(|frame| draw(frame, app)).unwrap();
    rows(terminal.backend().buffer())
}

/// Opens a session of each name, so that the last one is the active tab.
fn open_sessions(app: &mut App, names: &[&str]) {
    let recording = TransportRecording::default();
    for name in names {
        app.brain.replace_manual_transport(recording.transport());
        app.start_manual_session(ManualSessionName::parse(name, &[]).unwrap());
    }
}

#[test]
fn the_active_tab_is_on_the_screen_when_the_tabs_do_not_all_fit() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let names = ["Quarterly report", "Reading list", "Garden", "Invoices"];
    open_sessions(&mut app, &names);
    assert_eq!(app.shell.focus(), Panel::Brain);

    let strip = rows(&frame(&mut app))[1].clone();
    assert!(strip.contains("4 Invoices"), "{strip:?}");

    assert!(app.select_brain_tab_slot(0));
    let strip = rows(&frame(&mut app))[1].clone();
    assert!(strip.contains("1 Quarterly report"), "{strip:?}");
}

#[test]
fn every_tab_is_whole_while_it_is_the_active_one() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let names = ["Quarterly report", "Reading list", "Garden", "Invoices"];
    open_sessions(&mut app, &names);

    // On a smaller screen too, and back on the larger one.
    for width in [100, 60, 100] {
        for slot in [3, 1, 2, 0] {
            assert!(app.select_brain_tab_slot(slot));
            let strip = rows_at(&mut app, width)[1].clone();
            let tab = format!("{} {}", slot + 1, names[slot]);
            assert!(strip.contains(&tab), "{width} {tab}: {strip:?}");
        }
    }
}

#[test]
fn the_tab_after_a_closed_one_is_on_the_screen_with_its_new_number() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let names = ["Quarterly report", "Reading list", "Garden", "Invoices"];
    open_sessions(&mut app, &names);
    assert!(app.select_brain_tab_slot(1));
    app.close_active_session();

    let strip = rows(&frame(&mut app))[1].clone();
    assert!(!strip.contains("Reading list"), "{strip:?}");
    assert_eq!(app.shell.focus(), Panel::Brain);
    let active = app.effective_brain_tab().unwrap();
    let position = app
        .brain
        .projected_tabs()
        .iter()
        .position(|tab| tab.handle.tab == active)
        .unwrap();
    let left = ["Quarterly report", "Garden", "Invoices"];
    let tab = format!("{} {}", position + 1, left[position]);
    assert!(strip.contains(&tab), "{tab}: {strip:?}");
}

#[test]
fn an_active_tab_wider_than_the_strip_shows_its_start() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let long = "Everything about the garden of next year";
    open_sessions(&mut app, &["Invoices", long]);

    let strip = rows_at(&mut app, 60)[1].clone();
    assert!(strip.contains("2 Everything about"), "{strip:?}");
    assert!(!strip.contains("next year"), "{strip:?}");
}
```

- [ ] **Step 2: Watch it fail**

```sh
cargo test --profile fast-test --lib panels
```

Expected: FAIL, 3 of 7. The strip ends after `3 Garden`, so the active tab
`4 Invoices` is not on the screen, and a tab wider than the strip shows only what
the tabs before it leave.

- [ ] **Step 3: Take ids from the toolkit**

A receiver run reserves its tab before it gives up its controller, so the
reservation now holds the id itself.

In `src/tui/model.rs`, replace:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SessionTabId(pub(crate) u32);
```

with:

```rust
pub(crate) use avandar_tui_kit::widgets::layout::TabId as SessionTabId;

/// Ids for a test that has no registry to give them out, none twice.
#[cfg(test)]
pub(crate) fn create_tab_ids<const COUNT: usize>() -> [SessionTabId; COUNT] {
    let mut tab_ids = avandar_tui_kit::widgets::layout::TabIds::new();
    std::array::from_fn(|_| tab_ids.issue().expect("an id is left"))
}
```

In `src/tui/state/brain.rs`, delete:

```rust
    #[cfg(test)]
    pub(super) const fn set_next_session_tab_id(&mut self, next_id: u32) {
        self.admissions.set_next_tab_id_for_test(next_id);
    }

    #[cfg(test)]
    pub(super) const fn next_session_tab_id(&self) -> u32 {
        self.admissions.next_tab_id()
    }

```

In `src/tui/state/brain/admission.rs`, replace:

```rust
//! Ordered, generation-pinned session admissions separated from controller storage.
```

with:

```rust
//! Ordered, generation-pinned session admissions separated from controller storage.

use avandar_tui_kit::widgets::layout::TabIds;
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
/// Checked admission errors; counters are never mutated on error.
```

with:

```rust
/// Why a tab was not admitted. The generation counter does not move on an error.
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
/// Single owner of ordered session admissions and monotonic generation / tab-id counters.
```

with:

```rust
/// Single owner of ordered session admissions, of the launch counter and of the tab ids.
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
    next_tab_id: u32,
```

with:

```rust
    tab_ids: TabIds,
    /// Stands for a source that has given out its last id.
    #[cfg(test)]
    is_out_of_tab_ids: bool,
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
            next_tab_id: 1,
```

with:

```rust
            tab_ids: TabIds::new(),
            #[cfg(test)]
            is_out_of_tab_ids: false,
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
    #[must_use]
    pub(crate) const fn next_tab_id(&self) -> u32 {
        self.next_tab_id
    }

    #[must_use]
    pub(crate) const fn can_allocate_tab_id(&self) -> bool {
        self.next_tab_id.checked_add(1).is_some()
```

with:

```rust
    /// An id no tab has had. One that is not used in the end is not given out
    /// again.
    pub(crate) fn issue_tab_id(&mut self) -> Result<SessionTabId, AdmissionError> {
        #[cfg(test)]
        if self.is_out_of_tab_ids {
            return Err(AdmissionError::TabIdExhausted);
        }
        self.tab_ids
            .issue()
            .map_err(|_| AdmissionError::TabIdExhausted)
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
    pub(crate) const fn set_next_tab_id_for_test(&mut self, next: u32) {
        self.next_tab_id = next;
```

with:

```rust
    pub(crate) const fn use_up_tab_ids_for_test(&mut self) {
        self.is_out_of_tab_ids = true;
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
    /// Reserve both a checked `SessionTabId` and checked generation for a non-Main tab.
```

with:

```rust
    /// Admit a non-Main tab under an id of its own.
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
        if self.entries.iter().any(|entry| entry.kind == kind) {
            return Err(AdmissionError::DuplicateTarget);
        }
        let generation = self.next_generation;
        let next_gen = generation
            .checked_add(1)
            .ok_or(AdmissionError::GenerationExhausted)?;
        let raw_id = self.next_tab_id;
        let next_id = raw_id
            .checked_add(1)
            .ok_or(AdmissionError::TabIdExhausted)?;
        let handle = SessionHandle {
            tab: BrainTab::Session(SessionTabId(raw_id)),
            generation,
        };
        // Commit both counters together only after all checks pass.
        self.next_generation = next_gen;
        self.next_tab_id = next_id;
```

with:

```rust
        self.check_admission(&kind)?;
        let id = self.issue_tab_id()?;
        self.admit_issued_tab(id, kind, title)
    }

    /// Admit a non-Main tab under an id that [`Self::issue_tab_id`] gave out.
    pub(crate) fn admit_issued_tab(
        &mut self,
        id: SessionTabId,
        kind: AdmissionKind,
        title: impl Into<String>,
    ) -> Result<SessionHandle, AdmissionError> {
        self.check_admission(&kind)?;
        let handle = SessionHandle {
            tab: BrainTab::Session(id),
            generation: self.allocate_generation()?,
        };
```

In `src/tui/state/brain/admission.rs`, replace:

```rust
            phase: AdmissionPhase::Starting,
        });
        Ok(handle)
    }

    /// Advance the existing Main tab's generation atomically so the admitted
```

with:

```rust
            phase: AdmissionPhase::Starting,
        });
        Ok(handle)
    }

    fn check_admission(&self, kind: &AdmissionKind) -> Result<(), AdmissionError> {
        if self.find_by_kind(kind).is_some() {
            return Err(AdmissionError::DuplicateTarget);
        }
        if self.next_generation == u64::MAX {
            return Err(AdmissionError::GenerationExhausted);
        }
        Ok(())
    }

    /// Advance the existing Main tab's generation atomically so the admitted
```

In `src/tui/state/brain/receiver.rs`, replace:

```rust
    pub(crate) fn reserve_receiver_run(
        &self,
```

with:

```rust
    /// The id of the tab a receiver run will have, for a caller that must know
    /// the tab can be opened before it gives up its controller.
    pub(crate) fn reserve_receiver_run(
        &mut self,
```

In `src/tui/state/brain/receiver.rs`, replace:

```rust
        if !self.admissions.can_allocate_tab_id()
            || self.admissions.next_generation().checked_add(1).is_none()
        {
            return Err(ReceiverRunTabError::IdExhausted);
        }
        Ok(ReceiverRunReservation {
            id: SessionTabId(self.admissions.next_tab_id()),
        })
```

with:

```rust
        if self.admissions.next_generation() == u64::MAX {
            return Err(ReceiverRunTabError::IdExhausted);
        }
        let id = self
            .admissions
            .issue_tab_id()
            .map_err(|_| ReceiverRunTabError::IdExhausted)?;
        Ok(ReceiverRunReservation { id })
```

In `src/tui/state/brain/receiver.rs`, replace:

```rust
            .admit_session(super::admission::AdmissionKind::Receiver(job_id), title.clone())
            .expect("reserved receiver run must admit cleanly");
        assert_eq!(handle.tab, crate::tui::model::BrainTab::Session(reservation.id));
```

with:

```rust
            .admit_issued_tab(
                reservation.id,
                super::admission::AdmissionKind::Receiver(job_id),
                title.clone(),
            )
            .expect("reserved receiver run must admit cleanly");
```

In `src/tui/app_brain/receiver/recovery_launch/effects/activation.rs`, replace:

```rust
        let stage = std::mem::replace(
            &mut run.stage,
            SpawnedRecoveryStage::PostAllocationOwner(crate::tui::model::SessionTabId(0)),
        );
```

with:

```rust
        let stage = std::mem::replace(&mut run.stage, SpawnedRecoveryStage::CleanupTabRemoved);
```

- [ ] **Step 4: Keep the tabs in the toolkit's state**

In `src/tui/state/shell/selection.rs`, replace:

```rust
//! Pure selection repair and optional brain-tab selection state.
```

with:

```rust
//! Which of the brain panel's tabs is active, also after tabs come and go.

use avandar_tui_kit::widgets::layout::{Tab, TabsState};
```

In `src/tui/state/shell/selection.rs`, replace:

```rust
/// Optional selection over currently projected brain-panel handles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SelectionState {
    selected: Option<SessionHandle>,
```

with:

```rust
/// The brain panel's tabs, and which of them is active.
#[derive(Clone, Debug, Default)]
pub(crate) struct SelectionState {
    /// `None` while no tab is open.
    tabs: Option<TabsState<SessionHandle>>,
```

In `src/tui/state/shell/selection.rs`, replace:

```rust
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn selected(&self) -> Option<SessionHandle> {
        self.selected
```

with:

```rust
    #[must_use]
    pub(crate) fn selected(&self) -> Option<SessionHandle> {
        self.tabs.as_ref().map(|tabs| *tabs.active_id())
    }

    /// The tabs that are open now, in their order. The active one stays active,
    /// or the first one is when it is gone.
    pub(crate) fn show(
        &mut self,
        visible: &[SessionHandle],
    ) -> Option<&mut TabsState<SessionHandle>> {
        let Some(first) = visible.first() else {
            self.tabs = None;
            return None;
        };
        let tabs = self
            .tabs
            .get_or_insert_with(|| TabsState::new(Tab::new(*first, "")));
        tabs.replace_tabs(visible.iter().map(|handle| Tab::new(*handle, "")).collect());
        Some(tabs)
```

In `src/tui/state/shell/selection.rs`, replace:

```rust
        self.selected = repair(old, new, self.selected);
        self.selected
```

with:

```rust
        let selected = repair(old, new, self.selected());
        let tabs = self.show(new)?;
        selected.map(|handle| tabs.select(&handle));
        selected
```

In `src/tui/state/shell/selection.rs`, replace:

```rust
        if visible.contains(&handle) {
            self.selected = Some(handle);
            true
        } else {
            false
        }
```

with:

```rust
        let is_open = visible.contains(&handle);
        if is_open && let Some(tabs) = self.show(visible) {
            tabs.select(&handle);
        }
        is_open
```

In `src/tui/state/shell/selection.rs`, replace:

```rust
        let Some(handle) = visible.iter().copied().find(|item| item.tab == tab) else {
            return false;
        };
        self.selected = Some(handle);
        true
```

with:

```rust
        visible
            .iter()
            .find(|handle| handle.tab == tab)
            .is_some_and(|handle| self.select(*handle, visible))
```

In `src/tui/state/shell/selection.rs`, replace:

```rust
        if let Some(handle) = self.selected
            && visible.contains(&handle)
        {
            return Some(handle);
        }
        visible.first().copied()
```

with:

```rust
        self.selected()
            .filter(|handle| visible.contains(handle))
            .or_else(|| visible.first().copied())
```

In `src/tui/state/shell/selection.rs`, replace:

```rust
        let target = visible.get(slot).copied()?;
        self.selected = Some(target);
        Some(target)
```

with:

```rust
        let target = visible.get(slot).copied()?;
        self.select(target, visible).then_some(target)
```

In `src/tui/state/shell/selection.rs`, replace:

```rust
        if visible.is_empty() {
            self.selected = None;
            return None;
        }
        let next = self
            .selected
            .and_then(|current| visible.iter().position(|item| *item == current))
            .map_or(0, |index| {
                if forward {
                    (index + 1) % visible.len()
                } else if index == 0 {
                    visible.len() - 1
                } else {
                    index - 1
                }
            });
        let target = visible[next];
        self.selected = Some(target);
        Some(target)
    }

    pub(crate) const fn clear(&mut self) {
        self.selected = None;
```

with:

```rust
        let tabs = self.show(visible)?;
        tabs.cycle(if forward { 1 } else { -1 });
        Some(*tabs.active_id())
    }

    pub(crate) fn clear(&mut self) {
        self.tabs = None;
```

In `src/tui/state/shell.rs`, replace:

```rust
    layout::{SplitPane, SplitSettings, SplitSide, SplitState},
```

with:

```rust
    layout::{SplitPane, SplitSettings, SplitSide, SplitState, TabsState},
```

In `src/tui/state/shell.rs`, replace:

```rust
    #[must_use]
    pub(crate) fn active_brain_tab_index(&self, visible: &[SessionHandle]) -> Option<usize> {
        let active = self.active_brain_handle(visible)?;
        visible.iter().position(|item| *item == active)
```

with:

```rust
    /// The strip of tabs with these names, while there is more than one.
    pub(crate) fn tab_strip(
        &mut self,
        visible: &[SessionHandle],
        titles: Vec<String>,
    ) -> Option<&mut TabsState<SessionHandle>> {
        let tabs = self.brain_selection.show(visible)?;
        for (handle, title) in visible.iter().zip(titles) {
            tabs.rename(handle, title);
        }
        (visible.len() > 1).then_some(tabs)
```

In `src/tui/state/shell.rs`, replace:

```rust
    use crate::tui::model::{BrainTab, Panel, SessionHandle, SessionTabId};
```

with:

```rust
    use crate::tui::model::{BrainTab, Panel, SessionHandle, create_tab_ids};
```

In `src/tui/state/shell.rs`, replace:

```rust
    const SESSION: SessionTabId = SessionTabId(7);
    const SESSION_HANDLE: SessionHandle = SessionHandle {
        tab: BrainTab::Session(SESSION),
        generation: 2,
    };
    const SECOND_SESSION: SessionTabId = SessionTabId(8);
    const SECOND_HANDLE: SessionHandle = SessionHandle {
        tab: BrainTab::Session(SECOND_SESSION),
        generation: 3,
    };
```

with:

```rust
    /// Two additional sessions, opened after the main one.
    fn session_handles() -> [SessionHandle; 2] {
        let [first, second] = create_tab_ids();
        [(first, 2), (second, 3)].map(|(tab_id, generation)| SessionHandle {
            tab: BrainTab::Session(tab_id),
            generation,
        })
    }
```

In `src/tui/state/shell.rs`, replace:

```rust
        assert!(!state.select_brain_tab(BrainTab::Session(SESSION), &[]));
        assert!(state.select_brain_tab(BrainTab::Session(SESSION), &[MAIN, SESSION_HANDLE]));
        assert_eq!(
            state.active_brain_tab(&[MAIN, SESSION_HANDLE]),
            Some(BrainTab::Session(SESSION))
        );
        assert_eq!(state.focus(), Panel::Brain);

        assert!(!state.select_brain_tab(BrainTab::Session(SECOND_SESSION), &[MAIN, SESSION_HANDLE]));
        assert_eq!(
            state.active_brain_tab(&[MAIN, SESSION_HANDLE]),
            Some(BrainTab::Session(SESSION))
        );
```

with:

```rust
        let [first, second] = session_handles();
        assert!(!state.select_brain_tab(first.tab, &[]));
        assert!(state.select_brain_tab(first.tab, &[MAIN, first]));
        assert_eq!(state.active_brain_tab(&[MAIN, first]), Some(first.tab));
        assert_eq!(state.focus(), Panel::Brain);

        assert!(!state.select_brain_tab(second.tab, &[MAIN, first]));
        assert_eq!(state.active_brain_tab(&[MAIN, first]), Some(first.tab));
```

In `src/tui/state/shell.rs`, replace:

```rust
        assert_eq!(state.active_brain_tab_index(&[]), None);
        assert!(!state.select_brain_tab_slot(0, &[]));

        let visible = [MAIN, SESSION_HANDLE, SECOND_HANDLE];
```

with:

```rust
        assert!(!state.select_brain_tab_slot(0, &[]));

        let [first, second] = session_handles();
        let visible = [MAIN, first, second];
```

In `src/tui/state/shell.rs`, replace:

```rust
        assert_eq!(
            state.active_brain_tab(&visible),
            Some(BrainTab::Session(SESSION))
        );
```

with:

```rust
        assert_eq!(state.active_brain_tab(&visible), Some(first.tab));
```

In `src/tui/app_brain_tab.rs`, delete:

```rust
    }

    #[must_use]
    pub(crate) fn active_brain_tab_index(&self) -> Option<usize> {
        self.shell
            .active_brain_tab_index(&self.brain.projected_handles())
```

In `src/tui/draw/mod.rs`, replace:

```rust

use ratatui::Frame;
```

with:

```rust

use avandar_tui_kit::widgets::layout::inset_rect;
use ratatui::Frame;
```

In `src/tui/draw/mod.rs`, replace:

```rust
        && let Some(active_index) = app.active_brain_tab_index()
    {
```

with:

```rust
    {
        let tab_titles = app.brain.tab_titles();
```

In `src/tui/draw/mod.rs`, replace:

```rust
            tab_titles: app.brain.tab_titles(),
```

with:

```rust
            tab_count: tab_titles.len(),
```

In `src/tui/draw/mod.rs`, delete:

```rust
            active_index,
```

In `src/tui/draw/mod.rs`, replace:

```rust
        draw_brain(f, theme, &mut context, brain_rect);
```

with:

```rust
        draw_brain(f, theme, &mut context, brain_rect);
        let strip_area = inset_rect(
            geometry::panel_areas(brain_rect, tab_titles.len()).header,
            1,
            0,
        );
        let handles = app.brain.projected_handles();
        if let Some(tabs) = app.shell.tab_strip(&handles, tab_titles) {
            f.render_widget(tabs.to_widget_mut(theme), strip_area);
        }
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    pub(super) tab_titles: Vec<String>,
```

with:

```rust
    pub(super) tab_count: usize,
```

In `src/tui/draw/brain_panel.rs`, delete:

```rust
    pub(super) active_index: usize,
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    let tab_titles = &context.tab_titles;
    let has_tabs = tab_titles.len() > 1;
    let active_tab = context.active_tab;
    let active_index = context.active_index;
```

with:

```rust
    let has_tabs = context.tab_count > 1;
    let active_tab = context.active_tab;
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    let parts = panel_areas(area, tab_titles.len());
    if has_tabs {
        f.render_widget(
            Paragraph::new(vec![tab_bar_line(theme, tab_titles, active_index)]),
            parts.header,
        );
    }
```

with:

```rust
    let parts = panel_areas(area, context.tab_count);
```

In `src/tui/draw/brain_panel.rs`, delete:

```rust
}

/// The tab strip shown at the top of the brain panel while any additional tab is
/// open: the main session, then one numbered tab per open tab, in the
/// order they were opened (matching their `Alt+<digit>` slots). The active tab is
/// bright; the others are dimmed.
fn tab_bar_line(theme: &Theme, titles: &[String], active_index: usize) -> Line<'static> {
    let active_style = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let idle_style = theme.style(Role::Muted);
    let mut spans = vec![Span::raw(" ")];
    for (index, title) in titles.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw(" "));
        }
        spans.push(Span::styled(
            format!(" {} {title} ", index + 1),
            if index == active_index {
                active_style
            } else {
                idle_style
            },
        ));
    }
    Line::from(spans)
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    use crate::tui::model::{BrainTab, SessionTabId};
```

with:

```rust
    use crate::tui::model::{BrainTab, create_tab_ids};

    fn session_tab() -> BrainTab {
        let [tab_id] = create_tab_ids();
        BrainTab::Session(tab_id)
    }
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
            BrainTab::Session(SessionTabId(7)),
```

with:

```rust
            session_tab(),
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
                BrainTab::Session(SessionTabId(3)),
```

with:

```rust
                session_tab(),
```

- [ ] **Step 5: Follow in the tests**

A test that needs an id takes one from `create_tab_ids`. None says which number an
id is.

In `src/tui/overlay/mod.rs`, replace:

```rust
    use crate::tui::model::SessionTabId;
```

with:

```rust
    use crate::tui::model::create_tab_ids;
```

In `src/tui/overlay/mod.rs`, replace:

```rust
                    SessionTabId(1),
```

with:

```rust
                    create_tab_ids::<1>()[0],
```

In `src/tui/state/brain/exhausted_tab_ids.rs`, replace:

```rust
    state.set_next_session_tab_id(u32::MAX);
    state.admissions_mut().set_next_tab_id_for_test(u32::MAX);
```

with:

```rust
    state.admissions_mut().use_up_tab_ids_for_test();
```

In `src/tui/state/brain/projection/tests.rs`, replace:

```rust
use crate::tui::model::{BrainTab, SessionHandle, SessionTabId};
```

with:

```rust
use crate::tui::model::{BrainTab, SessionHandle, create_tab_ids};
```

In `src/tui/state/brain/projection/tests.rs`, replace:

```rust
fn exhaustion_at_both_maxima_and_duplicate_targets_preserve_counters() {
```

with:

```rust
fn a_refused_admission_does_not_move_the_launch_counter() {
```

In `src/tui/state/brain/projection/tests.rs`, replace:

```rust
    assert_eq!(h1.tab, BrainTab::Session(SessionTabId(1)));
    assert_eq!(h1.generation, 1);

    // Duplicate target fails closed without advancing either counter.
```

with:

```rust
    let BrainTab::Session(first_id) = h1.tab else {
        panic!("a manual session is not the main tab");
    };
    assert_eq!(h1.generation, 1);

    // A second tab for the same session.
```

In `src/tui/state/brain/projection/tests.rs`, replace:

```rust
    assert_eq!(registry.next_tab_id(), 2);

    // Tab-id exhaustion fails closed without advancing generation.
    registry.set_next_tab_id_for_test(u32::MAX);
```

with:

```rust
    let second_id = registry.issue_tab_id().expect("an id is left");
    assert_ne!(first_id, second_id);

    // The last launch number.
    registry.set_next_generation_for_test(u64::MAX);
    assert_eq!(
        registry.admit_session(AdmissionKind::Manual(ManualSessionId::new()), "GenOverflow"),
        Err(AdmissionError::GenerationExhausted)
    );
    assert_eq!(registry.next_generation(), u64::MAX);
    assert_eq!(
        registry.admit_main("Main"),
        Err(AdmissionError::GenerationExhausted)
    );

    // No tab id left.
    registry.set_next_generation_for_test(2);
    registry.use_up_tab_ids_for_test();
```

In `src/tui/state/brain/projection/tests.rs`, delete:

```rust
    assert_eq!(registry.next_tab_id(), u32::MAX);

    // Generation exhaustion fails closed without advancing tab_id.
    registry.set_next_tab_id_for_test(5);
    registry.set_next_generation_for_test(u64::MAX);
    assert_eq!(
        registry.admit_session(AdmissionKind::Manual(ManualSessionId::new()), "GenOverflow"),
        Err(AdmissionError::GenerationExhausted)
    );
    assert_eq!(registry.next_tab_id(), 5);
    assert_eq!(registry.next_generation(), u64::MAX);
    assert_eq!(
        registry.admit_main("Main"),
        Err(AdmissionError::GenerationExhausted)
    );
```

In `src/tui/state/brain/projection/tests.rs`, replace:

```rust
    let a = SessionHandle {
        tab: BrainTab::Session(SessionTabId(1)),
```

with:

```rust
    let [first_id, second_id, third_id] = create_tab_ids();
    let a = SessionHandle {
        tab: BrainTab::Session(first_id),
```

In `src/tui/state/brain/projection/tests.rs`, replace:

```rust
        tab: BrainTab::Session(SessionTabId(2)),
```

with:

```rust
        tab: BrainTab::Session(second_id),
```

In `src/tui/state/brain/projection/tests.rs`, replace:

```rust
        tab: BrainTab::Session(SessionTabId(3)),
```

with:

```rust
        tab: BrainTab::Session(third_id),
```

In `src/tui/state/brain/selection_tests.rs`, delete:

```rust
    assert!(
        shell
            .active_brain_tab_index(&brain.projected_handles())
            .is_none()
    );
```

In `src/tui/state/brain/selection_tests.rs`, replace:

```rust
    assert_eq!(shell.active_brain_tab_index(&handles), Some(0));
```

with:

```rust
    assert_eq!(handles, [rx]);
```

In `src/tui/state/brain/selection_tests.rs`, replace:

```rust
    assert_eq!(shell.active_brain_tab_index(&handles), Some(1));
```

with:

```rust
    assert_eq!(handles[1], rx);
```

In `src/tui/state/brain/sessions/tests.rs`, replace:

```rust
    assert!(brain.manual_session_id(skill).is_none());
```

with:

```rust
    assert!(brain.manual_session_id(skill).is_none());
    let unknown = brain.admissions.issue_tab_id().expect("an id is left");
```

In `src/tui/state/brain/sessions/tests.rs`, replace:

```rust
        (BrainTab::Session(SessionTabId(99)), (false, false, false)),
```

with:

```rust
        (BrainTab::Session(unknown), (false, false, false)),
```

In `src/tui/state/brain/sessions/tests.rs`, replace:

```rust
    assert_eq!(next, SessionTabId(4));
```

with:

```rust
    assert!(![manual, skill, receiver].contains(&next));
```

In `src/tui/state/brain/sessions/tests.rs`, delete:

```rust
    brain.set_next_session_tab_id(u32::MAX - 1);
```

In `src/tui/state/brain/sessions/tests.rs`, replace:

```rust
    assert_eq!(final_id, SessionTabId(u32::MAX - 1));
```

with:

```rust
    exhaust_session_tab_ids(&mut brain);
```

In `src/tui/state/brain/sessions/tests.rs`, delete:

```rust
    assert_eq!(brain.next_session_tab_id(), u32::MAX);
```

In `src/tui/state/brain/tests.rs`, replace:

```rust
use crate::tui::model::SessionTabId;
```

with:

```rust
use crate::tui::state::exhaust_session_tab_ids;
```

In `src/tui/state/brain/tests.rs`, replace:

```rust
    assert_eq!(receiver, SessionTabId(2));
    assert_eq!(second_skill, SessionTabId(3));
```

with:

```rust
    assert!(![first_skill, receiver].contains(&second_skill));
```

In `src/tui/state/brain/tests.rs`, delete:

```rust
    brain.set_next_session_tab_id(u32::MAX - 1);
```

In `src/tui/state/brain/tests.rs`, replace:

```rust
        .expect("the final representable allocation");
    assert_eq!(final_id, SessionTabId(u32::MAX - 1));
    brain
        .remove_skill_session(final_id)
        .expect("remove final representable tab");
    assert_eq!(brain.next_session_tab_id(), u32::MAX);
```

with:

```rust
        .expect("the last tab there is an id for");
    brain
        .remove_skill_session(final_id)
        .expect("remove the last tab");
    exhaust_session_tab_ids(&mut brain);
```

In `src/tui/state/brain/tests.rs`, replace:

```rust
    assert_eq!(brain.skill_session_tab_ids().len(), 0);
    assert_eq!(brain.next_session_tab_id(), u32::MAX);
```

with:

```rust
    assert_eq!(brain.skill_session_tab_ids().len(), 0);
```

In `src/tui/state/brain/tests.rs`, replace:

```rust
fn rejected_receiver_allocation_shuts_down_and_leaves_tabs_and_counter_unchanged() {
```

with:

```rust
fn rejected_receiver_allocation_shuts_down_and_leaves_the_tabs_unchanged() {
```

In `src/tui/state/brain/tests.rs`, replace:

```rust
    brain.set_next_session_tab_id(u32::MAX);
```

with:

```rust
    exhaust_session_tab_ids(&mut brain);
```

In `src/tui/state/brain/tests.rs`, replace:

```rust
    assert!(brain.receiver_run_observations().is_empty());
    assert_eq!(brain.next_session_tab_id(), u32::MAX);
```

with:

```rust
    assert!(brain.receiver_run_observations().is_empty());
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
fn empty_app_has_no_panel_no_title_no_active_index_and_renders_full_width() {
```

with:

```rust
fn empty_app_has_no_panel_and_no_title_and_renders_full_width() {
```

In `src/tui/app_brain/tests/selection_tests.rs`, delete:

```rust
    assert!(app.active_brain_tab_index().is_none());
```

In `src/tui/app_brain/tests/selection_tests.rs`, delete:

```rust
    assert_eq!(app.active_brain_tab_index(), Some(0));
```

In `src/tui/app_brain/tests/selection_tests.rs`, delete:

```rust
    assert_eq!(app2.active_brain_tab_index(), Some(0));
```

In `src/tui/app_brain/tests/selection_tests.rs`, delete:

```rust
    assert_eq!(app3.active_brain_tab_index(), Some(0));
```

In `src/tui/app_brain/tests/skill_session/configured.rs`, replace:

```rust
    assert!(app.select_brain_tab_slot(0), "the open session tab selects");
```

with:

```rust
    assert!(app.select_brain_tab_slot(0), "the open session tab selects");
    let open_tab = app.effective_brain_tab();
    assert!(open_tab.is_some());
```

In `src/tui/app_brain/tests/skill_session/configured.rs`, replace:

```rust
    assert_eq!(app.active_brain_tab_index(), Some(0));
```

with:

```rust
    assert_eq!(app.effective_brain_tab(), open_tab);
```

In `src/tui/tests/palette_sections/session_rows.rs`, replace:

```rust
    let state = palette(&PaletteContext {
        user_sessions: vec![
            SessionPaletteEntry::new(SessionTabId(7), "Atlas"),
            SessionPaletteEntry::new(SessionTabId(12), "Daily triage"),
```

with:

```rust
    let [atlas, triage] = create_tab_ids();
    let state = palette(&PaletteContext {
        user_sessions: vec![
            SessionPaletteEntry::new(atlas, "Atlas"),
            SessionPaletteEntry::new(triage, "Daily triage"),
```

In `src/tui/tests/palette_sections/session_rows.rs`, replace:

```rust
            Command::Global(GlobalAction::ShowSessionTab(SessionTabId(7))),
            Command::Global(GlobalAction::ShowSessionTab(SessionTabId(12))),
```

with:

```rust
            Command::Global(GlobalAction::ShowSessionTab(atlas)),
            Command::Global(GlobalAction::ShowSessionTab(triage)),
```

In `src/tui/tests/palette_sections/session_rows.rs`, replace:

```rust
        label_of(
            &state,
            Command::Global(GlobalAction::ShowSessionTab(SessionTabId(7)))
        )
        .as_deref(),
```

with:

```rust
        label_of(&state, Command::Global(GlobalAction::ShowSessionTab(atlas))).as_deref(),
```

In `src/tui/tests/palette_sections/session_rows.rs`, replace:

```rust
fn a_running_skill_session_offers_no_start_row() {
```

with:

```rust
fn a_running_skill_session_offers_no_start_row() {
    let [triage] = create_tab_ids();
```

In `src/tui/tests/palette_sections/session_rows.rs`, replace:

```rust
        user_sessions: vec![SessionPaletteEntry::new(SessionTabId(2), "Daily triage")],
```

with:

```rust
        user_sessions: vec![SessionPaletteEntry::new(triage, "Daily triage")],
```

In `src/tui/tests/palette_sections/session_rows.rs`, replace:

```rust
    let state = palette(&PaletteContext {
        user_sessions: vec![SessionPaletteEntry::new(SessionTabId(7), "Atlas")],
```

with:

```rust
    let [atlas] = create_tab_ids();
    let state = palette(&PaletteContext {
        user_sessions: vec![SessionPaletteEntry::new(atlas, "Atlas")],
```

In `src/tui/tests/palette_support.rs`, replace:

```rust
use crate::tui::model::SessionTabId;
```

with:

```rust
use crate::tui::model::create_tab_ids;
```

- [ ] **Step 6: Watch them pass**

```sh
cargo test --profile fast-test --lib -- panels state:: selection_tests skill_session receiver_tab session_rows overlay
rg -n 'next_tab_id|tab_bar_line' src
```

Expected: PASS, and `rg` finds nothing.

- [ ] **Step 7: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
retain distinct metadata variants, but use one lifetime-monotonic `SessionTabId` allocator,
controller store, title order, and shutdown pass. Checked allocation exhaustion
shuts down the rejected controller before returning and leaves both the
collection and counter unchanged. Main remains a dedicated optional controller slot projected first in
`AdmissionRegistry` whenever admitted.
```

with:

```markdown
retain distinct metadata variants, but share the ids of `AdmissionRegistry`,
controller store, title order, and shutdown pass. A `SessionTabId` is the
toolkit's `TabId`: given out once and never again. When none is left, the
rejected controller is shut down before returning and the collection stays as
it was. Main remains a dedicated optional controller slot projected first in
`AdmissionRegistry` whenever admitted.
`ShellState` keeps the strip and the active tab in the toolkit's `TabsState`,
refreshed from the projected handles; which neighbor becomes active when the
active tab closes is brain's own rule (`state/shell/selection.rs`).
```

In `docs/decisions.md`, replace:

```markdown
addressed by a monotonic `SessionTabId`. An index would let closing one tab
```

with:

```markdown
addressed by a `SessionTabId` that is never given out twice. An index would let closing one tab
```

In `docs/decisions.md`, replace:

```markdown
identity metadata. One checked counter therefore spans all three variants and
```

with:

```markdown
identity metadata. One source of ids therefore spans all three variants and
```

In `docs/features.md`, replace:

```markdown
  beside it.
```

with:

```markdown
  beside it. When the tabs do not all fit, the strip moves so that the active
  one is on screen and marks what is cut off.
```

In `docs/integrations.md`, replace:

```markdown
All entries share the checked monotonic `SessionTabId` allocator, rendered
title order, controller lookup, and orderly shutdown pass. A receiver
allocation rejected at counter exhaustion, or because the process already owns
a receiver run, shuts down the supplied `AgentController` without inserting a
tab or advancing the counter.
```

with:

```markdown
All entries share one source of `SessionTabId`s, rendered
title order, controller lookup, and orderly shutdown pass. A receiver
allocation rejected because no id is left, or because the process already owns
a receiver run, shuts down the supplied `AgentController` without inserting a
tab.
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "fix: keep the active tab on screen (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: One status row

**Files:** Change `src/tui/status_warning.rs`, `src/tui/draw/tasks_panel.rs`,
`src/tui/app_brain/tests/panels.rs`, `docs/architecture.md`.

- [ ] **Step 1: Write the failing tests**

In `src/tui/app_brain/tests/panels.rs`, replace:

```rust
use crate::tui::draw::draw;
```

with:

```rust
use crate::tui::draw::draw;
use crate::tui::modal_state::FlashKind;
```

In `src/tui/app_brain/tests/panels.rs`, replace:

```rust
    assert!(!strip.contains("next year"), "{strip:?}");
}
```

with:

```rust
    assert!(!strip.contains("next year"), "{strip:?}");
}

#[test]
fn a_message_is_whole_when_it_fits_and_its_wide_letters_stay_whole_when_cut() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    // One cell is free at the left, and each of these letters has two.
    app.status
        .set_flash(FlashKind::Error(format!("{}!", "漢".repeat(49))));
    let whole = rows(&frame(&mut app)).pop().unwrap();
    assert!(whole.ends_with('!'), "{whole:?}");

    app.status.set_flash(FlashKind::Error("漢".repeat(50)));
    let cut = rows(&frame(&mut app)).pop().unwrap();
    assert_eq!(cut.matches("漢").count(), 49, "{cut:?}");
    assert!(cut.trim_end().ends_with("\u{2026}"), "{cut:?}");
}

#[test]
fn a_message_longer_than_the_footer_ends_in_a_mark() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let message = "the page could not be opened ".repeat(5);
    app.status.set_flash(FlashKind::Error(message));

    let rows = rows(&frame(&mut app));
    let footer = rows.last().unwrap();
    assert!(footer.starts_with(" the page could not"), "{footer:?}");
    assert!(footer.ends_with('\u{2026}'), "{footer:?}");
}
```

- [ ] **Step 2: Watch it fail**

```sh
cargo test --profile fast-test --lib panels
```

Expected: FAIL, 2 of 9. A cut message stops at the edge without a mark.

- [ ] **Step 3: Say it with a `StatusLine`**

In `src/tui/status_warning.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    style::Modifier,
    text::{Line, Span},
};
```

with:

```rust
use avandar_tui_kit::widgets::{
    layout::{FlashEnd, StatusLine},
    style::{Role, Theme},
};
use ratatui::{style::Modifier, text::Line};
```

In `src/tui/status_warning.rs`, replace:

```rust
#[must_use]
pub(crate) fn persistent_warning_line(theme: &Theme, message: &str) -> Line<'static> {
    Line::from(vec![
        Span::raw(" "),
        Span::styled(
            message.to_owned(),
            theme.style(Role::Warning).add_modifier(Modifier::BOLD),
        ),
    ])
}

#[must_use]
pub(crate) fn sync_status_line(theme: &Theme, message: &str) -> Line<'static> {
    Line::from(vec![
        Span::raw(" "),
        Span::styled(
            message.to_owned(),
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ),
    ])
}

fn flash_line(theme: &Theme, flash: &FlashKind) -> Line<'static> {
    match flash {
        FlashKind::Info(msg) => Line::from(vec![
            Span::raw(" "),
            Span::styled(
                msg.clone(),
                theme.style(Role::Success).add_modifier(Modifier::BOLD),
            ),
        ]),
        FlashKind::Error(msg) => Line::from(vec![
            Span::raw(" "),
            Span::styled(
                msg.clone(),
                theme.style(Role::Error).add_modifier(Modifier::BOLD),
            ),
        ]),
    }
}

#[must_use]
pub(crate) fn status_override_line(
```

with:

```rust
/// What the row below the tasks says: the answer to the last key, else what the
/// sync does, else what stays wrong, else `hint`.
#[must_use]
pub(crate) fn create_status_line(
```

In `src/tui/status_warning.rs`, replace:

```rust
) -> Option<Line<'static>> {
    flash
        .map(|flash| flash_line(theme, flash))
        .or_else(|| sync_status.map(|message| sync_status_line(theme, message)))
        .or_else(|| persistent_warning.map(|message| persistent_warning_line(theme, message)))
```

with:

```rust
    hint: Line<'static>,
) -> StatusLine {
    let mut status = StatusLine::new();
    if let Some(flash) = flash {
        let (role, message) = match flash {
            FlashKind::Info(message) => (Role::Success, message),
            FlashKind::Error(message) => (Role::Error, message),
        };
        let style = theme.style(role).add_modifier(Modifier::BOLD);
        status.flash(to_message(message).style(style), FlashEnd::NextKey);
    }
    status.set_background(sync_status.map(to_message));
    status.set_warning(persistent_warning.map(to_message));
    status.set_hint(Some(hint));
    status
}

/// A message under the first letter of the keys it stands in for.
fn to_message(text: &str) -> Line<'static> {
    Line::from(format!(" {text}"))
```

In `src/tui/status_warning.rs`, replace:

```rust
    use avandar_tui_kit::widgets::style::Role;

    use super::{persistent_warning_line, receiver_phone_warning, status_override_line};
    use crate::config::Config;
    use crate::render::theme::create_dark_theme;
```

with:

```rust
    use avandar_tui_kit::widgets::style::{Role, WidthLimit};
    use ratatui::style::{Color, Modifier};
    use ratatui::text::Line;

    use super::{create_status_line, receiver_phone_warning};
    use crate::config::Config;
    use crate::render::theme::{create_dark_theme, create_theme};
```

In `src/tui/status_warning.rs`, replace:

```rust
    #[test]
    fn persistent_phone_warning_is_rendered_in_yellow() {
        let line = persistent_warning_line(&create_dark_theme(), "phone warning");

        assert_eq!(line.to_string(), " phone warning");
        assert_eq!(
            line.spans[1].style.fg,
            create_dark_theme().style(Role::Warning).fg
        );
```

with:

```rust
    /// The row for these messages, on a screen as wide as they are.
    fn row(
        flash: Option<&FlashKind>,
        sync_status: Option<&str>,
        persistent_warning: Option<&str>,
    ) -> Line<'static> {
        let theme = create_dark_theme();
        let status = create_status_line(
            &theme,
            flash,
            sync_status,
            persistent_warning,
            Line::from(" keys"),
        );
        status.to_lines(WidthLimit::Natural, &theme).remove(0)
```

In `src/tui/status_warning.rs`, replace:

```rust
    fn persistent_warning_returns_after_a_transient_flash_clears() {
        let flash = FlashKind::Info("saved".to_owned());

        assert_eq!(
            status_override_line(
                &create_dark_theme(),
                Some(&flash),
                None,
                Some("phone warning")
            )
            .unwrap()
            .to_string(),
            " saved"
        );
        assert_eq!(
            status_override_line(&create_dark_theme(), None, None, Some("phone warning"))
                .unwrap()
                .to_string(),
            " phone warning"
        );
```

with:

```rust
    fn a_warning_that_stays_has_the_warning_color() {
        let row = row(None, None, Some("phone warning"));

        assert_eq!(row.to_string(), " phone warning");
        assert_eq!(row.style.fg, create_dark_theme().style(Role::Warning).fg);
```

In `src/tui/status_warning.rs`, replace:

```rust
    fn active_sync_status_takes_priority_over_persistent_warnings() {
        assert_eq!(
            status_override_line(
                &create_dark_theme(),
                None,
                Some("syncing brain (pull)…"),
                Some("phone warning")
            )
            .unwrap()
            .to_string(),
            " syncing brain (pull)…"
        );
```

with:

```rust
    fn without_color_a_warning_is_still_bold_and_a_sync_is_plain() {
        let theme = create_theme(None, true);
        let modifiers = |sync_status, warning| {
            let status = create_status_line(&theme, None, sync_status, warning, Line::default());
            let line = status.to_lines(WidthLimit::Natural, &theme).remove(0);
            assert_eq!(line.style.fg.unwrap_or_default(), Color::Reset);
            line.style.add_modifier
        };
        assert!(modifiers(None, Some("phone warning")).contains(Modifier::BOLD));
        assert!(!modifiers(Some("syncing"), None).contains(Modifier::BOLD));
    }

    #[test]
    fn a_warning_returns_after_a_flash_and_the_keys_after_both() {
        let flash = FlashKind::Info("saved".to_owned());

        let with_flash = row(Some(&flash), None, Some("phone warning"));
        assert_eq!(with_flash.to_string(), " saved");
        let with_warning = row(None, None, Some("phone warning"));
        assert_eq!(with_warning.to_string(), " phone warning");
        assert_eq!(row(None, None, None).to_string(), " keys");
    }

    #[test]
    fn a_running_sync_is_said_before_a_warning_that_stays() {
        let row = row(
            None,
            Some("syncing brain (pull)\u{2026}"),
            Some("phone warning"),
        );
        assert_eq!(row.to_string(), " syncing brain (pull)\u{2026}");
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
use crate::tui::status_warning::status_override_line;
```

with:

```rust
use crate::tui::status_warning::create_status_line;
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    // Footer slot: a transient palette flash takes priority until the next
    // keystroke. A persistent receiver warning then returns; otherwise show
    // the usual search hint or compact shortcut bar.
    let footer = status_override_line(
```

with:

```rust
    let hint = if panel.is_searching() {
        search_footer_line(theme)
    } else {
        compact_footer_line(theme, chunks[3].width, panel.pending_count())
    };
    let status = create_status_line(
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    )
    .unwrap_or_else(|| {
        if panel.is_searching() {
            search_footer_line(theme)
        } else {
            compact_footer_line(theme, chunks[3].width, panel.pending_count())
        }
    });
    f.render_widget(Paragraph::new(vec![footer]), chunks[3]);
```

with:

```rust
        hint,
    );
    f.render_widget(status.to_widget(theme), chunks[3]);
```

- [ ] **Step 4: Watch it pass**

```sh
cargo test --profile fast-test --lib -- panels status_warning render::chrome
```

Expected: PASS.

- [ ] **Step 5: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
phone configuration and renders persistent warning content independently from
the transient palette flash.
```

with:

```markdown
phone configuration and says what the row below the tasks shows: a toolkit
`StatusLine` with the flash first, then a running sync, then a warning that
stays, then the keys.
```

- [ ] **Step 6: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "refactor: say the status with the toolkit's row (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: The help scrolls to its end

**Files:** Create `src/tui/app_brain/tests/help.rs`. Change
`src/tui/app_brain/tests/mod.rs`, `src/tui/draw_help.rs`. No doc changes: brain's
docs always said that the help scrolls.

The limit counted the shortcuts, and most of them take two rows.

- [ ] **Step 1: Write the failing tests**

Create `src/tui/app_brain/tests/help.rs`:

```rust
//! The modal that lists every shortcut, on a screen it does not fit.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::colors::app;
use super::panels::rows;
use super::*;
use crate::tui::action::GlobalAction;
use crate::tui::handlers::handle_help_key;
use crate::tui::palette::Command;

fn narrow_frame(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, app))
        .unwrap();
    rows(terminal.backend().buffer()).join("\n")
}

fn press(app: &mut App, code: KeyCode) {
    handle_help_key(app, &KeyEvent::new(code, KeyModifiers::NONE), false);
}

fn open_help(app: &mut App) {
    app.execute_command(Command::Global(GlobalAction::ShowShortcuts));
    assert!(app.overlay.is_open());
}

#[test]
fn the_last_shortcut_can_be_reached_when_descriptions_wrap() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    open_help(&mut app);
    for _ in 0..40 {
        press(&mut app, KeyCode::PageDown);
    }
    let last = crate::tasks::shortcuts::ALL.last().unwrap();
    let last_word = last.desc.split(' ').next_back().unwrap();

    let screen = narrow_frame(&mut app);
    assert!(screen.contains(last_word), "{screen}");
}

#[test]
fn going_up_from_past_the_end_moves_at_once() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    open_help(&mut app);
    for _ in 0..40 {
        press(&mut app, KeyCode::PageDown);
    }
    let at_the_end = narrow_frame(&mut app);

    press(&mut app, KeyCode::Up);
    assert_ne!(narrow_frame(&mut app), at_the_end);
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod fixtures;
```

with:

```rust
mod fixtures;
mod help;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib tests::help
```

Expected: FAIL, both: the last shortcut is not on the screen, and one key up from
past the end changes nothing.

- [ ] **Step 3: Count the rows on screen**

In `src/tui/draw_help.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, wrap_line};
```

In `src/tui/draw_help.rs`, replace:

```rust
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
```

with:

```rust
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
```

In `src/tui/draw_help.rs`, replace:

```rust
pub(crate) fn draw_help(f: &mut Frame, theme: &Theme, state: &HelpState, area: Rect) {
    let lines = help_lines(theme);
    let body_h = u16::try_from(lines.len()).unwrap_or(u16::MAX);
```

with:

```rust
/// Leaves the scroll on the last full page when it was past it, so that a key
/// up from there moves at once.
pub(crate) fn draw_help(f: &mut Frame, theme: &Theme, state: &mut HelpState, area: Rect) {
    let width = help_modal_width(area.width);
    let rows: Vec<Line<'static>> = help_lines(theme)
        .iter()
        .flat_map(|line| wrap_line(line, width.saturating_sub(2)))
        .collect();
    let body_h = u16::try_from(rows.len()).unwrap_or(u16::MAX);
```

In `src/tui/draw_help.rs`, replace:

```rust
    let height = want_h.min(area.height.saturating_sub(2)).max(6);
    let width = help_modal_width(area.width);
```

with:

```rust
    let height = want_h.min(area.height.saturating_sub(2)).max(6);
```

In `src/tui/draw_help.rs`, replace:

```rust
    // Clamp scroll so we never run off the end of the list.
    let view_h = chunks[0].height;
    let max_scroll = body_h.saturating_sub(view_h);
    let scroll = state.scroll.min(max_scroll);
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        chunks[0],
    );
```

with:

```rust
    state.scroll = state.scroll.min(body_h.saturating_sub(chunks[0].height));
    f.render_widget(Paragraph::new(rows).scroll((state.scroll, 0)), chunks[0]);
```

- [ ] **Step 4: Watch them pass**

```sh
cargo test --profile fast-test --lib -- tests::help draw_help
```

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src
git commit -m "fix: scroll the shortcuts to the last one (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 6: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
ls src/tui/draw/layout.rs src/tui/draw/error.rs src/tui/tests/render_routing.rs
rg -n 'status_override_line|tab_bar_line|error_banner_height|fn centered_rect|fn visual_r.*cfg\(test\)' src
rg -n 'Constraint::Percentage' src/tui
```

Expected: `No such file or directory` three times, and nothing from both searches.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
python3 -B -m unittest discover -s tests/fixtures/m1
```

Expected: all succeed. Fix what they report, then run them again.

- [ ] **Step 3: Run the live matrices**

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-layout-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-layout-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Needs a person: look at it once**

This holds nothing back. Someone whose agents are signed in opens brain with four
sessions in a terminal 100 columns wide, with
`target/release/brain -w <workspace>`, and

- goes through the tabs with `Alt+]`: the active one is always whole, and a mark
  shows where the strip goes on;
- moves the panel to the other side: the tabs, the keys and the mouse still
  agree;
- opens the help with `Alt+S` and goes to its end.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: five commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means the toolkit arranges brain's screen and holds its modal, and
`m13-brain-commands` can put the toolkit's palette and help into them.
