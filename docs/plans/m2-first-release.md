# `m2-first-release` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every publishable crate of the workspace is on crates.io at one
version, and the docs say how to depend on it.

**Architecture:** One reviewed change covers package licenses, release action
revisions and the single-parent release rule. A separate commit sets the first
version because `release-plz` cannot propose it. The maintainer then enables
publishing and squash-merges the reviewed release pull request. The workflow
publishes that tested commit. A final change updates the docs.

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

Run the [toolkit checks](README.md#toolkit-checks) on the prepared branch.
Releases stay off and the registry secret stays unset through Task 2.
Before starting either path, require ATK-30, ATK-72 and ATK-32 closed with
the evidence in Task 0. The earlier of acceptance and first release
is their deadline. Early authorization cannot waive these checks.
ATK-34 is mandatory even on the early path. Confirm `m6-tasks-reaping`
landed and its Unix regression passes on this base. A missing plan alone
does not demonstrate the repair.

```sh
test ! -e docs/plans/m6-tasks-reaping.md || exit 1
git grep -q 'fn abandoned_runs_collect_once_when_listing_is_unavailable' -- crates/avandar-tui-tasks/src || exit 1
cargo test --locked -p avandar-tui-tasks --all-features -- abandoned_runs_collect_once_when_listing_is_unavailable
```

Require a named passing test on macOS or Linux. ATK-44 also applies to
every first release. Require the landed `m7-pty-render` and its proof of
line drawing and bounded repeat before changing the version.

```sh
test ! -e docs/plans/m7-pty-render.md || exit 1
git grep -q 'fn line_drawing_and_repeat_survive_every_split' -- crates/avandar-tui-pty/src || exit 1
cargo test --locked -p avandar-tui-pty --lib line_drawing_and_repeat_survive_every_split
```

Require the named test to pass, including the largest count and the reset
between children. Task 0 below is also mandatory on either path. Only
the next check for `roadmap-acceptance` may be replaced for an early release.

```sh
test ! -e docs/plans/roadmap-acceptance.md && ls docs/archive/avandar-tui-term.md
```

Expected: `docs/archive/avandar-tui-term.md`.

If the maintainer authorizes the release sooner, it may run between two waves.
Then this check fails, and two things replace it: no other slice has the root
manifest open, and every layer has been run on the commit that is released, as
[Releasing](../testing.md#releasing) asks. What a crate under construction lacks
is not published, because it still has `publish = false`. In this case use
the publishable set from Task 1 wherever a step expects nine crates and
only request features present in this release. Keep the license test in CI
as later crates become publishable. The app switches wait for a release
with every feature their manifests require.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `.github/workflows/release.yml`, `release-plz.toml` and `scripts/ci/release_decision.mjs` are as `m2-publish-ready` left them | `git log --oneline -- .github/workflows/release.yml release-plz.toml scripts/ci/release_decision.mjs` | Read what changed, and follow the file where this plan disagrees with it |
| The workspace is still at 0.1.0 and `v0.1.0` is the only tag | `git tag` and `grep -n '^version' Cargo.toml` | On resumption verify the prerequisite change and the version commit on `main`. Find the approved release pull request, its runs and actual registry state. Resume at the first incomplete step. |
| After acceptance every crate under `crates/` can be published | Task 1, Step 1 lists nine | Unless this is an authorized early release, stop if a crate is missing. |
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
| `crates/avandar-tui-term/src/guard`, `crates/avandar-tui-term/examples/term_lab` and the Windows lab results | Verify | ATK-69 from `m3-term-labs` |
| `crates/*/LICENSE` | Create in each publishable crate | The workspace MIT text |
| `scripts/ci/test/package_licenses.test.mjs` | Create | Coverage of every publishable package through the existing CI test glob |
| `.github/workflows/release.yml` | Change | Commit references for every action and explicit stable Rust |
| `scripts/ci/release_decision.mjs` | Change | Exactly one parent for the published commit |
| `scripts/ci/test/release_decision.test.mjs`, `scripts/ci/test/decide_release.test.mjs` | Change | Decision, CLI, repository and workflow cases |
| `docs/specs/roadmap.md` | Check and update with the rule | Release flow and rejection cases |
| `Cargo.toml`, `Cargo.lock` | Change | The first version |
| `crates/*/README.md` | Change, only if the version is 0.2.0 | The version in their dependency examples |
| `CHANGELOG.md` | Changed by the release pull request | The entries of the release |
| `README.md` | Change | The status, and how to depend on the crates |
| `docs/testing.md` | Change | Squash checklist first, then published status |
| `docs/decisions.md` | Change | Rule coverage first, then the first published version |
| `docs/plans/m2-first-release.md` | Delete | This plan |

## Rules for this slice

- Verify the terminal investigations and Windows prerequisite in Task 0 first.
  Then land three reviewed release changes in order. Land ATK-18, ATK-19 and ATK-21
  together in Task 1. Then land the version commit of Task 2. After the
  workflow publishes, land the docs from Tasks 6 and 7.
- Nothing here runs `cargo publish` without `--dry-run`, `cargo login` or
  `release-plz release`. Only the workflow publishes.
- Nobody but the maintainer creates the token, stores the secret, sets the
  variable or merges the release pull request. Never print, read or copy the
  token.
- While this slice runs, no other slice lands.

## Tasks

### Task 0. Verify terminal evidence before any first release

- [ ] **Check ATK-30, ATK-72 and ATK-32 even on the early path.**

Follow the [investigation checks](../tmux-color-answers.md#investigation-checks).
Require demonstrated causes and deterministic regressions that failed
before and pass after the landed repairs. Verify the full series on
the repaired ATK-30 revision and repeat loaded verification after any
launch repair. Confirm the original proof preceded input Task 14 and
migration. Keep the two records if a repair came after migration.
Read the actual revisions from the evidence.

```sh
git merge-base --is-ancestor "${ATK30_FIX:?missing color repair}" "${COLOR_PROOF:?missing repaired proof}" || exit 1
git merge-base --is-ancestor "${ATK72_FIX:?missing launch repair}" "${LOADED_PROOF:?missing launch proof}" || exit 1
for revision in "$COLOR_PROOF" "$LOADED_PROOF"; do
  git merge-base --is-ancestor "$revision" HEAD || exit 1
  git diff "$revision" HEAD -- rig crates/avandar-tui-term Cargo.toml Cargo.lock
done
node --test "rig/orca/test/*.test.mjs" || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py' || exit 1
```

Require the [completion bar](../tmux-color-answers.md#completion-bar),
including five gated Orca quartets with a bounded common release and
actual concurrent work, own starts and successful statuses, complete
reports and terminal exits. Check all 40 full tmux matches and positive
background answers. Require two matched palette replies before and one
after each clipboard form in all 20 serial full tmux VM runs. Verify the
two negative launch cases and that subsequent changes preserve the
evidence. Repeat affected proof after relevant changes. A recurrence
stops work immediately. A missing diagnosis requires a new decision.
For ATK-32 require an explanation of each recorded drag failure, a failing
then passing regression and a landed repair for each distinct cause, and a
fresh 20 plain and 20 full tmux runs on the repaired revision.
Recheck these conditions on the release candidate before enabling the
workflow. Neither a passing series alone nor early authorization closes an
investigation.

- [ ] **Check the landed fix and Windows evidence for ATK-69.**

Every first release, including an early one, needs the ATK-69 repair
from `m3-term-labs` on its base. Set `ATK69_FIX` to the verified commit
in that task. Check its ancestry and inspect subsequent changes.

```sh
git merge-base --is-ancestor "${ATK69_FIX:?missing Windows proof}" HEAD || exit 1
git diff --stat "$ATK69_FIX"..HEAD -- crates/avandar-tui-term/src/guard crates/avandar-tui-term/examples/term_lab rig/xterm/src/labs/term_lab
cargo test --locked -p avandar-tui-term --all-features guard::tests::recovery || exit 1
```

Check the Windows job from the labs matrix. The same process must
restore all input mode bits after raw plus mouse and then mouse only.
Require the initially raw case and the late retry as well. Confirm
those checks still pass on the release candidate before enabling the
workflow. If a result is missing, no longer applies or fails, hold
release and return the check to MS-3. ATK-69 stays on ATK-2. ATK-64
is worth finishing before the chart recipes reach docs.rs, but does
not hold the release.

### Task 1: Land the release checks before changing the version

**Files:** the licenses, workflow, release rule, tests and three release
documents listed above. Leave versions and the changelog untouched.

- [ ] **Step 1: List what will be published, and see that each name is free**

Run in Bash. Save the names and workspace paths for the checks below.

```sh
set -o pipefail
RELEASE_CHECKS="$(mktemp -d)" || exit 1
cargo metadata --no-deps --format-version 1 \
  | jq -er '.packages[] | select(.publish != []) | [.name, .manifest_path] | @tsv' \
  | sort > "$RELEASE_CHECKS/packages" || exit 1
while IFS=$'\t' read -r crate manifest; do
  answer="$(curl -s -o /dev/null -w '%{http_code}' \
    "https://index.crates.io/${crate:0:2}/${crate:2:2}/${crate}")" || exit 1
  echo "$answer $crate"
done < "$RELEASE_CHECKS/packages"
```

Expected: nine lines, the crates under Produces, each with `404`, which means
that nobody has published the name.

A `200` means that the name is taken. Stop: a rename is the maintainer's
decision, and it is recorded in `docs/decisions.md` before anything else
happens. Resolve any other response before continuing. Keep the same
shell or restore `RELEASE_CHECKS` to the saved directory.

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
cargo install cargo-semver-checks --version '~0.52' --locked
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

Use `0.2.0` instead if the checks require it. Leave the manifest alone
until the next four steps have landed together.

- [ ] **Step 6: Write the three checks and see them fail**

For ATK-18 create `scripts/ci/test/package_licenses.test.mjs`. Run from
the repository root, as the Linux job's `node --test scripts/ci/test/*.test.mjs`
does. Check the exact package entry and the bytes of the file it contains.

```js
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';

const metadata = JSON.parse(execFileSync('cargo', [
  'metadata', '--no-deps', '--format-version', '1',
], { encoding: 'utf8' }));
const publishable = metadata.packages.filter(
  (crate) => crate.publish === null || crate.publish.length > 0,
);
assert.ok(publishable.length > 0);
for (const crate of publishable) {
  test(`${crate.name} ships the workspace license`, () => {
    const files = execFileSync('cargo', [
      '+stable', 'package', '-p', crate.name, '--list', '--allow-dirty',
    ], { encoding: 'utf8' });
    assert.ok(files.split(/\r?\n/).includes('LICENSE'), crate.name);
    const license = join(dirname(crate.manifest_path), 'LICENSE');
    assert.deepEqual(readFileSync(license), readFileSync('LICENSE'));
  });
}
```

For ATK-19 add a workflow test beside `_readJob` in
`scripts/ci/test/decide_release.test.mjs`. Check every action, including
the ones already pinned, and both toolchain inputs.

```js
test('release actions use commits and install stable Rust', () => {
  const workflow = readFileSync(WORKFLOW, 'utf8');
  const actions = workflow.match(/^\s*(?:-\s*)?uses:.*$/gm) ?? [];
  assert.ok(actions.length > 0);
  for (const line of actions) assert.match(line, /@[0-9a-f]{40}(?:\s|$)/);
  for (const job of ['publish', 'pull-request']) {
    assert.match(_readJob(job),
      /uses: dtolnay\/rust-toolchain@[0-9a-f]{40}[^\n]*\n +with:\n +toolchain: stable\b/);
  }
});
```

For ATK-21 change the success fixtures in `release_decision.test.mjs`
(`_createFacts` and `_runDecisionCommand`) to one parent. Keep the squash
whose branch tree differs. Set `parents: '2'` explicitly in the existing
different-tree and unknown-tree refusals. Add this equal-tree case:

```js
test('only one parent qualifies even with identical trees', () => {
  for (const parents of ['0', '2', '3', '', 'unknown']) {
    const decision = decideRelease(_createFacts({ parents }));
    assert.equal(decision.shouldPublish, false);
    assert.match(decision.reason, /one parent/);
  }
});
```

In `decide_release.test.mjs`, keep the real two-parent fixture `mergeCommit`.
Rename its publication test to `a merge with equal trees cannot publish`
and replace its success assertions with these checks:

```js
assert.equal(_git('rev-parse', mergeCommit + '^{tree}'),
  _git('rev-parse', releaseBranchCommit + '^{tree}'));
assert.equal(decision.shouldPublish, false);
assert.match(decision.reason, /one parent/);
assert.equal(output, 'should_publish=false\nis_enabled=true\n');
```

Keep the real squash test with intervening work on `main`. For the tagged
version, call `_decide` with `commit: releaseBranchCommit` and a copy of
`_createReleasePull()` with `merge_commit_sha: releaseBranchCommit` so the
one-parent fixture reaches the tag check. Preserve the workflow's CI SHA and
the condition gating the entire Publish job, including tagging.

Run `node --test scripts/ci/test/*.test.mjs`. Expect failures for missing
licenses, unpinned references and equal-tree merges. Check each reason.

- [ ] **Step 7: Make the packages and release workflow pass**

Copy the root license into each publishable package. Compare any existing
file first and stop on a difference.

```sh
while IFS=$'\t' read -r crate manifest; do
  destination="${manifest%/*}/LICENSE"
  if test -e "$destination"; then
    cmp LICENSE "$destination" || exit 1
  else
    cp LICENSE "$destination" || exit 1
  fi
  git add -- "$destination" || exit 1
done < "$RELEASE_CHECKS/packages"
```

Resolve the reviewed checkout v4 tag to its commit and the Rust action to
a reviewed commit of its default branch. Inspect the action definitions
at those revisions. Use the peeled commit for an annotated tag.

```sh
git ls-remote https://github.com/actions/checkout.git 'refs/tags/v4' 'refs/tags/v4^{}'
git ls-remote --symref https://github.com/dtolnay/rust-toolchain.git HEAD
```

In `.github/workflows/release.yml` use those full 40-character commits in
all three checkout steps and both Rust steps. Give each Rust step a
`with` block containing `toolchain: stable`. Keep the release-plz pins,
checkout refs and job permissions. Leave the CI workflow unchanged.

In `scripts/ci/release_decision.mjs`, keep the different-tree refusal in
`_findContentRefusal(facts)`. Before the tag check, refuse every remaining
case with `facts.parents !== '1'` with the reason
`the release commit must have exactly one parent`. Update the comment.
Keep the rule's arguments and result shape. A squash with a different
tree can still pass every other check.

- [ ] **Step 8: Align the release instructions and verify**

Check the release flow and refusal case in `docs/specs/roadmap.md` against
the implemented rule. In `docs/decisions.md` extend the test list under
“Only a verified merge of the release pull request publishes”. In
`docs/testing.md` update the commit table, rule and checklist. Require
**Squash and merge**, exactly one parent and the SHA that passed CI.
Explicitly cover identical and different trees for a merge commit, and
a passing squash after `main` advances. Document the automatic license
check and stable toolchains. Keep the workflow described as off.

```sh
node --test scripts/ci/test/*.test.mjs
actionlint .github/workflows/release.yml
grep -nE '^ *uses: ' .github/workflows/release.yml | grep -vE '@[0-9a-f]{40}( |$)'
```

All tests pass, actionlint is quiet and the last filter prints nothing
(exit 1 for no matches). Review any new action reference before proceeding.

- [ ] **Step 9: Land one reviewed change with releases off**

```sh
git add .github/workflows/release.yml scripts/ci/release_decision.mjs \
  scripts/ci/test/{package_licenses,decide_release,release_decision}.test.mjs \
  docs/specs/roadmap.md docs/decisions.md docs/testing.md
git diff --cached --check
git diff --cached --stat
git commit -m "chore(release): check package licenses, pin actions and require a squash"
while IFS=$'\t' read -r crate manifest; do
  cargo +stable package -p "$crate" --list | grep -x LICENSE >/dev/null || exit 1
done < "$RELEASE_CHECKS/packages"
cargo +stable publish --workspace --dry-run
cargo test --workspace --all-features
```

Expect one license per publishable package, a successful dry run and green
tests. Use the branch push and CI checks in Task 2 Step 5 for this change
as well. Review ATK-18, ATK-19 and ATK-21 together and verify this exact
commit on `main` before starting Task 2. No version, secret or variable
has changed.

### Task 2: Set the first version

**Files:**
- Change: `Cargo.toml`, `Cargo.lock`
- Change, for 0.2.0 only: `crates/*/README.md`

- [ ] **Step 1: Confirm the prerequisites landed**

Keep the prepared branch. Run the [toolkit checks](README.md#toolkit-checks)
again. Check `git show --stat HEAD` against the reviewed change of Task 1,
then run `node --test scripts/ci/test/*.test.mjs`. Expect all checks to
pass on the exact landed revision. The manifest still says `0.1.0`.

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
node --test scripts/ci/test/*.test.mjs
cargo +stable publish --workspace --dry-run
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every command succeeds, and every job of the run does.

Land the reviewed version commit on `main` with releases still off. Record
its SHA with `VERSION_COMMIT="$(git rev-parse HEAD)"` and wait for its CI
and inactive Release runs to finish. Verify the two changes from Tasks 1
and 2 are both on `main`.

### Task 3: Turn releases on

**Files:** none.

- [ ] **Step 1: Ask for the secret and the variable (Needs a person)**

Before storing the secret or enabling releases, repeat the Task 1 Step 8
checks on the landed version commit. Every action must be pinned, and the
license and single-parent tests must pass. Optionally check the off switch
once. With `RELEASES_ENABLED` unset or set to `false` by the maintainer,
rerun the inactive Release run for this commit. Verify that `Release pull
request` and `Publish` are both skipped and the run has ended before the
maintainer changes the switch.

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

The workflow follows a CI run on `main`. Once enabled, rerun the successful
push CI on the recorded version commit:

```sh
git fetch origin main
test "$(git rev-parse origin/main)" = "$VERSION_COMMIT" || exit 1
CI_RUN="$(gh run list --workflow ci.yml --branch main --event push --commit "$VERSION_COMMIT" --limit 1 --json databaseId --jq '.[0].databaseId')"
PREVIOUS_RELEASE="$(gh run list --workflow release.yml --commit "$VERSION_COMMIT" --limit 1 --json databaseId --jq '.[0].databaseId')"
gh run rerun "$CI_RUN"
gh run watch "$CI_RUN" --exit-status
```

Expected: it succeeds, and a run of `release.yml` starts for it.

- [ ] **Step 4: Watch the workflow open the pull request**

Wait for a new Release run for this SHA, distinct from `PREVIOUS_RELEASE`.
Verify the triggering CI attempt in the run summary.

```sh
PROPOSAL_RUN=$(until gh run list --workflow release.yml --commit "$VERSION_COMMIT" \
  --limit 1 --json databaseId --jq '.[0].databaseId' | grep -vxF "$PREVIOUS_RELEASE" | grep -E '^[0-9]+$'; do sleep 2; done)
gh run watch "$PROPOSAL_RUN" --exit-status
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

Expected: only `CHANGELOG.md`. The pull request body lists the proposed
versions. Only crates with notable changes get changelog sections. Compare
the list with Task 1 and the version with Task 2.

Trim every first-release section on the pull request branch before final
CI. At 0.1.1 the generated entries can include the entire history of
`feat`, `fix`, `perf` and `refactor` commits. Remove duplicates, entries
already covered by 0.1.0 and internal changes, keeping user-visible changes,
breaking changes and migration instructions. Review the resulting diff.

- [ ] **Step 2: Let CI run on it**

Someone with write access selects **Approve workflows to run** in the
pull request's merge box. Check the final head after any changelog edits:

```sh
gh pr checks "$RELEASE_PR" --watch
```

Expected: every check passes.

- [ ] **Step 3: Collect the evidence for the checklist**

Set `ACCEPTED` to the full toolkit SHA in the acceptance record, or to the
commit with equivalent layer evidence for an authorized early release.
Check what changed under the crates and the rig:

```sh
git fetch origin main
test "$(git rev-parse origin/main)" = "$VERSION_COMMIT" || exit 1
git diff --name-status "$ACCEPTED" origin/main -- crates rig
git diff "$ACCEPTED" origin/main -- Cargo.toml Cargo.lock
node --test scripts/ci/test/*.test.mjs
```

Expected: only the new `crates/*/LICENSE` files from ATK-18, plus dependency
example edits for 0.2.0 if needed. Compare each license with the root text.
The manifest and lockfile show only the version changes. All tests pass.
Review any additional difference and rerun the layers it affects before
proceeding. License copies alone require no new terminal measurements.

- [ ] **Step 4: Do the release checklist and merge (Needs a person)**

The maintainer goes through the checklist under
[Releasing](../testing.md#releasing). For this release its judgments are how the
light, dark and unknown palettes read, and how scrolling feels in panes and
lists.

Recheck the final head and CI after every edit. A push to `main` can
replace the proposal. If that happens, review it again from Step 1.

Then the maintainer merges with **Squash and merge**. That is the act that
publishes. It covers all nine crates of this version, also when the job has to
run more than once (Task 5). **Push nothing to `main` from the squash until
both its CI and Release runs have ended**, including any recovery runs.

### Task 5: See the crates arrive

**Files:** none.

- [ ] **Step 1: Watch CI, then the publishing job**

Run:

```sh
git fetch origin main
MERGED="$(gh pr view "$RELEASE_PR" --json mergeCommit --jq '.mergeCommit.oid')"
test "$(git rev-parse origin/main)" = "$MERGED" || exit 1
test "$(git show -s --format=%P "$MERGED" | awk '{print NF}')" = 1 || exit 1
CI_RUN=$(until gh run list --workflow ci.yml --branch main --event push --commit "$MERGED" --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$CI_RUN"
gh run view "$CI_RUN" --json headSha,conclusion
```

Require `success` at `MERGED` before selecting the Release run. If CI ended
`cancelled`, rerun only CI with `gh run rerun "$CI_RUN"` and watch it again.
Use the new Release run triggered by the successful attempt.

```sh
RELEASE_RUN=$(until gh run list --workflow release.yml --commit "$MERGED" --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$RELEASE_RUN"
gh run view "$RELEASE_RUN" --json headSha,conclusion
gh run view "$RELEASE_RUN" --json jobs --jq '.jobs[] | "\(.name): \(.conclusion)"'
```

Verify the triggering CI attempt and SHA. If Release itself ended
`cancelled` after successful CI, run `gh run rerun "$RELEASE_RUN"`, watch
it and check the conclusion again. Neither run may be `cancelled` when
recording a successful release. Expect `Decide: success`. If `Publish`
was skipped, read the reason and check the registry, tag and release
before taking the refusal steps in [Releasing](../testing.md#releasing).

- [ ] **Step 2: Recover a partial release**

Check which versions are on crates.io and read the failed step. If all
crates, the tag and the GitHub release exist, go to Step 3. For outstanding
crates only, resolve the cause first. For a new-crate rate limit follow
the registry's retry time. Then rerun the failed job for this same SHA:

```sh
gh run rerun "$RELEASE_RUN" --failed
gh run watch "$RELEASE_RUN" --exit-status
```

Expect existing versions to be skipped. Only `avandar-tui-kit`, published
last, creates the tag and GitHub release. **If the umbrella version is
already on crates.io and either is missing**, have the maintainer follow
the recovery instructions printed by the final Publish check,
`scripts/ci/check-released.sh`, on `MERGED`. A rerun cannot recreate
them. Verify both the GitHub release and the tag's commit in Step 3.

Any other error: read it before running anything again. A crate that is in the
registry stays there, and the rest of the same version can still follow. If a
published crate is wrong, tell the maintainer: yanking is their decision, and
the correction is a new version through a new pull request.

- [ ] **Step 3: Check the result**

Run:

```sh
while IFS=$'\t' read -r crate manifest; do
  curl -fsS "https://index.crates.io/${crate:0:2}/${crate:2:2}/${crate}" \
    | jq -es --arg version "$FIRST_VERSION" 'any(.[]; .vers == $version and .yanked == false)' || exit 1
  curl -fsS "https://docs.rs/crate/${crate}/${FIRST_VERSION}/status.json"
  echo
done < "$RELEASE_CHECKS/packages"
git fetch --tags origin
test "$(git rev-parse "v${FIRST_VERSION}^{commit}")" = "$MERGED" || exit 1
git rev-parse "v${FIRST_VERSION}^{commit}" "$MERGED"
gh release view "v${FIRST_VERSION}" --json tagName,publishedAt,isDraft
```

Expected: each registry check prints `true` and each docs answer has
`"doc_status":true` and the version. docs.rs builds in a
queue, so a line can say that the crate is not there yet: look again later. The
two commits are the same. The release has the expected tag, a publication
time and `isDraft: false`. Retain the SHA, tag, CI and Release run IDs
and package license results for the checks in `roadmap-closeout`.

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

- [ ] **Step 1: Bring the prepared branch to the published commit**

After the run checks and release verification, keep the same worktree
and advance the slice branch to the published commit:

```sh
git fetch origin main
test -z "$(git status --porcelain)" || exit 1
test "$(git rev-parse origin/main)" = "$MERGED" || exit 1
git merge --ff-only "$MERGED"
```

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

Delete the paragraph under “Releasing” that starts
`The first published version is set by hand, once`. Check with
`grep -c 'is set by hand, once' docs/testing.md`. Expect `0` (exit 1).
Keep the updated squash checklist, workflow approval and recovery rules.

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
`release-plz` finds the last version of each crate in the registry. A new
crate keeps the workspace version. If the registry limits new publications,
follow its retry guidance for outstanding crates. For a missing tag or GitHub
release after the umbrella was published, use the final Publish check above.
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
