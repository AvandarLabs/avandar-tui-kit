---
id: ATK-15
title: Gate tmux control-mode OSC 52 probes in the iTerm2 rig
status: backlog
priority: low
assignee: jpsyx
labels: [bug, terminal]
estimate: 2
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: [ATK-14]
created: 2026-12-23
updated: 2026-12-23
---

# ATK-15: Gate tmux control-mode OSC 52 probes in the iTerm2 rig

## Description

tmux discards queued pane output when a client exits, and drops OSC 52
forwards while a full redraw is pending. The xterm.js harness and the iTerm2
rig's stock and full tmux probes are now gated against both. The iTerm2
rig's `tmux -CC` (control mode) probes are not, because tmux forwards no
palette query for a control client, so the OSC 4 fence used for the other
modes does not work there. In theory a slow iTerm2 could lose a forwarded
copy when the pane closes. This has never been reproduced: every `-CC` probe
has updated the guest clipboard so far. Scheduled after all other milestones
by Pablo's 2026-12-23 decision, because it is a latent test-rig race, not a
toolkit bug.

## Acceptance criteria

- [ ] A deterministic reproduction (for example a stalled outer reader)
      shows the `-CC` loss, or shows tmux cannot lose it, before any fix.
- [ ] If the loss is real, the `cc-stock` and `cc-full` OSC 52 probes wait on
      a condition iTerm2 or tmux reports before the pane closes. No fixed
      sleeps.
- [ ] `./rig/iterm2/run.sh capability_probe all --tmux cc-full` (and
      `cc-stock`) pass, and cc-full still matches its baseline.

## Notes

### Pointers (as of 2026-12-23)

- `rig/iterm2/driver/guest_scripts.py` and `rig/iterm2/driver/wait_helpers.py`
  - The OSC 4 palette fence added for the stock and full tmux probes. Find a
  control-mode equivalent that tmux relays or answers.
- `rig/iterm2/driver/scenarios/__init__.py` and `matrix_probes.py` - Where
  the OSC 52 probes launch the pane per tmux mode.
- `docs/terminals.md` (tmux OSC 52 row) and `docs/testing.md` (Layer 6) -
  The best-effort forwarding note and the gate descriptions to extend.
- tmux source `control.c` and `server-client.c` - How control clients
  receive pane output and what is discarded when they exit.

### Log

- 2026-12-23 created from the iTerm2 matrix OSC 52 gating follow-up on the
  M1 branch (commit f80d7a1).
