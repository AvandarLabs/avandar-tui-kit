import assert from 'node:assert/strict';
import { once } from 'node:events';
import { spawn, spawnSync } from 'node:child_process';
import { Worker } from 'node:worker_threads';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

import {
  reclaimPtyChild,
  runOwnedCleanupCase,
  waitForCleanupPhase,
} from '../fixtures/windows_pty_cleanup.mjs';
import { createBridgeServer } from '../../src/bridge_server.mjs';
import {
  buildSanitizedPtyEnv,
  startBridgeAndPtySession,
  startPtySession,
} from '../../src/pty_session.mjs';
import { countActiveTimers } from './active_timers.mjs';

function createCleanupPtyFixture(testContext, options = {}) {
  const events = [];
  const worker = new Worker(`
    const { parentPort } = require('node:worker_threads');
    parentPort.once('message', () => parentPort.close());
  `, { eval: true });
  const workerExit = once(worker, 'exit');
  testContext.after(() => worker.terminate());
  let triggerExit;
  const conoutWorker = {
    dispose() {
      events.push('worker-dispose');
      if (options.workerError) throw new Error('worker disposal failed');
      worker.postMessage('dispose');
    },
  };
  const ptyProcess = {
    pid: 4242,
    _agent: {
      _conoutSocketWorker: conoutWorker,
      _inSocket: { destroy() {
        events.push('input-destroy');
        if (options.socketError) throw new Error('input destruction failed');
      } },
    },
    onData() {},
    onExit(handler) { triggerExit = handler; },
    write() { events.push('input-write'); },
    kill() {
      events.push('kill');
      if (options.killError) throw new Error('AttachConsole failed');
      conoutWorker.dispose();
      triggerExit({ exitCode: 0, signal: 0 });
    },
  };
  return { events, ptyProcess, workerExit, triggerExit: () => triggerExit({ exitCode: 0, signal: 0 }) };
}

function createCleanupSession(fixture, platform = 'win32') {
  const inputListeners = new Set();
  const bridge = {
    isTerminalReady: true,
    isOpen: true,
    onTerminalInput(handler) {
      inputListeners.add(handler);
      return () => inputListeners.delete(handler);
    },
    async flushTerminalWrites() { fixture.events.push('write-flush'); },
  };
  const session = startPtySession({
    command: 'test-child', bridge, platform, ptySpawner: () => fixture.ptyProcess,
  });
  return { session, inputListeners };
}

test('buildSanitizedPtyEnv strips outer terminal and tmux vars while preserving explicit overrides', () => {
  const pollutedOuterEnv = {
    PATH: '/usr/bin:/bin',
    TERM: 'dumb',
    TMUX: '/tmp/tmux-501/default,123,0',
    TMUX_PANE: '%1',
    STY: '1234.pts-0',
    WINDOW: '0',
    WINDOWID: '999',
    TERMCAP: 'xterm|foo',
    COLUMNS: '120',
    LINES: '40',
    TERM_PROGRAM: 'Orca',
    TERM_PROGRAM_VERSION: '1.4.258',
    ORCA_VERSION: '1.4.258',
    ITERM_SESSION_ID: 'w0t0p0',
    ITERM_PROFILE: 'Default',
    LC_TERMINAL: 'iTerm2',
    LC_TERMINAL_VERSION: '3.7.7',
    WT_SESSION: 'guid-123',
    VSCODE_INJECTION: '1',
  };
  const sanitized = buildSanitizedPtyEnv(pollutedOuterEnv, {
    CUSTOM_HARNESS_FLAG: 'enabled',
    TERM_PROGRAM: 'ExplicitOverride',
  });
  assert.equal(sanitized.PATH, '/usr/bin:/bin');
  assert.equal(sanitized.TERM, 'xterm-256color');
  for (const strippedKey of ['TMUX', 'TMUX_PANE', 'ORCA_VERSION', 'ITERM_SESSION_ID', 'WT_SESSION', 'COLUMNS']) {
    assert.equal(sanitized[strippedKey], undefined);
  }
  assert.equal(sanitized.TERM_PROGRAM, 'ExplicitOverride');
  assert.equal(sanitized.CUSTOM_HARNESS_FLAG, 'enabled');
});

