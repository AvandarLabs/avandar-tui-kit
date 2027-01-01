---
id: ATK-30
title: Find why the capability probe sometimes gets no color answer under tmux
status: backlog
priority: medium
assignee: jpsyx
labels: [bug, testing]
estimate: 3
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2027-01-01
---

# ATK-30: Find why the capability probe sometimes gets no color answer under tmux

## Description

Found while building slice `m3-lab-files`. In live Orca under tmux, a background color query went unanswered when several terminals started at once: 2 of 16 runs at `637aa7d`, 2 of 20 with slice `m3-lab-files`, and 0 of 6 in full tmux runs alone. Once in iTerm2 under full tmux, a palette query got no answer through tmux and one rerun passed. The cause is not established, and the two may not share one. The project rule is no flaky tests.

## Acceptance criteria

- [ ] The Orca OSC 11 and the iTerm2 OSC 4 failure mechanisms are each demonstrated, with a deterministic regression test that failed before its repair.
- [ ] On one clean repaired revision, 20 probe runs under tmux in Orca with parallel load and 20 in iTerm2 full tmux all get answers.
- [ ] The repairs land before the earlier of roadmap acceptance or the first release.

The full [completion bar and procedure](../../tmux-color-answers.md) are in the docs.

## Notes

### Findings (2027-01-01)

- **Orca, one loss demonstrated and repaired:** tmux 3.8 drops a pane's OSC 11 query while the attached terminal has not reported its background color, and never answers later. Shown with a fake terminal and by holding Orca's answer: 12 of 12 probes unanswered before the fix, answered after. A gate in the rig (`7f84eaa`) fixes that loss.
- **Orca, the link to the recorded misses is inferred:** 670 runs without the fix never missed, and no original failing report exists. A probe timeout after the gate passes means another cause.
- **Orca, unexplained:** six loaded runs without the fix, in two bursts, ended "exited without recording an exit status". Each ran a damaged command line. Why is not shown (ATK-72).
- **iTerm2, not demonstrated:** 74 headless full tmux clipboard sessions passed. Four of them lost six palette queries, three before and three after the clipboard operation. Five replies came after tmux's 500 ms request expiry (582 to 1251 ms) and were dropped, and the sixth was cancelled by a previous late reply. The runner's second question recovered every time. A fake terminal that answers every query after 700 ms reproduces the recorded error text.
- **Orca, later runs:** 200 loaded runs at `cee2c0d` passed, and every tmux run got the background color. One of 30 full tmux groups lacked a four-way overlap, so the proof series can fail on overlap alone.
- **iTerm2, later runs:** 44 full tmux VM runs at `100661e` had no fence failure and no second question (maximum latency 310 ms). One run failed later on the left drag, which is not the fence. In 17 of the 44 runs, including that one, the guest tmux ran through a verbose wrapper with a cleared environment.
- **iTerm2, missing background color:** in another of the 44 runs the batch probe got no background color within 2 seconds. The run exited 0, but its report does not match `rig/expected/iterm2-tmux-full.json`. In the interactive and panic sessions, 88 of 130 recorded no color answer, while all 132 fenced sessions got one. This fits the loss shown for Orca, but it was not traced in iTerm2.
- **The series of 20 and 20 runs was not run.** One loss is undemonstrated, and ATK-72 has no known cause.

### Pointers (as of 2026-12-31)

- The probe drivers under `rig/`, and the iTerm2 guest script.

### Log

- 2026-12-31 created.
- 2026-12-31 must be fixed before slice `m3-term-input` starts.
- 2026-12-31 taken into slice `m3-term-guard`. Not completed there: see the next entry.
- 2027-01-01 stays open after `m3-term-guard`: neither failure cause is shown well enough. It must close before `m3-term-input` starts, with both failures reproduced by tests and repaired, then 20 of 20 Orca and 20 of 20 iTerm2 full tmux probes with replies.
- 2027-01-01 later rig runs and diagnostics added to the findings and to [what is known](../../tmux-color-answers.md).
- 2027-01-01 findings recorded above. The procedure moved to [`docs/tmux-color-answers.md`](../../tmux-color-answers.md).
- 2027-01-01 no longer blocks the start of `m3-term-input`, and ATK-72 no longer blocks the proof series. Stays open with the terminal input owner, due before the earlier of roadmap acceptance or the first release. This replaces the earlier entries that required it before input starts. Any recurrence blocks the affected work at once.
