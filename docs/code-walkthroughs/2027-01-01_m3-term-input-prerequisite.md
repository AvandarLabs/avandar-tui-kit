# Stricter color checks and failure records in the terminal test rig

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>20</td><td>Insertions (+)</td><td>1,328</td></tr>
> <tr><td>Added</td><td>8</td><td>Deletions (-)</td><td>237</td></tr>
> <tr><td>Deleted</td><td>1</td><td>Net change</td><td>+1,091</td></tr>
> </table>

</small>

## 1. Purpose

The toolkit's test rig<sup> G31</sup> runs example programs in real terminals and compares what each terminal answers with a recorded report<sup> G28</sup>. Under tmux<sup>G38</sup>, a program that asks for the terminal's background color, or for one of its palette colors<sup> G24</sup>, sometimes got no answer. The project allows no flaky test, and the next piece of work, reading keys and pastes, relies on these answers. Looking for the cause exposed gaps in the rig: in Orca, a program under tmux could be started on a cut-off color answer, and a run that ended without an exit status<sup> G9</sup> left little to read. In iTerm2, the rig could count a reply to a question it had not asked yet, and kept no record of a reply that was lost.

This change:

- Starts a program under tmux<sup>G38</sup> in Orca only after a complete background color answer, except under tmux 3.3, where it starts at once as before (§5).
- Keeps evidence about each Orca run for diagnosing a failure, and times some runs so a later check can show that four ran at once (§6).
- Counts an iTerm2 palette reply only when its question was sent before the rig<sup>G31</sup> read the reply, and records and checks these exchanges (§7).
- States what the later runs did and did not show: neither recorded color failure is shown to be fixed, and the missing exit status<sup> G9</sup> is still unexplained (§8). One demonstrated cause of a lost answer in Orca was repaired before this change, but it is not shown to be the recorded failure.

It changes only the test rig<sup> G31</sup> and the docs. No library crate changes, and no input code is added.

## 2. Decisions made for you

These choices were recorded while this work was planned and built. The first ones reach well beyond this change. The last four (§2.11 to §2.14) change checks that later work has to pass: they are recorded in the specs and plans later, not in this change, so the docs and plan here still show the earlier checks. Huckleberry and brain are the apps at `jpsyx/huckleberry-cli` and `jpsyx/brain`.

### 2.1 Size of a change

Keep each change independently testable. Split large crates by module family and move real callers early so interface gaps surface in time. Each app’s changes run in order because they share files.

### 2.2 Shared edits

Only disjoint registration rows<sup> G29</sup> and derived lockfile updates may overlap. Order shared code, feature keys, glue<sup>G12</sup> and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.

### 2.3 Background and color

Use the background reply when available and an unknown palette when absent. Respect `NO_COLOR` throughout Huckleberry. Map its eleven additional roles<sup> G1</sup> for every palette and retain cues besides color for selection, bars and averages.

### 2.4 Human release checks

A person judges the affected palettes and scrolling before a release, including any authorized app push that itself publishes. Engineering checks still gate landing. Record the judgment and retest changes before release.

### 2.5 Crate boundaries

The design uses one roadmap and seven crate specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The brain upgrade can start independently. Platform behavior and the editor choice require evidence in the slices that own them.

### 2.6 Visible behavior during adoption

Over detected SSH send only OSC 52<sup> G23</sup>, report the attempt as unconfirmed and refuse unavailable routes or text over 74,000 bytes before writing. This avoids changing a remote clipboard or copying a truncated prefix.

### 2.7 Complete capabilities only

Keep a new crate at `publish = false` and outside the umbrella<sup>G39</sup> until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features in every crate and package publishable crates with their dependencies. Publication requires separate approval.

### 2.8 Verification and integration

Prove paste, drain<sup>G6</sup>, background replies and clipboard routing in the applicable configurations here. Keep typed text and clipboard contents out of diagnostics. Test delayed and absent replies against the measurements.

### 2.9 Report a blocked clipboard route in brain

In brain, refuse a known blocked tmux<sup>G38</sup> clipboard route without writing bytes. Explain that tmux blocked the copy and name `set-clipboard on` as an option. Change no setting. Stock tmux<sup> G34</sup> drops the request, so reporting success would leave stale clipboard text. Preserve OSC 52<sup> G23</sup> inside tmux and over SSH, distinguish unknown capabilities and iTerm2 control-mode<sup>G4</sup> forwarding from a known block, and report any OSC 52 write as sent and unconfirmed.

### 2.10 Approval for planning

The revised roadmap and seven crate specifications are approved as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded user choices and closeout retain their separate approval requirements.

### 2.11 Review the color gate fix separately and prove the original probe before finishing input

Review the complete OSC 11<sup> G22</sup> check (ATK-68<sup>G35</sup>) and failure diagnostics on their own. Only ATK-68 can close on that landing. After verifying the landed change, updated prerequisites and runner tests, start input Tasks 1 through 13a. The historical iTerm2 palette deadline and six damaged Orca launches remain unexplained. The 200 Orca runs and 44 VM runs were diagnostic. They count for none of the required proof.

Keep ATK-74<sup>G35</sup> before Task 13 and ATK-32 in Task 13a. Before Task 14, input landing or labs, keep the original probe<sup> G21</sup> and require 40 unchanged full tmux<sup> G11</sup> comparisons on one clean committed revision. Run five groups of four loaded<sup>G17</sup> Orca sessions and 20 consecutive serial iTerm2 VM probes<sup>G26</sup>. Every report must show a background answer. Each VM clipboard form needs two matching palette replies before the write and one after. Preserve the first failure and stop for diagnosis, a failing regression and a repair. Never replace a failed run. Verify the landed revision and evidence before migration. Keep the 13-configuration migration, frame checks and Windows restoration requirements.

