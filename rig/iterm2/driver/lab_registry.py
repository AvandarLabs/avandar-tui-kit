"""Finds the iTerm2 scenarios of a program in `driver/labs/<program>.py`.

A lab module has `DEFAULT_SCENARIO` and `SCENARIOS`, a dictionary from name to a
function that takes the runtime context and returns a JSON-ready dictionary.
`IN_ALL` names what the built-in scenario `all` runs, in order, and a lab
without it has no `all`. `TMUX_MODES` names the `--tmux` modes a scenario runs
in, with `None` for no tmux, where that is not all of them.
"""

from __future__ import annotations

from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
import importlib
from pathlib import Path

# Modules directly in this directory each describe one laboratory.
LABS_DIRECTORY = Path(__file__).resolve().parent / "labs"

# Descriptors of the xterm.js harness, which say how each laboratory is built.
XTERM_LABS_DIRECTORY = Path(__file__).resolve().parents[2] / "xterm" / "src" / "labs"

# Every way a scenario can run: alone, or in one of the `--tmux` modes.
EVERY_TMUX_MODE: tuple[str | None, ...] = (None, "stock", "full", "cc-stock", "cc-full")

# Runs any program to its own end, and needs no lab module.
PASSTHROUGH_SCENARIO = "passthrough"

Scenario = Callable[..., dict[str, object]]


@dataclass(frozen=True)
class Lab:
    """The iTerm2 scenarios of one program."""

    name: str
    default_scenario: str
    scenarios: Mapping[str, Scenario]
    in_all: tuple[str, ...]
    tmux_modes: Mapping[str, tuple[str | None, ...]]

    @property
    def scenario_names(self) -> tuple[str, ...]:
        """Every scenario name the lab accepts, with `all` first where it has one."""
        return (("all",) if self.in_all else ()) + tuple(self.scenarios)

    def get_tmux_modes(self, scenario_name: str) -> tuple[str | None, ...]:
        """Returns the modes `scenario_name` runs in; `all` runs where each of its parts does."""
        names = self.in_all if scenario_name == "all" else (scenario_name,)
        accepted = [self.tmux_modes.get(name, EVERY_TMUX_MODE) for name in names]
        return tuple(mode for mode in EVERY_TMUX_MODE if all(mode in modes for modes in accepted))

    def get_summary(self, scenario_name: str) -> str:
        """Returns the first line a scenario function says about itself, or nothing."""
        scenario = self.scenarios[scenario_name]
        documentation = scenario.__doc__ if hasattr(scenario, "__name__") else None
        return (documentation or "").partition("\n")[0]

    def run_all(self, context: object) -> dict[str, object]:
        """Runs every scenario of `IN_ALL` in order inside one booted VM."""
        return {"scenario": "all", **{name: self.scenarios[name](context) for name in self.in_all}}


def list_lab_names() -> list[str]:
    """Returns the program name of every lab module, sorted."""
    return sorted(path.stem for path in LABS_DIRECTORY.glob("*.py") if path.stem != "__init__")


def find_lab(program: str) -> Lab | None:
    """Imports the lab module of `program`, or returns None when it has none."""
    if program not in list_lab_names():
        return None
    module = importlib.import_module(f"driver.labs.{program}")
    lab = Lab(
        name=program,
        default_scenario=module.DEFAULT_SCENARIO,
        scenarios=module.SCENARIOS,
        in_all=tuple(getattr(module, "IN_ALL", ())),
        tmux_modes=getattr(module, "TMUX_MODES", {}),
    )
    _reject_unknown_names(lab, "IN_ALL", lab.in_all)
    _reject_unknown_names(lab, "TMUX_MODES", lab.tmux_modes)
    return lab


def _reject_unknown_names(lab: Lab, field_name: str, names: Iterable[str]) -> None:
    """Refuses a lab whose `field_name` names a scenario that `SCENARIOS` does not have."""
    # Imported here because `driver.cli_args` imports this module.
    from driver.cli_args import DriverRuntimeError

    for name in names:
        if name not in lab.scenarios:
            raise DriverRuntimeError(
                f"Lab '{lab.name}': {field_name} names '{name}', which is not in SCENARIOS.",
                f"Correct 'rig/iterm2/driver/labs/{lab.name}.py'.",
            )


def is_lab_of_another_driver(program: str) -> bool:
    """Checks whether `program` is a laboratory, which other drivers may have scenarios for."""
    return (XTERM_LABS_DIRECTORY / f"{program}.mjs").is_file()
