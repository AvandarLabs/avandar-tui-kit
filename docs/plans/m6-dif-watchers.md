# `m6-dif-watchers` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** dif's two background threads, its wait for a settled change and its
requests between threads are the parts of `avandar-tui-tasks` instead of its own
threads, flags and locks.

**Architecture:** `git_watcher` and `difit::poller` each become one function
that starts a `Watch`. The event loop reads the latest value and hands the diff
signature to a `ValueDebouncer`. The browser shell's threads leave requests in
`TakeOnce` slots behind the methods that exist today.

**Tech Stack:** Rust edition 2024, `avandar-tui-tasks` with no features, from
the same commit of `AvandarLabs/avandar-tui-kit` as dif's other toolkit crates.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M6](../specs/roadmap.md#m6-avandar-tui-tasks),
[the adoption](../specs/avandar-tui-tasks.md#dif-in-m6-dif-watchers),
[`watch`](../specs/avandar-tui-tasks.md#watch) and
[`debounce`](../specs/avandar-tui-tasks.md#debounce).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-watchers`. While the pull
request of `m4-dif-theme` is open, start from its branch instead, and rebase
when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m6-tasks-process`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && ls "$TOOLKIT/crates/avandar-tui-tasks/src"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | `watch`, `debounce` and `process` are in the list |
| `m4-dif-theme` | `ls apps/difit-wrapper/src/tui/theme.rs apps/difit-wrapper/src/tui/app/log.rs` | Both files |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 615 tests |

Tests that run a program in a pane start `$SHELL -ic` and wait 5 seconds. A slow
shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives the
tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures and at the crate's root | Read `$TOOLKIT/crates/avandar-tui-tasks/src/lib.rs` and the files it names | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| `record_attempt` with a failure starts the pause at the time it is given | `$TOOLKIT/crates/avandar-tui-tasks/src/debounce/value.rs` | Stop. `a_failed_dismissal_is_tried_again_after_a_pause` depends on it. |
| `App::log` and `App::log_below` write dif's own lines | `apps/difit-wrapper/src/tui/app/log.rs` | Use the call the other lines in `app/llm.rs` use |
| The dif files have the shape `m4-dif-theme` left | Every edit below finds its text once | Apply the edit by its meaning |

## Interfaces

### Consumes

```rust
// avandar_tui_tasks
impl Default for WatchSettings { /* interval: 1 s, stop_wait: 2 s */ }
impl<T: Send + Sync + 'static> Watch<T> {
    pub fn start(
        settings: WatchSettings,
        initial: Option<T>,
        compute: impl FnMut(&CancelToken) -> Option<T> + Send + 'static,
    ) -> Result<Self, TaskError>;
    pub fn latest(&self) -> Option<Arc<T>>;
    pub fn reader(&self) -> LatestValue<T>;
    pub fn stop(&mut self) -> bool;
}
impl<T> LatestValue<T> {
    pub fn new(value: Option<T>) -> Self;
    pub fn latest(&self) -> Option<Arc<T>>;
}
impl<T> TakeOnce<T> {
    pub fn new() -> Self;
    pub fn put(&self, request: T) -> Option<T>;
    pub fn take(&self) -> Option<T>;
}
impl<T> TakeOnce<Vec<T>> { pub fn append(&self, items: Vec<T>); }
impl Default for ValueDebounceSettings { /* window: 3 s, retry_delay: 3 s */ }
impl<T: Clone + PartialEq> ValueDebouncer<T> {
    pub const fn new(settings: ValueDebounceSettings) -> Self;
    pub fn observe(&mut self, value: &T, now: Instant);
    pub fn settled_value(&self, now: Instant) -> Option<&T>;
    pub fn is_due(&self, now: Instant) -> bool;
    pub fn record_attempt(&mut self, now: Instant, has_succeeded: bool);
}
```

### Produces

```rust
// src/git_watcher.rs
pub fn watch_signature(repo_root: PathBuf, interval: Duration) -> Result<Watch<String>, TaskError>;
// src/difit/poller.rs
pub fn watch_comments(
    port: u16,
    interval: Duration,
    parts: PollerParts,
) -> Result<Watch<Snapshot>, TaskError>;
// src/bridge/sync.rs
pub struct BridgeConfig { pub signature: LatestValue<String>, /* and what it had */ }
// src/tui/app/mod.rs
pub struct App {
    pub poller: Option<Watch<Snapshot>>,
    pub git_watcher: Watch<String>,
    pub served_sig: Option<Arc<String>>,
    pub(crate) diff_settlement: ValueDebouncer<Arc<String>>,
    pub warned_sig: Option<Arc<String>>,
    /* and what it had */
}
pub(crate) fn create_change_debouncer() -> ValueDebouncer<Arc<String>>;
// src/web/server.rs
pub struct Ctx { pub regen: TakeOnce<()>, /* and what it had */ }
```

`DispatchControl` and `WebShell::take_regen_request` keep their signatures.

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | `avandar-tui-tasks`, and one pin for the four toolkit crates |
| `src/git_watcher.rs` | Change, almost all of it | One function that watches the signature. `GitWatcher` and `SignatureSource` go. |
| `src/difit/poller.rs` | Change | One function that watches difit. `Poller`, its thread and its sleep loop go. One pass stays as it is. |
| `src/difit/poller_watch_tests.rs` | Create | The watcher against a stand-in difit |
| `src/tui/app/diff_settlement.rs` | Delete | The toolkit's debouncer has its rules and their tests |
| `src/tui/app/mod.rs`, `app/llm.rs`, `app/review_surface.rs`, `startup/mod.rs`, `startup/surface.rs`, `src/bridge/sync.rs` | Change | They hold and read the watchers and the debouncer |
| `src/tui/app/llm_tests.rs` | Create | Warnings and retries on a clock the tests move |
| `src/tui/app/select_tests.rs` | Change | The test app is shared with `llm_tests.rs` |
| `src/inject/mode.rs`, `src/web/mod.rs`, `web/server.rs`, `web/shell_routes.rs` | Change | Request slots in place of flags and a locked list |
| `src/bridge/sync_tests.rs`, `src/difit/poller_tests.rs`, `poller_pull_recovery_tests.rs`, `src/web/review_routes_gate_tests.rs`, `tests/difit_bridge_live.rs`, `tests/launch_files.rs` | Change | The new types in what they build |
| `docs/architecture.md`, `docs/testing.md`, `docs/web-shell.md` | Change | How the threads run and stop |

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- The warning's wording and author, `git::diff_signature`, one pass of the
  poller, the delivery mode, the count and the JSON stay.
- `select_tests.rs`, `poller_tests.rs`, `bridge/sync.rs` and `sync_tests.rs` are
  just under the app's limit of 400 lines. New tests go in the new files.
- Tests wait for a condition with a deadline, or pass the time in. None sleeps
  for a result.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: The two watchers

**Files:** `src/git_watcher.rs`, `src/difit/poller_watch_tests.rs`,
`src/difit/poller_tests.rs`, `src/difit/poller_pull_recovery_tests.rs`,
`src/bridge/sync_tests.rs`, `src/tui/app/select_tests.rs`,
`tests/difit_bridge_live.rs`, `tests/launch_files.rs`, `Cargo.toml`,
`Cargo.lock`, `src/difit/poller.rs`, `src/bridge/sync.rs`,
`src/tui/startup/mod.rs`, `src/tui/startup/surface.rs`, `src/tui/app/mod.rs`,
`src/tui/app/llm.rs`, `src/tui/app/review_surface.rs`

- [ ] **Step 1: Write the failing tests**

The signature is there before the first pass and follows the working tree.
difit's comments are published, and stay while difit does not answer. Leaving
does not wait for a pass that hangs, in Git or on the way to GitHub: each of the
two tests for that takes two seconds.

In `apps/difit-wrapper/src/git_watcher.rs`, replace:

```rust
    #[test]
    fn a_signature_source_reads_the_latest_value() {
        let source = super::SignatureSource::fixed(Some("sig".to_owned()));
        assert_eq!(source.current().as_deref(), Some("sig"));
        assert_eq!(super::SignatureSource::default().current(), None);
```

with:

```rust
    use std::fs;
    use std::path::Path;
    use std::thread;
    use std::time::Instant;

    use super::*;
    use crate::protocol::git_inputs::git_command;

    fn run_git(root: &Path, arguments: &[&str]) {
        let status = git_command(root).args(arguments).status().unwrap();
        assert!(status.success(), "git {arguments:?}");
    }

    /// Wait until `is_done`.
    fn wait_until(what: &str, is_done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !is_done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_signature_is_known_at_once_and_follows_the_working_tree() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        run_git(root, &["init", "-q"]);
        let watch = watch_signature(root.to_path_buf(), Duration::from_millis(5)).unwrap();
        let first = watch.latest().expect("a signature before the first run");
        fs::write(root.join("new.txt"), "new\n").unwrap();
        wait_until("another signature", || {
            watch.latest().as_ref() != Some(&first)
        });
    }

    #[test]
    fn leaving_waits_two_seconds_for_a_git_call_that_hangs() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::write(root.join("file.txt"), "one\n").unwrap();
        run_git(root, &["init", "-q"]);
        run_git(root, &["add", "file.txt"]);
        let author = ["-c", "user.name=test", "-c", "user.email=test@example.com"];
        run_git(root, &[&author[..], &["commit", "-qm", "one"]].concat());
        let watch = watch_signature(root.to_path_buf(), Duration::from_millis(5)).unwrap();
        // Git runs this in the root for each changed file it compares.
        let hang = "touch hangs; until test -e go-on; do sleep 0.01; done; true";
        run_git(root, &["config", "diff.external", hang]);
        fs::write(root.join("file.txt"), "two\n").unwrap();
        wait_until("a call that hangs", || root.join("hangs").exists());

        let left_at = Instant::now();
        drop(watch);
        let waited = left_at.elapsed();

        fs::write(root.join("go-on"), "").unwrap();
        assert!(waited >= Duration::from_secs(2), "{waited:?}");
```

Create `apps/difit-wrapper/src/difit/poller_watch_tests.rs`:

```rust
//! The watcher that polls difit, against a stand-in server.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Instant;

use tiny_http::{Response, Server};

use super::*;

/// Wait until `condition` holds.
fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_watcher_publishes_difits_comments_and_keeps_them_while_difit_is_away() {
    let difit = Arc::new(Server::http("127.0.0.1:0").unwrap());
    let port = difit.server_addr().to_ip().unwrap().port();
    let requests = Arc::new(AtomicUsize::new(0));
    let (server, seen) = (Arc::clone(&difit), Arc::clone(&requests));
    let answers = thread::spawn(move || {
        for request in server.incoming_requests() {
            assert_eq!(request.url(), "/api/comments-json");
            let is_first = seen.fetch_add(1, Ordering::SeqCst) == 0;
            let answer = if is_first {
                Response::from_string(r#"{"version": 4, "threads": []}"#)
            } else {
                Response::from_string("restarting").with_status_code(503)
            };
            request.respond(answer).unwrap();
        }
    });
    let parts = parts(&Arc::default(), SharedRegistry::in_memory());
    let mut poller = watch_comments(port, Duration::from_millis(5), parts).unwrap();
    wait_until("three requests", || requests.load(Ordering::SeqCst) >= 3);
    assert_eq!(poller.latest().unwrap().version, 4);
    assert!(poller.stop());
    difit.unblock();
    answers.join().unwrap();
}

/// A GitHub pass that goes on when the other end of `goes_on` is dropped.
struct HangingPass {
    hangs: Sender<()>,
    goes_on: Receiver<()>,
}

impl GithubPass for HangingPass {
    fn tick(&mut self, _snapshot: &Snapshot, _unplaced: &HashSet<String>) -> Option<DifitSnapshot> {
        let _ = self.hangs.send(());
        let _ = self.goes_on.recv();
        None
    }
}

#[test]
fn leaving_waits_two_seconds_for_a_github_pass_that_hangs() {
    let difit = Arc::new(Server::http("127.0.0.1:0").unwrap());
    let port = difit.server_addr().to_ip().unwrap().port();
    let server = Arc::clone(&difit);
    let answers = thread::spawn(move || {
        for request in server.incoming_requests() {
            let answer = Response::from_string(r#"{"version": 4, "threads": []}"#);
            let _ = request.respond(answer);
        }
    });
    let (hangs, has_hung) = mpsc::channel();
    let (go_on, goes_on) = mpsc::channel();
    let mut parts = parts(&Arc::default(), SharedRegistry::in_memory());
    parts.github = Some(Box::new(HangingPass { hangs, goes_on }));
    let poller = watch_comments(port, Duration::from_millis(5), parts).unwrap();
    let is_hanging = has_hung.recv_timeout(Duration::from_secs(10));
    is_hanging.expect("a GitHub pass");

    let left_at = Instant::now();
    drop(poller);
    let waited = left_at.elapsed();

    drop(go_on);
    difit.unblock();
    answers.join().unwrap();
    assert!(waited >= Duration::from_secs(2), "{waited:?}");
}
```

In `apps/difit-wrapper/src/difit/poller_tests.rs`, replace:

```rust

use serde_json::json;
```

with:

```rust

use avandar_tui_tasks::LatestValue;
use serde_json::json;
```

In `apps/difit-wrapper/src/difit/poller_tests.rs`, delete:

```rust
use crate::git_watcher::SignatureSource;
```

In `apps/difit-wrapper/src/difit/poller_tests.rs`, replace:

```rust
        signature: SignatureSource::default(),
```

with:

```rust
        signature: LatestValue::default(),
```

In `apps/difit-wrapper/src/difit/poller_tests.rs`, replace:

```rust
mod pull_recovery;
```

with:

```rust
mod pull_recovery;
#[path = "poller_watch_tests.rs"]
mod watch;
```

In `apps/difit-wrapper/src/difit/poller_pull_recovery_tests.rs`, replace:

```rust
use crate::github::sync::SyncPorts;
```

with:

```rust
use crate::github::sync::SyncPorts;
use std::sync::Mutex;
```

- [ ] **Step 2: Use the new types where tests build a review**

In `apps/difit-wrapper/src/bridge/sync_tests.rs`, replace:

```rust

use serde_json::{Value, json};
```

with:

```rust

use avandar_tui_tasks::LatestValue;
use serde_json::{Value, json};
```

In `apps/difit-wrapper/src/bridge/sync_tests.rs`, delete:

```rust
use crate::git_watcher::SignatureSource;
```

In `apps/difit-wrapper/src/bridge/sync_tests.rs`, replace:

```rust
        signature: SignatureSource::fixed(Some("sig".into())),
```

with:

```rust
        signature: LatestValue::new(Some("sig".into())),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use crate::git_watcher::GitWatcher;
```

with:

```rust
use crate::git_watcher::watch_signature;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        git_watcher: GitWatcher::start(repo_root.clone(), Duration::from_millis(10)),
```

with:

```rust
        git_watcher: watch_signature(repo_root.clone(), Duration::from_millis(10)).unwrap(),
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, replace:

```rust

use dif::bridge::difit_api::{DifitComments, DifitHttp};
```

with:

```rust

use avandar_tui_tasks::LatestValue;
use dif::bridge::difit_api::{DifitComments, DifitHttp};
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, delete:

```rust
use dif::git_watcher::SignatureSource;
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, replace:

```rust
            signature: SignatureSource::fixed(Some("live".into())),
```

with:

```rust
            signature: LatestValue::new(Some("live".into())),
```

In `apps/difit-wrapper/tests/launch_files.rs`, replace:

```rust

use dif::bridge::difit_api::DifitComments;
```

with:

```rust

use avandar_tui_tasks::LatestValue;
use dif::bridge::difit_api::DifitComments;
```

In `apps/difit-wrapper/tests/launch_files.rs`, delete:

```rust
use dif::git_watcher::SignatureSource;
```

In `apps/difit-wrapper/tests/launch_files.rs`, replace:

```rust
            signature: SignatureSource::default(),
```

with:

```rust
            signature: LatestValue::default(),
```

- [ ] **Step 3: Run them**

Run:

```sh
cargo test --lib
```

Expected: FAIL to compile, with ``unresolved import `avandar_tui_tasks` ``,
``cannot find function `watch_signature` in this scope`` and
``cannot find function `watch_comments` in this scope``.

- [ ] **Step 4: Depend on the crate**

In `apps/difit-wrapper/Cargo.toml`, before:

```toml
# Colors by role for the terminal's background, and text measured in cells.
```

add:

```toml
# Watchers on their own threads, and requests handed from one thread to another.
avandar-tui-tasks = { git = "https://github.com/AvandarLabs/avandar-tui-kit", rev = "0000000000000000000000000000000000000000" }
```

- [ ] **Step 5: Pin all four to the newest commit of the toolkit's `main`**

Run:

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo update -p avandar-tui-term -p avandar-tui-widgets -p ratatui-mouse
git diff Cargo.toml Cargo.lock
```

Expected: the four `rev` values are the same 40 characters. In the lockfile
`avandar-tui-tasks` is new, the three other toolkit crates have the new commit,
and no other package changes its version.

- [ ] **Step 6: Watch the signature**

Replace all of `apps/difit-wrapper/src/git_watcher.rs` with:

```rust
//! Background watcher that publishes the repo's diff signature.
//!
//! `dif` uses this to notice when the code `difit` is showing has changed (a
//! claude edit or commit, or the user's own edits) so it can warn that a
//! `difit` restart is needed to see the new diff. A dedicated thread keeps the
//! (subprocess-spawning) git calls off the 50ms UI loop; the event loop just
//! reads the latest signature and decides when to warn.

use std::path::PathBuf;
use std::time::Duration;

use avandar_tui_tasks::{TaskError, Watch, WatchSettings};

use crate::git;

/// Watch `repo_root`, recomputing its diff signature every `interval`.
///
/// The first signature is computed before the thread starts, so readers have
/// one at once. A signature that cannot be computed keeps the one before it.
pub fn watch_signature(repo_root: PathBuf, interval: Duration) -> Result<Watch<String>, TaskError> {
    let mut settings = WatchSettings::default();
    settings.interval = interval;
    let first = git::diff_signature(&repo_root);
    Watch::start(settings, first, move |_| git::diff_signature(&repo_root))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::thread;
    use std::time::Instant;

    use super::*;
    use crate::protocol::git_inputs::git_command;

    fn run_git(root: &Path, arguments: &[&str]) {
        let status = git_command(root).args(arguments).status().unwrap();
        assert!(status.success(), "git {arguments:?}");
    }

    /// Wait until `is_done`.
    fn wait_until(what: &str, is_done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !is_done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_signature_is_known_at_once_and_follows_the_working_tree() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        run_git(root, &["init", "-q"]);
        let watch = watch_signature(root.to_path_buf(), Duration::from_millis(5)).unwrap();
        let first = watch.latest().expect("a signature before the first run");
        fs::write(root.join("new.txt"), "new\n").unwrap();
        wait_until("another signature", || {
            watch.latest().as_ref() != Some(&first)
        });
    }

    #[test]
    fn leaving_waits_two_seconds_for_a_git_call_that_hangs() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::write(root.join("file.txt"), "one\n").unwrap();
        run_git(root, &["init", "-q"]);
        run_git(root, &["add", "file.txt"]);
        let author = ["-c", "user.name=test", "-c", "user.email=test@example.com"];
        run_git(root, &[&author[..], &["commit", "-qm", "one"]].concat());
        let watch = watch_signature(root.to_path_buf(), Duration::from_millis(5)).unwrap();
        // Git runs this in the root for each changed file it compares.
        let hang = "touch hangs; until test -e go-on; do sleep 0.01; done; true";
        run_git(root, &["config", "diff.external", hang]);
        fs::write(root.join("file.txt"), "two\n").unwrap();
        wait_until("a call that hangs", || root.join("hangs").exists());

        let left_at = Instant::now();
        drop(watch);
        let waited = left_at.elapsed();

        fs::write(root.join("go-on"), "").unwrap();
        assert!(waited >= Duration::from_secs(2), "{waited:?}");
    }
}
```

- [ ] **Step 7: Watch difit**

In `apps/difit-wrapper/src/difit/poller.rs`, replace:

```rust
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

```

with:

```rust
use std::time::Duration;

use avandar_tui_tasks::{TaskError, Watch, WatchSettings};
```

In `apps/difit-wrapper/src/difit/poller.rs`, replace:

```rust
/// Handle to the running poller thread and the latest snapshot it has seen.
pub struct Poller {
    latest: Arc<Mutex<Option<Snapshot>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Poller {
    /// Poll difit on `port` every `interval` until [`Poller::stop`] or drop.
    #[must_use]
    pub fn start(port: u16, interval: Duration, mut parts: PollerParts) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let handle = {
            let latest = Arc::clone(&latest);
            let stop = Arc::clone(&stop);
            thread::spawn(move || run(port, interval, &latest, &stop, &mut parts))
        };
        Self {
            latest,
            stop,
            handle: Some(handle),
        }
    }

    /// A clone of the most recent snapshot, if any has been fetched.
    #[must_use]
    pub fn latest(&self) -> Option<Snapshot> {
        self.latest.lock().ok().and_then(|guard| guard.clone())
    }

    /// Signal the thread to stop and join it.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Poller {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(
    port: u16,
    interval: Duration,
    latest: &Arc<Mutex<Option<Snapshot>>>,
    stop: &Arc<AtomicBool>,
    parts: &mut PollerParts,
) {
    let url = format!("http://localhost:{port}/api/comments-json");
    while !stop.load(Ordering::Relaxed) {
        if let Some(snapshot) =
            fetch_for_selection(&url, parts).and_then(|(raw, revision, draft_revision)| {
                tick_at_draft_revision(parts, &raw, revision, draft_revision)
            })
            && let Ok(mut slot) = latest.lock()
        {
            *slot = Some(snapshot);
        }
        sleep_interruptible(interval, stop);
    }
```

with:

```rust
/// Poll difit on `port` every `interval` until the watch stops or is dropped.
///
/// A pass that brings nothing (difit is restarting, or the selection moved
/// while it ran) keeps the latest snapshot.
pub fn watch_comments(
    port: u16,
    interval: Duration,
    mut parts: PollerParts,
) -> Result<Watch<Snapshot>, TaskError> {
    let url = format!("http://localhost:{port}/api/comments-json");
    let mut settings = WatchSettings::default();
    settings.interval = interval;
    Watch::start(settings, None, move |_| {
        let (raw, revision, draft_revision) = fetch_for_selection(&url, &parts)?;
        tick_at_draft_revision(&mut parts, &raw, revision, draft_revision)
    })
```

In `apps/difit-wrapper/src/difit/poller.rs`, delete:

```rust
/// Sleep `interval`, waking every 100 ms to notice the stop flag.
fn sleep_interruptible(interval: Duration, stop: &Arc<AtomicBool>) {
    let tick = Duration::from_millis(100);
    let mut elapsed = Duration::ZERO;
    while elapsed < interval && !stop.load(Ordering::Relaxed) {
        thread::sleep(tick);
        elapsed += tick;
    }
}

```

- [ ] **Step 8: Start and read them**

In `apps/difit-wrapper/src/bridge/sync.rs`, replace:

```rust
use std::path::{Path, PathBuf};
```

with:

```rust
use std::path::{Path, PathBuf};

use avandar_tui_tasks::LatestValue;
```

In `apps/difit-wrapper/src/bridge/sync.rs`, delete:

```rust
use crate::git_watcher::SignatureSource;
```

In `apps/difit-wrapper/src/bridge/sync.rs`, replace:

```rust
    pub signature: SignatureSource,
```

with:

```rust
    pub signature: LatestValue<String>,
```

In `apps/difit-wrapper/src/bridge/sync.rs`, replace:

```rust
            self.config.signature.current().unwrap_or_default()
```

with:

```rust
            self.config.signature.latest().unwrap_or_default()
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_tasks::{LatestValue, TaskError, Watch};
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, replace:

```rust
use crate::difit::poller::{Poller, PollerParts};
use crate::difit::server;
use crate::git_watcher::{GitWatcher, SignatureSource};
```

with:

```rust
use crate::difit::imports::Snapshot;
use crate::difit::poller::{PollerParts, watch_comments};
use crate::difit::server;
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, replace:

```rust
    git_watcher: GitWatcher,
```

with:

```rust
    git_watcher: Watch<String>,
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, replace:

```rust
        poller: start_poller(target, &channels, git_watcher.signature_source()),
```

with:

```rust
        poller: start_poller(target, &channels, git_watcher.reader())?,
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, replace:

```rust
    signature: SignatureSource,
) -> Poller {
```

with:

```rust
    signature: LatestValue<String>,
) -> Result<Watch<Snapshot>, TaskError> {
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, replace:

```rust
    Poller::start(target.port, Duration::from_secs(1), parts)
```

with:

```rust
    watch_comments(target.port, Duration::from_secs(1), parts)
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, replace:

```rust
    channels: &web::CommentChannels,
    signature: SignatureSource,
) -> BridgeConfig {
```

with:

```rust
    channels: &web::CommentChannels,
    signature: LatestValue<String>,
) -> BridgeConfig {
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_tasks::Watch;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use crate::difit::imports::reviewer_name;
use crate::difit::poller::Poller;
use crate::difit::server;
use crate::git::{self, Git};
use crate::git_watcher::GitWatcher;
```

with:

```rust
use crate::difit::imports::{Snapshot, reviewer_name};
use crate::difit::server;
use crate::git::{self, Git};
use crate::git_watcher::watch_signature;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
    git_watcher: GitWatcher,
    difit: PtyPane,
    poller: Poller,
```

with:

```rust
    git_watcher: Watch<String>,
    difit: PtyPane,
    poller: Watch<Snapshot>,
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
    let git_watcher = GitWatcher::start(target.repo_root.clone(), Duration::from_secs(1));
```

with:

```rust
    let git_watcher = watch_signature(target.repo_root.clone(), Duration::from_secs(1))?;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        served_sig: surface.git_watcher.current(),
```

with:

```rust
        served_sig: surface.git_watcher.latest(),
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use std::path::PathBuf;
```

with:

```rust
use std::path::PathBuf;
use std::sync::Arc;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use crate::difit::poller::Poller;
use crate::git_watcher::GitWatcher;
```

with:

```rust
use crate::difit::imports::Snapshot;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use super::main_diff_view::MainDiffView;
```

with:

```rust
use super::main_diff_view::MainDiffView;
use avandar_tui_tasks::Watch;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub poller: Option<Poller>,
    /// Background watcher for code changes (so we can warn a restart is needed).
    pub git_watcher: GitWatcher,
    /// The diff signature difit is currently showing. A divergence means the
    /// code changed since launch (or the last restart).
    pub served_sig: Option<String>,
```

with:

```rust
    pub poller: Option<Watch<Snapshot>>,
    /// Background watcher for code changes (so we can warn a restart is needed).
    pub git_watcher: Watch<String>,
    /// The diff signature difit is currently showing. A divergence means the
    /// code changed since launch (or the last restart).
    pub served_sig: Option<Arc<String>>,
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub warned_sig: Option<String>,
```

with:

```rust
    pub warned_sig: Option<Arc<String>>,
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
use avandar_tui_widgets::style::theme::Role;

use crate::difit::poller::Poller;
```

with:

```rust
use avandar_tui_tasks::Watch;
use avandar_tui_widgets::style::theme::Role;

```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
        if let Some(snapshot) = self.poller.as_ref().and_then(Poller::latest) {
```

with:

```rust
        if let Some(snapshot) = self.poller.as_ref().and_then(Watch::latest) {
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
        let Some(current) = self.git_watcher.current() else {
```

with:

```rust
        let Some(current) = self.git_watcher.latest() else {
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
        if self.warned_sig.as_deref() != Some(current.as_str()) {
```

with:

```rust
        if self.warned_sig.as_ref() != Some(&current) {
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        self.served_sig = self.git_watcher.current();
```

with:

```rust
        self.served_sig = self.git_watcher.latest();
```

- [ ] **Step 9: Run the tests**

Run:

```sh
cargo test --lib && cargo test --test launch_files --test difit_bridge_live
```

Expected: PASS, 618 tests in the library and 8 in the two files.

- [ ] **Step 10: Commit**

```sh
git add Cargo.toml Cargo.lock src/git_watcher.rs src/difit src/bridge/sync.rs src/bridge/sync_tests.rs src/tui/startup src/tui/app tests/difit_bridge_live.rs tests/launch_files.rs
git commit -m "refactor(difit-wrapper): run the watchers with avandar-tui-tasks"
```

### Task 2: Changes that have settled

**Files:** `src/tui/app/llm_tests.rs`, `src/tui/app/llm.rs`,
`src/tui/app/select_tests.rs`, `src/tui/app/mod.rs`,
`src/tui/app/diff_settlement.rs`, `src/tui/startup/mod.rs`

- [ ] **Step 1: Write the failing tests**

They call the step that acts on a signature with the time as an argument, and
read the log view.

Create `apps/difit-wrapper/src/tui/app/llm_tests.rs`:

```rust
//! What a settled code change does, on a clock the tests move.

use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::buffer::Cell;

use super::super::select::tests::{fixture, frame};
use super::App;
use crate::tui::main_diff_view::MainDiffView;

/// How long a signature has to hold steady.
const SETTLE: Duration = Duration::from_secs(3);

/// Whether the log view shows a warning about newer code. Empties the view.
fn take_warning(app: &mut App) -> bool {
    app.active_diff_view = MainDiffView::Log;
    let buffer = frame(app).backend().buffer().clone();
    let text: String = buffer.content().iter().map(Cell::symbol).collect();
    app.difit.write_to_screen("\x1b[2J\x1b[H");
    text.contains("changes detected")
}

#[test]
fn each_signature_that_holds_steady_warns_once_unless_difit_serves_it() {
    let (_dir, mut app) = fixture();
    let [served, first, second] =
        ["served", "first", "second"].map(|signature| Arc::new(signature.to_owned()));
    app.served_sig = Some(Arc::clone(&served));
    let start = Instant::now();
    let steps = [
        (&first, 0, false),
        (&first, 2, false),
        (&first, 3, true),
        (&first, 4, false),
        (&second, 5, false),
        (&second, 8, true),
        (&served, 9, false),
        (&served, 12, false),
        (&second, 13, false),
        (&second, 16, true),
    ];
    for (signature, seconds, has_warned) in steps {
        app.note_signature(signature, start + Duration::from_secs(seconds));
        assert_eq!(take_warning(&mut app), has_warned, "after {seconds} s");
    }
}

#[test]
fn a_failed_dismissal_is_tried_again_after_a_pause() {
    let (_dir, mut app) = fixture();
    let viewed = app.storage.paths.viewed_json();
    fs::write(&viewed, "not json").unwrap();
    let signature = Arc::new("new".to_owned());
    let start = Instant::now();
    app.note_signature(&signature, start);
    let settled = start + SETTLE;
    assert!(app.diff_settlement.is_due(settled));
    app.note_signature(&signature, settled);
    assert!(!app.diff_settlement.is_due(settled + SETTLE / 2));
    let retry = settled + SETTLE * 2;
    assert!(app.diff_settlement.is_due(retry));
    fs::remove_file(&viewed).unwrap();
    app.note_signature(&signature, retry);
    assert!(!app.diff_settlement.is_due(retry + SETTLE * 2));
}
```

Append to `apps/difit-wrapper/src/tui/app/llm.rs`:

```rust
#[cfg(test)]
#[path = "llm_tests.rs"]
mod tests;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use crate::tui::app::DiffSettlement;
```

with:

```rust
use crate::tui::app::create_change_debouncer;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        diff_settlement: DiffSettlement::default(),
```

with:

```rust
        diff_settlement: create_change_debouncer(),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
fn frame(app: &mut App) -> Terminal<TestBackend> {
```

with:

```rust
pub(in crate::tui::app) fn frame(app: &mut App) -> Terminal<TestBackend> {
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib tui::app
```

Expected: FAIL to compile, with
``unresolved import `crate::tui::app::create_change_debouncer` `` and
``no method named `note_signature` found for struct `app::App` ``.

- [ ] **Step 3: Wait with the debouncer**

A pause after a failed dismissal starts when the attempt ended, so the time it
took is added.

Delete `apps/difit-wrapper/src/tui/app/diff_settlement.rs`.

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_tasks::Watch;
```

with:

```rust
use avandar_tui_tasks::{ValueDebounceSettings, ValueDebouncer, Watch};
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, delete:

```rust
mod diff_settlement;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, delete:

```rust

pub(crate) use diff_settlement::DiffSettlement;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
const LLM_ATTRIBUTION_WINDOW: Duration = Duration::from_secs(120);
```

with:

```rust
const LLM_ATTRIBUTION_WINDOW: Duration = Duration::from_secs(120);

/// Waits for a diff signature to hold steady, and as long again after a viewed
/// dismissal that failed.
pub(crate) fn create_change_debouncer() -> ValueDebouncer<Arc<String>> {
    let mut settings = ValueDebounceSettings::default();
    settings.window = CODE_CHANGE_SETTLE;
    settings.retry_delay = CODE_CHANGE_SETTLE;
    ValueDebouncer::new(settings)
}
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub(crate) diff_settlement: DiffSettlement,
```

with:

```rust
    pub(crate) diff_settlement: ValueDebouncer<Arc<String>>,
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust

use std::time::Instant;
```

with:

```rust

use std::sync::Arc;
use std::time::Instant;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
        let Some(current) = self.git_watcher.latest() else {
            return;
        };
        let now = Instant::now();
        let served = self.served_sig.get_or_insert_with(|| current.clone());
        if !self.diff_settlement.observe(&current, now) {
            return;
        }
        let matches_served = current == *served;
        if self.diff_settlement.needs_dismissal(now) {
            let succeeded = self.dismiss_changed_viewed();
            self.diff_settlement
                .record_dismissal(Instant::now(), succeeded);
```

with:

```rust
        if let Some(current) = self.git_watcher.latest() {
            self.note_signature(&current, Instant::now());
        }
    }

    /// Act on the signature the repository has at `now`, once it has settled.
    fn note_signature(&mut self, current: &Arc<String>, now: Instant) {
        let served = self.served_sig.get_or_insert_with(|| Arc::clone(current));
        let matches_served = current == served;
        self.diff_settlement.observe(current, now);
        if self.diff_settlement.settled_value(now).is_none() {
            return;
        }
        if self.diff_settlement.is_due(now) {
            let started = Instant::now();
            let has_succeeded = self.dismiss_changed_viewed();
            self.diff_settlement
                .record_attempt(now + started.elapsed(), has_succeeded);
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
        if self.warned_sig.as_ref() != Some(&current) {
```

with:

```rust
        if self.warned_sig.as_ref() != Some(current) {
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            self.warned_sig = Some(current);
```

with:

```rust
            self.warned_sig = Some(Arc::clone(current));
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use super::app::{App, DiffSettlement, Panel};
```

with:

```rust
use super::app::{App, Panel, create_change_debouncer};
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        diff_settlement: DiffSettlement::default(),
```

with:

```rust
        diff_settlement: create_change_debouncer(),
```

- [ ] **Step 4: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS, 135 tests. Two of them are in `tui::app::llm`.

- [ ] **Step 5: Commit**

```sh
git add src/tui/app src/tui/startup/mod.rs
git commit -m "refactor(difit-wrapper): debounce code changes with avandar-tui-tasks"
```

### Task 3: Requests from the browser

**Files:** `src/inject/mode.rs`, `src/web/review_routes_gate_tests.rs`,
`src/web/server.rs`, `src/web/shell_routes.rs`, `src/web/mod.rs`

- [ ] **Step 1: Write the tests**

Four senders and one taker run at once: no id is lost and none comes twice.

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use std::collections::HashSet;
    use std::thread::{self, ScopedJoinHandle};

```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
        assert!(control.take_send_now().is_empty());
```

with:

```rust
        assert!(control.take_send_now().is_empty());
    }

    #[test]
    fn requests_that_arrive_together_lose_no_id_and_repeat_none() {
        let control = DispatchControl::new();
        let send = |sender: usize| {
            for request in 0..50 {
                let ids = ["a", "b"].map(|part| format!("{sender}-{request}-{part}"));
                control.request_send_now(ids.to_vec());
            }
        };
        let taken = thread::scope(|scope| {
            let senders = [0, 1, 2, 3].map(|sender| scope.spawn(move || send(sender)));
            let mut taken = Vec::new();
            while !senders.iter().all(ScopedJoinHandle::is_finished) {
                taken.extend(control.take_send_now());
            }
            taken.extend(control.take_send_now());
            taken
        });
        assert_eq!(taken.len(), 400);
        assert_eq!(taken.iter().collect::<HashSet<_>>().len(), 400);
```

In `apps/difit-wrapper/src/web/review_routes_gate_tests.rs`, replace:

```rust

use tiny_http::{Response, Server};
```

with:

```rust

use avandar_tui_tasks::TakeOnce;
use tiny_http::{Response, Server};
```

In `apps/difit-wrapper/src/web/review_routes_gate_tests.rs`, replace:

```rust
        regen: Arc::default(),
```

with:

```rust
        regen: TakeOnce::default(),
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib -- web:: inject::mode
```

Expected: FAIL to compile, with ``mismatched types`` at `regen` in
`review_routes_gate_tests.rs`: ``expected `Arc<Atomic<bool>>` ``.

- [ ] **Step 3: Leave requests in slots**

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
//! crosses threads (shell server ↔ event loop), so it is atomics plus one small
//! lock for those ids.
```

with:

```rust
//! crosses threads (shell server ↔ event loop): the mode and the count are
//! atomics, and a request is left in a slot that the event loop empties.
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
```

with:

```rust
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use avandar_tui_tasks::TakeOnce;
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
    send_all: AtomicBool,
    queued: AtomicUsize,
    send_now: Mutex<Vec<String>>,
```

with:

```rust
    send_all: TakeOnce<()>,
    queued: AtomicUsize,
    send_now: TakeOnce<Vec<String>>,
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
            send_all: AtomicBool::new(false),
            queued: AtomicUsize::new(0),
            send_now: Mutex::new(Vec::new()),
```

with:

```rust
            send_all: TakeOnce::new(),
            queued: AtomicUsize::new(0),
            send_now: TakeOnce::new(),
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
        self.send_all.store(true, Ordering::Relaxed);
```

with:

```rust
        self.send_all.put(());
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
        self.send_all.swap(false, Ordering::Relaxed)
```

with:

```rust
        self.send_all.take().is_some()
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
        if let Ok(mut ids) = self.send_now.lock() {
            ids.extend(message_ids);
        }
```

with:

```rust
        self.send_now.append(message_ids);
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
        self.send_now
            .lock()
            .map(|mut ids| std::mem::take(&mut *ids))
            .unwrap_or_default()
```

with:

```rust
        self.send_now.take().unwrap_or_default()
```

In `apps/difit-wrapper/src/web/server.rs`, replace:

```rust
use std::sync::atomic::{AtomicBool, AtomicU64};

```

with:

```rust
use std::sync::atomic::AtomicU64;

use avandar_tui_tasks::TakeOnce;
```

In `apps/difit-wrapper/src/web/server.rs`, replace:

```rust
    /// Set to `true` when the browser POSTs `/__wrap/regenerate`; the TUI event
    /// loop swaps it back to `false` and triggers a diff-guide regeneration.
    pub regen: Arc<AtomicBool>,
```

with:

```rust
    /// Left when the browser POSTs `/__wrap/regenerate`; the TUI event loop takes
    /// it and triggers a diff-guide regeneration.
    pub regen: TakeOnce<()>,
```

In `apps/difit-wrapper/src/web/shell_routes.rs`, replace:

```rust
            // Signal the TUI event loop to regenerate the diff guide (it swaps
            // the flag back and types the request into the LLM pane).
            ctx.regen.store(true, Ordering::Relaxed);
```

with:

```rust
            // Signal the TUI event loop to regenerate the diff guide (it takes
            // the request and types it into the LLM pane).
            ctx.regen.put(());
```

In `apps/difit-wrapper/src/web/mod.rs`, replace:

```rust
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
```

with:

```rust
use std::sync::atomic::{AtomicU64, Ordering};
```

In `apps/difit-wrapper/src/web/mod.rs`, replace:

```rust
use anyhow::{Result, anyhow};
```

with:

```rust
use anyhow::{Result, anyhow};
use avandar_tui_tasks::TakeOnce;
```

In `apps/difit-wrapper/src/web/mod.rs`, replace:

```rust
    /// Shared with the server: set when the browser asks to regenerate the guide.
    regen: Arc<AtomicBool>,
```

with:

```rust
    /// Shared with the server: left when the browser asks to regenerate the guide.
    regen: TakeOnce<()>,
```

In `apps/difit-wrapper/src/web/mod.rs`, replace:

```rust
        let regen = Arc::new(AtomicBool::new(false));
```

with:

```rust
        let regen = TakeOnce::new();
```

In `apps/difit-wrapper/src/web/mod.rs`, replace:

```rust
            regen: Arc::clone(&regen),
```

with:

```rust
            regen: regen.clone(),
```

In `apps/difit-wrapper/src/web/mod.rs`, replace:

```rust
        self.regen.swap(false, Ordering::Relaxed)
```

with:

```rust
        self.regen.take().is_some()
```

- [ ] **Step 4: Run the tests**

Run:

```sh
cargo test --lib -- web:: inject::mode
cargo test --test web_shell -- --test-threads=1
```

Expected: PASS, 62 tests, then 18. The second file runs alone and one
test at a time because its tests pick free ports, and on macOS two of them can
pick the same one.

- [ ] **Step 5: Commit**

```sh
git add src/inject/mode.rs src/web
git commit -m "refactor(difit-wrapper): hand browser requests over in slots"
```

### Task 4: Finish

**Files:** `docs/architecture.md`, `docs/testing.md`, `docs/web-shell.md`

- [ ] **Step 1: Update the app's docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
├── git_watcher.rs     background thread publishing the repo's diff signature
```

with:

```markdown
├── git_watcher.rs     a watcher that publishes the repo's diff signature
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
│   └── poller.rs      background thread: seed sessions, sync PR state, and reconcile local threads
```

with:

```markdown
│   └── poller.rs      a watcher: seed sessions, sync PR state, and reconcile local threads
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
│   ├── mode.rs        DispatchControl: bulk vs eager, the send-all request, the held count (atomics)
```

with:

```markdown
│   ├── mode.rs        DispatchControl: bulk vs eager, the send-all request, the held count (atomics and request slots)
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  (`git rev-parse HEAD` + `status` + `diff HEAD`, hashed) and publishes it under
  a lock, so the UI loop can notice stale-diff state without spawning git itself.
```

with:

```markdown
  (`git rev-parse HEAD` + `status` + `diff HEAD`, hashed), so the UI loop can
  notice stale-diff state without spawning git itself.

The poller and the git watcher are `Watch`es of `avandar-tui-tasks`: one named
thread each that runs a pass, publishes what it brought, and waits a second. A
pass that brings nothing keeps the value from before, for example while difit
restarts. Leaving `dif` wakes a watcher that waits, and gives one that is in a
pass two seconds to finish. The browser shell's threads leave one-off requests
("Send all", "send now", regenerate the guide) in `TakeOnce` slots, and the
event loop takes each of them once.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
- compares the `GitWatcher`'s latest diff signature against the signature difit
  is currently showing (`served_sig`). When they diverge and the new signature
  holds steady for `CODE_CHANGE_SETTLE` (3s), it writes one restart
```

with:

```markdown
- compares the git watcher's latest diff signature against the signature difit
  is currently showing (`served_sig`). When they diverge and the new signature
  holds steady for `CODE_CHANGE_SETTLE` (3s, a `ValueDebouncer`), it dismisses
  the viewed files that changed and writes one restart
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
- `avandar-tui-term`, `avandar-tui-widgets` and `ratatui-mouse` come from one
  commit of
```

with:

```markdown
- `avandar-tui-term`, `avandar-tui-widgets`, `avandar-tui-tasks` and
  `ratatui-mouse` come from one commit of
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  and measures text in terminal cells. The third turns mouse events into
  gestures and selections. The three pins move together.
```

with:

```markdown
  and measures text in terminal cells. The third runs the watchers and hands
  requests from one thread to another. The fourth turns mouse events into
  gestures and selections. The four pins move together.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `tui::app::diff_settlement`: dismissal after returning to the served
  signature, and retry when dismissal fails.
```

with:

```markdown
- `git_watcher`: a signature before the first pass, and a new one after the
  working tree changes.
- `difit::poller` (`poller_watch_tests.rs`): what a stand-in difit answers is
  published, and kept while difit is away.
- `tui::app::llm`: one warning per signature that holds steady, none for the
  served one, a new warning after a revert, and retry when dismissal fails.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `inject::mode`: bulk is the default, send-all and send-now ids are taken once,
```

with:

```markdown
- `inject::mode`: bulk is the default, send-all and send-now ids are taken once,
  also when requests arrive together,
```

In `apps/difit-wrapper/docs/web-shell.md`, replace:

```markdown
1. The button `POST`s `/__wrap/regenerate`; the handler sets a shared
   `Arc<AtomicBool>` (`Ctx::regen`) and returns `202`. The button is then
```

with:

```markdown
1. The button `POST`s `/__wrap/regenerate`; the handler leaves a request
   in a shared slot (`Ctx::regen`) and returns `202`. The button is then
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 619 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone as in Task 3.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'sleep_interruptible|SignatureSource|GitWatcher|DiffSettlement|stop: Arc<AtomicBool>' src tests docs
```

Expected: no line.

- [ ] **Step 4: Commit and push the branch**

```sh
git add docs/architecture.md docs/testing.md docs/web-shell.md
git commit -m "docs(difit-wrapper): describe the watchers and the request slots"
git push -u origin HEAD
```

- [ ] **Step 5: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m4-dif-theme` while that one is open. Merging needs the maintainer's
approval, and the next dif slice may build on this branch until then.

Title: `refactor(difit-wrapper): run dif's watchers with avandar-tui-kit`

```markdown
dif's git watcher and comment poller are now `Watch`es of `avandar-tui-tasks`,
the wait for a settled change is its `ValueDebouncer`, and "Send all", "send
now" and "regenerate the guide" travel in its `TakeOnce` slots. dif's own
threads, stop flags, sleep loops and `DiffSettlement` are deleted.

What a person sees:

- Leaving dif waits up to two seconds for each of its two watchers when it is
  in the middle of a pass. It waited without a limit before.
- Nothing else. The warning about newer code, its wording and its timing are the
  same.

New tests cover the warning and its retry on a clock the tests move, the poller
against a stand-in difit, and browser requests that arrive together.

Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` in `apps/difit-wrapper`.
```

- [ ] **Step 6: Read the checks once the pull request is open into `develop`**

They run on pull requests into `develop`, not on pushed branches.

Run:

```sh
gh pr checks --watch
```

Expected: `difit-wrapper` and `lint-pr-title` succeed, and no job fails.

The slice has landed when that pull request is merged into `develop`. This plan
is deleted in the toolkit's repository by a docs change after that.
