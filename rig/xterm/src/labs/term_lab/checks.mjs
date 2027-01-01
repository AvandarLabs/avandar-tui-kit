/** What each scenario of the terminal laboratory asserts over its evidence. */

import assert from 'node:assert/strict';

import { isFrameShown, isShown } from './evidence.mjs';
import { CLICKED_CELL, TEXTS } from './runs.mjs';
import {
  checkAnswers, checkLook, checkNothingLeft, checkStateAnswers, findRecord, NOTHING_HELD,
} from './state_checks.mjs';

const getRecordsOfKind = (records, kind) => records.filter((record) => record.kind === kind);
const listEvents = (records, kind) => getRecordsOfKind(records, 'event')
  .map((record) => record.event).filter((event) => event.kind === kind);
const joinOutput = (records, writer) => getRecordsOfKind(records, 'output')
  .filter((record) => writer === undefined || record.writer === writer).map((record) => record.text).join('');

/**
 * The panic hook of the lab ran once, and with the terminal borrowed or not.
 */
function checkHookCalledOnce(records, { thread, message, isGuardActive }) {
  const calls = getRecordsOfKind(records, 'hook')
    .map(({ thread: name, message: text, is_guard_active: isActive }) => ({ name, text, isActive }));
  assert.deepEqual(calls, [{ name: thread, text: message, isActive: isGuardActive }], 'calls of the app\'s hook');
}

function checkInterfacePanic(records, thread, isGuardActive) {
  checkHookCalledOnce(records, { thread, message: TEXTS.interfacePanic, isGuardActive });
}

function checkSkippedSteps({ records, configuration }, run) {
  const { active_steps: activeSteps, skipped_steps: skippedSteps } = findRecord(records, 'guard', 'entered');
  const windowsSkips = [
    { step: 'paste', reason: 'unsupported' },
    { step: 'focus', reason: 'always-on' },
    { step: 'keyboard-flags', reason: 'unsupported' },
  ].filter(({ step }) => (step === 'paste' ? run.modes.paste : run.modes.focus));
  assert.deepEqual(skippedSteps, configuration.platform === 'windows' ? windowsSkips : [], 'skipped steps');
  assert.equal(activeSteps[0], 'raw-mode', 'the first step');
}

/** What holds in every run: modes while it runs, and nothing left after it. */
function checkEveryRun(run, evidence) {
  const { records, looks, exitCode, configuration } = evidence;
  assert.equal(exitCode, run.exitCode, 'exit code');
  assert.equal(getRecordsOfKind(records, 'child_exit')[0].exit_code, run.exitCode, 'exit code of the lab itself');
  if (run.isReadyExpected) {
    checkSkippedSteps(evidence, run);
    const held = findRecord(records, 'line_settings', 'held');
    assert.ok(!held.is_echo && !held.is_line_mode, 'raw mode holds');
    checkAnswers(evidence, 'entered', run.modes);
    // Any logged frame: Windows sends a resize at startup, which redraws before
    // the look.
    checkFrameSeen(evidence, run, 'entered');
    checkLook(evidence, 'entered', run.modes);
  }
  // Only iTerm2 without tmux has no way to read its screen.
  const unread = Object.keys(looks).find((name) => looks[name].rows === null);
  assert.ok(unread === undefined || (configuration.terminal === 'iterm2' && configuration.tmux === 'none'),
    `the rows of '${unread}' cannot be read`);
  // One run fails its app step's first leave on purpose, and asserts that error
  // itself.
  if (run.exitCode === 0 && run.name !== 'app-step-leave-fails') {
    assert.deepEqual(getRecordsOfKind(records, 'error'), [], 'errors of a run that ends well');
  }
  checkNothingLeft(evidence);
  assert.ok(isShown(looks.after, { text: run.finalText }), `'${run.finalText}' is on the shell's screen`);
  assert.equal(getRecordsOfKind(records, 'line_after_exit')[0].text, TEXTS.afterExit, 'what the shell reads afterwards');
}

/**
 * The look shows a frame the run's step waits for, by the same rule as the
 * wait.
 */
function checkFrameSeen({ records, looks }, run, name) {
  const { drawn_for: drawnFor } = run.steps.find((step) => step.action === 'look' && step.value === name);
  assert.ok(isFrameShown(looks[name], records, drawnFor), `a logged frame is whole in '${name}'`);
}

function checkSetupFails(run, { records }) {
  const errors = getRecordsOfKind(records, 'error').map((record) => record.message);
  const failedStep = run.name.endsWith('alternate-screen') ? 'the hidden cursor' : 'mouse reporting';
  assert.deepEqual(errors, [`Could not turn on ${failedStep}: ${TEXTS.writerError}`], 'the first error');
}

