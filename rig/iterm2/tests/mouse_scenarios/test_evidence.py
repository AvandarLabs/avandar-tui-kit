"""Pure checks of mouse_lab evidence: copies, forwarding, wheels and modes."""
import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from driver.cli_args import DriverRuntimeError


class LifecycleEvidenceTests(unittest.TestCase):
    def test_wrong_mode_states_are_rejected(self):
        from driver.mouse_scenarios.evidence import assert_lifecycle
        records = []
        for label, sequence_text in [('setup', '\x1b[?1000h\x1b[?1002h\x1b[?1006h'),
                            ('teardown', '\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l')]:
            records.append({'kind': 'sequence', 'label': label, 'bytes': list(sequence_text.encode())})
            for mode in [9, 1000, 1002, 1003, 1005, 1006, 1015, 1016]:
                records.append({'kind': 'mode_reply', 'phase': label, 'mode': mode,
                                'state': 1 if label == 'setup' and mode in [1002, 1006] else 2,
                                'is_absent': False})
        assert_lifecycle(records, True)
        wrong = copy.deepcopy(records)
        next(r for r in wrong if r.get('mode') == 1003)['state'] = 1
        with self.assertRaises(DriverRuntimeError):
            assert_lifecycle(wrong, True)

    def test_panic_uses_external_mode_snapshot_without_invented_teardown_replies(self):
        from driver.mouse_scenarios.evidence import assert_lifecycle
        records = [{'kind':'sequence','label':label,'bytes':list(sequence_text.encode())} for label,sequence_text in
                   [('setup','\x1b[?1000h\x1b[?1002h\x1b[?1006h'), ('teardown','\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l')]]
        records += [{'kind':'mode_reply','phase':'setup','mode':mode,'is_absent':False,'state':1 if mode in [1002,1006] else 2} for mode in [9,1000,1002,1003,1005,1006,1015,1016]]
        assert_lifecycle(records,True,is_panic=True)
        with self.assertRaises(DriverRuntimeError): assert_lifecycle(records,True)

    def test_post_exit_query_silence_is_never_interpreted_as_reset(self):
        from driver.mouse_scenarios.evidence import assert_exit_snapshot
        state={'mouseTrackingMode':'none','sgrMouseMode':False,'rawModeStates':{}}
        with self.assertRaises(DriverRuntimeError): assert_exit_snapshot(state)
        state['rawModeStates']={'1000':2,'1002':2,'1003':2,'1006':2}
        assert_exit_snapshot(state)
        state['rawModeStates']['1006']=1
        with self.assertRaises(DriverRuntimeError): assert_exit_snapshot(state)

    def test_unsupported_encoding_cannot_remain_enabled_after_teardown(self):
        from driver.mouse_scenarios.evidence import assert_lifecycle
        records=[{'kind':'sequence','label':label,'bytes':list(sequence.encode())} for label,sequence in
                 [('setup','\x1b[?1000h\x1b[?1002h\x1b[?1006h'), ('teardown','\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l')]]
        records += [{'kind':'mode_reply','phase':phase,'mode':mode,'is_absent':False,
                     'state':1 if phase=='setup' and mode in [1002,1006] else 2}
                    for phase in ['setup','teardown'] for mode in [9,1000,1002,1003,1005,1006,1015,1016]]
        next(r for r in records if r.get('mode')==1005 and r.get('phase')=='teardown')['state']=1
        with self.assertRaises(DriverRuntimeError): assert_lifecycle(records,True)

    def test_tmux_unknown_format_reply_is_preserved_and_differs_from_absence(self):
        from driver.mouse_scenarios.evidence import assert_lifecycle
        records=[{'kind':'sequence','label':label,'bytes':list(sequence.encode())} for label,sequence in
                 [('setup','\x1b[?1000h\x1b[?1002h\x1b[?1006h'), ('teardown','\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l')]]
        modes=[9,1000,1002,1003,1005,1006,1015,1016]
        for phase,states in [('setup',[0,2,1,2,2,1,0,0]), ('teardown',[0,2,2,2,2,2,0,0])]:
            records += [{'kind':'mode_reply','phase':phase,'mode':mode,'state':state,'is_absent':False} for mode,state in zip(modes,states)]
        assert_lifecycle(records,True)
        unknown=next(record for record in records if record.get('mode')==9)
        unknown.update(state=None,is_absent=True)
        with self.assertRaises(DriverRuntimeError): assert_lifecycle(records,True)


