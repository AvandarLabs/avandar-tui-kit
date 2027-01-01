# `m13-brain-background` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** What brain does beside its event loop runs on the toolkit's parts: the
watcher's debounce, the task changes, the share worker and the one-shot probes.

**Architecture:** `src/sync/watch.rs` keeps the file watcher and asks the
toolkit's `Debouncer` when a burst is over. `src/tui/task_mutation/` keeps the
requests, the dialogs and the recovery list; `JobLanes` runs the jobs in two
lanes, and `PendingChanges` holds what is shown before it is saved. A share and a
probe are the toolkit's child processes, and `src/child_process.rs` says what
brain does when one of them leaves something behind.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, `avandar-tui-kit` with
`process` and `tasks`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-tasks`, brain's adoption](../specs/avandar-tui-tasks.md#brain-in-m13-brain-background),
[jobs](../specs/avandar-tui-tasks.md#jobs),
[processes](../specs/avandar-tui-tasks.md#process),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

Follow the [Brain checks](README.md#brain-checks) in the plan index first.

`m13-brain-documents` is on brain's `main`, and both `m6-tasks-process` and
`m6-tasks-reaping` (ATK-34) must be on the toolkit's `main`. Before starting,
check the toolkit revision being pinned for the passing Unix regression
`abandoned_runs_collect_once_when_listing_is_unavailable` and its
`docs/tasks.md` explanation. A tasks feature alone is insufficient.
A returned `CleanupIncomplete` with `Unknown` stays an uncertain outcome
even if the abandoned run later releases its direct child. Preserve
the existing error reporting and never replay a mutation on that basis.

```sh
ls src/clipboard/tests.rs src/tui/app_brain/tests/sync_log.rs
curl -s https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-kit/Cargo.toml | grep -E '^(process|tasks) = '
```

Expected: both files, and one line each for `process` and `tasks`.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The umbrella re-exports the tasks crate flat, as `avandar_tui_kit::tasks`, processes included | `docs/tasks.md` in the toolkit | Change the `use` lines |
| `CancelToken` has `new`, `cancel`, `is_cancelled`, `Clone` and `Default`, as brain's own has | `cargo doc -p avandar-tui-tasks` | Keep brain's token, and cancel the toolkit's from it |
| `JobId` and the fields of `JobRequest` are private | The same | `JobIds` in the tests can go |
| A child whose output something else holds open is waited for as long as `stream_grace` says, and `timeout` ends the run before that | The two probe tests about a program's child that holds its output, in Task 4 | The fix is a slice in the toolkit |

## Interfaces

### Consumes

From `avandar_tui_kit::tasks`:

```rust
Debouncer::new(Duration), record_event(now), tick(now, |..| ..) -> DebounceOutcome, next_deadline()
JobLanes::<TaskLane, TaskUuid, TaskJob, Response>::new(JobSettings, worker)
JobLanes::{start(JobRequest) -> JobStart, collect() -> Option<JobSettlement<Response>>, num_holding_quit()}
JobRequest::new(lane, work).with_target(target).holding_quit()
JobMode::{Run, Reconcile}, JobStart::{Accepted(JobId), DuplicateTarget(JobId)}
JobSettlement { id, is_reconciled, result: Result<Response, _> }
PendingChanges::<TaskChange>, JobId
Process::spawn(Command, ProcessSettings, now) -> Result<Process, ProcessError>
Process::{poll(now) -> ProcessReport, child_pid()}
run_process(Command, ProcessSettings, &CancelToken) -> Result<ProcessOutput, ProcessError>
ProcessSettings { stdin, stderr, output_limit, overflow, timeout, stream_grace, .. }
ProcessError::CleanupIncomplete { left, run }, CancelToken
```

### Produces

```rust
// inside brain
crate::child_process::answer_despite_cleanup(
    name: &str,
    result: Result<ProcessOutput, ProcessError>,
) -> Result<ProcessOutput, ProcessError>;

pub(crate) struct TaskJob { pub(crate) context: CommandContext, pub(crate) request: Request }
impl TaskJob { pub(crate) const fn is_change(&self) -> bool; }
pub(crate) trait RemovalService {
    fn start(&mut self, job: TaskJob) -> JobStart;
    fn collect(&mut self) -> Option<JobSettlement<Response>>;
    fn num_changes(&self) -> usize;
}
pub(crate) struct JobIds;                                      // tests only
```

`sync::watch::Debouncer`, `WorkerLane`, `projection::Effects`,
`command_probe::budget::CancelToken` as a type of brain's own, and the one-shot
half of `command_probe/io.rs` are gone.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/child_process.rs` | create | What brain does with a run that left something behind |
| `src/tui/task_mutation/worker/tests.rs` | create | The lanes with brain's own work in them |
| `src/sync/watch.rs`, `src/sync/watch/tests.rs` | change | The watcher around the toolkit's `Debouncer` |
| `src/tui/task_mutation/{worker,coordinator,projection}.rs` | change | Jobs, their recovery, and what is shown before it is saved |
| `src/tui/task_removal/{mod,state,worker,render_tests}.rs`, `src/tui/state/services/removal.rs`, `src/tui/state/tasks.rs`, `src/tui/state/tasks/mutation.rs` | change | The callers of the jobs |
| `src/tui/share/worker.rs` | change | The share's child process |
| `src/agent/command_probe.rs`, `src/agent/command_probe/{budget,io}.rs` | change | One-shot probes. The child brain talks to line by line stays. |
| `src/tui/app_brain/receiver/launch/preparing.rs`, `src/tui/app_manual_session/pending.rs`, `src/tui/app_brain/tests/manual_session/reopen.rs` | change | How long a test waits for a whole launch |
| `src/tui/app_brain/tests/native_task_removal.rs`, `native_task_removal_hotkey.rs`, `native_task_removal_worker.rs`, `task_mutation_settlement.rs`, `task_mutation_snapshots.rs` | change | The stand-ins for the worker |
| `tests/tui_state_aggregates_architecture/support/constants.rs` | change | The guard knows the field by its new name |
| `src/lib.rs`, `Cargo.toml`, `Cargo.lock` | change | The new module and the features |
| `docs/architecture.md`, `docs/decisions.md` | change | The four parts |

No file is deleted. What becomes of the tests that go: the 4 about the debounce
and 2 of the 3 about pending changes describe parts the toolkit has now, with its
own tests for each. The third about pending changes and the one about the order
of the jobs are rewritten on the new types.

## Rules for this slice

- Every commit bumps brain's patch version, as its `AGENTS.md` asks.
- A job whose worker died is checked once and never repeated. Task 2 has a test
  that fails if it is.
- Changes and previews keep a queue each, as today: a preview answers while a
  change waits for a sync.
- A probe's answer counts only when it is whole. An output that something the
  program started still holds open keeps the stage's whole time, as today, and
  then the probe has timed out.
- Nothing changes for a person, except that a share that cannot be started or
  followed says why.
- Do not run `cargo fmt` over the repository: many files of `main` are not in
  rustfmt's form. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: The watcher's debounce

**Files:** Change `src/sync/watch.rs`, `src/sync/watch/tests.rs`, `Cargo.toml` and
two docs.

- [ ] **Step 1: Add the toolkit's `tasks` and `process`**

`TOOLKIT_REV` is the toolkit's newest commit on `main`.

```sh
export TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}(", features = \[[^\]]*)"pty"([^\]]*)"term"/$1$ENV{TOOLKIT_REV}$2"process", "pty"$3"tasks", "term"/' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git diff --stat Cargo.lock
```

Expected: `Cargo.lock` gains `avandar-tui-tasks`.

- [ ] **Step 2: Ask the toolkit when a burst is over**

The tests of the watcher's own loops stay.

In `src/sync/watch.rs`, replace:

```rust
//! A **pure** debounce state machine + a path-relevance predicate, plus the thin
//! `notify` shell that feeds them. The watcher thread runs in-process for the
```

with:

```rust
//! A path-relevance predicate, plus the thin `notify` shell that feeds it and
//! the toolkit's clock-injected `Debouncer`. The watcher thread runs in-process for the
```

In `src/sync/watch.rs`, replace:

```rust

use notify::{RecursiveMode, Watcher};
```

with:

```rust

use avandar_tui_kit::tasks::{DebounceOutcome, Debouncer};
use notify::{RecursiveMode, Watcher};
```

In `src/sync/watch.rs`, delete:

```rust

/// Coalesces a stream of filesystem events into "fire once things go quiet"
/// decisions. Pure: `now` is injected, so it tests without sleeps or a clock.
pub struct Debouncer {
    window: Duration,
    deadline: Option<Instant>,
}

impl Debouncer {
    #[must_use]
    pub fn new(window: Duration) -> Self {
        Self {
            window,
            deadline: None,
        }
    }

    /// A relevant event arrived: (re)arm the quiescence timer.
    pub fn on_event(&mut self, now: Instant) {
        self.deadline = Some(now + self.window);
    }

    /// How long until a fire is due, or `None` when disarmed. `Some(0)` means
    /// "fire now" — the watcher loop uses this as its `recv_timeout`.
    #[must_use]
    pub fn time_until_fire(&self, now: Instant) -> Option<Duration> {
        self.deadline.map(|d| d.saturating_duration_since(now))
    }

    /// Fire iff the quiescence window has elapsed; disarms on fire.
    pub fn poll(&mut self, now: Instant) -> bool {
        match self.deadline {
            Some(d) if now >= d => {
                self.deadline = None;
                true
            }
            _ => false,
        }
    }
}
```

In `src/sync/watch.rs`, replace:

```rust
        let received = debouncer.time_until_fire(now()).map_or_else(
            || rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            |wait| rx.recv_timeout(wait),
```

with:

```rust
        let received = debouncer.next_deadline().map_or_else(
            || rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            |deadline| rx.recv_timeout(deadline.saturating_duration_since(now())),
```

In `src/sync/watch.rs`, replace:

```rust
                    debouncer.on_event(now());
```

with:

```rust
                    debouncer.record_event(now());
```

In `src/sync/watch.rs`, replace:

```rust
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if debouncer.poll(now()) {
```

with:

```rust
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if debouncer.tick(now()) == DebounceOutcome::Settled {
```

In `src/sync/watch.rs`, replace:

```rust
            Ok(WatchInput::Poll) => {
                if debouncer.poll(now()) {
```

with:

```rust
            Ok(WatchInput::Poll) => {
                if debouncer.tick(now()) == DebounceOutcome::Settled {
```

In `src/sync/watch.rs`, replace:

```rust
/// The one relevant IO/thread shell over the pure `Debouncer` +
```

with:

```rust
/// The one relevant IO/thread shell over the `Debouncer` +
```

In `src/sync/watch/tests.rs`, delete:

```rust

#[test]
fn disarmed_debouncer_never_fires() {
    let mut d = Debouncer::new(Duration::from_secs(3));
    assert!(!d.poll(Instant::now()));
    assert_eq!(d.time_until_fire(Instant::now()), None);
}

#[test]
fn fires_once_after_the_window_then_disarms() {
    let t0 = Instant::now();
    let mut d = Debouncer::new(Duration::from_secs(3));
    d.on_event(t0);
    assert!(!d.poll(t0 + Duration::from_secs(1)), "not yet quiet");
    assert!(d.poll(t0 + Duration::from_secs(3)), "fires at the window");
    assert!(
        !d.poll(t0 + Duration::from_secs(4)),
        "disarmed after firing"
    );
}

#[test]
fn a_burst_coalesces_into_a_single_fire() {
    let t0 = Instant::now();
    let mut d = Debouncer::new(Duration::from_secs(3));
    d.on_event(t0);
    d.on_event(t0 + Duration::from_secs(1)); // re-arms → deadline = t0+4s
    d.on_event(t0 + Duration::from_secs(2)); // re-arms → deadline = t0+5s
    assert!(
        !d.poll(t0 + Duration::from_secs(4)),
        "still within the extended window"
    );
    assert!(
        d.poll(t0 + Duration::from_secs(5)),
        "one fire once the burst settles"
    );
    assert!(!d.poll(t0 + Duration::from_secs(6)));
}

#[test]
fn time_until_fire_counts_down() {
    let t0 = Instant::now();
    let mut d = Debouncer::new(Duration::from_secs(3));
    d.on_event(t0);
    assert_eq!(d.time_until_fire(t0), Some(Duration::from_secs(3)));
    assert_eq!(
        d.time_until_fire(t0 + Duration::from_secs(3)),
        Some(Duration::ZERO)
    );
}
```

- [ ] **Step 3: Run the tests**

Run: `cargo test --profile fast-test --lib -- sync::watch`

Expected: PASS.

- [ ] **Step 4: Update the docs**

In `docs/architecture.md`, replace:

```markdown
  `document`, `widgets`): borrows the terminal and gives it back, also after a crash,
  reads directories, matches names, runs each agent in a pane, knows how each agent is
  started and typed to and which of its sessions can be resumed, reads and shows logs,
  copies, finds links and opens files, and holds the parts of the screen that are not
  about brain: roles, widths and wrapping. It is built on
```

with:

```markdown
  `document`, `process`, `tasks`, `widgets`): borrows the terminal and gives it back, also
  after a crash, reads directories, matches names, runs each agent in a pane, knows how
  each agent is started and typed to and which of its sessions can be resumed, reads and
  shows logs, copies, finds links and opens files, runs what happens beside the event
  loop, and holds the parts of the screen that are not about brain: roles, widths and
  wrapping. It is built on
```

In `docs/architecture.md`, replace:

```markdown
  watcher integration test. All decision logic remains in the pure,
  clock-injected `watch::Debouncer`, so we depend on neither
```

with:

```markdown
  watcher integration test. When a burst is over is decided by the toolkit's
  clock-injected `Debouncer`, so we depend on neither
```

In `docs/decisions.md`, replace:

```markdown
pretending an unreliable native watcher is active. We still keep the
three-second burst debounce in our own tested pure `Debouncer`, and depend on
```

with:

```markdown
pretending an unreliable native watcher is active. The three-second burst
debounce is the toolkit's tested pure `Debouncer`, and we depend on
```

- [ ] **Step 5: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "refactor: debounce the watcher with the toolkit (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: Task changes run in the toolkit's lanes

**Files:** Create `src/tui/task_mutation/worker/tests.rs`. Change
`src/tui/task_mutation/worker.rs`, `src/tui/task_mutation/coordinator.rs`,
`src/tui/task_mutation/projection.rs`, `src/tui/task_removal/mod.rs`,
`src/tui/task_removal/state.rs`, `src/tui/task_removal/worker.rs`,
`src/tui/task_removal/render_tests.rs`, `src/tui/state/services/removal.rs`,
`src/tui/state/tasks.rs`, `src/tui/state/tasks/mutation.rs`, the five test files
under `src/tui/app_brain/tests/`,
`tests/tui_state_aggregates_architecture/support/constants.rs` and two docs.

- [ ] **Step 1: Write the failing tests**

They move to a file of their own. The first one lets a worker die after it saved:
the job must settle from what the files say, and must not run again.

Create `src/tui/task_mutation/worker/tests.rs`:

```rust
use super::*;
use crate::tasks::{
    identity::{CsvKind, legacy_task_uuid},
    removal::model::Identity,
    store_lock::TaskStoreOwner,
};
use crate::workspace::{RegistryStore, WorkspaceContext, WorkspaceId, WorkspaceName};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const HEADER: &str = "task_id,task_name,task_type,status,priority,due_date,hard_deadline,\
start_date,assignee,see_also,notes,project,energy_level,context,estimated_duration,\
blocked_by,defer_count,created_date,completed_date,last_touched,linear_issue";

/// A workspace with one task that is not done.
fn create_context(home: &std::path::Path) -> CommandContext {
    let root = home.join("workspace");
    std::fs::create_dir_all(root.join("tasks")).unwrap();
    let empty_columns = ",".repeat(17);
    std::fs::write(
        root.join("tasks/tasks.csv"),
        format!("{HEADER}\nT1,Example,task,not_started{empty_columns}\n"),
    )
    .unwrap();
    let workspace = WorkspaceContext::new(
        home,
        WorkspaceId::parse("e806258e-491a-436d-9db4-a5ca9903e0d4").unwrap(),
        WorkspaceName::parse("example").unwrap(),
        &root,
        "member",
        home,
    )
    .unwrap();
    CommandContext::for_test(
        std::sync::Arc::new(workspace),
        RegistryStore::from_path(home.join("env.json")),
        "member",
    )
}

fn completion(context: &CommandContext) -> Request {
    Request::Complete {
        identity: Identity {
            csv: CsvKind::Tasks,
            task_uuid: legacy_task_uuid(context.workspace.id(), CsvKind::Tasks, "T1"),
            task_id: "T1".into(),
            task_name: "Example".into(),
        },
        today: chrono::Local::now().date_naive(),
    }
}

fn preview() -> Request {
    Request::Preview {
        targets: vec!["T1".into()],
        options: Options::default(),
        today: chrono::Local::now().date_naive(),
    }
}

fn start(service: &mut NativeService, context: &CommandContext, request: Request) -> JobId {
    let context = context.clone();
    let JobStart::Accepted(id) = service.start(TaskJob { context, request }) else {
        panic!("nothing else works on this");
    };
    id
}

fn collect(service: &mut NativeService) -> JobSettlement<Response> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(settlement) = service.collect() {
            return settlement;
        }
        assert!(Instant::now() < deadline, "the job did not settle");
        std::thread::yield_now();
    }
}

#[test]
fn a_change_whose_worker_dies_is_checked_and_never_repeated() {
    static NUM_RUNS: AtomicUsize = AtomicUsize::new(0);
    let home = tempfile::tempdir().unwrap();
    let context = create_context(home.path());
    let mut service = NativeService::with_worker(|job, mode| match mode {
        JobMode::Run => {
            NUM_RUNS.fetch_add(1, Ordering::SeqCst);
            let _ = super::super::native::execute(&job.context, job.request);
            panic!("the worker dies after it saved");
        }
        JobMode::Reconcile => super::super::native::reconcile(&job.context, &job.request),
    });

    let id = start(&mut service, &context, completion(&context));
    let settlement = collect(&mut service);

    assert_eq!(settlement.id, id);
    assert!(settlement.is_reconciled);
    assert_eq!(NUM_RUNS.load(Ordering::SeqCst), 1);
    let Ok(Response::Settled(response, rows)) = settlement.result else {
        panic!("the saved rows are the evidence");
    };
    let (tasks, _) = rows.unwrap();
    assert!(tasks[0].is_done());
    assert!(matches!(*response, Response::Warning(response, _)
        if matches!(*response, Response::Complete(Ok(_)))));
}

#[test]
fn a_task_is_completed_by_one_job_at_a_time() {
    let home = tempfile::tempdir().unwrap();
    let context = create_context(home.path());
    let owner = TaskStoreOwner::acquire(&context.workspace).unwrap();
    let mut service = NativeService::default();
    let id = start(&mut service, &context, completion(&context));

    let second = service.start(TaskJob {
        context: context.clone(),
        request: completion(&context),
    });
    assert_eq!(second, JobStart::DuplicateTarget(id));
    assert_eq!(service.num_changes(), 1);

    drop(owner);
    assert_eq!(collect(&mut service).id, id);
    assert_eq!(service.num_changes(), 0);
}

#[test]
fn previews_and_changes_each_settle_in_their_own_order() {
    let home = tempfile::tempdir().unwrap();
    let context = create_context(home.path());
    let mut service = NativeService::default();
    let requests = [
        preview(),
        preview(),
        Request::Status("absent".into()),
        Request::Resume("absent".into()),
        Request::Abandon("absent".into()),
        preview(),
    ];
    let is_preview = requests
        .iter()
        .map(|request| matches!(request, Request::Preview { .. }))
        .collect::<Vec<_>>();
    let ids = requests.map(|request| start(&mut service, &context, request));
    let settled: Vec<JobId> = ids.iter().map(|_| collect(&mut service).id).collect();

    for of_previews in [true, false] {
        let in_lane = |id: &JobId| {
            let index = ids.iter().position(|other| other == id).unwrap();
            is_preview[index] == of_previews
        };
        let expected: Vec<JobId> = ids.iter().copied().filter(in_lane).collect();
        let found: Vec<JobId> = settled.iter().copied().filter(in_lane).collect();
        assert_eq!(found, expected);
    }
}
```

