"""Finding lab modules, and what the command line accepts from them."""

from __future__ import annotations

import io
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from driver import lab_registry, main  # noqa: E402
from driver.cli_args import CliUsageError, DriverRuntimeError, build_help_text, create_cli_theme, parse_cli_args  # noqa: E402
from driver.labs.support import read_measured, read_tmux_rows  # noqa: E402
from driver.scenarios import run_named_scenario  # noqa: E402

PLAIN_THEME = create_cli_theme(False, {})


def _create_sample_module() -> types.ModuleType:
    """A lab with one scenario everywhere, one without tmux, and one left out of `all`."""
    module = types.ModuleType("driver.labs.sample_lab")
    module.DEFAULT_SCENARIO = "all"
    module.IN_ALL = ("second", "first")
    module.SCENARIOS = {
        "first": lambda context: {"scenario": "first", "program": context.program},
        "second": lambda context: {"scenario": "second", "program": context.program},
        "alone": lambda context: {"scenario": "alone"},
    }
    module.TMUX_MODES = {"second": (None, "full")}
    return module


class SampleLabTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_directory.cleanup)
        directory = Path(temporary_directory.name)
        for name in ("__init__.py", "sample_lab.py", "notes.txt"):
            (directory / name).touch()
        (directory / "support").mkdir()
        for patch in (
            mock.patch.object(lab_registry, "LABS_DIRECTORY", directory),
            mock.patch.dict(sys.modules, {"driver.labs.sample_lab": _create_sample_module()}),
        ):
            patch.start()
            self.addCleanup(patch.stop)

    def test_only_modules_directly_in_the_directory_are_labs(self) -> None:
        self.assertEqual(lab_registry.list_lab_names(), ["sample_lab"])
        self.assertIsNone(lab_registry.find_lab("support"))
        lab = lab_registry.find_lab("sample_lab")
        assert lab is not None
        self.assertEqual(lab.scenario_names, ("all", "first", "second", "alone"))

    def test_a_lab_that_names_a_scenario_it_lacks_is_refused(self) -> None:
        module = sys.modules["driver.labs.sample_lab"]
        for field, value in (("IN_ALL", ("first", "misspelt")), ("TMUX_MODES", {"misspelt": (None,)})):
            with self.subTest(field=field), mock.patch.object(module, field, value):
                with self.assertRaises(DriverRuntimeError) as refused:
                    lab_registry.find_lab("sample_lab")
                self.assertIn(f"{field} names 'misspelt'", refused.exception.message)

    def test_a_broken_lab_met_while_explaining_a_usage_error_is_reported(self) -> None:
        module = sys.modules["driver.labs.sample_lab"]
        with mock.patch.object(module, "IN_ALL", ("misspelt",)), mock.patch("sys.stderr", io.StringIO()) as stderr:
            status = main.run_cli([], env={"NO_COLOR": "1"})
        self.assertEqual(status, 1)
        self.assertIn("IN_ALL names 'misspelt'", stderr.getvalue())
        self.assertIn("Correct 'rig/iterm2/driver/labs/sample_lab.py'.", stderr.getvalue())

    def test_a_missing_or_invalid_required_field_is_named_before_any_work(self) -> None:
        module = sys.modules["driver.labs.sample_lab"]
        sample_scenario = module.SCENARIOS["first"]
        cases = (
            ("DEFAULT_SCENARIO", {"DEFAULT_SCENARIO": None}),
            ("SCENARIOS", {"SCENARIOS": None}),
            ("DEFAULT_SCENARIO", {"DEFAULT_SCENARIO": "misspelt"}),
            ("DEFAULT_SCENARIO", {"IN_ALL": ()}),
            ("SCENARIOS['first']", {"SCENARIOS": {"first": None, "second": sample_scenario}}),
        )
        for field, values in cases:
            for argv in (["--help"], [], ["sample_lab"]):
                with (
                    self.subTest(field=field, values=values, argv=argv),
                    mock.patch.multiple(module, **values),
                    mock.patch("driver.main.resolve_host_binary", side_effect=AssertionError("tool resolved")),
                    mock.patch("sys.stdout", io.StringIO()),
                    mock.patch("sys.stderr", io.StringIO()) as stderr,
                ):
                    self.assertEqual(main.run_cli(argv, env={"NO_COLOR": "1"}), 1)
                    self.assertIn(f"Lab 'sample_lab': {field} ", stderr.getvalue())
                    self.assertIn("rig/iterm2/driver/labs/sample_lab.py", stderr.getvalue())
                    self.assertNotIn("Traceback", stderr.getvalue())
        for name in ("DEFAULT_SCENARIO", "SCENARIOS"):
            with self.subTest(absent=name), mock.patch.object(module, name, None):
                delattr(module, name)
                with self.assertRaises(DriverRuntimeError) as refused:
                    lab_registry.find_lab("sample_lab")
                self.assertIn(f"{name} is missing or invalid", refused.exception.message)

    def test_a_default_that_names_one_function_is_accepted(self) -> None:
        with mock.patch.object(sys.modules["driver.labs.sample_lab"], "DEFAULT_SCENARIO", "first"):
            self.assertEqual(parse_cli_args(["sample_lab"]).scenario, "first")

    def test_all_runs_its_own_list_in_order_and_only_where_every_part_runs(self) -> None:
        report = run_named_scenario("all", mock.Mock(program="sample_lab"))
        self.assertEqual(list(report), ["scenario", "second", "first"])
        self.assertEqual(report["second"], {"scenario": "second", "program": "sample_lab"})
        self.assertEqual(parse_cli_args(["sample_lab", "--tmux", "full"]).scenario, "all")
        with self.assertRaises(CliUsageError) as refused:
            parse_cli_args(["sample_lab", "--tmux", "stock"])
        self.assertIn("It runs with: none, full.", refused.exception.recovery_hint)
        self.assertEqual(parse_cli_args(["sample_lab", "first", "--tmux", "stock"]).scenario, "first")

    def test_a_refused_scenario_names_what_it_could_have_been(self) -> None:
        with self.assertRaises(CliUsageError) as refused:
            parse_cli_args(["sample_lab", "missing"])
        self.assertIn("Expected one of: all, first, second, alone, passthrough.", refused.exception.recovery_hint)

    def test_a_lab_without_an_iterm2_file_runs_only_as_passthrough(self) -> None:
        with self.assertRaises(CliUsageError) as refused:
            parse_cli_args(["capability_probe"])
        self.assertIn("has no lab file for iTerm2", refused.exception.message)
        self.assertIn("rig/iterm2/driver/labs/capability_probe.py", refused.exception.recovery_hint)
        self.assertEqual(parse_cli_args(["capability_probe", "passthrough"]).scenario, "passthrough")
        self.assertEqual(parse_cli_args(["custom_example"]).scenario, "passthrough")
        with self.assertRaises(CliUsageError):
            parse_cli_args(["custom_example", "batch"])