function checkRedirected(run, evidence) {
  const [redirected] = getRecordsOfKind(evidence.records, 'redirected_stdout');
  assert.equal(redirected.text, `${TEXTS.result}\n`, 'standard output holds only the result');
  const { records } = evidence;
  const keyIndex = records.findIndex((record) => record.kind === 'event' && record.event.key_kind === 'Press');
  assert.ok(keyIndex >= 0 && getRecordsOfKind(records.slice(keyIndex), 'frame').length > 0, 'a frame is drawn after the key');
  checkFrameSeen(evidence, run, 'typed');
}

function checkInline(run, evidence) {
  const output = joinOutput(evidence.records);
  [['alternate screen', '1049'], ['cursor query', '\x1b[6n'], ['clear', '\x1b[2J']].forEach(([label, sequence]) => {
    assert.ok(!output.includes(sequence), `${label} in the output of a prompt`);
  });
  assert.ok(output.includes('\x1b[?25h'), 'the cursor is always shown');
  checkFrameSeen(evidence, run, 'typed');
}

function checkChildProgram(run, evidence) {
  const { records, looks } = evidence;
  checkAnswers(evidence, 'restored', NOTHING_HELD);
  checkAnswers(evidence, 'resumed', run.modes);
  const { pushed_flags: pushed, popped_flags: popped } = evidence.measured.kitty_keyboard;
  [['restored', popped], ['resumed', pushed]].forEach(([phase, flags]) => {
    assert.equal(findRecord(records, 'terminal_state', phase).keyboard_flags, flags, `${phase}: keyboard flags`);
  });
  checkLook(evidence, 'resumed', run.modes);
  checkFrameSeen(evidence, run, 'resumed');
  assert.ok(isShown(looks.after, { text: TEXTS.child }), 'the line of the child on the shell\'s screen');
  assert.ok(!joinOutput(records).includes('\x1b[6n'), 'no question for the cursor');
}

function checkPanicBackground(run, evidence) {
  const { records } = evidence;
  checkHookCalledOnce(records, { thread: 'worker', message: TEXTS.backgroundPanic, isGuardActive: true });
  const hookIndex = records.findIndex((record) => record.kind === 'hook');
  assert.ok(records[hookIndex - 1].text.endsWith('\x1b['), 'the panic came in the middle of a sequence');
  const [keptPanic, ...extraPanics] = getRecordsOfKind(records, 'background_panic');
  assert.equal(extraPanics.length, 0, 'one panic is kept');
  assert.equal(keptPanic.thread, 'worker');
  assert.equal(keptPanic.message, TEXTS.backgroundPanic);
  assert.match(keptPanic.location, /interface\.rs:\d+:\d+$/);
  checkAnswers(evidence, 'after-background-panic', run.modes);
  assert.equal(findRecord(records, 'terminal_state', 'after-background-panic').keyboard_flags,
    evidence.measured.kitty_keyboard.pushed_flags, 'after-background-panic: keyboard flags');
  checkLook(evidence, 'repainted', run.modes);
  checkFrameSeen(evidence, run, 'repainted');
}

function checkPanicOtherThread(run, { records }) {
  const isClaimed = run.name.endsWith('claimed');
  checkInterfacePanic(records, 'interface', !isClaimed);
  assert.equal(findRecord(records, 'guard', 'dropped').is_active, false, 'the holder gave the terminal back');
  const keptMessages = getRecordsOfKind(records, 'background_panic').map((record) => record.message);
  assert.deepEqual(keptMessages, isClaimed ? [] : [TEXTS.interfacePanic], 'panics kept for the holder');
}

/** The sequences of the guard's other steps, as they are written and undone. */
function listStepSequences({ platform }) {
  return platform === 'windows'
    ? { setup: ['?1049h', '?25l'], teardown: ['?25h', '?1049l'] }
    : {
      setup: ['?1049h', '?25l', '?2004h', '?1004h', '>1u'],
      teardown: ['<1u', '?1004l', '?2004l', '?25h', '?1049l'],
    };
}

/**
 * `enter` came after every other step was written, and `leave` before any was
 * undone.
 */
function checkAppStepOrder({ records, configuration }) {
  const { setup, teardown } = listStepSequences(configuration);
  const written = records
    .filter((record) => record.kind === 'app_step' || (record.kind === 'output' && record.writer === 'guard'))
    .map((record) => (record.kind === 'app_step' ? `<${record.half}>` : record.text)).join('');
  const beforeEnter = written.slice(0, written.indexOf('<enter>'));
  assert.equal(beforeEnter, setup.map((sequence) => `\x1b[${sequence}`).join(''), 'bytes before the app\'s step');
  const positions = ['<leave>', ...teardown.map((sequence) => `\x1b[${sequence}`)]
    .map((text) => written.indexOf(text));
  assert.ok(positions[0] > written.indexOf('<enter>'), 'the app\'s step is undone');
  assert.deepEqual(positions, positions.toSorted((left, right) => left - right), 'undone in reverse');
}

