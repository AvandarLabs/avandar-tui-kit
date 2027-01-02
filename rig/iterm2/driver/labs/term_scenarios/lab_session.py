"""One running terminal laboratory: its input, its log and its screen."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from typing import TYPE_CHECKING

from driver.cli_args import DriverRuntimeError
from driver.interactive_steps import ensure_iterm_window_focused
from driver.iterm_window import GuestItermSession, query_frontmost_app_name
from driver.labs.support import read_tmux_buffer, read_tmux_rows
from driver.vnc_input import (
    WindowGeometry,
    build_chord_tokens,
    build_click_tokens,
    cell_center_to_vnc_pixels,
    outside_focus_point_vnc_pixels,
)
from driver.wait_helpers import poll_until, read_complete_jsonl_records

if TYPE_CHECKING:
    from driver.scenarios.runtime_context import ScenarioRuntimeContext

# The key names of a scenario step, as the VNC client spells them.
NAMED_KEYS = {"Enter": "enter", "Escape": "esc", "F2": "f2"}
# On the guest's clipboard before each run, to see whether a run changed it.
UNTOUCHED_CLIPBOARD = "TUIKIT_UNTOUCHED"


def matches_pattern(value: object, pattern: object) -> bool:
    """Checks whether `value` has every field of `pattern`, at any depth."""
    if not isinstance(pattern, Mapping):
        return value == pattern
    return isinstance(value, Mapping) and all(
        matches_pattern(value.get(key), expected) for key, expected in pattern.items()
    )


def is_shown(rows: list[str] | None, frame_rows: list[str] | None, text: str | None) -> bool:
    """Checks for the whole last frame, or one text. Rows that cannot be read show it.

    `is_frame_shown` and `LabSession.look_at_text` judge a look with it.
    """
    if rows is None:
        return True
    trimmed_rows = [row.rstrip() for row in rows]
    if text is not None:
        return any(text in row for row in trimmed_rows)
    if frame_rows is None:
        return True
    if len(frame_rows) == 1:
        return frame_rows[0] in trimmed_rows
    # A prompt is one row somewhere on the screen, and a frame is all of it.
    missing_rows = [""] * (len(frame_rows) - len(trimmed_rows))
    return trimmed_rows + missing_rows == frame_rows


def list_records_after_switch(records: list[dict[str, object]],
                              switch_number: int) -> list[dict[str, object]]:
    """The records after the paste switch of that number, from 1, and none before it happened.

    `is_frame_shown` uses it to pass over frames drawn before a switch.
    """
    switches = [index for index, record in enumerate(records)
                if record["kind"] == "terminal_state" and record.get("phase") == "paste-switched"]
    return records[switches[switch_number - 1] + 1:] if len(switches) >= switch_number else []


def is_frame_shown(rows: list[str] | None, records: list[dict[str, object]],
                   drawn_for: Mapping[str, object] | None) -> bool:
    """The rule of `isFrameShown` in the shared checks, for `LabSession.look_at_frame`."""
    if drawn_for is not None and "paste_switch" in drawn_for:
        records = list_records_after_switch(records, drawn_for["paste_switch"])  # type: ignore[arg-type]
    frames = [record for record in records if record["kind"] == "frame"]
    if drawn_for is not None:
        event_marker = f"last event: {drawn_for['last_event']}"
        first_frame_index = next((index for index, frame in enumerate(frames)
                                  if (not drawn_for.get("is_repaint") or frame["is_repaint"])
                                  and any(event_marker in row for row in frame["rows"])), len(frames))  # type: ignore[union-attr]
        frames = frames[first_frame_index:]
    return any(is_shown(rows, frame["rows"], None) for frame in frames)  # type: ignore[arg-type]


class LabSession:
    """Does what a run's steps say, and keeps each look at the screen by name."""

    def __init__(
        self, context: ScenarioRuntimeContext, session: GuestItermSession, geometry: WindowGeometry
    ) -> None:
        self.context, self.session, self.geometry = context, session, geometry
        self.looks: dict[str, dict[str, object]] = {}

    def read_records(self) -> list[dict[str, object]]:
        """Returns every whole record the lab has logged."""
        return read_complete_jsonl_records(self.session.host_log_path)

    def wait_for_record(self, pattern: Mapping[str, object], num_skipped: int) -> dict[str, object]:
        """Waits for a record like `pattern` after the first `num_skipped`."""

        def find() -> dict[str, object] | None:
            new_records = self.read_records()[num_skipped:]
            record = next((record for record in new_records if matches_pattern(record, pattern)), None)
            if record is None and self.session.host_exit_path.is_file():
                raise DriverRuntimeError(f"The lab ended before {dict(pattern)}.", "Inspect the archived lab log.")
            return record

        return poll_until(find, self.context.timeout_seconds, f"a record like {dict(pattern)}")

    def look_at_frame(
        self, name: str, drawn_for: Mapping[str, object] | None, *,
        clipboards: Mapping[str, str | None] | None = None,
    ) -> None:
        """Waits until a frame the step may show is on the screen, and each clipboard
        named has its text, and fails if that never is so."""

        def is_expected(rows: list[str] | None) -> bool:
            return is_frame_shown(rows, self.read_records(), drawn_for)

        self._look(name, is_expected, clipboards=clipboards)
        saved = self.looks[name]
        if not is_expected(saved["rows"]) or (clipboards is not None and saved.get("clipboards") != clipboards):  # type: ignore[arg-type]
            reason = f"The look '{name}' never saw what it waited for, with the rows {saved['rows']}."
            raise DriverRuntimeError(reason, "Inspect the archived lab log and the VM screenshot.")

    def look_at_text(self, name: str, text: str | None) -> None:
        """Waits until `text` is on the screen, and keeps what is seen."""
        self._look(name, lambda rows: is_shown(rows, None, text))

    def _read_clipboard(self, name: str) -> str | None:
        """Returns what the `tmux` or `system` clipboard holds, or None when no run changed it."""
        if name == "tmux":
            return read_tmux_buffer(self.context.vm, self.session)
        text = self.context.vm.read_guest_clipboard()
        return None if text == UNTOUCHED_CLIPBOARD else text

    def _look(
        self, name: str, is_expected: Callable[[list[str] | None], bool], *,
        clipboards: Mapping[str, str | None] | None = None,
    ) -> None:
        """Keeps the last look either way."""
        last_error: DriverRuntimeError | None = None

        def read_when_shown() -> bool | None:
            nonlocal last_error
            try:
                rows = read_tmux_rows(self.context.vm, self.session)
                seen = None if clipboards is None else {name: self._read_clipboard(name) for name in clipboards}
            except DriverRuntimeError as read_error:
                # No screen to capture: look again. A run with no 'ready' record is first looked at after 'supervised'.
                last_error = read_error
                return None
            self.looks[name] = {"rows": rows, "terminalState": None, "paneFlags": None}
            if clipboards is not None:
                self.looks[name]["clipboards"] = seen
            return (is_expected(rows) and seen == clipboards) or None

        try:
            poll_until(read_when_shown, self.context.timeout_seconds, f"the screen of '{name}'")
        except DriverRuntimeError as timeout_error:
            # The checks say what is missing, with the rows at hand.
            if name in self.looks:
                return
            if last_error is None:
                raise
            raise DriverRuntimeError(
                f"{timeout_error.message} Last error: {last_error.message}", last_error.recovery_hint
            ) from last_error

    def take_step(self, step: Mapping[str, object]) -> None:
        """Does one step, and waits for the record it leads to."""
        if step["action"] == "look":
            self.look_at_frame(str(step["value"]), step.get("drawn_for"),  # type: ignore[arg-type]
                               clipboards=step.get("clipboards"))  # type: ignore[arg-type]
            return
        num_records = len(self.read_records())
        getattr(self, f"_{str(step['action']).replace('-', '_')}")(step.get("value"))
        if step.get("until"):
            self.wait_for_record(step["until"], num_records)  # type: ignore[arg-type]

    def _press(self, key: str) -> None:
        modifiers = self.context.vnc.calibrate_modifiers(self.context.vm)
        shift_key = modifiers.shift_key
        if key == "Shift+Enter":
            tokens = build_chord_tokens("enter", (shift_key,))
        elif key == "Control+q":
            tokens = build_chord_tokens("q", (modifiers.ctrl_key,))
        elif len(key) == 1 and key.isupper():
            tokens = build_chord_tokens(key.lower(), (shift_key,))
        elif key == "!":
            # The VNC server maps the symbol to the key without its Shift.
            tokens = build_chord_tokens("1", (shift_key,))
        else:
            tokens = ["key", NAMED_KEYS.get(key, key)]
        self.context.vnc.run_tokens(tokens)

    def _type(self, keys: str) -> None:
        self.context.vnc.run_tokens([token for key in keys for token in ("key", key)])

    def _hold_background(self, _milliseconds: int) -> None:
        """Does nothing: iTerm2 answers when it likes, so live iTerm2 only checks
        that keys typed after a question arrive in order, not typing during the wait."""

    def _paste(self, text: str) -> None:
        command_key = self.context.vnc.calibrate_modifiers(self.context.vm).command_key
        self.context.vm.write_guest_clipboard(text)
        self.context.vnc.run_tokens(build_chord_tokens("v", (command_key,)))

    def _click(self, cell: Mapping[str, int]) -> None:
        pixels = cell_center_to_vnc_pixels(self.geometry, cell["column"], cell["row"])
        self.context.vnc.run_tokens(build_click_tokens(*pixels))

    def _blur(self, _value: object) -> None:
        self.context.vnc.run_tokens(build_click_tokens(*outside_focus_point_vnc_pixels(self.geometry)))
        poll_until(
            lambda: query_frontmost_app_name(self.context.vm) != "iTerm2" or None,
            self.context.timeout_seconds,
            "another app in front of iTerm2",
        )

    def _focus(self, _value: object) -> None:
        ensure_iterm_window_focused(
            self.context.vm, self.context.vnc, self.geometry, self.context.timeout_seconds
        )
