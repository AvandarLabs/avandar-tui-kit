"""Real-subprocess tests for the overlapping guest agent readiness probes."""

from __future__ import annotations

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

# Parent directory (`rig/iterm2`) added to `sys.path` for `driver` imports.
DRIVER_PARENT = Path(__file__).resolve().parents[1]
if str(DRIVER_PARENT) not in sys.path:
    sys.path.insert(0, str(DRIVER_PARENT))

from driver.agent_probe import AgentProbes  # noqa: E402
from driver.wait_helpers import poll_until  # noqa: E402

# Fake `tart exec`: attempts up to the stale limit hang, as attempts made before
# the guest agent listens do, and later ones answer after a delay.
FAKE_PROBE_SCRIPT = """
import itertools, pathlib, sys, threading

directory, stale_attempts, answer_delay = pathlib.Path(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3])
for attempt in itertools.count(1):
    try:
        (directory / f"attempt-{attempt}").mkdir()
        break
    except FileExistsError:
        continue
threading.Event().wait(None if attempt <= stale_attempts else answer_delay)
"""


def create_probes(directory: str, stale_attempts: int, answer_delay: float) -> AgentProbes:
    """Builds probes running the fake `tart exec` with a fast start interval."""
    command = [sys.executable, "-c", FAKE_PROBE_SCRIPT, directory, str(stale_attempts), str(answer_delay)]
    return AgentProbes(command, env=None, interval_seconds=0.05, max_outstanding=100)


class AgentProbeTests(unittest.TestCase):
    def test_fresh_attempt_answers_while_early_attempts_stay_stuck(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            with create_probes(directory, stale_attempts=3, answer_delay=0) as probes:
                poll_until(probes.has_answer, 5.0, "a fresh probe to answer", 0.01)
                stale_processes = list(probes.outstanding)
            self.assertGreaterEqual(len(stale_processes), 3)
            for process in stale_processes:
                self.assertIsNotNone(process.returncode, "stuck attempts are killed and reaped")

    def test_answer_slower_than_the_start_interval_still_counts(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            with create_probes(directory, stale_attempts=0, answer_delay=0.4) as probes:
                poll_until(probes.has_answer, 5.0, "a slow probe to answer", 0.01)

    def test_outstanding_attempts_are_bounded_by_dropping_the_oldest(self) -> None:
        stuck_command = [sys.executable, "-c", "import threading; threading.Event().wait()"]
        started: list[subprocess.Popen[bytes]] = []
        with AgentProbes(stuck_command, env=None, interval_seconds=0.01, max_outstanding=2) as probes:

            def _has_started_five() -> bool:
                self.assertFalse(probes.has_answer())
                self.assertLessEqual(len(probes.outstanding), 2)
                started.extend(process for process in probes.outstanding if process not in started)
                return len(started) >= 5

            poll_until(_has_started_five, 5.0, "five probes to start", 0.005)
            self.assertEqual(probes.outstanding, started[-2:])
            for dropped_process in started[:-2]:
                self.assertIsNotNone(dropped_process.returncode, "dropped attempts are killed and reaped")


if __name__ == "__main__":
    unittest.main()
