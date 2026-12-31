---
id: ATK-20
title: Keep runs that cannot release out of the release concurrency group
status: backlog
priority: low
assignee: jpsyx
labels: [release, bug]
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

# ATK-20: Keep runs that cannot release out of the release concurrency group

## Description

Source: slice `m2-publish-ready`, branch `feat/m2-publish-ready`, head `b4c919765e4f4c79b7d06042552cce75f62ca6ac` (no pull request). Found in review of the inactive release workflow: nothing here can publish until releases are turned on.

The release workflow starts for every completed CI run on a branch named `main`, also a failed one, and joins the single group `release` before any job is skipped. The platform drops the older waiting run of a group, so a waiting release run could end cancelled. Nothing wrong is published and a rerun recovers it. Read from the platform documentation, not reproduced on the hosted service.

Remedy considered: group by `workflow_run.event` and `workflow_run.conclusion`. A `queue` setting is documented too, but actionlint 1.7.12 rejects it.

## Acceptance criteria

- [ ] A run that cannot release does not displace a waiting run that can.
- [ ] The concurrency paragraph in `docs/testing.md` says what is then true.

## Notes

### Pointers (as of 2026-12-31)

- `.github/workflows/release.yml`: `concurrency`.
- `docs/testing.md`: "Releasing".

### Log

- 2026-12-31 created.
