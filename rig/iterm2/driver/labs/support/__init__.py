"""Helpers the lab modules share: measured answers and the rows of a pane."""

from __future__ import annotations

import json
import shlex

from driver import REPOSITORY_ROOT
from driver.iterm_window import GuestItermSession
from driver.tart_vm import TartVmSession

# tmux inside the Tart guest, used to read a pane's rows.
GUEST_TMUX_BINARY = "/opt/homebrew/bin/tmux"


def read_measured(tmux_mode: str | None) -> dict[str, object]:
    """Reads the answers iTerm2 was measured to give in `tmux_mode`, from `rig/expected`."""
    # Both control modes were measured to answer the same.
    profile = "cc" if tmux_mode in ("cc-stock", "cc-full") else tmux_mode
    file_name = "iterm2.json" if profile is None else f"iterm2-tmux-{profile}.json"
    return json.loads((REPOSITORY_ROOT / "rig" / "expected" / file_name).read_text(encoding="utf-8"))


def read_tmux_buffer(vm: TartVmSession, session: GuestItermSession) -> str | None:
    """Returns the text of tmux's newest buffer, or None without one."""
    assert session.guest_tmux_socket is not None
    socket_path = shlex.quote(session.guest_tmux_socket)
    shown = vm.exec_guest(f"{GUEST_TMUX_BINARY} -S {socket_path} show-buffer 2>/dev/null || true")
    return shown.stdout or None


def read_tmux_rows(vm: TartVmSession, session: GuestItermSession) -> list[str] | None:
    """Returns the text of each visible row, or None without tmux, where no rows can be read."""
    if session.guest_tmux_socket is None:
        return None
    socket_path = shlex.quote(session.guest_tmux_socket)
    captured = vm.exec_guest(f"{GUEST_TMUX_BINARY} -S {socket_path} capture-pane -p")
    return captured.stdout.removesuffix("\n").split("\n")
