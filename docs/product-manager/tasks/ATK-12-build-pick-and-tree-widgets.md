---
id: ATK-12
title: Build pick and tree widgets
status: todo
priority: medium
assignee: jpsyx
labels: [feature, release, adoption]
estimate: 13
project: PROJ-1
milestone: MS-12
cycle:
parent:
github:
blocked_by: [ATK-11, ATK-35, ATK-37]
created: 2026-11-21
updated: 2027-01-01
---

# ATK-12: Build pick and tree widgets

## Description

Add picker and tree families to `avandar-tui-widgets`, with their optional
dependencies and the huckleberry-cli adoption.

## Acceptance criteria

- [ ] Every M11 exit criterion in `docs/milestones.md` is satisfied.
- [ ] The plan lifecycle, release, adoption, verification, code review, and
      walkthrough are complete.

## Notes

### Pointers (as of 2026-11-21)

- `docs/milestones.md` - Read Milestone 11 for picker and tree modules,
  feature combinations, and adoption criteria.
- `docs/inventory/huckleberry-cli.md` - Locate fuzzy selection, lists, trees,
  navigation, and rendering behavior to replace.
- `docs/specs/` - Extend the widgets spec with settled pick and tree APIs before
  implementation.
- `docs/rules/tui.md` - Keep focus, selection, and keyboard navigation explicit
  and accessible.

### Log

- 2026-11-21 created from roadmap Milestone 11.
- 2027-01-01 the picker waits for the style corrections.
