import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { INPUT_CHECKS } from '../../../src/labs/term_lab/input_checks.mjs';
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
function check(scenarioName, records, { runName = scenarioName, alter = () => {}, ...overrides } = {}) {
  const configuration = { ...DIRECT_CONFIGURATION, ...overrides.configuration };
  const measured = overrides.measured ?? MEASURED;
  const run = listRuns(scenarioName, configuration, measured).find(({ name }) => name === runName);
  const evidence = { ...createEvidence(run, records), configuration, measured };
  const { clipboards } = run.steps.find(({ value }) => value === 'copied') ?? {};
  if (clipboards) evidence.looks.copied.clipboards = { ...clipboards };
  alter(evidence);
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

const SENT = {
  kind: 'clipboard', routes: ['osc52-plain'], route: 'osc52-plain', delivery: 'sent-unconfirmed', failures: [], error: null,
};
const BLOCKED = {
  kind: 'clipboard', routes: [], route: null, delivery: null, failures: [],
  error: 'tmux does not let an app set the clipboard',
};
const output = (text) => ({ kind: 'output', writer: 'clipboard', text });
const COPIED_BYTES = `\x1b]52;c;${Buffer.from('term_lab copy: é 界 🦀\nand a second line').toString('base64')}\x07`;

test('a copy through the terminal has its exact bytes, arrives, and is never called confirmed', () => {
  check('clipboard', [output(COPIED_BYTES), SENT]);
  assert.throws(() => check('clipboard', [output(`${COPIED_BYTES}x`), SENT]), /the bytes of the copy/);
  assert.throws(() => check('clipboard', [output(COPIED_BYTES), { ...SENT, delivery: 'confirmed' }]), /what the lab reports/);
  assert.throws(() => check('clipboard', [output(COPIED_BYTES), SENT], {
    alter: ({ looks }) => { looks.copied.clipboards.terminal = null; },
  }), /what the clipboards hold/);
});

test('a copy that tmux blocks is refused before its first byte', () => {
  const configuration = { tmux: 'stock' };
  check('clipboard', [BLOCKED], { configuration });
  check('clipboard-refused', [BLOCKED, BLOCKED], { configuration });
  assert.throws(() => check('clipboard-refused', [BLOCKED, BLOCKED, output(COPIED_BYTES)], { configuration }), /no clipboard sequence/);
});

test('a tool gets the text once, with its own arguments', () => {
  const configuration = { platform: 'linux' };
  const options = { configuration, runName: 'clipboard-tool-xclip' };
  const copy = { ...SENT, routes: ['xclip', 'xsel', 'osc52-plain'], route: 'xclip', delivery: 'confirmed' };
  const call = {
    kind: 'stub_tool', name: 'xclip', arguments: ['-selection', 'clipboard', '-in'],
    text: 'term_lab copy: é 界 🦀\nand a second line',
  };
  check('clipboard-tools', [call, copy], options);
  assert.throws(() => check('clipboard-tools', [copy], options), /calls of the stand-in tool/);
  assert.throws(() => check('clipboard-tools', [{ ...call, text: 'half' }, copy], options), /calls of the stand-in tool/);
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

test('a paste with a c in it cannot reach a clipboard tool, should it arrive as keys', () => {
  ['linux', 'macos', 'windows'].forEach((platform) => {
    listRuns('paste', { ...DIRECT_CONFIGURATION, platform })
      .filter((run) => run.steps.some(({ action, value }) => ['paste', 'type'].includes(action) && /c/i.test(value)))
      .forEach((run) => assert.ok(run.args.includes('SSH_TTY=lab'), `${platform}: ${run.name}`));
  });
});

test('on Windows, PowerShell itself has to confirm each proof text under the default limit', () => {
  const configuration = { ...DIRECT_CONFIGURATION, platform: 'windows' };
  const runs = listRuns('clipboard-tools', configuration, MEASURED);
  assert.deepEqual(runs.map(({ name }) => name),
    ['lines', 'accent', 'letter', 'blank'].map((name) => `clipboard-tool-${name}`));
  assert.deepEqual(runs.map((run) => run.steps.find(({ value }) => value === 'copied').clipboards.system), [
    'term_lab copy: é 界 🦀\nand a second line', 'é', 'a', 'term_lab copy: a blank line\n\nand one at the end\n',
  ]);
  runs.forEach((run) => assert.deepEqual(run.copies, [{
    routes: ['powershell.exe', 'osc52-plain'], route: 'powershell.exe', delivery: 'confirmed', failures: [], error: null,
  }]));
  const checkCopy = (timing) => {
    const [run] = runs;
    const records = [{ kind: 'clipboard', ...run.copies[0], ...timing }];
    const looks = { copied: { clipboards: run.steps.find(({ value }) => value === 'copied').clipboards } };
    INPUT_CHECKS['clipboard-tools'](run, { records, looks, configuration });
  };
  checkCopy({ timeout_ms: 2000, elapsed_ms: 900 });
  assert.throws(() => checkCopy({ timeout_ms: 20000, elapsed_ms: 900 }), /default limit/);
  assert.throws(() => checkCopy({ timeout_ms: 2000 }), /time of the copy/);
});

test('the machine behind iTerm2 reads back the three texts it always did', () => {
  const configuration = { ...DIRECT_CONFIGURATION, terminal: 'iterm2', platform: 'macos' };
  assert.deepEqual(listRuns('clipboard-tools', configuration, MEASURED).map(({ name }) => name),
    ['lines', 'accent', 'letter'].map((name) => `clipboard-tool-${name}`));
});
