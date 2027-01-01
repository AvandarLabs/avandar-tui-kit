"""Pure checks of what the mouse lab logged, independent of VM IO.

The session runner calls `assert_lifecycle`, `assert_exit_snapshot` and
`assert_gesture` on the records each scenario collects.
"""
from __future__ import annotations

from driver.mouse_scenarios.require import require

# The DEC private modes the lab queries with --query-modes.
QUERY_MODES = (9, 1000, 1002, 1003, 1005, 1006, 1015, 1016)

# The exact bytes the lab logs for mouse setup on macOS.
SETUP = '\x1b[?1000h\x1b[?1002h\x1b[?1006h'

# The exact bytes the lab logs for mouse teardown on macOS.
TEARDOWN = '\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l'


def outcomes(records, kind):
    """Returns semantic outcomes of the requested kind from native reports."""
    return [
        record['outcome']
        for record in records
        if record.get('kind') == 'report' and record['outcome']['kind'] == kind
    ]


def mouse_events(records):
    """Returns decoded crossterm mouse events from the lab schema."""
    return [
        record['event']
        for record in records
        if record.get('kind') == 'event' and record['event']['kind'] == 'Mouse'
    ]


def check_copy(records, target, text):
    """Requires one exact copy outcome, including its owning surface."""
    expected = [{'kind': 'Copy', 'target': target, 'text': text}]
    require(
        outcomes(records, 'Copy') == expected,
        f'Expected exact Copy {expected}, got {outcomes(records, "Copy")}.',
    )


def check_forward(records, sequences):
    """Requires exact ordered pane-relative mouse or arrow bytes."""
    expected = [
        {'kind': 'Forward', 'target': 'right', 'bytes': list(sequence.encode())}
        for sequence in sequences
    ]
    require(
        outcomes(records, 'Forward') == expected,
        f'Unexpected pane forwarding: {outcomes(records, "Forward")}, expected {expected}.',
    )


def check_hover(records):
    """Rejects input, selection changes, forwarding, and redraw from bare hover."""
    require(not mouse_events(records), 'Drag tracking must not report bare hover.')
    require(
        not any(record.get('kind') == 'selection' for record in records),
        'Hover changed selection.',
    )
    for record in [record for record in records if record.get('kind') == 'report']:
        require(
            record['outcome']['kind'] == 'Ignored'
            and record['pressed_target'] is None
            and record['is_redraw_due'] is False,
            'Hover acted or requested redraw.',
        )


def assert_lifecycle(records, query_modes, is_panic=False):
    """Checks exact mode bytes plus actual mode observations when queries are enabled."""
    for phase, sequence in [('setup', SETUP), ('teardown', TEARDOWN)]:
        observed = [
            record['bytes']
            for record in records
            if record.get('kind') == 'sequence' and record.get('label') == phase
        ]
        require(observed == [list(sequence.encode())], f'Missing or wrong {phase} sequence.')
        if not query_modes or (is_panic and phase == "teardown"):
            continue
        replies = [
            record
            for record in records
            if record.get('kind') == 'mode_reply' and record['phase'] == phase
        ]
        require(
            len(replies) == 8 and {record['mode'] for record in replies} == set(QUERY_MODES),
            f'Missing {phase} mode observations.',
        )
        for reply in replies:
            _check_mode_reply(phase, reply)


def _check_mode_reply(phase, reply):
    require(
        not reply['is_absent'] and reply['state'] in [0, 1, 2, 3, 4],
        f'Unanswered iTerm2 mode {reply}.',
    )
    if reply['mode'] in [1000, 1002, 1003, 1006]:
        expected = 1 if phase == 'setup' and reply['mode'] in [1002, 1006] else 2
        require(reply['state'] == expected, f'Wrong {phase} mode {reply}.')
    else:
        require(reply['state'] in [0, 2, 4], f'Inactive mouse encoding remains enabled: {reply}.')


