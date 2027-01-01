import assert from 'node:assert/strict';
import { appendFileSync, chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { isColorWaitNeeded, waitForColorAnswer } from '../labs/support/color_gate.mjs';
import { createOrcaDriver, runToExit, withOrcaSession } from '../labs/support/terminal_session.mjs';
import { readCommandPaths } from './command_paths.mjs';

function createRuntime(close, overrides = {}) {
  return {
    program: 'custom_example', binaryPath: '/bin/custom_example', tmuxMode: null, timeoutMs: 1000,
    driver: { create: async () => 'term_test', close }, ...overrides,
  };
}

/**
 * Runs a session that fails unless `scenario` says otherwise, and returns its
 * error and stderr.
 */
async function runFailingSession(context, runtime, scenario = async () => { throw new Error('scenario failed'); }) {
  const directory = mkdtempSync(path.join(tmpdir(), 'orca-session-test-'));
  const outerRoot = process.env.TMPDIR;
  process.env.TMPDIR = directory;
  context.after(() => {
    if (outerRoot === undefined) delete process.env.TMPDIR; else process.env.TMPDIR = outerRoot;
    rmSync(directory, { recursive: true, force: true });
  });
  const written = [];
  const stderr = context.mock.method(process.stderr, 'write', (text) => written.push(text));
  const error = await withOrcaSession(runtime, [], scenario)
    .then(() => null, (caught) => caught);
  stderr.mock.restore();
  return { error, stderrText: written.join('') };
}

test('a terminal that cannot be closed is named on stderr, and the first error is kept', async (context) => {
  const runtime = createRuntime(async () => { throw new Error('close refused'); });
  const { error, stderrText } = await runFailingSession(context, runtime);
  assert.equal(error.message, 'scenario failed');
  assert.match(stderrText, /term_test.*close refused/);
});

test('a tmux server that cannot be removed still has its terminal closed', {
  skip: process.platform === 'win32' && 'tmux sockets are removed on Unix only',
}, async (context) => {
  const closed = [];
  const socketRoot = mkdtempSync(path.join(tmpdir(), 'orca-socket-test-'));
  // A file where tmux keeps its sockets makes removing one fail.
  writeFileSync(path.join(socketRoot, `tmux-${process.getuid()}`), '');
  const outerRoot = process.env.TMUX_TMPDIR;
  process.env.TMUX_TMPDIR = socketRoot;
  context.after(() => {
    if (outerRoot === undefined) delete process.env.TMUX_TMPDIR; else process.env.TMUX_TMPDIR = outerRoot;
    rmSync(socketRoot, { recursive: true, force: true });
  });
  const runtime = createRuntime(async (handle) => closed.push(handle), { tmuxMode: 'stock', tmuxBinary: '/usr/bin/false' });
  const { error, stderrText } = await runFailingSession(context, runtime);
  assert.equal(error.message, 'scenario failed');
  assert.deepEqual(closed, ['term_test']);
  assert.match(stderrText, /tmux server/);
});

test('a signal while a passed run closes its terminal still stops the run', async (context) => {
  // Emitting the event runs the handlers at once, so the signal arrives during
  // `close`.
  const runtime = createRuntime(async () => { process.emit('SIGTERM', 'SIGTERM'); });
  const { error } = await runFailingSession(context, runtime, async () => 'passed');
  assert.equal(error?.message, 'stopped by SIGTERM');
  assert.equal(error.isStop, true);
});

// Refuses '--tab' as Orca does once it has dropped the pane of an ended
// program.
const STALE_TAB_ORCA = `#!/usr/bin/env bash
printf '%s\\n' "$*" >> "$0.calls"
if [[ "$*" == *--tab* ]]; then printf 'terminal_handle_stale\\n' >&2; exit 1; fi
printf '{"ok":true,"result":{}}\\n'
`;

test('a terminal whose pane is gone is closed without --tab', {
  skip: process.platform === 'win32' && 'the mock orca is a shell script',
}, async (context) => {
  const directory = mkdtempSync(path.join(tmpdir(), 'orca-stale-test-'));
  context.after(() => rmSync(directory, { recursive: true, force: true }));
  const orcaBinary = path.join(directory, 'orca');
  writeFileSync(orcaBinary, STALE_TAB_ORCA);
  chmodSync(orcaBinary, 0o755);
  const driver = createOrcaDriver({ orcaBinary, title: 'test', timeoutMs: 10_000 });
  await driver.close('term_test');
  assert.deepEqual(readFileSync(`${orcaBinary}.calls`, 'utf8').trim().split('\n'), [
    'terminal close --terminal term_test --tab --json',
    'terminal close --terminal term_test --json',
  ]);
});

/**
 * A runtime whose program logs `logText` with its ready sentinel, and then ends
 * if `hasEnded`.
 */
function createLoggingRuntime(logText, { hasEnded = true } = {}) {
  const files = {};
  const create = async (command) => {
    files.log = readCommandPaths(command).logPath;
    writeFileSync(files.log, logText);
    writeFileSync(`${files.log}.ready`, '');
    if (hasEnded) writeFileSync(path.join(path.dirname(files.log), 'exit_code'), '0\n');
    return 'term_test';
  };
  return { files, runtime: createRuntime(null, { driver: { create, waitExit: async () => {}, close: async () => {} } }) };
}

const UNFINISHED_LOG = '{"kind":"ready"}\n{"kind":"summary"}';
const findSummary = (records) => records.find((record) => record.kind === 'summary');

test('a last record without a newline is read only once the program has ended', async (context) => {
  for (const logText of [UNFINISHED_LOG, `${UNFINISHED_LOG}\n`]) {
    assert.equal((await runToExit(createLoggingRuntime(logText).runtime, [])).length, 2);
    const ended = createLoggingRuntime(logText).runtime;
    const found = await withOrcaSession(ended, [], (session) => session.waitForRecords(findSummary, 'summary'));
    assert.equal(found.kind, 'summary');
  }
  const { files, runtime } = createLoggingRuntime(UNFINISHED_LOG, { hasEnded: false });
  await withOrcaSession(runtime, [], async (session) => {
    assert.equal(session.readRecords().length, 1);
    appendFileSync(files.log, '\n');
    assert.equal(session.readRecords().length, 2);
  });
});

test('a malformed last record fails the run and keeps the log', async (context) => {
  for (const scenario of [undefined, (session) => session.waitForRecords(findSummary, 'summary')]) {
    const { files, runtime } = createLoggingRuntime('{"kind":"ready"}\n{"kind":');
    context.after(() => rmSync(path.dirname(files.log), { recursive: true, force: true }));
    const run = scenario ? withOrcaSession(runtime, [], scenario) : runToExit(runtime, []);
    await assert.rejects(run, { name: 'SyntaxError' });
    assert.ok(existsSync(files.log), 'the log is gone');
  }
});

const COLOR_REPLY = '\x1b]11;rgb:2323/2727/2e2e\x07';
const DEVICE_REPLY = '\x1b[?1;2;4c';

/**
 * A tmux pane's terminal: a color query gets no color until the outer terminal
 * has told tmux its own, which here happens after `numUnansweredQueries`
 * queries.
 */
function createPaneTerminal(numUnansweredQueries) {
  const events = [];
  let listener = null;
  return {
    events,
    onData: (dataListener) => { listener = dataListener; },
    write() {
      const isColorKnown = events.filter((event) => event === 'asked').length >= numUnansweredQueries;
      events.push('asked');
      setImmediate(() => {
        if (isColorKnown) events.push('color');
        listener(isColorKnown ? `${COLOR_REPLY}${DEVICE_REPLY}` : DEVICE_REPLY);
      });
    },
  };
}

test('the pane waits past unanswered color queries until tmux answers one', async () => {
  const terminal = createPaneTerminal(3);
  await waitForColorAnswer(terminal, 10_000);
  assert.deepEqual(terminal.events, ['asked', 'asked', 'asked', 'asked', 'color']);
});

test('a color answer that never comes fails the pane wait', async () => {
  const terminal = createPaneTerminal(Number.POSITIVE_INFINITY);
  await assert.rejects(waitForColorAnswer(terminal, 50), /no background color answer within 50ms/);
});

test('only a terminal under a tmux that asks for the colors is waited for', () => {
  assert.equal(isColorWaitNeeded({ isTerminal: true, tmuxVersion: '3.8a' }), true);
  assert.equal(isColorWaitNeeded({ isTerminal: true, tmuxVersion: '3.3a' }), false);
  assert.equal(isColorWaitNeeded({ isTerminal: false, tmuxVersion: '3.8a' }), false);
});

test('under tmux the program starts only behind the color wait', {
  skip: process.platform === 'win32' && 'there is no tmux on Windows',
}, async () => {
  let command = '';
  const driver = { create: async (text) => { command = text; return 'term_test'; }, close: async () => {} };
  const runtime = createRuntime(null, { driver, tmuxMode: 'full', tmuxBinary: 'true' });
  await withOrcaSession(runtime, [], async () => {});
  assert.match(command, /color_gate\.mjs.* && .*custom_example/);
});

const BEL_COLOR_REPLY = COLOR_REPLY;
const ST_COLOR_REPLY = '\x1b]11;rgb:2323/2727/2e2e\x1b\\';

/** Starts a color wait on a terminal that the test feeds by hand. */
function startColorWait() {
  const wait = { numQueries: 0, isResolved: false };
  const terminal = {
    onData: (listener) => { wait.receive = listener; },
    write: () => { wait.numQueries += 1; },
  };
  wait.done = waitForColorAnswer(terminal, 10_000).then(() => { wait.isResolved = true; });
  return wait;
}

/** Lets a resolved wait run its callbacks. */
const settle = () => new Promise((resolve) => setImmediate(resolve));

test('a valid color reply split at any byte passes the gate', async () => {
  for (const colorReply of [BEL_COLOR_REPLY, ST_COLOR_REPLY]) {
    const stream = `${colorReply}${DEVICE_REPLY}`;
    for (let splitIndex = 1; splitIndex < stream.length; splitIndex += 1) {
      const wait = startColorWait();
      wait.receive(stream.slice(0, splitIndex));
      await settle();
      assert.equal(wait.isResolved, false, `resolved early at byte ${splitIndex}`);
      wait.receive(stream.slice(splitIndex));
      await settle();
      assert.equal(wait.isResolved, true, `still waiting, split at byte ${splitIndex}`);
      assert.equal(wait.numQueries, 1);
    }
  }
});

const INCOMPLETE_COLOR_REPLIES = [
  ['a prefix only', '\x1b]11;rgb:'],
  ['one channel', '\x1b]11;rgb:2323\x07'],
  ['two channels', '\x1b]11;rgb:2323/2727\x1b\\'],
  ['an empty third channel', '\x1b]11;rgb:2323/2727/\x07'],
  ['no terminator', '\x1b]11;rgb:2323/2727/2e2e'],
  ['half of the ST terminator', '\x1b]11;rgb:2323/2727/2e2e\x1b'],
  ['a device reply alone', ''],
];

for (const [name, colorReply] of INCOMPLETE_COLOR_REPLIES) {
  test(`the gate asks again after ${name}`, async () => {
    const wait = startColorWait();
    wait.receive(`${colorReply}${DEVICE_REPLY}`);
    await settle();
    assert.equal(wait.isResolved, false, 'the gate passed');
    assert.equal(wait.numQueries, 2);
    wait.receive(`${ST_COLOR_REPLY}${DEVICE_REPLY}`);
    await wait.done;
  });
}

const TERMINATORS = [['BEL', '\x07'], ['ST', '\x1b\\']];

for (const [terminatorName, terminator] of TERMINATORS) {
  for (const value of ['rgb:A/b/FFFF', 'rgb:abcd/AB/2']) {
    test(`the gate passes on ${value} ended by ${terminatorName}`, async () => {
      const wait = startColorWait();
      wait.receive(`\x1b]11;${value}${terminator}${DEVICE_REPLY}`);
      await settle();
      assert.equal(wait.isResolved, true, 'the gate did not pass');
      assert.equal(wait.numQueries, 1);
    });
  }
  for (const value of ['RGB:1234/ABCD/efe0', 'RgB:f/0/0', 'rgb:00000/2/3', 'rgb:1/2/3/4', 'rgb:1/2/']) {
    test(`the gate asks again after ${value} ended by ${terminatorName}`, async () => {
      const wait = startColorWait();
      wait.receive(`\x1b]11;${value}${terminator}${DEVICE_REPLY}`);
      await settle();
      assert.equal(wait.isResolved, false, 'the gate passed');
      assert.equal(wait.numQueries, 2);
      wait.receive(`${ST_COLOR_REPLY}${DEVICE_REPLY}`);
      await wait.done;
    });
  }
}

test('a bad color value is queried again until a complete one arrives', async () => {
  const replies = ['\x1b]11;rgb:zzzz/2727/2e2e\x07', BEL_COLOR_REPLY];
  let listener = null;
  let numQueries = 0;
  const terminal = {
    onData: (dataListener) => { listener = dataListener; },
    write: () => {
      const colorReply = replies[numQueries];
      numQueries += 1;
      setImmediate(() => listener(`${colorReply}${DEVICE_REPLY}`));
    },
  };
  await waitForColorAnswer(terminal, 10_000);
  assert.equal(numQueries, 2);
});
