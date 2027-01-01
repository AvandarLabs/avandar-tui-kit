# Color answers under tmux

Two color queries sometimes went unanswered under tmux, and the repair is not
complete. [ATK-30](product-manager/tasks/ATK-30-probe-color-query-unanswered-under-tmux.md)
is open and **blocks `m3-term-input`**: that slice reads color answers, so it
does not start on probes that lose them. This page holds what is known, what has
to be true before input work starts, and the procedure (Task 11a) that gets there.

## Completion bar

Task 11a completes before any input work: demonstrate the recorded Orca OSC 11
and iTerm2 OSC 4 failure mechanisms separately, capture failing deterministic
regressions and repair them, then on one clean repaired revision get all 40
unchanged baseline comparisons with positive replies (five groups of four
overlapping Orca full-tmux probes, 20 serial iTerm2 full-tmux VM probes including
both clipboard fences), keeping any first failure for diagnosis, and verify the
fix is in the input base.

## What is known

| | Orca, OSC 11 background query | iTerm2, OSC 4 palette query |
| --- | --- | --- |
| Mechanism | Demonstrated: tmux 3.8 drops a pane's query while the attached terminal has not reported its background color, and never answers it later | Not demonstrated |
| Link to the recorded failures | Inferred | None shown |
| Repair | A gate in the rig, commit `7f84eaa` | None |
| The 20 runs of the completion bar | Not run | Not run |

### Orca

The loss was shown with a fake terminal, and by holding Orca's answer back: 12 of
12 probes went unanswered before the fix and were answered after it. The gate
(`rig/orca/labs/support/color_gate.mjs`) starts the program only once tmux
answers a background query, which fixes that loss.

That this is what happened in the recorded misses is inferred. 670 runs without
the fix never missed, and no original failing report exists. **A probe that times
out after the gate has passed means another cause.**

Six loaded runs without the fix, in two bursts, ended with "exited without
recording an exit status". The cause is unknown.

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

## The procedure

**Files:** Follow the two paths below. Change only the components that
cause the loss and their regression tests. Keep the existing baselines.

### Step 1: Locate each missing answer

Use the first failed reports from the width run if available. Compare a
single run with the loaded run below, recording the revision, versions,
private tmux socket, terminal readiness, query write, response bytes and
read deadline for each session. Keep traces outside the source tree.

| Path | Where to trace | What must be explained |
| --- | --- | --- |
| Orca, tmux, batch | `rig/orca/labs/support/terminal_session.mjs`, `rig/probe/src/probe_sections/mod.rs` and `rig/probe/src/armed_color.rs` | Which boundary loses the OSC 11 background answer when terminals start together |
| iTerm2 VM, full tmux | `rig/iterm2/driver/guest_scripts.py`, `driver/scenarios/__init__.py` and `driver/wait_helpers.py` under `rig/iterm2` | Where the OSC 4 palette round trip before or after the clipboard operation stalls |

Establish each cause separately. If either is unknown, keep ATK-30 open
and stop the handoff. Twenty lucky passes cannot explain a missed answer.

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
node --test rig/orca/test/terminal_session.test.mjs
cargo test --locked -p rig-probe
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_outer_terminal_fence_unit.py'
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
```

All must pass. Keep deadlines bounded. Do not add fixed waits, rerun a failed probe automatically or make
answers optional. Commit the tested changes, including new test files,
and run the proof on that clean revision.

```sh
git add -u rig/orca rig/probe rig/iterm2
git diff --cached --stat
git commit -m "fix(rig): preserve color replies under tmux"
```

### Step 3: Verify 20 loaded Orca runs and 20 full tmux VM runs

Reserve four background Orca terminals and the iTerm2 VM. Each concurrent
build has its own target (ATK-31). Warm each target before starting the
four runners together. Run the complete VM scenarios one at a time so
the palette queries actually run. Keep the reports and diagnostics.

```sh
python3 -B - <<'PY'
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import os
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
        subprocess.run(["node", "rig/xterm/src/expected_compare.mjs", report,
                        "rig/expected/" + baseline], stderr=errors, check=True)

def loaded_probe(index, barrier):
    barrier.wait(timeout=60)
    measure(f"orca-{index}.jsonl", ["./rig/orca/run.sh", "--tmux", "full",
            "capability_probe"], "orca-tmux.json", lanes[index % 4])

with ThreadPoolExecutor(max_workers=4) as pool:
    for start in range(0, 20, 4):
        group = threading.Barrier(4)
        jobs = [pool.submit(loaded_probe, start + lane, group) for lane in range(4)]
        for job in jobs:
            job.result()
for index in range(20):
    measure(f"iterm2-{index}.json", ["./rig/iterm2/run.sh", "capability_probe",
            "--tmux", "full"], "iterm2-tmux-full.json", os.environ)
PY
```

Require 40 successful comparisons and positive evidence of each color
answer, including both guest fences around the clipboard operation. Verify the Orca sessions overlapped.
Preserve any first failure and return to Step 1. Record the causes, fix
revision, regression tests, counts and report locations with ATK-30.
Only a complete clean series on the repaired revision opens the gate
for `m3-term-input`.
