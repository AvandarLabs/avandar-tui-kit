# `m6-huckleberry-tasks` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** huckleberry-cli's shell runs its reads and its version check on the
toolkit's background task, keeps its last good reading in the toolkit's holder,
and queues what is typed ahead of a question in the toolkit's input queue.

**Architecture:** One `AsyncTask` holds the read and one the version check. The
event loop collects both without waiting. `Facts` wraps a `LastGood<Reading>`
and keeps what is this app's: the child's name and how a day is counted. Each
command in the panel holds an `InputQueue` whose frames are still strings.

**Tech Stack:** Rust edition 2024, tokio, ratatui 0.30, and `avandar-tui-kit`
with features `charts`, `tasks`, `term`, `tokio` and `widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M6](../specs/roadmap.md#m6-avandar-tui-tasks),
[background task](../specs/avandar-tui-tasks.md#task),
[last good value](../specs/avandar-tui-tasks.md#last_good),
[input queue](../specs/avandar-tui-tasks.md#input_queue) and
[the adoption](../specs/avandar-tui-tasks.md#huckleberry-cli-in-m6-huckleberry-tasks).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m5-huckleberry-data-table`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/render/summary/columns.rs \| grep -c "pub fn create_table"` | `1` |
| `m6-tasks-process`, on the toolkit's `main` | `curl -fsSL https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-kit/Cargo.toml \| grep -E "^(tasks\|tokio) ="` | Two lines |
| The app passes at its base | `git switch -c feat/toolkit-tasks origin/feat/toolkit && cargo test --locked` | 1,477 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

This is the first scheduled update after plots and the table. ATK-56
can restore missing dashes and ATK-63 can restore strokes on dense lines.
Record and review each piped difference before adding `tasks` or `tokio`.
After saving `BEFORE` and before Task 1, run the
[chart pin check](README.md#checking-a-new-chart-pin). Keep `TOOLKIT_REV`
and the new `BEFORE` for the rest of this plan. Finish must still report
`0 different` against the build with only the pin changed.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `tasks` has the items under [Consumes](#consumes) at its root | `cargo doc -p avandar-tui-tasks --all-features --no-deps`, then its index page | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `tokio` enables `tasks` and `AsyncTask` without `process` | `cargo tree -p avandar-tui-kit --no-default-features --features tokio -e normal` in the toolkit shows the tasks crate and Tokio | Check the pinned umbrella and tasks manifests before proceeding. Keep child-process dependencies out of this adoption. |
| `Facts` still has the fields `is_refreshing` and `trouble`, and `Job` a field `exchange` | `grep -n "is_refreshing\|trouble" src/tui/facts.rs; grep -n "exchange" src/tui/job.rs` | Use the names that are there. |
| `tests/support/piped_output.py` exists | `ls tests/support` | It belongs to `m4-huckleberry-width`: finish that first. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::tasks
#[must_use]
pub enum TaskStart { Started, AlreadyPending }
#[must_use]
#[non_exhaustive]
pub enum TaskStatus<T> { Idle, Pending, Finished(T), Failed(TaskError) }
#[non_exhaustive]
pub enum TaskError { Start { source: io::Error }, Panicked { message: Option<String> }, Cancelled, NoRuntime }

// with the feature `tokio`
impl<T: Send + 'static> AsyncTask<T> {
    pub const fn new() -> Self;
    pub fn start(&mut self, work: impl Future<Output = T> + Send + 'static) -> TaskStart;
    pub fn collect(&mut self) -> TaskStatus<T>;
    pub const fn is_pending(&self) -> bool;
    pub fn cancel(&mut self);
}

impl<T> LastGood<T> {
    pub const fn new() -> Self;
    pub const fn get(&self) -> Option<&T>;
    pub const fn get_mut(&mut self) -> Option<&mut T>;
    pub const fn is_refreshing(&self) -> bool;
    pub fn failure(&self) -> Option<&str>;
    pub const fn start_refresh(&mut self);
    pub fn record_success(&mut self, value: T);
    pub fn record_failure(&mut self, message: impl Into<String>);
}

impl<I, F> InputQueue<I, F> {
    pub const fn new() -> Self;
    pub fn show(&mut self, frame: F);
    pub fn push(&mut self, input: I);
    pub fn take(&mut self) -> Option<I>;
    pub const fn frame(&self) -> Option<&F>;
    pub fn has_input(&self) -> bool;
}
```

### Produces

```rust
// src/tui/version.rs
pub fn settle_check(status: TaskStatus<VersionReport>) -> Option<VersionReport>;

// src/tui/facts.rs
impl Facts {
    pub const fn is_refreshing(&self) -> bool;
    pub fn trouble(&self) -> Option<&str>;
}

// src/tui/data.rs
pub type Read = Result<(Dataset, Calendar, Units, DayRule)>;
pub fn start(reading: &mut AsyncTask<Read>, globals: &SessionOptions, theme: Theme) -> TaskStart;
```

