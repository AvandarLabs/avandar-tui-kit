"""Finding the host tools the driver runs: Tart, vncdo and cargo."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
import os
from pathlib import Path
import shutil

from driver.cli_args import DriverRuntimeError

# Recovery installation hints for required host tools on macOS.
TOOL_INSTALL_HINTS: dict[str, str] = {
    "tart": "Install Tart via 'brew install cirruslabs/cli/tart' and ensure 'tart' is in PATH.",
    "vncdo": "Install vncdotool via 'uv tool install vncdotool' and ensure 'vncdo' is in PATH.",
    "cargo": "Install Rust via rustup and ensure '~/.cargo/bin' is in PATH.",
}



def _default_fallback_dirs(tool_name: str, env: Mapping[str, str]) -> list[str]:
    directories: list[str] = []
    home = env.get("HOME", "")
    if tool_name == "vncdo" and home:
        directories.append(str(Path(home) / ".local" / "bin"))
    if tool_name in ("tart", "vncdo"):
        directories.extend(["/opt/homebrew/bin", "/usr/local/bin"])
    return directories


def resolve_host_binary(
    tool_name: str,
    env: Mapping[str, str] | None = None,
    fallback_dirs: Sequence[str] | None = None,
) -> str:
    """Finds an executable host tool in override env, PATH, or non-strict standard locations."""
    active_env = os.environ if env is None else env
    override_key = f"RIG_ITERM2_{tool_name.upper()}_BIN"
    override_value = active_env.get(override_key, "").strip()
    if override_value:
        resolved = Path(override_value).expanduser().resolve()
        if resolved.is_file() and os.access(resolved, os.X_OK):
            return str(resolved)
        raise DriverRuntimeError(
            f"{override_key} does not point to an executable binary: '{override_value}'.",
            f"Unset {override_key} or point it to a valid '{tool_name}' executable.",
        )
    found_in_path = shutil.which(tool_name, path=active_env.get("PATH", ""))
    if found_in_path:
        return found_in_path
    if not active_env.get("RIG_ITERM2_STRICT_PATH"):
        candidates = (
            list(fallback_dirs)
            if fallback_dirs is not None
            else _default_fallback_dirs(tool_name, active_env)
        )
        for directory in candidates:
            candidate = Path(directory) / tool_name
            if candidate.is_file() and os.access(candidate, os.X_OK):
                return str(candidate)
    hint = TOOL_INSTALL_HINTS.get(tool_name, f"Ensure '{tool_name}' is installed and available in PATH.")
    raise DriverRuntimeError(f"Could not find required host tool '{tool_name}' in PATH.", hint)
