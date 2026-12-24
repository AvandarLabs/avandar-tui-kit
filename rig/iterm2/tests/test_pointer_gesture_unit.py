"""Unit tests for modifier keys held around VNC pointer gestures."""

from __future__ import annotations

from collections.abc import Sequence
from pathlib import Path
import sys
import unittest
from unittest import mock

# Parent directory (`rig/iterm2`) added to `sys.path` for `driver` imports.
DRIVER_PARENT = Path(__file__).resolve().parents[1]
if str(DRIVER_PARENT) not in sys.path:
    sys.path.insert(0, str(DRIVER_PARENT))

from driver import interactive_steps, matrix_probes  # noqa: E402
from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.vnc_input import ModifierMap, WindowGeometry  # noqa: E402

# Calibrated key names used by every test, as Tart's VNC server maps them.
MODIFIERS = ModifierMap(option_key="meta", command_key="alt")

# CoreGraphics flag each VNC modifier key sets in the fake guest.
FLAG_BY_KEY = {"shift": 0x20000, "ctrl": 0x40000, "meta": 0x80000, "alt": 0x100000}


class LaggingGuest:
    """Fakes a guest whose keyboard and pointer are separate devices with their own lag.

    Time advances by one tick per state query. Each device applies its events in
    order, but nothing orders one device against the other, as in the real VM.
    """

    def __init__(self, keyboard_lag: int, pointer_lag: int) -> None:
        self.lag_by_device = {"keyboard": keyboard_lag, "pointer": pointer_lag}
        self.tick = 0
        self.pending: list[tuple[int, str, str]] = []
        self.flags = 0
        self.flags_at_each_left_up: list[int] = []

    def run_tokens(self, tokens: Sequence[str], timeout_seconds: float = 15.0) -> None:
        """Queues key and button events the way one `vncdo` batch sends them."""
        for index, token in enumerate(tokens):
            if token in ("keydown", "keyup"):
                self._queue("keyboard", token, tokens[index + 1])
            elif token in ("click", "mouseup") and tokens[index + 1] == "1":
                self._queue("pointer", "left_up", "")

    def exec_guest(self, command: str, timeout_seconds: float = 15.0) -> mock.Mock:
        """Advances time, then answers the flag or the button-count query."""
        self.tick += 1
        self._apply_due_events(self.tick)
        if "_cg_flags.py" in command:
            return mock.Mock(stdout=f"{hex(self.flags)}\n")
        return mock.Mock(stdout=f"{len(self.flags_at_each_left_up)}\n")

    def drain(self) -> None:
        """Applies everything still queued, as the fence after each step does."""
        self._apply_due_events(self.tick + max(self.lag_by_device.values()))

    def _queue(self, device: str, action: str, key_name: str) -> None:
        self.pending.append((self.tick + self.lag_by_device[device], action, key_name))

    def _apply_due_events(self, tick: int) -> None:
        due_events = sorted((event for event in self.pending if event[0] <= tick), key=lambda event: event[0])
        self.pending = [event for event in self.pending if event[0] > tick]
        for _due_tick, action, key_name in due_events:
            if action == "keydown":
                self.flags |= FLAG_BY_KEY[key_name]
            elif action == "keyup":
                self.flags &= ~FLAG_BY_KEY[key_name]
            else:
                self.flags_at_each_left_up.append(self.flags)


def fence_by_draining(guest: LaggingGuest) -> mock.Mock:
    """Replaces the fenced step: runs the action, then lets the guest catch up."""
    def run_step(_vm, _vnc, _session, _label, action, *_args, **_kwargs):  # noqa: ANN001, ANN202
        action()
        guest.drain()
        return []

    return mock.Mock(side_effect=run_step)


class ModifiedPointerGestureTests(unittest.TestCase):
    # The first pair lets a click overtake its key press, the second its key release.
    device_lags = ((3, 1), (1, 3))

    def test_every_modified_pointer_step_keeps_its_modifier_until_the_button_is_up(self) -> None:
        geometry = WindowGeometry(100.0, 50.0, 800.0, 600.0, 80, 24, 7.0, 17.0)
        for keyboard_lag, pointer_lag in self.device_lags:
            with self.subTest(keyboard_lag=keyboard_lag, pointer_lag=pointer_lag):
                guest = LaggingGuest(keyboard_lag, pointer_lag)
                with (
                    mock.patch.object(interactive_steps, "run_fenced_vnc_step", fence_by_draining(guest)),
                    mock.patch.object(interactive_steps, "assert_iterm2_pointer_results"),
                ):
                    interactive_steps.run_pointer_steps(
                        guest, guest, mock.Mock(tmux_mode=None), geometry, MODIFIERS, 1.0
                    )
                # left_click, left_drag, shift_click, alt_click, cmd_click, alt_drag, ctrl_click, double_click.
                self.assertEqual(
                    guest.flags_at_each_left_up,
                    [0, 0, 0x20000, 0x80000, 0x100000, 0x80000, 0x40000, 0, 0],
                )
                self.assertEqual(guest.flags, 0)

    def test_matrix_selection_drag_keeps_both_modifiers_until_the_button_is_up(self) -> None:
        for keyboard_lag, pointer_lag in self.device_lags:
            with self.subTest(keyboard_lag=keyboard_lag, pointer_lag=pointer_lag):
                guest = LaggingGuest(keyboard_lag, pointer_lag)
                guest.write_guest_clipboard = mock.Mock()
                guest.read_guest_clipboard = mock.Mock(return_value="")
                context = mock.Mock(vm=guest, vnc=guest, timeout_seconds=1.0)
                with mock.patch.object(matrix_probes, "run_fenced_vnc_step", fence_by_draining(guest)):
                    matrix_probes._measure_single_selection_drag(
                        context, mock.Mock(), (10, 10), (90, 10), "option_command", ("meta", "alt"), MODIFIERS
                    )
                self.assertEqual(guest.flags_at_each_left_up, [0x180000])
                self.assertEqual(guest.flags, 0)

    def test_modifier_is_released_when_the_guest_never_reports_it(self) -> None:
        from driver.pointer_gesture import run_pointer_gesture

        guest = LaggingGuest(keyboard_lag=1000, pointer_lag=1)
        with self.assertRaisesRegex(DriverRuntimeError, "modifier"):
            run_pointer_gesture(guest, guest, ["move", "5", "5", "click", "1"], ("alt",), MODIFIERS, 0.05)
        guest.drain()
        self.assertEqual(guest.flags_at_each_left_up, [])
        self.assertEqual(guest.flags, 0)


if __name__ == "__main__":
    unittest.main()
