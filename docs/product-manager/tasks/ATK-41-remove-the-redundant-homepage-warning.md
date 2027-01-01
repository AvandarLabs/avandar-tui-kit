---
id: ATK-41
title: "manifests: cargo warns that package.homepage is redundant with package.repository"
status: backlog
priority: low
assignee: jpsyx
labels: [tech-debt]
estimate: 1
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-41: Cargo warns that package.homepage is redundant with package.repository

## Description

Seen with cargo 1.100 on the workspace manifests. Found while building slice `m6-tasks-process`; not caused by it.

## Acceptance criteria

- [ ] Cargo prints no such warning for any crate.
- [ ] The packaging dry run still passes.

## Notes

### Pointers (as of 2027-01-01)

- The root `Cargo.toml` shared package settings and each crate's manifest under `crates/`.

### Log

- 2027-01-01 created.
- 2027-01-01 to triage with the MS-2 work.
