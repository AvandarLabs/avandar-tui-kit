#!/usr/bin/env bash
#
# Layer 5 runner: builds a workspace example binary and runs one scenario of its
# lab file (rig/orca/labs/<program>.mjs) inside an unfocused live Orca terminal,
# alone or inside a private tmux server. JSON lines go to stdout, progress and
# diagnostics to stderr. This script parses the command line, finds the tools
# and builds; run_lab.mjs reads the lab file and talks to Orca.

set -euo pipefail

script_path="${BASH_SOURCE[0]}"
[[ "$script_path" == */* ]] || script_path="./$script_path"
script_directory="$(cd "${script_path%/*}" && pwd)"
repository_root="$(cd "$script_directory/../.." && pwd)"

COLOR_RESET=""; COLOR_BOLD=""; COLOR_HEADING=""; COLOR_ACCENT=""
COLOR_MUTED=""; COLOR_SUCCESS=""; COLOR_WARN=""; COLOR_ERROR=""

setup_theme() {
  local file_descriptor="$1"
  if [ -n "${NO_COLOR:-}" ] || [ "${TERM:-}" = "dumb" ] || [ ! -t "$file_descriptor" ]; then
    COLOR_RESET=""; COLOR_BOLD=""; COLOR_HEADING=""; COLOR_ACCENT=""
    COLOR_MUTED=""; COLOR_SUCCESS=""; COLOR_WARN=""; COLOR_ERROR=""
  else
    COLOR_RESET=$'\033[0m'; COLOR_BOLD=$'\033[1m'; COLOR_HEADING=$'\033[1;36m'
    COLOR_ACCENT=$'\033[36m'; COLOR_MUTED=$'\033[2m'; COLOR_SUCCESS=$'\033[32m'
    COLOR_WARN=$'\033[33m'; COLOR_ERROR=$'\033[31m'
  fi
}

# No process substitution in this script: macOS bash 3.2 does not restart a
# write that a child's exit interrupts, and 'set -e' turns that into status 1.

# Sets lab_names to the name of every lab file.
read_lab_names() {
  local lab_path lab_name
  lab_names=()
  for lab_path in "$script_directory"/labs/*.mjs; do
    lab_name="${lab_path##*/}"; lab_names+=("${lab_name%.mjs}")
  done
}

# Prints every lab with its scenarios, or only the names when they cannot be read.
print_labs() {
  local lab_name lab_names
  if command -v node >/dev/null 2>&1 && node "$script_directory/run_lab.mjs" list; then return; fi
  read_lab_names
  for lab_name in "${lab_names[@]}"; do
    printf '  %s\n' "$lab_name"
  done
}

print_examples() {
  local lab_name lab_names
  read_lab_names
  for lab_name in "${lab_names[@]}"; do
    printf '  just orca %s\n' "$lab_name"
    printf '  just orca --tmux full %s --interactive\n' "$lab_name"
    printf '  ./rig/orca/run.sh %s --timeout-ms 30000\n' "$lab_name"
  done
}

