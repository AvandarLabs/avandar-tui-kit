"""The fixed mouse_lab gesture behind each scenario, driven through LabInput."""
from __future__ import annotations

from driver.iterm_window import has_popup_menu_window, query_iterm_windows
from driver.mouse_scenarios.lab_input import (
    build_lab_key_tokens,
    build_lab_wheel_tokens,
    records_before_mouse_event,
    wait_for_guest_modifiers,
)
from driver.mouse_scenarios.require import require
from driver.vnc_input import (
    CG_FLAG_COMMAND,
    CG_FLAG_CONTROL,
    CG_FLAG_OPTION,
    CG_FLAG_SHIFT,
    build_click_tokens,
    build_drag_tokens,
    build_modifier_down_tokens,
    build_modifier_up_tokens,
)
from driver.wait_helpers import poll_until

# The keys of the keyboard-only selection scenario, x13.
KEYBOARD_SELECTION_KEYS = [
    'tab', 'tab', 's', 'g', 'j', 'j', 'j', 'home', 'v', 'l', 'v',
    'V', 'j', 'V', 'g', 'j', 'j', 'j', 'home', 'W', 'y',
]


def _history_drag(driver):
    start = len(driver.records())
    right = driver.area('right')
    require(right['height'] < 31, 'History endpoint must exceed viewport.')
    driver.send(['move', *map(str, driver.point('right'))])
    driver.observed(['mousedown', '1'], 'Down(Left)')
    try:
        edge_point = driver.point('right', right['width'] - 1, right['height'])
        driver.observed(['move', *map(str, edge_point)], 'Drag(Left)')
        poll_until(
            lambda: next(
                (
                    record
                    for record in driver.records()[start:]
                    if record.get('kind') == 'selection'
                    and record.get('selection')
                    and record['selection']['range']['end']['line'] >= 30
                ),
                None,
            ),
            driver.context.timeout_seconds,
            'history selection reaches row 030',
        )
    finally:
        driver.observed(['mouseup', '1'], 'Up(Left)')
    records = driver.records()[start:]
    driver.key('f2')
    return {'history': records}


def _wheel_during_drag(driver):
    driver.send(['move', *map(str, driver.point('left'))])
    driver.observed(['mousedown', '1'], 'Down(Left)')
    try:
        driver.observed(['move', *map(str, driver.point('left', 4, 2))], 'Drag(Left)')
        before = next(
            record['selection']['range']['end']
            for record in reversed(driver.records())
            if record.get('kind') == 'selection' and record['selection']
        )
        start = len(driver.records())
        # F2 would clear selection, so the release closes the wheel window instead:
        # the lab logs events in order, so every wheel record precedes Up(Left).
        driver.observed(build_lab_wheel_tokens(*driver.point('left', 4, 2), 'down'), 'ScrollDown')
    finally:
        driver.observed(['mouseup', '1'], 'Up(Left)')
    return {
        'beforeEnd': before,
        'wheel': records_before_mouse_event(driver.records()[start:], 'Up(Left)'),
    }


def _native_selection(driver, modifiers, rectangle):
    context = driver.context
    context.vm.write_guest_clipboard('TUIKIT_UNTOUCHED')
    start = len(driver.records())
    start_point = driver.point('left')
    end_point = driver.point('left', 3, 2) if rectangle else driver.point('left', 5, 0)
    # Native selection uses cell boundaries rather than the inclusive app endpoint.
    offset = round(driver.geometry.cell_width_pt * driver.geometry.backing_scale / 4)
    start_point = (start_point[0] - offset, start_point[1])
    end_point = (end_point[0] - offset, end_point[1])
    try:
        driver.send(build_modifier_down_tokens(modifiers))
        wait_for_guest_modifiers(context, CG_FLAG_OPTION | (CG_FLAG_COMMAND if rectangle else 0))
        driver.send(build_drag_tokens(start_point, end_point, steps=2))
        clipboard = poll_until(
            lambda: (text if (text := context.vm.read_guest_clipboard()) != 'TUIKIT_UNTOUCHED' else None),
            context.timeout_seconds,
            'native selection guest clipboard update',
        )
    finally:
        driver.send(build_modifier_up_tokens(modifiers))
    records = driver.step(lambda: None)
    return {'clipboard': clipboard, 'records': driver.records()[start:], 'fenceRecords': records}


