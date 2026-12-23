"""The one failure check every mouse_lab scenario module uses."""
from __future__ import annotations

from driver.cli_args import DriverRuntimeError


def require(condition, description):
    """Raises an actionable driver error even when Python assertions are disabled.

    Every lab check and bridge wait calls it, so a failed scenario always ends
    with the same recovery hint.
    """
    if not condition:
        raise DriverRuntimeError(
            description,
            'Inspect the archived native mouse_lab JSONL and VM screenshot.',
        )
