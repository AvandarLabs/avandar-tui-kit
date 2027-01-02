"""The probe's Layer 6 scenarios, `passthrough`, and the runner of every named scenario.

`driver.lab_registry` finds which scenarios a program has. The state shared across scenarios and the failure screenshot live in
`driver.scenarios.runtime_context`.
"""

from __future__ import annotations

from collections.abc import Callable, Mapping
import json
from pathlib import Path
import shutil
import sys

from driver.cli_args import DriverRuntimeError, merge_probe_args
from driver.interactive_steps import (
    ensure_iterm_window_focused, finish_interactive_clean_exit, prepare_ready_interactive_session,
    run_fenced_vnc_step, run_focus_steps, run_keyboard_steps, run_paste_step,
    run_pointer_steps, wait_for_session_exit_and_teardown,
)
from driver.iterm_window import (
    GuestItermSession,
    SessionLaunchSpec,
    launch_iterm_session,
    resolve_session_geometry,
)
from driver.iterm_window.guest_defaults import set_guest_natural_scrolling
from driver.lab_registry import PASSTHROUGH_SCENARIO, find_lab
from driver.vnc_input import (
    ModifierMap, WindowGeometry, build_chord_tokens, build_click_tokens, cell_center_to_vnc_pixels,
)
from driver.scenarios.runtime_context import ScenarioRuntimeContext, run_with_failure_screenshot
from driver.wait_helpers import check_fence_round_trips, read_all_jsonl_records, wait_for_probe_ready


def _archive_session_log_if_requested(log_path: Path, artifact_dir: Path | None, label: str) -> None:
    if artifact_dir is None or not log_path.is_file():
        return
    artifact_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(log_path, artifact_dir / f"{label}.jsonl")


def _log_fence_evidence(form: str, fences: object) -> None:
    """Checks the guest's replies, then writes each round trip and the proof marker to stderr."""
    check_fence_round_trips(fences)
    for trip in fences:
        sys.stderr.write(
            f"ATK30_TRIP {form} {trip['phase']} {trip['replyIndex']} {trip['askedAt']} {trip['repliedAt']}\n"
        )
    sys.stderr.write(f"ATK30_FENCES {form} 2 1\n")


def _keep_fence_trace(
    session: GuestItermSession, form: str, artifact_dir: Path | None, is_proven: bool
) -> None:
    """Saves the exit record before the shared folder goes, and prints it when unproven."""
    try:
        if not session.host_exit_path.is_file():
            if not is_proven:
                sys.stderr.write(f"ATK30_TRACE {form} {session.session_id} no exit record\n")
            return
        if not is_proven:
            record = session.host_exit_path.read_text(encoding="utf-8")
            sys.stderr.write(f"ATK30_TRACE {form} {session.session_id} {record}\n")
        if artifact_dir is not None:
            artifact_dir.mkdir(parents=True, exist_ok=True)
            # Session names repeat between the tmux modes of one matrix run.
            saved_name = f"{session.session_id}.{session.tmux_mode}.exit.json"
            shutil.copy2(session.host_exit_path, artifact_dir / saved_name)
    except OSError as error:
        # Never replaces the failure that is being reported.
        sys.stderr.write(f"Could not keep the fence trace of {session.session_id}: {error}\n")