def wait_for_control_modifier(context):
    """Waits on CoreGraphics Control state before synthesizing a context click."""
    wait_for_guest_modifiers(context, CG_FLAG_CONTROL)


def _context_click(driver, target, button, control_key=None):
    def action():
        try:
            if control_key:
                driver.send(['keydown', control_key])
                wait_for_control_modifier(driver.context)
            driver.send(build_click_tokens(*driver.point(target), button=button))
            poll_until(
                lambda: True if has_popup_menu_window(query_iterm_windows(driver.context.vm)) else None,
                driver.context.timeout_seconds,
                'iTerm2 context menu window',
            )
        finally:
            if control_key:
                driver.send(['keyup', control_key])

    return driver.step(action, True)


def _hover_gesture(driver):
    def hover_across(target):
        return driver.step(lambda: driver.send([
            'move', *map(str, driver.point(target, 2, 1)),
            'move', *map(str, driver.point(target, 6, 1)),
        ]))

    hover = hover_across('left')
    modes = driver.key('m')
    return {'hover': hover, 'paneModes': modes, 'passHover': hover_across('right')}


def _pane_mouse_gesture(driver):
    driver.key('m')
    click = driver.click('right', 2, 2)
    driver.key('m')
    drag = driver.drag('right', (2, 2), (6, 4))
    return {'click': click, 'drag': drag, 'wheel': driver.wheel('right', 'down')}


def _modifier_gesture(driver, variant):
    modifiers = driver.context.vnc.calibrate_modifiers(driver.context.vm)
    if variant in ['option', 'option_command']:
        keys = (modifiers.option_key,) + ((modifiers.command_key,) if variant == 'option_command' else ())
        return {variant: _native_selection(driver, keys, variant == 'option_command')}
    driver.key('m')
    key = modifiers.shift_key if variant == 'shift' else modifiers.command_key
    mask = CG_FLAG_SHIFT if variant == 'shift' else CG_FLAG_COMMAND
    is_motion_awaited = not (variant == 'command' and driver.context.tmux_mode)
    return {variant: driver.drag('right', (0, 0), (4, 0), (key,), mask, wait_for_motion=is_motion_awaited)}


def _alternate_screen_wheel_gesture(driver):
    driver.key('a')
    return {'wheel': driver.wheel('right', 'down')}


def _keyboard_selection_gesture(driver):
    def send_keys():
        for key in KEYBOARD_SELECTION_KEYS:
            driver.send(build_lab_key_tokens(key))

    return {'keyboard': driver.step(send_keys)}


def _context_menu_gesture(driver):
    control_key = driver.context.vnc.calibrate_modifiers(driver.context.vm).ctrl_key
    return {
        'right': _context_click(driver, 'left', 3),
        'control': _context_click(driver, 'right', 1, control_key),
    }


def run_gesture(driver, scenario, variant=None):
    """Executes the fixed laboratory fixture for a scenario and modifier variant.

    Returns each step's fenced records by name, for `assert_gesture` to check.
    """
    gestures = {
        'x3': lambda: _hover_gesture(driver),
        'x4': lambda: {target: driver.click(target) for target in ['left', 'right', 'tab', 'divider']},
        'x5': lambda: {'drag': driver.drag('left', (0, 0), (4, 2))},
        'x6': lambda: {
            'word': driver.click('left', 2, 3, click_count=2),
            'line': driver.click('left', 0, 5, click_count=3),
        },
        'x7': lambda: _history_drag(driver),
        'x8': lambda: {'left': driver.wheel('left', 'down'), 'right': driver.wheel('right', 'up')},
        'x9': lambda: _wheel_during_drag(driver),
        'x10': lambda: _pane_mouse_gesture(driver),
        'x11': lambda: _modifier_gesture(driver, variant),
        'x12': lambda: _alternate_screen_wheel_gesture(driver),
        'x13': lambda: _keyboard_selection_gesture(driver),
        'x14': lambda: _context_menu_gesture(driver),
    }
    gesture = gestures.get(scenario)
    return gesture() if gesture else {}


def prime_lab_input(driver):
    """Consumes the initial selection observation as well as its single F2 fence."""
    driver.key('f2')
    poll_until(
        lambda: True if any(record.get('kind') == 'selection' for record in driver.records()) else None,
        driver.context.timeout_seconds,
        'initial laboratory selection baseline',
    )