function checkAppStep(run, evidence) {
  const { records } = evidence;
  checkAppStepOrder(evidence);
  const isLeaveFailing = run.name === 'app-step-leave-fails';
  assert.deepEqual(getRecordsOfKind(records, 'app_step').map((record) => record.half),
    ['enter', 'leave', ...(isLeaveFailing ? ['leave'] : [])], 'halves of the app\'s step');
  const errors = getRecordsOfKind(records, 'error').map((record) => record.message);
  if (run.name === 'app-step-panic') checkInterfacePanic(records, 'main', false);
  if (run.name === 'app-step-enter-fails') {
    assert.deepEqual(errors, [`Could not turn on the app's own step: ${TEXTS.appStepError}`]);
  } else {
    assert.deepEqual(errors, isLeaveFailing ? [`Could not undo the app's own step: ${TEXTS.appStepError} once`] : []);
  }
}

function checkPasteSwitch(run, evidence) {
  const { records, configuration } = evidence;
  const isWindows = configuration.platform === 'windows';
  const switches = records.filter((record) => record.kind === 'guard' && record.phase === 'paste-switched');
  const states = records.filter((record) => record.kind === 'terminal_state' && record.phase === 'paste-switched');
  const names = ['on', 'off', 'on-again'].filter((name) => evidence.looks[name] !== undefined);
  assert.equal(switches.length, names.length);
  names.forEach((name, index) => {
    const isOn = name !== 'off' && !isWindows;
    assert.equal(switches[index].active_steps.includes('paste'), isOn, `${name}: step in the report`);
    if (isWindows) {
      const isListed = switches[index].skipped_steps.some(({ step }) => step === 'paste');
      assert.equal(isListed, name !== 'off', `${name}: step listed as skipped`);
    }
    checkStateAnswers(evidence, states[index], name, { ...run.modes, paste: isOn });
    checkLook(evidence, name, { ...run.modes, paste: isOn });
    checkFrameSeen(evidence, run, name);
  });
  if (run.name === 'paste-switch-panic') checkInterfacePanic(records, 'main', false);
}

const hasStep = (run, action) => run.steps.some((step) => step.action === action);

function checkMouse(run, { records }) {
  const clicks = listEvents(records, 'Mouse').filter((event) => /^(Down|Up)/.test(event.mouse_kind));
  const expected = hasStep(run, 'click') ? ['Down(Left)', 'Up(Left)'] : [];
  assert.deepEqual(clicks.map((event) => event.mouse_kind), expected);
  clicks.forEach(({ column, row }) => assert.deepEqual({ column, row }, CLICKED_CELL));
}

function checkFocus(run, { records, configuration }) {
  const kinds = getRecordsOfKind(records, 'event').map((record) => record.event.kind).filter((kind) => kind.startsWith('Focus'));
  const isExpected = hasStep(run, 'blur') && configuration.tmux !== 'stock';
  // Windows may report the focus the terminal already had when the lab starts.
  const sinceBlur = kinds.slice(Math.max(kinds.indexOf('FocusLost'), 0));
  assert.deepEqual(sinceBlur, isExpected ? ['FocusLost', 'FocusGained'] : []);
}

function checkKeyboardFlags(run, { records, measured }) {
  const enters = listEvents(records, 'Key').filter((event) => event.code === 'Enter' && event.key_kind === 'Press');
  const isPressed = run.steps.some((step) => step.value === 'Shift+Enter');
  const expected = isPressed ? [measured.interactive.kitty_enter.shift_enter[0].shift] : [];
  assert.deepEqual(enters.map((event) => event.is_shift), expected, 'Shift+Enter');
  const { keyboard_flags: flags } = findRecord(records, 'terminal_state', 'entered');
  assert.equal(flags, measured.kitty_keyboard.pushed_flags, 'keyboard flags while the lab runs');
}

const CHECKS = Object.freeze({
  'exit-clean': () => {},
  'exit-error': (run, { records }) => {
    assert.deepEqual(getRecordsOfKind(records, 'error').map((record) => record.message), [TEXTS.interfaceError]);
  },
  'exit-panic': (run, { records }) => checkInterfacePanic(records, 'main', false),
  'setup-fails': checkSetupFails,
  redirected: checkRedirected,
  inline: checkInline,
  'child-program': checkChildProgram,
  'panic-background': checkPanicBackground,
  'panic-other-thread': checkPanicOtherThread,
  'app-step': checkAppStep,
  'paste-switch': checkPasteSwitch,
  mouse: checkMouse,
  focus: checkFocus,
  'keyboard-flags': checkKeyboardFlags,
});

/**
 * Checks one run, and names it in the error when something does not hold.
 * `runTermScenario` and `runTermLabCli` judge each run's evidence with it.
 */
export function checkRun(scenarioName, run, evidence) {
  try {
    checkEveryRun(run, evidence);
    CHECKS[scenarioName](run, evidence);
  } catch (error) {
    error.message = `${run.name}: ${error.message}`;
    throw error;
  }
}
