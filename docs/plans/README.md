# Plans

One implementation plan for each slice of the
[roadmap](../specs/roadmap.md#slices): 76 slices in four repositories, in
28 waves. The plan of a slice is the file with its name in this directory.

A slice whose plan is not here any more has landed. The change that finishes a
toolkit slice deletes its plan, and a docs change here deletes the plan of an app
slice once it has landed there. Keep the slice ID, original plan path and
dependencies in `waves.json` for the full sequence. A completed path refers
to the last plan in Git history. Keep these rows even after the plan
is deleted. The dated `snapshot` in [waves.json](waves.json) describes
the reviewed base. On 2027-01-01 at `e0cd002`, 15 plans had retired and
61 remained. The terminal guard and brain's ratatui 0.30 upgrade have
landed. The rig prerequisite at `5f0eda3` leaves `m3-term-input` in wave 5.
No dependent can start on that prerequisite alone.

The process runner and its reaping checks, style corrections, layout,
chart series and tables, and pane encoding have landed. Pane encoding
stays outside the umbrella until rendering is complete. Charts and
documents are publishable. Document opening landed at `e20b671` with
`document` enabling `widgets` in the umbrella and `markdown` optional.
Revealing a file on Windows remains `Unsupported`.

## Take a slice

1. Pick one from the table whose needs have all landed. Slices of one wave can be
   done at the same time, except that each app takes one slice at a time.
2. Start from the newest commit of its base, in a branch of its own:

   | Repository | Base | How a slice lands |
   | --- | --- | --- |
   | `AvandarLabs/avandar-tui-kit` | `main` | Fast-forward to `main` after review and after CI passed on the pushed branch |
   | `AvandarLabs/avandar`, in `apps/difit-wrapper/` | `develop` | One pull request, merged only when the maintainer approves it. The next dif slice may start on the open branch. |
   | `jpsyx/huckleberry-cli` | `feat/toolkit`, which the first slice creates from `main` | Fast-forward to that branch. Every push to its `main` publishes, so `main` does not move until the maintainer has decided how often it may. |
   | `jpsyx/brain` | `main` | Fast-forward to `main` after its own checks |

3. Read the repository checks below, then run "Before you start". A plan
   predates the slices it builds on. Its assumptions say what to look for, how,
   and what to do if it is different. Correct the plan first, then the code.
4. Do the tasks in order. Each ends in a commit. Formatting, lints, docs and the
   feature checks run once, in the last task.
5. If another toolkit slice landed in the meantime, integrate the reviewed
   tip into the slice branch. Keep both sets of registration rows, regenerate
   the lockfile from the combined manifests without unrelated upgrades and
   inspect its diff. Repeat the affected tests and the last task's checks,
   including the feature matrix, before the fast-forward to `main`.

A finding that needs a change in the toolkit goes back to the toolkit as a slice
of its own. An app never patches its pinned copy.

## Toolkit checks

Use the slice's own worktree. Before the first edit check the prepared
branch and the reviewed base. Stop if the tip moved or the tree is dirty.

```sh
git fetch origin main || exit 1
case "$(git branch --show-current)" in ''|main) exit 1 ;; esac
test "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" || exit 1
test -z "$(git status --porcelain)" || exit 1
```

In each test shell use the worktree's own build directory. The Orca runner
test links to it even when a shell inherited a shared target directory.
Clear any xterm.js binary override so the harness builds this revision.

```sh
unset CARGO_TARGET_DIR RIG_XTERM_PROGRAM_BIN
mkdir -p target
```

Run the workspace tests on macOS or Linux with Node 22 or newer and the
Python interpreter checked below. For labs, also install the locked packages
and Chromium. Use a dedicated shell with a clean environment for tmux.
Reserve the shared VM for one run at a time and use only background Orca
terminals. Serialize builds and lab runs in a target directory (ATK-31).
The Linux runner shares its build volume across worktrees of the same
architecture. Reserve that volume separately from the Mac's build directory.

Before the Orca signal tests, check that the registry loads. Repeat the
descriptor command for each changed lab. Stop on any failure, including
a missing `-p` or example name in the build arguments.

```sh
npm --prefix rig/xterm ci
npx --prefix rig/xterm playwright install chromium
node rig/xterm/src/describe_lab.mjs capability_probe --cargo-args || exit 1
```

For the current iTerm2 driver, use a Python that supports `zip(strict=True)`
and unions in `isinstance`. Check the interpreter that will run the driver.
Recheck this setup when ATK-27 is settled.

```sh
python3 -c 'assert list(zip([1], [2], strict=True)) == [(1, 2)] and isinstance(1, int | float)'
```

If the first release ran early, use the current workspace version for
every new path dependency. In that case, when making another crate publishable, include
a copy of the root `LICENSE` and run
`node --test scripts/ci/test/package_licenses.test.mjs` before committing.

The runner, baseline, documentation and Windows shim tests now live in
`rig/checks`. On integration run `cargo test --locked -p rig-checks -p rig-probe`
until `m3-term-labs` moves the probe. Then run `cargo test --locked -p rig-checks`
and `cargo test --locked -p avandar-tui-term --features mouse --example capability_probe`.
The process tests use their own fixture.

### Terminal checks before the next slice

| Slice | Required work and when to check it |
| --- | --- |
| `m4-style` | The file-based labs and `rig/checks`. Capture any recurrence of ATK-30 or ATK-32 during measurement. |
| `m3-term-guard` | ATK-25 and ATK-33 landed with the guard. Preserve the ATK-38 runner tests. |
| `m3-term-input` | Start Tasks 1 through 13a on a fresh branch after verifying the guard, ATK-68 gate, missing-start and missing-status cases and runner suites. Keep ATK-74 before Task 13. In Task 13a trace both ATK-32 drag cases, land the strict drag check and repair every demonstrated cause. Repair the iTerm2 batch background loss before the series. |
| Before Task 14, input landing or any labs work | Meet the [completion bar](../tmux-color-answers.md#completion-bar) on one clean revision of the original probe. Require 20 complete plain VM drags separately. The 20 full tmux VM runs can also prove that drag with every check intact. Each of five full tmux Orca groups needs a bounded release after four gates and evidence of simultaneous probes. Check all starts, reports, statuses, exits, replies and fences. |
| `m3-term-labs` | Require the landed input, the drag check and any drag fix, both series and still-valid proof after checking ancestry and the intervening diff. Retain diagnostics and the original probe revision. Complete ATK-69 in Task 0 before Task 1 Step 3 removes `publish = false`. Repeat the Windows checks in the unchanged thirteen-way migration. |
| `roadmap-acceptance` or `m2-first-release`, whichever comes first | ATK-30 and ATK-72 stay with the input owner, carried forward by the roadmap after input. Require demonstrated causes, failing then passing regressions, landed repairs, full proof for the ATK-30 repair and fresh loaded runs for any launch repair. ATK-32 is due at the same point, with its causes explained and repaired and a fresh 20 plain and 20 full tmux runs. Stop for a new decision on missing causes. |

Any recurrence stops affected work immediately. Keep the failure, reproduce
and repair it before a new series. Clean runs establish current behavior
only. Neither historical diagnosis holds Task 1 or the start of the series.

### Other tracked work

The outcome tasks ATK-2 through ATK-14 belong to MS-2 through MS-14,
respectively. MS-9 and MS-10 cover the two document milestones, MS-11
through MS-13 the layout, picker and input milestones, and MS-14 the
brain adoption. The gates below apply to the named slices within each
outcome. A prerequisite for a later adoption does not block independent
work on its milestone. ATK-15 and ATK-17 remain outside this roadmap.

| Milestone | Placement |
| --- | --- |
| MS-2 | `m2-first-release` verifies ATK-30, ATK-32 and ATK-72 closure and the landed ATK-69 fix and Windows evidence before ATK-18, ATK-19 and ATK-21, including on the early path. ATK-20 and ATK-22 are separate release workflow follow-ups. ATK-41 is a packaging follow-up without a gate. |
| MS-3 | ATK-38 landed with `m6-tasks-process`. The [terminal checks](#terminal-checks-before-the-next-slice) place ATK-68, ATK-72, ATK-30, ATK-74 and ATK-32 in `m3-term-input` and ATK-69 in `m3-term-labs`. ATK-30, ATK-72, ATK-32 and ATK-69 also block ATK-2. ATK-23, ATK-27, ATK-28, ATK-31, ATK-65, ATK-66, ATK-67, ATK-73, ATK-75, ATK-89 and ATK-90 are separate follow-ups. Use Python discovery for the fence tests. |
| MS-4 | ATK-35 and ATK-37 landed in `m4-style-corrections`. Keep their checks at the document, theme, width and picker boundaries. ATK-36 and ATK-76 remain separate follow-ups. |
| MS-5 | ATK-42 landed with `m5-charts-tables`. Pin that result or later in `m5-huckleberry-text-charts` and keep it through `m5-huckleberry-plots` and `m5-huckleberry-data-table`. Apply the [chart follow-up order](#chart-follow-ups) below. |
| MS-6 | ATK-29 landed with `m6-tasks-process`. ATK-34, ATK-39 and ATK-40 landed with `m6-tasks-reaping`. ATK-24 stays separate. Keep ATK-53, ATK-54 and ATK-55 together for triage of process evidence. They have no adoption gate. |
| MS-7 | `m7-pty-pane` owns ATK-50 before Task 3. `m7-pty-render` owns ATK-45 and ATK-47 before Task 1 and ATK-44 before Task 5 and any first release. ATK-46, ATK-48, ATK-49, ATK-51 and ATK-52 stay in the backlog without a milestone or a gate. |
| MS-9 | `m9a-document-open` landed with ATK-77 and ATK-82 (PX99). Repeat the copy checks in dif. Land ATK-86, ATK-87 and ATK-88 in the toolkit before `m9a-dif-documents`. Verify ATK-85 before strict log export in `m13-brain-documents`. See [document checks](#document-checks). |
| MS-14 | `m13-brain-pane` owns the Brain tracker cases BR-63 (immediate exit) and BR-64 (smallest screen). Check BR-65 when replacing the panel renderer. BR-61, BR-62, BR-66, BR-67 and BR-68 stay separate. |

Only the named slice assignments add requirements to those plans.
The other entries identify the relevant milestone for triage.

### Document checks

- For ATK-86 require native argument bytes in a real private tmux window
  on the exact pin. A test that bypasses tmux cannot prove the result.
  Review the token grammar and examples separately before implementing
  ATK-87 and ATK-88. The app checks all three repairs before adoption.
- ATK-85 covers both log-tail entry points. A valid split character alone
  must leave `is_lossy` false. A stray continuation at the cut or just
  after the split must set it. Keep strict export behind that repair.
- ATK-78 and ATK-79 belong together for table measurement triage.
  ATK-80 and ATK-81 stay separate. Address ATK-83 before the first app
  selecting log text and ATK-84 before the first direct `token_at` call.
  No planned app does either. Recheck these conditions if an adoption changes.

### Chart follow-ups

- `m3-term-labs` finishes the unchanged migration comparisons, including
  Windows CI, before measuring ▼ (U+25BC) and ◦ (U+25E6). Require one
  cell for each in all thirteen configurations before listing them.
  Recheck both at the `m5-huckleberry-text-charts` pin. The dependency
  already runs through terminal adoption, width and theme.

- Keep ATK-56 and ATK-63 as separate toolkit work after
  `m5-huckleberry-plots`, preferably in one change. Decide ATK-70
  after that adoption too. ATK-57 is due before the first use of
  free-text row labels in a browsed table. The planned day labels
  are fixed, so it blocks none of the current adoptions.
- ATK-43, ATK-59, ATK-60 and ATK-71 remain separate. Prefer ATK-64
  before `m2-first-release` without holding publication for it.

### Checking a new chart pin

The first app update to include ATK-56 or ATK-63 must identify the
approved change in [the roadmap](../specs/roadmap.md#behavior-that-changes-on-purpose).
Check the old and new toolkit revisions. Compare `summary --curve today`
and `summary --curve yesterday` with `tests/support/piped_output.py`.
Record both revisions and the exact changed cells. Check scale boundaries
if the new pin includes ATK-60. Hold any unapproved change for a decision
before adopting the pin. Keep all unrelated output byte-identical.

Compare the pre-update binary with a build that moves only the pin.
Then use that second binary as the baseline for the feature change,
which must still give `0 different`. Keep both comparisons. If a later
update is first to take a repair, apply these checks there instead.

In the app, after saving `BEFORE` and before any feature edits, use the
following for a Git update. Keep this one revision throughout the slice.

```sh
export ORIGINAL_BUILD="$BEFORE"
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
test "${#TOOLKIT_REV}" -eq 40 || exit 1
export TOOLKIT_REV
perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
grep '^avandar-tui-kit = ' Cargo.toml | grep -F "$TOOLKIT_REV" || exit 1
cargo build || exit 1
git diff -- Cargo.toml Cargo.lock
python3 tests/support/piped_output.py "$ORIGINAL_BUILD/huckleberry-cli" target/debug/huckleberry-cli
```

Require `0 different` or review the complete nonzero comparison against
the approved cells for each repair. A command error, a partial comparison
or any other difference stops adoption. Record the revision and preserve
the original build and report. Only after this check set the feature
baseline and resume the plan without fetching a second revision.

```sh
BEFORE="$(mktemp -d)" || exit 1
export BEFORE
cp target/debug/huckleberry-cli "$BEFORE/" || exit 1
```

### Packaging follow-up

For ATK-41 include unpublished rig members in the manifest check.
Remove duplicate homepage metadata consistently across the workspace,
preserve the repository URL and check every crate for warnings and the
workspace packaging dry run for success. If this lands before a crate
is added, omit `homepage.workspace = true` in that crate's template.
Keep the first release's approved checks and order unchanged.

## Brain checks

Start in a clean worktree on the slice's branch at the reviewed `origin/main`.
Keep the prepared branch. Run this check once, before the first edit. Stop
if the base moved or the working tree contains other changes.

```sh
git fetch origin || exit 1
test "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" || exit 1
test -z "$(git status --porcelain)" || exit 1
case "$(git branch --show-current)" in ''|main) exit 1 ;; esac
```

Use a dedicated Bash or zsh test shell. Repeat the following setup in each
new test shell so Cargo uses the worktree's own `target` and test settings.
Keep the checkout path free of spaces.

```sh
case "$PWD" in *' '*) exit 1 ;; esac
unset CARGO_TARGET_DIR
while IFS= read -r variable; do
  unset "$variable"
done < <(python3 -B -c 'import os
for key in os.environ:
    if key.startswith(("CLAUDE_", "CODEX_", "BRAIN_")):
        print(key)')
for tool in markdown-to-pdf rclone node python3 pi; do
  command -v "$tool" || exit 1
done
```

Use a fresh results directory per live run, outside the checkout.
The live checks need the native binaries. On an Apple silicon Mac with the
npm installation, the command on `PATH` may be a JavaScript wrapper.

```sh
RESULTS="$(mktemp -d)" || exit 1
SUPPORTED="$RESULTS/bin"
mkdir "$SUPPORTED" || exit 1
native_cli="$(command -v codex)" || exit 1
if ! file -L "$native_cli" | grep -q 'Mach-O'; then
  native_cli="$(npm root -g)/@openai/codex/node_modules/@openai/codex-darwin-arm64/vendor/aarch64-apple-darwin/bin/codex"
fi
test -x "$native_cli" && test -x "$(command -v claude)" || exit 1
ln -s "$(realpath "$(command -v claude)")" "$SUPPORTED/claude" || exit 1
ln -s "$(realpath "$native_cli")" "$SUPPORTED/codex" || exit 1
codesign --verify --strict "$(realpath "$SUPPORTED/claude")" || exit 1
"$SUPPORTED/claude" --version
"$SUPPORTED/codex" --version
pi --version
```

Check the two native versions against `tests/fixtures/m1/agent_build.py`
and pi against `MINIMUM_VERSION` in `src/agent/pi/probe.rs`. Keep the
results for verification. The live runners add the supported directory to
their own child processes. Leave the login shell and its settings alone.

The terminal upgrade landed in `5328e173`. Use the following rule for
every drawing change, including a file replacement. Apply the examples
to the current rendering calls. Where an example shows the inner text,
line or lines directly, retain the enclosing `screen_text` call and its
import. Preserve the final `screen_text::restore` for each frame. Keep
the conversion at the drawing boundary so the stored value is unchanged.
The pane plan names the conversions that move to the toolkit.

Before and after changing a view, run the checks for its current module
and the shared rendering cases from the prepared shell.

```sh
rg -n 'screen_text::|mod screen_surfaces' src
cargo test --locked --profile fast-test --lib -- screen_text::tests a_tab_keeps_its_column || exit 1
```

Require the frame, checklist, log browser and surface tests to run and
pass. When a drawer or dialog changes, migrate the matching fixtures in
`src/tui/app_brain/tests/screen_surfaces.rs` in the same change. Retain
the input containing a tab and the assertion about the next character.
When the view moves, run the equivalent test at the new location.

## Order

toolkit: 31 slices. dif: 10. huckleberry-cli: 19.
brain: 16.

| Wave | Slice | Repository | Needs |
| --- | --- | --- | --- |
| 1 | `m2-publish-ready` | toolkit | none |
| 1 | `brain-ratatui-030` | brain | none |
| 2 | `m3-lab-files` | toolkit | `m2-publish-ready` |
| 2 | `m6-tasks-core` | toolkit | `m2-publish-ready` |
| 3 | `m4-style` | toolkit | `m3-lab-files` |
| 3 | `m6-tasks-process` | toolkit | `m6-tasks-core` |
| 4 | `m3-term-guard` | toolkit | `m3-lab-files`, `m4-style` |
| 4 | `m4-style-corrections` | toolkit | `m4-style` |
| 4 | `m5-charts-series` | toolkit | `m4-style` |
| 4 | `m6-tasks-reaping` | toolkit | `m6-tasks-process` |
| 4 | `m7-pty-encoding` | toolkit | `m4-style` |
| 4 | `m10-layout` | toolkit | `m4-style` |
| 5 | `m3-term-input` | toolkit | `m3-term-guard` |
| 5 | `m5-charts-tables` | toolkit | `m5-charts-series` |
| 5 | `m9a-document-view` | toolkit | `m4-style`, `m4-style-corrections` |
| 6 | `m3-term-labs` | toolkit | `m3-term-input` |
| 6 | `m9a-document-open` | toolkit | `m9a-document-view` |
| 7 | `m3-dif-term` | dif | `m3-term-labs` |
| 7 | `m3-huckleberry-term` | huckleberry-cli | `m3-term-labs` |
| 7 | `m7-pty-pane` | toolkit | `m7-pty-encoding`, `m3-term-labs` |
| 8 | `m4-dif-theme` | dif | `m4-style`, `m3-dif-term`, `m4-style-corrections` |
| 8 | `m4-huckleberry-width` | huckleberry-cli | `m4-style`, `m3-huckleberry-term`, `m4-style-corrections` |
| 8 | `m7-pty-render` | toolkit | `m7-pty-pane` |
| 9 | `m4-huckleberry-theme` | huckleberry-cli | `m4-huckleberry-width` |
| 9 | `m6-dif-watchers` | dif | `m6-tasks-process`, `m4-dif-theme` |
| 9 | `m8-agent-core` | toolkit | `m7-pty-render` |
| 9 | `m10-keys` | toolkit | `m10-layout`, `m7-pty-render` |
| 9 | `m13-brain-guard` | brain | `brain-ratatui-030`, `m7-pty-render` |
| 10 | `m5-huckleberry-text-charts` | huckleberry-cli | `m5-charts-tables`, `m4-huckleberry-theme` |
| 10 | `m7-dif-panes` | dif | `m7-pty-render`, `m6-dif-watchers` |
| 10 | `m8-agent-control` | toolkit | `m8-agent-core`, `m10-keys` |
| 10 | `m10-command` | toolkit | `m10-keys` |
| 10 | `m13-brain-pane` | brain | `m13-brain-guard` |
| 11 | `m5-huckleberry-plots` | huckleberry-cli | `m5-huckleberry-text-charts`, `m5-charts-tables` |
| 11 | `m8-dif-agent` | dif | `m8-agent-control`, `m7-dif-panes` |
| 11 | `m10-widget-lab` | toolkit | `m10-command`, `m8-agent-control`, `m9a-document-open` |
| 11 | `m13-brain-agent-input` | brain | `m13-brain-pane`, `m8-agent-control` |
| 12 | `m5-huckleberry-data-table` | huckleberry-cli | `m5-huckleberry-plots` |
| 12 | `m9a-dif-documents` | dif | `m9a-document-open`, `m10-widget-lab`, `m8-dif-agent` |
| 12 | `m11-pick` | toolkit | `m10-widget-lab`, `m4-style-corrections` |
| 12 | `m13-brain-agent-control` | brain | `m13-brain-agent-input` |
| 13 | `m6-huckleberry-tasks` | huckleberry-cli | `m6-tasks-process`, `m5-huckleberry-data-table` |
| 13 | `m10-dif-commands` | dif | `m9a-dif-documents` |
| 13 | `m11-fuzzy-tree` | toolkit | `m11-pick` |
| 13 | `m13-brain-style` | brain | `m13-brain-agent-control` |
| 14 | `m9a-huckleberry-pager` | huckleberry-cli | `m9a-document-open`, `m6-huckleberry-tasks` |
| 14 | `m10-dif-layout` | dif | `m10-dif-commands` |
| 14 | `m12-fields` | toolkit | `m11-fuzzy-tree` |
| 14 | `m13-brain-layout` | brain | `m13-brain-style`, `m10-widget-lab` |
| 15 | `m10-huckleberry-keys` | huckleberry-cli | `m10-widget-lab`, `m9a-huckleberry-pager` |
| 15 | `m12-form` | toolkit | `m12-fields`, `m5-charts-tables`, `m6-tasks-process`, `m9a-document-open` |
| 15 | `m12-dif-confirm` | dif | `m12-fields`, `m10-dif-layout` |
| 15 | `m13-brain-commands` | brain | `m13-brain-layout` |
| 16 | `m9b-document-editing` | toolkit | `m9a-document-open`, `m12-form` |
| 16 | `m10-huckleberry-frame` | huckleberry-cli | `m10-huckleberry-keys` |
| 16 | `m13-brain-pickers` | brain | `m13-brain-commands`, `m11-fuzzy-tree` |
| 17 | `m11-huckleberry-menus` | huckleberry-cli | `m11-pick`, `m10-huckleberry-frame` |
| 17 | `m13-brain-tree` | brain | `m13-brain-pickers` |
| 18 | `m11-huckleberry-select` | huckleberry-cli | `m11-huckleberry-menus` |
| 18 | `m13-brain-inputs` | brain | `m13-brain-tree`, `m12-form` |
| 19 | `m11-huckleberry-listing` | huckleberry-cli | `m11-huckleberry-select` |
| 19 | `m13-brain-documents` | brain | `m13-brain-inputs`, `m9a-document-open` |
| 20 | `m12-huckleberry-fields` | huckleberry-cli | `m12-fields`, `m11-huckleberry-listing` |
| 20 | `m13-brain-background` | brain | `m13-brain-documents`, `m6-tasks-process`, `m6-tasks-reaping` |
| 21 | `m12-huckleberry-dials` | huckleberry-cli | `m12-huckleberry-fields` |
| 21 | `m13-brain-cleanup` | brain | `m13-brain-background` |
| 22 | `m12-huckleberry-forms` | huckleberry-cli | `m12-form`, `m12-huckleberry-dials` |
| 22 | `m13-brain-mouse` | brain | `m13-brain-cleanup` |
| 23 | `m12-huckleberry-prepared` | huckleberry-cli | `m12-huckleberry-forms` |
| 24 | `m4-huckleberry-background` | huckleberry-cli | `m12-huckleberry-prepared` |
| 25 | `roadmap-acceptance` | toolkit | `m9b-document-editing`, `m12-dif-confirm`, `m4-huckleberry-background`, `m13-brain-cleanup` |
| 26 | `m2-first-release` | toolkit | `roadmap-acceptance`, `m6-tasks-reaping`, `m7-pty-render` |
| 27 | `dif-published-crates` | dif | `m2-first-release`, `m12-dif-confirm` |
| 27 | `huckleberry-published-crates` | huckleberry-cli | `m2-first-release`, `m4-huckleberry-background` |
| 27 | `brain-published-crates` | brain | `m2-first-release`, `m13-brain-cleanup` |
| 28 | `roadmap-closeout` | toolkit | `dif-published-crates`, `huckleberry-published-crates`, `brain-published-crates` |

[`waves.json`](waves.json) is the same in a form a program can read: every slice,
the path and the needs of its plan, and the waves.

The waves show the earliest time each slice can start. `m2-first-release` may run
sooner, between two waves, only after `m6-tasks-reaping` and `m7-pty-render`
land and publishing is authorized. ATK-30, ATK-72, ATK-32 and ATK-69 still gate publication.
Only the acceptance edge can be lifted
for that release. The three
`*-published-crates` slices then wait for a release that has everything their app
uses.

## What waits for a person

The [roadmap](../specs/roadmap.md#steps-that-need-a-person) lists every step that
only a person can do, and each plan marks its own with **Needs a person**. Four
questions are open. The plans use a default for each and never treat it as an
answer:

| ID | Question | Until there is an answer | What it holds |
| --- | --- | --- | --- |
| A2 | Who publishes the crates, when, and with which credential | Nothing is published | `m2-first-release`, the three `*-published-crates` slices, and with them `roadmap-closeout` |
| B8 | How often huckleberry-cli's `main` may publish | Its slices land on `feat/toolkit` | Every push to its `main`, and no slice |
| U1 | Whether brain may see mouse drags | brain keeps the mouse setup it has | `m13-brain-mouse` only |
| U2 | Who opens the signed-in brain app after a launch change | Nobody has to | Nothing |

Each pull request of a dif slice also needs the maintainer's approval before it is
merged.
