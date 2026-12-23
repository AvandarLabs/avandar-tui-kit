"""One persistent vncdotool connection for a whole mouse_lab session."""
from __future__ import annotations

import json
import os
from pathlib import Path
import select
import shlex
import subprocess
import sys
import time

from driver.cli_args import DriverRuntimeError
from driver.mouse_scenarios.require import require

# One RFB connection retains coordinates, held buttons, and modifiers between
# condition waits. Separate vncdo processes each start with an empty mask at 0,0.
VNC_BRIDGE = r'''import json, sys
from vncdotool import api
config=json.loads(sys.stdin.readline())
client=api.connect(config['server'],password=config['password'],timeout=15)
held_keys=set()
held_buttons=set()
try:
    print(json.dumps({'ready':True}),flush=True)
    for line in sys.stdin:
        tokens=json.loads(line)
        index=0
        try:
            while index<len(tokens):
                command=tokens[index]; index+=1
                if command=='move':
                    client.mouseMove(int(tokens[index]),int(tokens[index+1])); index+=2
                elif command in ('mousedown','mouseup','click'):
                    button=int(tokens[index]); index+=1
                    if command!='mouseup': held_buttons.add(button); client.mouseDown(button)
                    if command!='mousedown': client.mouseUp(button); held_buttons.discard(button)
                elif command in ('key','keydown','keyup'):
                    key=tokens[index]; index+=1
                    if command=='key': client.keyPress(key)
                    elif command=='keydown': held_keys.add(key); client.keyDown(key)
                    else: client.keyUp(key); held_keys.discard(key)
                else: raise ValueError('Unsupported VNC command '+command)
            print(json.dumps({'ok':True}),flush=True)
        except Exception as error:
            print(json.dumps({'error':str(error)}),flush=True)
finally:
    cleanup_errors=[]
    def attempt_cleanup(action, *arguments):
        try: action(*arguments)
        except Exception as error: cleanup_errors.append(str(error))
    for key in held_keys: attempt_cleanup(client.keyUp,key)
    for button in held_buttons: attempt_cleanup(client.mouseUp,button)
    attempt_cleanup(client.disconnect)
    attempt_cleanup(api.shutdown)
    if cleanup_errors:
        print('Persistent VNC cleanup failed: '+'; '.join(cleanup_errors),file=sys.stderr,flush=True)
        sys.exit(1)
'''


class PersistentLabVnc:
    """Acknowledged vncdotool IPC, keeping button state alive through log waits.

    `execute_session` wraps each lab session in one, so a drag can hold the
    button while the driver waits on the lab's log between moves.
    """

    def __init__(self, original):
        self.original = original
        self.process = None
        self._response_buffer = b""

    def __enter__(self):
        launcher_line = Path(self.original.vncdo_bin).read_text().splitlines()[0]
        interpreter = shlex.split(launcher_line[2:])
        self.process = subprocess.Popen(
            [*interpreter, '-u', '-c', VNC_BRIDGE],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            env=self.original.env,
        )
        endpoint = self.original.endpoint
        try:
            config = {'server': f'{endpoint.host}::{endpoint.port}', 'password': endpoint.password}
            self.process.stdin.write(json.dumps(config) + '\n')
            self.process.stdin.flush()
            self._response(15)
            return self
        except BaseException:
            self.__exit__(*sys.exc_info())
            raise

    def _response(self, timeout):
        deadline = time.monotonic() + timeout
        while b"\n" not in self._response_buffer:
            remaining = max(0, deadline - time.monotonic())
            require(
                select.select([self.process.stdout], [], [], remaining)[0],
                'Persistent VNC acknowledgment timed out.',
            )
            chunk = os.read(self.process.stdout.fileno(), 4096)
            require(bool(chunk), 'Persistent VNC connection exited unexpectedly.')
            self._response_buffer += chunk
        line, self._response_buffer = self._response_buffer.split(b"\n", 1)
        response = json.loads(line)
        require('error' not in response, f'Persistent VNC input failed: {response.get("error")}.')

    def run_tokens(self, tokens, timeout_seconds=15):
        """Sends tokens to the owned RFB connection and waits for acknowledgment."""
        if not tokens:
            return
        self.process.stdin.write(json.dumps(list(tokens)) + '\n')
        self.process.stdin.flush()
        self._response(timeout_seconds)

    def send_fence_key(self):
        """Sends F2 through the same ordered RFB connection."""
        self.run_tokens(['key', 'f2'])

    def calibrate_modifiers(self, vm):
        """Uses the existing CoreGraphics calibration and its cached mapping."""
        return self.original.calibrate_modifiers(vm)

    def __exit__(self, _error_type=None, original_error=None, _traceback=None):
        cleanup_errors = []
        self._attempt_cleanup(cleanup_errors, 'stdin close', self.process.stdin.close)
        self._reap_process(cleanup_errors)
        self._attempt_cleanup(cleanup_errors, 'stdout close', self.process.stdout.close)
        if self.process.returncode not in (None, 0):
            cleanup_errors.append(f'child exit status {self.process.returncode}')
        if cleanup_errors:
            description = 'Persistent VNC cleanup failed: ' + '; '.join(cleanup_errors) + '.'
            if original_error is not None:
                description += f' Original failure: {original_error}.'
            raise DriverRuntimeError(
                description,
                'Inspect the VNC child diagnostics and guest held-input state.',
            ) from original_error

    def _reap_process(self, cleanup_errors):
        try:
            self.process.wait(timeout=15)
        except subprocess.TimeoutExpired:
            cleanup_errors.append('child shutdown timed out')
            self._attempt_cleanup(cleanup_errors, 'child kill', self.process.kill)
            self._attempt_cleanup(cleanup_errors, 'child reap', lambda: self.process.wait(timeout=5))
        except Exception as error:
            cleanup_errors.append(f'child wait: {error}')

    @staticmethod
    def _attempt_cleanup(cleanup_errors, label, action):
        try:
            action()
        except Exception as error:
            cleanup_errors.append(f'{label}: {error}')
