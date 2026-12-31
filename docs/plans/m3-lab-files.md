# `m3-lab-files` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every driver and CI find a lab from one file named after its program, so a new lab edits no script, no list and no workflow.

**Architecture:** A registry in `rig/xterm` imports the files in `src/labs/`, checks each field and hands them to the argument parser, the harness, the help text and a new command that CI runs once per configuration. The Orca and iTerm2 drivers have a small registry of their own and ask the first one how to build a program. The tests of the rig move out of `rig/probe`, which a later slice removes, into a package of their own.

**Tech Stack:** Node 22 or later with its own test runner, Playwright and `@xterm/xterm` 6.0.0 as they are, bash, Python 3.9 or later, Rust 1.88 for `rig/checks`. No new dependency.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [`avandar-tui-term`, Labs described by files](../specs/avandar-tui-term.md#labs-described-by-files), [roadmap, Slices](../specs/roadmap.md#slices), [`docs/testing.md`](../testing.md).

---

## Before you start

Start on the prepared branch at the reviewed `main` commit. Follow the
[toolkit checks](README.md#toolkit-checks), including the lab setup.
Confirm that `m2-publish-ready` has landed:

```sh
test ! -e docs/plans/m2-publish-ready.md
ls release-plz.toml .github/workflows/release.yml scripts/ci/test
```

Expected: both files and the tests for `check_released`, `decide_release`
and `release_decision`.

The harness can run here:

```sh
cargo test -p rig-probe
npm --prefix rig/xterm test
```

Expected: no failing test. Record the Rust counts for the move in Task 1.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The `labs` directory does not exist, and scenarios are in `rig/xterm/src/scenarios/scenarios.mjs` | `test ! -e rig/xterm/src/labs && test -f rig/xterm/src/scenarios/scenarios.mjs` | Someone started this slice. Compare each task with what is there first. |
| `m2-publish-ready` changed `ci.yml` only outside the steps that run the harness | `grep -c "expected_compare.mjs" .github/workflows/ci.yml` prints 7 | Replace what those steps run now with the three `run_labs.mjs` commands of Task 9 |
| `rig/probe/tests` has seven test targets | `ls rig/probe/tests` lists four files and three directories, or five files and two directories | Move the additional ones in Task 1 too, with the same edit |

## Interfaces

### Consumes

Nothing from an earlier slice. The harness's own modules `bridge_server.mjs`, `cell_coords.mjs`, `ready_waiter.mjs`, `log_archive.mjs`, `pty_session.mjs` and `expected_compare.mjs` keep every export they have.

### Produces

Later slices add these files and edit nothing else under `rig/`:

| File | What it must export |
| --- | --- |
| `rig/xterm/src/labs/<program>.mjs` | A default object with `package`, `features`, `summary`, `defaultScenario`, `timeoutMs`, `scenarios`, `ci` and optionally `baselineFor`, as in [the spec](../specs/avandar-tui-term.md#labs-described-by-files) |
| `rig/orca/labs/<program>.mjs` | A default object with `defaultScenario` and `scenarios`, each `{ summary, isInAll, tmux, run }` |
| `rig/iterm2/driver/labs/<program>.py` | `DEFAULT_SCENARIO`, `SCENARIOS` (a dictionary from name to function), and optionally `IN_ALL` and `TMUX_MODES` |

What a scenario of a later slice calls:

```js
// rig/xterm/src/labs/support/managed_session.mjs
export async function withManagedSession(runtime, managedArgs, sessionCallback, sessionLabel);
// rig/xterm/src/labs/support/screen_rows.mjs: tmux's copy of the pane, or what xterm.js shows
export async function readScreenRows({ bridge, session, timeoutMs });
// rig/xterm/src/labs/support/measured.mjs: the entry of rig/expected for a configuration
export function readMeasured({ terminal = 'xterm', platform, tmux = 'none' });
export function buildMeasuredPath({ terminal = 'xterm', platform, tmux = 'none' }); // or null
// the bridge and the session a scenario gets
bridge.getScreenRows(timeoutMs);            // the text of each visible row
bridge.holdBackgroundReply(milliseconds);   // delays every later answer to OSC 11, 0 ends it
bridge.getTerminalState(timeoutMs);         // now also { activeBuffer, isCursorHidden }
session.captureScreenRows();                // tmux only
session.readPaneFlags();                    // tmux only: alternate_on, cursor_flag, mouse_*_flag
// runtime.configuration is { platform: 'linux' | 'macos' | 'windows', tmux: 'none' | 'stock' | 'full' }

// rig/orca/labs/support/terminal_session.mjs
export async function withOrcaSession(runtime, programArgs, runWithSession);
export function runToExit(runtime, programArgs);
```

```python
# rig/iterm2/driver/labs/support/__init__.py
def read_measured(tmux_mode: str | None) -> dict[str, object]: ...
def read_tmux_rows(vm: TartVm, session: ItermSession) -> list[str]: ...
```

```rust
// rig/checks/src/lib.rs, for the tests in rig/checks/tests
pub mod cmd_shim;
pub fn repository_root() -> PathBuf;
```

Commands: `node rig/xterm/src/describe_lab.mjs <program> [--cargo-args]` and `node rig/xterm/src/run_labs.mjs [--tmux stock|full] --log-dir <dir>`.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `rig/checks/` | Create | The runner, baseline and docs tests and the `.cmd` measurement, moved from `rig/probe`, and a test that no lab is named outside its files |
| `Cargo.toml`, `Cargo.lock`, `rig/probe/src/lib.rs` | Change | The new member, and the probe without `cmd_shim` |
| `rig/xterm/src/lab_registry.mjs` | Create | Finds, checks and selects labs and scenarios |
| `rig/xterm/src/labs/capability_probe.mjs`, `mouse_lab.mjs` | Create | The first two lab files |
| `rig/xterm/src/labs/capability_probe/`, `mouse_lab/`, `support/` | Create | Their scenarios, moved, and what every lab shares |
| `rig/xterm/src/tmux_version.mjs` | Create | One check that two directories need |
| `rig/xterm/src/scenario_runner.mjs`, `harness_help.mjs` | Create | Runs a scenario of a lab, and the help text built from the labs |
| `rig/xterm/src/scenarios/` | Delete | Replaced by the two rows above |
| `rig/xterm/src/describe_lab.mjs`, `run_labs.mjs` | Create | The two commands for the other drivers and for CI |
| `rig/xterm/src/args.mjs`, `harness.mjs`, `tmux_pane_gate.mjs`, `package.json` | Change | Read the registry, find every test |
| `rig/xterm/src/bridge_server.mjs`, `tmux_session.mjs`, `web/index.html` | Change | Rows, buffer, cursor, pane flags, a held color answer |
| `rig/xterm/test/**` | Change, create | The tests of all of it |
| `rig/orca/run.sh` | Change | Finds and builds the lab. The session is in Node. |
| `rig/orca/run_lab.mjs`, `rig/orca/labs/**` | Create | The Orca registry, session and labs |
| `rig/orca/mouse_lab.mjs` | Delete | Now `labs/mouse_lab/keyboard.mjs` |
| `rig/iterm2/driver/lab_registry.py`, `driver/labs/**` | Create | The iTerm2 registry and labs |
| `rig/iterm2/driver/*.py`, `rig/iterm2/run.sh` | Change | Read the registry |
| `.github/workflows/ci.yml` | Change | Runs every lab with one command per configuration |
| `docs/testing.md`, `docs/architecture.md`, `docs/terminals.md` | Change | How a lab is described, the new directory, one name |

## Rules for this slice

- Nothing a lab checks may change. The recorded answers in `rig/expected` and the assertions of X1 to X14 stay as they are: an assertion that fails is a mistake in the move.
- Three things a person can see do change. A program with no Orca lab file is refused there unless `--interactive` is given. `--interactive` prints every record of the program's log, also for the probe, where some were filtered. `./rig/iterm2/run.sh --help` needs `python3`.
- Keep the release tests, the macOS package dry run and the Windows feature
  checks for unpublished crates. Move the release script and workflow checks
  with `windows_runner_cli.rs`. Only the harness steps and the package that
  owns the shim test change in CI.
- Finish the normalizer hints and the shim citation before `m4-style` changes
  the width measurements in the same files.
- The rest is in [`CLAUDE.md`](../../CLAUDE.md) and [`docs/rules/`](../rules).

## Tasks

### Task 1: The tests of the rig get a package

A move, so the proof is that as many tests pass after it as before.

**Files:**

- Create: `rig/checks/Cargo.toml`, `rig/checks/src/lib.rs`
- Move: `rig/probe/tests/` and `rig/probe/src/cmd_shim.rs` to `rig/checks/`
- Change: `Cargo.toml`, `Cargo.lock`, `rig/probe/src/lib.rs`, `.github/workflows/ci.yml`, `docs/terminals.md`

- [ ] **Step 1: Count the tests**

Use the recorded baseline or run `cargo test -p rig-probe` in the same shell.

Expected on macOS: nine `test result` lines, all `ok`, with 118 passed tests together: 68, 4, 7, 7, 8, 10, 7, 7 and 0.

- [ ] **Step 2: Move the files**

Move `rig/probe/tests` to `rig/checks/tests`.

Move `rig/probe/src/cmd_shim.rs` to `rig/checks/src/cmd_shim.rs`.

Create `rig/checks/Cargo.toml`:

```toml
[package]
name = "rig-checks"
description = "Tests of the test rig itself: its runners, its docs, and its recorded answers."
publish = false
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
authors.workspace = true

[dev-dependencies]
# The width samples every recorded answer holds one value for.
rig-probe = { path = "../probe" }

[lints]
workspace = true
```

Create `rig/checks/src/lib.rs`:

```rust
//! Checks of the test rig itself, which no crate of the toolkit depends on.
//!
//! The tests run the runner scripts against stand-ins for Docker, Orca, Tart
//! and GitHub, and check the recorded answers and the docs. [`cmd_shim`] is the
//! measurement of how arguments cross a Windows `.cmd` file.

use std::path::{Path, PathBuf};

pub mod cmd_shim;

/// Returns the root of the repository, two levels above this package.
///
/// # Panics
///
/// Panics when the package was moved to a place with fewer parents.
#[must_use]
pub fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("rig/checks must sit two levels below the workspace root")
        .to_path_buf()
}
```

In `Cargo.toml`, replace:

```toml
members = ["crates/*", "rig/probe"]
```

with:

```toml
members = ["crates/*", "rig/checks", "rig/probe"]
```

In `rig/probe/src/lib.rs`, delete:

```rust
pub mod cmd_shim;
```

In `.github/workflows/ci.yml`, replace:

```yaml
          cargo +stable test -p rig-probe cmd_shim -- --nocapture | Tee-Object -FilePath target/ci-event-logs/windows/cmd-shim-test.log
```

with:

```yaml
          cargo +stable test -p rig-checks cmd_shim -- --nocapture | Tee-Object -FilePath target/ci-event-logs/windows/cmd-shim-test.log
```

- [ ] **Step 3: Use the shared root in every test**

In `rig/checks/tests/expected_baselines.rs`, replace:

```rust
use std::path::{Path, PathBuf};

```

with:

```rust

use rig_checks::repository_root;
```

In `rig/checks/tests/expected_baselines.rs`, delete:

```rust
fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

```

In `rig/checks/tests/iterm2_runner_cli/main.rs`, replace:

```rust
fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("rig/probe must sit two levels below workspace root")
        .to_path_buf()
}
```

with:

```rust
use rig_checks::repository_root;
```

In `rig/checks/tests/linux_runner_cli.rs`, replace:

```rust
use std::path::{Path, PathBuf};

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("rig/probe must sit two levels below workspace root")
        .to_path_buf()
}
```

with:

```rust
use std::path::PathBuf;

use rig_checks::repository_root;
```

In `rig/checks/tests/m0_docs_invariants.rs`, replace:

```rust
use std::path::{Path, PathBuf};
```

with:

```rust
use std::path::{Path, PathBuf};

use rig_checks::repository_root;
```

In `rig/checks/tests/m0_docs_invariants.rs`, replace:

```rust
    "rig/probe/tests/m0_docs_invariants.rs",
```

with:

```rust
    "rig/checks/tests/m0_docs_invariants.rs",
```

In `rig/checks/tests/m0_docs_invariants.rs`, delete:

```rust

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}
```

In `rig/checks/tests/orca_runner_cli/main.rs`, replace:

```rust
use std::path::{Path, PathBuf};

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("rig/probe must sit two levels below workspace root")
        .to_path_buf()
}
```

with:

```rust
use std::path::PathBuf;

use rig_checks::repository_root;
```

In `rig/checks/tests/orca_runner_tmux.rs`, replace:

```rust
use std::path::{Path, PathBuf};

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("rig/probe must sit two levels below workspace root")
        .to_path_buf()
}
```

with:

```rust
use std::path::PathBuf;

use rig_checks::repository_root;
```

In `rig/checks/tests/windows_runner_cli.rs`, replace:

```rust
use std::path::{Path, PathBuf};

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("rig/probe must sit two levels below workspace root")
        .to_path_buf()
}
```

with:

```rust

use rig_checks::repository_root;
```

- [ ] **Step 4: Name the new package where the measurement is cited**

Run: `perl -pi -e 's/rig_probe::cmd_shim/rig_checks::cmd_shim/' docs/terminals.md`

Expected: `git diff --stat docs/terminals.md` shows one changed line.

- [ ] **Step 5: Run them again**

Run: `cargo test -p rig-checks -p rig-probe`

Expected: PASS. Again 118 passed tests together. `cargo` added the `rig-checks` entry to `Cargo.lock` and nothing else: read that diff.

- [ ] **Step 6: Commit**

```sh
git add Cargo.toml Cargo.lock rig/checks rig/probe .github/workflows/ci.yml docs/terminals.md
git commit -m "test: give the rig's own tests a package"
```

### Task 2: A registry reads lab files

**Files:**

- Create: `rig/xterm/src/lab_registry.mjs`
- Change: `rig/xterm/package.json`
- Test: `rig/xterm/test/unit/lab_registry.test.mjs`, `rig/xterm/test/fixtures/sample_lab.mjs`

- [ ] **Step 1: Write the failing tests**

`npm test` finds every test file from now on, so a lab brings its own.

In `rig/xterm/package.json`, replace:

```json
    "test": "node --test --test-concurrency=1 test/unit/args.test.mjs test/unit/osc52.test.mjs test/unit/ready_waiter.test.mjs test/unit/pty_session.test.mjs test/unit/bridge_server.test.mjs test/unit/cell_coords.test.mjs test/unit/interactive_scenario.test.mjs test/unit/managed_session.test.mjs test/run_script.test.mjs test/tmux.test.mjs test/tmux_pane_gate.test.mjs test/log_archive/archive.test.mjs test/log_archive/lifecycle.test.mjs test/expected.test.mjs test/mouse.test.mjs"
```

with:

```json
    "test": "node --test --test-concurrency=1 \"test/**/*.test.mjs\""
```

Create `rig/xterm/test/fixtures/sample_lab.mjs`:

```js
/** A scenario descriptor that applies everywhere, with `overrides` on top. */
export function createSampleScenario(overrides = {}) {
  return {
    summary: 'A sample scenario',
    isInAll: true,
    tmux: ['none', 'stock', 'full'],
    platforms: ['linux', 'macos', 'windows'],
    run: async () => ({ scenario: 'sample' }),
    ...overrides,
  };
}

/** A lab as the registry returns it, with `overrides` on top. */
export function createSampleLab(name, overrides = {}) {
  return {
    name,
    package: 'sample-package',
    features: [],
    summary: 'A sample lab',
    defaultScenario: 'all',
    timeoutMs: 20000,
    scenarios: { first: createSampleScenario() },
    ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
    baselineFor: () => null,
    ...overrides,
  };
}
```

Create `rig/xterm/test/unit/lab_registry.test.mjs`:

```js
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import {
  canRunScenario,
  createConfiguration,
  findLab,
  LabFileError,
  listScenariosInAll,
  loadLabs,
} from '../../src/lab_registry.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';
import { withTempDirectory } from '../fixtures/temp_directory.mjs';

const VALID_LAB_SOURCE = `export default {
  package: 'sample-package', features: ['extra'], summary: 'A sample lab',
  defaultScenario: 'first', timeoutMs: 5000,
  scenarios: {
    first: { summary: 'First', isInAll: true, tmux: ['none'], platforms: ['linux'], run: () => {} },
  },
  ci: { scenario: 'all', tmux: ['none'] },
};
`;

async function withLabFiles(files, callback) {
  await withTempDirectory('tuikit-labs-', async (directory) => {
    for (const [fileName, source] of Object.entries(files)) {
      const filePath = path.join(directory, fileName);
      fs.mkdirSync(path.dirname(filePath), { recursive: true });
      fs.writeFileSync(filePath, source, 'utf8');
    }
    await callback(directory);
  });
}

test('loadLabs returns each descriptor by file name, sorted, and ignores subdirectories', async () => {
  const files = {
    'second_lab.mjs': VALID_LAB_SOURCE,
    'first_lab.mjs': VALID_LAB_SOURCE,
    'notes.txt': 'not a lab',
    'support/helper.mjs': 'throw new Error("a helper is not a lab");',
    'first_lab/scenarios.mjs': 'throw new Error("a scenario file is not a lab");',
  };
  await withLabFiles(files, async (directory) => {
    const labs = await loadLabs(directory);
    assert.deepEqual(labs.map((lab) => lab.name), ['first_lab', 'second_lab']);
    assert.equal(findLab(labs, 'second_lab').timeoutMs, 5000);
    assert.equal(findLab(labs, 'support'), null);
    assert.equal(labs[0].baselineFor({ platform: 'linux', tmux: 'none' }), null);
  });
});

test('loadLabs names the file and the field of a descriptor it cannot use', async () => {
  const brokenSources = [
    ['package', VALID_LAB_SOURCE.replace("'sample-package'", '7')],
    ['features', VALID_LAB_SOURCE.replace("['extra']", "'extra'")],
    ['summary', VALID_LAB_SOURCE.replace("summary: 'A sample lab'", "summary: ''")],
    ['defaultScenario', VALID_LAB_SOURCE.replace("defaultScenario: 'first'", "defaultScenario: 'missing'")],
    ['timeoutMs', VALID_LAB_SOURCE.replace('5000', '-1')],
    ['scenarios', VALID_LAB_SOURCE.replace(/scenarios: \{[\s\S]*?\n {2}\},/, 'scenarios: {},')],
    ['scenarios.first.isInAll', VALID_LAB_SOURCE.replace('isInAll: true', 'isInAll: 1')],
    ['scenarios.first.tmux', VALID_LAB_SOURCE.replace("tmux: ['none'], platforms", "tmux: ['tiny'], platforms")],
    ['scenarios.first.platforms', VALID_LAB_SOURCE.replace("['linux']", '[]')],
    ['scenarios.first.run', VALID_LAB_SOURCE.replace('run: () => {}', "run: 'later'")],
    ['scenarios.platform', VALID_LAB_SOURCE.replace("first: {", 'platform: {').replaceAll("'first'", "'platform'")],
    ['scenarios.all', VALID_LAB_SOURCE.replace("first: {", 'all: {').replaceAll("'first'", "'all'")],
    ['ci.scenario', VALID_LAB_SOURCE.replace("ci: { scenario: 'all'", "ci: { scenario: 'missing'")],
    ['ci.tmux', VALID_LAB_SOURCE.replace("'all', tmux: ['none']", "'all', tmux: []")],
    ['timeout', VALID_LAB_SOURCE.replace('timeoutMs: 5000', 'timeoutMs: 5000, timeout: 1')],
    ['baselineFor', VALID_LAB_SOURCE.replace('timeoutMs: 5000', "timeoutMs: 5000, baselineFor: 'x.json'")],
    ['default', 'export const lab = {};\n'],
  ];
  for (const [fieldPath, source] of brokenSources) {
    assert.notEqual(source, VALID_LAB_SOURCE, `the case for ${fieldPath} must change the source`);
    await withLabFiles({ 'broken_lab.mjs': source }, async (directory) => {
      await assert.rejects(loadLabs(directory), (error) => {
        assert.ok(error instanceof LabFileError, `${fieldPath}: ${error.stack}`);
        assert.ok(error.message.startsWith(`Lab file 'broken_lab.mjs': field '${fieldPath}' `), error.message);
        assert.ok(error.recoveryHint.includes('broken_lab.mjs'));
        return true;
      });
    });
  }
});

test('all lists what applies to a configuration in file order', () => {
  const lab = createSampleLab('sample_lab', {
    scenarios: {
      zulu: createSampleScenario(),
      alone: createSampleScenario({ isInAll: false }),
      unixOnly: createSampleScenario({ platforms: ['linux', 'macos'] }),
      alpha: createSampleScenario({ tmux: ['none'] }),
    },
  });
  const listNames = (configuration) => listScenariosInAll(lab, configuration).map(([name]) => name);
  assert.deepEqual(listNames({ platform: 'linux', tmux: 'none' }), ['zulu', 'unixOnly', 'alpha']);
  assert.deepEqual(listNames({ platform: 'windows', tmux: 'full' }), ['zulu']);
  assert.equal(canRunScenario(lab, 'alone', { platform: 'linux', tmux: 'full' }), true);
  assert.equal(canRunScenario(lab, 'alpha', { platform: 'linux', tmux: 'full' }), false);
  assert.equal(canRunScenario({ ...lab, scenarios: { alpha: lab.scenarios.alpha } }, 'all',
    { platform: 'linux', tmux: 'stock' }), false);
});

test('createConfiguration names platforms and tmux with the words of the descriptors', () => {
  assert.deepEqual(createConfiguration(null, 'darwin'), { platform: 'macos', tmux: 'none' });
  assert.deepEqual(createConfiguration('full', 'linux'), { platform: 'linux', tmux: 'full' });
  assert.deepEqual(createConfiguration(null, 'win32'), { platform: 'windows', tmux: 'none' });
});
```

- [ ] **Step 2: Run them and see them fail**

Run: `node --test rig/xterm/test/unit/lab_registry.test.mjs`

Expected: FAIL. `Cannot find module '…/rig/xterm/src/lab_registry.mjs'`.

- [ ] **Step 3: Write the registry**

Create `rig/xterm/src/lab_registry.mjs`:

```js
/**
 * Finds every laboratory from its descriptor file, `labs/<program>.mjs`, and
 * checks each field, so the harness, the other drivers and CI list no lab.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

/** Directory whose `.mjs` files each describe one laboratory. */
export const LABS_DIRECTORY = path.join(path.dirname(fileURLToPath(import.meta.url)), 'labs');

/** tmux configurations a scenario can apply to; `none` is xterm.js alone. */
export const TMUX_CONFIGURATIONS = Object.freeze(['none', 'stock', 'full']);

/** Platform names a scenario can apply to. */
export const PLATFORM_NAMES = Object.freeze(['linux', 'macos', 'windows']);

/** Scenario names every program has, so no descriptor may define them. */
export const BUILT_IN_SCENARIOS = Object.freeze(['all', 'passthrough']);

// `all` puts each scenario's result beside these fields of the report.
const REPORT_FIELDS = Object.freeze(['layer', 'platform', 'arch', 'program', 'tmuxConfig', 'scenario']);
const LAB_FIELDS = Object.freeze([
  'package', 'features', 'summary', 'defaultScenario', 'timeoutMs', 'scenarios', 'ci', 'baselineFor',
]);
const SCENARIO_FIELDS = Object.freeze(['summary', 'isInAll', 'tmux', 'platforms', 'run']);

/** A descriptor file that cannot be used, naming the file and the field. */
export class LabFileError extends Error {
  constructor(filePath, fieldPath, problem) {
    super(`Lab file '${path.basename(filePath)}': field '${fieldPath}' ${problem}.`);
    this.name = 'LabFileError';
    this.recoveryHint = `Correct '${fieldPath}' in '${filePath}'.`;
  }
}

function isPlainObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function isText(value) {
  return typeof value === 'string' && value.length > 0;
}

function isTextList(value) {
  return Array.isArray(value) && value.every(isText);
}

function isSubset(value, allowedValues) {
  return isTextList(value) && value.length > 0 && value.every((item) => allowedValues.includes(item));
}

function rejectUnknownFields(record, allowedFields, fieldPrefix, fail) {
  for (const fieldName of Object.keys(record)) {
    if (!allowedFields.includes(fieldName)) fail(`${fieldPrefix}${fieldName}`, 'is not a known field');
  }
}

function checkScenario(scenarioName, scenario, fail) {
  const prefix = `scenarios.${scenarioName}`;
  if ([...BUILT_IN_SCENARIOS, ...REPORT_FIELDS].includes(scenarioName)) fail(prefix, 'uses a reserved name');
  if (!isPlainObject(scenario)) fail(prefix, 'must be an object');
  rejectUnknownFields(scenario, SCENARIO_FIELDS, `${prefix}.`, fail);
  if (!isText(scenario.summary)) fail(`${prefix}.summary`, 'must be a non-empty string');
  if (typeof scenario.isInAll !== 'boolean') fail(`${prefix}.isInAll`, 'must be true or false');
  if (!isSubset(scenario.tmux, TMUX_CONFIGURATIONS)) {
    fail(`${prefix}.tmux`, `must list some of ${TMUX_CONFIGURATIONS.join(', ')}`);
  }
  if (!isSubset(scenario.platforms, PLATFORM_NAMES)) {
    fail(`${prefix}.platforms`, `must list some of ${PLATFORM_NAMES.join(', ')}`);
  }
  if (typeof scenario.run !== 'function') fail(`${prefix}.run`, 'must be a function');
}

function checkScenarioReference(scenarioName, scenarios, fieldPath, fail) {
  if (scenarioName !== 'all' && !Object.hasOwn(scenarios, scenarioName ?? '')) {
    fail(fieldPath, "must be 'all' or a key of 'scenarios'");
  }
}

function checkDescriptor(descriptor, fail) {
  if (!isPlainObject(descriptor)) fail('default', 'must be an exported object');
  rejectUnknownFields(descriptor, LAB_FIELDS, '', fail);
  if (!isText(descriptor.package)) fail('package', 'must be a non-empty string');
  if (!isTextList(descriptor.features)) fail('features', 'must be a list of strings');
  if (!isText(descriptor.summary)) fail('summary', 'must be a non-empty string');
  if (!Number.isInteger(descriptor.timeoutMs) || descriptor.timeoutMs <= 0) {
    fail('timeoutMs', 'must be a positive integer');
  }
  if (!isPlainObject(descriptor.scenarios) || Object.keys(descriptor.scenarios).length === 0) {
    fail('scenarios', 'must have at least one scenario');
  }
  for (const [scenarioName, scenario] of Object.entries(descriptor.scenarios)) {
    checkScenario(scenarioName, scenario, fail);
  }
  checkScenarioReference(descriptor.defaultScenario, descriptor.scenarios, 'defaultScenario', fail);
  if (!isPlainObject(descriptor.ci)) fail('ci', 'must be an object');
  rejectUnknownFields(descriptor.ci, ['scenario', 'tmux'], 'ci.', fail);
  checkScenarioReference(descriptor.ci.scenario, descriptor.scenarios, 'ci.scenario', fail);
  if (!isSubset(descriptor.ci.tmux, TMUX_CONFIGURATIONS)) {
    fail('ci.tmux', `must list some of ${TMUX_CONFIGURATIONS.join(', ')}`);
  }
  if (descriptor.baselineFor !== undefined && typeof descriptor.baselineFor !== 'function') {
    fail('baselineFor', 'must be a function');
  }
}

async function readLabFile(filePath) {
  const fail = (fieldPath, problem) => {
    throw new LabFileError(filePath, fieldPath, problem);
  };
  const descriptor = (await import(pathToFileURL(filePath).href)).default;
  checkDescriptor(descriptor, fail);
  return Object.freeze({
    ...descriptor,
    baselineFor: descriptor.baselineFor ?? (() => null),
    name: path.basename(filePath, '.mjs'),
  });
}

/**
 * Imports every `<program>.mjs` directly inside `directory`, checks it, and
 * returns the labs sorted by name. Subdirectories hold a lab's own scenario
 * files and the shared `support/`, and are not read as labs.
 */
export async function loadLabs(directory = LABS_DIRECTORY) {
  const fileNames = fs
    .readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.mjs'))
    .map((entry) => entry.name)
    .sort();
  const labs = [];
  for (const fileName of fileNames) labs.push(await readLabFile(path.join(directory, fileName)));
  return Object.freeze(labs);
}

/** Returns the lab for `programName`, or `null` for a program with no file. */
export function findLab(labs, programName) {
  return labs.find((lab) => lab.name === programName) ?? null;
}

/** Names where a scenario runs: `{ platform, tmux }` with the registry's words. */
export function createConfiguration(tmuxMode = null, nodePlatform = process.platform) {
  const platform = { darwin: 'macos', win32: 'windows' }[nodePlatform] ?? 'linux';
  return Object.freeze({ platform, tmux: tmuxMode ?? 'none' });
}

/** Checks whether `scenario` applies to a `{ platform, tmux }` configuration. */
export function isScenarioApplicable(scenario, { platform, tmux }) {
  return scenario.platforms.includes(platform) && scenario.tmux.includes(tmux);
}

/** Lists the `[name, scenario]` pairs `all` runs in a configuration, in file order. */
export function listScenariosInAll(lab, configuration) {
  return Object.entries(lab.scenarios).filter(
    ([, scenario]) => scenario.isInAll && isScenarioApplicable(scenario, configuration),
  );
}

/** Checks whether `scenarioName`, or something `all` runs, applies to a configuration. */
export function canRunScenario(lab, scenarioName, configuration) {
  return scenarioName === 'all'
    ? listScenariosInAll(lab, configuration).length > 0
    : isScenarioApplicable(lab.scenarios[scenarioName], configuration);
}
```

- [ ] **Step 4: Run them again**

Run: `node --test rig/xterm/test/unit/lab_registry.test.mjs`

Expected: PASS, 4 tests.

- [ ] **Step 5: Commit**

```sh
git add rig/xterm
git commit -m "feat(rig): read labs from descriptor files"
```

### Task 3: The first two lab files

The scenarios move into a directory for each lab. The harness still selects them from its own table, which Task 4 removes.

**Files:**

- Create: `rig/xterm/src/labs/capability_probe.mjs`, `rig/xterm/src/labs/mouse_lab.mjs`, `rig/xterm/src/labs/capability_probe/batch.mjs`, `osc52.mjs`, `panic.mjs`, `rig/xterm/src/labs/support/measured.mjs`, `rig/xterm/src/tmux_version.mjs`
- Move: the interactive scenario, the four mouse files and the managed session
- Change: `rig/xterm/src/scenarios/scenarios.mjs`, `rig/xterm/src/tmux_pane_gate.mjs`
- Test: `rig/xterm/test/unit/lab_registry.test.mjs`, `rig/xterm/test/unit/measured.test.mjs`, and the import paths of five others

- [ ] **Step 1: Write the failing tests**

Append to `rig/xterm/test/unit/lab_registry.test.mjs`:

```js
test('the labs of this repository load and keep every scenario they had', async () => {
  const labs = await loadLabs();
  const probe = findLab(labs, 'capability_probe');
  assert.deepEqual(Object.keys(probe.scenarios), ['batch', 'osc52', 'interactive', 'panic']);
  assert.equal(probe.defaultScenario, 'all');
  assert.equal(probe.baselineFor({ platform: 'macos', tmux: 'none' }), 'rig/expected/xterm-macos.json');
  assert.equal(probe.baselineFor({ platform: 'linux', tmux: 'full' }), 'rig/expected/xterm-tmux-full-linux.json');
  const mouse = findLab(labs, 'mouse_lab');
  assert.deepEqual(Object.keys(mouse.scenarios),
    ['mouse', ...Array.from({ length: 14 }, (_, index) => `x${index + 1}`)]);
  assert.deepEqual([mouse.defaultScenario, mouse.package, mouse.features], ['mouse', 'ratatui-mouse', ['vt100']]);
});
```

Create `rig/xterm/test/unit/measured.test.mjs`:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { buildMeasuredPath, readMeasured } from '../../src/labs/support/measured.mjs';

test('buildMeasuredPath names the recording of each configuration, and null where there is none', () => {
  const cases = [
    [{ platform: 'macos', tmux: 'none' }, 'rig/expected/xterm-macos.json'],
    [{ platform: 'linux', tmux: 'stock' }, 'rig/expected/xterm-tmux-stock-linux.json'],
    [{ platform: 'windows', tmux: 'none' }, 'rig/expected/xterm-windows.json'],
    [{ platform: 'windows', tmux: 'full' }, null],
    [{ terminal: 'orca', platform: 'macos', tmux: 'none' }, 'rig/expected/orca.json'],
    [{ terminal: 'orca', platform: 'macos', tmux: 'full' }, 'rig/expected/orca-tmux.json'],
  ];
  for (const [configuration, expectedPath] of cases) {
    assert.equal(buildMeasuredPath(configuration), expectedPath, JSON.stringify(configuration));
  }
});

test('readMeasured returns the recorded answers and refuses a configuration never measured', () => {
  assert.equal(readMeasured({ platform: 'macos', tmux: 'none' }).background_color.is_dark, true);
  assert.equal(readMeasured({ platform: 'linux', tmux: 'full' }).background_color.answered, false);
  assert.throws(() => readMeasured({ platform: 'windows', tmux: 'full' }), /No answers were measured/);
});
```

The other tests only import from the new places:

In `rig/xterm/test/unit/interactive_scenario.test.mjs`, replace:

```js
import { hasDeliveredPastePayload } from '../../src/interactive_scenario.mjs';
```

with:

```js
import { hasDeliveredPastePayload } from '../../src/labs/capability_probe/interactive.mjs';
```

In `rig/xterm/test/unit/managed_session.test.mjs`, replace:

```js
import { cleanupManagedSession, mergeProbeArgs } from '../../src/scenarios/managed_session.mjs';
```

with:

```js
import { cleanupManagedSession, mergeProbeArgs } from '../../src/labs/support/managed_session.mjs';
```

In `rig/xterm/test/log_archive/lifecycle.test.mjs`, replace:

```js
import { cleanupManagedSession, withManagedSession } from '../../src/scenarios/managed_session.mjs';
```

with:

```js
import { cleanupManagedSession, withManagedSession } from '../../src/labs/support/managed_session.mjs';
```

In `rig/xterm/test/mouse.test.mjs`, replace:

```js
const mouseAssertions = await import('../src/mouse_assertions.mjs');
```

with:

```js
const mouseAssertions = await import('../src/labs/mouse_lab/assertions.mjs');
```

In `rig/xterm/test/tmux.test.mjs`, replace:

```js
  isTmux33Version,
  shouldExpectOuterMouseEvents,
  waitForReadyOuterTerminalModes,
} from '../src/interactive_scenario.mjs';
```

with:

```js
  shouldExpectOuterMouseEvents,
  waitForReadyOuterTerminalModes,
} from '../src/labs/capability_probe/interactive.mjs';
```

In `rig/xterm/test/tmux.test.mjs`, replace:

```js
} from '../src/tmux_session.mjs';
```

with:

```js
} from '../src/tmux_session.mjs';
import { isTmux33Version } from '../src/tmux_version.mjs';
```

- [ ] **Step 2: Run them and see them fail**

Run: `node --test "rig/xterm/test/unit/*.test.mjs"`

Expected: FAIL. `the labs of this repository load and keep every scenario they had` reports `ENOENT` for `rig/xterm/src/labs`. `measured`, `interactive_scenario` and `managed_session` report `Cannot find module`.

- [ ] **Step 3: Move the shared session and the version check**

Move `rig/xterm/src/scenarios/managed_session.mjs` to `rig/xterm/src/labs/support/managed_session.mjs`.

In `rig/xterm/src/labs/support/managed_session.mjs`, replace:

```js
import { startBrowserBridge } from '../bridge_server.mjs';
import { archiveSessionProbeLog, buildSessionArchiveLabel, createLifecycleDiagnostics } from '../log_archive.mjs';
```

with:

```js
import { startBrowserBridge } from '../../bridge_server.mjs';
import { archiveSessionProbeLog, buildSessionArchiveLabel, createLifecycleDiagnostics } from '../../log_archive.mjs';
```

In `rig/xterm/src/labs/support/managed_session.mjs`, replace:

```js
 * Merges harness-managed `capability_probe` flags with forwarded `extraArgs`,
