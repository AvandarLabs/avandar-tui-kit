# Preparing the toolkit crates for publishing, with releases turned off

<small>Prepared December 31, 2026</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>34</td><td>Insertions (+)</td><td>1,138</td></tr>
> <tr><td>Added</td><td>9</td><td>Deletions (-)</td><td>43</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+1,095</td></tr>
> </table>

</small>

## 1. Purpose

The toolkit is a set of Rust libraries, called crates<sup>G7</sup>, for building terminal apps, and none of them is on crates.io<sup>G8</sup>, the public Rust package registry. Publishing them was not prepared: the package page<sup> G16</sup> of the combined crate<sup> G6</sup> `avandar-tui-kit` would have shown the repository's README, which describes the whole repository and not the crate, CI<sup>G5</sup> never tried to package a crate, and there was no release automation or rule for when a version, which can never be replaced once uploaded, may go out. After this change each of the two existing crates has its own README to serve as its package page, CI packages both on every run of its macOS job, and an automated release is in place, turned off.

This change:

- Makes the mouse crate<sup>G7</sup> depend on a smaller part of ratatui<sup>G18</sup>, and gives the combined crate<sup> G6</sup> its own package page<sup> G16</sup> (§4).
- Checks the features<sup>G3</sup> of every crate<sup>G7</sup> and packages the publishable<sup>G17</sup> ones together in CI<sup>G5</sup> (§5).
- Adds a release workflow<sup>G30</sup>, turned off, that publishes crates<sup>G7</sup> only after a person merges the pull request proposing that release (§6).
- Gives a release one version, changelog and tag, and writes down the steps a person follows before and after it (§7).
- Also ships, unrelated: moves `serde` off a version withdrawn from crates.io<sup>G8</sup> (§4.1).

## 2. Background technical context

```text
.github/workflows/
├── ci.yml                  (changed)
└── release.yml             (new)
Cargo.toml                  (changed)
release-plz.toml            (new)
CHANGELOG.md
crates/
├── avandar-tui-kit/        (changed)
└── ratatui-mouse/          (changed)
docs/testing.md             (changed)
rig/probe/                  (changed)
scripts/ci/                 (changed)
ratatui, ratatui-core
```

<small>

| Unit | What it is |
| --- | --- |
| `ci.yml` | The GitHub Actions workflow<sup>G30</sup> that builds and tests pushes and pull requests on Linux, macOS and Windows. This change adds a second workflow that starts when a CI<sup>G5</sup> run on `main` finishes. |
| `release.yml` | The workflow<sup>G30</sup> that publishes and proposes releases. It starts when a CI<sup>G5</sup> run on `main` finishes. |
| `Cargo.toml` | The root file that groups the repository's packages into one Cargo workspace<sup> G4</sup>. The crates<sup>G7</sup> under `crates/` inherit its version number and dependency versions. |
| `release-plz.toml` | The settings for release-plz<sup>G23</sup>, an outside tool that proposes the next version and uploads the crates<sup>G7</sup>. The `release.yml` workflow<sup>G30</sup> runs that tool. |
| `CHANGELOG.md` | The notes on what each version of the toolkit changed. release-plz<sup>G23</sup> adds to it in the pull request that proposes a release. |
| `avandar-tui-kit` | The combined crate<sup> G6</sup> an app depends on to get the toolkit's parts. It re-exports each part's own crate<sup>G7</sup> when the app turns on the feature<sup>G3</sup> for that part. |
| `ratatui-mouse` | The crate<sup>G7</sup> for mouse input: selecting text, and routing mouse events to an app's panes. An app uses it directly or through the `mouse` feature<sup>G3</sup> of `avandar-tui-kit`. |
| `docs/testing.md` | How the toolkit is tested, including the judgments a person makes before a release. This change adds its instructions for releasing. |
| `rig/probe` | A program that records what a terminal supports, in a package named `rig-probe` that is never published. That package also holds the tests of the script that checks features<sup>G3</sup> and of a script that fetches the results of Windows CI<sup>G5</sup> runs. |
| `scripts/ci` | The scripts that the GitHub Actions workflows<sup>G30</sup> call, with the tests of the release scripts. It holds the per-feature<sup>G3</sup> compile check and, new here, the rule<sup> G22</sup> that decides whether to publish. |
| `ratatui`, `ratatui-core` | External libraries for drawing terminal screens. `ratatui-core` holds the basic types, such as screen rectangles, and `ratatui` re-exports them beside its widgets. |

</small>

## 3. Shape of the solution

A release follows CI<sup>G5</sup>. A push to `main` runs CI as before, now with more checks (§5). When that run finishes, a second GitHub Actions workflow<sup>G30</sup>, `release.yml`, starts. It does nothing unless a person has switched releases on, and then it publishes the commit if that commit merged the pull request proposing a release. Unless publishing failed, it also opens or updates a pull request for the next release. That pull request is made by release-plz<sup>G23</sup>, a tool that works out the next version from the commit history and from changes to the public API, and uploads crates<sup>G7</sup> in dependency order.

