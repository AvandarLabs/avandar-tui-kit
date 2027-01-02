import assert from 'node:assert/strict';
import test from 'node:test';

import { readSystemClipboard } from '../../../src/labs/term_lab/system_clipboard.mjs';

const createSpawn = (outcome, calls = []) => (command, commandArguments, options) => {
  calls.push(options);
  return outcome;
};

test('Windows PowerShell gets no module path of another PowerShell, and a limit of time', () => {
  const calls = [];
  const spawn = createSpawn({ status: 0, stdout: 'a\r\nb' }, calls);
  const environment = { PSModulePath: 'one', psmodulepath: 'two', PATH: 'kept' };
  assert.equal(readSystemClipboard({ spawn, environment }), 'a\nb');
  assert.deepEqual(calls[0].env, { PATH: 'kept' });
  assert.ok(calls[0].timeout > 0);
});

test('a failed read is a text that matches nothing, so that it is read again', () => {
  const failed = createSpawn({ status: 1, stderr: 'the clipboard is in use' });
  assert.equal(readSystemClipboard({ spawn: failed }), 'unreadable: the clipboard is in use');
  const timedOut = createSpawn({ status: null, error: new Error('spawnSync ETIMEDOUT') });
  assert.equal(readSystemClipboard({ spawn: timedOut }), 'unreadable: spawnSync ETIMEDOUT');
});

test('only CRLF is folded, so that an added mark or line break is seen', () => {
  const spawn = createSpawn({ status: 0, stdout: '\ufeffa\r\n\r\nb\r c\n\r\n' });
  assert.equal(readSystemClipboard({ spawn, environment: {} }), '\ufeffa\n\nb\r c\n\n');
});
