/**
 * Lifecycle and keyboard Copy of the mouse laboratory, checked over its own
 * records.
 */

import assert from 'node:assert/strict';

import {
  QUERY_MODES,
  SETUP_SEQUENCE,
  TEARDOWN_SEQUENCE,
} from '../../../xterm/src/labs/mouse_lab/sequences.mjs';
import { withOrcaSession } from '../support/terminal_session.mjs';

const keyboardSelection = ['\t', '\t', 's', 'g', 'j', 'j', 'j', '\x1b[H',
  'v', 'l', 'v', 'V', 'j', 'V', 'g', 'j', 'j', 'j', '\x1b[H', 'W', 'y'].join('');

/**
 * Validates X1 lifecycle and X13 keyboard Copy without inferring pointer
 * behavior.
 */
export function assertLabRecords(records, shouldQueryModes = false) {
  [['setup', SETUP_SEQUENCE], ['teardown', TEARDOWN_SEQUENCE], ['leave_screen', '\x1b[?1049l\x1b[?25h']]
    .forEach(([label, text]) => {
      const record = records.find(record => record.kind === 'sequence' && record.label === label);
      assert.deepEqual(record?.bytes, [...Buffer.from(text)], `X1 ${label}`);
    });
  const readyIndex = records.findIndex(record => record.kind === 'ready');
  assert.ok(readyIndex >= 0, 'X1 ready record');
  assert.ok(records.findIndex(record => record.label === 'setup') < readyIndex, 'X1 setup before ready');
  assert.ok(records.findIndex(record => record.label === 'teardown') > readyIndex, 'X1 teardown after ready');
  assert.equal(records.filter(record => record.event?.kind === 'Mouse').length, 0, 'X13 mouse input');
  const copies = records.filter(record => record.outcome?.kind === 'Copy');
  assert.deepEqual(copies.map(record => record.outcome),
    [{ kind: 'Copy', target: 'left', text: 'file.rs:12' }], 'X13 exact keyboard Copy');
  if (shouldQueryModes) assertModeReplies(records);
}

function assertModeReplies(records) {
  ['setup', 'teardown'].forEach((phase) => {
    const replies = records.filter(record => record.kind === 'mode_reply' && record.phase === phase);
    assert.deepEqual(replies.map(record => record.mode).sort((left, right) => left - right),
      [...QUERY_MODES], `X1 ${phase} queried modes`);
    replies.forEach((reply) => {
      const { mode } = reply;
      assert.equal(reply?.is_absent, false, `X1 ${phase} mode ${mode} reply`);
      const allowedStates = phase === 'setup' && [1002, 1006].includes(mode) ? [1] : [2, 4];
      assert.ok(allowedStates.includes(reply.state), `X1 ${phase} mode ${mode} state ${reply.state}`);
    });
  });
}

/**
 * Drives one unfocused session with keys and checks X1 and X13 over its
 * records.
 */
export function runKeyboardScenario(runtime) {
  return withOrcaSession(runtime, runtime.programArgs, async (session) => {
    await session.waitForReady();
    await session.getScreenRows();
    await session.send(keyboardSelection);
    await session.waitForRecords(
      (records) => records.find((record) => record.outcome?.kind === 'Copy'), 'Copy');
    await session.send('q');
    assert.equal(await session.waitForExit(), 0, 'exit status of the lab');
    const records = session.readRecords();
    assertLabRecords(records, runtime.programArgs.includes('--query-modes'));
    return records;
  });
}
