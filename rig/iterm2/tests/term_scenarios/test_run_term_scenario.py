"""The shared scenarios and checks, reached from Python."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs import term_lab, term_scenarios  # noqa: E402
from driver.labs.term_scenarios.lab_session import UNTOUCHED_CLIPBOARD  # noqa: E402

CONFIGURATION = {
    "terminal": "iterm2", "platform": "macos", "tmux": "none",
    "measured": {"background_color": {"answered": True, "is_dark": False}},
}


class RunTermScenarioTests(unittest.TestCase):
    def test_every_scenario_of_the_lab_file_has_runs(self) -> None:
        for scenario in term_lab.IN_ALL:
            plan = json.loads(term_scenarios.run_check_script(["runs", scenario, json.dumps(CONFIGURATION)]))
            self.assertTrue(plan["runs"], scenario)
            self.assertEqual(plan["stepsAfterExit"][-1]["until"], {"kind": "line_after_exit"})

    def test_a_failed_check_names_its_run_and_the_guest_clipboard_comes_back(self) -> None:
        context = mock.Mock(program="term_lab", tmux_mode=None)
        context.vm.read_guest_clipboard.return_value = "kept"
        evidence = {"records": [], "looks": {}, "exitCode": 1}
        with (
            mock.patch.object(term_scenarios, "_collect_evidence", return_value=evidence),
            self.assertRaisesRegex(DriverRuntimeError, "^exit-error: "),
        ):
            term_scenarios.run_term_scenario(context, scenario="exit-error")
        context.vm.write_guest_clipboard.assert_called_once_with("kept")

    def test_a_run_starts_with_a_known_clipboard_and_the_setting_it_asks_for(self) -> None:
        for run, is_allowed in (({}, False), ({"isClipboardAllowed": True}, True)):
            context = mock.Mock(tmux_mode=None, extra_args=[])
            with (
                mock.patch.object(term_scenarios, "launch_iterm_session", side_effect=RuntimeError) as launch,
                self.assertRaises(RuntimeError),
            ):
                term_scenarios._collect_evidence(context, {"name": "copy", "args": [], **run}, [])
            context.vm.write_guest_clipboard.assert_called_once_with(UNTOUCHED_CLIPBOARD)
            self.assertEqual(launch.call_args.args[1].should_allow_clipboard_access, is_allowed)

    def test_only_a_run_that_asks_at_startup_in_stock_or_full_tmux_waits_for_the_color(self) -> None:
        cases = [(mode, ["--ask-background"], mode in ("stock", "full"))
                 for mode in (None, "stock", "full", "cc-stock", "cc-full")]
        cases.append(("full", [], False))
        for tmux_mode, args, is_awaited in cases:
            context = mock.Mock(tmux_mode=tmux_mode, extra_args=[])
            with (
                mock.patch.object(term_scenarios, "launch_iterm_session", side_effect=RuntimeError) as launch,
                self.assertRaises(RuntimeError),
            ):
                term_scenarios._collect_evidence(context, {"name": "background", "args": args}, [])
            self.assertEqual(launch.call_args.args[1].should_await_background, is_awaited, (tmux_mode, args))


if __name__ == "__main__":
    unittest.main()