```

with:

```js
 * Merges harness-managed probe flags with forwarded `extraArgs`,
```

Create `rig/xterm/src/tmux_version.mjs`:

```js
/** tmux versions whose measured behavior differs enough to change an assertion. */

/**
 * Checks whether `tmuxVersion` identifies a `tmux 3.3` server (`tmux 3.3`,
 * `tmux 3.3a`) so handshake and right-click assertions apply 3.3 rules.
 */
export function isTmux33Version(tmuxVersion) {
  return /^tmux 3\.3(?:[^0-9]|$)/.test(tmuxVersion ?? '');
}
```

In `rig/xterm/src/tmux_pane_gate.mjs`, replace:

```js
import { isTmux33Version } from './interactive_scenario.mjs';
```

with:

```js
import { isTmux33Version } from './tmux_version.mjs';
```

Create `rig/xterm/src/labs/support/measured.mjs`:

```js
/** The answers each terminal configuration was measured to give, from `rig/expected`. */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const REPOSITORY_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)), '..', '..', '..', '..', '..',
);

/**
 * Returns the repository-relative path of the measured answers for a
 * `{ platform, tmux }` configuration, or `null` where none were recorded.
 * `terminal` is `xterm` for the browser harness and `orca` for live Orca, whose
 * two recordings are shared by every tmux configuration.
 */
export function buildMeasuredPath({ terminal = 'xterm', platform, tmux = 'none' }) {
  const tmuxPart = tmux === 'none' ? '' : terminal === 'orca' ? '-tmux' : `-tmux-${tmux}`;
  const platformPart = terminal === 'orca' ? '' : `-${platform}`;
  const relativePath = `rig/expected/${terminal}${tmuxPart}${platformPart}.json`;
  return fs.existsSync(path.join(REPOSITORY_ROOT, relativePath)) ? relativePath : null;
}

/** Reads the measured answers for `configuration`, failing where none were recorded. */
export function readMeasured(configuration) {
  const relativePath = buildMeasuredPath(configuration);
  if (relativePath === null) {
    throw new Error(`No answers were measured for ${JSON.stringify(configuration)}.`);
  }
  return JSON.parse(fs.readFileSync(path.join(REPOSITORY_ROOT, relativePath), 'utf8'));
}
```

- [ ] **Step 4: Move the probe's scenarios**

Move `rig/xterm/src/interactive_scenario.mjs` to `rig/xterm/src/labs/capability_probe/interactive.mjs`.

In `rig/xterm/src/labs/capability_probe/interactive.mjs`, replace:

```js
import { clickCell, dragAcrossCells, movePointerAcrossCells, wheelAtCell } from './cell_coords.mjs';
import { readCompleteJsonLines, readJsonLines, waitForLogRecords, waitForProbeReady } from './ready_waiter.mjs';
```

with:

```js
import { clickCell, dragAcrossCells, movePointerAcrossCells, wheelAtCell } from '../../cell_coords.mjs';
import { readCompleteJsonLines, readJsonLines, waitForLogRecords, waitForProbeReady } from '../../ready_waiter.mjs';
import { isTmux33Version } from '../../tmux_version.mjs';
import { withManagedSession } from '../support/managed_session.mjs';
```

In `rig/xterm/src/labs/capability_probe/interactive.mjs`, delete:

```js
}

/**
 * Checks whether `tmuxVersion` identifies a `tmux 3.3` server (`tmux 3.3`,
 * `tmux 3.3a`) so handshake and right-click assertions apply 3.3 rules.
 */
