"""Pointer and key input for the mouse lab, aimed at logged cells and fenced by F2."""
from __future__ import annotations

from driver.iterm_window import dismiss_popup_menus_if_any
from driver.mouse_scenarios.require import require
from driver.pointer_gesture import wait_for_guest_modifier_flags
from driver.vnc_input import (
    build_chord_tokens,
    build_click_tokens,
    build_modifier_down_tokens,
    build_modifier_up_tokens,
    cell_center_to_vnc_pixels,
)
from driver.wait_helpers import poll_until, read_complete_jsonl_records


def lab_step(context, session, action, dismiss_menu=False):
    """Runs an input step and waits for the lab's own F2 event followed by its report.

    Returns the records the lab logged before that F2 event, so each step's
    evidence is exactly what its action caused.
    """
    start = len(read_complete_jsonl_records(session.host_log_path))
    action()
    if dismiss_menu:
        dismiss_popup_menus_if_any(context.vm, context.vnc, context.timeout_seconds)
    context.vnc.send_fence_key()

    def ready():
        trailing = read_complete_jsonl_records(session.host_log_path)[start:]
        for record_index, record in enumerate(trailing):
            event = record.get('event', {})
            is_fence = (
                event.get('kind') == 'Key'
                and event.get('code') == 'F(2)'
                and event.get('key_kind') != 'Release'
            )
            if is_fence and any(record.get('kind') == 'report' for record in trailing[record_index + 1:]):
                return trailing[:record_index]
        require(not session.host_exit_path.is_file(), 'Lab exited before F2 fence.')
        return None

    # A fence can legitimately contain zero preceding records.
    def fenced():
        result = ready()
        return (result,) if result is not None else None

    result = poll_until(fenced, context.timeout_seconds, 'mouse lab F2 event and report')
    return result[0]


def build_lab_wheel_tokens(x, y, direction):
    """Maps semantic direction to standard RFB wheel buttons: 4 up, 5 down.

    `driver.vnc_input.build_wheel_tokens` deliberately maps the other way,
    because its interactive baselines run with natural scrolling on, where
    button 4 arrives as a scroll down. The lab asserts both preferences, so it
    sends the RFB buttons as defined and computes the expected direction.
    """
    require(direction in ('up', 'down'), 'Unsupported laboratory wheel direction.')
    return ['move', str(x), str(y), 'click', '4' if direction == 'up' else '5']


def final_click_records(records):
    """Scopes a multi-click assertion to the final press/release gesture."""
    last_press_index = max(
        record_index
        for record_index, record in enumerate(records)
        if record.get('event', {}).get('mouse_kind') == 'Down(Left)'
    )
    return records[last_press_index:]


def build_lab_key_tokens(key):
    """Adds physical Shift for symbols the VNC server maps to unshifted keycodes."""
    if key == '!':
        return build_chord_tokens('1', ('shift',))
    if len(key) == 1 and key.isupper():
        return build_chord_tokens(key.lower(), ('shift',))
    return ['key', key]


def records_before_mouse_event(records, kind):
    """Returns records written before the first logged mouse event of `kind`."""
    end = next(
        (
            record_index
            for record_index, record in enumerate(records)
            if record.get('event', {}).get('mouse_kind') == kind
        ),
        len(records),
    )
    return records[:end]


def wait_for_guest_modifiers(context, mask):
    """Waits until CoreGraphics confirms every modifier used by a gesture."""
    wait_for_guest_modifier_flags(context.vm, mask, context.timeout_seconds)


class LabInput:
    """Maps logged content cells through guest window geometry to VNC input.

    Each scenario's gesture drives the lab through one of these, so every
    pointer position comes from the lab's own logged layout.
    """

    def __init__(self, context, session, geometry):
        self.context, self.session, self.geometry = context, session, geometry
        self.wheel_inputs = []

    def records(self):
        """Reads complete, flushed native lab records."""
        return read_complete_jsonl_records(self.session.host_log_path)

    def area(self, target):
        """Returns the target's rectangle from the most recently logged layout."""
        layout = next(record for record in reversed(self.records()) if record['kind'] == 'layout')
        return next(rectangle for rectangle in layout['areas'] if rectangle['target'] == target)

    def point(self, target, column=0, row=0):
        """Maps a target-relative logged cell to guest framebuffer coordinates."""
        area = self.area(target)
        return cell_center_to_vnc_pixels(self.geometry, area['x'] + column, area['y'] + row)

    def send(self, tokens):
        """Sends input without changing the laboratory's semantic log window."""
        self.context.vnc.run_tokens(tokens)

    def step(self, action, dismiss_menu=False):
        """Returns a FIFO-fenced native record window for an action."""
        return lab_step(self.context, self.session, action, dismiss_menu)

    def key(self, key):
        """Sends a physical key and waits for its logged report fence."""
        if key == 'f2':
            return self.step(lambda: None)
        return self.step(lambda: self.send(build_lab_key_tokens(key)))

    def observed(self, tokens, kind):
        """Waits on actual mouse processing while retaining held input state."""
        start = len(self.records())
        self.send(tokens)

        def arrived():
            trailing = self.records()[start:]
            for record_index, record in enumerate(trailing):
                is_kind = record.get('event', {}).get('mouse_kind') == kind
                has_report = any(
                    trailing_record.get('kind') == 'report'
                    for trailing_record in trailing[record_index + 1:]
                )
                if is_kind and has_report:
                    return trailing
            return None

        return poll_until(arrived, self.context.timeout_seconds, f'mouse lab {kind} and report')

    def click(self, target, column=0, row=0, click_count=1):
        """Clicks a logged content cell and scopes repeated clicks to the last."""
        point = self.point(target, column, row)
        records = self.step(
            lambda: self.observed(build_click_tokens(*point, click_count=click_count), 'Up(Left)')
        )
        return final_click_records(records) if click_count > 1 else records

    def drag(self, target, start, end, modifiers=(), modifier_mask=0, wait_for_motion=True):
        """Drags while awaiting each application event on one VNC connection."""
        start_point, end_point = self.point(target, *start), self.point(target, *end)

        def action():
            try:
                self.send(['move', *map(str, start_point), *build_modifier_down_tokens(modifiers)])
                if modifier_mask:
                    wait_for_guest_modifiers(self.context, modifier_mask)
                self.observed(['mousedown', '1'], 'Down(Left)')
                if wait_for_motion:
                    self.observed(['move', *map(str, end_point)], 'Drag(Left)')
                else:
                    self.send(['move', *map(str, end_point)])
                self.observed(['mouseup', '1'], 'Up(Left)')
            finally:
                if modifiers:
                    self.send(build_modifier_up_tokens(modifiers))

        return self.step(action)

    def wheel(self, target, direction, column=2, row=2):
        """Delivers one wheel pulse and waits for its decoded mouse event."""
        tokens = build_lab_wheel_tokens(*self.point(target, column, row), direction)
        self.wheel_inputs.append({'target': target, 'direction': direction, 'vncButton': int(tokens[-1])})
        is_reported_down = (direction == 'down') != self.context.is_natural_scrolling
        kind = 'ScrollDown' if is_reported_down else 'ScrollUp'
        return self.step(lambda: self.observed(tokens, kind))