In `src/tui/task_mutation/worker.rs`, replace:

```rust
mod tests {
    use super::*;
    #[test]
    fn native_task_removal_worker_bounds_inflight_work_and_preserves_fifo_requests() {
        use crate::workspace::{RegistryStore, WorkspaceContext, WorkspaceId, WorkspaceName};
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("workspace");
        std::fs::create_dir_all(root.join("tasks")).unwrap();
        std::fs::write(
            root.join("tasks/tasks.csv"),
            "task_id,task_name\nT1,Example\n",
        )
        .unwrap();
        let workspace = WorkspaceContext::new(
            temporary.path(),
            WorkspaceId::parse("e806258e-491a-436d-9db4-a5ca9903e0d4").unwrap(),
            WorkspaceName::parse("example").unwrap(),
            &root,
            "member",
            temporary.path(),
        )
        .unwrap();
        let context = CommandContext::for_test(
            std::sync::Arc::new(workspace),
            RegistryStore::from_path(temporary.path().join("env.json")),
            "member",
        );
        let plan = crate::tasks::removal::preview(
            &context,
            &["T1".into()],
            Options::default(),
            chrono::Local::now().date_naive(),
        )
        .unwrap();
        let owner = crate::tasks::store_lock::TaskStoreOwner::acquire(&context.workspace).unwrap();
        let mut service = NativeService::default();
        for generation in 1..=3 {
            service.start(
                context.clone(),
                generation,
                Request::Preview {
                    targets: vec!["T1".into()],
                    options: Options::default(),
                    today: chrono::Local::now().date_naive(),
                },
            );
        }
        service.start(context.clone(), 4, Request::Status("absent".into()));
        service.start(context.clone(), 5, Request::Resume("absent".into()));
        service.start(context.clone(), 6, Request::Abandon("absent".into()));
        service.start(
            context.clone(),
            7,
            Request::Apply {
                operation_id: uuid::Uuid::new_v4().to_string(),
                expected: plan.fingerprint.clone(),
                plan: Box::new(plan),
                today: chrono::Local::now().date_naive(),
            },
        );
        for generation in 8..=9 {
            service.start(
                context.clone(),
                generation,
                Request::Preview {
                    targets: vec!["T1".into()],
                    options: Options::default(),
                    today: chrono::Local::now().date_naive(),
                },
            );
        }
        let in_flight = service.previews.pending.len() + service.mutations.pending.len();
        drop(owner);
        assert_eq!(in_flight, 2, "each lane has at most one active worker");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut generations = Vec::new();
        while generations.len() < 9 {
            if let Some((generation, _)) = service.poll() {
                generations.push(generation);
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(
            generations
                .iter()
                .copied()
                .filter(|id| matches!(id, 1..=3 | 8..=9))
                .collect::<Vec<_>>(),
            [1, 2, 3, 8, 9]
        );
        assert_eq!(
            generations
                .into_iter()
                .filter(|id| matches!(id, 4..=7))
                .collect::<Vec<_>>(),
            [4, 5, 6, 7]
        );
    }
}
```

with:

```rust
mod tests;
```

- [ ] **Step 2: Run them**

Run: `cargo test --profile fast-test --lib -- task_mutation`

Expected: FAIL to compile, with `TaskJob` and `with_worker` among the names that
are not found.

- [ ] **Step 3: Run the jobs in lanes**

Replace all of `src/tui/task_mutation/worker.rs` with:

```rust
//! Native IO boundary. Workers own only a pinned command context.
use crate::{
    tasks::{
        identity::TaskUuid,
        removal::{
            model::{Options, Problem, RemovalPlan},
            operations::{Operation, Receipt},
        },
    },
    workspace::CommandContext,
};
#[cfg(test)]
use avandar_tui_kit::tasks::JobId;
use avandar_tui_kit::tasks::{JobLanes, JobMode, JobRequest, JobSettings, JobSettlement, JobStart};
use chrono::NaiveDate;

#[derive(Clone)]
pub(crate) enum Request {
    Refresh,
    Preview {
        targets: Vec<String>,
        options: Options,
        today: NaiveDate,
    },
    Apply {
        operation_id: String,
        plan: Box<RemovalPlan>,
        expected: String,
        today: NaiveDate,
    },
    Complete {
        identity: crate::tasks::removal::model::Identity,
        today: NaiveDate,
    },
    Status(String),
    Resume(String),
    Abandon(String),
}
pub(crate) enum Response {
    Refreshed,
    Complete(Result<crate::tasks::complete::CompletionResult, String>),
    Settled(Box<Self>, Result<super::Rows, String>),
    Disconnected,
    Warning(Box<Self>, String),
    Preview(Result<RemovalPlan, Problem>),
    Receipt(Result<Receipt, Problem>),
    Operation(Result<Box<Operation>, Problem>),
}

/// The queues task changes run in. Lanes run side by side, and changes settle
/// before previews.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TaskLane {
    Changes,
    Previews,
}

/// A request with the context its worker owns.
#[derive(Clone)]
pub(crate) struct TaskJob {
    pub(crate) context: CommandContext,
    pub(crate) request: Request,
}

impl TaskJob {
    /// Whether this may change what is saved, so that quitting waits for it.
    pub(crate) const fn is_change(&self) -> bool {
        !matches!(
            self.request,
            Request::Preview { .. } | Request::Status(_) | Request::Refresh
        )
    }

    fn into_job_request(self) -> JobRequest<TaskLane, TaskUuid, Self> {
        let lane = match self.request {
            Request::Preview { .. } => TaskLane::Previews,
            _ => TaskLane::Changes,
        };
        // One completion per task at a time.
        let target = match &self.request {
            Request::Complete { identity, .. } => Some(identity.task_uuid),
            _ => None,
        };
        let is_change = self.is_change();
        let mut request = JobRequest::new(lane, self);
        if let Some(target) = target {
            request = request.with_target(target);
        }
        if is_change {
            request = request.holding_quit();
        }
        request
    }
}

/// Runs task jobs away from the event loop. Tests put their own in its place.
pub(crate) trait RemovalService {
    fn start(&mut self, job: TaskJob) -> JobStart;
    fn collect(&mut self) -> Option<JobSettlement<Response>>;
    /// Unsettled jobs that change something.
    fn num_changes(&self) -> usize;
}

pub(crate) struct NativeService(JobLanes<TaskLane, TaskUuid, TaskJob, Response>);

impl Default for NativeService {
    fn default() -> Self {
        Self::with_worker(|job, mode| match mode {
            JobMode::Run => super::native::execute(&job.context, job.request),
            JobMode::Reconcile => super::native::reconcile(&job.context, &job.request),
        })
    }
}

impl NativeService {
    fn with_worker(worker: impl Fn(TaskJob, JobMode) -> Response + Send + Sync + 'static) -> Self {
        Self(JobLanes::new(JobSettings::default(), move |job, mode| {
            if mode == JobMode::Reconcile {
                crate::logging::log(
                    "task mutation worker died; checking what it saved without repeating it",
                );
            }
            worker(job, mode)
        }))
    }
}

impl RemovalService for NativeService {
    fn start(&mut self, job: TaskJob) -> JobStart {
        self.0.start(job.into_job_request())
    }

    fn collect(&mut self) -> Option<JobSettlement<Response>> {
        self.0.collect()
    }

    fn num_changes(&self) -> usize {
        self.0.num_holding_quit()
    }
}

/// Job ids for tests that settle the jobs themselves.
#[cfg(test)]
pub(crate) struct JobIds(JobLanes<(), (), (), ()>);

#[cfg(test)]
impl JobIds {
    pub(crate) fn new() -> Self {
        Self(JobLanes::new(JobSettings::default(), |(), _| ()))
    }

    pub(crate) fn next(&mut self) -> JobId {
        let (JobStart::Accepted(id) | JobStart::DuplicateTarget(id)) =
            self.0.start(JobRequest::new((), ()));
        id
    }
}

#[cfg(test)]
mod tests;
```


In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
use super::worker::{NativeService, RemovalService, Request, Response};
```

with:

```rust
use super::worker::{NativeService, RemovalService, Request, Response, TaskJob};
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
};
```

with:

```rust
};
use avandar_tui_kit::tasks::{JobId, JobStart};
```

In `src/tui/task_mutation/coordinator.rs`, delete:

```rust
    accepted: bool,
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
    next_id: u64,
    completions: BTreeMap<u64, crate::tasks::identity::TaskUuid>,
    jobs: BTreeMap<u64, Settlement>,
    refresh_pending: Option<u64>,
    recovery: BTreeMap<u64, RemovalState>,
```

with:

```rust
    jobs: BTreeMap<JobId, Settlement>,
    refresh_pending: Option<JobId>,
    recovery: BTreeMap<JobId, RemovalState>,
```

In `src/tui/task_mutation/coordinator.rs`, delete:

```rust
            next_id: 0,
            completions: BTreeMap::new(),
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
        self.jobs.values().filter(|job| job.accepted).count()
```

with:

```rust
        self.service.num_changes()
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
    }
    pub(crate) fn start_completion(
```

with:

```rust
    }
    /// `None` when the task is being completed already.
    pub(crate) fn start_completion(
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
    ) -> Option<u64> {
        let Request::Complete { identity, .. } = &request else {
            return None;
        };
        if self
            .completions
            .values()
            .any(|uuid| *uuid == identity.task_uuid)
        {
            return None;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.completions.insert(id, identity.task_uuid);
```

with:

```rust
    ) -> Option<JobId> {
        let JobStart::Accepted(id) = self.service.start(TaskJob { context, request }) else {
            return None;
        };
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
                accepted: true,
            },
        );
        self.service.start(context, id, request);
```

with:

```rust
            },
        );
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
        self.next_id += 1;
        state.generation = self.next_id;
        let accepted = !matches!(
            request,
            Request::Preview { .. } | Request::Status(_) | Request::Refresh
        );
```

with:

```rust
        let preallocated_apply = matches!(request, Request::Apply { .. });
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
        self.jobs.insert(
            state.generation,
```

with:

```rust
        // Only a completion names a target, so both of these are this job.
        let (JobStart::Accepted(id) | JobStart::DuplicateTarget(id)) =
            self.service.start(TaskJob { context, request });
        state.job = Some(id);
        self.jobs.insert(
            id,
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
                preallocated_apply: matches!(request, Request::Apply { .. }),
                accepted,
            },
        );
        self.service.start(context, state.generation, request);
