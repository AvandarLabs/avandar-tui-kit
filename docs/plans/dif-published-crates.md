# `dif-published-crates` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** dif builds from one published version of the toolkit instead of a
commit.

**Architecture:** One line of the manifest changes. The version must hold
everything the pinned commit has, so the commit is looked for in the release's
history first. The lock file then names the registry for every toolkit crate.

**Tech Stack:** Rust edition 2024, Cargo, `avandar-tui-kit` from crates.io with
the features dif has.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, How apps depend on the toolkit](../specs/roadmap.md#how-apps-depend-on-the-toolkit),
[Releases](../specs/roadmap.md#releases) and
[acceptance](../specs/roadmap.md#integrated-acceptance-criteria), item 9.

---

## Before you start

This slice needs a published release, and whether there is one is the
maintainer's decision (`m2-first-release`). While crates.io has no version, stop:
dif keeps its pinned commit and lacks nothing. If the maintainer decides against
publishing, this plan is dropped.

Work on a branch from `develop`, for example `chore/dif-published-toolkit`. While
the pull request of `m12-dif-confirm` is open, start from its branch instead, and
rebase when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m2-first-release`, or a later release | `(cd / && cargo info --registry crates-io avandar-tui-kit)` | A line that starts with `version:`. An error means that nothing is published. |
| `m12-dif-confirm` | `grep -rn 'pub type StartReviewQuestion' apps/difit-wrapper/src` | One line |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 557 tests |

`cargo info` runs outside the repository because inside one it prefers the
version in the lock file.

Tests that run a program in a pane start `$SHELL -ic` and wait up to 10 seconds.
A slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
the tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `Cargo.toml` names the toolkit once, with `git`, `rev` and `features` | `grep -c 'avandar-tui-kit = { git' Cargo.toml` in `apps/difit-wrapper` prints `1` | Change every such line in Task 1, Step 3 |
| Every toolkit crate has the same version, and the umbrella asks for that version of the others | The release checklist in the toolkit's [`docs/testing.md`](../testing.md#releasing) | Stop: the release is wrong, and a new one corrects it |

## Interfaces

### Consumes

- The version that `m2-first-release` or a later release published, and its tag
  `v<version>`.

### Produces

- The commit of dif that `roadmap-closeout` checks: `cargo metadata --locked`
  names the registry and one version for every toolkit crate, and
  `cargo test --locked` passes.

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | The version instead of the commit |
| `docs/architecture.md` | Change | Where the toolkit comes from |

No file and no test goes. No test is added: Step 1 of Task 1 is the check that
fails before the switch and passes after it.

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`.
- The switch, a locked build and the app's tests, and nothing else. The feature
  list stays as it is, and a part of the toolkit that dif does not use yet waits
  for a slice of its own.
- If the release lacks something dif uses, wait for one that has it. Never copy
  code from the toolkit and never mix a published crate with a pinned one.
- A person using dif sees no difference, except what the release changed since
  the pinned commit. Task 1, Step 2 lists that.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise, and all in one
shell: Task 1, Step 2 sets variables that later steps use.

### Task 1: Depend on the published version

**Files:** `Cargo.toml`, `Cargo.lock`, `docs/architecture.md`

- [ ] **Step 1: See the check fail**

It prints where each toolkit crate comes from.

```sh
cargo metadata --locked --format-version 1 \
  | jq -r '.packages[]
      | select(.name == "ratatui-mouse" or (.name | startswith("avandar-tui-")))
      | "\(.name) \(.version) \(.source)"'
```

Expected: eight lines, and every one ends with a `git+https` address and the
pinned commit.

- [ ] **Step 2: See that the release has everything dif uses**

```sh
export TOOLKIT_VERSION="$( (cd / && cargo info --registry crates-io avandar-tui-kit) | sed -n 's/^version: \([0-9.]*\).*/\1/p')"
export PINNED_REV="$(sed -n 's/.*avandar-tui-kit", rev = "\([0-9a-f]\{40\}\)".*/\1/p' Cargo.toml)"
export TOOLKIT="$(mktemp -d)/avandar-tui-kit"
git clone --quiet https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT"
echo "$PINNED_REV in v$TOOLKIT_VERSION"
git -C "$TOOLKIT" merge-base --is-ancestor "$PINNED_REV" "v$TOOLKIT_VERSION" && echo "holds the pinned commit"
git -C "$TOOLKIT" log --oneline "$PINNED_REV..v$TOOLKIT_VERSION" -- crates
```

Expected: `holds the pinned commit`. Without that line the release is older than
the pin: stop, and wait for one that has it. The last command lists what else the
release brings. Read those changes: dif gets them with this slice, and the pull
request names the ones a person sees.

- [ ] **Step 3: Name the version**

```sh
perl -pi -e 's/git = "[^"]*avandar-tui-kit", rev = "[0-9a-f]{40}"/version = "$ENV{TOOLKIT_VERSION}"/' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git diff Cargo.toml Cargo.lock
```

Expected: one line of `Cargo.toml` changes, and it keeps `features = [`. In
`Cargo.lock` each of the eight crates has the new version, the registry as its
`source`, and a `checksum`. Another package changes only if the release asks for
a newer one than dif had.

- [ ] **Step 4: See the check pass**

Run the command of Step 1 again.

Expected: eight lines, and every one ends with
`registry+https://github.com/rust-lang/crates.io-index` and has the version from
Step 2. A second version of one crate means that something still asks for another:
`cargo tree -d` names it.

- [ ] **Step 5: Build, locked**

```sh
cargo build --locked
```

Expected: it succeeds without a warning. If the release changed an interface,
change dif's call here. Anything more is a slice of its own.

- [ ] **Step 6: Update the docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
- `avandar-tui-kit` is one commit of
  [the toolkit](https://github.com/AvandarLabs/avandar-tui-kit), pinned in
  `Cargo.toml` by its full SHA, with a feature for each part dif uses. `term`
```

with:

```markdown
- `avandar-tui-kit` is
  [the toolkit](https://github.com/AvandarLabs/avandar-tui-kit) from crates.io,
  with a feature for each part dif uses. All its crates have one version. It
  moves in a change that says what it brings: before 1.0 a new minor version may
  change what dif calls. `term`
```

- [ ] **Step 7: Commit**

```sh
git add Cargo.toml Cargo.lock docs/architecture.md
git commit -m "chore(difit-wrapper): build from the published avandar-tui-kit"
rm -rf "$TOOLKIT"
```

Add the call that Step 5 changed, if there is one.

### Task 2: Finish

**Files:** none.

- [ ] **Step 1: Run the app's checks, once**

They are what the `difit-wrapper` job runs, with the lock file as it is.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 557 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone with `-- --test-threads=1`: its tests
pick free ports, and two of them can pick the same one.

- [ ] **Step 2: Check what is left**

```sh
git grep -nE 'git\+|avandar-tui-kit", rev' -- Cargo.toml Cargo.lock
git show --stat --format=%s
```

Expected: nothing from the first. The second lists `Cargo.lock`, `Cargo.toml` and
`docs/architecture.md`, plus any call Step 5 of Task 1 had to change.

- [ ] **Step 3: Push the branch**

```sh
git push -u origin HEAD
```

- [ ] **Step 4: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m12-dif-confirm` while that one is open. Merging needs the maintainer's
approval.

Title: `chore(difit-wrapper): build from the published avandar-tui-kit`

```markdown
dif takes `avandar-tui-kit` from crates.io, at one version, instead of from a
commit of its repository. The features dif turns on are the same.

The release holds the commit dif was pinned to.

Checks: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`
and `cargo test --locked` in `apps/difit-wrapper`. No toolkit crate comes from a
Git address any more.
```

If Task 1, Step 2 listed changes that a person using dif sees, name them in the
text, one per line.

- [ ] **Step 5: Read the checks once the pull request is open into `develop`**

They run on pull requests into `develop`, not on pushed branches.

Run:

```sh
gh pr checks --watch
```

Expected: `difit-wrapper` and `lint-pr-title` succeed, and no job fails.

The slice has landed when that pull request is merged into `develop`, and
`roadmap-closeout` can check dif. This plan is deleted in the toolkit's
repository by a docs change after that.
