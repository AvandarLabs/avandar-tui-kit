/**
 * One program in an unfocused Orca terminal, alone or in a private tmux server.
 */

import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  buildReadySentinelPath,
  readCompleteJsonLines,
  readJsonLines,
  waitForLogRecords,
} from '../../../xterm/src/ready_waiter.mjs';
import { toShellQuoted } from '../../../xterm/src/shell_quote.mjs';
import {
  buildStartMarkerPrefix, describeMissingStatus, readProofLane, recordCreateReturn, recordCreateStart,
  recordProofRequest, recordProofState, reportInterval, saveTerminalText,
} from './run_record.mjs';

const REPOSITORY_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)), '..', '..', '..', '..',
);
const COLOR_GATE_PATH = fileURLToPath(new URL('color_gate.mjs', import.meta.url));

/**
 * Returns what `binary` printed. It runs in a process group of its own, so a
 * signal for the runner's group cannot cut off a call that opens or closes a
 * terminal.
 */
function runInOwnGroup(binary, binaryArgs, { timeoutMs, abortSignal }) {
  return new Promise((resolve, reject) => {
    const child = spawn(binary, binaryArgs, {
      detached: process.platform !== 'win32', stdio: ['ignore', 'pipe', 'pipe'],
      timeout: timeoutMs, signal: abortSignal,
    });
    const output = { stdout: '', stderr: '' };
    ['stdout', 'stderr'].forEach((streamName) => {
      child[streamName].setEncoding('utf8').on('data', (text) => { output[streamName] += text; });
    });
    child.on('error', reject);
    child.on('close', (status) => {
      if (status === 0) resolve(output.stdout);
      else reject(new Error(`Command failed: ${binary} ${binaryArgs.join(' ')}\n${output.stderr}`));
    });
  });
}

/**
 * Talks to one Orca command line, which is asked for JSON every time.
 * `abortSignal` cuts off every call except the two that open and close a
 * terminal.
 */
export function createOrcaDriver({ orcaBinary, title, timeoutMs, abortSignal }) {
  const call = async (callArgs, callTimeoutMs = timeoutMs) => {
    const isEssential = ['create', 'close'].includes(callArgs[0]);
    const stdout = await runInOwnGroup(orcaBinary, ['terminal', ...callArgs, '--json'],
      { timeoutMs: callTimeoutMs, abortSignal: isEssential ? undefined : abortSignal });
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
    /** The rendered screen, and the retained output behind it. */
    async readTranscripts(handle) {
      const read = (readArgs) => call(['read', '--terminal', handle, ...readArgs])
        .catch((error) => ({ error: error.message }));
      return { screen: await read(['--screen']), scrollback: await read(['--limit', '2000']) };
    },
    send: (handle, text) => call(['send', '--terminal', handle, '--text', text]),
    async waitExit(handle) {
      // Orca gets more time to answer than the wait it is asked for.
      const { wait } = await call(
        ['wait', '--terminal', handle, '--for', 'exit', '--timeout-ms', String(timeoutMs)], timeoutMs * 2);
      assert.equal(wait?.satisfied, true, `the terminal did not exit within ${timeoutMs}ms`);
    },
    // Orca can drop the pane of a program that has ended. '--tab' then finds
    // none, while the terminal itself still has to be closed.
    close: (handle) => call(['close', '--terminal', handle, '--tab'])
      .catch(() => call(['close', '--terminal', handle])),
  };
}

/**
 * Reads the log: every line once the program has ended, and only whole lines
 * before.
 */
function readLog({ logPath, exitPath }) {
  const hasEnded = fs.existsSync(exitPath) && fs.existsSync(logPath);
  return hasEnded ? readJsonLines(logPath) : readCompleteJsonLines(logPath);
}

/**
 * Waits for a value from the log, and fails at once when the program has ended.
 */
async function waitForRecords({ logPath, exitPath, timeoutMs }, selectValue, description) {
  const found = await waitForLogRecords(logPath, (records) => {
    const value = selectValue(records) ?? null;
    if (value !== null) return { value };
    // Read again: the program may have written its last records just before it
    // ended.
    if (!fs.existsSync(exitPath)) return null;
    // A throw here would count as 'not yet' until the wait timed out.
    try {
      return { value: selectValue(readLog({ logPath, exitPath })) ?? null };
    } catch (error) {
      return { error };
    }
  }, { timeoutMs, description });
  if (found.error) throw found.error;
  assert.notEqual(found.value, null, `the program exited before ${description}`);
  return found.value;
}

/** A file of the run, as the pane names it: see `buildStartMarkerPrefix`. */
const toPaneFile = (fileName) => `"$d/${fileName}"`;

/**
 * The command that holds a tmux pane's program back until tmux can answer color
 * queries (`color_gate.mjs`). It is empty without tmux. A timed batch also
 * marks its ready time, and names Node and the gate once, as `$n` and `$g`, to
 * mark its end time with them.
 */
