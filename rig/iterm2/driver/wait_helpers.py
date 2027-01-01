"""Condition-based polling, JSONL stream readers, F2 fence slicing, and DECRQM parsing."""

from __future__ import annotations

from collections.abc import Callable, Mapping, Sequence
import json
from pathlib import Path
import re
import subprocess
import threading
import time
from typing import TypeVar

from driver.cli_args import DriverRuntimeError

# Generic return value produced by `poll_until` predicates.
OutcomeT = TypeVar("OutcomeT")

# Pattern matching DEC private mode report replies (`CSI ? <mode> ; <pm> $ y`).
DECRQM_REPORT_PATTERN = re.compile(r"\x1b\[\?(\d+);(\d+)\$y")

# A complete `OSC 4 ; <index> ; rgb:r/g/b` palette reply, terminator included.
PALETTE_REPLY_PATTERN = re.compile(
    r"\x1b\]4;(\d+);rgb:[0-9a-fA-F]{1,4}(?:/[0-9a-fA-F]{1,4}){2}(?:\x07|\x1b\\)"
)

# Order of the round trips that fence one OSC 52 probe.
EXPECTED_FENCE_PHASES: tuple[str, ...] = ("before", "before", "after")

# Unbracketed character key sequence expected when `alpha\nbeta` arrives as raw keys.
EXPECTED_PASTE_KEYS: tuple[str, ...] = (
    "char:a",
    "char:l",
    "char:p",
    "char:h",
    "char:a",
    "char:b",
    "char:e",
    "char:t",
    "char:a",
)


def poll_until(
    predicate: Callable[[], OutcomeT | None],
    timeout_seconds: float,
    description: str,
    poll_interval: float = 0.05,
) -> OutcomeT:
    """Polls `predicate` until it returns a non-None value or raises on bounded timeout."""
    waiter = threading.Event()
    deadline = time.monotonic() + max(timeout_seconds, 0.05)
    last_error: Exception | None = None
    while True:
        try:
            outcome = predicate()
            if outcome is not None and outcome is not False:
                return outcome
        except DriverRuntimeError:
            raise
        except (OSError, ValueError, subprocess.SubprocessError) as transient_error:
            last_error = transient_error
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            detail = f" (last error: {last_error})" if last_error is not None else ""
            raise DriverRuntimeError(
                f"Timed out after {timeout_seconds:.2f}s waiting for {description}{detail}.",
                "Inspect the failure screenshot or increase --timeout-ms if the host is under heavy load.",
            )
        waiter.wait(min(poll_interval, remaining))


def _parse_jsonl_lines(lines: Sequence[str]) -> list[dict[str, object]]:
    records: list[dict[str, object]] = []
    for raw_line in lines:
        stripped = raw_line.strip()
        if stripped:
            parsed = json.loads(stripped)
            if isinstance(parsed, dict):
                records.append(parsed)
    return records


def read_complete_jsonl_records(log_path: str | Path) -> list[dict[str, object]]:
    """Reads all newline-terminated JSON objects from `log_path`, ignoring partial tail bytes."""
    target = Path(log_path)
    if not target.is_file():
        return []
    raw_text = target.read_text(encoding="utf-8", errors="replace")
    if not raw_text:
        return []
    return _parse_jsonl_lines(raw_text.split("\n")[:-1])


def read_all_jsonl_records(log_path: str | Path) -> list[dict[str, object]]:
    """Reads all JSONL records from a completed session log."""
    target = Path(log_path)
    if not target.is_file():
        return []
    return _parse_jsonl_lines(target.read_text(encoding="utf-8", errors="replace").splitlines())


def is_fence_key_record(record: dict[str, object]) -> bool:
    """Returns True when `record` is an F2 fence key event."""
    return (
        record.get("kind") == "event"
        and record.get("event_type") == "key"
        and record.get("code") == "f2"
    )


def extract_fence_slice(
    records: Sequence[dict[str, object]],
    start_record_count: int,
) -> list[dict[str, object]] | None:
    """Returns event records between `start_record_count` and the next F2 press, or None if not arrived."""
    for index in range(start_record_count, len(records)):
        candidate = records[index]
        if is_fence_key_record(candidate) and candidate.get("key_kind") == "press":
            return [
                record
                for record in records[start_record_count:index]
                if record.get("kind") == "event" and not is_fence_key_record(record)
            ]
    return None


