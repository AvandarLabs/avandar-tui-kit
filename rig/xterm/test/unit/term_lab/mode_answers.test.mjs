/** Where a terminal answers, a mode the guard does not hold is exactly released. */

import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { listRuns, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION, FRAME_ROWS } from '../../fixtures/term_lab_evidence.mjs';

const ORCA = { terminal: 'orca', platform: 'macos', tmux: 'none' };
const [cleanRun] = listRuns('exit-clean', ORCA);

/** A faultless clean run on the Orca baseline, which answers modes and keyboard flags. */
function checkOnOrca(alter) {
  const evidence = createEvidence(cleanRun);
  evidence.configuration = ORCA;
  evidence.measured.kitty_keyboard = { pushed_flags: 1, popped_flags: 0 };
  const [entered, after] = evidence.records.filter((record) => record.kind === 'terminal_state');
  Object.assign(entered, { keyboard_flags: 1 });
  Object.assign(after, { keyboard_flags: 0, modes: { ...after.modes } });
  alter(after);
  checkRun('exit-clean', cleanRun, evidence);
}

test('a released terminal on the Orca baseline passes', () => checkOnOrca(() => {}));

const BAD_ANSWERS = [
  ['mode 1000 is set', /mode 1000/, (after) => { after.modes[1000] = 1; }],
  ['mode 1003 has no answer', /mode 1003/, (after) => { delete after.modes[1003]; }],
  ['pastes are answered as unknown', /mode 2004/, (after) => { after.modes[2004] = 0; }],
  ['pastes are answered as set for good', /mode 2004/, (after) => { after.modes[2004] = 3; }],
  ['pastes are answered as reset for good', /mode 2004/, (after) => { after.modes[2004] = 4; }],
  ['the cursor stays hidden for good', /mode 25/, (after) => { after.modes[25] = 0; }],
  ['the screen is answered as unknown', /mode 1049/, (after) => { after.modes[1049] = 0; }],
  ['the screen is answered as set for good', /mode 1049/, (after) => { after.modes[1049] = 3; }],
  ['the keyboard flags have no answer', /keyboard flags left: null/, (after) => { after.keyboard_flags = null; }],
];

for (const [name, message, alter] of BAD_ANSWERS) {
  test(`a run fails when ${name} after the exit`, () => assert.throws(() => checkOnOrca(alter), message));
}

test('a child program run asks for every keyboard flag back', () => {
  const configuration = DIRECT_CONFIGURATION;
  const [run] = listRuns('child-program', configuration);
  const frame = { kind: 'frame', number: 2, is_repaint: true, rows: ["00 last event: Char('s')"] };
  const check = (restoredFlags, resumedFlags) => {
    const evidence = createEvidence(run);
    const state = evidence.records.find((record) => record.kind === 'terminal_state' && record.phase === 'entered');
    const after = evidence.records.find((record) => record.kind === 'terminal_state' && record.phase === 'after');
    evidence.measured.kitty_keyboard = { pushed_flags: 1, popped_flags: 0 };
    Object.assign(state, { keyboard_flags: 1 });
    Object.assign(after, { keyboard_flags: 0 });
    evidence.records.push(frame,
      { ...after, phase: 'restored', keyboard_flags: restoredFlags },
      { ...state, phase: 'resumed', keyboard_flags: resumedFlags });
    evidence.looks.resumed = { ...evidence.looks.entered, rows: frame.rows };
    evidence.looks.entered = { ...evidence.looks.entered, rows: [...FRAME_ROWS] };
    evidence.looks.after = { ...evidence.looks.after, rows: [TEXTS.child, run.finalText] };
    checkRun('child-program', run, evidence);
  };
  check(0, 1);
  assert.throws(() => check(1, 1), /restored: keyboard flags/);
  assert.throws(() => check(0, 0), /resumed: keyboard flags/);
});

const UNANSWERED = { terminal: 'xterm', platform: 'linux', tmux: 'stock' };
const findState = (evidence, phase) => evidence.records.find(
  (record) => record.kind === 'terminal_state' && record.phase === phase);