class RepositoryLabTests(unittest.TestCase):
    def test_every_lab_keeps_the_scenarios_it_had_and_help_lists_them(self) -> None:
        probe = lab_registry.find_lab("capability_probe")
        mouse = lab_registry.find_lab("mouse_lab")
        assert probe is not None and mouse is not None
        self.assertEqual(probe.scenario_names, ("all", "batch", "osc52", "interactive", "panic", "matrix"))
        self.assertEqual(mouse.scenario_names, ("mouse", *(f"x{number}" for number in range(1, 15))))
        help_text = build_help_text(PLAIN_THEME)
        for name in (*probe.scenario_names, *mouse.scenario_names, probe.name, mouse.name):
            self.assertRegex(help_text, rf"(?m)^ +{name}\b")

    def test_a_program_that_is_no_lab_builds_from_the_whole_workspace(self) -> None:
        description = mock.Mock(returncode=0, stdout="build\n--workspace\n--example\ncustom_example\n")
        with (
            mock.patch("driver.main.resolve_host_binary", return_value="node"),
            mock.patch("driver.main.subprocess.run", return_value=description),
        ):
            self.assertEqual(
                main._read_cargo_arguments("custom_example", {}),
                ["build", "--workspace", "--example", "custom_example"],
            )

    def test_measured_answers_are_read_for_every_mode(self) -> None:
        for tmux_mode in lab_registry.EVERY_TMUX_MODE:
            with self.subTest(tmux_mode=tmux_mode):
                self.assertIn("background_color", read_measured(tmux_mode))

    def test_rows_come_from_tmux_and_are_absent_without_it(self) -> None:
        vm = mock.Mock()
        vm.exec_guest.return_value.stdout = "one\n\nthree\n"
        self.assertEqual(read_tmux_rows(vm, mock.Mock(guest_tmux_socket="/tmp/a b")), ["one", "", "three"])
        self.assertIn("-S '/tmp/a b' capture-pane -p", vm.exec_guest.call_args.args[0])
        self.assertIsNone(read_tmux_rows(vm, mock.Mock(guest_tmux_socket=None)))


if __name__ == "__main__":
    unittest.main()
