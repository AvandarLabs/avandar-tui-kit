"""Which palette replies the guest PTY runner counts, by when it read them."""

from __future__ import annotations

import os
from pathlib import Path
import tempfile
import unittest

# Imported first: it puts `driver` on `sys.path`.
from .scripted_terminal import (
    FAILURE_TIMEOUT_SECONDS,
    FENCE_READ,
    PROGRAM_OUTPUT,
    RETRY_AFTER_READ,
    ScriptedTerminal,
    build_reply,
    list_events,
)

from driver.wait_helpers import check_fence_round_trips  # noqa: E402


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
