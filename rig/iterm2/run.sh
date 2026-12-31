#!/usr/bin/env bash
#
# Layer 6 runner: boots the headless tuikit-macos Tart VM over loopback VNC,
# drives iTerm2 (alone, in tmux, or in tmux -CC), and emits a single JSON report
# on stdout while keeping all progress and diagnostics on stderr. Its scenarios
# are in driver/labs/, one module per program.

set -euo pipefail

fail_missing_python() {
  local color_error="" color_warn="" color_reset=""
  if [ -z "${NO_COLOR:-}" ] && [ "${TERM:-}" != "dumb" ] && [ -t 2 ]; then
    color_error=$'\033[31m'; color_warn=$'\033[33m'; color_reset=$'\033[0m'
  fi
  printf '%s❌ run.sh: Could not find '\''python3'\'' in PATH.%s\n' "$color_error" "$color_reset" >&2
  printf '  %s⚠️ Install Python 3 and ensure '\''python3'\'' is available in PATH, then retry.%s\n' "$color_warn" "$color_reset" >&2
  exit 1
}

command -v python3 >/dev/null 2>&1 || fail_missing_python

script_source="${BASH_SOURCE[0]}"
script_dir_part="${script_source%/*}"
if [ "$script_dir_part" = "$script_source" ]; then
  script_dir_part="."
fi
script_directory="$(cd "$script_dir_part" && pwd)"

PYTHONDONTWRITEBYTECODE=1 PYTHONPATH="$script_directory${PYTHONPATH:+:$PYTHONPATH}" exec python3 -B -m driver.main "$@"