class GestureEvidenceTests(unittest.TestCase):
    """Every scenario must reject absent evidence, rather than just dispatch."""
    def test_missing_evidence_cannot_pass_pointer_scenarios(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        steps = {name: [] for name in ['hover','passHover','paneModes','left','right','tab','divider','drag','word','line','history','wheel','click','keyboard','shift','command']}
        steps['beforeEnd'] = None
        steps['option'] = steps['option_command'] = {'clipboard':'wrong','records':[]}
        for scenario in ['x3','x4','x5','x6','x7','x8','x9','x10','x11','x12','x13']:
            with self.subTest(scenario=scenario), self.assertRaises(DriverRuntimeError):
                assert_gesture(scenario, steps)

    def test_wrong_copy_and_keyboard_mouse_input_are_rejected(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        copy_report = {'kind': 'report', 'outcome': {'kind': 'Copy', 'target': 'left', 'text': 'file.rs:12'}}
        assert_gesture('x13', {'keyboard': [copy_report]})
        wrong = copy.deepcopy(copy_report)
        wrong['outcome']['text'] = 'file'
        for records in [[wrong], [], [copy_report, {'kind': 'event', 'event': {'kind': 'Mouse'}}]]:
            with self.assertRaises(DriverRuntimeError):
                assert_gesture('x13', {'keyboard': records})

    def test_context_menu_rejects_app_events_without_waiting_for_them(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        assert_gesture('x14', {'right':[], 'control':[]})
        for label in ['right','control']:
            steps = {'right':[], 'control':[]}
            steps[label] = [{'kind':'event','event':{'kind':'Mouse','mouse_kind':'Down(Left)'}}]
            with self.assertRaises(DriverRuntimeError):
                assert_gesture('x14',steps)

    def test_one_wrong_forwarded_byte_fails_an_otherwise_valid_pane_gesture(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        def forwards(*sequences):
            return [{'kind':'report','outcome':{'kind':'Forward','target':'right','bytes':list(sequence.encode())}}
                    for sequence in sequences]
        steps = {'click':forwards('\x1b[<0;3;3M', '\x1b[<0;3;3m'),
                 'drag':forwards('\x1b[<0;3;3M', '\x1b[<32;7;5M', '\x1b[<0;7;5m'),
                 'wheel':forwards('\x1b[<65;3;3M')}
        assert_gesture('x10', steps)
        wrong = copy.deepcopy(steps)
        wrong['click'][0]['outcome']['bytes'][-1] = ord('m')
        with self.assertRaisesRegex(DriverRuntimeError, 'Unexpected pane forwarding'):
            assert_gesture('x10', wrong)

    def test_one_wrong_wheel_sign_fails_an_otherwise_valid_wheel_gesture(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        steps = {target:[{'kind':'report','outcome':{'kind':'Wheel','target':target,'rows':rows,'columns':0}}]
                 for target, rows in [('left', 3), ('right', -3)]}
        assert_gesture('x8', steps)
        wrong = copy.deepcopy(steps)
        wrong['right'][0]['outcome']['rows'] = 3
        with self.assertRaisesRegex(DriverRuntimeError, 'Wrong signed wheel step right'):
            assert_gesture('x8', wrong)

    def test_natural_scrolling_reverses_received_steps_for_same_hardware_pulses(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        steps={target:[{'kind':'report','outcome':{'kind':'Wheel','target':target,'rows':rows,'columns':0}}] for target,rows in [('left',-3),('right',3)]}
        assert_gesture('x8',steps,is_natural_scrolling=True)
        with self.assertRaises(DriverRuntimeError): assert_gesture('x8',steps)


class ModifierEvidenceTests(unittest.TestCase):
    def test_native_selection_cannot_mutate_app_selection(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        steps={}
        for name,modifiers in [('shift','KeyModifiers(SHIFT)'),('command','KeyModifiers(ALT)')]:
            steps[name]=[{'kind':'event','event':{'kind':'Mouse','mouse_kind':kind,'modifiers':modifiers}} for kind in ['Down(Left)','Drag(Left)','Up(Left)']]
            steps[name].append({'kind':'report','outcome':{'kind':'Copy','target':'right','text':'right'}})
        steps['option']={'clipboard':'alpha','records':[{'kind':'selection','selection':{'target':'left'}}]}
        steps['option_command']={'clipboard':'alp\nbet\ngam','records':[]}
        with self.assertRaises(DriverRuntimeError): assert_gesture('x11',steps)

    def test_tmux38_command_down_up_is_measured_without_inventing_drag_or_copy(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        steps={}
        for name,modifier,kinds in [('shift','KeyModifiers(SHIFT)',['Down(Left)','Drag(Left)','Up(Left)']), ('command','KeyModifiers(ALT)',['Down(Left)','Up(Left)'])]:
            steps[name]=[{'kind':'event','event':{'kind':'Mouse','mouse_kind':kind,'modifiers':modifier}} for kind in kinds]
        steps['shift'].append({'kind':'report','outcome':{'kind':'Copy','target':'right','text':'right'}})
        steps['command'].append({'kind':'selection','selection':{'target':'right','stage':'Pressed','range':{'start':{'line':0,'column':0},'end':{'line':0,'column':0}}}})
        steps['option']={'clipboard':'alpha','records':[]}
        steps['option_command']={'clipboard':'alp\nbet\ngam','records':[]}
        assert_gesture('x11',steps,tmux_version='tmux 3.8')
        with self.assertRaises(DriverRuntimeError): assert_gesture('x11',steps)
        steps['command'].append({'kind':'report','outcome':{'kind':'Copy','target':'right','text':'right'}})
        with self.assertRaises(DriverRuntimeError): assert_gesture('x11',steps,tmux_version='tmux 3.8')

    def test_filtered_command_requires_right_pressed_zero_range_evidence(self):
        from driver.mouse_scenarios.evidence import assert_gesture
        steps={}
        for name,modifier,kinds in [('shift','KeyModifiers(SHIFT)',['Down(Left)','Drag(Left)','Up(Left)']), ('command','KeyModifiers(ALT)',['Down(Left)','Up(Left)'])]:
            steps[name]=[{'kind':'event','event':{'kind':'Mouse','mouse_kind':kind,'modifiers':modifier}} for kind in kinds]
        steps['shift'].append({'kind':'report','outcome':{'kind':'Copy','target':'right','text':'right'}})
        steps['option']={'clipboard':'alpha','records':[]}
        steps['option_command']={'clipboard':'alp\nbet\ngam','records':[]}
        selection={'target':'right','stage':'Pressed','range':{'start':{'line':0,'column':0},'end':{'line':0,'column':0}}}
        valid={'kind':'selection','selection':selection}
        events=copy.deepcopy(steps['command'])
        steps['command']=events+[valid]
        assert_gesture('x11',steps,tmux_version='tmux 3.8')
        wrong_target={'kind':'selection','selection':{**selection,'target':'left'}}
        bad_windows=[[],[{'kind':'selection','selection':None}],
                     [{'kind':'selection','selection':None}]*2,
                     [{'kind':'selection','selection':{}}],[wrong_target],
                     [valid,wrong_target],
                     [{'kind':'selection','selection':{**selection,'stage':'Dragging'}}],
                     [{'kind':'selection','selection':{**selection,'range':{'start':{'line':0,'column':0},'end':{'line':1,'column':0}}}}]]
        for window in bad_windows:
            with self.subTest(window=window):
                steps['command']=events+window
                with self.assertRaises(DriverRuntimeError): assert_gesture('x11',steps,tmux_version='tmux 3.8')


if __name__ == '__main__':
    unittest.main()
