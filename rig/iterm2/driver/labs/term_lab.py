"""The terminal laboratory in iTerm2: borrowing the terminal and giving it back."""

from __future__ import annotations

from functools import partial

from driver.labs.term_scenarios import run_term_scenario

DEFAULT_SCENARIO = "all"
IN_ALL = (
    "exit-clean",
    "exit-error",
    "exit-panic",
    "setup-fails",
    "redirected",
    "inline",
    "child-program",
    "panic-background",
    "panic-other-thread",
    "app-step",
    "paste-switch",
    "mouse",
    "focus",
    "keyboard-flags",
)
SCENARIOS = {name: partial(run_term_scenario, scenario=name) for name in IN_ALL}
