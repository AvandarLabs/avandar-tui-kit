---
id: ATK-19
title: Name every release workflow action by commit
status: todo
priority: high
assignee: jpsyx
labels: [release, chore]
estimate: 2
project: PROJ-1
milestone: MS-2
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2026-12-31
---

# ATK-19: Name every release workflow action by commit

## Description

Source: slice `m2-publish-ready`, branch `feat/m2-publish-ready`, head `b4c919765e4f4c79b7d06042552cce75f62ca6ac` (no pull request). Found in review of the inactive release workflow: nothing here can publish until releases are turned on.

In `.github/workflows/release.yml`, lines 35, 66, 72, 106 and 112 name actions by tag or branch. Two run in the publishing job before the step that receives the registry token. The release-plz action there is already pinned by commit.

Reproduce: `grep -nE '^ *uses: ' .github/workflows/release.yml | grep -vE '@[0-9a-f]{40}( |$)'` prints those lines.

Lands before the registry token secret is stored. `ci.yml` holds no release credential and is not part of this.

## Acceptance criteria

- [ ] The command above prints nothing.
- [ ] The jobs still install the current stable Rust (`dtolnay/rust-toolchain` pinned by commit needs `toolchain: stable`).

## Notes

### Pointers (as of 2026-12-31)

- `.github/workflows/release.yml`: all `uses:` lines.

### Log

- 2026-12-31 created.