function createColorGate({ tmuxMode, timeoutMs, isTimedBatch }) {
  if (tmuxMode === null) return { prefix: '', endMark: '' };
  const [node, gate] = [process.execPath, COLOR_GATE_PATH].map(toShellQuoted);
  // Half of the run's own wait, so a gate that fails is still reported.
  const waitMs = `${Math.ceil(timeoutMs / 2)}`;
  const logRedirect = `2>${toPaneFile('color_gate.log')} && `;
  if (!isTimedBatch) return { prefix: `${node} ${gate} ${waitMs} ${logRedirect}`, endMark: '' };
  const interval = toPaneFile('interval');
  return {
    prefix: `n=${node};g=${gate};"$n" "$g" ${waitMs} ${interval} ${logRedirect}`,
    endMark: `; "$n" "$g" end ${interval}`,
  };
}

/** What the pane runs: its start marker, the gate and then the program. */
function buildProgramCommand(runtime, programArgs, { logPath }, launcher) {
  // A proof group holds its probes, so it starts them stopped (probe_hold.mjs).
  const held = launcher === undefined ? [] : [toShellQuoted(launcher), toPaneFile('held')];
  const program = [
    ...held,
    toShellQuoted(runtime.binaryPath), toShellQuoted('--log'), toPaneFile('probe.jsonl'),
    ...programArgs.map(toShellQuoted),
  ].join(' ');
  const { prefix, endMark } = createColorGate(runtime);
  return `${buildStartMarkerPrefix(path.dirname(logPath))}${prefix}${program}; `
    + `echo $?>${toPaneFile('exit_code')}${endMark}`;
}

function wrapInTmux(programCommand, { tmuxBinary, tmuxMode }, socketName) {
  const configPath = path.join(REPOSITORY_ROOT, 'rig', 'tmux', `${tmuxMode}.conf`);
  return ['TMUX=', toShellQuoted(tmuxBinary), '-L', toShellQuoted(socketName), '-f', toShellQuoted(configPath),
    'new-session', toShellQuoted(programCommand)].join(' ');
}

function killTmuxServer(tmuxBinary, socketName) {
  spawnSync(tmuxBinary, ['-L', socketName, 'kill-server'], { stdio: 'ignore' });
  new Set(['/tmp', process.env.TMUX_TMPDIR, process.env.TMPDIR].filter(Boolean)).forEach((root) => {
    fs.rmSync(path.join(root, `tmux-${process.getuid()}`, socketName), { force: true });
  });
}

function createSessionHandle(runtime, driver, terminalHandle, paths, socketName) {
  const waitOptions = { ...paths, timeoutMs: runtime.timeoutMs };
  return {
    ...paths,
    /** Returns every record the program logged so far; see `readLog`. */
    readRecords: () => readLog(paths),
    /**
     * Waits until `selectValue(records)` returns something other than nothing,
     * and returns it.
     */
    waitForRecords: (selectValue, description) => waitForRecords(waitOptions, selectValue, description),
    /** Waits until the program wrote its ready record and its sentinel file. */
    waitForReady: () => waitForRecords(waitOptions, (records) => (
      fs.existsSync(buildReadySentinelPath(paths.logPath)) && records.some((record) => record.kind === 'ready')
        ? records : null), 'readiness'),
    send: (text) => driver.send(terminalHandle, text),
    /**
     * Returns each visible row: tmux's copy of the pane, or what Orca renders.
     */
    async getScreenRows() {
      if (socketName === null) return driver.readRows(terminalHandle);
      const screenText = execFileSync(runtime.tmuxBinary,
        ['-L', socketName, 'capture-pane', '-p', '-t', ':'], { encoding: 'utf8' });
      return screenText.replace(/\n$/, '').split('\n');
    },
    /**
     * Waits for the end of the terminal and returns the program's exit status.
     */
    async waitForExit() {
      const directory = path.dirname(paths.exitPath);
      const saveText = () => saveTerminalText(driver, terminalHandle, directory);
      await driver.waitExit(terminalHandle).catch(async (error) => {
        await saveText();
        throw error;
      });
      if (!fs.existsSync(paths.exitPath)) {
        await saveText();
        assert.fail(describeMissingStatus(directory));
      }
      return Number.parseInt(fs.readFileSync(paths.exitPath, 'utf8'), 10);
    },
  };
}

/**
 * Why a run ended that was told to stop. `isStop` lets the caller exit at once.
 */
class StoppedError extends Error {
  constructor(signalName) {
    super(`stopped by ${signalName}`);
    this.isStop = true;
  }
}

/**
 * Catches the signals that would end the runner until `release` is called.
 * The first one aborts `signal` and rejects `stopped`.
 */
