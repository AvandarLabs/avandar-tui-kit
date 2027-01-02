# Color answers under tmux

The rig prerequisite for `m3-term-input` landed at `5f0eda3`. It fixed
ATK-68 and added diagnostics. The input slice and live proof remain open.
[ATK-30](product-manager/tasks/ATK-30-probe-color-query-unanswered-under-tmux.md)
and [ATK-72](product-manager/tasks/ATK-72-explain-orca-runner-exits-without-a-status.md)
stay in MS-3. Follow the [terminal spec](specs/avandar-tui-term.md#preconditions-for-the-probe-move).

## Completion bar

| When | What must hold |
| --- | --- |
| Before Task 1 | Verify the landed guard and rig prerequisite, including complete color replies, separate tests for an absent start and an absent status after start, and the runner suites. Tasks 1 through 13a can then proceed on a fresh branch alongside diagnosis and proof setup. |
| Before counting runs | Finish the affected rig fixes, including diagnosis and repair of the VM batch background loss. Require per-session preferences before Task 13 (ATK-74). In Task 13a trace both drag paths, land the strict drag check with its negative tests and repair every demonstrated cause (ATK-32). Retain the frame checks and all input lab scenarios. |
| Before Task 14, input landing or any `m3-term-labs` work | On one clean commit compare the original probe with unchanged baselines. Require five groups of four simultaneously running Orca probes and 20 consecutive serial iTerm2 VM probes, all in full tmux. All 40 must match, show a background answer and have their own launch and exit evidence. Check all three clipboard forms in each VM run. Require 20 separate consecutive complete plain VM runs with the whole drag. The first missed drag stops the series. |
| Before labs | Verify input landed, that the drag check and every actual drag fix are ancestors of the proof and the proof of the landing, and inspect intervening changes. Repeat any affected proof. Keep the pinned original probe, tests, diagnostics and traces available through migration. Retain the unchanged thirteen-configuration migration and ATK-69. |
| Before roadmap acceptance or any first release, whichever comes first | Apply the [investigation checks](#investigation-checks) even on an early release. Stop for a new decision if a cause is still unknown. |

The input owner continues the investigations, ATK-32 among them. The roadmap carries unresolved work after input. No historical diagnosis is needed to start the series. A pass shows current behavior only. Any recurrence
stops affected work at once. Preserve the first failure privately, trace
and reproduce it, fail a regression and repair the cause before starting
a new complete series. Do not substitute a run, extend deadlines, sleep
to create overlap, skip scenarios or change an expected answer.

## What is known

As of 2027-01-01.

| | Orca, OSC 11 background query | iTerm2, OSC 4 palette query |
| --- | --- | --- |
| Mechanism | Demonstrated: tmux 3.8 drops a pane's query while the attached terminal has not reported its background color, and never answers it later | Not demonstrated |
| Link to the recorded failures | Inferred | None shown |
| Repair | A gate in the rig, commit `7f84eaa`, which requires a complete answer since `19c3371` | None |
| Latest runs | 200 loaded runs, all passed; every tmux run got the color | 44 full tmux VM runs: no fence failed, one batch probe got no background color |
| The 20 runs of the completion bar | Not run | Not run |

These were diagnostic runs. No qualifying proof revision was recorded.

### Orca

The loss was shown with a fake terminal, and by holding Orca's answer back: 12 of
12 probes went unanswered before the fix and were answered after it. The gate
(`rig/orca/labs/support/color_gate.mjs`) starts the program only once tmux
answers a background query, which fixes that loss. The tests "under tmux the
program starts only behind the color wait" and "the pane marks its ready time
before the program and its end time after it" fail when the gate is removed from
the typed command.

That this is what happened in the recorded misses is inferred. 670 runs without
the fix never missed, and no original failing report exists. **A probe that times
out after the gate has passed means another cause.**

The gate used to accept an incomplete color value. Since `19c3371` it requires
all three channels, ended by BEL or ST, and the device reply (ATK-68).

In 200 loaded runs at `cee2c0d` (120 full tmux, 40 stock tmux, 40 without tmux)
every run passed and every tmux run got the background color. In one of the 30
full tmux groups the four live intervals, 137 to 454 ms long, did not all
overlap. The end time is written by a process that starts after the program has
ended, so every interval is somewhat too long (20 to 23 ms on an idle machine).
A group with a small overlap is inconclusive, and more than one group may have
missed. The procedure therefore checks the running programs in addition to
the interval marks.

### Missing exit status (ATK-72)

Six loaded runs ended "exited without recording an exit status". In all six the
terminal's shell ran a damaged command line: the tail of its own typed command
joined to an earlier runner's command. The program never ran, `exit` ran, and
the wait for the exit was correctly satisfied.

**Why the input was damaged is not shown.** The 1024-byte terminal line limit is
ruled out: the commands as typed were 434 to 512
bytes long, and the damaged lines that ran were longer, about 800 to 880
bytes. Both are under 1024, and a check on a local pseudoterminal showed
that the observed damage does not match an overflow.

The runner now records the command, the session times, a start marker and, when the
terminal leaves no exit status or the wait for its end fails, the terminal
screen, and reports "the pane command never started"
apart from a missing status (`4312f9e`, `5b9dd01`). The 200 loaded runs above
included no such failure. Their commands and runner differ from those of the
six failures, since the gate was added, so this does not show that it is fixed.

Use only the affected run's rig records. Trace the command, start marker,
gate, program, status write and terminal exit separately. Use no personal
shell hooks, startup edits or broad input capture. A detection test alone
cannot demonstrate prevention.

### iTerm2

74 headless full tmux clipboard sessions passed. Four of them lost six palette
queries between them, three before the clipboard operation and three after it:

- Five replies arrived 582 to 1251 ms after the query. tmux gives up on a request
  after 500 ms, and dropped them.
- The sixth query was cancelled by a late reply to the one before it.

The runner asked again and recovered every time, so none of these is the recorded
failure. A fake terminal that answers every query after 700 ms reproduces the
recorded error text, which shows that slow answers could cause it and not that
they did.

The runner now records every query and reply with wall and monotonic times and
prints `ATK30_TRIP`, `ATK30_FENCES` and `ATK30_TRACE` lines (`043a361`,
`cee2c0d`, `100661e`). 44 full tmux VM runs at `100661e` had 132 fenced
sessions and 396 round trips, with no second question. The median latency was
about 130 ms and the maximum 310 ms, and no fence failed. One run failed later,
in its interactive scenario on the left drag: the pointer was recorded at other
cells than those dragged. That is not the fence. In 17 of the 44 runs, including
that one, the guest tmux ran through a verbose wrapper with a cleared
environment.

In another of the 44 runs the batch probe got no background color within 2
seconds. The run exited 0, but its report does not match
`rig/expected/iterm2-tmux-full.json`. In the interactive and panic sessions, 88
of 130 recorded no color answer. All 132 fenced sessions got one. Only the
clipboard sessions are fenced, and the iTerm2 runner had no color gate at the
time of these runs. This fits the loss shown for Orca, but it was not traced in
iTerm2. Now a `term_lab` run that asks at startup (`--ask-background`) under
stock or full tmux starts only after a complete color answer, and so does the
`capability_probe` batch under full tmux. Other sessions are not gated.

A headless check with tmux 3.8a and a fake outer terminal showed reply orders
in two independent
scenarios. Either is sufficient to exhaust the fence: every reply held until
the next query, or no client ever attached. This does not show what happened in the recorded
failure.

To settle it: a VM trace of a run in which a whole fence deadline runs out.

### iTerm2 batch background

In a later diagnostic VM session, 11 of 29 full tmux batches started at once
got no background color, and 0 of 29 that first waited for a complete answer.
The probe's full tmux batch now waits. This is separate from the palette
fences.

### iTerm2 left drag

Two failures are recorded (ATK-32). Neither has a known cause, and a common
one is not established.

| | Plain iTerm2 | Full tmux |
| --- | --- | --- |
| Recorded failure | One of four runs: the motion arrived, the press at (12,6) and the release at (18,6) did not | One of 44 runs at `100661e`: the drag ran from (7,7) to (12,7) |
| What was traced | The scenario's own pointer steps, repeated in one session: window geometry, the tokens sent over VNC, the guest's pointer position and the records between each step's fences | The same |
| What it showed | Every traced drag was a press at (12,6), held motion at columns 14, 16 and 18 of row 6 and a release at (18,6) | The same |
| Repair | None: no cause was demonstrated | None: no cause was demonstrated |

The two traces covered 257 drags. In both, the window had 100 by 30 cells of
7 by 17 points at a backing scale of 1, and the drag was sent as a move to
(186,310), a button press, moves to (200,310), (214,310) and (228,310) and a
release. A pass shows that the drag works now, not why it failed.

Both paths were then traced once more with the complete `capability_probe all`
scenario, plain and full tmux, each with its own log directory. Both runs
matched their baselines, so neither recorded failure recurred.

| | Plain iTerm2 | Full tmux |
| --- | --- | --- |
| Versions | macOS 15.7.7, iTerm2 3.7.7, vncdo 1.4.2, Tart 2.42.0 | The same, guest tmux 3.8 |
| Geometry | 100 by 30 cells of 7 by 17 points, backing scale 1, window origin (93,168), cell origin (98,200) | The same |
| Drag tokens from `_build_pointer_step_specs` and `build_drag_tokens` | Move to (186,310), button 1 down, moves to (200,310), (214,310), (228,310), button 1 up | The same |
| Pointer events vncdo sent | Those six positions in order, the button held from the press through the third move | The same |
| Drag records between the two F2 fences | Press (12,6), held motion at (14,6), (16,6), (18,6), release (18,6) | The same |
| Before the opening fence | The click's press and release at (10,5), then its F2 | The same |
| After the closing fence | Only the next step's records, starting with wheel down at (10,5) | The same |
| Guest pointer after the step | (228,310) | The same |

No drag record crossed an F2 boundary in either run, and the neighboring click
and wheel arrived at their cells. These two runs explain neither failure.

The check requires a press at (12,6), held left motion along row 6 within
columns 12 to 18 and a release at (18,6), in order and in the same drag step.
It rejects missing, misplaced, out of order and split events.

### Four live probes

Releasing the four gates together does not make the probes overlap: each
writes its whole log within 11 ms, while the four logs were created up to 324
ms apart, and a diagnostic group failed its live check that way. A proof group
therefore holds the unchanged probes a second time, each before its background
color query, until all four are held
([Step 2](#step-2-reproduce-each-loss-and-test-the-proof-support)). Diagnostic
groups passed with this hold; none of them counts toward the completion bar.

## The procedure

Implement and test the proof support in `m3-term-input` Task 13a before
counting runs. Use a clean test shell, the worktree's own target and the
[toolkit setup](plans/README.md#toolkit-checks). Keep `rig/probe` runnable
independently of the new reader and clipboard. Rig gates change no app
queries, deadlines, late answers or opt-outs.

### Step 1. Diagnose the VM batch background loss

Trace the missing OSC 11 reply in `execute_batch_scenario` separately
from the OSC 4 clipboard fences. Record the attach, tmux's first
background update, the pane query, response bytes and read deadline.
Check the guest launch in `rig/iterm2/driver/iterm_window/__init__.py`
and the paths below. A zero exit with no background reply fails.
Compare every complete diagnostic report too.

```sh
unset RIG_ITERM2_PROGRAM_BIN
trace=$(mktemp -d) || exit 1
echo "$trace"
RIG_ITERM2_LOG_DIR="$trace" ./rig/iterm2/run.sh --tmux full capability_probe all \
  > "$trace/report.json" 2> "$trace/run.log" || exit 1
node rig/xterm/src/expected_compare.mjs "$trace/report.json" rig/expected/iterm2-tmux-full.json || exit 1
```

Control the order in a disposable guest test. If tmux drops the question
before the attached terminal supplies its color, require a complete
background answer before starting the full tmux batch. Use the Orca
gate's three-channel grammar with BEL or ST and the ordered device
reply. Bound the wait within the existing budget. Test the failing
order, then a delayed complete answer, split reads, a partial reply, a
device reply alone and an expired wait. Restore tty state on every exit.
If the cause differs, fix and cover that boundary instead.

Use the first failed reports from the width run if available. Compare a
single run with the loaded run below, recording the revision, versions,
private tmux socket, terminal readiness, query write, response bytes and
read deadline for each session. Keep traces outside the source tree.

| Path | Where to trace | What must be explained |
| --- | --- | --- |
| Orca, tmux, batch | `rig/orca/labs/support/terminal_session.mjs`, `rig/probe/src/probe_sections/mod.rs` and `rig/probe/src/armed_color.rs` | Which boundary loses the OSC 11 background answer when terminals start together |
| iTerm2 VM, full tmux | `rig/iterm2/driver/guest_scripts.py`, `driver/scenarios/__init__.py` and `driver/wait_helpers.py` under `rig/iterm2` | Where the OSC 4 palette round trip before or after the clipboard operation stalls |

Establish each cause separately. For Orca, distinguish a query lost
before attach completes from a loss after the gate has passed. Preserve
the existing gate tests and demonstrate the order with the gate absent
and present. For iTerm2, account for exhaustion of the entire fence
deadline despite re-asking. One expired request followed by recovery
does not demonstrate that failure. If either cause is unknown, keep
ATK-30 open under the investigation deadline. The observed VM batch
loss above must be repaired before counting runs.

### Step 2. Reproduce each loss and test the proof support

Capture that order as a deterministic test at the responsible boundary.
For example, drive the session with a fake terminal that records when the
reader is armed and when the answer arrives. For the guest, script two
palette replies before the clipboard write and one after. Require the
correct reply for each request and an error if the reply never comes.
Use the affected suites below, adding the test to the suite that owns the
failure. See the test fail for the recorded reason before changing the
implementation. Fix the first demonstrated loss, then run the tests again.

```sh
node --test "rig/orca/test/*.test.mjs" || exit 1
cargo test --locked -p rig-checks -p rig-probe || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_outer_terminal_fence_unit.py' || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
```

Require all suites to pass. Keep deadlines bounded and replies mandatory.
Do not add fixed waits or rerun a failed probe automatically.

Keep the following proof diagnostics in the tested revision. Store them
separately from the report, which the unchanged comparator must read.

- Only proof groups use a bounded rendezvous. Keep normal sessions
  independent. Each of four panes must write its own start marker,
  pass its own complete color gate and arrive live once in its assigned
  group.   Release them together while all four remain live. Abort and clean up the
  group on a timeout, bad gate, stale or duplicate arrival, missing
  participant, early departure or failure.
- Only proof groups hold their probes. The pane starts the probe stopped
  (`rig/orca/labs/support/suspend_exec.c`), and `lldb` runs it to the entry of
  `run_background_color_section` (`probe_hold.mjs`, `hold_probe.py`). There
  every earlier section is in the log, every query has had its answer and no
  response window or timeout is running, while the background query is still
  ahead. Release all four together as soon as the last one is held. A probe
  that ends first, cannot be held or cannot be let go fails the group, and the
  group's deadline bounds the hold. Cleanup kills a held probe. The probe and
  its build are unchanged, and no exit, summary or log write is delayed. This
  needs macOS with developer mode on (`DevToolsSecurity -status`).
- Record group, participant, run directory, terminal handle, socket,
  ready time, one common release and end time. Use the same host
  monotonic clock for all lanes.   Require `max(ready) <= release < min(end)`. Record when all four were held
  and when they were let go, and require `release < held <= allStarted` and
  `stillRunning < resume < min(end)`.
  Keep `ATK30_INTERVAL`, but the end mark follows exit. Separately
    witness all four probes running before any finishes. While all are held, see
  a flushed section in each distinct live log. Mark `allStarted` after reading
  the fourth log. Mark `stillRunning` before
  reading the first log of a second sweep. Require `allStarted < stillRunning`
    and no summary or background section in any of the four logs during that
  second sweep. Keep both bounds, validate the same append-only logs through
  completion and require every log to have grown after the release of the
  hold.
  The batch writes `.ready`
  after its summary. Neither that sentinel, simultaneous launches nor
  overlap in pairs establishes simultaneous work.
- Before cleanup retain each run's command identity, `started`, gate,
  complete report, ready sentinel, exact zero status from that run's
  `exit_code` and terminal exit result. Reject a damaged launch, missing
  start, missing or mismatched status or an unrelated shell exiting
  successfully. Preserve separate negative tests for both missing cases.
- In the VM keep logs, status and teardown for the actual session.
  Require normal probes to succeed and the deliberate panic to exit
  abnormally with restored modes. Separate each run's evidence directory.
- In iTerm2, capture successful OSC 4 round trips in the guest runner
  and pass the evidence to the driver through the exit record. For each
  of `plain`, `tmux` and `both` log `ATK30_FENCES <form> 2 1` to runner
  stderr only after checking the actual replies, two before the program
  and one after. Keep the matching request indices and timestamps with
  the trace. A successful child exit alone proves neither fence.
- Test the diagnostics with the same injected drivers. Reject missing or
  partial replies, duplicate markers and four intervals that overlap in
  pairs only. Preserve all existing program records and exit checks.

Review and commit the repairs, proof support and tests before measuring.

### Step 3. Measure one clean revision

Reserve four background Orca terminals and exclusive VM and VNC access.
Set `BASE` to the reviewed input base. Keep paths short. Task 13a adds
`rig/orca/proof_group.mjs`. It accepts a fresh group directory and a root
with warmed targets `0` through `3`. It must check Step 2 and retain
`0.jsonl` through `3.jsonl` and separate evidence before returning success.
It holds and releases the four probes itself, and its `group.json` and
`ATK30_HOLD` line record both times. A group that cannot hold its probes
fails; do not count a group without the hold.
The probe descriptor supplies build arguments before and after migration.

```sh
(
set -eo pipefail
unset CARGO_TARGET_DIR RIG_XTERM_PROGRAM_BIN RIG_ITERM2_PROGRAM_BIN
test -z "$(git status --porcelain)"
git merge-base --is-ancestor "${BASE:?set the reviewed base}" HEAD
git diff --exit-code "$BASE" HEAD -- rig/expected
test -f rig/orca/proof_group.mjs
mkdir -p target
PYTHONPATH=rig/iterm2 python3 -B - <<'PY'
from pathlib import Path
import json
import os
import subprocess
import tempfile
from driver.wait_helpers import check_fence_round_trips

proof = Path(tempfile.mkdtemp(prefix="proof-", dir="target")).resolve()
print(proof, flush=True)
(proof / "revision").write_bytes(subprocess.check_output(["git", "rev-parse", "HEAD"]))
with (proof / "versions").open("wb") as output:
    for tool in (["node", "--version"], ["cargo", "--version"], ["tmux", "-V"], ["python3", "--version"]):
        subprocess.run(tool, stdout=output, check=True)
targets = proof / "targets"
build = subprocess.check_output(["node", "rig/xterm/src/describe_lab.mjs",
                                 "capability_probe", "--cargo-args"], text=True).splitlines()
if build[:1] != ["build"] or "capability_probe" not in build:
    raise RuntimeError("missing probe build descriptor")
for lane in range(4):
    subprocess.run(["cargo", *build, "--locked"], check=True,
                   env=dict(os.environ, CARGO_TARGET_DIR=str(targets / str(lane))))

def verify(report, baseline):
    with report.with_suffix(".comparison").open("wb") as errors:
        compare = ["node", "rig/xterm/src/expected_compare.mjs"]
        subprocess.run([*compare, report, "rig/expected/" + baseline],
                       stdout=errors, stderr=errors, check=True)
        normalized = subprocess.check_output([*compare, "--normalize", report], stderr=errors)
        if json.loads(normalized)["background_color"]["answered"] is not True:
            raise RuntimeError(f"{report}: missing background reply")

def verify_vm(report, mode):
    data = json.loads(report.read_text())
    if (data["program"] != "capability_probe" or data["scenario"] != "all"
            or data["tmuxConfig"] != mode):
        raise RuntimeError(f"{report}: wrong program, scenario or mode")
    if (data["batch"]["exitCode"] != 0 or data["interactive"]["exitCode"] != 0
            or data["interactive"]["exitReason"] != "clean_key_exit"
            or (data["panic"]["exitCode"] == 0 and data["panic"]["signal"] == 0)):
        raise RuntimeError(f"{report}: unexpected session exit")
    events = data["interactive"]["pointerSteps"]["left_drag"]
    points = [(e["mouse_kind"], e["column"], e["row"]) for e in events
              if e.get("event_type") == "mouse"]
    if (len(points) < 3 or points[0] != ("down:left", 12, 6)
            or points[-1] != ("up:left", 18, 6)
            or not all(kind == "drag:left" and y == 6 and 12 <= x <= 18
                       for kind, x, y in points[1:-1])):
        raise RuntimeError(f"{report}: wrong drag {points}")

def verify_fences(directory):
    forms = ("both", "plain", "tmux")
    lines = (directory / "run.log").read_text(errors="replace").splitlines()
    markers = sorted(line for line in lines if line.startswith("ATK30_FENCES"))
    if markers != [f"ATK30_FENCES {form} 2 1" for form in forms]:
        raise RuntimeError(f"{directory}: wrong fence counts")
    for form in forms:
        record, = directory.glob(f"osc52_{form}_*.full.exit.json")
        status = json.loads(record.read_text())
        if status["exitCode"] != 0 or status["signal"] or status["error"]:
            raise RuntimeError(f"{record}: bad guest exit")
        check_fence_round_trips(status["fences"])
        if not status["fenceTrace"]["events"] or status["fenceTrace"]["droppedEvents"]:
            raise RuntimeError(f"{record}: incomplete trace")

def measure_vm(mode):
    options = ["--tmux", mode] if mode else []
    baseline = "iterm2-tmux-full.json" if mode else "iterm2.json"
    for index in range(20):
        run = proof / f"{mode or 'plain'}-{index}"
        run.mkdir()
        report = run / "report.json"
        with report.open("wb") as output, (run / "run.log").open("wb") as log:
            subprocess.run(["./rig/iterm2/run.sh", *options, "capability_probe", "all"],
                           env=dict(os.environ, RIG_ITERM2_LOG_DIR=str(run)),
                           stdout=output, stderr=log, check=True)
        verify(report, baseline)
        verify_vm(report, mode)
        if mode:
            verify_fences(run)
        print("matched", run.name, flush=True)

for number in range(5):
    group = proof / f"orca-{number}"
    subprocess.run(["node", "rig/orca/proof_group.mjs", group, targets], check=True)
    for lane in range(4):
        verify(group / f"{lane}.jsonl", "orca-tmux.json")
    print("matched four simultaneous probes", group.name, flush=True)
measure_vm("full")
measure_vm(None)
if (proof / "revision").read_bytes() != subprocess.check_output(["git", "rev-parse", "HEAD"]):
    raise RuntimeError("revision changed during the proof")
if subprocess.check_output(["git", "status", "--porcelain"]):
    raise RuntimeError("working tree changed during the proof")
PY
)
```

Record 40 full tmux matches, five common intervals, holds and live witnesses,
20 full and 20 separate plain drags and 180 matched palette replies
(three forms per full VM run, two before and one after each write).
Check each trace against that session's queries. Preserve reports,
comparisons, launch evidence, versions including Orca, guest tmux and
iTerm2, counts and the revision outside the checkout before cleanup.
Keep diagnostics private. Link results to ATK-30, ATK-32 and ATK-72
without closing an unexplained issue.

## Investigation checks

Require the mechanism for the Orca OSC 11 loss and the iTerm2 OSC 4
fence exhaustion separately for ATK-30. Distinguish the controlled
startup loss from any loss after the gate. For ATK-72 establish why
the intended command was damaged before it ran. For each cause require
a deterministic regression that failed first and now passes, a landed
repair and a review of intervening changes. Require the full series
on the ATK-30 repair and fresh loaded evidence after a launch repair.
A recurrence stops work even before the deadline.

ATK-32 stays open in MS-3 with the input owner, then with the roadmap, and is
due before the earlier of roadmap acceptance or any first release. A strict
check that rejects a bad drag is not a repair. To close it, require an
explanation of each of the two recorded failures, a regression for each
distinct cause that failed first and now passes, a landed repair of each and a
fresh qualifying series of 20 plain and 20 full tmux runs on the repaired
revision. If a failure stays unexplained at that deadline, stop for a new
decision. The first missed drag in any series stops the affected work:
preserve its geometry, events and step boundaries, reproduce and repair it and
restart the whole series.

After migration preserve the original proof and compare against its
pinned revision. For a later repair repeat the affected checks on the
repaired checkout using the current descriptor and matching baselines.
Use `cargo test --locked -p rig-checks` and
`cargo test --locked -p avandar-tui-term --features mouse --example capability_probe`
in place of the old probe suite. Use the reviewed pre-repair base for
`BASE`. Account for the migration and separately approved width samples
when inspecting history. Never credit the new probe for the proof that
had to run before migration.
