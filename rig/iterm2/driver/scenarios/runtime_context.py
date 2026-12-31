"""State shared by the scenarios of one booted VM, and the failure screenshot
every scenario takes when it fails."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
import shutil
import tempfile
from typing import Protocol

from driver.cli_args import DriverError
from driver.tart_vm import TartVmSession
from driver.vnc_input import VncController


class ScreenshotCapable(Protocol):
    """Protocol for VNC controllers capable of capturing a PNG failure screenshot."""

    def capture_screenshot(self, output_path: Path) -> Path:
        """Captures a screenshot to `output_path` and returns the written path."""
        ...


@dataclass
class ScenarioRuntimeContext:
    """Shared runtime state across scenarios within a booted VM session."""

    vm: TartVmSession
    vnc: VncController
    program: str
    guest_program_path: str
    tmux_mode: str | None
    guest_tmux_stocks: dict[str, str]
    timeout_ms: int
    extra_args: list[str] = field(default_factory=list)
    artifact_dir: Path | None = None
    is_initial_natural_scrolling: bool = True
    is_natural_scrolling: bool = False
    restore_guest_defaults: Callable[[], None] = lambda: None
    _session_counter: int = 0

    @property
    def timeout_seconds(self) -> float:
        """Returns the per-phase condition timeout converted to seconds."""
        return max(self.timeout_ms / 1000.0, 0.2)

    def next_session_id(self, prefix: str) -> str:
        """Allocates a monotonic session identifier prefixed with `prefix`."""
        self._session_counter += 1
        return f"{prefix}_{self._session_counter:02d}"

    def get_guest_tmux_config_path_from_mode(self, mode: str | None) -> str | None:
        """Resolves the staged guest tmux configuration path for `mode`, or None when direct."""
        if mode is None:
            return None
        profile = mode[3:] if mode.startswith("cc-") else mode
        return self.guest_tmux_stocks[profile]


def capture_failure_screenshot_safe(
    vnc: ScreenshotCapable | None, artifact_dir: Path | None
) -> Path | None:
    """Captures `failure-screenshot.png` via `vnc` without masking the primary exception."""
    if vnc is None or not hasattr(vnc, "capture_screenshot"):
        return None
    created_temp_dir = (
        Path(tempfile.mkdtemp(prefix="tuikit-iterm2-failure-")) if artifact_dir is None else None
    )
    target_dir = created_temp_dir if created_temp_dir is not None else artifact_dir
    assert target_dir is not None
    screenshot_path = target_dir / "failure-screenshot.png"
    try:
        vnc.capture_screenshot(screenshot_path)
        return screenshot_path
    except Exception:  # noqa: BLE001
        if created_temp_dir is not None:
            shutil.rmtree(created_temp_dir, ignore_errors=True)
        return None


def run_with_failure_screenshot(
    context: object, action: Callable[[], dict[str, object]]
) -> dict[str, object]:
    """Runs `action` and captures `failure-screenshot.png` onto `DriverError` hints on failure."""
    try:
        return action()
    except Exception as captured_error:
        screenshot_path = capture_failure_screenshot_safe(
            getattr(context, "vnc", None), getattr(context, "artifact_dir", None)
        )
        if screenshot_path is not None and isinstance(captured_error, DriverError):
            captured_error.recovery_hint = (
                f"{captured_error.recovery_hint} (Screenshot saved to {screenshot_path})"
            )
        raise
