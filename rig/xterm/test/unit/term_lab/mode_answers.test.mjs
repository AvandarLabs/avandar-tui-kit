/**
 * Where a terminal answers, a mode the guard does not hold is exactly released.
 */

import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { listRuns, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import {
  BACKGROUND_PANIC_RECORDS, createEvidence, DIRECT_CONFIGURATION, findKind, FRAME_ROWS,
} from '../../fixtures/term_lab_evidence.mjs';

const ORCA_CONFIGURATION = { terminal: 'orca', platform: 'macos', tmux: 'none' };
const [cleanRun] = listRuns('exit-clean', ORCA_CONFIGURATION);

/**
 * A faultless clean run on the Orca baseline, which answers modes and keyboard
 * flags.
 */
function checkOnOrca(alter) {
  const evidence = createEvidence(cleanRun);
  evidence.configuration = ORCA_CONFIGURATION;
  evidence.measured.kitty_keyboard = { pushed_flags: 1, popped_flags: 0 };
  const [enteredState, afterState] = evidence.records.filter((record) => record.kind === 'terminal_state');
  Object.assign(enteredState, { keyboard_flags: 1 });
  Object.assign(afterState, { keyboard_flags: 0, modes: { ...afterState.modes } });
  alter(afterState);
  checkRun('exit-clean', cleanRun, evidence);
}

test('a released terminal on the Orca baseline passes', () => checkOnOrca(() => {}));

const BAD_ANSWERS = [
  ['mode 1000 is set', /mode 1000/, (afterState) => { afterState.modes[1000] = 1; }],
  ['mode 1003 has no answer', /mode 1003/, (afterState) => { delete afterState.modes[1003]; }],
  ['pastes are answered as unknown', /mode 2004/, (afterState) => { afterState.modes[2004] = 0; }],
  ['pastes are answered as set for good', /mode 2004/, (afterState) => { afterState.modes[2004] = 3; }],
  ['pastes are answered as reset for good', /mode 2004/, (afterState) => { afterState.modes[2004] = 4; }],
  ['the cursor stays hidden for good', /mode 25/, (afterState) => { afterState.modes[25] = 0; }],
  ['the screen is answered as unknown', /mode 1049/, (afterState) => { afterState.modes[1049] = 0; }],
  ['the screen is answered as set for good', /mode 1049/, (afterState) => { afterState.modes[1049] = 3; }],
  ['the keyboard flags have no answer', /keyboard flags left: null/, (afterState) => { afterState.keyboard_flags = null; }],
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
    const enteredState = evidence.records.find((record) => record.kind === 'terminal_state' && record.phase === 'entered');
    const afterState = evidence.records.find((record) => record.kind === 'terminal_state' && record.phase === 'after');
    evidence.measured.kitty_keyboard = { pushed_flags: 1, popped_flags: 0 };
    Object.assign(enteredState, { keyboard_flags: 1 });
    Object.assign(afterState, { keyboard_flags: 0 });
    evidence.records.push(frame,
      { ...afterState, phase: 'restored', keyboard_flags: restoredFlags },
      { ...enteredState, phase: 'resumed', keyboard_flags: resumedFlags });
    evidence.looks.resumed = { ...evidence.looks.entered, rows: frame.rows };
    evidence.looks.entered = { ...evidence.looks.entered, rows: [...FRAME_ROWS] };
    evidence.looks.after = { ...evidence.looks.after, rows: [TEXTS.child, run.finalText] };
    checkRun('child-program', run, evidence);
  };
  check(0, 1);
  assert.throws(() => check(1, 1), /restored: keyboard flags/);
  assert.throws(() => check(0, 0), /resumed: keyboard flags/);
});

const UNANSWERED_CONFIGURATION = { terminal: 'xterm', platform: 'linux', tmux: 'stock' };

/**
 * Turns faultless evidence into that of a terminal of `configuration`, which
 * may answer nothing.
 */