print_usage_block() {
  printf '%s\n' \
    "${COLOR_HEADING}Usage:${COLOR_RESET}" \
    "  ${COLOR_BOLD}just orca${COLOR_RESET} [--tmux <stock|full>] <program> [scenario | --interactive] [--timeout-ms <ms>] [program_args...]" \
    "  ${COLOR_BOLD}./rig/orca/run.sh${COLOR_RESET} [--tmux <stock|full>] <program> [scenario | --interactive] [--timeout-ms <ms>] [program_args...]" \
    "" \
    "${COLOR_HEADING}Purpose:${COLOR_RESET}" \
    "  Build a workspace example binary and run one scenario of its lab file inside" \
    "  an unfocused live Orca terminal (Layer 5)." \
    "" \
    "${COLOR_HEADING}Arguments:${COLOR_RESET}" \
    "  ${COLOR_ACCENT}<program>${COLOR_RESET}              Cargo example binary name: a lab listed below, or any with --interactive" \
    "  ${COLOR_ACCENT}[scenario]${COLOR_RESET}             Scenario of the lab, directly after <program> (default: the lab's own)" \
    "" \
    "${COLOR_HEADING}Options:${COLOR_RESET}" \
    "  ${COLOR_ACCENT}-h, --help${COLOR_RESET}             Show this help text on stdout and exit 0" \
    "  ${COLOR_ACCENT}--tmux <stock|full>${COLOR_RESET}    Run <program> inside a private tmux server using rig/tmux/<mode>.conf" \
    "  ${COLOR_ACCENT}--batch${COLOR_RESET}                Same as the scenario 'batch'" \
    "  ${COLOR_ACCENT}--interactive${COLOR_RESET}          Run any <program> to its own end, with input left to an external controller" \
    "  ${COLOR_ACCENT}--timeout-ms <ms>${COLOR_RESET}      Longest wait in milliseconds for one condition (default: 20000)" \
    "  ${COLOR_ACCENT}--${COLOR_RESET}                     Forward all remaining arguments verbatim to <program>" \
    "  ${COLOR_MUTED}(Note: --log <path> is managed automatically by run.sh and must not be passed manually.)${COLOR_RESET}" \
    "" \
    "${COLOR_HEADING}Streams:${COLOR_RESET}" \
    "  stdout                 JSON lines: the records of the scenario, or its result" \
    "  stderr                 Build/launch progress, warnings, errors, and final status summary" \
    "" \
    "${COLOR_HEADING}Labs:${COLOR_RESET}"
  print_labs
  printf '\n%s\n' "${COLOR_HEADING}Examples:${COLOR_RESET}"
  print_examples
}

for scanned_argument in "$@"; do
  case "$scanned_argument" in
    --) break ;;
    -h|--help) setup_theme 1; print_usage_block; exit 0 ;;
  esac
done

setup_theme 2

log_info() { printf '%s==>%s %s\n' "$COLOR_ACCENT" "$COLOR_RESET" "$1" >&2; }

fail_error() {
  printf '%s❌ run.sh: %s%s\n' "$COLOR_ERROR" "$1" "$COLOR_RESET" >&2
  printf '  %s⚠️ %s%s\n' "$COLOR_WARN" "$2" "$COLOR_RESET" >&2
  exit "${3:-1}"
}

fail_usage() { print_usage_block >&2; printf '\n' >&2; fail_error "$1" "$2" 2; }

program_name=""
tmux_mode=""
scenario_name=""
is_interactive=0
timeout_milliseconds="20000"
forwarded_arguments=()

set_timeout_milliseconds() {
  [[ "$1" =~ ^[1-9][0-9]*$ ]] || fail_usage \
    "Option '--timeout-ms' requires a positive integer value in milliseconds, got '$1'." \
    "Pass a positive integer, for example: just orca <program> --timeout-ms 20000"
  timeout_milliseconds="$1"
}

set_tmux_mode() {
  [ -z "$tmux_mode" ] || fail_usage "Duplicate '--tmux' option." \
    "Pass '--tmux' at most once with either 'stock' or 'full'."
  case "$1" in
    stock|full) tmux_mode="$1" ;;
    *) fail_usage "Option '--tmux' requires 'stock' or 'full', got '$1'." \
      "Pass '--tmux stock' or '--tmux full', for example: just orca --tmux full <program>" ;;
  esac
}

set_scenario_name() {
  [ -z "$scenario_name" ] || [ "$scenario_name" = "$1" ] || fail_usage \
    "Cannot combine the scenarios '$scenario_name' and '$1'." \
    "Name one scenario, for example: just orca <program> $1"
  scenario_name="$1"
}

set_program_name() {
  [[ "$1" =~ ^[A-Za-z0-9_-]+$ ]] || fail_usage "Invalid <program> name '$1'." \
    "Pass a valid Cargo example binary name: letters, digits, dashes and underscores."
  program_name="$1"
}

