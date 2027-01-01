import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { PASTE_AS_KEYS_BEYOND_ONE_READ_RUN } from '../../../src/labs/term_lab/input_runs.mjs';
import { listRuns } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION, MEASURED } from '../../fixtures/term_lab_evidence.mjs';

const UNANSWERED = { ...MEASURED, background_color: { answered: false, is_dark: null } };

const pressed = (...codes) => codes.map(
  (code) => ({ kind: 'event', event: { kind: 'Key', code, key_kind: 'Press', is_shift: false } }));
const character = (value) => `Char('${value}')`;
const pasted = (text) => ({ kind: 'event', event: { kind: 'Paste', text } });
const background = (phase, color, waitedMs = 5) => (
  { kind: 'background', phase, color, is_dark: color === null ? null : true, waited_ms: waitedMs });
const DARK = '#122738';

/** Checks a run over what the lab logged between readiness and the end. */
function check(scenarioName, records, { runName = scenarioName, ...overrides } = {}) {
  const configuration = { ...DIRECT_CONFIGURATION, ...overrides.configuration };
  const measured = overrides.measured ?? MEASURED;
  const run = listRuns(scenarioName, configuration, measured).find(({ name }) => name === runName);
  const evidence = { ...createEvidence(run, records), configuration, measured };
  checkRun(scenarioName, run, evidence);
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

test('a background is the measured one, in time or late, and no part of it is a key', () => {
  const keys = pressed(character('b'), 'F(2)', character('q'));
  check('background', [background('first', DARK), background('again', DARK), ...keys]);
  check('background', [background('first', null, 300), background('late', DARK), background('again', DARK), ...keys]);
  assert.throws(() => check('background', [background('first', DARK), background('again', null), ...keys]), /answer: null/);
  assert.throws(
    () => check('background', [background('first', DARK), background('again', DARK), ...pressed(character(']')), ...keys]),
    /keys that arrived/);

  const options = { measured: UNANSWERED };
  check('background', [background('first', null, 201), background('again', null, 200), ...keys], options);
  assert.throws(
    () => check('background', [background('first', null, 201), background('again', null, 20), ...keys], options),
    /the wait without an answer/);
  assert.throws(
    () => check('background', [background('first', DARK), background('again', DARK), ...keys], options), /answer: #122738/);
});

test('tmux in control mode may answer black the first time', () => {
  const configuration = { terminal: 'iterm2', tmux: 'cc-stock' };
  const measured = { ...MEASURED, background_color: { answered: true, is_dark: false } };
  const light = { ...background('again', '#fafafa'), is_dark: false };
  const keys = pressed(character('b'), 'F(2)', character('q'));
  check('background', [background('first', '#000000'), light, ...keys], { configuration, measured });
});

test('a late answer comes once, after the wait', () => {
  const keys = pressed(character('b'), 'F(2)', character('q'));
  const late = background('late', DARK);
  check('background-late', [background('again', null, 200), late, ...keys]);
  assert.throws(() => check('background-late', [background('again', DARK), late, ...keys]), /no answer in time/);
  assert.throws(() => check('background-late', [background('again', null), late, late, ...keys]), /reported once/);
});

test('the drain with Ctrl+Q in it cannot start before g has arrived', () => {
  // What the lab counts for f, Ctrl+Q and g: bytes, or on Windows console records, halved.
  const bytes = (...sizes) => sizes.reduce((sum, size) => sum + size, 0);
  const records = (...sizes) => Math.floor(bytes(...sizes) / 2);
  const cases = [
    // The console adds a press and a release of Ctrl around those of q.
    [{ terminal: 'xterm', platform: 'windows', tmux: 'none' }, records(2, 4, 1), records(2, 4, 2)],
    // With keyboard flags on, Ctrl+Q is ESC [113;5u.
    [{ terminal: 'iterm2', platform: 'macos', tmux: 'none' }, bytes(1, 8), bytes(1, 8, 1)],
    [{ terminal: 'iterm2', platform: 'macos', tmux: 'stock' }, bytes(1, 1), bytes(1, 1, 1)],
    [{ terminal: 'xterm', platform: 'linux', tmux: 'full' }, bytes(1, 1), bytes(1, 1, 1)],
    // Orca sends the bytes itself, whatever flags are on.
    [{ terminal: 'orca', platform: 'macos', tmux: 'none' }, bytes(1, 1), bytes(1, 1, 1)],
  ];
  cases.forEach(([configuration, countBeforeG, countWithG]) => {
    const run = listRuns('drain', configuration).find(({ name }) => name === 'drain-force-quit');
    const threshold = Number(run.args[run.args.indexOf('--drain-after') + 1]);
    assert.ok(countBeforeG < threshold && threshold <= countWithG, `${JSON.stringify(configuration)}: ${threshold}`);
  });
});

test('on Linux the paste that arrives as keys stays within one read, and the full one is kept', () => {
  const findText = (run) => run.steps.find(({ action }) => action === 'paste').value;
  const listTexts = (platform) => Object.fromEntries(
    listRuns('paste', { ...DIRECT_CONFIGURATION, platform }).map((run) => [run.name, findText(run)]));
  const linux = listTexts('linux');
  const sample = linux['paste-as-keys'];
  assert.ok(Buffer.byteLength(sample) < 1024, `${Buffer.byteLength(sample)} bytes`);
  assert.ok(sample.length >= 8 && sample.includes('\n'), 'still a paste of many lines');
  assert.equal(Buffer.byteLength(linux['paste-long']), 4079);
  ['macos', 'windows'].forEach((platform) => {
    assert.equal(Buffer.byteLength(listTexts(platform)['paste-as-keys']), 4079, platform);
  });
  assert.equal(Buffer.byteLength(findText(PASTE_AS_KEYS_BEYOND_ONE_READ_RUN)), 4079);
  assert.ok(!Object.hasOwn(linux, PASTE_AS_KEYS_BEYOND_ONE_READ_RUN.name), 'no scenario lists it');
});