test('startPtySession refuses unready bridges before spawning', () => {
  assert.throws(
    () => startPtySession({ command: process.execPath, bridge: { isTerminalReady: false } }),
    /Rule 5 violation: cannot spawn child process before browser terminal is listening/,
  );
});

test('startPtySession releases exited Windows resources without killing the dead process', { timeout: 5000 }, async (testContext) => {
  const fixture = createCleanupPtyFixture(testContext, { killError: true });
  const { session, inputListeners } = createCleanupSession(fixture);
  fixture.triggerExit();
  await session.waitForExit(1000);
  session.dispose();
  session.dispose();
  assert.deepEqual(fixture.events, ['write-flush', 'worker-dispose', 'input-destroy']);
  assert.equal(inputListeners.size, 0);
  assert.deepEqual(await fixture.workerExit, [0]);
});

test('startPtySession kills running Windows PTYs once and preserves worker/socket cleanup order', { timeout: 5000 }, async (testContext) => {
  const fixture = createCleanupPtyFixture(testContext);
  const { session, inputListeners } = createCleanupSession(fixture);
  session.dispose();
  session.dispose();
  assert.deepEqual(fixture.events, ['kill', 'worker-dispose', 'input-destroy']);
  assert.equal(inputListeners.size, 0);
  await session.waitForExit(1000);
  assert.deepEqual(await fixture.workerExit, [0]);
});

test('startPtySession still releases Windows worker and input when running kill throws', { timeout: 5000 }, async (testContext) => {
  const fixture = createCleanupPtyFixture(testContext, { killError: true });
  const { session, inputListeners } = createCleanupSession(fixture);
  session.dispose();
  session.dispose();
  assert.deepEqual(fixture.events, ['kill', 'worker-dispose', 'input-destroy']);
  assert.equal(inputListeners.size, 0);
  assert.deepEqual(await fixture.workerExit, [0]);
});

test('startPtySession releases input when both Windows kill and worker cleanup throw', async (testContext) => {
  const fixture = createCleanupPtyFixture(testContext, { killError: true, workerError: true });
  const { session, inputListeners } = createCleanupSession(fixture);
  assert.doesNotThrow(() => session.dispose());
  session.dispose();
  assert.deepEqual(fixture.events, ['kill', 'worker-dispose', 'input-destroy']);
  assert.equal(inputListeners.size, 0);
});

for (const options of [{ workerError: true }, { socketError: true }]) {
  test(`startPtySession attempts each exited Windows release despite ${Object.keys(options)[0]}`, async (testContext) => {
    const fixture = createCleanupPtyFixture(testContext, options);
    const { session, inputListeners } = createCleanupSession(fixture);
    fixture.triggerExit();
    await session.waitForExit(1000);
    assert.doesNotThrow(() => session.dispose());
    session.dispose();
    assert.deepEqual(fixture.events, ['write-flush', 'worker-dispose', 'input-destroy']);
    assert.equal(inputListeners.size, 0);
    if (!options.workerError) assert.deepEqual(await fixture.workerExit, [0]);
  });
}

for (const isRunning of [false, true]) {
  test(`startPtySession preserves Unix cleanup for ${isRunning ? 'running' : 'exited'} PTYs`, async (testContext) => {
    const fixture = createCleanupPtyFixture(testContext);
    // Unix kill does not own the Windows-only resources in the test double.
    fixture.ptyProcess.kill = () => {
      fixture.events.push('kill');
      fixture.triggerExit();
    };
    const { session, inputListeners } = createCleanupSession(fixture, 'linux');
    if (!isRunning) {
      fixture.triggerExit();
      await session.waitForExit(1000);
    }
    session.dispose();
    session.dispose();
    assert.deepEqual(fixture.events, isRunning ? ['kill'] : ['write-flush']);
    assert.equal(inputListeners.size, 0);
  });
}

