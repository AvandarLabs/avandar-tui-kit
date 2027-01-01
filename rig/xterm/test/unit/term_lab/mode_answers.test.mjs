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