```mermaid
%%{init: {'themeVariables': {'fontSize': '20px'}, 'flowchart': {'wrappingWidth': 340, 'rankSpacing': 25}}}%%
flowchart TD
  A["A commit is pushed to main"] --> B["CI: tests, feature checks<br/>of every crate,<br/>and a packaging dry run"]
  B --> C{"CI succeeded, and a person set<br/>RELEASES_ENABLED to true?"}
  C -- "no" --> D["Nothing is published<br/>and no pull request is opened"]
  C -- "yes" --> E{"Is this commit the merge of the<br/>release pull request, with a version<br/>that has no tag yet?"}
  E -- "yes" --> F["Publish the crates to crates.io,<br/>then one tag and one GitHub release"]
  E -- "no" --> G["release-plz opens or updates<br/>the release pull request"]
  F -- "after a<br/>successful publish" --> G
```

> *As the repository is set up now, every run would end on the "no" side of the first question, because there is no `RELEASES_ENABLED` variable. There is no registry token<sup> G19</sup> either.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **CI<sup>G5</sup>** | The automated checks GitHub runs. |
> | **`RELEASES_ENABLED`** | The repository variable<sup> G24</sup> that switches releases on. |
> | **release-plz<sup>G23</sup>** | The outside tool that proposes the next version and uploads the crates<sup>G7</sup>. |

The crate<sup>G7</sup> changes in §4 do not depend on releasing and can be reviewed on their own. §5 comes before §6 because the release workflow<sup>G30</sup> publishes only after that CI<sup>G5</sup> run succeeded.

## 4. The two existing crates are prepared for the package registry

This strand prepares the two existing crates<sup>G7</sup> for someone who finds them in the registry<sup>G8</sup>. `ratatui-mouse` handles mouse input for terminal apps, and `avandar-tui-kit` is the combined crate<sup> G6</sup> that re-exports the others, each behind a cargo feature<sup> G3</sup>, which is an opt-in switch in an app's dependency list.

### 4.1 `ratatui-mouse` depends on `ratatui-core`, which holds ratatui's basic types, instead of the whole library

**File: `crates/ratatui-mouse/Cargo.toml`**

```toml {2}
[dependencies]
ratatui-core.workspace = true
crossterm.workspace = true
unicode-segmentation.workspace = true
vt100 = { workspace = true, optional = true }
```

ratatui<sup>G18</sup> is the drawing library the toolkit is built around. The mouse crate<sup>G7</sup> draws no widget: it needs screen rectangles, the cell buffer and styles, which ratatui itself re-exports from the smaller `ratatui-core`. A `Rect` or `Buffer` taken from `ratatui` is therefore the same type as one taken from `ratatui-core`, and an app keeps passing its own in. The source files that used those types change only their import path, and the crate's tests and its `mouse_lab` example still depend on the full `ratatui` to draw.

The lockfile also moves `serde` and its two companion crates<sup>G7</sup> from 1.0.229 to 1.0.230, because 1.0.229 was withdrawn ("yanked<sup>G31</sup>") from crates.io<sup>G8</sup>.

### 4.2 The combined crate gets its own README, and docs.rs is told to build both crates with every feature

The combined crate's<sup> G6</sup> manifest<sup>G14</sup> pointed at the repository's README, so its package page<sup> G16</sup> would have described the repository. It now has `crates/avandar-tui-kit/README.md`, which says how to turn a part on and shows a short example. The repository README gains a table of crates<sup>G7</sup> and says that nothing is on crates.io<sup>G8</sup> yet.

**File: `crates/avandar-tui-kit/src/lib.rs`**

```rust
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's example with the feature it uses.
#[cfg(all(doctest, feature = "mouse"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
```

The empty struct exists only while the documentation tests are compiled with the `mouse` feature<sup>G3</sup> on. Its documentation is the README, so `cargo test --all-features`, which CI<sup>G5</sup> runs, compiles the README's example, and an example that stops matching the API fails those tests.

Both manifests<sup>G14</sup> also tell docs.rs<sup>G10</sup>, the site that builds API documentation for published crates<sup>G7</sup>, to enable every feature<sup>G3</sup> and to pass `--cfg docsrs`. The excerpt's `cfg_attr` line reacts to that flag and makes the generated pages label what needs a feature, for instance "Available on crate feature `mouse` only". The flag is not set in ordinary builds, so they need no nightly compiler.

## 5. CI checks every crate and packages the publishable ones before any release can follow

A release publishes what one CI<sup>G5</sup> run accepted, so this strand widens what that run covers. CI also runs the tests of the release scripts (§6) in its Linux job, before that job builds anything.

### 5.1 A crate marked as unpublishable is still checked with each of its features

The feature<sup>G3</sup> check compiles each crate<sup>G7</sup> with no features, with each feature alone, and with all of them. It used to skip a crate whose manifest<sup>G14</sup> says `publish = false`. It now covers every crate under `crates/`, in both the Unix script `scripts/ci/check-features.sh` and the Windows copy inside `ci.yml`. The feature combinations of a new crate that is kept unpublishable while it is being built would otherwise go unchecked. Both current crates are publishable<sup>G17</sup>, so the commands that run today do not change.