def execute_batch_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Runs `<program> --batch`, verifies exit 0 and DECRQM mode reset, and returns records."""
    session_id = context.next_session_id("batch")
    spec = SessionLaunchSpec(
        session_id=session_id,
        guest_program_path=context.guest_program_path,
        program_args=merge_probe_args(["--batch"], context.extra_args),
        tmux_mode=context.tmux_mode,
        guest_tmux_conf_path=context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
        # tmux drops a color query made before its client has reported the color.
        should_await_background=context.tmux_mode == "full",
    )
    session = launch_iterm_session(context.vm, spec)
    try:
        wait_for_probe_ready(session.host_log_path, context.timeout_seconds, session.host_exit_path)
        exit_outcome = wait_for_session_exit_and_teardown(session, context.timeout_seconds)
        if exit_outcome["exitCode"] != 0:
            raise DriverRuntimeError(
                f"batch probe exited with code {exit_outcome['exitCode']}.",
                "Inspect captured probe JSONL records for error details.",
            )
        return {
            "scenario": "batch",
            "exitCode": exit_outcome["exitCode"],
            "terminalStateAfterExit": exit_outcome["terminalStateAfterExit"],
            "records": read_all_jsonl_records(session.host_log_path),
        }
    finally:
        _archive_session_log_if_requested(session.host_log_path, context.artifact_dir, session_id)


def _run_single_osc52_probe(
    context: ScenarioRuntimeContext,
    form: str,
    token: str,
    tmux_mode: str | None,
    should_allow_clipboard_access: bool = False,
) -> dict[str, object]:
    context.vm.write_guest_clipboard("TUIKIT_OSC52_UNTOUCHED")
    session_id = context.next_session_id(f"osc52_{form}")
    spec = SessionLaunchSpec(
        session_id=session_id,
        guest_program_path=context.guest_program_path,
        program_args=merge_probe_args(
            ["--batch", "--osc52", token, "--osc52-form", form], context.extra_args
        ),
        tmux_mode=tmux_mode,
        guest_tmux_conf_path=context.get_guest_tmux_config_path_from_mode(tmux_mode),
        should_allow_clipboard_access=should_allow_clipboard_access,
        # A control-mode client has no redraws, and tmux cannot forward a query through it.
        should_fence_outer_terminal=tmux_mode in ("stock", "full"),
    )
    session = launch_iterm_session(context.vm, spec)
    is_proven = False
    try:
        wait_for_probe_ready(session.host_log_path, context.timeout_seconds, session.host_exit_path)
        exit_outcome = wait_for_session_exit_and_teardown(session, context.timeout_seconds)
        if exit_outcome["exitCode"] != 0:
            raise DriverRuntimeError(f"osc52 ({form}) exited with {exit_outcome['exitCode']}.", "Check logs.")
        if spec.should_fence_outer_terminal:
            _log_fence_evidence(form, exit_outcome.get("fences"))
            is_proven = True
        guest_clipboard = context.vm.read_guest_clipboard()
        return {
            "form": form,
            "token": token,
            "allowClipboardAccess": should_allow_clipboard_access,
            "guestClipboard": guest_clipboard,
            "clipboardUpdated": guest_clipboard == token,
            "tmuxBuffer": exit_outcome["tmuxBuffer"],
        }
    finally:
        if spec.should_fence_outer_terminal:
            _keep_fence_trace(session, form, context.artifact_dir, is_proven)
        _archive_session_log_if_requested(session.host_log_path, context.artifact_dir, session_id)


def execute_osc52_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Measures OSC 52 clipboard and tmux paste-buffer behavior for the active configuration."""
    specs = (
        [("plain", "tuikit-iterm2-osc52-plain")]
        if context.tmux_mode is None
        else [
            ("plain", "tuikit-tmux-osc52-plain"),
            ("tmux", "tuikit-tmux-osc52-wrapped"),
            ("both", "tuikit-tmux-osc52-both"),
        ]
    )
    return {
        "scenario": "osc52",
        "probes": [_run_single_osc52_probe(context, form, token, context.tmux_mode, False) for form, token in specs],
    }


def _run_kitty_enter_subrun(context: ScenarioRuntimeContext) -> dict[str, list[dict[str, object]]]:
    modifiers = context.vnc.calibrate_modifiers(context.vm)
    session_id = context.next_session_id("interactive_kitty")
    spec = SessionLaunchSpec(
        session_id=session_id,
        guest_program_path=context.guest_program_path,
        program_args=merge_probe_args(["--push-kitty"], context.extra_args),
        tmux_mode=context.tmux_mode,
        guest_tmux_conf_path=context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
    )
    session = launch_iterm_session(context.vm, spec)
    try:
        prepare_ready_interactive_session(
            context.vm, context.vnc, session, "sync_kitty_ready", context.timeout_seconds
        )
        kitty_steps: dict[str, list[dict[str, object]]] = {}
        for label, modifier_name in (
            ("alt_enter", modifiers.option_key),
            ("shift_enter", modifiers.shift_key),
            ("ctrl_enter", modifiers.ctrl_key),
        ):
            chord_tokens = build_chord_tokens("enter", (modifier_name,))
            kitty_steps[label] = run_fenced_vnc_step(
                context.vm, context.vnc, session, f"kitty_{label}",
                lambda tokens=chord_tokens: context.vnc.run_tokens(tokens), context.timeout_seconds,
            )
        finish_interactive_clean_exit(context.vnc, session, context.timeout_seconds)
        return kitty_steps
    finally:
        _archive_session_log_if_requested(session.host_log_path, context.artifact_dir, session_id)


