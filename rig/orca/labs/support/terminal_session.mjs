/** One program in an unfocused Orca terminal, alone or in a private tmux server. */

import assert from 'node:assert/strict';
import { execFile, execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

import {
  buildReadySentinelPath,
  readCompleteJsonLines,
  waitForLogRecords,
} from '../../../xterm/src/ready_waiter.mjs';

const execute = promisify(execFile);
const REPOSITORY_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)), '..', '..', '..', '..',
);
const MAXIMUM_REPLY_BYTES = 4 * 1024 * 1024;

const quote = (value) => `'${String(value).replaceAll("'", "'\\''")}'`;

/** Talks to one Orca command line, which is asked for JSON every time. */
export function createOrcaDriver({ orcaBinary, title, timeoutMs }) {
  const call = async (callArgs, callTimeoutMs = timeoutMs) => {
    const { stdout } = await execute(orcaBinary, ['terminal', ...callArgs, '--json'],
      { maxBuffer: MAXIMUM_REPLY_BYTES, timeout: callTimeoutMs });
    const reply = JSON.parse(stdout);
    assert.notEqual(reply.ok, false, `orca terminal ${callArgs[0]} failed`);
    return reply.result;
  };
  return {
    async create(command) {
      const { terminal } = await call(
        ['create', '--worktree', `path:${REPOSITORY_ROOT}`, '--title', title, '--command', command]);
      assert.ok(terminal?.handle, 'orca terminal create returned no handle');
      return terminal.handle;
    },
    async readRows(handle) {
      const { terminal } = await call(['read', '--terminal', handle, '--screen']);
      assert.equal(terminal?.source, 'screen', 'Orca returned no rendered screen');
      return terminal.tail;
    },
    send: (handle, text) => call(['send', '--terminal', handle, '--text', text]),
    async waitExit(handle) {
      // Orca gets more time to answer than the wait it is asked for.
      const { wait } = await call(
        ['wait', '--terminal', handle, '--for', 'exit', '--timeout-ms', String(timeoutMs)], timeoutMs * 2);
      assert.equal(wait?.satisfied, true, `the terminal did not exit within ${timeoutMs}ms`);
    },
    close: (handle) => call(['close', '--terminal', handle, '--tab']),
  };
}

/** Waits for a value from the log, and fails at once when the program has ended. */
async function waitForRecords({ logPath, exitPath, timeoutMs }, selectValue, description) {
  const found = await waitForLogRecords(logPath, (records) => {
    const value = selectValue(records) ?? null;
    if (value !== null) return { value };
    // Read again: the program may have written its last records just before it ended.
    return fs.existsSync(exitPath) ? { value: selectValue(readCompleteJsonLines(logPath)) ?? null } : null;
  }, { timeoutMs, description });
  assert.notEqual(found.value, null, `the program exited before ${description}`);
  return found.value;
}

function buildProgramCommand({ binaryPath, programArgs }, { logPath, exitPath }) {
  const program = [binaryPath, '--log', logPath, ...programArgs].map(quote).join(' ');
  return `${program}; printf '%s\\n' "$?" > ${quote(exitPath)}`;
}

function wrapInTmux(programCommand, { tmuxBinary, tmuxMode }, socketName) {
  const configPath = path.join(REPOSITORY_ROOT, 'rig', 'tmux', `${tmuxMode}.conf`);
  return ['TMUX=', quote(tmuxBinary), '-L', quote(socketName), '-f', quote(configPath),
    'new-session', quote(programCommand)].join(' ');
}

function killTmuxServer(tmuxBinary, socketName) {
  spawnSync(tmuxBinary, ['-L', socketName, 'kill-server'], { stdio: 'ignore' });
  for (const root of new Set(['/tmp', process.env.TMUX_TMPDIR, process.env.TMPDIR].filter(Boolean))) {
    fs.rmSync(path.join(root, `tmux-${process.getuid()}`, socketName), { force: true });
  }
}

