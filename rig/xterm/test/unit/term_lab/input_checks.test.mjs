import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { listRuns } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION } from '../../fixtures/term_lab_evidence.mjs';

const pressed = (...codes) => codes.map(
  (code) => ({ kind: 'event', event: { kind: 'Key', code, key_kind: 'Press', is_shift: false } }));
const character = (value) => `Char('${value}')`;
const pasted = (text) => ({ kind: 'event', event: { kind: 'Paste', text } });

/** Checks a run over what the lab logged between readiness and the end. */
function check(scenarioName, records, { runName = scenarioName, ...overrides } = {}) {
  const configuration = { ...DIRECT_CONFIGURATION, ...overrides.configuration };
  const run = listRuns(scenarioName, configuration).find(({ name }) => name === runName);
  checkRun(scenarioName, run, { ...createEvidence(run, records), configuration });
}

test('a paste is one event with its whole text, and nothing of it is a key', () => {
  const text = 'a crab 🦀 and its text';
  const keys = pressed('F(2)', character('q'));
  const options = { runName: 'paste-emoji' };
  check('paste', [pasted(text), ...keys], options);
  assert.throws(() => check('paste', [pasted('a crab'), pasted(' 🦀 and its text'), ...keys], options), /one event for each/);
  assert.throws(() => check('paste', [pasted(text), ...pressed(character('t')), ...keys], options), /keys that arrived/);
  assert.throws(() => check('paste', [pasted('a crab  and its text'), ...keys], options), /and got/);
});

test('keys thrown away reach nothing, and Ctrl+Q among them quits', () => {
  const drained = (codes, hasForceQuit) => ({ kind: 'drained', codes: codes.map(character), has_force_quit: hasForceQuit });
  const before = pressed(character('d'));
  const after = pressed(character('i'), character('q'));
  check('drain', [...before, drained(['f', 'g', 'h'], false), ...after]);
  assert.throws(
    () => check('drain', [...before, drained(['f', 'g'], false), ...pressed(character('h')), ...after]), /keys thrown away/);
  const options = { runName: 'drain-force-quit' };
  check('drain', [...before, drained(['f', 'q', 'g'], true)], options);
  assert.throws(() => check('drain', [...before, drained(['f', 'q', 'g'], false)], options), /Ctrl\+Q among them/);
});
