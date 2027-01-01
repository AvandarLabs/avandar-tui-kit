/** What the runs that read assert over their evidence. */

import assert from 'node:assert/strict';

import { listEvents, getRecordsOfKind } from './records.mjs';

const KEY_CODES = Object.freeze({ F2: 'F(2)', 'Control+q': "Char('q')" });
const keyToCode = (key) => KEY_CODES[key] ?? `Char('${key}')`;

/** The codes of the keys a run presses and types, in order. */
function listSentCodes({ steps }) {
  return steps.flatMap(({ action, value, until }) => {
    if (action === 'press') return [keyToCode(value)];
    // A paste that is too short to be one arrives as keys.
    return action === 'type' || (action === 'paste' && !until) ? [...value].map(keyToCode) : [];
  });
}

/** Every key arrived in order, and nothing that nobody typed. */
function checkKeys(records, expectedCodes) {
  const pressed = listEvents(records, 'Key').filter((event) => event.key_kind === 'Press');
  assert.deepEqual(pressed.map((event) => event.code), expectedCodes, 'keys that arrived');
}

function checkPaste(run, { records, configuration }) {
  const pasted = run.steps.filter(({ action, until }) => action === 'paste' && until).map((step) => step.value);
  const received = listEvents(records, 'Paste').map((event) => event.text);
  assert.equal(received.length, pasted.length, 'one event for each paste');
  received.forEach((text, index) => {
    // The Windows console sends such a character in halves, which crossterm does not always join.
    const allowed = configuration.platform === 'windows'
      ? [pasted[index], pasted[index].replaceAll(/[\u{10000}-\u{10ffff}]/gu, '')] : [pasted[index]];
    assert.ok(allowed.includes(text), `pasted ${JSON.stringify(pasted[index])} and got ${JSON.stringify(text)}`);
  });
  checkKeys(records, listSentCodes(run));
}

function checkDrain(run, { records }) {
  const isQuitting = run.name === 'drain-force-quit';
  const [drained] = getRecordsOfKind(records, 'drained');
  assert.deepEqual(drained.codes, (isQuitting ? ['f', 'q', 'g'] : ['f', 'g', 'h']).map(keyToCode), 'keys thrown away');
  assert.equal(drained.has_force_quit, isQuitting, 'Ctrl+Q among them');
  checkKeys(records, (isQuitting ? ['d'] : ['d', 'i', 'q']).map(keyToCode));
}

export const INPUT_CHECKS = Object.freeze({
  paste: checkPaste,
  drain: checkDrain,
});