```

with:

```rust
                preallocated_apply,
            },
        );
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
        }
        self.next_id += 1;
        let id = self.next_id;
        self.refresh_pending = Some(id);
```

with:

```rust
        }
        let request = Request::Refresh;
        let (JobStart::Accepted(id) | JobStart::DuplicateTarget(id)) =
            self.service.start(TaskJob { context, request });
        self.refresh_pending = Some(id);
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
                accepted: false,
            },
        );
        self.service.start(context, id, Request::Refresh);
    }
    pub(crate) fn poll(&mut self) -> Option<(u64, Settlement, Response)> {
        while let Some((id, response)) = self.service.poll() {
            self.completions.remove(&id);
```

with:

```rust
            },
        );
    }
    pub(crate) fn poll(&mut self) -> Option<(JobId, Settlement, Response)> {
        while let Some(settlement) = self.service.collect() {
            let id = settlement.id;
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
            }
            if let Some(job) = self.jobs.remove(&id) {
```

with:

```rust
            }
            let response = settlement.result.unwrap_or_else(|error| {
                crate::logging::log(format!("task mutation outcome unknown: {error}"));
                Response::Disconnected
            });
            if let Some(job) = self.jobs.remove(&id) {
```

In `src/tui/task_mutation/coordinator.rs`, replace:

```rust
        if state.operation_id.is_some() {
            self.recovery.insert(state.generation, state);
```

with:

```rust
        if let Some(job) = state.job.filter(|_| state.operation_id.is_some()) {
            self.recovery.insert(job, state);
```

Replace all of `src/tui/task_mutation/projection.rs` with:

```rust
//! What a pending completion or removal does to the authoritative rows.
use crate::tasks::{identity::CsvKind, removal::model::Identity, task::Task};
use avandar_tui_kit::tasks::PendingChanges;
use chrono::NaiveDate;

#[derive(Clone, Copy)]
pub(crate) enum Change {
    Complete(NaiveDate),
    Remove,
}

/// What one job changes, shown before it is saved.
#[derive(Clone)]
pub(crate) struct TaskChange {
    pub(crate) targets: Vec<Identity>,
    pub(crate) change: Change,
}

impl TaskChange {
    fn apply(&self, kind: CsvKind, rows: &mut Vec<Task>) {
        for target in self.targets.iter().filter(|target| target.csv == kind) {
            let is_target = |row: &Task| row.task_uuid == Some(target.task_uuid);
            match self.change {
                Change::Remove => rows.retain(|row| !is_target(row)),
                Change::Complete(date) => {
                    if let Some(row) = rows.iter_mut().find(|row| is_target(row)) {
                        row.status = "done".into();
                        row.completed_date = Some(date);
                        row.last_touched = Some(date);
                    }
                }
            }
        }
    }
}

/// The rows of `kind` as they look with every pending change.
pub(crate) fn project(
    changes: &PendingChanges<TaskChange>,
    kind: CsvKind,
    rows: &[Task],
) -> Vec<Task> {
    changes.apply_to(rows.to_vec(), |mut rows, change| {
        change.apply(kind, &mut rows);
        rows
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{
        identity::{CsvKind, TaskUuid},
        removal::model::Identity,
        task::test_task,
    };
    use crate::tui::task_mutation::worker::JobIds;
    #[test]
    fn settling_one_change_keeps_the_others_and_what_a_sync_edited() {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 10, 22).unwrap();
        let mut a = test_task("T1", "not_started");
        a.task_uuid = Some(TaskUuid::new());
        let mut b = test_task("T2", "not_started");
        b.task_uuid = Some(TaskUuid::new());
        let identity = |task: &crate::tasks::task::Task| Identity {
            csv: CsvKind::Tasks,
            task_uuid: task.task_uuid.unwrap(),
            task_id: task.id.clone(),
            task_name: task.name.clone(),
        };
        let mut ids = JobIds::new();
        let (completing, removing) = (ids.next(), ids.next());
        let mut changes = PendingChanges::new();
        let complete = TaskChange {
            targets: vec![identity(&a)],
            change: Change::Complete(date),
        };
        let remove = TaskChange {
            targets: vec![identity(&b)],
            change: Change::Remove,
        };
        changes.insert(completing, complete);
        changes.insert(removing, remove);
        a.name = "Edited by sync".into();
        let base = vec![a, b];

        let rows = project(&changes, CsvKind::Tasks, &base);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "done");
        assert_eq!(rows[0].completed_date, Some(date));
        assert_eq!(project(&changes, CsvKind::Habits, &base).len(), 2);

        changes.roll_back(completing);
        changes.confirm(removing);
        let rows = project(&changes, CsvKind::Tasks, &base);
        assert_eq!(rows.len(), 1, "a saved removal survives a stale refresh");
        assert_eq!(rows[0].status, "not_started");
        assert_eq!(rows[0].name, "Edited by sync");
    }
}
```


In `src/tui/state/services/removal.rs`, replace:

```rust
};
```

with:

```rust
};
use avandar_tui_kit::tasks::JobId;
```

In `src/tui/state/services/removal.rs`, replace:

```rust
    ) -> Option<u64> {
```

with:

```rust
    ) -> Option<JobId> {
```

In `src/tui/state/services/removal.rs`, replace:

```rust
    ) -> Option<(u64, crate::tui::task_mutation::Settlement, Response)> {
```

with:

```rust
    ) -> Option<(JobId, crate::tui::task_mutation::Settlement, Response)> {
```

In `src/tui/state/tasks.rs`, replace:

```rust

use avandar_tui_kit::widgets::command::VimGrammar;
```

with:

```rust

use avandar_tui_kit::tasks::PendingChanges;
use avandar_tui_kit::widgets::command::VimGrammar;
```

In `src/tui/state/tasks.rs`, replace:

```rust
use crate::tui::keymap::create_task_movement;
```

with:

```rust
use crate::tui::keymap::create_task_movement;
use crate::tui::task_mutation::projection::TaskChange;
```

In `src/tui/state/tasks.rs`, replace:

```rust
    effects: crate::tui::task_mutation::projection::Effects,
```

with:

```rust
    pending_changes: PendingChanges<TaskChange>,
```

In `src/tui/state/tasks.rs`, replace:

```rust
            effects: crate::tui::task_mutation::projection::Effects::default(),
```

with:

```rust
            pending_changes: PendingChanges::new(),
```

In `src/tui/state/tasks.rs`, replace:

```rust
        self.effects.observe_refresh();
```

with:

```rust
        self.pending_changes.observe_reload();
```

In `src/tui/state/tasks/mutation.rs`, replace:

```rust
    tui::task_mutation::projection::Change,
    workspace::WorkspaceId,
};
```

with:

```rust
    tui::task_mutation::projection::{Change, TaskChange, project},
    workspace::WorkspaceId,
};
use avandar_tui_kit::tasks::JobId;
```

In `src/tui/state/tasks/mutation.rs`, replace:

```rust
        through: u64,
```

with:

```rust
        through: JobId,
```

In `src/tui/state/tasks/mutation.rs`, replace:

```rust
        self.effects.observe_snapshot(through);
```

with:

```rust
        self.pending_changes.observe_snapshot(through);
