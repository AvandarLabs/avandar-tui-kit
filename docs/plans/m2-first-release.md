# `m2-first-release` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every publishable crate of the workspace is on crates.io at one
version, and the docs say how to depend on it.

**Architecture:** One ordinary commit sets the first version, because
`release-plz` cannot propose it. A person turns releases on, and the workflow
`m2-publish-ready` built opens the release pull request and publishes its merge.
A last commit updates the docs to what is then true.

**Tech Stack:** release-plz 0.5.1 through its GitHub action, cargo on stable,
cargo-semver-checks 0.52, the GitHub command line.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, Releases](../specs/roadmap.md#releases),
[roadmap, Release flow](../specs/roadmap.md#release-flow),
[testing, Releasing](../testing.md#releasing),
[decisions, the first published version](../decisions.md#the-first-published-version-is-set-by-hand-once).

---

## Before you start

**Needs a person.** This slice starts only when the maintainer has said that the
workspace is to be published. Without that, do nothing in this plan: no version
change, no secret, no variable. If the answer is no, this plan and the three
`*-published-crates` plans are dropped and the apps keep their pinned commit.

A published version is permanent. It can be yanked, and never replaced or
deleted.

This slice needs `roadmap-acceptance`:

```sh
git switch main && git pull --ff-only
test ! -e docs/plans/roadmap-acceptance.md && ls docs/archive/avandar-tui-term.md
```

Expected: `docs/archive/avandar-tui-term.md`.

If the maintainer authorizes the release sooner, it may run between two waves.
Then this check fails, and two things replace it: no other slice has the root
manifest open, and every layer has been run on the commit that is released, as
[Releasing](../testing.md#releasing) asks. What a crate under construction lacks
is not published, because it still has `publish = false`.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `.github/workflows/release.yml`, `release-plz.toml` and `scripts/ci/release_decision.mjs` are as `m2-publish-ready` left them | `git log --oneline -- .github/workflows/release.yml release-plz.toml scripts/ci/release_decision.mjs` | Read what changed, and follow the file where this plan disagrees with it |
| The workspace is still at 0.1.0 and `v0.1.0` is the only tag | `git tag` and `grep -n '^version' Cargo.toml` | If a release exists already, this slice is done or half done: start at Task 5 |
| Every crate under `crates/` can be published | Task 1, Step 1 lists nine | A crate with `publish = false` is not finished. Stop: `roadmap-acceptance` did not hold. |
| The README has the status note this plan replaces | Task 6 applies cleanly | Change the same statement in its present words |

## Interfaces

### Consumes

- `release.yml`, which follows every successful CI run on `main` and reads the
  repository variable `RELEASES_ENABLED` and the secret `CARGO_REGISTRY_TOKEN`.
- The release checklist in [`../testing.md`](../testing.md#releasing).

### Produces

- One version of nine crates on crates.io: `ratatui-mouse`, `avandar-tui-term`,
  `avandar-tui-widgets`, `avandar-tui-charts`, `avandar-tui-tasks`,
  `avandar-tui-pty`, `avandar-tui-agent`, `avandar-tui-document` and
  `avandar-tui-kit`.
- The tag and GitHub release `v<version>` on the commit that was published.
- The version `dif-published-crates`, `huckleberry-published-crates` and
  `brain-published-crates` depend on.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | The first version |
| `crates/*/README.md` | Change, only if the version is 0.2.0 | The version in their dependency examples |
| `CHANGELOG.md` | Changed by the release pull request | The entries of the release |
| `README.md` | Change | The status, and how to depend on the crates |
| `docs/testing.md` | Change | Releases are on |
| `docs/decisions.md` | Change | That publishing started, and with which version |
| `docs/plans/m2-first-release.md` | Delete | This plan |

## Rules for this slice

- It lands twice: the version commit after Task 2, and the docs commit at the
  end. The release happens in between.
- Nothing here runs `cargo publish` without `--dry-run`, `cargo login` or
  `release-plz release`. Only the workflow publishes.
- Nobody but the maintainer creates the token, stores the secret, sets the
  variable or merges the release pull request. Never print, read or copy the
  token.
- While this slice runs, no other slice lands.

## Tasks

### Task 1: Check that the workspace can be released

**Files:** none.

- [ ] **Step 1: List what will be published, and see that each name is free**

Run:

```sh
for crate in $(cargo metadata --no-deps --format-version 1 \
  | jq -r '.packages[] | select(.publish != []) | .name' | sort); do
  status="$(curl -s -o /dev/null -w '%{http_code}' \
    "https://index.crates.io/${crate:0:2}/${crate:2:2}/${crate}")"
  echo "$status $crate"
done
```

Expected: nine lines, the crates under Produces, each with `404`, which means
that nobody has published the name.

A `200` means that the name is taken. Stop: a rename is the maintainer's
decision, and it is recorded in `docs/decisions.md` before anything else
happens.

- [ ] **Step 2: Package all of them together**

Run: `cargo +stable publish --workspace --dry-run`

Expected: a `Verifying` line for each of the nine, then `Uploading` lines in
dependency order that end with `avandar-tui-kit`, each followed by
`warning: aborting upload due to dry run`.

- [ ] **Step 3: See that a workflow may open a pull request**

Run: `gh api repos/AvandarLabs/avandar-tui-kit/actions/permissions/workflow --jq .can_approve_pull_request_reviews`

Expected: `true`. If it is `false`, the maintainer allows it under Settings,
Actions, General, "Allow GitHub Actions to create and approve pull requests".

- [ ] **Step 4: Compare the public API with the last tag**

Run:

```sh
cargo install cargo-semver-checks --locked
cargo semver-checks --baseline-rev v0.1.0 -p ratatui-mouse -p avandar-tui-kit
```

Expected: `Summary no semver update required` for both. These are the two crates
the tag `v0.1.0` has. The others are new, and a new crate breaks nobody.

- [ ] **Step 5: Choose the version**

| What Step 4 says | First version |
| --- | --- |
| No semver update is required for either crate | `0.1.1` |
| Either crate needs a new major version | `0.2.0` |

Then read `git log --oneline v0.1.0..HEAD | grep -E '^[0-9a-f]+ [a-z]+(\([a-z0-9-]+\))?!:'`,
which finds commits marked as breaking. One that touches `ratatui-mouse` or the
umbrella also means `0.2.0`: a change of behavior does not show in a signature.

Set it for the commands of this plan. Set it again in every new shell:

```sh
export FIRST_VERSION=0.1.1
```

### Task 2: Set the first version

**Files:**
- Change: `Cargo.toml`, `Cargo.lock`
- Change, for 0.2.0 only: `crates/*/README.md`

- [ ] **Step 1: Start a branch**

Run: `git switch -c chore/first-published-version`

- [ ] **Step 2: Change the version in the root manifest**

The version is written once for the workspace and once in the row of each crate
that another one depends on.

Run:

```sh
perl -pi -e 's/^version = "0\.1\.0"/version = "$ENV{FIRST_VERSION}"/; s/(path = "crates\/[^"]+", version = ")0\.1\.0"/$1$ENV{FIRST_VERSION}"/' Cargo.toml
cargo update --workspace
grep -nE '^version = |path = "crates/' Cargo.toml
```

Expected: `cargo update` prints one `Updating` line for each workspace member,
with the new version. `grep` prints the workspace's version and the crates'
rows, and every one of them shows the new version. A row that breaks its
`path` and `version` over two lines still has the old one: change it by hand.

Read `git diff Cargo.lock`: only the versions of workspace members change.

- [ ] **Step 3: For 0.2.0 only, change the examples in the crate READMEs**

Run:

```sh
grep -rnE 'version = "0\.1"|= "0\.1"' crates/*/README.md crates/*/src
```

Expected for 0.1.1: the examples say `0.1`, which includes 0.1.1. Change
nothing. For 0.2.0, run
`perl -pi -e 's/((?:avandar-tui-[a-z]+|ratatui-mouse) = (?:\{ version = )?")0\.1"/${1}0.2"/' crates/*/README.md`
and repeat the search: nothing is left that names a toolkit crate.

- [ ] **Step 4: See what `release-plz` will propose**

Run:

```sh
git commit -am "chore(release): set the first published version"
cargo install release-plz@0.5.1 --locked
release-plz update
git diff --stat
```

Expected: a warning ``Package `<name>` not found`` for each of the nine, then a
list of the nine with the new version, `avandar-tui-kit` last. Only
`CHANGELOG.md` changes. Error text about the tag `v0.1.0` means that the version
is still 0.1.0.

Then put the file back. The pull request makes this change, not this commit:

```sh
git restore CHANGELOG.md
git status --short
```

Expected: no output.

- [ ] **Step 5: Check, push and wait for CI**

Run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
cargo +stable publish --workspace --dry-run
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every command succeeds, and every job of the run does.

This commit now lands on `main`, after review, by whoever runs the slice. With
releases still off it publishes nothing.

### Task 3: Turn releases on

**Files:** none.

- [ ] **Step 1: Ask for the secret and the variable (Needs a person)**

The maintainer does this, in this order:

1. On crates.io, with an account whose email address is verified, create a token
   with the scopes `publish-new` and `publish-update` and an expiry date.
2. In the repository's settings under Secrets and variables, Actions, store it
   as the secret `CARGO_REGISTRY_TOKEN`.
3. There, under Variables, set `RELEASES_ENABLED` to `true`.

The account that publishes becomes the owner of the nine crates. A team or a
second person is added afterwards on crates.io, by the maintainer.

- [ ] **Step 2: See that both are there**

Run:

```sh
gh secret list --json name --jq '.[].name'
gh variable get RELEASES_ENABLED
```

Expected: `CARGO_REGISTRY_TOKEN` is in the first list, and the second prints
`true`. The value of a secret cannot be read, and does not have to be.

- [ ] **Step 3: Start the workflow on the version commit**

The workflow follows a CI run on `main`. If the variable was set after that run
ended, run CI again on the same commit:

```sh
git fetch origin
CI_RUN="$(gh run list --workflow ci.yml --commit "$(git rev-parse origin/main)" --limit 1 --json databaseId --jq '.[0].databaseId')"
gh run rerun "$CI_RUN"
gh run watch "$CI_RUN" --exit-status
```

Expected: it succeeds, and a run of `release.yml` starts for it.

- [ ] **Step 4: Watch the workflow open the pull request**

Run:

```sh
gh run watch "$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')" --exit-status
gh pr list --label release --json number,title,headRefName,author
```

Expected: the jobs `Decide` and `Release pull request` succeed, and `Publish` is
skipped. One pull request is listed. Its branch starts with `release-plz-` and
its author is `app/github-actions`.

### Task 4: Review and merge the release pull request

**Files:**
- Change, in the pull request: `CHANGELOG.md`

- [ ] **Step 1: Read what it changes**

Run:

```sh
RELEASE_PR="$(gh pr list --label release --json number --jq '.[0].number')"
gh pr diff "$RELEASE_PR" --name-only
gh pr diff "$RELEASE_PR"
```

Expected: only `CHANGELOG.md`, with one section for each of the nine crates. The
version was set in Task 2.

The section of `ratatui-mouse` lists every commit since that crate began,
because `release-plz` finds no earlier version in the registry. What the section
for 0.1.0 already says may be cut from it.

- [ ] **Step 2: Let CI run on it**

GitHub starts no run for a pull request that a workflow opened. Run:

```sh
gh pr close "$RELEASE_PR" && gh pr reopen "$RELEASE_PR"
gh pr checks "$RELEASE_PR" --watch
```

Expected: every check passes.

- [ ] **Step 3: Collect the evidence for the checklist**

The layers were run by `roadmap-acceptance`, on the commit its record names. See
that nothing that is published changed since:

```sh
git fetch origin
git diff --stat <commit of the acceptance record> origin/main -- crates rig
```

Expected: no output. If something changed, run the layers it can affect again
before going on.

- [ ] **Step 4: Do the release checklist and merge (Needs a person)**

The maintainer goes through the checklist under
[Releasing](../testing.md#releasing). For this release its judgments are how the
light, dark and unknown palettes read, and how scrolling feels in panes and
lists.

Changes to the changelog's text are made on the pull request's branch right
before the merge, because the next push to `main` replaces that branch.

Then the maintainer merges with **Squash and merge**. That is the act that
publishes. It covers all nine crates of this version, also when the job has to
run more than once (Task 5).

### Task 5: See the crates arrive

**Files:** none.

- [ ] **Step 1: Watch CI, then the publishing job**

Run:

```sh
git fetch origin
MERGED="$(git rev-parse origin/main)"
CI_RUN=$(until gh run list --workflow ci.yml --commit "$MERGED" --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$CI_RUN" --exit-status
RELEASE_RUN=$(until gh run list --workflow release.yml --commit "$MERGED" --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$RELEASE_RUN"
gh run view "$RELEASE_RUN" --json jobs --jq '.jobs[] | "\(.name): \(.conclusion)"'
```

Expected: `Decide: success`. `Publish` is likely to fail this first time, see the
next step. If `Publish` was skipped, the log of `Decide` says why, and nothing
was published.

- [ ] **Step 2: Run the job again until all nine are there**

crates.io lets an account publish five new crates at once and then one more
every ten minutes. So the first run publishes five and stops with
`You have published too many new crates in a short period of time`, and the
message gives the time from which it may go on. This happens once: new versions
of crates that exist have a much higher limit.

Wait until forty minutes after the failure, when the last four fit in one run:

```sh
gh run rerun "$RELEASE_RUN" --failed
gh run watch "$RELEASE_RUN" --exit-status
```

Expected: `already published` for the first five, and the rest are published.
`avandar-tui-kit` is the last, and only it creates the tag and the GitHub
release. So a missing tag means that the release is not complete yet, and the
same command goes on where it stopped.

Any other error: read it before running anything again. A crate that is in the
registry stays there, and the rest of the same version can still follow. If a
published crate is wrong, tell the maintainer: yanking is their decision, and
the correction is a new version through a new pull request.

- [ ] **Step 3: Check the result**

Run:

```sh
for crate in ratatui-mouse avandar-tui-term avandar-tui-widgets avandar-tui-charts \
  avandar-tui-tasks avandar-tui-pty avandar-tui-agent avandar-tui-document avandar-tui-kit; do
  curl -s "https://docs.rs/crate/${crate}/${FIRST_VERSION}/status.json"
  echo
done
git fetch --tags origin
git rev-parse "v${FIRST_VERSION}^{commit}" origin/main
gh release view "v${FIRST_VERSION}" --json tagName,publishedAt
```

Expected: each line has `"doc_status":true` and the version. docs.rs builds in a
queue, so a line can say that the crate is not there yet: look again later. The
two commits are the same. The release exists.

Open `https://docs.rs/avandar-tui-kit/latest/avandar_tui_kit/`: each module shows
the feature that turns it on.

- [ ] **Step 4: Build an app from the registry alone**

Run:

```sh
project="$(mktemp -d)/registry-check"
cargo new --quiet "$project"
(
  cd "$project"
  cargo +1.88.0 add "avandar-tui-kit@=${FIRST_VERSION}" --features full
  cargo +1.88.0 build
  cargo tree --depth 1
)
```

Expected: it builds, and `cargo tree` shows `avandar-tui-kit` with the version
and no path or git address.

### Task 6: Say in the docs that the crates are published

**Files:**
- Change: `README.md`, `docs/testing.md`, `docs/decisions.md`

- [ ] **Step 1: Start a branch**

Run: `git switch main && git pull --ff-only && git switch -c docs/first-release`

- [ ] **Step 2: Change the README**

In `README.md`, replace:

```markdown
> **Status: early, unreleased.** Nothing is on crates.io yet. Until it is, an
> app depends on a commit of this repository. What is planned, and in which
> order, is in [`docs/milestones.md`](docs/milestones.md).
```

with:

````markdown
> **Status: early.** All crates are on crates.io at one version. Before 1.0 a
> breaking change in any of them raises the minor version of all of them. What
> was built, and in which order, is in
> [`docs/milestones.md`](docs/milestones.md).

## Use it

```toml
[dependencies]
avandar-tui-kit = { version = "0.1", features = ["mouse", "widgets"] }
```

No feature is on by default, and `full` turns all of them on. An app that needs
one building block can depend on that crate alone, with the same version. The
features of each block are in the crate table below and in its README.
````

For 0.2.0 the example says `version = "0.2"`.

- [ ] **Step 3: Change the testing page**

In `docs/testing.md`, replace:

```markdown
Everything for a release is in place and turned off. A published version cannot
be taken back, so publishing starts only when a person does all of this:

1. Decide that the workspace is published.
2. Store a crates.io token that may publish new crates and new versions as the
   repository secret `CARGO_REGISTRY_TOKEN`.
3. Set the repository variable `RELEASES_ENABLED` to `true`. Any other value,
   or none, keeps releases off.

From then on `.github/workflows/release.yml` follows each CI run on `main` that
succeeded:
```

with:

```markdown
Releases are on since the first published version. A person turned them on, and
can turn them off again:

- The repository secret `CARGO_REGISTRY_TOKEN` is a crates.io token that may
  publish new crates and new versions. When it expires, the publishing job
  fails until a person stores a new one.
- The repository variable `RELEASES_ENABLED` is `true`. Any other value, or
  none, turns releases off.

`.github/workflows/release.yml` follows each CI run on `main` that succeeded:
```

In `docs/testing.md`, replace:

```markdown
`release-plz` finds the last version of a crate in the registry. A crate that is
not there yet keeps the version it has. It stops with an error if the umbrella
crate is not there while the tag for its version exists, which is the case for
0.1.0: the first published version is therefore set by hand, before releases are
turned on (see [`decisions.md`](decisions.md)).
```

with:

```markdown
`release-plz` finds the last version of a crate in the registry. A crate that is
not there yet keeps the version it has. crates.io lets one account publish five
new crates at once and then one every ten minutes, so a release with more new
crates than that stops part of the way: run the failed job again later, and it
goes on where it stopped.
```

- [ ] **Step 4: Record the decision**

In `docs/decisions.md`, after:

```markdown
**Revisit when.** Never for this repository: the first release is one event.
```

add:

```markdown

## The crates are published on crates.io

**Decision.** Since version 0.1.1 every crate is on crates.io, at one version for
the workspace. Apps depend on a published version, and pin a commit only while
they need something that no release has yet.

**Why.** All eight crates have an app that uses them, every test layer passed for
the commit that was released, and the maintainer authorized it. This is what
"Git tags first, crates.io later" waited for.

**Consequences.** Names and versions are permanent. A mistake is corrected by a
new version, and a version that must not be used is yanked by the maintainer.

**Revisit when.** A crate has users outside the toolkit and needs a version of
its own.
```

If the first version is 0.2.0, write that number.

- [ ] **Step 5: Commit**

```sh
git add README.md docs/testing.md docs/decisions.md
git commit -m "docs: say how to depend on the published crates"
```

### Task 7: Finish

**Files:**
- Delete: `docs/plans/m2-first-release.md`

- [ ] **Step 1: Mechanical checks**

The code is the released one. Run what a docs change can break:

```sh
cargo fmt --all --check
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
cargo +stable publish --workspace --dry-run
```

Expected: all succeed. The dry run goes on working after a release: it uses the
packages it just made, not the published ones. Fix what they report, then run
all of them again.

- [ ] **Step 2: Delete the plan**

```sh
git rm -q docs/plans/m2-first-release.md
git commit -m "docs: remove the completed first-release plan"
```

- [ ] **Step 3: Push and wait for CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. Landing this on `main` ends the slice. It makes
`release-plz` propose nothing, because no published file changed.

Then the three app slices can start, each with this version.
