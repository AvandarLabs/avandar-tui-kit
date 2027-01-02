# `roadmap-acceptance` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Acceptance items 1 to 8 are checked on one toolkit commit and recorded
in `docs/milestones.md`, and the seven crate specs are in `docs/archive/`.

**Architecture:** Every check reads one commit, `KIT`. CI already ran the layers
it can run on that commit, so this slice reads its result, runs the layers only a
machine with Orca and the iTerm2 virtual machine can run, and builds the three
apps from fresh clones moved to that commit. Then a script moves the specs and
rewrites every link to them.

**Tech Stack:** cargo, git, `gh`, `jq`, Node 22+, Python 3.10+, Orca, Tart, and two
scripts that are not committed.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, Integrated acceptance criteria](../specs/roadmap.md#integrated-acceptance-criteria),
items 1 to 8, and
[Behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose).

---

## Before you start

Before starting, require the [investigation checks](../tmux-color-answers.md#investigation-checks)
for ATK-30, ATK-72 and ATK-32. This deadline applies even if publication is
deferred. If release came first, verify the evidence still holds. Stop
for a new decision if a cause is unexplained.

This slice needs `m9b-document-editing`, `m12-dif-confirm`,
`m4-huckleberry-background` and `m13-brain-cleanup`. Run the
[toolkit checks](README.md#toolkit-checks) on the prepared branch, then
check which plans remain:

```sh
ls docs/plans
```

Expected: `README.md`, `waves.json`, `roadmap-acceptance.md`, `m2-first-release.md`,
the three `*-published-crates.md`, `roadmap-closeout.md`, and `m13-brain-mouse.md`
if the maintainer has not decided about it. `m2-first-release.md` is gone if that
slice ran early. Any other plan is a slice that did not land: stop and name it.

**Needs a machine, not a person.** Task 3 needs a Mac with Orca running and the
`tuikit-macos` virtual machine from [`../testing.md`](../testing.md), section 6.
Nothing here publishes, and nothing is pushed to an app.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| Every lab has a file for each driver | `ls rig/xterm/src/labs/*.mjs rig/orca/labs/*.mjs rig/iterm2/driver/labs/*.py` lists `capability_probe`, `document_lab`, `mouse_lab`, `pane_lab`, `term_lab` and `widget_lab` three times | A lab that is missing for a driver was not proved there. Stop and name it. |
| CI runs every lab file, in every tmux configuration it names | `grep -c run_labs.mjs .github/workflows/ci.yml` prints 7 | Read which jobs run it, and run by hand what no job runs |
| The Summary table of `docs/milestones.md` has six columns and one row per milestone | `grep -c '^. [0-9]' docs/milestones.md` | Add the column of Task 5 to the rows it has |
| Each app names the toolkit once, with a `rev` | `grep -rn 'avandar-tui-kit = ' --include=Cargo.toml` in its clone | Change every place in Task 4, Step 2 |
| huckleberry-cli's slices are on `feat/toolkit` | `gh api repos/jpsyx/huckleberry-cli/branches/feat%2Ftoolkit --jq .name` | It was merged: use `main` in Task 4 |

## Interfaces

### Consumes

- The commit at the tip of `main`, called `KIT` below, with a green CI run.
- The tip of each app: `develop` in `AvandarLabs/avandar`, `feat/toolkit` in
  `jpsyx/huckleberry-cli`, `main` in `jpsyx/brain`.

### Produces

`docs/milestones.md` with two things that `roadmap-closeout` changes later, word
for word as Task 5 writes them:

- A section `## Acceptance` whose table has the columns `#`, `What was checked`,
  `Shown by` and `Result`. Row 9 is open.
- A last column `State` in the table under `## Summary`.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `docs/milestones.md` | Change | The state of each milestone, the record of items 1 to 8, and where the specs are |
| `docs/archive/avandar-tui-{agent,charts,document,pty,tasks,term,widgets}.md` | Moved from `docs/specs/` | Unchanged except for their links |
| Every page that links to one of them | Change | The links |
| `docs/plans/roadmap-acceptance.md` | Delete | This plan |

## Rules for this slice

- Documentation only. A check that fails is a defect of the slice that promised
  it: fix it in a change of its own, in the repository it belongs to, let it land,
  take the new tip as `KIT`, and run every check again that reads what changed.
- One `KIT` for everything that is recorded. Evidence from two commits is not
  evidence that they work together.
- Record what ran. A layer that could not run is written down as not run, with the
  reason, and its item does not hold.
- The clones of the apps are temporary. Their changed manifests are never pushed.

## Tasks

### Task 1: The commit, and what CI showed on it (items 1, 3, 4 and 5)

**Files:** none.

- [ ] **Step 1: Take the commit**

```sh
git fetch origin main
test "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" || exit 1
export KIT="$(git rev-parse HEAD)"
export EVIDENCE="$(mktemp -d)"
run="$(gh run list --workflow ci.yml --commit "$KIT" --event push --branch main --limit 1 --json databaseId --jq '.[0].databaseId')"
gh run view "$run" --json conclusion,jobs --jq '.conclusion, (.jobs[] | "\(.name): \(.conclusion)")'
```

Expected: `success`, then `Linux: success`, `macOS: success` and
`Windows: success`. Keep the shell: later steps use `KIT`, `EVIDENCE` and `run`.
Write the three values down.

That one run has:

| Item | What CI ran |
| --- | --- |
| 1 | Every crate packaged together, on macOS |
| 3 | Every feature alone, none and all, for every crate, on three platforms, and the build and tests at Rust 1.88 |
| 4 | Every lab in xterm.js on three platforms, and in stock and full tmux on Linux and macOS |
| 5 | The tests below, on three platforms |

- [ ] **Step 2: Check terminal modes, processes, task cancellation and pane output**

A test that is skipped or renamed also leaves a run green, so look for them by
name.

```sh
gh run view "$run" --log > "$EVIDENCE/ci.log"
for job in Linux macOS Windows; do
  awk -F '\t' -v job="$job" '$1 == job' "$EVIDENCE/ci.log" > "$EVIDENCE/ci-$job.log"
done
while read -r where test; do
  case "$where" in
    every) jobs='Linux macOS Windows' ;;
    unix) jobs='Linux macOS' ;;
    linux) jobs='Linux' ;;
    macos) jobs='macOS' ;;
    windows) jobs='Windows' ;;
  esac
  for job in $(echo "$jobs"); do
    grep -qE "test (.*::)?$test \.\.\. ok" "$EVIDENCE/ci-$job.log" || echo "MISSING $job $test"
  done
done <<'EOF'
every a_shutdown_ends_both
every a_drop_and_a_close_end_both
every a_kill_is_repeated
every a_second_call_starts_again
every what_is_still_there_at_the_end_is_named
every an_unclear_answer_never_makes_an_ended_child_run_again
every the_observer_finishes_what_was_let_go
every the_childs_own_end_is_seen_while_a_grandchild_holds_its_stream
every ending_the_group_ends_the_child_and_the_grandchild
every a_survivor_is_an_error_until_another_kill_ends_it
every a_cleanup_that_came_back_incomplete_succeeds_when_asked_again
every what_a_drop_could_not_prove_the_reaper_does
linux lister_rejects_hidden_users_with_same_owner_init
every abandoned_async_run_skips_extra_stream_wait
unix abandoned_runs_collect_once_when_listing_is_unavailable
unix a_live_owner_or_conflicting_evidence_keeps_retries
unix macos_signal_requires_an_independent_recheck
every average_dots_follow_exact_boundaries
every a_marker_above_the_line_raises_the_axis
every a_dashed_point_that_stands_alone_is_drawn_at_every_size
every a_chart_draws_with_the_umbrella_theme
every a_document_draws_with_the_umbrella_theme
every the_widget_draws_its_lines_at_every_size
every a_second_query_works_when_the_first_never_gets_an_answer
every a_character_is_covered_exactly_when_it_was_measured_as_one_cell
every near_black_bands_meet_contrast
every drawn_flag_owns_one_range
every portable_rows_match_the_seeded_reference
every the_document_widens_only_the_final_copy
every whole_records_keep_an_empty_first_column
every only_a_selected_source_header_is_copied
every a_hidden_header_does_not_open_its_file
every the_logical_cursor_names_a_target_before_layout
every a_selection_in_a_log_stays_on_its_text_while_old_lines_go
every log_copies_use_the_last_layout_and_snap_once
every chart_cells_follow_graphemes
every layout_cells_follow_graphemes
every document_cells_follow_graphemes
unix a_slow_reader_gets_the_whole_usage_text_and_the_usage_status
every runner_script_starts_no_child_that_runs_beside_its_writes
every a_kill_ends_the_child_and_what_it_started
every a_drop_ends_the_child_and_what_it_started
every a_dropped_runtime_ends_the_processes_its_futures_hold
every a_drop_needs_no_free_blocking_thread
every a_timeout_needs_no_free_blocking_thread
every a_run_whose_task_was_discarded_is_cancelled_before_its_driver_goes
every no_line_comes_after_the_report_that_says_settled
every a_drop_waits_for_all_work_that_notices
every cancelling_a_finished_result_runs_its_panic_hook_here
every a_replacement_keeps_one_cell_at_every_byte_split
every a_narrower_screen_empties_a_cut_wide_character_and_stays_usable
every a_shrink_keeps_a_split_command_and_origin_relative_positioning
every a_shrink_without_a_cut_keeps_both_edges_and_saved_cursors
every a_copy_reads_the_replacement_and_the_next_column
every after_a_failed_shutdown_only_another_shutdown_helps
every a_shutdown_ends_the_agent_and_what_it_started
unix a_child_that_ignores_both_signals_is_killed
macos a_survivor_of_another_user_is_not_an_empty_group
macos a_survivor_of_another_user_is_an_incomplete_cleanup
windows a_grandchild_started_at_once_is_always_held
windows a_grandchild_started_at_once_is_always_held_on_a_busy_machine
every a_grandchild_that_outlives_the_child_is_counted_and_ended
every a_kill_ends_the_child_and_its_grandchild
every a_shutdown_that_ran_out_of_time_can_be_called_again
windows a_killed_app_takes_its_job_with_it
windows a_shutdown_ends_the_shell_of_a_shim_and_the_agent_below_it
EOF
```

Expected: no `MISSING` line.

- [ ] **Step 3: See that every lab ran in every configuration CI has**

```sh
grep -oE '==> [a-z_]+ [a-z0-9-]+ \([a-z]+, tmux [a-z]+\)' "$EVIDENCE/ci.log" | sort -u > "$EVIDENCE/ci-labs.txt"
grep -c . "$EVIDENCE/ci-labs.txt"
cut -d ' ' -f 2 "$EVIDENCE/ci-labs.txt" | sort | uniq -c
```

Expected: `42`, then the six labs with 7 each: alone, in stock and in full tmux on
Linux and on macOS, and alone on Windows. The job is green, so each of them
passed.

### Task 2: What an app compiles (items 1 and 2)

**Files:** none.

- [ ] **Step 1: Every crate can be published**

```sh
cargo metadata --no-deps --format-version 1 \
  | jq -r '.packages[] | select(.publish == []) | .name'
cargo publish --workspace --dry-run 2>&1 | tee "$EVIDENCE/package.log" | grep -c 'aborting upload due to dry run'
```

Expected: `rig-checks` alone, which holds the tests of the rig, then `9`: the
eight crates and the umbrella.

- [ ] **Step 2: One feature brings one crate's dependencies**

```sh
set -o pipefail
list_packages() {
  cargo tree --locked --quiet -p avandar-tui-kit --no-default-features --features "$1" \
    --edges normal --target all --prefix none | cut -d ' ' -f 1 | sort -u
}
for feature in charts document; do
  cargo test --locked -p avandar-tui-kit --no-default-features \
    --features "$feature" --test "$feature" || exit 1
  list_packages "$feature" > "$EVIDENCE/$feature.txt" || exit 1
  grep -x avandar-tui-widgets "$EVIDENCE/$feature.txt" || exit 1
  if grep -xE 'vt100|vte|portable-pty|pulldown-cmark|tokio|clap|clap_builder' "$EVIDENCE/$feature.txt"; then
    exit 1
  fi
done
list_packages mouse > "$EVIDENCE/mouse.txt" || exit 1
if grep -xE 'vt100|vte|portable-pty' "$EVIDENCE/mouse.txt"; then exit 1; fi
grep -c . "$EVIDENCE"/{charts,document,mouse}.txt
```

Require both umbrella drawing tests to pass using the theme they
re-export. Expect two widget matches, no excluded packages and three
counts. The document parser requires `markdown`.

- [ ] **Step 3: See that the check can fail**

Run: `list_packages full | grep -xE 'vt100|vte|portable-pty|pulldown-cmark|tokio|clap|clap_builder'`

Expected: seven lines. If it prints none, the names in Step 2 are out of date and
that step proved nothing.

### Task 3: The layers CI cannot run (items 4 and 5)

**Files:** none.

Check the ATK-34 record for the Linux lister test before the repair,
bounded keepers and no claim of success on abandonment. Require the
macOS `EPERM` and live-member recheck cases, excluded signal outcomes,
and both real other-user cases in the hosted macOS job. Confirm the
async look-count test catches the changed argument (ATK-39) and only
the first sentence of the stream flag comment changed (ATK-40).
Review the ATK-35 ratios and ATK-37 scaling and source-range
results. Require the independent three-cell U+0644 U+0627 X checks in
charts, layout and document viewing. Preserve the completed ATK-38
evidence from `m6-tasks-process` (all 4,000 loaded invocations gave
the intended status) and the two runner checks above. A slow-reader
fixture checks complete usage text and status 2. The live lab checks
below are separate.

Check ATK-42 against the toolkit and the daily summary in the adopting
app. With 10, 8, 6, 8 in five plot rows, expect 10.0 on the first row,
8.0 and the dots on the second. Require the integer comparison across
exact boundaries and their neighbors, unchanged piped bytes for the
correction, and measured screen marks and legend in the stripe panel.
Verify that the unchanged probe migration passed first, including
Windows CI. Check the subsequent U+25BC and U+25E6 measurements at
the text-chart pin. Each must be one cell in all thirteen answers.
Check the same pin through plots and table adoption. After a jump
to the last column at 20 cells, widening to 200 keeps that column
alone until a move left reveals its neighbor. For ATK-56 and ATK-63,
check the first pin that includes each change against the approved
curve differences. Require a separate zero-difference comparison for
the feature. Keep deferred repairs separate from adoption evidence.

Check the pane evidence by task. For ATK-50 require marker-free error
formatting with retrievable sources. Check Linux visibility, the failed
size notification followed by one successful retry and P6 cursor and
history output in X, T, I and W. For ATK-45 and ATK-47 compare copies and
rendered cells after height changes on both grids and at real line ends.
For ATK-44 require the line drawing and bounded repeat test at every byte
split and the three limits in `docs/pty.md`. Require the Brain adoption's
delayed-observer and tiny-screen results (BR-63 and BR-64), including
continued input and the panel and reply text at two columns.

Check the MS-3 record against `KIT`. Require separate demonstrated causes
for the Orca OSC 11 loss, iTerm2 OSC 4 exhaustion and ATK-72 launch
damage, regressions that failed and now pass, and landed repairs. Verify
the [full proof](../tmux-color-answers.md#completion-bar) on the repaired
ATK-30 revision and fresh loaded evidence after any launch repair.
Check ancestry and inspect changes since the proof. If repairs followed
migration, retain both the pre-move and repaired results.

Verify the original probe ran after the VM batch background repair, the strict
drag check and every drag fix, and before input Task 14, landing and labs. For each of five
Orca quartets require unique live participants, four complete gates,
one bounded release with `max(ready) <= release < min(end)` and evidence
of actual simultaneous work. Verify own command start, complete report,
zero status and terminal exit. Keep the two negative ATK-72 cases and
ATK-68 reply tests. All 40 full tmux comparisons must match unchanged
baselines with OSC 11 answers. For each of 20 consecutive serial VM runs
check two matched OSC 4 replies before and one after each write in all
three forms.

For ATK-32 require an explanation of each recorded failure, a failing then
passing regression and a landed repair for each distinct cause, and a fresh 20
consecutive complete VM passes each in plain and full tmux on the repaired
revision. Stop for a new decision if a failure is unexplained. Check ordered press,
held motion and release at the expected cells in one step. Only the
same qualifying full series may do double duty. Check ATK-74 before
Task 13 and the two clipboard settings on consecutive launches. A frozen
initial frame must fail both drained and copied looks in live and saved
evidence. Confirm ATK-69 before enabling publication of the crate and
the Windows results for successive guards, initial raw mode and a late
retry in the unchanged thirteen-way migration. Stop on any recurrence
or invalidated evidence and repeat affected proof after repair.

Save fresh evidence for
`KIT` below. Use a subshell for each block so a failing pipe stops the
block without losing the evidence directory variable. Stop at any failure.

- [ ] **Step 1: Orca, alone and in tmux**

```sh
(
  set -eo pipefail
  node --test "rig/orca/test/*.test.mjs"
  ./rig/orca/run.sh mouse_lab keyboard -- --query-modes > "$EVIDENCE/orca-mouse_lab.json"
  ./rig/orca/run.sh pane_lab all > "$EVIDENCE/orca-pane_lab.json"
  for lab in term_lab widget_lab document_lab; do
    ./rig/orca/run.sh "$lab" all > "$EVIDENCE/orca-$lab.json"
    for configuration in stock full; do
      ./rig/orca/run.sh --tmux "$configuration" "$lab" all \
        > "$EVIDENCE/orca-$configuration-$lab.json"
    done
  done
  ./rig/orca/run.sh capability_probe | tee "$EVIDENCE/orca.jsonl" \
    | node rig/xterm/src/expected_compare.mjs - rig/expected/orca.json
  for configuration in stock full; do
    ./rig/orca/run.sh --tmux "$configuration" capability_probe \
      | tee "$EVIDENCE/orca-tmux-$configuration.jsonl" \
      | node rig/xterm/src/expected_compare.mjs - rig/expected/orca-tmux.json
  done
)
```

Require three matches against the two Orca baselines. The mouse keyboard
scenario and pane scenarios run directly in Orca. Their tmux coverage
comes from xterm.js and iTerm2. Confirm every background terminal closes.

- [ ] **Step 2: iTerm2, alone and in tmux**

```sh
(
  set -eo pipefail
  python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
  for lab in mouse_lab term_lab pane_lab widget_lab document_lab; do
    ./rig/iterm2/run.sh "$lab" > "$EVIDENCE/iterm2-$lab.json"
    for configuration in stock full; do
      ./rig/iterm2/run.sh "$lab" --tmux "$configuration" \
        > "$EVIDENCE/iterm2-$configuration-$lab.json"
    done
  done
  ./rig/iterm2/run.sh capability_probe | tee "$EVIDENCE/iterm2.json" \
    | node rig/xterm/src/expected_compare.mjs - rig/expected/iterm2.json
  for configuration in stock full cc-full; do
    baseline="$configuration"
    if [ "$configuration" = cc-full ]; then baseline=cc; fi
    ./rig/iterm2/run.sh capability_probe --tmux "$configuration" \
      | tee "$EVIDENCE/iterm2-tmux-$configuration.json" \
      | node rig/xterm/src/expected_compare.mjs - "rig/expected/iterm2-tmux-$baseline.json"
  done
)
```

Require all 15 lab runs and four comparisons to pass inside the VM.
The iTerm2 driver defaults to `mouse` for `mouse_lab`. The other labs
use `all`, which requires every included scenario to support that mode.

- [ ] **Step 3: Each way to end a lab was among them**

The scenarios that end a program and then read the terminal's modes are part of
`all`, so the runs above had them. See that none was left out:

```sh
npm --prefix rig/xterm ci
node --input-type=module -e "
  import { loadLabs } from './rig/xterm/src/lab_registry.mjs';
  for (const { name, scenarios } of await loadLabs())
    for (const [id, { summary, isInAll, tmux, platforms }] of Object.entries(scenarios))
      if (/mode|panic|exit|behind|undoes/i.test(summary))
        console.log(isInAll ? 'in all ' : 'NOT IN ', name, id, tmux.join(), platforms.join());
"
```

Expected: only lines with `in all`, every one with `none,stock,full` and three
platforms except the two of the pane's processes, `p11` and `p12`, which need no
tmux. Among them are:

| Ends with | Scenarios |
| --- | --- |
| A clean exit | `mouse_lab x1`, `term_lab exit-clean`, `pane_lab p10`, `widget_lab quit`, `document_lab exits` |
| An error | `term_lab exit-error`, `term_lab setup-fails`, `document_lab exits` |
| A panic | `mouse_lab x2`, `term_lab exit-panic`, `term_lab panic-background`, `term_lab panic-other-thread`, `pane_lab p10`, `widget_lab panic`, `capability_probe panic`, `document_lab exits` |

### Task 4: The three apps on this commit (items 6, 7 and 8)

**Files:** none.

- [ ] **Step 1: Clone them**

```sh
export APPS="$(mktemp -d)"
git clone --quiet --depth 1 --branch develop https://github.com/AvandarLabs/avandar "$APPS/avandar"
git clone --quiet --depth 1 --branch feat/toolkit https://github.com/jpsyx/huckleberry-cli "$APPS/huckleberry-cli"
git clone --quiet --depth 1 --branch main https://github.com/jpsyx/brain "$APPS/brain"
for app in avandar huckleberry-cli brain; do echo "$app $(git -C "$APPS/$app" rev-parse HEAD)"; done
```

Expected: three commits. Write them down.

- [ ] **Step 2: Move each to `KIT`**

Each app pins the toolkit commit its last slice needed, and those differ. This
shows that one commit serves all three.

```sh
for app in avandar/apps/difit-wrapper huckleberry-cli brain; do
  (
    cd "$APPS/$app"
    perl -pi -e 's/(avandar-tui-kit(?:\.git)?".*\brev = )"[0-9a-f]{40}"/$1"$ENV{KIT}"/' Cargo.toml
    cargo metadata --format-version 1 > /dev/null
    git diff --stat -- Cargo.toml
    cargo metadata --locked --format-version 1 \
      | jq -r '[.packages[] | select(.name | startswith("avandar-tui-") or . == "ratatui-mouse") | .source] | unique[]'
  )
done
```

Expected: one changed `Cargo.toml` per app, or none where it pins `KIT` already,
and one source line per app, ending with `#` and `KIT`. Two lines mean that an
app has a second pin: find it with `cargo tree -i ratatui-mouse`.

- [ ] **Step 3: Test each one**

`CLAUDE_*`, `CODEX_HOME` and `BRAIN_*` variables of the shell reach brain's
tests, and a slow shell profile reaches dif's, so both are kept out.

```sh
export EMPTY="$(mktemp -d)"
(cd "$APPS/avandar/apps/difit-wrapper" && ZDOTDIR="$EMPTY" cargo test --locked -- --test-threads=1) \
  > "$EVIDENCE/dif.log" 2>&1 || echo "FAILED dif"
(cd "$APPS/huckleberry-cli" && cargo test --locked) \
  > "$EVIDENCE/huckleberry-cli.log" 2>&1 || echo "FAILED huckleberry-cli"
(cd "$APPS/huckleberry-cli" && python3 tests/support/interactive_pty.py --scenario all) \
  > "$EVIDENCE/huckleberry-cli-pty.log" 2>&1 || echo "FAILED huckleberry-cli journeys"
(
  unset $(env | sed -nE 's/^((CLAUDE|BRAIN)_[A-Z0-9_]*|CODEX_HOME)=.*/\1/p')
  cd "$APPS/brain" && cargo test --locked --profile fast-test
) > "$EVIDENCE/brain.log" 2>&1 || echo "FAILED brain"
grep -hE '^test result' "$EVIDENCE"/{dif,huckleberry-cli,brain}.log | sort | uniq -c
```

Expected: no `FAILED` line, and every result is `ok` with 0 failed. brain's suite
has the guards on its architecture, so they pass with it.

- [ ] **Step 4: No copy of a replaced module is left**

Every file an adoption deleted, from the plans of the app slices and the
[inventory](../inventory/README.md):

```sh
while read -r app file; do
  [ ! -e "$APPS/$app/$file" ] || echo "STILL THERE $app $file"
done <<'EOF'
avandar/apps/difit-wrapper src/inject/dispatcher.rs
avandar/apps/difit-wrapper src/inject/reply_watcher.rs
avandar/apps/difit-wrapper src/pty_pane.rs
avandar/apps/difit-wrapper src/session.rs
avandar/apps/difit-wrapper src/tui/app/diff_settlement.rs
avandar/apps/difit-wrapper src/tui/draw_help.rs
avandar/apps/difit-wrapper src/tui/draw_palette.rs
avandar/apps/difit-wrapper src/tui/keymap.rs
avandar/apps/difit-wrapper src/tui/markdown/inline.rs
avandar/apps/difit-wrapper src/tui/markdown/mod.rs
avandar/apps/difit-wrapper src/tui/markdown/table.rs
avandar/apps/difit-wrapper src/tui/modal_layout.rs
avandar/apps/difit-wrapper src/tui/palette.rs
avandar/apps/difit-wrapper src/tui/start_review/draw.rs
avandar/apps/difit-wrapper src/tui/start_review/keys.rs
avandar/apps/difit-wrapper src/tui/start_review/modal.rs
avandar/apps/difit-wrapper src/tui/startup/llm_command.rs
avandar/apps/difit-wrapper src/tui/vim.rs
huckleberry-cli src/commands/prepared/forms.rs
huckleberry-cli src/listing/layout.rs
huckleberry-cli src/listing/model.rs
huckleberry-cli src/listing/state.rs
huckleberry-cli src/prompt/dial/draw.rs
huckleberry-cli src/prompt/dial/model.rs
huckleberry-cli src/prompt/dial/terminal.rs
huckleberry-cli src/prompt/dial/volume.rs
huckleberry-cli src/prompt/dial/wheel.rs
huckleberry-cli src/prompt/flow/fields.rs
huckleberry-cli src/prompt/flow/listing.rs
huckleberry-cli src/prompt/flow/model.rs
huckleberry-cli src/prompt/flow/view.rs
huckleberry-cli src/prompt/flow/volume.rs
huckleberry-cli src/prompt/question.rs
huckleberry-cli src/prompt/secret.rs
huckleberry-cli src/prompt/select/draw.rs
huckleberry-cli src/prompt/select/model.rs
huckleberry-cli src/prompt/select/question.rs
huckleberry-cli src/prompt/text.rs
huckleberry-cli src/render/summary/comparison/axis.rs
huckleberry-cli src/render/summary/comparison/plot.rs
huckleberry-cli src/tui/forms.rs
huckleberry-cli src/tui/version_task.rs
brain src/agent/claude/session_registry.rs
brain src/agent/claude/transcript.rs
brain src/agent/codex/sessions.rs
brain src/agent/codex/sessions/tests.rs
brain src/agent/controller/exit.rs
brain src/agent/input.rs
brain src/agent/pi/sessions.rs
brain src/agent/pi/sessions/tests.rs
brain src/confirm.rs
brain src/picker/filter.rs
brain src/picker/haystack.rs
brain src/picker/nav.rs
brain src/picker/view.rs
brain src/pty_pane.rs
brain src/pty_pane/shutdown.rs
brain src/pty_pane/shutdown_tests.rs
brain src/pty_pane/tests.rs
brain src/render/oklab.rs
brain src/tasks/shortcuts/table.rs
brain src/tree/build.rs
brain src/tree/siblings.rs
brain src/tui/app_brain/launch/arrival.rs
brain src/tui/draw/error.rs
brain src/tui/draw/layout.rs
brain src/tui/draw_assignee.rs
brain src/tui/draw_help.rs
brain src/tui/draw_modals/capture_note.rs
brain src/tui/draw_modals/manual_session_rename.rs
brain src/tui/draw_modals/session_close.rs
brain src/tui/draw_modals/session_rename.rs
brain src/tui/draw_palette.rs
brain src/tui/palette/model.rs
brain src/tui/palette/model_tests.rs
brain src/tui/tests/input_wrap.rs
brain src/tui/tests/keymap_sections/alternate_scroll.rs
brain src/tui/tests/keymap_sections/brain_tab_cycles_and_links.rs
brain src/tui/tests/keymap_sections/brain_tab_selection.rs
brain src/tui/tests/keymap_sections/count_entry.rs
brain src/tui/tests/keymap_sections/count_lifecycle.rs
brain src/tui/tests/keymap_sections/empty_search.rs
brain src/tui/tests/keymap_sections/link_and_task_removal.rs
brain src/tui/tests/keymap_sections/palette_and_quit.rs
brain src/tui/tests/keymap_sections/search_command_delegation.rs
brain src/tui/tests/keymap_sections/search_exit_controls.rs
brain src/tui/tests/keymap_sections/search_input.rs
brain src/tui/tests/keymap_sections/view_shortcuts.rs
brain src/tui/tests/keymap_support.rs
brain src/tui/tests/palette_sections/row_numbering.rs
brain src/tui/tests/render_routing.rs
brain tests/clipboard.rs
brain tests/tui_overlay_architecture.rs
EOF
```

Expected: no line.

A copy can also survive under another name, so look for what the modules did:

```sh
(
  cd "$APPS/avandar/apps/difit-wrapper"
  grep -nE '^(vt100|tui-term|pulldown-cmark|ratatui-mouse|unicode-width|base64)\b' Cargo.toml
  grep -rnE 'enable_raw_mode|EnterAlternateScreen|EnableMouseCapture|set_hook|crossterm::event::(poll|read)\b|vt100::|openpty|Color::Rgb|pbcopy' \
    src --include='*.rs' --exclude='*_tests.rs'
)
(
  cd "$APPS/huckleberry-cli"
  grep -rnE 'enable_raw_mode|AlternateScreen|event::(read|poll)|set_hook|ratatui::(init|restore)' src tests
  grep -rnE 'struct (Wheel|Question|QuestionChoice|FormState|FormSession|PreparedForm|MenuState|SelectState|ListingState|TextFieldState|VersionTask)\b' src
  grep -rnE 'painted_to_lines|for_screen' src tests
)
(
  cd "$APPS/brain"
  git grep -nE 'PtyPane|pty_pane|WorkerLane|ConfirmIntent|wrap_input|prompt_masked_input|oklab::' -- src tests ':!tests/fixtures'
  git grep -nE 'tui_tree_widget|nucleo|tui_term' -- src
  git grep -nE 'AlternateScreen|BracketedPaste|KeyboardEnhancementFlags|\]52;' -- src ':!src/**/tests*'
  grep -nE '^(nucleo-matcher|tui-tree-widget|tui-term) ' Cargo.toml
)
echo searched
```

Expected: `searched` and nothing else.

- [ ] **Step 5: The bugs and the changes on purpose have their tests**

One or more lines per bug that brain's [inventory](../inventory/brain.md) lists
(item 7), and per row of "Behavior that changes on purpose" (item 8).
Check the original failure for each repair. For preserved behavior,
including the table's left edge, require the same result before and
after the switch. Use the pin comparisons above for later chart repairs.
Check that the exact dif adoption pin included ATK-86 through ATK-88
and the separately reviewed token rules. Require a real private tmux
window with native argument bytes, including a non-UTF-8 argument ending
in a semicolon. Check the brain pin for ATK-85 in both log-tail entry
points. A valid character split alone leaves `is_lossy` false and a
stray continuation at the cut or after the split sets it. Verify those
tests still pass on `KIT`.

```sh
tmux -V || exit 1
cargo test --locked -p avandar-tui-document --all-features --test log_tail --test targets || exit 1
cargo test --locked -p avandar-tui-document --test tmux_window -- --nocapture > "$EVIDENCE/tmux-window.log" 2>&1 || exit 1
grep -F 'an_editor_in_a_tmux_window_gets_its_arguments_unchanged ... ok' "$EVIDENCE/tmux-window.log" || exit 1
if grep -i 'skipped:' "$EVIDENCE/tmux-window.log"; then exit 1; fi
```

Inspect the actual byte assertions and require the ATK-86 case to
have run. The brain opener test checks routing to a stand-in. The
macOS Finder behavior does not establish Windows file selection.
Require `a_path_is_not_revealed` in Windows CI. Windows reveal remains
`Unsupported` until its separate proof succeeds and the spec changes.

For ATK-77 and ATK-82, check that dif's table-copy test below includes
`check_stacked_copies` with real mouse events. Require both drag directions,
a triple click on one record and the leading tab on a later record. Under
PX99 the full stack selects the body, while the full grid and a range
crossing the header from earlier text include that header once.

```sh
while read -r app test; do
  grep -qE "^test (.*::)?$test \.\.\. ok" "$EVIDENCE/$app.log" || echo "MISSING $app $test"
done <<'EOF'
dif the_status_line_names_a_background_thread_that_failed_and_reports_one_without_a_name
dif a_panic_on_another_thread_keeps_the_screen_and_repaints_it
dif the_palette_follows_the_background_the_terminal_names
dif the_first_frame_waits_200_ms_and_a_late_answer_replaces_the_unknown_palette
dif no_color_asks_nothing_and_uses_modifiers_only
dif no_frame_has_a_color_when_colors_are_off
dif a_document_keeps_its_borders_straight_on_a_terminal
dif leaving_waits_two_seconds_for_a_git_call_that_hangs
dif leaving_waits_two_seconds_for_a_github_pass_that_hangs
dif the_terminal_is_given_back_before_the_two_programs_end_one_after_the_other
dif over_ssh_only_the_terminal_gets_the_text_and_the_copy_is_unconfirmed
dif over_ssh_a_text_over_the_limit_is_refused_and_nothing_is_sent
dif a_paste_of_several_lines_reaches_the_agent_as_one_paste
dif closing_dif_ends_a_session_that_ignores_a_hang_up
dif closing_dif_reports_a_program_that_could_not_be_ended_and_ends_the_other
dif a_refresh_and_a_new_session_never_run_beside_the_old_program
dif a_program_that_could_not_be_ended_is_reported_before_the_next_start
dif function_keys_and_modified_arrows_reach_the_agent
dif insert_and_control_with_other_characters_than_letters_reach_the_agent
dif arrows_have_the_bytes_that_the_agent_asked_its_terminal_for
dif the_shortcuts_of_dif_do_not_reach_the_agent
dif a_paste_goes_to_the_filter_of_the_open_palette_without_its_controls
dif a_paste_goes_nowhere_while_something_else_has_the_keyboard
dif a_session_that_cannot_start_is_reported_in_the_log_view
dif a_pane_leaves_the_cell_under_the_cursor_as_the_program_drew_it
dif the_cursor_is_in_the_focused_pane_until_its_program_ends
dif the_cursor_goes_with_its_row_while_a_pane_is_scrolled
dif a_prompt_is_one_paste_and_the_key_that_submits_it_comes_400_ms_later
dif prompts_are_typed_when_no_paste_was_asked_for_five_seconds_after_the_launch
dif a_send_all_during_the_start_waits_until_the_session_takes_text
dif a_session_that_ends_inside_a_prompt_is_reported_and_the_rest_is_held
dif quitting_holds_the_comments_the_session_did_not_get_for_the_next_launch
dif quitting_inside_a_prompt_says_once_on_the_terminal_how_many_comments_it_cut_short
dif a_send_all_from_before_the_warning_sends_only_the_held_comments
dif a_page_with_the_same_number_of_other_comments_covers_only_the_held_ones
dif over_http_a_page_sends_a_comment_again_only_with_the_offer_there_is
dif ctrl_n_starts_nothing_until_the_end_of_the_old_session_is_confirmed
dif a_session_that_ended_by_itself_stays_ended_whatever_it_left
dif a_saved_conversation_goes_on_only_once_something_was_said_in_it
dif a_saved_codex_id_goes_on_only_with_the_session_file_that_has_all_of_it
dif o_opens_a_reference_with_a_column_at_its_line
dif a_quote_has_a_bar_and_blank_code_lines_stay
dif a_table_that_is_too_wide_gives_narrow_columns_their_space_first
dif a_wrapped_paragraph_is_copied_as_one_line_in_its_own_characters
dif moving_past_a_short_row_keeps_the_column
dif a_table_is_copied_as_its_cells_and_a_border_copies_nothing
dif code_is_copied_with_its_blank_lines_and_without_the_added_indent
dif the_cursor_passes_over_the_borders_of_a_table
dif a_word_wider_than_the_pane_goes_on_in_the_next_row_and_code_scrolls
dif o_opens_a_wrapped_path_or_address_whole_from_each_of_its_rows
dif a_nested_list_starts_on_its_own_row_and_is_indented_evenly
dif punctuation_stays_with_its_word_where_the_style_changes_between_them
dif a_document_ends_at_its_last_line
dif the_text_of_an_image_is_muted
dif inline_code_has_its_backticks_where_there_is_no_color
dif a_table_with_no_room_for_a_cell_of_each_column_lists_them
dif a_triple_click_copies_the_whole_paragraph_from_its_middle_row
dif a_triple_click_keeps_to_one_item_table_row_line_of_code_or_quote
dif an_empty_guide_has_no_cursor
dif the_palette_keeps_commands_that_have_every_word_typed
dif enter_with_no_command_left_keeps_the_palette_open_with_what_was_typed
dif the_palette_has_a_band_muted_numbers_and_a_blank_row_below_its_filter
dif the_palette_numbers_its_commands_and_names_the_keys_that_run_them
dif the_filter_of_the_palette_is_edited_like_a_line
dif a_line_break_in_a_paste_is_a_space_in_the_filter_and_runs_nothing
dif the_help_window_is_no_wider_than_its_text
dif the_help_window_wraps_descriptions_and_scrolls_to_the_end_of_the_last_one
dif the_ends_of_a_row_and_counted_jumps_have_vims_keys_in_both_documents
dif a_g_before_another_key_moves_nothing_and_is_forgotten_with_its_count
dif a_letter_with_ctrl_or_alt_is_no_document_key_but_for_half_pages
dif ctrl_alt_p_reaches_the_focused_agent_and_opens_no_palette
dif the_palette_the_shortcuts_and_the_keys_agree
dif every_key_on_the_panes_is_spelled_as_in_the_help_window
dif an_ended_session_takes_no_input_and_ctrl_n_does_nothing
dif the_status_line_leaves_out_a_shortcut_that_does_not_fit_whole
dif the_title_of_the_agent_leaves_out_a_key_that_does_not_fit_whole
dif the_left_pane_has_its_hints_only_where_they_fit_whole
dif the_tab_of_the_open_view_is_whole_before_and_after_a_resize
dif a_name_wider_than_the_strip_is_shown_from_its_start
dif the_question_names_the_comparison_and_marks_the_button_of_enter
dif the_question_and_the_focused_button_have_colors_of_their_own
dif the_window_ends_below_its_keys
dif the_focused_button_stays_in_view_as_the_screen_gets_smaller
dif capital_letters_do_not_move_between_the_buttons
dif any_other_key_does_nothing_and_does_not_reach_the_llm
dif an_emoji_family_is_drawn_as_its_first_person_and_copied_whole
huckleberry-cli no_color_reaches_every_screen_of_the_shell
huckleberry-cli a_dark_terminal_shows_the_colors_it_always_did
huckleberry-cli a_stream_has_colors_only_on_a_terminal_and_without_a_no_color_that_says_something
huckleberry-cli a_pipe_is_padded_by_cells_and_keeps_every_text_byte_for_byte
huckleberry-cli a_menu_breaks_only_what_does_not_fit
huckleberry-cli a_title_wider_than_its_panel_says_that_it_is_cut
huckleberry-cli a_description_breaks_between_words_and_only_where_it_does_not_fit
huckleberry-cli a_pipe_gets_what_was_typed_and_a_screen_gets_its_plain_form
huckleberry-cli a_picture_in_a_name_is_plain_on_a_screen_and_as_typed_in_a_pipe
huckleberry-cli a_shared_heading_is_cut_only_where_it_does_not_fit_and_says_so
huckleberry-cli a_shared_heading_that_fits_exactly_stays_whole
huckleberry-cli the_table_in_a_pipe_is_byte_for_byte_what_it_always_was
huckleberry-cli visible_edge_shortcuts_keep_the_rendered_window_and_vertical_scroll
huckleberry-cli the_hours_beside_the_stripes_end_in_one_column
huckleberry-cli a_note_breaks_between_words_on_every_panel_that_has_room_for_them
huckleberry-cli the_lines_between_columns_take_the_color_of_their_day
huckleberry-cli a_plot_up_to_five_thousand_keeps_its_axis_in_one_column
huckleberry-cli a_read_that_stops_gives_its_own_reason_on_one_line_and_the_next_one_recovers
huckleberry-cli the_keys_end_in_an_ellipsis_only_where_they_do_not_fit
huckleberry-cli a_line_break_inside_a_detail_stays_at_every_width
huckleberry-cli a_held_key_moves_on_but_opens_only_once
huckleberry-cli a_held_key_moves_again_and_does_everything_else_once
huckleberry-cli the_open_log_tab_shows_at_every_width_and_without_color
huckleberry-cli the_dashboard_tab_that_shows_is_in_view_beside_the_summary
huckleberry-cli a_row_that_opens_a_menu_ends_in_an_arrow_that_looks_like_its_name
huckleberry-cli the_row_under_the_cursor_has_the_band_of_its_palette
huckleberry-cli a_light_background_that_is_known_late_shades_the_row_from_then_on
huckleberry-cli the_numbers_end_in_one_column_from_ten_answers_on
huckleberry-cli a_long_question_and_a_long_answer_break_between_words
huckleberry-cli only_the_highlighted_answer_is_ever_shown_in_part
huckleberry-cli the_highlighted_answer_has_the_band_of_its_palette
huckleberry-cli the_keys_of_a_long_question_move_and_do_not_answer
huckleberry-cli digits_highlight_the_corresponding_item_until_enter
huckleberry-cli only_enter_answers_and_backspace_does_nothing
huckleberry-cli a_row_keeps_its_number_while_a_search_leaves_others_out
huckleberry-cli rows_are_numbered_and_headings_and_notes_are_not
huckleberry-cli a_digit_goes_to_the_shown_row_with_that_number_and_chooses_nothing
huckleberry-cli only_the_first_and_the_last_match_and_a_shown_number_can_be_reached
huckleberry-cli half_a_screen_is_counted_in_lines_and_passes_no_row_unseen
huckleberry-cli enter_that_chooses_nothing_ends_the_typing_and_keeps_the_filter
huckleberry-cli the_first_escape_drops_a_kept_filter_and_the_second_goes_home
huckleberry-cli a_filter_of_the_command_is_not_dropped_first
huckleberry-cli a_paste_is_text_in_a_search_and_nothing_anywhere_else
huckleberry-cli a_paste_is_typed_into_a_search_and_does_nothing_elsewhere
huckleberry-cli a_terminal_that_answers_decides_the_look_and_keeps_every_key
huckleberry-cli a_terminal_that_says_nothing_has_the_look_for_any_background
huckleberry-cli a_late_answer_changes_the_look_and_is_no_key
huckleberry-cli a_question_gets_the_new_look_with_what_was_typed_at_it
huckleberry-cli without_color_the_terminal_is_not_asked
huckleberry-cli what_is_printed_has_the_colors_that_read_on_any_background
huckleberry-cli a_held_key_types_and_deletes_and_never_sends
huckleberry-cli a_held_key_repeats_and_a_held_enter_does_not_answer
huckleberry-cli backspace_takes_a_whole_joined_character
huckleberry-cli a_long_question_wraps_and_the_answer_stays_below_it
huckleberry-cli long_input_keeps_the_insertion_point_visible
huckleberry-cli tab_goes_through_the_scales_and_says_where_it_leads
huckleberry-cli every_scale_reaches_the_same_largest_bottle
huckleberry-cli the_half_of_the_day_moves_only_when_it_is_turned_whichever_way
huckleberry-cli a_page_key_leaps_on_a_dial_as_an_arrow_with_shift_does
huckleberry-cli a_held_arrow_goes_on_turning_and_moving
huckleberry-cli a_dial_keeps_the_keys_that_go_back_until_its_first_column
huckleberry-cli the_cursor_goes_where_letters_are_typed_and_the_next_draw_starts_at_the_question
huckleberry-cli a_refusal_stays_through_keys_that_do_nothing
huckleberry-cli a_question_that_cannot_be_shown_says_why_and_only_goes_back
huckleberry-cli left_and_escape_do_nothing_while_another_key_is_held_down
huckleberry-cli a_short_result_has_its_keys_right_under_it_and_a_long_one_opens_on_its_first_line
huckleberry-cli every_line_of_a_long_result_can_be_reached_at_every_size
huckleberry-cli a_view_that_failed_is_shown_again_for_one_fresh_press
huckleberry-cli a_write_that_failed_says_what_it_did_and_is_never_done_again
huckleberry-cli a_view_that_a_question_came_before_is_left_like_any_other
brain a_crash_gives_the_terminal_back_before_its_message_prints
brain a_paste_of_several_lines_arrives_as_one
brain the_focused_agent_gets_a_paste_whole_and_nothing_is_submitted
brain the_last_shortcut_can_be_reached_when_descriptions_wrap
brain going_up_from_past_the_end_moves_at_once
brain stepping_up_from_the_newest_line_moves_the_view
brain the_search_names_the_keys_that_move_its_highlight
brain the_palette_names_the_keys_it_has_and_no_other
brain a_joined_emoji_is_drawn_as_its_first_person_and_stored_whole
brain a_name_in_wide_letters_keeps_the_columns_in_line
brain a_folder_in_wide_letters_keeps_the_columns_in_line
brain a_value_in_wide_letters_keeps_the_descriptions_in_line
brain faint_text_is_faint_until_its_reset
brain replacements_keep_the_following_cell_in_the_panel_and_snapshot
brain a_reply_survives_a_shrink_with_a_hidden_wide_cell_and_a_split_command
brain the_cell_under_the_cursor_is_drawn_as_the_agent_printed_it
brain the_cursor_is_where_typing_goes
brain an_agent_that_hides_its_cursor_or_has_ended_has_none
brain the_cursor_leaves_with_its_row_and_comes_back
brain a_copy_tmux_drops_is_refused_with_the_setting_that_allows_it
brain a_copy_tmux_drops_is_refused_and_names_the_setting
brain a_report_says_whether_the_copy_is_known_to_have_arrived
brain a_dumb_terminal_with_no_tool_to_use_is_refused_and_sent_nothing
brain a_text_too_long_for_a_terminal_is_refused_with_another_way
brain cli_opens_the_actual_file_as_text_and_copies_diagnostic_content
brain an_established_session_stays_open_while_its_state_is_unknown
brain a_prompt_keeps_every_line_break_and_gets_its_own_submit
brain a_prompt_of_control_characters_alone_is_refused
brain a_session_id_that_reads_as_a_flag_is_refused
brain only_a_new_claude_session_needs_a_uuid
brain a_first_prompt_that_pi_reads_as_a_file_is_refused_before_the_start
brain a_claude_value_that_looks_like_a_flag_changes_the_report_and_not_the_launch
brain a_pi_value_that_looks_like_a_flag_changes_the_report_and_not_the_launch
brain a_transcript_with_a_byte_that_is_no_text_is_still_a_conversation
brain lines_that_cannot_be_read_are_no_conversation
brain a_request_waits_until_the_agent_takes_text
brain a_new_conversation_is_refused_until_the_agent_takes_text
brain a_cut_prompt_is_said_before_any_other_failure_and_never_sent_again
brain a_prompt_cut_by_the_end_of_its_agent_is_said
brain a_start_that_left_something_keeps_its_bundle_until_that_is_gone
brain a_new_theme_reaches_the_tasks_and_the_tree
brain the_priority_color_is_brains_own_on_every_background
brain a_silent_terminal_is_waited_for_a_fifth_of_a_second_and_no_longer
brain a_late_answer_is_used_once_and_keeps_the_keys_around_it
brain with_color_off_no_cell_has_a_color
brain only_a_text_in_no_color_makes_a_printed_line_plain
brain a_long_error_wraps_and_only_its_label_has_the_color_of_an_error
brain without_color_a_warning_is_still_bold_and_a_sync_is_plain
brain a_message_longer_than_the_footer_ends_in_a_mark
brain every_tab_is_whole_while_it_is_the_active_one
brain an_active_tab_wider_than_the_strip_shows_its_start
brain a_count_goes_with_every_movement
brain a_count_repeats_half_pages_and_pages
brain a_count_goes_to_a_task_of_the_filtered_list
brain a_letter_with_another_modifier_is_not_the_bare_letter
brain a_character_typed_with_alt_gr_is_no_chord
brain every_key_of_the_tasks_runs_the_command_beside_it
brain every_key_of_the_shell_runs_the_command_beside_it
brain every_key_of_the_brain_directory_runs_the_command_beside_it
brain a_footer_has_whole_hints_and_ends_with_the_way_to_all_of_them
brain the_palette_names_the_key_that_shows_what_a_removal_does
brain a_digit_is_part_of_the_filter_and_runs_nothing
brain the_query_can_be_changed_at_its_start_and_in_the_middle
brain ctrl_u_keeps_the_text_behind_the_cursor
brain ctrl_home_and_ctrl_end_go_to_the_ends_of_the_list
brain the_query_stands_in_its_field_and_what_it_finds_has_the_accent
brain a_page_is_what_the_list_shows
brain a_page_of_the_tree_is_the_rows_on_the_screen
brain paging_down_the_tasks_passes_no_row_unseen
brain letters_end_keys_and_page_keys_move_in_a_short_list
brain only_enter_and_a_digit_open_a_link_and_only_esc_and_ctrl_c_close
brain ctrl_u_deletes_up_to_the_cursor_and_never_leaves_the_filter
brain escape_and_ctrl_c_drop_the_filter_and_backspace_leaves_an_empty_one
brain the_line_for_new_items_is_at_the_top_and_nothing_has_a_frame
brain ctrl_c_closes_the_line_first_and_then_the_checklist
brain a_long_name_ends_in_an_ellipsis_and_the_whole_path_is_acted_on
brain after_a_delete_the_nearest_row_is_highlighted
brain going_up_highlights_the_directory_just_left
brain a_closed_directory_costs_only_what_is_in_it
brain the_log_names_every_closed_directory_and_why
brain a_file_is_revealed_and_a_directory_opens_itself
brain only_a_whole_web_address_is_a_link
brain the_focus_goes_around_at_both_ends
brain without_color_the_focused_answer_stands_in_brackets
brain a_changed_dialog_starts_on_the_choice_that_only_closes_it
brain what_every_choice_does_can_be_read_in_a_narrow_window
brain a_page_moves_by_the_rows_that_show_and_by_five_at_most
brain the_cursor_stands_after_the_last_cell_of_wide_text
brain ctrl_u_deletes_only_what_is_before_the_cursor_in_its_line
brain ctrl_d_does_nothing_with_or_without_a_text
EOF
```

Expected: no line. That nothing else changed is what the rest of each suite
shows: a test that an adoption had to edit is named in that slice's plan, which
the history keeps.

- [ ] **Step 6: Remove the clones**

Run: `rm -rf "$APPS" "$EMPTY"`

Keep `EVIDENCE` until this slice has landed.

### Task 5: Record it

**Files:**

- Change: `docs/milestones.md`

- [ ] **Step 1: The state of each milestone**

Every row of the table under `## Summary` gets a last column. M2 stays open,
unless the first release was made already.

```sh
perl -pi -e '
  if (/^## Summary$/ .. /^## The source apps$/) {
    s/\| Depends on \|$/| Depends on | State |/;
    s/^(\| --- (?:\| --- )+\|)$/$1 --- |/;
    s/^(\| 2 \|.*\|)$/$1 Ready, not published |/ or s/^(\| \d.*\|)$/$1 Done |/;
  }
' docs/milestones.md
sed -n '/^## Summary$/,/^## The source apps$/p' docs/milestones.md | grep '^|' | rev | cut -d '|' -f 2 | rev
```

Expected: `State`, `---`, `Done`, `Done`, `Ready, not published`, then `Done` for
each of the twelve rows from 3 to 13. If `docs/plans/m2-first-release.md` is
gone, change "Ready, not published" to "Done" by hand. `roadmap-closeout`
replaces exactly this row:

```markdown
| 2 | Ready to publish, then publishing | release-plz, inactive; the `ratatui-core` switch; the first release once a person authorizes it | every app, in its last change | Small | M1 | Ready, not published |
```

- [ ] **Step 2: The record**

Write the values the tasks gave in place of each `<...>`.

In `docs/milestones.md`, before:

```markdown
## Releases
```

add:

```markdown
## Acceptance

Checked on toolkit commit `<KIT>`, with dif at `<commit>`, huckleberry-cli at
`<commit>` and brain at `<commit>`, each moved to that toolkit commit for the
check. The criteria are in [`specs/roadmap.md`](specs/roadmap.md#integrated-acceptance-criteria).

| # | What was checked | Shown by | Result |
| --- | --- | --- | --- |
| 1 | All eight crates and the umbrella can be published, together, with nothing published | `cargo publish --workspace --dry-run`: 9 packages. CI run `<run>`. | Holds |
| 2 | `charts` and `document` each supply the drawing theme alone, with no emulator, pseudo-terminal library, markdown parser, async runtime or command-line parser. `mouse` alone brings no emulator. | Drawing tests passed. `cargo tree` counts for charts, document and mouse are `<count>`, `<count>` and `<count>`. | Holds |
| 3 | Every feature compiles alone and all compile together, on three platforms, at Rust 1.88 | CI run `<run>` | Holds |
| 4 | `mouse_lab`, `term_lab`, `pane_lab`, `widget_lab` and `document_lab` pass in their supported configurations | xterm.js CI run `<run>`. Orca `<version>` direct for all five, plus stock and full tmux for term, widget and document. iTerm2 `<version>` direct, stock and full for all five. All 13 probe baselines matched. | Holds |
| 5 | No lab leaves a terminal mode set, and a cleanup that reports success leaves no process | The labs' own records, and `<count>` named tests on three platforms in CI run `<run>` | Holds |
| 6 | The three apps build from one toolkit commit, with no copy of a replaced module | Their suites, and `<count>` deleted files that are gone | Holds |
| 7 | The bugs brain's inventory lists are fixed | One or more tests for each of six, `<count>` in all, and brain's `docs/decisions.md`, which named what its code does not do. The mouse wheel waits for the maintainer's answer about drags. | Holds |
| 8 | A key, a paste or the wheel does what it did before, except for the changes listed in the roadmap | Each app's suite, and `<count>` tests that name a change | Holds |
| 9 | One release holds every API the three apps use, and each builds from it with a locked build that passes its tests | The first release, and the three switches | Open until a person authorizes publishing |

```

A row whose check did not hold says so in "Result", with what is missing. Then
this slice does not land.

If brain already sees drags (`m13-brain-mouse` landed), row 7 says "each of
seven", and its last sentence is gone.

- [ ] **Step 3: Commit**

```sh
git add docs/milestones.md
git commit -m "docs: record the acceptance of the toolkit"
```

### Task 6: Archive the seven crate specs

**Files:**

- Move: `docs/specs/avandar-tui-{agent,charts,document,pty,tasks,term,widgets}.md`
- Change: every page that links to them

- [ ] **Step 1: Move them and rewrite the links**

Save this as `move-specs.py` in a temporary directory, not in the repository:

```python
import os
import posixpath
import re
import subprocess
import sys

names = sys.argv[1:]
moves = {f"docs/specs/{name}": f"docs/archive/{name}" for name in names}
for old, new in moves.items():
    subprocess.run(["git", "mv", old, new], check=True)

old_path_of = {new: old for old, new in moves.items()}
link = re.compile(r"\[([^\]]*)\]\(([^)\s#:]+)((?:#[^)\s]*)?)\)")
listed = subprocess.check_output(["git", "ls-files", "docs", "crates", "README.md", "AGENTS.md"], text=True).split("\n")
paths = [path for path in listed if path.endswith(".md")]
for path in paths:
    folder = posixpath.dirname(path)
    old_folder = posixpath.dirname(old_path_of.get(path, path))

    def follow(match):
        label, target, anchor = match.groups()
        before = posixpath.normpath(posixpath.join(old_folder, target))
        after = moves.get(before, before)
        if before == after and folder == old_folder:
            return match[0]
        new_target = posixpath.relpath(after, folder or ".")
        return f"[{label.replace(target, new_target)}]({new_target}{anchor})"

    with open(path, encoding="utf-8") as file:
        text = file.read()
    changed = link.sub(follow, text)
    if changed != text:
        with open(path, "w", encoding="utf-8") as file:
            file.write(changed)
        print("links changed in", path)
    for _, target, _ in link.findall(re.sub(r"`[^`\n]*`", "", re.sub(r"(?ms)^(`{3,}).*?^\1`*$", "", changed))):
        if not os.path.exists(posixpath.join(folder, target)):
            print("MISSING", path, target)
```

Run, from the root of the repository, with the path where you saved it:

```sh
python3 <temporary directory>/move-specs.py \
  avandar-tui-agent.md avandar-tui-charts.md avandar-tui-document.md avandar-tui-pty.md \
  avandar-tui-tasks.md avandar-tui-term.md avandar-tui-widgets.md
```

Expected: one `links changed in` line for each page that linked to one, among
them `docs/specs/roadmap.md`, `docs/decisions.md` and the seven specs. No line
starts with `MISSING`.

- [ ] **Step 2: Change the mentions that are not links**

```sh
git grep -lE 'docs/specs/avandar-tui-' -- ':!docs/plans' \
  | xargs perl -pi -e 's{docs/specs/avandar-tui-}{docs/archive/avandar-tui-}g'
git grep -nE 'specs/avandar-tui-'
```

Expected: the second command prints lines of `docs/plans/` only: this plan and
the plans that did not run yet, whose links the script already changed.

- [ ] **Step 3: Say it on the milestones page**

In `docs/milestones.md`, replace:

```markdown
The designs are settled in [`specs/architecture.md`](specs/architecture.md),
[`archive/ratatui-mouse.md`](archive/ratatui-mouse.md) and
[`decisions.md`](decisions.md). This page orders the work and says what ends
each piece of it. It does not reopen a design. "M3" means Milestone 3. The
```

with:

```markdown
The designs are settled in [`specs/architecture.md`](specs/architecture.md), in
the spec of each crate in [`archive/`](archive/) and in
[`decisions.md`](decisions.md). This page orders the work and says what ends
each piece of it. It does not reopen a design. "M3" means Milestone 3. The
```

In the same file, replace:

```markdown
   `docs/archive/` (the crate specs also hold the adoptions, so they move
   together when the last app is done, in `roadmap-acceptance`). Where
```

with:

```markdown
   `docs/archive/`. The crate specs from M3 on also hold the adoptions, so they
   moved together when the last app was done. Where
```

- [ ] **Step 4: Commit**

```sh
git add -A docs crates README.md AGENTS.md
git commit -m "docs: archive the crate specs"
```

### Task 7: Finish

**Files:**

- Delete: `docs/plans/roadmap-acceptance.md`

- [ ] **Step 1: Mechanical checks**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
git diff --stat "$KIT" -- crates rig scripts Cargo.toml Cargo.lock
```

Expected: the first four succeed. The last prints nothing, or only pages whose
links changed: no code moved since `KIT`. Fix what they report, then run all of
them again.

- [ ] **Step 2: Delete the plan, push and wait for CI**

```sh
git rm -q docs/plans/roadmap-acceptance.md
git commit -m "docs: remove the completed acceptance plan"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds.

Landing this on `main` leaves two specs, the architecture and the roadmap, and
the plans that wait for a person.