function watchStopSignals() {
  const controller = new AbortController();
  const stop = (signalName) => {
    if (controller.signal.aborted) return;
    process.stderr.write(`\u26a0\ufe0f stopping on ${signalName}, closing the Orca terminal\n`);
    controller.abort(new StoppedError(signalName));
  };
  const stopped = new Promise((_, reject) => {
    controller.signal.addEventListener('abort', () => reject(controller.signal.reason), { once: true });
  });
  stopped.catch(() => {});
  const signalNames = ['SIGHUP', 'SIGINT', 'SIGTERM'];
  signalNames.forEach((signalName) => process.on(signalName, stop));
  return {
    signal: controller.signal,
    stopped,
    release: () => signalNames.forEach((signalName) => process.off(signalName, stop)),
  };
}

/**
 * Removes the tmux server and closes the terminal. A failure of either is only
 * reported.
 */
async function closeSession(driver, terminalHandle, { tmuxBinary }, socketName) {
  try {
    if (socketName !== null) killTmuxServer(tmuxBinary, socketName);
  } catch (error) {
    process.stderr.write(`\u26a0\ufe0f Could not remove the tmux server '${socketName}': ${error.message}\n`);
  } finally {
    if (terminalHandle !== null) {
      await driver.close(terminalHandle).catch((error) => process.stderr.write(
        `\u26a0\ufe0f Could not close the Orca terminal '${terminalHandle}': ${error.message}\n`
        + `  Close it with 'orca terminal close --terminal ${terminalHandle}'.\n`));
    }
  }
}

/**
 * Runs `runtime.binaryPath` with a managed log and `programArgs` in a new Orca
 * terminal and passes the session to `runWithSession`. The terminal and tmux
 * are closed also when a signal stops the runner. The log stays on disk only
 * after a failure, which names it, and in a proof group, whose coordinator
 * removes it once verified.
 */
export async function withOrcaSession(runtime, programArgs, runWithSession) {
  const directory = fs.mkdtempSync(path.join(tmpdir(), 'tuikit-orca.'));
  const paths = { logPath: path.join(directory, 'probe.jsonl'), exitPath: path.join(directory, 'exit_code') };
  const socketName = runtime.tmuxMode === null ? null : `tuikit-orca-${process.pid}-${Date.now().toString(36)}`;
  const proof = runtime.proof === undefined ? readProofLane(process.env) : runtime.proof;
  const programCommand = buildProgramCommand(runtime, programArgs, paths, proof?.launcher);
  const command = socketName === null ? programCommand : wrapInTmux(programCommand, runtime, socketName);
  const stopWatch = watchStopSignals();
  const driver = runtime.driver ?? createOrcaDriver(
    { ...runtime, title: `probe:${runtime.program}`, abortSignal: stopWatch.signal });
  let terminalHandle = null;
  let result;
  try {
    const typedCommand = `${command}; exit`;
    recordCreateStart(directory, typedCommand);
    if (proof !== null) recordProofRequest(directory, proof);
    terminalHandle = await driver.create(typedCommand);
    recordCreateReturn(directory, terminalHandle);
    if (proof !== null) {
      recordProofState(proof.record, 'run.json', { directory, socket: socketName, handle: terminalHandle });
    }
    // A signal during `create` waited for the handle, so the terminal can be
    // closed.
    stopWatch.signal.throwIfAborted();
    const session = createSessionHandle(runtime, driver, terminalHandle, paths, socketName);
    result = await Promise.race([runWithSession(session), stopWatch.stopped]);
    if (proof === null) fs.rmSync(directory, { recursive: true, force: true });
    else recordProofState(proof.record, 'finished.json', { exited: true });
  } catch (error) {
    const failure = stopWatch.signal.aborted ? stopWatch.signal.reason : error;
    failure.recoveryHint ??= `Inspect the preserved log in '${directory}', and Orca with 'orca status --json'.`;
    throw failure;
  } finally {
    await closeSession(driver, terminalHandle, runtime, socketName);
    stopWatch.release();
  }
  // A signal while a passed run was closing still stops the runner.
  stopWatch.signal.throwIfAborted();
  return result;
}

/**
 * Runs a program to its own end and returns its records, which must include
 * `ready`.
 */
export function runToExit(runtime, programArgs) {
  return withOrcaSession(runtime, programArgs, async (session) => {
    assert.equal(await session.waitForExit(), 0, 'exit status of the program');
    assert.ok(fs.existsSync(buildReadySentinelPath(session.logPath)), 'the program never wrote its ready sentinel');
    const records = session.readRecords();
    assert.ok(records.some((record) => record.kind === 'ready'), 'the log has no ready record');
    if (runtime.isTimedBatch) reportInterval(path.join(path.dirname(session.logPath), 'interval'));
    return records;
  });
}
