"""The log of a lab with two processes stays on the guest's disk, and one process copies it out.

The guest's shared folder lost appends when a supervised lab and its child wrote
one log. That was measured with term_lab, and the exact trigger is unknown.
"""

from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from driver.guest_scripts import PTY_RUNNER_SCRIPT  # noqa: E402
from driver.iterm_window import SessionLaunchSpec, launch_iterm_session  # noqa: E402
from driver.labs import term_scenarios  # noqa: E402
from driver.tart_vm import GUEST_SHARED_ROOT  # noqa: E402

# Bound that only a relay that never copies reaches.
FAILURE_TIMEOUT_SECONDS = 20.0

# A lab with two processes: it goes on only once its first records are outside,
# and it ends with half a line, as a program that was killed would.
PROGRAM = f"""
import pathlib, subprocess, sys, time
log, shared = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
def append(text):
    subprocess.run([sys.executable, "-c", "import sys; open(sys.argv[1], 'a').write(sys.argv[2])", log, text], check=True)
assert not log.exists(), "a log of an earlier run is still there"
append("supervisor\\n")
append("lab\\n")
pathlib.Path(f"{{log}}.ready").write_text("ready\\n")
deadline = time.monotonic() + {FAILURE_TIMEOUT_SECONDS}
while not pathlib.Path(f"{{shared}}.ready").exists():
    assert time.monotonic() < deadline, "nothing was copied while the program ran"
assert shared.read_text() == "supervisor\\nlab\\n"
append("supervisor\\nhalf")
"""


class RunnerRelayTests(unittest.TestCase):
    def test_the_runner_copies_the_whole_log_out_while_the_program_runs(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            local_log, shared_log = base / "local.jsonl", base / "shared.jsonl"
            local_log.write_text("stale\n", encoding="utf-8")
            Path(f"{local_log}.ready").write_text("stale\n", encoding="utf-8")
            (base / "runner.py").write_text(PTY_RUNNER_SCRIPT, encoding="utf-8")
            (base / "spec.json").write_text(json.dumps({
                "program_path": sys.executable,
                "program_args": ["-c", PROGRAM, str(local_log), str(shared_log)],
                "meta_path": str(base / "meta.json"),
                "exit_path": str(base / "exit.json"),
                "query_decrqm": False,
                "log_relay": {"source": str(local_log), "target": str(shared_log)},
            }), encoding="utf-8")
            subprocess.run(
                [sys.executable, "-B", str(base / "runner.py"), str(base / "spec.json")],
                check=True, capture_output=True, timeout=FAILURE_TIMEOUT_SECONDS * 2,
            )
            exit_record = json.loads((base / "exit.json").read_text(encoding="utf-8"))
            self.assertEqual(exit_record["exitCode"], 0)
            self.assertEqual(shared_log.read_text(encoding="utf-8"), "supervisor\nlab\nsupervisor\nhalf")


class LaunchRelayTests(unittest.TestCase):
    def test_a_relayed_program_logs_outside_the_shared_folder(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            guest = mock.Mock(shared_dir=Path(directory))
            session = launch_iterm_session(
                guest, SessionLaunchSpec("s", "/tmp/lab", ["--supervise"], should_relay_log=True),
            )
            runner_spec = json.loads((Path(directory) / "s.spec.json").read_text(encoding="utf-8"))
            self.assertEqual(session.host_log_path, Path(directory) / "s.jsonl")
            self.assertEqual(runner_spec["program_args"], ["--log", "/tmp/tuikit-s.jsonl", "--supervise"])
            self.assertEqual(
                runner_spec["log_relay"],
                {"source": "/tmp/tuikit-s.jsonl", "target": f"{GUEST_SHARED_ROOT}/s.jsonl"},
            )

    def test_the_terminal_lab_is_launched_with_its_log_relayed(self) -> None:
        context = mock.Mock(extra_args=[], tmux_mode=None, guest_program_path="/tmp/lab")
        context.next_session_id.return_value = "s"
        with (
            mock.patch.object(term_scenarios, "launch_iterm_session", side_effect=KeyboardInterrupt) as launch,
            self.assertRaises(KeyboardInterrupt),
        ):
            term_scenarios._collect_evidence(context, {"name": "exit-clean", "args": []}, [])
        self.assertTrue(launch.call_args.args[1].should_relay_log)


if __name__ == "__main__":
    unittest.main()
