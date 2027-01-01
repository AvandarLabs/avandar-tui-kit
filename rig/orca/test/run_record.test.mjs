import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import {
  appendFileSync, chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';

import capabilityProbe from '../labs/capability_probe.mjs';
import { assertFourWayOverlap } from '../labs/support/run_record.mjs';
import { createOrcaDriver, runToExit, withOrcaSession } from '../labs/support/terminal_session.mjs';

const isWindows = process.platform === 'win32';

/** The run directory that the command names, whatever its quoting. */
const findRunDirectory = (command) => path.dirname(command.match(/[^'>]*tuikit-orca\.[^'/\\]+[/\\]started/)[0]);

/** Keeps every run directory of one test under a root that the test removes. */
function useTemporaryRoot(context) {
  const root = mkdtempSync(path.join(tmpdir(), 'orca-record-test-'));
  const outerRoot = process.env.TMPDIR;
  process.env.TMPDIR = root;
  context.after(() => {
    if (outerRoot === undefined) delete process.env.TMPDIR; else process.env.TMPDIR = outerRoot;
    rmSync(root, { recursive: true, force: true });
  });
  return root;
}

function createRuntime(driver, overrides = {}) {
  return {
    program: 'capability_probe', binaryPath: '/bin/capability_probe', programArgs: [],
    tmuxMode: null, tmuxBinary: 'true', timeoutMs: 10_000, driver, ...overrides,
  };
}

/** A terminal that ends after `runPane(directory)`, which stands for its pane. */
function createEndedDriver(runPane, extraCalls = {}) {
  const run = {};
  run.driver = {
    create: async (command) => {
      run.command = command;
      run.directory = findRunDirectory(command);
      runPane(run.directory);
      return 'term_test';
    },
    waitExit: async () => {},
    close: async () => { run.hadScreenAtClose = existsSync(path.join(run.directory, 'screen.json')); },
    ...extraCalls,
  };
  return run;
}

const readText = (directory, fileName) => readFileSync(path.join(directory, fileName), 'utf8');
const waitForExit = (session) => session.waitForExit();

test('the command and the handle are recorded around the create call', async (context) => {
  useTemporaryRoot(context);
  let before = null;
  const run = createEndedDriver((directory) => {
    before = { command: readText(directory, 'command.txt'), session: JSON.parse(readText(directory, 'session.json')) };
  });
  await withOrcaSession(createRuntime(run.driver), [], async (session) => {
    const record = JSON.parse(readText(path.dirname(session.logPath), 'session.json'));
    assert.equal(record.handle, 'term_test');
    assert.ok(Date.parse(record.createStartedAt) <= Date.parse(record.createReturnedAt));
  });
  assert.equal(before.command, run.command);
  assert.ok(Date.parse(before.session.createStartedAt));
  assert.equal(before.session.handle, undefined);
});

test('a terminal that never ran its command is reported, and what it shows is saved', async (context) => {
  useTemporaryRoot(context);
  const run = createEndedDriver(() => {}, { readTranscripts: async () => ({ screen: 'damaged line' }) });
  const error = await withOrcaSession(createRuntime(run.driver), [], waitForExit).catch((caught) => caught);
  assert.match(error.message, /the terminal never ran its command/);
  assert.doesNotMatch(error.message, /exit status/);
  assert.equal(JSON.parse(readText(run.directory, 'screen.json')).screen, 'damaged line');
  assert.equal(run.hadScreenAtClose, true);
});

test('a missing status after the command started fails as before', async (context) => {
  useTemporaryRoot(context);
  const markStarted = (directory) => writeFileSync(path.join(directory, 'started'), '1 1\n');
  for (const extraCalls of [{}, { readTranscripts: async () => { throw new Error('read refused'); } }]) {
    const run = createEndedDriver(markStarted, extraCalls);
    await assert.rejects(withOrcaSession(createRuntime(run.driver), [], waitForExit),
      { message: 'the program exited without recording an exit status' });
  }
});

test('the typed command writes its start marker before the program runs', {
  skip: isWindows && 'the command is run with sh',
}, async (context) => {
  useTemporaryRoot(context);
  const run = createEndedDriver(() => {});
  const runtime = createRuntime(run.driver, { binaryPath: 'false' });
  await withOrcaSession(runtime, [], async (session) => {
    assert.equal(spawnSync('sh', ['-c', run.command]).status, 0);
    assert.match(readText(run.directory, 'started'), /^[0-9]+ [0-9]+\n$/);
    assert.equal(await session.waitForExit(), 1);
  });
  assert.match(run.command, /^echo \$\$ /);
});

test('the Orca driver reads the screen and the scrollback', {
  skip: isWindows && 'the mock orca is a shell script',
}, async (context) => {
  const root = useTemporaryRoot(context);
  const orcaBinary = path.join(root, 'orca');
  writeFileSync(orcaBinary, `#!/usr/bin/env bash
printf '{"ok":true,"result":{"terminal":{"call":"%s"}}}\\n' "$*"
`);
  chmodSync(orcaBinary, 0o755);
  const driver = createOrcaDriver({ orcaBinary, title: 'test', timeoutMs: 10_000 });
  const { screen, scrollback } = await driver.readTranscripts('term_test');
  assert.equal(screen.terminal.call, 'terminal read --terminal term_test --screen --json');
  assert.equal(scrollback.terminal.call, 'terminal read --terminal term_test --limit 2000 --json');
});

/** A batch run in full tmux whose pane left `marks` in its interval file. */
async function runTimedBatch(context, marks, tmuxMode = 'full') {
  useTemporaryRoot(context);
  const run = createEndedDriver((directory) => {
    const logPath = path.join(directory, 'probe.jsonl');
    writeFileSync(logPath, '{"kind":"ready"}\n{"kind":"summary"}\n');
    writeFileSync(`${logPath}.ready`, '');
    writeFileSync(path.join(directory, 'exit_code'), '0\n');
    if (marks !== null) appendFileSync(path.join(directory, 'interval'), marks);
  });
  const written = [];
  const stderr = context.mock.method(process.stderr, 'write', (text) => written.push(text));
  const error = await capabilityProbe.scenarios.batch.run(createRuntime(run.driver, { tmuxMode }))
    .then(() => null, (caught) => caught);
  stderr.mock.restore();
  return { error, run, lines: written.join('').split('\n').filter((line) => line.startsWith('ATK30_INTERVAL')) };
}

const skipTmux = { skip: isWindows && 'there is no tmux on Windows' };

test('a full tmux batch logs its interval once', skipTmux, async (context) => {
  const { error, run, lines } = await runTimedBatch(context, 'ready 100\nend 200\n');
  assert.equal(error, null);
  assert.deepEqual(lines, ['ATK30_INTERVAL 100 200']);
  assert.match(run.command, /interval/);
  assert.equal(existsSync(run.directory), false);
});

const BAD_MARKS = [
  ['no marks', null],
  ['no end mark', 'ready 100\n'],
  ['no ready mark', 'end 200\n'],
  ['a partial mark', 'ready 100\nend 20'],
  ['a mark without a time', 'ready 100\nend \n'],
  ['a duplicate ready mark', 'ready 100\nready 101\nend 200\n'],
  ['a duplicate end mark', 'ready 100\nend 200\nend 201\n'],
  ['an end before the ready time', 'ready 200\nend 100\n'],
];

for (const [name, marks] of BAD_MARKS) {
  test(`a full tmux batch with ${name} fails and keeps its directory`, skipTmux, async (context) => {
    const { error, run, lines } = await runTimedBatch(context, marks);
    assert.match(error?.message ?? '', /interval/);
    assert.deepEqual(lines, []);
    assert.ok(existsSync(run.directory));
  });
}

test('a batch in stock tmux is not timed', skipTmux, async (context) => {
  const { error, run, lines } = await runTimedBatch(context, null, 'stock');
  assert.equal(error, null);
  assert.deepEqual(lines, []);
  assert.doesNotMatch(run.command, /interval/);
});

test('the pane marks its ready time before the program and its end time after it', skipTmux, async (context) => {
  const root = useTemporaryRoot(context);
  // Runs the pane command as tmux would, without a server.
  const tmuxBinary = path.join(root, 'tmux');
  writeFileSync(tmuxBinary, '#!/bin/sh\nfor last; do :; done\nexec sh -c "$last"\n');
  chmodSync(tmuxBinary, 0o755);
  const run = createEndedDriver(() => {});
  const programPath = path.join(root, 'program');
  writeFileSync(programPath, '#!/bin/sh\ncp "$(dirname "$2")/interval" "$(dirname "$2")/seen"\n');
  chmodSync(programPath, 0o755);
  const runtime = createRuntime(run.driver, {
    tmuxMode: 'full', tmuxBinary, binaryPath: programPath, isTimedBatch: true,
  });
  await withOrcaSession(runtime, [], async () => {
    assert.equal(spawnSync('sh', ['-c', run.command]).status, 0);
    assert.match(readText(run.directory, 'seen'), /^ready [0-9]+\n$/);
    assert.match(readText(run.directory, 'interval'), /^ready [0-9]+\nend [0-9]+\n$/);
    assert.equal(readText(run.directory, 'exit_code'), '0\n');
  });
});

test('four intervals must be live at once, and overlap in pairs is not enough', () => {
  const toIntervals = (pairs) => pairs.map(([ready, end]) => ({ ready: BigInt(ready), end: BigInt(end) }));
  assertFourWayOverlap(toIntervals([[1, 10], [2, 11], [3, 12], [4, 13]]));
  for (const pairs of [
    [[0, 10], [5, 15], [12, 22], [18, 30]],
    [[0, 10], [1, 11], [20, 30], [21, 31]],
    [[0, 5], [1, 6], [2, 7], [5, 9]],
  ]) {
    assert.throws(() => assertFourWayOverlap(toIntervals(pairs)), /no four-way overlap/);
  }
  assert.throws(() => assertFourWayOverlap(toIntervals([[1, 10], [2, 11]])), /four intervals/);
});