`data::read` and the other functions of `Facts` and `Job` keep their
signatures. Gone: the module `tui::version_task`, the fields
`Facts::is_refreshing` and `Facts::trouble`, which are functions now, and
`Exchange`.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | change | The features `tasks` and `tokio`, and the toolkit's current commit |
| `src/tui/version_task.rs` | delete | The app's own background task |
| `src/tui/version.rs` | change | What an ended check says in the modal |
| `src/tui/data.rs` | change | Making a reading, and starting one |
| `src/tui/facts.rs` | change | The last good reading, the child's name and the day rule |
| `src/tui/draw/mod.rs`, `src/tui/draw/now.rs` | change | Two fields that are functions now |
| `src/tui/job.rs` | change | One command in the panel, with the toolkit's queue |
| `src/tui/mod.rs` | change | The event loop: what starts, what is collected, what is canceled |
| `docs/architecture.md`, `docs/tui.md`, `docs/decisions.md` | change | What the toolkit holds and what stays here |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Input queue with last-frame retention | `InputQueue`. Its frames stay strings until the hosted output travels as lines. |
| Command running inside a panel | Stays here: it knows the forms, the host and how a command ends. |
| Keep-last-good data holder | `LastGood` inside `Facts`. The read itself, and the rule that it never asks, stay. |
| Single cancellable background task | `AsyncTask`, for the version check and for the read |

## Rules for this slice

- **At most one read runs.** Refresh while one is on its way changes nothing. A
  command that ended cancels it and starts another, because the old one could
  bring numbers from before the command.
- **A failure never takes the numbers away.** It stands beside them.
- **Nothing that is typed is lost**, and the panel never blanks between a key
  and the next frame.
- The loop never waits for a task.
- One text changes: a read that crashes says `the read stopped: ` and its own
  reason, on one line and without the runtime's words and task number. Without a
  reason it says `the read stopped without saying why`. An ordinary failure
  reads as it did.

---

### Task 1: The version check

**Files:**

- Change: `Cargo.toml`, `Cargo.lock`, `src/tui/version.rs`, `src/tui/mod.rs`
- Delete: `src/tui/version_task.rs`

- [ ] **Step 1: Turn on `tasks` and `tokio`**

Run:

```sh
perl -pi -e 's/features = \["charts", "term", "widgets"\]/features = ["charts", "tasks", "term", "tokio", "widgets"]/ if /^avandar-tui-kit = /' Cargo.toml
grep '^avandar-tui-kit = ' Cargo.toml | grep -F "${TOOLKIT_REV:?check the pin before Task 1}" || exit 1
cargo check
git diff --stat
```

Expected: `Cargo.toml` and `Cargo.lock` changed, and `git diff Cargo.lock` adds
`avandar-tui-tasks` and moves no package that is not the toolkit's.

- [ ] **Step 2: Write the failing tests**

In `src/tui/version.rs`, replace:

```rust
    }
}
```

with:

```rust
    }
}

#[cfg(test)]
mod tests {
    use avandar_tui_kit::tasks::{AsyncTask, TaskStart};

    use super::*;

    async fn report_of(
        check: impl Future<Output = VersionReport> + Send + 'static,
    ) -> VersionReport {
        let mut task = AsyncTask::new();
        assert_eq!(task.start(check), TaskStart::Started);
        loop {
            match settle_check(task.collect()) {
                Some(report) => return report,
                None => tokio::task::yield_now().await,
            }
        }
    }

    #[tokio::test]
    async fn a_check_that_breaks_off_reads_as_unavailable() {
        let report = report_of(async { panic!("simulated version task failure") }).await;
        assert_eq!(report.status, UpdateStatus::Unavailable);
        assert_eq!(report.installed, env!("CARGO_PKG_VERSION"));
    }

    #[tokio::test]
    async fn an_answer_is_shown_as_it_came() {
        let report = report_of(async { VersionReport::offline("new") }).await;
        assert_eq!(report, VersionReport::offline("new"));
    }

    #[test]
    fn a_check_without_an_answer_says_nothing() {
        for status in [TaskStatus::Idle, TaskStatus::Pending] {
            assert_eq!(settle_check(status), None);
        }
    }
}
```

- [ ] **Step 3: Run them**

Run: `cargo test --lib tui::version`

Expected: FAIL. It does not compile: `cannot find function 'settle_check' in
this scope`.

- [ ] **Step 4: Say what an ended check shows**

In `src/tui/version.rs`, replace:

