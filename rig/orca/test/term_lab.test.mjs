import assert from 'node:assert/strict';
import { appendFileSync, existsSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import {
  createRecordsAfterExit, createRecordsUntilReady, FRAME_ROWS, LINE_AFTER_EXIT,
} from '../../xterm/test/fixtures/term_lab_evidence.mjs';
import { TEXTS } from '../../xterm/src/labs/term_lab/runs.mjs';
import termLab from '../labs/term_lab.mjs';
import { readCommandPaths } from './command_paths.mjs';

/** The records with the keyboard flags Orca was measured to answer. */
const createRecordsWithFlags = (records, flags) => records.map(
  (record) => (record.kind === 'terminal_state' ? { ...record, keyboard_flags: flags } : record));

/**
 * A terminal that behaves like the laboratory, whose last line is `lastLine`.
 */
function createFakeDriver(calls, lastLine) {
  let paths = null;
  let rows = [...FRAME_ROWS];
  const record = (values) => values.forEach(
    (value) => appendFileSync(paths.logPath, `${JSON.stringify(value)}\n`));
  return {
    async create(command) {
      calls.push(['create', command]);
      paths = readCommandPaths(command);
      record(createRecordsWithFlags(createRecordsUntilReady(), 1));
      writeFileSync(`${paths.logPath}.ready`, 'ready');
      return 'term_test';
    },
    readRows: async () => rows,
    async send(handle, text) {
      calls.push(['send', text]);
      if (text === 'q') {
        rows = ['$ lab', TEXTS.result];
        record(createRecordsWithFlags(createRecordsAfterExit(0), 0));
      }
      if (text === '\r') {
        record([lastLine]);
        writeFileSync(paths.exitPath, '0');
      }
    },
    async waitExit() { calls.push(['exit']); },
    async close() { calls.push(['close']); },
  };
}

function runScenario(scenarioName, calls, lastLine = LINE_AFTER_EXIT) {
  return termLab.scenarios[scenarioName].run({
    program: 'term_lab', binaryPath: '/bin/term_lab', programArgs: ['--extra'],
    tmuxMode: null, timeoutMs: 10_000, driver: createFakeDriver(calls, lastLine),
  });
}

test('a run is typed into the terminal, checked and closed', async () => {
  const calls = [];
  const report = await runScenario('exit-clean', calls);
  assert.deepEqual(report.runs.map(({ run, exitCode }) => [run, exitCode]), [['exit-clean', 0]]);
  assert.match(calls[0][1], /'--extra' '--supervise'/);
  assert.deepEqual(calls.slice(1), [
    ['send', 'q'], ['send', TEXTS.afterExit], ['send', '\r'], ['exit'], ['close'],
  ]);
});

test('a screen that is not there yet is looked at again', async () => {
  const driver = createFakeDriver([], LINE_AFTER_EXIT);
  const { readRows } = driver;
  let numReads = 0;
  driver.readRows = async () => {
    numReads += 1;
    if (numReads === 1) throw new Error('Orca returned no rendered screen');
    return readRows();
  };
  const report = await termLab.scenarios['exit-clean'].run({
    program: 'term_lab', binaryPath: '/bin/term_lab', programArgs: [],
    tmuxMode: null, timeoutMs: 10_000, driver,
  });
  assert.equal(report.runs[0].exitCode, 0);
});

test('Orca gets no scenario that it cannot take part in', () => {
  const names = Object.keys(termLab.scenarios);
  assert.deepEqual(['paste', 'background-late', 'clipboard-tools', 'clipboard-refused'].filter((name) => names.includes(name)), []);
  assert.deepEqual(['drain', 'background', 'background-typing', 'clipboard'].filter((name) => !names.includes(name)), []);
});

test('no run in Orca sends it a clipboard sequence', () => {
  // Orca writes OSC 52 to the clipboard of its machine. Stock tmux stops it.
  assert.deepEqual(termLab.scenarios.clipboard.tmux, ['stock']);
});

test('a run that fails its checks keeps its log and says where it is', async () => {
  const calls = [];
  const error = await runScenario('exit-clean', calls, { ...LINE_AFTER_EXIT, text: 'more than was typed' })
    .then(() => assert.fail('the run passed'), (caught) => caught);
  const { logPath } = readCommandPaths(calls[0][1]);
  assert.match(error.message, /exit-clean: what the shell reads afterwards/);
  assert.ok(existsSync(logPath), 'the log of the failed run is kept');
  assert.ok(error.recoveryHint.includes(path.dirname(logPath)), error.recoveryHint);
  assert.deepEqual(calls.at(-1), ['close']);
  rmSync(path.dirname(logPath), { recursive: true });
  const passed = [];
  await runScenario('exit-clean', passed);
  assert.ok(!existsSync(readCommandPaths(passed[0][1]).logPath), 'a run that passes leaves nothing');
});
