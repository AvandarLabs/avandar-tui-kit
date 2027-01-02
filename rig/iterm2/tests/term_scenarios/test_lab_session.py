"""What each step of a run does to the terminal, and what it waits for."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs.term_scenarios import lab_session  # noqa: E402
from driver.labs.term_scenarios.lab_session import LabSession, is_shown, matches_pattern  # noqa: E402
from driver.vnc_input import WindowGeometry  # noqa: E402

GEOMETRY = WindowGeometry(
    window_x_pt=0, window_y_pt=0, window_width_pt=800, window_height_pt=600, cols=80, rows=24,
    cell_width_pt=10, cell_height_pt=20,
)


class LabSessionTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_directory.cleanup)
        directory = Path(temporary_directory.name)
        self.log_path = directory / "lab.jsonl"
        self.log_path.touch()
        self.context = mock.Mock(timeout_seconds=0.2)
        self.context.vnc.calibrate_modifiers.return_value = mock.Mock(
            command_key="super", shift_key="shift", ctrl_key="ctrl",
        )
        handle = mock.Mock(host_log_path=self.log_path, host_exit_path=directory / "exit", guest_tmux_socket="/s")
        self.session = LabSession(self.context, handle, GEOMETRY)

    def _record(self, *records: dict[str, object]) -> None:
        with self.log_path.open("a", encoding="utf-8") as log_file:
            log_file.writelines(json.dumps(record) + "\n" for record in records)

    def _get_sent_tokens(self) -> list[list[str]]:
        return [call.args[0] for call in self.context.vnc.run_tokens.call_args_list]

    def test_keys_go_through_vnc_and_a_paste_through_the_guest_clipboard(self) -> None:
        for key in ("q", "Enter", "Shift+Enter", "!", "Control+q", "C", "Escape"):
            self.session.take_step({"action": "press", "value": key, "until": None})
        self.session.take_step({"action": "type", "value": "fg"})
        self.session.take_step({"action": "hold-background", "value": 500})
        self.session.take_step({"action": "paste", "value": "é界"})
        self.context.vm.write_guest_clipboard.assert_called_once_with("é界")
        (plain_tokens, enter_tokens, shift_enter_tokens, exclamation_tokens,
         control, capital, escape, typed, paste_tokens) = self._get_sent_tokens()
        self.assertEqual((plain_tokens, enter_tokens), (["key", "q"], ["key", "enter"]))
        self.assertEqual((escape, typed), (["key", "esc"], ["key", "f", "key", "g"]))
        self.assertEqual(control, lab_session.build_chord_tokens("q", ("ctrl",)))
        self.assertEqual(capital, lab_session.build_chord_tokens("c", ("shift",)))
        self.assertEqual(shift_enter_tokens, lab_session.build_chord_tokens("enter", ("shift",)))
        self.assertEqual(exclamation_tokens, lab_session.build_chord_tokens("1", ("shift",)))
        self.assertEqual(paste_tokens, lab_session.build_chord_tokens("v", ("super",)))

    def test_a_step_waits_for_a_record_that_comes_after_it(self) -> None:
        self._record({"kind": "event", "event": {"code": "Enter"}})
        step = {"action": "press", "value": "Enter", "until": {"kind": "event", "event": {"code": "Enter"}}}
        with self.assertRaises(DriverRuntimeError):
            self.session.take_step(step)
        answer_record = {"kind": "event", "event": {"code": "Enter", "kind": "Key"}}
        self.context.vnc.run_tokens.side_effect = lambda _tokens: self._record(answer_record)
        self.session.take_step(step)

    def test_a_wait_ends_as_soon_as_the_lab_has(self) -> None:
        self.context.timeout_seconds = 60.0
        self.session.session.host_exit_path.touch()
        with self.assertRaisesRegex(DriverRuntimeError, "ended before"):
            self.session.wait_for_record({"kind": "ready"}, 0)

    def test_a_look_keeps_the_rows_also_when_they_are_not_the_expected_ones(self) -> None:
        self._record({"kind": "frame", "rows": ["first"]}, {"kind": "frame", "rows": ["a", "b"]})
        with mock.patch.object(lab_session, "read_tmux_rows", side_effect=[["$"], ["a ", "b"]]):
            self.session.take_step({"action": "look", "value": "entered"})
        self.assertEqual(self.session.looks["entered"]["rows"], ["a ", "b"])
        with mock.patch.object(lab_session, "read_tmux_rows", return_value=["$"]):
            self.session.look_at_text("after", "a result")
        self.assertEqual(self.session.looks["after"]["rows"], ["$"])

    def test_a_look_at_a_frame_that_never_shows_fails_with_its_name_and_rows(self) -> None:
        self._record(
            {"kind": "frame", "is_repaint": False, "rows": ["last event: none"]},
            {"kind": "frame", "is_repaint": False, "rows": ["last event: Char('t')"]},
        )
        step = {"action": "look", "value": "repainted",
                "drawn_for": {"last_event": "Char('t')", "is_repaint": True}}
        for screen in ("last event: none", "last event: Char('t')"):
            with (
                mock.patch.object(lab_session, "read_tmux_rows", return_value=[screen]),
                self.assertRaisesRegex(DriverRuntimeError, "look 'repainted' never saw.*last event"),
            ):
                self.session.take_step(step)
        self._record({"kind": "frame", "is_repaint": True, "rows": ["repaint, last event: Char('t')"]},
                     {"kind": "frame", "is_repaint": False, "rows": ["release, last event: Char('t')"]})
        with mock.patch.object(lab_session, "read_tmux_rows", return_value=["release, last event: Char('t')"]):
            self.session.take_step(step)

    def test_a_look_after_a_paste_switch_needs_a_frame_drawn_since_that_switch(self) -> None:
        def build_frame_row(frame_number: int) -> str:
            return f"frame {frame_number}, last event: Char('p')"

        def look(switch_number: int, screen: str) -> None:
            step = {"action": "look", "value": "switched",
                    "drawn_for": {"last_event": "Char('p')", "paste_switch": switch_number}}
            with mock.patch.object(lab_session, "read_tmux_rows", return_value=[screen]):
                self.session.take_step(step)

        switch_record = {"kind": "terminal_state", "phase": "paste-switched"}
        self._record({"kind": "frame", "rows": [build_frame_row(1)]})
        with self.assertRaisesRegex(DriverRuntimeError, "never saw"):
            look(1, build_frame_row(1))
        self._record(switch_record, {"kind": "frame", "rows": [build_frame_row(2)]}, switch_record,
                     {"kind": "frame", "rows": [build_frame_row(3)]}, {"kind": "frame", "rows": [build_frame_row(4)]})
        look(1, build_frame_row(2))
        look(2, build_frame_row(4))
        with self.assertRaisesRegex(DriverRuntimeError, "never saw"):
            look(2, build_frame_row(2))
        self._record(switch_record, {"kind": "frame", "rows": [build_frame_row(5)]})
        with self.assertRaisesRegex(DriverRuntimeError, "never saw"):
            look(3, build_frame_row(3))

    def test_a_screen_that_cannot_be_captured_yet_is_looked_at_again(self) -> None:
        self._record({"kind": "frame", "rows": ["$"]})
        not_started_error = DriverRuntimeError("no tmux server yet", "Wait.")
        with mock.patch.object(lab_session, "read_tmux_rows", side_effect=[not_started_error, ["$"]]):
            self.session.take_step({"action": "look", "value": "entered"})
        self.assertEqual(self.session.looks["entered"]["rows"], ["$"])

    def test_a_screen_that_never_reads_fails_with_the_last_reason(self) -> None:
        failure = DriverRuntimeError("tmux capture-pane: no server running", "Inspect the VM screenshot.")
        with (
            mock.patch.object(lab_session, "read_tmux_rows", side_effect=failure),
            self.assertRaisesRegex(DriverRuntimeError, "the screen of 'after'.*no server running"),
        ):
            self.session.look_at_text("after", "a result")

    def _record_a_copy(self, key: str) -> dict[str, object]:
        """Logs the press of `key` and the frames before and after it, and returns the look at the latter."""
        self._record({"kind": "frame", "rows": ["last event: none"]},
                     {"kind": "event", "event": {"kind": "Key", "code": f"Char('{key}')"}},
                     {"kind": "frame", "rows": [f"last event: Char('{key}')"]})
        return {"action": "look", "value": "copied", "drawn_for": {"last_event": f"Char('{key}')"},
                "clipboards": {"system": None, "tmux": "copy"}}

    def test_a_look_at_a_copy_waits_until_each_clipboard_named_has_its_text(self) -> None:
        step = self._record_a_copy("c")
        self.context.vm.read_guest_clipboard.return_value = lab_session.UNTOUCHED_CLIPBOARD
        with (
            mock.patch.object(lab_session, "read_tmux_rows", return_value=["last event: Char('c')"]),
            mock.patch.object(lab_session, "read_tmux_buffer", side_effect=[None, "copy"]) as read_buffer,
        ):
            self.session.take_step(step)
        self.assertEqual(read_buffer.call_count, 2)
        self.assertEqual(self.session.looks["copied"], {
            "rows": ["last event: Char('c')"], "terminalState": None, "paneFlags": None,
            "clipboards": {"system": None, "tmux": "copy"},
        })

    def test_a_look_at_a_copy_fails_with_stale_rows_or_a_stale_clipboard(self) -> None:
        for key, rows, buffer in (
            ("c", "last event: none", "copy"),
            ("i", "last event: none", "copy"),
            ("c", "last event: Char('c')", "old"),
        ):
            with self.subTest(key=key, rows=rows, buffer=buffer):
                self.log_path.write_text("", encoding="utf-8")
                step = self._record_a_copy(key)
                self.context.vm.read_guest_clipboard.return_value = lab_session.UNTOUCHED_CLIPBOARD
                with (
                    mock.patch.object(lab_session, "read_tmux_rows", return_value=[rows]),
                    mock.patch.object(lab_session, "read_tmux_buffer", return_value=buffer),
                    self.assertRaisesRegex(DriverRuntimeError, "look 'copied' never saw"),
                ):
                    self.session.take_step(step)


class PatternTests(unittest.TestCase):
    def test_a_pattern_matches_a_record_that_has_at_least_its_fields(self) -> None:
        record = {"kind": "event", "event": {"kind": "Key", "code": "Enter"}}
        self.assertTrue(matches_pattern(record, {"kind": "event", "event": {"code": "Enter"}}))
        self.assertFalse(matches_pattern(record, {"event": {"code": "F(2)"}}))
        self.assertFalse(matches_pattern({"kind": "event"}, {"event": {"code": "Enter"}}))

    def test_a_frame_fills_the_screen_and_a_prompt_is_one_of_its_rows(self) -> None:
        self.assertTrue(is_shown(["a ", "b"], ["a", "b", ""], None))
        self.assertFalse(is_shown(["a", "b", "c"], ["a", "b"], None))
        self.assertTrue(is_shown(["$ x", "prompt", ""], ["prompt"], None))
        self.assertTrue(is_shown(["$ the result"], None, "result"))
        self.assertTrue(is_shown(None, None, "rows that cannot be read"))


if __name__ == "__main__":
    unittest.main()
