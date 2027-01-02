/**
 * Holds a proof group's probe, unchanged, between two of its sections: the
 * launcher starts it stopped (suspend_exec.c) and a debugger runs it to the
 * entry of its background color section (hold_probe.py). Needs macOS with
 * developer mode enabled (`DevToolsSecurity -status`).
 */

import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as pause } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const LAUNCHER_SOURCE = fileURLToPath(new URL('./suspend_exec.c', import.meta.url));
const HOLD_SCRIPT = fileURLToPath(new URL('./hold_probe.py', import.meta.url));

/** Compiles the launcher into `directory` and returns its path. */
export function buildLauncher(directory) {
  const launcher = path.join(directory, 'x');
  execFileSync('cc', ['-Wall', '-Werror', '-o', launcher, LAUNCHER_SOURCE]);
  return launcher;
}

const buildLldbCommand = (pid) => [
  'lldb', '--no-lldbinit', '--batch',
  '-o', `command script import "${HOLD_SCRIPT}"`, '-o', `hold_probe ${pid}`,
];

/** The debugger, and `answer(word)` for its next line of the protocol. */
function startDebugger([program, ...programArgs]) {
  const child = spawn(program, programArgs, { stdio: ['pipe', 'pipe', 'ignore'] });
  const lines = createInterface({ input: child.stdout });
  const closed = new Promise((resolve) => { child.on('close', resolve).on('error', resolve); });
  child.stdin.on('error', () => {});
  const answers = lines[Symbol.asyncIterator]();
  const answer = async (word) => {
    for (;;) {
      const { value, done } = await answers.next();
      if (done) throw new Error(`the debugger ended without ${word}`);
      if (value.startsWith('NOHOLD')) throw new Error(`the probe was not held: ${value.slice(7)}`);
      if (value.split(' ')[0] === word) return value;
    }
  };
  return { child, closed, answer };
}

const readHeldPid = (directory) => {
  const heldPath = directory === null ? null : path.join(directory, 'held');
  if (heldPath === null || !fs.existsSync(heldPath)) return null;
  const [, pid] = fs.readFileSync(heldPath, 'utf8').match(/^([0-9]+)\n$/) ?? [];
  return pid === undefined ? null : Number(pid);
};

function killProbe(pid) {
  try {
    process.kill(pid, 'SIGKILL');
  } catch (error) {
    if (error.code !== 'ESRCH') throw error;
  }
}

/**
 * The hold of one probe. `hold(readDirectory)` resolves once the probe of that
 * run directory is held, `resume()` once it runs on, and `stop()` ends both the
 * debugger and a probe that has not ended.
 */
export function createProbeHold({ debuggerCommand = buildLldbCommand } = {}) {
  let isStopped = false;
  let session = null;
  let directory = null;
  return {
    async hold(readDirectory) {
      let pid = null;
      while (pid === null) {
        if (isStopped) throw new Error('stopped before the program was held');
        directory = readDirectory();
        pid = readHeldPid(directory);
        if (pid === null) await pause(10);
      }
      session = startDebugger(debuggerCommand(pid));
      await session.answer('HELD');
    },
    async resume() {
      session.child.stdin.write('release\n');
      await session.answer('RELEASED');
    },
    async stop() {
      isStopped = true;
      // The debugger goes first: a probe killed under it stays defunct, and
      // its pane's shell keeps waiting for it.
      if (session !== null) {
        if (session.child.exitCode === null) session.child.kill('SIGKILL');
        await session.closed;
      }
      const pid = readHeldPid(directory);
      // A run with a status has ended, and its process ID may belong to another.
      if (pid !== null && !fs.existsSync(path.join(directory, 'exit_code'))) killProbe(pid);
    },
  };
}
