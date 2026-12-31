# `m2-publish-ready` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the workspace publishable through release-plz, with nothing
published and the automation turned off.

**Architecture:** `ratatui-mouse` moves to the smaller `ratatui-core`. A new
workflow follows CI on `main` and does nothing until a repository variable is
set. A small script, tested case by case, decides whether a commit may be
published. A second one collects the facts it needs.

**Tech Stack:** Rust 1.88, `ratatui-core` 0.1.2, release-plz 0.5.1 with its
GitHub action 0.5.150, Node 22 for the two release scripts, bash.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M2](../specs/roadmap.md#m2-ready-to-publish) and its
[release flow](../specs/roadmap.md#release-flow),
[architecture, Versioning](../specs/architecture.md#versioning-release-and-minimum-rust-version),
[milestone 2](../milestones.md#milestone-2-ready-to-publish-then-publishing).

---

## Before you start

This slice needs no other slice. Check the base:

```sh
git log -1 --format=%s v0.1.0     # the tag of the first release by hand exists
grep -n '^version' Cargo.toml     # version = "0.1.0"
git merge-base --is-ancestor v0.1.0 HEAD
rustup target list --installed
command -v just node npm npx actionlint jq gh
```

The tag must be an ancestor. The targets for `just lint-targets` are
`x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`. If either is absent,
run `rustup target add x86_64-pc-windows-msvc x86_64-unknown-linux-gnu`.
Use a shell with Cargo's bin directory on `PATH` for Task 1.

### Assumptions about earlier slices

None. Everything this plan builds on is on `main` today.

## Interfaces

### Consumes

`ratatui_core::{buffer, layout, style}`: the types ratatui 0.30 re-exports
under the same names. `crossterm` 0.29.

### Produces

| What | For whom |
| --- | --- |
| `[workspace.dependencies] ratatui-core` | A crate that draws nothing and needs only the types |
| `[package.metadata.docs.rs]` with `all-features` and `--cfg docsrs`, and `#![cfg_attr(docsrs, feature(doc_cfg))]` in the root module | Every later crate copies both |
| The crate table in `README.md`: `Crate`, `Feature of avandar-tui-kit`, `What it has` | A slice whose crate joins the umbrella adds its row |
| `./scripts/ci/check-features.sh` covers every crate under `crates/` | A crate with `publish = false` is checked like the others |
| `scripts/ci/release_decision.mjs`, `scripts/ci/decide-release.sh`, `release-plz.toml`, `.github/workflows/release.yml` | `m2-first-release` turns them on |

No public Rust item changes its name, path or type.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `release-plz.toml` | Create | One version, one changelog, one tag and one GitHub release for all crates |
| `Cargo.toml`, `Cargo.lock` | Change | The `ratatui-core` row and resolved dependencies |
| `crates/ratatui-mouse/Cargo.toml`, `src/**` | Change | `ratatui-core` in place of `ratatui`, docs.rs settings |
| `crates/ratatui-mouse/README.md` | Change | Names the base dependencies as they are |
| `crates/avandar-tui-kit/README.md` | Create | The umbrella's page on crates.io and docs.rs |
| `crates/avandar-tui-kit/Cargo.toml`, `src/lib.rs` | Change | Its own README, docs.rs settings, the README's example as a doc test |
| `scripts/ci/check-features.sh` | Change | Covers unpublished crates |
| `scripts/ci/release_decision.mjs` | Create | The rule: facts in, a decision out |
| `scripts/ci/decide-release.sh` | Create | Collects the facts on a GitHub runner |
| `scripts/ci/test/release_decision.test.mjs`, `decide_release.test.mjs` | Create | A test for every case that publishes nothing |
| `.github/workflows/release.yml` | Create | Decide, publish, open the release pull request |
| `.github/workflows/ci.yml` | Change | Runs the rule's tests, packages every publishable crate, checks the features of every crate |
| `rig/probe/tests/windows_runner_cli.rs` | Change | The tests of the two shell scripts and the workflows |
| `README.md`, `docs/testing.md`, `docs/architecture.md`, `docs/decisions.md` | Change | The crate table, how to release, the new dependency, one decision |

## Rules for this slice

- Nothing is published, tagged or versioned. Do not run `cargo publish` without
  `--dry-run`, `release-plz release` or `release-plz release-pr`. Do not create
  the secret or the variable the workflow names: those are a person's.
- [`../rules/rust.md`](../rules/rust.md) applies to the Rust parts.

## Tasks

### Task 1: Measure what release-plz proposes

The proof this slice owes. It was measured while planning, and the design rests
on the answers, so it is repeated first with the tool's current files. All of it
runs in a throwaway clone and changes nothing on GitHub.

**Files:**

- Create: `release-plz.toml`

- [ ] **Step 1: Check that the names are free**

```sh
for name in ratatui-mouse avandar-tui-kit avandar-tui-term avandar-tui-widgets \
  avandar-tui-charts avandar-tui-tasks avandar-tui-pty avandar-tui-agent \
  avandar-tui-document; do
  cargo info --registry crates-io "$name" 2>&1 | grep -E '^error|^version'
done
```

Expected: nine lines that start with `error: could not find`. If a name is
taken, stop and report it: a rename is the maintainer's decision.

- [ ] **Step 2: Write the configuration**

Create `release-plz.toml`:

```toml
# How release-plz prepares a release. It runs only from
# .github/workflows/release.yml, and only once RELEASES_ENABLED is "true".
# See docs/testing.md, "Releasing".
[workspace]
# Publishes only the merge of its own pull request. The workflow checks more
# than that first: see scripts/ci/release_decision.mjs.
release_always = false
# One changelog for the whole workspace, with a section per crate.
changelog_path = "./CHANGELOG.md"
# One tag and one GitHub release for all crates, made with the umbrella crate,
# which depends on all others and is therefore published last.
git_tag_enable = false
git_release_enable = false
pr_labels = ["release"]

[[package]]
name = "avandar-tui-kit"
git_tag_enable = true
git_tag_name = "v{{ version }}"
git_release_enable = true
git_release_name = "v{{ version }}"
git_release_body = """
{{ changelog }}

[Changes in every crate](https://github.com/AvandarLabs/avandar-tui-kit/blob/v{{ version }}/CHANGELOG.md)
"""

[changelog]
body = """

## `{{ package }}` {{ version }} - {{ timestamp | date(format="%Y-%m-%d") }}
{% for group, commits in commits | group_by(attribute="group") %}
### {{ group | upper_first }}

{% for commit in commits -%}
- {% if commit.breaking %}**Breaking:** {% endif %}{{ commit.message | upper_first }}
{% endfor -%}
{% endfor -%}
"""
commit_parsers = [
  { message = "^feat", group = "added" },
  { message = "^fix", group = "fixed" },
  { message = "^perf", group = "changed" },
  { message = "^refactor", group = "changed" },
  { message = "^.*", skip = true },
]
protect_breaking_commits = true
```

- [ ] **Step 3: Install the tool and make the throwaway clone**

```sh
cargo install release-plz@0.5.1 --locked || exit 1
release-plz --version    # 0.5.1
git add release-plz.toml && git commit -m "chore: configure release-plz"
TRIAL="$(mktemp -d)" || exit 1
git clone . "$TRIAL/next" && cd "$TRIAL/next" || exit 1
git remote set-url origin https://github.com/AvandarLabs/avandar-tui-kit
```

- [ ] **Step 4: A first release at 0.1.0 is refused**

Run: `release-plz update`

Expected: it fails with
``package `avandar-tui-kit` not found in the registry, but the git tag v0.1.0 exists``.
This is why the first version is set by hand.

- [ ] **Step 5: A first release at 0.1.1 lists both crates in order**

```sh
perl -pi -e 's/^version = "0\.1\.0"/version = "0.1.1"/; s/(path = "crates\/ratatui-mouse", version = ")0\.1\.0/${1}0.1.1/' Cargo.toml
cargo update --workspace && git commit -am "chore: set version 0.1.1"
release-plz update
```

Expected: `ratatui-mouse: next version is 0.1.1`, then
`avandar-tui-kit: next version is 0.1.1`, and a changed `CHANGELOG.md` with one
section per crate.

- [ ] **Step 6: A later release raises both, by the kind of change**

```sh
git commit -am "chore: release" && git tag v0.1.1
git clone . "$TRIAL/released"
printf '\n/// Counts.\npub const EXAMPLE: u8 = 1;\n' >> crates/ratatui-mouse/src/words.rs
git commit -am "feat(mouse): add an example"
release-plz update --registry-manifest-path "$TRIAL/released/Cargo.toml"
git restore .
printf '\n/// Counts again.\npub const SECOND: u8 = 2;\n' >> crates/ratatui-mouse/src/words.rs
git commit -am "feat(mouse)!: change how words are counted"
release-plz update --registry-manifest-path "$TRIAL/released/Cargo.toml"
```

Expected: the first `update` ends with `0.1.1 -> 0.1.2` for `ratatui-mouse` and
then for `avandar-tui-kit`, the second with `0.1.1 -> 0.2.0` for both.

- [ ] **Step 7: Packages go out in dependency order**

```sh
git restore . && cargo +stable publish --workspace --dry-run
```

Expected: `Uploading ratatui-mouse` before `Uploading avandar-tui-kit`, each
followed by `aborting upload due to dry run`. Then leave the clone:
`cd - && rm -rf "$TRIAL"`.

The proof has passed when steps 4 to 7 give these answers. If a newer release-plz
answers otherwise, change `release-plz.toml` and the text of Task 8 to fit what
it does and measure again. If no configuration gives one version and the
dependency order, stop and report: the release flow in the roadmap has to change
first.

### Task 2: `ratatui-mouse` on `ratatui-core`

The crate needs buffers, layout and styles. ratatui re-exports those types from
`ratatui-core`, so no caller changes. Its tests and `mouse_lab` keep `ratatui`.

**Files:**

- Modify: `Cargo.toml`, `crates/ratatui-mouse/Cargo.toml`, and the 14 files under
  `crates/ratatui-mouse/src/` that import from ratatui

- [ ] **Step 1: See the dependency that has to go**

Run: `cargo tree -p ratatui-mouse --edges normal --depth 1 --prefix none | grep -c '^ratatui v'`

Expected: `1`.

- [ ] **Step 2: Declare and use `ratatui-core`**

In `Cargo.toml`, replace:

```toml
ratatui = { version = "0.30", default-features = false }
```

with:

```toml
ratatui = { version = "0.30", default-features = false }
# What a library that draws no widget needs from ratatui: buffers, layout and
# styles. The types are the same ones, so apps on ratatui 0.30 pass theirs in.
ratatui-core = { version = "0.1.2", default-features = false }
```

In `crates/ratatui-mouse/Cargo.toml`, replace:

```toml
ratatui.workspace = true
```

with:

```toml
ratatui-core.workspace = true
```

- [ ] **Step 3: Change the imports**

```sh
grep -rl 'ratatui::' crates/ratatui-mouse/src | xargs perl -pi -e 's/\bratatui::/ratatui_core::/g'
git diff --stat -- crates/ratatui-mouse/src
```

Expected: 14 files, one line each.

- [ ] **Step 4: Check the result**

The lockfile names `serde` 1.0.229, which was withdrawn from the registry, so the
first command moves it on.

```sh
cargo update -p serde
cargo tree -p ratatui-mouse --edges normal --depth 1 --prefix none --all-features
cargo check -p ratatui-mouse --no-default-features
cargo test -p ratatui-mouse --all-features
```

Expected: `serde` and its two companions are at 1.0.230 or later, or already
were. The tree lists `ratatui-core`, `crossterm`, `unicode-segmentation` and
`vt100` and not `ratatui`. The check builds the crate with nothing else turned
on. Every test passes unchanged.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/ratatui-mouse
git commit -m "refactor(mouse): depend on ratatui-core"
```

### Task 3: Check the features of every crate

A crate that cannot be published yet still has to build with each of its
features alone.

**Files:**

- Modify: `scripts/ci/check-features.sh`, `.github/workflows/ci.yml`
- Test: `rig/probe/tests/windows_runner_cli.rs`

- [ ] **Step 1: Write the failing test**

In `rig/probe/tests/windows_runner_cli.rs`, replace:

```rust
    fn check_features_runs_no_default_individual_and_all_features_for_published_crates() {
```

with:

```rust
    fn check_features_covers_every_crate_under_crates_published_or_not() {
```

In `rig/probe/tests/windows_runner_cli.rs`, replace:

```rust
              {{"name":"tui-alpha","manifest_path":"{root_text}/crates/tui-alpha/Cargo.toml","publish":null,"features":{{"default":[],"mouse":[],"paste":[]}}}},
```

with:

```rust
              {{"name":"tui-alpha","manifest_path":"{root_text}/crates/tui-alpha/Cargo.toml","publish":null,"features":{{"default":[],"mouse":[],"paste":[]}}}},
              {{"name":"tui-beta","manifest_path":"{root_text}/crates/tui-beta/Cargo.toml","publish":[],"features":{{}}}},
```

In `rig/probe/tests/windows_runner_cli.rs`, replace:

```rust
                "CHECK\tcheck\t-p\ttui-alpha\t--all-features\t--all-targets",
```

with:

```rust
                "CHECK\tcheck\t-p\ttui-alpha\t--all-features\t--all-targets",
                "CHECK\tcheck\t-p\ttui-beta\t--no-default-features\t--all-targets",
                "CHECK\tcheck\t-p\ttui-beta\t--all-features\t--all-targets",
```

- [ ] **Step 2: Run it**

Run: `cargo test -p rig-probe --test windows_runner_cli check_features_covers`

Expected: FAIL. The two `tui-beta` rows are missing from the calls.

- [ ] **Step 3: Drop the filter, in the script and in the Windows job**

In `scripts/ci/check-features.sh`, replace:

```sh
# Workspace feature-matrix checker: inspects cargo metadata for every published
# crate under crates/ and runs one explicit `cargo check` command per feature
# row (--no-default-features, each declared feature alone, and --all-features).
```

with:

```sh
# Workspace feature-matrix checker: inspects cargo metadata for every crate
# under crates/, published or not, and runs one explicit `cargo check` command
# per feature row (--no-default-features, each declared feature alone, and
# --all-features).
```

In `scripts/ci/check-features.sh`, replace:

```sh
    "  Verify every published crate under crates/ compiles with no features," \
```

with:

```sh
    "  Verify every crate under crates/ compiles with no features," \
```

In `scripts/ci/check-features.sh`, replace:

```python
    if not manifest.startswith(crates_prefix) or package.get("publish") == []:
```

with:

```python
    if not manifest.startswith(crates_prefix):
```

In `scripts/ci/check-features.sh`, replace:

```sh
    "No publishable workspace crates were found under '$workspace_dir/crates/'." \
    "Verify Cargo.toml workspace.members includes 'crates/*' and at least one crate is publishable."
```

with:

```sh
    "No workspace crates were found under '$workspace_dir/crates/'." \
    "Verify Cargo.toml workspace.members includes 'crates/*'."
```

In `.github/workflows/ci.yml`, replace:

```yaml
          const packages = metadata.packages.filter(item => path.resolve(item.manifest_path).startsWith(cratesDirectory)
            && !(Array.isArray(item.publish) && item.publish.length === 0));
          if (packages.length === 0) throw new Error('No publishable workspace crates found');
```

with:

```yaml
          const packages = metadata.packages.filter(item => path.resolve(item.manifest_path).startsWith(cratesDirectory));
          if (packages.length === 0) throw new Error('No workspace crates found');
```

- [ ] **Step 4: Run it again**

Run: `cargo test -p rig-probe --test windows_runner_cli`

Expected: PASS, 7 tests (1 on Windows).

- [ ] **Step 5: Commit**

```sh
git add scripts/ci/check-features.sh .github/workflows/ci.yml rig/probe/tests/windows_runner_cli.rs
git commit -m "ci: check the features of every crate under crates/"
```

### Task 4: Package pages

The umbrella gets a README of its own, because the repository's has links that
do not work on crates.io. docs.rs builds every feature and labels each item with
the one it needs.

**Files:**

- Create: `crates/avandar-tui-kit/README.md`
- Modify: `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/src/lib.rs`,
  `crates/ratatui-mouse/Cargo.toml`, `crates/ratatui-mouse/src/lib.rs`,
  `crates/ratatui-mouse/README.md`

- [ ] **Step 1: Write the README and the settings**

Create `crates/avandar-tui-kit/README.md`:

````markdown
# avandar-tui-kit

Reusable building blocks for terminal apps built with
[ratatui](https://ratatui.rs).

This is the umbrella crate. It has no code of its own: each building block is
its own crate, and this one re-exports them behind cargo features of the same
name. Nothing is on by default, so an app compiles only the parts it turns on.
If you need a single block, depend on its crate directly.

The toolkit is a set of parts an app calls, not a framework. Your app keeps its
own event loop and its own state.

```toml
[dependencies]
avandar-tui-kit = { version = "0.1", features = ["mouse"] }
```

```rust
use avandar_tui_kit::mouse::{HitAreas, MouseController, MouseSettings};

let controller = MouseController::<u8>::new(MouseSettings::default());
let areas = HitAreas::<u8>::new();
assert!(controller.next_deadline().is_none());
assert!(areas.iter().next().is_none());
```

The building blocks, with the feature that turns each one on, are listed in the
[repository's README](https://github.com/AvandarLabs/avandar-tui-kit#how-it-is-organized).

## Requirements

- Rust 1.88 or newer.
- ratatui 0.30 and crossterm 0.29. crossterm is the only supported backend.

iTerm2 and xterm.js, tmux 3.3 or newer inside either, and macOS, Linux and
Windows are all tested. What each terminal can and cannot do is written down in
[`docs/terminals.md`](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/docs/terminals.md).

## License

MIT.
````

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
readme = "../../README.md"
```

with:

```toml
readme = "README.md"
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
authors.workspace = true
```

with:

```toml
authors.workspace = true

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]
```

In `crates/avandar-tui-kit/src/lib.rs`, replace:

```rust

/// Mouse reporting, selection, and pane routing.
```

with:

```rust

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's example with the feature it uses.
#[cfg(all(doctest, feature = "mouse"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

/// Mouse reporting, selection, and pane routing.
```

In `crates/ratatui-mouse/Cargo.toml`, replace:

```toml
authors.workspace = true
```

with:

```toml
authors.workspace = true

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]
```

In `crates/ratatui-mouse/src/lib.rs`, replace:

```rust
//! README documents the full terminal limits and the `mouse_lab` example.
```

with:

```rust
//! README documents the full terminal limits and the `mouse_lab` example.

#![cfg_attr(docsrs, feature(doc_cfg))]
```

In `crates/ratatui-mouse/README.md`, replace:

```markdown
separately when using the adapter. Rust 1.88 or newer, ratatui 0.30, and
crossterm 0.29 are required. Ratatui, crossterm, and unicode-segmentation are
the base dependencies; vt100 0.16 is optional.
```

with:

```markdown
separately when using the adapter. Rust 1.88 or newer is required, and the crate
works with ratatui 0.30 and crossterm 0.29. ratatui-core, crossterm, and
unicode-segmentation are the base dependencies; vt100 0.16 is optional.
ratatui-core holds the buffers, rectangles, and styles that ratatui re-exports,
so an app passes its own ratatui types in.
```

- [ ] **Step 2: Compile the README's example**

Run: `cargo test -p avandar-tui-kit --all-features --doc`

Expected: PASS, 1 test, named after `ReadmeExamples`.

- [ ] **Step 3: Build the docs the way docs.rs does**

```sh
RUSTC_BOOTSTRAP=1 RUSTDOCFLAGS="--cfg docsrs -D warnings" \
  cargo +stable doc -p ratatui-mouse -p avandar-tui-kit --all-features --no-deps --target-dir target/docsrs
grep -o 'title="Available on[^"]*"' target/docsrs/doc/avandar_tui_kit/index.html target/docsrs/doc/ratatui_mouse/index.html
```

Expected: ``Available on crate feature `mouse` only`` for the umbrella and
``Available on crate feature `vt100` only`` for the mouse crate.

- [ ] **Step 4: Look at what a package holds**

Run: `cargo +stable package -p avandar-tui-kit --list`

Expected: `README.md`, `Cargo.toml`, `src/lib.rs` and `tests/mouse.rs`, and no
file from outside the crate.

- [ ] **Step 5: Commit**

```sh
git add crates
git commit -m "docs: give each crate its page and docs.rs settings"
```

### Task 5: The rule that decides

Facts arrive as arguments, so every case is a test without a network. The
answer is no unless each fact says yes.

**Files:**

- Create: `scripts/ci/release_decision.mjs`
- Test: `scripts/ci/test/release_decision.test.mjs`

- [ ] **Step 1: Write the failing tests**

Create `scripts/ci/test/release_decision.test.mjs`:

```js
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { decideRelease, parseArguments } from '../release_decision.mjs';

const SCRIPT = fileURLToPath(new URL('../release_decision.mjs', import.meta.url));
const REPOSITORY = 'AvandarLabs/avandar-tui-kit';
const COMMIT = 'c'.repeat(40);
const TREE = 't'.repeat(40);

function createReleasePull(changes = {}) {
  return {
    number: 12,
    merged_at: '2026-01-02T03:04:05Z',
    merge_commit_sha: COMMIT,
    user: { login: 'github-actions[bot]' },
    head: { ref: 'release-plz-2026-01-02T00-00-00Z', repo: { full_name: REPOSITORY } },
    base: { ref: 'main' },
    ...changes,
  };
}

function createFacts(changes = {}) {
  return {
    enabled: 'true',
    ciEvent: 'push',
    ciBranch: 'main',
    ciConclusion: 'success',
    commit: COMMIT,
    repository: REPOSITORY,
    parents: '2',
    commitTree: TREE,
    branchTree: TREE,
    isTagged: 'false',
    pulls: [createReleasePull()],
    ...changes,
  };
}

test('the merged release pull request publishes', () => {
  assert.deepEqual(decideRelease(createFacts()), {
    shouldPublish: true,
    reason: 'release pull request #12 was merged',
  });
});

test('a squashed release publishes though main moved on in between', () => {
  const decision = decideRelease(createFacts({ parents: '1', branchTree: 'u'.repeat(40) }));
  assert.equal(decision.shouldPublish, true);
});

const REFUSED = [
  ['releases are off', { enabled: 'false' }, /turned off/],
  ['the variable was never set', { enabled: '' }, /turned off/],
  ['the variable holds something else', { enabled: 'TRUE' }, /turned off/],
  ['CI ran for a pull request', { ciEvent: 'pull_request' }, /push to main/],
  ['CI ran on another branch', { ciBranch: 'release-plz-1' }, /push to main/],
  ['CI failed', { ciConclusion: 'failure' }, /did not succeed/],
  ['CI was cancelled', { ciConclusion: 'cancelled' }, /did not succeed/],
  ['an ordinary push', { pulls: [] }, /no release pull request/],
  [
    'an ordinary pull request was merged',
    { pulls: [createReleasePull({ head: { ref: 'feat/x', repo: { full_name: REPOSITORY } } })] },
    /no release pull request/,
  ],
  [
    'someone else used the branch name',
    { pulls: [createReleasePull({ user: { login: 'someone' } })] },
    /no release pull request/,
  ],
  [
    'the branch is in a copy of the repository',
    {
      pulls: [
        createReleasePull({ head: { ref: 'release-plz-1', repo: { full_name: 'someone/copy' } } }),
      ],
    },
    /no release pull request/,
  ],
  [
    'the release branch went into another branch',
    { pulls: [createReleasePull({ base: { ref: 'next' } })] },
    /no release pull request/,
  ],
  [
    'the pull request is still open',
    { pulls: [createReleasePull({ merged_at: null })] },
    /not the merge commit/,
  ],
  [
    'a later commit names the pull request',
    { pulls: [createReleasePull({ merge_commit_sha: 'd'.repeat(40) })] },
    /not the merge commit/,
  ],
  ['main moved on before a merge commit', { branchTree: 'u'.repeat(40) }, /different files/],
  ['the trees are unknown', { commitTree: '', branchTree: '' }, /different files/],
  ['the version was tagged before', { isTagged: 'true' }, /has a tag already/],
  ['nobody knows whether the version is tagged', { isTagged: '' }, /has a tag already/],
];

for (const [name, changes, reason] of REFUSED) {
  test(`nothing is published when ${name}`, () => {
    const decision = decideRelease(createFacts(changes));
    assert.equal(decision.shouldPublish, false);
    assert.match(decision.reason, reason);
  });
}

test('every argument is required', () => {
  assert.throws(() => parseArguments(['--enabled', 'true']), /missing --ci-event/);
  assert.throws(() => parseArguments(['--enabled']), /needs a value/);
  assert.throws(() => parseArguments(['--force', 'true']), /unknown argument '--force'/);
});

function run(input, commit = COMMIT) {
  const facts = [
    '--enabled', 'true', '--ci-event', 'push', '--ci-branch', 'main',
    '--ci-conclusion', 'success', '--commit', commit, '--repository', REPOSITORY,
    '--parents', '2', '--commit-tree', TREE, '--branch-tree', TREE,
    '--is-tagged', 'false', '--pulls', '-',
  ];
  return spawnSync(process.execPath, [SCRIPT, ...facts], { input, encoding: 'utf8' });
}

test('the command prints one line of JSON', () => {
  const result = run(JSON.stringify([createReleasePull()]));
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), {
    shouldPublish: true,
    reason: 'release pull request #12 was merged',
  });
});

test('an answer that is not a list is an error and publishes nothing', () => {
  const result = run('{"message":"Not Found"}');
  assert.equal(result.status, 2);
  assert.equal(result.stdout, '');
  assert.match(result.stderr, /not a list/);
});
```

- [ ] **Step 2: Run them**

Run: `node --test scripts/ci/test/release_decision.test.mjs`

Expected: FAIL with `ERR_MODULE_NOT_FOUND` for `release_decision.mjs`.

- [ ] **Step 3: Write the rule**

Two of its conditions come from release-plz itself. After a merge commit it
publishes the branch's last commit and not the one CI ran on. And it skips a
crate whose tag exists while it publishes the others.

Create `scripts/ci/release_decision.mjs`:

```js
#!/usr/bin/env node
// Decides whether a commit may be published. A published version is
// permanent, so the answer is no unless every fact says yes.
//
// Everything it needs arrives as arguments or on stdin, and it changes
// nothing, so each case can be tested without a repository or a network.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const RELEASE_BRANCH_PREFIX = 'release-plz-';
const RELEASE_AUTHOR = 'github-actions[bot]';
const DEFAULT_BRANCH = 'main';

const USAGE = `Usage:
  release_decision.mjs --enabled <value> --ci-event <event> --ci-branch <branch>
    --ci-conclusion <conclusion> --commit <sha> --repository <owner/name>
    --parents <count> --commit-tree <sha> --branch-tree <sha>
    --is-tagged <true|false> --pulls <file|->

Prints {"shouldPublish":true|false,"reason":"..."} on stdout and exits 0.
Exits 2 when an argument is missing or unknown.

  --enabled        the repository variable RELEASES_ENABLED; only "true" is yes
  --ci-event       what started the CI run: only "push" can publish
  --ci-branch      the branch CI ran on
  --ci-conclusion  how CI ended on exactly this commit
  --commit         the commit CI ran on
  --parents        how many parents that commit has
  --commit-tree    the tree of that commit
  --branch-tree    the tree of the release branch's last commit, or "none"
  --is-tagged      whether the tag for the version in that commit exists
  --pulls          GitHub's answer for the pull requests behind the commit
`;

const OPTIONS = Object.freeze({
  '--enabled': 'enabled',
  '--ci-event': 'ciEvent',
  '--ci-branch': 'ciBranch',
  '--ci-conclusion': 'ciConclusion',
  '--commit': 'commit',
  '--repository': 'repository',
  '--parents': 'parents',
  '--commit-tree': 'commitTree',
  '--branch-tree': 'branchTree',
  '--is-tagged': 'isTagged',
  '--pulls': 'pulls',
});

function refuse(reason) {
  return { shouldPublish: false, reason };
}

function isReleasePullRequest(pull, repository) {
  return (
    pull.head?.ref?.startsWith(RELEASE_BRANCH_PREFIX) === true &&
    pull.head?.repo?.full_name === repository &&
    pull.base?.ref === DEFAULT_BRANCH &&
    pull.user?.login === RELEASE_AUTHOR
  );
}

/** Says whether the commit in `facts` may be published, and why. */
export function decideRelease(facts) {
  if (facts.enabled !== 'true') return refuse('releases are turned off');
  if (facts.ciEvent !== 'push' || facts.ciBranch !== DEFAULT_BRANCH) {
    return refuse(`CI did not run for a push to ${DEFAULT_BRANCH}`);
  }
  if (facts.ciConclusion !== 'success') return refuse('CI did not succeed on this commit');

  const releasePulls = facts.pulls.filter((pull) =>
    isReleasePullRequest(pull, facts.repository),
  );
  if (releasePulls.length === 0) return refuse('no release pull request is behind this commit');

  const mergedPull = releasePulls.find(
    (pull) => pull.merged_at && pull.merge_commit_sha === facts.commit,
  );
  if (!mergedPull) return refuse('the commit is not the merge commit of the release pull request');

  // After a merge with a merge commit release-plz publishes the branch's last
  // commit and not the one CI ran on. That is safe only with the same files.
  const isSquashed = facts.parents === '1';
  if (!isSquashed && (facts.commitTree === '' || facts.commitTree !== facts.branchTree)) {
    return refuse('the merge commit and the release branch hold different files');
  }
  // release-plz skips a crate whose tag exists and publishes the others, which
  // would leave half a release behind.
  if (facts.isTagged !== 'false') return refuse('the version in this commit has a tag already');
  return { shouldPublish: true, reason: `release pull request #${mergedPull.number} was merged` };
}

/** Reads the command line. Throws an `Error` that names what is wrong. */
export function parseArguments(argv) {
  const facts = {};
  for (let index = 0; index < argv.length; index += 2) {
    const name = OPTIONS[argv[index]];
    const value = argv[index + 1];
    if (!name) throw new Error(`unknown argument '${argv[index]}'`);
    if (value === undefined) throw new Error(`'${argv[index]}' needs a value`);
    facts[name] = value;
  }
  const missing = Object.keys(OPTIONS).filter((option) => facts[OPTIONS[option]] === undefined);
  if (missing.length > 0) throw new Error(`missing ${missing.join(', ')}`);
  return facts;
}

function readPulls(source) {
  const pulls = JSON.parse(readFileSync(source === '-' ? 0 : source, 'utf8'));
  if (!Array.isArray(pulls)) throw new Error('--pulls is not a list of pull requests');
  return pulls;
}

function main(argv) {
  if (argv.includes('--help') || argv.includes('-h')) {
    process.stdout.write(USAGE);
    return 0;
  }
  try {
    const facts = parseArguments(argv);
    const decision = decideRelease({ ...facts, pulls: readPulls(facts.pulls) });
    process.stdout.write(`${JSON.stringify(decision)}\n`);
    return 0;
  } catch (error) {
    process.stderr.write(`release_decision.mjs: ${error.message}\n\n${USAGE}`);
    return 2;
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  process.exitCode = main(process.argv.slice(2));
}
```

- [ ] **Step 4: Run them again**

Run: `node --test scripts/ci/test/release_decision.test.mjs`

Expected: PASS, 23 tests.

- [ ] **Step 5: Commit**

```sh
git add scripts/ci/release_decision.mjs scripts/ci/test/release_decision.test.mjs
git commit -m "ci: decide whether a commit may be published"
```

### Task 6: Collect the facts

**Files:**

- Create: `scripts/ci/decide-release.sh`
- Test: `scripts/ci/test/decide_release.test.mjs`

- [ ] **Step 1: Write the failing tests**

They run the script in a small repository made for the test, with stand-ins for
`gh` and `cargo`.

Create `scripts/ci/test/decide_release.test.mjs`:

```js
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const SCRIPT = fileURLToPath(new URL('../decide-release.sh', import.meta.url));
const REPOSITORY = 'AvandarLabs/avandar-tui-kit';
const FAKE_GH = `#!/usr/bin/env bash
case "$2" in
  */pulls) cat "$FAKE_PULLS" ;;
  */git/commits/*) git rev-parse "\${2##*/}^{tree}" ;;
  *) echo "unexpected request: $2" >&2; exit 1 ;;
esac
`;
const FAKE_CARGO = `#!/usr/bin/env bash
echo '{"packages":[{"name":"avandar-tui-kit","version":"0.2.0"},{"name":"other","version":"9.9.9"}]}'
`;

let scratch;
let repository;
let releaseBranchCommit;
let mergeCommit;

function git(...args) {
  const identity = ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid'];
  return execFileSync('git', [...identity, ...args], { cwd: repository, encoding: 'utf8' }).trim();
}

function commitFile(name) {
  writeFileSync(path.join(repository, name), name);
  git('add', '.');
  git('commit', '-q', '-m', name);
  return git('rev-parse', 'HEAD');
}

before(() => {
  scratch = mkdtempSync(path.join(tmpdir(), 'tuikit-release-'));
  repository = path.join(scratch, 'repository');
  mkdirSync(repository);
  mkdirSync(path.join(scratch, 'bin'));
  for (const [name, body] of [['gh', FAKE_GH], ['cargo', FAKE_CARGO]]) {
    const file = path.join(scratch, 'bin', name);
    writeFileSync(file, body);
    chmodSync(file, 0o755);
  }
  git('init', '-q', '-b', 'main');
  commitFile('first');
  git('checkout', '-q', '-b', 'release-plz-1');
  releaseBranchCommit = commitFile('version');
  git('checkout', '-q', 'main');
  git('merge', '-q', '--no-ff', '-m', 'merge', 'release-plz-1');
  mergeCommit = git('rev-parse', 'HEAD');
});

after(() => rmSync(scratch, { recursive: true, force: true }));

function decide({ commit = mergeCommit, pulls, enabled = 'true' }) {
  const pullsFile = path.join(scratch, 'pulls.json');
  const outputFile = path.join(scratch, 'output');
  writeFileSync(pullsFile, JSON.stringify(pulls));
  writeFileSync(outputFile, '');
  const result = spawnSync(SCRIPT, [], {
    cwd: repository,
    encoding: 'utf8',
    env: {
      ...process.env,
      PATH: `${path.join(scratch, 'bin')}:${process.env.PATH}`,
      FAKE_PULLS: pullsFile,
      GITHUB_OUTPUT: outputFile,
      GITHUB_REPOSITORY: REPOSITORY,
      RELEASES_ENABLED: enabled,
      CI_EVENT: 'push',
      CI_BRANCH: 'main',
      CI_CONCLUSION: 'success',
      CI_COMMIT: commit,
    },
  });
  assert.equal(result.status, 0, result.stderr);
  return { decision: JSON.parse(result.stdout), output: readFileSync(outputFile, 'utf8') };
}

function createReleasePull() {
  return {
    number: 7,
    merged_at: '2026-01-02T03:04:05Z',
    merge_commit_sha: mergeCommit,
    user: { login: 'github-actions[bot]' },
    head: { ref: 'release-plz-1', sha: releaseBranchCommit, repo: { full_name: REPOSITORY } },
    base: { ref: 'main' },
  };
}

test('the merge of the release pull request is published', () => {
  const { decision, output } = decide({ pulls: [createReleasePull()] });
  assert.deepEqual(decision, { shouldPublish: true, reason: 'release pull request #7 was merged' });
  assert.equal(output, 'should_publish=true\n');
});

test('an ordinary push is not', () => {
  const { decision, output } = decide({ pulls: [] });
  assert.match(decision.reason, /no release pull request/);
  assert.equal(output, 'should_publish=false\n');
});

test('an unset variable publishes nothing', () => {
  const { output } = decide({ pulls: [createReleasePull()], enabled: '' });
  assert.equal(output, 'should_publish=false\n');
});

test('a merge that added other changes is not published', () => {
  git('checkout', '-q', '-b', 'moved', 'main~1');
  commitFile('other');
  git('merge', '-q', '--no-ff', '-m', 'merge', 'release-plz-1');
  const commit = git('rev-parse', 'HEAD');
  const pull = { ...createReleasePull(), merge_commit_sha: commit };
  const { decision, output } = decide({ commit, pulls: [pull] });
  git('checkout', '-q', 'main');
  assert.match(decision.reason, /different files/);
  assert.equal(output, 'should_publish=false\n');
});

test('a version with a tag is not published again', () => {
  git('tag', 'v0.2.0', releaseBranchCommit);
  const { decision } = decide({ pulls: [createReleasePull()] });
  git('tag', '-d', 'v0.2.0');
  assert.match(decision.reason, /has a tag already/);
});
```

- [ ] **Step 2: Run them**

Run: `node --test scripts/ci/test/decide_release.test.mjs`

Expected: FAIL. The script does not exist, so its exit status is `null` and not
`0`.

- [ ] **Step 3: Write the script**

Create `scripts/ci/decide-release.sh`:

```sh
#!/usr/bin/env bash
#
# Collects the facts about one commit on main for release_decision.mjs and
# hands its answer to GitHub Actions. Reads only: nothing is published here.
#
# Needs gh, git and node, a full checkout of the commit, and GH_TOKEN,
# GITHUB_REPOSITORY, RELEASES_ENABLED, CI_EVENT, CI_BRANCH, CI_CONCLUSION and
# CI_COMMIT in the environment.

set -euo pipefail

script_directory="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

pulls="$(gh api "repos/${GITHUB_REPOSITORY}/commits/${CI_COMMIT}/pulls")"

# The last commit of the merged pull request, if there is one.
branch_commit="$(printf '%s' "$pulls" \
  | jq -r --arg commit "$CI_COMMIT" 'map(select(.merge_commit_sha == $commit)) | .[0].head.sha // ""')"
branch_tree="none"
if [ -n "$branch_commit" ]; then
  branch_tree="$(gh api "repos/${GITHUB_REPOSITORY}/git/commits/${branch_commit}" --jq .tree.sha)"
fi

version="$(cargo metadata --no-deps --format-version 1 \
  | jq -r '.packages[] | select(.name == "avandar-tui-kit") | .version')"
is_tagged="false"
if git rev-parse --quiet --verify "refs/tags/v${version}" >/dev/null; then is_tagged="true"; fi

decision="$(printf '%s' "$pulls" | node "$script_directory/release_decision.mjs" \
  --enabled "$RELEASES_ENABLED" \
  --ci-event "$CI_EVENT" \
  --ci-branch "$CI_BRANCH" \
  --ci-conclusion "$CI_CONCLUSION" \
  --commit "$CI_COMMIT" \
  --repository "$GITHUB_REPOSITORY" \
  --parents "$(git rev-list --parents -n 1 "$CI_COMMIT" | wc -w | awk '{print $1 - 1}')" \
  --commit-tree "$(git rev-parse "${CI_COMMIT}^{tree}")" \
  --branch-tree "$branch_tree" \
  --is-tagged "$is_tagged" \
  --pulls -)"

printf '%s\n' "$decision"
printf 'should_publish=%s\n' "$(printf '%s' "$decision" | jq -r .shouldPublish)" >> "$GITHUB_OUTPUT"
```

Make `scripts/ci/decide-release.sh` executable.

- [ ] **Step 4: Run them again**

Run: `node --test scripts/ci/test/*.test.mjs`

Expected: PASS, 28 tests.

- [ ] **Step 5: Commit**

```sh
git add scripts/ci/decide-release.sh scripts/ci/test/decide_release.test.mjs
git commit -m "ci: collect the facts for the release decision"
```

### Task 7: The workflow, turned off

**Files:**

- Create: `.github/workflows/release.yml`
- Modify: `.github/workflows/ci.yml`
- Test: `rig/probe/tests/windows_runner_cli.rs`

- [ ] **Step 1: Name the new files in the test that reads them**

In `rig/probe/tests/windows_runner_cli.rs`, replace:

```rust
        (".github/workflows/ci.yml", false),
```

with:

```rust
        ("scripts/ci/decide-release.sh", true),
        (".github/workflows/ci.yml", false),
        (".github/workflows/release.yml", false),
```

- [ ] **Step 2: Run it**

Run: `cargo test -p rig-probe --test windows_runner_cli ci_and_windows_files`

Expected: FAIL. `.github/workflows/release.yml must be readable`.

- [ ] **Step 3: Write the workflow, and add two steps to CI**

`workflow_run` starts only from the copy of the file on `main`. The action is
named by its commit, because that job holds the registry credential.

Create `.github/workflows/release.yml`:

```yaml
name: Release

# Does nothing until a person sets the repository variable RELEASES_ENABLED to
# "true" and stores the registry credential as CARGO_REGISTRY_TOKEN. See
# docs/testing.md, "Releasing".
on:
  workflow_run:
    workflows: [CI]
    types: [completed]
    branches: [main]

permissions:
  contents: read

concurrency:
  group: release
  cancel-in-progress: false

jobs:
  decide:
    name: Decide
    if: >-
      vars.RELEASES_ENABLED == 'true'
      && github.event.workflow_run.event == 'push'
      && github.event.workflow_run.conclusion == 'success'
    runs-on: ubuntu-latest
    permissions:
      contents: read
      pull-requests: read
    outputs:
      should_publish: ${{ steps.decision.outputs.should_publish }}
    steps:
      - name: Checkout the commit CI ran on
        uses: actions/checkout@v4
        with:
          ref: ${{ github.event.workflow_run.head_sha }}
          fetch-depth: 0
          persist-credentials: false

      - name: Decide whether this commit is published
        id: decision
        env:
          GH_TOKEN: ${{ github.token }}
          RELEASES_ENABLED: ${{ vars.RELEASES_ENABLED }}
          CI_EVENT: ${{ github.event.workflow_run.event }}
          CI_BRANCH: ${{ github.event.workflow_run.head_branch }}
          CI_CONCLUSION: ${{ github.event.workflow_run.conclusion }}
          CI_COMMIT: ${{ github.event.workflow_run.head_sha }}
        run: ./scripts/ci/decide-release.sh

  publish:
    name: Publish
    needs: decide
    if: needs.decide.outputs.should_publish == 'true'
    runs-on: ubuntu-latest
    permissions:
      contents: write
      pull-requests: read
    steps:
      - name: Checkout the commit CI ran on
        uses: actions/checkout@v4
        with:
          ref: ${{ github.event.workflow_run.head_sha }}
          fetch-depth: 0

      - name: Install Rust stable
        uses: dtolnay/rust-toolchain@stable

      - name: Package every crate from this commit
        run: cargo publish --workspace --dry-run

      - name: Publish, tag and write the GitHub release
        uses: release-plz/action@657f8e1af14ddd2a742c9aa156dcf4074329f273 # v0.5.150
        with:
          command: release
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
          CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}

  pull-request:
    name: Release pull request
    needs: [decide, publish]
    if: >-
      !cancelled()
      && needs.decide.result == 'success'
      && needs.publish.result != 'failure'
    runs-on: ubuntu-latest
    permissions:
      contents: write
      pull-requests: write
    steps:
      - name: Checkout main
        uses: actions/checkout@v4
        with:
          ref: main
          fetch-depth: 0

      - name: Install Rust stable
        uses: dtolnay/rust-toolchain@stable

      - name: Open or update the release pull request
        uses: release-plz/action@657f8e1af14ddd2a742c9aa156dcf4074329f273 # v0.5.150
        with:
          command: release-pr
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
```

In `.github/workflows/ci.yml`, replace:

```yaml
      - name: Checkout repository
        uses: actions/checkout@v4

      - name: Compute Linux floor image tag and stage build context
```

with:

```yaml
      - name: Checkout repository
        uses: actions/checkout@v4

      - name: Release rule tests
        run: node --test scripts/ci/test/*.test.mjs

      - name: Compute Linux floor image tag and stage build context
```

In `.github/workflows/ci.yml`, replace:

```yaml
        run: ./scripts/ci/check-features.sh
```

with:

```yaml
        run: ./scripts/ci/check-features.sh

      - name: Package every publishable crate together
        run: cargo +stable publish --workspace --dry-run
```

- [ ] **Step 4: Check them**

```sh
cargo test -p rig-probe --test windows_runner_cli
actionlint          # brew install actionlint, or its release from GitHub
cargo +stable publish --workspace --dry-run
```

Expected: 7 tests pass, `actionlint` prints nothing, and the dry run packages
both crates. It needs a clean working tree, so commit first if it says so.

- [ ] **Step 5: Commit**

```sh
git add .github rig/probe/tests/windows_runner_cli.rs
git commit -m "ci: add the release workflow, turned off"
```

### Task 8: Finish

**Files:**

- Modify: `README.md`, `docs/testing.md`, `docs/architecture.md`, `docs/decisions.md`
- Delete: `docs/plans/m2-publish-ready.md`

- [ ] **Step 1: Write the docs**

In `README.md`, replace:

```markdown
> **Status: early, unreleased.** Mouse interaction and its laboratory are
> implemented and verified on every supported terminal and platform, and the
> human release judgments are recorded. Branch review, release, and adoption
> remain. See
> [`docs/testing.md`](docs/testing.md) for the gates.
```

with:

```markdown
> **Status: early, unreleased.** Nothing is on crates.io yet. Until it is, an
> app depends on a commit of this repository. What is planned, and in which
> order, is in [`docs/milestones.md`](docs/milestones.md).
```

In `README.md`, replace:

```markdown
The implemented [`ratatui-mouse`](crates/ratatui-mouse/README.md) crate supplies
```

with:

```markdown
| Crate | Feature of `avandar-tui-kit` | What it has |
| --- | --- | --- |
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |

The [`ratatui-mouse`](crates/ratatui-mouse/README.md) crate supplies
```

In `docs/testing.md`, replace:

```markdown
Feature rows cover every publishable crate: empty, each declared feature alone,
and all features, with `--all-targets`. For the current mouse crate these are
```

with:

```markdown
Feature rows cover every crate under `crates/`, also one that cannot be
published yet: empty, each declared feature alone, and all features, with
`--all-targets`. For the current mouse crate these are
```

In `docs/testing.md`, replace:

```markdown

## Status
```

with:

````markdown

Later crates add judgments of their own. Each is made before the first release
that carries the crate, and gets a row in the table above when it is:

| Judgment | Comes with |
| --- | --- |
| The light, the dark and the unknown palette read well, each on the background it is for | `avandar-tui-widgets`, from its `style` module on |
| Scrolling a pane feels right with a wheel and with a trackpad | `avandar-tui-pty` |
| Scrolling a list, a tree and a document feels right with a wheel and with a trackpad | `avandar-tui-widgets` and `avandar-tui-document` |

## Releasing

Everything for a release is in place and turned off. A published version cannot
be taken back, so publishing starts only when a person does all of this:

1. Decide that the workspace is published.
2. Store a crates.io token that may publish new crates and new versions as the
   repository secret `CARGO_REGISTRY_TOKEN`.
3. Set the repository variable `RELEASES_ENABLED` to `true`. Any other value,
   or none, keeps releases off.

From then on `.github/workflows/release.yml` follows each CI run on `main` that
succeeded:

| Commit | What happens |
| --- | --- |
| Any push to `main` | `release-plz` opens or updates one pull request with the next version and the changelog. Nothing is published. |
| The merge of that pull request | The commit CI ran on is packaged and published, in dependency order, with one tag and one GitHub release. |

`scripts/ci/release_decision.mjs` tells the two apart. It publishes only when
releases are on, CI succeeded for a push to `main`, and that same commit is the
merge commit of the pull request `release-plz` opened, with a version that has
no tag yet. `scripts/ci/test/` has a test for every case that publishes
nothing, and CI runs them.

A person reviews each release pull request:

- [ ] Every layer the changes can affect has passed, the local ones included
      (layers 5 and 6).
- [ ] Every judgment above is made for what this release carries.
- [ ] The version fits the difference since the last release. Before 1.0 a
      breaking change in any crate raises the minor version of all of them, and
      everything else the patch version.
- [ ] The changelog says what a user of the crates needs to know.
- [ ] CI passed. GitHub starts no run for a pull request a workflow opened:
      close it and open it again to start one.
- [ ] It is merged with **Squash and merge**. After a merge commit the release
      is refused if `main` moved on in between, because `release-plz` would
      publish other files than CI tested.

A change to the version or to the changelog text is made on the pull request's
branch right before the merge. The next push to `main` replaces that branch.

If a release was refused, `main` holds a version that is not published. Revert
the merge, and `release-plz` opens a new pull request on the next push.

Try the version and the order without publishing anything, with the version of
`release-plz` the workflow uses:

```sh
cargo install release-plz@0.5.1 --locked
release-plz update          # changes files only: look at them, then git restore .
cargo publish --workspace --dry-run
```

`release-plz` finds the last version of a crate in the registry. A crate that is
not there yet keeps the version it has. It stops with an error if the umbrella
crate is not there while the tag for its version exists, which is the case for
0.1.0: the first published version is therefore set by hand, before releases are
turned on (see [`decisions.md`](decisions.md)).

## Status
````

In `docs/architecture.md`, replace:

```markdown
| `ratatui` | The rendering library every part builds on. Declared without default features so each crate turns on only what it uses. |
```

with:

```markdown
| `ratatui` | The rendering library every part builds on. Declared without default features so each crate turns on only what it uses. |
| `ratatui-core` | Buffers, layout and styles for `ratatui-mouse`, which draws no widget. Its types are the ones ratatui re-exports. |
```

In `docs/architecture.md`, replace:

```markdown
| `ratatui` | Shared rectangles, positions, buffers, styles, and cell width, with default features disabled. |
```

with:

```markdown
| `ratatui-core` | Shared rectangles, positions, buffers, styles, and cell width, with default features disabled. `mouse_lab` and the tests use `ratatui`. |
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** The configurations agree on a cluster's width.
```

with:

```markdown
**Revisit when.** The configurations agree on a cluster's width.

## The first published version is set by hand, once

**Decision.** `release-plz` proposes every version but the first. Before
releases are turned on for the first time, one ordinary commit moves the
workspace from 0.1.0 to the version that is to be published. The candidate is
0.1.1, or 0.2.0 if a public API broke since the tag `v0.1.0`.

**Why.** `release-plz` asks the registry for the last version of each crate. The
umbrella was never published, and the tag `v0.1.0` exists from the time when a
release was only a tag, so it stops with an error instead of proposing
anything. Measured with version 0.5.1: at 0.1.1 it lists `ratatui-mouse` and
then `avandar-tui-kit`, and after that it raises both to 0.1.2 for a feature and
to 0.2.0 for a breaking change.

**Consequences.** That commit publishes nothing, because only the merge of the
release pull request does. The rule that refuses a version whose tag exists
guards the same case: `release-plz` would skip the umbrella and publish the
rest.

**Revisit when.** Never for this repository: the first release is one event.
```

- [ ] **Step 2: Run every check**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
node --test scripts/ci/test/*.test.mjs
```

Expected: no warning, no failure, and
`{"crates_checked":2,"commands_run":6}` from the feature check. Fix what they
report, then run all of them again.

- [ ] **Step 3: Run layer 3**

The dependency changed and no terminal behavior did, so layers 4 to 6 are not
rerun.

```sh
npm --prefix rig/xterm ci
npx --prefix rig/xterm playwright install chromium
just xterm mouse_lab mouse
npm --prefix rig/xterm test
```

Expected: all four commands succeed. The lab report shows X1 to X14 with
every scenario passed.

- [ ] **Step 4: Delete this plan and commit**

```sh
git rm docs/plans/m2-publish-ready.md
git add README.md docs
git commit -m "docs: describe how the workspace is released"
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --workflow ci.yml --branch "$(git branch --show-current)" --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: Linux, macOS and Windows succeed. The macOS job packages both crates.
The Linux job runs 28 release rule tests. No run of the `Release` workflow has a
job that ran.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.

**Needs a person, and holds nothing here:** the decision to publish, the
registry credential and the variable. They belong to `m2-first-release`.
