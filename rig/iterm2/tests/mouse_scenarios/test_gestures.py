"""Scenario gestures: their evidence windows and their held-input cleanup."""
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from driver.cli_args import DriverRuntimeError


class GestureWindowTests(unittest.TestCase):
    def test_wheel_window_keeps_selection_written_after_the_wheel_report(self):
        from driver.mouse_scenarios.gestures import _wheel_during_drag
        log=[]
        def selection(line):
            return {'kind':'selection','selection':{'target':'left','range':{'start':{'line':0,'column':0},'end':{'line':line,'column':4}},'stage':'Dragging'}}
        def observed(_tokens, kind):
            start=len(log)
            if kind=='Up(Left)': log.append(selection(5))  # flushed late by the lab
            log.extend([{'kind':'event','event':{'mouse_kind':kind}},{'kind':'report','outcome':{'kind':'Consumed'}}])
            if kind=='Drag(Left)': log.append(selection(2))
            return log[start:]
        driver=mock.Mock()
        driver.records.side_effect=lambda: list(log)
        driver.point.return_value=(100,100)
        driver.observed.side_effect=observed
        result=_wheel_during_drag(driver)
        self.assertEqual(result['beforeEnd'],{'line':2,'column':4})
        wheel_selections=[record for record in result['wheel'] if record.get('kind')=='selection']
        self.assertEqual([record['selection']['range']['end']['line'] for record in wheel_selections],[5])
        self.assertFalse(any(record.get('event',{}).get('mouse_kind')=='Up(Left)' for record in result['wheel']))

    def test_priming_consumes_initial_selection_observation_after_fence_report(self):
        from driver.mouse_scenarios.gestures import prime_lab_input
        driver=mock.Mock()
        driver.context.timeout_seconds=.2
        driver.records.side_effect=[[],[{'kind':'selection','selection':None}]]
        prime_lab_input(driver)
        self.assertEqual(driver.records.call_count,2)

    def test_control_click_waits_for_guest_modifier_state(self):
        from driver.mouse_scenarios.gestures import wait_for_control_modifier
        context=mock.Mock(timeout_seconds=.2)
        context.vm.exec_guest.side_effect=[mock.Mock(stdout='0x0'),mock.Mock(stdout='0x40000')]
        wait_for_control_modifier(context)
        self.assertEqual(context.vm.exec_guest.call_count,2)

    def test_native_gesture_holds_option_until_clipboard_confirmation(self):
        from driver.mouse_scenarios.gestures import _native_selection
        driver=mock.Mock()
        driver.records.return_value=[]
        driver.point.side_effect=[(100,100),(170,100)]
        driver.geometry.cell_width_pt=7
        driver.geometry.backing_scale=2
        driver.context.timeout_seconds=.2
        driver.context.vm.exec_guest.return_value.stdout='0x80000'
        held=set()
        def send(tokens):
            for index,token in enumerate(tokens):
                if token=='keydown': held.add(tokens[index+1])
                elif token=='keyup': held.discard(tokens[index+1])
        driver.send.side_effect=send
        def clipboard():
            self.assertIn('meta',held)
            return 'alpha'
        driver.context.vm.read_guest_clipboard.side_effect=clipboard
        result=_native_selection(driver,('meta',),False)
        self.assertEqual(result['clipboard'],'alpha')
        self.assertEqual(held,set())


class ModifierFailureCleanupTests(unittest.TestCase):
    def create_driver(self):
        driver=mock.Mock()
        driver.records.return_value=[]
        driver.point.side_effect=[(100,100),(170,130)]
        driver.geometry.cell_width_pt=7
        driver.geometry.backing_scale=2
        driver.context.timeout_seconds=.05
        held=set()
        def send(tokens):
            for index,token in enumerate(tokens):
                if token=='keydown': held.add(tokens[index+1])
                elif token=='keyup': held.discard(tokens[index+1])
        driver.send.side_effect=send
        return driver,held

    def test_native_timeout_releases_option_and_command(self):
        from driver.mouse_scenarios.gestures import _native_selection
        for modifiers,rectangle,mask in [(('meta',),False,'0x80000'), (('meta','alt'),True,'0x180000')]:
            driver,held=self.create_driver()
            driver.context.vm.exec_guest.return_value.stdout=mask
            driver.context.vm.read_guest_clipboard.return_value='TUIKIT_UNTOUCHED'
            with self.assertRaises(DriverRuntimeError): _native_selection(driver,modifiers,rectangle)
            self.assertEqual(held,set())

    def test_native_barrier_exception_releases_option_and_command(self):
        from driver.mouse_scenarios.gestures import _native_selection
        driver,held=self.create_driver()
        driver.context.vm.exec_guest.side_effect=DriverRuntimeError('guest flag read failed','test')
        with self.assertRaises(DriverRuntimeError): _native_selection(driver,('meta','alt'),True)
        self.assertEqual(held,set())

    def test_control_barrier_timeout_releases_control_without_bridge_shutdown(self):
        from driver.mouse_scenarios import gestures
        driver,held=self.create_driver()
        driver.step.side_effect=lambda action,_dismiss:action()
        with mock.patch.object(gestures,'wait_for_control_modifier',side_effect=DriverRuntimeError('control timeout','test')):
            with self.assertRaises(DriverRuntimeError): gestures._context_click(driver,'right',1,'ctrl')
        self.assertEqual(held,set())

    def test_failed_keydown_send_releases_any_modifiers_already_delivered(self):
        from driver.mouse_scenarios import gestures
        from driver.mouse_scenarios.lab_input import LabInput
        for gesture in ['native','app','control']:
            with self.subTest(gesture=gesture):
                driver=mock.Mock()
                driver.records.return_value=[]
                driver.point.side_effect=[(100,100),(170,130)]
                driver.geometry.cell_width_pt=7
                driver.geometry.backing_scale=2
                driver.step.side_effect=lambda action,*unused:action()
                held=set()
                def send(tokens):
                    for index,token in enumerate(tokens):
                        if token=='keydown': held.add(tokens[index+1])
                        elif token=='keyup': held.discard(tokens[index+1])
                    if 'keydown' in tokens:
                        raise DriverRuntimeError('send failed after delivering keydown','test')
                driver.send.side_effect=send
                with self.assertRaises(DriverRuntimeError):
                    if gesture=='native': gestures._native_selection(driver,('meta','alt'),True)
                    elif gesture=='app': LabInput.drag(driver,'right',(0,0),(4,0),('alt',),0x100000)
                    else: gestures._context_click(driver,'right',1,'ctrl')
                self.assertEqual(held,set())


if __name__ == '__main__':
    unittest.main()
