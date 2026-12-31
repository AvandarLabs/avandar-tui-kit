---
id: ATK-21
title: Publish and tag only the commit CI ran on
status: todo
priority: high
assignee: jpsyx
labels: [release, bug]
estimate: 3
project: PROJ-1
milestone: MS-2
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2026-12-31
---

# ATK-21: Publish and tag only the commit CI ran on

## Description

Source: slice `m2-publish-ready`, branch `feat/m2-publish-ready`, head `b4c919765e4f4c79b7d06042552cce75f62ca6ac` (no pull request). Found in review of the inactive release workflow: nothing here can publish until releases are turned on.

`scripts/ci/release_decision.mjs` (`decideRelease`) accepts a two-parent merge of a release pull request when both trees are equal. release-plz 0.5.1 then checks out the pull request's last commit and tags that one, not the commit CI ran on, against the rule written in `docs/decisions.md`. It also reads only one page of a pull request's commits, so beyond 30 commits the tree comparison does not protect.

Reproduce: give the decision script two parents with equal trees and one matching merged release pull request: it answers `shouldPublish: true`. Tests in `scripts/ci/test/release_decision.test.mjs` and `decide_release.test.mjs` require that today.

Lands before releases are turned on. Remedy considered: refuse any parent count other than one.

## Acceptance criteria

- [ ] A merge commit never publishes or tags, also with equal trees. A squashed release still publishes, also when `main` moved on.
- [ ] The release flow text in `docs/specs/roadmap.md`, the test list in `docs/decisions.md` and the release checklist say so.

## Notes

### Pointers (as of 2026-12-31)

- `scripts/ci/release_decision.mjs`, its tests, `docs/testing.md` "Releasing".

### Log

- 2026-12-31 created.