export function isTmux33Version(tmuxVersion) {
  return /^tmux 3\.3(?:[^0-9]|$)/.test(tmuxVersion ?? '');
```

In `rig/xterm/src/labs/capability_probe/interactive.mjs`, replace:

```js
async function runPrimaryInteractiveSubrun(runtime, withManagedSession) {
```

with:

```js
async function runPrimaryInteractiveSubrun(runtime) {
```

In `rig/xterm/src/labs/capability_probe/interactive.mjs`, replace:

```js
async function runKittyEnterSubrun(runtime, withManagedSession) {
```

with:

```js
async function runKittyEnterSubrun(runtime) {
```

In `rig/xterm/src/labs/capability_probe/interactive.mjs`, replace:

```js
export async function executeInteractiveScenario(runtime, withManagedSession) {
  const primaryResult = await runPrimaryInteractiveSubrun(runtime, withManagedSession);
  const kittyEnterSteps = await runKittyEnterSubrun(runtime, withManagedSession);
```

with:

```js
export async function executeInteractiveScenario(runtime) {
  const primaryResult = await runPrimaryInteractiveSubrun(runtime);
  const kittyEnterSteps = await runKittyEnterSubrun(runtime);
```

`batch`, `osc52` and `panic` are the functions of `scenarios.mjs`, one file each:

Create `rig/xterm/src/labs/capability_probe/batch.mjs`:

```js
/** Runs every probe section that needs no input, and checks the modes after it. */

import assert from 'node:assert/strict';

import { readJsonLines, waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';

/** Runs the probe with `--batch` and returns its section records. */
export async function executeBatchScenario(runtime) {
  return withManagedSession(
    runtime,
    ['--batch'],
    async (sessionContext) => {
      await waitForProbeReady(
        sessionContext.logPath,
        sessionContext.timeoutMs,
        sessionContext.session.exitPromise,
      );
      const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
      assert.equal(exitOutcome.exitCode, 0, `batch probe exited with ${exitOutcome.exitCode}`);

      const terminalStateAfterExit = await sessionContext.bridge.getTerminalState(
        sessionContext.timeoutMs,
      );
      assert.equal(terminalStateAfterExit.unicodeVersion, '11');
      assert.equal(terminalStateAfterExit.mouseTrackingMode, 'none');

      const records = readJsonLines(sessionContext.logPath);
      return {
        scenario: 'batch',
        exitCode: exitOutcome.exitCode,
        terminalStateAfterExit,
        records,
      };
    },
    'batch',
  );
}
```

Create `rig/xterm/src/labs/capability_probe/osc52.mjs`:

```js
/** Sends clipboard text in each OSC 52 form and records who received it. */

import assert from 'node:assert/strict';

import { waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';

async function readActiveTmuxBuffer(runtime, session) {
  if (runtime.tmuxMode === null) {
    return null;
  }
  if (typeof session.readTmuxBuffer === 'function') {
    return session.readTmuxBuffer();
  }
  return typeof runtime.readTmuxBuffer === 'function' ? runtime.readTmuxBuffer(session) : null;
}

async function runSingleOsc52Probe(runtime, form, token) {
  const managedOsc52Args = ['--batch', '--osc52', token, '--osc52-form', form];
  return withManagedSession(
    runtime,
    managedOsc52Args,
    async (sessionContext) => {
      await waitForProbeReady(
        sessionContext.logPath,
        sessionContext.timeoutMs,
        sessionContext.session.exitPromise,
      );
      const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
      assert.equal(exitOutcome.exitCode, 0, `osc52 (${form}) exited with ${exitOutcome.exitCode}`);

      const terminalState = await sessionContext.bridge.getTerminalState(sessionContext.timeoutMs);
      const tmuxBuffer = await readActiveTmuxBuffer(runtime, sessionContext.session);
      if (runtime.tmuxMode === null) {
        assert.ok(
          terminalState.osc52Payloads.some((payload) => payload.decodedText === token),
          `expected xterm.js OSC 52 payload '${token}' in direct xterm.js run`,
        );
      }
      return { form, token, osc52Payloads: terminalState.osc52Payloads, tmuxBuffer };
    },
    `osc52-${form}`,
  );
}

/** Runs one session per OSC 52 form the configuration can tell apart. */
export async function executeOsc52Scenario(runtime) {
  const probeConfigs =
    runtime.tmuxMode === null
      ? [{ form: 'plain', token: 'tuikit-xterm-osc52-plain' }]
      : [
          { form: 'plain', token: 'tuikit-tmux-osc52-plain' },
          { form: 'tmux', token: 'tuikit-tmux-osc52-wrapped' },
          { form: 'both', token: 'tuikit-tmux-osc52-both' },
        ];
  const probes = [];
  for (const probeConfig of probeConfigs) {
    probes.push(await runSingleOsc52Probe(runtime, probeConfig.form, probeConfig.token));
  }
  return { scenario: 'osc52', probes };
}
```

Create `rig/xterm/src/labs/capability_probe/panic.mjs`:

```js
/** Panics the probe on purpose and checks that the terminal is given back. */

import assert from 'node:assert/strict';

import { waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';
import { shouldExpectOuterMouseEvents, waitForReadyOuterTerminalModes } from './interactive.mjs';

async function runPanicInSession(sessionContext) {
  await waitForProbeReady(
    sessionContext.logPath,
    sessionContext.timeoutMs,
    sessionContext.session.exitPromise,
  );
  await waitForReadyOuterTerminalModes(sessionContext);
  const terminalStateBeforePanic = await sessionContext.bridge.getTerminalState(
    sessionContext.timeoutMs,
  );
  if (shouldExpectOuterMouseEvents(sessionContext)) {
    assert.notEqual(
      terminalStateBeforePanic.mouseTrackingMode,
      'none',
      'expected active mouse tracking before triggering F12 panic',
    );
  }

  await sessionContext.bridge.page.keyboard.press('F12');
  const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
  assert.ok(
    exitOutcome.exitCode !== 0 || exitOutcome.signal !== 0,
    'expected non-zero exit status when F12 panic triggers',
  );

  const terminalStateAfterPanic = await sessionContext.bridge.getTerminalState(
    sessionContext.timeoutMs,
  );
  assert.equal(terminalStateAfterPanic.mouseTrackingMode, 'none');
  assert.equal(terminalStateAfterPanic.bracketedPasteMode, false);
  // Windows ConPTY owns outer DECSET 1004 (`?1004h`) until `ClosePseudoConsole` (`dispose()`).
  assert.equal(terminalStateAfterPanic.sendFocusMode, process.platform === 'win32');

  return {
    scenario: 'panic',
    exitCode: exitOutcome.exitCode,
    signal: exitOutcome.signal,
    terminalStateBeforePanic,
    terminalStateAfterPanic,
  };
}

/** Triggers the F12 test panic and returns the terminal state before and after. */
export async function executePanicScenario(runtime) {
  return withManagedSession(runtime, [], runPanicInSession, 'panic');
}
```

Create `rig/xterm/src/labs/capability_probe.mjs`:

```js
/** The capability probe: what a terminal answers, delivers and gives back. */

import { executeBatchScenario } from './capability_probe/batch.mjs';
import { executeInteractiveScenario } from './capability_probe/interactive.mjs';
import { executeOsc52Scenario } from './capability_probe/osc52.mjs';
import { executePanicScenario } from './capability_probe/panic.mjs';
import { buildMeasuredPath } from './support/measured.mjs';

const EVERYWHERE = Object.freeze({
  isInAll: true,
  tmux: ['none', 'stock', 'full'],
  platforms: ['linux', 'macos', 'windows'],
});

export default Object.freeze({
  package: 'rig-probe',
  features: [],
  summary: 'What the terminal answers, delivers and gives back',
  defaultScenario: 'all',
  timeoutMs: 20000,
  scenarios: {
    batch: {
      ...EVERYWHERE,
      summary: 'Every section that needs no input, and the modes after it',
      run: executeBatchScenario,
    },
    osc52: {
      ...EVERYWHERE,
      summary: 'Who receives clipboard text in each OSC 52 form',
      run: executeOsc52Scenario,
    },
    interactive: {
      ...EVERYWHERE,
      summary: 'Pointer, keyboard, paste, focus and Kitty Enter',
      run: executeInteractiveScenario,
    },
    panic: {
      ...EVERYWHERE,
      summary: 'F12 panics on purpose, and every mode goes off',
      run: executePanicScenario,
    },
  },
  ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
  baselineFor: ({ platform, tmux }) => buildMeasuredPath({ platform, tmux }),
});
```

- [ ] **Step 5: Move the mouse laboratory's scenarios**

Move `rig/xterm/src/mouse_sequences.mjs` to `rig/xterm/src/labs/mouse_lab/sequences.mjs`.

Move `rig/xterm/src/mouse_assertions.mjs` to `rig/xterm/src/labs/mouse_lab/assertions.mjs`.

In `rig/xterm/src/labs/mouse_lab/assertions.mjs`, replace:

```js
import { isTmux33Version } from './interactive_scenario.mjs';
import { QUERY_MODES } from './mouse_sequences.mjs';
```

with:

```js
import { isTmux33Version } from '../../tmux_version.mjs';
import { QUERY_MODES } from './sequences.mjs';
```

Move `rig/xterm/src/mouse_fixtures.mjs` to `rig/xterm/src/labs/mouse_lab/fixtures.mjs`.

In `rig/xterm/src/labs/mouse_lab/fixtures.mjs`, replace:

```js
import { cellCenterToViewportPx, clickCell, dragAcrossCells, wheelAtCell } from './cell_coords.mjs';
import { readCompleteJsonLines, waitForLogRecords } from './ready_waiter.mjs';
```

with:

```js
import { cellCenterToViewportPx, clickCell, dragAcrossCells, wheelAtCell } from '../../cell_coords.mjs';
import { readCompleteJsonLines, waitForLogRecords } from '../../ready_waiter.mjs';
```

Move `rig/xterm/src/mouse_scenarios.mjs` to `rig/xterm/src/labs/mouse_lab/scenarios.mjs`.

In `rig/xterm/src/labs/mouse_lab/scenarios.mjs`, replace:

```js
import { movePointerAcrossCells } from './cell_coords.mjs';
import { assertMouseGesture, assertMouseHover, assertMouseModeReplies, assertMouseSetup } from './mouse_assertions.mjs';
import { readCompleteJsonLines, readJsonLines, waitForProbeReady } from './ready_waiter.mjs';
import { runMouseFencedStep, runMouseGesture } from './mouse_fixtures.mjs';
import { SETUP_SEQUENCE, TEARDOWN_SEQUENCE } from './mouse_sequences.mjs';
import { MOUSE_SCENARIOS } from './args.mjs';
import { withManagedSession } from './scenarios/managed_session.mjs';

export { runMouseFencedStep } from './mouse_fixtures.mjs';

// Every lab scenario name except the `mouse` aggregate that runs them all.
const LAB_SCENARIOS = MOUSE_SCENARIOS.filter((scenarioName) => scenarioName !== 'mouse');
```

with:

```js
import { movePointerAcrossCells } from '../../cell_coords.mjs';
import { assertMouseGesture, assertMouseHover, assertMouseModeReplies, assertMouseSetup } from './assertions.mjs';
import { readCompleteJsonLines, readJsonLines, waitForProbeReady } from '../../ready_waiter.mjs';
import { runMouseFencedStep, runMouseGesture } from './fixtures.mjs';
import { SETUP_SEQUENCE, TEARDOWN_SEQUENCE } from './sequences.mjs';
import { withManagedSession } from '../support/managed_session.mjs';

export { runMouseFencedStep } from './fixtures.mjs';

// Every lab scenario name except the `mouse` aggregate that runs them all.
const LAB_SCENARIOS = Array.from({ length: 14 }, (_, index) => `x${index + 1}`);
```

Create `rig/xterm/src/labs/mouse_lab.mjs`:

```js
/** The mouse laboratory: gestures, selection, routing and pass-through. */

import { runMouseScenario } from './mouse_lab/scenarios.mjs';

const SUMMARIES = Object.freeze({
  mouse: 'Every scenario below, one after another',
  x1: 'Clean exit, and mode queries before and after',
  x2: 'Cleanup after a panic',
  x3: 'Hover is ignored, also with pass-through on',
  x4: 'A click names its target',
  x5: 'A drag selects and copies the exact text',
  x6: 'Double and triple clicks select words and lines',
  x7: 'Dragging past an edge scrolls through history',
  x8: 'The wheel scrolls the pane under the pointer',
  x9: 'The wheel during a drag extends the selection',
  x10: 'Clicks, drags and the wheel pass through to a pane',
  x11: 'Shift and Alt drags',
  x12: 'The wheel becomes arrow keys on the alternate screen',
  x13: 'Selecting and copying with keys only',
  x14: 'Buttons and Control in rapid clicks',
});

function createScenario(scenarioName) {
  return {
    summary: SUMMARIES[scenarioName],
    isInAll: scenarioName !== 'mouse',
    tmux: ['none', 'stock', 'full'],
    platforms: ['linux', 'macos', 'windows'],
    run: (runtime) => runMouseScenario(runtime, scenarioName),
  };
}

export default Object.freeze({
  package: 'ratatui-mouse',
  features: ['vt100'],
  summary: 'Mouse gestures, selection, routing and pass-through',
  defaultScenario: 'mouse',
  timeoutMs: 20000,
  scenarios: Object.fromEntries(
    Object.keys(SUMMARIES).map((scenarioName) => [scenarioName, createScenario(scenarioName)]),
  ),
  ci: { scenario: 'mouse', tmux: ['none', 'stock', 'full'] },
});
```

- [ ] **Step 6: Import the moved functions where they were**

Replace all of `rig/xterm/src/scenarios/scenarios.mjs` with:

```js
/**
 * Scenario coordinator (`batch`, `osc52`, `interactive`, `panic`, `all`, and
 * `passthrough`) shared by direct xterm.js and private-socket tmux runs.
 */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { MOUSE_SCENARIOS } from '../args.mjs';
import { executeBatchScenario } from '../labs/capability_probe/batch.mjs';
import { executeInteractiveScenario } from '../labs/capability_probe/interactive.mjs';
import { executeOsc52Scenario } from '../labs/capability_probe/osc52.mjs';
import { executePanicScenario } from '../labs/capability_probe/panic.mjs';
import { runMouseScenario } from '../labs/mouse_lab/scenarios.mjs';
import { withManagedSession } from '../labs/support/managed_session.mjs';
import { startPtySession } from '../pty_session.mjs';
import { readJsonLines } from '../ready_waiter.mjs';

function createDefaultPtySession({ programPath, programArgs, cols, rows, bridge, diagnostics }) {
  return startPtySession({
    command: programPath,
    args: programArgs,
    cols,
    rows,
    bridge,
    diagnostics,
  });
}

function normalizeScenarioRuntime(runtime) {
  return {
    diagnostics: runtime.diagnostics,
    createBridge: runtime.createBridge,
    program: runtime.program ?? path.basename(runtime.programPath),
    programPath: runtime.programPath,
    extraArgs: runtime.extraArgs ?? [],
    timeoutMs: runtime.timeoutMs ?? 20000,
    createSession: runtime.createSession ?? createDefaultPtySession,
    tmuxMode: runtime.tmuxMode ?? null,
    readTmuxBuffer: runtime.readTmuxBuffer ?? null,
  };
}

async function executePassthroughScenario(runtime) {
  return withManagedSession(
    runtime,
    [],
    async (sessionContext) => {
      const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
      assert.equal(
        exitOutcome.exitCode,
        0,
        `passthrough program exited with ${exitOutcome.exitCode}`,
      );
      const records = fs.existsSync(sessionContext.logPath)
        ? readJsonLines(sessionContext.logPath)
        : [];
      return { scenario: 'passthrough', exitCode: exitOutcome.exitCode, records };
    },
    'passthrough',
  );
}

async function dispatchScenarioByName(scenarioName, runtime) {
  if (MOUSE_SCENARIOS.includes(scenarioName)) {
    return runMouseScenario(runtime, scenarioName);
  }
  if (scenarioName === 'batch') {
    return executeBatchScenario(runtime);
  }
  if (scenarioName === 'osc52') {
    return executeOsc52Scenario(runtime);
  }
  if (scenarioName === 'interactive') {
    return executeInteractiveScenario(runtime);
  }
  if (scenarioName === 'panic') {
    return executePanicScenario(runtime);
  }
  if (scenarioName === 'passthrough') {
    return executePassthroughScenario(runtime);
  }
  if (scenarioName === 'all') {
    const batch = await executeBatchScenario(runtime);
    const osc52 = await executeOsc52Scenario(runtime);
    const interactive = await executeInteractiveScenario(runtime);
    const panic = await executePanicScenario(runtime);
    return { scenario: 'all', batch, osc52, interactive, panic };
  }
  throw new Error(`Unsupported scenario '${scenarioName}'.`);
}

/**
 * Executes `scenarioName` (`all`, `batch`, `osc52`, `interactive`, `panic`, or
 * `passthrough`) and returns the structured JSON report emitted by the CLI.
 */
export async function runScenario(scenarioName, rawRuntime) {
  const runtime = normalizeScenarioRuntime(rawRuntime);
  const scenarioPayload = await dispatchScenarioByName(scenarioName, runtime);
  return {
    layer: runtime.tmuxMode === null ? 3 : 4,
    platform: process.platform,
    arch: process.arch,
    program: runtime.program,
    tmuxConfig: runtime.tmuxMode,
    ...scenarioPayload,
  };
}
```

- [ ] **Step 7: Run everything**

Run: `npm --prefix rig/xterm test`

Expected: PASS. No failing test, and two skipped outside Windows. This starts both labs in the browser, alone and inside tmux.

- [ ] **Step 8: Commit**

```sh
git add rig/xterm
git commit -m "refactor(rig): give each lab a file and a directory"
```

### Task 4: The harness runs what the registry found

**Files:**

- Create: `rig/xterm/src/harness_help.mjs`
- Move: `rig/xterm/src/scenarios/scenarios.mjs` to `rig/xterm/src/scenario_runner.mjs`
- Change: `rig/xterm/src/args.mjs`, `rig/xterm/src/harness.mjs`
- Test: `rig/xterm/test/unit/args.test.mjs`, `rig/xterm/test/unit/scenario_runner.test.mjs`, `rig/xterm/test/mouse.test.mjs`, `rig/xterm/test/log_archive/archive.test.mjs`

- [ ] **Step 1: Write the failing tests**

Replace all of `rig/xterm/test/unit/args.test.mjs` with:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { CliUsageError, parseHarnessArgs } from '../../src/args.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';

const LABS = Object.freeze([
  createSampleLab('sample_lab', {
    timeoutMs: 9000,
    scenarios: {
      batch: createSampleScenario(),
      tmuxOnly: createSampleScenario({ isInAll: false, tmux: ['full'] }),
    },
  }),
]);

test('parseHarnessArgs short-circuits help before double-dash while forwarding help after double-dash', () => {
  assert.equal(parseHarnessArgs(['-h'], LABS).isHelp, true);
  assert.equal(parseHarnessArgs(['--help'], LABS, { requireTmuxConfig: true }).isHelp, true);
  const forwardedParsed = parseHarnessArgs(['sample_lab', 'batch', '--', '--help'], LABS);
  assert.equal(forwardedParsed.isHelp, false);
  assert.deepEqual(forwardedParsed.extraArgs, ['--help']);
});

test('parseHarnessArgs takes the default scenario and timeout from the lab, and passthrough elsewhere', () => {
  assert.deepEqual(parseHarnessArgs(['sample_lab'], LABS), {
    isHelp: false,
    tmuxConfig: null,
    program: 'sample_lab',
    scenario: 'all',
    timeoutMs: 9000,
    extraArgs: [],
  });
  const customProgram = parseHarnessArgs(['custom_example'], LABS);
  assert.deepEqual([customProgram.scenario, customProgram.timeoutMs], ['passthrough', 20000]);
  assert.equal(parseHarnessArgs(['sample_lab', 'passthrough'], LABS).scenario, 'passthrough');
});

test('parseHarnessArgs accepts explicit scenario, timeout-ms, and double-dash program flags', () => {
  const explicitOptions = parseHarnessArgs(
    ['sample_lab', 'batch', '--timeout-ms', '15000', '--', '--push-kitty'], LABS,
  );
  assert.equal(explicitOptions.scenario, 'batch');
  assert.equal(explicitOptions.timeoutMs, 15000);
  assert.deepEqual(explicitOptions.extraArgs, ['--push-kitty']);
});

test('parseHarnessArgs extracts required stock or full tmux profile when requireTmuxConfig is true', () => {
  const stockParsed = parseHarnessArgs(['stock', 'sample_lab'], LABS, { requireTmuxConfig: true });
  assert.equal(stockParsed.tmuxConfig, 'stock');
  assert.equal(stockParsed.program, 'sample_lab');
  assert.equal(stockParsed.scenario, 'all');

  const fullParsed = parseHarnessArgs(
    ['full', 'sample_lab', 'tmuxOnly', '--timeout-ms=12000', '--', '--osc52-form', 'tmux'],
    LABS,
    { requireTmuxConfig: true },
  );
  assert.equal(fullParsed.tmuxConfig, 'full');
  assert.equal(fullParsed.scenario, 'tmuxOnly');
  assert.equal(fullParsed.timeoutMs, 12000);
  assert.deepEqual(fullParsed.extraArgs, ['--osc52-form', 'tmux']);
});

test('parseHarnessArgs refuses a scenario where it does not apply, naming the configuration', () => {
  assert.throws(() => parseHarnessArgs(['stock', 'sample_lab', 'tmuxOnly'], LABS, { requireTmuxConfig: true }),
    (error) => error instanceof CliUsageError && error.message.includes("tmux 'stock'"));
  assert.throws(() => parseHarnessArgs(['sample_lab', 'tmuxOnly'], LABS), /does not apply .* tmux 'none'/);
});

test('parseHarnessArgs names what a refused scenario could have been', () => {
  assert.throws(() => parseHarnessArgs(['sample_lab', 'missing'], LABS), (error) => {
    assert.equal(error.recoveryHint, 'Expected one of: all, batch, tmuxOnly, passthrough.');
    return true;
  });
  assert.throws(() => parseHarnessArgs(['custom_example', 'batch'], LABS), (error) => {
    assert.match(error.message, /'custom_example' has no lab file/);
    assert.match(error.recoveryHint, /rig\/xterm\/src\/labs\/custom_example\.mjs/);
    return true;
  });
});

test('parseHarnessArgs throws CliUsageError with recoveryHint on invalid options or positionals', () => {
  const invalidCases = [
    { argv: [], options: {} },
    { argv: ['sample_lab', '--timeout-ms', '0'], options: {} },
    { argv: ['sample_lab', '--timeout-ms', '-10'], options: {} },
    { argv: ['sample_lab', '--timeout-ms', 'abc'], options: {} },
    { argv: ['sample_lab', '--timeout-ms'], options: {} },
    { argv: ['sample_lab', '--unknown-flag'], options: {} },
    { argv: ['sample_lab', 'batch', 'extra_positional'], options: {} },
    { argv: ['custom', 'sample_lab'], options: { requireTmuxConfig: true } },
    { argv: ['stock'], options: { requireTmuxConfig: true } },
  ];
  for (const invalidCase of invalidCases) {
    assert.throws(
      () => parseHarnessArgs(invalidCase.argv, LABS, invalidCase.options),
      (thrownError) =>
        thrownError instanceof CliUsageError &&
        typeof thrownError.recoveryHint === 'string' &&
        thrownError.recoveryHint.length > 0,
    );
  }
});
```

Create `rig/xterm/test/unit/scenario_runner.test.mjs`:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { runScenario } from '../../src/scenario_runner.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';

const RUNTIME = Object.freeze({ program: 'sample_lab', programPath: '/bin/sample_lab', tmuxMode: 'full' });

function createRecordingLab(names, limits = {}) {
  const runs = [];
  const scenarios = Object.fromEntries(names.map((name) => [name, createSampleScenario({
    run: async (runtime) => {
      runs.push([name, runtime.configuration.tmux]);
      return { scenario: name };
    },
    ...limits[name],
  })]));
  return { lab: createSampleLab('sample_lab', { scenarios }), runs };
}

test('all runs what applies one after another and reports each result by name', async () => {
  const { lab, runs } = createRecordingLab(['zulu', 'skipped', 'alpha'], { skipped: { tmux: ['none'] } });
  const report = await runScenario('all', RUNTIME, lab);
  assert.deepEqual(runs, [['zulu', 'full'], ['alpha', 'full']]);
  assert.deepEqual([report.layer, report.program, report.tmuxConfig, report.scenario], [4, 'sample_lab', 'full', 'all']);
  assert.deepEqual([report.zulu, report.alpha], [{ scenario: 'zulu' }, { scenario: 'alpha' }]);
  assert.equal('skipped' in report, false);
});

test('all fails instead of passing with nothing to run', async () => {
  const { lab } = createRecordingLab(['alpha'], { alpha: { tmux: ['none'] } });
  await assert.rejects(runScenario('all', RUNTIME, lab), /no scenario of 'sample_lab' applies here/);
});

test('one scenario runs alone, and a program with no lab has passthrough only', async () => {
  const { lab, runs } = createRecordingLab(['zulu', 'alpha']);
  assert.equal((await runScenario('alpha', RUNTIME, lab)).scenario, 'alpha');
  assert.deepEqual(runs, [['alpha', 'full']]);
  await assert.rejects(runScenario('missing', RUNTIME, lab), /Unsupported scenario 'missing'/);
  await assert.rejects(runScenario('all', RUNTIME, null), /Unsupported scenario 'all'/);
});
```

In `rig/xterm/test/mouse.test.mjs`, replace:

```js
import { describeChildOutcome } from '../src/log_archive.mjs';

```

with:

```js
import { findLab, loadLabs } from '../src/lab_registry.mjs';
import { describeChildOutcome } from '../src/log_archive.mjs';

const LABS = await loadLabs();
```

In `rig/xterm/test/mouse.test.mjs`, replace:

```js
  assert.equal(parseHarnessArgs(['mouse_lab']).scenario, 'mouse');
  for (let scenarioNumber = 1; scenarioNumber <= 14; scenarioNumber += 1) {
    const scenario = `x${scenarioNumber}`;
    const parsed = parseHarnessArgs(['mouse_lab', scenario, '--', '--query-modes']);
```

with:

```js
  assert.equal(parseHarnessArgs(['mouse_lab'], LABS).scenario, 'mouse');
  for (let scenarioNumber = 1; scenarioNumber <= 14; scenarioNumber += 1) {
    const scenario = `x${scenarioNumber}`;
    const parsed = parseHarnessArgs(['mouse_lab', scenario, '--', '--query-modes'], LABS);
```

In `rig/xterm/test/mouse.test.mjs`, replace:

```js
  assert.equal(parseHarnessArgs(['capability_probe']).scenario, 'all');
  assert.equal(parseHarnessArgs(['custom_example']).scenario, 'passthrough');
  for (const program of ['capability_probe', 'custom_example']) {
    for (const scenario of ['mouse', 'x1', 'x14']) {
      assert.throws(() => parseHarnessArgs([program, scenario]), CliUsageError);
```

with:

```js
  assert.equal(parseHarnessArgs(['capability_probe'], LABS).scenario, 'all');
  assert.equal(parseHarnessArgs(['custom_example'], LABS).scenario, 'passthrough');
  for (const program of ['capability_probe', 'custom_example']) {
    for (const scenario of ['mouse', 'x1', 'x14']) {
      assert.throws(() => parseHarnessArgs([program, scenario], LABS), CliUsageError);
```

In `rig/xterm/test/mouse.test.mjs`, replace:

```js
test('mouse example build enables only its required feature and keeps probe builds unchanged', () => {
  assert.deepEqual(harness.buildCargoExampleArgs('mouse_lab', '/repo/Cargo.toml'), [
```

with:

```js
test('each lab builds its own package and features, and any other program the workspace', () => {
  assert.deepEqual(harness.buildCargoExampleArgs('mouse_lab', '/repo/Cargo.toml', findLab(LABS, 'mouse_lab')), [
```

In `rig/xterm/test/mouse.test.mjs`, replace:

```js
  assert.deepEqual(harness.buildCargoExampleArgs('capability_probe', '/repo/Cargo.toml'), [
    'build', '--manifest-path', '/repo/Cargo.toml', '--workspace', '--example', 'capability_probe',
```

with:

```js
  assert.deepEqual(harness.buildCargoExampleArgs('capability_probe', '/repo/Cargo.toml', findLab(LABS, 'capability_probe')), [
    'build', '--manifest-path', '/repo/Cargo.toml', '-p', 'rig-probe', '--example', 'capability_probe',
  ]);
  assert.deepEqual(harness.buildCargoExampleArgs('custom_example', '/repo/Cargo.toml', null), [
    'build', '--manifest-path', '/repo/Cargo.toml', '--workspace', '--example', 'custom_example',
```

In `rig/xterm/test/mouse.test.mjs`, replace:

```js
    assert.match(outcome.stdout, /mouse_lab/);
    assert.match(outcome.stdout, /x1.*x14/);
    assert.match(outcome.stdout, /default:.*mouse/);
```

with:

```js
    assert.match(outcome.stdout, /mouse_lab: .*\(default: 'mouse'\)/);
    assert.match(outcome.stdout, /capability_probe: .*\(default: 'all'\)/);
    for (const scenario of ['batch', 'osc52', 'interactive', 'panic', 'mouse', 'x1', 'x14']) {
      assert.match(outcome.stdout, new RegExp(`^    ${scenario} +\\S`, 'm'));
    }
```

In `rig/xterm/test/log_archive/archive.test.mjs`, replace:

```js
import { runScenario } from '../../src/scenarios/scenarios.mjs';
```

with:

```js
import { runScenario } from '../../src/scenario_runner.mjs';
```

- [ ] **Step 2: Run them and see them fail**

Run: `node --test rig/xterm/test/unit/args.test.mjs rig/xterm/test/unit/scenario_runner.test.mjs rig/xterm/test/mouse.test.mjs rig/xterm/test/log_archive/archive.test.mjs`

Expected: FAIL, 9 tests. `scenario_runner` and `archive` report `Cannot find module '…/rig/xterm/src/scenario_runner.mjs'`, and five tests of `parseHarnessArgs` still get the fixed list of scenarios.

- [ ] **Step 3: Select scenarios from the labs**

In `rig/xterm/src/args.mjs`, replace:

```js
 * validating configuration profiles, scenarios, timeouts, and `--` passthrough.
 */
```

with:

```js
 * validating configuration profiles, scenarios, timeouts, and `--` passthrough
 * against the labs the registry found.
 */

import { canRunScenario, createConfiguration, findLab } from './lab_registry.mjs';
```

In `rig/xterm/src/args.mjs`, replace:

```js
 * Mouse-lab scenario names accepted only for the mouse_lab example.
 */
export const MOUSE_SCENARIOS = Object.freeze([
  'mouse', ...Array.from({ length: 14 }, (_, index) => `x${index + 1}`),
]);

/** Scenario names accepted by the harness parser, including probe and lab checks. */
export const VALID_SCENARIOS = Object.freeze([
  ...MOUSE_SCENARIOS,
  'all',
  'batch',
  'osc52',
  'interactive',
  'panic',
  'passthrough',
]);

/**
 * Default bounded per-condition timeout in milliseconds returned by
 * `parseHarnessArgs` when `--timeout-ms` is omitted on the command line.
```

with:

```js
 * Bounded per-condition timeout in milliseconds for a program with no lab file.
 * A lab names its own, and `--timeout-ms` overrides both.
```

In `rig/xterm/src/args.mjs`, replace:

```js
    timeoutMs: DEFAULT_TIMEOUT_MS,
```

with:

```js
    timeoutMs: null,
```

In `rig/xterm/src/args.mjs`, replace:

```js
function validatePositionals(positionalArgs, shouldRequireTmuxConfig) {
```

with:

```js
function selectScenario(lab, program, explicitScenario, configuration) {
  const scenario = explicitScenario ?? lab?.defaultScenario ?? 'passthrough';
  if (scenario === 'passthrough') {
    return scenario;
  }
  if (lab === null) {
    throw new CliUsageError(
      `Scenario '${scenario}' needs a lab, and '${program}' has no lab file.`,
      `Omit the scenario to run '${program}' as it is, or add 'rig/xterm/src/labs/${program}.mjs'.`,
    );
  }
  const scenarioNames = ['all', ...Object.keys(lab.scenarios), 'passthrough'];
  if (!scenarioNames.includes(scenario)) {
    throw new CliUsageError(
      `Invalid scenario '${scenario}' for '${program}'.`,
      `Expected one of: ${scenarioNames.join(', ')}.`,
    );
  }
  if (!canRunScenario(lab, scenario, configuration)) {
    throw new CliUsageError(
      `Scenario '${scenario}' of '${program}' does not apply to ${configuration.platform} with tmux '${configuration.tmux}'.`,
      "Run with '--help' to see where each scenario applies.",
    );
  }
  return scenario;
}

function validatePositionals(positionalArgs, labs, shouldRequireTmuxConfig) {
```

In `rig/xterm/src/args.mjs`, replace:

```js
  const explicitScenario = positionalArgs[nextIndex + 1] ?? null;
  if (explicitScenario !== null && !VALID_SCENARIOS.includes(explicitScenario)) {
    throw new CliUsageError(
      `Invalid scenario '${explicitScenario}'.`,
      `Expected one of: ${VALID_SCENARIOS.join(', ')}.`,
    );
  }
  if (MOUSE_SCENARIOS.includes(explicitScenario) && program !== 'mouse_lab') {
    throw new CliUsageError(
      `Scenario '${explicitScenario}' requires mouse_lab.`,
      `Run: just xterm mouse_lab ${explicitScenario}`,
    );
  }
```

with:

```js
  const lab = findLab(labs, program);
  const explicitScenario = positionalArgs[nextIndex + 1] ?? null;
  const scenario = selectScenario(lab, program, explicitScenario, createConfiguration(tmuxConfig));
```

In `rig/xterm/src/args.mjs`, replace:

```js
  const defaultScenario = program === 'mouse_lab' ? 'mouse' : program === 'capability_probe' ? 'all' : 'passthrough';
  const scenario = explicitScenario ?? defaultScenario;
  return { tmuxConfig, program, scenario };
```

with:

```js
  return { tmuxConfig, program, scenario, labTimeoutMs: lab?.timeoutMs ?? DEFAULT_TIMEOUT_MS };
```

In `rig/xterm/src/args.mjs`, replace:

```js
 * `CliUsageError`.
 */
export function parseHarnessArgs(argv, { requireTmuxConfig = false } = {}) {
```

with:

```js
 * `CliUsageError`. Scenario names and defaults come from `labs`.
 */
export function parseHarnessArgs(argv, labs, { requireTmuxConfig = false } = {}) {
```

In `rig/xterm/src/args.mjs`, replace:

```js
  const { tmuxConfig, program, scenario } = validatePositionals(
    positionalArgs,
    Boolean(requireTmuxConfig),
  );
  return { isHelp: false, tmuxConfig, program, scenario, timeoutMs, extraArgs };
```

with:

```js
  const { tmuxConfig, program, scenario, labTimeoutMs } = validatePositionals(
    positionalArgs,
    labs,
    Boolean(requireTmuxConfig),
  );
  return {
    isHelp: false, tmuxConfig, program, scenario, timeoutMs: timeoutMs ?? labTimeoutMs, extraArgs,
  };
```

- [ ] **Step 4: Run them from the lab file**

Move `rig/xterm/src/scenarios/scenarios.mjs` to `rig/xterm/src/scenario_runner.mjs`.

Replace all of `rig/xterm/src/scenario_runner.mjs` with:

```js
/**
 * Runs one scenario of a laboratory, or all that apply, or a program that has
 * no laboratory file, shared by direct xterm.js and private-socket tmux runs.
 */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { createConfiguration, listScenariosInAll } from './lab_registry.mjs';
import { withManagedSession } from './labs/support/managed_session.mjs';
import { startPtySession } from './pty_session.mjs';
import { readJsonLines } from './ready_waiter.mjs';

function createDefaultPtySession({ programPath, programArgs, ...options }) {
  return startPtySession({ command: programPath, args: programArgs, ...options });
}

function normalizeScenarioRuntime(runtime) {
  return {
    diagnostics: runtime.diagnostics,
    createBridge: runtime.createBridge,
    program: runtime.program ?? path.basename(runtime.programPath),
    programPath: runtime.programPath,
    extraArgs: runtime.extraArgs ?? [],
    timeoutMs: runtime.timeoutMs ?? 20000,
    createSession: runtime.createSession ?? createDefaultPtySession,
    tmuxMode: runtime.tmuxMode ?? null,
    configuration: createConfiguration(runtime.tmuxMode),
    readTmuxBuffer: runtime.readTmuxBuffer ?? null,
  };
}

async function executePassthroughScenario(runtime) {
  return withManagedSession(
    runtime,
    [],
    async (sessionContext) => {
      const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
      assert.equal(
        exitOutcome.exitCode,
        0,
        `passthrough program exited with ${exitOutcome.exitCode}`,
      );
      const records = fs.existsSync(sessionContext.logPath)
        ? readJsonLines(sessionContext.logPath)
        : [];
      return { scenario: 'passthrough', exitCode: exitOutcome.exitCode, records };
    },
    'passthrough',
  );
}

async function runEveryScenario(lab, runtime) {
  const applicableScenarios = listScenariosInAll(lab, runtime.configuration);
  assert.ok(applicableScenarios.length > 0, `no scenario of '${lab.name}' applies here`);
  const results = {};
  for (const [scenarioName, scenario] of applicableScenarios) {
    results[scenarioName] = await scenario.run(runtime);
  }
  return { scenario: 'all', ...results };
}

function runScenarioByName(scenarioName, runtime, lab) {
  if (scenarioName === 'passthrough') {
    return executePassthroughScenario(runtime);
  }
  if (lab !== null && scenarioName === 'all') {
    return runEveryScenario(lab, runtime);
  }
  if (lab === null || !Object.hasOwn(lab.scenarios, scenarioName)) {
    throw new Error(`Unsupported scenario '${scenarioName}'.`);
  }
  return lab.scenarios[scenarioName].run(runtime);
}

/**
 * Executes `scenarioName` of `lab` (`all` runs every scenario that applies, one
 * after another) and returns the structured JSON report emitted by the CLI. A
 * program with no lab file has `passthrough` only, and passes `null`.
 */
export async function runScenario(scenarioName, rawRuntime, lab = null) {
  const runtime = normalizeScenarioRuntime(rawRuntime);
  const scenarioPayload = await runScenarioByName(scenarioName, runtime, lab);
  return {
    layer: runtime.tmuxMode === null ? 3 : 4,
    platform: process.platform,
    arch: process.arch,
    program: runtime.program,
    tmuxConfig: runtime.tmuxMode,
    ...scenarioPayload,
  };
}
```

- [ ] **Step 5: Build and explain from the lab file**

Create `rig/xterm/src/harness_help.mjs`:

```js
/** `--help` text of the xterm.js and tmux harness, listing every lab it found. */

import { PLATFORM_NAMES, TMUX_CONFIGURATIONS } from './lab_registry.mjs';

const NAME_COLUMN_WIDTH = 22;

function formatRow(theme, name, description, indent = '  ') {
  return `${indent}${theme.accent}${name}${theme.reset}${' '.repeat(Math.max(1, NAME_COLUMN_WIDTH - indent.length + 2 - name.length))}${description}`;
}

function describeLimits(scenario) {
  const limits = [
    [scenario.platforms, PLATFORM_NAMES, ''],
    [scenario.tmux, TMUX_CONFIGURATIONS, 'tmux '],
  ].flatMap(([names, everyName, label]) =>
    names.length < everyName.length ? [`${label}${names.join(', ')}`] : []);
  return limits.length > 0 ? ` (only ${limits.join('; ')})` : '';
}

function formatLab(theme, lab) {
  return [
    '',
    `  ${theme.bold}${lab.name}${theme.reset}: ${lab.summary} (default: '${lab.defaultScenario}')`,
    ...Object.entries(lab.scenarios).map(([scenarioName, scenario]) =>
      formatRow(theme, scenarioName, `${scenario.summary}${describeLimits(scenario)}`, '    ')),
  ];
}

function createModeHelp(isTmux) {
  return isTmux
    ? {
        commands: ['just xterm-tmux', './rig/xterm/run-tmux.sh'],
        configuration: '<stock|full> ',
        purpose:
          '  Build a workspace example binary and run it inside a private tmux server attached to headless xterm.js 6.0.0 (Layer 4).',
      }
    : {
        commands: ['just xterm', './rig/xterm/run.sh'],
        configuration: '',
        purpose:
          '  Build a workspace example binary and run it inside headless Playwright Chromium xterm.js 6.0.0 (Layer 3).',
      };
}

function formatExamples([justCommand, scriptPath], isTmux, labs) {
  return labs.flatMap((lab) => {
    const [firstScenario] = Object.keys(lab.scenarios);
    const configuration = isTmux ? 'full ' : '';
    return [
      `  ${justCommand} ${configuration}${lab.name}`,
      `  ${scriptPath} ${configuration}${lab.name} ${firstScenario} --timeout-ms 25000`,
    ];
  });
}

/**
 * Formats structured `--help` text for the direct xterm.js or tmux harness CLI
 * over `labs`, returning the text written to stdout or before usage errors.
 */
export function buildHarnessHelpText(theme, labs, { isTmux = false } = {}) {
  const { commands, configuration, purpose } = createModeHelp(isTmux);
  const heading = (title) => `${theme.heading}${title}:${theme.reset}`;
  return [
    heading('Usage'),
    ...commands.map((command) =>
      `  ${theme.bold}${command}${theme.reset} ${configuration}<program> [scenario] [--timeout-ms <ms>] [-- extra_args...]`),
    '', heading('Purpose'), purpose,
    '', heading('Arguments'),
    ...(isTmux
      ? [formatRow(theme, '<stock|full>', 'Private tmux config profile (rig/tmux/stock.conf or rig/tmux/full.conf)')]
      : []),
    formatRow(theme, '<program>', 'A lab listed below, or any other Cargo example of the workspace'),
    formatRow(theme, '[scenario]', "Scenario name (default: the lab's own, 'passthrough' for a program with no lab)"),
    '', heading('Scenarios'),
    formatRow(theme, 'all', 'Run every scenario of a lab that applies here, one after another'),
    formatRow(theme, 'passthrough', 'Run any <program> with --log managed by the harness'),
    ...labs.flatMap((lab) => formatLab(theme, lab)),
    '', heading('Options'),
    formatRow(theme, '-h, --help', 'Show this help text on stdout and exit 0'),
    formatRow(theme, '--timeout-ms <ms>', "Bounded per-condition timeout in milliseconds (default: the lab's own)"),
    formatRow(theme, '--', 'Forward all remaining arguments verbatim to <program>'),
    `  ${theme.muted}(Note: --log <path> is managed automatically by the harness and must not be passed manually.)${theme.reset}`,
    '', heading('Streams'),
    '  stdout                 Single machine-parseable JSON report object',
    '  stderr                 Build/scenario progress, warnings, errors, and final status summary',
    '', heading('Examples'),
    ...formatExamples(commands, isTmux, labs),
  ].join('\n');
}
```

In `rig/xterm/src/harness.mjs`, replace:

```js
import { archiveHarnessError, archiveHarnessReport, createLifecycleDiagnostics } from './log_archive.mjs';
import { runScenario } from './scenarios/scenarios.mjs';
```

with:

```js
import { buildHarnessHelpText } from './harness_help.mjs';
import { findLab, loadLabs } from './lab_registry.mjs';
import { archiveHarnessError, archiveHarnessReport, createLifecycleDiagnostics } from './log_archive.mjs';
import { runScenario } from './scenario_runner.mjs';
```

In `rig/xterm/src/harness.mjs`, delete:

```js
function createModeHelpMetadata(theme, isTmux) {
  if (isTmux) {
    return {
      usageLines: [
        `  ${theme.bold}just xterm-tmux${theme.reset} <stock|full> <program> [scenario] [--timeout-ms <ms>] [-- extra_args...]`,
        `  ${theme.bold}./rig/xterm/run-tmux.sh${theme.reset} <stock|full> <program> [scenario] [--timeout-ms <ms>] [-- extra_args...]`,
      ],
      purposeLine:
        '  Build a workspace example binary and run it inside a private tmux server attached to headless xterm.js 6.0.0 (Layer 4).',
      argumentLines: [
        `  ${theme.accent}<stock|full>${theme.reset}           Private tmux config profile (rig/tmux/stock.conf or rig/tmux/full.conf)`,
        `  ${theme.accent}<program>${theme.reset}              Cargo example binary name (for example: capability_probe)`,
        `  ${theme.accent}[scenario]${theme.reset}             Scenario name (default: 'mouse' for mouse_lab, 'all' for capability_probe, 'passthrough' otherwise)`,
      ],
      exampleLines: [
        '  just xterm-tmux full capability_probe',
        '  just xterm-tmux stock capability_probe interactive',
        '  ./rig/xterm/run-tmux.sh full capability_probe osc52 --timeout-ms 25000',
      ],
    };
  }
  return {
    usageLines: [
      `  ${theme.bold}just xterm${theme.reset} <program> [scenario] [--timeout-ms <ms>] [-- extra_args...]`,
      `  ${theme.bold}./rig/xterm/run.sh${theme.reset} <program> [scenario] [--timeout-ms <ms>] [-- extra_args...]`,
    ],
    purposeLine:
      '  Build a workspace example binary and run it inside headless Playwright Chromium xterm.js 6.0.0 (Layer 3).',
    argumentLines: [
      `  ${theme.accent}<program>${theme.reset}              Cargo example binary name (for example: capability_probe)`,
      `  ${theme.accent}[scenario]${theme.reset}             Scenario name (default: 'mouse' for mouse_lab, 'all' for capability_probe, 'passthrough' otherwise)`,
    ],
    exampleLines: [
      '  just xterm mouse_lab x1 -- --query-modes',
      '  just xterm capability_probe',
      '  just xterm capability_probe interactive',
      '  just xterm capability_probe panic --timeout-ms 15000',
      '  ./rig/xterm/run.sh capability_probe batch -- --osc52 "tuikit-probe"',
    ],
  };
}

/**
 * Formats structured `--help` text for the direct xterm.js or tmux harness CLI,
 * returning the multi-section help string written to stdout or usage errors.
 */
export function buildHarnessHelpText(theme, { isTmux = false } = {}) {
  const modeHelp = createModeHelpMetadata(theme, isTmux);
  return [
    `${theme.heading}Usage:${theme.reset}`,
    ...modeHelp.usageLines,
    '',
    `${theme.heading}Purpose:${theme.reset}`,
    modeHelp.purposeLine,
    '',
    `${theme.heading}Arguments:${theme.reset}`,
    ...modeHelp.argumentLines,
    '',
    `${theme.heading}Scenarios:${theme.reset}`,
    `  ${theme.accent}mouse${theme.reset}                  Run every mouse_lab scenario, x1 through x14 (mouse_lab only)`,
    `  ${theme.accent}x1 through x14${theme.reset}          Individual mouse_lab scenarios (mouse_lab only):`,
    '    x1 clean exit and mode queries; x2 panic cleanup; x3 ignored hover',
    '    x4 targets; x5 selection drag; x6 multi-click; x7 edge scroll; x8 wheel',
    '    x9 wheel during drag; x10 forwarding; x11 modifiers; x12 wheel arrows',
    '    x13 keyboard selection; x14 buttons and Control',
    `  ${theme.accent}all${theme.reset}                    Run batch, osc52, interactive, and panic sequentially`,
    `  ${theme.accent}batch${theme.reset}                  Run non-interactive capability_probe sections and verify modes`,
    `  ${theme.accent}osc52${theme.reset}                  Verify OSC 52 clipboard payload delivery`,
    `  ${theme.accent}interactive${theme.reset}            Drive pointer, keyboard, paste, focus, and Kitty Enter checks`,
    `  ${theme.accent}panic${theme.reset}                  Trigger F12 test panic and verify terminal mode teardown`,
    `  ${theme.accent}passthrough${theme.reset}            Run a custom <program> with --log managed by the harness`,
    '',
    `${theme.heading}Options:${theme.reset}`,
    `  ${theme.accent}-h, --help${theme.reset}             Show this help text on stdout and exit 0`,
    `  ${theme.accent}--timeout-ms <ms>${theme.reset}      Bounded per-condition timeout in milliseconds (default: 20000)`,
    `  ${theme.accent}--${theme.reset}                     Forward all remaining arguments verbatim to <program>`,
    `  ${theme.muted}(Note: --log <path> is managed automatically by the harness and must not be passed manually.)${theme.reset}`,
    '',
    `${theme.heading}Streams:${theme.reset}`,
    '  stdout                 Single machine-parseable JSON report object',
    '  stderr                 Build/scenario progress, warnings, errors, and final status summary',
    '',
    `${theme.heading}Examples:${theme.reset}`,
    ...modeHelp.exampleLines,
  ].join('\n');
}

```

In `rig/xterm/src/harness.mjs`, replace:

```js
      "Pass a valid Cargo example binary name such as 'capability_probe'.",
```

with:

```js
      'Pass a valid Cargo example binary name: letters, digits, dashes and underscores.',
```

In `rig/xterm/src/harness.mjs`, replace:

```js
/** Returns the minimal feature-aware Cargo command for a workspace example. */
export function buildCargoExampleArgs(programName, manifestPath) {
  const selection = programName === 'mouse_lab' ? ['-p', 'ratatui-mouse'] : ['--workspace'];
  const features = programName === 'mouse_lab' ? ['--features', 'vt100'] : [];
```

with:

```js
/**
 * Returns the smallest Cargo command that builds an example: the lab's package
 * and features, or the whole workspace for a program with no lab (`null`).
 */
export function buildCargoExampleArgs(programName, manifestPath, lab) {
  const selection = lab === null ? ['--workspace'] : ['-p', lab.package];
  const features = lab === null || lab.features.length === 0 ? [] : ['--features', lab.features.join(',')];
```

In `rig/xterm/src/harness.mjs`, replace:

```js
function invokeCargoExampleBuild(programName, stderrTheme) {
```

with:

```js
function invokeCargoExampleBuild(programName, lab, stderrTheme) {
```

In `rig/xterm/src/harness.mjs`, replace:

```js
    buildCargoExampleArgs(programName, manifestPath),
```

with:

```js
    buildCargoExampleArgs(programName, manifestPath, lab),
```

In `rig/xterm/src/harness.mjs`, replace:

```js
      'Check available example names under rig/probe/examples/ and fix any compile errors above.';
```

with:

```js
      `Check that '${programName}' is an example of the workspace and fix any compile errors above.`;
```

In `rig/xterm/src/harness.mjs`, replace:

```js
function ensureCompiledProgramBinary(programName, stderrTheme) {
```

with:

```js
function ensureCompiledProgramBinary(programName, lab, stderrTheme) {
```

In `rig/xterm/src/harness.mjs`, replace:

```js
  invokeCargoExampleBuild(programName, stderrTheme);
```

with:

```js
  invokeCargoExampleBuild(programName, lab, stderrTheme);
```

In `rig/xterm/src/harness.mjs`, replace:

```js
function handleCliFailure(caughtError, stderrTheme, scriptName, shouldRequireTmuxConfig) {
  if (caughtError instanceof CliUsageError) {
    const helpBlock = buildHarnessHelpText(stderrTheme, { isTmux: shouldRequireTmuxConfig });
```

with:

```js
function handleCliFailure(caughtError, { stderrTheme, scriptName, isTmux, labs }) {
  if (caughtError instanceof CliUsageError) {
    const helpBlock = buildHarnessHelpText(stderrTheme, labs, { isTmux });
```

In `rig/xterm/src/harness.mjs`, replace:

```js
  parsedArgs,
```

with:

```js
  parsedArgs,
  lab,
```

In `rig/xterm/src/harness.mjs`, replace:

```js
      diagnostics,
    }));
```

with:

```js
      diagnostics,
    }, lab));
```

In `rig/xterm/src/harness.mjs`, replace:

```js
  try {
    const parsedArgs = parseHarnessArgs(argv, { requireTmuxConfig });
    if (parsedArgs.isHelp) {
      process.stdout.write(`${buildHarnessHelpText(stdoutTheme, { isTmux: requireTmuxConfig })}\n`);
```

with:

```js
  let labs = [];
  try {
    labs = await loadLabs();
    const parsedArgs = parseHarnessArgs(argv, labs, { requireTmuxConfig });
    if (parsedArgs.isHelp) {
      process.stdout.write(`${buildHarnessHelpText(stdoutTheme, labs, { isTmux: requireTmuxConfig })}\n`);
```

In `rig/xterm/src/harness.mjs`, replace:

```js
    const diagnostics = createHarnessDiagnostics(parsedArgs, observeProcessLifecycle);
    const programPath = diagnostics.runSync('build', () => ensureCompiledProgramBinary(parsedArgs.program, stderrTheme));
```

with:

```js
    const lab = findLab(labs, parsedArgs.program);
    const diagnostics = createHarnessDiagnostics(parsedArgs, observeProcessLifecycle);
    const programPath = diagnostics.runSync('build', () => ensureCompiledProgramBinary(parsedArgs.program, lab, stderrTheme));
```

In `rig/xterm/src/harness.mjs`, replace:

```js
      parsedArgs,
```

with:

```js
      parsedArgs,
      lab,
```

In `rig/xterm/src/harness.mjs`, replace:

```js
    return handleCliFailure(caughtError, stderrTheme, scriptName, requireTmuxConfig);
```

with:

```js
    return handleCliFailure(caughtError, { stderrTheme, scriptName, isTmux: requireTmuxConfig, labs });
```

- [ ] **Step 6: Run them again**

Run: `node --test rig/xterm/test/unit/args.test.mjs rig/xterm/test/unit/scenario_runner.test.mjs rig/xterm/test/mouse.test.mjs rig/xterm/test/log_archive/archive.test.mjs`

Expected: PASS, 42 tests.

- [ ] **Step 7: Commit**

```sh
git add rig/xterm
git commit -m "refactor(rig): select, build and explain labs from their files"
```

### Task 5: One command describes a lab, and one runs them all

**Files:**

- Create: `rig/xterm/src/describe_lab.mjs`, `rig/xterm/src/run_labs.mjs`
- Test: `rig/xterm/test/unit/describe_lab.test.mjs`, `rig/xterm/test/unit/run_labs.test.mjs`

- [ ] **Step 1: Write the failing tests**

Create `rig/xterm/test/unit/describe_lab.test.mjs`:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { runDescribeLabCli } from '../../src/describe_lab.mjs';
import { createSampleLab } from '../fixtures/sample_lab.mjs';

async function runCli(argv) {
  const output = { stdout: '', stderr: '' };
  const collect = (name) => ({ write: (text) => { output[name] += text; } });
  const labs = [createSampleLab('sample_lab', { features: ['one', 'two'], defaultScenario: 'first' })];
  const status = await runDescribeLabCli({ argv, labs, stdout: collect('stdout'), stderr: collect('stderr') });
  return { status, ...output };
}

test('describe_lab prints how to build a lab, and any other program, as one JSON object', async () => {
  const known = await runCli(['sample_lab']);
  assert.equal(known.status, 0);
  assert.deepEqual(JSON.parse(known.stdout),
    { package: 'sample-package', features: ['one', 'two'], defaultScenario: 'first' });
  const unknown = await runCli(['other_example']);
  assert.deepEqual(JSON.parse(unknown.stdout), { package: null, features: [], defaultScenario: 'passthrough' });
});

test('describe_lab prints the Cargo arguments of the build one per line', async () => {
  const known = (await runCli(['sample_lab', '--cargo-args'])).stdout.trimEnd().split('\n');
  assert.deepEqual(known.slice(0, 2), ['build', '--manifest-path']);
  assert.ok(known[2].endsWith('Cargo.toml'));
  assert.deepEqual(known.slice(3), ['-p', 'sample-package', '--example', 'sample_lab', '--features', 'one,two']);
  const unknown = (await runCli(['other_example', '--cargo-args'])).stdout.trimEnd().split('\n');
  assert.deepEqual(unknown.slice(3), ['--workspace', '--example', 'other_example']);
});

test('describe_lab refuses anything but one program', async () => {
  for (const argv of [[], ['one', 'two'], ['--unknown']]) {
    const refused = await runCli(argv);
    assert.equal(refused.status, 2);
    assert.equal(refused.stdout, '');
    assert.match(refused.stderr, /\u274c .*\n {2}\u26a0\ufe0f /);
  }
  assert.match((await runCli(['--help'])).stdout, /^Usage:/);
});
```

Create `rig/xterm/test/unit/run_labs.test.mjs`:

```js
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import { CliUsageError } from '../../src/args.mjs';
import { parseRunLabsArgs, runLabs, runLabsCli, selectCiLabs } from '../../src/run_labs.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';
import { withTempDirectory } from '../fixtures/temp_directory.mjs';

const MACOS_ALONE = Object.freeze({ platform: 'macos', tmux: 'none' });

function writeReport({ reportPath }) {
  fs.writeFileSync(reportPath, '{"scenario":"all"}\n', 'utf8');
}

test('parseRunLabsArgs needs a log directory and a known tmux configuration', () => {
  assert.deepEqual(parseRunLabsArgs(['--tmux', 'full', '--log-dir', '/logs']),
    { tmuxMode: 'full', logDirectory: path.resolve('/logs') });
  assert.equal(parseRunLabsArgs(['--log-dir', '/logs']).tmuxMode, null);
  for (const argv of [[], ['--tmux', 'full'], ['--log-dir'], ['--log-dir', '--tmux'], ['mouse'],
    ['--tmux', 'tiny', '--log-dir', '/logs'], ['--log-dir', '/a', '--log-dir', '/b']]) {
    assert.throws(() => parseRunLabsArgs(argv), CliUsageError, JSON.stringify(argv));
  }
});

test('selectCiLabs keeps the labs that ask for this configuration and can run in it', () => {
  const labs = [
    createSampleLab('everywhere'),
    createSampleLab('tmux_only', { ci: { scenario: 'all', tmux: ['full'] } }),
    createSampleLab('linux_only', { scenarios: { first: createSampleScenario({ platforms: ['linux'] }) } }),
  ];
  assert.deepEqual(selectCiLabs(labs, MACOS_ALONE).map((lab) => lab.name), ['everywhere']);
});

test('runLabs keeps every report, runs the rest after a failure, and names each problem', async () => {
  await withTempDirectory('tuikit-run-labs-', async (logDirectory) => {
    const outcomes = { broken: 1, crashed: new Error('spawn failed'), passing: 0 };
    const results = await runLabs({
      labs: Object.keys(outcomes).map((name) => createSampleLab(name)),
      tmuxMode: null, logDirectory, configuration: MACOS_ALONE,
      runProcess: async (options) => {
        writeReport(options);
        const outcome = outcomes[options.lab.name];
        if (outcome instanceof Error) throw outcome;
        return outcome;
      },
    });
    assert.deepEqual(results, [
      { name: 'broken', problems: ['exited with status 1'] },
      { name: 'crashed', problems: ['spawn failed'] },
      { name: 'passing', problems: [] },
    ]);
    assert.ok(fs.existsSync(path.join(logDirectory, 'passing', 'report.json')));
  });
});

test('runLabs compares a report with the baseline its lab names', async () => {
  await withTempDirectory('tuikit-run-baseline-', async (logDirectory) => {
    const baseline = JSON.parse(fs.readFileSync(new URL('../../../expected/xterm-macos.json', import.meta.url), 'utf8'));
    const runWith = (report) => runLabs({
      labs: [createSampleLab('probe', { baselineFor: () => 'rig/expected/xterm-macos.json' })],
      tmuxMode: null, logDirectory, configuration: MACOS_ALONE,
      runProcess: async ({ reportPath }) => {
        fs.writeFileSync(reportPath, JSON.stringify(report), 'utf8');
        return 0;
      },
    });
    assert.deepEqual(await runWith(baseline), [{ name: 'probe', problems: [] }]);
    const changed = { ...baseline, cell_size: { answered: !baseline.cell_size.answered } };
    const [{ problems }] = await runWith(changed);
    assert.equal(problems.length, 1);
    assert.match(problems[0], /^differs from rig\/expected\/xterm-macos\.json: cell_size\.answered/);
  });
});

test('runLabsCli fails when any lab failed or none applied, and passes otherwise', async () => {
  await withTempDirectory('tuikit-run-cli-', async (logDirectory) => {
    const runCli = async (labs, exitStatus) => {
      let stderrText = '';
      const status = await runLabsCli({
        argv: ['--log-dir', logDirectory], labs,
        stdout: { write: () => assert.fail('stdout must stay empty') },
        stderr: { write: (text) => { stderrText += text; } },
        runProcess: async (options) => { writeReport(options); return exitStatus; },
      });
      return { status, stderrText };
    };
    assert.equal((await runCli([createSampleLab('sample_lab')], 0)).status, 0);
    const failed = await runCli([createSampleLab('sample_lab')], 1);
    assert.equal(failed.status, 1);
    assert.match(failed.stderrText, /\u274c sample_lab\n {2}exited with status 1/);
    const empty = await runCli([], 0);
    assert.equal(empty.status, 1);
    assert.match(empty.stderrText, /No lab applies/);
  });
});
```

- [ ] **Step 2: Run them and see them fail**

Run: `node --test rig/xterm/test/unit/describe_lab.test.mjs rig/xterm/test/unit/run_labs.test.mjs`

Expected: FAIL. Both files report `Cannot find module`.

- [ ] **Step 3: Write the two commands**

Create `rig/xterm/src/describe_lab.mjs`:

```js
/**
 * Prints how to build a program, so the Orca and iTerm2 drivers read the same
 * descriptor files as this harness and keep no list of their own.
 */

import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { CliUsageError, hasHelpFlagBeforeDoubleDash } from './args.mjs';
import { buildCargoExampleArgs, createCliTheme, isDirectCliExecution } from './harness.mjs';
import { findLab, loadLabs } from './lab_registry.mjs';

const MODULE_FILE_PATH = fileURLToPath(import.meta.url);
const MANIFEST_PATH = path.resolve(path.dirname(MODULE_FILE_PATH), '..', '..', '..', 'Cargo.toml');

const HELP_TEXT = `Usage:
  node rig/xterm/src/describe_lab.mjs <program> [--cargo-args]

Purpose:
  Print what a driver needs to build <program>, from its lab file.

Arguments:
  <program>              Cargo example binary name

Options:
  -h, --help             Show this help text on stdout and exit 0
  --cargo-args           Print the arguments of the Cargo build, one per line

Streams:
  stdout                 One JSON object with "package", "features" and "defaultScenario". A program
                         with no lab file has a null package and only the 'passthrough' scenario
  stderr                 Errors and recovery hints
`;

/** Returns `{ package, features, defaultScenario }` for `programName`. */
export function describeLab(labs, programName) {
  const lab = findLab(labs, programName);
  return {
    package: lab?.package ?? null,
    features: lab?.features ?? [],
    defaultScenario: lab?.defaultScenario ?? 'passthrough',
  };
}

function parseDescribeArgs(argv) {
  const programNames = argv.filter((token) => token !== '--cargo-args');
  if (programNames.length !== 1 || programNames[0].startsWith('-')) {
    throw new CliUsageError(
      'Expected exactly one <program>.',
      'Usage: node rig/xterm/src/describe_lab.mjs <program> [--cargo-args]',
    );
  }
  return { programName: programNames[0], shouldPrintCargoArgs: argv.includes('--cargo-args') };
}

/** Runs the command line and returns its exit status (`0`, `1` or `2`). */
export async function runDescribeLabCli({
  argv = process.argv.slice(2), stdout = process.stdout, stderr = process.stderr, labs = null,
} = {}) {
  if (hasHelpFlagBeforeDoubleDash(argv)) {
    stdout.write(HELP_TEXT);
    return 0;
  }
  try {
    const { programName, shouldPrintCargoArgs } = parseDescribeArgs(argv);
    const knownLabs = labs ?? (await loadLabs());
    const output = shouldPrintCargoArgs
      ? buildCargoExampleArgs(programName, MANIFEST_PATH, findLab(knownLabs, programName)).join('\n')
      : JSON.stringify(describeLab(knownLabs, programName));
    stdout.write(`${output}\n`);
    return 0;
  } catch (caughtError) {
    const theme = createCliTheme(stderr);
    stderr.write(`${theme.error}\u274c describe_lab.mjs: ${caughtError.message}${theme.reset}\n`);
    stderr.write(`  ${theme.warn}\u26a0\ufe0f ${caughtError.recoveryHint ?? 'Run it with --help.'}${theme.reset}\n`);
    return caughtError instanceof CliUsageError ? 2 : 1;
  }
}

if (isDirectCliExecution(MODULE_FILE_PATH)) {
  process.exitCode = await runDescribeLabCli();
}
```

Create `rig/xterm/src/run_labs.mjs`:

```js
/**
 * Runs the `ci` entry of every laboratory that applies to this platform, one
 * after another, keeps each log and report, and compares recorded baselines.
 */

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { CliUsageError, hasHelpFlagBeforeDoubleDash, VALID_TMUX_CONFIGS } from './args.mjs';
import { compareReportAgainstExpected } from './expected_compare.mjs';
import { createCliTheme, isDirectCliExecution } from './harness.mjs';
import { canRunScenario, createConfiguration, loadLabs } from './lab_registry.mjs';

const MODULE_FILE_PATH = fileURLToPath(import.meta.url);
const SOURCE_DIRECTORY = path.dirname(MODULE_FILE_PATH);
const REPOSITORY_ROOT = path.resolve(SOURCE_DIRECTORY, '..', '..', '..');

const HELP_TEXT = `Usage:
  node rig/xterm/src/run_labs.mjs [--tmux <stock|full>] --log-dir <dir>

Purpose:
  Run what every lab file asks of CI on this platform. Each lab runs even when
  an earlier one failed, and the command fails when any of them did.

Options:
  -h, --help             Show this help text on stdout and exit 0
  --tmux <stock|full>    Run inside a private tmux server (default: xterm.js alone)
  --log-dir <dir>        Directory for each lab's logs and its report, <program>/report.json

Streams:
  stdout                 Nothing
  stderr                 The output of each lab, baseline differences, and the summary

Examples:
  node rig/xterm/src/run_labs.mjs --log-dir target/labs
  node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/labs-tmux-full
`;

/** Parses the command line into `{ tmuxMode, logDirectory }`. */
export function parseRunLabsArgs(argv) {
  const options = new Map();
  for (let index = 0; index < argv.length; index += 2) {
    const [optionName, optionValue] = [argv[index], argv[index + 1]];
    if (!['--tmux', '--log-dir'].includes(optionName) || options.has(optionName)) {
      throw new CliUsageError(`Unexpected argument '${optionName}'.`, "Run with '--help' to see the options.");
    }
    if (optionValue === undefined || optionValue.startsWith('--')) {
      throw new CliUsageError(`Option '${optionName}' requires a value.`, "Run with '--help' to see the options.");
    }
    options.set(optionName, optionValue);
  }
  const tmuxMode = options.get('--tmux') ?? null;
  if (tmuxMode !== null && !VALID_TMUX_CONFIGS.includes(tmuxMode)) {
    throw new CliUsageError(`Invalid tmux configuration '${tmuxMode}'.`, "Pass '--tmux stock' or '--tmux full'.");
  }
  if (!options.has('--log-dir')) {
    throw new CliUsageError("Missing required option '--log-dir'.", 'Pass a directory, for example: --log-dir target/labs');
  }
  return { tmuxMode, logDirectory: path.resolve(options.get('--log-dir')) };
}

/** Lists the labs whose `ci` entry applies to a `{ platform, tmux }` configuration. */
export function selectCiLabs(labs, configuration) {
  return labs.filter(
    (lab) => lab.ci.tmux.includes(configuration.tmux) && canRunScenario(lab, lab.ci.scenario, configuration),
  );
}

/**
 * Runs one lab in a process of its own, with its report in `reportPath`, and
 * resolves to the exit status, which is `null` when a signal ended it.
 */
export function runLabProcess({ lab, tmuxMode, labLogDirectory, reportPath }) {
  const script = tmuxMode === null ? ['harness.mjs'] : ['tmux_session.mjs', tmuxMode];
  const [scriptName, ...configurationArgs] = script;
  const reportFile = fs.openSync(reportPath, 'w');
  const child = spawn(
    process.execPath,
    [path.join(SOURCE_DIRECTORY, scriptName), ...configurationArgs, lab.name, lab.ci.scenario],
    {
      cwd: REPOSITORY_ROOT,
      env: { ...process.env, RIG_XTERM_LOG_DIR: labLogDirectory },
      stdio: ['ignore', reportFile, 'inherit'],
    },
  );
  return new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', resolve);
  }).finally(() => fs.closeSync(reportFile));
}

function compareWithBaseline(lab, configuration, reportPath) {
  const baselinePath = lab.baselineFor(configuration);
  if (baselinePath === null) {
    return [];
  }
  const { diffs } = compareReportAgainstExpected(
    fs.readFileSync(reportPath, 'utf8'),
    fs.readFileSync(path.resolve(REPOSITORY_ROOT, baselinePath), 'utf8'),
  );
  return diffs.map((difference) => `differs from ${baselinePath}: ${difference}`);
}

async function runLab(lab, { tmuxMode, logDirectory, configuration, runProcess }) {
  const labLogDirectory = path.join(logDirectory, lab.name);
  const reportPath = path.join(labLogDirectory, 'report.json');
  fs.mkdirSync(labLogDirectory, { recursive: true });
  const exitStatus = await runProcess({ lab, tmuxMode, labLogDirectory, reportPath });
  return exitStatus === 0
    ? compareWithBaseline(lab, configuration, reportPath)
    : [`exited with status ${exitStatus}`];
}

/**
 * Runs every selected lab in turn and returns `[{ name, problems }]`, one entry
 * per lab. A lab that throws is a problem of that lab, and the rest still run.
 */
export async function runLabs({
  labs, tmuxMode, logDirectory, configuration = createConfiguration(tmuxMode),
  runProcess = runLabProcess, log = () => {},
}) {
  const results = [];
  for (const lab of selectCiLabs(labs, configuration)) {
    log(`==> ${lab.name} ${lab.ci.scenario} (${configuration.platform}, tmux ${configuration.tmux})`);
    const problems = await runLab(lab, { tmuxMode, logDirectory, configuration, runProcess })
      .catch((error) => [error.message]);
    results.push({ name: lab.name, problems });
  }
  return results;
}

/** Runs the command line and returns its exit status (`0`, `1` or `2`). */
export async function runLabsCli({
  argv = process.argv.slice(2), stdout = process.stdout, stderr = process.stderr, labs = null, runProcess,
} = {}) {
  const theme = createCliTheme(stderr);
  const log = (line) => stderr.write(`${line}\n`);
  if (hasHelpFlagBeforeDoubleDash(argv)) {
    stdout.write(HELP_TEXT);
    return 0;
  }
  try {
    const { tmuxMode, logDirectory } = parseRunLabsArgs(argv);
    const results = await runLabs({ labs: labs ?? (await loadLabs()), tmuxMode, logDirectory, runProcess, log });
    if (results.length === 0) {
      throw new Error('No lab applies to this platform and configuration.');
    }
    for (const { name, problems } of results) {
      const isPassed = problems.length === 0;
      log(`${isPassed ? theme.success : theme.error}${isPassed ? '\u2705' : '\u274c'} ${name}${theme.reset}`);
      problems.forEach((problem) => log(`  ${problem}`));
    }
    return results.every(({ problems }) => problems.length === 0) ? 0 : 1;
  } catch (caughtError) {
    log(`${theme.error}\u274c run_labs.mjs: ${caughtError.message}${theme.reset}`);
    log(`  ${theme.warn}\u26a0\ufe0f ${caughtError.recoveryHint ?? 'Read the output above.'}${theme.reset}`);
    return caughtError instanceof CliUsageError ? 2 : 1;
  }
}

if (isDirectCliExecution(MODULE_FILE_PATH)) {
  process.exitCode = await runLabsCli();
}
```

- [ ] **Step 4: Run them again**

Run: `node --test rig/xterm/test/unit/describe_lab.test.mjs rig/xterm/test/unit/run_labs.test.mjs`

Expected: PASS, 8 tests.

- [ ] **Step 5: Commit**

```sh
git add rig/xterm
git commit -m "feat(rig): describe a lab, and run every lab with one command"
```

### Task 6: Scenarios can read the screen, the pane and a late answer

What the labs of later slices need from the shared harness, so none of them changes it.

**Files:**

- Create: `rig/xterm/src/labs/support/screen_rows.mjs`
- Change: `rig/xterm/src/bridge_server.mjs`, `rig/xterm/src/tmux_session.mjs`, `rig/xterm/web/index.html`
- Test: `rig/xterm/test/screen_state.test.mjs`

- [ ] **Step 1: Write the failing tests**

Create `rig/xterm/test/screen_state.test.mjs`:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { startBrowserBridge } from '../src/bridge_server.mjs';
import { readScreenRows } from '../src/labs/support/screen_rows.mjs';
import { createTmuxSession } from '../src/tmux_session.mjs';

const BACKGROUND_REPLY = '\x1b]11;rgb:';
// Enters the alternate screen, hides the cursor, asks for drags in SGR form and
// draws one row. Any input ends the program.
const FULL_SCREEN_SCRIPT = [
  'process.stdin.setRawMode(true);',
  'process.stdin.once("data", () => process.exit(0));',
  'process.stdout.write("\\x1b[?1049h\\x1b[?25l\\x1b[?1002h\\x1b[?1006h\\x1b[2;3Hpane row 界");',
].join(' ');

/** Resolves with everything the terminal sent once `isMatch` accepts it. */
function waitForInput(bridge, isMatch, timeoutMs = 10000) {
  return new Promise((resolve, reject) => {
    let receivedText = '';
    const failureTimer = setTimeout(() => {
      unsubscribe();
      reject(new Error(`Timed out waiting for input after ${JSON.stringify(receivedText)}`));
    }, timeoutMs);
    const unsubscribe = bridge.onTerminalInput((chunk) => {
      receivedText += chunk.toString('latin1');
      if (!isMatch(receivedText)) return;
      clearTimeout(failureTimer);
      unsubscribe();
      resolve(receivedText);
    });
  });
}

test('the bridge reports the rows, the active buffer and the cursor a program left', async () => {
  const bridge = await startBrowserBridge({ cols: 20, rows: 3 });
  try {
    await bridge.writeAndFlush('one\r\ntwo\r\nthree\r\nfour 界');
    assert.deepEqual(await bridge.getScreenRows(), ['two', 'three', 'four 界']);
    const normalState = await bridge.getTerminalState();
    assert.deepEqual([normalState.activeBuffer, normalState.isCursorHidden], ['normal', false]);

    await bridge.writeAndFlush('\x1b[?1049h\x1b[?25l\x1b[1;1Hfull');
    assert.deepEqual(await readScreenRows({ bridge, session: {}, timeoutMs: 5000 }), ['full', '', '']);
    const fullScreenState = await bridge.getTerminalState();
    assert.deepEqual([fullScreenState.activeBuffer, fullScreenState.isCursorHidden], ['alternate', true]);
  } finally {
    await bridge.close();
  }
});

test('holding the background reply lets every later reply pass first, and only that reply waits', async () => {
  const bridge = await startBrowserBridge({ cols: 20, rows: 3 });
  try {
    await bridge.holdBackgroundReply(300);
    const heldReply = waitForInput(bridge, (text) => text.includes(BACKGROUND_REPLY));
    await bridge.writeAndFlush('\x1b]11;?\x07\x1b[c');
    const receivedText = await heldReply;
    assert.ok(receivedText.indexOf('\x1b[?1;2c') >= 0, JSON.stringify(receivedText));
    assert.ok(receivedText.indexOf('\x1b[?1;2c') < receivedText.indexOf(BACKGROUND_REPLY));

    await bridge.holdBackgroundReply(0);
    const promptReply = waitForInput(bridge, (text) => text.includes('\x1b[?1;2c'));
    await bridge.writeAndFlush('\x1b]11;?\x07\x1b[c');
    assert.ok((await promptReply).startsWith(BACKGROUND_REPLY));
  } finally {
    await bridge.close();
  }
});

test('a tmux session reports the rows and the modes of its pane',
  { skip: process.platform === 'win32' }, async () => {
    const bridge = await startBrowserBridge({ cols: 40, rows: 5 });
    let session = null;
    try {
      session = await createTmuxSession({
        programPath: process.execPath,
        programArgs: ['-e', FULL_SCREEN_SCRIPT],
        tmuxMode: 'full', bridge, cols: 40, rows: 5,
      });
      await bridge.waitForScreenText('pane row');
      assert.equal((await readScreenRows({ bridge, session, timeoutMs: 5000 }))[1], '  pane row 界');
      assert.deepEqual(session.readPaneFlags(), {
        alternate_on: true, cursor_flag: false, mouse_any_flag: true,
        mouse_button_flag: true, mouse_standard_flag: false, mouse_sgr_flag: true,
      });
    } finally {
      session?.dispose();
      await bridge.close();
    }
  });
```

- [ ] **Step 2: Run them and see them fail**

Run: `node --test rig/xterm/test/screen_state.test.mjs`

Expected: FAIL. `Cannot find module '…/rig/xterm/src/labs/support/screen_rows.mjs'`.

- [ ] **Step 3: Report the rows, the buffer and the cursor, and hold the color answer**

In `rig/xterm/web/index.html`, replace:

```html
            applicationCursorKeysMode: terminal.modes.applicationCursorKeysMode,
```

with:

```html
            applicationCursorKeysMode: terminal.modes.applicationCursorKeysMode,
            activeBuffer: terminal.buffer.active.type,
            // Also only in the internals of the pinned xterm.js.
            isCursorHidden: terminal._core.coreService.isCursorHidden,
```

In `rig/xterm/web/index.html`, replace:

```html
        window.__hasScreenText = (expectedText) => {
```

with:

```html
        window.__getScreenRows = () => {
```

In `rig/xterm/web/index.html`, replace:

```html
          ).some((rowText) => rowText.includes(expectedText));
```

with:

```html
          );
        };
        window.__hasScreenText = (expectedText) =>
          window.__getScreenRows().some((rowText) => rowText.includes(expectedText));
        window.__backgroundReplyDelayMs = 0;
        window.__holdBackgroundReply = (milliseconds) => {
          window.__backgroundReplyDelayMs = milliseconds;
```

In `rig/xterm/web/index.html`, replace:

```html
        terminal.onData((data) => sendSocketJson(socket, { type: 'term_input', data }));
```

with:

```html
        terminal.onData((data) => {
          const sendInput = () => sendSocketJson(socket, { type: 'term_input', data });
          if (window.__backgroundReplyDelayMs > 0 && data.startsWith('\x1b]11;')) {
            window.setTimeout(sendInput, window.__backgroundReplyDelayMs);
          } else {
            sendInput();
          }
        });
```

In `rig/xterm/src/bridge_server.mjs`, replace:

```js
    },
    /** Waits until one screen row contains `expectedText`; `timeoutMs` 0 never times out. */
```

with:

```js
    },
    /** Returns the text of each visible row, top to bottom, without trailing blanks. */
    async getScreenRows(timeoutMs = 5000) {
      await flushPendingTerminalWrites(bridgeState, timeoutMs);
      return bridgeState.page.evaluate(() => window.__getScreenRows());
    },
    /** Delays every later answer to the background color query; 0 answers at once again. */
    holdBackgroundReply: (milliseconds) =>
      bridgeState.page.evaluate((value) => window.__holdBackgroundReply(value), milliseconds),
    /** Waits until one screen row contains `expectedText`; `timeoutMs` 0 never times out. */
```

- [ ] **Step 4: Read the pane from tmux**

tmux 3.3a answers no mode query, so a scenario reads the pane's flags instead.

In `rig/xterm/src/tmux_session.mjs`, replace:

```js
  'Rule 5 violation: cannot spawn child process before browser terminal is listening';
```

with:

```js
  'Rule 5 violation: cannot spawn child process before browser terminal is listening';

// The session the attached client shows, whose only pane runs the program.
const PANE_TARGET = 'probe:';
const PANE_FLAG_NAMES = Object.freeze([
  'alternate_on', 'cursor_flag', 'mouse_any_flag', 'mouse_button_flag', 'mouse_standard_flag', 'mouse_sgr_flag',
]);
```

In `rig/xterm/src/tmux_session.mjs`, replace:

```js

function queryTmuxServerInfo(socketName, sanitizedEnv) {
```

with:

```js

function runPaneQuery(socketName, sanitizedEnv, commandArgs) {
  const queryOutcome = spawnSync('tmux', ['-L', socketName, ...commandArgs], {
    env: sanitizedEnv,
    encoding: 'utf8',
  });
  if (queryOutcome.status !== 0) {
    throw new Error(
      `tmux ${commandArgs[0]} failed on '${socketName}': ${(queryOutcome.stderr ?? '').trim()}`,
    );
  }
  return queryOutcome.stdout;
}

function captureScreenRows(socketName, sanitizedEnv) {
  const screenText = runPaneQuery(socketName, sanitizedEnv, ['capture-pane', '-p', '-t', PANE_TARGET]);
  return screenText.replace(/\n$/, '').split('\n');
}

function readPaneFlags(socketName, sanitizedEnv) {
  const flagsText = runPaneQuery(socketName, sanitizedEnv, [
    'display-message', '-p', '-t', PANE_TARGET, PANE_FLAG_NAMES.map((flag) => `#{${flag}}`).join(','),
  ]);
  const flagValues = flagsText.trim().split(',');
  return Object.fromEntries(PANE_FLAG_NAMES.map((flag, index) => [flag, flagValues[index] === '1']));
}

function queryTmuxServerInfo(socketName, sanitizedEnv) {
```

In `rig/xterm/src/tmux_session.mjs`, replace:

```js
      return readTmuxPasteBuffer(socketName, sanitizedEnv);
```

with:

```js
      return readTmuxPasteBuffer(socketName, sanitizedEnv);
    },
    /** Returns the text of each row of the program's pane, as tmux holds it. */
    captureScreenRows() {
      return captureScreenRows(socketName, sanitizedEnv);
    },
    /** Returns which modes the pane has on, for a tmux that answers no mode query. */
    readPaneFlags() {
      return readPaneFlags(socketName, sanitizedEnv);
```

Create `rig/xterm/src/labs/support/screen_rows.mjs`:

```js
/** The rows a program shows, read the same way with and without tmux. */

/**
 * Returns the text of each visible row of the program's screen: tmux's own
 * copy of the pane inside tmux, and what xterm.js shows without it.
 */
export async function readScreenRows({ bridge, session, timeoutMs }) {
  return typeof session.captureScreenRows === 'function'
    ? session.captureScreenRows()
    : bridge.getScreenRows(timeoutMs);
}
```

- [ ] **Step 5: Run them again**

Run: `node --test rig/xterm/test/screen_state.test.mjs`

Expected: PASS, 3 tests. The third is skipped on Windows.

- [ ] **Step 6: Commit**

```sh
git add rig/xterm
git commit -m "feat(rig): read rows, cursor, buffer and pane modes in a scenario"
```

### Task 7: The Orca runner finds its labs

`run.sh` keeps the command line, the build and the lookup of Orca. One Node module holds the session, with one driver that talks to Orca's command line and that a test replaces.

**Files:**

- Create: `rig/orca/run_lab.mjs`, `rig/orca/labs/support/terminal_session.mjs`, `rig/orca/labs/mouse_lab/keyboard.mjs`, `rig/orca/labs/capability_probe.mjs`, `rig/orca/labs/mouse_lab.mjs`
- Delete: `rig/orca/mouse_lab.mjs`
- Change: `rig/orca/run.sh`
- Test: `rig/orca/test/keyboard.test.mjs` (moved from `mouse_lab.test.mjs`), `rig/orca/test/run_lab.test.mjs`, `rig/checks/tests/orca_runner_cli/`, `rig/checks/tests/orca_runner_tmux.rs`

- [ ] **Step 1: Write the failing tests**

Move `rig/orca/test/mouse_lab.test.mjs` to `rig/orca/test/keyboard.test.mjs`.

Replace all of `rig/orca/test/keyboard.test.mjs` with:

```js
import assert from 'node:assert/strict';
import { appendFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { assertLabRecords, runKeyboardScenario } from '../labs/mouse_lab/keyboard.mjs';

const setup = '\x1b[?1000h\x1b[?1002h\x1b[?1006h';
const teardown = '\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l';
const sequence = (label, text) => ({ kind: 'sequence', label, bytes: [...Buffer.from(text)] });
function replies(phase) {
  return [9, 1000, 1002, 1003, 1005, 1006, 1015, 1016].map(mode => ({
    kind: 'mode_reply', phase, mode, is_absent: false,
    state: phase === 'setup' && [1002, 1006].includes(mode) ? 1 : 2,
  }));
}
/** The paths the session put into the command it asked Orca to run. */
function readCommandPaths(command) {
  const [, logPath] = command.match(/'--log' '([^']+)'/);
  const [, exitPath] = command.match(/> '([^']+)'; exit$/);
  return { logPath, exitPath };
}

/** A terminal that behaves like the laboratory, or fails in the way `failure` names. */
function createFakeDriver(calls, failure) {
  let paths = null;
  const record = (value) => appendFileSync(paths.logPath, `${JSON.stringify(value)}\n`);
  return {
    async create(command) {
      calls.push({ type: 'create', command });
      paths = readCommandPaths(command);
      writeFileSync(paths.logPath, '');
      // Delayed readiness proves input is gated by both log and sentinel.
      setImmediate(() => {
        record(sequence('setup', setup));
        replies('setup').forEach(record);
        record({ kind: 'ready' });
        setImmediate(() => writeFileSync(`${paths.logPath}.ready`, 'ready'));
      });
      return 'term_test';
    },
    async readRows() { calls.push({ type: 'read' }); return []; },
    async send(handle, text) {
      assert.ok(existsSync(`${paths.logPath}.ready`));
      assert.match(readFileSync(paths.logPath, 'utf8'), /"kind":"ready"/);
      calls.push({ type: 'keyboard', text });
      if (failure === 'send') throw new Error('send failed');
      if (text === 'q') {
        record(sequence('teardown', teardown));
        record(sequence('leave_screen', '\x1b[?1049l\x1b[?25h'));
        replies('teardown').forEach(record);
        writeFileSync(paths.exitPath, failure === 'exit' ? '1' : '0');
      } else if (failure === 'no-copy') {
        writeFileSync(paths.exitPath, '0');
      } else {
        setImmediate(() => {
          record({ kind: 'event', event: { kind: 'Key' } });
          record({ kind: 'report', outcome: { kind: 'Copy', target: 'left', text: 'file.rs:12' } });
        });
      }
    },
    async waitExit() { calls.push({ type: 'exit' }); },
    async close() { calls.push({ type: 'close' }); },
  };
}

/** Runs `useDirectory` with a temporary directory of its own as `TMPDIR`. */
async function withTemporaryRoot(useDirectory) {
  const directory = mkdtempSync(path.join(tmpdir(), 'orca-lab-test-'));
  const outerRoot = process.env.TMPDIR;
  process.env.TMPDIR = directory;
  try {
    return await useDirectory(directory);
  } finally {
    if (outerRoot === undefined) delete process.env.TMPDIR; else process.env.TMPDIR = outerRoot;
    rmSync(directory, { recursive: true, force: true });
  }
}

async function runFixture(failure = null) {
  const calls = [];
  const records = await runKeyboardScenario({
    program: 'mouse_lab', binaryPath: '/bin/mouse_lab', programArgs: ['--query-modes'],
    tmuxMode: null, timeoutMs: 10_000, driver: createFakeDriver(calls, failure),
  }).catch((error) => { throw Object.assign(error, { calls }); });
  return { calls, records };
}

test('lab waits for readiness and Copy, sends keys only, validates X1/X13, closes', async () => {
  await withTemporaryRoot(async (directory) => {
    const { records, calls } = await runFixture();
    assert.equal(calls[0].command.includes('--batch'), false);
    assert.equal(records.find((record) => record.outcome?.kind === 'Copy').outcome.text, 'file.rs:12');
    assert.deepEqual(calls.map((call) => call.type),
      ['create', 'read', 'keyboard', 'keyboard', 'exit', 'close']);
    assert.equal(calls[3].text, 'q');
    assert.deepEqual(readdirSync(directory), [], 'a passed run leaves nothing behind');
  });
});

for (const failure of ['send', 'exit', 'no-copy']) {
  test(`lab closes its terminal and keeps its log on ${failure} failure`, async () => {
    await withTemporaryRoot(async (directory) => {
      await assert.rejects(runFixture(failure), (error) => {
        assert.match(error.message, /send failed|exit status|exited before/);
        assert.equal(error.calls.at(-1).type, 'close');
        assert.ok(error.recoveryHint.includes(directory));
        return true;
      });
      const [sessionDirectory] = readdirSync(directory);
      assert.ok(existsSync(path.join(directory, sessionDirectory, 'probe.jsonl')));
    });
  });
}

test('X1/X13 assertions reject incorrect Copy, pointer input, modes, and missing cleanup', async () => {
  const { records } = await withTemporaryRoot(() => runFixture());
  const altered = structuredClone(records);
  altered.find(record => record.outcome?.kind === 'Copy').outcome.text = 'wrong';
  assert.throws(() => assertLabRecords(altered), /exact keyboard Copy/);
  assert.throws(() => assertLabRecords([...records, { event: { kind: 'Mouse' } }]), /mouse input/);
  assert.throws(() => assertLabRecords(records.filter(record => record.label !== 'teardown')), /teardown/);
  const modes = structuredClone(records);
  modes.find(record => record.kind === 'mode_reply' && record.mode === 1002).state = 2;
  assert.throws(() => assertLabRecords(modes, true), /setup mode 1002/);
});

test('X1 rejects absent, missing, or enabled replies for every queried mode', async () => {
  const { records } = await withTemporaryRoot(() => runFixture());
  for (const phase of ['setup', 'teardown']) {
    for (const mode of [9, 1000, 1002, 1003, 1005, 1006, 1015, 1016]) {
      const isReply = record => record.kind === 'mode_reply'
        && record.phase === phase && record.mode === mode;
      const absent = structuredClone(records);
      Object.assign(absent.find(isReply), { is_absent: true, state: null });
      assert.throws(() => assertLabRecords(absent, true), /reply/);
      assert.throws(() => assertLabRecords(records.filter(record => !isReply(record)), true),
        /queried modes/);
      const wrongState = structuredClone(records);
      wrongState.find(isReply).state = phase === 'setup' && [1002, 1006].includes(mode) ? 2 : 1;
      assert.throws(() => assertLabRecords(wrongState, true), /mode/);
    }
  }
});

test('X1 accepts reset or permanent reset for inactive modes, never unsupported replies', async () => {
  const { records } = await withTemporaryRoot(() => runFixture());
  for (const record of records.filter(record => record.kind === 'mode_reply')) {
    if (!(record.phase === 'setup' && [1002, 1006].includes(record.mode))) record.state = 4;
  }
  assert.doesNotThrow(() => assertLabRecords(records, true));
  records.find(record => record.kind === 'mode_reply' && record.mode === 1005).state = 0;
  assert.throws(() => assertLabRecords(records, true), /mode 1005/);
});
```

Create `rig/orca/test/run_lab.test.mjs`:

```js
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { formatLabList, selectScenario } from '../run_lab.mjs';

const SCRIPT_PATH = fileURLToPath(new URL('../run_lab.mjs', import.meta.url));

function runCli(...cliArgs) {
  return spawnSync(process.execPath, [SCRIPT_PATH, ...cliArgs], { encoding: 'utf8' });
}

test('every lab file is listed with its default and its scenarios', async () => {
  const labList = await formatLabList();
  assert.match(labList, /^ {2}capability_probe: .*\(default: 'batch'\)$/m);
  assert.match(labList, /^ {2}mouse_lab: .*\(default: 'keyboard'\)$/m);
  assert.match(labList, /^ {4}keyboard +X1 and X13.*\(only tmux none\)$/m);
  assert.equal(runCli('list').stdout, labList);
});

test('a scenario is selected by name, by default, and as all in file order', async () => {
  const keyboard = await selectScenario('mouse_lab', 'keyboard', 'none');
  assert.equal(await selectScenario('mouse_lab', '', 'none'), keyboard);
  assert.deepEqual((await selectScenario('mouse_lab', 'all', 'none')).tmux, ['none']);
  assert.ok((await selectScenario('capability_probe', '', 'full')).tmux.includes('full'));
});

test('passthrough needs no lab file, and every other scenario does', async () => {
  assert.ok((await selectScenario('custom_example', 'passthrough', 'stock')).tmux.includes('stock'));
  const refused = runCli('check', 'custom_example', '', 'none');
  assert.equal(refused.status, 2);
  assert.equal(refused.stdout, '');
  assert.match(refused.stderr, /\u274c .*'custom_example' has no lab file for Orca\.\n {2}\u26a0\ufe0f .*rig\/orca\/labs\/custom_example\.mjs/);
});

test('a scenario that is unknown or does not apply is refused before any work', () => {
  const unknown = runCli('check', 'mouse_lab', 'batch', 'none');
  assert.equal(unknown.status, 2);
  assert.match(unknown.stderr, /Expected one of: all, keyboard, passthrough\./);
  for (const scenario of ['', 'keyboard', 'all']) {
    const misplaced = runCli('check', 'mouse_lab', scenario, 'full');
    assert.equal(misplaced.status, 2, scenario);
    assert.match(misplaced.stderr, /does not apply with tmux 'full'/);
  }
  assert.equal(runCli('check', 'capability_probe', 'batch', 'full').status, 0);
});

test('help wins over other arguments, and missing arguments fail without work', () => {
  const help = runCli('run', '--help');
  assert.equal(help.status, 0);
  assert.match(help.stdout, /^Usage:/);
  assert.equal(help.stderr, '');
  for (const cliArgs of [[], ['run'], ['check', 'mouse_lab', '', 'tiny']]) {
    const refused = runCli(...cliArgs);
    assert.equal(refused.status, 2);
    assert.equal(refused.stdout, '');
    assert.match(refused.stderr, /just orca --help/);
  }
});
```

`cargo test` runs them too:

Create `rig/checks/tests/orca_runner_cli/node_suite.rs`:

```rust
//! The Orca runner's own Node tests, run as part of the cargo suite.

use crate::repository_root;
use std::process::Command;

#[test]
fn node_unit_test_suite_passes() {
    let output = Command::new("node")
        .args(["--test", "rig/orca/test/*.test.mjs"])
        .current_dir(repository_root())
        .output()
        .expect("node must execute the Orca runner's tests");
    assert!(
        output.status.success(),
        "Orca runner tests failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
```

In `rig/checks/tests/orca_runner_cli/main.rs`, replace:

```rust
mod mock_runs;
```

with:

```rust
mod mock_runs;
#[cfg(unix)]
mod node_suite;
```

In `rig/checks/tests/orca_runner_cli/fixture.rs`, replace:

```rust
/// Fills `bin_directory` with symlinks to only `env`, `bash` and `uname`, for a
/// `PATH` that hides `orca` and everything else.
pub fn create_hermetic_shell_bin(bin_directory: &Path) {
    fs::create_dir_all(bin_directory).expect("hermetic bin dir must be creatable");
```

with:

```rust
/// Returns where the host has `tool_name`.
pub fn find_host_tool(tool_name: &str) -> PathBuf {
```

In `rig/checks/tests/orca_runner_cli/fixture.rs`, replace:

```rust
    for tool_name in ["env", "bash", "uname"] {
        let source_path = search_dirs
            .iter()
            .map(|directory| directory.join(tool_name))
            .find(|candidate| candidate.is_file())
            .unwrap_or_else(|| panic!("required system tool {tool_name} not found"));
        symlink(source_path, bin_directory.join(tool_name)).expect("symlink must succeed");
```

with:

```rust
    search_dirs
        .iter()
        .map(|directory| directory.join(tool_name))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| panic!("required host tool {tool_name} not found"))
}

/// Fills `bin_directory` with symlinks to only the named `tools`, for a `PATH`
/// that hides `orca` and everything else.
pub fn create_hermetic_bin(bin_directory: &Path, tools: &[&str]) {
    fs::create_dir_all(bin_directory).expect("hermetic bin dir must be creatable");
    for tool_name in tools {
        symlink(find_host_tool(tool_name), bin_directory.join(tool_name))
            .expect("symlink must succeed");
```

In `rig/checks/tests/orca_runner_cli/arguments.rs`, replace:

```rust
use crate::fixture::{TempTestDir, create_hermetic_shell_bin, run_orca_script};
```

with:

```rust
use crate::fixture::{TempTestDir, create_hermetic_bin, run_orca_script};
```

In `rig/checks/tests/orca_runner_cli/arguments.rs`, replace:

```rust
    let hermetic_bin = outside_dir.path.join("hermetic-bin");
    create_hermetic_shell_bin(&hermetic_bin);
```

with:

```rust
    let hermetic_bin = outside_dir.path.join("hermetic-bin");
    create_hermetic_bin(&hermetic_bin, &["env", "bash", "uname"]);
```

In `rig/checks/tests/orca_runner_cli/arguments.rs`, delete:

```rust
            "--query-modes",
```

In `rig/checks/tests/orca_runner_cli/arguments.rs`, replace:

```rust
    assert_eq!(fs::read_dir(&working_dir).expect("readable").count(), 0);
```

with:

```rust
    assert_eq!(fs::read_dir(&working_dir).expect("readable").count(), 0);
}

#[test]
fn help_lists_every_scenario_of_every_lab_file() {
    let temp_dir = TempTestDir::create("help-labs");
    let output = run_orca_script(&["--help"], &temp_dir.path, &[("NO_COLOR", "1")]);
    assert!(output.status.success() && output.stderr.is_empty());
    let stdout_text = String::from_utf8(output.stdout).expect("help must be UTF-8");
    for expected_line_start in [
        "  capability_probe: ",
        "    batch ",
        "  mouse_lab: ",
        "    keyboard ",
        "  just orca mouse_lab",
    ] {
        assert!(
            stdout_text
                .lines()
                .any(|line| line.starts_with(expected_line_start)),
            "missing '{expected_line_start}' in:\n{stdout_text}"
        );
    }
```

In `rig/checks/tests/orca_runner_cli/arguments.rs`, replace:

```rust
        &["--tmux", "full", "mouse_lab"],
```

with:

```rust
        &["--tmux", "full", "mouse_lab"],
        &["capability_probe", "unknown_scenario"],
        &["custom_example"],
```

In `rig/checks/tests/orca_runner_cli/arguments.rs`, replace:

```rust
    let hermetic_bin = temp_dir.path.join("hermetic-bin");
    create_hermetic_shell_bin(&hermetic_bin);
```

with:

```rust
    let hermetic_bin = temp_dir.path.join("hermetic-bin");
    create_hermetic_bin(&hermetic_bin, &["env", "bash", "uname", "node"]);
```

In `rig/checks/tests/orca_runner_cli/mock_runs.rs`, replace:

```rust
    MockOrcaFixture, assert_jsonl_stdout_records, assert_orca_call_sequence, assert_run_succeeded,
```

with:

```rust
    MockOrcaFixture, assert_jsonl_stdout_records, assert_orca_call_sequence, assert_run_succeeded,
    find_host_tool,
```

In `rig/checks/tests/orca_runner_cli/mock_runs.rs`, replace:

```rust
fn mouse_lab_builds_with_feature_and_delegates_keyboard_driver() {
```

with:

```rust
fn mouse_lab_builds_from_its_lab_file_and_runs_its_default_scenario() {
```

In `rig/checks/tests/orca_runner_cli/mock_runs.rs`, replace:

```rust
set -euo pipefail
```

with:

```rust
set -euo pipefail
if [ "${2-}" != "run" ]; then exec "$MOCK_REAL_NODE" "$@"; fi
```

In `rig/checks/tests/orca_runner_cli/mock_runs.rs`, replace:

```rust
    let output = fixture.run(&["mouse_lab", "--", "--query-modes"], &[]);
    assert_run_succeeded(&output);
    let calls = fixture.read_calls();
    assert!(calls.contains("mouse_lab.mjs"), "{calls}");
    assert!(calls.contains("--query-modes") && !calls.contains("--batch"));
```

with:

```rust
    let real_node = find_host_tool("node");
    let output = fixture.run(
        &["mouse_lab", "--", "--query-modes"],
        &[("MOCK_REAL_NODE", real_node.to_str().expect("UTF-8"))],
    );
    assert_run_succeeded(&output);
    let calls = fixture.read_calls();
    assert!(
        calls.contains("run_lab.mjs\trun\tmouse_lab\t\tnone\t20000\t"),
        "{calls}"
    );
    assert!(calls.contains("debug/examples/mouse_lab\t--query-modes\n"));
```

In `rig/checks/tests/orca_runner_tmux.rs`, replace:

```rust
        for tool_name in ["env", "bash", "uname"] {
```

with:

```rust
        for tool_name in ["env", "bash", "uname", "node"] {
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p rig-checks --test orca_runner_cli`

Expected: FAIL, 4 of 12 tests: `help_lists_every_scenario_of_every_lab_file`, `invalid_invocations_fail_with_recovery_hint_on_stderr_and_empty_stdout`, `mouse_lab_builds_from_its_lab_file_and_runs_its_default_scenario` and `node_unit_test_suite_passes`, whose output says `Cannot find module`.

- [ ] **Step 3: Write the session**

Create `rig/orca/labs/support/terminal_session.mjs`:

```js
/** One program in an unfocused Orca terminal, alone or in a private tmux server. */

import assert from 'node:assert/strict';
import { execFile, execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

import {
  buildReadySentinelPath,
  readCompleteJsonLines,
  waitForLogRecords,
} from '../../../xterm/src/ready_waiter.mjs';

const execute = promisify(execFile);
const REPOSITORY_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)), '..', '..', '..', '..',
);
const MAXIMUM_REPLY_BYTES = 4 * 1024 * 1024;

const quote = (value) => `'${String(value).replaceAll("'", "'\\''")}'`;

/** Talks to one Orca command line, which is asked for JSON every time. */
export function createOrcaDriver({ orcaBinary, title, timeoutMs }) {
  const call = async (callArgs, callTimeoutMs = timeoutMs) => {
    const { stdout } = await execute(orcaBinary, ['terminal', ...callArgs, '--json'],
      { maxBuffer: MAXIMUM_REPLY_BYTES, timeout: callTimeoutMs });
    const reply = JSON.parse(stdout);
    assert.notEqual(reply.ok, false, `orca terminal ${callArgs[0]} failed`);
    return reply.result;
  };
  return {
    async create(command) {
      const { terminal } = await call(
        ['create', '--worktree', `path:${REPOSITORY_ROOT}`, '--title', title, '--command', command]);
      assert.ok(terminal?.handle, 'orca terminal create returned no handle');
      return terminal.handle;
    },
    async readRows(handle) {
      const { terminal } = await call(['read', '--terminal', handle, '--screen']);
      assert.equal(terminal?.source, 'screen', 'Orca returned no rendered screen');
      return terminal.tail;
    },
    send: (handle, text) => call(['send', '--terminal', handle, '--text', text]),
    async waitExit(handle) {
      // Orca gets more time to answer than the wait it is asked for.
      const { wait } = await call(
        ['wait', '--terminal', handle, '--for', 'exit', '--timeout-ms', String(timeoutMs)], timeoutMs * 2);
      assert.equal(wait?.satisfied, true, `the terminal did not exit within ${timeoutMs}ms`);
    },
    close: (handle) => call(['close', '--terminal', handle, '--tab']),
  };
}

/** Waits for a value from the log, and fails at once when the program has ended. */
async function waitForRecords({ logPath, exitPath, timeoutMs }, selectValue, description) {
  const found = await waitForLogRecords(logPath, (records) => {
    const value = selectValue(records) ?? null;
    if (value !== null) return { value };
    // Read again: the program may have written its last records just before it ended.
    return fs.existsSync(exitPath) ? { value: selectValue(readCompleteJsonLines(logPath)) ?? null } : null;
  }, { timeoutMs, description });
  assert.notEqual(found.value, null, `the program exited before ${description}`);
  return found.value;
}

function buildProgramCommand({ binaryPath, programArgs }, { logPath, exitPath }) {
  const program = [binaryPath, '--log', logPath, ...programArgs].map(quote).join(' ');
  return `${program}; printf '%s\\n' "$?" > ${quote(exitPath)}`;
}

function wrapInTmux(programCommand, { tmuxBinary, tmuxMode }, socketName) {
  const configPath = path.join(REPOSITORY_ROOT, 'rig', 'tmux', `${tmuxMode}.conf`);
  return ['TMUX=', quote(tmuxBinary), '-L', quote(socketName), '-f', quote(configPath),
    'new-session', quote(programCommand)].join(' ');
}

function killTmuxServer(tmuxBinary, socketName) {
  spawnSync(tmuxBinary, ['-L', socketName, 'kill-server'], { stdio: 'ignore' });
  for (const root of new Set(['/tmp', process.env.TMUX_TMPDIR, process.env.TMPDIR].filter(Boolean))) {
    fs.rmSync(path.join(root, `tmux-${process.getuid()}`, socketName), { force: true });
  }
}

function createSessionHandle(runtime, driver, terminalHandle, paths, socketName) {
  const waitOptions = { ...paths, timeoutMs: runtime.timeoutMs };
  return {
    ...paths,
    /** Returns every whole record the program logged so far. */
    readRecords: () => readCompleteJsonLines(paths.logPath),
    /** Waits until `selectValue(records)` returns something other than nothing, and returns it. */
    waitForRecords: (selectValue, description) => waitForRecords(waitOptions, selectValue, description),
    /** Waits until the program wrote its ready record and its sentinel file. */
    waitForReady: () => waitForRecords(waitOptions, (records) => (
      fs.existsSync(buildReadySentinelPath(paths.logPath)) && records.some((record) => record.kind === 'ready')
        ? records : null), 'readiness'),
    send: (text) => driver.send(terminalHandle, text),
    /** Returns each visible row: tmux's copy of the pane, or what Orca renders. */
    async getScreenRows() {
      if (socketName === null) return driver.readRows(terminalHandle);
      const screenText = execFileSync(runtime.tmuxBinary,
        ['-L', socketName, 'capture-pane', '-p', '-t', ':'], { encoding: 'utf8' });
      return screenText.replace(/\n$/, '').split('\n');
    },
    /** Waits for the end of the terminal and returns the program's exit status. */
    async waitForExit() {
      await driver.waitExit(terminalHandle);
      assert.ok(fs.existsSync(paths.exitPath), 'the program exited without recording an exit status');
      return Number.parseInt(fs.readFileSync(paths.exitPath, 'utf8'), 10);
    },
  };
}

/** Fails `work` when the runner is told to stop, so its terminal is still closed. */
async function failOnSignal(work) {
  let stop = () => {};
  const stopped = new Promise((_, reject) => {
    stop = (signalName) => reject(new Error(`stopped by ${signalName}`));
  });
  const signalNames = ['SIGINT', 'SIGTERM'];
  signalNames.forEach((signalName) => process.on(signalName, stop));
  try {
    return await Promise.race([work, stopped]);
  } finally {
    signalNames.forEach((signalName) => process.off(signalName, stop));
  }
}

/**
 * Runs `runtime.binaryPath` with a managed log and `programArgs` in a new Orca
 * terminal and passes the session to `runWithSession`. The terminal and tmux are
 * always closed. The log stays on disk only after a failure, which names it.
 */
export async function withOrcaSession(runtime, programArgs, runWithSession) {
  const driver = runtime.driver ?? createOrcaDriver({ ...runtime, title: `probe:${runtime.program}` });
  const directory = fs.mkdtempSync(path.join(tmpdir(), 'tuikit-orca.'));
  const paths = { logPath: path.join(directory, 'probe.jsonl'), exitPath: path.join(directory, 'exit_code') };
  const socketName = runtime.tmuxMode === null ? null : `tuikit-orca-${process.pid}-${Date.now().toString(36)}`;
  const programCommand = buildProgramCommand({ binaryPath: runtime.binaryPath, programArgs }, paths);
  const command = socketName === null ? programCommand : wrapInTmux(programCommand, runtime, socketName);
  let terminalHandle = null;
  try {
    terminalHandle = await driver.create(`${command}; exit`);
    const session = createSessionHandle(runtime, driver, terminalHandle, paths, socketName);
    const result = await failOnSignal(runWithSession(session));
    fs.rmSync(directory, { recursive: true, force: true });
    return result;
  } catch (error) {
    error.recoveryHint ??= `Inspect the preserved log in '${directory}', and Orca with 'orca status --json'.`;
    throw error;
  } finally {
    if (socketName !== null) killTmuxServer(runtime.tmuxBinary, socketName);
    if (terminalHandle !== null) await driver.close(terminalHandle).catch(() => {});
  }
}

/** Runs a program to its own end and returns its records, which must include `ready`. */
export function runToExit(runtime, programArgs) {
  return withOrcaSession(runtime, programArgs, async (session) => {
    assert.equal(await session.waitForExit(), 0, 'exit status of the program');
    assert.ok(fs.existsSync(buildReadySentinelPath(session.logPath)), 'the program never wrote its ready sentinel');
    const records = session.readRecords();
    assert.ok(records.some((record) => record.kind === 'ready'), 'the log has no ready record');
    return records;
  });
}
```

- [ ] **Step 4: Write the labs and the program that runs them**

Move `rig/orca/mouse_lab.mjs` to `rig/orca/labs/mouse_lab/keyboard.mjs`.

Replace all of `rig/orca/labs/mouse_lab/keyboard.mjs` with:

```js
/** Lifecycle and keyboard Copy of the mouse laboratory, checked over its own records. */

import assert from 'node:assert/strict';

import {
  QUERY_MODES,
  SETUP_SEQUENCE,
  TEARDOWN_SEQUENCE,
} from '../../../xterm/src/labs/mouse_lab/sequences.mjs';
import { withOrcaSession } from '../support/terminal_session.mjs';

const keyboardSelection = ['\t', '\t', 's', 'g', 'j', 'j', 'j', '\x1b[H',
  'v', 'l', 'v', 'V', 'j', 'V', 'g', 'j', 'j', 'j', '\x1b[H', 'W', 'y'].join('');

/** Validates X1 lifecycle and X13 keyboard Copy without inferring pointer behavior. */
export function assertLabRecords(records, shouldQueryModes = false) {
  for (const [label, text] of [['setup', SETUP_SEQUENCE], ['teardown', TEARDOWN_SEQUENCE],
    ['leave_screen', '\x1b[?1049l\x1b[?25h']]) {
    const record = records.find(record => record.kind === 'sequence' && record.label === label);
    assert.deepEqual(record?.bytes, [...Buffer.from(text)], `X1 ${label}`);
  }
  const readyIndex = records.findIndex(record => record.kind === 'ready');
  assert.ok(readyIndex >= 0, 'X1 ready record');
  assert.ok(records.findIndex(record => record.label === 'setup') < readyIndex, 'X1 setup before ready');
  assert.ok(records.findIndex(record => record.label === 'teardown') > readyIndex, 'X1 teardown after ready');
  assert.equal(records.filter(record => record.event?.kind === 'Mouse').length, 0, 'X13 mouse input');
  const copies = records.filter(record => record.outcome?.kind === 'Copy');
  assert.deepEqual(copies.map(record => record.outcome),
    [{ kind: 'Copy', target: 'left', text: 'file.rs:12' }], 'X13 exact keyboard Copy');
  if (shouldQueryModes) assertModeReplies(records);
}

function assertModeReplies(records) {
  for (const phase of ['setup', 'teardown']) {
    const replies = records.filter(record => record.kind === 'mode_reply' && record.phase === phase);
    assert.deepEqual(replies.map(record => record.mode).sort((left, right) => left - right),
      [...QUERY_MODES], `X1 ${phase} queried modes`);
    for (const reply of replies) {
      const { mode } = reply;
      assert.equal(reply?.is_absent, false, `X1 ${phase} mode ${mode} reply`);
      const allowedStates = phase === 'setup' && [1002, 1006].includes(mode) ? [1] : [2, 4];
      assert.ok(allowedStates.includes(reply.state), `X1 ${phase} mode ${mode} state ${reply.state}`);
    }
  }
}

/** Drives one unfocused session with keys and checks X1 and X13 over its records. */
export function runKeyboardScenario(runtime) {
  return withOrcaSession(runtime, runtime.programArgs, async (session) => {
    await session.waitForReady();
    await session.getScreenRows();
    await session.send(keyboardSelection);
    await session.waitForRecords(
      (records) => records.find((record) => record.outcome?.kind === 'Copy'), 'Copy');
    await session.send('q');
    assert.equal(await session.waitForExit(), 0, 'exit status of the lab');
    const records = session.readRecords();
    assertLabRecords(records, runtime.programArgs.includes('--query-modes'));
    return records;
  });
}
```

Create `rig/orca/labs/mouse_lab.mjs`:

```js
/** The mouse laboratory in live Orca, driven by keys only. */

import { runKeyboardScenario } from './mouse_lab/keyboard.mjs';

export default Object.freeze({
  summary: 'Setup, cleanup and keyboard Copy',
  defaultScenario: 'keyboard',
  scenarios: {
    keyboard: {
      summary: "X1 and X13 with keys. '-- --query-modes' also checks each mode reply",
      isInAll: true,
      tmux: ['none'],
      run: runKeyboardScenario,
    },
  },
});
```

Create `rig/orca/labs/capability_probe.mjs`:

```js
/** The capability probe in live Orca: what the terminal answers. */

import { runToExit } from './support/terminal_session.mjs';

// The probe's own option, which it takes once.
const BATCH_OPTION = '--batch';

async function runBatch(runtime) {
  const otherArgs = runtime.programArgs.filter((argument) => argument !== BATCH_OPTION);
  const records = await runToExit(runtime, [BATCH_OPTION, ...otherArgs]);
  return records.filter((record) => ['section', 'summary'].includes(record.kind));
}

export default Object.freeze({
  summary: 'What the terminal answers',
  defaultScenario: 'batch',
  scenarios: {
    batch: {
      summary: 'Every section that needs no input, and the summary',
      isInAll: true,
      tmux: ['none', 'stock', 'full'],
      run: runBatch,
    },
  },
});
```

Create `rig/orca/run_lab.mjs`:

```js
/** Finds the Orca scenarios of a program in `labs/<program>.mjs` and runs one. */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { runToExit } from './labs/support/terminal_session.mjs';

const MODULE_FILE_PATH = fileURLToPath(import.meta.url);
const LABS_DIRECTORY = path.join(path.dirname(MODULE_FILE_PATH), 'labs');

const HELP_TEXT = `Usage:
  node rig/orca/run_lab.mjs list
  node rig/orca/run_lab.mjs check <program> <scenario> <tmux>
  node rig/orca/run_lab.mjs run <program> <scenario> <tmux> <timeout-ms> <orca-cli> <tmux-cli> <binary> [program_args...]

Purpose:
  The part of 'just orca' (rig/orca/run.sh) that reads the lab files and talks
  to Orca. run.sh finds the tools, builds the program and fills in the arguments.

Commands:
  list                   Print every program with a lab file and its scenarios
  check                  Exit 0 when the scenario exists and applies, 2 when not
  run                    Run it in an unfocused Orca terminal

Arguments:
  <scenario>             A scenario of the lab, 'all', or 'passthrough' for any program.
                         An empty string selects the lab's default
  <tmux>                 none, stock or full
  <timeout-ms>           Longest wait for one condition, in milliseconds
  <tmux-cli>             tmux executable, or an empty string with <tmux> none

Options:
  -h, --help             Show this help text on stdout and exit 0

Streams:
  stdout                 JSON lines: the records of a scenario, or its result
  stderr                 Errors and recovery hints
`;

class LabUsageError extends Error {
  constructor(message, recoveryHint) {
    super(message);
    this.recoveryHint = recoveryHint;
  }
}

function listProgramNames(directory) {
  return fs.readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.mjs'))
    .map((entry) => path.basename(entry.name, '.mjs'))
    .sort();
}

async function readLab(program, directory) {
  if (!listProgramNames(directory).includes(program)) {
    throw new LabUsageError(
      `'${program}' has no lab file for Orca.`,
      `Add 'rig/orca/labs/${program}.mjs', or drive the program yourself with '--interactive'.`,
    );
  }
  return (await import(pathToFileURL(path.join(directory, `${program}.mjs`)).href)).default;
}

const passthrough = Object.freeze({
  tmux: ['none', 'stock', 'full'],
  run: (runtime) => runToExit(runtime, runtime.programArgs),
});

function createAllScenario(lab, tmuxName) {
  const applicable = Object.entries(lab.scenarios)
    .filter(([, scenario]) => scenario.isInAll && scenario.tmux.includes(tmuxName));
  return {
    tmux: applicable.length > 0 ? [tmuxName] : [],
    async run(runtime) {
      const results = { scenario: 'all' };
      for (const [scenarioName, scenario] of applicable) results[scenarioName] = await scenario.run(runtime);
      return results;
    },
  };
}

/**
 * Returns the scenario `run.sh` asked for, or throws an error with a
 * `recoveryHint` when the program has none of that name, or none for `tmuxName`.
 */
export async function selectScenario(program, scenarioName, tmuxName, directory = LABS_DIRECTORY) {
  if (scenarioName === 'passthrough') return passthrough;
  const lab = await readLab(program, directory);
  const selectedName = scenarioName === '' ? lab.defaultScenario : scenarioName;
  const scenario = selectedName === 'all' ? createAllScenario(lab, tmuxName)
    : Object.hasOwn(lab.scenarios, selectedName) ? lab.scenarios[selectedName] : null;
  if (scenario === null) {
    throw new LabUsageError(
      `'${program}' has no Orca scenario '${selectedName}'.`,
      `Expected one of: all, ${Object.keys(lab.scenarios).join(', ')}, passthrough.`,
    );
  }
  if (!scenario.tmux.includes(tmuxName)) {
    throw new LabUsageError(
      `Scenario '${selectedName}' of '${program}' does not apply with tmux '${tmuxName}'.`,
      "Use another '--tmux' value, or '--interactive' to drive the program yourself.",
    );
  }
  return scenario;
}

/** Formats every lab and its scenarios for the help text of `run.sh`. */
export async function formatLabList(directory = LABS_DIRECTORY) {
  const lines = [];
  for (const program of listProgramNames(directory)) {
    const lab = await readLab(program, directory);
    lines.push(`  ${program}: ${lab.summary} (default: '${lab.defaultScenario}')`);
    for (const [scenarioName, scenario] of Object.entries(lab.scenarios)) {
      const limits = scenario.tmux.length < 3 ? ` (only tmux ${scenario.tmux.join(', ')})` : '';
      lines.push(`    ${scenarioName.padEnd(21)}${scenario.summary}${limits}`);
    }
  }
  return `${lines.join('\n')}\n`;
}

async function runCommand([command, program, scenarioName, tmuxName, ...rest]) {
  if (command === 'list') return process.stdout.write(await formatLabList());
  if (!['check', 'run'].includes(command) || !['none', 'stock', 'full'].includes(tmuxName)) {
    throw new LabUsageError('Missing or invalid arguments.', "Run 'just orca --help' for the public command.");
  }
  const scenario = await selectScenario(program, scenarioName, tmuxName);
  if (command === 'check') return true;
  const [timeoutText, orcaBinary, tmuxBinary, binaryPath, ...programArgs] = rest;
  const result = await scenario.run({
    program, orcaBinary, tmuxBinary, binaryPath, programArgs,
    tmuxMode: tmuxName === 'none' ? null : tmuxName, timeoutMs: Number(timeoutText),
  });
  const records = Array.isArray(result) ? result : [result];
  return process.stdout.write(records.map((record) => `${JSON.stringify(record)}\n`).join(''));
}

async function main(argv) {
  if (argv.includes('-h') || argv.includes('--help')) {
    process.stdout.write(HELP_TEXT);
    return 0;
  }
  try {
    await runCommand(argv);
    return 0;
  } catch (error) {
    process.stderr.write(`\u274c run_lab.mjs: ${error.message}\n  \u26a0\ufe0f ${error.recoveryHint ?? 'Read the output above.'}\n`);
    return error instanceof LabUsageError ? 2 : 1;
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === MODULE_FILE_PATH) {
  process.exitCode = await main(process.argv.slice(2));
}
```

- [ ] **Step 5: Leave the rest to `run.sh`**

Replace all of `rig/orca/run.sh` with:

```sh
#!/usr/bin/env bash
#
# Layer 5 runner: builds a workspace example binary and runs one scenario of its
# lab file (rig/orca/labs/<program>.mjs) inside an unfocused live Orca terminal,
# alone or inside a private tmux server. JSON lines go to stdout, progress and
# diagnostics to stderr. This script parses the command line, finds the tools
# and builds; run_lab.mjs reads the lab file and talks to Orca.

set -euo pipefail

script_path="${BASH_SOURCE[0]}"
[[ "$script_path" == */* ]] || script_path="./$script_path"
script_directory="$(cd "${script_path%/*}" && pwd)"
repository_root="$(cd "$script_directory/../.." && pwd)"

COLOR_RESET=""; COLOR_BOLD=""; COLOR_HEADING=""; COLOR_ACCENT=""
COLOR_MUTED=""; COLOR_SUCCESS=""; COLOR_WARN=""; COLOR_ERROR=""

setup_theme() {
  local file_descriptor="$1"
  if [ -n "${NO_COLOR:-}" ] || [ "${TERM:-}" = "dumb" ] || [ ! -t "$file_descriptor" ]; then
    COLOR_RESET=""; COLOR_BOLD=""; COLOR_HEADING=""; COLOR_ACCENT=""
    COLOR_MUTED=""; COLOR_SUCCESS=""; COLOR_WARN=""; COLOR_ERROR=""
  else
    COLOR_RESET=$'\033[0m'; COLOR_BOLD=$'\033[1m'; COLOR_HEADING=$'\033[1;36m'
    COLOR_ACCENT=$'\033[36m'; COLOR_MUTED=$'\033[2m'; COLOR_SUCCESS=$'\033[32m'
    COLOR_WARN=$'\033[33m'; COLOR_ERROR=$'\033[31m'
  fi
}

# Prints every lab with its scenarios, or only the names when Node is missing.
print_labs() {
  local lab_path lab_name
  if command -v node >/dev/null 2>&1; then node "$script_directory/run_lab.mjs" list; return; fi
  for lab_path in "$script_directory"/labs/*.mjs; do
    lab_name="${lab_path##*/}"; printf '  %s\n' "${lab_name%.mjs}"
  done
}

print_examples() {
  local lab_path lab_name
  for lab_path in "$script_directory"/labs/*.mjs; do
    lab_name="${lab_path##*/}"; lab_name="${lab_name%.mjs}"
    printf '  just orca %s\n' "$lab_name"
    printf '  just orca --tmux full %s --interactive\n' "$lab_name"
    printf '  ./rig/orca/run.sh %s --timeout-ms 30000\n' "$lab_name"
  done
}

print_usage_block() {
  printf '%s\n' \
    "${COLOR_HEADING}Usage:${COLOR_RESET}" \
    "  ${COLOR_BOLD}just orca${COLOR_RESET} [--tmux <stock|full>] <program> [scenario | --interactive] [--timeout-ms <ms>] [program_args...]" \
    "  ${COLOR_BOLD}./rig/orca/run.sh${COLOR_RESET} [--tmux <stock|full>] <program> [scenario | --interactive] [--timeout-ms <ms>] [program_args...]" \
    "" \
    "${COLOR_HEADING}Purpose:${COLOR_RESET}" \
    "  Build a workspace example binary and run one scenario of its lab file inside" \
    "  an unfocused live Orca terminal (Layer 5)." \
    "" \
    "${COLOR_HEADING}Arguments:${COLOR_RESET}" \
    "  ${COLOR_ACCENT}<program>${COLOR_RESET}              Cargo example binary name: a lab listed below, or any with --interactive" \
    "  ${COLOR_ACCENT}[scenario]${COLOR_RESET}             Scenario of the lab, directly after <program> (default: the lab's own)" \
    "" \
    "${COLOR_HEADING}Options:${COLOR_RESET}" \
    "  ${COLOR_ACCENT}-h, --help${COLOR_RESET}             Show this help text on stdout and exit 0" \
    "  ${COLOR_ACCENT}--tmux <stock|full>${COLOR_RESET}    Run <program> inside a private tmux server using rig/tmux/<mode>.conf" \
    "  ${COLOR_ACCENT}--batch${COLOR_RESET}                Same as the scenario 'batch'" \
    "  ${COLOR_ACCENT}--interactive${COLOR_RESET}          Run any <program> to its own end, with input left to an external controller" \
    "  ${COLOR_ACCENT}--timeout-ms <ms>${COLOR_RESET}      Longest wait in milliseconds for one condition (default: 20000)" \
    "  ${COLOR_ACCENT}--${COLOR_RESET}                     Forward all remaining arguments verbatim to <program>" \
    "  ${COLOR_MUTED}(Note: --log <path> is managed automatically by run.sh and must not be passed manually.)${COLOR_RESET}" \
    "" \
    "${COLOR_HEADING}Streams:${COLOR_RESET}" \
    "  stdout                 JSON lines: the records of the scenario, or its result" \
    "  stderr                 Build/launch progress, warnings, errors, and final status summary" \
    "" \
    "${COLOR_HEADING}Labs:${COLOR_RESET}"
  print_labs
  printf '\n%s\n' "${COLOR_HEADING}Examples:${COLOR_RESET}"
  print_examples
}

for scanned_argument in "$@"; do
  case "$scanned_argument" in
    --) break ;;
    -h|--help) setup_theme 1; print_usage_block; exit 0 ;;
  esac
done

setup_theme 2

log_info() { printf '%s==>%s %s\n' "$COLOR_ACCENT" "$COLOR_RESET" "$1" >&2; }
log_success() { printf '%s✅ %s%s\n' "$COLOR_SUCCESS" "$1" "$COLOR_RESET" >&2; }

fail_error() {
  printf '%s❌ run.sh: %s%s\n' "$COLOR_ERROR" "$1" "$COLOR_RESET" >&2
  printf '  %s⚠️ %s%s\n' "$COLOR_WARN" "$2" "$COLOR_RESET" >&2
  exit "${3:-1}"
}

fail_usage() { print_usage_block >&2; printf '\n' >&2; fail_error "$1" "$2" 2; }

program_name=""
tmux_mode=""
scenario_name=""
is_interactive=0
timeout_milliseconds="20000"
forwarded_arguments=()

set_timeout_milliseconds() {
  [[ "$1" =~ ^[1-9][0-9]*$ ]] || fail_usage \
    "Option '--timeout-ms' requires a positive integer value in milliseconds, got '$1'." \
    "Pass a positive integer, for example: just orca <program> --timeout-ms 20000"
  timeout_milliseconds="$1"
}

set_tmux_mode() {
  [ -z "$tmux_mode" ] || fail_usage "Duplicate '--tmux' option." \
    "Pass '--tmux' at most once with either 'stock' or 'full'."
  case "$1" in
    stock|full) tmux_mode="$1" ;;
    *) fail_usage "Option '--tmux' requires 'stock' or 'full', got '$1'." \
      "Pass '--tmux stock' or '--tmux full', for example: just orca --tmux full <program>" ;;
  esac
}

set_scenario_name() {
  [ -z "$scenario_name" ] || [ "$scenario_name" = "$1" ] || fail_usage \
    "Cannot combine the scenarios '$scenario_name' and '$1'." \
    "Name one scenario, for example: just orca <program> $1"
  scenario_name="$1"
}

set_program_name() {
  [[ "$1" =~ ^[A-Za-z0-9_-]+$ ]] || fail_usage "Invalid <program> name '$1'." \
    "Pass a valid Cargo example binary name: letters, digits, dashes and underscores."
  program_name="$1"
}

consume_passthrough_arguments() {
  [ -n "$program_name" ] || fail_usage "Missing <program> before '--'." \
    "Put the example name before '--', for example: just orca <program> -- --help"
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --log|--log=*) fail_usage \
        "Do not pass '--log' manually; run.sh manages the JSONL log path automatically." \
        "Omit '--log' and read the captured JSONL records from stdout instead." ;;
    esac
    forwarded_arguments+=("$1"); shift
  done
}

parse_cli_arguments() {
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --interactive) is_interactive=1; shift ;;
      --batch) set_scenario_name batch; shift ;;
      --timeout-ms)
        [ "$#" -ge 2 ] || fail_usage "Option '--timeout-ms' requires a positive integer value." \
          "Pass a positive integer, for example: just orca <program> --timeout-ms 20000"
        set_timeout_milliseconds "$2"; shift 2 ;;
      --timeout-ms=*) set_timeout_milliseconds "${1#--timeout-ms=}"; shift ;;
      --tmux)
        [ "$#" -ge 2 ] || fail_usage "Option '--tmux' requires 'stock' or 'full'." \
          "Pass '--tmux stock' or '--tmux full', for example: just orca --tmux full <program>"
        set_tmux_mode "$2"; shift 2 ;;
      --tmux=*) set_tmux_mode "${1#--tmux=}"; shift ;;
      --log|--log=*) fail_usage \
        "Do not pass '--log' manually; run.sh manages the JSONL log path automatically." \
        "Omit '--log' and read the captured JSONL records from stdout instead." ;;
      --) shift; consume_passthrough_arguments "$@"; break ;;
      -*)
        [ -n "$program_name" ] || fail_usage "Expected <program> or a runner option before '$1'." \
          "Put the example name first, for example: just orca <program>"
        forwarded_arguments+=("$1"); shift ;;
      *)
        if [ -n "$program_name" ]; then forwarded_arguments+=("$1"); shift; continue; fi
        set_program_name "$1"; shift
        # Only the word directly after <program> names a scenario.
        if [ "$#" -gt 0 ] && [[ "$1" != -* ]]; then set_scenario_name "$1"; shift; fi ;;
    esac
  done
}

parse_cli_arguments "$@"
[ -n "$program_name" ] || fail_usage "Missing required <program> argument." \
  "Pass a lab listed by './rig/orca/run.sh --help'."
if [ "$is_interactive" -eq 1 ]; then set_scenario_name passthrough; fi

command -v node >/dev/null 2>&1 || fail_error "Could not find 'node' in PATH." \
  "Install Node.js (>= 20) and ensure 'node' is in PATH, then retry."
node "$script_directory/run_lab.mjs" check "$program_name" "$scenario_name" "${tmux_mode:-none}" \
  || exit "$?"

resolve_orca_binary() {
  if [ -n "${ORCA_CLI_COMMAND:-}" ]; then command -v "$ORCA_CLI_COMMAND" 2>/dev/null; return $?; fi
  if [ -n "${ORCA_DEV_REPO_ROOT:-}" ] && command -v orca-dev >/dev/null 2>&1; then
    command -v orca-dev; return 0
  fi
  local system_name path_candidates saved_ifs="$IFS"
  system_name="$(uname -s)"
  path_candidates="$(type -ap orca 2>/dev/null || true)"
  IFS=$'\n'
  # Ignore /usr/bin/orca on Linux because that path belongs to the GNOME screen reader.
  for candidate_path in $path_candidates; do
    IFS="$saved_ifs"
    if [ -n "$candidate_path" ] \
      && ! { [ "$system_name" = "Linux" ] && [ "$candidate_path" = "/usr/bin/orca" ]; }; then
      printf '%s\n' "$candidate_path"; return 0
    fi
  done
  IFS="$saved_ifs"
  if [ "$system_name" = "Linux" ] && command -v orca-ide >/dev/null 2>&1; then
    command -v orca-ide; return 0
  fi
  if [ -n "${HOME:-}" ] && [ -x "${HOME}/.orca/cli/bin/orca" ]; then
    printf '%s\n' "${HOME}/.orca/cli/bin/orca"; return 0
  fi
  return 1
}

orca_binary=""
orca_binary="$(resolve_orca_binary)" || fail_error \
  "Could not find the 'orca' CLI in PATH or ~/.orca/cli/bin/orca." \
  "Ensure Orca is installed and add ~/.orca/cli/bin to PATH, then retry."

tmux_binary=""
if [ -n "$tmux_mode" ]; then
  tmux_binary="$(command -v tmux 2>/dev/null || true)"
  [ -n "$tmux_binary" ] || fail_error \
    "Could not find 'tmux' in PATH for '--tmux $tmux_mode'." \
    "Install tmux (>= 3.3) and ensure it is in PATH, then retry."
fi

command -v cargo >/dev/null 2>&1 || fail_error \
  "Could not find 'cargo' in PATH." \
  "Install the Rust toolchain via rustup and ensure ~/.cargo/bin is in PATH."

[ -f "$repository_root/Cargo.toml" ] || fail_error \
  "Workspace Cargo.toml not found at '$repository_root/Cargo.toml'." \
  "Run this script from an intact avandar-tui-kit checkout."

tmux_config_path=""
if [ -n "$tmux_mode" ]; then
  tmux_config_path="$repository_root/rig/tmux/${tmux_mode}.conf"
  [ -f "$tmux_config_path" ] || fail_error \
    "tmux configuration file not found at '$tmux_config_path'." \
    "Verify rig/tmux/${tmux_mode}.conf exists in '$repository_root'."
fi

log_info "Building workspace example '$program_name'..."
build_arguments=()
while IFS= read -r build_argument; do build_arguments+=("$build_argument"); done \
  < <(node "$repository_root/rig/xterm/src/describe_lab.mjs" "$program_name" --cargo-args)
[ "${#build_arguments[@]}" -gt 0 ] || fail_error "Could not read how to build '$program_name'." \
  "Correct the lab file named above, then retry."
cargo "${build_arguments[@]}" >&2 \
  || fail_error "Failed to build example '$program_name'." \
    "Check that '$program_name' is an example of the workspace and fix any compile errors above."

raw_target_directory="${CARGO_TARGET_DIR:-$repository_root/target}"
[ -d "$raw_target_directory" ] || fail_error \
  "Cargo target directory was not found at '$raw_target_directory'." \
  "Verify CARGO_TARGET_DIR and check that 'cargo build' succeeded."
target_directory="$(cd "$raw_target_directory" && pwd)"
binary_path="$target_directory/debug/examples/$program_name"
[ -x "$binary_path" ] || fail_error \
  "Compiled example binary was not found at '$binary_path'." \
  "Verify that '$program_name' is declared as an example in the Cargo workspace."

log_info "Running '$program_name' in an unfocused Orca terminal (tmux: ${tmux_mode:-none})..."
node "$script_directory/run_lab.mjs" run "$program_name" "$scenario_name" "${tmux_mode:-none}" \
  "$timeout_milliseconds" "$orca_binary" "$tmux_binary" "$binary_path" \
  ${forwarded_arguments[@]+"${forwarded_arguments[@]}"}
log_success "Completed '$program_name' in unfocused Orca terminal."
```

- [ ] **Step 6: Run them again**

Run: `cargo test -p rig-checks --test orca_runner_cli --test orca_runner_tmux`

Expected: PASS, 12 and 7 tests. The first includes the 12 Node tests.

- [ ] **Step 7: Commit**

```sh
git add rig/orca rig/checks
git commit -m "refactor(rig): find the labs of the Orca runner from files"
```

### Task 8: The iTerm2 driver finds its labs

**Files:**

- Create: `rig/iterm2/driver/lab_registry.py`, `rig/iterm2/driver/labs/__init__.py`, `rig/iterm2/driver/labs/capability_probe.py`, `rig/iterm2/driver/labs/mouse_lab.py`, `rig/iterm2/driver/labs/support/__init__.py`
- Change: `rig/iterm2/driver/cli_args.py`, `main.py`, `scenarios/__init__.py`, `scenarios/runtime_context.py`, `mouse_scenarios/__init__.py`, `rig/iterm2/run.sh`
- Test: `rig/iterm2/tests/test_lab_registry_unit.py`, `test_scenarios_unit.py`, `mouse_scenarios/test_session.py`, `rig/checks/tests/iterm2_runner_cli/arguments.rs`

- [ ] **Step 1: Write the failing tests**

Create `rig/iterm2/tests/test_lab_registry_unit.py`:

```python
"""Finding lab modules, and what the command line accepts from them."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from driver import lab_registry, main  # noqa: E402
from driver.cli_args import CliUsageError, build_help_text, create_cli_theme, parse_cli_args  # noqa: E402
from driver.labs.support import read_measured, read_tmux_rows  # noqa: E402
from driver.scenarios import run_named_scenario  # noqa: E402

PLAIN_THEME = create_cli_theme(False, {})


def _create_sample_module() -> types.ModuleType:
    """A lab with one scenario everywhere, one without tmux, and one left out of `all`."""
    module = types.ModuleType("driver.labs.sample_lab")
    module.DEFAULT_SCENARIO = "all"
    module.IN_ALL = ("second", "first")
    module.SCENARIOS = {
        "first": lambda context: {"scenario": "first", "program": context.program},
        "second": lambda context: {"scenario": "second", "program": context.program},
        "alone": lambda context: {"scenario": "alone"},
    }
    module.TMUX_MODES = {"second": (None, "full")}
    return module


class SampleLabTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_directory.cleanup)
        directory = Path(temporary_directory.name)
        for name in ("__init__.py", "sample_lab.py", "notes.txt"):
            (directory / name).touch()
        (directory / "support").mkdir()
        for patch in (
            mock.patch.object(lab_registry, "LABS_DIRECTORY", directory),
            mock.patch.dict(sys.modules, {"driver.labs.sample_lab": _create_sample_module()}),
        ):
            patch.start()
            self.addCleanup(patch.stop)

    def test_only_modules_directly_in_the_directory_are_labs(self) -> None:
        self.assertEqual(lab_registry.list_lab_names(), ["sample_lab"])
        self.assertIsNone(lab_registry.find_lab("support"))
        lab = lab_registry.find_lab("sample_lab")
        assert lab is not None
        self.assertEqual(lab.scenario_names, ("all", "first", "second", "alone"))

    def test_all_runs_its_own_list_in_order_and_only_where_every_part_runs(self) -> None:
        report = run_named_scenario("all", mock.Mock(program="sample_lab"))
        self.assertEqual(list(report), ["scenario", "second", "first"])
        self.assertEqual(report["second"], {"scenario": "second", "program": "sample_lab"})
        self.assertEqual(parse_cli_args(["sample_lab", "--tmux", "full"]).scenario, "all")
        with self.assertRaises(CliUsageError) as refused:
            parse_cli_args(["sample_lab", "--tmux", "stock"])
        self.assertIn("It runs with: none, full.", refused.exception.recovery_hint)
        self.assertEqual(parse_cli_args(["sample_lab", "first", "--tmux", "stock"]).scenario, "first")

    def test_a_refused_scenario_names_what_it_could_have_been(self) -> None:
        with self.assertRaises(CliUsageError) as refused:
            parse_cli_args(["sample_lab", "missing"])
        self.assertIn("Expected one of: all, first, second, alone, passthrough.", refused.exception.recovery_hint)

    def test_a_lab_without_an_iterm2_file_runs_only_as_passthrough(self) -> None:
        with self.assertRaises(CliUsageError) as refused:
            parse_cli_args(["capability_probe"])
        self.assertIn("has no lab file for iTerm2", refused.exception.message)
        self.assertIn("rig/iterm2/driver/labs/capability_probe.py", refused.exception.recovery_hint)
        self.assertEqual(parse_cli_args(["capability_probe", "passthrough"]).scenario, "passthrough")
        self.assertEqual(parse_cli_args(["custom_example"]).scenario, "passthrough")
        with self.assertRaises(CliUsageError):
            parse_cli_args(["custom_example", "batch"])


class RepositoryLabTests(unittest.TestCase):
    def test_every_lab_keeps_the_scenarios_it_had_and_help_lists_them(self) -> None:
        probe = lab_registry.find_lab("capability_probe")
        mouse = lab_registry.find_lab("mouse_lab")
        assert probe is not None and mouse is not None
        self.assertEqual(probe.scenario_names, ("all", "batch", "osc52", "interactive", "panic", "matrix"))
        self.assertEqual(mouse.scenario_names, ("mouse", *(f"x{number}" for number in range(1, 15))))
        help_text = build_help_text(PLAIN_THEME)
        for name in (*probe.scenario_names, *mouse.scenario_names, probe.name, mouse.name):
            self.assertRegex(help_text, rf"(?m)^ +{name}\b")

    def test_a_program_that_is_no_lab_builds_from_the_whole_workspace(self) -> None:
        description = mock.Mock(returncode=0, stdout=json.dumps({"package": None, "features": []}))
        with (
            mock.patch("driver.main.resolve_host_binary", return_value="node"),
            mock.patch("driver.main.subprocess.run", return_value=description),
        ):
            self.assertEqual(main._read_cargo_scope("custom_example", {}), ["--workspace"])

    def test_measured_answers_are_read_for_every_mode(self) -> None:
        for tmux_mode in lab_registry.EVERY_TMUX_MODE:
            with self.subTest(tmux_mode=tmux_mode):
                self.assertIn("background_color", read_measured(tmux_mode))

    def test_rows_come_from_tmux_and_are_absent_without_it(self) -> None:
        vm = mock.Mock()
        vm.exec_guest.return_value.stdout = "one\n\nthree\n"
        self.assertEqual(read_tmux_rows(vm, mock.Mock(guest_tmux_socket="/tmp/a b")), ["one", "", "three"])
        self.assertIn("-S '/tmp/a b' capture-pane -p", vm.exec_guest.call_args.args[0])
        self.assertIsNone(read_tmux_rows(vm, mock.Mock(guest_tmux_socket=None)))


if __name__ == "__main__":
    unittest.main()
```

In `rig/iterm2/tests/test_scenarios_unit.py`, replace:

```python
                "driver.main.run_iterm2_matrix",
```

with:

```python
                "driver.labs.capability_probe.run_iterm2_matrix",
```

In `rig/iterm2/tests/mouse_scenarios/test_session.py`, replace:

```python
            with mock.patch('driver.main.resolve_host_binary', return_value='cargo'), \
                 mock.patch('driver.main.subprocess.run', return_value=mock.Mock(returncode=0)) as run:
                self.assertEqual(main.resolve_or_build_program_binary(
                    'mouse_lab', {'CARGO_TARGET_DIR': directory}, main.create_cli_theme(False, {})), binary.resolve())
            cargo_args = run.call_args.args[0]
```

with:

```python
            description = '{"package": "ratatui-mouse", "features": ["vt100"], "defaultScenario": "mouse"}'
            with mock.patch('driver.main.resolve_host_binary', side_effect=lambda name, _environment: name), \
                 mock.patch('driver.main.subprocess.run', return_value=mock.Mock(returncode=0, stdout=description)) as run:
                self.assertEqual(main.resolve_or_build_program_binary(
                    'mouse_lab', {'CARGO_TARGET_DIR': directory}, main.create_cli_theme(False, {})), binary.resolve())
            describe_args, cargo_args = [call.args[0] for call in run.call_args_list]
            self.assertEqual((describe_args[0], describe_args[-1]), ('node', 'mouse_lab'))
            self.assertTrue(describe_args[1].endswith('rig/xterm/src/describe_lab.mjs'))
```

In `rig/checks/tests/iterm2_runner_cli/arguments.rs`, replace:

```rust
    create_hermetic_bin(&hermetic, &["env", "bash", "uname"]);
```

with:

```rust
    create_hermetic_bin(&hermetic, &["env", "bash", "uname", "python3"]);
```

In `rig/checks/tests/iterm2_runner_cli/arguments.rs`, replace:

```rust
            "capability_probe",
```

with:

```rust
            "capability_probe",
            "mouse_lab",
            "x14",
```

- [ ] **Step 2: Run them and see them fail**

Run: `python3 -B -m unittest discover -s rig/iterm2/tests`

Expected: FAIL, 3 errors. `test_lab_registry_unit` reports `cannot import name 'lab_registry' from 'driver'`.

- [ ] **Step 3: Write the registry and the labs**

Create `rig/iterm2/driver/lab_registry.py`:

```python
"""Finds the iTerm2 scenarios of a program in `driver/labs/<program>.py`.

A lab module has `DEFAULT_SCENARIO` and `SCENARIOS`, a dictionary from name to a
function that takes the runtime context and returns a JSON-ready dictionary.
`IN_ALL` names what the built-in scenario `all` runs, in order, and a lab
without it has no `all`. `TMUX_MODES` names the `--tmux` modes a scenario runs
in, with `None` for no tmux, where that is not all of them.
"""

from __future__ import annotations

from collections.abc import Callable, Mapping
from dataclasses import dataclass
import importlib
from pathlib import Path

# Modules directly in this directory each describe one laboratory.
LABS_DIRECTORY = Path(__file__).resolve().parent / "labs"

# Descriptors of the xterm.js harness, which say how each laboratory is built.
XTERM_LABS_DIRECTORY = Path(__file__).resolve().parents[2] / "xterm" / "src" / "labs"

# Every way a scenario can run: alone, or in one of the `--tmux` modes.
EVERY_TMUX_MODE: tuple[str | None, ...] = (None, "stock", "full", "cc-stock", "cc-full")

# Runs any program to its own end, and needs no lab module.
PASSTHROUGH_SCENARIO = "passthrough"

Scenario = Callable[..., dict[str, object]]


@dataclass(frozen=True)
class Lab:
    """The iTerm2 scenarios of one program."""

    name: str
    default_scenario: str
    scenarios: Mapping[str, Scenario]
    in_all: tuple[str, ...]
    tmux_modes: Mapping[str, tuple[str | None, ...]]

    @property
    def scenario_names(self) -> tuple[str, ...]:
        """Every scenario name the lab accepts, with `all` first where it has one."""
        return (("all",) if self.in_all else ()) + tuple(self.scenarios)

    def get_tmux_modes(self, scenario_name: str) -> tuple[str | None, ...]:
        """Returns the modes `scenario_name` runs in; `all` runs where each of its parts does."""
        names = self.in_all if scenario_name == "all" else (scenario_name,)
        accepted = [self.tmux_modes.get(name, EVERY_TMUX_MODE) for name in names]
        return tuple(mode for mode in EVERY_TMUX_MODE if all(mode in modes for modes in accepted))

    def get_summary(self, scenario_name: str) -> str:
        """Returns the first line a scenario function says about itself, or nothing."""
        scenario = self.scenarios[scenario_name]
        documentation = scenario.__doc__ if hasattr(scenario, "__name__") else None
        return (documentation or "").partition("\n")[0]

    def run_all(self, context: object) -> dict[str, object]:
        """Runs every scenario of `IN_ALL` in order inside one booted VM."""
        return {"scenario": "all", **{name: self.scenarios[name](context) for name in self.in_all}}


def list_lab_names() -> list[str]:
    """Returns the program name of every lab module, sorted."""
    return sorted(path.stem for path in LABS_DIRECTORY.glob("*.py") if path.stem != "__init__")


def find_lab(program: str) -> Lab | None:
    """Imports the lab module of `program`, or returns None when it has none."""
    if program not in list_lab_names():
        return None
    module = importlib.import_module(f"driver.labs.{program}")
    return Lab(
        name=program,
        default_scenario=module.DEFAULT_SCENARIO,
        scenarios=module.SCENARIOS,
        in_all=tuple(getattr(module, "IN_ALL", ())),
        tmux_modes=getattr(module, "TMUX_MODES", {}),
    )


def is_lab_of_another_driver(program: str) -> bool:
    """Checks whether `program` is a laboratory, which other drivers may have scenarios for."""
    return (XTERM_LABS_DIRECTORY / f"{program}.mjs").is_file()
```

Create `rig/iterm2/driver/labs/__init__.py`:

```python
"""One module per laboratory with iTerm2 scenarios. See `driver.lab_registry`."""
```

Create `rig/iterm2/driver/labs/support/__init__.py`:

```python
"""Helpers the lab modules share: measured answers and the rows of a pane."""

from __future__ import annotations

import json
from pathlib import Path
import shlex

from driver.iterm_window import GuestItermSession
from driver.tart_vm import TartVmSession

# Repository root, five directories above this file's directory.
REPOSITORY_ROOT = Path(__file__).resolve().parents[5]

GUEST_TMUX_BINARY = "/opt/homebrew/bin/tmux"


def read_measured(tmux_mode: str | None) -> dict[str, object]:
    """Reads the answers iTerm2 was measured to give in `tmux_mode`, from `rig/expected`."""
    # Both control modes were measured to answer the same.
    profile = "cc" if tmux_mode in ("cc-stock", "cc-full") else tmux_mode
    file_name = "iterm2.json" if profile is None else f"iterm2-tmux-{profile}.json"
    return json.loads((REPOSITORY_ROOT / "rig" / "expected" / file_name).read_text(encoding="utf-8"))


def read_tmux_rows(vm: TartVmSession, session: GuestItermSession) -> list[str] | None:
    """Returns the text of each visible row, or None without tmux, where no rows can be read."""
    if session.guest_tmux_socket is None:
        return None
    socket_path = shlex.quote(session.guest_tmux_socket)
    captured = vm.exec_guest(f"{GUEST_TMUX_BINARY} -S {socket_path} capture-pane -p")
    return captured.stdout.removesuffix("\n").split("\n")
```

Create `rig/iterm2/driver/labs/capability_probe.py`:

```python
"""The capability probe in iTerm2: what the terminal answers, delivers and gives back."""

from __future__ import annotations

from driver.matrix_probes import run_iterm2_matrix
from driver.scenarios import (
    execute_batch_scenario,
    execute_interactive_scenario,
    execute_osc52_scenario,
    execute_panic_scenario,
)
from driver.scenarios.runtime_context import ScenarioRuntimeContext


def execute_matrix_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Sweeps every measured row, starting tmux itself, and restores the guest defaults."""
    return run_iterm2_matrix(context, restore_callback=context.restore_guest_defaults)


DEFAULT_SCENARIO = "all"
IN_ALL = ("batch", "osc52", "interactive", "panic")
SCENARIOS = {
    "batch": execute_batch_scenario,
    "osc52": execute_osc52_scenario,
    "interactive": execute_interactive_scenario,
    "panic": execute_panic_scenario,
    "matrix": execute_matrix_scenario,
}
TMUX_MODES = {"matrix": (None,)}
```

Create `rig/iterm2/driver/labs/mouse_lab.py`:

```python
"""The mouse laboratory in iTerm2, driven through real pointer and key input."""

from __future__ import annotations

from functools import partial

from driver.mouse_scenarios import run_mouse_scenario

DEFAULT_SCENARIO = "mouse"
SCENARIOS = {
    name: partial(run_mouse_scenario, scenario=name)
    for name in ("mouse", *(f"x{number}" for number in range(1, 15)))
}
# Control mode hands the pointer to iTerm2, so nothing reaches the laboratory there.
TMUX_MODES = {name: (None, "stock", "full") for name in SCENARIOS}
```

- [ ] **Step 4: Read them in the driver**

In `rig/iterm2/driver/scenarios/runtime_context.py`, replace:

```python
    is_natural_scrolling: bool = False
```

with:

```python
    is_natural_scrolling: bool = False
    restore_guest_defaults: Callable[[], None] = lambda: None
```

In `rig/iterm2/driver/scenarios/__init__.py`, replace:

```python
"""Layer 6 scenario coordinator (`batch`, `osc52`, `interactive`, `panic`, `passthrough`, `all`).

The state shared across scenarios and the failure screenshot live in
```

with:

```python
"""The probe's Layer 6 scenarios, `passthrough`, and the runner of every named scenario.

`driver.lab_registry` finds which scenarios a program has. The state shared across scenarios and the failure screenshot live in
```

In `rig/iterm2/driver/scenarios/__init__.py`, replace:

```python
from driver.iterm_window.guest_defaults import set_guest_natural_scrolling
```

with:

```python
from driver.iterm_window.guest_defaults import set_guest_natural_scrolling
from driver.lab_registry import PASSTHROUGH_SCENARIO, find_lab
```

In `rig/iterm2/driver/scenarios/__init__.py`, delete:

```python
def execute_all_scenarios(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Runs `batch`, `osc52`, `interactive`, and `panic` inside one booted VM."""
    return {
        "scenario": "all",
        "batch": execute_batch_scenario(context),
        "osc52": execute_osc52_scenario(context),
        "interactive": execute_interactive_scenario(context),
        "panic": execute_panic_scenario(context),
    }


# Dispatch table mapping non-matrix scenario names to their execution functions.
DEFAULT_SCENARIO_TABLE: dict[str, Callable[[ScenarioRuntimeContext], dict[str, object]]] = {
    "batch": execute_batch_scenario,
    "osc52": execute_osc52_scenario,
    "interactive": execute_interactive_scenario,
    "panic": execute_panic_scenario,
    "passthrough": execute_passthrough_scenario,
    "all": execute_all_scenarios,
}


```

In `rig/iterm2/driver/scenarios/__init__.py`, replace:

```python
    """Dispatches `scenario_name` and automatically captures `failure-screenshot.png` on failure."""
    if scenario_name == "mouse" or scenario_name.startswith("x"):
        from driver.mouse_scenarios import run_mouse_scenario
        return run_with_failure_screenshot(context, lambda: run_mouse_scenario(context, scenario_name))
    table = dict(DEFAULT_SCENARIO_TABLE)
    if scenario_overrides:
        table.update(scenario_overrides)
```

with:

```python
    """Runs a scenario of the program's lab and captures `failure-screenshot.png` on failure."""
    lab = find_lab(context.program)
    table: dict[str, Callable[..., dict[str, object]]] = {PASSTHROUGH_SCENARIO: execute_passthrough_scenario}
    if lab is not None:
        table.update({"all": lab.run_all} if lab.in_all else {})
        table.update(lab.scenarios)
    table.update(scenario_overrides or {})
```

In `rig/iterm2/driver/mouse_scenarios/__init__.py`, replace:

```python
"""Condition-driven mouse_lab scenarios in the prepared macOS VM.
```

with:

```python
"""Condition-driven mouse lab scenarios in the prepared macOS VM.
```

In `rig/iterm2/driver/mouse_scenarios/__init__.py`, replace:

```python
`run_mouse_scenario` is the entry point `driver.scenarios` calls; the
```

with:

```python
`run_mouse_scenario` is the entry point the lab module calls; the
```

In `rig/iterm2/driver/mouse_scenarios/__init__.py`, replace:

```python
    sys.stderr.write(f'==> mouse_lab {scenario} (tmux={context.tmux_mode or "none"})\n')
```

with:

```python
    sys.stderr.write(f'==> {context.program} {scenario} (tmux={context.tmux_mode or "none"})\n')
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
# Supported private tmux configuration modes accepted by `--tmux`.
VALID_TMUX_MODES: tuple[str, ...] = ("stock", "full", "cc-stock", "cc-full")

# Supported scenario names accepted by the Layer 6 CLI.
VALID_SCENARIOS: tuple[str, ...] = (
    "all",
    "batch",
    "osc52",
    "interactive",
    "panic",
    "matrix",
    "passthrough",
    "mouse",
    *(f"x{index}" for index in range(1, 15)),
)
```

with:

```python
from driver.lab_registry import (
    EVERY_TMUX_MODE,
    PASSTHROUGH_SCENARIO,
    find_lab,
    is_lab_of_another_driver,
    list_lab_names,
)

# Supported private tmux configuration modes accepted by `--tmux`.
VALID_TMUX_MODES: tuple[str, ...] = ("stock", "full", "cc-stock", "cc-full")
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
# Boolean `capability_probe` flags deduplicated during managed argument merging.
BOOLEAN_PROBE_FLAGS = frozenset({"--batch", "--push-kitty"})

# Value-taking `capability_probe` flags deduplicated during managed argument merging.
```

with:

```python
# Boolean probe flags deduplicated during managed argument merging.
BOOLEAN_PROBE_FLAGS = frozenset({"--batch", "--push-kitty"})

# Value-taking probe flags deduplicated during managed argument merging.
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
def _help_scenarios_and_options(theme: Mapping[str, str]) -> list[str]:
    accent = theme["accent"]
    heading = theme["heading"]
```

with:

```python
def _help_labs(theme: Mapping[str, str]) -> list[str]:
    accent = theme["accent"]
    reset = theme["reset"]
    lines = [
        f"{theme['heading']}Scenarios:{reset}",
        f"  {accent}all{reset}                    Run the lab's own list in one cold-booted VM",
        f"  {accent}passthrough{reset}            Run any <program> with --log managed by the driver",
    ]
    for lab in filter(None, map(find_lab, list_lab_names())):
        lines.append(f"  {theme['bold']}{lab.name}{reset} (default: '{lab.default_scenario}')")
        for name in lab.scenarios:
            modes = lab.get_tmux_modes(name)
            limits = "" if modes == EVERY_TMUX_MODE else f"(tmux: {', '.join(mode or 'none' for mode in modes)})"
            description = " ".join(filter(None, (lab.get_summary(name), limits)))
            lines.append(f"    {accent}{name}{reset}{' ' * (21 - len(name))}{description}".rstrip())
    return lines


def _help_options(theme: Mapping[str, str]) -> list[str]:
    accent = theme["accent"]
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
        f"{heading}Scenarios:{reset}",
        f"  {accent}all{reset}                    Run batch, osc52, interactive, and panic in one cold-booted VM",
        f"  {accent}batch{reset}                  Run non-interactive capability_probe sections and verify teardown",
        f"  {accent}osc52{reset}                  Verify OSC 52 clipboard and tmux buffer behavior",
        f"  {accent}interactive{reset}            Drive VNC pointer, keyboard, paste, focus, and Kitty Enter checks",
        f"  {accent}panic{reset}                  Trigger F12 panic and verify terminal mode teardown",
        f"  {accent}matrix{reset}                 Sweep M0 rows 1, 4, 5, 6, 7, 9, 10, 11, 12, 13 and restore guest defaults",
        f"  {accent}mouse, x1..x14{reset}        Run mouse_lab VM scenarios (default for mouse_lab)",
        f"  {accent}passthrough{reset}            Run a custom <program> with --log managed by the driver",
        "",
        f"{heading}Options:{reset}",
```

with:

```python
        f"{theme['heading']}Options:{reset}",
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
            f"  {accent}<program>{reset}              Cargo example binary name (for example: capability_probe)",
            f"  {accent}[scenario]{reset}             Scenario name (default: 'all' for capability_probe, 'mouse' for mouse_lab, 'passthrough' otherwise)",
            "",
            *_help_scenarios_and_options(theme),
```

with:

```python
            f"  {accent}<program>{reset}              Cargo example binary name: a lab listed below, or any with 'passthrough'",
            f"  {accent}[scenario]{reset}             Scenario name (default: the lab's own, 'passthrough' for a program that is no lab)",
            "",
            *_help_labs(theme),
            "",
            *_help_options(theme),
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
            "  just iterm2 capability_probe",
            "  just iterm2 capability_probe matrix",
            "  just iterm2 mouse_lab mouse -- --query-modes",
            "  just iterm2 --tmux full capability_probe all",
            "  ./rig/iterm2/run.sh capability_probe all --tmux cc-full",
```

with:

```python
            *(
                example
                for name in list_lab_names()
                for example in (f"  just iterm2 {name}", f"  just iterm2 --tmux full {name}")
            ),
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python

def _validate_positionals_and_modes(
```

with:

```python

def _select_scenario(program: str, explicit_scenario: str | None, tmux_mode: str | None) -> str:
    """Returns the scenario to run, or refuses one the program's lab does not have here."""
    lab = find_lab(program)
    if explicit_scenario == PASSTHROUGH_SCENARIO:
        return explicit_scenario
    if lab is None:
        if explicit_scenario is None and not is_lab_of_another_driver(program):
            return PASSTHROUGH_SCENARIO
        raise CliUsageError(
            f"'{program}' has no lab file for iTerm2.",
            f"Add 'rig/iterm2/driver/labs/{program}.py', or run it with the scenario 'passthrough'.",
        )
    scenario = explicit_scenario or lab.default_scenario
    if scenario not in lab.scenario_names:
        raise CliUsageError(
            f"Invalid scenario '{scenario}' for '{program}'.",
            f"Expected one of: {', '.join((*lab.scenario_names, PASSTHROUGH_SCENARIO))}.",
        )
    accepted_modes = lab.get_tmux_modes(scenario)
    if tmux_mode not in accepted_modes:
        raise CliUsageError(
            f"Scenario '{scenario}' of '{program}' does not run with tmux mode '{tmux_mode or 'none'}'.",
            f"It runs with: {', '.join(mode or 'none' for mode in accepted_modes)}.",
        )
    return scenario


def _validate_positionals_and_modes(
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
            "Run 'just iterm2 capability_probe' or pass '--help' for full usage.",
```

with:

```python
            "Pass a lab listed by './rig/iterm2/run.sh --help'.",
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
            "Pass a valid Cargo example binary name such as 'capability_probe'.",
        )
    explicit_scenario = positionals[1] if len(positionals) >= 2 else None
    if explicit_scenario is not None and explicit_scenario not in VALID_SCENARIOS:
        raise CliUsageError(
            f"Invalid scenario '{explicit_scenario}'.",
            f"Expected one of: {', '.join(VALID_SCENARIOS)}.",
```

with:

```python
            "Pass a valid Cargo example binary name: letters, digits, dashes and underscores.",
```

In `rig/iterm2/driver/cli_args.py`, replace:

```python
    scenario = explicit_scenario or ({"capability_probe": "all", "mouse_lab": "mouse"}.get(program, "passthrough"))
    if (scenario == "mouse" or scenario.startswith("x")) and program != "mouse_lab":
        raise CliUsageError("Mouse scenarios require mouse_lab.", "Run just iterm2 mouse_lab mouse.")
    if program == "mouse_lab" and scenario not in ("mouse", "passthrough") and not scenario.startswith("x"):
        raise CliUsageError("mouse_lab requires mouse, x1..x14 or passthrough.", "Run just iterm2 mouse_lab mouse.")
    if program == "mouse_lab" and tmux_mode and tmux_mode.startswith("cc-"):
        raise CliUsageError("Mouse scenarios support direct, stock and full sessions.", "Use --tmux stock or --tmux full.")
    if scenario == "matrix" and tmux_mode is not None:
        raise CliUsageError(
            "Cannot combine '--tmux' with the 'matrix' scenario.",
            "Run 'just iterm2 capability_probe matrix' without '--tmux'; matrix sweeps tmux modes itself.",
        )
```

with:

```python
    explicit_scenario = positionals[1] if len(positionals) == 2 else None
    scenario = _select_scenario(program, explicit_scenario, tmux_mode)
```

In `rig/iterm2/driver/main.py`, delete:

```python
from driver.matrix_probes import run_iterm2_matrix
```

In `rig/iterm2/driver/main.py`, replace:

```python

def _build_workspace_example(
```

with:

```python

def _read_cargo_scope(program_name: str, environment: Mapping[str, str]) -> list[str]:
    """Asks the xterm.js harness's lab files which package and features build a program."""
    describe_script = REPOSITORY_ROOT / "rig" / "xterm" / "src" / "describe_lab.mjs"
    completed = subprocess.run(
        [resolve_host_binary("node", environment), str(describe_script), program_name],
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, env=dict(environment), text=True, check=False,
    )
    if completed.returncode != 0:
        raise DriverRuntimeError(
            f"Could not read how to build '{program_name}'.", "Correct the lab file named above, then retry."
        )
    description = json.loads(completed.stdout)
    if description["package"] is None:
        return ["--workspace"]
    features = ["--features", ",".join(description["features"])] if description["features"] else []
    return ["-p", description["package"], *features]


def _build_workspace_example(
```

In `rig/iterm2/driver/main.py`, replace:

```python
    log_progress(theme, f"Building workspace example '{program_name}'...")
    cargo_scope = ["-p", "ratatui-mouse", "--features", "vt100"] if program_name == "mouse_lab" else ["--workspace"]
```

with:

```python
    cargo_scope = _read_cargo_scope(program_name, environment)
    log_progress(theme, f"Building workspace example '{program_name}'...")
```

In `rig/iterm2/driver/main.py`, replace:

```python
            "Check available example names under rig/probe/examples/ and fix any compile errors above.",
```

with:

```python
            f"Check that '{program_name}' is an example of the workspace and fix any compile errors above.",
```

In `rig/iterm2/driver/main.py`, replace:

```python
def _install_lab_signal_handlers(program):
    """Ensures lab interrupts unwind guest defaults before Tart stops the VM."""
    previous_handlers = {}
    if program != "mouse_lab":
        return previous_handlers
    def interrupt_lab(signal_number, _frame):
```

with:

```python
def _install_interrupt_handlers():
    """Makes an interrupt unwind the scenario, so guest defaults come back before Tart stops the VM."""
    previous_handlers = {}
    def interrupt_scenario(signal_number, _frame):
```

In `rig/iterm2/driver/main.py`, replace:

```python
        signal.signal(signal_number, interrupt_lab)
```

with:

```python
        signal.signal(signal_number, interrupt_scenario)
```

In `rig/iterm2/driver/main.py`, replace:

```python
    previous_handlers = _install_lab_signal_handlers(parsed.program)
```

with:

```python
    previous_handlers = _install_interrupt_handlers()
```

In `rig/iterm2/driver/main.py`, replace:

```python
            is_defaults_restored = True

    try:
```

with:

```python
            is_defaults_restored = True

    context.restore_guest_defaults = _restore_defaults_once
    try:
```

In `rig/iterm2/driver/main.py`, delete:

```python
        if parsed.scenario == "matrix":
            return run_iterm2_matrix(context, restore_callback=_restore_defaults_once)
```

- [ ] **Step 5: Let the driver write the help text**

In `rig/iterm2/run.sh`, replace:

```sh
# on stdout while keeping all progress and diagnostics on stderr.
```

with:

```sh
# on stdout while keeping all progress and diagnostics on stderr. Its scenarios
# are in driver/labs/, one module per program.
```

In `rig/iterm2/run.sh`, replace:

```sh
COLOR_RESET=""; COLOR_BOLD=""; COLOR_HEADING=""; COLOR_ACCENT=""
COLOR_MUTED=""; COLOR_SUCCESS=""; COLOR_WARN=""; COLOR_ERROR=""

setup_theme() {
  local file_descriptor="$1"
  if [ -n "${NO_COLOR:-}" ] || [ "${TERM:-}" = "dumb" ] || [ ! -t "$file_descriptor" ]; then
    COLOR_RESET=""; COLOR_BOLD=""; COLOR_HEADING=""; COLOR_ACCENT=""
    COLOR_MUTED=""; COLOR_SUCCESS=""; COLOR_WARN=""; COLOR_ERROR=""
  else
    COLOR_RESET=$'\033[0m'; COLOR_BOLD=$'\033[1m'; COLOR_HEADING=$'\033[1;36m'
    COLOR_ACCENT=$'\033[36m'; COLOR_MUTED=$'\033[2m'; COLOR_SUCCESS=$'\033[32m'
    COLOR_WARN=$'\033[33m'; COLOR_ERROR=$'\033[31m'
  fi
}

print_usage_block() {
  printf '%s\n' \
    "${COLOR_HEADING}Usage:${COLOR_RESET}" \
    "  ${COLOR_BOLD}just iterm2${COLOR_RESET} <program> [scenario] [--tmux <stock|full|cc-stock|cc-full>] [--timeout-ms <ms>] [-- extra_args...]" \
    "  ${COLOR_BOLD}./rig/iterm2/run.sh${COLOR_RESET} <program> [scenario] [--tmux <stock|full|cc-stock|cc-full>] [--timeout-ms <ms>] [-- extra_args...]" \
    "" \
    "${COLOR_HEADING}Purpose:${COLOR_RESET}" \
    "  Boot the headless tuikit-macos Tart VM over loopback VNC, drive iTerm2 (alone, in tmux," \
    "  or in tmux -CC), and emit a single machine-parseable JSON report on stdout (Layer 6)." \
    "" \
    "${COLOR_HEADING}Arguments:${COLOR_RESET}" \
    "  ${COLOR_ACCENT}<program>${COLOR_RESET}              Cargo example binary name (for example: capability_probe)" \
    "  ${COLOR_ACCENT}[scenario]${COLOR_RESET}             Scenario name (default: 'all' for capability_probe, 'mouse' for mouse_lab, 'passthrough' otherwise)" \
    "" \
    "${COLOR_HEADING}Scenarios:${COLOR_RESET}" \
    "  ${COLOR_ACCENT}all${COLOR_RESET}                    Run batch, osc52, interactive, and panic in one cold-booted VM" \
    "  ${COLOR_ACCENT}batch${COLOR_RESET}                  Run non-interactive capability_probe sections and verify teardown" \
    "  ${COLOR_ACCENT}osc52${COLOR_RESET}                  Verify OSC 52 clipboard and tmux buffer behavior" \
    "  ${COLOR_ACCENT}interactive${COLOR_RESET}            Drive VNC pointer, keyboard, paste, focus, and Kitty Enter checks" \
    "  ${COLOR_ACCENT}panic${COLOR_RESET}                  Trigger F12 panic and verify terminal mode teardown" \
    "  ${COLOR_ACCENT}matrix${COLOR_RESET}                 Sweep M0 rows 1, 4, 5, 6, 7, 9, 10, 11, 12, 13 and restore guest defaults" \
    "  ${COLOR_ACCENT}mouse, x1..x14${COLOR_RESET}        Run mouse_lab VM scenarios (default for mouse_lab)" \
    "  ${COLOR_ACCENT}passthrough${COLOR_RESET}            Run a custom <program> with --log managed by the driver" \
    "" \
    "${COLOR_HEADING}Options:${COLOR_RESET}" \
    "  ${COLOR_ACCENT}-h, --help${COLOR_RESET}             Show this help text on stdout and exit 0" \
    "  ${COLOR_ACCENT}--tmux <mode>${COLOR_RESET}          Run inside private tmux: stock, full, cc-stock, or cc-full" \
    "  ${COLOR_ACCENT}--timeout-ms <ms>${COLOR_RESET}      Bounded per-phase condition timeout in milliseconds (default: 45000)" \
    "  ${COLOR_ACCENT}--${COLOR_RESET}                     Forward all remaining arguments verbatim to <program>" \
    "  ${COLOR_MUTED}(Note: --log <path> is managed automatically by the driver and must not be passed manually.)${COLOR_RESET}" \
    "" \
    "${COLOR_HEADING}Streams:${COLOR_RESET}" \
    "  stdout                 Single machine-parseable JSON report object" \
    "  stderr                 VM/scenario progress, warnings, errors, and final status summary" \
    "" \
    "${COLOR_HEADING}Examples:${COLOR_RESET}" \
    "  just iterm2 capability_probe" \
    "  just iterm2 capability_probe matrix" \
    "  just iterm2 mouse_lab mouse -- --query-modes" \
    "  just iterm2 --tmux full capability_probe all" \
    "  ./rig/iterm2/run.sh capability_probe all --tmux cc-full"
}

for scanned_arg in "$@"; do
  case "$scanned_arg" in
    --) break ;;
    -h|--help) setup_theme 1; print_usage_block; exit 0 ;;
  esac
done

setup_theme 2

if ! command -v python3 >/dev/null 2>&1; then
  printf '%s❌ run.sh: Could not find '\''python3'\'' in PATH.%s\n' "$COLOR_ERROR" "$COLOR_RESET" >&2
  printf '  %s⚠️ Install Python 3 and ensure '\''python3'\'' is available in PATH, then retry.%s\n' "$COLOR_WARN" "$COLOR_RESET" >&2
  exit 1
fi
```

with:

```sh
fail_missing_python() {
  local color_error="" color_warn="" color_reset=""
  if [ -z "${NO_COLOR:-}" ] && [ "${TERM:-}" != "dumb" ] && [ -t 2 ]; then
    color_error=$'\033[31m'; color_warn=$'\033[33m'; color_reset=$'\033[0m'
  fi
  printf '%s❌ run.sh: Could not find '\''python3'\'' in PATH.%s\n' "$color_error" "$color_reset" >&2
  printf '  %s⚠️ Install Python 3 and ensure '\''python3'\'' is available in PATH, then retry.%s\n' "$color_warn" "$color_reset" >&2
  exit 1
}

command -v python3 >/dev/null 2>&1 || fail_missing_python
```

- [ ] **Step 6: Run them again**

Run: `cargo test -p rig-checks --test iterm2_runner_cli`

Expected: PASS, 7 tests. One of them runs the 114 Python tests.

- [ ] **Step 7: Commit**

```sh
git add rig/iterm2 rig/checks
git commit -m "refactor(rig): find the labs of the iTerm2 driver from files"
```

### Task 9: Nothing else names a lab, and CI runs them all

**Files:**

- Create: `rig/checks/tests/lab_names.rs`
- Change: `rig/checks/tests/expected_baselines.rs`, `.github/workflows/ci.yml`, and the wording of nine files under `rig/`

- [ ] **Step 1: Write the failing tests**

Create `rig/checks/tests/lab_names.rs`:

```rust
//! Labs are found from their files, so nothing outside them names one.

use std::fs;
use std::path::{Path, PathBuf};

use rig_checks::repository_root;

/// Where each driver looks for the file of a laboratory.
const LAB_DIRECTORIES: &[&str] = &[
    "rig/xterm/src/labs",
    "rig/orca/labs",
    "rig/iterm2/driver/labs",
];

/// What starts, drives or schedules a laboratory. The probe and these checks
/// are not among it: they are about one program each.
const SCANNED_PATHS: &[&str] = &[
    ".github/workflows",
    "justfile",
    "rig/iterm2",
    "rig/linux",
    "rig/orca",
    "rig/tmux",
    "rig/windows",
    "rig/xterm",
    "scripts",
];

/// Lab files name their laboratory, and tests may use one as a sample.
const SKIPPED_DIRECTORIES: &[&str] = &["labs", "test", "tests", "node_modules", "__pycache__"];

fn read_lab_names() -> Vec<String> {
    let mut lab_names: Vec<String> = LAB_DIRECTORIES
        .iter()
        .flat_map(|directory| list_entries(&repository_root().join(directory)))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "mjs" || extension == "py")
        })
        .filter_map(|path| path.file_stem()?.to_str().map(str::to_owned))
        .filter(|name| name != "__init__")
        .collect();
    lab_names.sort();
    lab_names.dedup();
    lab_names
}

fn list_entries(directory: &Path) -> Vec<PathBuf> {
    fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("failed to list {}: {error}", directory.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect()
}

fn collect_files(path: PathBuf, files: &mut Vec<PathBuf>) {
    if !path.is_dir() {
        files.push(path);
        return;
    }
    let is_skipped = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| SKIPPED_DIRECTORIES.contains(&name));
    if !is_skipped {
        for entry in list_entries(&path) {
            collect_files(entry, files);
        }
    }
}

#[test]
fn nothing_outside_the_lab_directories_names_a_lab() {
    let lab_names = read_lab_names();
    assert!(lab_names.len() >= 2, "expected lab files: {lab_names:?}");
    let mut files = Vec::new();
    for scanned_path in SCANNED_PATHS {
        collect_files(repository_root().join(scanned_path), &mut files);
    }
    let mut offenders = Vec::new();
    for file_path in files {
        let contents = String::from_utf8_lossy(
            &fs::read(&file_path)
                .unwrap_or_else(|error| panic!("failed to read {}: {error}", file_path.display())),
        )
        .into_owned();
        for lab_name in lab_names.iter().filter(|name| contents.contains(*name)) {
            offenders.push(format!("{}: {lab_name}", file_path.display()));
        }
    }
    assert_eq!(offenders, Vec::<String>::new());
}
```

In `rig/checks/tests/expected_baselines.rs`, replace:

```rust
fn ci_workflow_verifies_all_seven_ci_hosted_expected_baselines() {
```

with:

```rust
fn ci_workflow_runs_every_lab_in_all_seven_hosted_configurations() {
```

In `rig/checks/tests/expected_baselines.rs`, replace:

```rust
    for expected_ci_baseline in [
        "rig/expected/xterm-linux.json",
        "rig/expected/xterm-tmux-stock-linux.json",
        "rig/expected/xterm-tmux-full-linux.json",
        "rig/expected/xterm-macos.json",
        "rig/expected/xterm-tmux-stock-macos.json",
        "rig/expected/xterm-tmux-full-macos.json",
        "rig/expected/xterm-windows.json",
    ] {
        assert!(workflow_contents.contains(expected_ci_baseline));
```

with:

```rust
    // `run_labs.mjs` compares each report with the baseline its lab file names.
    for (configuration, expected_count) in [
        ("run_labs.mjs --log-dir", 3),
        ("run_labs.mjs --tmux stock --log-dir", 2),
        ("run_labs.mjs --tmux full --log-dir", 2),
    ] {
        assert_eq!(
            workflow_contents.matches(configuration).count(),
            expected_count,
            "ci.yml: {configuration}"
        );
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p rig-checks --no-fail-fast --test lab_names --test expected_baselines`

Expected: FAIL, 2 tests. `nothing_outside_the_lab_directories_names_a_lab` lists `ci.yml`, `rig/linux/run.sh`, seven files under `rig/iterm2/driver` and two under `rig/xterm/src`. `ci_workflow_runs_every_lab_in_all_seven_hosted_configurations` finds `run_labs.mjs` 0 times.

- [ ] **Step 3: Say what the text means, not which program it is**

In `rig/linux/run.sh`, replace:

```sh
    "  just linux ./rig/xterm/run-tmux.sh full capability_probe" \
```

with:

```sh
    "  just linux ./rig/xterm/run-tmux.sh full <program>" \
```

In `rig/xterm/src/expected_compare.mjs`, replace:

```js
    '  Normalize capability_probe reports (JSON or JSONL) and verify exact capability parity against rig/expected/*.json.',
```

with:

```js
    '  Normalize capability probe reports (JSON or JSONL) and verify exact capability parity against rig/expected/*.json.',
```

In `rig/xterm/src/expected_compare.mjs`, replace:

```js
    '  ./rig/orca/run.sh capability_probe | node rig/xterm/src/expected_compare.mjs - rig/expected/orca.json',
```

with:

```js
    '  ./rig/orca/run.sh <program> | node rig/xterm/src/expected_compare.mjs - rig/expected/orca.json',
```

In `rig/xterm/src/expected_normalize.mjs`, replace:

```js
    'Run capability_probe to completion so all batch sections are recorded.',
```

with:

```js
    'Run the capability probe to completion so all batch sections are recorded.',
```

In `rig/xterm/src/expected_normalize.mjs`, replace:

```js
    const missingHint = 'Ensure capability_probe completed all automated batch sections.';
```

with:

```js
    const missingHint = 'Ensure the capability probe completed all automated batch sections.';
```

In `rig/iterm2/driver/interactive_steps.py`, replace:

```python
            "Verify Ctrl+C exits interactive capability_probe cleanly.",
```

with:

```python
            "Verify Ctrl+C exits the interactive probe cleanly.",
```

In `rig/iterm2/driver/matrix_probes.py`, replace:

```python
"""Milestone 0 matrix sweep (`just iterm2 capability_probe matrix`) for rows 1, 4-7, 9-13, 19-20."""
```

with:

```python
"""Milestone 0 matrix sweep (the probe's `matrix` scenario) for rows 1, 4-7, 9-13, 19-20."""
```

Five modules of the iTerm2 driver only name it in a sentence:

Run:

```sh
perl -pi -e 's/(what|for) mouse_lab/$1 the mouse lab/; s/mouse_lab/mouse lab/g' \
  rig/iterm2/driver/mouse_scenarios/{evidence,gestures,lab_input,require,vnc_bridge}.py
```

Expected: `git diff --stat rig/iterm2/driver/mouse_scenarios` shows five files and eight changed lines.

- [ ] **Step 4: Run every lab in CI**

Each lab keeps its logs and its report in a directory with its name, inside what the jobs already upload.

In `.github/workflows/ci.yml`, replace:

```yaml
          RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/linux" \
            ./rig/linux/run.sh ./rig/xterm/run.sh capability_probe \
            > target/ci-event-logs/linux/stdout-xterm.json
          ./rig/linux/run.sh node rig/xterm/src/expected_compare.mjs \
            target/ci-event-logs/linux/stdout-xterm.json \
            rig/expected/xterm-linux.json
          RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/linux/mouse" \
            ./rig/linux/run.sh node rig/xterm/src/harness.mjs mouse_lab mouse \
            > target/ci-event-logs/linux/stdout-mouse.json
```

with:

```yaml
          ./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --log-dir target/ci-event-logs/linux/labs
```

In `.github/workflows/ci.yml`, replace:

```yaml
          RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/linux" \
            ./rig/linux/run.sh ./rig/xterm/run-tmux.sh stock capability_probe \
            > target/ci-event-logs/linux/stdout-tmux-stock.json
          ./rig/linux/run.sh node rig/xterm/src/expected_compare.mjs \
            target/ci-event-logs/linux/stdout-tmux-stock.json \
            rig/expected/xterm-tmux-stock-linux.json
          RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/linux" \
            ./rig/linux/run.sh ./rig/xterm/run-tmux.sh full capability_probe \
            > target/ci-event-logs/linux/stdout-tmux-full.json
          ./rig/linux/run.sh node rig/xterm/src/expected_compare.mjs \
            target/ci-event-logs/linux/stdout-tmux-full.json \
            rig/expected/xterm-tmux-full-linux.json
          for configuration in stock full; do
            RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/linux/mouse-tmux-${configuration}" \
              ./rig/linux/run.sh node rig/xterm/src/tmux_session.mjs "$configuration" mouse_lab mouse \
              > "target/ci-event-logs/linux/stdout-mouse-tmux-${configuration}.json"
          done
```

with:

```yaml
          ./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/ci-event-logs/linux/labs-tmux-stock
          ./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/ci-event-logs/linux/labs-tmux-full
```

In `.github/workflows/ci.yml`, replace:

```yaml
          RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/macos" \
            ./rig/xterm/run.sh capability_probe \
            > target/ci-event-logs/macos/stdout-xterm.json
          node rig/xterm/src/expected_compare.mjs \
            target/ci-event-logs/macos/stdout-xterm.json \
            rig/expected/xterm-macos.json
          RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/macos/mouse" \
            node rig/xterm/src/harness.mjs mouse_lab mouse \
            > target/ci-event-logs/macos/stdout-mouse.json
```

with:

```yaml
          node rig/xterm/src/run_labs.mjs --log-dir target/ci-event-logs/macos/labs
```

In `.github/workflows/ci.yml`, replace:

```yaml
          RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/macos" \
            ./rig/xterm/run-tmux.sh stock capability_probe \
            > target/ci-event-logs/macos/stdout-tmux-stock.json
          node rig/xterm/src/expected_compare.mjs \
            target/ci-event-logs/macos/stdout-tmux-stock.json \
            rig/expected/xterm-tmux-stock-macos.json
          RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/macos" \
            ./rig/xterm/run-tmux.sh full capability_probe \
            > target/ci-event-logs/macos/stdout-tmux-full.json
          node rig/xterm/src/expected_compare.mjs \
            target/ci-event-logs/macos/stdout-tmux-full.json \
            rig/expected/xterm-tmux-full-macos.json
          for configuration in stock full; do
            RIG_XTERM_LOG_DIR="${GITHUB_WORKSPACE}/target/ci-event-logs/macos/mouse-tmux-${configuration}" \
              node rig/xterm/src/tmux_session.mjs "$configuration" mouse_lab mouse \
              > "target/ci-event-logs/macos/stdout-mouse-tmux-${configuration}.json"
          done
```

with:

```yaml
          node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/ci-event-logs/macos/labs-tmux-stock
          node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/ci-event-logs/macos/labs-tmux-full
```

In `.github/workflows/ci.yml`, replace:

```yaml
          $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
          [Console]::InputEncoding = [Console]::OutputEncoding = $OutputEncoding = $utf8NoBom
          $env:RIG_XTERM_LOG_DIR = "${env:GITHUB_WORKSPACE}/target/ci-event-logs/windows"
          $stdoutJson = node rig/xterm/src/harness.mjs capability_probe
          if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
          [System.IO.File]::WriteAllText("$PWD/target/ci-event-logs/windows/stdout-xterm.json", ($stdoutJson -join "`n") + "`n", $utf8NoBom)
          node rig/xterm/src/expected_compare.mjs target/ci-event-logs/windows/stdout-xterm.json rig/expected/xterm-windows.json
          if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
          $env:RIG_XTERM_LOG_DIR = "${env:GITHUB_WORKSPACE}/target/ci-event-logs/windows/mouse"
          $mouseJson = node rig/xterm/src/harness.mjs mouse_lab mouse
          if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
          [System.IO.File]::WriteAllText("$PWD/target/ci-event-logs/windows/stdout-mouse.json", ($mouseJson -join "`n") + "`n", $utf8NoBom)
```

with:

```yaml
          node rig/xterm/src/run_labs.mjs --log-dir target/ci-event-logs/windows/labs
          if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
```

- [ ] **Step 5: Run them again**

Run: `cargo test -p rig-checks`

Expected: PASS. 2, 4, 7, 1, 7, 8, 12, 7 and 7 tests, and no doc test.

- [ ] **Step 6: Commit**

```sh
git add rig .github/workflows/ci.yml
git commit -m "ci: run every lab the rig finds"
```

### Task 10: Finish

**Files:**

- Modify: `docs/testing.md`, `docs/architecture.md`
- Delete: `docs/plans/m3-lab-files.md`

- [ ] **Step 1: Docs**

In `docs/testing.md`, replace:

```markdown

## How to run each layer
```

with:

````markdown

## Labs

A **lab** is an example program that a layer drives. It writes JSON lines to
the file named after `--log`, and a `ready` record once every terminal mode it
uses is on. Each driver finds a lab from one file that has the program's name,
so a new lab adds files and edits no script, no list and no workflow:

| File | Read by |
| --- | --- |
| `rig/xterm/src/labs/<program>.mjs` | Layers 3, 4 and 7. It also says how the other two drivers build the program, and what CI runs |
| `rig/orca/labs/<program>.mjs` | Layer 5 |
| `rig/iterm2/driver/labs/<program>.py` | Layer 6 |

The first file has one default export:

| Field | Meaning |
| --- | --- |
| `package`, `features` | The Cargo package that has the example, and the features it needs |
| `summary` | One line for `--help` |
| `defaultScenario`, `timeoutMs` | What runs when no scenario is named, and how long one condition may take |
| `scenarios` | Each name with its `summary`, `run` and whether `all` runs it (`isInAll`), and where it applies: `tmux` (`none`, `stock`, `full`) and `platforms` (`linux`, `macos`, `windows`) |
| `ci` | The `scenario` CI runs and the `tmux` configurations it runs in |
| `baselineFor` | Optional. The recorded answers a report must equal in a configuration, or `null` |

`all` runs every scenario of a lab that applies, one after another, in the
order of the file. `passthrough` (`--interactive` in Orca) runs any program to
its own end, also one with no lab file. A file that cannot be used is an error
that names the file and the field, and a lab without a file for a driver is
refused there.

A lab's scenarios live beside its file, in a directory of the same name, and
what several labs use in `labs/support/`. Neither is read as a lab:

| To see or do this | xterm.js and tmux | Orca | iTerm2 |
| --- | --- | --- | --- |
| Start the program, wait, clean up | `withManagedSession` | `withOrcaSession` | `launch_iterm_session` |
| Read the rows it shows | `readScreenRows` | `session.getScreenRows()` | `read_tmux_rows`. Without tmux no rows can be read |
| Read the modes it left | `bridge.getTerminalState()`, or `session.readPaneFlags()` inside tmux | The lab logs them | The lab logs them |
| Delay the answer to the background query | `bridge.holdBackgroundReply(milliseconds)` | No | No |
| Compare with what was recorded | `readMeasured(configuration)` | `readMeasured({ terminal: 'orca', ... })` | `read_measured(tmux_mode)` |

CI runs what every lab file asks for with one command per configuration. It
runs all of them, also after a failure, keeps each lab's logs and its
`report.json` in a directory of the same name, compares the baselines, and
fails when anything did. The same commands work on a development machine:

```sh
node rig/xterm/src/run_labs.mjs --log-dir target/labs
node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/labs-tmux-stock
node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/labs-tmux-full
```

`rig/checks` holds the tests of the rig itself. One of them reads the names of
the lab files and fails when anything outside the `labs/` directories names a
lab.

## How to run each layer
````

In `docs/testing.md`, replace:

```markdown
| 5 | `just orca [--tmux <stock\|full>] <program>` | `./rig/orca/run.sh [--tmux <stock\|full>] <program>` |
```

with:

```markdown
| 5 | `just orca [--tmux <stock\|full>] <program> [scenario]` | `./rig/orca/run.sh [--tmux <stock\|full>] <program> [scenario]` |
```

In `docs/testing.md`, replace:

```markdown
focus), runs the example program alone or inside a private `tmux` server
(`--tmux <stock|full>`), and emits JSONL probe records on `stdout`.
`expected_compare.mjs` normalizes and verifies that output against
`rig/expected/orca.json` and `rig/expected/orca-tmux.json`, while
`rig/probe/tests/expected_baselines.rs` asserts that `rig/expected/orca.json`'s
```

with:

```markdown
focus), runs one scenario of the lab alone or inside a private `tmux` server
(`--tmux <stock|full>`), and emits its records as JSON lines on `stdout`.
`expected_compare.mjs` normalizes and verifies that output against
`rig/expected/orca.json` and `rig/expected/orca-tmux.json`, while
`rig/checks/tests/expected_baselines.rs` asserts that `rig/expected/orca.json`'s
```

In `docs/testing.md`, replace:

```markdown
the log directory named on stderr. Node.js is required for this path.

`--interactive` leaves keyboard input to an external controller and still
returns the native lab log after exit. Automated lab checks use a direct Orca
terminal; private tmux sessions remain available with `--interactive`.
The capability probe remains batch by default. No Orca desktop pointer,
focus control, pointer scenarios, or scroll-preference measurement is used or
claimed by this layer.
```

with:

```markdown
the log directory named on stderr.

`--interactive` runs any program, leaves its input to an external controller
and returns every record of its log after it exits. The keyboard scenario uses
a direct Orca terminal; private tmux sessions remain available with
`--interactive`. The capability probe has one scenario, `batch`. No Orca
desktop pointer, focus control, pointer scenarios, or scroll-preference
measurement is used or claimed by this layer.
```

In `docs/testing.md`, replace:

```markdown
node --test rig/orca/test/mouse_lab.test.mjs
cargo test -p rig-probe --test orca_runner_cli
```

with:

```markdown
node --test "rig/orca/test/*.test.mjs"
cargo test -p rig-checks --test orca_runner_cli
```

In `docs/testing.md`, replace:

```markdown
The CLI suite checks feature-aware lab builds, argument forwarding, native
records for external control, and the unchanged probe batch default.
```

with:

```markdown
The CLI suite runs those tests too, and checks that a lab is built from its lab
file, argument forwarding, whole logs for external control, and the refusal of
a program with no lab file.
```

In `docs/testing.md`, replace:

```markdown
The workflow runs `node rig/xterm/src/harness.mjs mouse_lab mouse` from
PowerShell, which builds the example with `vt100` and executes all X1-X14
through ConPTY. The same lab suite runs directly on macOS and Linux, plus
both Unix tmux configurations. Existing capability-probe comparisons remain
separate and unchanged. Windows artifacts upload on every outcome and retain
```

with:

```markdown
The workflow runs `run_labs.mjs` from PowerShell, which builds each lab with
its own features and runs it through ConPTY: the capability probe against its
baseline, and X1-X14 of the mouse laboratory. The same labs run directly on
macOS and Linux, plus both Unix tmux configurations. Windows artifacts upload
on every outcome and retain
```

In `docs/testing.md`, replace:

```markdown
| `rig/probe` (`capability_probe`, VT reply parsers, `.cmd` shim tests) | Built and verified across all 13 configurations |
```

with:

```markdown
| `rig/probe` (`capability_probe`, VT reply parsers) | Built and verified across all 13 configurations |
| `rig/checks` (tests of the runners, the docs and the recorded answers, and the `.cmd` shim measurement) | Run by `cargo test` on all three platforms |
```

In `docs/architecture.md`, replace:

```markdown
rig/
├── expected/           normalized capability baselines for all 13 configurations
```

with:

```markdown
rig/
├── checks/             tests of the rig itself: its runners, its docs, its recorded answers
├── expected/           normalized capability baselines for all 13 configurations
```

Commit them:

```sh
git add docs
git commit -m "docs: say how a lab is described, found and run"
```

- [ ] **Step 2: Mechanical checks**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
node --test scripts/ci/test/*.test.mjs
npm --prefix rig/xterm test
```

Expected: every command exits 0. The last one is additional in this slice: 133 tests, two of them skipped outside Windows. Fix what they report, then run all of them again.

- [ ] **Step 3: Terminal layers**

Every scenario both labs had, in every layer. Layers 3 and 4, on the machine and in the Linux floor container:

```sh
node rig/xterm/src/run_labs.mjs --log-dir target/labs
node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/labs-tmux-stock
node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/labs-tmux-full
./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --log-dir target/linux-labs
./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/linux-labs-tmux-stock
./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/linux-labs-tmux-full
```

Passes when each command exits 0 and its last two lines are a check mark with `capability_probe` and one with `mouse_lab`. The reports were compared with `rig/expected` by then.

Layer 5, on a Mac where Orca is open:

```sh
compare() { node rig/xterm/src/expected_compare.mjs - "rig/expected/$1.json"; }
just orca capability_probe | compare orca
just orca --tmux stock capability_probe | compare orca-tmux
just orca --tmux full capability_probe | compare orca-tmux
just orca mouse_lab keyboard -- --query-modes
```

Passes when the three comparisons report no difference, and the last command exits 0 and prints a `Copy` record with `file.rs:12`. No terminal it opened is left.

Layer 6, on the machine with the `tuikit-macos` virtual machine:

```sh
just iterm2 capability_probe | compare iterm2
just iterm2 --tmux stock capability_probe | compare iterm2-tmux-stock
just iterm2 --tmux full capability_probe | compare iterm2-tmux-full
just iterm2 --tmux cc-full capability_probe | compare iterm2-tmux-cc
just iterm2 mouse_lab
just iterm2 --tmux stock mouse_lab
just iterm2 --tmux full mouse_lab
```

Passes when the four comparisons report no difference and the other three exit 0. Layer 7 is CI, in Step 5.

- [ ] **Step 4: Remove this plan**

```sh
git rm docs/plans/m3-lab-files.md
git commit -m "docs: remove the finished m3-lab-files plan"
```

- [ ] **Step 5: Push and wait for CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. The Windows job is where the labs run through ConPTY from `run_labs.mjs`, and where the `.cmd` measurement runs from `rig-checks`: neither can be proved anywhere else. The slice has landed when `main` has these commits.
