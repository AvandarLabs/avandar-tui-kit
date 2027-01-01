# `huckleberry-published-crates` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** huckleberry-cli builds from one published version of the toolkit
instead of a commit.

**Architecture:** One line of the manifest changes. The version must hold
everything the pinned commit has, so the commit is looked for in the release's
history first. The lock file then names the registry for every toolkit crate.

**Tech Stack:** Rust edition 2024, Cargo, `avandar-tui-kit` from crates.io with
the features huckleberry-cli has.

**Repository:** `jpsyx/huckleberry-cli`. Every path is relative to that
repository.

**Specs:** [roadmap, How apps depend on the toolkit](../specs/roadmap.md#how-apps-depend-on-the-toolkit),
[Releases](../specs/roadmap.md#releases) and
[acceptance](../specs/roadmap.md#integrated-acceptance-criteria), item 9.

---

## Before you start

This slice needs a published release, and whether there is one is the
maintainer's decision (`m2-first-release`). While crates.io has no version, stop:
huckleberry-cli keeps its pinned commit and lacks nothing. If the maintainer
decides against publishing, this plan is dropped.

The app's slices landed on `feat/toolkit`, and reach its `main` when its
maintainer lets it publish. Work on a branch from where they are now:

```sh
git fetch origin
export BASE="$(git grep -q avandar-tui-kit origin/main -- Cargo.toml && echo main || echo feat/toolkit)"
echo "$BASE"
git switch -c chore/toolkit-from-crates-io "origin/$BASE"
```

| Needs | Command | Expected |
| --- | --- | --- |
| `m2-first-release`, or a later release | `(cd / && cargo info --registry crates-io avandar-tui-kit)` | A line that starts with `version:`. An error means that nothing is published. |
| `m4-huckleberry-background` | `ls src/keyboard.rs src/screen.rs` | Both files |
| The app passes at its base | `cargo test --locked` | PASS, 1,471 tests in all |

`cargo info` runs outside the repository because inside one it prefers the
version in the lock file.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `Cargo.toml` names the toolkit once, with `git`, `rev` and `features` | `grep -c 'avandar-tui-kit = { git' Cargo.toml` prints `1` | Change every such line in Task 1, Step 3 |
| Every toolkit crate has the same version, and the umbrella asks for that version of the others | The release checklist in the toolkit's [`docs/testing.md`](../testing.md#releasing) | Stop: the release is wrong, and a new one corrects it |

## Interfaces

### Consumes

- The version that `m2-first-release` or a later release published, and its tag
  `v<version>`.

### Produces

- The commit of huckleberry-cli that `roadmap-closeout` checks:
  `cargo metadata --locked` names the registry and one version for every toolkit
  crate, and `cargo test --locked` passes.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | change | The version instead of the commit |
| `docs/decisions.md` | change | Where the toolkit comes from |

No file and no test goes. No test is added: Step 1 of Task 1 is the check that
fails before the switch and passes after it.

## Rules for this slice

- The switch, a locked build and the app's tests, and nothing else. The feature
  list stays as it is, and a part of the toolkit that the app does not use yet
  waits for a slice of its own.
- If the release lacks something the app uses, wait for one that has it. Never
  copy code from the toolkit and never mix a published crate with a pinned one.
- The app's own version stays. Its release workflow sets it.
- **Every push to the app's `main` publishes a release.** This slice pushes its
  own branch only. Landing on `main` waits for its maintainer.
- A person using huckleberry-cli sees no difference, except what the release
  changed since the pinned commit. Task 1, Step 2 lists that.

---

### Task 1: Depend on the published version

All steps run in one shell: Step 2 sets variables that later steps use.

**Files:** Change `Cargo.toml`, `Cargo.lock` and `docs/decisions.md`.

- [ ] **Step 1: See the check fail**

It prints where each toolkit crate comes from.

```sh
cargo metadata --locked --format-version 1 \
  | jq -r '.packages[]
      | select(.name == "ratatui-mouse" or (.name | startswith("avandar-tui-")))
      | "\(.name) \(.version) \(.source)"'
```

Expected: six lines, and every one ends with a `git+https` address and the pinned
commit.

- [ ] **Step 2: See that the release has everything the app uses**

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
release brings. Read those changes: the app gets them with this slice, and the
message of the commit names the ones a person sees.

If the release is the first update to include ATK-56 or ATK-63, use
the [chart pin check](README.md#checking-a-new-chart-pin) with the
release tag as the new revision. Save the old binary before moving to the registry.

```sh
BEFORE="$(mktemp -d)" || exit 1
cargo build --locked && cp target/debug/huckleberry-cli "$BEFORE/" || exit 1
```

Use the registry change in Step 3 in place of the Git update. Then run
`cargo build --locked` and compare the two builds using
`python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli`
before any other edits. Require a complete
comparison, with every changed cell approved and recorded separately.

- [ ] **Step 3: Name the version**

```sh
perl -pi -e 's/git = "[^"]*avandar-tui-kit", rev = "[0-9a-f]{40}"/version = "$ENV{TOOLKIT_VERSION}"/' Cargo.toml
perl -pi -e 's/^(# whole paste\.) One commit, written out: moving it is a change like any other\.$/$1 One version, for all its crates. See docs\/decisions.md./' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git diff Cargo.toml Cargo.lock
```

Expected: the line of `Cargo.toml` has the version and keeps `features = [`, and
the comment above it no longer speaks of a commit. In `Cargo.lock` each of the
six crates has the new version, the registry as its `source`, and a `checksum`.
Another package changes only if the release asks for a newer one than the app had.

- [ ] **Step 4: See the check pass**

Run the command of Step 1 again.

Expected: six lines, and every one ends with
`registry+https://github.com/rust-lang/crates.io-index` and has the version from
Step 2. A second version of one crate means that something still asks for another:
`cargo tree -d` names it.

- [ ] **Step 5: Build, locked**

```sh
cargo build --locked
```

Expected: it succeeds without a warning. If the release changed an interface,
change the app's call here. Anything more is a slice of its own.

- [ ] **Step 6: Update the docs**

In `docs/decisions.md`, under "The terminal is taken and given back by a shared
toolkit", replace:

```markdown
`avandar-tui-kit`, pinned to one commit. `tui/shell.rs` keeps the choice of
screen, and `prompt/terminal.rs` keeps its name and its shape.
```

with:

```markdown
`avandar-tui-kit`. It comes from crates.io, and all its crates have one version,
which moves in a change that says what it brings: before 1.0 a new minor version
may change what this tool calls. `tui/shell.rs` keeps the choice of screen, and
`prompt/terminal.rs` keeps its name and its shape.
```

- [ ] **Step 7: Commit**

```sh
git add Cargo.toml Cargo.lock docs/decisions.md
git commit -m "build: use the published avandar-tui-kit"
rm -rf "$TOOLKIT"
```

Add the call that Step 5 changed, if there is one.

### Task 2: Finish

**Files:** none.

- [ ] **Step 1: Run the app's checks, once**

They are what the release workflow runs, with the lock file as it is.

```sh
export RUSTUP_TOOLCHAIN=1.95.0
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
python3 -B -m unittest discover -s scripts/release/tests -v
```

Expected: no output from the first, no warning from the second, and every suite
passes, with 1,471 tests in all in Rust. If the release brought changes that a
person sees, run `python3 tests/support/interactive_pty.py --scenario all` too. It
ends in `PTY checks passed`.

- [ ] **Step 2: Check what is left**

```sh
git grep -nE 'git\+|avandar-tui-kit", rev' -- Cargo.toml Cargo.lock
git show --stat --format=%s
```

Expected: nothing from the first. The second lists `Cargo.lock`, `Cargo.toml` and
`docs/decisions.md`, plus any call Step 5 of Task 1 had to change.

- [ ] **Step 3: Push the branch**

```sh
git push -u origin HEAD
git log --oneline "origin/$BASE..HEAD"
```

Expected: one commit. The app has no checks that run on a branch, so Step 1 is
what counts.

If `BASE` is `feat/toolkit`, the slice has landed when that branch holds the
commit. **If it is `main`, needs a person:** landing there publishes a release, so
it waits for the maintainer, like every push to it. `roadmap-closeout` looks at
`main` first and at the branch otherwise.
