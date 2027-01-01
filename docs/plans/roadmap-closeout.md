# `roadmap-closeout` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** The last acceptance item is checked and recorded, and the roadmap spec
and the architecture spec are in `docs/archive/`.

**Architecture:** Each app is built and tested from a fresh clone, with every
toolkit crate from the registry. The record goes into `docs/milestones.md`, what
stays true about versions moves into `docs/architecture.md`, and a script moves
the two specs and rewrites every link to them.

**Tech Stack:** cargo, git, Python 3 for one script that is not committed.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, Releases](../specs/roadmap.md#releases),
[roadmap, Integrated acceptance criteria](../specs/roadmap.md#integrated-acceptance-criteria),
item 9.

---

## Before you start

This slice needs `dif-published-crates`, `huckleberry-published-crates` and
`brain-published-crates`. Run the [toolkit checks](README.md#toolkit-checks)
on the prepared branch. Each switch has landed when its plan is gone:

```sh
ls docs/plans
```

Expected: `README.md`, `roadmap-closeout.md` and `waves.json`, and perhaps
`m13-brain-mouse.md`. That one waits for an answer about brain and does not hold
this slice, see Task 3.

**Needs a person.** Task 4, Step 3: the maintainer decides that the work is
closed. Everything before it can be done and landed without an answer.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `docs/milestones.md` has the section "Acceptance" with an open item 9, and a column "State" in its summary | `grep -nE '^## Acceptance|^\| 9 \|' docs/milestones.md` | `roadmap-acceptance` writes both. Read what is there and change the same statements. |
| The seven crate specs are in `docs/archive/` | `ls docs/specs` prints `architecture.md` and `roadmap.md` only | Stop: `roadmap-acceptance` is not complete |
| `docs/testing.md` says that releases are on | `grep -n 'Releases are on' docs/testing.md` | Stop: `m2-first-release` is not complete |

## Interfaces

### Consumes

- The version that `m2-first-release` or a later release published.
- The commit of each app that depends on it.

### Produces

None.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `docs/milestones.md` | Change | Item 9, the state of M2, and releases as they are now |
| `docs/architecture.md` | Change | How versions work, which only the archived spec said until now |
| `docs/archive/roadmap.md`, `docs/archive/architecture.md` | Moved from `docs/specs/` | Unchanged except for their links |
| Every page that links to one of them | Change | The links |
| `docs/plans/README.md`, `docs/plans/waves.json`, `docs/plans/roadmap-closeout.md` | Delete | The index, its manifest and this plan |

## Rules for this slice

- Documentation only. If an app fails its check, stop and say so: the correction
  is a change in that app or a new release, not here.
- The apps are read from fresh clones. Nothing is pushed to them.

## Tasks

### Task 1: Check that the apps build from one published version

**Files:** none.

- [ ] **Step 1: Clone the three apps**

huckleberry-cli's slices landed on `feat/toolkit`, and reach its `main` when its
maintainer lets it publish. Look at `main` if the switch is there, else at the
branch.

Run:

```sh
APPS="$(mktemp -d)"
git clone --quiet --depth 1 --branch develop https://github.com/AvandarLabs/avandar "$APPS/avandar"
git clone --quiet --depth 1 --branch main https://github.com/jpsyx/brain "$APPS/brain"
git clone --quiet --depth 1 --branch main https://github.com/jpsyx/huckleberry-cli "$APPS/huckleberry-cli"
if ! grep -q 'avandar-tui-kit' "$APPS/huckleberry-cli/Cargo.toml"; then
  rm -rf "$APPS/huckleberry-cli"
  git clone --quiet --depth 1 --branch feat/toolkit https://github.com/jpsyx/huckleberry-cli "$APPS/huckleberry-cli"
fi
```

Expected: three directories. An error for `feat/toolkit` means that the branch
was merged and deleted without the switch: stop and say so.

- [ ] **Step 2: See where each app gets the toolkit from**

Run:

```sh
for app in avandar/apps/difit-wrapper huckleberry-cli brain; do
  echo "$app $(git -C "$APPS/$app" rev-parse HEAD)"
  cargo metadata --locked --format-version 1 --manifest-path "$APPS/$app/Cargo.toml" \
    | jq -r '.packages[]
        | select(.name == "ratatui-mouse" or (.name | startswith("avandar-tui-")))
        | "  \(.name) \(.version) \(.source)"'
done
```

Expected: every line below an app ends with
`registry+https://github.com/rust-lang/crates.io-index` and has the same version.
A `git+` address or a second version means that a switch is not complete.

- [ ] **Step 3: Build and test each one**

Run:

```sh
for app in avandar/apps/difit-wrapper huckleberry-cli brain; do
  (cd "$APPS/$app" && cargo test --locked) || echo "FAILED $app"
done
```

Expected: no `FAILED` line. Note the three commits and the version for Task 2.
Then remove the clones: `rm -rf "$APPS"`.

### Task 2: Record it

**Files:**
- Change: `docs/milestones.md`, `docs/architecture.md`

- [ ] **Step 1: Confirm the prepared branch still has its reviewed base**

Repeat the clean branch and tip check in [toolkit checks](README.md#toolkit-checks).
If the base moved, recheck the evidence against it before recording the result.

- [ ] **Step 2: Record item 9**

Check the first publication record, even if it preceded acceptance.
Require landed ATK-34 and ATK-44 and the ATK-69 Windows proof before
that publication. Verify the raw and mouse guard followed by the
mouse-only guard restored each initial input mode on a late retry,
including the initially raw case. Stop on missing evidence.

For the release used in Task 1, verify the tag against the published SHA
in its successful CI and Release runs. Check the license test results for
all publishable packages at that SHA. Record the version, SHA and all
three app commits. Stop on a missing package, mismatched commit or
missing evidence.

In `docs/milestones.md`, replace:

```markdown
| 9 | One release holds every API the three apps use, and each builds from it with a locked build that passes its tests | The first release, and the three switches | Open until a person authorizes publishing |
```

with:

```markdown
| 9 | One release holds every API the three apps use, and each builds from it with a locked build that passes its tests | License checks passed at squash `<SHA>`, tagged `v<version>`. Locked metadata and tests passed for dif `<commit>`, huckleberry-cli `<commit>`, brain `<commit>`. | Holds |
```

- [ ] **Step 3: Record that M2 is done**

For an early release, acceptance may already have changed the final cell
to `Done`. In that case update the description in the existing row too.

In `docs/milestones.md`, replace:

```markdown
| 2 | Ready to publish, then publishing | release-plz, inactive; the `ratatui-core` switch; the first release once a person authorizes it | every app, in its last change | Small | M1 | Ready, not published |
```

with:

```markdown
| 2 | Ready to publish, then publishing | release-plz; the `ratatui-core` switch; the first release | every app, in its last change | Small | M1 | Done |
```

- [ ] **Step 4: Bring the Releases section up to date**

In `docs/milestones.md`, replace:

```markdown
`decisions.md` ("Git tags first, crates.io later") says apps depend on a git
tag until the first building block has a real user, and that publishing to
crates.io starts then. dif using `ratatui-mouse` at the end of M1 is that
user, so **M2 makes the workspace ready to publish**. Whether and when the
first release happens is a person's decision, and apps pin landed commits
until then. Even an early first release waits for `m6-tasks-reaping` (ATK-34),
`m7-pty-render` (ATK-44) and Windows mode restoration (ATK-69).
```

with:

```markdown
The crates are on crates.io since a person authorized it, and each app depends
on a published version. Until then the apps pinned landed commits, so no
adoption waited for a release. How a release is made is in
[`testing.md`](testing.md#releasing). The table shows how it got there.
```

- [ ] **Step 5: Keep what stays true about versions**

`docs/specs/architecture.md` is about to be archived. What it says about
versions and releases still holds, so it moves to the living page.

In `docs/architecture.md`, before:

```markdown
## Where the parts come from
```

add:

```markdown
## Versions and releases

- **One version for the whole workspace**, in `[workspace.package]`. Every crate
  carries it, and one tag covers all of them. A release changes it, and nothing
  else does.
- Before 1.0 a breaking change in any crate's public API raises the minor version
  of all of them, and everything else the patch version. A new ratatui or
  crossterm minor version is a breaking change, because their types are in the
  public APIs. So is a higher minimum Rust version.
- Workspace crates name each other in `[workspace.dependencies]` with a `path`
  and a `version`, so one manifest serves this repository and crates.io.
- A crate has `publish = false`, and the umbrella does not depend on it, until
  its first complete capability passes every check. A release between two changes
  therefore never carries half a capability.
- An app takes every toolkit crate from the same version. Two versions compile
  two copies, and their types do not pass between each other.
- Each publishable package includes the workspace license. The release
  workflow pins actions by commit. It publishes and tags the single-parent
  squash commit that passed CI on `main`. See the
  [release checklist](testing.md#releasing).

```

- [ ] **Step 6: Commit**

```sh
git add docs/milestones.md docs/architecture.md
git commit -m "docs: record that the apps build from published crates"
```

### Task 3: Archive the two specs and remove the plans

**Files:**
- Move: `docs/specs/roadmap.md`, `docs/specs/architecture.md`
- Change: every page that links to them
- Delete: `docs/plans/README.md`, `docs/plans/waves.json`

- [ ] **Step 1: Look for a plan that never ran**

Run: `ls docs/plans`

Expected: `README.md`, `roadmap-closeout.md` and `waves.json`. If
`m13-brain-mouse.md` is there, the maintainer has not agreed that brain may see
drags. Remove it with the others in Step 3, and say it in the commit: the roadmap
keeps the question and its default, and the plan can be read in the history.

- [ ] **Step 2: Move both specs and rewrite the links**

Save this as `move-specs.py` in a temporary directory, not in the repository:

```python
import os
import posixpath
import re
import subprocess
import sys

names = sys.argv[1:]
moves = {f"docs/specs/{name}": f"docs/archive/{name}" for name in names}
for old, new in moves.items():
    subprocess.run(["git", "mv", old, new], check=True)

old_path_of = {new: old for old, new in moves.items()}
link = re.compile(r"\[([^\]]*)\]\(([^)\s#:]+)((?:#[^)\s]*)?)\)")
listed = subprocess.check_output(["git", "ls-files", "docs", "crates", "README.md", "AGENTS.md"], text=True).split("\n")
paths = [path for path in listed if path.endswith(".md")]
for path in paths:
    folder = posixpath.dirname(path)
    old_folder = posixpath.dirname(old_path_of.get(path, path))

    def follow(match):
        label, target, anchor = match.groups()
        before = posixpath.normpath(posixpath.join(old_folder, target))
        after = moves.get(before, before)
        if before == after and folder == old_folder:
            return match[0]
        new_target = posixpath.relpath(after, folder or ".")
        return f"[{label.replace(target, new_target)}]({new_target}{anchor})"

    with open(path, encoding="utf-8") as file:
        text = file.read()
    changed = link.sub(follow, text)
    if changed != text:
        with open(path, "w", encoding="utf-8") as file:
            file.write(changed)
        print("links changed in", path)
    for _, target, _ in link.findall(re.sub(r"`[^`\n]*`", "", re.sub(r"(?ms)^(`{3,}).*?^\1`*$", "", changed))):
        if not os.path.exists(posixpath.join(folder, target)):
            print("MISSING", path, target)
```

Run, from the root of the repository, with the path where you saved it:

```sh
python3 <temporary directory>/move-specs.py architecture.md roadmap.md
```

Expected: one `links changed in` line for each page that linked to either, among
them `docs/milestones.md`, `docs/architecture.md`, `docs/terminals.md`,
`docs/rules/tui.md` and the seven crate specs in `docs/archive/`. No line starts
with `MISSING`.

- [ ] **Step 3: Remove the index and its manifest**

```sh
git rm -q docs/plans/README.md docs/plans/waves.json
git rm -q --ignore-unmatch docs/plans/m13-brain-mouse.md
```

- [ ] **Step 4: Look for mentions that are not links**

Run: `git grep -nE 'docs/specs/(roadmap|architecture)|specs/(roadmap|architecture)\.md|docs/plans/(README|waves)'`

Expected: only this plan. Change any other line to the new place.

- [ ] **Step 5: Correct the page that names the roadmap**

In `docs/milestones.md`, replace:

```markdown
[`archive/roadmap.md`](archive/roadmap.md) cuts the milestones from M2 on into
slices, pins the interfaces between them, and lists the steps that need a
person.
```

with:

```markdown
[`archive/roadmap.md`](archive/roadmap.md) is how M2 and everything after it was
cut into slices. It has the decisions of that time, the behavior the apps changed
on purpose, and the proofs each slice had to give.
```

- [ ] **Step 6: Commit**

```sh
git add -A docs
git commit -m "docs: archive the roadmap and the architecture spec"
```

### Task 4: Finish

**Files:**
- Delete: `docs/plans/roadmap-closeout.md`

- [ ] **Step 1: Mechanical checks**

```sh
cargo fmt --all --check
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
git grep -nE '\]\([^)]*specs/' -- '*.md' '*.rs'
```

Expected: the first three succeed, and the last finds nothing outside this plan.
Fix what they report, then run all of them again.

- [ ] **Step 2: Delete the plan, push and wait for CI**

```sh
git rm -q docs/plans/roadmap-closeout.md
git commit -m "docs: remove the completed closeout plan"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. Landing this on `main` leaves no plan and no spec
behind.

- [ ] **Step 3: Ask whether the work is closed (Needs a person)**

The maintainer decides that. Give them the table under "Acceptance" in
`docs/milestones.md`, every row that does not say `Holds`, and what was left for
later: the questions still open in `docs/archive/roadmap.md`, and the brain mouse
slice if it never ran.
