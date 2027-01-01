/** What the runs that read and ask assert over their evidence. */

import assert from 'node:assert/strict';

import { matchesPattern } from './evidence.mjs';
import { listEvents, getRecordsOfKind } from './records.mjs';

const KEY_CODES = Object.freeze({ F2: 'F(2)', Escape: 'Esc', 'Control+q': "Char('q')" });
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

/** The answer to one question, also when it came after the wait. */
function findAnswer(records, phase) {
  const index = records.findIndex((record) => matchesPattern(record, { kind: 'background', phase }));
  const answer = records[index];
  const late = records.slice(index).find((record) => matchesPattern(record, { kind: 'background', phase: 'late' }));
  return answer.color === null && late ? { ...answer, color: late.color, is_dark: late.is_dark } : answer;
}

function checkAnswer(answer, measured) {
  const expected = measured.background_color;
  assert.equal(answer.color !== null, expected.answered, `the terminal's answer: ${answer.color}`);
  assert.equal(answer.is_dark, expected.is_dark, 'dark or light');
}

function checkBackground(run, { records, measured, configuration }) {
  // While it attaches, tmux in control mode may answer black.
  const isFirstCertain = !configuration.tmux.startsWith('cc');
  for (const phase of isFirstCertain ? ['first', 'again'] : ['again']) {
    const answer = findAnswer(records, phase);
    checkAnswer(answer, measured);
    if (answer.color === null) assert.ok(answer.waited_ms >= 200, 'the wait without an answer');
  }
  checkKeys(records, listSentCodes(run));
}

function checkBackgroundLate(run, { records, measured }) {
  const [answer, late, ...others] = getRecordsOfKind(records, 'background');
  assert.deepEqual([answer.phase, answer.color], ['again', null], 'no answer in time');
  assert.equal(late.phase, 'late');
  checkAnswer(late, measured);
  assert.equal(others.length, 0, 'the late answer is reported once');
  checkKeys(records, listSentCodes(run));
}

export const INPUT_CHECKS = Object.freeze({
  paste: checkPaste,
  drain: checkDrain,
  background: checkBackground,
  'background-typing': (run, { records, measured }) => {
    checkAnswer(findAnswer(records, 'again'), measured);
    checkKeys(records, listSentCodes(run));
  },
  'background-late': checkBackgroundLate,
});
