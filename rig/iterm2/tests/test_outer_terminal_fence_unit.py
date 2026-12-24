"""Unit tests for the fence that keeps tmux from dropping what a pane forwards to iTerm2."""

from __future__ import annotations

import json
import os
from pathlib import Path
import pty
import re
import select
import sys
import tempfile
import time
import unittest
from unittest import mock

# Parent directory (`rig/iterm2`) added to `sys.path` for `driver` imports.
DRIVER_PARENT = Path(__file__).resolve().parents[1]
if str(DRIVER_PARENT) not in sys.path:
    sys.path.insert(0, str(DRIVER_PARENT))

from driver import scenarios  # noqa: E402
from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.guest_scripts import PTY_RUNNER_SCRIPT  # noqa: E402
from driver.iterm_window import GuestItermSession, SessionLaunchSpec, launch_iterm_session  # noqa: E402
from driver.interactive_steps import wait_for_session_exit_and_teardown  # noqa: E402
from driver.wait_helpers import wait_for_probe_ready  # noqa: E402

# Palette query the runner sends through tmux to the outer terminal.
PALETTE_QUERY = re.compile(rb"\x1b\]4;(\d+);\?\x1b\\")

# Text the fake pane program prints, so the terminal sees when it ran.
PROGRAM_OUTPUT = b"PROGRAM-OUTPUT"

# Bound that only a broken runner reaches.
FAILURE_TIMEOUT_SECONDS = 20.0


class ScriptedTerminal:
    """Runs the guest PTY runner on a real PTY and answers it only when the test says so."""

    def __init__(self, base_dir: Path, fence_seconds: float | None, retry_seconds: float = 60.0) -> None:
        self.exit_path = base_dir / "exit.json"
        runner_path, spec_path = base_dir / "runner.py", base_dir / "spec.json"
        runner_path.write_text(PTY_RUNNER_SCRIPT, encoding="utf-8")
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


class OuterTerminalFenceTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary_dir = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_dir.cleanup)
        self.base_dir = Path(temporary_dir.name)

    def test_program_runs_between_two_round_trips_and_a_final_one(self) -> None:
        terminal = ScriptedTerminal(self.base_dir, FAILURE_TIMEOUT_SECONDS)
        for _round_trip in range(2):
            output, palette_index = terminal.read_through_palette_query()
            self.assertNotIn(PROGRAM_OUTPUT, output)
            terminal.answer(palette_index)
        output, palette_index = terminal.read_through_palette_query()
        self.assertIn(PROGRAM_OUTPUT, output)
        self.assertFalse(terminal.exit_path.exists())
        terminal.answer(palette_index)
        _output, exit_record = terminal.read_to_exit()
        self.assertEqual(exit_record["exitCode"], 0)
        self.assertIsNone(exit_record["error"])

    def test_a_query_lost_before_the_client_attached_is_asked_again(self) -> None:
        terminal = ScriptedTerminal(self.base_dir, FAILURE_TIMEOUT_SECONDS, retry_seconds=0.1)
        _output, lost_index = terminal.read_through_palette_query()
        output = b""
        while PROGRAM_OUTPUT not in output:
            output, palette_index = terminal.read_through_palette_query()
            self.assertGreater(palette_index, lost_index)
            terminal.answer(palette_index)
        _output, exit_record = terminal.read_to_exit()
        self.assertEqual(exit_record["exitCode"], 0)

    def test_silent_terminal_fails_with_a_reason_and_never_runs_the_program(self) -> None:
        output, exit_record = ScriptedTerminal(self.base_dir, 0.2).read_to_exit()
        self.assertNotIn(PROGRAM_OUTPUT, output)
        self.assertEqual(exit_record["exitCode"], 1)
        self.assertIn("outer terminal", str(exit_record["error"]))

    def test_unfenced_runner_sends_no_query(self) -> None:
        output, exit_record = ScriptedTerminal(self.base_dir, None).read_to_exit()
        self.assertEqual(output, PROGRAM_OUTPUT)
        self.assertEqual(exit_record["exitCode"], 0)

    def test_driver_reports_a_fence_failure_by_its_reason(self) -> None:
        log_path, exit_path = self.base_dir / "s.jsonl", self.base_dir / "s.exit.json"
        exit_path.write_text(json.dumps({"exitCode": 1, "error": "fence reason"}), encoding="utf-8")
        session = GuestItermSession("s", log_path, log_path, exit_path, "full", None)
        with self.assertRaisesRegex(DriverRuntimeError, "fence reason"):
            wait_for_probe_ready(log_path, 0.5, exit_path)
        with self.assertRaisesRegex(DriverRuntimeError, "fence reason"):
            wait_for_session_exit_and_teardown(session, 0.5)


class FencedLaunchTests(unittest.TestCase):
    def test_launch_spec_turns_the_fence_on_only_when_asked(self) -> None:
        with tempfile.TemporaryDirectory() as temp_dir:
            guest = mock.Mock(shared_dir=Path(temp_dir))
            for should_fence in (False, True):
                launch_iterm_session(
                    guest,
                    SessionLaunchSpec("s", "/tmp/probe", [], should_fence_outer_terminal=should_fence),
                )
                runner_spec = json.loads((Path(temp_dir) / "s.spec.json").read_text(encoding="utf-8"))
                self.assertEqual(runner_spec["outer_fence_seconds"] is not None, should_fence)

    def test_osc52_probes_are_fenced_only_when_tmux_draws_to_iterm2(self) -> None:
        context = mock.Mock(extra_args=[], artifact_dir=None, timeout_seconds=1.0)
        outcome = {"exitCode": 0, "tmuxBuffer": None}
        for tmux_mode, is_fenced in (
            (None, False), ("stock", True), ("full", True), ("cc-stock", False), ("cc-full", False),
        ):
            with (
                self.subTest(tmux_mode=tmux_mode),
                mock.patch.object(scenarios, "launch_iterm_session") as launch,
                mock.patch.object(scenarios, "wait_for_probe_ready"),
                mock.patch.object(scenarios, "wait_for_session_exit_and_teardown", return_value=outcome),
                mock.patch.object(scenarios, "_archive_session_log_if_requested"),
            ):
                scenarios._run_single_osc52_probe(context, "plain", "token", tmux_mode, True)
                self.assertIs(launch.call_args.args[1].should_fence_outer_terminal, is_fenced)


if __name__ == "__main__":
    unittest.main()