```

In `src/tui/state/tasks/mutation.rs`, replace:

```rust
    pub(crate) fn project_task_change(&mut self, job: u64, targets: Vec<Identity>, change: Change) {
        self.effects.insert(job, targets, change);
        self.project_changes();
    }
    pub(crate) fn mark_task_change_uncertain(&mut self, job: u64) {
        self.effects.uncertain(job);
        self.project_changes();
    }
    pub(crate) fn settle_task_change(&mut self, job: u64, committed: bool) {
        self.effects.settle(job, committed);
```

with:

```rust
    pub(crate) fn project_task_change(
        &mut self,
        job: JobId,
        targets: Vec<Identity>,
        change: Change,
    ) {
        self.pending_changes
            .insert(job, TaskChange { targets, change });
        self.project_changes();
    }
    pub(crate) fn mark_task_change_uncertain(&mut self, job: JobId) {
        self.pending_changes.mark_uncertain(job);
        self.project_changes();
    }
    pub(crate) fn settle_task_change(&mut self, job: JobId, committed: bool) {
        if committed {
            self.pending_changes.confirm(job);
        } else {
            self.pending_changes.roll_back(job);
        }
```

In `src/tui/state/tasks/mutation.rs`, replace:

```rust
        self.all_tasks = self
            .effects
            .project(CsvKind::Tasks, &self.authoritative_tasks);
        self.all_habits = self
            .effects
            .project(CsvKind::Habits, &self.authoritative_habits);
```

with:

```rust
        let changes = &self.pending_changes;
        self.all_tasks = project(changes, CsvKind::Tasks, &self.authoritative_tasks);
        self.all_habits = project(changes, CsvKind::Habits, &self.authoritative_habits);
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
            generation: 0,
```

with:

```rust
            job: None,
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
        if let Some(targets) = targets {
            self.tasks.bind_workspace(self.context.workspace().id());
            self.tasks.project_task_change(
                state.generation,
```

with:

```rust
        if let Some((targets, job)) = targets.zip(state.job) {
            self.tasks.bind_workspace(self.context.workspace().id());
            self.tasks.project_task_change(
                job,
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
        while let Some((generation, job, response)) = self.services.poll_removal() {
```

with:

```rust
        while let Some((id, job, response)) = self.services.poll_removal() {
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                            if !self
                                .tasks
                                .adopt_task_snapshot(job.revision, generation, rows)
                            {
```

with:

```rust
                            if !self.tasks.adopt_task_snapshot(job.revision, id, rows) {
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                self.tasks.settle_task_change(generation, result.is_ok());
```

with:

```rust
                self.tasks.settle_task_change(id, result.is_ok());
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                self.tasks.mark_task_change_uncertain(generation);
```

with:

```rust
                self.tasks.mark_task_change_uncertain(id);
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
            let visible = matches!(self.overlay.modal(), Some(Overlay::TaskRemoval(modal)) if modal.generation == generation);
```

with:

```rust
            let visible = matches!(self.overlay.modal(), Some(Overlay::TaskRemoval(modal)) if modal.job == Some(id));
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                            self.tasks.settle_task_change(generation, false);
```

with:

```rust
                            self.tasks.settle_task_change(id, false);
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                        generation,
```

with:

```rust
                        id,
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                    self.tasks.settle_task_change(generation, true);
```

with:

```rust
                    self.tasks.settle_task_change(id, true);
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                self.tasks.settle_task_change(generation, false);
```

with:

```rust
                self.tasks.settle_task_change(id, false);
```

In `src/tui/task_removal/mod.rs`, replace:

```rust
                    self.tasks.settle_task_change(generation, false);
```

with:

```rust
                    self.tasks.settle_task_change(id, false);
```

In `src/tui/task_removal/state.rs`, replace:

```rust
};
```

with:

```rust
};
use avandar_tui_kit::tasks::JobId;
```

In `src/tui/task_removal/state.rs`, replace:

```rust
    pub generation: u64,
```

with:

```rust
    /// The job whose answer this dialog waits for or shows.
    pub job: Option<JobId>,
```

In `src/tui/task_removal/worker.rs`, replace:

```rust
pub(crate) use crate::tui::task_mutation::worker::{NativeService, RemovalService};
```

with:

```rust
pub(crate) use crate::tui::task_mutation::worker::{
    JobIds, NativeService, RemovalService, TaskJob,
};
```

- [ ] **Step 4: Give the other tests their stand-ins**

A stand-in cannot make up a job's id, so `JobIds` takes them from lanes that do
nothing.

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    RemovalState {
        generation: 1,
```

with:

```rust
    RemovalState {
        job: None,
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    let state = RemovalState {
        generation: 1,
```

with:

```rust
    let state = RemovalState {
        job: None,
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    worker::{RemovalService, Request, Response},
};
```

with:

```rust
    worker::{JobIds, RemovalService, Request, Response, TaskJob},
};
use avandar_tui_kit::tasks::{JobId, JobSettlement, JobStart};
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
struct NativeRecorder {
    calls: Arc<Mutex<Vec<Request>>>,
    results: VecDeque<(u64, Response)>,
}
impl RemovalService for NativeRecorder {
    fn start(&mut self, _: CommandContext, generation: u64, request: Request) {
        self.calls.lock().unwrap().push(request.clone());
```

with:

```rust
/// Answers every request at once.
struct NativeRecorder {
    calls: Arc<Mutex<Vec<Request>>>,
    answers: Controlled,
}
impl NativeRecorder {
    fn new(calls: &Arc<Mutex<Vec<Request>>>) -> Self {
        Self {
            calls: Arc::clone(calls),
            answers: Controlled::new(&Arc::default(), &Arc::default()),
        }
    }
}
impl RemovalService for NativeRecorder {
    fn start(&mut self, job: TaskJob) -> JobStart {
        let request = job.request.clone();
        self.calls.lock().unwrap().push(request.clone());
        let id = self.answers.accept(job);
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
        self.results.push_back((generation, response));
    }
    fn poll(&mut self) -> Option<(u64, Response)> {
        self.results.pop_front()
```

with:

```rust
        self.answers
            .replies
            .lock()
            .unwrap()
            .push_back((id, response));
        JobStart::Accepted(id)
    }
    fn collect(&mut self) -> Option<JobSettlement<Response>> {
        self.answers.collect()
    }
    fn num_changes(&self) -> usize {
        self.answers.num_changes()
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
            .replace_removal_service(Box::new(NativeRecorder {
                calls: calls.clone(),
                results: VecDeque::new(),
            }));
```

with:

```rust
            .replace_removal_service(Box::new(NativeRecorder::new(&calls)));
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    app.run_remove("T1");
    let generation = calls.lock().unwrap()[0].0;
```

with:

```rust
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    app.run_remove("T1");
    let generation = calls.lock().unwrap()[0].0;
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
struct Controlled {
    calls: Arc<Mutex<Vec<(u64, Request)>>>,
    replies: Arc<Mutex<VecDeque<(u64, Response)>>>,
}
impl RemovalService for Controlled {
    fn start(&mut self, _: CommandContext, generation: u64, request: Request) {
        self.calls.lock().unwrap().push((generation, request));
    }
    fn poll(&mut self) -> Option<(u64, Response)> {
        self.replies.lock().unwrap().pop_front()
```

with:

```rust
type Calls = Arc<Mutex<Vec<(JobId, Request)>>>;
type Replies = Arc<Mutex<VecDeque<(JobId, Response)>>>;

/// Answers a request when the test replies to it, in any order.
struct Controlled {
    ids: JobIds,
    calls: Calls,
    replies: Replies,
    /// The unsettled jobs that change something.
    changes: Vec<JobId>,
}
impl Controlled {
    fn new(calls: &Calls, replies: &Replies) -> Self {
        Self {
            ids: JobIds::new(),
            calls: Arc::clone(calls),
            replies: Arc::clone(replies),
            changes: Vec::new(),
        }
    }
    fn accept(&mut self, job: TaskJob) -> JobId {
        let id = self.ids.next();
        if job.is_change() {
            self.changes.push(id);
        }
        self.calls.lock().unwrap().push((id, job.request));
        id
    }
}
impl RemovalService for Controlled {
    fn start(&mut self, job: TaskJob) -> JobStart {
        JobStart::Accepted(self.accept(job))
    }
    fn collect(&mut self) -> Option<JobSettlement<Response>> {
        let (id, response) = self.replies.lock().unwrap().pop_front()?;
        self.changes.retain(|change| *change != id);
        Some(JobSettlement {
            id,
            result: Ok(response),
            is_reconciled: false,
        })
    }
    fn num_changes(&self) -> usize {
        self.changes.len()
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    let mut app = test_app(&tmp, &cli, AgentKind::Claude);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    app.run_remove("T1");
    let first = calls.lock().unwrap()[0].0;
    crate::tui::task_removal::handle_key(
```

with:

```rust
    let mut app = test_app(&tmp, &cli, AgentKind::Claude);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    app.run_remove("T1");
    let first = calls.lock().unwrap()[0].0;
    crate::tui::task_removal::handle_key(
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    let mut app = test_app(&tmp, &cli, AgentKind::Claude);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    app.run_remove("T1");
    let first = calls.lock().unwrap()[0].0;
    replies
```

with:

```rust
    let mut app = test_app(&tmp, &cli, AgentKind::Claude);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    app.run_remove("T1");
    let first = calls.lock().unwrap()[0].0;
    replies
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    crate::tui::handlers::handle_task_target_picker_key(
```

with:

```rust
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    crate::tui::handlers::handle_task_target_picker_key(
```

In `src/tui/app_brain/tests/native_task_removal.rs`, replace:

```rust
        .replace_removal_service(Box::new(NativeRecorder {
            calls: calls.clone(),
            results: VecDeque::new(),
        }));
```

with:

```rust
        .replace_removal_service(Box::new(NativeRecorder::new(&calls)));
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
    for selected in [0, 1] {
        let tmp = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&tmp, &cli, AgentKind::Claude);
        let calls = Arc::new(Mutex::new(Vec::new()));
        app.services
            .replace_removal_service(Box::new(NativeRecorder {
                calls: calls.clone(),
                results: VecDeque::new(),
            }));
        app.run_remove("T1");
        app.tick_removal();
        let Some(Overlay::TaskRemoval(state)) = app.overlay.modal_mut() else {
            panic!("expected deletion preview");
        };
```

with:

```rust
    for selected in [0, 1] {
        let tmp = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&tmp, &cli, AgentKind::Claude);
        let calls = Arc::new(Mutex::new(Vec::new()));
        app.services
            .replace_removal_service(Box::new(NativeRecorder::new(&calls)));
        app.run_remove("T1");
        app.tick_removal();
        let Some(Overlay::TaskRemoval(state)) = app.overlay.modal_mut() else {
            panic!("expected deletion preview");
        };
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
        .replace_removal_service(Box::new(NativeRecorder {
            calls: calls.clone(),
            results: VecDeque::new(),
        }));
```

with:

```rust
        .replace_removal_service(Box::new(NativeRecorder::new(&calls)));
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
            .replace_removal_service(Box::new(NativeRecorder {
                calls: Arc::new(Mutex::new(Vec::new())),
                results: VecDeque::new(),
            }));
```

with:

```rust
            .replace_removal_service(Box::new(NativeRecorder::new(&Arc::default())));
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
    for unavailable in ["blocked", "running", "recovery", "abandon", "failed"] {
        let tmp = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&tmp, &cli, AgentKind::Claude);
        let calls = Arc::new(Mutex::new(Vec::new()));
        app.services
            .replace_removal_service(Box::new(NativeRecorder {
                calls: calls.clone(),
                results: VecDeque::new(),
            }));
        app.run_remove("T1");
        app.tick_removal();
        let Some(Overlay::TaskRemoval(state)) = app.overlay.modal_mut() else {
            panic!("expected deletion preview");
        };
```

with:

```rust
    for unavailable in ["blocked", "running", "recovery", "abandon", "failed"] {
        let tmp = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&tmp, &cli, AgentKind::Claude);
        let calls = Arc::new(Mutex::new(Vec::new()));
        app.services
            .replace_removal_service(Box::new(NativeRecorder::new(&calls)));
        app.run_remove("T1");
        app.tick_removal();
        let Some(Overlay::TaskRemoval(state)) = app.overlay.modal_mut() else {
            panic!("expected deletion preview");
        };
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
        let replies = Arc::new(Mutex::new(VecDeque::new()));
        app.services.replace_removal_service(Box::new(Controlled {
            calls: calls.clone(),
            replies: replies.clone(),
        }));
        let show = |app: &mut App, plan: RemovalPlan| {
```

with:

```rust
        let replies = Arc::new(Mutex::new(VecDeque::new()));
        app.services
            .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
        let show = |app: &mut App, plan: RemovalPlan| {
```

In `src/tui/app_brain/tests/native_task_removal_hotkey.rs`, replace:

```rust
        let replies = Arc::new(Mutex::new(VecDeque::new()));
        app.services.replace_removal_service(Box::new(Controlled {
            calls: calls.clone(),
            replies: replies.clone(),
        }));
        app.run_remove("T1");
```

with:

```rust
        let replies = Arc::new(Mutex::new(VecDeque::new()));
        app.services
            .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
        app.run_remove("T1");
```

In `src/tui/app_brain/tests/native_task_removal_worker.rs`, replace:

```rust
use crate::tui::task_removal::worker::{NativeService, RemovalService, Request, Response};
use std::time::{Duration, Instant};

fn receive(service: &mut NativeService) -> (u64, Response) {
```

with:

```rust
use crate::tui::task_removal::worker::{NativeService, RemovalService, Request, Response, TaskJob};
use avandar_tui_kit::tasks::{JobId, JobStart};
use std::time::{Duration, Instant};

/// Starts jobs, and names them by the order they were started in.
#[derive(Default)]
struct NumberedJobs {
    service: NativeService,
    ids: Vec<JobId>,
}
impl NumberedJobs {
    fn start(&mut self, context: CommandContext, number: usize, request: Request) {
        let JobStart::Accepted(id) = self.service.start(TaskJob { context, request }) else {
            panic!("no other job has this target");
        };
        self.ids.push(id);
        assert_eq!(self.ids.len(), number);
    }
    fn poll(&mut self) -> Option<(usize, Response)> {
        let settlement = self.service.collect()?;
        let index = self.ids.iter().position(|id| *id == settlement.id).unwrap();
        Some((index + 1, settlement.result.expect("the worker answered")))
    }
}
fn receive(service: &mut NumberedJobs) -> (usize, Response) {
```

In `src/tui/app_brain/tests/native_task_removal_worker.rs`, replace:

```rust
    .unwrap();
    let mut service = NativeService::default();
```

with:

```rust
    .unwrap();
    let mut service = NumberedJobs::default();
```

In `src/tui/app_brain/tests/native_task_removal_worker.rs`, replace:

```rust
        let mut service = NativeService::default();
```

with:

```rust
        let mut service = NumberedJobs::default();
```

In `src/tui/app_brain/tests/native_task_removal_worker.rs`, replace:

```rust
    let owner = TaskStoreOwner::acquire(&context.workspace).unwrap();
    let mut service = NativeService::default();
```

with:

```rust
    let owner = TaskStoreOwner::acquire(&context.workspace).unwrap();
    let mut service = NumberedJobs::default();
```

In `src/tui/app_brain/tests/task_mutation_settlement.rs`, replace:

```rust
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    app.run_remove("T1");
    let preview = calls.lock().unwrap()[0].0;
```

with:

```rust
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    app.run_remove("T1");
    let preview = calls.lock().unwrap()[0].0;
```

In `src/tui/app_brain/tests/task_mutation_settlement.rs`, replace:

```rust
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    let mut jobs = Vec::new();
```

with:

```rust
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    let mut jobs = Vec::new();
```

In `src/tui/app_brain/tests/task_mutation_settlement.rs`, replace:

```rust
fn failures_before_operation_creation_do_not_trap_recovery() {
    let tmp = tempfile::tempdir().unwrap();
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&tmp, &cli, AgentKind::Claude);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    app.run_remove("T1");
    let id = calls.lock().unwrap()[0].0;
    replies
        .lock()
        .unwrap()
```

with:

```rust
fn failures_before_operation_creation_do_not_trap_recovery() {
    let tmp = tempfile::tempdir().unwrap();
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&tmp, &cli, AgentKind::Claude);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    app.run_remove("T1");
    let id = calls.lock().unwrap()[0].0;
    replies
        .lock()
        .unwrap()
```

In `src/tui/app_brain/tests/task_mutation_settlement.rs`, replace:

```rust
fn failed_status_preserves_existing_recovery_when_remove_reopens() {
    let tmp = tempfile::tempdir().unwrap();
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&tmp, &cli, AgentKind::Claude);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    app.run_remove("T1");
    let id = calls.lock().unwrap()[0].0;
    replies
        .lock()
        .unwrap()
```

with:

```rust
fn failed_status_preserves_existing_recovery_when_remove_reopens() {
    let tmp = tempfile::tempdir().unwrap();
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&tmp, &cli, AgentKind::Claude);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    app.run_remove("T1");
    let id = calls.lock().unwrap()[0].0;
    replies
        .lock()
        .unwrap()
```

In `src/tui/app_brain/tests/task_mutation_snapshots.rs`, replace:

```rust
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    let original = crate::tasks::task::test_task("T1", "not_started");
```

with:

```rust
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    let original = crate::tasks::task::test_task("T1", "not_started");
```

In `src/tui/app_brain/tests/task_mutation_snapshots.rs`, replace:

```rust
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services.replace_removal_service(Box::new(Controlled {
        calls: calls.clone(),
        replies: replies.clone(),
    }));
    let habit = crate::tasks::task::test_task("H1", "not_started");
```

with:

```rust
    let replies = Arc::new(Mutex::new(VecDeque::new()));
    app.services
        .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
    let habit = crate::tasks::task::test_task("H1", "not_started");
```

In `src/tui/app_brain/tests/task_mutation_snapshots.rs`, replace:

```rust
        app.services.replace_removal_service(Box::new(Controlled {
            calls: calls.clone(),
            replies: replies.clone(),
        }));
```

with:

```rust
        app.services
            .replace_removal_service(Box::new(Controlled::new(&calls, &replies)));
```

The guard that keeps the aggregates' fields private names each of them.

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "effects",
```

with:

```rust
    "pending_changes",
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --profile fast-test --lib -- task_mutation task_removal`

Expected: PASS.

Run: `cargo test --profile fast-test --test tui_state_aggregates_architecture`

Expected: PASS.

- [ ] **Step 6: Update the docs**

In `docs/architecture.md`, replace:

```markdown
`tui/task_mutation/{worker,native,coordinator,projection,snapshot}` owns one process-local
FIFO for native completion, deletion, read-only previews, and recovery. The
worker receives owned requests and pinned `CommandContext` values, never App,
terminal, service aggregates or agent controllers. It reaps finished handles
without blocking the event loop. `AppServices` owns the coordinator: every
accepted job retains its own monotonic identity and recovery metadata, while a
modal generation fences only display updates. All requests preserve submission
order, so a later deletion preview sees earlier native mutations.

`TasksState` keeps authoritative task/habit rows separately from projected rows.
UUID-scoped completion and removal effects are applied whenever rows change;
```

with:

```markdown
`tui/task_mutation/{worker,native,coordinator,projection,snapshot}` runs native
completion, deletion, previews, and recovery off the event loop, on the
toolkit's `JobLanes`. There are two lanes, each in submission order: changes,
and previews beside them, so a preview never waits for a sync that a change
waits for. An accepted Apply checks the preview's fingerprint again, so one that
was overtaken by a change is refused and asked again. The worker receives owned
requests and pinned `CommandContext` values, never App, terminal, service
aggregates or agent controllers. The lanes number the jobs, refuse a second
completion of a task that has one, count what must not be cut off by quitting,
and run a job whose worker died once more, to check what it saved and never to
repeat it. `AppServices` owns the coordinator, which keeps the recovery metadata
of every accepted job, while a modal's job id fences only display updates.

`TasksState` keeps authoritative task/habit rows separately from projected rows.
UUID-scoped completion and removal effects are the toolkit's `PendingChanges`,
applied whenever rows change;
```

In `docs/decisions.md`, replace:

```markdown
input. Running native work on one FIFO keeps that wait, recurrence, agenda work
and refresh IO off the event loop. Previews share the FIFO so they observe prior
queued changes without weakening deletion fingerprints. A changed external
snapshot still invalidates consent and requires confirmation again.
```

with:

```markdown
input. Running native work in one queue keeps that wait, recurrence, agenda work
and refresh IO off the event loop. Previews have a queue of their own, so they
answer while a change waits. Nothing is lost by that: a snapshot that changed
since the preview, by an earlier change or from outside, invalidates consent and
requires confirmation again.
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src tests docs
git commit -m "refactor: run task changes in the toolkit's lanes (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: A share is the toolkit's child process

**Files:** Create `src/child_process.rs`. Change `src/lib.rs`,
`src/tui/share/worker.rs` and `docs/architecture.md`.

- [ ] **Step 1: Say what a run that left something behind comes to**

Create `src/child_process.rs`:

```rust
//! What brain does when a child process left something behind.

use avandar_tui_kit::tasks::{ProcessError, ProcessOutput};

/// The answer of a run whose cleanup did not finish: what could not be proved
/// gone is logged, and the run itself still counts. The toolkit goes on ending
/// what is left. Any other result stays as it is.
pub(crate) fn answer_despite_cleanup(
    name: &str,
    result: Result<ProcessOutput, ProcessError>,
) -> Result<ProcessOutput, ProcessError> {
    match result {
        Err(ProcessError::CleanupIncomplete {
            left,
            run: Some(run),
        }) => {
            crate::logging::log(format!("{name} cleanup incomplete left={left:?}"));
            *run
        }
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avandar_tui_kit::tasks::ProcessesLeft;

    #[test]
    fn a_run_counts_although_something_it_started_may_be_left() {
        let incomplete = |run| {
            Err(ProcessError::CleanupIncomplete {
                left: ProcessesLeft::Descendants,
                run,
            })
        };
        let run = Some(Box::new(Err(ProcessError::Cancelled)));
        assert!(matches!(
            answer_despite_cleanup("probe", incomplete(run)),
            Err(ProcessError::Cancelled)
        ));
        assert!(matches!(
            answer_despite_cleanup("probe", incomplete(None)),
            Err(ProcessError::CleanupIncomplete { .. })
        ));
    }
}
```

In `src/lib.rs`, replace:

```rust
pub mod capture_note;
```

with:

```rust
pub mod capture_note;
mod child_process;
```

- [ ] **Step 2: Run the share in a `Process`**

Its three tests stay, and start their children the same way as the dialog.

Replace all of `src/tui/share/worker.rs` with:

```rust
use std::{
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, bail};
use avandar_tui_kit::tasks::{Process, ProcessSettings, ProcessStatus, StreamMode};

use crate::{
    child_process::answer_despite_cleanup, share::ShareResult, workspace::WorkspaceContext,
};

/// A `brain share` that runs while its dialog is open. Dropping it ends it and
/// everything it started.
pub(crate) struct Worker {
    process: Process,
    is_settled: bool,
}

impl Worker {
    pub(super) fn start(
        workspace: &WorkspaceContext,
        path: &Path,
        duration: Duration,
    ) -> Result<Self> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .args([
                "--workspace",
                workspace.name().as_str(),
                "share",
                "--json",
                "--expires",
                &format!("{}s", duration.as_secs()),
                "--",
            ])
            .arg(path)
            .env("BRAIN_WORKSPACE_ID", workspace.id().to_string())
            .env(crate::workspace::STRICT_ENV, "1")
            .env("NO_COLOR", "1");
        Self::from_command(command)
    }

    /// The result comes on standard output, and what it is doing on standard
    /// error, one line at a time.
    fn from_command(command: Command) -> Result<Self> {
        let mut settings = ProcessSettings::default();
        settings.stderr = StreamMode::Lines;
        let process =
            Process::spawn(command, settings, Instant::now()).context("Start sharing process")?;
        Ok(Self {
            process,
            is_settled: false,
        })
    }

    pub(super) fn poll(&mut self, progress: &mut String) -> Result<Option<ShareResult>> {
        let report = self.process.poll(Instant::now());
        let mut lines = report.lines.into_iter().rev();
        if let Some(line) = lines.find(|line| !line.text.trim().is_empty()) {
            *progress = line.text;
        }
        let result = match report.status {
            ProcessStatus::Finished(output) => Ok(output),
            ProcessStatus::Failed(error) => Err(error),
            _ => return Ok(None),
        };
        self.is_settled = true;
        let output =
            answer_despite_cleanup("share worker", result).context("Sharing did not finish")?;
        if !output.status.success() {
            bail!("Sharing failed: {progress}");
        }
        serde_json::from_slice(&output.stdout)
            .map(Some)
            .context("Sharing returned an invalid result")
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if !self.is_settled {
            crate::logging::log("share worker dropped while running; ending it");
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A worker that runs a script in place of `brain share`.
    pub(in crate::tui::share) fn run_script(script: &str) -> Worker {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        Worker::from_command(command).unwrap()
    }

    fn finish(worker: &mut Worker, progress: &mut String) -> Result<ShareResult> {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(result) = worker.poll(progress)? {
                return Ok(result);
            }
            assert!(Instant::now() < deadline, "worker did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn completed_child_delivers_json_and_separate_progress() {
        let mut worker = run_script(
            r#"printf '%s\n' 'Uploading selected file' >&2
printf '%s\n' '{"path":"/example/paper.pdf","url":"https://example.test/download","expires_at":"2026-10-17T00:00:00+00:00"}'"#,
        );
        let mut progress = String::new();
        let result = finish(&mut worker, &mut progress).unwrap();
        assert_eq!(result.url, "https://example.test/download");
        assert_eq!(progress, "Uploading selected file");
    }

    #[test]
    fn failure_is_reported_without_treating_stdout_as_a_link() {
        let mut worker = run_script("printf '%s\\n' 'network unavailable' >&2; exit 1");
        let error = finish(&mut worker, &mut String::new()).err().unwrap();
        assert!(error.to_string().contains("network unavailable"));
    }

    #[test]
    fn dropping_a_running_worker_terminates_and_reaps_its_child() {
        let worker = run_script("exec sleep 30");
        let pid = worker.process.child_pid().unwrap();
        drop(worker);
        assert!(!crate::server::lifecycle::pid_alive(pid));
    }
}
```


- [ ] **Step 3: Run the tests**

Run: `cargo test --profile fast-test --lib -- share child_process`

Expected: PASS.

- [ ] **Step 4: Update the docs**

In `docs/architecture.md`, replace:

```markdown
event loop. The step owns the child process group, so leaving the form or
shutting down terminates and reaps it. A sharing that fails goes back to the
question before it, with the reason and the answers kept. The link stays visible
after the automatic clipboard copy.
```

with:

```markdown
event loop. The child is the toolkit's `Process`: leaving the form or quitting
ends it and everything it started, and collects it. What a finished run could not
be proved to have cleaned up is logged (`child_process`), and its result still
counts. A sharing that fails goes back to the question before it, with the reason
and the answers kept. The link stays visible after the automatic clipboard copy.
```

- [ ] **Step 5: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "refactor: share through the toolkit's child process (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: One-shot probes

**Files:** Change `src/agent/command_probe.rs`,
`src/agent/command_probe/budget.rs`, `src/agent/command_probe/io.rs`,
`src/tui/app_brain/receiver/launch/preparing.rs`,
`src/tui/app_manual_session/pending.rs`,
`src/tui/app_brain/tests/manual_session/reopen.rs` and `docs/architecture.md`.

- [ ] **Step 1: Run a probe with `run_process`**

The probe's tests stay as they are. They cover the limits, the cancelled and the
late program, text that is not UTF-8, and a program's child that holds its output.

In `src/agent/command_probe.rs`, replace:

```rust
    path::{Path, PathBuf},
```

with:

```rust
    path::{Path, PathBuf},
    process::Command,
```

In `src/agent/command_probe.rs`, replace:

```rust
use super::{AgentError, AgentKind};
```

with:

```rust
use avandar_tui_kit::tasks::{
    OutputOverflow, ProcessError, ProcessInput, ProcessOutput, ProcessSettings, run_process,
};

use super::{AgentError, AgentKind};
use crate::child_process::answer_despite_cleanup;
```

In `src/agent/command_probe.rs`, replace:

```rust
    pub(in crate::agent) success: bool,
```

with:

```rust
    pub(in crate::agent) success: bool,
    /// `None` when a signal ended the program.
    exit_code: Option<i32>,
```

In `src/agent/command_probe.rs`, replace:

```rust
        format!("{}\n{}", self.stdout, self.stderr)
```

with:

```rust
        format!("{}\n{}", self.stdout, self.stderr)
    }
}

impl TryFrom<ProcessOutput> for ProbeOutput {
    type Error = ProbeRunError;

    /// Fails for an answer that is not whole or not UTF-8: a changed byte could
    /// change what an instruction means.
    fn try_from(output: ProcessOutput) -> Result<Self, Self::Error> {
        if output.is_stdout_truncated || output.is_stderr_truncated {
            return Err(ProbeRunError::Capture);
        }
        let to_text = |bytes| String::from_utf8(bytes).map_err(|_| ProbeRunError::Capture);
        Ok(Self {
            success: output.status.success(),
            exit_code: output.status.code(),
            stdout: to_text(output.stdout)?,
            stderr: to_text(output.stderr)?,
        })
```

In `src/agent/command_probe.rs`, replace:

```rust
            other
```

with:

```rust
            other
        }
    }
}

impl From<ProcessError> for ProbeRunError {
    fn from(error: ProcessError) -> Self {
        match error {
            ProcessError::Start { .. } => Self::Start,
            ProcessError::Read { .. } => Self::Capture,
            ProcessError::OutputLimitExceeded { .. } => Self::OutputLimitExceeded,
            ProcessError::Cancelled => Self::Cancelled,
            ProcessError::TimedOut { .. } => Self::TimedOut,
            _ => Self::Wait,
```

In `src/agent/command_probe.rs`, replace:

```rust
        let remaining_ms = deadline.saturating_duration_since(started).as_millis();
        crate::logging::log(format!(
            "agent probe start args_n={} timeout_ms={remaining_ms}",
            arguments.len(),
        ));
        let spec = io::ProbeSpec {
            executable,
            args: arguments,
            cwd,
            environment,
            stdin,
            stream_limit: self.output_limit,
        };
        let result = io::run_direct(&spec, deadline, &cancel);
        let elapsed_ms = started.elapsed().as_millis();
        match result {
            Ok((output, exit_code)) => {
                crate::logging::log(format!(
                    "agent probe exited exit_code={}",
                    exit_code.map_or_else(|| "signal".to_owned(), |code| code.to_string())
                ));
                crate::logging::log(format!(
                    "agent probe done args_n={} elapsed_ms={elapsed_ms} success={} stdout_bytes={} stderr_bytes={}",
                    arguments.len(),
                    output.success,
                    output.stdout.len(),
                    output.stderr.len(),
                ));
                Ok(output)
            }
            Err(error) => {
                crate::logging::log(format!(
                    "agent probe failed args_n={} elapsed_ms={elapsed_ms} error={}",
                    arguments.len(),
                    probe_run_error_label(error),
                ));
                Err(error)
            }
        }
```

with:

```rust
        let timeout = deadline.saturating_duration_since(started);
        crate::logging::log(format!(
            "agent probe start args_n={} timeout_ms={}",
            arguments.len(),
            timeout.as_millis(),
        ));
        let mut command = Command::new(executable);
        command
            .args(arguments)
            .env_clear()
            .envs(environment.iter().cloned())
            .current_dir(cwd);
        let settings = self.create_settings(stdin, timeout);
        let result = run_process(command, settings, &cancel);
        let result = answer_despite_cleanup("agent probe", result)
            .map_err(ProbeRunError::from)
            .and_then(ProbeOutput::try_from);
        log_probe_result(&result, arguments.len(), started.elapsed());
        result
    }

    fn create_settings(&self, stdin: Option<&[u8]>, timeout: Duration) -> ProcessSettings {
        let mut settings = ProcessSettings::default();
        settings.stdin = stdin.map_or_else(ProcessInput::default, |bytes| {
            ProcessInput::Bytes(bytes.to_vec())
        });
        settings.output_limit = self.output_limit;
        settings.overflow = OutputOverflow::Fail;
        settings.timeout = Some(timeout);
        // An answer counts only when it is whole, so an output that something
        // still holds open has the stage's whole time.
        settings.stream_grace = timeout;
        settings
```

In `src/agent/command_probe.rs`, replace:

```rust
        )
    }
}
```

with:

```rust
        )
    }
}

fn log_probe_result(
    result: &Result<ProbeOutput, ProbeRunError>,
    num_arguments: usize,
    elapsed: Duration,
) {
    let elapsed_ms = elapsed.as_millis();
    crate::logging::log(match result {
        Ok(output) => format!(
            "agent probe done args_n={num_arguments} elapsed_ms={elapsed_ms} exit_code={} stdout_bytes={} stderr_bytes={}",
            output
                .exit_code
                .map_or_else(|| "signal".to_owned(), |code| code.to_string()),
            output.stdout.len(),
            output.stderr.len(),
        ),
        Err(error) => format!(
            "agent probe failed args_n={num_arguments} elapsed_ms={elapsed_ms} error={}",
            probe_run_error_label(*error),
        ),
    });
}
```

In `src/agent/command_probe/budget.rs`, replace:

```rust
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
```

with:

```rust
use std::time::{Duration, Instant};

pub(crate) use avandar_tui_kit::tasks::CancelToken;
```

In `src/agent/command_probe/budget.rs`, delete:

```rust

/// Cooperative cancellation token shared across probe stages without cloning the budget.
#[derive(Debug, Clone, Default)]
pub(crate) struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    #[must_use]
    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}
```

In `src/agent/command_probe/io.rs`, replace:

```rust
//! Nonblocking direct-exec probe I/O with process-group ownership and cleanup.
```

with:

```rust
//! A child that brain talks to line by line, with process-group ownership and
//! cleanup. A program that runs once goes through the toolkit instead.
```

In `src/agent/command_probe/io.rs`, replace:

```rust
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus, Stdio},
```

with:

```rust
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio},
```

In `src/agent/command_probe/io.rs`, replace:

```rust
use super::{CancelToken, ProbeOutput, ProbeRunError};
```

with:

```rust
use super::{CancelToken, ProbeRunError};
```

In `src/agent/command_probe/io.rs`, delete:

```rust

pub(super) struct ProbeSpec<'a> {
    pub(super) executable: &'a Path,
    pub(super) args: &'a [String],
    pub(super) cwd: &'a Path,
    pub(super) environment: &'a [(String, String)],
    pub(super) stdin: Option<&'a [u8]>,
    pub(super) stream_limit: usize,
}
```

In `src/agent/command_probe/io.rs`, delete:

```rust
    }

    fn finish(self) -> Result<String, ProbeRunError> {
        if self.valid_utf8_len != self.bytes.len() {
            return Err(ProbeRunError::Capture);
        }
        String::from_utf8(self.bytes).map_err(|_| ProbeRunError::Capture)
```

In `src/agent/command_probe/io.rs`, delete:

```rust

    fn wait_for_exit(
        &mut self,
        deadline: Instant,
        cancel: &CancelToken,
    ) -> Result<ExitStatus, ProbeRunError> {
        loop {
            match self.child.try_wait().map_err(|_| ProbeRunError::Wait)? {
                Some(status) => {
                    self.reaped = true;
                    return Ok(status);
                }
                None if cancel.is_cancelled() => return Err(ProbeRunError::Cancelled),
                None => {
                    let now = Instant::now();
                    if now >= deadline {
                        return Err(ProbeRunError::TimedOut);
                    }
                    thread::sleep(deadline.saturating_duration_since(now).min(REAP_SLICE));
                }
            }
        }
    }
```

In `src/agent/command_probe/io.rs`, delete:

```rust
    piped_stdin: bool,
```

In `src/agent/command_probe/io.rs`, replace:

```rust
        .stdin(if piped_stdin {
            Stdio::piped()
        } else {
            Stdio::null()
        })
```

with:

```rust
        .stdin(Stdio::piped())
```

In `src/agent/command_probe/io.rs`, delete:

```rust
pub(super) fn run_direct(
    spec: &ProbeSpec<'_>,
    deadline: Instant,
    cancel: &CancelToken,
) -> Result<(ProbeOutput, Option<i32>), ProbeRunError> {
    if cancel.is_cancelled() {
        return Err(ProbeRunError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(ProbeRunError::TimedOut);
    }
    let stdin_data = spec.stdin.unwrap_or(&[]);
    let piped_stdin = spec.stdin.is_some();
    let (mut guard, mut stdin, stdout, stderr) = spawn_group(
        spec.executable,
        spec.args,
        spec.cwd,
        spec.environment,
        piped_stdin,
    )?;
    if stdin_data.is_empty() {
        stdin = None;
    }
    let mut stdin_offset = 0;
    let mut stdout = Some(stdout);
    let mut stderr = Some(stderr);
    let mut stdout_buf = StreamBuffer::new(spec.stream_limit);
    let mut stderr_buf = StreamBuffer::new(spec.stream_limit);
    let mut scratch = [0_u8; READ_CHUNK_BYTES];

    let read_ready =
        PollFlags::POLLIN | PollFlags::POLLHUP | PollFlags::POLLERR | PollFlags::POLLNVAL;
    let write_ready =
        PollFlags::POLLOUT | PollFlags::POLLHUP | PollFlags::POLLERR | PollFlags::POLLNVAL;

    while stdin.is_some() || stdout.is_some() || stderr.is_some() {
        if cancel.is_cancelled() {
            drop(stdin);
            drop(stdout);
            drop(stderr);
            guard.terminate_and_reap(CLEANUP_REAP_BUDGET);
            return Err(ProbeRunError::Cancelled);
        }
        let now = Instant::now();
        if now >= deadline {
            drop(stdin);
            drop(stdout);
            drop(stderr);
            guard.terminate_and_reap(CLEANUP_REAP_BUDGET);
            return Err(ProbeRunError::TimedOut);
        }
        let wait = deadline.saturating_duration_since(now).min(POLL_SLICE);
        let (in_ev, out_ev, err_ev) =
            poll_streams(stdin.as_ref(), stdout.as_ref(), stderr.as_ref(), true, wait)?;

        if out_ev.intersects(read_ready)
            && let Some(reader) = stdout.as_mut()
            && drain_reader(reader, &mut stdout_buf, &mut scratch)?
        {
            stdout = None;
        }
        if err_ev.intersects(read_ready)
            && let Some(reader) = stderr.as_mut()
            && drain_reader(reader, &mut stderr_buf, &mut scratch)?
        {
            stderr = None;
        }
        if in_ev.intersects(write_ready)
            && let Some(writer) = stdin.as_mut()
        {
            if in_ev.intersects(PollFlags::POLLERR | PollFlags::POLLHUP | PollFlags::POLLNVAL)
                && stdin_offset < stdin_data.len()
            {
                return Err(ProbeRunError::Capture);
            }
            loop {
                match writer.write(&stdin_data[stdin_offset..]) {
                    Ok(0) => return Err(ProbeRunError::Capture),
                    Ok(written) => {
                        stdin_offset += written;
                        if stdin_offset == stdin_data.len() {
                            stdin = None;
                            break;
                        }
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(_) => return Err(ProbeRunError::Capture),
                }
            }
        }
    }

    let status = guard.wait_for_exit(deadline, cancel)?;
    let output = ProbeOutput {
        success: status.success(),
        stdout: stdout_buf.finish()?,
        stderr: stderr_buf.finish()?,
    };
    Ok((output, status.code()))
}

```

In `src/agent/command_probe/io.rs`, replace:

```rust
        let (guard, stdin, stdout, stderr) = spawn_group(executable, args, cwd, environment, true)?;
```

with:

```rust
        let (guard, stdin, stdout, stderr) = spawn_group(executable, args, cwd, environment)?;
```

- [ ] **Step 2: Give a launch in a test more time**

After a program ends, the toolkit reads the system's list of processes twice, to
see that nothing is left of it. A probe waits for that now. It is less than 50 ms
on macOS and can be seconds on a machine under heavy load, and it does not count
against the probe's own time. Three waits in the tests stop following a launch
after ten seconds, which such a machine can use up. The longer limit costs
nothing: each wait ends as soon as the launch is over.

In `src/tui/app_brain/receiver/launch/preparing.rs`, replace:

```rust
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
```

with:

```rust
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
```

In `src/tui/app_manual_session/pending.rs`, replace:

```rust
        let deadline = Instant::now() + std::time::Duration::from_secs(10);
```

with:

```rust
        let deadline = Instant::now() + std::time::Duration::from_secs(60);
```

In `src/tui/app_brain/tests/manual_session/reopen.rs`, replace:

```rust
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
```

with:

```rust
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
```

- [ ] **Step 3: Run the tests**

Run: `cargo test --profile fast-test --lib -- command_probe probe preflight manual_session receiver_durable`

Expected: PASS.

- [ ] **Step 4: Update the docs**

In `docs/architecture.md`, replace:

```markdown
authority-clamped monotonic `Budget`, `CancelToken`, and per-stage `ProbeStage`
caps, and `io.rs` for nonblocking `nix::poll` direct execution, incremental UTF-8
validation, and process-group teardown) runs resolved argv directly with
`env_clear()`, null stdin, selected `cwd`, and `process_group(0)` instead of
shell interpolation; overflow past the per-stream cap or invalid UTF-8 on either
stream is rejected rather than truncated, and descendants holding pipes after
leader exit are terminated with the owned process group. Each frontend's `probe.rs` retains only compatibility policy. `agent/preflight.rs`
```

with:

```markdown
authority-clamped monotonic `Budget` and per-stage `ProbeStage` caps, and
`io.rs` for the one child brain talks to line by line) runs resolved argv with
the toolkit's `run_process`, with `env_clear()`, null stdin and the selected
`cwd` instead of shell interpolation. Overflow past the per-stream cap or
invalid UTF-8 on either stream is rejected rather than truncated, and an output
that something else still holds open after the program's end is no answer: the
stage's time runs out, and everything the program started is ended. Each frontend's `probe.rs` retains only compatibility policy. `agent/preflight.rs`
```

- [ ] **Step 5: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "refactor: probe agents with the toolkit's processes (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -n 'WorkerLane|ProbeSpec|struct Debouncer|struct CancelToken|projection::Effects' src
rg -ln 'process_group\(|killpg' src
cargo tree -d --depth 0 -e normal | grep -E '^(ratatui|crossterm) '
```

Expected: nothing from the first and the third. The second lists the children
brain talks to or leaves running, and no longer `src/tui/share/worker.rs`.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
```

Expected: both succeed. Fix what they report, then run both again. One test,
`deletion_closes_projects_and_fifo_preview_observes_prior_completion`, gives a key
200 ms by the clock and has done so before this slice. A loaded machine can miss
that: run the test alone before looking for a bug.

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-background-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-background-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: four commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means brain has no debouncer, job queue or one-shot process runner of its
own, and only the last clean-up of the milestone is left.
