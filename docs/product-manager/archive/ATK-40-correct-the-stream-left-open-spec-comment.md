---
id: ATK-40
title: "avandar-tui-tasks spec: the has_stream_left_open comment still says reading was given up"
status: done
priority: low
assignee: jpsyx
labels: [tech-debt, docs]
estimate: 1
project: PROJ-1
milestone: MS-6
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-40: avandar-tui-tasks spec: the has_stream_left_open comment still says reading was given up

## Description

The comment on `has_stream_left_open` in the spec's code block is out of date: the rustdoc and the paragraph after step 5 say reading goes on. It is approved spec text, so the change needs the usual approval.

## Acceptance criteria

- [x] The first sentence reads "Something that left the child's group still held an output stream when the run stopped waiting for it." The second sentence stays.

## Notes

### Pointers (as of 2027-01-01)

- `docs/specs/avandar-tui-tasks.md`, comment in the code block on `has_stream_left_open` (around line 799).

### Log

- 2027-01-01 created.
- 2027-01-01 taken into slice `m6-tasks-reaping`; the wording is approved.
- 2027-01-01 done: delivered by slice `m6-tasks-reaping` (38e2ced).