def assert_exit_snapshot(state):
    """Requires real reset replies, never a default state inferred from silence."""
    require(
        state['mouseTrackingMode'] == 'none' and not state['sgrMouseMode'],
        'Wrapper PTY tracking was not reset on exit.',
    )
    require(
        all(state['rawModeStates'].get(str(mode)) == 2 for mode in [1000, 1002, 1003, 1006]),
        'Missing or enabled post-exit mouse mode replies.',
    )


def assert_gesture(scenario, steps, tmux_version=None, is_natural_scrolling=False):
    """Checks the scenario's semantic evidence, independent of VM IO."""
    if int(scenario[1:]) >= 10:
        return _assert_pane_gesture(scenario, steps, tmux_version)
    if scenario == 'x3':
        _assert_hover_gesture(steps)
    elif scenario == 'x4':
        _assert_target_ownership(steps)
    elif scenario == 'x5':
        check_copy(steps['drag'], 'left', 'alpha\nbeta\ngamma')
    elif scenario == 'x6':
        check_copy(steps['word'], 'left', 'file.rs:12')
        check_copy(steps['line'], 'left', 'soft wrap over three rows')
    elif scenario == 'x7':
        _assert_history_selection(steps['history'])
    elif scenario == 'x8':
        _assert_wheel_steps(steps, is_natural_scrolling)
    elif scenario == 'x9':
        _assert_wheel_during_drag(steps)
    return None


def _assert_hover_gesture(steps):
    check_hover(steps['hover'])
    check_hover(steps['passHover'])
    require(
        any(
            record.get('label') == 'pane_modes'
            and record.get('destination') == 'parser'
            and '\x1b[?1000h\x1b[?1006h' in bytes(record['bytes']).decode()
            for record in steps['paneModes']
        ),
        'Missing pane pass-through mode request.',
    )


def _assert_target_ownership(steps):
    for target in ['left', 'right', 'tab', 'divider']:
        presses = [
            record['outcome']
            for record in steps[target]
            if record.get('kind') == 'report' and record['outcome']['kind'] in ['Pressed', 'Clicked']
        ]
        observed = [
            (record['kind'], record['target'], record['press']['button'], record['press']['modifiers'])
            for record in presses
        ]
        expected = [
            (outcome_kind, target, 'Left', 'KeyModifiers(0x0)')
            for outcome_kind in ['Pressed', 'Clicked']
        ]
        require(observed == expected, f'Wrong target ownership for {target}.')


def _assert_history_selection(records):
    require(any(record.get('kind') == 'tick' for record in records), 'Missing edge-scroll tick.')
    selection = next(
        (
            record['selection']
            for record in reversed(records)
            if record.get('kind') == 'selection' and record['selection']
        ),
        None,
    )
    require(
        selection
        and selection['target'] == 'right'
        and selection['range']['start']['line'] == 0
        and 30 <= selection['range']['end']['line'] < 100,
        'History selection failed to reach offscreen row 030.',
    )
    text = '\n'.join(
        f'right history {record_index:03} 界'
        for record_index in range(selection['range']['end']['line'] + 1)
    )
    check_copy(records, 'right', text)


def _assert_wheel_steps(steps, is_natural_scrolling):
    direction_sign = -1 if is_natural_scrolling else 1
    for name, target, rows in [('left', 'left', 3 * direction_sign), ('right', 'right', -3 * direction_sign)]:
        wheels = outcomes(steps[name], 'Wheel')
        require(
            [(record['target'], record['rows'], record['columns']) for record in wheels] == [(target, rows, 0)],
            f'Wrong signed wheel step {name}: {wheels}.',
        )