### 5.2 Every publishable crate is packaged and compiled from its package on each CI run

**File: `.github/workflows/ci.yml`**

```yaml {7,8}
jobs:
  ...
  macos:
    ...
    steps:
      ...
      - name: Package every publishable crate together
        run: cargo +stable publish --workspace --dry-run
```

The command builds each package as a user would download it and uploads nothing. Because it handles the workspace<sup>G4</sup> at once, `avandar-tui-kit` compiles against the packaged `ratatui-mouse` although neither is in the registry<sup>G8</sup>. It runs in the macOS job only, on the stable compiler: the oldest compiler the project supports, Rust 1.88, rejects `--workspace` for `publish`.

## 6. Crates are published only when releases are switched on and the commit on `main` merged the release pull request

This strand is `.github/workflows/release.yml` and the rule<sup> G22</sup> it asks before uploading anything. It answers what has to be true before a version, which cannot be replaced, goes to crates.io<sup>G8</sup>.

Merging to `main` does not itself publish. The workflow<sup>G30</sup> starts when a CI<sup>G5</sup> run on `main` completes, which GitHub supports only for a workflow file already on the default branch [1], so it has never run on GitHub. release-plz<sup>G23</sup> has a setting, `release_always = false`, that makes it publish only when the commit it runs on merged its own pull request, and this repository uses it. With that setting release-plz recognizes its pull request by how the branch name starts [2], so the workflow checks more before it lets release-plz publish.

### 6.1 Publishing starts only after three acts by a person

1. Deciding to publish the toolkit's crates<sup>G7</sup> at all. No setting stands for this act, so the workflow<sup>G30</sup> cannot check it.
2. Storing a crates.io<sup>G8</sup> token<sup>G19</sup> as the repository secret<sup> G24</sup> `CARGO_REGISTRY_TOKEN`.
3. Setting the repository variable<sup> G24</sup> `RELEASES_ENABLED` to `true`.

The repository has neither the secret nor the variable, and this change creates neither.

### 6.2 Three jobs run after CI: decide, publish, and propose the next release

Deciding is separate from uploading, so the job that decides can only read the repository and its pull requests, and the two jobs that can change anything run only after its answer.

#### Step 1. `decide`

It checks out the commit CI<sup>G5</sup> ran on and runs `scripts/ci/decide-release.sh`. It is skipped unless `RELEASES_ENABLED` is `true` and the CI run that just finished was for a push and succeeded. It produces two outputs that the other jobs read: `should_publish`, and `is_enabled`, which says that the variable is exactly `true`. The second exists because a GitHub Actions condition treats `TRUE` as equal to `true`, and the script compares exactly. It uploads nothing.

#### Step 2. `publish`

**File: `.github/workflows/release.yml`**

```yaml {7,8}
jobs:
  ...
  publish:
    name: Publish
    needs: decide
    if: >-
      vars.RELEASES_ENABLED == 'true'
      && needs.decide.outputs.should_publish == 'true'
```

It checks out the same commit, repeats the packaging dry run, lets release-plz<sup>G23</sup> publish the crates<sup>G7</sup> with the tag and GitHub release<sup> G11</sup>, and ends with a check that the tag and release exist (§7.4). The condition reads the variable again because GitHub keeps the outputs of `decide` when only a failed job is run again: without the second read, switching releases off would not stop that rerun.

#### Step 3. `pull-request`

It checks out `main` and runs release-plz's<sup>G23</sup> `release-pr` command, which opens or updates the pull request holding the next version and changelog. It runs after `publish` succeeded or was skipped, and does not run when `publish` failed, so no new proposal is stacked on a half-finished release. It also requires `decide` to have succeeded with `is_enabled`. It receives no registry token<sup> G19</sup>.

### 6.3 The publish-decision script refuses unless every fact about the commit allows publishing

The `decide` job's answer comes from two scripts: `scripts/ci/decide-release.sh` gathers facts about the commit and `scripts/ci/release_decision.mjs` judges them. The second script is handed every fact, on its command line or standard input, reads no repository and calls no network, so each refusal has a test that states its facts directly.

| Fact | Where the shell script gets it |
| --- | --- |
| Whether releases are on | The repository variable<sup> G24</sup> |
| What started CI<sup>G5</sup>, on which branch and commit, and how it ended | The finished CI<sup>G5</sup> run |
| The commit's parent count and its tree<sup>G29</sup> (git's record of every file in it) | `git` in the checkout |
| The pull requests behind the commit<sup> G1</sup> | GitHub's API |
| The tree<sup>G29</sup> of the release branch's<sup> G20</sup> last commit | GitHub's API |
| Whether the tag for this version exists | The tags in the checkout, with the version from `cargo metadata` |