def _format_window_geometry(geometry: WindowGeometry) -> dict[str, object]:
    return {
        "windowXPt": geometry.window_x_pt, "windowYPt": geometry.window_y_pt,
        "windowWidthPt": geometry.window_width_pt, "windowHeightPt": geometry.window_height_pt,
        "cols": geometry.cols, "rows": geometry.rows,
        "cellWidthPt": geometry.cell_width_pt, "cellHeightPt": geometry.cell_height_pt,
    }


def _run_pointer_steps_with_natural_scrolling(
    context: ScenarioRuntimeContext,
    session: GuestItermSession,
    geometry: WindowGeometry,
    modifiers: ModifierMap,
) -> dict[str, list[dict[str, object]]]:
    """Pins macOS natural scrolling on, as the iTerm2 baselines were recorded, then restores it.

    The wheel direction iTerm2 reports depends on this guest preference, so a
    value left behind by an interrupted run must not change the pointer results.
    """
    set_guest_natural_scrolling(context.vm, True)
    try:
        return run_pointer_steps(context.vm, context.vnc, session, geometry, modifiers, context.timeout_seconds)
    finally:
        set_guest_natural_scrolling(context.vm, context.is_initial_natural_scrolling)


def execute_interactive_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Drives pointer, keyboard, paste, focus, and Kitty Enter subruns over VNC."""
    modifiers = context.vnc.calibrate_modifiers(context.vm)
    session_id = context.next_session_id("interactive")
    spec = SessionLaunchSpec(
        session_id, context.guest_program_path, merge_probe_args([], context.extra_args),
        tmux_mode=context.tmux_mode,
        guest_tmux_conf_path=context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
    )
    session = launch_iterm_session(context.vm, spec)
    try:
        geometry = prepare_ready_interactive_session(
            context.vm, context.vnc, session, "sync_ready", context.timeout_seconds
        )
        metadata_path = session.host_meta_path
        session_metadata = (
            json.loads(metadata_path.read_text(encoding="utf-8")) if metadata_path.is_file() else {}
        )
        pointer_steps = _run_pointer_steps_with_natural_scrolling(context, session, geometry, modifiers)
        keyboard_steps = run_keyboard_steps(context.vm, context.vnc, session, modifiers, context.timeout_seconds)
        paste_events = run_paste_step(context.vm, context.vnc, session, modifiers, context.timeout_seconds)
        focus = run_focus_steps(context.vm, context.vnc, session, geometry, context.timeout_seconds)
        clean_exit = finish_interactive_clean_exit(context.vnc, session, context.timeout_seconds)
    finally:
        _archive_session_log_if_requested(session.host_log_path, context.artifact_dir, session_id)
    kitty_enter_steps = _run_kitty_enter_subrun(context)
    tmux_version = session_metadata.get("tmuxVersion")
    return {
        "scenario": "interactive",
        "calibratedModifiers": {"optionKey": modifiers.option_key, "commandKey": modifiers.command_key},
        "windowGeometry": _format_window_geometry(geometry),
        "tmuxServerInfo": {"version": tmux_version} if tmux_version else None,
        "pointerSteps": pointer_steps,
        "keyboardSteps": keyboard_steps,
        "pasteEvents": paste_events,
        "focus": focus,
        "kittyEnterSteps": kitty_enter_steps,
        "exitCode": clean_exit["exitCode"],
        "exitReason": "clean_key_exit",
        "terminalStateAfterExit": clean_exit["terminalStateAfterExit"],
    }


def execute_panic_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Triggers the F12 test panic over VNC and verifies non-zero exit + DECRQM mode teardown."""
    session_id = context.next_session_id("panic")
    spec = SessionLaunchSpec(
        session_id=session_id,
        guest_program_path=context.guest_program_path,
        program_args=merge_probe_args([], context.extra_args),
        tmux_mode=context.tmux_mode,
        guest_tmux_conf_path=context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
    )
    session = launch_iterm_session(context.vm, spec)
    try:
        wait_for_probe_ready(session.host_log_path, context.timeout_seconds, session.host_exit_path)
        geometry = resolve_session_geometry(context.vm, session, context.timeout_seconds)
        ensure_iterm_window_focused(context.vm, context.vnc, geometry, context.timeout_seconds)
        click_x, click_y = cell_center_to_vnc_pixels(geometry, 10, 5)
        pre_click = run_fenced_vnc_step(
            context.vm, context.vnc, session, "pre_panic_click",
            lambda: context.vnc.run_tokens(build_click_tokens(click_x, click_y, 1)), context.timeout_seconds,
        )
        if not any(record.get("event_type") == "mouse" for record in pre_click):
            raise DriverRuntimeError("Expected active mouse tracking before F12 panic.", "Check M1 setup.")
        context.vnc.run_tokens(["key", "f12"])
        exit_outcome = wait_for_session_exit_and_teardown(session, context.timeout_seconds)
        if exit_outcome["exitCode"] == 0 and exit_outcome["signal"] == 0:
            raise DriverRuntimeError("Expected non-zero exit code when F12 panic triggers.", "Check F12 hook.")
        return {
            "scenario": "panic",
            "exitCode": exit_outcome["exitCode"],
            "signal": exit_outcome["signal"],
            "terminalStateAfterPanic": exit_outcome["terminalStateAfterExit"],
        }
    finally:
        _archive_session_log_if_requested(session.host_log_path, context.artifact_dir, session_id)


