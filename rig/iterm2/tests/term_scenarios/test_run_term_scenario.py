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

CONFIGURATION = {"terminal": "iterm2", "platform": "macos", "tmux": "none"}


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


if __name__ == "__main__":
    unittest.main()
