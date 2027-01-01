# Color answers under tmux

Two color queries sometimes went unanswered under tmux, and the repair is not
complete. [ATK-30](product-manager/tasks/ATK-30-probe-color-query-unanswered-under-tmux.md)
is open and **blocks input work**. Start with the separate prerequisite
in `m3-term-input`
while the probe is still in `rig/probe`. This page holds what is known, what has
to be true before input work starts, and the procedure (Task 11a) that gets there.

## Completion bar

Before running the proof, require complete OSC 11 answers in the Orca
gate (ATK-68) and diagnose and fix the missing exit status (ATK-72).
Both must land before or with ATK-30. Demonstrate the Orca OSC 11 and
iTerm2 OSC 4 loss mechanisms separately. For each, keep a deterministic
regression that failed before the repair and passes after it.

On **one clean revision** with all repairs, require 40 unchanged baseline
comparisons with positive background replies. Run five groups of four
Orca full tmux probes. In each group, the logged ready and end times
must show all four sessions live at once. Then run 20 serial full tmux
iTerm2 VM probes with both palette fences around every clipboard write.
Keep the first failure for diagnosis. Land the fixes and proof and
verify them on the input base before beginning input work.

Note (2027-01-01): ATK-68 is fixed in `19c3371`. The cause of ATK-72 is not found, and the series has not been run.
A group of four Orca probes can also fail it on overlap alone (below).

## What is known

As of 2027-01-01.

| | Orca, OSC 11 background query | iTerm2, OSC 4 palette query |
| --- | --- | --- |
| Mechanism | Demonstrated: tmux 3.8 drops a pane's query while the attached terminal has not reported its background color, and never answers it later | Not demonstrated |
| Link to the recorded failures | Inferred | None shown |
| Repair | A gate in the rig, commit `7f84eaa`, which requires a complete answer since `19c3371` | None |
| Latest runs | 200 loaded runs, all passed; every tmux run got the color | 44 full tmux VM runs: no fence failed, one batch probe got no background color |
| The 20 runs of the completion bar | Not run | Not run |

The proof series was not run. One loss is undemonstrated, and the missing
exit status (ATK-72) has no known cause.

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
missed. The proof series as written can therefore fail on overlap even when
every probe passes.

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

To settle it: capture what the shell's line editor receives, and its keymap, at
the moment of a failure.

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
clipboard sessions are fenced, and the iTerm2 runner has no color gate. This
fits the loss shown for Orca, but it was not traced in iTerm2.

A headless check with tmux 3.8a and a fake outer terminal showed reply orders
in two independent
scenarios. Either is sufficient to exhaust the fence: every reply held until
the next query, or no client ever attached. This does not show what happened in the recorded
failure.

To settle it: a VM trace of a run in which a whole fence deadline runs out.

## The procedure