The MS-3<sup>G19</sup> input work<sup> G16</sup> owns ATK-30<sup>G35</sup> and ATK-72 through diagnosis. A passing series establishes current behavior only. Preserve the old probe<sup>G26</sup> revision and diagnostics. Carry both issues through migration if necessary. Require causes, deterministic regressions and repairs, with a qualifying series on the repaired revision for ATK-30, before roadmap acceptance or any first release, whichever comes first. Stop sooner on any recurrence. If evidence is still missing at that boundary, stop for a new decision.

### 2.12 Prove four-way overlap

In one of 30 loaded<sup>G17</sup> full tmux<sup> G11</sup> groups the four sessions missed each other. For the proof only, bring four distinct live panes<sup>G25</sup> to a bounded rendezvous<sup>G30</sup> after their individual color gates<sup> G3</sup> and release them together. Record identities, ready times, release and end on the same monotonic clock<sup> G18</sup>. Require a common live interval in every group and verify all four probes<sup>G26</sup> actually ran together. Time waiting before launch or recording an end after exit cannot establish that. Abort on a failed or missing peer, duplicate or stale marker, timeout or incomplete overlap. Keep the evidence separate from report contents.

### 2.13 Require a verified launch on every run

ATK-72<sup>G35</sup> no longer blocks starting the series. The six earlier damaged commands never ran the intended program. The changed command and subsequent clean runs do not explain why. Require the run’s own start, complete report, successful status and terminal exit. A missing start or status stops the series. Keep both negative tests and preserve only the affected run’s private diagnostics. No personal shell configuration change is needed.

### 2.14 Check both drag paths and use the shared Orca command reader

One of 44 full tmux<sup> G11</sup> VM runs recorded the left drag from (7,7) to (12,7) instead of (12,6) to (18,6) after all palette checks passed. Record it with ATK-32<sup>G35</sup> in Task 13a. Diagnose both this case and the plain missing endpoints, test and fix each demonstrated cause and prove the complete gesture in 20 consecutive plain and 20 consecutive full tmux VM runs. The latter may be the same 20 as §2.11 if they satisfy both sets of checks on the repaired revision.

The runner now names the directory once as `$d`. In the Orca test fakes for `m7-pty-pane`, `m7-pty-render`, `m10-keys` and `m9b-document-editing`, use `readCommandPaths` from `rig/orca/test/command_paths.mjs` for log and exit files. Read the render test’s `--print` separately. Check the suite and remove obsolete log and exit matchers.

## 3. Background technical context

```text
rig/
├── probe/
├── expected/
├── tmux/
├── orca/labs/support/
│   ├── color_gate.mjs          (changed)
│   ├── run_record.mjs          (new)
│   └── terminal_session.mjs    (changed)
└── iterm2/driver/
    ├── guest_scripts.py        (changed)
    ├── scenarios/              (changed)
    └── wait_helpers.py         (changed)
```

<small>

| Unit | What it is |
| --- | --- |
| `probe` | The **capability probe<sup> G26</sup>**: an example program that asks the terminal what it supports, such as its background color, and logs the answers as JSON lines. With `--osc52`, it also tries to copy a test string to the clipboard. |
| `expected` | The recorded reports<sup> G28</sup>, one or more files for each terminal, that a new report from the probe<sup>G26</sup> is compared with. Runs under tmux<sup>G38</sup> have their own files, and Orca has one for stock and full together. |
| `tmux` | The two tmux<sup>G38</sup> configurations the rig<sup>G31</sup> runs under. **Stock** changes no setting, and **full** turns on options that include clipboard access and passthrough of a program's escape sequences. |
| `color_gate.mjs` | The program the Orca runner<sup> G20</sup> puts ahead of a program under tmux<sup>G38</sup>: it waits until tmux can answer a background color question. |
| `run_record.mjs` | New. Writes what an Orca run records about itself, and checks the times of a timed run<sup> G37</sup>. |
| `terminal_session.mjs` | The Orca runner<sup> G20</sup>. It opens an Orca terminal, types the command that runs a program in it, and reads back the program's log and exit status<sup> G9</sup>. |
| `guest_scripts.py` | Holds the Python that the iTerm2 driver<sup>G7</sup> copies into the virtual machine, including the guest runner<sup> G14</sup>. The guest runner runs the program inside an iTerm2 session and writes its result for the host<sup>G15</sup>. |
| `scenarios` | The iTerm2 driver's<sup>G7</sup> test sequences. The clipboard one launches the probe<sup>G26</sup> once for each way of sending the copy it tests: `plain`, wrapped for `tmux`, or `both`. |
| `wait_helpers.py` | The checks the iTerm2 driver<sup>G7</sup> on the host<sup>G15</sup> waits on and verifies with, such as whether the probe<sup>G26</sup> is ready. |

</small>

The iTerm2 fence<sup>G10</sup> tests also moved from one file into a directory, `rig/iterm2/tests/test_outer_terminal_fence_unit/`.

## 4. Shape of the solution

The change has two independent parts, one for each terminal the color losses were seen in. Both make the rig<sup>G31</sup> stricter about what counts as an answer, and make a failed run leave evidence behind.

