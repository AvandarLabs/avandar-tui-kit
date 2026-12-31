#!/usr/bin/env bash
#
# Collects the facts about one commit on main for release_decision.mjs and
# hands its answer to GitHub Actions. Reads only: nothing is published here.
#
# Needs cargo, gh, git, jq and node, a full checkout of the commit with its
# tags, and GH_TOKEN, GITHUB_REPOSITORY, RELEASES_ENABLED, CI_EVENT, CI_BRANCH,
# CI_CONCLUSION and CI_COMMIT in the environment.

set -euo pipefail

script_directory="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Each fact gets its own assignment, because a command that fails inside an
# argument does not stop the script.
commit_tree="$(git rev-parse --verify "${CI_COMMIT}^{tree}")"
parent_count="$(git rev-list --parents -n 1 "$CI_COMMIT" | wc -w | awk '{print $1 - 1}')"

pulls="$(gh api "repos/${GITHUB_REPOSITORY}/commits/${CI_COMMIT}/pulls")"

# The last commit of the merged pull request, if there is one.
branch_commit="$(printf '%s' "$pulls" \
  | jq -r --arg commit "$CI_COMMIT" 'map(select(.merge_commit_sha == $commit)) | .[0].head.sha // ""')"
branch_tree="none"
if [ -n "$branch_commit" ]; then
  branch_tree="$(gh api "repos/${GITHUB_REPOSITORY}/git/commits/${branch_commit}" --jq .tree.sha)"
fi

# Without a version there is no tag to look for: -e makes that an error. With -n
# and input an empty answer is one too, which -e alone lets pass in jq 1.6.
version="$(cargo metadata --no-deps --format-version 1 \
  | jq -ern 'input | .packages[] | select(.name == "avandar-tui-kit") | .version')"
is_tagged="false"
if git rev-parse --quiet --verify "refs/tags/v${version}" >/dev/null; then is_tagged="true"; fi

decision="$(printf '%s' "$pulls" | node "$script_directory/release_decision.mjs" \
  --enabled "$RELEASES_ENABLED" \
  --ci-event "$CI_EVENT" \
  --ci-branch "$CI_BRANCH" \
  --ci-conclusion "$CI_CONCLUSION" \
  --commit "$CI_COMMIT" \
  --repository "$GITHUB_REPOSITORY" \
  --parents "$parent_count" \
  --commit-tree "$commit_tree" \
  --branch-tree "$branch_tree" \
  --is-tagged "$is_tagged" \
  --pulls -)"
should_publish="$(printf '%s' "$decision" \
  | jq -rn 'input | .shouldPublish | if type == "boolean" then . else error("no decision") end')"

# Jobs ask this besides the variable, because GitHub would take TRUE for true.
is_enabled="false"
if [ "$RELEASES_ENABLED" = "true" ]; then is_enabled="true"; fi

printf '%s\n' "$decision"
{
  printf 'should_publish=%s\n' "$should_publish"
  printf 'is_enabled=%s\n' "$is_enabled"
} >> "$GITHUB_OUTPUT"