for (const failedPhase of ['readiness', 'exit', 'worker-exit', 'input-close']) {
  test(`Windows cleanup fixture retains ownership when ${failedPhase} rejects`, async () => {
    const initiatingError = new Error(`${failedPhase} failed`);
    const events = [];
    let hasDisposed = false;
    const session = {
      async waitForExit() { if (failedPhase === 'exit') throw initiatingError; },
      dispose() {
        if (hasDisposed) return;
        hasDisposed = true;
        events.push('session-dispose');
        if (['readiness', 'exit'].includes(failedPhase)) throw new Error('dispose also failed');
      },
    };
    const state = {
      workerExit: failedPhase === 'worker-exit' ? Promise.reject(initiatingError) : Promise.resolve(),
      inputClose: failedPhase === 'input-close' ? Promise.reject(initiatingError) : Promise.resolve(),
      ptyProcess: { _agent: {
        _conoutSocketWorker: {
          dispose() { events.push('worker-dispose'); throw new Error('worker dispose failed'); },
          _worker: { async terminate() { events.push('worker-terminate'); } },
        },
        _inSocket: { destroy() { events.push('input-destroy'); } },
      } },
    };
    void state.workerExit.catch(() => {});
    void state.inputClose.catch(() => {});
    await assert.rejects(runOwnedCleanupCase({
      ready: failedPhase === 'readiness' ? Promise.reject(initiatingError) : Promise.resolve(),
      session, state, isNaturalExit: true,
      sendExit() { events.push('send-exit'); },
      validateClosed() { events.push('success'); },
      async reclaimChild() { events.push('child-reclaim'); },
    }), (error) => error === initiatingError);
    assert.deepEqual(events, [
      ...(failedPhase !== 'readiness' ? ['send-exit'] : []),
      'session-dispose', 'worker-dispose', 'input-destroy', 'worker-terminate', 'child-reclaim',
    ]);
  });
}

test('Windows cleanup fixture labels a blocked phase and clears its timer', async () => {
  const baselineTimerCount = countActiveTimers();
  await assert.rejects(
    waitForCleanupPhase('worker-exit', () => new Promise(() => {}), 0),
    /Windows PTY cleanup worker-exit timed out/,
  );
  assert.equal(countActiveTimers(), baselineTimerCount);
});

test('Windows cleanup fixture emergency reclaim terminates its captured child without PTY readiness', async (testContext) => {
  const child = spawn(process.execPath, ['-e', 'process.stdin.resume()']);
  testContext.after(() => child.kill('SIGKILL'));
  const childExit = once(child, 'exit');
  await once(child, 'spawn');
  await reclaimPtyChild({ ptyProcess: { pid: child.pid } });
  const [exitCode, signal] = await childExit;
  assert.ok(signal === 'SIGKILL' || (Number.isInteger(exitCode) && exitCode !== 0));
  assert.throws(() => process.kill(child.pid, 0), { code: 'ESRCH' });
});

for (const cleanupCase of ['natural', 'running']) {
  test(`Windows ConPTY ${cleanupCase} cleanup closes real workers and sockets`, { skip: process.platform !== 'win32' }, () => {
    const fixturePath = fileURLToPath(new URL('../fixtures/windows_pty_cleanup.mjs', import.meta.url));
    const outcome = spawnSync(process.execPath, [fixturePath, cleanupCase], {
      encoding: 'utf8', timeout: 20000,
    });
    assert.equal(outcome.error, undefined, outcome.error?.message);
    assert.equal(outcome.status, 0, outcome.stderr);
    const outcomes = JSON.parse(outcome.stdout);
    if (cleanupCase === 'natural') {
      assert.doesNotMatch(outcome.stderr, /AttachConsole failed/);
      assert.deepEqual(outcomes, [
        { isNaturalExit: true, killCount: 0, workerDisposeCount: 1, closed: true },
        { isNaturalExit: true, killCount: 0, workerDisposeCount: 1, closed: true },
      ]);
    } else {
      assert.deepEqual(outcomes, [
        { isNaturalExit: false, killCount: 1, workerDisposeCount: 1, closed: true },
      ]);
    }
  });
}

test('startBridgeAndPtySession rejects an unready caller-supplied bridge before spawning', async () => {
  const unreadyServer = await createBridgeServer({ cols: 100, rows: 30 });
  try {
    assert.equal(unreadyServer.isTerminalReady, false);
    await assert.rejects(
      () => startBridgeAndPtySession({ command: process.execPath, bridge: unreadyServer }),
      /Rule 5 violation: cannot spawn child process before browser terminal is listening/,
    );
  } finally {
    await unreadyServer.close();
  }
});
