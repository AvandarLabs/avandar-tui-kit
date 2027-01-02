"""The terminal laboratory's scenarios in the prepared macOS VM.

What a scenario runs and what it asserts is written once, in JavaScript, for
every terminal. This package presses the keys, collects the evidence, and hands
it back to those checks through their command line.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from typing import TYPE_CHECKING

from driver.cli_args import DriverRuntimeError
from driver.interactive_steps import ensure_iterm_window_focused, wait_for_session_exit_and_teardown
from driver.iterm_window import SessionLaunchSpec, launch_iterm_session, resolve_session_geometry
from driver.labs.support import REPOSITORY_ROOT, read_measured
from driver.tart_vm.host_tools import resolve_host_binary
from driver.labs.term_scenarios.lab_session import UNTOUCHED_CLIPBOARD, LabSession
from driver.wait_helpers import read_all_jsonl_records, wait_for_probe_ready

if TYPE_CHECKING:
    from driver.scenarios.runtime_context import ScenarioRuntimeContext

# Prints the runs of a scenario, and checks the evidence of one.
CHECK_SCRIPT = REPOSITORY_ROOT / "rig" / "xterm" / "src" / "labs" / "term_lab" / "cli.mjs"


def run_check_script(arguments: list[str]) -> str:
    """Runs the shared scenario script and returns what it printed, or raises its reason."""
    command = [resolve_host_binary("node", os.environ), str(CHECK_SCRIPT), *arguments]
    completed = subprocess.run(command, capture_output=True, text=True, check=False)
    if completed.returncode != 0:
        raise DriverRuntimeError(completed.stderr.strip(), "Inspect the archived lab log and the VM screenshot.")
    return completed.stdout


def _collect_evidence(
    context: ScenarioRuntimeContext, run: dict[str, object], steps_after_exit: list[dict[str, object]]
) -> dict[str, object]:
    """Launches one run, does its steps, and returns what there is to check."""
    label = context.next_session_id(str(run["name"]))
    context.vm.write_guest_clipboard(UNTOUCHED_CLIPBOARD)
    session = launch_iterm_session(context.vm, SessionLaunchSpec(
        label,
        context.guest_program_path,
        [*context.extra_args, *run["args"]],  # type: ignore[misc]
        context.tmux_mode,
        context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
        should_allow_clipboard_access=bool(run.get("isClipboardAllowed")),
        # The run asks as it starts, and tmux drops a question it cannot answer yet.
        # A control-mode client is held back by the runner's own wait.
        should_await_background=context.tmux_mode in ("stock", "full") and "--ask-background" in run["args"],
        # A supervisor and its child append to one log.
        should_relay_log=True,
    ))
    try:
        if run["isReadyExpected"]:
            wait_for_probe_ready(session.host_log_path, context.timeout_seconds, session.host_exit_path)
        geometry = resolve_session_geometry(context.vm, session, context.timeout_seconds)
        ensure_iterm_window_focused(context.vm, context.vnc, geometry, context.timeout_seconds)
        lab = LabSession(context, session, geometry)
        for step in run["steps"]:  # type: ignore[union-attr]
            lab.take_step(step)
        lab.wait_for_record({"kind": "supervised"}, 0)
        lab.look_at_text("after", run["finalText"])  # type: ignore[arg-type]
        for step in steps_after_exit:
            lab.take_step(step)
        exit_outcome = wait_for_session_exit_and_teardown(session, context.timeout_seconds)
        return {
            "records": read_all_jsonl_records(session.host_log_path),
            "looks": lab.looks,
            "exitCode": exit_outcome["exitCode"],
        }
    finally:
        if context.artifact_dir and session.host_log_path.is_file():
            context.artifact_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(session.host_log_path, context.artifact_dir / f"{label}.jsonl")


def _check_evidence(scenario: str, evidence: dict[str, object]) -> None:
    with tempfile.TemporaryDirectory(prefix="tuikit-term-") as directory:
        evidence_path = Path(directory) / "evidence.json"
        evidence_path.write_text(json.dumps(evidence), encoding="utf-8")
        run_check_script(["check", scenario, str(evidence_path)])


def run_term_scenario(context: ScenarioRuntimeContext, scenario: str) -> dict[str, object]:
    """Runs every run of a scenario in the active tmux mode and checks each one."""
    configuration = {"terminal": "iterm2", "platform": "macos", "tmux": context.tmux_mode or "none"}
    measured_answers = read_measured(context.tmux_mode)
    plan = json.loads(run_check_script(["runs", scenario, json.dumps({**configuration, "measured": measured_answers})]))
    clipboard = context.vm.read_guest_clipboard()
    reports = []
    try:
        for run in plan["runs"]:
            sys.stderr.write(f"==> {context.program} {run['name']} (tmux={configuration['tmux']})\n")
            evidence = _collect_evidence(context, run, plan["stepsAfterExit"])
            _check_evidence(scenario, {"run": run, "configuration": configuration, "measured": measured_answers, **evidence})
            reports.append({"run": run["name"], "exitCode": evidence["exitCode"]})
    finally:
        context.vm.write_guest_clipboard(clipboard)
    return {"scenario": scenario, "runs": reports}
