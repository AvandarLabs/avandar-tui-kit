"""Fenced lab steps and the VNC input LabInput sends."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from driver.cli_args import DriverRuntimeError


class LabStepTests(unittest.TestCase):
    def test_lab_fence_returns_only_the_records_before_the_f2_event(self):
        from driver.mouse_scenarios.lab_input import lab_step
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'lab.jsonl'
            session = mock.Mock(host_log_path=path)
            session.host_exit_path.is_file.return_value = False
            context = mock.Mock(timeout_seconds=.2)
            def send_fence():
                records = [{'kind':'selection','selection':None}, {'kind':'event','event':{'kind':'Key','code':'F(2)','key_kind':'Press'}}, {'kind':'report','outcome':{'kind':'Ignored'}}]
                path.write_text(''.join(json.dumps(r)+'\n' for r in records))
            context.vnc.send_fence_key.side_effect = send_fence
            self.assertEqual(lab_step(context, session, lambda:None), [{'kind':'selection','selection':None}])

    def test_fence_event_without_following_report_cannot_complete_a_step(self):
        from driver.mouse_scenarios.lab_input import lab_step
        with tempfile.TemporaryDirectory() as directory:
            path=Path(directory)/'lab.jsonl'
            session=mock.Mock(host_log_path=path)
            session.host_exit_path.is_file.return_value=False
            context=mock.Mock(timeout_seconds=.05)
            event={'kind':'event','event':{'kind':'Key','code':'F(2)','key_kind':'Press'}}
            context.vnc.send_fence_key.side_effect=lambda:path.write_text(json.dumps(event)+'\n')
            with self.assertRaises(DriverRuntimeError): lab_step(context,session,lambda:None)

    def test_requesting_f2_does_not_leave_a_second_fence_for_next_gesture(self):
        from driver.mouse_scenarios.lab_input import LabInput
        with tempfile.TemporaryDirectory() as directory:
            path=Path(directory)/'lab.jsonl'
            context=mock.Mock(timeout_seconds=.2)
            session=mock.Mock(host_log_path=path)
            session.host_exit_path.is_file.return_value=False
            def emit_fence(*args):
                with path.open('a') as output:
                    for record in [{'kind':'event','event':{'kind':'Key','code':'F(2)','key_kind':'Press'}}, {'kind':'report','outcome':{'kind':'Ignored'}}]:
                        output.write(json.dumps(record)+'\n')
            context.vnc.run_tokens.side_effect=emit_fence
            context.vnc.send_fence_key.side_effect=emit_fence
            driver=LabInput(context,session,None)
            driver.key('f2')
            records=[json.loads(line) for line in path.read_text().splitlines()]
            self.assertEqual(len([r for r in records if r['kind']=='event']),1)

    def test_final_click_excludes_intermediate_word_copy_from_triple_click(self):
        from driver.mouse_scenarios.lab_input import final_click_records
        from driver.mouse_scenarios.evidence import check_copy
        records = []
        for text in [None,'soft','soft wrap over three rows']:
            records += [{'kind':'event','event':{'kind':'Mouse','mouse_kind':'Down(Left)'}},
                        {'kind':'event','event':{'kind':'Mouse','mouse_kind':'Up(Left)'}}]
            if text: records.append({'kind':'report','outcome':{'kind':'Copy','target':'left','text':text}})
        last=final_click_records(records)
        check_copy(last,'left','soft wrap over three rows')
        self.assertEqual(len(last),3)


class LabInputEncodingTests(unittest.TestCase):
    def test_uppercase_selection_keys_use_physical_shift(self):
        from driver.mouse_scenarios.lab_input import build_lab_key_tokens
        self.assertEqual(build_lab_key_tokens('W'), ['keydown','shift','key','w','keyup','shift'])
        self.assertEqual(build_lab_key_tokens('V'), ['keydown','shift','key','v','keyup','shift'])
        self.assertEqual(build_lab_key_tokens('q'), ['key','q'])

    def test_semantic_wheel_direction_uses_rfb_four_up_five_down(self):
        from driver.mouse_scenarios.lab_input import build_lab_wheel_tokens
        self.assertEqual(build_lab_wheel_tokens(50,70,'down'), ['move','50','70','click','5'])
        self.assertEqual(build_lab_wheel_tokens(50,70,'up'), ['move','50','70','click','4'])

    def test_waiter_expects_reversed_mouse_event_without_changing_hardware_button(self):
        from driver.mouse_scenarios.lab_input import LabInput
        driver=LabInput(mock.Mock(is_natural_scrolling=True),mock.Mock(),None)
        driver.point=mock.Mock(return_value=(50,70))
        driver.step=lambda action:action()
        driver.observed=mock.Mock(return_value=[])
        driver.wheel('left','down')
        self.assertEqual(driver.observed.call_args.args, (['move','50','70','click','5'],'ScrollUp'))

    def test_combined_modifier_wait_requires_every_guest_flag(self):
        from driver.mouse_scenarios.lab_input import wait_for_guest_modifiers
        context=mock.Mock(timeout_seconds=.2)
        context.vm.exec_guest.side_effect=[mock.Mock(stdout='0x80000'),mock.Mock(stdout='0x180000')]
        wait_for_guest_modifiers(context,0x180000)
        self.assertEqual(context.vm.exec_guest.call_count,2)


if __name__ == '__main__':
    unittest.main()
