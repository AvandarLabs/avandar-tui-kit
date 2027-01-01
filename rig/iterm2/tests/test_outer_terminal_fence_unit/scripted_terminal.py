"""The scripted terminal and the evidence builders that the fence tests share."""

from __future__ import annotations

import json
import os
from pathlib import Path
import pty
import re
import select
import sys
import time

# `rig/iterm2` added to `sys.path` for `driver` imports.
DRIVER_PARENT = Path(__file__).resolve().parents[2]
if str(DRIVER_PARENT) not in sys.path:
    sys.path.insert(0, str(DRIVER_PARENT))

from driver.guest_scripts import PTY_RUNNER_SCRIPT  # noqa: E402

# Palette query the runner sends through tmux to the outer terminal.
PALETTE_QUERY = re.compile(rb"\x1b\]4;(\d+);\?\x1b\\")

# Text the fake pane program prints, so the terminal sees when it ran.
PROGRAM_OUTPUT = b"PROGRAM-OUTPUT"

# The fence's own read of the terminal, which tests shrink or break.
FENCE_READ = "received = os.read(tty_fd, 1024)"

# Makes the next query follow bytes the runner has read and rejected, not a timer, so the order
# of replies and queries does not depend on how fast the test process is.
RETRY_AFTER_READ = ("reply_buffer += received\n", "reply_buffer += received\n            retry_at = 0\n")

# Bound that only a broken runner reaches.
FAILURE_TIMEOUT_SECONDS = 20.0


class ScriptedTerminal:
    """Runs the guest PTY runner on a real PTY and answers it only when the test says so."""

    def __init__(
        self, base_dir: Path, fence_seconds: float | None, retry_seconds: float = 60.0,
        runner_edit: tuple[str, str] | None = None,
    ) -> None:
        self.exit_path = base_dir / "exit.json"
        runner_path, spec_path = base_dir / "runner.py", base_dir / "spec.json"
        runner_source = PTY_RUNNER_SCRIPT
        if runner_edit is not None:
            assert runner_source.count(runner_edit[0]) == 1, runner_edit[0]
            runner_source = runner_source.replace(*runner_edit)
        runner_path.write_text(runner_source, encoding="utf-8")
        runner_spec = {
            "program_path": "/bin/sh",
            "program_args": ["-c", f"printf {PROGRAM_OUTPUT.decode()}"],
            "meta_path": str(base_dir / "meta.json"),
            "exit_path": str(self.exit_path),
            "query_decrqm": False,
            "outer_fence_seconds": fence_seconds,
            "outer_fence_retry_seconds": retry_seconds,
        }
        spec_path.write_text(json.dumps(runner_spec), encoding="utf-8")
        self.process_id, self.terminal_fd = pty.fork()
        if self.process_id == 0:
            os.execv(sys.executable, [sys.executable, "-B", str(runner_path), str(spec_path)])

    def read_through_palette_query(self) -> tuple[bytes, int]:
        """Returns the output before the next palette query, and the queried index."""
        output = b""
        deadline = time.monotonic() + FAILURE_TIMEOUT_SECONDS
        while time.monotonic() < deadline:
            if select.select([self.terminal_fd], [], [], 0.05)[0]:
                output += os.read(self.terminal_fd, 1)
                query = PALETTE_QUERY.search(output)
                if query is not None:
                    return output[: query.start()], int(query.group(1))
        raise AssertionError(f"no palette query arrived, only {output!r}")

    def answer(self, palette_index: int) -> None:
        """Replies to a palette query the way tmux relays the outer terminal's reply."""
        os.write(self.terminal_fd, b"\x1b]4;%d;rgb:1212/3434/5656\x1b\\" % palette_index)

    def read_to_exit(self) -> tuple[bytes, dict[str, object]]:
        """Drains the remaining output, then returns it with the runner's exit record."""
        output = b""
        while True:
            try:
                chunk = os.read(self.terminal_fd, 4096)
            except OSError:
                chunk = b""
            if not chunk:
                break
            output += chunk
        os.waitpid(self.process_id, 0)
        os.close(self.terminal_fd)
        return output, json.loads(self.exit_path.read_text(encoding="utf-8"))


def build_reply(palette_index: int) -> str:
    """The palette reply an outer terminal sends for `palette_index`."""
    return f"\x1b]4;{palette_index};rgb:1212/3434/5656\x1b\\"


def create_round_trip(phase: str, palette_index: int) -> dict[str, object]:
    """One answered round trip as the guest records it, for evidence tests."""
    return {
        "phase": phase,
        "replyIndex": palette_index,
        "askedIndices": [palette_index],
        "askedAt": 100.0 + palette_index,
        "repliedAt": 100.5 + palette_index,
        "askedMonotonic": 5.0 + palette_index,
        "repliedMonotonic": 5.5 + palette_index,
        "reply": build_reply(palette_index),
    }


def create_good_fences() -> list[dict[str, object]]:
    """The round trips of a proven probe, which tests damage one way at a time."""
    return [create_round_trip("before", 16), create_round_trip("before", 17), create_round_trip("after", 18)]


def list_events(exit_record: dict, kind: str) -> list[dict]:
    """The fence trace events of `kind`, such as the queries a runner sent."""
    return [event for event in exit_record["fenceTrace"]["events"] if event["event"] == kind]