consume_passthrough_arguments() {
  [ -n "$program_name" ] || fail_usage "Missing <program> before '--'." \
    "Put the example name before '--', for example: just orca <program> -- --help"
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --log|--log=*) fail_usage \
        "Do not pass '--log' manually; run.sh manages the JSONL log path automatically." \
        "Omit '--log' and read the captured JSONL records from stdout instead." ;;
    esac
    forwarded_arguments+=("$1"); shift
  done
}

parse_cli_arguments() {
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --interactive) is_interactive=1; shift ;;
      --batch) set_scenario_name batch; shift ;;
      --timeout-ms)
        [ "$#" -ge 2 ] || fail_usage "Option '--timeout-ms' requires a positive integer value." \
          "Pass a positive integer, for example: just orca <program> --timeout-ms 20000"
        set_timeout_milliseconds "$2"; shift 2 ;;
      --timeout-ms=*) set_timeout_milliseconds "${1#--timeout-ms=}"; shift ;;
      --tmux)
        [ "$#" -ge 2 ] || fail_usage "Option '--tmux' requires 'stock' or 'full'." \
          "Pass '--tmux stock' or '--tmux full', for example: just orca --tmux full <program>"
        set_tmux_mode "$2"; shift 2 ;;
      --tmux=*) set_tmux_mode "${1#--tmux=}"; shift ;;
      --log|--log=*) fail_usage \
        "Do not pass '--log' manually; run.sh manages the JSONL log path automatically." \
        "Omit '--log' and read the captured JSONL records from stdout instead." ;;
      --) shift; consume_passthrough_arguments "$@"; break ;;
      -*)
        [ -n "$program_name" ] || fail_usage "Expected <program> or a runner option before '$1'." \
          "Put the example name first, for example: just orca <program>"
        forwarded_arguments+=("$1"); shift ;;
      *)
        if [ -n "$program_name" ]; then forwarded_arguments+=("$1"); shift; continue; fi
        set_program_name "$1"; shift
        # Only the word directly after <program> names a scenario.
        if [ "$#" -gt 0 ] && [[ "$1" != -* ]]; then set_scenario_name "$1"; shift; fi ;;
    esac
  done
}

parse_cli_arguments "$@"
[ -n "$program_name" ] || fail_usage "Missing required <program> argument." \
  "Pass a lab listed by './rig/orca/run.sh --help'."
if [ "$is_interactive" -eq 1 ]; then set_scenario_name passthrough; fi

command -v node >/dev/null 2>&1 || fail_error "Could not find 'node' in PATH." \
  "Install Node.js (>= 22) and ensure 'node' is in PATH, then retry."
node "$script_directory/run_lab.mjs" check "$program_name" "$scenario_name" "${tmux_mode:-none}" \
  || exit "$?"

resolve_orca_binary() {
  if [ -n "${ORCA_CLI_COMMAND:-}" ]; then command -v "$ORCA_CLI_COMMAND" 2>/dev/null; return $?; fi
  if [ -n "${ORCA_DEV_REPO_ROOT:-}" ] && command -v orca-dev >/dev/null 2>&1; then
    command -v orca-dev; return 0
  fi
  local system_name path_candidates saved_ifs="$IFS"
  system_name="$(uname -s)"
  path_candidates="$(type -ap orca 2>/dev/null || true)"
  IFS=$'\n'
  # Ignore /usr/bin/orca on Linux because that path belongs to the GNOME screen reader.
  for candidate_path in $path_candidates; do
    IFS="$saved_ifs"
    if [ -n "$candidate_path" ] \
      && ! { [ "$system_name" = "Linux" ] && [ "$candidate_path" = "/usr/bin/orca" ]; }; then
      printf '%s\n' "$candidate_path"; return 0
    fi
  done
  IFS="$saved_ifs"
  if [ "$system_name" = "Linux" ] && command -v orca-ide >/dev/null 2>&1; then
    command -v orca-ide; return 0
  fi
  if [ -n "${HOME:-}" ] && [ -x "${HOME}/.orca/cli/bin/orca" ]; then
    printf '%s\n' "${HOME}/.orca/cli/bin/orca"; return 0
  fi
  return 1
}

