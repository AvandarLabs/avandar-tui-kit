---
id: ATK-35
title: Make the selection band visible on a pure black background
status: done
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 2
project: PROJ-1
milestone: MS-4
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2027-01-01
---

# ATK-35: Make the selection band visible on a pure black background

## Description

Found while reviewing slice `m4-style`. On a background of `Rgb(0,0,0)`, `Theme::from_background` gives the selected band `Rgb(6,6,6)`, a contrast of 1.04 to 1, so it cannot be seen. The code matches the spec, so the gap is in the spec's value. Slices `m4-dif-theme` and `m11-pick` use the selected role without a marker. One remedy: keep the band's lightness at 0.25 or more on a dark background. Due before `m4-dif-theme` lands.

## Acceptance criteria

- [x] On near-black backgrounds, `Rgb(0,0,0)` to `Rgb(6,6,6)`, the selected background has a contrast of about 1.25 to 1 or more.

## Notes

### Pointers (as of 2026-12-31)

- `crates/avandar-tui-widgets/src/style/theme.rs`, `Theme::from_background`, and the spec's value for the band. The files reach `main` when `m4-style` lands.

### Log

- 2026-12-31 created.
- 2027-01-01 criterion widened to near-black backgrounds. Due before `m4-dif-theme` merges.
- 2027-01-01 done: delivered by slice `m4-style-corrections` (94b19c5).
