---
id: ATK-37
title: Group portable text by the clusters that are actually drawn
status: done
priority: high
assignee: jpsyx
labels: [bug]
estimate: 5
project: PROJ-1
milestone: MS-4
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-37: Group portable text by the clusters that are actually drawn

## Description

Found while reviewing slice `m4-style`. Portable text is rewritten one source cluster at a time. Removing a zero-width character changes how its neighbours group, so one drawn glyph can answer with two source ranges, a span split can change a glyph, and `truncate_to_width` and `truncate_line` can cut differently. Example: wrap `U+1F1FA U+200B U+1F1F8 U+1F1E8 x` at width 4.

Nothing draws with this code yet. It is due before slice `m9a-document-view` merges and before any app adopts the widgets (`m4-dif-theme`, `m4-huckleberry-width`).

One direction: rewrite all clusters, segment the result and repeat until unchanged, without merging glyphs into wider indivisible units.

## Acceptance criteria

- [x] Each drawn grapheme is one entry with one source range, and every source byte is covered once, in order.
- [x] Splitting spans changes no symbol, and both truncators cut alike.
- [x] The work stays proportional to the length of the line.
- [x] The spec says that a cell's cluster is the cluster as drawn, and `m9a-document-view` still agrees with it.
- [x] The example above and a seeded differential test prove it, with no wall-clock assertion.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-widgets/src/style/portable.rs` (`portable_clusters`, `join_to_last`), `wrap.rs` (`source_at`, `column_of`) and `fit.rs` (the truncators). The files reach `main` when `m4-style` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 due before `m9a-document-view`, `m4-dif-theme` and `m4-huckleberry-width` merge.
- 2027-01-01 done: delivered by slice `m4-style-corrections` (94b19c5).