/** Turns faultless evidence into that of a terminal of `configuration`, which may answer nothing. */
function asTerminal(evidence, configuration) {
  const isAnswering = configuration === ORCA;
  const flags = isAnswering ? 1 : null;
  evidence.configuration = configuration;
  evidence.measured.kitty_keyboard = { pushed_flags: flags, popped_flags: isAnswering ? 0 : null };
  findState(evidence, 'entered').keyboard_flags = flags;
  findState(evidence, 'after').keyboard_flags = isAnswering ? 0 : null;
  if (!isAnswering) {
    evidence.measured.modes.bracketed_paste.after_enable = null;
    for (const record of evidence.records) if (record.kind === 'terminal_state') record.modes = {};
  }
  for (const look of Object.values(evidence.looks)) Object.assign(look, { terminalState: null, paneFlags: null });
}

function checkBackgroundPanic(configuration, flags) {
  const [run] = listRuns('panic-background', configuration);
  const rows = ["00 last event: Char('t')"];
  const evidence = createEvidence(run, [
    { kind: 'output', writer: 'frame', text: 'half \x1b[' },
    { kind: 'hook', thread: 'worker', message: TEXTS.backgroundPanic, is_guard_active: true },
    { kind: 'background_panic', thread: 'worker', message: TEXTS.backgroundPanic, location: 'interface.rs:1:1' },
    { kind: 'terminal_state', phase: 'after-background-panic' },
    { kind: 'frame', number: 2, is_repaint: true, rows },
  ]);
  const panicked = findState(evidence, 'after-background-panic');
  panicked.modes = { ...findState(evidence, 'entered').modes };
  evidence.looks.repainted = { ...evidence.looks.entered, rows };
  asTerminal(evidence, configuration);
  panicked.keyboard_flags = flags;
  checkRun('panic-background', run, evidence);
}

test('the keyboard flags have to survive a panic on another thread', () => {
  checkBackgroundPanic(ORCA, 1);
  checkBackgroundPanic(UNANSWERED, null);
  for (const flags of [0, null]) {
    assert.throws(() => checkBackgroundPanic(ORCA, flags), /after-background-panic: keyboard flags/);
  }
});

const SWITCHES = ['on', 'off', 'on-again'];

/** A paste switch run with the answers of each switch, which `alter` may spoil. */
function checkPasteAnswers(configuration, alter = () => {}) {
  const [run] = listRuns('paste-switch', configuration);
  const rows = ["00 last event: Char('p')"];
  const evidence = createEvidence(run, SWITCHES.flatMap((name) => [
    { kind: 'guard', phase: 'paste-switched', active_steps: name === 'off' ? [] : ['paste'], skipped_steps: [] },
    { kind: 'terminal_state', phase: 'paste-switched' },
    { kind: 'frame', number: 2, is_repaint: false, rows },
  ]));
  const entered = findState(evidence, 'entered');
  const states = evidence.records.filter((record) => record.phase === 'paste-switched' && record.kind !== 'guard');
  states.forEach((state, index) => { state.modes = { ...entered.modes, 2004: index === 1 ? 2 : 1 }; });
  entered.modes = { ...entered.modes, 2004: 2 };
  for (const name of SWITCHES) evidence.looks[name] = { ...evidence.looks.entered, rows };
  asTerminal(evidence, configuration);
  alter(states);
  checkRun('paste-switch', run, evidence);
}

test('every paste switch is answered in full where the terminal answers', () => {
  checkPasteAnswers(ORCA);
  checkPasteAnswers(UNANSWERED);
  const faults = [
    [/on: mode \d+ .*has no answer/, ([on]) => { on.modes = {}; }],
    [/off: mode \d+ .*has no answer/, ([, off]) => { off.modes = {}; }],
    [/on: mode 1000/, ([on]) => { on.modes[1000] = 1; }],
    [/on: mode 2004/, ([on]) => { on.modes[2004] = 2; }],
  ];
  for (const [message, alter] of faults) assert.throws(() => checkPasteAnswers(ORCA, alter), message);
});
