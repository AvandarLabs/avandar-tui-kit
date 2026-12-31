---
id: ATK-22
title: Propose a release only from the commit CI passed on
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

# ATK-22: Propose a release only from the commit CI passed on

## Description

Source: slice `m2-publish-ready`, branch `feat/m2-publish-ready`, head `b4c919765e4f4c79b7d06042552cce75f62ca6ac` (no pull request). Found in review of the inactive release workflow: nothing here can publish until releases are turned on.

The release pull request job in `.github/workflows/release.yml` checks out `ref: main`, so when two pushes overlap it can propose a release that includes a commit whose CI is still running or failed. Publication has its own commit check, and the next good run replaces the proposal.

Constraint: release-plz 0.5.1 `release-pr` stops on a detached HEAD, so checking out the SHA alone is not enough. Remedy considered: skip the action when `git rev-parse HEAD` differs from the triggering head SHA.

## Acceptance criteria

- [ ] No release pull request is opened or updated from a commit other than the one whose CI run started the workflow.

## Notes

### Pointers (as of 2026-12-31)

- `.github/workflows/release.yml`: job `pull-request`.

### Log

- 2026-12-31 created.
