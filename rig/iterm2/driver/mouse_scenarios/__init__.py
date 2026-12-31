"""Condition-driven mouse lab scenarios in the prepared macOS VM.

The lab schema deliberately stays native. F2 is a FIFO fence, ! requests the
lab panic, and q exits. Probe-specific event readers and F12 are not used.
`run_mouse_scenario` is the entry point the lab module calls; the
submodules hold the bridge, the input, the gestures and the checks.
"""
from __future__ import annotations

import dataclasses
import json
import shutil
import sys
from typing import TYPE_CHECKING

from driver.interactive_steps import ensure_iterm_window_focused, wait_for_session_exit_and_teardown
from driver.iterm_window import (
    SessionLaunchSpec,
    launch_iterm_session,
    resolve_session_geometry,
)
from driver.iterm_window.guest_defaults import set_guest_natural_scrolling
from driver.mouse_scenarios.evidence import assert_exit_snapshot, assert_gesture, assert_lifecycle
from driver.mouse_scenarios.gestures import prime_lab_input, run_gesture
from driver.mouse_scenarios.lab_input import LabInput, build_lab_key_tokens
from driver.mouse_scenarios.require import require
from driver.mouse_scenarios.vnc_bridge import PersistentLabVnc
from driver.wait_helpers import wait_for_probe_ready

if TYPE_CHECKING:
    from driver.scenarios import ScenarioRuntimeContext


def _launch_lab_session(context, scenario, variant):
    label = context.next_session_id(scenario + ('_' + variant if variant else ''))
    args = list(context.extra_args)
    if scenario == 'x1' and '--query-modes' not in args:
        args.append('--query-modes')
    session = launch_iterm_session(context.vm, SessionLaunchSpec(
        label,
        context.guest_program_path,
        args,
        context.tmux_mode,
        context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
        should_copy_selection=True,
    ))
    return label, args, session


def _execute_connected_session(context, scenario, variant=None):
    """Launches one isolated lab session and retains native logs on every exit path."""
    label, args, session = _launch_lab_session(context, scenario, variant)
    try:
        wait_for_probe_ready(session.host_log_path, context.timeout_seconds, session.host_exit_path)
        geometry = resolve_session_geometry(context.vm, session, context.timeout_seconds)
        ensure_iterm_window_focused(context.vm, context.vnc, geometry, context.timeout_seconds)
        driver = LabInput(context, session, geometry)
        prime_lab_input(driver)
        steps = run_gesture(driver, scenario, variant)
        context.vnc.run_tokens(build_lab_key_tokens('!' if scenario == 'x2' else 'q'))
        exit_outcome = wait_for_session_exit_and_teardown(session, context.timeout_seconds)
        exit_code = exit_outcome['exitCode']
        require(
            exit_code != 0 if scenario == 'x2' else exit_code == 0,
            f'Wrong {scenario} process exit {exit_outcome}.',
        )
        records = driver.records()
        assert_lifecycle(records, '--query-modes' in args, is_panic=scenario == 'x2')
        assert_exit_snapshot(exit_outcome['terminalStateAfterExit'])
        if scenario != 'x11':
            assert_gesture(scenario, steps, is_natural_scrolling=context.is_natural_scrolling)
        return {
            'scenario': scenario,
            'variant': variant,
            'pointerSteps': steps,
            'records': records,
            'windowGeometry': vars(geometry),
            'sessionMetadata': json.loads(session.host_meta_path.read_text()),
            'naturalScrolling': context.is_natural_scrolling,
            'wheelInputs': driver.wheel_inputs,
            **exit_outcome,
            'passed': True,
        }
    finally:
        if context.artifact_dir and session.host_log_path.is_file():
            context.artifact_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(session.host_log_path, context.artifact_dir / f'{label}.jsonl')


def execute_session(context, scenario, variant=None):
    """Keeps one acknowledged VNC connection through each managed lab session."""
    with PersistentLabVnc(context.vnc) as vnc:
        connected = dataclasses.replace(context, vnc=vnc)
        try:
            return _execute_connected_session(connected, scenario, variant)
        finally:
            context._session_counter = connected._session_counter


def _run_single(context, scenario):
    sys.stderr.write(f'==> {context.program} {scenario} (tmux={context.tmux_mode or "none"})\n')
    sys.stderr.flush()
    if scenario != 'x11':
        return execute_session(context, scenario)
    # Fresh sessions avoid native selection state or multi-click timing leaking across cases.
    sessions = {
        variant: execute_session(context, scenario, variant)
        for variant in ['shift', 'command', 'option', 'option_command']
    }
    combined = {
        key: value
        for session in sessions.values()
        for key, value in session['pointerSteps'].items()
    }
    tmux_version = sessions['command'].get('sessionMetadata', {}).get('tmuxVersion')
    assert_gesture('x11', combined, tmux_version=tmux_version)
    return {'scenario': 'x11', 'sessions': sessions, 'passed': True}


def run_mouse_scenario(context: ScenarioRuntimeContext, scenario: str) -> dict:
    """Runs a scenario or complete matrix and restores guest clipboard and wheel preference."""
    clipboard = context.vm.read_guest_clipboard()
    try:
        # A day-boundary tips opt-in prompt can otherwise prevent .command launch.
        # The outer guest-defaults backup restores this test-only preference.
        context.vm.exec_guest('defaults write com.googlecode.iterm2 NoSyncTipsDisabled -bool true')
        set_guest_natural_scrolling(context.vm, False)
        context.is_natural_scrolling = False
        if scenario != 'mouse':
            return _run_single(context, scenario)
        sessions = {
            f'x{scenario_number}': _run_single(context, f'x{scenario_number}')
            for scenario_number in range(1, 15)
        }
        # Real wheel events are asserted with both macOS preferences, in this tmux mode.
        set_guest_natural_scrolling(context.vm, True)
        context.is_natural_scrolling = True
        natural = _run_single(context, 'x8')
        return {'scenario': 'mouse', 'scenarios': sessions, 'naturalScrollingOn': natural, 'passed': True}
    finally:
        try:
            context.vm.write_guest_clipboard(clipboard)
        finally:
            set_guest_natural_scrolling(context.vm, context.is_initial_natural_scrolling)