def _assert_wheel_during_drag(steps):
    require(
        not outcomes(steps['wheel'], 'Wheel') and outcomes(steps['wheel'], 'Consumed'),
        'Wheel during drag escaped selection.',
    )
    selection = next(
        record['selection']
        for record in reversed(steps['wheel'])
        if record.get('kind') == 'selection'
    )
    require(
        selection['target'] == 'left'
        and selection['range']['end'] == {'line': 5, 'column': 4}
        and selection['range']['end'] != steps['beforeEnd'],
        'Wheel failed to move selection endpoint.',
    )


def _assert_pane_gesture(scenario, steps, tmux_version):
    if scenario == 'x10':
        check_forward(steps['click'], ['\x1b[<0;3;3M', '\x1b[<0;3;3m'])
        check_forward(steps['drag'], ['\x1b[<0;3;3M', '\x1b[<32;7;5M', '\x1b[<0;7;5m'])
        check_forward(steps['wheel'], ['\x1b[<65;3;3M'])
    elif scenario == 'x11':
        _assert_modifier_gesture(steps, tmux_version)
    elif scenario == 'x12':
        check_forward(steps['wheel'], ['\x1b[B\x1b[B\x1b[B'])
    elif scenario == 'x13':
        check_copy(steps['keyboard'], 'left', 'file.rs:12')
        require(not mouse_events(steps['keyboard']), 'Keyboard-only scenario received mouse input.')
    elif scenario == 'x14':
        for label in ['right', 'control']:
            require(not mouse_events(steps[label]), f'Default iTerm2 {label} context menu reached app.')
            require(
                not any(outcomes(steps[label], kind) for kind in ['Pressed', 'Clicked', 'Copy', 'Forward']),
                f'Context click {label} acted in app.',
            )


def _assert_modifier_gesture(steps, tmux_version):
    for label, modifiers in [('shift', 'KeyModifiers(SHIFT)'), ('command', 'KeyModifiers(ALT)')]:
        _assert_app_modifier_drag(steps[label], label, modifiers, tmux_version)
    for label, text in [('option', 'alpha'), ('option_command', 'alp\nbet\ngam')]:
        native = steps[label]
        require(
            native['clipboard'] == text,
            f'Wrong native {label} selection: {native["clipboard"]!r}, expected {text!r}.',
        )
        require(
            not mouse_events(native['records'])
            and not outcomes(native['records'], 'Copy')
            and not outcomes(native['records'], 'Forward')
            and not any(
                record.get('kind') == 'selection' and record.get('selection')
                for record in native['records']
            ),
            f'Native {label} reached app.',
        )


def _assert_app_modifier_drag(records, label, modifiers, tmux_version):
    events = mouse_events(records)
    has_tmux38_motion_filter = label == 'command' and tmux_version == 'tmux 3.8'
    kinds = (
        ['Down(Left)', 'Up(Left)']
        if has_tmux38_motion_filter
        else ['Down(Left)', 'Drag(Left)', 'Up(Left)']
    )
    require(
        [event['mouse_kind'] for event in events] == kinds
        and all(event['modifiers'] == modifiers for event in events),
        f'Wrong {label} app mouse routing: {events}.',
    )
    require(not outcomes(records, 'Forward'), f'{label} forwarded to pane.')
    if has_tmux38_motion_filter:
        require(not outcomes(records, 'Copy'), 'tmux 3.8 Command gesture must not invent a copied drag.')
        _assert_filtered_command_selection(records)
    else:
        check_copy(records, 'right', 'right')


def _assert_filtered_command_selection(records):
    selections = [
        record['selection']
        for record in records
        if record.get('kind') == 'selection' and record.get('selection') is not None
    ]
    require(bool(selections), 'Filtered Command gesture must observe a right-target Pressed selection.')
    for selection in selections:
        content_range = selection.get('range', {})
        require(
            selection.get('target') == 'right'
            and selection.get('stage') == 'Pressed'
            and content_range.get('start') is not None
            and content_range.get('start') == content_range.get('end'),
            'Filtered Command motion must leave only a right-target zero-length Pressed selection.',
        )
