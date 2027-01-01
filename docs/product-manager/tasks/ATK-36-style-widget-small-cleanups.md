---
id: ATK-36
title: Tidy small points left in the style widgets
status: backlog
priority: low
assignee: jpsyx
labels: [tech-debt]
estimate: 2
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2026-12-31
---

# ATK-36: Tidy small points left in the style widgets

## Description

Found while reviewing slice `m4-style`. Small points: the `RoleStyles` length is the literal 11 instead of `Role::ALL.len()` (`style/palette.rs`); an error reads "1 of its words were found" (`error.rs`); `scripts/ci/check-features.sh` prints nothing when `cargo tree` fails; the reason in `clippy.toml` points crates without widgets at `cell_width`; `wrap_line_with_indent` builds every full-width row.

## Acceptance criteria

- [ ] Each point is fixed or recorded as intended.

## Notes

### Pointers (as of 2026-12-31)

- `crates/avandar-tui-widgets`, `scripts/ci/check-features.sh`, `clippy.toml`. The files reach `main` when `m4-style` lands.

### Log

- 2026-12-31 created.
- 2027-01-01 moved out of the milestone: due before nothing.
