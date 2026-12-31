# `brain-published-crates` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** brain builds from one published version of the toolkit instead of a
commit.

**Architecture:** One line of the manifest changes. The version must hold
everything the pinned commit has, so the commit is looked for in the release's
history first. The lock file then names the registry for every toolkit crate.

**Tech Stack:** Rust 1.88, Cargo, `avandar-tui-kit` from crates.io.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [roadmap, Releases](../specs/roadmap.md#releases) and
[Integrated acceptance criteria](../specs/roadmap.md#integrated-acceptance-criteria),
item 9.

---

## Before you start

This slice needs `m13-brain-cleanup` on brain's `main`, and a release from
`m2-first-release` or later. If `m13-brain-mouse` is in progress, wait for it
to land and build on it. A branch already merged into `main` is no reason to
wait. Verify the active work before checking the registry.

Follow the [Brain checks](README.md#brain-checks) in the plan index.

```sh
git branch -r --no-merged origin/main --list 'origin/*mouse*'
(cd / && cargo info --registry crates-io avandar-tui-kit) | grep '^version:'
```

Expected: no pending mouse slice and a version. Running outside the repository
asks the registry for its latest version. Keep the pinned commit until the
release is available and publishing is authorized.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `Cargo.toml` names the toolkit in one line, with `git`, `rev` and `features` | `grep -c 'avandar-tui-kit = { git' Cargo.toml` prints `1` | Change every such line in Task 1, Step 3 |
| Every toolkit crate has the same version, and the umbrella asks for that version of the others | The release checklist in the toolkit's [`docs/testing.md`](../testing.md#releasing) | Stop: the release is wrong, and a new one corrects it |

## Interfaces

### Consumes

- The version that `m2-first-release` or a later release published, and its tag
  `v<version>`.

### Produces

- The commit of brain that `roadmap-closeout` checks: `cargo metadata --locked`
  names the registry and one version for every toolkit crate, and
  `cargo test --locked` passes.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | change | The version instead of the commit |
| `docs/architecture.md` | change | How the dependency moves from now on |

## Rules for this slice

- The switch, a locked build and the app's tests, and nothing else. A part of the
  toolkit that brain does not use yet waits for a slice of its own.
- The commit bumps brain's patch version, as its `AGENTS.md` asks.
- If the release lacks something brain uses, wait for one that has it. Never copy
  code from the toolkit and never mix a published crate with a pinned one.

### Task 1: Depend on the published version

**Files:** Change `Cargo.toml`, `Cargo.lock` and `docs/architecture.md`.

- [ ] **Step 1: See the check fail**

It prints where each toolkit crate comes from.

```sh
cargo metadata --locked --format-version 1 \
  | jq -r '.packages[]
      | select(.name == "ratatui-mouse" or (.name | startswith("avandar-tui-")))
      | "\(.name) \(.version) \(.source)"'
```

Expected: every line ends with a `git+https` address and the pinned commit.

- [ ] **Step 2: See that the release has everything brain uses**

```sh
export TOOLKIT_VERSION="$( (cd / && cargo info --registry crates-io avandar-tui-kit) | sed -n 's/^version: \([0-9.]*\).*/\1/p')"
export PINNED_REV="$(sed -n 's/.*avandar-tui-kit", rev = "\([0-9a-f]\{40\}\)".*/\1/p' Cargo.toml)"
export TOOLKIT="$(mktemp -d)"
git clone --quiet https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT"
echo "$PINNED_REV in v$TOOLKIT_VERSION"
git -C "$TOOLKIT" merge-base --is-ancestor "$PINNED_REV" "v$TOOLKIT_VERSION" && echo "holds the pinned commit"
git -C "$TOOLKIT" log --oneline "$PINNED_REV..v$TOOLKIT_VERSION" -- crates
```

Expected: `holds the pinned commit`. Without that line the release is older than
the pin: stop, and wait for one that has it. The last command lists what else the
release brings. Read those changes: brain gets them with this slice.

- [ ] **Step 3: Name the version**

```sh
perl -pi -e 's/git = "[^"]*avandar-tui-kit", rev = "[0-9a-f]{40}"/version = "$ENV{TOOLKIT_VERSION}"/' Cargo.toml
perl -0pi -e 's/ Pinned to one commit, and moved on purpose\. See\n# docs/ See docs/' Cargo.toml
grep -n -B3 '^avandar-tui-kit' Cargo.toml
cargo metadata --format-version 1 > /dev/null
```

Expected: the line has `version` and the same features, and the comment above it
no longer speaks of a commit.

- [ ] **Step 4: See the check pass**

Run the command of Step 1 again.

Expected: every line ends with
`registry+https://github.com/rust-lang/crates.io-index`, and all have the version
from Step 2. A second version of one crate means that something still asks for
another: `cargo tree -d` names it.

- [ ] **Step 5: Build the locked release**

```sh
cargo build --release --locked
```

Expected: the release builds. If an interface changed, update the call and
build again. Anything more is a slice of its own.

- [ ] **Step 6: Update the docs**

In `docs/architecture.md`, replace:

```markdown
  either. The manifest pins one commit of its repository, and the pin moves on
  purpose, in a change that says what it brings.
```

with:

```markdown
  either. It comes from crates.io, and all its crates have one version. The
  version moves on purpose, in a change that says what it brings: before 1.0 a
  new minor version may change what brain calls.
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock docs/architecture.md
git commit -m "build: depend on the published toolkit (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
rm -rf "$TOOLKIT"
```

### Task 2: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
git grep -n 'github.com/AvandarLabs/avandar-tui-kit' -- Cargo.toml Cargo.lock install.sh scripts
git diff --stat origin/main
```

Expected: nothing from the first, and three files from the second, plus any call
Step 5 of Task 1 had to change.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets --locked -- -D warnings
cargo test --profile fast-test --locked
python3 -B scripts/gate_scope.py origin/main
```

Expected: lint and the full offline suite pass. The dependency source changed
in the manifest and lockfile, so the live matrices are required on this commit.

- [ ] **Step 3: Check both live matrices**

Use the isolated tools and results directory from the plan index. Read
"The milestone gate" in brain's `docs/testing.md`.

```sh
cargo build --release --locked --bin brain --example m2_screen
cargo build --profile fast-test --locked --bin brain --features test-leases --target-dir target/test-leases
python3 -B scripts/check_m1_trust.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/published-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/published-m2.jsonl"
```

Expected: every case passes. Use the runner's `--cases` option for an
individual failure and record any flake.

- [ ] **Step 4: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: one commit with its version. The repository has no CI workflow, so
Step 5 of Task 1 and Steps 2 and 3 here are the checks.

Landing means brain builds from crates.io, and `roadmap-closeout` can check it.
