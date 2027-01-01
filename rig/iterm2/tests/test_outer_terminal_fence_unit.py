"""Unit tests for the fence that keeps tmux from dropping what a pane forwards to iTerm2."""

from __future__ import annotations

import io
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
from driver.wait_helpers import (  # noqa: E402
    PALETTE_REPLY_PATTERN,
    check_fence_round_trips,
    wait_for_probe_ready,
)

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
    return f"\x1b]4;{palette_index};rgb:1212/3434/5656\x1b\\"


def build_round_trip(phase: str, palette_index: int) -> dict[str, object]:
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


def build_good_fences() -> list[dict[str, object]]:
    return [build_round_trip("before", 16), build_round_trip("before", 17), build_round_trip("after", 18)]


def list_events(exit_record: dict, kind: str) -> list[dict]:
    return [event for event in exit_record["fenceTrace"]["events"] if event["event"] == kind]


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
        fences = exit_record["fences"]
        self.assertEqual([trip["phase"] for trip in fences], ["before", "before", "after"])
        self.assertEqual([trip["replyIndex"] for trip in fences], [16, 17, 18])
        self.assertEqual([trip["reply"] for trip in fences], [build_reply(index) for index in (16, 17, 18)])
        check_fence_round_trips(fences)
        self.assertEqual([event["index"] for event in list_events(exit_record, "query")], [16, 17, 18])
        self.assertEqual("".join(event["bytes"] for event in list_events(exit_record, "reply")),
                         "".join(build_reply(index) for index in (16, 17, 18)))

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
        first_trip = exit_record["fences"][0]
        self.assertIn(lost_index, first_trip["askedIndices"])
        self.assertGreater(first_trip["replyIndex"], lost_index)
        self.assertIn(first_trip["replyIndex"], first_trip["askedIndices"])

    def test_a_lost_final_reply_keeps_the_trips_before_it_and_every_query(self) -> None:
        terminal = ScriptedTerminal(self.base_dir, 2.0, retry_seconds=0.5)
        output = b""
        while PROGRAM_OUTPUT not in output:
            output, palette_index = terminal.read_through_palette_query()
            if PROGRAM_OUTPUT not in output:
                terminal.answer(palette_index)
        _output, exit_record = terminal.read_to_exit()
        self.assertEqual(exit_record["exitCode"], 1)
        self.assertEqual([trip["phase"] for trip in exit_record["fences"]], ["before", "before"])
        after_queries = [event for event in list_events(exit_record, "query") if event["phase"] == "after"]
        self.assertEqual(after_queries[0]["index"], palette_index)
        self.assertTrue(all(isinstance(event["at"], float) for event in after_queries))

    def test_a_stale_or_partial_reply_is_traced_but_does_not_count(self) -> None:
        for label, reply in (("stale", build_reply(3)), ("partial", "\x1b]4;16;rgb:1212/34")):
            with self.subTest(label):
                terminal = ScriptedTerminal(self.base_dir, 1.0)
                terminal.read_through_palette_query()
                os.write(terminal.terminal_fd, reply.encode())
                _output, exit_record = terminal.read_to_exit()
                self.assertEqual(exit_record["exitCode"], 1)
                self.assertEqual(exit_record["fences"], [])
                received = "".join(event["bytes"] for event in list_events(exit_record, "reply"))
                self.assertEqual(received, reply)

    def test_only_three_channels_of_one_to_four_digits_count(self) -> None:
        values = {"rgb:A/b/FFFF": True, "rgb:abcd/AB/2": True, "rgb:00000/2/3": False,
                  "rgb:1/2/3/4": False, "rgb:1/2/": False}
        for terminator in ("\x07", "\x1b\\"):
            for value, is_counted in values.items():
                with self.subTest(value=value, terminator=terminator):
                    # Only a rejected value waits out its deadline.
                    terminal = ScriptedTerminal(self.base_dir, FAILURE_TIMEOUT_SECONDS if is_counted else 1.0)
                    terminal.read_through_palette_query()
                    reply = f"\x1b]4;16;{value}{terminator}"
                    self.assertEqual(bool(PALETTE_REPLY_PATTERN.fullmatch(reply)), is_counted)
                    os.write(terminal.terminal_fd, reply.encode())
                    if is_counted:
                        for _round_trip in range(2):
                            terminal.answer(terminal.read_through_palette_query()[1])
                    _output, exit_record = terminal.read_to_exit()
                    self.assertEqual(exit_record["exitCode"], 0 if is_counted else 1)
                    self.assertEqual([trip["replyIndex"] for trip in exit_record["fences"]],
                                     [16, 17, 18] if is_counted else [])

    def test_a_reply_split_across_two_writes_counts_once(self) -> None:
        # Reads of nine bytes split every reply, however the terminal delivers it.
        terminal = ScriptedTerminal(
            self.base_dir, 2.0, runner_edit=(FENCE_READ, "received = os.read(tty_fd, 9)")
        )
        for _round_trip in range(3):
            _output, palette_index = terminal.read_through_palette_query()
            terminal.answer(palette_index)
        _output, exit_record = terminal.read_to_exit()
        self.assertEqual(exit_record["exitCode"], 0)
        self.assertGreater(len(list_events(exit_record, "reply")), 3)
        check_fence_round_trips(exit_record["fences"])

    def test_the_trace_and_the_trips_share_both_clocks(self) -> None:
        terminal = ScriptedTerminal(self.base_dir, FAILURE_TIMEOUT_SECONDS)
        for _round_trip in range(3):
            _output, palette_index = terminal.read_through_palette_query()
            terminal.answer(palette_index)
        _output, exit_record = terminal.read_to_exit()
        queries = list_events(exit_record, "query")
        self.assertEqual(
            [(trip["askedAt"], trip["askedMonotonic"]) for trip in exit_record["fences"]],
            [(query["at"], query["monotonic"]) for query in queries],
        )
        replies = [(event["at"], event["monotonic"]) for event in list_events(exit_record, "reply")]
        for trip in exit_record["fences"]:
            self.assertIn((trip["repliedAt"], trip["repliedMonotonic"]), replies)

    def test_a_terminal_error_inside_the_fence_leaves_a_record_with_the_trace(self) -> None:
        for error_name in ("OSError", "termios.error"):
            with self.subTest(error_name):
                terminal = ScriptedTerminal(
                    self.base_dir, FAILURE_TIMEOUT_SECONDS,
                    runner_edit=(FENCE_READ, f"raise {error_name}('injected failure')"),
                )
                _output, palette_index = terminal.read_through_palette_query()
                terminal.answer(palette_index)
                _output, exit_record = terminal.read_to_exit()
                self.assertEqual(exit_record["exitCode"], 1)
                self.assertIn("injected failure", str(exit_record["error"]))
                self.assertEqual([event["index"] for event in list_events(exit_record, "query")], [16])

    def test_a_flood_of_queries_leaves_a_bounded_trace(self) -> None:
        terminal = ScriptedTerminal(self.base_dir, 1.0, retry_seconds=0.0)
        _output, exit_record = terminal.read_to_exit()
        trace = exit_record["fenceTrace"]
        self.assertEqual(len(trace["events"]), 200)
        self.assertGreater(trace["droppedEvents"], 0)

    def test_silent_terminal_fails_with_a_reason_and_never_runs_the_program(self) -> None:
        output, exit_record = ScriptedTerminal(self.base_dir, 0.2).read_to_exit()
        self.assertNotIn(PROGRAM_OUTPUT, output)
        self.assertEqual(exit_record["exitCode"], 1)
        self.assertIn("outer terminal", str(exit_record["error"]))
        self.assertEqual(exit_record["fences"], [])
        self.assertEqual([event["index"] for event in list_events(exit_record, "query")], [16])

    def test_no_query_is_written_after_the_deadline(self) -> None:
        # The first wait moves the runner's clock past the deadline, between the loop's check and the write.
        start_line = "next_palette_index = 16\n"
        late_clock = (
            "real_select, real_monotonic, clock_offset = select.select, time.monotonic, [0.0]\n"
            "time.monotonic = lambda: real_monotonic() + clock_offset[0]\n"
            "def select_past_deadline(*wait):\n"
            "    clock_offset[0] = launch_spec['outer_fence_seconds']\n"
            "    return real_select(*wait)\n"
            "select.select = select_past_deadline\n"
        )
        terminal = ScriptedTerminal(self.base_dir, 1.0, runner_edit=(start_line, start_line + late_clock))
        _output, exit_record = terminal.read_to_exit()
        self.assertEqual(exit_record["exitCode"], 1)
        self.assertEqual(list_events(exit_record, "query"), [])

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


