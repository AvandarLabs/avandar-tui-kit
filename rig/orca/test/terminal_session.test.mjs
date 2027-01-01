import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { withOrcaSession } from '../labs/support/terminal_session.mjs';

function createRuntime(close, overrides = {}) {
  return {
    program: 'custom_example', binaryPath: '/bin/custom_example', tmuxMode: null, timeoutMs: 1000,
    driver: { create: async () => 'term_test', close }, ...overrides,
  };
}

/** Runs a session that fails unless `scenario` says otherwise, and returns its error and stderr. */
async function runFailingSession(t, runtime, scenario = async () => { throw new Error('scenario failed'); }) {
  const directory = mkdtempSync(path.join(tmpdir(), 'orca-session-test-'));
  const outerRoot = process.env.TMPDIR;
  process.env.TMPDIR = directory;
  t.after(() => {
    if (outerRoot === undefined) delete process.env.TMPDIR; else process.env.TMPDIR = outerRoot;
    rmSync(directory, { recursive: true, force: true });
  });
  const written = [];
  const stderr = t.mock.method(process.stderr, 'write', (text) => written.push(text));
  const error = await withOrcaSession(runtime, [], scenario)
    .then(() => null, (caught) => caught);
  stderr.mock.restore();
  return { error, stderrText: written.join('') };
}

test('a terminal that cannot be closed is named on stderr, and the first error is kept', async (t) => {
  const runtime = createRuntime(async () => { throw new Error('close refused'); });
  const { error, stderrText } = await runFailingSession(t, runtime);
  assert.equal(error.message, 'scenario failed');
  assert.match(stderrText, /term_test.*close refused/);
});

test('a tmux server that cannot be removed still has its terminal closed', {
  skip: process.platform === 'win32' && 'tmux sockets are removed on Unix only',
}, async (t) => {
  const closed = [];
  const socketRoot = mkdtempSync(path.join(tmpdir(), 'orca-socket-test-'));
  // A file where tmux keeps its sockets makes removing one fail.
  writeFileSync(path.join(socketRoot, `tmux-${process.getuid()}`), '');
  const outerRoot = process.env.TMUX_TMPDIR;
  process.env.TMUX_TMPDIR = socketRoot;
  t.after(() => {
    if (outerRoot === undefined) delete process.env.TMUX_TMPDIR; else process.env.TMUX_TMPDIR = outerRoot;
    rmSync(socketRoot, { recursive: true, force: true });
  });
  const runtime = createRuntime(async (handle) => closed.push(handle), { tmuxMode: 'stock', tmuxBinary: '/usr/bin/false' });
  const { error, stderrText } = await runFailingSession(t, runtime);
  assert.equal(error.message, 'scenario failed');
  assert.deepEqual(closed, ['term_test']);
  assert.match(stderrText, /tmux server/);
});

test('a signal while a passed run closes its terminal still stops the run', async (t) => {
  // Emitting the event runs the handlers at once, so the signal arrives during `close`.
  const runtime = createRuntime(async () => { process.emit('SIGTERM', 'SIGTERM'); });
  const { error } = await runFailingSession(t, runtime, async () => 'passed');
  assert.equal(error?.message, 'stopped by SIGTERM');
  assert.equal(error.isStop, true);
});
