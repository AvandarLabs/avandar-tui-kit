"""Lab sessions and the CLI and VM payload paths that run them."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from driver.cli_args import CliUsageError, DriverRuntimeError, parse_cli_args
from driver import main, scenarios


class LabCliTests(unittest.TestCase):
    def test_lab_cli_keeps_every_scenario_with_tmux_and_lab_flags_and_the_probe_rejects_them(self):
        for name in ['mouse', *[f'x{i}' for i in range(1, 15)]]:
            parsed = parse_cli_args(['mouse_lab', name, '--tmux', 'full', '--', '--query-modes'])
            self.assertEqual((parsed.scenario, parsed.tmux_mode, parsed.extra_args),
                             (name, 'full', ['--query-modes']))
        self.assertEqual(parse_cli_args(['mouse_lab']).scenario, 'mouse')
        with self.assertRaises(CliUsageError):
            parse_cli_args(['capability_probe', 'x1'])

    def test_probe_scenarios_and_control_mode_are_rejected_for_lab(self):
        for args in [['mouse_lab','all'], ['mouse_lab','panic'], ['mouse_lab','mouse','--tmux','cc-full']]:
            with self.subTest(args=args), self.assertRaises(CliUsageError): parse_cli_args(args)

    def test_lab_build_selects_only_mouse_crate_and_vt100(self):
        with tempfile.TemporaryDirectory() as directory:
            binary = Path(directory) / 'debug/examples/mouse_lab'
            binary.parent.mkdir(parents=True)
            binary.touch(mode=0o755)
            description = 'build\n-p\nratatui-mouse\n--example\nmouse_lab\n--features\nvt100\n'
            with mock.patch('driver.main.resolve_host_binary', side_effect=lambda name, _environment: name), \
                 mock.patch('driver.main.subprocess.run', return_value=mock.Mock(returncode=0, stdout=description)) as run:
                self.assertEqual(main.resolve_or_build_program_binary(
                    'mouse_lab', {'CARGO_TARGET_DIR': directory}, main.create_cli_theme(False, {})), binary.resolve())
            describe_args, cargo_args = [call.args[0] for call in run.call_args_list]
            self.assertEqual((describe_args[0], describe_args[2:]), ('node', ['mouse_lab', '--cargo-args']))
            self.assertTrue(describe_args[1].endswith('rig/xterm/src/describe_lab.mjs'))
            self.assertIn('--features', cargo_args)
            self.assertIn('vt100', cargo_args)
            self.assertIn('ratatui-mouse', cargo_args)
            self.assertNotIn('--workspace', cargo_args)


class LabSessionTests(unittest.TestCase):
    def test_selection_failure_restores_clipboard_and_scrolling(self):
        from driver.mouse_scenarios import run_mouse_scenario
        context = scenarios.ScenarioRuntimeContext(mock.Mock(), mock.Mock(), 'mouse_lab', '/tmp/lab', None, {}, 100)
        context.vm.read_guest_clipboard.return_value = 'original clipboard'
        context.is_initial_natural_scrolling = True
        def session_result(_context, _scenario, variant):
            if variant in ['shift','command']:
                modifiers = 'KeyModifiers(SHIFT)' if variant == 'shift' else 'KeyModifiers(ALT)'
                records = [{'kind':'event','event':{'kind':'Mouse','mouse_kind':kind,'modifiers':modifiers}}
                           for kind in ['Down(Left)','Drag(Left)','Up(Left)']]
                records.append({'kind':'report','outcome':{'kind':'Copy','target':'right','text':'right'}})
                return {'pointerSteps':{variant:records}}
            return {'pointerSteps':{variant:{'clipboard':'wrong native selection','records':[]}}}
        with mock.patch('driver.mouse_scenarios.execute_session', side_effect=session_result), \
             mock.patch('driver.mouse_scenarios.set_guest_natural_scrolling') as scrolling:
            with self.assertRaises(DriverRuntimeError):
                run_mouse_scenario(context, 'x11')
        self.assertEqual(context.vm.write_guest_clipboard.call_args.args, ('original clipboard',))
        self.assertEqual(scrolling.call_args.args, (context.vm, True))

    def test_panic_sends_physical_shift_1_for_lab_exclamation(self):
        from driver import mouse_scenarios as mouse
        context = scenarios.ScenarioRuntimeContext(mock.Mock(), mock.Mock(), 'mouse_lab', '/tmp/lab', None, {}, 100)
        session = mock.Mock()
        with mock.patch.object(mouse,'launch_iterm_session',return_value=session), \
             mock.patch.object(mouse,'wait_for_probe_ready'), \
             mock.patch.object(mouse,'resolve_session_geometry'), \
             mock.patch.object(mouse,'ensure_iterm_window_focused'), \
             mock.patch.object(mouse,'LabInput') as lab_input, \
             mock.patch.object(mouse,'wait_for_session_exit_and_teardown',side_effect=DriverRuntimeError('stop after key','test')):
            lab_input.return_value.context=context
            lab_input.return_value.records.return_value=[{'kind':'selection','selection':None}]
            with self.assertRaises(DriverRuntimeError): mouse._execute_connected_session(context,'x2')
        self.assertEqual(context.vnc.run_tokens.call_args.args, (['keydown','shift','key','1','keyup','shift'],))

    def test_sessions_allocate_distinct_archive_names_after_context_copy(self):
        from driver import mouse_scenarios as mouse
        context=scenarios.ScenarioRuntimeContext(mock.Mock(),mock.Mock(),'mouse_lab','/tmp/lab',None,{},100)
        with mock.patch.object(mouse,'PersistentLabVnc'), mock.patch.object(mouse,'_execute_connected_session',side_effect=lambda c,s,v:c.next_session_id(s)):
            self.assertEqual([mouse.execute_session(context,'x8') for _ in range(2)], ['x8_01','x8_02'])


class LabCleanupTests(unittest.TestCase):
    def test_outer_guest_defaults_restored_after_lab_failure(self):
        parsed = parse_cli_args(['mouse_lab', 'mouse'])
        vm = mock.Mock()
        with mock.patch('driver.main._stage_guest_binaries_and_configs', return_value=('/tmp/lab', {})), \
             mock.patch('driver.main.backup_guest_defaults') as backup, \
             mock.patch('driver.main.restore_guest_defaults') as restore, \
             mock.patch('driver.main.run_named_scenario', side_effect=DriverRuntimeError('wrong Copy', 'check')):
            with self.assertRaises(DriverRuntimeError):
                main._run_booted_vm_payload(vm, mock.Mock(), parsed, Path('/tmp/lab'), {}, main.create_cli_theme(False, {}))
        self.assertEqual(restore.call_args.args, (vm, backup.return_value))

    def test_lab_interrupt_restores_defaults_before_original_vm_stop_handler(self):
        import signal
        parsed = parse_cli_args(['mouse_lab','mouse'])
        installed = {}
        previous_handler = mock.Mock()
        restored = []
        def set_handler(number, handler): installed[number] = handler
        def interrupt(*args):
            installed[signal.SIGTERM](signal.SIGTERM, None)
        with mock.patch('driver.main._stage_guest_binaries_and_configs',return_value=('/tmp/lab',{})), \
             mock.patch('driver.main.backup_guest_defaults'), \
             mock.patch('driver.main.restore_guest_defaults',side_effect=lambda *arguments:restored.append(True)), \
             mock.patch('driver.main.signal.getsignal',return_value=previous_handler), \
             mock.patch('driver.main.signal.signal',side_effect=set_handler), \
             mock.patch('driver.main.run_named_scenario',side_effect=interrupt):
            with self.assertRaises(SystemExit):
                main._run_booted_vm_payload(mock.Mock(),mock.Mock(),parsed,Path('/tmp/lab'),{},main.create_cli_theme(False,{}))
        self.assertEqual(restored,[True])
        self.assertFalse(previous_handler.called)
        self.assertIs(installed[signal.SIGTERM],previous_handler)


if __name__ == '__main__':
    unittest.main()
