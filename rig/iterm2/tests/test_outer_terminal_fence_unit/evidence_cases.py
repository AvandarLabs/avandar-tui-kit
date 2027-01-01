"""What the driver launches, checks, logs and keeps about a fence."""

from __future__ import annotations

import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

# Imported first: it puts `driver` on `sys.path`.
from .scripted_terminal import build_reply, create_good_fences, create_round_trip

from driver import scenarios  # noqa: E402
from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.iterm_window import GuestItermSession, SessionLaunchSpec, launch_iterm_session  # noqa: E402
from driver.interactive_steps import wait_for_session_exit_and_teardown  # noqa: E402
from driver.wait_helpers import check_fence_round_trips  # noqa: E402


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
        outcome = {"exitCode": 0, "tmuxBuffer": None, "fences": create_good_fences()}
        for tmux_mode, is_fenced in (
            (None, False), ("stock", True), ("full", True), ("cc-stock", False), ("cc-full", False),
        ):
            with (
                self.subTest(tmux_mode=tmux_mode),
                mock.patch.object(scenarios, "launch_iterm_session") as launch,
                mock.patch.object(scenarios, "wait_for_probe_ready"),
                mock.patch.object(scenarios, "wait_for_session_exit_and_teardown", return_value=outcome),
                mock.patch.object(scenarios, "_archive_session_log_if_requested"),
                mock.patch("sys.stderr", new_callable=io.StringIO),
            ):
                scenarios._run_single_osc52_probe(context, "plain", "token", tmux_mode, True)
                self.assertIs(launch.call_args.args[1].should_fence_outer_terminal, is_fenced)


class FenceCheckTests(unittest.TestCase):
    def test_two_trips_before_and_one_after_are_accepted(self) -> None:
        check_fence_round_trips(create_good_fences())

    def test_a_wall_clock_stepped_back_does_not_fail_an_answered_fence(self) -> None:
        first, second, last = create_good_fences()
        check_fence_round_trips([first, second, {**last, "repliedAt": 1.0}])

    def test_missing_partial_or_duplicated_evidence_is_rejected(self) -> None:
        first, second, last = create_good_fences()
        bad_evidence = {
            "absent": None,
            "empty": [],
            "one before": [first, last],
            "no after": [first, second],
            "three before": [first, second, create_round_trip("before", 18), create_round_trip("after", 19)],
            "duplicated trip": [first, first, last],
            "duplicated after": [first, second, last, last],
            "out of order": [first, last, second],
            "unasked index": [first, second, {**last, "askedIndices": [99]}],
            "partial reply": [first, second, {**last, "reply": "\x1b]4;18;rgb:1212/3434/5656"}],
            "partial color": [first, second, {**last, "reply": "\x1b]4;18;rgb:1212/\x07"}],
            "another index": [first, second, {**last, "reply": build_reply(17)}],
            "reply before ask": [first, second, {**last, "repliedMonotonic": 1.0}],
            "no monotonic time": [first, second, {**last, "askedMonotonic": None}],
            "no reply time": [first, second, {**last, "repliedAt": None}],
        }
        for label, fences in bad_evidence.items():
            with self.subTest(label), self.assertRaises(DriverRuntimeError):
                check_fence_round_trips(fences)


