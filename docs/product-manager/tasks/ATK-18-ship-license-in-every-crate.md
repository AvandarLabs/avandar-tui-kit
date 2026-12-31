---
id: ATK-18
title: Ship the license text in every published crate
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

# ATK-18: Ship the license text in every published crate

## Description

Source: slice `m2-publish-ready`, branch `feat/m2-publish-ready`, head `b4c919765e4f4c79b7d06042552cce75f62ca6ac` (no pull request). Found in review of the inactive release workflow: nothing here can publish until releases are turned on.

The only `LICENSE` is in the repository root, so `cargo package` puts no license file in any crate. The MIT text asks that the notice goes with every copy, and a published version cannot be corrected.

Reproduce: `cargo package -p avandar-tui-kit --list | grep -x LICENSE` prints nothing (same for `ratatui-mouse`).

Lands before the commit that sets the first released version (task 2 of the plan `docs/plans/m2-first-release.md`), as one change with ATK-19 and ATK-21. That plan's later check that nothing changed under `crates` must expect the new files.

## Acceptance criteria

- [ ] Every crate that can be published packages the license text (a copy or a link to `../../LICENSE`).
- [ ] An automatic check fails for a publishable crate without it, and holds no list of crate names.

## Notes

### Pointers (as of 2026-12-31)

- `crates/*/`: add the license file. Both a copy and a symbolic link packaged correctly on macOS.
- `cargo metadata --no-deps`: publishable crates are those whose `publish` is not `[]`.

### Log

- 2026-12-31 created.