In Orca, a script on the development machine (the **runner**) opens an Orca terminal and types one shell command into it. That command now records that it started, waits under tmux<sup>G38</sup> until tmux answers a background color question, runs the program, and records how it ended. The runner and the command both write into a temporary directory that belongs to that one run.

iTerm2 runs inside a macOS virtual machine. In the clipboard probes<sup>G26</sup> under stock or full tmux<sup> G11</sup>, a small Python wrapper inside the terminal (the **guest runner<sup> G14</sup>**) asks iTerm2 for a palette color<sup> G24</sup> twice before the program and once after it, as proof that output is getting through tmux<sup>G38</sup>. It now records those exchanges in a file, and the **driver<sup>G7</sup>** on the host<sup>G15</sup> checks them.

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 420}}}%%
flowchart TD
  subgraph orca["Orca path: the program runs in an Orca terminal"]
    direction TB
    runner["Orca runner on the host<br/>(terminal_session.mjs)"]
    pane["Command typed into the terminal:<br/>start marker, color gate, program, exit status"]
    directory["This run's temporary directory"]
    runner -->|"types the command"| pane
    pane -->|"writes marker, log, times, status"| directory
    runner -->|"writes command<br/>and session, reads status,<br/>saves screen on failure"| directory
  end
  subgraph iterm["iTerm2 path: the program runs in a virtual machine"]
    direction TB
    guest["Guest runner: palette questions<br/>before and after the program"]
    record["This session's exit record:<br/>answered exchanges and a trace"]
    driver["Host driver: checks the exchanges,<br/>logs them, keeps the record"]
    guest -->|"writes"| record
    driver -->|"reads"| record
  end
  orca ~~~ iterm
```

> *All new evidence goes to files and to standard error. The JSON report that is compared with the recorded answers has the same fields as before.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **color gate<sup> G3</sup>** | The check that holds a program back under tmux<sup>G38</sup> until tmux can answer a background color question. |
> | **exit record<sup> G8</sup>** | A small file the guest runner<sup> G14</sup> writes when a session ends, with its exit status<sup> G9</sup> and what it observed. |

## 5. Under tmux in Orca, a program starts only after a complete background color answer

This part fixes ATK-68<sup>G35</sup>, a flaw in a check that already existed: what has to arrive before a program under tmux<sup>G38</sup> is started.

tmux<sup>G38</sup> answers a program's background color question from what the outer terminal told it. Until that answer arrives, tmux drops the question and never answers it later. The **color gate<sup> G3</sup>** (`color_gate.mjs`) therefore asks first, and starts the program only once tmux answers. It sends the color question (`OSC 11`) together with a device attributes question<sup> G5</sup>, which is always answered and in order, so the arrival of the device reply means the color question has been dealt with. As before this change, the gate does not wait under tmux 3.3, which never asks the outer terminal for its colors: a program there starts at once. Elsewhere, the gate repairs the one demonstrated cause of a lost answer in Orca. That this cause is what happened in the recorded failures is inferred, not shown (§8).

### The Problem

Before this change the gate<sup> G3</sup> passed when the reply held the prefix `ESC ] 11 ; rgb:`, whatever followed it.

### The Solution

**File: `rig/orca/labs/support/color_gate.mjs`**

```javascript {2,7,12,13}
// All three channels, ended by BEL or ST (ESC backslash).
const COLOR_REPLY_PATTERN = /\x1b\]11;rgb:[0-9a-fA-F]{1,4}(?:\/[0-9a-fA-F]{1,4}){2}(?:\x07|\x1b\\)/;
...
export function waitForColorAnswer(terminal, timeoutMs) {
  ...
      if (isDone || !DEVICE_REPLY_PATTERN.test(received)) return;
      if (COLOR_REPLY_PATTERN.test(received)) {
        ...
        resolve();
        return;
      }
      received = '';
      terminal.write(COLOR_QUERY);
  ...
}
```

| What arrives before the device reply | Before | Now |
| --- | --- | --- |
| `rgb:2323/2727/2e2e` and a terminator<sup>G36</sup> | Passes | Passes |
| The prefix `rgb:` and nothing else | Passes | Asks again |
| Two channels, or an empty third one | Passes | Asks again |
| Three channels with no terminator<sup>G36</sup> | Passes | Asks again |
| No color value at all | Asks again | Asks again |

The wait is bounded as before: half of the run's own time limit, so that a gate that gives up is still reported. The flaw was shown with constructed input only, and no recorded failure is attributed to it.

## 6. Each Orca run keeps evidence about how it failed

This part is about ATK-72<sup>G35</sup>, six runs, started while other terminals were busy, that ended with "exited without recording an exit status<sup> G9</sup>". It is also about what the planned **proof runs<sup> G27</sup>** (the repeated runs that must pass before input work<sup> G16</sup> is finished, §2.11) have to show: that four probes<sup>G26</sup> ran at once. It adds evidence and does not claim a fix.

### 6.1 The typed command names the run directory once and records its own steps

The runner types the whole command into a terminal's shell. Typed input above 1024 bytes can be lost while a shell starts, and the command now has more steps, so the run directory is assigned once to `$d`. In a timed run<sup> G37</sup> (a full tmux<sup> G11</sup> probe<sup>G26</sup> run that records when it ran, §6.3), the paths of Node and of the gate<sup> G3</sup> script are assigned to `$n` and `$g`. For such a run the command is the following, with the long paths replaced by placeholders:

```sh
d='<run directory>';echo $$ $(date +%s) >"$d/started"; n='<node>';g='<color_gate.mjs>';"$n" "$g" 10000 "$d/interval" 2>"$d/color_gate.log" && '<program>' '--log' "$d/probe.jsonl" '--batch'; echo $?>"$d/exit_code"; "$n" "$g" end "$d/interval"
```

Under tmux<sup>G38</sup> the runner does not type this string directly: it types a `tmux new-session` command that runs it inside the pane<sup>G25</sup>, followed by `; exit`.

```mermaid
flowchart TD
  started["Write the start marker: process ID and time"]
  gate["Under tmux only: wait for a complete color answer<br/>(a timed batch then marks its ready time)"]
  program["Run the program"]
  status["Write the exit status"]
  ending["Timed batch only: mark the end time"]
  started --> gate
  gate -->|"answered, or no tmux"| program
  gate -->|"gave up"| status
  program --> status
  status --> ending