def execute_passthrough_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Runs a custom `<program>` with `--log` managed by the driver and returns its JSONL log."""
    session_id = context.next_session_id("passthrough")
    spec = SessionLaunchSpec(
        session_id=session_id,
        guest_program_path=context.guest_program_path,
        program_args=list(context.extra_args),
        tmux_mode=context.tmux_mode,
        guest_tmux_conf_path=context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
    )
    session = launch_iterm_session(context.vm, spec)
    try:
        exit_outcome = wait_for_session_exit_and_teardown(session, context.timeout_seconds)
        if exit_outcome["exitCode"] != 0:
            raise DriverRuntimeError(
                f"passthrough program exited with code {exit_outcome['exitCode']}.",
                "Inspect program stderr or JSONL output.",
            )
        return {
            "scenario": "passthrough",
            "exitCode": exit_outcome["exitCode"],
            "records": read_all_jsonl_records(session.host_log_path),
        }
    finally:
        _archive_session_log_if_requested(session.host_log_path, context.artifact_dir, session_id)


def run_named_scenario(
    scenario_name: str,
    context: ScenarioRuntimeContext,
    scenario_overrides: Mapping[str, Callable[[ScenarioRuntimeContext], dict[str, object]]] | None = None,
) -> dict[str, object]:
    """Runs a scenario of the program's lab and captures `failure-screenshot.png` on failure."""
    lab = find_lab(context.program)
    table: dict[str, Callable[..., dict[str, object]]] = {PASSTHROUGH_SCENARIO: execute_passthrough_scenario}
    if lab is not None:
        table.update({"all": lab.run_all} if lab.in_all else {})
        table.update(lab.scenarios)
    table.update(scenario_overrides or {})
    runner = table.get(scenario_name)
    if runner is None:
        raise DriverRuntimeError(f"Unsupported scenario '{scenario_name}'.", "Pass --help for valid scenarios.")
    return run_with_failure_screenshot(context, lambda: runner(context))