function createSessionHandle(runtime, driver, terminalHandle, paths, socketName) {
  const waitOptions = { ...paths, timeoutMs: runtime.timeoutMs };
  return {
    ...paths,
    /** Returns every whole record the program logged so far. */
    readRecords: () => readCompleteJsonLines(paths.logPath),
    /** Waits until `selectValue(records)` returns something other than nothing, and returns it. */
    waitForRecords: (selectValue, description) => waitForRecords(waitOptions, selectValue, description),
    /** Waits until the program wrote its ready record and its sentinel file. */
    waitForReady: () => waitForRecords(waitOptions, (records) => (
      fs.existsSync(buildReadySentinelPath(paths.logPath)) && records.some((record) => record.kind === 'ready')
        ? records : null), 'readiness'),
    send: (text) => driver.send(terminalHandle, text),
    /** Returns each visible row: tmux's copy of the pane, or what Orca renders. */
    async getScreenRows() {
      if (socketName === null) return driver.readRows(terminalHandle);
      const screenText = execFileSync(runtime.tmuxBinary,
        ['-L', socketName, 'capture-pane', '-p', '-t', ':'], { encoding: 'utf8' });
      return screenText.replace(/\n$/, '').split('\n');
    },
    /** Waits for the end of the terminal and returns the program's exit status. */
    async waitForExit() {
      await driver.waitExit(terminalHandle);
      assert.ok(fs.existsSync(paths.exitPath), 'the program exited without recording an exit status');
      return Number.parseInt(fs.readFileSync(paths.exitPath, 'utf8'), 10);
    },
  };
}

/** Fails `work` when the runner is told to stop, so its terminal is still closed. */
async function failOnSignal(work) {
  let stop = () => {};
  const stopped = new Promise((_, reject) => {
    stop = (signalName) => reject(new Error(`stopped by ${signalName}`));
  });
  const signalNames = ['SIGINT', 'SIGTERM'];
  signalNames.forEach((signalName) => process.on(signalName, stop));
  try {
    return await Promise.race([work, stopped]);
  } finally {
    signalNames.forEach((signalName) => process.off(signalName, stop));
  }
}

/**
 * Runs `runtime.binaryPath` with a managed log and `programArgs` in a new Orca
 * terminal and passes the session to `runWithSession`. The terminal and tmux are
 * always closed. The log stays on disk only after a failure, which names it.
 */
export async function withOrcaSession(runtime, programArgs, runWithSession) {
  const driver = runtime.driver ?? createOrcaDriver({ ...runtime, title: `probe:${runtime.program}` });
  const directory = fs.mkdtempSync(path.join(tmpdir(), 'tuikit-orca.'));
  const paths = { logPath: path.join(directory, 'probe.jsonl'), exitPath: path.join(directory, 'exit_code') };
  const socketName = runtime.tmuxMode === null ? null : `tuikit-orca-${process.pid}-${Date.now().toString(36)}`;
  const programCommand = buildProgramCommand({ binaryPath: runtime.binaryPath, programArgs }, paths);
  const command = socketName === null ? programCommand : wrapInTmux(programCommand, runtime, socketName);
  let terminalHandle = null;
  try {
    terminalHandle = await driver.create(`${command}; exit`);
    const session = createSessionHandle(runtime, driver, terminalHandle, paths, socketName);
    const result = await failOnSignal(runWithSession(session));
    fs.rmSync(directory, { recursive: true, force: true });
    return result;
  } catch (error) {
    error.recoveryHint ??= `Inspect the preserved log in '${directory}', and Orca with 'orca status --json'.`;
    throw error;
  } finally {
    if (socketName !== null) killTmuxServer(runtime.tmuxBinary, socketName);
    if (terminalHandle !== null) await driver.close(terminalHandle).catch(() => {});
  }
}

/** Runs a program to its own end and returns its records, which must include `ready`. */
export function runToExit(runtime, programArgs) {
  return withOrcaSession(runtime, programArgs, async (session) => {
    assert.equal(await session.waitForExit(), 0, 'exit status of the program');
    assert.ok(fs.existsSync(buildReadySentinelPath(session.logPath)), 'the program never wrote its ready sentinel');
    const records = session.readRecords();
    assert.ok(records.some((record) => record.kind === 'ready'), 'the log has no ready record');
    return records;
  });
}
