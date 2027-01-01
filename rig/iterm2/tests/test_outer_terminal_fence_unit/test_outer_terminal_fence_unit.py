"""Unit tests for the fence that keeps tmux from dropping what a pane forwards to iTerm2."""

from __future__ import annotations

import json
import os
from pathlib import Path
import tempfile
import unittest

# Imported first: it puts `driver` on `sys.path`.
from .scripted_terminal import (
    FAILURE_TIMEOUT_SECONDS,
    FENCE_READ,
    PROGRAM_OUTPUT,
    ScriptedTerminal,
    build_reply,
    list_events,
)

# Imported so that a run of this file's pattern alone still runs every fence test.
from .evidence_cases import FenceCheckTests, FencedLaunchTests, FenceEvidenceDriverTests  # noqa: F401
from .reply_order_cases import FenceReplyOrderTests  # noqa: F401

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.interactive_steps import wait_for_session_exit_and_teardown  # noqa: E402
from driver.iterm_window import GuestItermSession  # noqa: E402
from driver.wait_helpers import (  # noqa: E402
    PALETTE_REPLY_PATTERN,
    check_fence_round_trips,
    wait_for_probe_ready,
)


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


if __name__ == "__main__":
    unittest.main()