function changeEvidenceToTerminal(evidence, configuration) {
  const isAnswering = configuration === ORCA_CONFIGURATION;
  const flags = isAnswering ? 1 : null;
  evidence.configuration = configuration;
  evidence.measured.kitty_keyboard = { pushed_flags: flags, popped_flags: isAnswering ? 0 : null };
  findKind(evidence, 'terminal_state', 'entered').keyboard_flags = flags;
  findKind(evidence, 'terminal_state', 'after').keyboard_flags = isAnswering ? 0 : null;
  if (!isAnswering) {
    evidence.measured.modes.bracketed_paste.after_enable = null;
    evidence.records.forEach((record) => { if (record.kind === 'terminal_state') record.modes = {}; });
  }
  Object.values(evidence.looks)
    .forEach((look) => Object.assign(look, { terminalState: null, paneFlags: null }));
}

function checkBackgroundPanic(configuration, flags) {
  const [run] = listRuns('panic-background', configuration);
  const rows = ["00 last event: Char('t')"];
  const evidence = createEvidence(run, [
    ...BACKGROUND_PANIC_RECORDS,
    { kind: 'terminal_state', phase: 'after-background-panic' },
    { kind: 'frame', number: 2, is_repaint: true, rows },
  ]);
  const panickedState = findKind(evidence, 'terminal_state', 'after-background-panic');
  panickedState.modes = { ...findKind(evidence, 'terminal_state', 'entered').modes };
  evidence.looks.repainted = { ...evidence.looks.entered, rows };
  changeEvidenceToTerminal(evidence, configuration);
  panickedState.keyboard_flags = flags;
  checkRun('panic-background', run, evidence);
}

test('the keyboard flags have to survive a panic on another thread', () => {
  checkBackgroundPanic(ORCA_CONFIGURATION, 1);
  checkBackgroundPanic(UNANSWERED_CONFIGURATION, null);
  [0, null].forEach((flags) => {
    assert.throws(() => checkBackgroundPanic(ORCA_CONFIGURATION, flags), /after-background-panic: keyboard flags/);
  });
});

const SWITCHES = ['on', 'off', 'on-again'];

/**
 * A paste switch run with the answers of each switch, which `alter` may spoil.
 */
function checkPasteAnswers(configuration, alter = () => {}) {
  const [run] = listRuns('paste-switch', configuration);
  const rows = ["00 last event: Char('p')"];
  const evidence = createEvidence(run, SWITCHES.flatMap((name) => [
    { kind: 'guard', phase: 'paste-switched', active_steps: name === 'off' ? [] : ['paste'], skipped_steps: [] },
    { kind: 'terminal_state', phase: 'paste-switched' },
    { kind: 'frame', number: 2, is_repaint: false, rows },
  ]));
  const enteredState = findKind(evidence, 'terminal_state', 'entered');
  const states = evidence.records.filter((record) => record.phase === 'paste-switched' && record.kind !== 'guard');
  states.forEach((state, index) => { state.modes = { ...enteredState.modes, 2004: index === 1 ? 2 : 1 }; });
  enteredState.modes = { ...enteredState.modes, 2004: 2 };
  SWITCHES.forEach((name) => { evidence.looks[name] = { ...evidence.looks.entered, rows }; });
  changeEvidenceToTerminal(evidence, configuration);
  alter(states);
  checkRun('paste-switch', run, evidence);
}

test('every paste switch is answered in full where the terminal answers', () => {
  checkPasteAnswers(ORCA_CONFIGURATION);
  checkPasteAnswers(UNANSWERED_CONFIGURATION);
  const faults = [
    [/on: mode \d+ .*has no answer/, ([on]) => { on.modes = {}; }],
    [/off: mode \d+ .*has no answer/, ([, off]) => { off.modes = {}; }],
    [/on: mode 1000/, ([on]) => { on.modes[1000] = 1; }],
    [/on: mode 2004/, ([on]) => { on.modes[2004] = 2; }],
  ];
  faults.forEach(([message, alter]) => {
    assert.throws(() => checkPasteAnswers(ORCA_CONFIGURATION, alter), message);
  });
});
