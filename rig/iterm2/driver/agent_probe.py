"""Overlapping `tart exec` attempts that detect when the guest agent starts answering."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
import subprocess
import time

# Seconds between fresh attempts. Probing every second noticed the agent no sooner.
PROBE_INTERVAL_SECONDS = 2.0

# Attempts kept alive at once. With the interval, each one has 20 seconds to answer.
MAX_OUTSTANDING_PROBES = 10


class AgentProbes:
    """Starts a fresh probe on every interval and accepts an answer from any of them.

    A `tart exec` started before the guest agent listens waits in gRPC's reconnect
    backoff, and stays there for many seconds after the agent is up, while a fresh
    one answers at once. One attempt at a time therefore misses a ready guest, and
    cutting attempts short misses a slow one.
    """

    def __init__(
        self,
        command: Sequence[str],
        env: Mapping[str, str] | None,
        interval_seconds: float = PROBE_INTERVAL_SECONDS,
        max_outstanding: int = MAX_OUTSTANDING_PROBES,
    ) -> None:
        self.command = list(command)
        self.env = None if env is None else dict(env)
        self.interval_seconds = interval_seconds
        self.max_outstanding = max_outstanding
        self.outstanding: list[subprocess.Popen[bytes]] = []
        self._next_start = time.monotonic()

    def __enter__(self) -> AgentProbes:
        return self

    def __exit__(self, *_error: object) -> None:
        for process in self.outstanding:
            self._discard(process)

    def has_answer(self) -> bool:
        """Returns True once any attempt succeeded, starting a fresh one when due."""
        exit_codes = [process.poll() for process in self.outstanding]
        if 0 in exit_codes:
            return True
        self.outstanding = [
            process for process, exit_code in zip(self.outstanding, exit_codes, strict=True) if exit_code is None
        ]
        if time.monotonic() >= self._next_start:
            self._start_probe()
        return False

    def _start_probe(self) -> None:
        if len(self.outstanding) >= self.max_outstanding:
            self._discard(self.outstanding.pop(0))
        self.outstanding.append(
            subprocess.Popen(
                self.command,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                env=self.env,
            )
        )
        self._next_start = time.monotonic() + self.interval_seconds

    @staticmethod
    def _discard(process: subprocess.Popen[bytes]) -> None:
        process.kill()
        process.wait()