If the commit, GitHub's answers or the version cannot be read, the script stops with an error, the `decide` job fails, and neither of the other two jobs runs. The tag is different: one that the checkout does not hold counts as absent, which is why the job fetches the full history with its tags.

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 320}}}%%
flowchart TD
  A["1. Is RELEASES_ENABLED<br/>exactly true?"]
  B["2. Did CI succeed for<br/>a push to main?"]
  C["3. Is a pull request behind the<br/>commit release-plz's own?"]
  D["4. Is it the only pull request<br/>behind the commit?"]
  E["5. Is it merged, with this commit<br/>as its merge commit?"]
  F["6. One parent, or the same files<br/>as the release branch?"]
  G["7. Is the tag for this<br/>version absent?"]
  H["Publish"]
  A -- "yes" --> B -- "yes" --> C -- "yes" --> D -- "yes" --> E -- "yes" --> F -- "yes" --> G -- "yes" --> H
  A -- "no" --> R["Publish nothing,<br/>and report which question failed"]
  B -- "no" --> R
  C -- "no" --> R
  D -- "no" --> R
  E -- "no" --> R
  F -- "no" --> R
  G -- "no" --> R
```

> *The questions are asked in this order, and the first "no" ends the decision with its reason.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **CI<sup>G5</sup>** | The automated checks GitHub runs. |
> | **`RELEASES_ENABLED`** | The repository variable<sup> G24</sup> that switches releases on. |
> | **release-plz<sup>G23</sup>** | The outside tool that proposes the next version and uploads the crates<sup>G7</sup>. |
> | **Publish** | Upload the crates<sup>G7</sup> to crates.io<sup>G8</sup>. |

"release-plz's<sup>G23</sup> own" means four things at once:

**File: `scripts/ci/release_decision.mjs`**

```javascript
function _isReleasePullRequest(pull, repository) {
  return (
    pull.head?.ref?.startsWith(RELEASE_BRANCH_PREFIX) === true &&
    pull.head?.repo?.full_name === repository &&
    pull.base?.ref === DEFAULT_BRANCH &&
    pull.user?.login === RELEASE_AUTHOR
  );
}
```

The branch name starts with `release-plz-`, the branch is in this repository and not a fork, the pull request targets `main`, and GitHub Actions opened it. A commit with more than one pull request behind it is refused too. release-plz<sup>G23</sup> picks one of them by its branch name prefix, and `decide-release.sh` separately picks one by its merge commit to read the release branch's<sup> G20</sup> files from. With two pull requests, neither choice is certain to be the one the rule<sup> G22</sup> checked.

### 6.4 After a merge commit release-plz publishes the release branch's last commit, so that commit must hold the same files

Question 6 in the diagram exists because release-plz<sup>G23</sup> does not always publish the commit it is started on. When the release pull request's<sup> G21</sup> last commit is part of `main`'s history, which is what a merge commit does, release-plz checks that commit out and publishes from it. A squash or a rebase creates new commits instead, so it publishes the commit CI<sup>G5</sup> ran on. The rule<sup> G22</sup> treats the two shapes differently:

**File: `scripts/ci/release_decision.mjs`**

```javascript {5,6}
function _findContentRefusal(facts) {
  // After a merge with a merge commit release-plz publishes the branch's last
  // commit and not the one CI ran on. That is safe only with the same files.
  const isSquashed = facts.parents === '1';
  if (!isSquashed && (facts.commitTree === '' || facts.commitTree !== facts.branchTree)) {
    return 'the merge commit and the release branch hold different files';
  }
  ...
}
```

Suppose release pull request<sup> G21</sup> #12 is open and another change lands on `main` before #12 is merged, so the release branch<sup> G20</sup> no longer holds the same files as the merged result:

| How #12 is merged | Facts the rule sees | Answer |
| --- | --- | --- |
| Squash and merge<sup> G26</sup> | One parent, different trees<sup>G29</sup> | `{"shouldPublish":true,"reason":"release pull request #12 was merged"}` |
| Merge commit | Two parents, different trees<sup>G29</sup> | `{"shouldPublish":false,"reason":"the merge commit and the release branch hold different files"}` |

An ordinary push, with no pull request of release-plz<sup>G23</sup> behind it, answers `no release pull request is behind this commit`.

### 6.5 A commit whose version number already has a git tag publishes nothing

Question 7 in the diagram prevents a half release. release-plz<sup>G23</sup> skips a crate<sup>G7</sup> whose tag exists and publishes the rest, and only the combined crate<sup> G6</sup> is tagged `v<version>` (§7.1). Running it on a commit whose version is already tagged could therefore upload the other crates and not `avandar-tui-kit`. The rule<sup> G22</sup> refuses the whole commit instead. This also covers a rerun of a release that has completed.

## 7. One release has one version, one changelog and one tag, and a person handles the exceptions

§6 decides whether to publish. This strand covers what a release consists of, configured in `release-plz.toml`, and what a person does before and after one, written in `docs/testing.md` under "Releasing".

### 7.1 All crates share a version, and the combined crate carries the tag

**File: `release-plz.toml`**

```toml {3,4,9,11}
[workspace]
...
git_tag_enable = false
git_release_enable = false
...