Follow the two paths below. Keep changes to the responsible components,
the supporting checks, proof diagnostics and regression tests. Keep the
existing baselines. Use a clean test shell, the worktree's own target,
and the [toolkit setup](plans/README.md#toolkit-checks).

### Step 1: Locate each missing answer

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
ATK-30 open and stop the handoff.

### Step 2: Reproduce the observed order, then repair it

Capture that order as a deterministic test at the responsible boundary.
For example, drive the session with a fake terminal that records when the
reader is armed and when the answer arrives. For the guest, script the
two palette replies on opposite sides of the clipboard write. Require
the correct reply for each request and an error if the reply never comes.
Use the affected suites below, adding the test to the suite that owns the
failure. See the test fail for the recorded reason before changing the
implementation. Fix the first demonstrated loss, then run the tests again.

```sh
node --test "rig/orca/test/*.test.mjs"
cargo test --locked -p rig-probe
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_outer_terminal_fence_unit.py'
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
```

Require all suites to pass. Keep deadlines bounded and replies mandatory.
Do not add fixed waits or rerun a failed probe automatically.

Keep the following proof diagnostics in the tested revision. Store them
separately from the report, which the unchanged comparator must read.

- In Orca, log one `ATK30_INTERVAL <ready_ns> <end_ns>` line to runner
  stderr for each full tmux batch. Use a common monotonic clock on the
  host. Mark the live pane ready at the successful startup gate before
  the program runs and record the end in the pane as the program ends.
  Preserve these times before the runner removes its temporary directory.
  The batch probe writes its own `.ready` only after the summary. Neither
  that sentinel nor wrapper launch and cleanup times measure this interval.
- In iTerm2, capture successful OSC 4 round trips in the guest runner
  and pass the evidence to the driver through the exit record. For each
  of `plain`, `tmux` and `both` log `ATK30_FENCES <form> 2 1` to runner
  stderr only after checking the actual replies, two before the program
  and one after. Keep the matching request indices and timestamps with
  the trace. A successful child exit alone proves neither fence.
- Test the diagnostics with the same injected drivers. Reject missing or
  partial replies, duplicate markers and four intervals that overlap in
  pairs only. Preserve all existing program records and exit checks.

Review the staged file list, including new tests. Commit only the
repairs and their checks. Keep proof output under the ignored target
directory and retain a copy outside the checkout before cleanup.

```sh
git add -A -- rig/orca rig/probe rig/iterm2 rig/checks || exit 1
git diff --cached --check || exit 1
git diff --cached --stat
git commit -m "fix(rig): preserve color replies under tmux" || exit 1
```

### Step 3: Verify 20 loaded Orca runs and 20 full tmux VM runs

Reserve four background Orca terminals and the iTerm2 VM. Each concurrent
build has its own target (ATK-31). Warm each target before starting the
four runners together. Run the complete VM scenarios one at a time so
the palette queries actually run. Keep the reports and diagnostics.
Set `BASE` to the reviewed commit before the repairs. Confirm ATK-68
and ATK-72 are both included before starting this series.

```sh
test -z "$(git status --porcelain)" || exit 1
git diff --exit-code "${BASE:?set the reviewed base}" HEAD -- rig/expected || exit 1
mkdir -p target || exit 1
python3 -B - <<'PY'
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import os
import re
import subprocess
import tempfile
import threading

proof = Path(tempfile.mkdtemp(prefix="atk-30-", dir="target")).resolve()
print(proof, flush=True)
(proof / "revision").write_bytes(subprocess.check_output(["git", "rev-parse", "HEAD"]))
lanes = [dict(os.environ, CARGO_TARGET_DIR=str(proof / f"build-{i}")) for i in range(4)]
for env in lanes:
    subprocess.run(["cargo", "build", "--locked", "-p", "rig-probe",
                    "--example", "capability_probe"], env=env, check=True)

def measure(name, command, baseline, env):
    report = proof / name
    with report.open("wb") as output, (proof / (name + ".log")).open("wb") as errors:
        subprocess.run(command, env=env, stdout=output, stderr=errors, check=True)
        compare = ["node", "rig/xterm/src/expected_compare.mjs"]
        subprocess.run([*compare, report, "rig/expected/" + baseline],
                       stdout=errors, stderr=errors, check=True)
        normalized = subprocess.check_output([*compare, "--normalize", report], stderr=errors)
        if json.loads(normalized)["background_color"]["answered"] is not True:
            raise RuntimeError(f"{name}: missing background reply")
    return (proof / (name + ".log")).read_text(errors="replace")

def loaded_probe(index, barrier):
    barrier.wait(timeout=60)
    log = measure(f"orca-{index}.jsonl", ["./rig/orca/run.sh", "--tmux", "full",
                  "capability_probe"], "orca-tmux.json", lanes[index % 4])
    markers = [line for line in log.splitlines() if line.startswith("ATK30_INTERVAL")]
    if len(markers) != 1 or not re.fullmatch(r"ATK30_INTERVAL [0-9]+ [0-9]+", markers[0]):
        raise RuntimeError(f"orca-{index}: need one live interval")
    return tuple(map(int, markers[0].split()[1:]))

with ThreadPoolExecutor(max_workers=4) as pool:
    for start in range(0, 20, 4):
        group = threading.Barrier(4)
        jobs = [pool.submit(loaded_probe, start + lane, group) for lane in range(4)]
        intervals = [job.result() for job in jobs]
        if max(ready for ready, end in intervals) >= min(end for ready, end in intervals):
            raise RuntimeError(f"orca-{start}: no four-way overlap {intervals}")
        print("overlap", start, intervals, flush=True)
for index in range(20):
    log = measure(f"iterm2-{index}.json", ["./rig/iterm2/run.sh", "capability_probe",
                  "--tmux", "full"], "iterm2-tmux-full.json", os.environ)
    fences = [line for line in log.splitlines() if line.startswith("ATK30_FENCES")]
    if sorted(fences) != [f"ATK30_FENCES {form} 2 1" for form in ("both", "plain", "tmux")]:
        raise RuntimeError(f"iterm2-{index}: incomplete fence evidence {fences}")
if (proof / "revision").read_bytes() != subprocess.check_output(["git", "rev-parse", "HEAD"]):
    raise RuntimeError("revision changed during the proof")
if subprocess.check_output(["git", "status", "--porcelain"]):
    raise RuntimeError("working tree changed during the proof")
PY
```

Require 40 successful comparisons and positive evidence of each color
answer, including both guest fences around each clipboard operation.
For each quartet verify that the latest ready time precedes the earliest
end time. Keep every interval with its report.
Preserve any first failure and return to Step 1. Record the causes, fix
revision, regression tests, counts and report locations with ATK-30.
After landing, check that the tested revision is an ancestor of the
reviewed input base and the evidence still applies. Only then close
ATK-30 and proceed to Task 1 of `m3-term-input`.