class FenceReplyOrderTests(unittest.TestCase):
    """A reply counts only if its query was written before the reply's first byte was read."""

    def setUp(self) -> None:
        temporary_dir = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_dir.cleanup)
        self.base_dir = Path(temporary_dir.name)

    def start(self, fence_seconds: float = FAILURE_TIMEOUT_SECONDS, **options: object) -> ScriptedTerminal:
        return ScriptedTerminal(self.base_dir, fence_seconds, **{"runner_edit": RETRY_AFTER_READ, **options})

    def send_at_query(self, terminal: ScriptedTerminal, palette_index: int, text: str) -> None:
        self.assertEqual(terminal.read_through_palette_query()[1], palette_index)
        os.write(terminal.terminal_fd, text.encode())

    def answer_to_exit(self, terminal: ScriptedTerminal) -> dict:
        """Answers every later query until the program has run and its last query is answered."""
        output = b""
        while PROGRAM_OUTPUT not in output:
            output, palette_index = terminal.read_through_palette_query()
            terminal.answer(palette_index)
        exit_record = terminal.read_to_exit()[1]
        self.assertEqual(exit_record["exitCode"], 0)
        check_fence_round_trips(exit_record["fences"])
        return exit_record

    def assert_fence_failed(self, terminal: ScriptedTerminal, trip_indices: list[int]) -> None:
        output, exit_record = terminal.read_to_exit()
        self.assertNotIn(PROGRAM_OUTPUT, output)
        self.assertEqual([trip["replyIndex"] for trip in exit_record["fences"]], trip_indices)
        self.assertEqual(exit_record["exitCode"], 1)
        self.assertIn("outer terminal", str(exit_record["error"]))

    def test_a_rejected_reply_does_not_count_when_later_bytes_arrive(self) -> None:
        terminal = self.start()
        self.send_at_query(terminal, 16, build_reply(17))
        self.send_at_query(terminal, 17, "x")
        exit_record = self.answer_to_exit(terminal)
        self.assertNotIn(17, [trip["replyIndex"] for trip in exit_record["fences"]])

    def test_an_early_reply_alone_never_starts_the_program(self) -> None:
        for later_bytes in ("x", ""):
            with self.subTest(later_bytes=later_bytes):
                terminal = self.start(3.0)
                self.send_at_query(terminal, 16, build_reply(17))
                self.send_at_query(terminal, 17, later_bytes)
                self.assert_fence_failed(terminal, [])

    def test_a_reply_begun_before_its_query_does_not_count(self) -> None:
        terminal = self.start(3.0)
        self.send_at_query(terminal, 16, build_reply(17)[:12])
        self.send_at_query(terminal, 17, build_reply(17)[12:])
        self.assert_fence_failed(terminal, [])

    def test_bytes_waiting_when_a_query_is_written_do_not_answer_it(self) -> None:
        terminal = self.start(3.0, runner_edit=(FENCE_READ, "received = os.read(tty_fd, 1)"))
        self.send_at_query(terminal, 16, build_reply(16) + build_reply(17))
        self.assert_fence_failed(terminal, [16])

    def test_bytes_waiting_when_a_phase_starts_are_traced(self) -> None:
        # The runner holds until the line is waiting, so it is there before the first query.
        start_line = "next_palette_index = 16\n"
        terminal = self.start(runner_edit=(start_line, start_line + "select.select([0], [], [], 20)\n"))
        os.write(terminal.terminal_fd, b"early\n")
        exit_record = self.answer_to_exit(terminal)
        self.assertEqual(list_events(exit_record, "reply")[0]["bytes"], "early\n")

    def test_a_late_reply_to_the_earlier_query_counts(self) -> None:
        terminal = self.start()
        self.send_at_query(terminal, 16, "x")
        self.send_at_query(terminal, 17, build_reply(16))
        first_trip = self.answer_to_exit(terminal)["fences"][0]
        self.assertEqual((first_trip["replyIndex"], first_trip["askedIndices"]), (16, [16, 17]))

    def test_a_reply_split_around_the_next_query_counts(self) -> None:
        terminal = self.start()
        self.send_at_query(terminal, 16, build_reply(16)[:12])
        self.send_at_query(terminal, 17, build_reply(16)[12:])
        first_trip = self.answer_to_exit(terminal)["fences"][0]
        self.assertEqual((first_trip["replyIndex"], first_trip["askedIndices"]), (16, [16, 17]))

    def test_a_whole_answer_after_a_cut_off_early_one_counts(self) -> None:
        terminal = self.start()
        self.send_at_query(terminal, 16, build_reply(17)[:12])
        self.send_at_query(terminal, 17, build_reply(17))
        self.assertEqual(self.answer_to_exit(terminal)["fences"][0]["replyIndex"], 17)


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
        outcome = {"exitCode": 0, "tmuxBuffer": None, "fences": build_good_fences()}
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
        check_fence_round_trips(build_good_fences())

    def test_a_wall_clock_stepped_back_does_not_fail_an_answered_fence(self) -> None:
        first, second, last = build_good_fences()
        check_fence_round_trips([first, second, {**last, "repliedAt": 1.0}])

    def test_missing_partial_or_duplicated_evidence_is_rejected(self) -> None:
        first, second, last = build_good_fences()
        bad_evidence = {
            "absent": None,
            "empty": [],
            "one before": [first, last],
            "no after": [first, second],
            "three before": [first, second, build_round_trip("before", 18), build_round_trip("after", 19)],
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
                report, _lines = self.run_probes(tmux_mode, {"exitCode": 0, "fences": build_good_fences()})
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
            self.run_probes(tmux_mode, {"exitCode": 0, "fences": build_good_fences()})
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
        for fences, is_reported in (([], False), (build_good_fences(), True)):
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
            "exit code": {"exitCode": 3, "fences": build_good_fences()},
            "missing after": {"exitCode": 0, "fences": build_good_fences()[:2]},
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


if __name__ == "__main__":
    unittest.main()