[[package]]
name = "avandar-tui-kit"
git_tag_enable = true
git_tag_name = "v{{ version }}"
git_release_enable = true
git_release_name = "v{{ version }}"
...
```

Every crate<sup>G7</sup> inherits its version number from the workspace<sup>G4</sup>. Tags and GitHub releases<sup> G11</sup> are switched off for all packages and on again for `avandar-tui-kit`, which depends on all the others and is therefore published last.

`CHANGELOG.md` gets one section per crate<sup>G7</sup> with a notable commit: `feat`, `fix`, `perf`, `refactor` or a breaking change. The GitHub release<sup> G11</sup> holds only a link to that file, and the release pull request's<sup> G21</sup> description lists the versions and any breaking API changes release-plz<sup>G23</sup> detects. Neither one includes the notes that release-plz can copy out of `CHANGELOG.md`. release-plz copies the first section whose heading starts with a version number. The new headings start with a crate name, so it would copy the old 0.1.0 notes.

### 7.2 The first published version is set by hand, once

release-plz<sup>G23</sup> reads each crate's<sup>G7</sup> last version from the registry<sup>G8</sup>. `avandar-tui-kit` was never published, yet the tag `v0.1.0` exists from a time when a release was only a tag, and release-plz 0.5.1 stops with an error on that combination. With the version set to 0.1.1 it runs, and lists `ratatui-mouse` and then `avandar-tui-kit` as the crates to release. So one ordinary commit sets the first version, 0.1.1, or 0.2.0 if a public API broke since the tag. That commit is not part of this change. Appendix A reproduces both answers in a throwaway clone.

### 7.3 A person checks the release pull request and merges it with Squash and merge

The checklist asks the person to confirm all of the following:

- The test layers<sup> G27</sup> the change can affect have passed, including the two that CI<sup>G5</sup> has no way to run (the tests in Orca<sup>G15</sup> and in iTerm2<sup>G12</sup> inside a virtual machine).
- The judgments only a person can make are recorded (how scrolling feels, whether colors read well), with a table of the judgments that later crates<sup>G7</sup> add.
- The version number matches the size of the changes and the changelog says what a user needs to know.
- CI<sup>G5</sup> passed.

CI<sup>G5</sup> does not start by itself on a pull request opened by the workflow<sup>G30</sup>. GitHub documents that it creates the runs and holds them until a person with write access approves them [3], and the checklist has that person select **Approve workflows to run** in the merge box. `docs/plans/m2-first-release.md` still carries the older wording of this step, which a later planning pass corrects.

The checklist requires **Squash and merge<sup> G26</sup>** because of §6.4: a merge commit is refused whenever `main` received another change after the release branch<sup> G20</sup> was last updated.

### 7.4 A release that fails part way is finished by hand before anything is reverted

This subsection follows a release pull request<sup> G21</sup> from proposal to release, including the three ways it can stop short once CI<sup>G5</sup> has passed. A run that was cancelled is covered at the end.

```mermaid
stateDiagram-v2
  state "Release pull request<br/>is open" as Open
  state "Merged, CI passed" as Merged
  state "Refused, nothing uploaded" as Refused
  state "Publish failed, some crates may be on crates.io" as Partial
  state "Crates published, tag or GitHub release missing" as Untagged
  state "Released with tag and GitHub release" as Done
  [*] --> Open: release-plz proposes<br/>a version
  Open --> Merged: a person squash-merges
  Merged --> Refused: rule says no
  Merged --> Partial: publishing fails
  Merged --> Untagged: final check fails
  Merged --> Done: all succeeds
  Refused --> Open: revert the release merge, then push
  Partial --> Done: rerun the failed job
  Untagged --> Done: run the printed command
  Done --> [*]
