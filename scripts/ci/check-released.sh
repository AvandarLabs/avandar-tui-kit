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

# Whether GitHub has what the path names. Only "not found" is a no: any other
# error says nothing about the release.
is_on_github() {
  local error
  if error="$(gh api "$1" 2>&1 >/dev/null)"; then return 0; fi
  case "$error" in *"(HTTP 404)"*) return 1 ;; esac
  printf '%s\n' "$error" >&2
  fail "cannot ask GitHub for ${1}" "Run the failed job again."
}

if ! version="$(cargo metadata --no-deps --format-version 1 \
  | jq -ern 'input | .packages[] | select(.name == "avandar-tui-kit") | .version')"; then
  fail "cannot read the version of avandar-tui-kit from cargo metadata" \
    "Look it up in Cargo.toml at ${CI_COMMIT}, and see on GitHub whether v<version> has a tag and a release."
fi
tag="v${version}"

missing_parts=""
if ! is_on_github "repos/${GITHUB_REPOSITORY}/git/ref/tags/${tag}"; then missing_parts="no tag"; fi
if ! is_on_github "repos/${GITHUB_REPOSITORY}/releases/tags/${tag}"; then
  missing_parts="${missing_parts:+${missing_parts} and }no release"
fi

if [ -n "$missing_parts" ]; then
  fail "GitHub shows ${missing_parts} for ${tag}" \
    "If avandar-tui-kit ${version} is on crates.io, make what is missing by hand, on the commit that was published:" \
    "  gh release create ${tag} --target ${CI_COMMIT} --repo ${GITHUB_REPOSITORY} --title ${tag} --notes 'See CHANGELOG.md.'" \
    "If it is not, the release is not complete: run the failed job again."
fi
printf '%s has its tag and its GitHub release\n' "$tag"
