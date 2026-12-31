# Plans

One implementation plan for each slice of the
[roadmap](../specs/roadmap.md#slices): 74 slices in four repositories, in
27 waves. The plan of a slice is the file with its name in this directory.

A slice whose plan is not here any more has landed. The change that finishes a
toolkit slice deletes its plan, and a docs change here deletes the plan of an app
slice once it has landed there. This page and `waves.json` are not edited for it.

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

3. Read "Before you start" and run its checks. A plan was written before the
   slices it builds on, so its table of assumptions says what to look for, how,
   and what to do if it is different. Correct the plan first, then the code.
4. Do the tasks in order. Each ends in a commit. Formatting, lints, docs and the
   feature checks run once, in the last task.
5. If another slice landed in the meantime, rebase onto it, keep both sets of
   table rows, regenerate the lockfile and run the last task's checks again.

A finding that needs a change in the toolkit goes back to the toolkit as a slice
of its own. An app never patches its pinned copy.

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

## Order

toolkit: 29 slices. dif: 10. huckleberry-cli: 19.
brain: 16.

| Wave | Slice | Repository | Needs |
| --- | --- | --- | --- |
| 1 | `m2-publish-ready` | toolkit | none |
| 1 | `brain-ratatui-030` | brain | none |
| 2 | `m3-lab-files` | toolkit | `m2-publish-ready` |
| 2 | `m4-style` | toolkit | `m2-publish-ready` |
| 2 | `m6-tasks-core` | toolkit | `m2-publish-ready` |
| 3 | `m3-term-guard` | toolkit | `m3-lab-files`, `m4-style` |
| 3 | `m5-charts-series` | toolkit | `m4-style` |
| 3 | `m6-tasks-process` | toolkit | `m6-tasks-core` |
| 3 | `m7-pty-encoding` | toolkit | `m4-style` |
| 3 | `m9a-document-view` | toolkit | `m4-style` |
| 3 | `m10-layout` | toolkit | `m4-style` |
| 4 | `m3-term-input` | toolkit | `m3-term-guard` |
| 4 | `m5-charts-tables` | toolkit | `m5-charts-series` |
| 4 | `m9a-document-open` | toolkit | `m9a-document-view` |
| 5 | `m3-term-labs` | toolkit | `m3-term-input` |
| 6 | `m3-dif-term` | dif | `m3-term-labs` |
| 6 | `m3-huckleberry-term` | huckleberry-cli | `m3-term-labs` |
| 6 | `m7-pty-pane` | toolkit | `m7-pty-encoding`, `m3-term-labs` |
| 7 | `m4-dif-theme` | dif | `m4-style`, `m3-dif-term` |
| 7 | `m4-huckleberry-width` | huckleberry-cli | `m4-style`, `m3-huckleberry-term` |
| 7 | `m7-pty-render` | toolkit | `m7-pty-pane` |
| 8 | `m4-huckleberry-theme` | huckleberry-cli | `m4-huckleberry-width` |
| 8 | `m6-dif-watchers` | dif | `m6-tasks-process`, `m4-dif-theme` |
| 8 | `m8-agent-core` | toolkit | `m7-pty-render` |
| 8 | `m10-keys` | toolkit | `m10-layout`, `m7-pty-render` |
| 8 | `m13-brain-guard` | brain | `brain-ratatui-030`, `m7-pty-render` |
| 9 | `m5-huckleberry-text-charts` | huckleberry-cli | `m5-charts-tables`, `m4-huckleberry-theme` |
| 9 | `m7-dif-panes` | dif | `m7-pty-render`, `m6-dif-watchers` |
| 9 | `m8-agent-control` | toolkit | `m8-agent-core`, `m10-keys` |
| 9 | `m10-command` | toolkit | `m10-keys` |
| 9 | `m13-brain-pane` | brain | `m13-brain-guard` |
| 10 | `m5-huckleberry-plots` | huckleberry-cli | `m5-huckleberry-text-charts` |
| 10 | `m8-dif-agent` | dif | `m8-agent-control`, `m7-dif-panes` |
| 10 | `m10-widget-lab` | toolkit | `m10-command`, `m8-agent-control`, `m9a-document-open` |
| 10 | `m13-brain-agent-input` | brain | `m13-brain-pane`, `m8-agent-control` |
| 11 | `m5-huckleberry-data-table` | huckleberry-cli | `m5-huckleberry-plots` |
| 11 | `m9a-dif-documents` | dif | `m9a-document-open`, `m10-widget-lab`, `m8-dif-agent` |
| 11 | `m11-pick` | toolkit | `m10-widget-lab` |
| 11 | `m13-brain-agent-control` | brain | `m13-brain-agent-input` |
| 12 | `m6-huckleberry-tasks` | huckleberry-cli | `m6-tasks-process`, `m5-huckleberry-data-table` |
| 12 | `m10-dif-commands` | dif | `m9a-dif-documents` |
| 12 | `m11-fuzzy-tree` | toolkit | `m11-pick` |
| 12 | `m13-brain-style` | brain | `m13-brain-agent-control` |
| 13 | `m9a-huckleberry-pager` | huckleberry-cli | `m9a-document-open`, `m6-huckleberry-tasks` |
| 13 | `m10-dif-layout` | dif | `m10-dif-commands` |
| 13 | `m12-fields` | toolkit | `m11-fuzzy-tree` |
| 13 | `m13-brain-layout` | brain | `m13-brain-style`, `m10-widget-lab` |
| 14 | `m10-huckleberry-keys` | huckleberry-cli | `m10-widget-lab`, `m9a-huckleberry-pager` |
| 14 | `m12-form` | toolkit | `m12-fields`, `m5-charts-tables`, `m6-tasks-process`, `m9a-document-open` |
| 14 | `m12-dif-confirm` | dif | `m12-fields`, `m10-dif-layout` |
| 14 | `m13-brain-commands` | brain | `m13-brain-layout` |
| 15 | `m9b-document-editing` | toolkit | `m9a-document-open`, `m12-form` |
| 15 | `m10-huckleberry-frame` | huckleberry-cli | `m10-huckleberry-keys` |
| 15 | `m13-brain-pickers` | brain | `m13-brain-commands`, `m11-fuzzy-tree` |
| 16 | `m11-huckleberry-menus` | huckleberry-cli | `m11-pick`, `m10-huckleberry-frame` |
| 16 | `m13-brain-tree` | brain | `m13-brain-pickers` |
| 17 | `m11-huckleberry-select` | huckleberry-cli | `m11-huckleberry-menus` |
| 17 | `m13-brain-inputs` | brain | `m13-brain-tree`, `m12-form` |
| 18 | `m11-huckleberry-listing` | huckleberry-cli | `m11-huckleberry-select` |
| 18 | `m13-brain-documents` | brain | `m13-brain-inputs`, `m9a-document-open` |
| 19 | `m12-huckleberry-fields` | huckleberry-cli | `m12-fields`, `m11-huckleberry-listing` |
| 19 | `m13-brain-background` | brain | `m13-brain-documents`, `m6-tasks-process` |
| 20 | `m12-huckleberry-dials` | huckleberry-cli | `m12-huckleberry-fields` |
| 20 | `m13-brain-cleanup` | brain | `m13-brain-background` |
| 21 | `m12-huckleberry-forms` | huckleberry-cli | `m12-form`, `m12-huckleberry-dials` |
| 21 | `m13-brain-mouse` | brain | `m13-brain-cleanup` |
| 22 | `m12-huckleberry-prepared` | huckleberry-cli | `m12-huckleberry-forms` |
| 23 | `m4-huckleberry-background` | huckleberry-cli | `m12-huckleberry-prepared` |
| 24 | `roadmap-acceptance` | toolkit | `m9b-document-editing`, `m12-dif-confirm`, `m4-huckleberry-background`, `m13-brain-cleanup` |
| 25 | `m2-first-release` | toolkit | `roadmap-acceptance` |
| 26 | `dif-published-crates` | dif | `m2-first-release`, `m12-dif-confirm` |
| 26 | `huckleberry-published-crates` | huckleberry-cli | `m2-first-release`, `m4-huckleberry-background` |
| 26 | `brain-published-crates` | brain | `m2-first-release`, `m13-brain-cleanup` |
| 27 | `roadmap-closeout` | toolkit | `dif-published-crates`, `huckleberry-published-crates`, `brain-published-crates` |

[`waves.json`](waves.json) is the same in a form a program can read: every slice,
the path and the needs of its plan, and the waves.

The waves show the earliest time each slice can start. `m2-first-release` may run
sooner, between two waves, if publishing is authorized sooner. The three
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
