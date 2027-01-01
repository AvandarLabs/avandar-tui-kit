import assert from 'node:assert/strict';
import { appendFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { assertLabRecords, runKeyboardScenario } from '../labs/mouse_lab/keyboard.mjs';

const setup = '\x1b[?1000h\x1b[?1002h\x1b[?1006h';
const teardown = '\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l';
const sequence = (label, text) => ({ kind: 'sequence', label, bytes: [...Buffer.from(text)] });
function replies(phase) {
  return [9, 1000, 1002, 1003, 1005, 1006, 1015, 1016].map(mode => ({
    kind: 'mode_reply', phase, mode, is_absent: false,
    state: phase === 'setup' && [1002, 1006].includes(mode) ? 1 : 2,
  }));
}
/** The paths the session put into the command it asked Orca to run. */
function readCommandPaths(command) {
  const [, logPath] = command.match(/'--log' '([^']+)'/);
  const [, exitPath] = command.match(/> '([^']+)'; exit$/);
  return { logPath, exitPath };
}

/**
 * A terminal that behaves like the laboratory, or fails in the way `failure`
 * names.
 */
function createFakeDriver(calls, failure) {
  let paths = null;
  const record = (value) => appendFileSync(paths.logPath, `${JSON.stringify(value)}\n`);
  return {
    async create(command) {
      calls.push({ type: 'create', command });
      paths = readCommandPaths(command);
      writeFileSync(paths.logPath, '');
      // Delayed readiness proves input is gated by both log and sentinel.
      setImmediate(() => {
        record(sequence('setup', setup));
        replies('setup').forEach(record);
        record({ kind: 'ready' });
        setImmediate(() => writeFileSync(`${paths.logPath}.ready`, 'ready'));
      });
      return 'term_test';
    },
    async readRows() { calls.push({ type: 'read' }); return []; },
    async send(handle, text) {
      assert.ok(existsSync(`${paths.logPath}.ready`));
      assert.match(readFileSync(paths.logPath, 'utf8'), /"kind":"ready"/);
      calls.push({ type: 'keyboard', text });
      if (failure === 'send') throw new Error('send failed');
      if (text === 'q') {
        record(sequence('teardown', teardown));
        record(sequence('leave_screen', '\x1b[?1049l\x1b[?25h'));
        replies('teardown').forEach(record);
        writeFileSync(paths.exitPath, failure === 'exit' ? '1' : '0');
      } else if (failure === 'no-copy') {
        writeFileSync(paths.exitPath, '0');
      } else {
        setImmediate(() => {
          record({ kind: 'event', event: { kind: 'Key' } });
          record({ kind: 'report', outcome: { kind: 'Copy', target: 'left', text: 'file.rs:12' } });
        });
      }
    },
    async waitExit() { calls.push({ type: 'exit' }); },
    async close() { calls.push({ type: 'close' }); },
  };
}

/** Runs `useDirectory` with a temporary directory of its own as `TMPDIR`. */
async function withTemporaryRoot(useDirectory) {
  const directory = mkdtempSync(path.join(tmpdir(), 'orca-lab-test-'));
  const outerRoot = process.env.TMPDIR;
  process.env.TMPDIR = directory;
  try {
    return await useDirectory(directory);
  } finally {
    if (outerRoot === undefined) delete process.env.TMPDIR; else process.env.TMPDIR = outerRoot;
    rmSync(directory, { recursive: true, force: true });
  }
}

async function runFixture(failure = null) {
  const calls = [];
  const records = await runKeyboardScenario({
    program: 'mouse_lab', binaryPath: '/bin/mouse_lab', programArgs: ['--query-modes'],
    tmuxMode: null, timeoutMs: 10_000, driver: createFakeDriver(calls, failure),
  }).catch((error) => { throw Object.assign(error, { calls }); });
  return { calls, records };
}

test('lab waits for readiness and Copy, sends keys only, validates X1/X13, closes', async () => {
  await withTemporaryRoot(async (directory) => {
    const { records, calls } = await runFixture();
    assert.equal(calls[0].command.includes('--batch'), false);
    assert.equal(records.find((record) => record.outcome?.kind === 'Copy').outcome.text, 'file.rs:12');
    assert.deepEqual(calls.map((call) => call.type),
      ['create', 'read', 'keyboard', 'keyboard', 'exit', 'close']);
    assert.equal(calls[3].text, 'q');
    assert.deepEqual(readdirSync(directory), [], 'a passed run leaves nothing behind');
  });
});

const FAILURE_MESSAGES = { send: /send failed/, exit: /exit status of the lab/, 'no-copy': /exited before Copy/ };

for (const failure of ['send', 'exit', 'no-copy']) {
  test(`lab closes its terminal and keeps its log on ${failure} failure`, async () => {
    await withTemporaryRoot(async (directory) => {
      await assert.rejects(runFixture(failure), (error) => {
        assert.match(error.message, FAILURE_MESSAGES[failure]);
        assert.equal(error.calls.at(-1).type, 'close');
        assert.ok(error.recoveryHint.includes(directory));
        return true;
      });
      const [sessionDirectory] = readdirSync(directory);
      assert.ok(existsSync(path.join(directory, sessionDirectory, 'probe.jsonl')));
    });
  });
}

test('X1/X13 assertions reject incorrect Copy, pointer input, modes, and missing cleanup', async () => {
  const { records } = await withTemporaryRoot(() => runFixture());
  const altered = structuredClone(records);
  altered.find(record => record.outcome?.kind === 'Copy').outcome.text = 'wrong';
  assert.throws(() => assertLabRecords(altered), /exact keyboard Copy/);
  assert.throws(() => assertLabRecords([...records, { event: { kind: 'Mouse' } }]), /mouse input/);
  assert.throws(() => assertLabRecords(records.filter(record => record.label !== 'teardown')), /teardown/);
  const modes = structuredClone(records);
  modes.find(record => record.kind === 'mode_reply' && record.mode === 1002).state = 2;
  assert.throws(() => assertLabRecords(modes, true), /setup mode 1002/);
});

test('X1 rejects absent, missing, or enabled replies for every queried mode', async () => {
  const { records } = await withTemporaryRoot(() => runFixture());
  for (const phase of ['setup', 'teardown']) {
    for (const mode of [9, 1000, 1002, 1003, 1005, 1006, 1015, 1016]) {
      const isReply = record => record.kind === 'mode_reply'
        && record.phase === phase && record.mode === mode;
      const absent = structuredClone(records);
      Object.assign(absent.find(isReply), { is_absent: true, state: null });
      assert.throws(() => assertLabRecords(absent, true), /reply/);
      assert.throws(() => assertLabRecords(records.filter(record => !isReply(record)), true),
        /queried modes/);
      const wrongState = structuredClone(records);
      wrongState.find(isReply).state = phase === 'setup' && [1002, 1006].includes(mode) ? 2 : 1;
      assert.throws(() => assertLabRecords(wrongState, true), /mode/);
    }
  }
});

test('X1 accepts reset or permanent reset for inactive modes, never unsupported replies', async () => {
  const { records } = await withTemporaryRoot(() => runFixture());
  for (const record of records.filter(record => record.kind === 'mode_reply')) {
    if (!(record.phase === 'setup' && [1002, 1006].includes(record.mode))) record.state = 4;
  }
  assert.doesNotThrow(() => assertLabRecords(records, true));
  records.find(record => record.kind === 'mode_reply' && record.mode === 1005).state = 0;
  assert.throws(() => assertLabRecords(records, true), /mode 1005/);
});
