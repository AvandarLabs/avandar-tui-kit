"""The capability probe in iTerm2: what the terminal answers, delivers and gives back."""

from __future__ import annotations

from driver.matrix_probes import run_iterm2_matrix
from driver.scenarios import (
    execute_batch_scenario,
    execute_interactive_scenario,
    execute_osc52_scenario,
    execute_panic_scenario,
)
from driver.scenarios.runtime_context import ScenarioRuntimeContext


def execute_matrix_scenario(context: ScenarioRuntimeContext) -> dict[str, object]:
    """Sweeps every measured row, starting tmux itself, and restores the guest defaults."""
    return run_iterm2_matrix(context, restore_callback=context.restore_guest_defaults)


DEFAULT_SCENARIO = "all"
IN_ALL = ("batch", "osc52", "interactive", "panic")
SCENARIOS = {
    "batch": execute_batch_scenario,
    "osc52": execute_osc52_scenario,
    "interactive": execute_interactive_scenario,
    "panic": execute_panic_scenario,
    "matrix": execute_matrix_scenario,
}
TMUX_MODES = {"matrix": (None,)}