orca_binary=""
orca_binary="$(resolve_orca_binary)" || fail_error \
  "Could not find the 'orca' CLI in PATH or ~/.orca/cli/bin/orca." \
  "Ensure Orca is installed and add ~/.orca/cli/bin to PATH, then retry."

tmux_binary=""
if [ -n "$tmux_mode" ]; then
  tmux_binary="$(command -v tmux 2>/dev/null || true)"
  [ -n "$tmux_binary" ] || fail_error \
    "Could not find 'tmux' in PATH for '--tmux $tmux_mode'." \
    "Install tmux (>= 3.3) and ensure it is in PATH, then retry."
fi

command -v cargo >/dev/null 2>&1 || fail_error \
  "Could not find 'cargo' in PATH." \
  "Install the Rust toolchain via rustup and ensure ~/.cargo/bin is in PATH."

[ -f "$repository_root/Cargo.toml" ] || fail_error \
  "Workspace Cargo.toml not found at '$repository_root/Cargo.toml'." \
  "Run this script from an intact avandar-tui-kit checkout."

tmux_config_path=""
if [ -n "$tmux_mode" ]; then
  tmux_config_path="$repository_root/rig/tmux/${tmux_mode}.conf"
  [ -f "$tmux_config_path" ] || fail_error \
    "tmux configuration file not found at '$tmux_config_path'." \
    "Verify rig/tmux/${tmux_mode}.conf exists in '$repository_root'."
fi

log_info "Building workspace example '$program_name'..."
# One argument a line. A failure leaves the list empty or short of the program.
build_lines="$(node "$repository_root/rig/xterm/src/describe_lab.mjs" "$program_name" --cargo-args)" || true
saved_field_separator="$IFS"; IFS=$'\n'; set -f
build_arguments=($build_lines)
set +f; IFS="$saved_field_separator"
[ "${#build_arguments[@]}" -gt 0 ] || fail_error "Could not read how to build '$program_name'." \
  "Correct the lab file named above, then retry."
cargo "${build_arguments[@]}" >&2 \
  || fail_error "Failed to build example '$program_name'." \
    "Check that '$program_name' is an example of the workspace and fix any compile errors above."

raw_target_directory="${CARGO_TARGET_DIR:-$repository_root/target}"
[ -d "$raw_target_directory" ] || fail_error \
  "Cargo target directory was not found at '$raw_target_directory'." \
  "Verify CARGO_TARGET_DIR and check that 'cargo build' succeeded."
target_directory="$(cd "$raw_target_directory" && pwd)"
binary_path="$target_directory/debug/examples/$program_name"
[ -x "$binary_path" ] || fail_error \
  "Compiled example binary was not found at '$binary_path'." \
  "Verify that '$program_name' is declared as an example in the Cargo workspace."

log_info "Running '$program_name' in an unfocused Orca terminal (tmux: ${tmux_mode:-none})..."
# Node replaces this shell, so a signal for the runner reaches the process that
# holds the terminal. It prints the last line in place of this script.
export TUIKIT_ORCA_DONE_LINE="${COLOR_SUCCESS}✅ Completed '$program_name' in unfocused Orca terminal.${COLOR_RESET}"
exec node "$script_directory/run_lab.mjs" run "$program_name" "$scenario_name" "${tmux_mode:-none}" \
  "$timeout_milliseconds" "$orca_binary" "$tmux_binary" "$binary_path" \
  ${forwarded_arguments[@]+"${forwarded_arguments[@]}"}
