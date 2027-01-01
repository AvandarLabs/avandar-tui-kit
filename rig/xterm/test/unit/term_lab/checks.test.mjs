import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { listRuns, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION, FRAME_ROWS } from '../../fixtures/term_lab_evidence.mjs';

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
  ['the frame is torn', /a logged frame is whole in 'entered'/, (evidence) => {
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
function createWindowsEvidence(run = cleanRun, records = []) {
  const evidence = createEvidence(run, records);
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

test('on Windows a resize right after ready may redraw before the first look', () => {
  const rows = ['00 term_lab frame 2', '01 é界'];
  const evidence = createWindowsEvidence(cleanRun, [
    { kind: 'event', event: { kind: 'Resize', columns: 100, rows: 30 } },
    { kind: 'frame', number: 2, is_repaint: true, rows },
  ]);
  evidence.looks.entered.rows = [...rows];
  checkRun('exit-clean', cleanRun, evidence);
});

test('on Windows a paste switched on is listed as skipped after the other steps', () => {
  const [run] = listRuns('paste-switch', { ...DIRECT_CONFIGURATION, platform: 'windows' });
  const others = [{ step: 'focus', reason: 'always-on' }, { step: 'keyboard-flags', reason: 'unsupported' }];
  const paste = { step: 'paste', reason: 'unsupported' };
  const check = (skippedLists) => {
    const rows = ["00 last event: Char('p')"];
    const evidence = createWindowsEvidence(run, skippedLists.flatMap((skipped) => [
      { kind: 'guard', phase: 'paste-switched', active_steps: ['raw-mode'], skipped_steps: skipped },
      { kind: 'terminal_state', phase: 'paste-switched', modes: {} },
      { kind: 'frame', number: 2, is_repaint: false, rows },
    ]));
    findKind(evidence, 'guard', 'entered').skipped_steps = others;
    for (const name of ['on', 'off', 'on-again']) evidence.looks[name] = { ...evidence.looks.entered, rows };
    checkRun('paste-switch', run, evidence);
  };
  check([[...others, paste], others, [...others, paste]]);
  assert.throws(() => check([others, others, [...others, paste]]), /on: step listed as skipped/);
  assert.throws(() => check([[...others, paste], [...others, paste], [...others, paste]]), /off: step listed as skipped/);
});

test('a redirected run has to draw a frame after the typed key', () => {
  const [run] = listRuns('redirected', DIRECT_CONFIGURATION);
  const redirected = { kind: 'redirected_stdout', text: `${TEXTS.result}\n` };
  const key = { kind: 'event', event: { kind: 'Key', key_kind: 'Press' } };
  const rows = ["00 term_lab frame 2 last event: Char('x')"];
  const frame = { kind: 'frame', number: 2, is_repaint: false, rows };
  const check = (records) => {
    const evidence = createEvidence(run, records);
    evidence.looks.typed = { ...evidence.looks.entered, rows: [...rows] };
    // Nothing of the lab is left on the screen: the result went to a file.
    evidence.looks.after.rows = [''];
    checkRun('redirected', run, evidence);
  };
  check([key, frame, redirected]);
  assert.throws(() => check([key, redirected]), /a frame is drawn after the key/);
});

test('a clean exit fails when the lab logged an error, whatever the drop recovered', () => {
  const evidence = createEvidence(cleanRun, [
    { kind: 'error', message: 'Could not undo paste reporting' },
    { kind: 'guard', phase: 'restored', is_active: true, active_steps: ['paste'], skipped_steps: [] },
  ]);
  assert.throws(() => checkRun('exit-clean', cleanRun, evidence), /errors of a run that ends well/);
});