```

> *The start marker<sup> G33</sup> is written first, so a missing marker means the pane<sup>G25</sup> command never started. The end time is taken after the status is written, so it is a little late.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **timed batch<sup> G37</sup>** | A full tmux<sup> G11</sup> probe<sup>G26</sup> run that records when its program was ready and when it ended. |

### 6.2 A run with no exit status now says whether its command ever started

The runner writes `command.txt` and `session.json` before it asks Orca for a terminal, and adds the terminal's handle and the return time to `session.json` afterwards. The two files say what was typed and when. The start marker<sup> G33</sup> alone separates two failures that used to share one message:

| Start marker | Message |
| --- | --- |
| Present | the program exited without recording an exit status<sup> G9</sup> |
| Absent | the pane<sup>G25</sup> command never started: the terminal ended without its start marker<sup> G33</sup> (under tmux<sup>G38</sup>, tmux itself may have failed to start) |

Before the terminal is closed, the runner also saves what `orca terminal read` returns to `screen.json`: the rendered screen, and up to 2000 lines of what the terminal has printed. It does so after a missing status and after a failed wait for the terminal to end. A read that fails is recorded in the file in place of the text, and never replaces the failure being reported.

**File: `rig/orca/labs/support/terminal_session.mjs`**

```javascript {5,9-10}
    async waitForExit() {
      const directory = path.dirname(paths.exitPath);
      const saveText = () => saveTerminalText(driver, terminalHandle, directory);
      await driver.waitExit(terminalHandle).catch(async (error) => {
        await saveText();
        throw error;
      });
      if (!fs.existsSync(paths.exitPath)) {
        await saveText();
        assert.fail(describeMissingStatus(directory));
      }
      return Number.parseInt(fs.readFileSync(paths.exitPath, 'utf8'), 10);
    },
```

The directory is removed after a successful run, as before, and kept after a failed one. The saved screen can hold a shell prompt, startup output and history, so read it before sharing it. Interactive labs wait for the program to be ready before they wait for the exit: if their pane<sup>G25</sup> never starts, they report a timeout and save no screen, and only the missing `started` file shows it.

### 6.3 A full tmux probe run fails unless it recorded when its program ran

The planned proof starts four probes<sup>G26</sup> at once and has to show that all four were live at one time. Starting them together cannot show that, so each full tmux<sup> G11</sup> capability probe batch<sup>G2</sup> takes two times from the machine's monotonic clock<sup> G18</sup>: ready, after the gate<sup> G3</sup> passes, and end, after the program has ended. `color_gate.mjs` writes both through `run_record.mjs`: it appends the ready time once the gate passes, and the typed command runs it a second time to append the end time.

**File: `rig/orca/labs/support/run_record.mjs`**

```javascript {4,5}
export function reportInterval(intervalPath) {
  const text = fs.existsSync(intervalPath) ? fs.readFileSync(intervalPath, 'utf8') : '';
  const [, ready, end] = text.match(INTERVAL_PATTERN) ?? [];
  if (ready === undefined || BigInt(ready) >= BigInt(end)) {
    throw new Error(`the batch has no live interval: its marks are ${JSON.stringify(text)}`);
  }
  process.stderr.write(`ATK30_INTERVAL ${ready} ${end}\n`);
}
```

The file must hold exactly one ready time followed by one later end time. The end time is taken only after the program has ended, so an interval is slightly too long (20 to 23 ms on an idle machine), and a group with a small overlap proves nothing. §2.12 therefore asks for more than these two times before the proof counts. This is a new way for a run to fail: a batch<sup>G2</sup> whose program succeeded but whose times are missing, partial or repeated is now an error.

Overlap in pairs is not enough. With intervals (0, 10), (5, 15), (12, 22) and (18, 30), each overlaps the next, yet no instant is inside all four. The rule is that the latest ready time precedes the earliest end time. The proof runs<sup> G27</sup> apply this rule with the script in `docs/tmux-color-answers.md`; `assertFourWayOverlap` in `run_record.mjs` states the same rule so it can be tested, and the runner itself does not call it.

The Node tests that stand in for Orca now read the run's file paths out of the typed command with one shared helper, `rig/orca/test/command_paths.mjs`.

## 7. The iTerm2 rig counts a palette reply only if its question was sent before the reply was read

This part is about the other unanswered color question: a palette color<sup> G24</sup> asked for under tmux<sup>G38</sup> in iTerm2, which once got no reply. It tightens what counts as an answer and records every exchange, so that a recurrence can be read.

The three clipboard probes<sup>G26</sup> under stock and full tmux<sup> G11</sup> are **fenced<sup>G10</sup>**: the guest runner<sup> G14</sup> completes two palette exchanges (**round trips<sup> G32</sup>**) before the program and one after it, to show that tmux<sup>G38</sup> is passing output through to iTerm2. It asks for palette entry<sup> G24</sup> 16, then 17, and so on, asks again after one second without an answer, and gives each fence ten seconds.

### 7.1 A reply is judged by what had been asked when its first byte was read

#### The Problem

Before this change, a round trip<sup> G32</sup> accepted a reply for any index from its first question onward, including one not yet asked.

#### The Solution

Now the guest runner<sup> G14</sup> reads everything waiting before it writes a question, and notes for every byte read which questions had gone out by then.

**File: `rig/iterm2/driver/guest_scripts.py`**

```python {4-5,8,10}
def has_outer_round_trip(tty_fd, deadline, phase):
    ...
    while time.monotonic() < deadline:
        # Everything waiting is read before a query is written, so it cannot pass as that query's answer.
        if select.select([tty_fd], [], [], 0.05 if time.monotonic() < retry_at else 0)[0]:
            ...
            reply_buffer += received
            first_unasked += [next_palette_index] * len(received)
            ...
                if reply_index in asked_at and reply_index < first_unasked[reply.start()]:
            ...
        elif retry_at <= time.monotonic() < deadline:
            asked_at[next_palette_index] = trace_fence(phase, "query", index=next_palette_index)
            os.write(tty_fd, b"\\x1b]4;%d;?\\x1b\\\\" % next_palette_index)
            ...
