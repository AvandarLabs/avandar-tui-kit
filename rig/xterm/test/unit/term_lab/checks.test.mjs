import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { listRuns, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION } from '../../fixtures/term_lab_evidence.mjs';

const [cleanRun] = listRuns('exit-clean', DIRECT_CONFIGURATION);
const [panicRun] = listRuns('exit-panic', DIRECT_CONFIGURATION);
const findKind = (evidence, kind, phase) => evidence.records.find(
  (record) => record.kind === kind && (phase === undefined || record.phase === phase));

function checkClean(alter = () => {}) {
  const evidence = createEvidence(cleanRun);
  alter(evidence);
  checkRun('exit-clean', cleanRun, evidence);
}

const FAULTS = [
  ['a mode is left on', /after: mode 2004/, (evidence) => {
    findKind(evidence, 'terminal_state', 'after').modes[2004] = 1;
  }],
  ['a mode was never turned on', /entered: mode 1002/, (evidence) => {
    findKind(evidence, 'terminal_state', 'entered').modes[1002] = 2;
  }],
  ['the terminal stops answering', /mode 1049 of 'alternate-screen' has no answer/, (evidence) => {
    delete findKind(evidence, 'terminal_state', 'after').modes[1049];
  }],
  ['keyboard flags are left', /keyboard flags left: 1/, (evidence) => {
    findKind(evidence, 'terminal_state', 'after').keyboard_flags = 1;
  }],
  ['the line settings changed', /line settings before and after/, (evidence) => {
    findKind(evidence, 'line_settings', 'after').every_setting = 'other';
  }],
  ['the terminal still hides its cursor', /after: hidden cursor/, (evidence) => {
    evidence.looks.after.terminalState.isCursorHidden = true;
  }],
  ['text of a mode reaches the shell', /what the shell reads afterwards/, (evidence) => {
    findKind(evidence, 'line_after_exit').text = '\x1b[200~typed after the exit\x1b[201~';
  }],
  ['the frame is torn', /the first frame is whole/, (evidence) => {
    evidence.looks.entered.rows[1] = '01 ?界';
  }],
  ['the result is not on the screen', /is on the shell's screen/, (evidence) => {
    evidence.looks.after.rows = [''];
  }],
  ['the exit code is wrong', /exit code/, (evidence) => { evidence.exitCode = 1; }],
];

test('a run that holds passes', () => checkClean());

for (const [name, message, alter] of FAULTS) {
  test(`a run fails when ${name}`, () => {
    assert.throws(() => checkClean(alter), (error) => {
      assert.match(error.message, message);
      assert.match(error.message, /^exit-clean: /);
      return true;
    });
  });
}

test('a panic counts only when the hook of the app ran once, after the restore', () => {
  const createCall = (isGuardActive) => ({
    kind: 'hook', thread: 'main', message: TEXTS.interfacePanic, is_guard_active: isGuardActive,
  });
  checkRun('exit-panic', panicRun, createEvidence(panicRun, [createCall(false)]));
  for (const calls of [[], [createCall(true)], [createCall(false), createCall(false)]]) {
    assert.throws(() => checkRun('exit-panic', panicRun, createEvidence(panicRun, calls)), /calls of the app's hook/);
  }
});

test('the app step has to come last and to go first', () => {
  const [run] = listRuns('app-step', DIRECT_CONFIGURATION);
  const output = (text) => ({ kind: 'output', writer: 'guard', text });
  const setup = output('\x1b[?1049h\x1b[?25l\x1b[?2004h\x1b[?1004h\x1b[>1u');
  const teardown = output('\x1b[<1u\x1b[?1004l\x1b[?2004l\x1b[?25h\x1b[?1049l');
  const [enter, leave] = ['enter', 'leave'].map((half) => ({ kind: 'app_step', half }));
  const check = (records) => checkRun('app-step', run, createEvidence(run, records));
  check([setup, enter, leave, teardown]);
  assert.throws(() => check([enter, setup, leave, teardown]), /bytes before the app's step/);
  assert.throws(() => check([setup, enter, teardown, leave]), /undone in reverse/);
  assert.throws(() => check([setup, enter, leave, leave, teardown]), /halves of the app's step/);
});

/** A faultless clean run through ConPTY, by a terminal that answers no mode. */
function createWindowsEvidence() {
  const evidence = createEvidence(cleanRun);
  evidence.configuration = { ...DIRECT_CONFIGURATION, platform: 'windows' };
  evidence.measured.modes.bracketed_paste.after_enable = null;
  for (const record of evidence.records) {
    if (record.kind === 'terminal_state') record.modes = {};
  }
  findKind(evidence, 'guard', 'entered').skipped_steps = [
    { step: 'paste', reason: 'unsupported' },
    { step: 'focus', reason: 'always-on' },
    { step: 'keyboard-flags', reason: 'unsupported' },
  ];
  Object.assign(evidence.looks.entered.terminalState, { bracketedPasteMode: false, mouseTrackingMode: 'any' });
  return evidence;
}

test('on Windows the terminal has to be back on its normal screen after the exit', () => {
  checkRun('exit-clean', cleanRun, createWindowsEvidence());
  const evidence = createWindowsEvidence();
  evidence.looks.after.terminalState.activeBuffer = 'alternate';
  assert.throws(() => checkRun('exit-clean', cleanRun, evidence), /^AssertionError.*exit-clean: screen of the terminal/s);
});