def has_delivered_paste_payload(records_after_start: Sequence[dict[str, object]]) -> bool:
    """Returns True once bracketed `paste` or unbracketed `alpha`+`beta` keys arrive."""
    matched_keys = 0
    for record in records_after_start:
        if record.get("kind") != "event":
            continue
        if record.get("event_type") == "paste":
            return True
        if (
            record.get("event_type") == "key"
            and record.get("key_kind") == "press"
            and record.get("code") == EXPECTED_PASTE_KEYS[matched_keys]
        ):
            matched_keys += 1
            if matched_keys == len(EXPECTED_PASTE_KEYS):
                return True
    return False


def raise_if_pane_runner_failed(exit_info: dict[str, object]) -> None:
    """Raises with the guest pane runner's own reason when it gave up on the session."""
    if exit_info.get("error"):
        raise DriverRuntimeError(
            f"Guest pane runner failed: {exit_info['error']}.",
            "Check that iTerm2 is attached to the tmux session and answers OSC 4 queries.",
        )


def _is_answered_round_trip(trip: Mapping[str, object]) -> bool:
    reply_index, asked_indices = trip.get("replyIndex"), trip.get("askedIndices")
    # Order is judged on the monotonic clock: the guest's wall clock can be stepped mid-fence.
    asked_at, replied_at = trip.get("askedMonotonic"), trip.get("repliedMonotonic")
    reply = PALETTE_REPLY_PATTERN.fullmatch(str(trip.get("reply", "")))
    return (
        isinstance(reply_index, int)
        and isinstance(asked_indices, list)
        and reply_index in asked_indices
        and reply is not None
        and int(reply.group(1)) == reply_index
        and all(isinstance(trip.get(key), float) for key in ("askedAt", "repliedAt"))
        and isinstance(asked_at, float)
        and isinstance(replied_at, float)
        and replied_at >= asked_at
    )


def check_fence_round_trips(fences: object) -> None:
    """Raises unless `fences` shows two answered round trips before the program and one after."""
    trips = fences if isinstance(fences, list) else []
    is_proven = (
        tuple(trip.get("phase") for trip in trips) == EXPECTED_FENCE_PHASES
        and all(_is_answered_round_trip(trip) for trip in trips)
        and trips[0]["replyIndex"] < trips[1]["replyIndex"] < trips[2]["replyIndex"]
    )
    if not is_proven:
        raise DriverRuntimeError(
            f"Guest fence evidence is missing, partial or duplicated: {fences!r}.",
            "Read the ATK30_TRACE line, or the saved exit record, of this session.",
        )


def wait_for_probe_ready(
    log_path: Path,
    timeout_seconds: float,
    exit_json_path: Path | None = None,
) -> list[dict[str, object]]:
    """Waits until `<log>.ready` exists and `{"kind":"ready"}` is flushed to `log_path`."""
    ready_sentinel = Path(f"{log_path}.ready")

    def _check_ready() -> list[dict[str, object]] | None:
        if ready_sentinel.is_file():
            records = read_complete_jsonl_records(log_path)
            if any(record.get("kind") == "ready" for record in records):
                return records
        if exit_json_path is not None and exit_json_path.is_file() and not ready_sentinel.is_file():
            exit_info = json.loads(exit_json_path.read_text(encoding="utf-8"))
            raise_if_pane_runner_failed(exit_info)
            raise DriverRuntimeError(
                f"Program exited before writing ready sentinel (exitCode={exit_info.get('exitCode')}).",
                "Verify <program> supports --log <path> and writes <path>.ready.",
            )
        return None

    return poll_until(_check_ready, timeout_seconds, f"ready sentinel '{ready_sentinel.name}'")


def parse_decrqm_snapshot(raw_reply: str) -> dict[str, object]:
    """Converts DECRQM replies (`CSI ? <mode> ; <pm> $ y`) into normalized terminal mode state."""
    mode_states: dict[int, int] = {}
    for match in DECRQM_REPORT_PATTERN.finditer(raw_reply):
        mode_states[int(match.group(1))] = int(match.group(2))
    tracking = "none"
    if mode_states.get(1003) == 1:
        tracking = "any"
    elif mode_states.get(1002) == 1:
        tracking = "drag"
    elif mode_states.get(1000) == 1:
        tracking = "normal"
    return {
        "mouseTrackingMode": tracking,
        "sgrMouseMode": mode_states.get(1006) == 1,
        "bracketedPasteMode": mode_states.get(2004) == 1,
        "sendFocusMode": mode_states.get(1004) == 1,
        "rawModeStates": {
            str(mode_number): mode_status for mode_number, mode_status in sorted(mode_states.items())
        },
    }