```

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 420, 'nodeSpacing': 40, 'rankSpacing': 25}}}%%
flowchart TD
  waiting{"Is something<br/>waiting on the<br/>terminal?"}
  read["Read it, record it, and note<br/>which questions had been sent"]
  match{"A whole reply to<br/>a question of this<br/>round trip, asked<br/>before the reply's<br/>first byte was read?"}
  due{"Is a question<br/>due, and the<br/>deadline not<br/>passed?"}
  ask["Record and send a question<br/>for the next palette entry"]
  late{"Has the<br/>deadline<br/>passed?"}
  answered["Round trip answered"]
  failed["Fence failed: write the reason<br/>into the exit record and stop"]
  waiting -->|"yes"| read
  read --> match
  match -->|"yes"| answered
  match -->|"no"| late
  waiting -->|"no"| due
  due -->|"yes"| ask
  ask --> waiting
  due -->|"no"| late
  late -->|"no: wait a moment"| waiting
  late -->|"yes"| failed
```

> *A question is sent only when nothing is waiting, and none is sent after the deadline.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **round trip<sup> G32</sup>** | One palette color<sup> G24</sup> question sent through tmux<sup>G38</sup> and its reply read back. |
> | **fence<sup>G10</sup>** | The round trips<sup> G32</sup> made before and after a clipboard probe<sup>G26</sup>. |

For one round trip<sup> G32</sup> that starts at palette entry<sup> G24</sup> 16:

| What happens, in order | Counted | Why |
| --- | --- | --- |
| Ask 16, a reply for 17 arrives, ask 17, silence | No | 17 had not been asked when the reply was read |
| Ask 16, no answer, ask 17, the reply for 16 arrives | Yes, for 16 | Late, but 16 had been asked |
| Ask 16, half a reply for 17, ask 17, the other half | No | The reply began before question 17 |
| Ask 16, half a reply for 16, ask 17, the other half | Yes, for 16 | The reply began after question 16 |

One gap remains: a reply that arrives between the last read and the write of its question cannot be told apart from a real answer, and counts as one. A reply must also now hold exactly three color channels of one to four hex digits; before, any run of hex digits and slashes ahead of the terminator<sup>G36</sup> passed.

### 7.2 Every exchange goes into the session's exit record

The guest runner<sup> G14</sup> already wrote an **exit record<sup> G8</sup>**, a small JSON file in the folder the virtual machine shares with the host<sup>G15</sup>. It now also holds:

| Field | Contents |
| --- | --- |
| `fences` | One entry per answered round trip<sup> G32</sup>: the phase (`before` or `after`), the indices asked, the index answered, the reply bytes, and wall-clock and monotonic times |
| `fenceTrace` | Every question sent and every read, up to 200 events, then only a count of those dropped |

Order is judged on the monotonic clock<sup> G18</sup>, because the guest's<sup>G13</sup> wall clock can be stepped in the middle of a fence<sup>G10</sup>. Bytes already waiting when a fence starts are no longer discarded: they are read and traced. A terminal error during a fence is now written into the record as the failure reason, where before it ended the guest runner<sup> G14</sup> without one.

### 7.3 A fenced probe passes only if the driver can verify all three round trips

The host driver<sup> G7</sup> no longer relies on the guest runner's<sup> G14</sup> exit status<sup> G9</sup> alone. `interactive_steps.py` passes the record's `fences` on with the session's outcome, and for a fenced<sup>G10</sup> probe<sup>G26</sup> that exits successfully the driver checks those round trips<sup> G32</sup> itself:

**File: `rig/iterm2/driver/wait_helpers.py`**

```python {5-7}
def check_fence_round_trips(fences: object) -> None:
    """Raises unless `fences` shows two answered round trips before the program and one after."""
    trips = fences if isinstance(fences, list) else []
    is_proven = (
        tuple(trip.get("phase") for trip in trips) == EXPECTED_FENCE_PHASES
        and all(_is_answered_round_trip(trip) for trip in trips)
        and trips[0]["replyIndex"] < trips[1]["replyIndex"] < trips[2]["replyIndex"]
    )
    ...
```

