"""The mouse laboratory in iTerm2, driven through real pointer and key input."""

from __future__ import annotations

from functools import partial

from driver.mouse_scenarios import run_mouse_scenario

DEFAULT_SCENARIO = "mouse"
SCENARIOS = {
    name: partial(run_mouse_scenario, scenario=name)
    for name in ("mouse", *(f"x{number}" for number in range(1, 15)))
}
# Control mode hands the pointer to iTerm2, so nothing reaches the laboratory there.
TMUX_MODES = {name: (None, "stock", "full") for name in SCENARIOS}