```rust
//! Pure Version modal state and one-handed input decisions.
```

with:

```rust
//! Pure Version modal state and one-handed input decisions.
use avandar_tui_kit::tasks::TaskStatus;

```

In `src/tui/version.rs`, replace:

```rust
    Complete(VersionReport),
```

with:

```rust
    Complete(VersionReport),
}

/// What an ended check says in the modal, or `None` while there is no news.
#[must_use]
pub fn settle_check(status: TaskStatus<VersionReport>) -> Option<VersionReport> {
    match status {
        TaskStatus::Finished(report) => Some(report),
        TaskStatus::Failed(_) => Some(VersionReport::unavailable(
            env!("CARGO_PKG_VERSION"),
            "The version check stopped",
        )),
        _ => None,
    }
```

- [ ] **Step 5: Run the check on the toolkit's task**

In `src/tui/mod.rs`, delete:

```rust
pub mod version_task;
```

In `src/tui/mod.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_kit::tasks::AsyncTask;
```

In `src/tui/mod.rs`, replace:

```rust
    let mut version_check = version_task::VersionTask::default();
    loop {
        collect(app, &mut reading).await;
        if let Some(report) = version_check.collect().await {
```

with:

```rust
    let mut version_check = AsyncTask::new();
    loop {
        collect(app, &mut reading).await;
        if let Some(report) = version::settle_check(version_check.collect()) {
```

In `src/tui/mod.rs`, replace:

```rust
                    version_check.start(crate::version::check(false));
```

with:

```rust
                    // A check that is still running answers this one too.
                    let _ = version_check.start(crate::version::check(false));
```

Run: `git rm src/tui/version_task.rs`