Each entry also has to name an index that was asked, carry a whole reply for that index, and have a reply time no earlier than its question. When the check passes, the driver<sup>G7</sup> writes an `ATK30_TRIP` line per round trip<sup> G32</sup> and one `ATK30_FENCES <form> 2 1` line (two round trips before the program, one after) for the probe's<sup>G26</sup> clipboard form (`plain`, `tmux` or `both`) to standard error. When a fenced<sup>G10</sup> probe fails before its round trips have checked out, or they do not check out, the driver prints the whole record as `ATK30_TRACE`, or says there that no record exists. A failure after the check, such as in reading the clipboard, prints no record. When `RIG_ITERM2_LOG_DIR` is set, each record is also saved there, named for the session and the tmux<sup>G38</sup> configuration. A failure to save it is reported and never replaces the probe's own failure.

Probes<sup>G26</sup> under `tmux -CC` or without tmux<sup>G38</sup> are not fenced<sup>G10</sup>, and the report of a clipboard probe has the same fields as before.

## 8. Later runs do not show that the unanswered color questions or the missing exit status are gone

This part says how far the evidence goes. `docs/tmux-color-answers.md` and the task files carry the same findings about the earlier runs, but do not record the landing checks at the end of this section.

| Question | What was shown | What was not |
| --- | --- | --- |
| Orca background color unanswered | tmux<sup>G38</sup> drops a question asked too early; the gate<sup> G3</sup>, already in place before this change, repairs that demonstrated cause | That this cause is what happened in the recorded misses, so the recorded failure is not shown to be fixed |
| Gate accepts a cut-off answer (ATK-68<sup>G35</sup>) | Shown with constructed input, and fixed here | Any recorded failure caused by it |
| Orca run with no exit status<sup> G9</sup> (ATK-72<sup>G35</sup>) | All six ran a damaged command line (the end of the typed command joined to an earlier runner's command), so the program never started; the 1024-byte line limit is ruled out | Why the input was damaged |
| iTerm2 palette question unanswered | In 74 sessions, slow replies lost six questions and asking again recovered each | What happened in the recorded failure |

Diagnosis runs, each on a revision of this change earlier than the final one:

- **200 loaded<sup>G17</sup> Orca runs** at `cee2c0d` all passed, and every tmux<sup>G38</sup> run got the background color. In one of 30 full tmux<sup> G11</sup> groups the four intervals did not all overlap. The gate<sup> G3</sup>'s reply pattern changed slightly afterwards.
- **44 full tmux<sup> G11</sup> iTerm2 runs** at `100661e` had no fence<sup>G10</sup> failure. In one, the probe<sup>G26</sup> that writes the report got no background color within 2 seconds, so the report did not match the recorded one. In the same 44 runs, 88 of the 130 sessions that test input or a crash also recorded no color answer. This resembles the Orca failure but was not traced in iTerm2. Another run failed later on a pointer drag. In 17 of the 44 runs, including that one, tmux<sup>G38</sup> ran through a logging wrapper with a cleared environment. The stricter reply rule, the reply pattern and the deadline check for questions came after these runs.
- **One more full tmux<sup> G11</sup> iTerm2 probe<sup>G26</sup> run**, at `c6d2369`, a revision with the final iTerm2 driver<sup>G7</sup>, matched its recorded report<sup> G28</sup> with every fence<sup>G10</sup> line present.

**Landing checks** ran on `92cd1e0`, the final revision, which merges `main` at `1bf64f5` and changes nothing under `rig/` in doing so. Each live run and test suite ran once, and none of them counts toward the proof runs<sup> G27</sup>.

- **All six live setups matched their recorded reports<sup> G28</sup>.** The probe<sup>G26</sup> ran in Orca and in iTerm2, each without tmux<sup>G38</sup>, under stock tmux<sup> G34</sup> and under full tmux<sup> G11</sup>; Orca's two tmux setups share `rig/expected/orca-tmux.json`.
- **Every batch<sup>G2</sup> run got a background color,** and both iTerm2 tmux<sup>G38</sup> runs had every fence<sup>G10</sup> line. For Orca's two tmux runs, tmux also started with a cleared environment, which the committed runner does not do itself.
- **Six iTerm2 sessions under tmux<sup>G38</sup> recorded no color answer:** in both the stock and full runs, the three sessions that test input or a crash. They are not fenced<sup>G10</sup>, the recorded reports<sup> G28</sup> do not compare their color answers, and they were not traced.
- **The test suites passed.** `cargo test --workspace --all-features` passed 1524 tests, the Orca Node suite 83 (against fake terminals), the iTerm2 Python suite 159, and the suite for xterm.js, the terminal emulator inside Orca and VS Code, 202 with 2 Windows tests skipped.
- **Not run:** the Linux container, any live run on Windows, and the 40-comparison proof of §2.11.

## 9. Design decisions in this change

- **The Orca gate starts a program under tmux<sup>G38</sup> only on three color channels and a terminator<sup>G36</sup>.** The rejected check accepted the `rgb:` prefix alone, which a cut-off answer also has. A tmux version that answers in another form would now time out, which would call for a wider pattern.
- **New evidence goes to files and standard error, never into the report.** Adding fields to the report was rejected, because the comparison with the recorded answers must read it unchanged. A comparison that ignores named diagnostic fields would remove that reason.
- **The typed command names long paths once, as shell variables.** Spelling each path where it is used was rejected, because typed input above 1024 bytes can be lost in a starting shell. A runner that no longer types its command would not need this.
- **The pane<sup>G25</sup> writes a start marker<sup> G33</sup> before it does anything else.** Inferring everything from a missing exit status<sup> G9</sup> was rejected, because it cannot say whether the command ever ran.
- **A run's end time is taken by a second process after the program ends.** The runner's own launch and cleanup times were rejected, because they do not measure when the program was live, and so was the probe's<sup>G26</sup> ready file, which it writes only after its summary. The late end time would matter if an overlap were only a few tens of milliseconds.
- **Only unattended probe<sup>G26</sup> runs under full tmux<sup> G11</sup> are timed.** Timing every batch<sup>G2</sup> was rejected because the planned proof uses full tmux only.
- **A palette reply counts only for a question sent before the reply's first byte was read.** The earlier rule, any index from the round trip's<sup> G32</sup> first question onward, accepted answers to questions not yet asked. A trace showing a real reply rejected would reopen it.
- **Reply order is judged on the monotonic clock<sup> G18</sup>.** The wall clock was rejected for ordering because it can be stepped; it is still recorded, to line the trace up with other logs.
- **The record of the iTerm2 palette exchanges keeps every question sent and every read, up to 200 events.** Keeping only answered round trips<sup> G32</sup> was rejected, because a lost reply is diagnosed from what else was read. No reason is recorded for the figure of 200.
- **A fenced<sup>G10</sup> iTerm2 probe's<sup>G26</sup> exit record<sup> G8</sup> is saved to disk only when `RIG_ITERM2_LOG_DIR` is set, and is printed whenever that probe fails before its round trips<sup> G32</sup> have checked out, or they do not check out.** The alternative is to save every fenced probe's record on every run; no reason is recorded for not doing so.

## 10. Deliberately not handled

- **Neither recorded color failure is shown to be fixed.** The one demonstrated Orca cause was already repaired by the color gate<sup> G3</sup> before this change, but that it is what was recorded is only inferred. No iTerm2 cause has been demonstrated, and ATK-30<sup>G35</sup> stays open.
- **The cause of the damaged command lines is unknown.** ATK-72<sup>G35</sup> stays open; the shorter command and the clean runs do not show a fix. Finding the cause needs a capture of what the shell's line editor receives when it fails, which the new records do not hold.
- **The proof runs<sup> G27</sup> have not been done:** 40 probe<sup>G26</sup> reports that match the recorded ones. They move to the end of the input work<sup> G16</sup> (§2.11), and the landing checks in §8 are not part of them.
- **The docs and plan here still show the earlier checks,** such as fixing ATK-72<sup>G35</sup> before the proof runs<sup> G27</sup> start. §2.11 to §2.14 are recorded there later.
- **Nothing yet makes four probes<sup>G26</sup> wait for each other,** so four probes that each pass may still never have been running at the same moment (§2.12).
- **The iTerm2 runner has no color gate<sup> G3</sup>,** and only its clipboard probes<sup>G26</sup> are fenced<sup>G10</sup>.
- **The input tasks of the `m3-term-input` plan are not part of this change,** and the plan stays in `docs/plans/`.

## 11. Open questions

There are no open questions for the reviewer.

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

Steps 1 to 9 are inspections that run no tests, and step 10 is an optional test run. None of them starts an Orca or iTerm2 session: the results already recorded are in §8. Run the commands from the repository root, on the branch under review.

1. Confirm that no library crate changed. The command prints nothing.

   ```sh
   git diff --stat 1bf64f5...92cd1e0 -- crates Cargo.toml Cargo.lock
   ```

2. Confirm that no recorded terminal answer or tmux<sup>G38</sup> configuration changed. The command prints nothing.

   ```sh
   git diff --stat 1bf64f5...92cd1e0 -- rig/expected rig/tmux
   ```

3. Open `rig/orca/labs/support/color_gate.mjs`. In `waitForColorAnswer`, check that it resolves only when a device reply<sup> G5</sup> has arrived and the text also matches `COLOR_REPLY_PATTERN`.
   - **Before this change:** any text holding `ESC ] 11 ; rgb:` passed once the device reply<sup> G5</sup> arrived. That included `rgb:` with no value, `rgb:2323/2727` (two channels), `rgb:2323/2727/` (an empty third one), `rgb:zzzz/2727/2e2e` (not hex) and `rgb:2323/2727/2e2e` with no terminator<sup>G36</sup>.
   - **Now:** the gate<sup> G3</sup> asks again after each of those. It passes only on three channels of one to four hex digits, ended by BEL<sup>G36</sup> or ST.
4. Open `rig/orca/labs/support/terminal_session.mjs`. In `buildProgramCommand`, check the order of §6.1: start marker<sup> G33</sup>, gate, program, exit status<sup> G9</sup>, end time.
5. In the same file, check in `waitForExit` that a missing exit status<sup> G9</sup> still fails the run, and in `withOrcaSession` that the directory is removed only after success.
6. Open `rig/iterm2/driver/guest_scripts.py`. In `has_outer_round_trip`, check the condition that compares `reply_index` with `first_unasked[reply.start()]`.
7. Open `rig/iterm2/driver/scenarios/__init__.py`. In `_run_single_osc52_probe`, check that `_log_fence_evidence` runs only for a fenced<sup>G10</sup> probe<sup>G26</sup> that exited successfully, and that `_keep_fence_trace` runs whether it passed or not.
8. Read what the runners now keep, and confirm that none of it reads environment variables into a file or a log.

   ```sh
   git diff 1bf64f5...92cd1e0 -- rig/orca/labs rig/iterm2/driver
   ```

9. Read `docs/tmux-color-answers.md` against §8. Among the tasks, only ATK-68<sup>G35</sup> is described as fixed. The demonstrated Orca cause is described as repaired by the gate<sup> G3</sup>, with its link to the recorded misses only inferred, and the proof runs<sup> G27</sup> are described as not run.
10. Optional: run the Orca Node tests, which include cases where the color gate<sup> G3</sup> passes and where it asks again. They need Node 22 or later on macOS or Linux. This command already passed at `92cd1e0`, with 83 tests, and a pass reports no failed test.

    ```sh
    node --test "rig/orca/test/*.test.mjs"
    ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Additional roles | A role is a named use of color in an app, such as a heading or a warning. These are the eleven that belong to Huckleberry alone, beyond the ones the toolkit gives every app. |
| **G2** Batch (batch run, batches) | A probe<sup>G26</sup> run that collects its report and exits by itself, with nobody typing or clicking. |
| **G3** Color gate (the gate) | The check that holds a program back under tmux<sup>G38</sup> in Orca until tmux can answer a question about the background color. |
| **G4** Control mode (control-mode, tmux -CC) | A tmux<sup>G38</sup> mode in which iTerm2 draws the tmux sessions as its own windows and tabs. |
| **G5** Device attributes question (device reply) | A request asking a terminal to identify itself. It is always answered, and in the order asked, so its reply shows that earlier questions have been handled. |
| **G6** Drain | Reading and discarding keys typed ahead, so that they never reach the app. |
| **G7** Driver (host driver) | The program on the development machine that runs the iTerm2 tests inside the virtual machine and checks the results. |
| **G8** Exit record | A small file the guest runner<sup> G14</sup> writes when a session ends, holding the exit status<sup> G9</sup> and what it observed. |
| **G9** Exit status | The number a program leaves when it ends, saying whether it succeeded. |
| **G10** Fence | Palette round trips<sup> G32</sup> made before and after a clipboard probe<sup>G26</sup>, to show that tmux<sup>G38</sup> is passing its output through to iTerm2. |
| **G11** Full tmux | tmux<sup>G38</sup> run with options that include clipboard access and passing a program's escape sequences through to the outer terminal. |
| **G12** Glue | The settings and small code that connect two of the toolkit's packages, such as what adds mouse support to another package when both are turned on. |
| **G13** Guest | The macOS virtual machine in which iTerm2 runs. |
| **G14** Guest runner | The small Python wrapper that runs the program inside an iTerm2 session in the virtual machine. |
| **G15** Host | The development machine, as opposed to the virtual machine. |
| **G16** Input work | The next piece of work: reading key presses and pastes in the toolkit. |
| **G17** Loaded (loaded run) | A run started while other terminals are running probes<sup>G26</sup> too. |
| **G18** Monotonic clock | A machine clock that only moves forward, so two of its readings can be put in order. |
| **G19** MS-3 | The third milestone in the repository's task list, which builds the toolkit's terminal package. This work belongs to it. |
| **G20** Orca runner | The script that opens an Orca terminal, types the command that runs a program, and reads back the result. |
| **G21** Original probe | The capability probe<sup> G26</sup> as it stands under `rig/probe`, before later work moves it into the toolkit's terminal package. |
| **G22** OSC 11 | The terminal request for the background color. |
| **G23** OSC 52 | The terminal request that puts text on the clipboard. |
| **G24** Palette color (palette entry) | One of the terminal's numbered colors. |
| **G25** Pane | One terminal screen inside tmux<sup>G38</sup>, or the terminal Orca opens for a run, in which the typed command runs. |
| **G26** Probe (capability probe, capability probes) | The example program that asks a terminal what it supports and writes the answers as a report. |
| **G27** Proof runs | The planned series of repeated runs on one unchanged version of the code that must all pass. |
| **G28** Recorded report (baseline) | The saved answers of one terminal and tmux<sup>G38</sup> setup, which a new probe<sup>G26</sup> report is compared with. |
| **G29** Registration rows | The lines each new package or feature adds to shared lists, such as the list of packages in the workspace. |
| **G30** Rendezvous | A point where several programs wait for each other before any of them continues. |
| **G31** Rig (test rig) | The toolkit's test setup under `rig/`, which runs example programs in real terminals and checks what happens. |
| **G32** Round trip | One palette color<sup> G24</sup> question sent through tmux<sup>G38</sup> and its reply read back. |
| **G33** Start marker | A small file the typed command writes first, showing that the command ran at all. |
| **G34** Stock tmux | tmux<sup>G38</sup> run with no setting changed. |
| **G35** Task number (ATK-30, ATK-32, ATK-68, ATK-72, ATK-74) | A number in the repository's task list under `docs/product-manager/`. ATK-30 is the unanswered color questions, ATK-68 the gate<sup> G3</sup> accepting a cut-off answer, ATK-72 the missing exit status<sup> G9</sup>, ATK-32 a missed mouse drag, and ATK-74 separate iTerm2 settings for each test session. |
| **G36** Terminator (BEL, ST) | The mark that ends a terminal's color reply: either the control character BEL, or ST, the two characters Escape and backslash. |
| **G37** Timed run (timed batch) | A full tmux<sup> G11</sup> probe<sup>G26</sup> run that records when its program was ready and when it ended. |
| **G38** tmux | A program that runs terminal sessions inside another terminal and sits between a program and that outer terminal. |
| **G39** Umbrella crate (umbrella) | The one package, `avandar-tui-kit`, that re-exports the other packages of the toolkit. |

</small>
