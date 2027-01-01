---
id: ATK-47
title: "avandar-tui-pty: A joiner at a line end turns a hard line break into a continuation"
status: backlog
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 2
project: PROJ-1
milestone: MS-7
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-47: A joiner at a line end turns a hard line break into a continuation

## Description

Found while reviewing slice `m7-pty-encoding`. Paths are under `crates/avandar-tui-pty/src/`.

Where: screen/clusters.rs:55-73 and 123-131, does_row_continue and is_emoji.

Reproduction at 4 columns with a real CRLF (J is U+200D): `ab` man J / box-drawing line U+2500 answers continued, expected not; Devanagari ka virama J / woman answers continued, expected not. `ab` man J / woman stays continued; `ab` man J / z stays not.

The Devanagari case is wrong only when the joiner is in one of the last two cells, for example with `abc` before it in 4 columns.

Remedy: require a pictographic join across the two boundary cells by grapheme segmentation; keep explicit wraps and the single empty edge gap. Land before a pane surface joins rows by this answer (m7-pty-render).

## Acceptance criteria

- [ ] The four cases, the printed-space negative and the split-family positives.
- [ ] `is_character_split` in the pane plan keeps no second version of the rule.

## Notes

### Pointers (as of 2027-01-01)

- The paths in the description reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 placed in slice `m7-pty-render`, before its Task 1; reproduction corrected.