```

> *A published crate<sup>G7</sup> cannot be taken back, so every path out of a partial release goes forward. A revert is only for a refusal after which nothing was uploaded.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **CI<sup>G5</sup>** | The automated checks GitHub runs. |
> | **release-plz<sup>G23</sup>** | The outside tool that proposes the next version and uploads the crates<sup>G7</sup>. |
> | **rule** | The script that decides whether a commit may be published. |

A rerun after a partial upload works because release-plz<sup>G23</sup> skips what the registry<sup>G8</sup> already has. The same skipping is why a rerun cannot create a missing tag: if `avandar-tui-kit` is already uploaded, release-plz passes over it and reports success. `scripts/ci/check-released.sh` therefore runs last in `publish`, asks GitHub for the tag and the release, and fails with the `gh release create` command to run. Only an HTTP 404 counts as "missing"; any other error says that GitHub could not be asked and to run the job again.

A refused run may already have opened a new release pull request<sup> G21</sup>. A person must not merge it before the revert, because it repeats the changelog section and does not list every crate<sup>G7</sup>. Neither the code nor the docs record why it comes out that way.

GitHub keeps one waiting run per concurrency group (a named queue for workflow<sup>G30</sup> runs) and drops the older one. A release merge whose CI<sup>G5</sup> or release run was cancelled that way was not refused: the person runs it again.

## 8. Decisions

- **The mouse crate<sup>G7</sup> depends on `ratatui-core`, not `ratatui`.** The rejected alternative is keeping `ratatui` with its default features<sup>G3</sup> off, which the crate did; it draws no widget, so it needs only the core types. A part of the mouse crate that has to draw a widget would reverse this.
- **The project's own script decides whether release-plz<sup>G23</sup> may publish a commit.** The rejected alternative is relying on `release_always = false` alone, which recognizes a release pull request<sup> G21</sup> by its branch prefix [2] and does not check its author, its target branch or how CI<sup>G5</sup> ended. release-plz checking those itself would make the rule<sup> G22</sup> redundant.
- **The publish decision is a script that is handed every fact, on its command line or standard input.** The rejected alternative is writing the conditions into the workflow<sup>G30</sup> file, where they could only be tried by running a release. A way to test workflow conditions locally with the same coverage would reopen it.
- **A commit with more than one pull request behind it is never published.** The rejected alternative is picking the release pull request<sup> G21</sup> out of several, but release-plz<sup>G23</sup> and the shell script each pick one independently. It would be reversed if release-plz, `decide-release.sh` and `release_decision.mjs` could all be made to use one named pull request.
- **A merge commit is accepted when its files equal the release branch's<sup> G20</sup> files.** The rejected alternative is refusing every merge commit. The recorded reason for accepting one is that the files match. ATK-21 (publish and tag only the commit CI<sup>G5</sup> ran on) revisits this.
- **The publishing and proposing jobs read `RELEASES_ENABLED` again.** The rejected alternative is trusting the first job's answer, which GitHub keeps when a failed job alone is rerun. A platform that re-evaluated it would make the second read unnecessary.
- **One version, changelog, tag and GitHub release<sup> G11</sup> cover all crates<sup>G7</sup>.** The rejected alternative is versioning and tagging each crate apart, which release-plz<sup>G23</sup> can do. With several versions an app could compile two copies of a toolkit crate whose types do not pass between each other. A crate with users outside the toolkit, once it is on crates.io<sup>G8</sup>, would reopen it.
- **The first version is set in an ordinary commit.** The rejected alternative is letting release-plz<sup>G23</sup> propose it, which fails with the existing tag (§7.2). This is a one-time event.
- **Packaging is checked in the macOS job only.** The rejected alternative is running it in all three platform jobs. The reason for macOS alone is not recorded; a package that builds on macOS and fails elsewhere would reverse it. The `publish` job repeats the dry run on Linux before uploading.

## 9. Decisions made for you

### PX1 Size of a change

Keep each change independently testable. Split large crates<sup>G7</sup> by module family and move real callers early so interface gaps surface in time. Each app’s changes run in order because they share files.

### PX2 Shared edits

Only disjoint registration rows and derived lockfile updates may overlap. Order shared code, feature<sup>G3</sup> keys, glue and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.

### PX3 One toolkit revision per app

Use one full, publicly fetchable toolkit main commit for every toolkit crate<sup>G7</sup> in an app and commit the lockfile. The umbrella<sup>G6</sup> is the normal dependency. Until M7<sup>G13</sup>, dif<sup>G9</sup> uses individual crates for emulator support. Adoption can proceed before a release. Each app’s last switch requires one compatible published version and a locked build with tests.

### PX4 Release workflow and first version

Keep release-plz<sup>G23</sup> inactive until explicitly enabled with the required publishing credential. Keep packaging checks active. After authorization, require the intended merged release PR and green CI<sup>G5</sup> on that exact main commit. Use `release_always = false` and verify the merge independently because [release-plz recognizes a branch prefix](https://release-plz.dev/docs/config#the-release_always-field). Dry-run initial and subsequent packaging, dependency order and a single workspace<sup>G4</sup> version and tag. The existing v0.1.0 tag makes 0.1.1 a candidate for a nonbreaking first release. Recheck the release diff and put any necessary manual bump in the release change. This leaves publication authority open.

### PX13 Human release checks

A person judges the affected palettes and scrolling before a release, including any authorized app push that itself publishes. Engineering checks still gate landing. Record the judgment and retest changes before release.

### PX14 Crate boundaries

The design uses one roadmap and seven crate<sup>G7</sup> specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The brain<sup>G2</sup> upgrade can start independently. Platform behavior and the editor choice require evidence in the slices<sup>G25</sup> that own them.

### PX19 Complete capabilities only

Keep a new crate<sup>G7</sup> at `publish = false` and outside the umbrella<sup>G6</sup> until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features<sup>G3</sup> in every crate and package publishable crates<sup> G17</sup> with their dependencies. Publication requires separate approval.

### PX20 Release and acceptance boundaries

Leave publishing off. Check packaging before registry<sup>G8</sup> dependencies exist. Prove disabled, ordinary push, failed CI<sup>G5</sup> and wrong-commit cases publish nothing. Verify a merged release pull request<sup> G21</sup> independently against the successful main commit, and dry-run both first and later releases from the checked revision.

### PX24 Approval for planning

The revised roadmap and seven crate<sup>G7</sup> specifications are approved for the user as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded user choices and closeout retain their separate approval requirements.

## 10. Deliberately not handled

- **Nothing is published or enabled.** There is no version bump, tag, secret or variable, and the release workflow<sup>G30</sup> has not run on GitHub because it starts only from `main`.
- **Turning releases on belongs to the later slice<sup>G25</sup> m2-first-release,** planned in `docs/plans/m2-first-release.md`, together with the first version.
- **Three open follow-ups belong to that slice<sup>G25</sup>:** ATK-18 (ship the license text in every published crate<sup>G7</sup>), ATK-19 (name every release workflow<sup>G30</sup> action by commit) and ATK-21 (publish and tag only the commit CI<sup>G5</sup> ran on).
- **Two open tracker tasks<sup> G28</sup> are not assigned to a slice<sup>G25</sup>:** ATK-20 (keep runs that cannot release out of the release concurrency group) and ATK-22 (propose a release only from the commit CI<sup>G5</sup> passed on).
- **docs.rs<sup>G10</sup> has not built these crates<sup>G7</sup>,** which it does only after publication. The settings were tried locally (Appendix A).
- **No public Rust item changes its name, path or type.**

## 11. Open questions

There are no open questions for the reviewer.

## 12. Sources

[1] GitHub, "Events that trigger workflows: workflow_run", GitHub Docs. https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_run

[2] release-plz, "Configuration: the release_always field". https://release-plz.dev/docs/config#the-release_always-field

[3] GitHub, "GITHUB_TOKEN", GitHub Docs. https://docs.github.com/en/actions/concepts/security/github_token

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

Nothing here publishes, tags or changes anything on GitHub.

1. Start from a fresh checkout of the branch. Install a Rust toolchain with [rustup](https://rustup.rs) (stable), plus `node` 22 or newer, `python3`, `git` and `jq`. No app or database is involved, and only the last step needs a sign-in.

2. Run the tests of the release scripts. A pass reports no failures.

   ```sh
   node --test scripts/ci/test/*.test.mjs
   ```

3. Ask the rule<sup> G22</sup> about an ordinary push. It answers `"shouldPublish":false` with `no release pull request is behind this commit`.

   ```sh
   printf '[]' | node scripts/ci/release_decision.mjs --enabled true --ci-event push \
     --ci-branch main --ci-conclusion success --commit abc \
     --repository AvandarLabs/avandar-tui-kit --parents 1 --commit-tree t1 \
     --branch-tree none --is-tagged false --pulls -
   ```

4. Ask it about a squash-merged release pull request<sup> G21</sup> after `main` moved. It answers `"shouldPublish":true`.

   ```sh
   printf '%s' '[{"number":12,"merged_at":"2026-01-02T03:04:05Z",
     "merge_commit_sha":"abc","user":{"login":"github-actions[bot]"},
     "base":{"ref":"main"},"head":{"ref":"release-plz-1",
     "repo":{"full_name":"AvandarLabs/avandar-tui-kit"}}}]' |
     node scripts/ci/release_decision.mjs --enabled true --ci-event push \
     --ci-branch main --ci-conclusion success --commit abc \
     --repository AvandarLabs/avandar-tui-kit --parents 1 --commit-tree t1 \
     --branch-tree t2 --is-tagged false --pulls -
   ```

5. Run the same command with `--parents 2`. It now answers that the merge commit and the release branch<sup> G20</sup> hold different files.

6. Check every crate's<sup>G7</sup> features<sup>G3</sup>. The last line reports 6 commands across 2 crates.

   ```sh
   ./scripts/ci/check-features.sh
   ```

7. Package both crates<sup>G7</sup>, with no uncommitted changes. `ratatui-mouse` is listed for upload before `avandar-tui-kit`, and each upload is aborted as a dry run.

   ```sh
   cargo +stable publish --workspace --dry-run
   ```

8. List the mouse crate's<sup>G7</sup> direct dependencies. `ratatui-core` appears and `ratatui` does not.

   ```sh
   cargo tree -p ratatui-mouse --edges normal --depth 1
   ```

9. Compile and run the README example, then test the script that checks features<sup>G3</sup>.

   ```sh
   cargo test -p avandar-tui-kit --all-features --doc
   ```

   ```sh
   cargo test -p rig-probe --test windows_runner_cli
   ```

10. Build the documentation as docs.rs<sup>G10</sup> would. `RUSTC_BOOTSTRAP=1` lets the stable compiler accept the nightly-only labels for this one command. Then open `target/doc/avandar_tui_kit/index.html` and look for the `mouse` feature<sup>G3</sup> label.

    ```sh
    RUSTC_BOOTSTRAP=1 RUSTDOCFLAGS="--cfg docsrs" \
      cargo doc --workspace --all-features --no-deps
    ```

11. See why the first version is set by hand, in a throwaway clone.

    ```sh
    cargo install release-plz@0.5.1 --locked
    trial="$(mktemp -d)"
    git clone . "$trial/next"
    cd "$trial/next"
    git remote set-url origin https://github.com/AvandarLabs/avandar-tui-kit
    git checkout -B main
    release-plz update
    ```

    It stops, saying that the package is not in the registry<sup>G8</sup> but the tag `v0.1.0` exists. Now set 0.1.1:

    ```sh
    perl -pi -e 's/^version = "0\.1\.0"/version = "0.1.1"/; s/(path = "crates\/ratatui-mouse", version = ")0\.1\.0/${1}0.1.1/' Cargo.toml
    cargo update --workspace
    git commit -am "chore: set version 0.1.1"
    release-plz update
    ```

    It lists `ratatui-mouse` 0.1.1, then `avandar-tui-kit` 0.1.1. Leave the clone:

    ```sh
    cd - && rm -rf "$trial"
    ```

12. Confirm releases are off. Neither list names `RELEASES_ENABLED` or `CARGO_REGISTRY_TOKEN`. This needs a signed-in `gh` with access to the repository.

    ```sh
    gh variable list --repo AvandarLabs/avandar-tui-kit
    gh secret list --repo AvandarLabs/avandar-tui-kit
    ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Behind the commit | A pull request is behind a commit when GitHub lists it as associated with that commit. |
| **G2** brain | An app in the `jpsyx/brain` repository that is planned to start using the toolkit. |
| **G3** Cargo feature (feature, features) | An opt-in switch on a Rust library. An app turns it on in its dependency list to compile that part. |
| **G4** Cargo workspace (workspace) | The group of packages in this repository, built together and sharing one version number. |
| **G5** CI | The automated checks GitHub runs on pushes and pull requests. |
| **G6** Combined crate (umbrella, umbrella crate) | `avandar-tui-kit`, the one library an app normally depends on. It passes through each part's own library when the app turns that part on. |
| **G7** Crate | A Rust library or program that is versioned and published as one package. |
| **G8** crates.io (registry) | The public site Rust libraries are published to and downloaded from. A published version cannot be replaced. |
| **G9** dif | A terminal app in the `AvandarLabs/avandar` repository, under `apps/difit-wrapper/`, that uses parts of the toolkit. |
| **G10** docs.rs | The site that builds and hosts API documentation for every published Rust library. |
| **G11** GitHub release | A named entry on the repository's Releases page, attached to a tag. |
| **G12** iTerm2 | A terminal app for macOS, one of those the toolkit is tested in. |
| **G13** M7 | Milestone 7 of the toolkit's roadmap, which builds `avandar-tui-pty`, the part for running other programs inside a pane. |
| **G14** Manifest | The `Cargo.toml` file that describes a package: its name, version, dependencies and features<sup>G3</sup>. |
| **G15** Orca | A desktop app with a built-in terminal, one of the places the toolkit is tested. |
| **G16** Package page | A library's page on crates.io<sup>G8</sup>, which shows its README. |
| **G17** Publishable crate (publishable) | A crate<sup>G7</sup> whose manifest<sup>G14</sup> does not forbid uploading it to crates.io<sup>G8</sup>. |
| **G18** ratatui | The Rust library for drawing terminal screens that the toolkit is built around. |
| **G19** Registry token (token) | The secret key that allows uploading crates<sup>G7</sup> to crates.io<sup>G8</sup>. |
| **G20** Release branch | The branch that holds the changes of the release pull request<sup> G21</sup>. |
| **G21** Release pull request | The pull request release-plz<sup>G23</sup> opens to propose the next version and changelog. Merging it is what asks for a release. |
| **G22** Release rule (the rule) | The project's check, in `scripts/ci/release_decision.mjs`, that answers whether a commit may be published. |
| **G23** release-plz | An outside tool that proposes the next version in a pull request and then uploads the crates<sup>G7</sup>. |
| **G24** Repository variable (repository secret) | A named setting stored in the GitHub repository that workflows<sup>G30</sup> can read. A secret is one whose value is hidden. |
| **G25** Slice | One separately delivered and reviewed piece of the planned work. |
| **G26** Squash and merge | GitHub's merge choice that puts a pull request on `main` as a single new commit. |
| **G27** Test layer | One of the numbered levels of testing in `docs/testing.md`, from unit tests up to real terminals. |
| **G28** Tracker task | A to-do kept as a file under `docs/product-manager/tasks`, named by an ID such as ATK-20. |
| **G29** Tree | Git's record of every file in a commit. Two commits with the same tree hold the same files. |
| **G30** Workflow | A file that tells GitHub Actions what jobs to run and when. |
| **G31** Yanked | Withdrawn from crates.io<sup>G8</sup> by its authors, so new projects no longer pick that version. |

</small>
