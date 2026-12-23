"""The persistent VNC bridge: held input, acknowledgments and cleanup."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from driver.cli_args import DriverRuntimeError
from driver.mouse_scenarios.vnc_bridge import PersistentLabVnc

from .fake_vnc_controller import create_fake_vnc_controller

# Records each release with the pointer position and held state it saw.
RELEASE_RECORDING_API = '''
import json, os, pathlib
class Client:
    def __init__(self): self.x=0; self.y=0; self.held=False
    def mouseMove(self,x,y): self.x=x; self.y=y
    def mouseDown(self,button): self.held=True
    def mouseUp(self,button):
        path=pathlib.Path(os.environ['STATE_PATH'])
        releases=json.loads(path.read_text()) if path.exists() else []
        releases.append({'held':self.held,'position':[self.x,self.y]})
        path.write_text(json.dumps(releases))
        self.held=False
    def keyDown(self,key): pass
    def keyUp(self,key): pass
    def keyPress(self,key): pass
    def disconnect(self): pass
def connect(*args,**kwargs): return Client()
def shutdown(): pass
'''


class PersistentVncTests(unittest.TestCase):
    def test_held_pointer_state_survives_acknowledged_commands(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            state = root/'releases.json'
            vnc_controller = create_fake_vnc_controller(
                root, RELEASE_RECORDING_API, {'PYTHONPATH':str(root), 'STATE_PATH':str(state)})
            with PersistentLabVnc(vnc_controller) as vnc:
                vnc.run_tokens(['move','100','150','mousedown','1'])
                vnc.run_tokens(['move','200','300'])
                vnc.run_tokens(['mouseup','1'])
                vnc.send_fence_key()
            self.assertEqual(json.loads(state.read_text()), [{'held':True, 'position':[200,300]}])

    def test_bootstrap_failure_closes_owned_process_and_streams(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            vnc_controller=create_fake_vnc_controller(
                root, "def connect(*arguments,**options): raise RuntimeError('bootstrap failed')\n", {'PYTHONPATH':str(root)})
            vnc=PersistentLabVnc(vnc_controller)
            import subprocess
            original_popen=subprocess.Popen
            with tempfile.TemporaryFile(mode='w+t') as diagnostics:
                def start_with_captured_diagnostic(*args,**kwargs):
                    kwargs['stderr']=diagnostics
                    return original_popen(*args,**kwargs)
                with mock.patch('driver.mouse_scenarios.vnc_bridge.subprocess.Popen',side_effect=start_with_captured_diagnostic):
                    with self.assertRaises(DriverRuntimeError):
                        with vnc: pass
                diagnostics.seek(0)
                diagnostic=diagnostics.read()
                self.assertTrue(diagnostic.startswith('Traceback (most recent call last):'))
                self.assertTrue(diagnostic.endswith('RuntimeError: bootstrap failed\n'))
                self.assertEqual(diagnostic.count('Traceback'),1)
            self.assertIsNotNone(vnc.process.poll())
            self.assertTrue(vnc.process.stdin.closed)
            self.assertTrue(vnc.process.stdout.closed)

    def test_partial_acknowledgment_times_out_without_blocking_readline(self):
        import os
        import queue
        import threading
        read_fd,write_fd=os.pipe()
        outcomes=queue.Queue()
        try:
            os.write(write_fd,b'{"ok":')
            with os.fdopen(read_fd,'r') as reader:
                vnc=PersistentLabVnc(mock.Mock())
                vnc.process=mock.Mock(stdout=reader)
                def wait_for_acknowledgment():
                    try: vnc._response(.05)
                    except BaseException as error: outcomes.put(error)
                    else: outcomes.put(None)
                worker=threading.Thread(target=wait_for_acknowledgment)
                worker.start()
                try:
                    try: outcome=outcomes.get(timeout=.5)
                    except queue.Empty:
                        os.close(write_fd);write_fd=None
                        self.fail('Partial acknowledgment exceeded its bounded timeout.')
                    self.assertIsInstance(outcome,DriverRuntimeError)
                finally:
                    if write_fd is not None: os.close(write_fd);write_fd=None
                    worker.join(timeout=.5)
                    self.assertFalse(worker.is_alive())
        finally:
            if write_fd is not None: os.close(write_fd)

    def test_exception_shutdown_releases_held_modifiers_and_mouse_button(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            state=root/'state.json'
            vnc_controller=create_fake_vnc_controller(root, '''
import json,os,pathlib
class Client:
    def __init__(self): self.keys=set();self.buttons=set()
    def keyDown(self,key): self.keys.add(key)
    def keyUp(self,key): self.keys.remove(key)
    def mouseDown(self,button): self.buttons.add(button)
    def mouseUp(self,button): self.buttons.remove(button)
    def disconnect(self):
        assert not self.keys and not self.buttons
        pathlib.Path(os.environ['STATE_PATH']).write_text(json.dumps({'released':True}))
def connect(*arguments,**options): return Client()
def shutdown(): pass
''', {'PYTHONPATH':str(root),'STATE_PATH':str(state)})
            with self.assertRaises(DriverRuntimeError):
                with PersistentLabVnc(vnc_controller) as vnc:
                    vnc.run_tokens(['keydown','meta','keydown','alt','mousedown','1'])
                    raise DriverRuntimeError('injected gesture failure','test')
            self.assertEqual(vnc.process.returncode,0)
            self.assertEqual(json.loads(state.read_text()),{'released':True})


if __name__ == '__main__':
    unittest.main()