Expected: `rm 'src/tui/version_task.rs'`. The crate has the cases of its tests:
one run at a time, an abort on cancel and on drop, and a panic as an answer.

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib tui::version`

Expected: PASS, 3 tests.

- [ ] **Step 7: Commit**

```sh
git add Cargo.toml Cargo.lock src/tui
git commit -m "refactor: run the version check on the toolkit's task"
```

### Task 2: The read and what it leaves

**Files:**

- Change: `src/tui/mod.rs`, `src/tui/data.rs`, `src/tui/facts.rs`,
  `src/tui/draw/mod.rs`, `src/tui/draw/now.rs`

- [ ] **Step 1: Write the failing tests**

In `src/tui/mod.rs`, replace:

```rust
        Landing::Failed => app.set_status("That did not work; nothing was retried."),
    }
}
```

with:

```rust
        Landing::Failed => app.set_status("That did not work; nothing was retried."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        cli::Units,
        domain::{Calendar, fixtures::dataset, today::DayRule},
    };

    /// A shell that has numbers on the screen and a new read on its way.
    fn refreshing() -> App {
        let mut app = App::new();
        app.refreshed(dataset(), Calendar::utc(), Units::Ml, DayRule::default());
        app.facts.start_reading();
        app
    }

    async fn collect_from(app: &mut App, read: impl Future<Output = data::Read> + Send + 'static) {
        let mut reading = AsyncTask::new();
        assert_eq!(reading.start(read), TaskStart::Started);
        while reading.is_pending() {
            collect(app, &mut reading);
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test]
    async fn a_read_that_fails_keeps_the_numbers_and_says_why() {
        let mut app = refreshing();
        let trouble = anyhow::anyhow!("no wifi").context("could not read the log");
        collect_from(&mut app, async { Err(trouble) }).await;
        assert_eq!(app.facts.trouble(), Some("could not read the log: no wifi"));
        assert!(!app.facts.is_refreshing());
        assert_eq!(app.facts.child_name(), Some("Bear"));
    }

    #[tokio::test]
    async fn a_read_that_stops_gives_its_own_reason_on_one_line_and_the_next_one_recovers() {
        let mut app = refreshing();
        collect_from(&mut app, async { panic!("made up:\n  a second line") }).await;
        assert_eq!(
            app.facts.trouble(),
            Some("the read stopped: made up: a second line")
        );
        assert_eq!(app.facts.child_name(), Some("Bear"));

        app.facts.start_reading();
        collect_from(&mut app, async { std::panic::panic_any(7_u8) }).await;
        assert_eq!(
            app.facts.trouble(),
            Some("the read stopped without saying why")
        );
        assert!(!app.facts.is_refreshing());
        assert_eq!(app.facts.child_name(), Some("Bear"));

        let mut fresh = dataset();
        fresh.child.name = "Wren".into();
        app.facts.start_reading();
        let read = async move { Ok((fresh, Calendar::utc(), Units::Oz, DayRule::default())) };
        collect_from(&mut app, read).await;
        assert_eq!(app.facts.child_name(), Some("Wren"));
        assert_eq!(app.facts.trouble(), None);
    }

    #[tokio::test]
    async fn a_second_refresh_leaves_the_first_one_running() {
        let missing = std::path::PathBuf::from("does-not-exist");
        let globals = SessionOptions {
            config: Some(missing.clone()),
            offline: Some(missing),
            ..SessionOptions::default()
        };
        let mut app = App::new();
        let mut reading = AsyncTask::new();
        assert_eq!(reading.start(std::future::pending()), TaskStart::Started);
        begin(&mut app, &mut reading, &globals);
        assert!(!app.facts.is_refreshing(), "nothing new was started");
        assert!(reading.is_pending());

        reading.cancel();
        begin(&mut app, &mut reading, &globals);
        assert!(app.facts.is_refreshing());
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib tui::`

Expected: FAIL. It does not compile: `cannot find type 'Read' in module 'data'`
among the errors.

- [ ] **Step 3: Start a read**

In `src/tui/data.rs`, replace:

```rust
use anyhow::{Result, bail};
```

with:

```rust
use anyhow::{Result, bail};
use avandar_tui_kit::tasks::{AsyncTask, TaskStart};
```

In `src/tui/data.rs`, replace:

```rust
/// One read, or the reason there is not one.
pub async fn read(
    globals: &SessionOptions,
    theme: Theme,
) -> Result<(Dataset, Calendar, Units, DayRule)> {
```

with:

```rust
/// What one read brings back, or the reason there is nothing.
pub type Read = Result<(Dataset, Calendar, Units, DayRule)>;

/// One read, or the reason there is not one.
pub async fn read(globals: &SessionOptions, theme: Theme) -> Read {
```

In `src/tui/data.rs`, replace:

```rust
/// Starts a read in the background and hands back the handle to collect it.
```

with:

```rust
/// Starts a read in the background, unless one is already on its way.
```

In `src/tui/data.rs`, replace:

```rust
#[must_use]
pub fn start(globals: &SessionOptions, theme: Theme) -> Reading {
    let globals = globals.clone();
    tokio::spawn(async move { read(&globals, theme).await })
}

/// A read in flight.
pub type Reading = tokio::task::JoinHandle<Result<(Dataset, Calendar, Units, DayRule)>>;
```

with:

```rust
pub fn start(reading: &mut AsyncTask<Read>, globals: &SessionOptions, theme: Theme) -> TaskStart {
    let globals = globals.clone();
    reading.start(async move { read(&globals, theme).await })
}
```

- [ ] **Step 4: Keep the last good one**

In `src/tui/facts.rs`, replace:

```rust
//! ago.
```

with:

```rust
//! ago.

use avandar_tui_kit::tasks::LastGood;
```

In `src/tui/facts.rs`, replace:

```rust
    reading: Option<Reading>,
    /// Whether a read is in flight.
    pub refreshing: bool,
    /// The last failure, kept so a dropped connection is visible without
    /// taking the numbers away.
    pub trouble: Option<String>,
```

with:

```rust
    held: LastGood<Reading>,
```

In `src/tui/facts.rs`, replace:

```rust
            reading: None,
            refreshing: false,
            trouble: None,
```

with:

```rust
            held: LastGood::new(),
```

In `src/tui/facts.rs`, replace:

```rust
        self.reading.as_ref()
```

with:

```rust
        self.held.get()
    }

    /// Whether a read is in flight.
    #[must_use]
    pub const fn is_refreshing(&self) -> bool {
        self.held.is_refreshing()
    }

    /// The last failure, kept so a dropped connection is visible without
    /// taking the numbers away.
    #[must_use]
    pub fn trouble(&self) -> Option<&str> {
        self.held.failure()
```

In `src/tui/facts.rs`, replace:

```rust
        self.reading
            .as_ref()
```

with:

```rust
        self.reading()
```

In `src/tui/facts.rs`, replace:

```rust
        self.refreshing = true;
```

with:

```rust
        self.held.start_refresh();
```

In `src/tui/facts.rs`, replace:

```rust
        self.reading = Some(Reading {
```

with:

```rust
        self.held.record_success(Reading {
```

In `src/tui/facts.rs`, delete:

```rust
        self.trouble = None;
        self.refreshing = false;
```

In `src/tui/facts.rs`, replace:

```rust
        if let Some(reading) = self.reading.as_mut() {
```

with:

```rust
        if let Some(reading) = self.held.get_mut() {
```

In `src/tui/facts.rs`, replace:

```rust
        self.trouble = Some(problem.to_owned());
        self.refreshing = false;
```

with:

```rust
        self.held.record_failure(problem);
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let note = if app.facts.refreshing {
        Some(("reading…".to_owned(), Tone::Info))
    } else if let Some(trouble) = &app.facts.trouble {
        Some((trouble.clone(), Tone::Warning))
```

with:

```rust
    let note = if app.facts.is_refreshing() {
        Some(("reading…".to_owned(), Tone::Info))
    } else if let Some(trouble) = app.facts.trouble() {
        Some((trouble.to_owned(), Tone::Warning))
```

In `src/tui/draw/mod.rs`, replace:

```rust
        app.facts.trouble = Some(format!("no reading for {FAMILY}"));
```

with:

```rust
        app.facts
            .record_trouble(&format!("no reading for {FAMILY}"));
```

In `src/tui/draw/now.rs`, replace:

```rust
    if facts.refreshing {
        return Line::from(Span::styled(" reading…", theme.style(Tone::Info)));
    }
    facts.trouble.as_ref().map_or_else(
```

with:

```rust
    if facts.is_refreshing() {
        return Line::from(Span::styled(" reading…", theme.style(Tone::Info)));
    }
    facts.trouble().map_or_else(
```

- [ ] **Step 5: Collect it in the loop**

In `src/tui/mod.rs`, replace:

```rust
use avandar_tui_kit::tasks::AsyncTask;
```

with:

```rust
use avandar_tui_kit::tasks::{AsyncTask, TaskError, TaskStart, TaskStatus};
```

In `src/tui/mod.rs`, replace:

```rust
    let mut reading = Some(begin(app, globals));
```

with:

```rust
    let mut reading = AsyncTask::new();
    begin(app, &mut reading, globals);
```

In `src/tui/mod.rs`, replace:

```rust
        collect(app, &mut reading).await;
```

with:

```rust
        collect(app, &mut reading);
```

In `src/tui/mod.rs`, replace:

```rust
            if let Some(stale) = reading.take() {
                stale.abort();
            }
            reading = Some(begin(app, globals));
```

with:

```rust
            reading.cancel();
            begin(app, &mut reading, globals);
```

In `src/tui/mod.rs`, replace:

```rust
            Intent::Refresh => {
                if reading.is_none() {
                    reading = Some(begin(app, globals));
                }
            }
```

with:

```rust
            Intent::Refresh => begin(app, &mut reading, globals),
```

In `src/tui/mod.rs`, replace:

```rust
/// Starts a read, and says on the screen that one is running.
fn begin(app: &mut App, globals: &SessionOptions) -> data::Reading {
    let theme = app.theme;
```

with:

```rust
/// Starts a read, and says on the screen that one is running. Changes nothing
/// while an earlier one is on its way.
fn begin(app: &mut App, reading: &mut AsyncTask<data::Read>, globals: &SessionOptions) {
    let theme = app.theme;
    if data::start(reading, globals, theme) == TaskStart::AlreadyPending {
        return;
    }
```

In `src/tui/mod.rs`, delete:

```rust
    data::start(globals, theme)
```

In `src/tui/mod.rs`, replace:

```rust
async fn collect(app: &mut App, reading: &mut Option<data::Reading>) {
    if !reading
        .as_ref()
        .is_some_and(tokio::task::JoinHandle::is_finished)
    {
        return;
    }
    let Some(handle) = reading.take() else {
        return;
    };
    match handle.await {
        Ok(Ok((dataset, calendar, units, rule))) => {
            app.refreshed(dataset, calendar, units, rule);
        }
        Ok(Err(trouble)) => app.facts.record_trouble(&format!("{trouble:#}")),
        Err(trouble) => app
            .facts
            .record_trouble(&format!("the read stopped: {trouble}")),
    }
```

with:

```rust
fn collect(app: &mut App, reading: &mut AsyncTask<data::Read>) {
    match reading.collect() {
        TaskStatus::Finished(Ok((dataset, calendar, units, rule))) => {
            app.refreshed(dataset, calendar, units, rule);
        }
        TaskStatus::Finished(Err(trouble)) => app.facts.record_trouble(&format!("{trouble:#}")),
        TaskStatus::Failed(trouble) => app.facts.record_trouble(&stop_to_text(&trouble)),
        _ => {}
    }
}

/// Why a read broke off, in its own words and on one line.
fn stop_to_text(trouble: &TaskError) -> String {
    let words: Vec<&str> = match trouble {
        TaskError::Panicked {
            message: Some(message),
        } => message.split_whitespace().collect(),
        _ => Vec::new(),
    };
    if words.is_empty() {
        return "the read stopped without saying why".to_owned();
    }
    format!("the read stopped: {}", words.join(" "))
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib tui::`

Expected: PASS, 58 tests.

- [ ] **Step 7: Commit**

```sh
git add src/tui
git commit -m "refactor: read off the event loop with the toolkit's task and holder"
```

### Task 3: What is typed ahead

**Files:**

- Change: `src/tui/job.rs`

- [ ] **Step 1: Ask the panel, not the type**

`InputQueue` has the cases of `Exchange` in its own crate. Two tests of the
flow take their place here, and they hold for the old type and the new one.

In `src/tui/job.rs`, delete:

```rust
mod exchanges {
    //! The two bugs this type exists to prevent, and nothing else.
    //!
    //! Both were found by typing into a hosted question: characters going
    //! missing, and the panel blinking on every keypress.

    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn typed(character: char) -> Input {
        Input::Key(KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE))
    }

    fn letter(input: &Input) -> char {
        match input {
            Input::Key(key) => match key.code {
                KeyCode::Char(character) => character,
                other => panic!("{other:?}"),
            },
            Input::Pasted(text) => panic!("{text}"),
        }
    }

    /// Typing faster than the command answers must not lose characters.
    ///
    /// There is a window after every keystroke, while the command works out
    /// what to draw next, when nothing is waiting for input. Anything typed in
    /// it used to be dropped on the floor, which is why a dictated phrase
    /// arrived with letters missing.
    #[test]
    fn input_that_arrives_before_a_question_wants_it_is_kept_not_dropped() {
        let mut exchange = Exchange::default();
        // Three characters typed while the command is still thinking.
        for character in "30m".chars() {
            exchange.push(typed(character));
        }
        assert!(
            exchange.take().is_none(),
            "nothing is asking yet, so nothing is answered yet"
        );

        exchange.show(vec!["When?".to_owned()]);
        let first = exchange.take().expect("the question takes what was typed");
        assert_eq!(letter(&first), '3');

        // And the rest are still there, in order, for the frames after it.
        exchange.show(vec!["When? 3".to_owned()]);
        assert_eq!(letter(&exchange.take().expect("still queued")), '0');
        exchange.show(vec!["When? 30".to_owned()]);
        assert_eq!(letter(&exchange.take().expect("still queued")), 'm');
        exchange.show(vec!["When? 30m".to_owned()]);
        assert!(exchange.take().is_none(), "and then there are no more");
    }

    /// The panel must not blink empty between a keystroke and the redraw.
    ///
    /// Answering a question leaves nothing waiting until the command sends its
    /// next frame. Drawing from what is waiting meant drawing nothing for that
    /// moment, once per character.
    #[test]
    fn the_last_question_stays_on_screen_while_the_next_one_is_being_drawn() {
        let mut exchange = Exchange::default();
        exchange.show(vec!["When?".to_owned(), "> 30".to_owned()]);
        exchange.push(typed('m'));
        exchange.take().expect("the question takes it");

        assert_eq!(
            exchange.shown(),
            ["When?", "> 30"],
            "the question is still on the screen until the next frame replaces it"
        );
        exchange.show(vec!["When?".to_owned(), "> 30m".to_owned()]);
        assert_eq!(exchange.shown(), ["When?", "> 30m"]);
    }

    #[test]
    fn a_pasted_burst_is_one_answer_rather_than_one_per_character() {
        let mut exchange = Exchange::default();
        exchange.show(vec!["When?".to_owned()]);
        exchange.push(Input::Pasted("30 minutes ago".to_owned()));
        match exchange.take().expect("the paste answers the question") {
            Input::Pasted(text) => assert_eq!(text, "30 minutes ago"),
            Input::Key(key) => panic!("{key:?}"),
        }
        assert!(exchange.take().is_none());
    }

    #[test]
    fn nothing_has_been_asked_yet_so_there_is_nothing_to_draw() {
        assert!(Exchange::default().shown().is_empty());
    }
}

#[cfg(test)]
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(shown, ["a receipt", "", "Ready?", "> 1. Continue"]);
```

with:

```rust
        assert_eq!(shown, ["a receipt", "", "Ready?", "> 1. Continue"]);
    }

    #[test]
    fn a_question_stays_in_the_panel_until_the_next_one_replaces_it() {
        let mut job = Job::idle("A question", &lines(&["a receipt"]));
        assert_eq!(job.visible(20), ["a receipt"], "nothing was asked yet");
        job.exchange.show(lines(&["When?", "> 30"]));
        job.feed(Input::Pasted("m".into()), 0.0);
        assert!(job.exchange.take().is_some());
        assert_eq!(job.visible(20), ["a receipt", "", "When?", "> 30"]);
        job.exchange.show(Vec::new());
        assert_eq!(job.visible(20), ["a receipt"], "a frame without lines");
    }

    #[test]
    fn what_is_typed_before_a_question_answers_it_in_order() {
        let mut job = Job::idle("A question", &[]);
        for text in ["30", "m"] {
            job.feed(Input::Pasted(text.into()), 0.0);
        }
        assert!(job.exchange.take().is_none(), "nothing is asking yet");
        for expected in ["30", "m"] {
            job.exchange.show(lines(&["When?"]));
            let answer = job.exchange.take();
            assert!(matches!(answer, Some(Input::Pasted(text)) if text == expected));
        }
```

- [ ] **Step 2: Run them on the old type**

Run: `cargo test --lib tui::job`

Expected: PASS, 8 tests.

- [ ] **Step 3: Queue with the toolkit**

In `src/tui/job.rs`, delete:

```rust
use std::collections::VecDeque;
```

In `src/tui/job.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_kit::tasks::InputQueue;
```

In `src/tui/job.rs`, delete:

```rust
}

/// What is on the screen, and what has been typed at it.
///
/// Two things it exists to get right, both found by typing into a question:
///
/// - **Nothing typed is ever dropped.** There is a window after every
///   keystroke, while the command works out what to draw next, when nothing is
///   waiting for input. Anything arriving then is held until the question that
///   wants it turns up. Without that, typing faster than the command answers
///   loses characters, and a dictated phrase arrives in pieces.
/// - **The screen never blanks between the two.** Answering leaves nothing
///   waiting until the next frame arrives, so what is drawn is the last frame
///   rather than the pending one. Drawing the pending one meant drawing
///   nothing for that moment, once per character, which reads as a flicker.
#[derive(Default)]
pub struct Exchange {
    /// The last lines a question asked for, kept until the next replace them.
    shown: Vec<String>,
    /// Whether a question is waiting on an answer.
    waiting: bool,
    /// Input that arrived before the question that wants it, oldest first.
    queued: VecDeque<Input>,
}

impl Exchange {
    /// Whether somebody has pressed something that nothing has taken yet.
    ///
    /// An animation asks before drawing its next frame: a held key would
    /// otherwise stack up turns behind an animation that is still running.
    #[must_use]
    pub fn interrupted(&self) -> bool {
        !self.queued.is_empty()
    }

    /// Takes on the lines a question wants drawn.
    pub fn show(&mut self, lines: Vec<String>) {
        self.shown = lines;
        self.waiting = true;
    }

    /// Keeps input until something asks for it.
    pub fn push(&mut self, input: Input) {
        self.queued.push_back(input);
    }

    /// The answer to send back, when there is a question and something to
    /// answer it with.
    pub fn take(&mut self) -> Option<Input> {
        if !self.waiting {
            return None;
        }
        let input = self.queued.pop_front()?;
        self.waiting = false;
        Some(input)
    }

    /// The lines to draw.
    #[must_use]
    pub fn shown(&self) -> &[String] {
        &self.shown
    }
```

In `src/tui/job.rs`, replace:

```rust
    exchange: Exchange,
```

with:

```rust
    ///
    /// Nothing typed is ever dropped: what arrives before a question is held
    /// until one wants it. And the screen never blanks between the two,
    /// because the last frame stays until the next replaces it.
    exchange: InputQueue<Input, Vec<String>>,
```

In `src/tui/job.rs`, replace:

```rust
    fn create_job(
```

with:

```rust
    const fn create_job(
```

In `src/tui/job.rs`, replace:

```rust
            exchange: Exchange::default(),
```

with:

```rust
            exchange: InputQueue::new(),
```

In `src/tui/job.rs`, replace:

```rust
            Outcome::Continue(_) if self.home_requested && self.forms.is_none() => {
                self.exchange = Exchange::default();
```

with:

```rust
            Outcome::Continue(_) if self.home_requested && self.forms.is_none() => {
                self.exchange = InputQueue::new();
```

In `src/tui/job.rs`, replace:

```rust
                // before leaving, just as for a completed final submission.
                self.exchange = Exchange::default();
```

with:

```rust
                // before leaving, just as for a completed final submission.
                self.exchange = InputQueue::new();
```

In `src/tui/job.rs`, replace:

```rust
            self.exchange = Exchange::default();
```

with:

```rust
            self.exchange = InputQueue::new();
```

In `src/tui/job.rs`, replace:

```rust
                        interrupted: self.exchange.interrupted(),
```

with:

```rust
                        interrupted: self.exchange.has_input(),
```

In `src/tui/job.rs`, replace:

```rust
        let shown = self.exchange.shown();
        window(&self.output, (!shown.is_empty()).then_some(shown), height)
```

with:

```rust
        let question = self.exchange.frame().filter(|lines| !lines.is_empty());
        window(&self.output, question.map(Vec::as_slice), height)
```

- [ ] **Step 4: Run the tests**

Run: `cargo test --lib tui::job`

Expected: PASS, the same 8 tests.

- [ ] **Step 5: Commit**

```sh
git add src/tui/job.rs
git commit -m "refactor: queue what is typed ahead with the toolkit"
```

### Task 4: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/tui.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
| `tui/facts.rs` | the last reading, whether one is in flight, and what went wrong. Pure. |
| `tui/data.rs` | making a reading: no narration, no questions, off the event loop. |
```

with:

```markdown
| `tui/facts.rs` | the last reading, whether one is in flight, and what went wrong, in a holder of `avandar-tui-kit`. Pure. |
| `tui/data.rs` | making a reading: no narration, no questions, and starting one off the event loop. |
```

In `docs/architecture.md`, replace:

```markdown
| `tui/job.rs` | one command running inside the shell, and everything it has said. `Exchange` and the panel window are pure. |
```

with:

```markdown
| `tui/job.rs` | one command running inside the shell, and everything it has said. The panel window is pure, and so is the input queue, which is `avandar-tui-kit`'s. |
```

In `docs/architecture.md`, replace:

```markdown
`Exchange` in `tui/job.rs` holds the two rules that make typing into a hosted
question feel like typing: input that arrives before a question wants it is
queued rather than dropped, and the panel draws the last frame rather than the
pending one so it never blanks between a keystroke and its redraw. Both are
pure and tested; both were bugs first.
```

with:

```markdown
The input queue of `avandar-tui-kit` holds the two rules that make typing into
a hosted question feel like typing: input that arrives before a question wants
it is queued rather than dropped, and the panel draws the last frame rather
than the pending one so it never blanks between a keystroke and its redraw.
Both were bugs here first, and `tui/job.rs` tests that a hosted question keeps
them.
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. Pinned to one commit. |
```

In `docs/architecture.md`, replace:

```markdown
`tui/draw/version`, and the cancelable background request in `tui/version_task`.
The shell collects only finished tasks alongside ordinary reads. Closing or
quitting aborts the task; a fresh opening owns a fresh request. No network
```

with:

```markdown
`tui/draw/version`, and runs the request on an `AsyncTask` of
`avandar-tui-kit`, as it does an ordinary read. `tui::version::settle_check`
says what an ended request shows. The shell collects only finished tasks.
Closing or quitting aborts the task; a fresh opening owns a fresh request. No network
```

In `docs/tui.md`, replace:

```markdown
Both live in `Exchange` in `src/tui/job.rs`, which is pure and is the only
place either rule is kept.
```

with:

```markdown
Both live in the `InputQueue` of `avandar-tui-kit`, which `src/tui/job.rs`
holds for each command, and that is the only place either rule is kept.
```

In `docs/decisions.md`, replace:

```markdown
**Decision.** `Exchange` in `src/tui/job.rs` keeps input that arrives before a
question is ready for it, and the flow panel draws the last frame rather than
the one awaiting an answer.
```

with:

```markdown
**Decision.** The input queue in `src/tui/job.rs` keeps input that arrives
before a question is ready for it, and the flow panel draws the last frame
rather than the one awaiting an answer. The queue is the `InputQueue` of
`avandar-tui-kit`.
```

In `docs/decisions.md`, replace:

```markdown
`Exchange` is pure, so both rules are asserted rather than observed. That
```

with:

```markdown
The queue is pure, so both rules are asserted rather than observed. That
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** A chart is wanted that the toolkit does not have.
```

with:

```markdown
**Revisit when.** A chart is wanted that the toolkit does not have.

## Work off the event loop runs on a shared toolkit

**Decision.** A read and a version check each run on an `AsyncTask` of
`avandar-tui-kit`, the last reading lives in its `LastGood`, and what is typed
ahead of a question waits in its `InputQueue`. What a read is, that it never
asks, how a day is counted, and how a command ends stay here.

**Why.** The shell had two ways to run one thing in the background: a plain
task handle for a read, and a small type of its own for the version check, with
the rule that only one runs. The rule is the same for both, and three other
rules that were bugs here first (a failure keeps the numbers, typing ahead is
kept, the panel never blanks) hold for any terminal app.

**Consequences.** Asking for a refresh while a read is on its way leaves that
read running. A command that changed something cancels it and starts a new one,
because the old one could bring numbers from before the change. A read that
crashes says `the read stopped:` and its own reason beside the numbers, on one
line and without the runtime's words around it. An ordinary failure reads as it
did.

**Revisit when.** Two reads should run at the same time.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "version_task|Exchange" src docs/architecture.md docs/tui.md docs/decisions.md
```

Expected: everything passes, with 1,477 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say what runs off the event loop and who holds it"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
