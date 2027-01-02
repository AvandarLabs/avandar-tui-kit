"""Under tmux the lab starts only once a background query is answered in full.

tmux drops a pane's query while the outer terminal has not reported its color,
and never answers it later, so a lab that asks as it starts could get nothing.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import pty
import select
import signal
import sys
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from driver.guest_scripts import PTY_RUNNER_SCRIPT  # noqa: E402
from driver.iterm_window import SessionLaunchSpec, launch_iterm_session  # noqa: E402

COLOR_QUERY = b"\x1b]11;?\x07\x1b[c"
COLOR_REPLY = b"\x1b]11;rgb:ffff/ffff/ffff\x07"
DEVICE_REPLY = b"\x1b[?62;4c"
# Bound that only a broken runner reaches.
FAILURE_TIMEOUT_SECONDS = 20.0

# Asks once as term_lab does at startup, and prints what came before the device reply.
LAB = """
import os, sys, termios, tty
# The gate must have given the terminal back as it was.
mode = b"cooked" if termios.tcgetattr(0)[3] & termios.ICANON else b"raw"
tty.setraw(0)
os.write(1, mode + b";LAB-STARTED" + bytes.fromhex(sys.argv[1]))
reply = b""
while not reply.endswith(b"c"):
    reply += os.read(0, 1)
os.write(1, b"first=answered;" if b"rgb:" in reply else b"first=none;")
"""


class GatedRunner:
    """The guest runner on a real PTY, with the test as the terminal behind tmux."""

    def __init__(self, base_dir: Path, gate_seconds: float) -> None:
        self.exit_path = base_dir / "exit.json"
        runner_path, spec_path = base_dir / "runner.py", base_dir / "spec.json"
        runner_path.write_text(PTY_RUNNER_SCRIPT, encoding="utf-8")
        spec_path.write_text(json.dumps({
            "program_path": sys.executable,
            "program_args": ["-B", "-c", LAB, COLOR_QUERY.hex()],
            "meta_path": str(base_dir / "meta.json"),
            "exit_path": str(self.exit_path),
            "query_decrqm": False,
            "background_gate_seconds": gate_seconds,
        }), encoding="utf-8")
        self.output = b""
        self.process_id, self.terminal_fd = pty.fork()
        if self.process_id == 0:
            os.execv(sys.executable, [sys.executable, "-B", str(runner_path), str(spec_path)])

    def read_until(self, marker: bytes, count: int = 1) -> None:
        deadline = time.monotonic() + FAILURE_TIMEOUT_SECONDS
        while self.output.count(marker) < count:
            if time.monotonic() >= deadline:
                raise AssertionError(f"never saw {marker!r} {count} times in {self.output!r}")
            if select.select([self.terminal_fd], [], [], 0.05)[0]:
                self.output += os.read(self.terminal_fd, 1024)

    def read_to_exit(self) -> dict[str, object]:
        deadline = time.monotonic() + FAILURE_TIMEOUT_SECONDS
        while True:
            if not select.select([self.terminal_fd], [], [], max(0.0, deadline - time.monotonic()))[0]:
                # Only this test's own runner, and closing its terminal ends what it started.
                os.kill(self.process_id, signal.SIGKILL)
                os.waitpid(self.process_id, 0)
                os.close(self.terminal_fd)
                raise AssertionError(f"the runner did not exit, after {self.output!r}")
            try:
                chunk = os.read(self.terminal_fd, 4096)
            except OSError:
                chunk = b""
            if not chunk:
                break
            self.output += chunk
        os.waitpid(self.process_id, 0)
        os.close(self.terminal_fd)
        return json.loads(self.exit_path.read_text(encoding="utf-8"))


class BackgroundGateTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_directory.cleanup)
        self.base_dir = Path(temporary_directory.name)

    def test_the_lab_starts_only_after_a_delayed_answer_and_its_first_question_is_answered(self) -> None:
        runner = GatedRunner(self.base_dir, FAILURE_TIMEOUT_SECONDS)
        # The outer color is not known yet: tmux answers the device query alone.
        runner.read_until(COLOR_QUERY, 1)
        os.write(runner.terminal_fd, DEVICE_REPLY)
        # A value with two channels is not an answer.
        runner.read_until(COLOR_QUERY, 2)
        os.write(runner.terminal_fd, b"\x1b]11;rgb:ffff/ffff\x07" + DEVICE_REPLY)
        runner.read_until(COLOR_QUERY, 3)
        self.assertNotIn(b"LAB-STARTED", runner.output)
        # A whole answer that arrives in two reads.
        os.write(runner.terminal_fd, COLOR_REPLY[:9])
        os.write(runner.terminal_fd, COLOR_REPLY[9:].replace(b"\x07", b"\x1b\\") + DEVICE_REPLY)
        runner.read_until(b"LAB-STARTED" + COLOR_QUERY)
        os.write(runner.terminal_fd, COLOR_REPLY + DEVICE_REPLY)
        exit_record = runner.read_to_exit()
        self.assertEqual(exit_record["exitCode"], 0)
        self.assertIn(b"cooked;LAB-STARTED", runner.output)
        self.assertIn(b"first=answered;", runner.output)

    def test_without_a_whole_answer_in_time_the_lab_never_starts(self) -> None:
        for reply in (b"", DEVICE_REPLY, b"\x1b]11;rgb:ffff/ffff/ffff"):
            with self.subTest(reply=reply):
                runner = GatedRunner(self.base_dir, 0.3)
                runner.read_until(COLOR_QUERY)
                os.write(runner.terminal_fd, reply)
                exit_record = runner.read_to_exit()
                self.assertEqual(exit_record["exitCode"], 1)
                self.assertIn("no complete background", str(exit_record["error"]))
                self.assertNotIn(b"LAB-STARTED", runner.output)


class GateLaunchTests(unittest.TestCase):
    def test_the_runner_is_told_to_wait_only_when_asked(self) -> None:
        for is_awaited in (False, True):
            with tempfile.TemporaryDirectory() as directory:
                guest = mock.Mock(shared_dir=Path(directory))
                spec = SessionLaunchSpec("s", "/tmp/lab", [], should_await_background=is_awaited)
                launch_iterm_session(guest, spec)
                runner_spec = json.loads((Path(directory) / "s.spec.json").read_text(encoding="utf-8"))
                self.assertEqual(bool(runner_spec["background_gate_seconds"]), is_awaited)


if __name__ == "__main__":
    unittest.main()
