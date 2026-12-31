#!/usr/bin/env bash
#
# Fails unless the version in this checkout has its tag and its GitHub release.
# release-plz makes both right after it published the umbrella crate, and it
# also succeeds without them: when that crate is in the registry already, or
# when it finds nothing to release. Reads only.
#
# Needs cargo, gh and jq, a checkout of the commit, and GH_TOKEN,
# GITHUB_REPOSITORY and CI_COMMIT in the environment.

set -euo pipefail

# Prints what is wrong, then a line for each thing a person does next.
fail() {
  printf 'check-released.sh: %s\n' "$1" >&2
  shift
  printf '  %s\n' "$@" >&2
  exit 1
}

if ! version="$(cargo metadata --no-deps --format-version 1 \
  | jq -ern 'input | .packages[] | select(.name == "avandar-tui-kit") | .version')"; then
  fail "cannot read the version of avandar-tui-kit from cargo metadata" \
    "Look it up in Cargo.toml at ${CI_COMMIT}, and see on GitHub whether v<version> has a tag and a release."
fi
tag="v${version}"

missing=""
gh api "repos/${GITHUB_REPOSITORY}/git/ref/tags/${tag}" >/dev/null || missing="no tag"
gh api "repos/${GITHUB_REPOSITORY}/releases/tags/${tag}" >/dev/null \
  || missing="${missing:+${missing} and }no release"

if [ -n "$missing" ]; then
  fail "GitHub shows ${missing} for ${tag}" \
    "If avandar-tui-kit ${version} is on crates.io, make what is missing by hand, on the commit that was published:" \
    "  gh release create ${tag} --target ${CI_COMMIT} --repo ${GITHUB_REPOSITORY} --title ${tag} --notes 'See CHANGELOG.md.'" \
    "If it is not, the release is not complete: run the failed job again."
fi
printf '%s has its tag and its GitHub release\n' "$tag"
