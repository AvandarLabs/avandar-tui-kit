---
id: ATK-1
title: Build and adopt ratatui-mouse
status: done
priority: high
assignee: jpsyx
labels: [feature, terminal, release, adoption]
estimate: 13
project: PROJ-1
milestone: MS-1
cycle:
parent:
github:
blocked_by: []
created: 2026-11-21
updated: 2026-12-31
---

# ATK-1: Build and adopt ratatui-mouse

## Description

Write the M1 implementation plan, build `ratatui-mouse` to its settled spec,
release `v0.1.0`, and complete the three-stage adoption in dif.

## Acceptance criteria

- [ ] Every M1 exit criterion in `docs/milestones.md` is satisfied.
- [ ] The completed plan is deleted, the implemented spec is archived, and
      the required code review and walkthrough are complete.
- [ ] `v0.1.0` is tagged and dif's adoption is merged with its tests passing.

## Notes

### Pointers (as of 2026-12-23)

- `docs/milestones.md` - Read Milestone 1 first for scope, dependencies,
  cross-repository adoption steps, and exit criteria.
- `docs/archive/ratatui-mouse.md` and `docs/mouse.md` - The implemented
  design and its integration and surface contracts. The spec is archived and
  the toolkit plan is deleted because the toolkit side is built.
- The three-stage dif adoption plan (completed and deleted).
- `docs/testing.md` and `rig/` - The X1-X14 harnesses, the recorded human
  release judgments, and the commands to reverify each layer before a tag.
- `docs/inventory/dif.md` - Locate the mouse, selection, and pane behaviors
  that the new crate replaces during adoption.
  dif now lives at `apps/difit-wrapper/` in `AvandarLabs/avandar`. As of
  2026-12-23, five inventory paths no longer exist there (`src/config.rs`,
  `src/difit/transcript.rs`, `src/slug.rs`, `src/tui/control.rs`,
  `src/tui/session_meta.rs`), so re-check the inventory before adopting.

### Release criteria still open

Kept here from the deleted toolkit plan's Task 18.

- Pablo approves the full-branch review of `docs/mouse-m0-reconciliation`.
  Only then reverify, merge to `main`, and clean up the merged worktree.
- Tag `v0.1.0` only with separate approval for the tag and its push, and only
  on a clean `main` whose Windows CI passed. The human judgments are already
  recorded in `docs/testing.md`. No crates.io publishing in M1.
- Record the exact release commit in this task's log.
- Then follow the adoption plan in dif's own worktree and under dif's own
  rules. Keep this task open until dif's adoption is merged with its tests
  passing.
- During adoption, measure `Vt100Surface` on a dif pane with thousands of
  history rows. It copies a row and moves the viewport on every lookup, which
  is cheap for `mouse_lab` but unmeasured at that size.

### Log

- 2026-11-21 created from roadmap Milestone 1.
- 2026-11-22 implementation is in progress: crate and local terminal matrices
  are present, with Task 17 wiring CI and permanent docs. Windows runtime
  execution and the named human release judgments remain pending, followed by
  required closing reviews/walkthrough, release, and adoption. No acceptance
  criterion is closed by local implementation alone.
- 2026-12-23 toolkit implementation complete. Windows CI passes all three
  platforms. Pablo recorded the human judgments on 2026-12-22 and changed
  the edge-scroll interval from 50 ms to 60 ms, then confirmed 60 ms in the
  lab. The iTerm2 VM rig drift found while reverifying is fixed. The spec is
  archived and the toolkit plan deleted. Closing code review and walkthrough
  come next, then the release criteria above.
- 2026-12-30 confirmed `v0.1.0` at
  [1e360eb](https://github.com/AvandarLabs/avandar-tui-kit/commit/1e360ebf3729c8ec2f580488041d009b1da17e01).
  The [toolkit checks](https://github.com/AvandarLabs/avandar-tui-kit/actions/runs/52825749454)
  passed. [AvandarLabs/avandar#420](https://github.com/AvandarLabs/avandar/pull/420)
  adopts the tag with `vt100` in `apps/difit-wrapper`. All three steps
  passed dif's release tests. After review, 663 tests passed on each of
  macOS and Linux with one live test skipped. Windows ConPTY remains
  unverified in dif due to the same Unix-only build errors on its base.
  The restart repair in ATK-16 is part of the adoption PR. ATK-17 remains
  a separate decision about mouse input in scrollback.
- 2026-12-30 measured `Vt100Surface` in a 24 by 80 dif pane with 8,178
  history rows at offset 4,000. Median word lookup took 667 ns. Copying
  three rows took 2.71 µs and copying the full history took 7.19 ms
  (13.94 ms at the 95th percentile). Every sample restored the viewport.
- 2026-12-31 closed. [AvandarLabs/avandar#420](https://github.com/AvandarLabs/avandar/pull/420)
  merged into `develop` as
  [8a25af00](https://github.com/AvandarLabs/avandar/commit/8a25af00cb8f5905196c85d9bda7c87e141d0035).