class FenceEvidenceDriverTests(unittest.TestCase):
    """Runs the OSC 52 probes against an injected guest that only writes an exit record."""

    def setUp(self) -> None:
        temporary_dir = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_dir.cleanup)
        self.base_dir = Path(temporary_dir.name)
        self.artifact_dir = self.base_dir / "artifacts"

    def run_probes(self, tmux_mode: str | None, exit_record: dict) -> tuple[dict, list[str]]:
        context = mock.Mock(
            tmux_mode=tmux_mode, extra_args=[], artifact_dir=self.artifact_dir, timeout_seconds=1.0
        )
        context.next_session_id.side_effect = lambda prefix: f"{prefix}_01"

        def launch(_vm: object, spec: SessionLaunchSpec) -> GuestItermSession:
            exit_path = self.base_dir / f"{spec.session_id}.exit.json"
            exit_path.write_text(json.dumps(exit_record), encoding="utf-8")
            log_path = self.base_dir / f"{spec.session_id}.jsonl"
            return GuestItermSession(spec.session_id, log_path, log_path, exit_path, tmux_mode, None)

        with (
            mock.patch.object(scenarios, "launch_iterm_session", side_effect=launch),
            mock.patch.object(scenarios, "wait_for_probe_ready"),
            mock.patch("sys.stderr", new_callable=io.StringIO) as stderr,
        ):
            try:
                report = scenarios.execute_osc52_scenario(context)
            finally:
                self.stderr_lines = stderr.getvalue().splitlines()
        return report, self.stderr_lines

    def list_lines(self, prefix: str) -> list[str]:
        return [line for line in self.stderr_lines if line.startswith(prefix)]

    def test_each_form_logs_its_trips_and_exactly_one_marker(self) -> None:
        for tmux_mode in ("stock", "full"):
            with self.subTest(tmux_mode):
                report, _lines = self.run_probes(tmux_mode, {"exitCode": 0, "fences": create_good_fences()})
                self.assertEqual(
                    self.list_lines("ATK30_FENCES"),
                    [f"ATK30_FENCES {form} 2 1" for form in ("plain", "tmux", "both")],
                )
                self.assertEqual(self.list_lines("ATK30_TRIP")[0], "ATK30_TRIP plain before 16 116.0 116.5")
                self.assertEqual(len(self.list_lines("ATK30_TRIP")), 9)
                self.assertEqual(self.list_lines("ATK30_TRACE"), [])
                self.assertFalse(any("fences" in probe for probe in report["probes"]))
                self.assertTrue((self.artifact_dir / f"osc52_both_01.{tmux_mode}.exit.json").is_file())

    def test_saved_records_of_two_tmux_modes_do_not_overwrite_each_other(self) -> None:
        for tmux_mode in ("stock", "full"):
            self.run_probes(tmux_mode, {"exitCode": 0, "fences": create_good_fences()})
        saved = sorted(path.name for path in self.artifact_dir.glob("osc52_plain_01*.exit.json"))
        self.assertEqual(saved, ["osc52_plain_01.full.exit.json", "osc52_plain_01.stock.exit.json"])

    def test_a_missing_exit_record_is_reported_in_one_line(self) -> None:
        session = GuestItermSession("s_01", self.base_dir, self.base_dir, self.base_dir / "none", "full", None)
        with mock.patch("sys.stderr", new_callable=io.StringIO) as stderr:
            scenarios._keep_fence_trace(session, "plain", None, False)
        [line] = stderr.getvalue().splitlines()
        self.assertIn("no exit record", line)
        self.assertIn("s_01", line)

    def test_only_a_fenced_session_reports_fences(self) -> None:
        exit_path = self.base_dir / "s.exit.json"
        session = GuestItermSession("s", exit_path, exit_path, exit_path, "full", None)
        for fences, is_reported in (([], False), (create_good_fences(), True)):
            exit_path.write_text(json.dumps({"exitCode": 0, "fences": fences}), encoding="utf-8")
            outcome = wait_for_session_exit_and_teardown(session, 0.5)
            self.assertIs("fences" in outcome, is_reported)

    def test_unfenced_modes_log_nothing(self) -> None:
        for tmux_mode in (None, "cc-stock", "cc-full"):
            with self.subTest(tmux_mode):
                _report, lines = self.run_probes(tmux_mode, {"exitCode": 0, "fences": []})
                self.assertEqual(lines, [])

    def test_a_failed_or_unproven_fence_logs_no_marker_and_saves_the_trace(self) -> None:
        trace = {"events": [{"event": "query", "index": 16}], "droppedEvents": 0}
        failures = {
            "guest error": {"exitCode": 1, "error": "fence reason", "fences": []},
            "exit code": {"exitCode": 3, "fences": create_good_fences()},
            "missing after": {"exitCode": 0, "fences": create_good_fences()[:2]},
            "no evidence": {"exitCode": 0},
        }
        for label, exit_record in failures.items():
            with self.subTest(label):
                with self.assertRaises(DriverRuntimeError):
                    self.run_probes("full", {**exit_record, "fenceTrace": trace})
                self.assertEqual(self.list_lines("ATK30_FENCES"), [])
                [trace_line] = self.list_lines("ATK30_TRACE plain osc52_plain_01 ")
                self.assertEqual(json.loads(trace_line.split(" ", 3)[3])["fenceTrace"], trace)
                saved = json.loads((self.artifact_dir / "osc52_plain_01.full.exit.json").read_text(encoding="utf-8"))
                self.assertEqual(saved["fenceTrace"], trace)
